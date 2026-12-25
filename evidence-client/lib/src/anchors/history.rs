//! Durable coverage certifications: the immutable claims an anchor carried,
//! kept at `rb/runs/anchor-certifications/<environment>/<certification_sha256>/<plan_sha256>.json`
//! after the mutable pointer `rb/anchors/<environment>.json` moves on.
//!
//! A plan records the `certification_sha256` and `plan_sha256` of the anchor
//! it inherits from. [`EvidenceClient::cited_certification`] answers, for one
//! such citation, whether that certification still verifies, whatever the
//! pointer holds now. Only the certification's exact bytes are kept, never
//! the envelope: an envelope's cited observation IDs can differ between two
//! retries of the same certification, while the bytes cannot. See
//! "Certification history" in `evidence-client/docs/anchors.md`.

use std::fmt;

use bytes::Bytes;

use crate::canonical::{Json, Object};
use crate::client::EvidenceClient;
use crate::contracts::{CONTROL_DOCUMENT_LIMIT, Certification, ContractCell};
use crate::error::EvidenceError;
use crate::git_inputs::ObjectId;
use crate::keys::Keys;
use crate::retention::scan::put_content_named;
use crate::storage::plans::get_plan;
use crate::storage::{ObjectKey, ObjectStore};

use super::evaluate::{objects, source_digest};
use super::{EnvironmentPolicy, binding_problems, plan_identity, read_stored};

/// Why a durable certification was not written. The anchor pointer and the
/// advance's outcome are unaffected; a reader citing the claim later finds it
/// absent (or, for [`Self::Conflict`], finds bytes that do not verify).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InterruptionKind {
    /// Different bytes already exist under the claim's key.
    Conflict,
    /// The store did not complete the write.
    Unavailable,
}

/// A durable certification an advance could not store.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryInterruption {
    pub key: String,
    pub kind: InterruptionKind,
    pub detail: String,
}

impl fmt::Display for HistoryInterruption {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let what = match self.kind {
            InterruptionKind::Conflict => "conflicts with what is stored",
            InterruptionKind::Unavailable => "was not written",
        };
        write!(f, "certification history {} {what}: {}", self.key, self.detail)
    }
}

/// Store `certification` create-only as the durable claim for
/// `(environment, sha256(certification), plan_sha256)`. Identical bytes
/// already there are the same write.
pub(super) async fn preserve(
    store: &dyn ObjectStore,
    keys: &Keys,
    environment: &str,
    certification: &[u8],
    plan_sha256: &str,
) -> Result<(), HistoryInterruption> {
    let certification_sha256 = biscuit_hash::sha256_hash_bytes(certification);
    let interrupted = |key: String, error: EvidenceError| HistoryInterruption {
        key,
        kind: if matches!(error, EvidenceError::Integrity(_)) {
            InterruptionKind::Conflict
        } else {
            InterruptionKind::Unavailable
        },
        detail: error.to_string(),
    };
    let key = keys
        .anchor_certification(environment, &certification_sha256, plan_sha256)
        .map_err(|error| interrupted(format!("{environment}/{certification_sha256}/{plan_sha256}"), error))?;
    put_content_named(store, &key, Bytes::copy_from_slice(certification), CONTROL_DOCUMENT_LIMIT)
        .await
        .map(drop)
        .map_err(|error| interrupted(key.0.clone(), error))
}

/// The certification one validated plan's coverage anchor for an environment
/// says it inherits from.
///
/// Built only from a plan, since only a plan's citation makes a durable
/// certification relevant: a claim nobody cites decides nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoverageCitation {
    environment: String,
    certification_sha256: String,
    plan_sha256: String,
}

#[allow(missing_docs)]
impl CoverageCitation {
    pub fn environment(&self) -> &str {
        &self.environment
    }
    pub fn certification_sha256(&self) -> &str {
        &self.certification_sha256
    }
    pub fn plan_sha256(&self) -> &str {
        &self.plan_sha256
    }
}

