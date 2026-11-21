//! Hosted-cell artifacts and their protected import.
//!
//! [`build_envelope`] is `hosted_observations.py emit`: a hosted producer
//! turns its finished cell into one observation envelope, byte-identical to
//! the Python's, with no credential. [`collect_run`] is the protected
//! import's validator: it reads a workflow run's metadata, artifact list,
//! pull request or `main` tip, and archives through an injected
//! [`RunArtifacts`] (never from a payload's claims), checks every binding
//! and digest, and returns only what may be written. [`publish_collected`]
//! then writes it to the run's scope (the pull request's prefix, or `main`
//! for a post-merge or nightly run of `main`'s history) through the
//! ordinary recording and append path.
//! See `evidence-client/docs/hosted.md`.

mod audit;

pub use audit::record_audit;

use std::collections::{BTreeMap, BTreeSet};
use std::io::Read as _;
use std::path::{Path, PathBuf};

use async_trait::async_trait;

use crate::canonical::{Json, Object, canonical, identity, load_strict, observation_identity};
use crate::client::EvidenceClient;
use crate::contracts::{
    ArtifactRef, COLLECTION_SCHEMA_VERSION, COLLECTION_SIZE_LIMIT, CommandObservation, CommandObservationBody, CommandRun,
    Companion, ENVIRONMENTS, Invocation, MEMBER_LIMIT, validate_collection, validate_completion_record,
    validate_observation,
};
use crate::error::EvidenceError;
use crate::git_inputs::{GitObjects, ObjectId};
use crate::keys::{CellKey, RepositoryContext, Scope};
use crate::pending::{AppendResult, PendingStore, SourceContext};
use crate::qualification::Plan;
use crate::recording::staged::{
    RECORDABLE_GATES, cell_identity, combine, proven_backends, receipt_cell, staged_records,
};
use crate::recording::{CommandEvidence, NativeFiles, RecordingRequest, record_with_commands};

/// The envelope generation `hosted_observations.ENVELOPE_VERSION`.
pub const ENVELOPE_VERSION: u64 = 1;
/// Largest envelope, and largest member of an observation artifact.
pub const ENVELOPE_LIMIT: usize = 1024 * 1024;
/// Largest artifact archive downloaded.
pub const ARCHIVE_LIMIT: u64 = 512 * 1024 * 1024;
/// Most members one archive may hold.
pub const MEMBER_COUNT_LIMIT: usize = 4096;
/// Artifact listing page size and page cap (`hosted_observations.py`).
pub const PAGE_SIZE: usize = 100;
pub const MAX_PAGES: usize = 10;
/// The one workflow whose runs are imported.
pub const WORKFLOW_FILE: &str = "ci.yml";
pub const WORKFLOW_PATH: &str = ".github/workflows/ci.yml";
/// The branch whose runs are imported into the `main` scope.
pub const MAIN_BRANCH: &str = "main";
/// The events of a run on [`MAIN_BRANCH`] that are imported into `main`: the
/// post-merge run, the nightly recovery run, and a manual run.
pub const MAIN_EVENTS: [&str; 3] = ["push", "schedule", "workflow_dispatch"];
/// The artifact `ci.yml`'s scope job uploads the resolved plan as.
pub const PLAN_ARTIFACT: &str = "ci-resolved-plan";
pub const PLAN_MEMBER: &str = "resolved-plan.json";
pub const COMPLETION_FILE: &str = "completion.json";
pub const STATUS_FILE: &str = "status.json";

/// `completion.JUNIT_DIRECTORY`.
pub fn junit_artifact(package: &str, gate: &str, environment: &str) -> String {
    format!("junit-{package}-{gate}-{environment}")
}

pub fn completion_artifact(package: &str, gate: &str, environment: &str) -> String {
    format!("completion-{package}-{gate}-{environment}")
}

pub fn observation_artifact(package: &str, gate: &str, environment: &str) -> String {
    format!("observation-{package}-{gate}-{environment}")
}

/// `cell_contract.py`'s `status_artifact`: a lint status names no
/// environment.
pub fn status_artifact(package: &str, gate: &str, environment: &str) -> String {
    if gate == "lint" {
        format!("status-{package}-lint")
    } else {
        format!("status-{package}-{gate}-{environment}")
    }
}

pub fn expected_member(gate: &str) -> String {
    format!("expected-{gate}.json")
}

fn refused(message: String) -> EvidenceError {
    EvidenceError::InvalidInput(message)
}

// --- emit --------------------------------------------------------------------

/// What the workflow knows about the run that produced the cell.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunContext {
    pub run_id: String,
    pub attempt: u64,
    /// The workflow path, as [`workflow_path`] reduces a reference.
    pub workflow: String,
    pub host_os: String,
    pub host_kernel: String,
}

/// `.github/workflows/ci.yml` from `owner/repo/.github/workflows/ci.yml@ref`.
pub fn workflow_path(reference: &str) -> String {
    let path = reference.split_once('@').map_or(reference, |(path, _)| path);
    path.find(".github/").map_or(path, |marker| &path[marker..]).to_owned()
}

/// One `hosted emit` request. `checkout` is the commit the producer's
/// checkout resolves to.
#[derive(Debug, Clone)]
pub struct EmitRequest<'a> {
    pub plan: &'a [u8],
    /// `package/environment/gate`.
    pub cell: &'a str,
    pub stage: &'a Path,
    pub completion: Option<&'a Path>,
    /// The gate step's outcome: `success` or `failure` record; anything
    /// else refuses.
    pub gate_outcome: &'a str,
    pub run: &'a RunContext,
    pub checkout: &'a ObjectId,
}

fn read_file(path: &Path, limit: usize) -> Result<Option<Vec<u8>>, EvidenceError> {
    match std::fs::metadata(path) {
        Ok(metadata) if !metadata.is_file() => Ok(None),
        Ok(metadata) if metadata.len() > limit as u64 => {
            Err(refused(format!("{} is over the {limit}-byte limit", path.display())))
        }
        Ok(_) => std::fs::read(path).map(Some).map_err(|error| refused(format!("{}: {error}", path.display()))),
        Err(_) => Ok(None),
    }
}

fn text_of<'a>(object: &'a Object, name: &str) -> Option<&'a str> {
    object.get(name).and_then(Json::as_str)
}

/// `hosted_observations._completion_record`: the record bound to this cell
/// and run, and its digest.
fn completion_record(
    path: Option<&Path>,
    package: &str,
    environment: &str,
    gate: &str,
    head: &str,
    run: &RunContext,
) -> Result<(Object, String), EvidenceError> {
    let content = path.map(|path| read_file(path, MEMBER_LIMIT)).transpose()?.flatten().ok_or_else(|| {
        refused(
            "the gate succeeded but its completion record is absent, so the cell is unproven and earns no observation"
                .to_owned(),
        )
    })?;
    let document = load_strict(&content, MEMBER_LIMIT)
        .map_err(|problem| refused(format!("the completion record is not valid JSON: {problem}")))?;
    if let Some(problem) = validate_completion_record(&document).first() {
        return Err(refused(format!("the completion record is invalid: {problem}")));
    }
    let record = document.as_object().expect("a valid completion record is an object").clone();
    let expected = [
        ("package", Json::string(package)),
        ("environment", Json::string(environment)),
        ("gate", Json::string(gate)),
        ("head", Json::string(head)),
        ("run", Json::string(&run.run_id)),
        ("attempt", Json::uint(run.attempt)),
    ];
    for (name, value) in expected {
        if record.get(name).map(canonical) != Some(canonical(&value)) {
            return Err(refused(format!(
                "the completion record's {name} is {}, this cell's is {}; a record from another cell or run proves nothing here",
                record.get(name).map_or_else(|| "absent".to_owned(), canonical),
                canonical(&value)
            )));
        }
    }
    if !text_of(&record, "nextest_version").is_some_and(|version| !version.is_empty()) {
        return Err(refused("the completion record names no nextest version".to_owned()));
    }
    Ok((record, biscuit_hash::sha256_hash_bytes(&content)))
}

/// `<stage>/expected-<gate>.json` when it is a strict JSON object, and its
/// digest.
fn expected_manifest(stage: &Path, gate: &str) -> Result<Option<(Object, String)>, EvidenceError> {
    let Some(content) = read_file(&stage.join(expected_member(gate)), MEMBER_LIMIT)? else {
        return Ok(None);
    };
    let digest = biscuit_hash::sha256_hash_bytes(&content);
    Ok(load_strict(&content, MEMBER_LIMIT).ok().and_then(|value| match value {
        Json::Object(object) => Some((object, digest)),
        _ => None,
    }))
}

