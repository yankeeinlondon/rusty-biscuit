//! Coverage anchors: each environment's certified coverage boundary at
//! `rb/anchors/<environment>.json`, read by the planner and advanced after a
//! certified run.
//!
//! An anchor is an [`AnchorEnvelope`]: the run's version-2 (or historical
//! version-1) certification, the content-addressed plan it was decided against, and the
//! evidence that qualified its covered cells. It advances by conditional
//! write only to an equal or descendant head; a missing, invalid, or
//! unreadable anchor, or one the head does not descend from, resolves to
//! full recovery and never to an empty change range. Promotion progress is
//! separate and is never read here. See `evidence-client/docs/anchors.md`.

mod certify;
mod coverage;
mod evaluate;
mod historical;
mod history;

use std::collections::BTreeSet;

use bytes::Bytes;

pub use certify::{
    CERTIFICATION_EVENTS, COVERAGE_POLICY_VERSION, CertificationArtifact, EnvironmentPolicy, JOBS_MAX_PAGES,
    JOBS_PAGE_SIZE, RunFacts, WORKFLOW_PATH, attempt_jobs, certification_document, certification_document_for,
    certification_name, certify_run, count_audits, legacy_audits_passed, run_jobs,
};
pub use evaluate::{
    AttemptRefusal, AttemptReport, BUILD_STATUS_MEMBER, BuildStatus, EnvironmentOutcome, OUTCOME_KIND,
    OUTCOME_SCHEMA_VERSION, OutcomeKind, ProofCell, SCOPED_EVENT, SLICE_PROOF_MEMBER, SliceProof, ValidatedAttempt,
    build_status_artifact, slice_artifact,
};
pub use historical::{ENVIRONMENTS_PATH, HistoricalAnchor, historical_anchors};
pub use history::{
    CitationSource, CitationUnverified, CitedCertification, CoverageCitation, HistoryInterruption, InterruptionKind,
    VerifiedCitation,
};
pub use coverage::{CellRef, CoverageDelta, CoverageRequest, coverage_delta};

use crate::canonical::{Json, Object, canonical, identity, load_strict};
use crate::client::EvidenceClient;
use crate::contracts::{
    AnchorEnvelope, CONTROL_DOCUMENT_LIMIT, Certification, CitedEvidence, Document, ENVIRONMENTS,
};
use crate::error::EvidenceError;
use crate::git_inputs::ObjectId;
use crate::keys::{CellKey, Keys, Scope};
use crate::qualification::{CellDecision, CellState, PLAN_SIZE_LIMIT, Plan, VerificationRequest};
use crate::retention::reverify_plan;
use crate::storage::plans::{get_plan, put_plan};
use crate::storage::{ETag, ObjectKey, ObjectStore, PutOutcome};

/// Conditional-write rounds one advance may lose before it reports the
/// anchor unavailable.
pub const ANCHOR_ROUNDS: u32 = 5;

/// `schema.ANCHOR_INPUT_SCHEMA_VERSION`: the planner's anchor input.
pub const ANCHOR_INPUT_SCHEMA_VERSION: u64 = 1;

/// Why an environment has no usable anchor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RecoveryReason {
    /// No anchor has been written for the environment.
    Missing,
    /// The anchor exists and does not verify: malformed, another version,
    /// another schedule policy, or its cited plan is absent or different.
    Invalid(String),
    /// The store or Git could not answer.
    Unavailable(String),
    /// The head does not descend from the anchor's head.
    NotAncestor { anchor: ObjectId },
    /// Git cannot tell whether the head descends from the anchor's head.
    AncestryUnknown { anchor: ObjectId },
}

impl RecoveryReason {
    /// The planner's coded reason (`schema.ANCHOR_REASONS`).
    pub fn code(&self) -> &'static str {
        match self {
            Self::Missing => "bootstrap-no-run",
            Self::Invalid(_) => "policy-uncertified",
            Self::Unavailable(_) => "api-failure",
            Self::NotAncestor { .. } | Self::AncestryUnknown { .. } => "no-qualifying-ancestor",
        }
    }
}

