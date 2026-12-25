//! Publication reconciliation (nightly and dispatch recovery) and the
//! read-only distribution proof of one tag. Neither writes a tag or a
//! Release; reconciliation appends publication results only.

use std::collections::BTreeMap;

use crate::canonical::{Json, Object};
use crate::client::EvidenceClient;
use crate::contracts::{ContentRef, Document, ReleaseApproval};
use crate::error::EvidenceError;
use crate::git_inputs::ObjectId;
use crate::keys::{Keys, RepositoryContext};

use super::authorize::{classify, forged, main_tip, read_manifest};
use super::{CandidateState, PublicationRecord, RecordedState, ReleaseRequest, content_json};

/// `distribution_proof` and `release_reconciliation` are output documents
/// of the CLI, version 1 each; nothing stores them.
pub const OUTPUT_DOCUMENT_VERSION: u64 = 1;

/// Where one prepared batch stands after its publication results were
/// recorded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BatchState {
    /// Every tag and Release exists at the authorized head.
    Complete,
    /// At least one tag exists and the batch is not complete: publication
    /// recovers it at its authorized head, whatever main's tip is now.
    Partial,
    /// No tag exists and the authorized head is still main's tip: the batch
    /// is authorized and waits for publication.
    Prepared,
    /// No tag exists and main moved past the authorized head: the batch is
    /// retained and never reassigned; a new version must be released.
    StalePrepared,
    /// The forge shows a tag elsewhere, a draft, or a Release without its tag.
    Conflict,
}

impl BatchState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Complete => "complete",
            Self::Partial => "partial",
            Self::Prepared => "prepared",
            Self::StalePrepared => "stale-prepared-release",
            Self::Conflict => "conflict",
        }
    }
}

/// One prepared batch: every member's recorded publication, in batch order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReconciledBatch {
    pub lead_tag: String,
    pub head: ObjectId,
    pub manifest: ContentRef,
    pub state: BatchState,
    pub records: Vec<PublicationRecord>,
}

/// What [`EvidenceClient::reconcile_publication`] found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reconciliation {
    pub main_tip: ObjectId,
    /// Batches the request's candidates belong to, by lead tag.
    pub batches: Vec<ReconciledBatch>,
    /// Candidate tags no prepared manifest names: never authorized.
    pub unprepared: Vec<String>,
}

impl Reconciliation {
    /// Whether nothing needs publication or an operator: every batch is
    /// complete and every candidate was prepared.
    pub fn is_consistent(&self) -> bool {
        self.unprepared.is_empty() && self.batches.iter().all(|batch| batch.state == BatchState::Complete)
    }

    /// The `release_reconciliation` (version 1) output document.
    pub fn to_document(&self, context: &RepositoryContext) -> Json {
        let mut object = Object::new();
        object
            .insert("kind", "release_reconciliation")
            .insert("schema_version", Json::uint(OUTPUT_DOCUMENT_VERSION))
            .insert("repository_id", Json::uint(context.repository_id))
            .insert("consistent", Json::Bool(self.is_consistent()))
            .insert("main_tip", Json::string(&self.main_tip.0))
            .insert(
                "batches",
                Json::Array(
                    self.batches
                        .iter()
                        .map(|batch| {
                            let mut item = Object::new();
                            item.insert("lead_tag", Json::string(&batch.lead_tag))
                                .insert("head", Json::string(&batch.head.0))
                                .insert("manifest", content_json(&batch.manifest))
                                .insert("state", batch.state.as_str())
                                .insert(
                                    "tags",
                                    Json::Array(
                                        batch
                                            .records
                                            .iter()
                                            .map(|record| {
                                                let mut tag = Object::new();
                                                tag.insert("tag", Json::string(&record.tag))
                                                    .insert("state", record.state.as_str())
                                                    .insert("appended", Json::Bool(record.appended))
                                                    .insert(
                                                        "reasons",
                                                        Json::Array(record.reasons.iter().map(|reason| Json::string(reason)).collect()),
                                                    );
                                                Json::Object(tag)
                                            })
                                            .collect(),
                                    ),
                                );
                            Json::Object(item)
                        })
                        .collect(),
                ),
            )
            .insert("unprepared", Json::Array(self.unprepared.iter().map(|tag| Json::string(tag)).collect()));
        Json::Object(object)
    }
}