/// `hosted_observations.build_observation`: the canonical envelope bytes
/// (with the trailing newline `write_atomic` adds) for one finished hosted
/// cell.
///
/// # Errors
///
/// `InvalidInput` for every case that must produce no observation, with
/// the reason: an invalid plan, an unknown or unplanned cell, a checkout
/// that is not the plan's head, a gate that did not finish, a missing or
/// unreadable report, a pass without a valid completion record or expected
/// listing, a failure the report cannot attribute, and an observation the
/// contract would reject.
pub async fn build_envelope(request: &EmitRequest<'_>, git: &dyn GitObjects) -> Result<Vec<u8>, EvidenceError> {
    let plan_value = load_strict(request.plan, crate::qualification::PLAN_SIZE_LIMIT)
        .map_err(|problem| refused(format!("the resolved plan is invalid: {problem}")))?;
    let plan = Plan::from_value(&plan_value, "the resolved plan")?;
    let plan_object = plan_value.as_object().ok_or_else(|| refused("the resolved plan is not an object".to_owned()))?;
    let parts: Vec<&str> = request.cell.rsplitn(3, '/').collect();
    let [gate, environment, package] = parts.as_slice() else {
        return Err(refused(format!("'{}' is not package/environment/gate", request.cell)));
    };
    let (package, environment, gate) = (*package, *environment, *gate);
    let key = crate::keys::CellKey { package: package.to_owned(), environment: environment.to_owned(), gate: gate.to_owned() };
    let Some(planned) = plan.cell(&key) else {
        return Err(refused(format!("{} is not a cell of the resolved plan", request.cell)));
    };
    if !RECORDABLE_GATES.contains(&gate) {
        return Err(refused(format!("{gate} produces no report, so {} has nothing to record", request.cell)));
    }
    if request.gate_outcome != "success" && request.gate_outcome != "failure" {
        let outcome = if request.gate_outcome.is_empty() { "unknown" } else { request.gate_outcome };
        return Err(refused(format!(
            "the gate step of {} ended {outcome}; interrupted work earns no observation",
            request.cell
        )));
    }
    let (Some(head), Some(base)) = (text_of(plan_object, "head"), text_of(plan_object, "base")) else {
        return Err(refused("the resolved plan names no head and base".to_owned()));
    };
    if request.checkout.0 != head {
        return Err(refused(format!(
            "the checkout is {}, the plan tested {}; an observation binds to the revision the plan names",
            &request.checkout.0[..request.checkout.0.len().min(12)],
            &head[..head.len().min(12)]
        )));
    }
    let head_id = ObjectId(head.to_owned());

    let records: Vec<_> = staged_records(request.stage)?
        .into_iter()
        .filter(|record| {
            record.package == package
                && record.tier == gate
                && (record.environment.is_empty() || record.environment == environment)
        })
        .collect();
    if records.is_empty() {
        return Err(refused(format!("{} stages no {gate} report for {package}", request.stage.display())));
    }
    let mut proven = proven_backends(request.stage)?;
    let mut pass_record = None;
    if request.gate_outcome == "success" {
        let (record, digest) = completion_record(request.completion, package, environment, gate, head, request.run)?;
        for backend in record.get("backends").and_then(Json::as_array).unwrap_or_default() {
            if let Some(name) = backend.as_str() {
                proven.insert(name.to_owned());
            }
        }
        pass_record = Some((record, digest));
    }
    let required = BTreeMap::from([((package.to_owned(), gate.to_owned()), planned.backends.clone())]);
    let mut cells = Vec::new();
    for staged in &records {
        if !staged.report_present {
            return Err(refused(format!("{package} {gate} ran but staged no report; nothing to cite")));
        }
        let cell = receipt_cell(git, staged, request.stage, &plan, &head_id, &proven, &required).await?;
        if text_of(&cell, "completion") != Some("complete") {
            let backend = if crate::recording::staged::BACKEND_PROVEN_GATES.contains(&gate) {
                " or no backend drove a test"
            } else {
                ""
            };
            return Err(refused(format!(
                "the {gate} report of {package} ({}) is missing, unreadable, or attributes no failing test{backend}; the cell is partial and earns no observation",
                staged.xml
            )));
        }
        cells.push(cell);
    }
    let mut cell = combine(cells);
    let count = |name: &str| {
        cell.get("counts").and_then(Json::as_object).and_then(|counts| counts.get(name)).and_then(Json::as_number).map(|number| number.lexeme() != "0")
    };
    let outcome = text_of(&cell, "outcome").unwrap_or_default().to_owned();
    if request.gate_outcome == "success" && (outcome != "pass" || count("failed") == Some(true) || count("errored") == Some(true)) {
        return Err(refused("the gate succeeded but its report records a failure; contradictory".to_owned()));
    }
    if request.gate_outcome == "failure" && outcome != "fail" {
        return Err(refused(
            "the gate failed but its report records no failing test, so the failure is outside the tests and not an observation"
                .to_owned(),
        ));
    }
    if let Some(filter) = &planned.test_filter {
        cell.insert("test_filter", Json::string(filter));
    }

    let mut reports = Vec::new();
    for staged in &records {
        let content = read_file(&request.stage.join(&staged.xml), MEMBER_LIMIT)?
            .ok_or_else(|| refused(format!("{} is not readable", staged.xml)))?;
        let mut reference = Object::new();
        reference
            .insert("path", Json::string(&staged.xml))
            .insert("sha256", Json::string(&biscuit_hash::sha256_hash_bytes(&content)))
            .insert("bytes", Json::uint(content.len() as u64))
            .insert("store", "artifact");
        reports.push(Json::Object(reference));
    }

    let manifest = expected_manifest(request.stage, gate)?;
    let nonempty = |object: &Object, name: &str| text_of(object, name).filter(|text| !text.is_empty()).map(str::to_owned);
    let mut proof = Object::new();
    if let Some((record, completion_digest)) = &pass_record {
        let Some((manifest, listing_digest)) = &manifest else {
            return Err(refused(format!("the expected listing {} is absent or unreadable", expected_member(gate))));
        };
        let Some(target) = nonempty(manifest, "target") else {
            return Err(refused("the expected listing names no target".to_owned()));
        };
        proof
            .insert("nextest_version", record.get("nextest_version").cloned().unwrap_or(Json::Null))
            .insert("target", Json::string(&target))
            .insert("expected_listing_digest", Json::string(listing_digest))
            .insert("completion_record_digest", Json::string(completion_digest));
    } else if let Some((manifest, listing_digest)) = &manifest
        && let (Some(target), Some(version)) = (nonempty(manifest, "target"), nonempty(manifest, "nextest_version"))
    {
        proof
            .insert("nextest_version", Json::string(&version))
            .insert("target", Json::string(&target))
            .insert("expected_listing_digest", Json::string(listing_digest));
    }

    let mut host = Object::new();
    host.insert("os", Json::string(&request.run.host_os))
        .insert("kernel", Json::string(&request.run.host_kernel))
        .insert("label", Json::string(environment));
    let mut producer = Object::new();
    producer
        .insert("kind", "hosted")
        .insert("host", host)
        .insert("workflow", Json::string(&request.run.workflow))
        .insert("run_id", Json::string(&request.run.run_id))
        .insert("attempt", Json::uint(request.run.attempt));
    let mut body = Object::new();
    body.insert("producer", producer)
        .insert("base", Json::string(base))
        .insert("scope_identity", Json::string(&identity(&canonical(&plan_value))))
        .insert("completion", "complete")
        .insert("cell", cell)
        .insert("reports", Json::Array(reports));
    if !proof.is_empty() {
        body.insert("proof", proof);
    }
    let features = plan.planned_features(planned);
    if !features.is_empty() {
        body.insert("features", Json::string(features));
    }
    let observation = with_identity(&body);
    if let Some(problem) = validate_observation(&observation, &Json::string(environment), "").first() {
        return Err(refused(format!("the observation would be invalid: {problem}")));
    }
    let mut envelope = Object::new();
    envelope
        .insert("schema_version", Json::uint(ENVELOPE_VERSION))
        .insert("environment", Json::string(environment))
        .insert("head", Json::string(head))
        .insert("observation", observation);
    let mut text = canonical(&Json::Object(envelope));
    text.push('\n');
    Ok(text.into_bytes())
}

