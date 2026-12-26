//! Release readiness over all four environments, and the immutable
//! authorization that publication consumes.
//!
//! - [`ready`] (`EvidenceClient::release_ready`) is read-only: it decides
//!   every cell of a canonical all-environment release plan from `main/`
//!   records alone, by point lookup, and renders each package and
//!   environment as pass, fail, conflict, missing, gap, or unavailable.
//! - [`authorize`] (`EvidenceClient::authorize_release`) pins the exact
//!   verified record bytes under `releases/<lead tag>/`, rechecks main's tip
//!   and every consulted version, and creates the batch's immutable
//!   `releases/<tag>.json` manifests once. A rerun reconciles what an earlier
//!   run prepared instead of preparing again.
//! - [`EvidenceClient::record_publication`] appends what the forge shows of a
//!   tag to `release-results/<tag>.json`.
//! - [`EvidenceClient::reconcile_publication`] records every tag of the
//!   prepared batches a request names and classifies each batch;
//!   [`EvidenceClient::distribution_proof`] is the read-only proof binary
//!   distribution consumes.
//! - [`comparison::compare`] is the read-only proof that a pull request or
//!   an admitted commit is the release App's recorded draft.
//!
//! See `evidence-client/docs/release.md`.

mod authorize;
pub mod comparison;
mod publication;
mod proposal;
pub use proposal::{DRAFT_BRANCH_PREFIX, ReleaseProposal, is_draft_branch};
mod readiness;
mod reviewed;
mod reconcile;

use std::collections::BTreeMap;

use async_trait::async_trait;

use crate::canonical::{Json, Object, load_strict};
use crate::client::{EvidenceClient, Services};
use crate::contracts::{
    AuthorizedCandidate, ContentRef, Document, ReleaseAuthorization, ReleaseCandidate,
    ReleaseRequestDocument,
};
use crate::error::EvidenceError;
use crate::git_inputs::ObjectId;
use crate::keys::{CellKey, InputDescriptor, RepositoryContext, encode_segment};
use crate::qualification::{ConsultedVersion, PLAN_SIZE_LIMIT, Plan};
use crate::storage::{ETag, ObjectKey};

pub use publication::{
    ManifestCitations, PublicationRecord, PublicationRun, RecordedState, manifest_citations,
};
pub use reconcile::{
    BatchState, DistributionProof, OUTPUT_DOCUMENT_VERSION, ProofState, ReconciledBatch, Reconciliation,
};

/// The only environment a release plan may carry lint cells on.
pub const LINT_ENVIRONMENT: &str = "ubuntu-latest";

/// What to decide or authorize: the head, the publication candidates the
/// inventory reports for it, and the canonical all-environment release plan
/// the planner resolved for them. Nothing is inferred from the current
/// directory.
#[derive(Debug, Clone)]
pub struct ReleaseRequest {
    pub context: RepositoryContext,
    pub main_head: ObjectId,
    approval: Option<reviewed::AcceptedRelease>,
    require_approval: bool,
    /// The candidates' packages, in order: the publication scope. The plan's
    /// other packages are consumers that widen the evidence scope only.
    pub packages: Vec<String>,
    candidates: Vec<ReleaseCandidate>,
    plan: Plan,
    plan_bytes: Vec<u8>,
    /// Plan cells that are capability gaps, with why; none counts for release.
    gaps: BTreeMap<CellKey, String>,
}

