//! Protected certification of one exact attempt of a scoped `main` request
//! (a push, or a manual re-check), decided environment by environment from
//! what that attempt observed.
//!
//! [`EvidenceClient::validate_attempt`] decides global validity once: the
//! attempt is a completed, uncancelled run of this repository's `ci.yml` on
//! `main`, its admission (`run_records::read_admission`) binds it to a
//! push or re-check and to `main`'s history, and its plan tests the admitted
//! head. Nothing is evaluated or written for an attempt that fails any of
//! these. The workflow's own conclusion is read only for cancellation; the
//! `ci-gate` result is never coverage proof.
//!
//! [`EvidenceClient::certify_attempt`] then evaluates every environment the
//! push event schedules on its own. Every whole-cell obligation of the
//! environment's coverage-anchor row (`required_cells`) needs exactly one
//! classification:
//!
//! - **inherited**: the row inherits it, the environment's current anchor is
//!   still the certification the plan was built on (both digests, run, and
//!   head), that certification covers it under the same contract, and the
//!   row's `inherited_probe` shows no durable qualified failure or conflict
//!   superseding it. A maintenance-bearing cell's contract is its component
//!   map: the anchor must prove every component the row inherits (a legacy
//!   whole-cell digest proves `ordinary` alone), and a planned cell that
//!   inherits some components (`component_coverage`) needs the same bound
//!   anchor for those;
//! - **executed**: the area's attempt-bound result slice proves it whole, its
//!   producer status and every build it consumed are bound successes with
//!   matching digests, and, when evidence may stand in for it, a durable
//!   qualified pass exists;
//! - **reused**: a durable qualified pass exists;
//! - **accepted gap**: the slice accepts the governed gap; it lets the
//!   environment advance and covers nothing.
//!
//! An environment with any unmet obligation is `blocked`; one whose
//! certification is complete advances through
//! [`EvidenceClient::advance_anchor`]. One environment's refusal or write
//! error never stops the next. See `evidence-client/docs/anchors.md`.

use std::collections::{BTreeMap, BTreeSet};

use super::{
    AdvanceOutcome, AdvanceRefusal, AnchorAdvance, AnchorResolution, CertificationArtifact, EnvironmentPolicy,
    RunFacts as CertifiedRun, certification_document_for, certification_name,
};
use crate::canonical::{Json, Object, Problem, canonical, load_strict};
use crate::client::EvidenceClient;
use crate::contracts::{
    CONTROL_DOCUMENT_LIMIT, Certification, Document, DocumentError, ENVIRONMENTS, Fields, GATES, array, one_of,
    string,
};
use crate::error::EvidenceError;
use crate::git_inputs::ObjectId;
use crate::plan_contract::fields::OPEN_WORK_REASON;
use crate::plan_contract::coverage::{ComponentDigests, entry_components, proven_components, read_component_coverage};
use crate::hosted::{self, ArtifactFacts, IngestFailure, RunArtifacts, RunFacts, status_artifact};
use crate::keys::{CellKey, Scope};
use crate::qualification::{PLAN_SIZE_LIMIT, Plan, VerificationRequest};
use crate::run_records::{self, ArtifactBinding, BINDING_MEMBER, BindingExpectation, JobFacts, VerifiedAdmission};

/// The event whose schedule a scoped request plans: both push and re-check
/// are planned as `--event push`.
pub const SCOPED_EVENT: &str = "push";
/// The member of an area slice that certification reads.
pub const SLICE_PROOF_MEMBER: &str = "coverage-proof.json";
/// The member of a build owner's status artifact.
pub const BUILD_STATUS_MEMBER: &str = "build-status.json";
/// The `kind` of the outcome document [`AttemptReport::to_json`] writes.
pub const OUTCOME_KIND: &str = "anchor_certification_outcome";
pub const OUTCOME_SCHEMA_VERSION: u64 = 1;

const DISPOSITIONS: &[&str] =
    &["proven", "proven-narrowed", "failed", "missing", "accepted-gap", "skipped-excused", "nothing-to-run", "unproved"];
const BUILD_RESULTS: &[&str] = &["success", "failure", "cancelled"];

/// The logical name of `area`'s result slice: `ci-results-<slug>`, the slug
/// spelling a nested area's `/` as `--` (`ci_planner::projection::area_slug`).
pub fn slice_artifact(area: &str) -> String {
    format!("ci-results-{}", area.replace('/', "--"))
}

/// The build owner's status artifact for one build record.
pub fn build_status_artifact(package: &str, producer: &str, key: &str) -> String {
    format!("build-status-{package}-{producer}-{key}")
}

// --- the slice proof ---------------------------------------------------------

/// One cell of `coverage-proof.json`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProofCell {
    pub cell: CellKey,
    /// One of the rollup's closed dispositions; only `proven` claims the
    /// whole cell, `proven-narrowed` only a narrowed selection.
    pub disposition: String,
    pub findings: Vec<String>,
}

/// `coverage-proof.json` (`ci_slice_proof` version 1): an area verdict
/// projected per plan cell, written by `ci-rollup` beside the area's result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SliceProof {
    pub cells: Vec<ProofCell>,
    /// Blocking findings no cell owns; any entry invalidates the slice.
    pub global_findings: Vec<String>,
}

fn text_list(value: &Json, pointer: &str) -> Result<Vec<String>, Vec<Problem>> {
    array(value, pointer, string)
}

fn proof_cell(value: &Json, pointer: &str) -> Result<ProofCell, Vec<Problem>> {
    crate::contracts::nested(value, pointer, "slice proof cell", |fields| {
        let package = fields.required("package", string);
        let environment = fields.required("environment", one_of(ENVIRONMENTS));
        let gate = fields.required("gate", one_of(GATES));
        let disposition = fields.required("disposition", one_of(DISPOSITIONS));
        let findings = fields.required("findings", text_list);
        Some(ProofCell {
            cell: CellKey { package: package?, environment: environment?, gate: gate? },
            disposition: disposition?,
            findings: findings?,
        })
    })
}

impl Document for SliceProof {
    const KIND: &'static str = "ci_slice_proof";
    const MAX_BYTES: usize = PLAN_SIZE_LIMIT;

    fn read(fields: &mut Fields<'_>) -> Option<Self> {
        let cells = fields.required("cells", |value, pointer| array(value, pointer, proof_cell));
        let global_findings = fields.required("global_findings", text_list);
        Some(Self { cells: cells?, global_findings: global_findings? })
    }

    fn body(&self) -> Object {
        let cells = self
            .cells
            .iter()
            .map(|cell| {
                let mut object = Object::new();
                object
                    .insert("package", Json::string(&cell.cell.package))
                    .insert("environment", Json::string(&cell.cell.environment))
                    .insert("gate", Json::string(&cell.cell.gate))
                    .insert("disposition", Json::string(&cell.disposition))
                    .insert("findings", Json::Array(cell.findings.iter().map(|code| Json::string(code)).collect()));
                Json::Object(object)
            })
            .collect();
        let mut body = Object::new();
        body.insert("cells", Json::Array(cells)).insert(
            "global_findings",
            Json::Array(self.global_findings.iter().map(|code| Json::string(code)).collect()),
        );
        body
    }