/// `observation_notes.with_identity`: `body` carrying the ID of its own
/// content.
pub fn with_identity(body: &Object) -> Json {
    let body = body.without("observation_id");
    let mut observation = Object::new();
    observation.insert("observation_id", Json::string(&observation_identity(&body)));
    for (key, value) in body.iter() {
        observation.insert(&key.to_string_lossy(), value.clone());
    }
    Json::Object(observation)
}

// --- GitHub facts ------------------------------------------------------------

/// GitHub's run, artifact, pull-request, branch, and commit documents, as the REST
/// API returns them. Every value is GitHub's own response; nothing comes
/// from an artifact's claims. Paths are relative to `/repos/{owner}/{name}`.
#[async_trait]
pub trait RunArtifacts: Send + Sync {
    /// `/actions/runs/{run}`, or `/actions/runs/{run}/attempts/{attempt}`.
    async fn run(&self, run: u64, attempt: Option<u64>) -> Result<Json, EvidenceError>;
    /// `/actions/runs/{run}/artifacts?per_page=100&page={page}`.
    async fn artifact_page(&self, run: u64, page: usize) -> Result<Json, EvidenceError>;
    /// `/pulls/{number}`.
    async fn pull_request(&self, number: u64) -> Result<Json, EvidenceError>;
    /// `/git/commits/{sha}`.
    async fn commit(&self, sha: &str) -> Result<Json, EvidenceError>;
    /// `/git/ref/heads/{branch}`.
    async fn branch_head(&self, branch: &str) -> Result<Json, EvidenceError>;
    /// `/actions/workflows/ci.yml/runs?status=completed&per_page={limit}`.
    async fn recent_runs(&self, limit: usize) -> Result<Json, EvidenceError>;
    /// `/actions/artifacts/{id}/zip`, at most `limit` bytes.
    async fn download(&self, artifact: u64, limit: u64) -> Result<Vec<u8>, EvidenceError>;
}

/// A located shape problem in one GitHub response.
fn shape(source: &str, pointer: &str, detail: &str) -> String {
    format!("GitHub {source}: {pointer} {detail}")
}

fn field<'a>(object: &'a Object, source: &str, pointer: &str, name: &str) -> Result<&'a Json, String> {
    match object.get(name) {
        None => Err(shape(source, &format!("{pointer}/{name}"), "is absent")),
        Some(Json::Null) => Err(shape(source, &format!("{pointer}/{name}"), "is null")),
        Some(value) => Ok(value),
    }
}

fn object_at<'a>(object: &'a Object, source: &str, pointer: &str, name: &str) -> Result<&'a Object, String> {
    field(object, source, pointer, name)?
        .as_object()
        .ok_or_else(|| shape(source, &format!("{pointer}/{name}"), "must be an object"))
}

fn text_at(object: &Object, source: &str, pointer: &str, name: &str) -> Result<String, String> {
    let value = field(object, source, pointer, name)?;
    match value.as_str() {
        Some(text) if !text.is_empty() => Ok(text.to_owned()),
        Some(_) => Err(shape(source, &format!("{pointer}/{name}"), "is empty")),
        None => Err(shape(source, &format!("{pointer}/{name}"), "must be a string")),
    }
}

fn id_at(object: &Object, source: &str, pointer: &str, name: &str) -> Result<u64, String> {
    field(object, source, pointer, name)?
        .as_u64()
        .filter(|id| *id > 0)
        .ok_or_else(|| shape(source, &format!("{pointer}/{name}"), "must be a positive integer"))
}

fn root<'a>(value: &'a Json, source: &str) -> Result<&'a Object, String> {
    value.as_object().ok_or_else(|| shape(source, "the document", "is not an object"))
}

/// A pull request a run names (`workflow_run.pull_requests[]`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunPull {
    pub number: u64,
    pub head_sha: String,
    pub head_ref: String,
    pub base_repository_id: u64,
}

/// What a workflow run is, as GitHub reports it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunFacts {
    pub id: u64,
    pub attempt: u64,
    pub path: String,
    pub event: String,
    pub status: String,
    pub head_sha: String,
    pub head_branch: String,
    pub repository_id: u64,
    pub head_repository_id: u64,
    pub pull_requests: Vec<RunPull>,
}

impl RunFacts {
    /// # Errors
    ///
    /// A located message for any absent, null, or wrongly typed field.
    pub fn parse(value: &Json, source: &str) -> Result<Self, String> {
        let run = root(value, source)?;
        let repository = object_at(run, source, "", "repository")?;
        let head_repository = object_at(run, source, "", "head_repository")?;
        let pulls = field(run, source, "", "pull_requests")?
            .as_array()
            .ok_or_else(|| shape(source, "/pull_requests", "must be a list"))?;
        let mut pull_requests = Vec::new();
        for (index, pull) in pulls.iter().enumerate() {
            let pointer = format!("/pull_requests/{index}");
            let pull = pull.as_object().ok_or_else(|| shape(source, &pointer, "must be an object"))?;
            let head = object_at(pull, source, &pointer, "head")?;
            let base = object_at(pull, source, &pointer, "base")?;
            let base_repo = object_at(base, source, &format!("{pointer}/base"), "repo")?;
            pull_requests.push(RunPull {
                number: id_at(pull, source, &pointer, "number")?,
                head_sha: text_at(head, source, &format!("{pointer}/head"), "sha")?,
                head_ref: text_at(head, source, &format!("{pointer}/head"), "ref")?,
                base_repository_id: id_at(base_repo, source, &format!("{pointer}/base/repo"), "id")?,
            });
        }
        Ok(Self {
            id: id_at(run, source, "", "id")?,
            attempt: id_at(run, source, "", "run_attempt")?,
            path: text_at(run, source, "", "path")?,
            event: text_at(run, source, "", "event")?,
            status: text_at(run, source, "", "status")?,
            head_sha: text_at(run, source, "", "head_sha")?,
            head_branch: text_at(run, source, "", "head_branch")?,
            repository_id: id_at(repository, source, "/repository", "id")?,
            head_repository_id: id_at(head_repository, source, "/head_repository", "id")?,
            pull_requests,
        })
    }
}

/// A pull request, as `/pulls/{number}` reports it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PullFacts {
    pub number: u64,
    pub head_ref: String,
    pub head_sha: String,
    pub head_repository_id: u64,
    pub base_repository_id: u64,
}

impl PullFacts {
    /// # Errors
    ///
    /// A located message for any absent, null, or wrongly typed field. A
    /// deleted head repository (`head.repo: null`) is null.
    pub fn parse(value: &Json, source: &str) -> Result<Self, String> {
        let pull = root(value, source)?;
        let head = object_at(pull, source, "", "head")?;
        let base = object_at(pull, source, "", "base")?;
        Ok(Self {
            number: id_at(pull, source, "", "number")?,
            head_ref: text_at(head, source, "/head", "ref")?,
            head_sha: text_at(head, source, "/head", "sha")?,
            head_repository_id: id_at(object_at(head, source, "/head", "repo")?, source, "/head/repo", "id")?,
            base_repository_id: id_at(object_at(base, source, "/base", "repo")?, source, "/base/repo", "id")?,
        })
    }
}

/// One artifact of a run, as the listing reports it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArtifactFacts {
    pub id: u64,
    pub name: String,
    pub size: u64,
    pub expired: bool,
    /// GitHub's `sha256:<hex>` archive digest, without the prefix; `None`
    /// when GitHub records none (absent or null, as for older artifacts).
    pub digest: Option<String>,
    pub run_id: u64,
    pub head_sha: String,
}