impl ReleaseRequest {
    /// # Errors
    ///
    /// [`EvidenceError::InvalidInput`] for a head that is not 40 lowercase
    /// hex digits, an invalid or unsorted candidate list, plan bytes that do
    /// not validate, a malformed `gap` on a plan cell, or a lint cell off
    /// Linux. An empty candidate list is valid: there is nothing to release.
    pub fn new(
        context: RepositoryContext,
        main_head: ObjectId,
        candidates: Vec<ReleaseCandidate>,
        plan_bytes: Vec<u8>,
        plan_source: &str,
    ) -> Result<Self, EvidenceError> {
        if main_head.to_raw().is_none() {
            return Err(EvidenceError::InvalidInput(format!(
                "the head {:?} is not a 40-digit lowercase commit ID",
                main_head.0
            )));
        }
        let document = ReleaseRequestDocument {
            repository_id: context.repository_id,
            head: main_head.0.clone(),
            candidates,
        };
        let problems = document.invariants();
        if !problems.is_empty() {
            return Err(crate::contracts::DocumentError::Invalid(problems).into_input_error("release request"));
        }
        let plan = Plan::from_bytes(&plan_bytes, plan_source)?;
        for planned in plan.cells() {
            if planned.cell.gate == "lint" && planned.cell.environment != LINT_ENVIRONMENT {
                return Err(EvidenceError::InvalidInput(format!(
                    "{plan_source}: the plan has a lint cell for {} on {}; lint runs on {LINT_ENVIRONMENT} only",
                    planned.cell.package, planned.cell.environment
                )));
            }
        }
        let gaps = plan_gaps(&plan_bytes, plan_source)?;
        Ok(Self {
            context,
            main_head,
            approval: None,
            require_approval: false,
            packages: document.candidates.iter().map(|candidate| candidate.package.clone()).collect(),
            candidates: document.candidates,
            plan,
            plan_bytes,
            gaps,
        })
    }

    /// A request from a `release_request` document and plan bytes;
    /// `request_source` and `plan_source` name them in errors.
    ///
    /// # Errors
    ///
    /// As [`Self::new`]; `IncompatibleVersion` for a request document of
    /// another version; `InvalidInput` for one naming another repository.
    pub fn from_documents(
        context: RepositoryContext,
        request: &[u8],
        request_source: &str,
        plan_bytes: Vec<u8>,
        plan_source: &str,
    ) -> Result<Self, EvidenceError> {
        let document = ReleaseRequestDocument::load(request).map_err(|error| error.into_input_error(request_source))?;
        if document.repository_id != context.repository_id {
            return Err(EvidenceError::InvalidInput(format!(
                "{request_source}: /repository_id is {}, and this client serves {} ({})",
                document.repository_id, context.full_name, context.repository_id
            )));
        }
        Self::new(context, ObjectId(document.head), document.candidates, plan_bytes, plan_source)
    }

    /// Require a trusted planner comparison for any batch without a tag.
    pub fn require_review(&mut self, comparison_plan: Option<&[u8]>) -> Result<(), EvidenceError> {
        self.require_approval = true;
        self.approval = comparison_plan.map(|bytes| reviewed::AcceptedRelease::read(self, bytes)).transpose()?;
        Ok(())
    }

    fn evidence_head(&self) -> &ObjectId {
        self.approval.as_ref().map_or(&self.main_head, |approval| &approval.base)
    }

    pub fn candidates(&self) -> &[ReleaseCandidate] {
        &self.candidates
    }

    pub fn plan(&self) -> &Plan {
        &self.plan
    }

    pub fn plan_bytes(&self) -> &[u8] {
        &self.plan_bytes
    }

    /// The plan's capability-gap cells and why each is one.
    pub fn gaps(&self) -> &BTreeMap<CellKey, String> {
        &self.gaps
    }

    fn check_context(&self, context: &RepositoryContext) -> Result<(), EvidenceError> {
        if &self.context == context {
            Ok(())
        } else {
            Err(EvidenceError::InvalidInput(format!(
                "the release request is for {} ({}), and this client serves {} ({})",
                self.context.full_name, self.context.repository_id, context.full_name, context.repository_id
            )))
        }
    }
}

