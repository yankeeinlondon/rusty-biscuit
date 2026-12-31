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
    ArchiveProof, ArtifactRef, AttemptProof, COLLECTION_SCHEMA_VERSION, CommandObservation,
    CommandObservationBody, CommandRun, Companion, ENVIRONMENTS, Invocation, MEMBER_LIMIT, OriginalContext, ProofSubject,
    Selection, SupplementalRef, Tools,
    merge_proof, read_proofs, subject_problems, validate_collection, validate_completion_record, validate_observation,
};
use crate::error::EvidenceError;
use crate::git_inputs::{GitObjects, ObjectId};
use crate::keys::{CellKey, RepositoryContext, Scope};
use crate::pending::{AppendResult, PendingStore, SourceContext};
use crate::qualification::{Plan, ProofFile};
use crate::run_records::{self, Producer};
use crate::recording::capture::{
    self, ActualBuild, AttemptOutcome, CheckoutInspector, CommandCapture, CompanionOutcome, FinishRequest, ProofWrites,
};
use crate::qualification::maintenance;
use crate::recording::staged::{
    RECORDABLE_GATES, combine, maintenance_cell, proven_backends, receipt_cell, staged_records,
};
use crate::recording::{CommandEvidence, NativeFiles, RecordingRequest, record_with_commands};

/// The envelope generation written by default:
/// `hosted_observations.ENVELOPE_VERSION`.
pub const ENVELOPE_VERSION: u64 = 1;
/// The envelope generation that carries `attempt_proofs`. Read with
/// [`ENVELOPE_VERSION`]; written only through [`EnvelopeGeneration::V2`].
pub const PROOF_ENVELOPE_VERSION: u64 = 2;
/// Largest envelope, and largest member of an observation artifact.
pub const ENVELOPE_LIMIT: usize = 1024 * 1024;
/// Largest artifact archive downloaded.
pub const ARCHIVE_LIMIT: u64 = 512 * 1024 * 1024;
/// Most members one archive may hold.
pub const MEMBER_COUNT_LIMIT: usize = 4096;
/// Page size of the artifact and attempt-job listings.
pub const PAGE_SIZE: usize = 100;
/// Page cap of an attempt's job listing ([`crate::run_records::list_attempt_jobs`]):
/// a full-scope run schedules about 475 jobs.
pub const MAX_PAGES: usize = 10;
/// Page cap of a run's artifact listing. A full-scope run uploads at least
/// 1,144 artifacts (four from each executing L1 cell) before lint and check
/// proofs, builds, and area results, and a rerun uploads its jobs' artifacts
/// again, so 100 pages hold several full attempts. Kept equal to the bounds
/// of `scripts/ci/artifact_dirs.py`.
pub const ARTIFACT_MAX_PAGES: usize = 100;
/// The one workflow whose runs are imported.
pub const WORKFLOW_FILE: &str = "ci.yml";
pub const WORKFLOW_PATH: &str = ".github/workflows/ci.yml";
/// The branch whose runs are imported into the `main` scope.
pub const MAIN_BRANCH: &str = "main";
/// The events of a run on [`MAIN_BRANCH`] that are imported into `main`: the
/// post-merge run, the nightly recovery run, and a manual run.
pub const MAIN_EVENTS: [&str; 3] = ["push", "schedule", "workflow_dispatch"];
/// The artifact `ci.yml`'s scope job uploads the resolved plan as. A scoped
/// `main` run (a push or a re-check) uploads it per attempt instead, as
/// `ci-resolved-plan-<attempt>` ([`crate::run_records::attempt_artifact`]).
pub const PLAN_ARTIFACT: &str = "ci-resolved-plan";
/// The display name of `ci.yml`'s scope job, which uploads the plan.
pub const PLAN_JOB: &str = "Choose required work";
pub const PLAN_MEMBER: &str = "resolved-plan.json";
/// The artifact `ci.yml`'s scope job uploads when its activation decision
/// withheld evidence writes (`refused`, or a decision it could not read).
/// Its producers still upload status and completion records for the area
/// audits, so [`collect_run`] refuses the whole run when this is listed;
/// its members are never read.
pub const WRITES_REFUSED_ARTIFACT: &str = "ci-evidence-writes-refused";
/// The logical artifact a trusted `main` scope run uploads its pristine
/// selection as, once per attempt (`ci-pristine-selection-<attempt>`, see
/// [`crate::run_records::attempt_artifact`]). Its members are
/// [`PRISTINE_SELECTION_CLAIM`] and [`PRISTINE_SELECTION_MEMBER`];
/// [`crate::plan_publication::collect_run_selection`] verifies them.
pub const PRISTINE_SELECTION_ARTIFACT: &str = "ci-pristine-selection";
/// The `plan_selection_claim` document of [`PRISTINE_SELECTION_ARTIFACT`].
pub const PRISTINE_SELECTION_CLAIM: &str = "selection-claim.json";
/// The canonical selection bytes the claim names.
pub const PRISTINE_SELECTION_MEMBER: &str = "selection.json";
pub const COMPLETION_FILE: &str = "completion.json";
pub const STATUS_FILE: &str = "status.json";
/// The one member of [`attempt_proof_artifact`].
pub const ATTEMPT_PROOF_FILE: &str = "attempt-proof.json";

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

/// `cell_contract.py`'s `status_artifact`.
pub fn status_artifact(package: &str, gate: &str, environment: &str) -> String {
    format!("status-{package}-{gate}-{environment}")
}

/// A lint or check cell's attempt proof. It is its own artifact because it
/// needs the completion record, which is written after the status is
/// uploaded, and the status artifact is uploaded even when no completion
/// record is. Import assembles the command observation, so the proof is
/// keyed by the cell's artifact rather than by an observation ID.
pub fn attempt_proof_artifact(package: &str, gate: &str, environment: &str) -> String {
    format!("attempt-proof-{package}-{gate}-{environment}")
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
    /// The cell's producer status (`status.json`), which a version-2 proof
    /// may cite for its companion outcomes.
    pub status: Option<&'a Path>,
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
    cargo: bool,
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
    // A companion-only cell runs no nextest; its case listing is its provenance.
    if cargo && !text_of(&record, "nextest_version").is_some_and(|version| !version.is_empty()) {
        return Err(refused("the completion record names no nextest version".to_owned()));
    }
    Ok((record, biscuit_hash::sha256_hash_bytes(&content)))
}

/// `<stage>/expected-<gate>.json` when it is a strict JSON object, and its
/// digest.
fn expected_manifest(stage: &Path, gate: &str) -> Result<Option<(Object, String)>, EvidenceError> {
    staged_object(stage, &expected_member(gate))
}

/// `<stage>/<member>` when it is a strict JSON object, and its digest.
fn staged_object(stage: &Path, member: &str) -> Result<Option<(Object, String)>, EvidenceError> {
    let Some(content) = read_file(&stage.join(member), MEMBER_LIMIT)? else {
        return Ok(None);
    };
    let digest = biscuit_hash::sha256_hash_bytes(&content);
    Ok(load_strict(&content, MEMBER_LIMIT).ok().and_then(|value| match value {
        Json::Object(object) => Some((object, digest)),
        _ => None,
    }))
}

/// The envelope generation [`build_envelope_with`] writes.
#[derive(Debug, Clone, Copy)]
pub enum EnvelopeGeneration<'a> {
    /// [`ENVELOPE_VERSION`], byte-identical to `hosted_observations.py`.
    V1,
    /// [`PROOF_ENVELOPE_VERSION`], with the attempt proof of the envelope's
    /// observation, if there is one.
    V2 { attempt_proof: Option<&'a AttemptProof> },
}

/// The ID of the envelope's observation as a collection of its own: the
/// original collection a hosted attempt proof names until import collects
/// the run. A producer cannot know the run's collection, which import
/// assembles from every envelope of the environment.
pub fn envelope_collection_id(environment: &str, head: &str, tree: &str, observation: &Json) -> String {
    identity(&envelope_collection(environment, head, tree, observation))
}

/// The canonical version-3 collection of `observation` alone, whose
/// identity is [`envelope_collection_id`].
fn envelope_collection(environment: &str, head: &str, tree: &str, observation: &Json) -> String {
    let mut collection = Object::new();
    collection
        .insert("schema_version", Json::uint(COLLECTION_SCHEMA_VERSION))
        .insert("environment", Json::string(environment))
        .insert("head", Json::string(head))
        .insert("tree", Json::string(tree))
        .insert("observations", Json::Array(vec![observation.clone()]));
    canonical(&Json::Object(collection))
}

/// The artifact and member a hosted proof reference names
/// (`{artifact}/{member}`): a top-level member of the cell's own junit
/// artifact or that artifact's staged case listing or results (exactly
/// `companions/<gate>/<package>/companions-expected.json` or
/// `companions.json`, the only nested members admitted), or its completion
/// record or producer status.
fn proof_member<'a>(name: &'a str, package: &str, gate: &str, environment: &str) -> Option<(String, &'a str)> {
    let (artifact, member) = name.split_once('/')?;
    let top_level = !member.is_empty() && !member.contains(['/', '\\']) && !member.starts_with('.');
    let own = if artifact == junit_artifact(package, gate, environment) {
        top_level || member == maintenance::listing_path(package, gate) || member == maintenance::results_path(package, gate)
    } else {
        (artifact == completion_artifact(package, gate, environment) && member == COMPLETION_FILE)
            || (artifact == status_artifact(package, gate, environment) && member == STATUS_FILE)
    };
    own.then(|| (artifact.to_owned(), member))
}

/// `hosted_observations.build_observation`: the canonical envelope bytes
/// (with the trailing newline `write_atomic` adds) for one finished hosted
/// cell, at [`ENVELOPE_VERSION`].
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
    build_envelope_with(request, git, EnvelopeGeneration::V1).await
}