impl ArtifactFacts {
    /// # Errors
    ///
    /// A located message for any absent, null, or wrongly typed field, or a
    /// digest that is not `sha256:` and 64 lowercase hex digits.
    pub fn parse(value: &Json, source: &str, pointer: &str) -> Result<Self, String> {
        let artifact = value.as_object().ok_or_else(|| shape(source, pointer, "must be an object"))?;
        let expired = match field(artifact, source, pointer, "expired")? {
            Json::Bool(expired) => *expired,
            _ => return Err(shape(source, &format!("{pointer}/expired"), "must be a boolean")),
        };
        let digest = match artifact.get("digest") {
            None | Some(Json::Null) => None,
            Some(value) => {
                let digest = value
                    .as_str()
                    .and_then(|text| text.strip_prefix("sha256:"))
                    .filter(|hex| hex.len() == 64 && hex.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f')))
                    .ok_or_else(|| shape(source, &format!("{pointer}/digest"), "must be sha256: and 64 hex digits"))?;
                Some(digest.to_owned())
            }
        };
        let run = object_at(artifact, source, pointer, "workflow_run")?;
        let size = field(artifact, source, pointer, "size_in_bytes")?
            .as_u64()
            .ok_or_else(|| shape(source, &format!("{pointer}/size_in_bytes"), "must be a non-negative integer"))?;
        Ok(Self {
            id: id_at(artifact, source, pointer, "id")?,
            name: text_at(artifact, source, pointer, "name")?,
            size,
            expired,
            digest,
            run_id: id_at(run, source, &format!("{pointer}/workflow_run"), "id")?,
            head_sha: text_at(run, source, &format!("{pointer}/workflow_run"), "head_sha")?,
        })
    }
}

/// Every artifact of `run`, page by page, up to [`MAX_PAGES`].
///
/// # Errors
///
/// A message when a page cannot be read or is malformed, or the run has
/// more artifacts than the pages hold.
pub async fn list_artifacts(source: &dyn RunArtifacts, run: u64) -> Result<Vec<ArtifactFacts>, String> {
    let mut found = Vec::new();
    for page in 1..=MAX_PAGES {
        let label = format!("/actions/runs/{run}/artifacts page {page}");
        let body = source.artifact_page(run, page).await.map_err(|error| error.to_string())?;
        let batch = field(root(&body, &label)?, &label, "", "artifacts")?
            .as_array()
            .ok_or_else(|| shape(&label, "/artifacts", "must be a list"))?;
        for (index, artifact) in batch.iter().enumerate() {
            found.push(ArtifactFacts::parse(artifact, &label, &format!("/artifacts/{index}"))?);
        }
        if batch.len() < PAGE_SIZE {
            return Ok(found);
        }
    }
    Err(format!("run {run} has more than {} artifacts", MAX_PAGES * PAGE_SIZE))
}

/// The ID of each of the newest `limit` completed `ci.yml` runs of
/// `context`'s repository that ingestion imports, newest first: pull-request
/// runs, and [`MAIN_EVENTS`] runs on [`MAIN_BRANCH`]. Every entry's event,
/// branch, path, status, and repository are rechecked: a query filter is not
/// proof, and [`collect_run`] checks each run again.
///
/// # Errors
///
/// A message when the listing cannot be read or is malformed.
pub async fn recent_runs(source: &dyn RunArtifacts, context: &RepositoryContext, limit: usize) -> Result<Vec<u64>, String> {
    let label = format!("/actions/workflows/{WORKFLOW_FILE}/runs");
    let body = source.recent_runs(limit).await.map_err(|error| error.to_string())?;
    let runs = field(root(&body, &label)?, &label, "", "workflow_runs")?
        .as_array()
        .ok_or_else(|| shape(&label, "/workflow_runs", "must be a list"))?;
    let mut ids = Vec::new();
    for (index, run) in runs.iter().enumerate() {
        let pointer = format!("/workflow_runs/{index}");
        let run = run.as_object().ok_or_else(|| shape(&label, &pointer, "must be an object"))?;
        let repository = object_at(run, &label, &pointer, "repository")?;
        let event = text_at(run, &label, &pointer, "event")?;
        // `head_branch` is null for some events; such a run is not main's.
        let on_main = run.get("head_branch").and_then(Json::as_str) == Some(MAIN_BRANCH);
        let wanted = (event == "pull_request" || (MAIN_EVENTS.contains(&event.as_str()) && on_main))
            && text_at(run, &label, &pointer, "path")? == WORKFLOW_PATH
            && text_at(run, &label, &pointer, "status")? == "completed"
            && id_at(repository, &label, &format!("{pointer}/repository"), "id")? == context.repository_id;
        if wanted {
            ids.push(id_at(run, &label, &pointer, "id")?);
        }
    }
    ids.sort_unstable_by(|left, right| right.cmp(left));
    ids.truncate(limit);
    Ok(ids)
}

// --- archives ----------------------------------------------------------------

/// Every file of a zip archive, by its `/`-separated name, each read in
/// full. Directories are skipped.
///
/// # Errors
///
/// A message for a malformed archive, more than [`MEMBER_COUNT_LIMIT`]
/// members, a member over `member_limit` bytes, a symbolic link, or a name
/// that is absolute, contains `..` or a backslash, or repeats.
pub fn archive_members(archive: &[u8], member_limit: usize) -> Result<BTreeMap<String, Vec<u8>>, String> {
    let mut zipped = zip::ZipArchive::new(std::io::Cursor::new(archive)).map_err(|error| format!("is not a zip archive: {error}"))?;
    if zipped.len() > MEMBER_COUNT_LIMIT {
        return Err(format!("holds {} members, over the {MEMBER_COUNT_LIMIT}-member limit", zipped.len()));
    }
    let mut members = BTreeMap::new();
    for index in 0..zipped.len() {
        let mut entry = zipped.by_index(index).map_err(|error| format!("member {index} is unreadable: {error}"))?;
        let name = entry.name().to_owned();
        if entry.is_symlink() {
            return Err(format!("member {name} is a symbolic link"));
        }
        if entry.is_dir() {
            continue;
        }
        let unsafe_name = name.contains('\\')
            || name.starts_with('/')
            || name.split('/').any(|part| part == ".." || part.is_empty() || part.contains(':'))
            || entry.enclosed_name().is_none();
        if unsafe_name {
            return Err(format!("member {name} is not a relative path inside the archive"));
        }
        if entry.size() > member_limit as u64 {
            return Err(format!("member {name} is {} bytes, over the {member_limit}-byte limit", entry.size()));
        }
        let mut content = Vec::new();
        (&mut entry)
            .take(member_limit as u64 + 1)
            .read_to_end(&mut content)
            .map_err(|error| format!("member {name} is unreadable: {error}"))?;
        if content.len() > member_limit {
            return Err(format!("member {name} is over the {member_limit}-byte limit"));
        }
        if members.insert(name.clone(), content).is_some() {
            return Err(format!("member {name} appears twice"));
        }
    }
    Ok(members)
}

// --- ingestion ---------------------------------------------------------------

/// Why a run is not imported at all. Each maps to one exit status.
#[derive(Debug)]
pub enum IngestFailure {
    /// The run, its pull request, or its artifacts could not be listed or
    /// read (exit 5). Nothing was written.
    Unlisted(String),
    /// The run is not importable: another workflow, event, branch, or
    /// repository, a fork, an attempt other than the one asked for, a pull
    /// request that does not match, or a `main` run whose head is not
    /// verified as `main`'s history (exit 1). Nothing was written.
    Refused(String),
    /// The local Git objects could not be read (exit 7).
    Git(EvidenceError),
}

/// An archive's digest, and where the digest that was checked came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArchiveDigest {
    pub artifact: String,
    pub sha256: String,
    /// `true` when GitHub recorded the digest and it matched; `false` when
    /// GitHub recorded none and this is the digest computed here.
    pub verified_by_github: bool,
}

/// One environment's validated evidence of a run, ready to record.
#[derive(Debug, Clone)]
pub struct ValidatedGroup {
    pub environment: String,
    /// A version-3 collection of the group's observations (possibly none).
    pub collection: Vec<u8>,
    pub observation_ids: Vec<String>,
    /// Run-root-relative path to bytes: the reports the observations cite
    /// and their proof documents under the names recording resolves.
    pub files: BTreeMap<String, Vec<u8>>,
    pub commands: Vec<CommandEvidence>,
}