/// Reads each plan cell's `gap` member, which `Plan` does not: a governed or
/// ungoverned capability gap is required coverage that nothing produces.
fn plan_gaps(bytes: &[u8], source: &str) -> Result<BTreeMap<CellKey, String>, EvidenceError> {
    let invalid = |detail: String| EvidenceError::InvalidInput(format!("{source}: invalid-plan: {detail}"));
    let value = load_strict(bytes, PLAN_SIZE_LIMIT).map_err(|problem| invalid(problem.to_string()))?;
    let cells = value
        .as_object()
        .and_then(|root| root.get("cells"))
        .and_then(Json::as_array)
        .ok_or_else(|| invalid("/cells must be a list".to_owned()))?;
    let mut gaps = BTreeMap::new();
    for (index, cell) in cells.iter().enumerate() {
        let Some(object) = cell.as_object() else {
            return Err(invalid(format!("/cells/{index} must be an object")));
        };
        let Some(gap) = object.get("gap") else {
            continue;
        };
        let Some(gap) = gap.as_object() else {
            return Err(invalid(format!("/cells/{index}/gap must be an object")));
        };
        let Some(governed) = gap.get("governed").and_then(Json::as_bool) else {
            return Err(invalid(format!("/cells/{index}/gap/governed must be a boolean")));
        };
        let text = |name: &str| object.get(name).and_then(Json::as_str).map(str::to_owned);
        let (Some(package), Some(environment), Some(gate)) = (text("package"), text("environment"), text("gate")) else {
            return Err(invalid(format!("/cells/{index} must name its package, environment, and gate")));
        };
        let why = match gap.get("reason") {
            None => String::new(),
            Some(reason) => match reason.as_str() {
                Some(reason) => format!(": {reason}"),
                None => return Err(invalid(format!("/cells/{index}/gap/reason must be a string"))),
            },
        };
        let kind = if governed { "an accepted (governed)" } else { "an ungoverned" };
        gaps.insert(
            CellKey { package: package.clone(), environment: environment.clone(), gate: gate.clone() },
            format!(
                "capability-gap: {package}/{environment}/{gate} is {kind} capability gap{why}; a gap does not count for release"
            ),
        );
    }
    Ok(gaps)
}

/// One required cell's readiness state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ReleaseCellState {
    Pass,
    Missing,
    Gap,
    Fail,
    Conflict,
    /// The record could not be read or verified, or storage did not answer.
    Unavailable,
}

impl ReleaseCellState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pass => "pass",
            Self::Missing => "missing",
            Self::Gap => "gap",
            Self::Fail => "fail",
            Self::Conflict => "conflict",
            Self::Unavailable => "unavailable",
        }
    }
}

/// The verified evidence a passing cell rests on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CellEvidence {
    pub observation: String,
    /// The `main/` index the record was read through, and its ETag then.
    pub index: ObjectKey,
    pub index_etag: ETag,
    pub revision: ObjectKey,
    pub record: ContentRef,
    /// Report and proof blobs, sorted by digest.
    pub blobs: Vec<ContentRef>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseCell {
    pub cell: CellKey,
    pub state: ReleaseCellState,
    /// Each begins with its code.
    pub reasons: Vec<String>,
    /// Present exactly when the cell passes.
    pub evidence: Option<CellEvidence>,
}

/// One package's cells on one environment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnvironmentReadiness {
    pub package: String,
    pub environment: String,
    /// The worst state among its cells; `Missing` when it has none.
    pub state: ReleaseCellState,
    pub cells: usize,
    /// A publication package with no required cell here: four-environment
    /// readiness cannot be established.
    pub no_required_cells: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// The release scope is empty.
    NothingToRelease,
    Ready,
    NotReady,
}

impl Verdict {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NothingToRelease => "nothing-to-release",
            Self::Ready => "ready",
            Self::NotReady => "not-ready",
        }
    }
}

/// A record whose exact bytes a passing cell cites, keyed in the report by
/// its index key.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct VerifiedRecord {
    pub(crate) cell: CellKey,
    pub(crate) inputs: InputDescriptor,
    pub(crate) bytes: Vec<u8>,
}