/// A verified anchor the head descends from.
#[derive(Debug, Clone, PartialEq)]
pub struct Anchored {
    pub environment: String,
    pub head: ObjectId,
    /// The stored version, for a caller that compares later.
    pub etag: ETag,
    pub envelope: AnchorEnvelope,
    pub certification: Certification,
}

/// One environment's comparison anchor, or full recovery.
#[derive(Debug, Clone, PartialEq)]
pub enum AnchorResolution {
    Anchored(Box<Anchored>),
    /// Plan the canonical full selection: there is no change range.
    FullRecovery { environment: String, reason: RecoveryReason },
}

impl AnchorResolution {
    pub fn environment(&self) -> &str {
        match self {
            Self::Anchored(anchored) => &anchored.environment,
            Self::FullRecovery { environment, .. } => environment,
        }
    }

    /// This environment's entry of the planner's anchor input
    /// (`schema.ANCHOR_INPUT_ENTRY_FIELDS`), the document
    /// `reuse_validation.py nightly-anchors` used to print, plus the stored
    /// envelope's `certification_sha256` and `plan_sha256` in `source` (both
    /// `null` on full recovery). The planner copies them into the plan's
    /// coverage anchor so certification can tell whether the anchor it
    /// inherits from has since moved.
    pub fn anchor_input(&self) -> Json {
        let mut source = Object::new();
        let mut entry = Object::new();
        entry.insert("environment", self.environment());
        match self {
            Self::Anchored(anchored) => {
                source
                    .insert("kind", "nightly-certified")
                    .insert("run_id", Json::uint(anchored.certification.run_id))
                    .insert("head", Json::string(&anchored.head.0))
                    .insert("certification_sha256", Json::string(&anchored.envelope.certification_sha256))
                    .insert("plan_sha256", Json::string(&anchored.envelope.plan_sha256));
                entry
                    .insert("mode", "incremental")
                    .insert("anchor", Json::string(&anchored.head.0))
                    .insert("reason", "certified-ancestor")
                    .insert("source", source)
                    .insert(
                        "covered_cells",
                        Json::Array(anchored.certification.covered_cells.iter().map(stored_contract_json).collect()),
                    );
            }
            Self::FullRecovery { reason, .. } => {
                source
                    .insert("kind", "none")
                    .insert("run_id", Json::Null)
                    .insert("head", Json::Null)
                    .insert("certification_sha256", Json::Null)
                    .insert("plan_sha256", Json::Null);
                entry
                    .insert("mode", "full")
                    .insert("anchor", Json::Null)
                    .insert("reason", reason.code())
                    .insert("source", source)
                    .insert("covered_cells", Json::Null);
            }
        }
        Json::Object(entry)
    }
}

/// A covered cell in the member order `nightly-anchors` printed it: as read
/// back from the canonical (key-sorted) certification, `components` first
/// when a version-2 entry carries them.
fn stored_contract_json(cell: &crate::contracts::ContractCell) -> Json {
    let mut object = Object::new();
    if let Some(components) = &cell.components {
        object.insert("components", certify::components_json(components));
    }
    object
        .insert("contract", Json::string(&cell.contract))
        .insert("gate", Json::string(&cell.gate))
        .insert("package", Json::string(&cell.package));
    Json::Object(object)
}

/// The planner's anchor input document for `resolutions`, in order.
pub fn anchor_input_document(resolutions: &[AnchorResolution]) -> Json {
    let mut document = Object::new();
    document
        .insert("schema_version", Json::uint(ANCHOR_INPUT_SCHEMA_VERSION))
        .insert("anchors", Json::Array(resolutions.iter().map(AnchorResolution::anchor_input).collect()));
    Json::Object(document)
}

/// A request to advance one environment's anchor to a finished run's
/// certification.
#[derive(Debug, Clone)]
pub struct AnchorAdvance {
    /// The environment's current table row; its digest must be the
    /// certification's `environments_digest`.
    pub environment: EnvironmentPolicy,
    /// The certification's exact bytes, as the run wrote them.
    pub certification: Vec<u8>,
    /// The resolved plan's bytes; their canonical identity must be the
    /// certification's `plan_identity`.
    pub plan: Vec<u8>,
}