    fn invariants(&self) -> Vec<Problem> {
        let mut seen = BTreeSet::new();
        for (index, cell) in self.cells.iter().enumerate() {
            if !seen.insert(&cell.cell) {
                return vec![Problem::new(
                    "invalid-field",
                    &format!("/cells/{index}"),
                    "invalid-field: repeats a {package, environment, gate} key".to_owned(),
                )];
            }
        }
        Vec::new()
    }
}

impl SliceProof {
    /// Loads `coverage-proof.json`; `source` names it in every error.
    ///
    /// # Errors
    ///
    /// A loader problem (duplicate keys and trailing content included), a
    /// wrong `kind` or version (reported alone), or every field problem,
    /// each located by pointer.
    pub fn parse(bytes: &[u8], source: &str) -> Result<Self, String> {
        Self::load(bytes).map_err(|error| match error {
            DocumentError::Incompatible { .. } => format!("{source}: /schema_version: {error}"),
            DocumentError::Invalid(_) => format!("{source}: {error}"),
        })
    }
}

// --- the build status --------------------------------------------------------

/// The fields of a build owner's `build-status.json` (version 1, which has no
/// `kind`) that certification decides on. Other members are diagnostic and
/// are not read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuildStatus {
    pub package: String,
    pub key: String,
    pub producer: String,
    pub artifact: String,
    /// `success`, `failure`, or `cancelled`.
    pub result: String,
    /// The realized archive digest; `None` when absent or `null`, as on a
    /// status that did not produce an archive.
    pub digest: Option<String>,
}

impl BuildStatus {
    /// Loads `build-status.json` as `scripts/ci/build_status.py` does:
    /// strictly, `schema_version` first, then each required string.
    ///
    /// # Errors
    ///
    /// A located message for invalid JSON, a missing or other version, or a
    /// missing, null, empty, or mistyped required field.
    pub fn parse(bytes: &[u8], source: &str) -> Result<Self, String> {
        let value = load_strict(bytes, CONTROL_DOCUMENT_LIMIT).map_err(|problem| format!("{source}: {problem}"))?;
        let object = value.as_object().ok_or_else(|| format!("{source}: (document): must be an object"))?;
        match object.get("schema_version") {
            None => return Err(format!("{source}: /schema_version: is required")),
            Some(version) if version.as_u64() == Some(1) => {}
            Some(version) => {
                return Err(format!("{source}: /schema_version: is {}, this reader reads 1", canonical(version)));
            }
        }
        let mut problems = Vec::new();
        let mut text = |name: &str| match object.get(name) {
            None => {
                problems.push(format!("/{name}: is required"));
                String::new()
            }
            Some(Json::Null) => {
                problems.push(format!("/{name}: is null"));
                String::new()
            }
            Some(value) => match value.as_str() {
                Some(found) if !found.is_empty() => found.to_owned(),
                _ => {
                    problems.push(format!("/{name}: must be a non-empty string, not {}", canonical(value)));
                    String::new()
                }
            },
        };
        let status = Self {
            package: text("package"),
            key: text("key"),
            producer: text("producer"),
            artifact: text("artifact"),
            result: text("result"),
            digest: None,
        };
        let _ = text("stage");
        let digest = match object.get("digest") {
            None | Some(Json::Null) => None,
            Some(value) => match value.as_str() {
                Some(found) if !found.is_empty() => Some(found.to_owned()),
                _ => {
                    problems.push(format!("/digest: must be null or a non-empty string, not {}", canonical(value)));
                    None
                }
            },
        };
        if !status.result.is_empty() && !BUILD_RESULTS.contains(&status.result.as_str()) {
            problems.push(format!("/result: is {:?}, expected one of {BUILD_RESULTS:?}", status.result));
        }
        if problems.is_empty() { Ok(Self { digest, ..status }) } else { Err(format!("{source}: {}", problems.join("; "))) }
    }
}

/// A producer's `status.json`, as far as certification reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
struct ProducerStatus {
    result: String,
    /// `(key, producer, digest)` of the build the cell executed.
    build: Option<(String, String, String)>,
}

fn producer_status(bytes: &[u8], source: &str, cell: &CellKey) -> Result<ProducerStatus, String> {
    let value = load_strict(bytes, CONTROL_DOCUMENT_LIMIT).map_err(|problem| format!("{source}: {problem}"))?;
    let object = value.as_object().ok_or_else(|| format!("{source}: (document): must be an object"))?;
    let text = |object: &Object, pointer: &str, name: &str| -> Result<String, String> {
        match object.get(name).and_then(Json::as_str) {
            Some(found) if !found.is_empty() => Ok(found.to_owned()),
            _ => Err(format!("{source}: {pointer}/{name}: must be a non-empty string")),
        }
    };
    let package = text(object, "", "package")?;
    let job = text(object, "", "job")?;
    if package != cell.package || job != cell.gate {
        return Err(format!("{source}: names {package} {job}, not the cell {}/{}", cell.package, cell.gate));
    }
    if text(object, "", "environment")? != cell.environment {
        return Err(format!("{source}: /environment: is not {}", cell.environment));
    }
    let build = match object.get("build") {
        None => None,
        Some(Json::Object(build)) => Some((
            text(build, "/build", "key")?,
            text(build, "/build", "producer")?,
            text(build, "/build", "digest")?,
        )),
        Some(_) => return Err(format!("{source}: /build: must be an object")),
    };
    Ok(ProducerStatus { result: text(object, "", "result")?, build })
}

// --- outcomes ------------------------------------------------------------------

/// Why an attempt is not a validated scoped request. Nothing is evaluated or
/// written for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AttemptRefusal {
    /// The attempt is not one certification may read: not completed,
    /// canceled, another workflow, repository, or branch, unadmitted, not a
    /// push or re-check, its plan or admission missing or not bound.
    Refused(String),
    /// GitHub, Git, or the store could not answer.
    Unavailable(String),
}

impl AttemptRefusal {
    pub fn reason(&self) -> &str {
        match self {
            Self::Refused(reason) | Self::Unavailable(reason) => reason,
        }
    }

    fn of(failure: IngestFailure) -> Self {
        match failure {
            IngestFailure::Refused(reason) => Self::Refused(reason),
            IngestFailure::Unlisted(reason) => Self::Unavailable(reason),
            IngestFailure::Git(error) => Self::Unavailable(error.to_string()),
        }
    }
}

/// What happened to one environment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutcomeKind {
    Created,
    Advanced,
    /// The anchor already certifies the admitted head; nothing was written.
    Unchanged,
    /// The certification was complete and the advance refused it (an older
    /// or diverged head, or evidence that no longer qualifies).
    Refused,
    /// An obligation is unmet; nothing was written.
    Blocked,
    /// Evaluation or the anchor write failed; the anchor may be unchanged.
    Error,
}