/// Every required cell's state, per package and environment.
#[derive(Debug, Clone, PartialEq)]
pub struct ReadinessReport {
    pub verdict: Verdict,
    pub head: ObjectId,
    /// The head's tree; absent for an empty scope, which reads nothing.
    pub tree: Option<ObjectId>,
    pub plan: ContentRef,
    pub policy_digest: String,
    pub candidates: Vec<ReleaseCandidate>,
    /// In plan order.
    pub cells: Vec<ReleaseCell>,
    /// Packages in name order, each over the four environments.
    pub environments: Vec<EnvironmentReadiness>,
    /// Every index and legacy key read, with the version seen.
    pub consulted: Vec<ConsultedVersion>,
    pub rounds: u32,
    /// Why storage could not answer, when it could not; every evaluated cell
    /// is then unavailable.
    pub unavailable: Option<String>,
    pub(crate) records: BTreeMap<ObjectKey, VerifiedRecord>,
}

impl ReadinessReport {
    pub fn is_ready(&self) -> bool {
        self.verdict == Verdict::Ready
    }

    /// The `release_readiness` (version 1) decision document.
    pub fn to_document(&self, context: &RepositoryContext) -> Json {
        let mut object = header("release_readiness");
        object
            .insert("repository_id", Json::uint(context.repository_id))
            .insert("verdict", self.verdict.as_str())
            .insert("head", Json::string(&self.head.0))
            .insert("plan", content_json(&self.plan))
            .insert("policy_digest", Json::string(&self.policy_digest))
            .insert("rounds", Json::uint(u64::from(self.rounds)))
            .insert("candidates", Json::Array(self.candidates.iter().map(candidate_json).collect()))
            .insert(
                "environments",
                Json::Array(
                    self.environments
                        .iter()
                        .map(|row| {
                            let mut item = Object::new();
                            item.insert("package", Json::string(&row.package))
                                .insert("environment", Json::string(&row.environment))
                                .insert("state", row.state.as_str())
                                .insert("cells", Json::uint(row.cells as u64))
                                .insert("no_required_cells", Json::Bool(row.no_required_cells));
                            Json::Object(item)
                        })
                        .collect(),
                ),
            )
            .insert("cells", Json::Array(self.cells.iter().map(cell_json).collect()))
            .insert(
                "consulted",
                Json::Array(
                    self.consulted
                        .iter()
                        .map(|version| {
                            let mut item = Object::new();
                            item.insert("key", Json::string(&version.key.0));
                            if let Some(etag) = &version.etag {
                                item.insert("etag", Json::string(&etag.0));
                            }
                            Json::Object(item)
                        })
                        .collect(),
                ),
            );
        if let Some(tree) = &self.tree {
            object.insert("tree", Json::string(&tree.0));
        }
        if let Some(why) = &self.unavailable {
            object.insert("unavailable", Json::string(why));
        }
        Json::Object(object)
    }
}

fn header(kind: &str) -> Object {
    let mut object = Object::new();
    let version = crate::contracts::generation(kind).map_or(0, |generation| generation.version);
    object.insert("kind", Json::string(kind)).insert("schema_version", Json::uint(u64::from(version)));
    object
}

fn content_json(content: &ContentRef) -> Json {
    let mut object = Object::new();
    object.insert("sha256", Json::string(&content.sha256)).insert("bytes", Json::uint(content.bytes));
    Json::Object(object)
}

fn candidate_json(candidate: &ReleaseCandidate) -> Json {
    let mut object = Object::new();
    object
        .insert("package", Json::string(&candidate.package))
        .insert("version", Json::string(&candidate.version))
        .insert("tag", Json::string(&candidate.tag));
    if let Some(previous) = &candidate.previous_tag {
        object.insert("previous_tag", Json::string(previous));
    }
    Json::Object(object)
}

fn cell_json(cell: &ReleaseCell) -> Json {
    let mut object = Object::new();
    object
        .insert("package", Json::string(&cell.cell.package))
        .insert("environment", Json::string(&cell.cell.environment))
        .insert("gate", Json::string(&cell.cell.gate))
        .insert("state", cell.state.as_str())
        .insert("reasons", Json::Array(cell.reasons.iter().map(|reason| Json::string(reason)).collect()));
    if let Some(evidence) = &cell.evidence {
        let mut item = Object::new();
        item.insert("observation", Json::string(&evidence.observation))
            .insert("index", Json::string(&evidence.index.0))
            .insert("index_etag", Json::string(&evidence.index_etag.0))
            .insert("record", content_json(&evidence.record))
            .insert("blobs", Json::Array(evidence.blobs.iter().map(content_json).collect()));
        object.insert("evidence", Json::Object(item));
    }
    Json::Object(object)
}