/// [`build_envelope`] at `generation`. A version-2 proof must name the
/// envelope's cell, head, and tested tree, select tests with a nextest
/// version (or be toolchain-free), and cite only members of the cell's junit (`stage`) or
/// completion artifact whose bytes match. Its original collection is set to
/// [`envelope_collection_id`].
///
/// # Errors
///
/// As [`build_envelope`], and `InvalidInput` for a proof that does not
/// supplement this envelope's observation.
pub async fn build_envelope_with(
    request: &EmitRequest<'_>, git: &dyn GitObjects, generation: EnvelopeGeneration<'_>,
) -> Result<Vec<u8>, EvidenceError> {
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
    // A companion-only cell runs no nextest, so its case results are its
    // only report; any other cell needs its Rust report.
    let companions_only = planned.companions_only && planned.maintenance_bearing();
    if records.is_empty() && !companions_only {
        return Err(refused(format!("{} stages no {gate} report for {package}", request.stage.display())));
    }
    let mut proven = proven_backends(request.stage)?;
    let mut pass_record = None;
    if request.gate_outcome == "success" {
        let (record, digest) =
            completion_record(request.completion, package, environment, gate, head, request.run, !companions_only)?;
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
        let cell = receipt_cell(git, staged, request.stage, &plan, Some(planned), &head_id, &proven, &required).await?;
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
    let mut cell = if cells.is_empty() { None } else { Some(combine(cells)) };
    if planned.maintenance_bearing() {
        let (combined, staged) = maintenance_cell(git, &plan, planned, &head_id, request.stage, cell).await?;
        if !staged {
            return Err(refused(format!(
                "{} stages no case report {} for {}; the cell is partial and earns no observation",
                request.stage.display(),
                maintenance::results_path(package, gate),
                request.cell
            )));
        }
        cell = Some(combined);
    }
    let mut cell = cell.expect("a cell with no Rust report is companion-only");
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
        filter.write(&mut cell);
    }

    let mut reports = Vec::new();
    let mut cited: Vec<String> = records.iter().map(|staged| staged.xml.clone()).collect();
    if planned.maintenance_bearing() {
        cited.push(maintenance::results_path(package, gate));
    }
    for path in &cited {
        let content = read_file(&request.stage.join(path), MEMBER_LIMIT)?
            .ok_or_else(|| refused(format!("{path} is not readable")))?;
        let mut reference = Object::new();
        reference
            .insert("path", Json::string(path))
            .insert("sha256", Json::string(&biscuit_hash::sha256_hash_bytes(&content)))
            .insert("bytes", Json::uint(content.len() as u64))
            .insert("store", "artifact");
        reports.push(Json::Object(reference));
    }

    let manifest = expected_manifest(request.stage, gate)?;
    let nonempty = |object: &Object, name: &str| text_of(object, name).filter(|text| !text.is_empty()).map(str::to_owned);
    let mut proof = Object::new();
    if companions_only {
        // The case-only proof: the attached case listing and the completion
        // record, with no nextest version or target.
        let listing = staged_object(request.stage, &maintenance::listing_path(package, gate))?;
        match (&pass_record, &listing) {
            (Some((_, completion_digest)), Some((_, listing_digest))) => {
                proof
                    .insert("expected_listing_digest", Json::string(listing_digest))
                    .insert("completion_record_digest", Json::string(completion_digest));
            }
            (Some(_), None) => {
                return Err(refused(format!(
                    "the case listing {} is absent or unreadable",
                    maintenance::listing_path(package, gate)
                )));
            }
            (None, Some((_, listing_digest))) => {
                proof.insert("expected_listing_digest", Json::string(listing_digest));
            }
            (None, None) => {}
        }
    } else if let Some((record, completion_digest)) = &pass_record {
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
        .insert("environment", Json::string(environment))
        .insert("head", Json::string(head));
    match generation {
        EnvelopeGeneration::V1 => {
            envelope.insert("schema_version", Json::uint(ENVELOPE_VERSION));
        }
        EnvelopeGeneration::V2 { attempt_proof } => {
            let mut proofs = Object::new();
            if let Some(proof) = attempt_proof {
                let proof = emitted_proof(request, git, &key, &head_id, &observation, proof).await?;
                let id = observation.as_object().and_then(|object| text_of(object, "observation_id")).expect("identified");
                proofs.insert(id, proof.to_json());
            }
            envelope.insert("schema_version", Json::uint(PROOF_ENVELOPE_VERSION)).insert("attempt_proofs", proofs);
        }
    }
    envelope.insert("observation", observation);
    let mut text = canonical(&Json::Object(envelope));
    text.push('\n');
    Ok(text.into_bytes())
}

/// `proof` bound to the envelope collection of `observation`, after checking
/// it supplements that observation and cites bytes the producer uploads.
async fn emitted_proof(
    request: &EmitRequest<'_>, git: &dyn GitObjects, key: &CellKey, head: &ObjectId, observation: &Json,
    proof: &AttemptProof,
) -> Result<AttemptProof, EvidenceError> {
    let tree = git.commit_tree(head).await?.ok_or_else(|| refused(format!("the head {} has no tree here", head.0)))?;
    let collection = envelope_collection_id(&key.environment, &head.0, &tree.0, observation);
    let mut proof = proof.clone();
    proof.binding.original = OriginalContext::Collection(collection.clone());
    let id = observation.as_object().and_then(|object| text_of(object, "observation_id")).expect("identified");
    let subject = ProofSubject::Test { cell: key, collections: vec![(&collection, &head.0, &tree.0)] };
    if let Some(problem) = subject_problems("/attempt_proofs", id, &proof, &subject).first() {
        return Err(refused(format!("the attempt proof does not supplement this observation: {problem}")));
    }
    for reference in &proof.coverage.references {
        let Some((artifact, member)) = proof_member(&reference.name, &key.package, &key.gate, &key.environment) else {
            return Err(refused(format!("the attempt proof cites {}, which is not a member of this cell's artifacts", reference.name)));
        };
        let path = if artifact == junit_artifact(&key.package, &key.gate, &key.environment) {
            Some(request.stage.join(member))
        } else if member == STATUS_FILE {
            request.status.map(Path::to_path_buf)
        } else {
            request.completion.map(Path::to_path_buf)
        };
        let bytes = path.map(|path| read_file(&path, MEMBER_LIMIT)).transpose()?.flatten();
        if !bytes.is_some_and(|bytes| supplied(reference, &bytes)) {
            return Err(refused(format!("the attempt proof cites {}, whose bytes are absent or differ", reference.name)));
        }
    }
    Ok(proof)
}

fn supplied(reference: &SupplementalRef, bytes: &[u8]) -> bool {
    bytes.len() as u64 == reference.bytes && biscuit_hash::sha256_hash_bytes(bytes) == reference.sha256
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

// --- capture -----------------------------------------------------------------

/// What a hosted producer's capture knows beyond the cell's artifacts: the
/// session `capture begin` bound before the gate ran, and the facts of the
/// attempt as it actually ran. See `evidence-client/docs/hosted.md`.
#[derive(Debug, Clone)]
pub struct HostedCapture {
    /// The staging directory `capture begin` created; a capture is
    /// finished once, so it serves one cell.
    pub staging: PathBuf,
    pub session: String,
    pub tools: Tools,
    pub build: ActualBuild,
    /// Required for an archive session: the archive the attempt consumed
    /// and its verification's verdict.
    pub archive: Option<ArchiveProof>,
}

/// A finished hosted capture: the proof of its attempt, if one could be
/// recorded, and what capture found.
#[derive(Debug, Clone)]
pub struct Captured {
    pub proof: Option<AttemptProof>,
    /// Why the attempt (or one of its companion activities) has no proof.
    pub unproved: Vec<String>,
    /// What the after inspection found wrong with the checkout.
    pub after_failures: Vec<String>,
}

/// One `hosted command-proof` request: a finished lint or check cell.
#[derive(Debug, Clone)]
pub struct CommandProofRequest<'a> {
    pub plan: &'a [u8],
    /// `package/environment/gate`.
    pub cell: &'a str,
    /// The cell's producer status, exactly as it is uploaded.
    pub status: &'a Path,
    /// The cell's completion record, which a passing command needs.
    pub completion: Option<&'a Path>,
    /// The exact argv of the gate command.
    pub argv: Vec<String>,
    pub run: &'a RunContext,
    pub checkout: &'a ObjectId,
}

/// The canonical bytes of `proof`, as [`ATTEMPT_PROOF_FILE`] holds it.
pub fn proof_document(proof: &AttemptProof) -> Vec<u8> {
    let mut text = canonical(&proof.to_json());
    text.push('\n');
    text.into_bytes()
}

/// Each planned companion of `key` whose outcome the producer status
/// records (`companion_suites.py`'s records, as the status step embeds
/// them), citing that status member. A companion the status does not
/// record gets no activity, so it stays unproved.
fn companion_outcomes(plan: &Plan, key: &CellKey, status: Option<&[u8]>) -> Vec<CompanionOutcome> {
    let Some(planned) = plan.cell(key) else { return Vec::new() };
    let recorded = status
        .and_then(|bytes| load_strict(bytes, MEMBER_LIMIT).ok())
        .and_then(|value| value.as_object().and_then(|object| object.get("companions")).and_then(Json::as_object).cloned());
    let Some(recorded) = recorded else { return Vec::new() };
    let report = format!("{}/{STATUS_FILE}", status_artifact(&key.package, &key.gate, &key.environment));
    let mut outcomes = Vec::new();
    for companion in &planned.companions {
        let outcome = recorded.get(&companion.name).and_then(Json::as_object).and_then(|entry| text_of(entry, "outcome"));
        if let Some(outcome) = outcome {
            outcomes.push(CompanionOutcome {
                package: key.package.clone(),
                gate: key.gate.clone(),
                name: companion.name.clone(),
                outcome: if outcome == "success" { "pass" } else { "fail" }.to_owned(),
                reports: vec![report.clone()],
            });
        }
    }
    outcomes.sort_by(|left, right| left.name.cmp(&right.name));
    outcomes.dedup_by(|left, right| left.name == right.name);
    outcomes
}

/// Writes `bytes` at `relative` under `root`, creating directories.
fn place(root: &Path, relative: &str, bytes: &[u8]) -> Result<(), EvidenceError> {
    write_files(root, &BTreeMap::from([(relative.to_owned(), bytes.to_vec())]))
}

/// Finishes `capture` over a run root holding exactly the bytes the cell
/// uploads, under the names its proof cites. The pending bundle recording
/// stages is private to the capture and discarded: a hosted producer holds
/// no credential, and its artifacts are what protected import records.
#[allow(clippy::too_many_arguments)]
async fn finish_hosted(
    capture: &HostedCapture,
    collection: Option<Vec<u8>>,
    commands: Vec<CommandCapture>,
    run_root: PathBuf,
    outcome: AttemptOutcome,
    companions: Vec<CompanionOutcome>,
    git: &dyn GitObjects,
    inspector: &dyn CheckoutInspector,
) -> Result<capture::Finished, EvidenceError> {
    let context = RepositoryContext::rusty_biscuit();
    let pending = PendingStore::open(&capture.staging.join("hosted-pending"), &context)?;
    let request = FinishRequest {
        staging: capture.staging.clone(),
        session: capture.session.clone(),
        context,
        // Only the discarded private bundle is recorded under this scope.
        scope: Scope::Main,
        reference: format!("refs/heads/{MAIN_BRANCH}"),
        collection,
        commands,
        run_root,
        outcome,
        tools: capture.tools.clone(),
        build: capture.build.clone(),
        archive: capture.archive.clone(),
        companions,
        writes: ProofWrites::Legacy,
        retried: Vec::new(),
    };
    capture::finish(&request, inspector, git, &NativeFiles, &pending).await
}

/// The attempt proof of the cell `request` emits, from its capture: the
/// observation [`build_envelope`] writes, recorded through the shared
/// capture as a collection of its own, with the expected listing renamed to
/// the cell's junit member and companions citing its status. Pass the
/// proof to [`build_envelope_with`] as [`EnvelopeGeneration::V2`]. A failed
/// gate yields a retained failing proof; capture records why an attempt has
/// none. A companion-only cell's proof is toolchain-free: it cites the
/// staged case listing as its listing and records no compiler, target,
/// nextest, or build settings, which a Bash-only row never provisions.
///
/// # Errors
///
/// As [`build_envelope`], and as [`capture::finish`] for a session that
/// does not bind this cell, head, and tree.
pub async fn captured_test_proof(
    request: &EmitRequest<'_>,
    git: &dyn GitObjects,
    capture: &HostedCapture,
    inspector: &dyn CheckoutInspector,
) -> Result<Captured, EvidenceError> {
    let envelope = build_envelope(request, git).await?;
    let envelope = load_strict(&envelope, ENVELOPE_LIMIT).map_err(|problem| refused(format!("the envelope: {problem}")))?;
    let envelope = envelope.as_object().expect("an envelope is an object");
    let environment = text_of(envelope, "environment").expect("an envelope names its environment").to_owned();
    let head = ObjectId(text_of(envelope, "head").expect("an envelope names its head").to_owned());
    let observation = envelope.get("observation").expect("an envelope holds its observation").clone();
    let object = observation.as_object().expect("an observation is an object");
    let id = text_of(object, "observation_id").expect("identified").to_owned();
    let cell = object.get("cell").and_then(Json::as_object).expect("a valid observation has a cell");
    let key = CellKey {
        package: text_of(cell, "package").unwrap_or_default().to_owned(),
        environment: environment.clone(),
        gate: text_of(cell, "gate").unwrap_or_default().to_owned(),
    };
    let tree = git.commit_tree(&head).await?.ok_or_else(|| refused(format!("the head {} has no tree here", head.0)))?;
    let plan = Plan::from_value(
        &load_strict(request.plan, crate::qualification::PLAN_SIZE_LIMIT).map_err(|problem| refused(problem.to_string()))?,
        "the resolved plan",
    )?;
    let bash_only = plan.cell(&key).is_some_and(|planned| planned.companions_only && planned.maintenance_bearing());

    let run_root = capture.staging.join("hosted-run");
    for report in object.get("reports").and_then(Json::as_array).unwrap_or_default() {
        let path = report.as_object().and_then(|report| text_of(report, "path")).unwrap_or_default();
        let bytes = read_file(&request.stage.join(path), MEMBER_LIMIT)?.ok_or_else(|| refused(format!("{path} is not readable")))?;
        place(&run_root, path, &bytes)?;
    }
    // The stage member a proof's listing is, and the run-root name capture
    // cites it by: a companion-only cell's case listing keeps its stage path.
    let (staged_listing, listing) = if bash_only {
        let path = maintenance::listing_path(&key.package, &key.gate);
        (path.clone(), path)
    } else {
        (expected_member(&key.gate), ProofFile::ExpectedListing.name(&key.package, &key.gate))
    };
    if let Some(bytes) = read_file(&request.stage.join(&staged_listing), MEMBER_LIMIT)? {
        place(&run_root, &listing, &bytes)?;
    }
    if let Some(bytes) = request.completion.map(|path| read_file(path, MEMBER_LIMIT)).transpose()?.flatten() {
        place(&run_root, &ProofFile::CompletionRecord.name(&key.package, &key.gate), &bytes)?;
    }
    let status = request.status.map(|path| read_file(path, MEMBER_LIMIT)).transpose()?.flatten();
    if let Some(bytes) = &status {
        place(&run_root, &format!("{}/{STATUS_FILE}", status_artifact(&key.package, &key.gate, &key.environment)), bytes)?;
    }
    let outcome = if request.gate_outcome == "success" { AttemptOutcome::Completed } else { AttemptOutcome::Failed };
    let collection = envelope_collection(&environment, &head.0, &tree.0, &observation).into_bytes();
    let companions = companion_outcomes(&plan, &key, status.as_deref());
    let mut finished =
        finish_hosted(capture, Some(collection), Vec::new(), run_root, outcome, companions, git, inspector).await?;
    let hosted_listing = format!("{}/{staged_listing}", junit_artifact(&key.package, &key.gate, &key.environment));
    let proof = finished.proofs.remove(&id).map(|mut proof| {
        if let Selection::Tests { listing: named, .. } = &mut proof.coverage.selection
            && *named == listing
        {
            named.clone_from(&hosted_listing);
        }
        for reference in &mut proof.coverage.references {
            if reference.name == listing {
                reference.name.clone_from(&hosted_listing);
            }
        }
        proof.coverage.references.sort_by(|left, right| left.name.cmp(&right.name));
        proof
    });
    Ok(Captured { proof, unproved: finished.unproved, after_failures: finished.after_failures })
}

/// The attempt proof of a finished lint or check cell, from its capture:
/// the command observation import will assemble from the cell's status and
/// completion record, recorded through the shared capture. Write it with
/// [`proof_document`] as the [`ATTEMPT_PROOF_FILE`] of the cell's
/// [`attempt_proof_artifact`]. A failed command yields a retained failing
/// proof.
///
/// # Errors
///
/// `InvalidInput` for an invalid plan, an unplanned or non-command cell, a
/// checkout that is not the plan's head, an unreadable status, or a status
/// that records neither a success nor a failure; as [`capture::finish`]
/// for a session that does not bind this cell.
pub async fn captured_command_proof(
    request: &CommandProofRequest<'_>,
    git: &dyn GitObjects,
    capture: &HostedCapture,
    inspector: &dyn CheckoutInspector,
) -> Result<Captured, EvidenceError> {
    let plan_value = load_strict(request.plan, crate::qualification::PLAN_SIZE_LIMIT)
        .map_err(|problem| refused(format!("the resolved plan is invalid: {problem}")))?;
    let plan = Plan::from_value(&plan_value, "the resolved plan")?;
    let parts: Vec<&str> = request.cell.rsplitn(3, '/').collect();
    let [gate, environment, package] = parts.as_slice() else {
        return Err(refused(format!("'{}' is not package/environment/gate", request.cell)));
    };
    let key = CellKey { package: (*package).to_owned(), environment: (*environment).to_owned(), gate: (*gate).to_owned() };
    let Some(planned) = plan.cell(&key) else {
        return Err(refused(format!("{} is not a cell of the resolved plan", request.cell)));
    };
    if !matches!(key.gate.as_str(), "lint" | "check") {
        return Err(refused(format!("{} is not a lint or check cell", request.cell)));
    }
    let head = plan_value.as_object().and_then(|plan| text_of(plan, "head")).unwrap_or_default().to_owned();
    if request.checkout.0 != head {
        return Err(refused(format!("the checkout is {}, the plan tested {head}", request.checkout.0)));
    }
    let head = ObjectId(head);
    let tree = git.commit_tree(&head).await?.ok_or_else(|| refused(format!("the head {} has no tree here", head.0)))?;
    let status_name = status_artifact(&key.package, &key.gate, &key.environment);
    let status = read_file(request.status, MEMBER_LIMIT)?
        .ok_or_else(|| refused(format!("{} is not readable", request.status.display())))?;
    let Some(outcome) = status_outcome(&status, &format!("{status_name}/{STATUS_FILE}")).map_err(refused)? else {
        return Err(refused(format!("{} records neither a success nor a failure; unfinished work earns no proof", request.cell)));
    };
    let completion_name = completion_artifact(&key.package, &key.gate, &key.environment);
    let completion = request.completion.map(|path| read_file(path, MEMBER_LIMIT)).transpose()?.flatten();
    let run = CommandRun { workflow: request.run.workflow.clone(), run_id: request.run.run_id.clone(), attempt: request.run.attempt };
    let context = RepositoryContext::rusty_biscuit();
    let body = command_body(
        git,
        &context,
        &plan,
        planned,
        &head.0,
        &tree.0,
        run,
        outcome,
        artifact_ref(&status_name, STATUS_FILE, &status),
        completion.as_deref().map(|bytes| artifact_ref(&completion_name, COMPLETION_FILE, bytes)),
    )
    .await?;
    let observation = CommandObservation::new(body).map_err(|error| error.into_input_error("the command observation"))?;
    let run_root = capture.staging.join("hosted-run");
    place(&run_root, &format!("{status_name}/{STATUS_FILE}"), &status)?;
    if let Some(bytes) = &completion {
        place(&run_root, &format!("{completion_name}/{COMPLETION_FILE}"), bytes)?;
    }
    let commands = vec![CommandCapture { observation: observation.canonical().into_bytes(), argv: request.argv.clone(), build: None }];
    let attempt = if outcome == "pass" { AttemptOutcome::Completed } else { AttemptOutcome::Failed };
    let companions = companion_outcomes(&plan, &key, Some(&status));
    let mut finished = finish_hosted(capture, None, commands, run_root, attempt, companions, git, inspector).await?;
    Ok(Captured {
        proof: finished.proofs.remove(observation.id()),
        unproved: finished.unproved,
        after_failures: finished.after_failures,
    })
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
    /// `/actions/runs/{run}/attempts/{attempt}/jobs?per_page=100&page={page}`:
    /// the jobs of that exact attempt, including jobs retained from an
    /// earlier attempt (their `run_attempt` is the earlier one).
    async fn attempt_jobs_page(&self, run: u64, attempt: u64, page: usize) -> Result<Json, EvidenceError>;
    /// `/pulls/{number}`.
    async fn pull_request(&self, number: u64) -> Result<Json, EvidenceError>;
    /// `/commits/{sha}/pulls?per_page=100`.
    async fn commit_pulls(&self, sha: &str) -> Result<Json, EvidenceError>;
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
pub(crate) fn shape(source: &str, pointer: &str, detail: &str) -> String {
    format!("GitHub {source}: {pointer} {detail}")
}

pub(crate) fn field<'a>(object: &'a Object, source: &str, pointer: &str, name: &str) -> Result<&'a Json, String> {
    match object.get(name) {
        None => Err(shape(source, &format!("{pointer}/{name}"), "is absent")),
        Some(Json::Null) => Err(shape(source, &format!("{pointer}/{name}"), "is null")),
        Some(value) => Ok(value),
    }
}