impl OutcomeKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Created => "created",
            Self::Advanced => "advanced",
            Self::Unchanged => "unchanged",
            Self::Refused => "refused",
            Self::Blocked => "blocked",
            Self::Error => "error",
        }
    }
}

/// One environment's outcome.
#[derive(Debug, Clone)]
pub struct EnvironmentOutcome {
    pub environment: String,
    pub outcome: OutcomeKind,
    /// Every reason behind a non-advancing outcome, each located by cell,
    /// artifact, or field. An advancing outcome lists only the durable
    /// certifications its advance could not store, which do not change it.
    pub reasons: Vec<String>,
    /// `(package, gate)` cells the certification covers.
    pub covered_cells: Vec<(String, String)>,
    /// `(package, gate)` cells whose obligation is unmet.
    pub blocked_cells: Vec<(String, String)>,
    /// The certification, when one could be built (`certified` false for a
    /// blocked environment).
    pub certification: Option<CertificationArtifact>,
}

impl EnvironmentOutcome {
    fn new(environment: &str, outcome: OutcomeKind, reasons: Vec<String>) -> Self {
        Self {
            environment: environment.to_owned(),
            outcome,
            reasons,
            covered_cells: Vec::new(),
            blocked_cells: Vec::new(),
            certification: None,
        }
    }
}

/// The result of one certification run over an attempt.
#[derive(Debug, Clone)]
pub struct AttemptReport {
    pub run_id: u64,
    pub attempt: u64,
    pub admitted_head: Option<String>,
    /// Whether the attempt is a validated scoped request (push or re-check).
    /// The release caller is admitted on this alone, even when every
    /// environment was refused.
    pub scoped_request: bool,
    /// Why the attempt is not a validated scoped request.
    pub reasons: Vec<String>,
    /// One entry per scheduled environment, in table order; empty for a
    /// refused attempt.
    pub environments: Vec<EnvironmentOutcome>,
}

fn pairs(cells: &[(String, String)]) -> Json {
    Json::Array(
        cells
            .iter()
            .map(|(package, gate)| {
                let mut object = Object::new();
                object.insert("package", Json::string(package)).insert("gate", Json::string(gate));
                Json::Object(object)
            })
            .collect(),
    )
}

impl AttemptReport {
    /// The report of an attempt refused before any environment was read.
    pub fn refused(run_id: u64, attempt: u64, refusal: &AttemptRefusal) -> Self {
        Self {
            run_id,
            attempt,
            admitted_head: None,
            scoped_request: false,
            reasons: vec![refusal.reason().to_owned()],
            environments: Vec::new(),
        }
    }

    /// Whether any environment ended in [`OutcomeKind::Error`].
    pub fn errored(&self) -> bool {
        self.environments.iter().any(|environment| environment.outcome == OutcomeKind::Error)
    }

    /// `outcome.json`.
    pub fn to_json(&self) -> Json {
        let environments = self
            .environments
            .iter()
            .map(|environment| {
                let mut object = Object::new();
                object
                    .insert("environment", Json::string(&environment.environment))
                    .insert("outcome", environment.outcome.as_str())
                    .insert("reasons", Json::Array(environment.reasons.iter().map(|reason| Json::string(reason)).collect()))
                    .insert("covered_cells", pairs(&environment.covered_cells))
                    .insert("blocked_cells", pairs(&environment.blocked_cells))
                    .insert(
                        "certification",
                        environment.certification.as_ref().map_or(Json::Null, |artifact| Json::string(&artifact.name)),
                    );
                Json::Object(object)
            })
            .collect();
        let mut document = Object::new();
        document
            .insert("kind", OUTCOME_KIND)
            .insert("schema_version", Json::uint(OUTCOME_SCHEMA_VERSION))
            .insert("run_id", Json::uint(self.run_id))
            .insert("attempt", Json::uint(self.attempt))
            .insert("admitted_head", self.admitted_head.as_deref().map_or(Json::Null, Json::string))
            .insert("scoped_request", Json::Bool(self.scoped_request))
            .insert("reasons", Json::Array(self.reasons.iter().map(|reason| Json::string(reason)).collect()))
            .insert("environments", Json::Array(environments));
        Json::Object(document)
    }
}

// --- the validated attempt ------------------------------------------------------

/// An attempt that passed every global check.
#[derive(Debug, Clone)]
pub struct ValidatedAttempt {
    /// GitHub's facts of the attempt.
    pub run: RunFacts,
    pub admission: VerifiedAdmission,
    /// The admitted head the plan tests.
    pub head: ObjectId,
    pub tree: ObjectId,
    plan_value: Json,
    /// The canonical plan bytes anchors store.
    plan_bytes: Vec<u8>,
    /// SHA-256 of the plan member as uploaded, which bindings name.
    plan_sha256: String,
    listing: Vec<ArtifactFacts>,
    jobs: Vec<JobFacts>,
}

impl ValidatedAttempt {
    pub fn plan_bytes(&self) -> &[u8] {
        &self.plan_bytes
    }
}

/// `conclusion` of an attempt document: present, and `null` or a string.
fn conclusion(value: &Json, source: &str) -> Result<Option<String>, AttemptRefusal> {
    let refuse = |detail: &str| AttemptRefusal::Refused(format!("GitHub {source}: /conclusion {detail}"));
    match value.as_object().and_then(|run| run.get("conclusion")) {
        None => Err(refuse("is absent")),
        Some(Json::Null) => Ok(None),
        Some(found) => found.as_str().map(|text| Some(text.to_owned())).ok_or_else(|| refuse("must be null or a string")),
    }
}

// --- one environment's coverage-anchor row ---------------------------------------

type Pair = (String, String);

struct Row<'a> {
    mode: String,
    anchor: Option<String>,
    source: &'a Object,
    required: BTreeMap<Pair, String>,
    /// The component maps of the row's maintenance-bearing required cells.
    components: BTreeMap<Pair, ComponentDigests>,
    inherited: BTreeSet<Pair>,
    /// Components a planned cell inherits from the anchor, by cell: the
    /// cell runs the rest.
    partial: BTreeMap<Pair, ComponentDigests>,
    /// `None` when the row carries no `inherited_probe` (a historical plan).
    probe: Option<&'a Json>,
}

fn located(environment: &str, detail: impl std::fmt::Display) -> String {
    format!("coverage_anchors[{environment}]: {detail}")
}

fn pair_of(object: &Object, pointer: &str) -> Result<Pair, String> {
    let field = |name: &str| object.get(name).and_then(Json::as_str).filter(|text| !text.is_empty());
    match (field("package"), field("gate")) {
        (Some(package), Some(gate)) if GATES.contains(&gate) => Ok((package.to_owned(), gate.to_owned())),
        _ => Err(format!("{pointer} must name a package and a known gate")),
    }
}

pub(super) fn objects<'a>(value: Option<&'a Json>, pointer: &str) -> Result<Vec<&'a Object>, String> {
    let items = value.and_then(Json::as_array).ok_or_else(|| format!("{pointer} must be a list"))?;
    items
        .iter()
        .enumerate()
        .map(|(index, item)| item.as_object().ok_or_else(|| format!("{pointer}/{index} must be an object")))
        .collect()
}