/// Whether a tag's immutable manifest and the forge prove its Release.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProofState {
    /// The manifest exists and its authorized head is the tag's commit, with
    /// a published Release.
    Proven,
    /// No prepared manifest names the tag: no R2 authorization exists.
    Absent,
    /// The manifest exists, and the tag or its Release does not yet.
    Unpublished,
    /// The forge shows a tag elsewhere, a draft, or a Release without its tag.
    Conflict,
}

impl ProofState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Proven => "proven",
            Self::Absent => "absent",
            Self::Unpublished => "unpublished",
            Self::Conflict => "conflict",
        }
    }
}

/// The `r2-authorization` proof `scripts/ci/distribution.py` consumes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DistributionProof {
    pub tag: String,
    pub state: ProofState,
    /// The authorized head, when a manifest exists.
    pub head: Option<ObjectId>,
    pub manifest: Option<ContentRef>,
    /// Present exactly when [`ProofState::Proven`].
    pub release_id: Option<u64>,
    pub approval: Option<ReleaseApproval>,
    pub reasons: Vec<String>,
}

impl DistributionProof {
    /// The `distribution_proof` (version 1) output document. `proof` is
    /// `null` unless the state is `proven`; then it is serialize-compatible
    /// with `distribution.py`'s `R2Authorization.as_json`.
    pub fn to_document(&self, context: &RepositoryContext) -> Json {
        let mut object = Object::new();
        object
            .insert("kind", "distribution_proof")
            .insert("schema_version", Json::uint(OUTPUT_DOCUMENT_VERSION))
            .insert("repository_id", Json::uint(context.repository_id))
            .insert("tag", Json::string(&self.tag))
            .insert("state", self.state.as_str());
        let proof = match (&self.head, &self.manifest, self.release_id) {
            (Some(head), Some(manifest), Some(release_id)) if self.state == ProofState::Proven => {
                let mut proof = Object::new();
                proof
                    .insert("kind", "r2-authorization")
                    .insert("tag", Json::string(&self.tag))
                    .insert("head", Json::string(&head.0))
                    .insert("manifest", content_json(manifest))
                    .insert("release_id", Json::uint(release_id));
                if let Some(approval) = &self.approval {
                    let mut reviewed = Object::new();
                    reviewed.insert("base", Json::string(&approval.base))
                        .insert("pr", Json::uint(approval.pr))
                        .insert("guard", content_json(&approval.guard));
                    proof.insert("approval", Json::Object(reviewed));
                }
                Json::Object(proof)
            }
            _ => Json::Null,
        };
        object
            .insert("proof", proof)
            .insert("reasons", Json::Array(self.reasons.iter().map(|reason| Json::string(reason)).collect()));
        Json::Object(object)
    }
}

impl EvidenceClient {
    /// Records what the forge shows of every tag of every prepared batch the
    /// request's candidates belong to, and classifies each batch. Writes only
    /// publication results (as [`Self::record_publication`]); it never tags
    /// and never authorizes. The request's plan is validated with it, so a
    /// reconciliation and the authorization it precedes take the same inputs.
    ///
    /// # Errors
    ///
    /// As [`Self::record_publication`]; `Malformed` for a stored manifest
    /// that does not validate; `Unavailable` when the forge reports no main.
    pub async fn reconcile_publication(&self, request: &ReleaseRequest) -> Result<Reconciliation, EvidenceError> {
        request.check_context(&self.context)?;
        let store = self.services.store.as_ref();
        let keys = Keys::new(&self.context);
        let tip = main_tip(&self.services).await?;
        let mut manifests = BTreeMap::new();
        let mut unprepared = Vec::new();
        for candidate in request.candidates() {
            match read_manifest(store, &keys, &self.context, &candidate.tag).await? {
                Some((bytes, manifest)) => {
                    manifests.entry(manifest.lead_tag.clone()).or_insert((bytes, manifest));
                }
                None => unprepared.push(candidate.tag.clone()),
            }
        }
        let mut batches = Vec::with_capacity(manifests.len());
        for (lead_tag, (bytes, manifest)) in manifests {
            let mut records = Vec::with_capacity(manifest.batch.len());
            for member in &manifest.batch {
                records.push(self.record_publication(&member.candidate.tag).await?);
            }
            let head = ObjectId(manifest.head.clone());
            let state = if records.iter().any(|record| record.state == RecordedState::Conflict) {
                BatchState::Conflict
            } else if records.iter().all(|record| record.state == RecordedState::Published) {
                BatchState::Complete
            } else if records.iter().any(|record| record.state != RecordedState::NotPublished) {
                BatchState::Partial
            } else if head == tip {
                BatchState::Prepared
            } else {
                BatchState::StalePrepared
            };
            batches.push(ReconciledBatch { lead_tag, head, manifest: ContentRef::of(&bytes), state, records });
        }
        Ok(Reconciliation { main_tip: tip, batches, unprepared })
    }