/// Why an advance wrote nothing.
#[derive(Debug, Clone, PartialEq)]
pub enum AdvanceRefusal {
    /// The run is not certified: its gate failed or was canceled, or an
    /// audit did not pass.
    NotCertified(String),
    /// A covered cell the run executed or reused has no qualifying evidence
    /// on main at the head: a partial, failing, or unpublished producer.
    EvidenceNotQualified(Vec<CellDecision>),
    /// The stored anchor's head descends from this head.
    OlderHead { current: ObjectId },
    /// Neither head descends from the other.
    Diverged { current: ObjectId },
    /// Git cannot order the two heads.
    AncestryUnknown { current: ObjectId },
}

/// What an advance did.
#[derive(Debug, Clone, PartialEq)]
pub enum AdvanceOutcome {
    /// No anchor existed; this one was created.
    Created { envelope: AnchorEnvelope, etag: ETag },
    /// The anchor moved forward from `previous`, or replaced an anchor that
    /// did not validate (`previous` is `None`).
    Advanced { previous: Option<ObjectId>, envelope: AnchorEnvelope, etag: ETag },
    /// The anchor already certifies this head; nothing was written. The
    /// stored envelope is returned, even when its certification is another
    /// attempt's.
    Unchanged { envelope: AnchorEnvelope, etag: ETag },
    Refused(AdvanceRefusal),
}

/// An advance's outcome and the durable certifications it could not store.
///
/// `history` never changes `outcome`: a failed history write is a reporting
/// interruption, not a reason to hold the anchor back.
#[derive(Debug, Clone, PartialEq)]
pub struct AdvanceReport {
    pub outcome: AdvanceOutcome,
    /// Empty when every durable certification was stored or already present.
    pub history: Vec<HistoryInterruption>,
}

/// A stored anchor: its version and either the envelope or why it does not
/// load.
type Stored = (ETag, Vec<u8>, Result<AnchorEnvelope, String>);

async fn read_stored(store: &dyn ObjectStore, key: &ObjectKey) -> Result<Option<Stored>, EvidenceError> {
    let Some(body) = store.get(key, CONTROL_DOCUMENT_LIMIT as u64).await? else {
        return Ok(None);
    };
    let etag = body.meta.etag.clone();
    match body.bytes().await {
        Ok(bytes) => {
            let envelope = AnchorEnvelope::load(&bytes).map_err(|error| format!("{} does not validate: {error}", key.0));
            Ok(Some((etag, bytes, envelope)))
        }
        Err(EvidenceError::Malformed { reason, .. }) => Ok(Some((etag, Vec::new(), Err(format!("{} {reason}", key.0))))),
        Err(error) => Err(error),
    }
}

/// Every reason `certification` does not belong to `environment` under the
/// frozen verifier's bindings (`reuse_validation.run_certification`).
fn binding_problems(certification: &Certification, environment: &EnvironmentPolicy) -> Vec<String> {
    let mut problems = Vec::new();
    if certification.environment != environment.name {
        problems.push(format!("it certifies {}, not {}", certification.environment, environment.name));
    }
    if certification.workflow_path != WORKFLOW_PATH {
        problems.push(format!("it names the workflow {}, not {WORKFLOW_PATH}", certification.workflow_path));
    }
    if !CERTIFICATION_EVENTS.contains(&certification.event.as_str()) {
        problems.push(format!(
            "it was written for a {} event, not {}",
            certification.event,
            CERTIFICATION_EVENTS.join(" or ")
        ));
    }
    if certification.environments_digest != environment.digest() {
        problems.push("it was certified under another schedule policy for the environment".to_owned());
    }
    if certification.coverage_policy_version < COVERAGE_POLICY_VERSION {
        problems.push(format!(
            "its coverage policy version {} is below {COVERAGE_POLICY_VERSION}",
            certification.coverage_policy_version
        ));
    }
    problems
}