fn read_row<'a>(row: &'a Object, environment: &str) -> Result<Row<'a>, String> {
    let fail = |detail: String| located(environment, detail);
    let mode = row.get("mode").and_then(Json::as_str).ok_or_else(|| fail("/mode must be a string".to_owned()))?;
    let anchor = match row.get("anchor") {
        Some(Json::Null) => None,
        Some(value) => Some(value.as_str().ok_or_else(|| fail("/anchor must be null or a commit".to_owned()))?.to_owned()),
        None => return Err(fail("/anchor is absent".to_owned())),
    };
    let source = row.get("source").and_then(Json::as_object).ok_or_else(|| fail("/source must be an object".to_owned()))?;
    let mut required = BTreeMap::new();
    let mut components = BTreeMap::new();
    for (index, cell) in objects(row.get("required_cells"), "/required_cells").map_err(fail)?.into_iter().enumerate() {
        let pointer = format!("/required_cells/{index}");
        let key = pair_of(cell, &pointer).map_err(fail)?;
        let contract = cell
            .get("contract")
            .and_then(Json::as_str)
            .filter(|text| !text.is_empty())
            .ok_or_else(|| fail(format!("{pointer}/contract must be a non-empty string")))?;
        if let Some(map) = entry_components(&pointer, cell).map_err(fail)? {
            components.insert(key.clone(), map);
        }
        if required.insert(key, contract.to_owned()).is_some() {
            return Err(fail(format!("{pointer} repeats a required cell")));
        }
    }
    let mut inherited = BTreeSet::new();
    for (index, cell) in objects(row.get("inherited_cells"), "/inherited_cells").map_err(fail)?.into_iter().enumerate() {
        let pointer = format!("/inherited_cells/{index}");
        if !inherited.insert(pair_of(cell, &pointer).map_err(fail)?) {
            return Err(fail(format!("{pointer} repeats an inherited cell")));
        }
    }
    let probe = match row.get("inherited_probe") {
        None => None,
        Some(Json::Null) => return Err(fail("/inherited_probe is null; a plan that has no probe omits it".to_owned())),
        Some(value) => Some(value),
    };
    let coverage = read_component_coverage("/component_coverage", row.get("component_coverage"), &components).map_err(fail)?;
    let partial = coverage
        .into_iter()
        .filter(|(key, entry)| !inherited.contains(key) && !entry.inherited.is_empty())
        .map(|(key, entry)| (key, entry.inherited))
        .collect();
    Ok(Row { mode: mode.to_owned(), anchor, source, required, components, inherited, partial, probe })
}

/// A source digest: `None` when absent (a historical plan) or `null`.
pub(super) fn source_digest(source: &Object, name: &str) -> Result<Option<String>, String> {
    match source.get(name) {
        None | Some(Json::Null) => Ok(None),
        Some(value) => match value.as_str() {
            Some(text) if text.len() == 64 && text.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f')) => {
                Ok(Some(text.to_owned()))
            }
            _ => Err(format!("/source/{name} must be null or 64 lowercase hex digits, not {}", canonical(value))),
        },
    }
}

/// The probe plan of a row's `inherited_probe`, and its cell keys.
fn probe_plan(probe: &Json, head: &ObjectId, environment: &str) -> Result<(Plan, Vec<CellKey>), String> {
    let object = probe.as_object().ok_or_else(|| "/inherited_probe must be an object".to_owned())?;
    let names: BTreeSet<String> = object.iter().map(|(name, _)| name.to_string_lossy()).collect();
    if names != BTreeSet::from(["builds", "cells", "packages"].map(str::to_owned)) {
        return Err("/inherited_probe must hold exactly packages, cells, and builds".to_owned());
    }
    let mut plan = Object::new();
    plan.insert("schema_version", Json::uint(u64::from(crate::contracts::RESOLVED_PLAN_SCHEMA_VERSION)))
        .insert("head", Json::string(&head.0));
    for name in ["packages", "cells", "builds"] {
        plan.insert(name, object.get(name).cloned().unwrap_or(Json::Null));
    }
    let plan = Plan::from_value(&Json::Object(plan), "/inherited_probe").map_err(|error| error.to_string())?;
    let keys: Vec<CellKey> = plan.cells().iter().map(|planned| planned.cell.clone()).collect();
    if let Some(other) = keys.iter().find(|key| key.environment != environment) {
        return Err(format!("/inherited_probe holds a cell of {}, not {environment}", other.environment));
    }
    Ok((plan, keys))
}

// --- artifacts ---------------------------------------------------------------------

type Members = BTreeMap<String, Vec<u8>>;

/// Downloads and binds an attempt's artifacts, each logical artifact once.
struct Artifacts<'a> {
    source: &'a dyn RunArtifacts,
    attempt: &'a ValidatedAttempt,
    cache: BTreeMap<String, Result<Members, String>>,
}