/// How an authorization ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuthorizationOutcome {
    /// Publication may write tags and Releases at the head.
    Authorized(AuthorizationBasis),
    NothingToRelease,
    NotReady,
    /// A batch was prepared at a head that is no longer main's tip, and no
    /// tag of it exists. It stays retained and is never reassigned to
    /// another head; a new version must be released.
    StalePreparedRelease,
    /// Main's tip is not the head; nothing was authorized.
    MainAdvanced,
    /// A forge conflict, a request outside the prepared batch, or a previous
    /// tag that is not an ancestor of the head.
    Refused,
}

/// Why an authorization holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuthorizationBasis {
    /// Pinned and authorized in this call.
    Fresh,
    /// A prepared batch whose consulted versions were all unchanged.
    Rechecked,
    /// A prepared batch whose consulted versions changed, decided ready
    /// again by a fresh evaluation at the same head.
    Reevaluated,
    /// A batch with at least one tag: the authorized head stands without
    /// main's tip being checked.
    Recovery,
}

impl AuthorizationOutcome {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Authorized(_) => "authorized",
            Self::NothingToRelease => "nothing-to-release",
            Self::NotReady => "not-ready",
            Self::StalePreparedRelease => "stale-prepared-release",
            Self::MainAdvanced => "main-advanced",
            Self::Refused => "refused",
        }
    }
}

impl AuthorizationBasis {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Fresh => "fresh",
            Self::Rechecked => "rechecked",
            Self::Reevaluated => "reevaluated",
            Self::Recovery => "recovery",
        }
    }
}

/// A candidate's publication state, as the forge and the bucket show it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CandidateState {
    /// Neither tag nor Release exists.
    New,
    /// The tag points at the head and its Release is missing.
    Recover,
    /// The tag and a published Release exist.
    Complete,
    /// A manifest exists and no tag; not authorized in this call.
    Prepared,
    /// Prepared at a head that is no longer main's tip.
    Stale,
    /// The forge shows something publication must not touch.
    Conflict,
}

impl CandidateState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::New => "new",
            Self::Recover => "recover",
            Self::Complete => "complete",
            Self::Prepared => "prepared",
            Self::Stale => "stale",
            Self::Conflict => "conflict",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CandidatePublication {
    pub candidate: ReleaseCandidate,
    /// The commit the previous tag peeled to when verified as an ancestor.
    pub previous_target: Option<ObjectId>,
    pub state: CandidateState,
}

/// The result of [`authorize`].
#[derive(Debug, Clone, PartialEq)]
pub struct PreparedPublication {
    pub outcome: AuthorizationOutcome,
    /// The head every tag points at: the prepared batch's when one exists.
    pub head: ObjectId,
    pub main_tip: Option<ObjectId>,
    /// The batch's prepared manifest, when one exists.
    pub manifest: Option<ContentRef>,
    /// Sorted by package.
    pub candidates: Vec<CandidatePublication>,
    /// Why publication may not proceed; empty when authorized.
    pub reasons: Vec<String>,
    /// The evaluation this call ran, if it ran one.
    pub readiness: Option<ReadinessReport>,
}

impl PreparedPublication {
    pub fn is_authorized(&self) -> bool {
        matches!(self.outcome, AuthorizationOutcome::Authorized(_))
    }