pub(crate) fn object_at<'a>(object: &'a Object, source: &str, pointer: &str, name: &str) -> Result<&'a Object, String> {
    field(object, source, pointer, name)?
        .as_object()
        .ok_or_else(|| shape(source, &format!("{pointer}/{name}"), "must be an object"))
}

pub(crate) fn text_at(object: &Object, source: &str, pointer: &str, name: &str) -> Result<String, String> {
    let value = field(object, source, pointer, name)?;
    match value.as_str() {
        Some(text) if !text.is_empty() => Ok(text.to_owned()),
        Some(_) => Err(shape(source, &format!("{pointer}/{name}"), "is empty")),
        None => Err(shape(source, &format!("{pointer}/{name}"), "must be a string")),
    }
}

pub(crate) fn id_at(object: &Object, source: &str, pointer: &str, name: &str) -> Result<u64, String> {
    field(object, source, pointer, name)?
        .as_u64()
        .filter(|id| *id > 0)
        .ok_or_else(|| shape(source, &format!("{pointer}/{name}"), "must be a positive integer"))
}

pub(crate) fn root<'a>(value: &'a Json, source: &str) -> Result<&'a Object, String> {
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

impl RunPull {
    fn list(value: &Json, source: &str, pointer: &str) -> Result<Vec<Self>, String> {
        let pulls = value.as_array().ok_or_else(|| shape(source, pointer, "must be a list"))?;
        let parse = |(index, pull): (usize, &Json)| {
            let pointer = format!("{pointer}/{index}");
            let pull = pull.as_object().ok_or_else(|| shape(source, &pointer, "must be an object"))?;
            let head = object_at(pull, source, &pointer, "head")?;
            let base = object_at(pull, source, &pointer, "base")?;
            let base_repo = object_at(base, source, &format!("{pointer}/base"), "repo")?;
            Ok(Self {
                number: id_at(pull, source, &pointer, "number")?,
                head_sha: text_at(head, source, &format!("{pointer}/head"), "sha")?,
                head_ref: text_at(head, source, &format!("{pointer}/head"), "ref")?,
                base_repository_id: id_at(base_repo, source, &format!("{pointer}/base/repo"), "id")?,
            })
        };
        pulls.iter().enumerate().map(parse).collect()
    }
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
        let pull_requests = RunPull::list(field(run, source, "", "pull_requests")?, source, "/pull_requests")?;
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

/// Every artifact of `run`, page by page, up to [`ARTIFACT_MAX_PAGES`]. The
/// listing is complete when it holds the page's `total_count` artifacts, so
/// a full last page ends it without another request.
///
/// # Errors
///
/// A located message when a page cannot be read or is malformed (including
/// an absent or non-integer `total_count`), a page holds more than
/// [`PAGE_SIZE`] artifacts, the listing ends short of `total_count` or
/// exceeds it, or `total_count` is more than the pages hold.
pub async fn list_artifacts(source: &dyn RunArtifacts, run: u64) -> Result<Vec<ArtifactFacts>, String> {
    let capacity = ARTIFACT_MAX_PAGES * PAGE_SIZE;
    let mut found = Vec::new();
    for page in 1..=ARTIFACT_MAX_PAGES {
        let label = format!("/actions/runs/{run}/artifacts page {page}");
        let body = source.artifact_page(run, page).await.map_err(|error| error.to_string())?;
        let root = root(&body, &label)?;
        let total = field(root, &label, "", "total_count")?
            .as_u64()
            .ok_or_else(|| shape(&label, "/total_count", "must be a non-negative integer"))?;
        if total > capacity as u64 {
            return Err(format!("run {run} has {total} artifacts, more than {capacity}"));
        }
        let batch = field(root, &label, "", "artifacts")?
            .as_array()
            .ok_or_else(|| shape(&label, "/artifacts", "must be a list"))?;
        if batch.len() > PAGE_SIZE {
            return Err(shape(&label, "/artifacts", &format!("holds more than {PAGE_SIZE} artifacts")));
        }
        for (index, artifact) in batch.iter().enumerate() {
            found.push(ArtifactFacts::parse(artifact, &label, &format!("/artifacts/{index}"))?);
        }
        let listed = found.len() as u64;
        if listed > total || (listed < total && batch.len() < PAGE_SIZE) {
            return Err(shape(&label, "/total_count", &format!("is {total}, but {listed} artifacts are listed")));
        }
        if listed == total {
            return Ok(found);
        }
    }
    Err(format!("run {run} has more than {capacity} artifacts"))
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
    /// Attempt proofs by observation ID: version-2 envelopes' test proofs,
    /// bound to [`Self::collection`] as their original collection, and the
    /// command proofs of [`attempt_proof_artifact`]s, bound to the run.
    pub attempt_proofs: BTreeMap<String, AttemptProof>,
    /// The bytes those proofs cite, by reference name, each checked against
    /// the run's artifact member it names.
    pub proof_members: BTreeMap<String, Vec<u8>>,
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
    /// The plan's canonical re-serialization, which is what anchors store.
    pub plan_bytes: Option<Vec<u8>>,
    /// The plan member's bytes exactly as uploaded: an artifact binding's
    /// `plan_sha256` is the digest of these, not of [`Self::plan_bytes`].
    pub plan_member: Option<Vec<u8>>,
    /// The run's artifacts GitHub lists under this run and head.
    pub listing: Vec<ArtifactFacts>,
    pub groups: Vec<ValidatedGroup>,
    /// One reason per rejected artifact or member; never repaired.
    pub rejected: Vec<String>,
    pub digests: Vec<ArchiveDigest>,
}

type Members = BTreeMap<String, Vec<u8>>;

/// GitHub's facts of `run_id` (at `attempt`, or the latest), and the
/// document they were read from, after the run-level checks every import
/// shares: the run asked for, a completed same-repository `ci.yml` run of
/// an imported event, with a full head object ID.
///
/// # Errors
///
/// `Unlisted` when the facts cannot be read; `Refused` otherwise.
pub(crate) async fn admitted_run(
    source: &dyn RunArtifacts,
    context: &RepositoryContext,
    run_id: u64,
    attempt: Option<u64>,
) -> Result<(RunFacts, Json), IngestFailure> {
    let unlisted = |error: EvidenceError| IngestFailure::Unlisted(error.to_string());
    let label = match attempt {
        Some(attempt) => format!("/actions/runs/{run_id}/attempts/{attempt}"),
        None => format!("/actions/runs/{run_id}"),
    };
    let document = source.run(run_id, attempt).await.map_err(unlisted)?;
    let run = RunFacts::parse(&document, &label).map_err(IngestFailure::Unlisted)?;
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
    Ok((run, document))
}

/// Downloads, digest-checks, and unpacks artifacts once each.
///
/// GitHub lists every attempt's uploads of a run together, so a name that
/// carries no attempt (`observation-*`, `junit-*`, `completion-*`,
/// `status-*`, `attempt-proof-*`, and a pull-request run's
/// [`PLAN_ARTIFACT`]) is listed once per attempt that uploaded it. Readers choose among those uploads by what their content proves about
/// the attempt that wrote it, never by listing position or age.
struct Archives<'a> {
    source: &'a dyn RunArtifacts,
    listing: Vec<ArtifactFacts>,
    /// By artifact ID.
    unpacked: BTreeMap<u64, Result<Members, String>>,
    digests: Vec<ArchiveDigest>,
}