impl Artifacts<'_> {
    /// The members of the one artifact standing for `logical` in this
    /// attempt: among the listed `candidates` (with the attempt each name
    /// carries, if any), the one whose binding names this run, admitted head,
    /// exact plan bytes, and `logical`, lists its members exactly, and names
    /// a producer job of the exact-attempt listing whose `run_attempt` is the
    /// binding's `source_attempt`. A binding naming no job is accepted only
    /// from the attempt being certified. None, or more than one, is
    /// unavailable: an earlier attempt's upload never stands in for a job
    /// that ran again.
    async fn bound(&mut self, logical: &str, area: Option<&str>, member_limit: usize) -> Result<Members, String> {
        if let Some(found) = self.cache.get(logical) {
            return found.clone();
        }
        let found = self.select(logical, area, member_limit).await;
        self.cache.insert(logical.to_owned(), found.clone());
        found
    }

    async fn select(&self, logical: &str, area: Option<&str>, member_limit: usize) -> Result<Members, String> {
        let attempt = self.attempt;
        let candidates: Vec<(&ArtifactFacts, Option<u64>)> = attempt
            .listing
            .iter()
            .filter_map(|artifact| {
                if area.is_some() {
                    run_records::uploaded_by(&artifact.name, logical).map(|k| (artifact, Some(k)))
                } else {
                    (artifact.name == logical).then_some((artifact, None))
                }
            })
            .collect();
        if candidates.is_empty() {
            return Err(format!("{logical}: the run lists no such artifact"));
        }
        let mut accepted = Vec::new();
        let mut reasons = Vec::new();
        // An area slice is attempt-named; when this attempt uploaded none, say
        // so beside why each older upload was refused.
        let current = attempt.run.attempt;
        if area.is_some() && !candidates.iter().any(|(_, named)| *named == Some(current)) {
            reasons.push(format!("{} is not listed", run_records::attempt_artifact(logical, current)));
        }
        for (artifact, named_attempt) in candidates {
            match self.check(artifact, named_attempt, logical, area, member_limit).await {
                Ok(members) => accepted.push((artifact.name.clone(), members)),
                Err(reason) => reasons.push(reason),
            }
        }
        match accepted.len() {
            1 => Ok(accepted.remove(0).1),
            0 => Err(format!("{logical}: no listed artifact is bound to this attempt: {}", reasons.join("; "))),
            _ => Err(format!(
                "{logical}: more than one listed artifact is bound to this attempt ({}); it is ambiguous",
                accepted.iter().map(|(name, _)| name.as_str()).collect::<Vec<_>>().join(", ")
            )),
        }
    }

    async fn check(
        &self,
        artifact: &ArtifactFacts,
        named_attempt: Option<u64>,
        logical: &str,
        area: Option<&str>,
        member_limit: usize,
    ) -> Result<Members, String> {
        let attempt = self.attempt;
        let name = &artifact.name;
        if artifact.expired {
            return Err(format!("{name} has expired"));
        }
        let members = hosted::artifact_members(self.source, artifact, member_limit).await?;
        let binding_bytes = members.get(BINDING_MEMBER).ok_or_else(|| format!("{name}: holds no {BINDING_MEMBER}"))?;
        let binding = ArtifactBinding::parse(binding_bytes, &format!("{name}/{BINDING_MEMBER}"))?;
        let source_attempt = named_attempt.unwrap_or(binding.source_attempt);
        let expected = BindingExpectation {
            run_id: attempt.run.id,
            source_attempt,
            admitted_head: &attempt.head.0,
            plan_sha256: &attempt.plan_sha256,
            artifact: logical,
        };
        run_records::bound_members(&members, name, &expected)?;
        if source_attempt > attempt.run.attempt {
            return Err(format!("{name}: was uploaded by attempt {source_attempt}, after attempt {}", attempt.run.attempt));
        }
        if let Some(area) = area
            && binding.area.as_deref() != Some(area)
        {
            return Err(format!("{name}/{BINDING_MEMBER}: /area is {:?}, not {area:?}", binding.area));
        }
        run_records::bound_producer(&binding, source_attempt, &attempt.jobs, attempt.run.attempt, name)?;
        Ok(members)
    }
}

// --- one environment's evaluation ------------------------------------------------

/// One planned cell of the environment, as certification reads it.
struct PlanCell<'a> {
    key: CellKey,
    area: String,
    state: &'a str,
    execution: &'a str,
    narrowed: bool,
    build: Option<String>,
    reusable: bool,
}

fn plan_cells<'a>(root: &'a Object, plan: &Plan, environment: &str) -> Result<BTreeMap<Pair, PlanCell<'a>>, String> {
    let mut cells = BTreeMap::new();
    for (index, cell) in objects(root.get("cells"), "/cells")?.into_iter().enumerate() {
        let pointer = format!("/cells/{index}");
        if cell.get("environment").and_then(Json::as_str) != Some(environment) {
            continue;
        }
        let text = |name: &str| {
            cell.get(name)
                .and_then(Json::as_str)
                .filter(|text| !text.is_empty())
                .ok_or_else(|| format!("{pointer}/{name} must be a non-empty string"))
        };
        let (package, gate) = pair_of(cell, &pointer)?;
        let key = CellKey { package: package.clone(), environment: environment.to_owned(), gate: gate.clone() };
        let planned = plan.cell(&key).ok_or_else(|| format!("{pointer} is not a validated plan cell"))?;
        let entry = PlanCell {
            area: text("area")?.to_owned(),
            state: text("state")?,
            execution: text("execution")?,
            narrowed: planned.test_filter.is_some(),
            build: planned.build.clone(),
            reusable: planned.reusable,
            key,
        };
        cells.insert((package, gate), entry);
    }
    Ok(cells)
}

/// The decision about one environment before anything is written.
#[derive(Default)]
struct Judgment {
    reasons: Vec<String>,
    blocked: BTreeSet<Pair>,
    /// Cells needing a durable qualified pass.
    durable: Vec<CellKey>,
    /// Areas whose slice this environment requires, and those whose slice
    /// rows were all valid.
    required_areas: BTreeSet<String>,
    failed_areas: BTreeSet<String>,
}

impl Judgment {
    fn block(&mut self, cell: &Pair, reason: String) {
        self.blocked.insert(cell.clone());
        self.reasons.push(format!("{}/{}: {reason}", cell.0, cell.1));
    }
}

impl EvidenceClient {
    /// Global validity of attempt `attempt` of run `run_id`, read from
    /// GitHub through `source`. Every check precedes any evaluation.
    ///
    /// # Errors
    ///
    /// [`AttemptRefusal::Refused`] for an attempt that is not completed, was
    /// canceled, is not a same-repository `main` run of `ci.yml`, carries no
    /// admission that binds to it as a push or re-check, has no plan, or
    /// whose plan does not test the admitted head on `main`'s history;
    /// [`AttemptRefusal::Unavailable`] when GitHub or Git cannot answer.
    pub async fn validate_attempt(
        &self,
        source: &dyn RunArtifacts,
        run_id: u64,
        attempt: u64,
    ) -> Result<ValidatedAttempt, AttemptRefusal> {
        let label = format!("/actions/runs/{run_id}/attempts/{attempt}");
        let refuse = |reason: String| AttemptRefusal::Refused(format!("run {run_id} attempt {attempt}: {reason}"));
        let document = source
            .run(run_id, Some(attempt))
            .await
            .map_err(|error| AttemptRefusal::Unavailable(format!("{label}: {error}")))?;
        let run = RunFacts::parse(&document, &label).map_err(refuse)?;
        if run.id != run_id || run.attempt != attempt {
            return Err(refuse(format!("GitHub answered run {} attempt {}", run.id, run.attempt)));
        }
        if run.status != "completed" {
            return Err(refuse(format!("is {}, not completed", run.status)));
        }
        match conclusion(&document, &label)?.as_deref() {
            Some("cancelled") => return Err(refuse("was canceled; a canceled attempt never advances an anchor".to_owned())),
            None => return Err(refuse("is completed without a conclusion".to_owned())),
            Some(_) => {}
        }
        let git = self.services.git.as_ref();
        let collected = hosted::collect_run(source, &self.context, git, run_id, Some(attempt)).await.map_err(AttemptRefusal::of)?;
        if collected.scope != Scope::Main {
            return Err(refuse("is not a run of main".to_owned()));
        }
        let (Some(plan_value), Some(plan_bytes), Some(member)) = (
            collected.plan_bytes.as_deref().map(|bytes| load_strict(bytes, PLAN_SIZE_LIMIT)),
            collected.plan_bytes.clone(),
            collected.plan_member.as_deref(),
        ) else {
            let why = if collected.rejected.is_empty() { "no plan was uploaded".to_owned() } else { collected.rejected.join("; ") };
            return Err(refuse(format!("its plan is unavailable: {why}")));
        };
        let plan_value = plan_value.map_err(|problem| refuse(format!("its plan does not load: {problem}")))?;
        let admission =
            run_records::read_admission(source, git, &self.context, run_id, attempt, Some(&collected.head))
                .await
                .map_err(AttemptRefusal::of)?;
        if admission.admission.admitted_head != collected.head {
            return Err(refuse(format!(
                "the plan tests {}, but the request admitted {}",
                collected.head, admission.admission.admitted_head
            )));
        }
        let jobs = run_records::list_attempt_jobs(source, run_id, attempt).await.map_err(AttemptRefusal::Unavailable)?;
        Ok(ValidatedAttempt {
            head: ObjectId(collected.head.clone()),
            tree: collected.tree.clone(),
            plan_sha256: biscuit_hash::sha256_hash_bytes(member),
            run: collected.run,
            admission,
            plan_value,
            plan_bytes,
            listing: collected.listing,
            jobs,
        })
    }