impl CoverageCitation {
    /// The citation in `plan`'s one `coverage_anchors` row for `environment`:
    /// its `source.certification_sha256` and `source.plan_sha256`. `None`
    /// when both are absent or `null` (a full-scope row, or a plan written
    /// before sources were recorded), which inherits nothing.
    ///
    /// # Errors
    ///
    /// A located reason when the plan does not carry exactly one row for the
    /// environment, a digest is malformed, or only one digest is present.
    pub fn from_plan(plan: &Json, environment: &str) -> Result<Option<Self>, String> {
        let located = |detail: String| format!("coverage_anchors[{environment}]: {detail}");
        let root = plan.as_object().ok_or_else(|| "the plan is not an object".to_owned())?;
        let rows: Vec<&Object> = objects(root.get("coverage_anchors"), "/coverage_anchors")
            .map_err(|reason| format!("the plan's {reason}"))?
            .into_iter()
            .filter(|row| row.get("environment").and_then(Json::as_str) == Some(environment))
            .collect();
        let [row] = rows.as_slice() else {
            return Err(located(format!("the plan carries {} rows; exactly one is required", rows.len())));
        };
        let source = row.get("source").and_then(Json::as_object).ok_or_else(|| located("/source must be an object".to_owned()))?;
        let certification = source_digest(source, "certification_sha256").map_err(located)?;
        let plan = source_digest(source, "plan_sha256").map_err(located)?;
        match (certification, plan) {
            (Some(certification_sha256), Some(plan_sha256)) => {
                Ok(Some(Self { environment: environment.to_owned(), certification_sha256, plan_sha256 }))
            }
            (None, None) => Ok(None),
            _ => Err(located("/source records only one of certification_sha256 and plan_sha256".to_owned())),
        }
    }
}

/// Where a verified cited certification was read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CitationSource {
    /// The durable claim under the citation's digests.
    Durable,
    /// No durable claim exists, but the current anchor pointer still holds
    /// exactly the cited certification and plan: an anchor written before
    /// history was kept.
    CurrentPointer,
}

/// A cited certification that verifies for its environment and the
/// evaluated head.
#[derive(Debug, Clone, PartialEq)]
pub struct VerifiedCitation {
    pub source: CitationSource,
    /// The object it was read from.
    pub key: ObjectKey,
    pub citation: CoverageCitation,
    pub certification: Certification,
}

impl VerifiedCitation {
    /// The `(package, gate, contract)` cells the certification covers.
    pub fn covered_cells(&self) -> &[ContractCell] {
        &self.certification.covered_cells
    }
}

/// Why a cited certification cannot be used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CitationUnverified {
    /// No durable claim exists and no valid anchor pointer is stored.
    Absent,
    /// No durable claim exists and the pointer holds another certification
    /// (or plan) than the cited one; the current one is never substituted.
    Moved { current_certification_sha256: String, current_plan_sha256: String },
    /// The stored bytes do not hash to the cited certification digest.
    DigestMismatch,
    /// The bytes are not a valid certification, are oversized, or the cited
    /// plan's stored bytes do not verify.
    Invalid(String),
    /// The certification does not bind to the environment's policy.
    Binding(Vec<String>),
    /// The certification is not certified with every audit passed.
    NotCertified,
    /// No plan is stored under the cited plan digest.
    PlanMissing,
    /// The cited plan's canonical identity is not the certification's
    /// `plan_identity`.
    PlanMismatch,
    /// The evaluated head does not descend from the certified head.
    NotAncestor { certified: ObjectId },
    /// Git cannot tell whether the evaluated head descends from it.
    AncestryUnknown { certified: ObjectId },
}

/// The answer for one citation. [`Self::Unavailable`] (the store or Git did
/// not answer) is distinct from [`CitationUnverified::Absent`].
#[derive(Debug, Clone, PartialEq)]
pub enum CitedCertification {
    Verified(Box<VerifiedCitation>),
    Unverified(CitationUnverified),
    Unavailable(String),
}

enum Read {
    Found(Vec<u8>),
    Missing,
    Unverified(CitationUnverified),
}

impl EvidenceClient {
    /// The certification `citation` names, verified for `environment` and
    /// for evaluating `head`.
    ///
    /// The durable claim is read first. Its bytes must hash to the cited
    /// digest, parse, bind to the environment's policy, and be certified
    /// with every audit passed; the plan stored under the cited plan digest
    /// must verify and have the certification's `plan_identity`; and the
    /// certified head must be `head` or one of its ancestors. With no
    /// durable claim, the current anchor pointer is used only when it holds
    /// both cited digests.
    pub async fn cited_certification(
        &self,
        citation: &CoverageCitation,
        environment: &EnvironmentPolicy,
        head: &ObjectId,
    ) -> CitedCertification {
        match self.verify_citation(citation, environment, head).await {
            Ok(Ok(verified)) => CitedCertification::Verified(Box::new(verified)),
            Ok(Err(reason)) => CitedCertification::Unverified(reason),
            Err(error) => CitedCertification::Unavailable(error.to_string()),
        }
    }