/// What the uploads of an artifact hold for one cited member.
enum Cited {
    /// The run lists no upload of the artifact.
    Unlisted,
    /// No upload holds the member.
    Absent,
    /// Uploads hold the member, none with the cited bytes.
    Differs,
    Held(Vec<u8>),
}

impl Archives<'_> {
    /// Every listed upload of `name`, in listing order.
    fn uploads(&self, name: &str) -> Vec<ArtifactFacts> {
        self.listing.iter().filter(|artifact| artifact.name == name).cloned().collect()
    }

    async fn upload(&mut self, artifact: &ArtifactFacts, member_limit: usize) -> Result<&Members, String> {
        if !self.unpacked.contains_key(&artifact.id) {
            let result = if artifact.expired {
                Err(format!("{}: has expired; proof is missing", artifact.name))
            } else {
                self.fetch(artifact, member_limit).await
            };
            self.unpacked.insert(artifact.id, result);
        }
        match &self.unpacked[&artifact.id] {
            Ok(members) => Ok(members),
            Err(reason) => Err(reason.clone()),
        }
    }

    /// `member` of an upload of `name` whose bytes `wanted` accepts. `wanted`
    /// checks the digest an attempt-bound document recorded, so every upload
    /// it accepts holds the same bytes and the other attempts' uploads are
    /// passed over. A download failure is returned only when no upload
    /// holds accepted bytes.
    async fn cited(&mut self, name: &str, member: &str, member_limit: usize, wanted: impl Fn(&[u8]) -> bool) -> Result<Cited, String> {
        let uploads = self.uploads(name);
        if uploads.is_empty() {
            return Ok(Cited::Unlisted);
        }
        let (mut failure, mut held) = (None, false);
        for upload in &uploads {
            match self.upload(upload, member_limit).await {
                Ok(members) => {
                    if let Some(bytes) = members.get(member) {
                        if wanted(bytes) {
                            return Ok(Cited::Held(bytes.clone()));
                        }
                        held = true;
                    }
                }
                Err(reason) => {
                    failure.get_or_insert(reason);
                }
            }
        }
        match failure {
            Some(reason) => Err(reason),
            None if held => Ok(Cited::Differs),
            None => Ok(Cited::Absent),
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

/// One artifact's members under ingestion's archive limit and GitHub digest
/// check.
pub(crate) async fn artifact_members(
    source: &dyn RunArtifacts, artifact: &ArtifactFacts, member_limit: usize,
) -> Result<BTreeMap<String, Vec<u8>>, String> {
    let mut archives = Archives { source, listing: vec![artifact.clone()], unpacked: BTreeMap::new(), digests: Vec::new() };
    archives.fetch(artifact, member_limit).await
}

/// One envelope's problem, or `None`: `hosted_observations._envelope_problem`
/// plus the run, plan, and artifact bindings only the import can check.
struct Binding<'a> {
    run: &'a RunFacts,
    /// [`Collected::head`].
    head: &'a str,
    /// [`Collected::tree`].
    tree: &'a str,
    plan_value: &'a Json,
    plan: &'a Plan,
    /// SHA-256 of [`Collected::plan_member`], which status bindings name.
    plan_sha256: &'a str,
    /// The attempt's exact-attempt jobs; listed only when some artifact name
    /// repeats, because only then must a status binding's producer be found.
    jobs: &'a [run_records::JobFacts],
}

impl Binding<'_> {
    /// The envelope's environment, observation, and (version 2) attempt
    /// proofs.
    fn envelope(&self, document: &Json) -> Result<(String, Json, BTreeMap<String, AttemptProof>), String> {
        let Some(envelope) = document.as_object() else {
            return Err("not an observation envelope".to_owned());
        };
        let Some(version) = envelope.get("schema_version") else {
            return Err("not an observation envelope".to_owned());
        };
        let proofs = match version.as_number().and_then(|number| number.integer_text()) {
            Some("1") => false,
            Some("2") => true,
            _ => {
                return Err(format!(
                    "envelope version {} is not {ENVELOPE_VERSION} or {PROOF_ENVELOPE_VERSION}",
                    canonical(version)
                ));
            }
        };
        let keys: BTreeSet<String> = envelope.iter().map(|(key, _)| key.to_string_lossy()).collect();
        let mut wanted: BTreeSet<String> = ["schema_version", "environment", "head", "observation"].map(str::to_owned).into();
        if proofs {
            wanted.insert("attempt_proofs".to_owned());
        }
        if keys != wanted {
            return Err(if proofs {
                "not a version-2 observation envelope: it needs exactly attempt_proofs besides the version-1 fields".to_owned()
            } else {
                "not an observation envelope".to_owned()
            });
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
        let mut attempt_proofs = BTreeMap::new();
        if let Some(map) = envelope.get("attempt_proofs") {
            attempt_proofs = read_proofs(map, "/attempt_proofs").map_err(|problems| problems[0].to_string())?;
            let id = text_of(observation_object, "observation_id").expect("a valid observation has an ID");
            let collection = envelope_collection_id(environment, self.head, self.tree, observation);
            for (key_id, proof) in &attempt_proofs {
                let subject = if key_id == id {
                    ProofSubject::Test { cell: &key, collections: vec![(&collection, self.head, self.tree)] }
                } else {
                    ProofSubject::Orphan
                };
                if let Some(problem) = subject_problems("/attempt_proofs", key_id, proof, &subject).first() {
                    return Err(problem.to_string());
                }
            }
        }
        Ok((environment.to_owned(), observation.clone(), attempt_proofs))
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
    let (run, _) = admitted_run(source, context, run_id, attempt).await?;
    let refuse = |reason: String| Err(IngestFailure::Refused(format!("run {run_id}: {reason}")));
    let main_run = MAIN_EVENTS.contains(&run.event.as_str());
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
    if listing.iter().any(|artifact| artifact.name == WRITES_REFUSED_ARTIFACT) {
        return refuse(format!("its activation decision withheld evidence writes ({WRITES_REFUSED_ARTIFACT}), so none of its artifacts is evidence"));
    }
    let mut archives = Archives { source, listing, unpacked: BTreeMap::new(), digests: Vec::new() };
    let mut collected = Collected {
        run: run.clone(),
        scope,
        head_ref: run.head_branch.clone(),
        head: run.head_sha.clone(),
        tree,
        plan: None,
        plan_bytes: None,
        plan_member: None,
        listing: Vec::new(),
        groups: Vec::new(),
        rejected,
        digests: Vec::new(),
    };
    collected.listing = archives.listing.clone();

    let mut jobs = None;
    let plan_upload = match plan_artifact(&mut archives, &run, main_run, &mut jobs).await? {
        Ok(Some(upload)) => upload,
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
    let plan_name = plan_upload.name.clone();
    let (plan_value, plan_member) = match plan_of(&mut archives, &plan_upload).await {
        Ok(plan) => plan,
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
                collected.rejected.push(format!("{plan_name}/{PLAN_MEMBER}: {reason}"));
                collected.digests = archives.digests;
                return Ok(collected);
            }
        }
    }
    let (head, tree) = (collected.head.clone(), collected.tree.clone());
    collected.plan_bytes = Some(canonical(&plan_value).into_bytes());
    collected.plan_member = Some(plan_member);
    let plan = Plan::from_value(&plan_value, &plan_name).expect("plan_of validated it");
    let plan_sha256 = biscuit_hash::sha256_hash_bytes(collected.plan_member.as_deref().expect("set above"));
    let jobs = match jobs {
        Some(jobs) => jobs,
        None if repeats_a_name(&archives.listing) => {
            run_records::list_attempt_jobs(source, run.id, run.attempt).await.map_err(IngestFailure::Unlisted)?
        }
        None => Vec::new(),
    };
    let binding = Binding { run: &run, head: &head, tree: &tree.0, plan_value: &plan_value, plan: &plan, plan_sha256: &plan_sha256, jobs: &jobs };

    let mut groups: BTreeMap<String, ValidatedGroup> = BTreeMap::new();
    let mut observations: BTreeMap<String, Vec<Json>> = BTreeMap::new();
    let mut observation_names: Vec<String> = Vec::new();
    for artifact in archives.listing.iter().filter(|artifact| artifact.name.starts_with("observation-")) {
        if !observation_names.contains(&artifact.name) {
            observation_names.push(artifact.name.clone());
        }
    }
    for name in observation_names {
        match observations_of(&mut archives, &binding, &name).await {
            Ok(found) => {
                for FoundObservation { environment, observation, files, proofs, proof_members } in found {
                    let group = groups.entry(environment.clone()).or_insert_with(|| empty_group(&environment));
                    let id = observation.as_object().and_then(|object| text_of(object, "observation_id")).unwrap_or_default().to_owned();
                    let conflict = files.iter().chain(&proof_members)
                        .any(|(path, bytes)| group.files.get(path).or(group.proof_members.get(path)).is_some_and(|held| held != bytes));
                    if conflict {
                        collected.rejected.push(format!("{name}: cites a file another observation of the run cites with other bytes"));
                        continue;
                    }
                    let mut merged = group.attempt_proofs.clone();
                    if proofs.into_iter().any(|(id, proof)| merge_proof(&mut merged, id, proof).is_err()) {
                        collected.rejected.push(format!("{name}: holds an attempt proof of {id} that differs from another envelope's"));
                        continue;
                    }
                    group.attempt_proofs = merged;
                    group.proof_members.extend(proof_members);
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
            Ok(Some((evidence, proof))) => {
                let group = groups
                    .entry(planned.cell.environment.clone())
                    .or_insert_with(|| empty_group(&planned.cell.environment));
                if let Some((proof, members)) = proof {
                    let conflict = members.iter().any(|(name, bytes)| group.proof_members.get(name).is_some_and(|held| held != bytes));
                    if conflict || merge_proof(&mut group.attempt_proofs, evidence.observation.id().to_owned(), proof).is_err() {
                        collected.rejected.push(format!(
                            "{}: its attempt proof conflicts with another of the run",
                            attempt_proof_artifact(&planned.cell.package, &planned.cell.gate, &planned.cell.environment)
                        ));
                        continue;
                    }
                    group.proof_members.extend(members);
                }
                group.commands.push(evidence);
            }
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
        let text = canonical(&document);
        // Import assembles the original collection, so each test proof is
        // bound to it here; the envelope could name only its own
        // observation. A command proof keeps its run.
        let collection = identity(&text);
        for proof in group.attempt_proofs.values_mut() {
            if matches!(proof.binding.original, OriginalContext::Collection(_)) {
                proof.binding.original = OriginalContext::Collection(collection.clone());
            }
        }
        group.collection = text.into_bytes();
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
        attempt_proofs: BTreeMap::new(),
        proof_members: BTreeMap::new(),
    }
}

fn repeats_a_name(listing: &[ArtifactFacts]) -> bool {
    let mut names = BTreeSet::new();
    !listing.iter().all(|artifact| names.insert(artifact.name.as_str()))
}

/// Which upload holds `run`'s plan, as seen by `run.attempt` (the requested
/// attempt, or the run's latest): [`PLAN_ARTIFACT`] when listed, and when it
/// is listed more than once the upload [`attempt_plan`] selects; otherwise,
/// for a `main` run that lists a `ci-resolved-plan-<k>`, the one
/// [`run_records::select_artifact`] picks for [`PLAN_JOB`] in that attempt's
/// job listing. A retained scope job's plan is trusted only through the
/// tested-head checks [`collect_run`] applies to every plan. An unavailable
/// selection is a rejection, never a fallback to another attempt's plan.
///
/// `jobs` receives the attempt's exact-attempt job listing when selecting a
/// repeated [`PLAN_ARTIFACT`] needed it.
///
/// `Ok(Ok(None))` when the run uploaded no plan (it planned nothing to
/// import); `Ok(Err(reason))` when no plan may be read.
///
/// # Errors
///
/// `Unlisted` when the attempt's jobs cannot be listed.
async fn plan_artifact(
    archives: &mut Archives<'_>, run: &RunFacts, main_run: bool, jobs: &mut Option<Vec<run_records::JobFacts>>,
) -> Result<Result<Option<ArtifactFacts>, String>, IngestFailure> {
    match archives.uploads(PLAN_ARTIFACT).as_slice() {
        [] => {}
        [only] => return Ok(Ok(Some(only.clone()))),
        uploads => {
            let listed = run_records::list_attempt_jobs(archives.source, run.id, run.attempt).await.map_err(IngestFailure::Unlisted)?;
            let selected = attempt_plan(archives, run, &listed, uploads).await.map(Some);
            *jobs = Some(listed);
            return Ok(selected);
        }
    }
    let scoped = archives.listing.iter().any(|artifact| run_records::uploaded_by(&artifact.name, PLAN_ARTIFACT).is_some());
    if !main_run || !scoped {
        return Ok(Ok(None));
    }
    let jobs = run_records::list_attempt_jobs(archives.source, run.id, run.attempt).await.map_err(IngestFailure::Unlisted)?;
    Ok(match run_records::select_artifact(run, &jobs, &archives.listing, PLAN_ARTIFACT, Producer::Name(PLAN_JOB)) {
        run_records::Selection::Current(artifact) | run_records::Selection::Retained { artifact, .. } => Ok(Some(artifact)),
        run_records::Selection::Unavailable(reason) => Err(reason),
    })
}

/// Of several `uploads` of [`PLAN_ARTIFACT`] (a pull-request run whose scope
/// job ran again when all its jobs were rerun), the one holding the plan
/// `run`'s attempt is bound to. Uploads holding identical plan bytes are one
/// plan. Otherwise every attempt-bound document of the attempt names the
/// plan it was produced under: an observation envelope whose producer is this
/// run and attempt binds the plan's value (`scope_identity`), and a status
/// `binding.json` of this run and attempt, listing its members exactly and
/// naming a producer job that ran in this attempt (`jobs`), binds the plan's
/// exact bytes (`plan_sha256`). The plan read is the one every such claim
/// accepts; no claim, or claims that accept no plan or plans with different
/// bytes, refuse it. A claim only selects: [`collect_run`] checks every
/// artifact against the selected plan in full. Listing order and age never
/// decide.
async fn attempt_plan(
    archives: &mut Archives<'_>, run: &RunFacts, jobs: &[run_records::JobFacts], uploads: &[ArtifactFacts],
) -> Result<ArtifactFacts, String> {
    let refuse = |reason: &str| format!("{PLAN_ARTIFACT}: the run lists it {} times and {reason}", uploads.len());
    let mut plans = Vec::new();
    for upload in uploads {
        let members = archives.upload(upload, crate::qualification::PLAN_SIZE_LIMIT).await.map_err(|reason| refuse(&reason))?;
        let bytes = members.get(PLAN_MEMBER).cloned().ok_or_else(|| refuse(&format!("an upload holds no {PLAN_MEMBER}")))?;
        plans.push((upload, bytes));
    }
    if plans.iter().all(|(_, bytes)| *bytes == plans[0].1) {
        return Ok(plans[0].0.clone());
    }

    let (mut values, mut digests) = (BTreeSet::new(), BTreeSet::new());
    let candidates = archives.listing.iter().filter(|artifact| artifact.name.starts_with("observation-") || artifact.name.starts_with("status-")).cloned().collect::<Vec<_>>();
    for artifact in &candidates {
        if artifact.name.starts_with("observation-") {
            let Ok(members) = archives.upload(artifact, ENVELOPE_LIMIT).await else { continue };
            for bytes in members.values() {
                if let Some(scope) = envelope_plan(bytes, run) {
                    values.insert(scope);
                }
            }
        } else {
            let Ok(members) = archives.upload(artifact, MEMBER_LIMIT).await else { continue };
            if let Some(digest) = status_plan(members, &artifact.name, run, jobs) {
                digests.insert(digest);
            }
        }
    }
    if values.is_empty() && digests.is_empty() {
        return Err(refuse(&format!("no verified binding of attempt {} names one of its plans", run.attempt)));
    }
    let accepted: Vec<&(&ArtifactFacts, Vec<u8>)> = plans
        .iter()
        .filter(|(_, bytes)| {
            let digest = biscuit_hash::sha256_hash_bytes(bytes);
            let value = load_strict(bytes, crate::qualification::PLAN_SIZE_LIMIT).ok().map(|value| identity(&canonical(&value)));
            digests.iter().all(|claimed| *claimed == digest) && values.iter().all(|claimed| Some(claimed) == value.as_ref())
        })
        .collect();
    match accepted.as_slice() {
        [] => Err(refuse(&format!("attempt {}'s bindings accept none of its uploads", run.attempt))),
        [(upload, bytes), rest @ ..] if rest.iter().all(|(_, other)| other == bytes) => Ok((*upload).clone()),
        _ => Err(refuse(&format!("attempt {}'s bindings accept uploads with different bytes; they cannot be told apart", run.attempt))),
    }
}

/// The `scope_identity` an observation envelope binds, when its producer is
/// `run`'s attempt.
fn envelope_plan(bytes: &[u8], run: &RunFacts) -> Option<String> {
    let document = load_strict(bytes, ENVELOPE_LIMIT).ok()?;
    let observation = document.as_object()?.get("observation")?.as_object()?.clone();
    let producer = observation.get("producer")?.as_object()?.clone();
    let ours = text_of(&producer, "run_id") == Some(run.id.to_string().as_str()) && producer.get("attempt")?.as_u64() == Some(run.attempt);
    ours.then(|| text_of(&observation, "scope_identity").map(str::to_owned)).flatten()
}

/// The `plan_sha256` a status upload's `binding.json` binds, when it is a
/// binding of `run`'s attempt that lists the upload's members exactly and
/// names a producer job that ran in that attempt.
fn status_plan(members: &Members, name: &str, run: &RunFacts, jobs: &[run_records::JobFacts]) -> Option<String> {
    let bytes = members.get(run_records::BINDING_MEMBER)?;
    let claimed = run_records::ArtifactBinding::parse(bytes, name).ok()?;
    let ours = claimed.run_id == run.id && claimed.source_attempt == run.attempt && claimed.artifact == name;
    let held = ours
        && claimed.check_members(members, name).is_ok()
        && run_records::bound_producer(&claimed, run.attempt, jobs, run.attempt, name).is_ok();
    held.then_some(claimed.plan_sha256)
}

/// The resolved plan in `upload`, validated, and its member's bytes as
/// uploaded. [`collect_run`] binds its head.
async fn plan_of(archives: &mut Archives<'_>, upload: &ArtifactFacts) -> Result<(Json, Vec<u8>), String> {
    let name = &upload.name;
    let members = archives.upload(upload, crate::qualification::PLAN_SIZE_LIMIT).await?;
    let bytes = members
        .get(PLAN_MEMBER)
        .ok_or_else(|| format!("{name}: holds no {PLAN_MEMBER}, so no cell can be bound to a plan"))?;
    let value = load_strict(bytes, crate::qualification::PLAN_SIZE_LIMIT)
        .map_err(|problem| format!("{name}/{PLAN_MEMBER}: {problem}"))?;
    Plan::from_value(&value, name).map_err(|error| error.to_string())?;
    Ok((value, bytes.clone()))
}

pub(crate) fn is_object_id(text: &str) -> bool {
    crate::contracts::git_object(&Json::string(text), "/sha").is_ok()
}

/// The one same-repository pull request a pull-request run names, checked
/// against `/pulls/{number}`. GitHub empties a run's list once its pull request
/// closes, so a run that names none is matched by its head commit instead.
async fn pull_request_of(source: &dyn RunArtifacts, context: &RepositoryContext, run: &RunFacts) -> Result<u64, IngestFailure> {
    let unlisted = |error: EvidenceError| IngestFailure::Unlisted(error.to_string());
    let refuse = |reason: String| Err(IngestFailure::Refused(format!("run {}: {reason}", run.id)));
    let mut named = run.pull_requests.clone();
    if named.is_empty() {
        let label = format!("/commits/{}/pulls", run.head_sha);
        let listed = source.commit_pulls(&run.head_sha).await.map_err(unlisted)?;
        named = RunPull::list(&listed, &label, "").map_err(IngestFailure::Unlisted)?;
        named.retain(|pull| pull.head_sha == run.head_sha && pull.head_ref == run.head_branch);
    }
    let pulls: Vec<&RunPull> = named.iter().filter(|pull| pull.base_repository_id == context.repository_id).collect();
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
pub(crate) async fn main_tip(source: &dyn RunArtifacts) -> Result<ObjectId, IngestFailure> {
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
pub(crate) async fn main_history(git: &dyn GitObjects, head: &ObjectId, tip: &ObjectId) -> Result<Result<(), String>, IngestFailure> {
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
pub(crate) async fn github_tree(source: &dyn RunArtifacts, git: &dyn GitObjects, commit: &ObjectId) -> Result<ObjectId, IngestFailure> {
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
pub(crate) async fn tested_head(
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

/// One envelope's environment, observation, the files it cites, its attempt
/// proof (version 2), and the artifact members that proof cites.
struct FoundObservation {
    environment: String,
    observation: Json,
    files: BTreeMap<String, Vec<u8>>,
    proofs: BTreeMap<String, AttemptProof>,
    proof_members: BTreeMap<String, Vec<u8>>,
}

/// Every envelope of one observation artifact, each bound to its
/// artifact's name and with every report and proof digest checked against
/// the run's own junit and completion artifacts. When the run lists the
/// name more than once, the envelopes come from the upload
/// [`attempt_observation`] selects, and each cited member from an upload
/// holding the bytes the observation recorded.
async fn observations_of(archives: &mut Archives<'_>, binding: &Binding<'_>, name: &str) -> Result<Vec<FoundObservation>, String> {
    let upload = match archives.uploads(name).as_slice() {
        [] => return Ok(Vec::new()),
        [only] => only.clone(),
        uploads => attempt_observation(archives, binding.run, name, uploads).await?,
    };
    let members = archives.upload(&upload, ENVELOPE_LIMIT).await?.clone();
    let mut found = Vec::new();
    for (member, bytes) in &members {
        let place = format!("{name}/{member}");
        if member.contains('/') || !member.ends_with(".json") {
            return Err(format!("{place}: is not a top-level envelope file"));
        }
        let document = load_strict(bytes, ENVELOPE_LIMIT).map_err(|problem| format!("{place}: unreadable: {problem}"))?;
        let (environment, observation, proofs) = binding.envelope(&document).map_err(|reason| format!("{place}: {reason}"))?;
        let object = observation.as_object().expect("validated");
        let cell = object.get("cell").and_then(Json::as_object).expect("validated");
        let (package, gate) = (text_of(cell, "package").unwrap_or_default(), text_of(cell, "gate").unwrap_or_default());
        if observation_artifact(package, gate, &environment) != name {
            return Err(format!("{place}: observes {package}/{environment}/{gate}, which is not the cell its artifact names"));
        }
        let junit_name = junit_artifact(package, gate, &environment);
        if archives.uploads(&junit_name).is_empty() {
            return Err(format!("{place}: the run has no {junit_name} artifact"));
        }
        let mut files = BTreeMap::new();
        for report in object.get("reports").and_then(Json::as_array).unwrap_or_default() {
            let report = report.as_object().expect("validated");
            let path = text_of(report, "path").unwrap_or_default();
            let (digest, length) = (text_of(report, "sha256"), report.get("bytes").and_then(Json::as_u64));
            let wanted = |held: &[u8]| Some(biscuit_hash::sha256_hash_bytes(held).as_str()) == digest && Some(held.len() as u64) == length;
            match archives.cited(&junit_name, path, MEMBER_LIMIT, wanted).await.map_err(|reason| format!("{place}: {reason}"))? {
                Cited::Held(held) => {
                    files.insert(path.to_owned(), held);
                }
                Cited::Unlisted | Cited::Absent => return Err(format!("{place}: {junit_name} has no {path}")),
                Cited::Differs => return Err(format!("{place}: {path} differs from the digest the observation recorded")),
            }
        }
        if let Some(proof) = object.get("proof").and_then(Json::as_object) {
            // A companion-only cell's listing is its staged case listing.
            let key = CellKey { package: package.to_owned(), environment: environment.clone(), gate: gate.to_owned() };
            let listing_name = match binding.plan.cell(&key) {
                Some(planned) if planned.companions_only && planned.maintenance_bearing() => maintenance::listing_path(package, gate),
                _ => expected_member(gate),
            };
            let digest = text_of(proof, "expected_listing_digest");
            let wanted = |held: &[u8]| Some(biscuit_hash::sha256_hash_bytes(held).as_str()) == digest;
            let Cited::Held(listing) = archives.cited(&junit_name, &listing_name, MEMBER_LIMIT, wanted).await.map_err(|reason| format!("{place}: {reason}"))? else {
                return Err(format!("{place}: {listing_name} is absent or differs from the proof"));
            };
            files.insert(crate::qualification::ProofFile::ExpectedListing.name(package, gate), listing);
            if let Some(digest) = text_of(proof, "completion_record_digest") {
                let completion_name = completion_artifact(package, gate, &environment);
                let wanted = |held: &[u8]| biscuit_hash::sha256_hash_bytes(held) == digest;
                match archives.cited(&completion_name, COMPLETION_FILE, MEMBER_LIMIT, wanted).await.map_err(|reason| format!("{place}: {reason}"))? {
                    Cited::Held(bytes) => {
                        files.insert(crate::qualification::ProofFile::CompletionRecord.name(package, gate), bytes);
                    }
                    _ => return Err(format!("{place}: {completion_name}/{COMPLETION_FILE} is absent or differs from the proof")),
                }
            }
        }
        let mut proof_members = BTreeMap::new();
        for reference in proofs.values().flat_map(|proof| &proof.coverage.references) {
            let Some((artifact, member)) = proof_member(&reference.name, package, gate, &environment) else {
                return Err(format!("{place}: its attempt proof cites {}, which is not a member of this cell's artifacts", reference.name));
            };
            let wanted = |held: &[u8]| supplied(reference, held);
            match archives.cited(&artifact, member, MEMBER_LIMIT, wanted).await.map_err(|reason| format!("{place}: {reason}"))? {
                Cited::Held(bytes) => {
                    proof_members.insert(reference.name.clone(), bytes);
                }
                _ => return Err(format!("{place}: {} is absent or differs from the attempt proof", reference.name)),
            }
        }
        found.push(FoundObservation { environment, observation, files, proofs, proof_members });
    }
    Ok(found)
}

/// Why upload `name`, listed `count` times, cannot be read for `attempt`.
fn unattributed(name: &str, count: usize, attempt: u64, reason: &str) -> String {
    format!("{name}: the run lists it {count} times and an upload cannot be attributed to an attempt, so attempt {attempt}'s is unknown: {reason}")
}

/// The one of `current` (the uploads of `name` attributed to `attempt`).
fn attempt_upload(name: &str, count: usize, attempt: u64, mut current: Vec<ArtifactFacts>) -> Result<ArtifactFacts, String> {
    match current.len() {
        1 => Ok(current.remove(0)),
        0 => Err(format!(
            "{name}: none of its {count} uploads was written by attempt {attempt}; each belongs to its own attempt's import"
        )),
        claimed => Err(format!("{name}: {claimed} of its {count} uploads are attributed to attempt {attempt}; they cannot be told apart")),
    }
}

/// Of several `uploads` of observation artifact `name`, the one `run`'s
/// attempt wrote, by the producer attempt its envelopes name. The claim
/// only excludes: [`observations_of`] validates the selected upload in
/// full, so an upload naming another attempt is never imported here. An
/// upload whose envelopes name no single attempt, or two naming this one,
/// refuse the name.
async fn attempt_observation(archives: &mut Archives<'_>, run: &RunFacts, name: &str, uploads: &[ArtifactFacts]) -> Result<ArtifactFacts, String> {
    let claimed = |bytes: &Vec<u8>| -> Option<u64> {
        let document = load_strict(bytes, ENVELOPE_LIMIT).ok()?;
        let producer = document.as_object()?.get("observation")?.as_object()?.get("producer")?.as_object()?.clone();
        producer.get("attempt")?.as_u64()
    };
    let mut current = Vec::new();
    for upload in uploads {
        let members = archives.upload(upload, ENVELOPE_LIMIT).await.map_err(|reason| unattributed(name, uploads.len(), run.attempt, &reason))?;
        let attempts: BTreeSet<Option<u64>> = members.values().map(claimed).collect();
        match attempts.into_iter().collect::<Vec<_>>().as_slice() {
            [Some(attempt)] if *attempt == run.attempt => current.push(upload.clone()),
            [Some(_)] => {}
            _ => return Err(unattributed(name, uploads.len(), run.attempt, "its envelopes name no single producer attempt")),
        }
    }
    attempt_upload(name, uploads.len(), run.attempt, current)
}

/// The command observation body of `planned`, citing `status` and
/// `completion`: what import records, and what a producer's capture proves
/// before its completion record exists.
#[allow(clippy::too_many_arguments)]
pub(crate) async fn command_body(
    git: &dyn GitObjects,
    context: &RepositoryContext,
    plan: &Plan,
    planned: &crate::qualification::PlannedCell,
    head: &str,
    tree: &str,
    run: CommandRun,
    outcome: &str,
    status: ArtifactRef,
    completion: Option<ArtifactRef>,
) -> Result<CommandObservationBody, EvidenceError> {
    let cell = &planned.cell;
    let gate_input_identity = maintenance::recorded_identity(git, plan, planned, &ObjectId(head.to_owned())).await?;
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
    Ok(CommandObservationBody {
        repository_id: context.repository_id,
        environment: cell.environment.clone(),
        head: head.to_owned(),
        tree: tree.to_owned(),
        run,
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
        status,
        completion,
        retry_of: None,
    })
}

fn artifact_ref(artifact: &str, member: &str, bytes: &[u8]) -> ArtifactRef {
    ArtifactRef {
        reference: format!("{artifact}/{member}"),
        sha256: biscuit_hash::sha256_hash_bytes(bytes),
        bytes: bytes.len() as u64,
    }
}

/// `pass` or `fail` for a producer status `result`; `None` for anything
/// else (cancelled work proves nothing).
fn status_outcome(status: &[u8], source: &str) -> Result<Option<&'static str>, String> {
    let result = load_strict(status, MEMBER_LIMIT)
        .map_err(|problem| format!("{source}: {problem}"))?
        .as_object()
        .and_then(|object| text_of(object, "result").map(str::to_owned))
        .ok_or_else(|| format!("{source}: result must be a string"))?;
    Ok(match result.as_str() {
        "success" => Some("pass"),
        "failure" => Some("fail"),
        _ => None,
    })
}

/// A planned lint or check cell's command evidence, and the attempt proof
/// its status artifact carries with the members that proof cites.
type CommandFound = (CommandEvidence, Option<(AttemptProof, BTreeMap<String, Vec<u8>>)>);

/// The command observation of one planned lint or check cell from the
/// run's `status-*` and `completion-*` artifacts. `Ok(None)` when the run
/// recorded no status for it (the cell was not executed), or the status
/// is neither a success nor a failure (cancelled work proves nothing). The
/// cell's [`attempt_proof_artifact`], when the run has one for this attempt,
/// supplies that observation's attempt proof, which must supplement it and
/// cite only this cell's members with their exact bytes; otherwise the cell
/// is rejected. A repeated status is read from the upload
/// [`attempt_status`] binds to this attempt; a completion record or proof
/// naming another attempt of the run belongs to that attempt's import.
async fn command_of(
    archives: &mut Archives<'_>,
    binding: &Binding<'_>,
    git: &dyn GitObjects,
    context: &RepositoryContext,
    tree: &ObjectId,
    planned: &crate::qualification::PlannedCell,
) -> Result<Option<CommandFound>, String> {
    let cell = &planned.cell;
    let status_name = status_artifact(&cell.package, &cell.gate, &cell.environment);
    let upload = match archives.uploads(&status_name).as_slice() {
        [] => return Ok(None),
        [only] => only.clone(),
        uploads => attempt_status(archives, binding, &status_name, uploads).await?,
    };
    let status = archives
        .upload(&upload, MEMBER_LIMIT)
        .await?
        .get(STATUS_FILE)
        .cloned()
        .ok_or_else(|| format!("{status_name}: holds no {STATUS_FILE}"))?;
    let Some(outcome) = status_outcome(&status, &format!("{status_name}/{STATUS_FILE}"))? else {
        return Ok(None);
    };
    let completion_name = completion_artifact(&cell.package, &cell.gate, &cell.environment);
    let completion = command_completion(archives, binding.run, &completion_name).await?;
    let run = CommandRun { workflow: WORKFLOW_PATH.to_owned(), run_id: binding.run.id.to_string(), attempt: binding.run.attempt };
    let body = command_body(
        git,
        context,
        binding.plan,
        planned,
        binding.head,
        &tree.0,
        run,
        outcome,
        artifact_ref(&status_name, STATUS_FILE, &status),
        completion.as_deref().map(|bytes| artifact_ref(&completion_name, COMPLETION_FILE, bytes)),
    )
    .await
    .map_err(|error| format!("{status_name}: {error}"))?;
    let observation = CommandObservation::new(body).map_err(|error| format!("{status_name}: {}", error.into_input_error("the command observation")))?;
    let problems = crate::contracts::command_artifact_problems(&observation, &status, completion.as_deref());
    if let Some(problem) = problems.first() {
        return Err(format!("{status_name}: {problem}"));
    }
    let proof_name = attempt_proof_artifact(&cell.package, &cell.gate, &cell.environment);
    let proof = match command_proof_bytes(archives, &observation, &proof_name).await? {
        None => None,
        Some(bytes) => Some(command_proof(archives, &observation, &bytes, &proof_name).await?),
    };
    Ok(Some((CommandEvidence { observation, status, completion }, proof)))
}

/// Of several `uploads` of status artifact `name`, the one whose
/// `binding.json` binds it to this attempt, its run, tested head, and exact
/// plan bytes, and names a producer job that ran in this attempt. A status
/// names no attempt itself, so an upload without a valid binding (a run from
/// before every event bound its statuses) leaves the uploads
/// indistinguishable and refuses the name; an upload bound to another
/// attempt belongs to that attempt's import.
async fn attempt_status(archives: &mut Archives<'_>, binding: &Binding<'_>, name: &str, uploads: &[ArtifactFacts]) -> Result<ArtifactFacts, String> {
    let run = binding.run;
    let refuse = |reason: &str| unattributed(name, uploads.len(), run.attempt, reason);
    let mut current = Vec::new();
    for upload in uploads {
        let members = archives.upload(upload, MEMBER_LIMIT).await.map_err(|reason| refuse(&reason))?;
        let bytes = members.get(run_records::BINDING_MEMBER).ok_or_else(|| refuse(&format!("an upload holds no {}", run_records::BINDING_MEMBER)))?;
        let claimed = run_records::ArtifactBinding::parse(bytes, &format!("{name}/{}", run_records::BINDING_MEMBER)).map_err(|reason| refuse(&reason))?;
        if claimed.source_attempt != run.attempt {
            continue;
        }
        let expected = run_records::BindingExpectation {
            run_id: run.id,
            source_attempt: run.attempt,
            admitted_head: binding.head,
            plan_sha256: binding.plan_sha256,
            artifact: name,
        };
        run_records::bound_members(members, name, &expected).map_err(|reason| refuse(&reason))?;
        run_records::bound_producer(&claimed, run.attempt, binding.jobs, run.attempt, name).map_err(|reason| refuse(&reason))?;
        current.push(upload.clone());
    }
    attempt_upload(name, uploads.len(), run.attempt, current)
}

/// The run and attempt a completion record names, when it is readable.
fn completion_attempt(bytes: &[u8]) -> Option<(String, u64)> {
    let document = load_strict(bytes, MEMBER_LIMIT).ok()?;
    let record = document.as_object()?;
    Some((text_of(record, "run")?.to_owned(), record.get("attempt")?.as_u64()?))
}

/// The completion record of command artifact `name` for `run`'s attempt:
/// uploads naming another attempt of the run are passed over. Every other
/// upload is a candidate whose binding [`command_artifact_problems`]
/// checks; more than one cannot be told apart.
///
/// [`command_artifact_problems`]: crate::contracts::command_artifact_problems
async fn command_completion(archives: &mut Archives<'_>, run: &RunFacts, name: &str) -> Result<Option<Vec<u8>>, String> {
    let uploads = archives.uploads(name);
    let mut current = Vec::new();
    for upload in &uploads {
        let bytes = archives
            .upload(upload, MEMBER_LIMIT)
            .await?
            .get(COMPLETION_FILE)
            .cloned()
            .ok_or_else(|| format!("{name}: holds no {COMPLETION_FILE}"))?;
        match completion_attempt(&bytes) {
            Some((run_id, attempt)) if run_id == run.id.to_string() && attempt != run.attempt => {}
            _ => current.push(bytes),
        }
    }
    match current.len() {
        0 | 1 => Ok(current.pop()),
        claimed => Err(format!("{name}: {claimed} of its {} uploads may be attempt {}'s; they cannot be told apart", uploads.len(), run.attempt)),
    }
}

/// The attempt-proof bytes of artifact `name` for `observation`: uploads
/// whose proof binds another attempt of the observation's run are passed
/// over. Every other upload is a candidate [`command_proof`] checks; more
/// than one cannot be told apart.
async fn command_proof_bytes(archives: &mut Archives<'_>, observation: &CommandObservation, name: &str) -> Result<Option<Vec<u8>>, String> {
    let run = &observation.body().run;
    let uploads = archives.uploads(name);
    let mut current = Vec::new();
    for upload in &uploads {
        let bytes = archives
            .upload(upload, MEMBER_LIMIT)
            .await?
            .get(ATTEMPT_PROOF_FILE)
            .cloned()
            .ok_or_else(|| format!("{name}: holds no {ATTEMPT_PROOF_FILE}"))?;
        let original = load_strict(&bytes, MEMBER_LIMIT).ok().and_then(|value| AttemptProof::read(&value, "").ok()).map(|proof| proof.binding.original);
        match original {
            Some(OriginalContext::Run(other)) if other.run_id == run.run_id && other.workflow == run.workflow && other.attempt != run.attempt => {}
            _ => current.push(bytes),
        }
    }
    match current.len() {
        0 | 1 => Ok(current.pop()),
        claimed => Err(format!("{name}: {claimed} of its {} uploads may be attempt {}'s; they cannot be told apart", uploads.len(), run.attempt)),
    }
}

/// The attempt proof `bytes` of a proof artifact, checked against the
/// command observation import assembled, and the members it cites, each
/// from an upload holding the bytes the proof recorded.
async fn command_proof(
    archives: &mut Archives<'_>,
    observation: &CommandObservation,
    bytes: &[u8],
    artifact: &str,
) -> Result<(AttemptProof, BTreeMap<String, Vec<u8>>), String> {
    let place = format!("{artifact}/{ATTEMPT_PROOF_FILE}");
    let value = load_strict(bytes, MEMBER_LIMIT).map_err(|problem| format!("{place}: unreadable: {problem}"))?;
    let proof = AttemptProof::read(&value, "").map_err(|problems| format!("{place}: {}", problems[0]))?;
    if let Some(problem) = subject_problems("/attempt_proofs", observation.id(), &proof, &ProofSubject::Command(observation)).first() {
        return Err(format!("{place}: {problem}"));
    }
    let body = observation.body();
    let mut members = BTreeMap::new();
    for reference in &proof.coverage.references {
        let Some((artifact, member)) = proof_member(&reference.name, &body.package, &body.gate, &body.environment) else {
            return Err(format!("{place}: cites {}, which is not a member of this cell's artifacts", reference.name));
        };
        let wanted = |held: &[u8]| supplied(reference, held);
        match archives.cited(&artifact, member, MEMBER_LIMIT, wanted).await.map_err(|reason| format!("{place}: {reason}"))? {
            Cited::Held(bytes) => {
                members.insert(reference.name.clone(), bytes);
            }
            _ => return Err(format!("{place}: {} is absent or differs from the attempt proof", reference.name)),
        }
    }
    Ok((proof, members))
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
/// run, attempt, and environment) only to be read back by recording. A
/// group with attempt proofs is staged as version-2 cell records holding
/// the proofs of the observations each retains, with an
/// `attempt-proof-member` attachment per cited member; a group without any
/// stages exactly what it did before proofs existed.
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
        let attempt = scratch.join(format!("{}-{}", collected.run.id, collected.run.attempt));
        let run_root = attempt.join(&group.environment);
        let proof_store = attempt.join(format!("{}.pending", group.environment));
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
            let bundle = if group.attempt_proofs.is_empty() {
                record_with_commands(&request, &group.commands, git, &NativeFiles, pending).await?.bundle
            } else {
                // Recorded first as version 1 in a private store, then
                // rewritten with the proofs, as a capture stages them.
                let staging = PendingStore::open(&proof_store, client.context())?;
                let staged = record_with_commands(&request, &group.commands, git, &NativeFiles, &staging).await?;
                let (manifest, members) = capture::upgraded(&staged.bundle, &group.attempt_proofs, &group.proof_members, false)?;
                pending.stage(manifest, &members)?
            };
            client.append(&bundle).await
        }
        .await;
        let _ = std::fs::remove_dir_all(&run_root);
        let _ = std::fs::remove_dir_all(&proof_store);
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