/// The canonical identity of plan bytes, `schema.identity(schema.canonical(plan))`.
fn plan_identity(bytes: &[u8], source: &str) -> Result<(Json, String), EvidenceError> {
    let value = load_strict(bytes, PLAN_SIZE_LIMIT)
        .map_err(|problem| EvidenceError::InvalidInput(format!("{source}: {problem}")))?;
    let digest = identity(&canonical(&value));
    Ok((value, digest))
}

impl EvidenceClient {
    /// Each environment's anchor for planning `head`, in the order given.
    ///
    /// Never fails for storage, Git, or a bad stored document: each of
    /// those resolves that environment to [`AnchorResolution::FullRecovery`]
    /// with its reason, so nothing narrows scope on a guess.
    ///
    /// # Errors
    ///
    /// `InvalidInput` for a head that is not a full commit ID, an unknown
    /// environment, or one named twice.
    pub async fn resolve_anchors(
        &self,
        head: &ObjectId,
        environments: &[EnvironmentPolicy],
    ) -> Result<Vec<AnchorResolution>, EvidenceError> {
        if head.to_raw().is_none() {
            return Err(EvidenceError::InvalidInput(format!("the head {:?} is not a full commit ID", head.0)));
        }
        let mut seen = BTreeSet::new();
        for environment in environments {
            if !ENVIRONMENTS.contains(&environment.name.as_str()) || !seen.insert(environment.name.as_str()) {
                return Err(EvidenceError::InvalidInput(format!(
                    "the environment {:?} is unknown or named twice",
                    environment.name
                )));
            }
        }
        let mut resolutions = Vec::with_capacity(environments.len());
        for environment in environments {
            let resolution = match self.resolve_anchor(head, environment).await {
                Ok(resolution) => resolution,
                Err(reason) => AnchorResolution::FullRecovery { environment: environment.name.clone(), reason },
            };
            resolutions.push(resolution);
        }
        Ok(resolutions)
    }

    async fn resolve_anchor(
        &self,
        head: &ObjectId,
        environment: &EnvironmentPolicy,
    ) -> Result<AnchorResolution, RecoveryReason> {
        let unavailable = |error: EvidenceError| RecoveryReason::Unavailable(error.to_string());
        let store = self.services.store.as_ref();
        let keys = Keys::new(&self.context);
        let key = keys.anchor(&environment.name).map_err(unavailable)?;
        let (etag, _, envelope) = read_stored(store, &key).await.map_err(unavailable)?.ok_or(RecoveryReason::Missing)?;
        let envelope = envelope.map_err(RecoveryReason::Invalid)?;
        let certification = envelope
            .certification()
            .map_err(|problems| RecoveryReason::Invalid(format!("{}: {}", key.0, problems.join("; "))))?;
        let problems = binding_problems(&certification, environment);
        if envelope.environment != environment.name || !problems.is_empty() {
            return Err(RecoveryReason::Invalid(format!(
                "{}: the certification does not verify: {}",
                key.0,
                problems.join("; ")
            )));
        }
        match get_plan(store, &keys, &envelope.plan_sha256).await {
            Ok(Some(bytes)) => {
                let (_, digest) = plan_identity(&bytes, &envelope.plan_sha256).map_err(|error| RecoveryReason::Invalid(error.to_string()))?;
                if digest != certification.plan_identity {
                    return Err(RecoveryReason::Invalid(format!(
                        "{}: the cited plan is not the plan the certification names",
                        key.0
                    )));
                }
            }
            Ok(None) => return Err(RecoveryReason::Invalid(format!("{}: the cited plan is missing", key.0))),
            Err(EvidenceError::Integrity(reason) | EvidenceError::Malformed { reason, .. }) => {
                return Err(RecoveryReason::Invalid(reason));
            }
            Err(error) => return Err(unavailable(error)),
        }
        let anchor = ObjectId(envelope.head.clone());
        match self.services.git.is_ancestor(&anchor, head).await.map_err(unavailable)? {
            Some(true) => Ok(AnchorResolution::Anchored(Box::new(Anchored {
                environment: environment.name.clone(),
                head: anchor,
                etag,
                envelope,
                certification,
            }))),
            Some(false) => Err(RecoveryReason::NotAncestor { anchor }),
            None => Err(RecoveryReason::AncestryUnknown { anchor }),
        }
    }