    /// Evaluate and, where complete, advance every environment `table`
    /// schedules for a push, each independently, in table order. `table` is
    /// the environment table at the admitted head.
    pub async fn certify_attempt(
        &self,
        source: &dyn RunArtifacts,
        attempt: &ValidatedAttempt,
        table: &[EnvironmentPolicy],
    ) -> AttemptReport {
        let mut artifacts = Artifacts { source, attempt, cache: BTreeMap::new() };
        let mut environments = Vec::new();
        for policy in table.iter().filter(|row| row.plans_for(SCOPED_EVENT)) {
            let outcome = match self.certify_environment(&mut artifacts, policy).await {
                Ok(outcome) => outcome,
                Err(error) => EnvironmentOutcome::new(&policy.name, OutcomeKind::Error, vec![error.to_string()]),
            };
            environments.push(outcome);
        }
        AttemptReport {
            run_id: attempt.run.id,
            attempt: attempt.run.attempt,
            admitted_head: Some(attempt.head.0.clone()),
            scoped_request: true,
            reasons: Vec::new(),
            environments,
        }
    }

    async fn certify_environment(
        &self,
        artifacts: &mut Artifacts<'_>,
        policy: &EnvironmentPolicy,
    ) -> Result<EnvironmentOutcome, EvidenceError> {
        let attempt = artifacts.attempt;
        let environment = policy.name.as_str();
        let blocked = |reasons: Vec<String>| Ok(EnvironmentOutcome::new(environment, OutcomeKind::Blocked, reasons));
        let current = match self.resolve_anchor(&attempt.head, policy).await {
            Ok(AnchorResolution::Anchored(anchored)) => Some(anchored),
            Ok(AnchorResolution::FullRecovery { .. }) | Err(_) => None,
        };
        if let Some(anchored) = &current
            && anchored.head == attempt.head
        {
            return Ok(EnvironmentOutcome::new(
                environment,
                OutcomeKind::Unchanged,
                vec![format!("the anchor already certifies {} (run {})", attempt.head.0, anchored.certification.run_id)],
            ));
        }

        let root = attempt.plan_value.as_object().ok_or_else(|| EvidenceError::Integrity("the plan is not an object".to_owned()))?;
        let rows: Vec<&Object> = match objects(root.get("coverage_anchors"), "/coverage_anchors") {
            Ok(rows) => rows.into_iter().filter(|row| row.get("environment").and_then(Json::as_str) == Some(environment)).collect(),
            Err(reason) => return blocked(vec![format!("the plan's {reason}; it supplies no coverage authority")]),
        };
        let row = match rows.as_slice() {
            [row] => *row,
            _ => {
                return blocked(vec![located(
                    environment,
                    format_args!("the plan carries {} coverage anchor rows; exactly one is required", rows.len()),
                )]);
            }
        };
        if row.get("reason").and_then(Json::as_str) == Some(OPEN_WORK_REASON) {
            return blocked(vec![located(
                environment,
                format_args!("the plan started only what main still owed; that is no whole-environment proof of its head"),
            )]);
        }
        let row = match read_row(row, environment) {
            Ok(row) => row,
            Err(reason) => return blocked(vec![reason]),
        };
        let plan = Plan::from_bytes(&attempt.plan_bytes, "the plan")?;
        let cells = match plan_cells(root, &plan, environment) {
            Ok(cells) => cells,
            Err(reason) => return blocked(vec![format!("the plan's {reason}")]),
        };

        let mut judgment = Judgment::default();
        for key in row.required.keys() {
            let planned = cells.get(key);
            match (row.inherited.contains(key), planned) {
                (true, Some(_)) => judgment.block(key, "is both inherited and planned".to_owned()),
                (true, None) => {}
                (false, None) => judgment.block(key, "is required but neither planned nor inherited".to_owned()),
                (false, Some(cell)) => {
                    if cell.state == "known-failure" {
                        judgment.block(key, "is a known failure".to_owned());
                    } else if cell.state == "accepted-gap" {
                        self.judge_gap(artifacts, cell, key, &mut judgment).await;
                    } else if cell.execution == "execute" {
                        // A component-bearing cell may be narrowed: its
                        // ordinary component then comes from the anchor,
                        // which certification checks.
                        if cell.narrowed && !row.components.contains_key(key) {
                            judgment.block(key, "is narrowed by a test filter; it cannot satisfy a whole-cell requirement".to_owned());
                        }
                        self.judge_execution(artifacts, root, cell, key, &mut judgment).await;
                    } else if cell.state == "reused" {
                        judgment.durable.push(cell.key.clone());
                    } else {
                        judgment.block(key, format!("has no coverage classification (state {}, execution {})", cell.state, cell.execution));
                    }
                }
            }
        }
        for (key, cell) in &cells {
            if row.required.contains_key(key) {
                continue;
            }
            if cell.state == "known-failure" {
                judgment.block(key, "is a known failure".to_owned());
            } else if cell.execution == "execute" && cell.state != "accepted-gap" {
                self.judge_execution(artifacts, root, cell, key, &mut judgment).await;
            }
        }
        if let Some(known) = row.inherited.iter().find(|key| !row.required.contains_key(*key)) {
            judgment.block(known, "is inherited but not required by the row".to_owned());
        }
        if let Some(planless) = row.partial.keys().find(|key| !cells.contains_key(*key)) {
            judgment.block(planless, "inherits only some components but has no plan cell to run the rest".to_owned());
        }
        if !row.inherited.is_empty() || !row.partial.is_empty() {
            self.judge_inherited(&row, current.as_deref(), attempt, environment, &mut judgment).await?;
        }
        if !judgment.durable.is_empty() {
            let durable = std::mem::take(&mut judgment.durable);
            let (_, refused) = self.durable_passes(plan.clone(), &attempt.head, durable).await?;
            for decision in refused {
                let key = (decision.cell.package.clone(), decision.cell.gate.clone());
                let why = if decision.reasons.is_empty() { String::new() } else { format!(": {}", decision.reasons.join("; ")) };
                judgment.block(&key, format!("has no durable qualified pass on main ({:?}){why}", decision.state));
            }
        }

        let required = judgment.required_areas.len() as u64;
        let passed = judgment.required_areas.difference(&judgment.failed_areas).count() as u64;
        let complete = judgment.reasons.is_empty();
        let run = CertifiedRun {
            run_id: attempt.run.id,
            attempt: attempt.run.attempt,
            head: attempt.head.0.clone(),
            tree: attempt.tree.0.clone(),
        };
        let blocked_cells: Vec<Pair> = judgment.blocked.iter().cloned().collect();
        let mut reasons = judgment.reasons;
        let document = certification_document_for(
            &attempt.plan_value,
            environment,
            &run,
            &attempt.run.event,
            std::slice::from_ref(policy),
            (required, passed),
            complete,
        );
        let artifact = match document {
            Ok(document) => {
                let bytes = canonical(&document).into_bytes();
                let parsed = Certification::parse(&bytes).map_err(|problems| {
                    EvidenceError::Integrity(format!("built an invalid certification: {}", problems.join("; ")))
                })?;
                CertificationArtifact {
                    environment: environment.to_owned(),
                    name: certification_name(environment, &run.head, &parsed.environments_digest)?,
                    certified: parsed.certified,
                    bytes,
                }
            }
            Err(error) => {
                reasons.push(error.to_string());
                let mut outcome = EnvironmentOutcome::new(environment, OutcomeKind::Blocked, reasons);
                outcome.blocked_cells = blocked_cells;
                return Ok(outcome);
            }
        };
        let covered = Certification::parse(&artifact.bytes)
            .map(|parsed| parsed.covered_cells.into_iter().map(|cell| (cell.package, cell.gate)).collect())
            .unwrap_or_default();
        let mut outcome = EnvironmentOutcome::new(environment, OutcomeKind::Blocked, Vec::new());
        outcome.blocked_cells = blocked_cells;
        if !complete || !artifact.certified {
            if reasons.is_empty() {
                reasons.push("the certification is not certified".to_owned());
            }
            outcome.reasons = reasons;
            outcome.certification = Some(artifact);
            return Ok(outcome);
        }
        let request = AnchorAdvance {
            environment: policy.clone(),
            certification: artifact.bytes.clone(),
            plan: attempt.plan_bytes.clone(),
        };
        outcome.certification = Some(artifact);
        match self.advance_anchor(&request).await {
            Ok(report) => {
                match report.outcome {
                    AdvanceOutcome::Created { .. } => outcome.outcome = OutcomeKind::Created,
                    AdvanceOutcome::Advanced { .. } => outcome.outcome = OutcomeKind::Advanced,
                    AdvanceOutcome::Unchanged { .. } => outcome.outcome = OutcomeKind::Unchanged,
                    AdvanceOutcome::Refused(refusal) => {
                        outcome.outcome = OutcomeKind::Refused;
                        outcome.reasons = vec![refusal_reason(&refusal)];
                    }
                }
                outcome.reasons.extend(report.history.iter().map(ToString::to_string));
            }
            Err(error) => {
                outcome.outcome = OutcomeKind::Error;
                outcome.reasons = vec![format!("advancing the anchor: {error}")];
            }
        }
        if matches!(outcome.outcome, OutcomeKind::Created | OutcomeKind::Advanced | OutcomeKind::Unchanged) {
            outcome.covered_cells = covered;
        }
        Ok(outcome)
    }