    async fn verify_citation(
        &self,
        citation: &CoverageCitation,
        environment: &EnvironmentPolicy,
        head: &ObjectId,
    ) -> Result<Result<VerifiedCitation, CitationUnverified>, EvidenceError> {
        if citation.environment != environment.name {
            return Ok(Err(CitationUnverified::Binding(vec![format!(
                "the citation is for {}, not {}",
                citation.environment, environment.name
            )])));
        }
        let store = self.services.store.as_ref();
        let keys = Keys::new(&self.context);
        let durable =
            keys.anchor_certification(&citation.environment, &citation.certification_sha256, &citation.plan_sha256)?;
        let (source, key, bytes) = match read_bounded(store, &durable).await? {
            Read::Found(bytes) => (CitationSource::Durable, durable, bytes),
            Read::Unverified(reason) => return Ok(Err(reason)),
            Read::Missing => {
                let pointer = keys.anchor(&citation.environment)?;
                match read_stored(store, &pointer).await? {
                    None | Some((_, _, Err(_))) => return Ok(Err(CitationUnverified::Absent)),
                    Some((_, _, Ok(envelope))) => {
                        if envelope.certification_sha256 != citation.certification_sha256
                            || envelope.plan_sha256 != citation.plan_sha256
                        {
                            return Ok(Err(CitationUnverified::Moved {
                                current_certification_sha256: envelope.certification_sha256,
                                current_plan_sha256: envelope.plan_sha256,
                            }));
                        }
                        (CitationSource::CurrentPointer, pointer, envelope.certification.into_bytes())
                    }
                }
            }
        };
        if biscuit_hash::sha256_hash_bytes(&bytes) != citation.certification_sha256 {
            return Ok(Err(CitationUnverified::DigestMismatch));
        }
        let certification = match Certification::parse(&bytes) {
            Ok(certification) => certification,
            Err(problems) => return Ok(Err(CitationUnverified::Invalid(problems.join("; ")))),
        };
        let problems = binding_problems(&certification, environment);
        if !problems.is_empty() {
            return Ok(Err(CitationUnverified::Binding(problems)));
        }
        if !certification.certified || certification.audits.0 != certification.audits.1 {
            return Ok(Err(CitationUnverified::NotCertified));
        }
        let plan = match get_plan(store, &keys, &citation.plan_sha256).await {
            Ok(Some(plan)) => plan,
            Ok(None) => return Ok(Err(CitationUnverified::PlanMissing)),
            Err(EvidenceError::Integrity(reason) | EvidenceError::Malformed { reason, .. }) => {
                return Ok(Err(CitationUnverified::Invalid(reason)));
            }
            Err(error) => return Err(error),
        };
        match plan_identity(&plan, &citation.plan_sha256) {
            Ok((_, identity)) if identity == certification.plan_identity => {}
            Ok(_) => return Ok(Err(CitationUnverified::PlanMismatch)),
            Err(error) => return Ok(Err(CitationUnverified::Invalid(error.to_string()))),
        }
        let certified = ObjectId(certification.head.clone());
        match self.services.git.is_ancestor(&certified, head).await? {
            Some(true) => {}
            Some(false) => return Ok(Err(CitationUnverified::NotAncestor { certified })),
            None => return Ok(Err(CitationUnverified::AncestryUnknown { certified })),
        }
        Ok(Ok(VerifiedCitation { source, key, citation: citation.clone(), certification }))
    }
}

async fn read_bounded(store: &dyn ObjectStore, key: &ObjectKey) -> Result<Read, EvidenceError> {
    let Some(body) = store.get(key, CONTROL_DOCUMENT_LIMIT as u64).await? else {
        return Ok(Read::Missing);
    };
    match body.bytes().await {
        Ok(bytes) => Ok(Read::Found(bytes)),
        Err(EvidenceError::Malformed { reason, .. }) => Ok(Read::Unverified(CitationUnverified::Invalid(reason))),
        Err(error) => Err(error),
    }
}