    /// Advance one environment's anchor to a finished run's certification.
    ///
    /// Everything is checked before the first write: the certification
    /// validates and binds to the environment's policy, the plan is the one
    /// it names and reproduces it exactly (so a gap or an unplanned cell
    /// cannot be claimed as covered), the head is a commit whose tree is the
    /// certified tree, the run is certified, and every reusable cell it
    /// executed or reused has qualifying evidence on main at the head. The
    /// plan is then stored by content, the certification's exact bytes are
    /// kept as a durable claim, and the envelope written with
    /// `If-None-Match: *` or `If-Match`, only over an anchor whose head is
    /// an ancestor. Before a verified anchor is replaced, its certification
    /// is kept as a durable claim too. A lost race re-reads and decides
    /// again by ancestry. A durable claim that cannot be stored is reported
    /// in [`AdvanceReport::history`] and changes nothing else.
    ///
    /// # Errors
    ///
    /// `InvalidInput` for a certification or plan that is invalid, mismatched,
    /// or not reproducible; `Unavailable` after [`ANCHOR_ROUNDS`] lost races;
    /// evaluation's and the store's own errors.
    pub async fn advance_anchor(&self, request: &AnchorAdvance) -> Result<AdvanceReport, EvidenceError> {
        let invalid = |detail: String| EvidenceError::InvalidInput(detail);
        let certification = Certification::parse(&request.certification)
            .map_err(|problems| invalid(format!("certification: {}", problems.join("; "))))?;
        let problems = binding_problems(&certification, &request.environment);
        if !problems.is_empty() {
            return Err(invalid(format!("certification: {}", problems.join("; "))));
        }
        let (plan_value, digest) = plan_identity(&request.plan, "plan")?;
        if digest != certification.plan_identity {
            return Err(invalid("plan: its identity is not the certification's plan_identity".to_owned()));
        }
        let run = RunFacts {
            run_id: certification.run_id,
            attempt: certification.attempt,
            head: certification.head.clone(),
            tree: certification.tree.clone(),
        };
        let expected = certification_document_for(
            &plan_value,
            &certification.environment,
            &run,
            &certification.event,
            std::slice::from_ref(&request.environment),
            certification.audits,
            certification.certified,
        )?;
        let submitted = load_strict(&request.certification, CONTROL_DOCUMENT_LIMIT)
            .map_err(|problem| invalid(format!("certification: {problem}")))?;
        if canonical(&expected) != canonical(&submitted) {
            return Err(invalid(
                "certification: it is not the certification its plan yields for this run".to_owned(),
            ));
        }
        let head = ObjectId(certification.head.clone());
        match self.services.git.commit_tree(&head).await? {
            Some(tree) if tree.0 == certification.tree => {}
            Some(_) => return Err(invalid(format!("certification: {} does not have the certified tree", head.0))),
            None => return Err(invalid(format!("certification: {} is not a commit in this repository", head.0))),
        }
        if !certification.certified || certification.audits.0 != certification.audits.1 {
            return Ok(unreported(AdvanceOutcome::Refused(AdvanceRefusal::NotCertified(format!(
                "the run's gate did not pass or {} of {} required audits passed",
                certification.audits.1, certification.audits.0
            )))));
        }
        let evidence = match self.cite_evidence(&plan_value, &request.plan, &certification).await? {
            Ok(evidence) => evidence,
            Err(refused) => return Ok(unreported(AdvanceOutcome::Refused(AdvanceRefusal::EvidenceNotQualified(refused)))),
        };

        let store = self.services.store.as_ref();
        let keys = Keys::new(&self.context);
        let plan_sha256 = put_plan(store, &keys, &request.plan).await?;
        let text = String::from_utf8(request.certification.clone())
            .map_err(|_| invalid("certification: it is not UTF-8".to_owned()))?;
        let envelope = AnchorEnvelope {
            environment: certification.environment.clone(),
            head: certification.head.clone(),
            certification_sha256: biscuit_hash::sha256_hash_bytes(text.as_bytes()),
            certification: text,
            plan_sha256,
            evidence,
        };
        let bytes = Bytes::from(envelope.to_canonical().map_err(|error| error.into_input_error("anchor"))?);
        let key = keys.anchor(&envelope.environment)?;
        let mut history = Vec::new();
        let mut preserved = BTreeSet::new();
        let mut keep = async |certification: &[u8], plan_sha256: &str, history: &mut Vec<HistoryInterruption>| {
            // A lost race re-reads the same predecessor; one write each.
            if preserved.insert((biscuit_hash::sha256_hash_bytes(certification), plan_sha256.to_owned()))
                && let Err(interruption) =
                    history::preserve(store, &keys, &envelope.environment, certification, plan_sha256).await
            {
                history.push(interruption);
            }
        };
        keep(&request.certification, &envelope.plan_sha256, &mut history).await;
        // Every acknowledgment below follows a write that cites the plan (the
        // anchor, or at least its durable certification): a sweep may have
        // deleted the bytes as unreferenced after `put_plan`, so they are
        // checked and restored first.
        let cited = async || reverify_plan(store, &keys, &envelope.plan_sha256, &request.plan).await.map(drop);
        for _ in 0..ANCHOR_ROUNDS {
            let current = read_stored(store, &key).await?;
            let (created, previous, written) = match current {
                None => (true, None, store.put_create(&key, bytes.clone()).await),
                Some((etag, _, Err(_))) => (false, None, store.put_match(&key, &etag, bytes.clone()).await),
                Some((etag, _, Ok(current))) => {
                    let current_head = ObjectId(current.head.clone());
                    if current_head == head {
                        cited().await?;
                        return Ok(AdvanceReport { outcome: AdvanceOutcome::Unchanged { envelope: current, etag }, history });
                    }
                    match self.order(&current_head, &head).await? {
                        Some(refusal) => {
                            cited().await?;
                            return Ok(AdvanceReport { outcome: AdvanceOutcome::Refused(refusal), history });
                        }
                        None => {
                            keep(current.certification.as_bytes(), &current.plan_sha256, &mut history).await;
                            (false, Some(current_head), store.put_match(&key, &etag, bytes.clone()).await)
                        }
                    }
                }
            };
            match written {
                Ok(PutOutcome::Written(etag)) => {
                    cited().await?;
                    return Ok(AdvanceReport { outcome: advanced(created, previous, envelope, etag), history });
                }
                Ok(PutOutcome::ConditionFailed) => continue,
                Err(error) => {
                    // An ambiguous response: the write may have committed.
                    match read_stored(store, &key).await {
                        Ok(Some((etag, stored, _))) if stored == bytes => {
                            cited().await?;
                            return Ok(AdvanceReport { outcome: advanced(created, previous, envelope, etag), history });
                        }
                        _ => return Err(error),
                    }
                }
            }
        }
        Err(EvidenceError::Unavailable(format!(
            "{}: the anchor changed during {ANCHOR_ROUNDS} conditional writes",
            key.0
        )))
    }