/// A run's validated evidence. Nothing here has been written.
#[derive(Debug, Clone)]
pub struct Collected {
    pub run: RunFacts,
    /// [`Scope::PullRequest`] for a pull-request run, [`Scope::Main`] for a
    /// [`MAIN_EVENTS`] run of [`MAIN_BRANCH`].
    pub scope: Scope,
    pub head_ref: String,
    /// The tested head: the run's head, or for a `main` run whose plan
    /// admitted a later `main` tip (`main` moved while the run was queued),
    /// that tip, verified to descend from the run's head and to be `main`'s
    /// history. Equal to `run.head_sha` until a plan is read.
    pub head: String,
    /// `head`'s tree.
    pub tree: ObjectId,
    pub plan: Option<Plan>,
    pub plan_bytes: Option<Vec<u8>>,
    pub groups: Vec<ValidatedGroup>,
    /// One reason per rejected artifact or member; never repaired.
    pub rejected: Vec<String>,
    pub digests: Vec<ArchiveDigest>,
}

impl Collected {
    /// Cells with verified passing output from this exact run attempt.
    pub fn observed_passes(&self) -> Result<BTreeSet<CellKey>, EvidenceError> {
        let mut cells = BTreeSet::new();
        for group in &self.groups {
            let parsed = crate::contracts::parse_collection(&group.collection, COLLECTION_SIZE_LIMIT)
                .map_err(|problems| EvidenceError::Integrity(format!("validated hosted collection: {problems:?}")))?;
            cells.extend(parsed.observations().iter().filter(|item| item.outcome() == "pass").map(|item| CellKey {
                package: item.package().to_owned(),
                gate: item.gate().to_owned(),
                environment: group.environment.clone(),
            }));
            cells.extend(group.commands.iter().map(|item| item.observation.body())
                .filter(|body| body.outcome == "pass").map(|body| CellKey {
                    package: body.package.clone(), gate: body.gate.clone(), environment: body.environment.clone(),
                }));
        }
        Ok(cells)
    }
}

/// Downloads, digest-checks, and unpacks artifacts once each.
struct Archives<'a> {
    source: &'a dyn RunArtifacts,
    listing: Vec<ArtifactFacts>,
    unpacked: BTreeMap<String, Result<BTreeMap<String, Vec<u8>>, String>>,
    digests: Vec<ArchiveDigest>,
}

impl Archives<'_> {
    fn named(&self, name: &str) -> Result<Option<&ArtifactFacts>, String> {
        let matches: Vec<&ArtifactFacts> = self.listing.iter().filter(|artifact| artifact.name == name).collect();
        match matches.as_slice() {
            [] => Ok(None),
            [only] if only.expired => Err(format!("{name}: has expired; proof is missing")),
            [only] => Ok(Some(only)),
            _ => Err(format!("{name}: the run lists it more than once")),
        }
    }

    /// `Ok(None)` when the run has no such artifact.
    async fn members(&mut self, name: &str, member_limit: usize) -> Result<Option<&BTreeMap<String, Vec<u8>>>, String> {
        if !self.unpacked.contains_key(name) {
            let Some(artifact) = self.named(name)?.cloned() else {
                return Ok(None);
            };
            let result = self.fetch(&artifact, member_limit).await;
            self.unpacked.insert(name.to_owned(), result);
        }
        match &self.unpacked[name] {
            Ok(members) => Ok(Some(members)),
            Err(reason) => Err(reason.clone()),
        }
    }

    async fn fetch(&mut self, artifact: &ArtifactFacts, member_limit: usize) -> Result<BTreeMap<String, Vec<u8>>, String> {
        let name = &artifact.name;
        if artifact.size > ARCHIVE_LIMIT {
            return Err(format!("{name}: {} bytes is over the {ARCHIVE_LIMIT}-byte archive limit", artifact.size));
        }
        let archive = self
            .source
            .download(artifact.id, ARCHIVE_LIMIT)
            .await
            .map_err(|error| format!("{name}: the archive could not be downloaded: {error}"))?;
        let computed = biscuit_hash::sha256_hash_bytes(&archive);
        match &artifact.digest {
            Some(digest) if *digest != computed => {
                return Err(format!("{name}: the archive's SHA-256 {computed} is not GitHub's recorded digest {digest}"));
            }
            recorded => self.digests.push(ArchiveDigest {
                artifact: name.clone(),
                sha256: computed,
                verified_by_github: recorded.is_some(),
            }),
        }
        archive_members(&archive, member_limit).map_err(|reason| format!("{name}: {reason}"))
    }
}

/// One envelope's problem, or `None`: `hosted_observations._envelope_problem`
/// plus the run, plan, and artifact bindings only the import can check.
struct Binding<'a> {
    run: &'a RunFacts,
    /// [`Collected::head`].
    head: &'a str,
    plan_value: &'a Json,
    plan: &'a Plan,
}

impl Binding<'_> {
    fn envelope(&self, document: &Json) -> Result<(String, Json), String> {
        let Some(envelope) = document.as_object() else {
            return Err("not an observation envelope".to_owned());
        };
        let keys: BTreeSet<String> = envelope.iter().map(|(key, _)| key.to_string_lossy()).collect();
        let wanted: BTreeSet<String> = ["schema_version", "environment", "head", "observation"].map(str::to_owned).into();
        if keys != wanted {
            return Err("not an observation envelope".to_owned());
        }
        let version = envelope.get("schema_version").expect("checked above");
        if version.as_number().and_then(|number| number.integer_text()) != Some("1") {
            return Err(format!("envelope version {} is not {ENVELOPE_VERSION}", canonical(version)));
        }
        let environment = envelope.get("environment").and_then(Json::as_str).unwrap_or_default();
        if !ENVIRONMENTS.contains(&environment) {
            return Err(format!("unknown environment {}", canonical(envelope.get("environment").expect("checked"))));
        }
        if envelope.get("head").and_then(Json::as_str) != Some(self.head) {
            return Err(format!("its head is not the run's tested head {}", self.head));
        }
        let observation = envelope.get("observation").expect("checked above");
        if let Some(problem) = validate_observation(observation, &Json::string(environment), "/observation").first() {
            return Err(problem.to_string());
        }
        let observation_object = observation.as_object().expect("a valid observation is an object");
        let producer = observation_object.get("producer").and_then(Json::as_object).expect("a valid observation has a producer");
        let host_label = producer.get("host").and_then(Json::as_object).and_then(|host| text_of(host, "label"));
        let checks: [(bool, String); 6] = [
            (text_of(producer, "kind") == Some("hosted"), "producer kind is not hosted".to_owned()),
            (host_label == Some(environment), "host label is not the cell's environment, so its artifact cannot be derived".to_owned()),
            (text_of(producer, "run_id") == Some(self.run.id.to_string().as_str()), format!("belongs to another run, not {}", self.run.id)),
            (producer.get("attempt").and_then(Json::as_u64) == Some(self.run.attempt), format!("belongs to another attempt, not {}", self.run.attempt)),
            (text_of(producer, "workflow") == Some(WORKFLOW_PATH), format!("was not produced by {WORKFLOW_PATH}")),
            (
                text_of(observation_object, "scope_identity") == Some(identity(&canonical(self.plan_value)).as_str())
                    && observation_object.get("base") == self.plan_value.as_object().and_then(|plan| plan.get("base")),
                "is not bound to the run's resolved plan".to_owned(),
            ),
        ];
        if let Some((_, reason)) = checks.iter().find(|(holds, _)| !holds) {
            return Err(reason.clone());
        }
        let reports = observation_object.get("reports").and_then(Json::as_array).unwrap_or_default();
        if reports.iter().any(|report| report.as_object().and_then(|report| text_of(report, "store")) != Some("artifact")) {
            return Err("cites a report that is not an artifact".to_owned());
        }
        let cell = observation_object.get("cell").and_then(Json::as_object).expect("a valid observation has a cell");
        let key = crate::keys::CellKey {
            package: text_of(cell, "package").unwrap_or_default().to_owned(),
            environment: environment.to_owned(),
            gate: text_of(cell, "gate").unwrap_or_default().to_owned(),
        };
        if self.plan.cell(&key).is_none() {
            return Err(format!("{}/{}/{} is not a cell of the run's plan", key.package, key.environment, key.gate));
        }
        Ok((environment.to_owned(), observation.clone()))
    }
}