    /// Read-only: whether `tag`'s immutable release manifest exists and
    /// validates, and its authorized head is the commit the tag peels to,
    /// with a published Release.
    ///
    /// # Errors
    ///
    /// `InvalidInput` for an empty tag; `Malformed` for a stored manifest
    /// that does not validate or names another repository or tag; the
    /// forge's and the store's own errors.
    pub async fn distribution_proof(&self, tag: &str) -> Result<DistributionProof, EvidenceError> {
        let keys = Keys::new(&self.context);
        let mut proof =
            DistributionProof { tag: tag.to_owned(), state: ProofState::Absent, head: None, manifest: None, release_id: None, approval: None, reasons: Vec::new() };
        let Some((bytes, manifest)) = read_manifest(self.services.store.as_ref(), &keys, &self.context, tag).await? else {
            proof.reasons.push(format!("no-manifest: no prepared release manifest names {tag}"));
            return Ok(proof);
        };
        let head = ObjectId(manifest.head.clone());
        proof.manifest = Some(ContentRef::of(&bytes));
        proof.head = Some(head.clone());
        let facts = forged(&self.services, tag).await?;
        match classify(tag, &facts, &head) {
            Err(reason) => {
                proof.state = ProofState::Conflict;
                proof.reasons.push(reason);
            }
            Ok(CandidateState::Complete) => {
                let release_id = facts.release.as_ref().map(|release| release.id);
                if manifest.approval.is_some() {
                    let store = self.services.store.as_ref();
                    if super::reviewed::selected(store, &keys, &manifest).await?.is_none() {
                        proof.state = ProofState::Conflict;
                        proof.reasons.push("authorization-missing: matching tag has no selected reviewed attempt".into());
                        return Ok(proof);
                    }
                    let result_key = keys.release_result(tag)?;
                    let result = store.get(&result_key, crate::contracts::CONTROL_DOCUMENT_LIMIT as u64).await?;
                    let Some(result) = result else {
                        proof.state = ProofState::Unpublished;
                        proof.reasons.push("publication-unrecorded: the matching Release has no recorded result".into());
                        return Ok(proof);
                    };
                    let result = crate::contracts::PublicationResult::load(&result.bytes().await?)
                        .map_err(|error| error.into_stored_error(&result_key.0))?;
                    if result.repository_id != self.context.repository_id || result.head != manifest.head
                        || result.tag != tag || Some(&result.manifest) != proof.manifest.as_ref()
                        || result.entries.last().is_none_or(|event| event.release_id != release_id)
                    {
                        proof.state = ProofState::Conflict;
                        proof.reasons.push("publication-conflict: recorded Release differs from the selected authorization".into());
                        return Ok(proof);
                    }
                }
                proof.state = ProofState::Proven;
                proof.release_id = release_id;
                proof.approval = manifest.approval;
            }
            Ok(CandidateState::Recover) => {
                proof.state = ProofState::Unpublished;
                proof.reasons.push(format!("release-missing: {tag} points at the authorized head and has no Release"));
            }
            Ok(_) => {
                proof.state = ProofState::Unpublished;
                proof.reasons.push(format!("tag-missing: {tag} does not exist yet"));
            }
        }
        Ok(proof)
    }
}