    /// `None` when `current` is an ancestor of `head`, so the anchor may
    /// advance; otherwise why not.
    async fn order(&self, current: &ObjectId, head: &ObjectId) -> Result<Option<AdvanceRefusal>, EvidenceError> {
        let git = self.services.git.as_ref();
        Ok(match git.is_ancestor(current, head).await? {
            Some(true) => None,
            None => Some(AdvanceRefusal::AncestryUnknown { current: current.clone() }),
            Some(false) => match git.is_ancestor(head, current).await? {
                Some(true) => Some(AdvanceRefusal::OlderHead { current: current.clone() }),
                Some(false) => Some(AdvanceRefusal::Diverged { current: current.clone() }),
                None => Some(AdvanceRefusal::AncestryUnknown { current: current.clone() }),
            },
        })
    }

    /// The qualifying evidence of every reusable covered cell the run
    /// executed or reused, evaluated on main at the certified head, or the
    /// decisions of the cells that do not qualify. A cell the plan marks not
    /// reusable (lint, a check compiling dependents, a cell running
    /// companions) cites none: evidence can never stand in for it, and the
    /// run's audits are its proof.
    async fn cite_evidence(
        &self,
        plan_value: &Json,
        plan_bytes: &[u8],
        certification: &Certification,
    ) -> Result<Result<Vec<CitedEvidence>, Vec<CellDecision>>, EvidenceError> {
        let plan = Plan::from_bytes(plan_bytes, "plan")?;
        let covered: BTreeSet<(&str, &str)> =
            certification.covered_cells.iter().map(|cell| (cell.package.as_str(), cell.gate.as_str())).collect();
        let mut cells = Vec::new();
        for cell in plan_value.as_object().and_then(|root| root.get("cells")).and_then(Json::as_array).into_iter().flatten() {
            let Some(cell) = cell.as_object() else { continue };
            let field = |name: &str| cell.get(name).and_then(Json::as_str);
            let ran = field("state") != Some("accepted-gap")
                && (field("execution") == Some("execute") || field("state") == Some("reused"));
            let (Some(package), Some(gate)) = (field("package"), field("gate")) else { continue };
            if field("environment") != Some(certification.environment.as_str()) || !ran || !covered.contains(&(package, gate)) {
                continue;
            }
            let key = CellKey {
                package: package.to_owned(),
                environment: certification.environment.clone(),
                gate: gate.to_owned(),
            };
            if plan.cell(&key).is_some_and(|planned| planned.reusable) {
                cells.push(key);
            }
        }
        let (cited, refused) = self.durable_passes(plan, &ObjectId(certification.head.clone()), cells).await?;
        Ok(if refused.is_empty() { Ok(cited) } else { Err(refused) })
    }