/// Validates run `run_id` (at `attempt`, or its latest attempt) of
/// `context`'s repository and returns everything that may be written. Every
/// check precedes any write; [`publish_collected`] writes.
///
/// Run-level checks refuse the whole run. Each artifact is then checked on
/// its own: a rejected artifact (or one envelope or command result inside
/// it) is reported in [`Collected::rejected`] and the rest still pass.
///
/// # Errors
///
/// [`IngestFailure`] for a run that cannot be read or may not be imported.
pub async fn collect_run(
    source: &dyn RunArtifacts,
    context: &RepositoryContext,
    git: &dyn GitObjects,
    run_id: u64,
    attempt: Option<u64>,
) -> Result<Collected, IngestFailure> {
    let unlisted = |error: EvidenceError| IngestFailure::Unlisted(error.to_string());
    let label = match attempt {
        Some(attempt) => format!("/actions/runs/{run_id}/attempts/{attempt}"),
        None => format!("/actions/runs/{run_id}"),
    };
    let run = RunFacts::parse(&source.run(run_id, attempt).await.map_err(unlisted)?, &label).map_err(IngestFailure::Unlisted)?;
    let refuse = |reason: String| Err(IngestFailure::Refused(format!("run {run_id}: {reason}")));
    if run.id != run_id {
        return refuse(format!("GitHub answered for run {}", run.id));
    }
    if let Some(attempt) = attempt
        && run.attempt != attempt
    {
        return refuse(format!("GitHub reports attempt {}, not the requested {attempt}", run.attempt));
    }
    if run.path != WORKFLOW_PATH {
        return refuse(format!("is a run of {}, not {WORKFLOW_PATH}", run.path));
    }
    let main_run = MAIN_EVENTS.contains(&run.event.as_str());
    if run.event != "pull_request" && !main_run {
        return refuse(format!(
            "is a {} run; only pull_request runs and {} runs of {MAIN_BRANCH} are imported",
            run.event,
            MAIN_EVENTS.join(", ")
        ));
    }
    if run.status != "completed" {
        return refuse(format!("is {}, not completed", run.status));
    }
    if run.repository_id != context.repository_id {
        return refuse(format!("belongs to repository {}, not {}", run.repository_id, context.repository_id));
    }
    if run.head_repository_id != context.repository_id {
        return refuse(format!(
            "is a fork pull request's run (head repository {}); fork artifacts are not imported",
            run.head_repository_id
        ));
    }
    if !is_object_id(&run.head_sha) {
        return refuse("GitHub's head is not a full object ID".to_owned());
    }
    let head = ObjectId(run.head_sha.clone());
    let (scope, verified_tip) = if main_run {
        if run.head_branch != MAIN_BRANCH {
            return refuse(format!("is a {} run of branch {}; only {MAIN_BRANCH}'s are imported", run.event, run.head_branch));
        }
        let tip = main_tip(source).await?;
        if let Err(reason) = main_history(git, &head, &tip).await? {
            return refuse(reason);
        }
        (Scope::Main, Some(tip))
    } else {
        (Scope::PullRequest(pull_request_of(source, context, &run).await?), None)
    };
    let tree = github_tree(source, git, &head).await.map_err(|failure| match failure {
        IngestFailure::Refused(reason) => IngestFailure::Refused(format!("run {run_id}: {reason}")),
        other => other,
    })?;

    let listing = list_artifacts(source, run.id).await.map_err(IngestFailure::Unlisted)?;
    let mut rejected = Vec::new();
    let listing: Vec<ArtifactFacts> = listing
        .into_iter()
        .filter(|artifact| {
            let bound = artifact.run_id == run.id && artifact.head_sha == run.head_sha;
            if !bound {
                rejected.push(format!("{}: GitHub lists it under another run or head", artifact.name));
            }
            bound
        })
        .collect();
    let mut archives = Archives { source, listing, unpacked: BTreeMap::new(), digests: Vec::new() };
    let mut collected = Collected {
        run: run.clone(),
        scope,
        head_ref: run.head_branch.clone(),
        head: run.head_sha.clone(),
        tree,
        plan: None,
        plan_bytes: None,
        groups: Vec::new(),
        rejected,
        digests: Vec::new(),
    };

    let plan_value = match plan_of(&mut archives).await {
        Ok(Some(plan)) => plan,
        Ok(None) => {
            collected.digests = archives.digests;
            return Ok(collected);
        }
        Err(reason) => {
            collected.rejected.push(reason);
            collected.digests = archives.digests;
            return Ok(collected);
        }
    };
    let planned_head = plan_value.as_object().and_then(|plan| text_of(plan, "head")).unwrap_or_default().to_owned();
    if planned_head != run.head_sha {
        match tested_head(source, git, &head, verified_tip.as_ref(), &planned_head).await? {
            Ok(tree) => (collected.head, collected.tree) = (planned_head, tree),
            Err(reason) => {
                collected.rejected.push(format!("{PLAN_ARTIFACT}/{PLAN_MEMBER}: {reason}"));
                collected.digests = archives.digests;
                return Ok(collected);
            }
        }
    }
    let (head, tree) = (collected.head.clone(), collected.tree.clone());
    collected.plan_bytes = Some(canonical(&plan_value).into_bytes());
    let plan = Plan::from_value(&plan_value, PLAN_ARTIFACT).expect("plan_of validated it");
    let binding = Binding { run: &run, head: &head, plan_value: &plan_value, plan: &plan };

    let mut groups: BTreeMap<String, ValidatedGroup> = BTreeMap::new();
    let mut observations: BTreeMap<String, Vec<Json>> = BTreeMap::new();
    let observation_names: Vec<String> = archives
        .listing
        .iter()
        .filter(|artifact| artifact.name.starts_with("observation-"))
        .map(|artifact| artifact.name.clone())
        .collect();
    for name in observation_names {
        match observations_of(&mut archives, &binding, &name).await {
            Ok(found) => {
                for (environment, observation, files) in found {
                    let group = groups.entry(environment.clone()).or_insert_with(|| empty_group(&environment));
                    let id = observation.as_object().and_then(|object| text_of(object, "observation_id")).unwrap_or_default().to_owned();
                    let conflict = files.iter().any(|(path, bytes)| group.files.get(path).is_some_and(|held| held != bytes));
                    if conflict {
                        collected.rejected.push(format!("{name}: cites a file another observation of the run cites with other bytes"));
                        continue;
                    }
                    if !group.observation_ids.contains(&id) {
                        group.observation_ids.push(id);
                        group.files.extend(files);
                        observations.entry(environment).or_default().push(observation);
                    }
                }
            }
            Err(reason) => collected.rejected.push(reason),
        }
    }

    for planned in plan.cells().iter().filter(|planned| matches!(planned.cell.gate.as_str(), "lint" | "check")) {
        match command_of(&mut archives, &binding, git, context, &tree, planned).await {
            Ok(Some(evidence)) => groups
                .entry(planned.cell.environment.clone())
                .or_insert_with(|| empty_group(&planned.cell.environment))
                .commands
                .push(evidence),
            Ok(None) => {}
            Err(reason) => collected.rejected.push(reason),
        }
    }

    for (environment, mut group) in groups {
        let mut sorted = observations.remove(&environment).unwrap_or_default();
        sorted.sort_by_key(|observation| observation.as_object().and_then(|object| text_of(object, "observation_id")).unwrap_or_default().to_owned());
        let mut document = Object::new();
        document
            .insert("schema_version", Json::uint(COLLECTION_SCHEMA_VERSION))
            .insert("environment", Json::string(&environment))
            .insert("head", Json::string(&head))
            .insert("tree", Json::string(&tree.0))
            .insert("observations", Json::Array(sorted));
        let document = Json::Object(document);
        if let Some(problem) = validate_collection(&document).first() {
            collected.rejected.push(format!("the {environment} observations of the run do not form a valid collection: {problem}"));
            continue;
        }
        group.collection = canonical(&document).into_bytes();
        group.observation_ids.sort();
        collected.groups.push(group);
    }
    collected.plan = Some(plan);
    collected.digests = archives.digests;
    Ok(collected)
}

fn empty_group(environment: &str) -> ValidatedGroup {
    ValidatedGroup {
        environment: environment.to_owned(),
        collection: Vec::new(),
        observation_ids: Vec::new(),
        files: BTreeMap::new(),
        commands: Vec::new(),
    }
}