    /// The `release_authorization` document a publication executor reads.
    pub fn to_document(&self, context: &RepositoryContext) -> ReleaseAuthorization {
        ReleaseAuthorization {
            repository_id: context.repository_id,
            outcome: self.outcome.as_str().to_owned(),
            basis: match self.outcome {
                AuthorizationOutcome::Authorized(basis) => Some(basis.as_str().to_owned()),
                _ => None,
            },
            head: self.head.0.clone(),
            main_tip: self.main_tip.as_ref().map(|tip| tip.0.clone()),
            manifest: self.manifest.clone(),
            candidates: self
                .candidates
                .iter()
                .map(|entry| AuthorizedCandidate {
                    candidate: entry.candidate.clone(),
                    previous_target: entry.previous_target.as_ref().map(|target| target.0.clone()),
                    state: entry.state.as_str().to_owned(),
                })
                .collect(),
            reasons: self.reasons.clone(),
        }
    }
}

/// The external writes of a publication: one candidate's tag and GitHub
/// Release at `head`. Production publication runs in the release workflow's
/// executor, which follows [`EvidenceClient::publish_release`]'s order; this
/// seam lets that order be tested with a fake.
#[async_trait]
pub trait ReleaseExecutor: Send + Sync {
    /// Creates the tag and Release of `candidate` at `head`; with `recover`,
    /// the tag already points at `head` and only the Release is created.
    async fn publish(&self, candidate: &ReleaseCandidate, head: &ObjectId, recover: bool) -> Result<(), EvidenceError>;
}

/// `<segment>/releases/<lead tag>/pins/<sha256>.json`: one page of a batch's
/// pins, beside its record snapshots.
///
/// # Errors
///
/// `InvalidInput` for an empty tag or a digest that is not 64 lowercase hex.
pub fn pin_page_key(context: &RepositoryContext, lead_tag: &str, sha256: &str) -> Result<ObjectKey, EvidenceError> {
    if !(sha256.len() == 64 && sha256.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))) {
        return Err(EvidenceError::InvalidInput(format!("pin page digest must be lowercase hex: {sha256:?}")));
    }
    Ok(ObjectKey(format!(
        "{}/releases/{}/pins/{sha256}.json",
        encode_segment(&context.segment)?,
        encode_segment(lead_tag)?
    )))
}

pub(crate) async fn ready(
    context: &RepositoryContext,
    services: &Services,
    request: &ReleaseRequest,
) -> Result<ReadinessReport, EvidenceError> {
    readiness::ready(context, services, request).await
}

pub(crate) async fn authorize(
    context: &RepositoryContext,
    services: &Services,
    request: &ReleaseRequest,
) -> Result<PreparedPublication, EvidenceError> {
    authorize::authorize(context, services, request).await
}

impl EvidenceClient {
    /// Read the selected prepared manifest for a tag, without mutating storage.
    pub async fn prepared_release(&self, tag: &str) -> Result<Option<crate::contracts::ReleaseManifest>, EvidenceError> {
        let keys = crate::keys::Keys::new(&self.context);
        Ok(authorize::read_manifest(self.services.store.as_ref(), &keys, &self.context, tag).await?
            .map(|(_, manifest)| manifest))
    }

    /// Appends what the forge shows of `tag` (a tag of a prepared batch) to
    /// `release-results/<tag>.json`; a rerun that sees the same state
    /// writes nothing. See `evidence-client/docs/release.md`.
    ///
    /// # Errors
    ///
    /// `InvalidInput` when no prepared manifest names `tag`; `Malformed` or
    /// `Integrity` for a stored result that does not validate or describes
    /// another publication; `Unavailable` when the result kept changing or
    /// the forge or store could not answer.
    pub async fn record_publication(&self, tag: &str) -> Result<PublicationRecord, EvidenceError> {
        publication::record(&self.context, &self.services, tag).await
    }

    /// Authorizes `request` and, only once authorized, publishes each `new`
    /// or `recover` candidate through `executor` and records its result,
    /// rechecking its previous tag's ancestry immediately before its write.
    ///
    /// # Errors
    ///
    /// As [`EvidenceClient::authorize_release`] and
    /// [`Self::record_publication`], and the executor's own error, which
    /// stops the batch.
    pub async fn publish_release(
        &self,
        request: &ReleaseRequest,
        executor: &dyn ReleaseExecutor,
    ) -> Result<PublicationRun, EvidenceError> {
        publication::publish(self, request, executor).await
    }
}