    /// Each of `cells`' qualifying durable evidence on main at `head` (a
    /// `check` may stand on its package's L1), and the decisions of the cells
    /// that have none. Inbox submissions are never read.
    pub(crate) async fn durable_passes(
        &self,
        plan: Plan,
        head: &ObjectId,
        cells: Vec<CellKey>,
    ) -> Result<(Vec<CitedEvidence>, Vec<CellDecision>), EvidenceError> {
        let request = VerificationRequest::new(self.context.clone(), Scope::Main, head.clone(), plan, cells)?;
        let result = self.evaluate(&request).await?;
        let mut cited = Vec::new();
        let mut refused = Vec::new();
        for decision in result.decisions {
            let l1 = CellKey { gate: "L1".to_owned(), ..decision.cell.clone() };
            let accepted = result
                .accepted_evidence
                .iter()
                .find(|accepted| accepted.cell == decision.cell)
                .or_else(|| result.accepted_evidence.iter().find(|accepted| decision.cell.gate == "check" && accepted.cell == l1));
            match (decision.state, accepted) {
                (CellState::Accepted, Some(accepted)) => cited.push(CitedEvidence {
                    package: decision.cell.package.clone(),
                    gate: decision.cell.gate.clone(),
                    identifier: accepted.identifier.clone(),
                }),
                _ => refused.push(decision),
            }
        }
        cited.sort();
        Ok((cited, refused))
    }
}

fn unreported(outcome: AdvanceOutcome) -> AdvanceReport {
    AdvanceReport { outcome, history: Vec::new() }
}

fn advanced(created: bool, previous: Option<ObjectId>, envelope: AnchorEnvelope, etag: ETag) -> AdvanceOutcome {
    if created {
        AdvanceOutcome::Created { envelope, etag }
    } else {
        AdvanceOutcome::Advanced { previous, envelope, etag }
    }
}