/// The run's resolved plan, validated. `Ok(None)` when the run uploaded no
/// plan (it planned nothing to import). [`collect_run`] binds its head.
async fn plan_of(archives: &mut Archives<'_>) -> Result<Option<Json>, String> {
    let Some(members) = archives.members(PLAN_ARTIFACT, crate::qualification::PLAN_SIZE_LIMIT).await? else {
        return Ok(None);
    };
    let bytes = members
        .get(PLAN_MEMBER)
        .ok_or_else(|| format!("{PLAN_ARTIFACT}: holds no {PLAN_MEMBER}, so no cell can be bound to a plan"))?;
    let value = load_strict(bytes, crate::qualification::PLAN_SIZE_LIMIT)
        .map_err(|problem| format!("{PLAN_ARTIFACT}/{PLAN_MEMBER}: {problem}"))?;
    Plan::from_value(&value, PLAN_ARTIFACT).map_err(|error| error.to_string())?;
    Ok(Some(value))
}

fn is_object_id(text: &str) -> bool {
    crate::contracts::git_object(&Json::string(text), "/sha").is_ok()
}

/// The one same-repository pull request a pull-request run names, checked
/// against `/pulls/{number}`.
async fn pull_request_of(source: &dyn RunArtifacts, context: &RepositoryContext, run: &RunFacts) -> Result<u64, IngestFailure> {
    let unlisted = |error: EvidenceError| IngestFailure::Unlisted(error.to_string());
    let refuse = |reason: String| Err(IngestFailure::Refused(format!("run {}: {reason}", run.id)));
    let pulls: Vec<&RunPull> = run.pull_requests.iter().filter(|pull| pull.base_repository_id == context.repository_id).collect();
    let [pull] = pulls.as_slice() else {
        return refuse(format!("names {} pull requests of this repository; exactly one is required", pulls.len()));
    };
    if pull.head_sha != run.head_sha || pull.head_ref != run.head_branch {
        return refuse(format!("pull request #{} names another head than the run", pull.number));
    }
    let pr_label = format!("/pulls/{}", pull.number);
    let facts = PullFacts::parse(&source.pull_request(pull.number).await.map_err(unlisted)?, &pr_label)
        .map_err(IngestFailure::Unlisted)?;
    if facts.number != pull.number
        || facts.head_repository_id != context.repository_id
        || facts.base_repository_id != context.repository_id
        || facts.head_ref != run.head_branch
    {
        return refuse(format!(
            "pull request #{} is not a same-repository pull request of branch {}",
            pull.number, run.head_branch
        ));
    }
    Ok(pull.number)
}

/// [`MAIN_BRANCH`]'s tip, as GitHub reports it now.
async fn main_tip(source: &dyn RunArtifacts) -> Result<ObjectId, IngestFailure> {
    let label = format!("/git/ref/heads/{MAIN_BRANCH}");
    let reference = source.branch_head(MAIN_BRANCH).await.map_err(|error| IngestFailure::Unlisted(error.to_string()))?;
    let object = object_at(root(&reference, &label).map_err(IngestFailure::Unlisted)?, &label, "", "object")
        .map_err(IngestFailure::Unlisted)?;
    let kind = text_at(object, &label, "/object", "type").map_err(IngestFailure::Unlisted)?;
    let sha = text_at(object, &label, "/object", "sha").map_err(IngestFailure::Unlisted)?;
    if kind != "commit" || !is_object_id(&sha) {
        return Err(IngestFailure::Unlisted(shape(&label, "/object", "must name a commit by its full object ID")));
    }
    Ok(ObjectId(sha))
}

/// `Ok(Err(reason))` unless the local objects show `head` is `tip` or one of
/// its ancestors. Unverifiable is not verified: missing objects refuse.
async fn main_history(git: &dyn GitObjects, head: &ObjectId, tip: &ObjectId) -> Result<Result<(), String>, IngestFailure> {
    Ok(match git.is_ancestor(head, tip).await.map_err(IngestFailure::Git)? {
        Some(true) => Ok(()),
        Some(false) => Err(format!("{} is not reachable from {MAIN_BRANCH}'s tip {}", head.0, tip.0)),
        None => Err(format!(
            "the local objects cannot verify {} as an ancestor of {MAIN_BRANCH}'s tip {} (fetch {MAIN_BRANCH}'s history into --repo)",
            head.0, tip.0
        )),
    })
}

/// `commit`'s tree as GitHub reports it, refused when the local objects
/// hold the commit with another tree.
async fn github_tree(source: &dyn RunArtifacts, git: &dyn GitObjects, commit: &ObjectId) -> Result<ObjectId, IngestFailure> {
    let commit_label = format!("/git/commits/{}", commit.0);
    let document = source.commit(&commit.0).await.map_err(|error| IngestFailure::Unlisted(error.to_string()))?;
    let commit_object = root(&document, &commit_label).map_err(IngestFailure::Unlisted)?;
    let tree = text_at(object_at(commit_object, &commit_label, "", "tree").map_err(IngestFailure::Unlisted)?, &commit_label, "/tree", "sha")
        .map_err(IngestFailure::Unlisted)?;
    if !is_object_id(&tree) {
        return Err(IngestFailure::Refused("GitHub's head or tree is not a full object ID".to_owned()));
    }
    let tree = ObjectId(tree);
    match git.commit_tree(commit).await.map_err(IngestFailure::Git)? {
        Some(local) if local != tree => Err(IngestFailure::Refused(format!("the local tree of {} is not GitHub's", commit.0))),
        _ => Ok(tree),
    }
}

/// The tree of `planned`, a plan head other than the run's `head`, or why
/// the plan is not bound to the run. Only a `main` run (`main_tip` is
/// `Some`) may test another head: its admission re-reads `main`'s tip when
/// the run leaves the queue, so the tested head must descend from the run's
/// head and still be `main`'s history.
async fn tested_head(
    source: &dyn RunArtifacts,
    git: &dyn GitObjects,
    head: &ObjectId,
    main_tip: Option<&ObjectId>,
    planned: &str,
) -> Result<Result<ObjectId, String>, IngestFailure> {
    let Some(tip) = main_tip else {
        return Ok(Err(format!("plans another head than the run's {}", head.0)));
    };
    if !is_object_id(planned) {
        return Ok(Err(format!("plans {planned:?}, not a full object ID")));
    }
    let planned = ObjectId(planned.to_owned());
    if git.is_ancestor(head, &planned).await.map_err(IngestFailure::Git)? != Some(true) {
        return Ok(Err(format!("plans {}, which does not descend from the run's head {}", planned.0, head.0)));
    }
    if let Err(reason) = main_history(git, &planned, tip).await? {
        return Ok(Err(reason));
    }
    match github_tree(source, git, &planned).await {
        Ok(tree) => Ok(Ok(tree)),
        Err(IngestFailure::Refused(reason)) => Ok(Err(reason)),
        Err(other) => Err(other),
    }
}

type FoundObservation = (String, Json, BTreeMap<String, Vec<u8>>);