    /// The area slice of `cell`, its row for the cell, and whether the
    /// slice itself is valid; records the area as required.
    async fn slice_row(
        &self,
        artifacts: &mut Artifacts<'_>,
        cell: &PlanCell<'_>,
        judgment: &mut Judgment,
    ) -> Result<ProofCell, String> {
        judgment.required_areas.insert(cell.area.clone());
        let logical = slice_artifact(&cell.area);
        let result = async {
            let members = artifacts.bound(&logical, Some(&cell.area), PLAN_SIZE_LIMIT).await?;
            let bytes = members.get(SLICE_PROOF_MEMBER).ok_or_else(|| format!("{logical}: holds no {SLICE_PROOF_MEMBER}"))?;
            let proof = SliceProof::parse(bytes, &format!("{logical}/{SLICE_PROOF_MEMBER}"))?;
            if !proof.global_findings.is_empty() {
                return Err(format!(
                    "{logical}: the slice proves nothing: its global findings are {}",
                    proof.global_findings.join(", ")
                ));
            }
            proof
                .cells
                .into_iter()
                .find(|row| row.cell == cell.key)
                .ok_or_else(|| format!("{logical}/{SLICE_PROOF_MEMBER}: has no row for the cell"))
        }
        .await;
        if result.is_err() {
            judgment.failed_areas.insert(cell.area.clone());
        }
        result
    }

    async fn judge_gap(&self, artifacts: &mut Artifacts<'_>, cell: &PlanCell<'_>, key: &Pair, judgment: &mut Judgment) {
        match self.slice_row(artifacts, cell, judgment).await {
            Ok(row) if row.disposition == "accepted-gap" => {}
            Ok(row) => {
                judgment.failed_areas.insert(cell.area.clone());
                judgment.block(key, format!("the slice does not accept its gap under current policy: {} {:?}", row.disposition, row.findings));
            }
            Err(reason) => judgment.block(key, reason),
        }
    }

    /// An executing cell's own obligation: the slice proves it (whole, or
    /// narrowed for a narrowed cell), its producer status and every build it
    /// consumed are bound successes, and a reusable cell also needs a
    /// durable pass.
    async fn judge_execution(
        &self,
        artifacts: &mut Artifacts<'_>,
        root: &Object,
        cell: &PlanCell<'_>,
        key: &Pair,
        judgment: &mut Judgment,
    ) {
        let wanted = if cell.narrowed { "proven-narrowed" } else { "proven" };
        match self.slice_row(artifacts, cell, judgment).await {
            Ok(row) if row.disposition == wanted => {}
            Ok(row) => {
                judgment.failed_areas.insert(cell.area.clone());
                judgment.block(key, format!("the slice says {} {:?}, not {wanted}", row.disposition, row.findings));
            }
            Err(reason) => judgment.block(key, reason),
        }
        let status_name = status_artifact(&cell.key.package, &cell.key.gate, &cell.key.environment);
        let status = match artifacts.bound(&status_name, None, CONTROL_DOCUMENT_LIMIT).await {
            Ok(members) => match members.get(hosted::STATUS_FILE) {
                Some(bytes) => producer_status(bytes, &format!("{status_name}/{}", hosted::STATUS_FILE), &cell.key),
                None => Err(format!("{status_name}: holds no {}", hosted::STATUS_FILE)),
            },
            Err(reason) => Err(reason),
        };
        let status = match status {
            Ok(status) if status.result == "success" => Some(status),
            Ok(status) => {
                judgment.block(key, format!("its producer concluded {}", status.result));
                None
            }
            Err(reason) => {
                judgment.block(key, format!("its producer status is unavailable: {reason}"));
                None
            }
        };
        if let Some(build_key) = &cell.build {
            match self.judge_build(artifacts, root, build_key).await {
                Ok(digest) => match status.as_ref().and_then(|status| status.build.as_ref()) {
                    Some((key_seen, _, seen)) if key_seen == build_key && *seen == digest => {}
                    Some((_, _, seen)) => judgment.block(key, format!("it consumed build digest {seen}, not build {build_key}'s {digest}")),
                    None if status.is_some() => judgment.block(key, format!("its producer status names no consumed build {build_key}")),
                    None => {}
                },
                Err(reason) => judgment.block(key, reason),
            }
        }
        if cell.reusable {
            judgment.durable.push(cell.key.clone());
        }
    }

    /// The realized digest of plan build `build_key`, when its owner's
    /// status is a bound success for exactly that record.
    async fn judge_build(&self, artifacts: &mut Artifacts<'_>, root: &Object, build_key: &str) -> Result<String, String> {
        let builds = objects(root.get("builds"), "/builds").map_err(|reason| format!("the plan's {reason}"))?;
        let records: Vec<&Object> = builds.into_iter().filter(|build| build.get("key").and_then(Json::as_str) == Some(build_key)).collect();
        let [record] = records.as_slice() else {
            return Err(format!("the plan carries {} build records keyed {build_key}", records.len()));
        };
        let field = |name: &str| record.get(name).and_then(Json::as_str).unwrap_or_default().to_owned();
        let (package, producer, artifact) = (field("package"), field("producer"), field("artifact"));
        let name = build_status_artifact(&package, &producer, build_key);
        let members = artifacts.bound(&name, None, CONTROL_DOCUMENT_LIMIT).await.map_err(|reason| format!("build {build_key}: {reason}"))?;
        let bytes = members.get(BUILD_STATUS_MEMBER).ok_or_else(|| format!("{name}: holds no {BUILD_STATUS_MEMBER}"))?;
        let status = BuildStatus::parse(bytes, &format!("{name}/{BUILD_STATUS_MEMBER}"))?;
        let identity = [(&status.package, &package), (&status.key, &build_key.to_owned()), (&status.producer, &producer), (&status.artifact, &artifact)];
        if identity.iter().any(|(found, wanted)| found != wanted) {
            return Err(format!("{name}: names another build record than the plan's {build_key}"));
        }
        if status.result != "success" {
            return Err(format!("build {build_key} on {producer} concluded {}", status.result));
        }
        status.digest.ok_or_else(|| format!("{name}: a successful build status names no digest"))
    }

    async fn judge_inherited(
        &self,
        row: &Row<'_>,
        current: Option<&super::Anchored>,
        attempt: &ValidatedAttempt,
        environment: &str,
        judgment: &mut Judgment,
    ) -> Result<(), EvidenceError> {
        let block_all = |judgment: &mut Judgment, reason: String| {
            for key in row.inherited.iter().chain(row.partial.keys()) {
                judgment.block(key, reason.clone());
            }
        };
        let digests = (source_digest(row.source, "certification_sha256"), source_digest(row.source, "plan_sha256"));
        let (certification_sha256, plan_sha256) = match digests {
            (Ok(Some(certification)), Ok(Some(plan))) => (certification, plan),
            (Err(reason), _) | (_, Err(reason)) => {
                block_all(judgment, located(environment, reason));
                return Ok(());
            }
            _ => {
                block_all(judgment, "the plan does not record which certification it inherits from".to_owned());
                return Ok(());
            }
        };
        let source_run = row.source.get("run_id").and_then(Json::as_u64);
        let Some(anchored) = current else {
            block_all(judgment, "the anchor it inherits from is missing or no longer verifies".to_owned());
            return Ok(());
        };
        let same = row.mode == "incremental"
            && anchored.envelope.certification_sha256 == certification_sha256
            && anchored.envelope.plan_sha256 == plan_sha256
            && Some(anchored.certification.run_id) == source_run
            && row.anchor.as_deref() == Some(anchored.head.0.as_str())
            && row.source.get("head").and_then(Json::as_str) == Some(anchored.head.0.as_str());
        if !same {
            block_all(judgment, format!("the anchor it inherits from has moved; the current anchor is run {} at {}", anchored.certification.run_id, anchored.head.0));
            return Ok(());
        }
        for key in row.inherited.iter().chain(row.partial.keys()) {
            let held = anchored.certification.covered_cells.iter().find(|cell| cell.package == key.0 && cell.gate == key.1);
            // What the anchor must prove: the whole-cell contract, every
            // required component of a wholly inherited cell, or the
            // components a planned cell inherits.
            let needed = row.partial.get(key).or_else(|| row.components.get(key));
            let covered = held.is_some_and(|held| match needed {
                None => held.contract == row.required[key],
                Some(needed) => proven_components(&held.contract, held.components.as_ref(), needed).len() == needed.len(),
            });
            if !covered {
                judgment.block(key, "its source certification does not cover it under the same contract".to_owned());
            }
        }
        if row.inherited.is_empty() {
            return Ok(());
        }
        let Some(probe) = row.probe else {
            block_all(judgment, "the row has no inherited_probe, so no current failure can be ruled out".to_owned());
            return Ok(());
        };
        let (probe, keys) = match probe_plan(probe, &attempt.head, environment) {
            Ok(found) => found,
            Err(reason) => {
                block_all(judgment, located(environment, reason));
                return Ok(());
            }
        };
        let probed: BTreeSet<Pair> = keys.iter().map(|key| (key.package.clone(), key.gate.clone())).collect();
        if probed != row.inherited {
            block_all(judgment, located(environment, "/inherited_probe cells are not exactly the inherited cells"));
            return Ok(());
        }
        let request = VerificationRequest::new(self.context.clone(), Scope::Main, attempt.head.clone(), probe, keys)?;
        let result = self.evaluate(&request).await?;
        for key in result.failures.iter().chain(&result.conflicts).chain(&result.unreadable).chain(result.blocked.keys()) {
            let pair = (key.package.clone(), key.gate.clone());
            if row.inherited.contains(&pair) && !judgment.blocked.contains(&pair) {
                let why = result.blocked.get(key).cloned().unwrap_or_else(|| "a qualified failure or conflict supersedes it".to_owned());
                judgment.block(&pair, format!("current evidence supersedes its inherited coverage: {why}"));
            }
        }
        Ok(())
    }
}

fn refusal_reason(refusal: &AdvanceRefusal) -> String {
    match refusal {
        AdvanceRefusal::NotCertified(why) => format!("not certified: {why}"),
        AdvanceRefusal::EvidenceNotQualified(cells) => format!(
            "covered cells have no qualifying evidence on main: {}",
            cells.iter().map(|decision| format!("{}/{}", decision.cell.package, decision.cell.gate)).collect::<Vec<_>>().join(", ")
        ),
        AdvanceRefusal::OlderHead { current } => format!("the anchor is already at the newer {}", current.0),
        AdvanceRefusal::Diverged { current } => format!("the anchor's {} is not an ancestor", current.0),
        AdvanceRefusal::AncestryUnknown { current } => format!("Git cannot order this head and the anchor's {}", current.0),
    }
}