/// Every envelope of one observation artifact, each bound to its
/// artifact's name and with every report and proof digest checked against
/// the run's own junit and completion artifacts.
async fn observations_of(archives: &mut Archives<'_>, binding: &Binding<'_>, name: &str) -> Result<Vec<FoundObservation>, String> {
    let members = archives.members(name, ENVELOPE_LIMIT).await?.cloned().unwrap_or_default();
    let mut found = Vec::new();
    for (member, bytes) in &members {
        let place = format!("{name}/{member}");
        if member.contains('/') || !member.ends_with(".json") {
            return Err(format!("{place}: is not a top-level envelope file"));
        }
        let document = load_strict(bytes, ENVELOPE_LIMIT).map_err(|problem| format!("{place}: unreadable: {problem}"))?;
        let (environment, observation) = binding.envelope(&document).map_err(|reason| format!("{place}: {reason}"))?;
        let object = observation.as_object().expect("validated");
        let cell = object.get("cell").and_then(Json::as_object).expect("validated");
        let (package, gate) = (text_of(cell, "package").unwrap_or_default(), text_of(cell, "gate").unwrap_or_default());
        if observation_artifact(package, gate, &environment) != name {
            return Err(format!("{place}: observes {package}/{environment}/{gate}, which is not the cell its artifact names"));
        }
        let junit_name = junit_artifact(package, gate, &environment);
        let junit = archives
            .members(&junit_name, MEMBER_LIMIT)
            .await
            .map_err(|reason| format!("{place}: {reason}"))?
            .cloned()
            .ok_or_else(|| format!("{place}: the run has no {junit_name} artifact"))?;
        let mut files = BTreeMap::new();
        for report in object.get("reports").and_then(Json::as_array).unwrap_or_default() {
            let report = report.as_object().expect("validated");
            let path = text_of(report, "path").unwrap_or_default();
            let held = junit.get(path).ok_or_else(|| format!("{place}: {junit_name} has no {path}"))?;
            if Some(biscuit_hash::sha256_hash_bytes(held).as_str()) != text_of(report, "sha256")
                || Some(held.len() as u64) != report.get("bytes").and_then(Json::as_u64)
            {
                return Err(format!("{place}: {path} differs from the digest the observation recorded"));
            }
            files.insert(path.to_owned(), held.clone());
        }
        if let Some(proof) = object.get("proof").and_then(Json::as_object) {
            let listing_name = expected_member(gate);
            let listing = junit.get(&listing_name);
            if listing.map(|bytes| biscuit_hash::sha256_hash_bytes(bytes)).as_deref() != text_of(proof, "expected_listing_digest") {
                return Err(format!("{place}: {listing_name} is absent or differs from the proof"));
            }
            files.insert(
                crate::qualification::ProofFile::ExpectedListing.name(package, gate),
                listing.expect("checked").clone(),
            );
            if let Some(digest) = text_of(proof, "completion_record_digest") {
                let completion_name = completion_artifact(package, gate, &environment);
                let completion = archives
                    .members(&completion_name, MEMBER_LIMIT)
                    .await
                    .map_err(|reason| format!("{place}: {reason}"))?
                    .and_then(|members| members.get(COMPLETION_FILE).cloned());
                match completion {
                    Some(bytes) if biscuit_hash::sha256_hash_bytes(&bytes) == digest => {
                        files.insert(crate::qualification::ProofFile::CompletionRecord.name(package, gate), bytes);
                    }
                    _ => return Err(format!("{place}: {completion_name}/{COMPLETION_FILE} is absent or differs from the proof")),
                }
            }
        }
        found.push((environment, observation, files));
    }
    Ok(found)
}

/// The command observation of one planned lint or check cell from the
/// run's `status-*` and `completion-*` artifacts. `Ok(None)` when the run
/// recorded no status for it (the cell was not executed), or the status
/// is neither a success nor a failure (cancelled work proves nothing).
async fn command_of(
    archives: &mut Archives<'_>,
    binding: &Binding<'_>,
    git: &dyn GitObjects,
    context: &RepositoryContext,
    tree: &ObjectId,
    planned: &crate::qualification::PlannedCell,
) -> Result<Option<CommandEvidence>, String> {
    let cell = &planned.cell;
    let status_name = status_artifact(&cell.package, &cell.gate, &cell.environment);
    let Some(status_members) = archives.members(&status_name, MEMBER_LIMIT).await? else {
        return Ok(None);
    };
    let status = status_members
        .get(STATUS_FILE)
        .cloned()
        .ok_or_else(|| format!("{status_name}: holds no {STATUS_FILE}"))?;
    let result = load_strict(&status, MEMBER_LIMIT)
        .map_err(|problem| format!("{status_name}/{STATUS_FILE}: {problem}"))?
        .as_object()
        .and_then(|object| text_of(object, "result").map(str::to_owned))
        .ok_or_else(|| format!("{status_name}/{STATUS_FILE}: result must be a string"))?;
    let outcome = match result.as_str() {
        "success" => "pass",
        "failure" => "fail",
        _ => return Ok(None),
    };
    let completion_name = completion_artifact(&cell.package, &cell.gate, &cell.environment);
    let completion = archives
        .members(&completion_name, MEMBER_LIMIT)
        .await?
        .map(|members| {
            members.get(COMPLETION_FILE).cloned().ok_or_else(|| format!("{completion_name}: holds no {COMPLETION_FILE}"))
        })
        .transpose()?;
    let head = ObjectId(binding.head.to_owned());
    let gate_input_identity = cell_identity(git, binding.plan, &head, &cell.package, &cell.gate)
        .await
        .map_err(|error| format!("{status_name}: {error}"))?;
    let reference = |artifact: &str, member: &str, bytes: &[u8]| ArtifactRef {
        reference: format!("{artifact}/{member}"),
        sha256: biscuit_hash::sha256_hash_bytes(bytes),
        bytes: bytes.len() as u64,
    };
    let sorted = |items: &[String]| {
        let set: BTreeSet<String> = items.iter().cloned().collect();
        set.into_iter().collect::<Vec<_>>()
    };
    let mut companions: Vec<Companion> = planned
        .companions
        .iter()
        .map(|companion| Companion { name: companion.name.clone(), identity: companion.identity.clone() })
        .collect();
    companions.sort();
    companions.dedup();
    let body = CommandObservationBody {
        repository_id: context.repository_id,
        environment: cell.environment.clone(),
        head: binding.head.to_owned(),
        tree: tree.0.clone(),
        run: CommandRun { workflow: WORKFLOW_PATH.to_owned(), run_id: binding.run.id.to_string(), attempt: binding.run.attempt },
        package: cell.package.clone(),
        gate: cell.gate.clone(),
        gate_input_identity,
        invocation: Invocation {
            command: cell.gate.clone(),
            target_kinds: sorted(&planned.target_kinds),
            dependents: sorted(&planned.dependents),
            companions,
        },
        outcome: outcome.to_owned(),
        status: reference(&status_name, STATUS_FILE, &status),
        completion: completion.as_deref().map(|bytes| reference(&completion_name, COMPLETION_FILE, bytes)),
        retry_of: None,
    };
    let observation = CommandObservation::new(body).map_err(|error| format!("{status_name}: {}", error.into_input_error("the command observation")))?;
    let problems = crate::contracts::command_artifact_problems(&observation, &status, completion.as_deref());
    if let Some(problem) = problems.first() {
        return Err(format!("{status_name}: {problem}"));
    }
    Ok(Some(CommandEvidence { observation, status, completion }))
}

/// What publishing one validated group did.
#[derive(Debug)]
pub struct GroupOutcome {
    pub environment: String,
    pub observation_ids: Vec<String>,
    pub command_ids: Vec<String>,
    /// Recording errors are refusals of the group's evidence; append
    /// results report publication.
    pub result: Result<AppendResult, EvidenceError>,
}

/// Records each group of `collected` under its scope and appends it
/// through `client`. Files are written under `scratch` (one directory per
/// run, attempt, and environment) only to be read back by recording.
pub async fn publish_collected(
    collected: &Collected,
    client: &EvidenceClient,
    git: &dyn GitObjects,
    pending: &PendingStore,
    scratch: &Path,
) -> Vec<GroupOutcome> {
    let mut outcomes = Vec::new();
    let Some(plan) = &collected.plan else {
        return outcomes;
    };
    for group in &collected.groups {
        let run_root = scratch.join(format!("{}-{}", collected.run.id, collected.run.attempt)).join(&group.environment);
        let result = async {
            write_files(&run_root, &group.files)?;
            let request = RecordingRequest {
                context: client.context().clone(),
                scope: collected.scope.clone(),
                source: SourceContext {
                    repository_id: client.context().repository_id,
                    reference: format!("refs/heads/{}", collected.head_ref),
                    head: ObjectId(collected.head.clone()),
                    tree: collected.tree.clone(),
                },
                plan: plan.clone(),
                collection: group.collection.clone(),
                run_root: run_root.clone(),
            };
            let recorded = record_with_commands(&request, &group.commands, git, &NativeFiles, pending).await?;
            client.append(&recorded.bundle).await
        }
        .await;
        let _ = std::fs::remove_dir_all(&run_root);
        outcomes.push(GroupOutcome {
            environment: group.environment.clone(),
            observation_ids: group.observation_ids.clone(),
            command_ids: group.commands.iter().map(|evidence| evidence.observation.id().to_owned()).collect(),
            result,
        });
    }
    outcomes
}

fn write_files(run_root: &Path, files: &BTreeMap<String, Vec<u8>>) -> Result<(), EvidenceError> {
    let disk = |path: &PathBuf, error: std::io::Error| EvidenceError::Unavailable(format!("{}: {error}", path.display()));
    std::fs::create_dir_all(run_root).map_err(|error| disk(&run_root.to_path_buf(), error))?;
    for (relative, bytes) in files {
        let path = run_root.join(relative);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|error| disk(&parent.to_path_buf(), error))?;
        }
        std::fs::write(&path, bytes).map_err(|error| disk(&path, error))?;
    }
    Ok(())
}
