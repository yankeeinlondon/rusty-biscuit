//! L1: failure-report reconciliation through the public
//! `EvidenceClient::evaluate_failure_report`, from frozen fixture evidence.
//!
//! Every input is written the way its producer writes it: attempts through
//! `run_records::storage::store_attempt`, cell evidence through the append
//! protocol with JUnit reports and expected listings as attachments, plans
//! as resolved-plan JSON. Git is a scripted history `C1 <- C2 <- C3` whose
//! commits carry `.config/nextest.toml` and `.github/ci/environments.json`
//! as blobs. Each test asserts the public evaluation: statuses, keys,
//! citations, verdicts, and events. Also the evidence fixtures of
//! `failure_report_rehearsal`, which extends the history to `C4`.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use async_trait::async_trait;
use bytes::Bytes;
use evidence_client::anchors::{EnvironmentPolicy, RunFacts, certification_document};
use evidence_client::canonical::{Json, canonical, identity, load_strict, observation_identity};
use evidence_client::contracts::{
    Attachment, Availability, BlobRef, CellRecord, CellRecordHeader, CollectionGroup, Document, ReferenceKind,
    parse_collection,
};
use evidence_client::failure_reports::render::{RenderContext, comment_body, preview_files};
use evidence_client::failure_reports::{
    BuildIdentity, CoverageVerdict, DeliveryState, EnvironmentReport, FailureReportEvaluation, FailureReportRequest, Finding,
    FindingKey, FindingKind, FindingRecord, FindingStatus, ReportEnvironment, RetainedFinding, RetainedSource, ThresholdState,
};
use evidence_client::git_inputs::{GitObjects, ObjectId, RawTreeEntry, TreeEntry};
use evidence_client::keys::{InputDescriptor, Keys};
use evidence_client::promotion::{PullRequestFacts, PullRequestPage, ReleaseFacts};
use evidence_client::run_records::contracts::{BuildDiagnostic, PostMergeRecord, RecordBuildRow, RecordCell, RecordCellRow};
use evidence_client::run_records::storage::{AdmissionSource, AttemptSource, MemberSource, store_attempt};
use evidence_client::run_records::{VerifiedAdmission, fixtures};
use evidence_client::storage::append::{BlobSource, append_record};
use evidence_client::storage::{ListPage, ObjectBody, ObjectKey, ObjectMeta, ObjectStore, PutOutcome};
use evidence_client::{
    CellKey, Clock, EvidenceClient, EvidenceError, Forge, LocalBytes, RepositoryContext, Scope, Services,
};
use serde_json::{Value, json};

use crate::common::memory::{MemoryStore, Op};
use crate::common::ready;

pub(crate) const WINDOWS: &str = "windows-latest";
pub(crate) const WSL2: &str = "wsl2-ubuntu";
pub(crate) const LINUX: &str = "ubuntu-latest";
const CONFIG_PATH: &str = ".config/nextest.toml";
const ENVIRONMENTS_PATH: &str = ".github/ci/environments.json";
const DEFAULT_CONFIG: &str = "[profile.default]\nslow-timeout = { period = \"5s\", terminate-after = 6 }\n";
pub(crate) const BROKEN: &str = "tests::broken";
pub(crate) const OTHER: &str = "tests::other";

pub(crate) fn commit(n: u8) -> String {
    format!("{n}").repeat(40)
}

pub(crate) fn id(n: u8) -> ObjectId {
    ObjectId(commit(n))
}

pub(crate) fn tree(n: u8) -> String {
    ["a", "b", "c", "d"][usize::from(n - 1)].repeat(40)
}

pub(crate) fn tip() -> ObjectId {
    id(3)
}

fn sha256(bytes: &[u8]) -> String {
    biscuit_hash::sha256_hash_bytes(bytes)
}

fn lossless(value: &Value) -> Json {
    load_strict(value.to_string().as_bytes(), usize::MAX).expect("loads")
}

pub(crate) fn context() -> RepositoryContext {
    RepositoryContext::rusty_biscuit()
}

pub(crate) fn keys() -> Keys {
    Keys::new(&context())
}

fn cell(package: &str, environment: &str) -> CellKey {
    CellKey { package: package.to_owned(), environment: environment.to_owned(), gate: "L1".to_owned() }
}

pub(crate) fn binary(package: &str) -> String {
    format!("{package}::{package}")
}

// --- Git -----------------------------------------------------------------------

/// `C1 <- C2 <- C3` (or through `C4`), each with a configuration and
/// environment table.
struct Repo {
    commits: BTreeMap<String, (String, Vec<String>)>,
    files: Mutex<Files>,
}

/// `(commit, path)` → blob ID, and blob ID → bytes.
type Files = (BTreeMap<(String, String), String>, BTreeMap<String, Vec<u8>>);

impl Repo {
    fn new() -> Self {
        Self::through(3)
    }

    /// `C1 <- … <- C{last}`; `last` is at most 4.
    fn through(last: u8) -> Self {
        let commits = (1..=last).map(|n| (commit(n), (tree(n), (n > 1).then(|| commit(n - 1)).into_iter().collect()))).collect();
        let repo = Self { commits, files: Mutex::new(Default::default()) };
        let rows: Vec<Value> =
            [LINUX, "macos-latest", WINDOWS, WSL2].map(|name| json!({"name": name, "events": ["schedule", "workflow_dispatch"]})).into();
        let table = json!({ "environments": rows });
        for n in 1..=last {
            repo.file(n, CONFIG_PATH, DEFAULT_CONFIG.as_bytes());
            repo.file(n, ENVIRONMENTS_PATH, table.to_string().as_bytes());
        }
        repo
    }

    /// Sets `path` at commit `n`.
    fn file(&self, n: u8, path: &str, bytes: &[u8]) {
        let mut files = self.files.lock().expect("lock");
        let blob = sha256(bytes)[..40].to_owned();
        files.0.insert((commit(n), path.to_owned()), blob.clone());
        files.1.insert(blob, bytes.to_vec());
    }

    fn blob_of(&self, n: u8, path: &str) -> ObjectId {
        ObjectId(self.files.lock().expect("lock").0[&(commit(n), path.to_owned())].clone())
    }
}

#[async_trait]
impl GitObjects for Repo {
    async fn commit_tree(&self, commit: &ObjectId) -> Result<Option<ObjectId>, EvidenceError> {
        Ok(self.commits.get(&commit.0).map(|(tree, _)| ObjectId(tree.clone())))
    }
    async fn tree(&self, tree: &ObjectId) -> Result<Option<Vec<RawTreeEntry>>, EvidenceError> {
        Ok(self.commits.values().any(|(known, _)| *known == tree.0).then(Vec::new))
    }
    async fn blob(&self, id: &ObjectId) -> Result<Option<Vec<u8>>, EvidenceError> {
        Ok(self.files.lock().expect("lock").1.get(&id.0).cloned())
    }
    async fn is_ancestor(&self, ancestor: &ObjectId, descendant: &ObjectId) -> Result<Option<bool>, EvidenceError> {
        if !self.commits.contains_key(&ancestor.0) || !self.commits.contains_key(&descendant.0) {
            return Ok(None);
        }
        let mut pending = vec![descendant.0.clone()];
        while let Some(commit) = pending.pop() {
            if commit == ancestor.0 {
                return Ok(Some(true));
            }
            pending.extend(self.commits[&commit].1.clone());
        }
        Ok(Some(false))
    }
    async fn commit_parents(&self, commit: &ObjectId) -> Result<Option<Vec<ObjectId>>, EvidenceError> {
        Ok(self.commits.get(&commit.0).map(|(_, parents)| parents.iter().map(|parent| ObjectId(parent.clone())).collect()))
    }
    async fn tree_entry(&self, commit: &ObjectId, path: &str) -> Result<Option<TreeEntry>, EvidenceError> {
        let files = self.files.lock().expect("lock");
        Ok(files.0.get(&(commit.0.clone(), path.to_owned())).map(|blob| TreeEntry {
            mode: "100644".to_owned(),
            kind: "blob".to_owned(),
            id: ObjectId(blob.clone()),
        }))
    }
}

// --- the world -------------------------------------------------------------------

struct Unused;

#[async_trait]
impl Forge for Unused {
    async fn pull_request(&self, _: u64) -> Result<Option<PullRequestFacts>, EvidenceError> {
        panic!("a failure report never reads GitHub")
    }
    async fn merged_pull_requests(&self, _: Option<&str>) -> Result<PullRequestPage, EvidenceError> {
        panic!("a failure report never reads GitHub")
    }
    async fn branch_head(&self, _: &str) -> Result<Option<ObjectId>, EvidenceError> {
        panic!("a failure report never reads GitHub")
    }
    async fn tag_target(&self, _: &str) -> Result<Option<ObjectId>, EvidenceError> {
        panic!("a failure report never reads GitHub")
    }
    async fn release(&self, _: &str) -> Result<Option<ReleaseFacts>, EvidenceError> {
        panic!("a failure report never reads GitHub")
    }
}

impl Clock for Unused {
    fn now(&self) -> SystemTime {
        SystemTime::UNIX_EPOCH
    }
}

#[async_trait]
impl LocalBytes for Unused {
    async fn read(&self, path: &Path, _: u64) -> Result<Option<Vec<u8>>, EvidenceError> {
        panic!("a failure report read the local file {}", path.display())
    }
}

pub(crate) struct World {
    pub(crate) store: Arc<MemoryStore>,
    repo: Arc<Repo>,
    pub(crate) client: EvidenceClient,
}

fn world_over(store: Arc<dyn ObjectStore>, memory: Arc<MemoryStore>) -> World {
    world_of(store, memory, Repo::new())
}

fn world_of(store: Arc<dyn ObjectStore>, memory: Arc<MemoryStore>, repo: Repo) -> World {
    let repo = Arc::new(repo);
    let services = Services { store, git: repo.clone(), forge: Arc::new(Unused), clock: Arc::new(Unused), local: Arc::new(Unused) };
    World { store: memory, repo, client: EvidenceClient::new(context(), services) }
}

pub(crate) fn world() -> World {
    let store = Arc::new(MemoryStore::new());
    world_over(store.clone(), store)
}

/// A world whose history runs `C1 <- … <- C{last}` (at most 4).
pub(crate) fn world_through(last: u8) -> World {
    let store = Arc::new(MemoryStore::new());
    world_of(store.clone(), store, Repo::through(last))
}

pub(crate) fn evaluate_with(world: &World, request: &FailureReportRequest) -> FailureReportEvaluation {
    ready(world.client.evaluate_failure_report(request)).expect("evaluates")
}

fn evaluate(world: &World, retained: Vec<RetainedFinding>) -> FailureReportEvaluation {
    evaluate_with(world, &FailureReportRequest { retained, ..FailureReportRequest::new(tip()) })
}

pub(crate) fn report(evaluation: &FailureReportEvaluation, environment: &str) -> EnvironmentReport {
    evaluation.reports.iter().find(|report| report.environment.environment() == environment).expect("a report").clone()
}

fn finding<'a>(report: &'a EnvironmentReport, key: &FindingKey) -> &'a Finding {
    report.findings.iter().find(|finding| finding.key == *key).unwrap_or_else(|| panic!("no {}: {:#?}", key.stable(), report.findings))
}

pub(crate) fn test_key(package: &str, environment: &str, kind: FindingKind, test: &str) -> FindingKey {
    FindingKey::Test { cell: cell(package, environment), kind, binary: binary(package), test: test.to_owned() }
}

// --- plans ---------------------------------------------------------------------------

/// A coverage anchor row: full recovery, or incremental from `boundary`.
fn anchor(environment: &str, boundary: Option<u8>, required: &[&str], inherited: &[&str], source: Option<(&str, &str)>) -> Value {
    let cells = |packages: &[&str]| -> Vec<Value> {
        packages.iter().map(|package| json!({"package": package, "gate": "L1", "contract": identity(&format!("{package}/L1"))})).collect()
    };
    let (certification, plan) = source.map_or((Value::Null, Value::Null), |(certification, plan)| (json!(certification), json!(plan)));
    json!({
        "environment": environment,
        "mode": if boundary.is_some() { "incremental" } else { "full" },
        "anchor": boundary.map(commit),
        "reason": if boundary.is_some() { "certified-ancestor" } else { "bootstrap-no-run" },
        "source": {"kind": if boundary.is_some() { "nightly-certified" } else { "none" }, "run_id": null, "head": boundary.map(commit),
                   "certification_sha256": certification, "plan_sha256": plan},
        "policy_delta": [], "inherited_cells": cells(inherited), "reopened_cells": [], "required_cells": cells(required),
    })
}

/// A plan cell; `filter` narrows it.
fn planned(package: &str, environment: &str, filter: Option<&str>) -> Value {
    let mut cell = json!({"package": package, "environment": environment, "gate": "L1", "execution": "execute", "state": "pending", "reusable": true});
    if let Some(filter) = filter {
        cell["test_filter"] = json!(filter);
    }
    cell
}

fn plan(head: u8, cells: Vec<Value>, anchors: Vec<Value>) -> Value {
    json!({
        "schema_version": 10, "head": commit(head), "base": commit(1),
        "packages": [{"package": "alpha"}, {"package": "beta"}], "builds": [],
        "cells": cells, "coverage_anchors": anchors,
    })
}

/// The common plan: `alpha` L1 required and planned on Windows and WSL2.
pub(crate) fn alpha_plan(head: u8) -> Value {
    plan(
        head,
        vec![planned("alpha", WINDOWS, None), planned("alpha", WSL2, None)],
        vec![anchor(WINDOWS, None, &["alpha"], &[], None), anchor(WSL2, None, &["alpha"], &[], None)],
    )
}

// --- run records ---------------------------------------------------------------------

/// Stores run `run` attempt `attempt` admitted at `head` with `plan` (or a
/// pre-planning failure), its record shaped by `edit`. Returns the plan
/// digest.
pub(crate) fn admit(world: &World, run: u64, attempt: u64, head: u8, plan: Option<&Value>, edit: impl FnOnce(&mut PostMergeRecord)) -> Option<String> {
    let (admission, admission_bytes) = fixtures::admission_of(run, attempt, &commit(head));
    let plan_bytes = plan.map(|plan| plan.to_string().into_bytes());
    let digest = plan_bytes.as_deref().map(sha256);
    let mut record = fixtures::record_for(&admission, digest.as_deref());
    record.environments.clear();
    record.cells.clear();
    record.builds.clear();
    edit(&mut record);
    let source = AttemptSource {
        run_id: run,
        attempt,
        admission: AdmissionSource::Verified {
            bytes: admission_bytes,
            admission: VerifiedAdmission { admission: admission.clone(), main_tip: id(head), tree: ObjectId(tree(head)) },
        },
        record: MemberSource::Bytes(record.to_canonical().expect("a valid record").into_bytes()),
        plan: match plan_bytes {
            Some(bytes) => MemberSource::Bytes(bytes),
            None => MemberSource::Missing("no plan".to_owned()),
        },
    };
    let outcome = ready(store_attempt(world.store.as_ref(), &keys(), &source));
    assert_eq!(outcome.receipt.state, "complete", "{:?}", outcome.receipt);
    digest
}

/// One build row of `package` produced on `producer`, feeding `consumers`.
pub(crate) fn build_row(package: &str, producer: &str, consumers: &[&str], outcome: &str) -> RecordBuildRow {
    let target = if producer == WINDOWS { "x86_64-pc-windows-msvc" } else { "x86_64-unknown-linux-gnu" };
    let mut row = fixtures::record_v2().builds[0].clone();
    row.package = package.to_owned();
    row.producer = producer.to_owned();
    row.target = target.to_owned();
    row.key = sha256(format!("{package}{producer}").as_bytes())[..16].to_owned();
    row.artifact = format!("build-{package}-{producer}-{}", row.key);
    row.affected_cells = consumers.iter().map(|environment| RecordCell { package: package.to_owned(), environment: (*environment).to_owned(), gate: "L1".to_owned() }).collect();
    row.job_url = Some("https://github.com/yankeeinlondon/rusty-biscuit/actions/runs/900/job/7003".to_owned());
    match outcome {
        "built" => {}
        "compile-failed" => {
            row.result = Some("failure".to_owned());
            row.stage = Some("compile".to_owned());
            row.job_conclusion = Some("failure".to_owned());
            let classified = row.classification.as_mut().expect("version 2");
            classified.outcome = "compile-failed".to_owned();
            classified.completed_stages = vec!["preflight".to_owned(), "setup".to_owned()];
            classified.archive = None;
            classified.diagnostic = Some(fixtures::compiler_error("E0308", "error[E0308]: mismatched types\n --> alpha/src/lib.rs:4:5"));
        }
        "infrastructure" => {
            row.result = Some("failure".to_owned());
            row.stage = Some("archive".to_owned());
            row.job_conclusion = Some("failure".to_owned());
            let classified = row.classification.as_mut().expect("version 2");
            classified.outcome = "infrastructure".to_owned();
            classified.completed_stages = vec!["preflight".to_owned(), "setup".to_owned(), "compile".to_owned()];
            classified.archive = None;
            classified.diagnostic =
                Some(BuildDiagnostic { failure_class: "build-interrupted".to_owned(), compiler_code: None, text: Some("the runner lost its connection".to_owned()) });
        }
        other => panic!("unknown outcome {other}"),
    }
    row
}

fn cell_row(package: &str, environment: &str, disposition: &str, failure_class: Option<&str>, detail: &str) -> RecordCellRow {
    RecordCellRow {
        cell: RecordCell { package: package.to_owned(), environment: environment.to_owned(), gate: "L1".to_owned() },
        narrowed: false,
        disposition: disposition.to_owned(),
        provenance: None,
        failure_class: failure_class.map(str::to_owned),
        failed_tests: None,
        source_attempt: Some(1),
        evidence: Vec::new(),
        job_url: Some("https://github.com/yankeeinlondon/rusty-biscuit/actions/runs/900/job/7010".to_owned()),
        detail: Some(detail.to_owned()),
    }
}

// --- evidence --------------------------------------------------------------------------

/// One test case of a report: `(name, outcome, time)`.
type Case<'a> = (&'a str, &'a str, &'a str);

/// A Nextest JUnit report of `package`'s one binary.
pub(crate) fn junit(package: &str, cases: &[Case<'_>]) -> Vec<u8> {
    let mut body = String::new();
    for (name, outcome, time) in cases {
        let inner = match *outcome {
            "fail" => format!("<failure message=\"thread '{name}' panicked\">assertion `left == right` failed\n  left: 0\n right: 3</failure>"),
            "skip" => "<skipped/>".to_owned(),
            _ => String::new(),
        };
        body.push_str(&format!("<testcase name=\"{name}\" classname=\"{}\" time=\"{time}\">{inner}</testcase>", binary(package)));
    }
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<testsuites name=\"nextest-run\" tests=\"{}\"><testsuite name=\"{}\" tests=\"{}\">{body}</testsuite></testsuites>\n",
        cases.len(),
        binary(package),
        cases.len()
    )
    .into_bytes()
}

/// One observation and its attachments.
pub(crate) struct Observed {
    value: Value,
    report: Vec<u8>,
    /// The expected listing and completion record, for a pass with a proof.
    proof: Option<(Vec<u8>, Vec<u8>)>,
}

impl Observed {
    pub(crate) fn id(&self) -> String {
        self.value["observation_id"].as_str().expect("identified").to_owned()
    }
}

/// An `L1` observation of `package` on `environment` (`outcome` pass or
/// fail) carrying `report`; `edit` adjusts it before it is identified.
pub(crate) fn observation(package: &str, environment: &str, outcome: &str, run: &str, report: Vec<u8>, edit: impl FnOnce(&mut Value)) -> Observed {
    let passed = outcome == "pass";
    let mut cell = json!({
        "backends": [], "completion": "complete",
        "counts": {"errored": 0, "failed": if passed { 0 } else { 1 }, "passed": if passed { 2 } else { 1 }, "skipped": 0, "total": 2},
        "duration_s": 12, "exit_code": if passed { 0 } else { 100 }, "gate": "L1",
        "gate_input_identity": "deadbeefcafe", "outcome": outcome, "package": package, "report": "r.xml",
    });
    if !passed {
        cell["failed_tests"] = json!([format!("{package}::{BROKEN}")]);
    }
    let os = if environment == WINDOWS { "Windows" } else { "Linux" };
    let mut value = json!({
        "base": commit(1), "cell": cell, "completion": "complete",
        "producer": {"host": {"kernel": "fixture", "os": os, "report_dir": format!("/evidence/{run}")}, "kind": "hook"},
        "reports": [{"bytes": report.len(), "path": "r.xml", "sha256": sha256(&report), "store": "host-dir"}],
        "scope_identity": "0123456789abcdef",
    });
    edit(&mut value);
    let body = lossless(&value).as_object().expect("object").clone();
    value["observation_id"] = observation_identity(&body).into();
    Observed { value, report, proof: None }
}

/// A failing hosted observation of run `run_id` attempt `attempt`.
pub(crate) fn hosted(run_id: u64, attempt: u64) -> impl FnOnce(&mut Value) {
    move |value| {
        let host = value["producer"]["host"].clone();
        value["producer"] = json!({
            "kind": "hosted", "workflow": evidence_client::hosted::WORKFLOW_PATH, "run_id": run_id.to_string(),
            "attempt": attempt, "host": host,
        });
    }
}

fn narrowed(filter: &'static str) -> impl FnOnce(&mut Value) {
    move |value| value["cell"]["test_filter"] = json!(filter)
}

fn retry_of(previous: String) -> impl FnOnce(&mut Value) {
    move |value| value["retry_of"] = json!(previous)
}

/// A passing hosted observation with a proof whose expected listing names
/// `tests`.
pub(crate) fn listed_pass(package: &str, environment: &str, run: &str, report: Vec<u8>, tests: &[&str]) -> Observed {
    let listing = json!({"packages": {package: {"tests": tests.iter().map(|test| format!("{}::{test}", binary(package))).collect::<Vec<_>>()}}})
        .to_string()
        .into_bytes();
    let completion = json!({"complete": true, "package": package, "gate": "L1"}).to_string().into_bytes();
    let (listing_digest, completion_digest) = (sha256(&listing), sha256(&completion));
    let mut observed = observation(package, environment, "pass", run, report, move |value| {
        hosted(900, 1)(value);
        value["proof"] = json!({
            "nextest_version": "0.9.100", "target": "x86_64-unknown-linux-gnu",
            "expected_listing_digest": listing_digest, "completion_record_digest": completion_digest,
        });
    });
    observed.proof = Some((listing, completion));
    observed
}

struct Blobs(BTreeMap<String, Bytes>);

#[async_trait]
impl BlobSource for Blobs {
    async fn blob(&self, sha256: &str) -> Result<Option<Bytes>, EvidenceError> {
        Ok(self.0.get(sha256).cloned())
    }
}

/// Appends one collection at commit `at` holding `members`, as the cell
/// `package`/`environment`/L1 under `inputs` (the tree, or narrowed to
/// `filter`).
pub(crate) fn publish(world: &World, package: &str, environment: &str, at: u8, filter: Option<&str>, members: &[&Observed]) -> ObjectKey {
    let mut values: Vec<&Value> = members.iter().map(|member| &member.value).collect();
    values.sort_by_key(|value| value["observation_id"].as_str().expect("id").to_owned());
    let bytes = json!({"schema_version": 3, "environment": environment, "head": commit(at), "tree": tree(at), "observations": values})
        .to_string()
        .into_bytes();
    let ids: Vec<String> = parse_collection(&bytes, 1 << 20).expect("valid").observation_ids().map(str::to_owned).collect();
    let refs: Vec<&str> = ids.iter().map(String::as_str).collect();
    let mut attachments = Vec::new();
    let mut blobs = BTreeMap::new();
    let mut attach = |id: &str, kind: ReferenceKind, name: &str, content: &[u8]| {
        blobs.insert(sha256(content), Bytes::copy_from_slice(content));
        attachments.push(Attachment {
            observation_id: id.to_owned(),
            reference_kind: kind,
            original_reference: name.to_owned(),
            original_digest: sha256(content),
            availability: Availability::Available(BlobRef::of(content)),
        });
    };
    for member in members {
        attach(&member.id(), ReferenceKind::Report, "r.xml", &member.report);
        if let Some((listing, completion)) = &member.proof {
            attach(&member.id(), ReferenceKind::ExpectedListing, &format!("{package}-L1.expected.json"), listing);
            attach(&member.id(), ReferenceKind::CompletionRecord, &format!("{package}-L1.completion.json"), completion);
        }
    }
    attachments.sort_by(|left, right| (&left.observation_id, left.original_reference.as_str()).cmp(&(&right.observation_id, right.original_reference.as_str())));
    let inputs = match filter {
        Some(filter) => InputDescriptor::narrowed(&crate::common::test_input(filter), ObjectId(tree(at))),
        None => InputDescriptor::Tree(ObjectId(tree(at))),
    };
    let key = cell(package, environment);
    let header = CellRecordHeader {
        repository_id: context().repository_id,
        scope: Scope::Main.label(),
        cell: key.clone(),
        inputs: inputs.segments().expect("segments").join("/"),
    };
    let group = CollectionGroup::from_original(&bytes, &refs).expect("a group");
    let record = CellRecord::new(header, vec![group], Vec::new(), attachments).expect("a record");
    ready(append_record(world.store.as_ref(), &keys(), &Scope::Main, &inputs, &record, &Blobs(blobs))).expect("appends");
    keys().cell_index(&Scope::Main, &key, &inputs).expect("index key")
}

fn retained(environment: ReportEnvironment, finding: Finding, sources: Vec<ObjectKey>) -> RetainedFinding {
    RetainedFinding { environment, finding, sources: sources.into_iter().map(RetainedSource::CellIndex).collect() }
}

fn retained_failure(key: FindingKey, status: FindingStatus) -> Finding {
    Finding {
        impacted_cells: match &key {
            FindingKey::Test { cell, .. } | FindingKey::Cell { cell } => vec![cell.clone()],
            FindingKey::Build(_) => Vec::new(),
        },
        impacted_cells_omitted: 0,
        key,
        status,
        reason: "retained".to_owned(),
        diagnostic: None,
        first_observed: Vec::new(),
        first_observed_gap: None,
        latest: None,
        duration: None,
        resolved_by: Vec::new(),
        resolved_by_omitted: 0,
    }
}

pub(crate) fn statuses(report: &EnvironmentReport) -> Vec<(String, FindingStatus)> {
    report.findings.iter().map(|finding| (finding.key.stable(), finding.status)).collect()
}

// --- findings ------------------------------------------------------------------------

#[test]
fn a_failed_test_is_reported_with_its_exact_binary_and_name() {
    let world = world();
    admit(&world, 900, 1, 3, Some(&alpha_plan(3)), |_| {});
    let failure = observation("alpha", WINDOWS, "fail", "w1", junit("alpha", &[(BROKEN, "fail", "0.25"), (OTHER, "pass", "0.10")]), hosted(900, 1));
    publish(&world, "alpha", WINDOWS, 3, None, &[&failure]);

    let evaluation = evaluate(&world, Vec::new());

    assert!(evaluation.complete, "{:?}", evaluation.events);
    let windows = report(&evaluation, WINDOWS);
    assert_eq!(windows.verdict, CoverageVerdict::Active);
    assert_eq!(statuses(&windows), [(test_key("alpha", WINDOWS, FindingKind::TestFailure, BROKEN).stable(), FindingStatus::Failing)]);
    let found = &windows.findings[0];
    let diagnostic = found.diagnostic.as_ref().expect("a diagnostic");
    assert!(diagnostic.text.as_deref().is_some_and(|text| text.contains("left: 0")), "{diagnostic:?}");
    assert_eq!(diagnostic.source.as_ref().and_then(|source| source.digest.clone()), Some(sha256(&failure.report)));
    let latest = found.latest.as_ref().expect("latest");
    assert_eq!((latest.citation.run_id, latest.citation.attempt), (Some(900), Some(1)));
    assert_eq!(latest.citation.observation.as_deref(), Some(failure.id().as_str()));
    assert_eq!(found.first_observed.len(), 1);
    assert_eq!((windows.required_cells, windows.proven_cells), (1, 0));
    // WSL2 ran nothing: its required cell is unverified work, not a defect.
    let wsl2 = report(&evaluation, WSL2);
    assert!(wsl2.findings.is_empty());
    assert_eq!(wsl2.verdict, CoverageVerdict::ScopeClear);
    assert_eq!(wsl2.unverified.len(), 1, "{:?}", wsl2.unverified);
}

#[test]
fn a_failed_cell_without_a_report_is_a_cell_finding_whose_test_is_unknown() {
    let world = world();
    admit(&world, 900, 1, 3, Some(&alpha_plan(3)), |_| {});
    let failure = observation("alpha", WINDOWS, "fail", "w1", junit("alpha", &[(BROKEN, "fail", "0.25")]), hosted(900, 1));
    publish(&world, "alpha", WINDOWS, 3, None, &[&failure]);
    world.store.with(|objects| objects.remove(&keys().blob(&sha256(&failure.report)).expect("blob key").0));

    let windows = report(&evaluate(&world, Vec::new()), WINDOWS);

    let key = FindingKey::Cell { cell: cell("alpha", WINDOWS) };
    assert_eq!(statuses(&windows), [(key.stable(), FindingStatus::Failing)]);
    let found = finding(&windows, &key);
    assert!(found.reason.contains("test is unknown") && found.reason.contains("not retained"), "{}", found.reason);
    assert_eq!(found.latest.as_ref().and_then(|latest| latest.citation.run_id), Some(900), "the source run is cited");
}

#[test]
fn a_linux_compile_failure_that_blocked_wsl2_is_a_wsl2_build_finding_only() {
    let world = world();
    admit(&world, 900, 1, 3, Some(&alpha_plan(3)), |record| {
        record.builds = vec![build_row("alpha", LINUX, &[LINUX, WSL2], "compile-failed"), build_row("alpha", WINDOWS, &[WINDOWS], "built")];
    });

    let evaluation = evaluate(&world, Vec::new());

    let key = FindingKey::Build(BuildIdentity {
        producer: LINUX.to_owned(),
        package: "alpha".to_owned(),
        target: "x86_64-unknown-linux-gnu".to_owned(),
        profile: "test".to_owned(),
        stage: "compile".to_owned(),
    });
    let wsl2 = report(&evaluation, WSL2);
    let found = finding(&wsl2, &key);
    assert_eq!(found.status, FindingStatus::Failing);
    assert_eq!(found.impacted_cells, [cell("alpha", WSL2)], "only the WSL2 cells it blocked");
    let diagnostic = found.diagnostic.as_ref().expect("diagnostic");
    assert_eq!((diagnostic.failure_class.as_deref(), diagnostic.compiler_code.as_deref()), (Some("compiler-error"), Some("E0308")));
    assert_eq!(diagnostic.source.as_ref().and_then(|source| source.job_id), Some(7003));
    assert_eq!(wsl2.verdict, CoverageVerdict::Active);
    let windows = report(&evaluation, WINDOWS);
    assert!(windows.findings.iter().all(|finding| !matches!(finding.key, FindingKey::Build(_))), "{:?}", windows.findings);
}

/// One row of the slow boundary: `(time, slow)`.
macro_rules! slow_boundary {
    ($($name:ident: $time:expr => $slow:expr;)*) => {$(
        #[test]
        fn $name() {
            let world = world();
            admit(&world, 900, 1, 3, Some(&alpha_plan(3)), |_| {});
            let pass = observation("alpha", WINDOWS, "pass", "w1", junit("alpha", &[(OTHER, "pass", $time)]), |_| {});
            publish(&world, "alpha", WINDOWS, 3, None, &[&pass]);

            let windows = report(&evaluate(&world, Vec::new()), WINDOWS);

            let key = test_key("alpha", WINDOWS, FindingKind::SlowTest, OTHER);
            if $slow {
                let found = finding(&windows, &key);
                assert_eq!(found.status, FindingStatus::Slow);
                let duration = found.duration.as_ref().expect("a duration");
                assert_eq!((duration.seconds, duration.threshold.seconds), ($time.parse::<f64>().unwrap(), 5.0));
                assert_eq!(duration.threshold.config_blob, world.repo.blob_of(3, CONFIG_PATH));
                assert_eq!(windows.verdict, CoverageVerdict::Active);
            } else {
                assert!(windows.findings.is_empty(), "{:?}", windows.findings);
                assert_eq!(windows.verdict, CoverageVerdict::Green, "its one required cell is proven");
            }
        }
    )*};
}

slow_boundary! {
    failure_report_a_test_at_exactly_the_threshold_is_slow: "5.000" => true;
    failure_report_a_test_just_below_the_threshold_is_not_slow: "4.999" => false;
}

#[test]
fn a_failed_and_slow_test_has_both_findings_and_one_diagnostic() {
    let world = world();
    admit(&world, 900, 1, 3, Some(&alpha_plan(3)), |_| {});
    let failure = observation("alpha", WINDOWS, "fail", "w1", junit("alpha", &[(BROKEN, "fail", "6.5")]), hosted(900, 1));
    publish(&world, "alpha", WINDOWS, 3, None, &[&failure]);

    let windows = report(&evaluate(&world, Vec::new()), WINDOWS);

    let failing = finding(&windows, &test_key("alpha", WINDOWS, FindingKind::TestFailure, BROKEN));
    let slow = finding(&windows, &test_key("alpha", WINDOWS, FindingKind::SlowTest, BROKEN));
    assert_eq!((failing.status, slow.status), (FindingStatus::Failing, FindingStatus::Slow));
    assert_eq!(slow.duration.as_ref().map(|duration| duration.outcome.as_str()), Some("failed"));
    assert!(failing.diagnostic.is_some() && slow.diagnostic.is_none(), "the diagnostic is held once");
}

#[test]
fn unordered_passing_and_failing_attempts_are_a_conflict() {
    let world = world();
    admit(&world, 900, 1, 3, Some(&alpha_plan(3)), |_| {});
    let failure = observation("alpha", WINDOWS, "fail", "w1", junit("alpha", &[(BROKEN, "fail", "0.2")]), hosted(900, 1));
    let pass = observation("alpha", WINDOWS, "pass", "w2", junit("alpha", &[(BROKEN, "pass", "0.2")]), |_| {});
    publish(&world, "alpha", WINDOWS, 3, None, &[&failure]);
    publish(&world, "alpha", WINDOWS, 3, None, &[&pass]);

    let windows = report(&evaluate(&world, Vec::new()), WINDOWS);

    assert_eq!(statuses(&windows), [(test_key("alpha", WINDOWS, FindingKind::TestFailure, BROKEN).stable(), FindingStatus::Conflicting)]);
    assert_eq!(windows.proven_cells, 0, "a conflict proves nothing");
}

#[test]
fn an_explicit_retry_resolves_a_retained_failure() {
    let world = world();
    admit(&world, 900, 1, 3, Some(&alpha_plan(3)), |_| {});
    let failure = observation("alpha", WINDOWS, "fail", "w1", junit("alpha", &[(BROKEN, "fail", "0.2")]), |_| {});
    let retry = observation("alpha", WINDOWS, "pass", "w2", junit("alpha", &[(BROKEN, "pass", "0.2")]), retry_of(failure.id()));
    let index = publish(&world, "alpha", WINDOWS, 3, None, &[&failure, &retry]);
    let key = test_key("alpha", WINDOWS, FindingKind::TestFailure, BROKEN);
    let previous = retained(ReportEnvironment::Windows, retained_failure(key.clone(), FindingStatus::Failing), vec![index]);

    let windows = report(&evaluate(&world, vec![previous]), WINDOWS);

    let found = finding(&windows, &key);
    assert_eq!(found.status, FindingStatus::Resolved);
    assert_eq!(found.resolved_by, [retry.id()]);
    assert_eq!(windows.proven_cells, 1);
    assert!(windows.active().next().is_none());
}

// --- discovery -------------------------------------------------------------------------

#[test]
fn an_older_notification_discovers_a_later_admitted_attempt_and_its_boundary_history() {
    let world = world();
    // Run 901 (the newer trigger) admitted C2 and failed to build alpha;
    // run 900's retry, admitted later, holds the tip. Whichever
    // notification wakes the reporter, enumeration finds both.
    let incremental = plan(3, vec![planned("alpha", WSL2, None)], vec![anchor(WINDOWS, Some(1), &["alpha"], &[], None), anchor(WSL2, Some(1), &["alpha"], &[], None)]);
    admit(&world, 901, 1, 2, Some(&alpha_plan(2)), |record| record.builds = vec![build_row("alpha", LINUX, &[LINUX, WSL2], "compile-failed")]);
    let digest = admit(&world, 900, 2, 3, Some(&incremental), |_| {}).expect("a plan");

    let evaluation = evaluate(&world, Vec::new());

    assert!(evaluation.complete, "{:?}", evaluation.events);
    let wsl2 = report(&evaluation, WSL2);
    assert_eq!(wsl2.plan_digests, [digest], "only the tip's plan applies");
    assert_eq!(wsl2.boundary, Some(id(1)));
    let build = wsl2.findings.iter().find(|finding| matches!(finding.key, FindingKey::Build(_))).expect("the earlier build failure");
    assert_eq!(build.status, FindingStatus::Failing);
    assert_eq!(build.first_observed[0].run_id, Some(901));
    assert_eq!(build.first_observed[0].commit, Some(id(2)));
    // Every walked commit's prefix was listed, the empty ones included.
    let prefixes: Vec<String> = evaluation.read_set.listings.iter().map(|listing| listing.prefix.0.clone()).collect();
    for n in 1..=3 {
        assert!(prefixes.iter().any(|prefix| prefix.contains(&commit(n))), "{prefixes:?}");
    }
}

#[test]
fn a_lost_notification_is_covered_by_the_next_run_and_a_later_build_resolves_it() {
    let world = world();
    admit(&world, 900, 1, 2, Some(&alpha_plan(2)), |record| record.builds = vec![build_row("alpha", LINUX, &[LINUX, WSL2], "compile-failed")]);
    // No reporter ran for run 900. Run 901 at the tip builds alpha again.
    admit(&world, 901, 1, 3, Some(&alpha_plan(3)), |record| record.builds = vec![build_row("alpha", LINUX, &[LINUX, WSL2], "built")]);
    let key = FindingKey::Build(BuildIdentity {
        producer: LINUX.to_owned(),
        package: "alpha".to_owned(),
        target: "x86_64-unknown-linux-gnu".to_owned(),
        profile: "test".to_owned(),
        stage: "compile".to_owned(),
    });
    let without = report(&evaluate(&world, Vec::new()), WSL2);
    assert!(without.findings.is_empty(), "a superseded failure with no history is not reported: {:?}", without.findings);

    let previous = retained(ReportEnvironment::Wsl2, retained_failure(key.clone(), FindingStatus::Failing), Vec::new());
    let wsl2 = report(&evaluate(&world, vec![previous]), WSL2);

    let found = finding(&wsl2, &key);
    assert_eq!(found.status, FindingStatus::Resolved);
    assert_eq!(found.resolved_by, ["run 901 attempt 1"]);
}

// --- retained build records outside the boundary ------------------------------------

fn linux_alpha_build() -> FindingKey {
    FindingKey::Build(BuildIdentity {
        producer: LINUX.to_owned(),
        package: "alpha".to_owned(),
        target: "x86_64-unknown-linux-gnu".to_owned(),
        profile: "test".to_owned(),
        stage: "compile".to_owned(),
    })
}

/// A WSL2 plan at the tip whose coverage boundary is C2, so C1 is outside
/// what discovery lists.
fn bounded_at_c2() -> Value {
    plan(3, vec![planned("alpha", WSL2, None)], vec![anchor(WINDOWS, Some(2), &[], &[], None), anchor(WSL2, Some(2), &["alpha"], &[], None)])
}

/// Run 900 at C1 fails to compile alpha on Linux, blocking WSL2; the
/// evaluation at C1 reports it, and the finding goes through delivery state
/// exactly as the reporter stores it. Returns the retained finding and the
/// one evaluated at C1.
fn retained_c1_build_failure(world: &World) -> (RetainedFinding, Finding) {
    admit(world, 900, 1, 1, Some(&alpha_plan(1)), |record| record.builds = vec![build_row("alpha", LINUX, &[LINUX, WSL2], "compile-failed")]);
    let first = report(&evaluate_with(world, &FailureReportRequest::new(id(1))), WSL2);
    let found = finding(&first, &linux_alpha_build()).clone();
    assert_eq!(found.status, FindingStatus::Failing);
    let cited = found.latest.iter().map(|latest| &latest.citation).chain(&found.first_observed);
    let sources = cited.filter_map(|citation| RetainedSource::of_citation(citation, &keys())).collect();
    let mut state = DeliveryState::empty(ReportEnvironment::Wsl2);
    state.history = vec![FindingRecord::from_finding(&found, sources, &id(1))];
    let stored = DeliveryState::parse(&state.to_bytes().expect("bytes")).expect("the state loads");
    (stored.retained().remove(0), found)
}

fn record_gets(world: &World) -> usize {
    let record = keys().run_member(900, 1, "post-merge-record.json").expect("record key").0;
    world.store.calls().iter().filter(|(op, key)| *op == Op::Get && *key == record).count()
}

#[test]
fn a_retained_build_outside_the_boundary_is_reread_and_stays_unverified_without_current_evidence() {
    let world = world();
    let (previous, original) = retained_c1_build_failure(&world);
    assert_eq!(
        previous.sources,
        [RetainedSource::RunRecord { key: keys().run_member(900, 1, "post-merge-record.json").expect("key"), head: id(1) }],
        "the build keeps its run record across state"
    );
    admit(&world, 901, 1, 3, Some(&bounded_at_c2()), |_| {});
    let before = record_gets(&world);

    let evaluation = evaluate(&world, vec![previous]);

    assert!(record_gets(&world) > before, "the original run record is fetched again");
    assert!(evaluation.complete, "{:?}", evaluation.events);
    let wsl2 = report(&evaluation, WSL2);
    assert_eq!(wsl2.boundary, Some(id(2)));
    let kept = finding(&wsl2, &linux_alpha_build());
    // Retention grants nothing: the reread record is history, neither a
    // current failure nor a current pass.
    assert_eq!(kept.status, FindingStatus::Unverified, "{kept:?}");
    assert!(kept.reason.contains("run 900 attempt 1) was reread and still reports the compile failure"), "{}", kept.reason);
    assert_ne!(wsl2.verdict, CoverageVerdict::Active);
    assert_eq!(wsl2.established_active().count(), 0);
    assert_eq!(kept.first_observed, original.first_observed, "first-observed history is kept");
    assert_eq!(kept.latest, original.latest, "the original record stays cited");
    let diagnostic = kept.diagnostic.as_ref().expect("the diagnostic is recovered from the reread record");
    assert_eq!(diagnostic.compiler_code.as_deref(), Some("E0308"));
    assert_eq!(diagnostic.source.as_ref().and_then(|source| source.run_id), Some(900));
    let entry = keys().run_index(&id(1), 900, 1, "ref.json").expect("entry");
    let consulted = evaluation.read_set.objects.iter().find(|object| object.key == entry).expect("the reread entry joins the read set");
    assert!(consulted.etag.is_some());
    assert!(ready(evaluation.read_set.unchanged(world.store.as_ref())).expect("rechecks"), "an unchanged reread record passes the recheck");
}

#[test]
fn a_later_build_inside_the_boundary_resolves_a_reread_build_failure() {
    let world = world();
    let (previous, _) = retained_c1_build_failure(&world);
    admit(&world, 901, 1, 3, Some(&bounded_at_c2()), |record| record.builds = vec![build_row("alpha", LINUX, &[LINUX, WSL2], "built")]);

    let wsl2 = report(&evaluate(&world, vec![previous]), WSL2);

    let found = finding(&wsl2, &linux_alpha_build());
    assert_eq!(found.status, FindingStatus::Resolved, "{found:?}");
    assert_eq!(found.resolved_by, ["run 901 attempt 1"]);
}

#[test]
fn a_build_failure_inside_the_boundary_is_read_by_discovery_not_reread() {
    let world = world();
    admit(&world, 900, 1, 2, Some(&alpha_plan(2)), |record| record.builds = vec![build_row("alpha", LINUX, &[LINUX, WSL2], "compile-failed")]);
    let mut previous = retained(ReportEnvironment::Wsl2, retained_failure(linux_alpha_build(), FindingStatus::Failing), Vec::new());
    previous.sources = vec![RetainedSource::RunRecord { key: keys().run_member(900, 1, "post-merge-record.json").expect("key"), head: id(2) }];
    let incremental = plan(3, vec![planned("alpha", WSL2, None)], vec![anchor(WINDOWS, Some(1), &[], &[], None), anchor(WSL2, Some(1), &["alpha"], &[], None)]);
    admit(&world, 901, 1, 3, Some(&incremental), |_| {});

    let evaluation = evaluate(&world, vec![previous]);

    assert_eq!(finding(&report(&evaluation, WSL2), &linux_alpha_build()).status, FindingStatus::Failing, "a discovered failure is still reported");
    let entry = keys().run_index(&id(2), 900, 1, "ref.json").expect("entry");
    assert!(evaluation.read_set.objects.iter().all(|object| object.key != entry), "the listed attempt is not reread: {:?}", evaluation.read_set.objects);
}

#[test]
fn a_retained_build_whose_run_record_is_gone_stays_unverified_and_the_evaluation_is_incomplete() {
    let world = world();
    let (previous, original) = retained_c1_build_failure(&world);
    admit(&world, 901, 1, 3, Some(&bounded_at_c2()), |_| {});
    // Retention removed the attempt: neither index entry remains.
    for entry in ["ref.json", "started.json"] {
        world.store.with(|objects| objects.remove(&keys().run_index(&id(1), 900, 1, entry).expect("entry").0));
    }

    let evaluation = evaluate(&world, vec![previous]);

    assert!(!evaluation.complete);
    let wsl2 = report(&evaluation, WSL2);
    assert_eq!(wsl2.verdict, CoverageVerdict::Incomplete);
    let kept = finding(&wsl2, &linux_alpha_build());
    assert_eq!(kept.status, FindingStatus::Unverified);
    assert!(kept.reason.contains("could not be reread") && kept.reason.contains("no longer stored"), "{}", kept.reason);
    assert_eq!(kept.first_observed, original.first_observed, "the prior finding stays intact");
    assert!(wsl2.unverified.iter().any(|work| work.subject == "run 900 attempt 1" && work.reason.contains("could not be reread")), "{:?}", wsl2.unverified);
    assert_ne!(report(&evaluation, WINDOWS).verdict, CoverageVerdict::Incomplete, "a WSL2 finding's record does not interrupt Windows");
}

#[test]
fn a_build_whose_impacted_cells_were_truncated_is_never_proven_removed() {
    let world = world();
    let windows_only = plan(3, vec![planned("alpha", WINDOWS, None)], vec![anchor(WINDOWS, None, &["alpha"], &[], None), anchor(WSL2, None, &[], &[], None)]);
    admit(&world, 900, 1, 3, Some(&windows_only), |_| {});
    let mut build = retained_failure(linux_alpha_build(), FindingStatus::Failing);
    build.impacted_cells = vec![cell("alpha", WSL2)];
    build.impacted_cells_omitted = 3;

    let wsl2 = report(&evaluate(&world, vec![retained(ReportEnvironment::Wsl2, build, Vec::new())]), WSL2);

    let found = finding(&wsl2, &linux_alpha_build());
    assert_eq!(found.status, FindingStatus::Unverified, "{found:?}");
    assert!(found.reason.contains("removal is not proven, because 3 of its impacted cells were not retained"), "{}", found.reason);
}

#[test]
fn a_retained_run_record_source_of_another_layout_is_refused_before_any_read() {
    let world = world();
    let mut previous = retained(ReportEnvironment::Wsl2, retained_failure(linux_alpha_build(), FindingStatus::Failing), Vec::new());
    previous.sources = vec![RetainedSource::RunRecord { key: ObjectKey("other/runs/900/1/post-merge-record.json".to_owned()), head: id(1) }];

    let refused = ready(world.client.evaluate_failure_report(&FailureReportRequest { retained: vec![previous], ..FailureReportRequest::new(tip()) }));

    assert!(matches!(&refused, Err(EvidenceError::InvalidInput(reason)) if reason.contains("not a run-record key")), "{refused:?}");
    assert_eq!(world.store.calls().len(), 0);
}

#[test]
fn an_unfinished_attempt_makes_the_report_incomplete_and_keeps_the_verified_subset() {
    let world = world();
    admit(&world, 900, 1, 3, Some(&alpha_plan(3)), |_| {});
    // Attempt 2's ingestion stopped after the start marker.
    let (admission, bytes) = fixtures::admission_of(900, 2, &commit(3));
    let source = AttemptSource {
        run_id: 900,
        attempt: 2,
        admission: AdmissionSource::Verified { bytes, admission: VerifiedAdmission { admission, main_tip: tip(), tree: ObjectId(tree(3)) } },
        record: MemberSource::Unavailable("the artifact download failed".to_owned()),
        plan: MemberSource::Unavailable("the artifact download failed".to_owned()),
    };
    ready(store_attempt(world.store.as_ref(), &keys(), &source));
    let failure = observation("alpha", WINDOWS, "fail", "w1", junit("alpha", &[(BROKEN, "fail", "0.2")]), hosted(900, 1));
    publish(&world, "alpha", WINDOWS, 3, None, &[&failure]);

    let evaluation = evaluate(&world, Vec::new());

    assert!(!evaluation.complete);
    let event = evaluation.events.iter().find(|event| event.subject == "run 900 attempt 2").expect("the unfinished attempt is named");
    assert!(event.detail.contains("did not finish"), "{}", event.detail);
    let windows = report(&evaluation, WINDOWS);
    assert_eq!(windows.verdict, CoverageVerdict::Incomplete);
    assert_eq!(finding(&windows, &test_key("alpha", WINDOWS, FindingKind::TestFailure, BROKEN)).status, FindingStatus::Failing);
    // Each environment's own report names the interruption, so a published
    // report shows it, not only the run summary.
    for environment in [WINDOWS, WSL2] {
        let current = report(&evaluation, environment);
        assert_eq!(current.verdict, CoverageVerdict::Incomplete);
        let work = current.unverified.iter().find(|work| work.subject == "run 900 attempt 2").expect("the interruption is unverified work");
        assert_eq!((work.reason.as_str(), work.source.as_ref()), (event.detail.as_str(), event.source.as_ref()));
    }
}

#[test]
fn a_tip_without_a_plan_is_incomplete_and_keeps_retained_findings() {
    let world = world();
    admit(&world, 900, 1, 3, None, |_| {});
    let key = test_key("alpha", WINDOWS, FindingKind::TestFailure, BROKEN);
    let previous = retained(ReportEnvironment::Windows, retained_failure(key.clone(), FindingStatus::Failing), Vec::new());

    let evaluation = evaluate(&world, vec![previous]);

    assert!(!evaluation.complete);
    assert!(evaluation.events.iter().any(|event| event.detail.contains("ended before planning")), "{:?}", evaluation.events);
    let windows = report(&evaluation, WINDOWS);
    assert_eq!(windows.verdict, CoverageVerdict::Incomplete);
    assert_eq!(finding(&windows, &key).status, FindingStatus::Failing, "nothing is concluded about the tip");
    assert!(windows.plan_digests.is_empty());
}

#[test]
fn a_listing_that_changes_before_its_recheck_reruns_the_round() {
    let world = world();
    admit(&world, 900, 1, 3, Some(&alpha_plan(3)), |_| {});
    let prefix = keys().run_index_prefix(Some(&tip())).expect("prefix").0;
    let mut calls = 0;
    world.store.hook_key(Op::List, &prefix, u32::MAX, move |_, objects| {
        calls += 1;
        if calls == 2 {
            // Another ingestion rewrote an entry between the read and the recheck.
            let key = objects.keys().into_iter().find(|key| key.ends_with("started.json")).expect("an entry");
            let bytes = objects.bytes(&key).expect("bytes");
            objects.insert(&key, bytes);
        }
        None
    });

    let evaluation = evaluate(&world, Vec::new());

    assert_eq!(evaluation.rounds, 2);
    assert!(evaluation.complete, "the second round was stable: {:?}", evaluation.events);
}

#[test]
fn a_listing_that_changes_every_round_names_the_interruption_in_each_report() {
    let world = world();
    admit(&world, 900, 1, 3, Some(&alpha_plan(3)), |_| {});
    let failure = observation("alpha", WINDOWS, "fail", "w1", junit("alpha", &[(BROKEN, "fail", "0.2")]), hosted(900, 1));
    publish(&world, "alpha", WINDOWS, 3, None, &[&failure]);
    let prefix = keys().run_index_prefix(Some(&tip())).expect("prefix").0;
    let mut calls = 0;
    world.store.hook_key(Op::List, &prefix, u32::MAX, move |_, objects| {
        calls += 1;
        if calls % 2 == 0 {
            // Every recheck sees an entry another ingestion rewrote.
            let key = objects.keys().into_iter().find(|key| key.ends_with("started.json")).expect("an entry");
            let bytes = objects.bytes(&key).expect("bytes");
            objects.insert(&key, bytes);
        }
        None
    });

    let evaluation = evaluate(&world, Vec::new());

    assert!(!evaluation.complete);
    for environment in [WINDOWS, WSL2] {
        let current = report(&evaluation, environment);
        assert_eq!(current.verdict, CoverageVerdict::Incomplete);
        assert!(
            current.unverified.iter().any(|work| work.subject == "evaluation" && work.reason.contains("changed in each")),
            "{:?}",
            current.unverified
        );
    }
    let windows = report(&evaluation, WINDOWS);
    assert_eq!(finding(&windows, &test_key("alpha", WINDOWS, FindingKind::TestFailure, BROKEN)).status, FindingStatus::Failing);
}

/// A store whose listings never answer.
struct Hanging(Arc<MemoryStore>);

#[async_trait]
impl ObjectStore for Hanging {
    async fn get(&self, key: &ObjectKey, limit: u64) -> Result<Option<ObjectBody>, EvidenceError> {
        self.0.get(key, limit).await
    }
    async fn put_create(&self, key: &ObjectKey, body: Bytes) -> Result<PutOutcome, EvidenceError> {
        self.0.put_create(key, body).await
    }
    async fn put_match(&self, key: &ObjectKey, expected: &evidence_client::storage::ETag, body: Bytes) -> Result<PutOutcome, EvidenceError> {
        self.0.put_match(key, expected, body).await
    }
    async fn head(&self, key: &ObjectKey) -> Result<Option<ObjectMeta>, EvidenceError> {
        self.0.head(key).await
    }
    async fn list_page(&self, _: &ObjectKey, _: Option<&str>) -> Result<ListPage, EvidenceError> {
        std::future::pending().await
    }
    async fn delete(&self, key: &ObjectKey) -> Result<(), EvidenceError> {
        self.0.delete(key).await
    }
}

#[test]
fn a_round_past_its_deadline_is_incomplete_and_keeps_retained_findings() {
    let memory = Arc::new(MemoryStore::new());
    let world = world_over(Arc::new(Hanging(memory.clone())), memory);
    let key = test_key("alpha", WINDOWS, FindingKind::TestFailure, BROKEN);
    let request = FailureReportRequest {
        retained: vec![retained(ReportEnvironment::Windows, retained_failure(key.clone(), FindingStatus::Failing), Vec::new())],
        round_deadline: Duration::from_millis(20),
        ..FailureReportRequest::new(tip())
    };
    let runtime = tokio::runtime::Builder::new_current_thread().enable_time().build().expect("runtime");

    let evaluation = runtime.block_on(world.client.evaluate_failure_report(&request)).expect("evaluates");

    assert!(!evaluation.complete);
    assert!(evaluation.events.iter().any(|event| event.detail.contains("deadline")), "{:?}", evaluation.events);
    let windows = report(&evaluation, WINDOWS);
    assert_eq!(windows.verdict, CoverageVerdict::Incomplete);
    assert_eq!(finding(&windows, &key).status, FindingStatus::Failing);
    assert!(windows.unverified.iter().any(|work| work.reason.contains("ran out of time")), "{:?}", windows.unverified);
}

// --- retention, removal, thresholds ----------------------------------------------------

#[test]
fn a_retained_failure_whose_report_expired_is_kept_as_unverified_beside_its_cell_failure() {
    let world = world();
    admit(&world, 900, 1, 3, Some(&alpha_plan(3)), |_| {});
    let failure = observation("alpha", WINDOWS, "fail", "w1", junit("alpha", &[(BROKEN, "fail", "0.2")]), hosted(900, 1));
    let index = publish(&world, "alpha", WINDOWS, 3, None, &[&failure]);
    let key = test_key("alpha", WINDOWS, FindingKind::TestFailure, BROKEN);
    let first = report(&evaluate(&world, Vec::new()), WINDOWS);
    let previous = retained(ReportEnvironment::Windows, finding(&first, &key).clone(), vec![index]);
    world.store.with(|objects| objects.remove(&keys().blob(&sha256(&failure.report)).expect("blob key").0));

    let windows = report(&evaluate(&world, vec![previous]), WINDOWS);

    let kept = finding(&windows, &key);
    assert_eq!(kept.status, FindingStatus::Unverified, "{kept:?}");
    assert!(kept.reason.starts_with("awaiting verification"), "{}", kept.reason);
    assert_eq!(kept.first_observed, finding(&first, &key).first_observed, "its history is not erased");
    assert_eq!(finding(&windows, &FindingKey::Cell { cell: cell("alpha", WINDOWS) }).status, FindingStatus::Failing);
}

/// A retained finding carried through the delivery state past a later
/// 0.2 s pass at the same commit.
struct Carried {
    previous: Finding,
    current: EnvironmentReport,
    adverse: String,
    later: String,
}

fn report_environment(environment: &str) -> ReportEnvironment {
    if environment == WINDOWS { ReportEnvironment::Windows } else { ReportEnvironment::Wsl2 }
}

/// What a later evaluation retains of `finding`, read back from the
/// persisted delivery state with its original cell-index source.
fn through_state(environment: &str, finding: &Finding, index: ObjectKey) -> Vec<RetainedFinding> {
    let mut state = DeliveryState::empty(report_environment(environment));
    state.history = vec![FindingRecord::from_finding(finding, vec![RetainedSource::CellIndex(index)], &tip())];
    DeliveryState::parse(&state.to_bytes().expect("bytes")).expect("loads").retained()
}

/// Run 900 at C3 records a failing (`TestFailure`) or seven-second
/// (`SlowTest`) observation of `BROKEN`; its finding is evaluated and
/// carried through the delivery state. A 0.2 s pass at C3 follows: in its
/// own collection, unordered, or with `retry` in the same document as an
/// explicit retry. With `report_gone` only the first observation's report
/// blob is then removed.
fn carried_past_a_later_pass(environment: &str, kind: FindingKind, retry: bool, report_gone: bool) -> Carried {
    let adverse = match kind {
        FindingKind::TestFailure => observation("alpha", environment, "fail", "a1", junit("alpha", &[(BROKEN, "fail", "0.2")]), hosted(900, 1)),
        FindingKind::SlowTest => observation("alpha", environment, "pass", "a1", junit("alpha", &[(BROKEN, "pass", "7.0")]), |_| {}),
        other => panic!("{other:?} is not a test finding"),
    };
    let adverse_id = adverse.id();
    let later = observation("alpha", environment, "pass", "a2", junit("alpha", &[(BROKEN, "pass", "0.2")]), move |value| {
        if retry {
            retry_of(adverse_id)(value);
        }
    });
    let key = test_key("alpha", environment, kind, BROKEN);
    let first = world();
    admit(&first, 900, 1, 3, Some(&alpha_plan(3)), |_| {});
    let index = publish(&first, "alpha", environment, 3, None, &[&adverse]);
    let previous = finding(&report(&evaluate(&first, Vec::new()), environment), &key).clone();
    assert!(previous.status.is_active(), "{previous:?}");
    let retained = through_state(environment, &previous, index);
    let world = if retry {
        let again = world();
        admit(&again, 900, 1, 3, Some(&alpha_plan(3)), |_| {});
        publish(&again, "alpha", environment, 3, None, &[&adverse, &later]);
        again
    } else {
        publish(&first, "alpha", environment, 3, None, &[&later]);
        first
    };
    if report_gone {
        world.store.with(|objects| objects.remove(&keys().blob(&sha256(&adverse.report)).expect("blob key").0));
    }
    let current = report(&evaluate(&world, retained), environment);
    Carried { previous, current, adverse: adverse.id(), later: later.id() }
}

/// The finding stays unverified with its original evidence, persists as
/// unverified, and is rendered outside the Resolved section.
fn assert_held(carried: &Carried, key: &FindingKey) {
    let held = finding(&carried.current, key);
    assert_eq!(held.status, FindingStatus::Unverified, "{held:?}");
    assert!(held.reason.starts_with("awaiting verification") && held.reason.contains(&carried.adverse), "{}", held.reason);
    assert!(held.resolved_by.is_empty(), "{held:?}");
    assert_eq!(
        (&held.first_observed, &held.latest, &held.duration),
        (&carried.previous.first_observed, &carried.previous.latest, &carried.previous.duration),
        "the original evidence references and measurement are kept"
    );
    assert_ne!(carried.current.verdict, CoverageVerdict::Green);

    let FindingKey::Test { cell, .. } = key else { panic!("a test finding") };
    let index = keys().cell_index(&Scope::Main, cell, &InputDescriptor::Tree(ObjectId(tree(3)))).expect("index key");
    let persisted = through_state(&cell.environment, held, index);
    assert_eq!(persisted[0].finding.status, FindingStatus::Unverified, "the state keeps it unresolved");

    let ctx = RenderContext { repository: context().full_name, date: "2026-11-23".to_owned(), ..RenderContext::default() };
    let comment = comment_body(&carried.current, &ctx);
    let resolved = &comment[comment.find("### Resolved").expect("a Resolved section")..comment.find("### No longer applicable").expect("a later section")];
    assert!(resolved.contains("None."), "{resolved}");
    assert!(comment[comment.find("### Unverified").expect("an Unverified section")..].contains(BROKEN), "{comment}");
}

macro_rules! per_environment {
    ($($check:ident => $windows:ident, $wsl2:ident;)*) => {$(
        #[test]
        fn $windows() {
            $check(WINDOWS);
        }

        #[test]
        fn $wsl2() {
            $check(WSL2);
        }
    )*};
}

per_environment! {
    unordered_pass_keeps_a_failure_whose_report_is_gone_unverified
        => a_windows_failure_whose_report_is_gone_is_not_resolved_by_an_unordered_pass,
           a_wsl2_failure_whose_report_is_gone_is_not_resolved_by_an_unordered_pass;
    unordered_pass_keeps_a_slow_test_whose_report_is_gone_unverified
        => a_windows_slow_test_whose_report_is_gone_is_not_resolved_by_an_unordered_fast_pass,
           a_wsl2_slow_test_whose_report_is_gone_is_not_resolved_by_an_unordered_fast_pass;
    unordered_pass_with_both_reports_is_a_conflict_and_still_slow
        => a_windows_unordered_pass_with_both_reports_is_a_conflict_and_still_slow,
           a_wsl2_unordered_pass_with_both_reports_is_a_conflict_and_still_slow;
    explicit_retry_resolves_with_or_without_the_old_report
        => a_windows_explicit_retry_resolves_failure_and_slowness_with_or_without_the_old_report,
           a_wsl2_explicit_retry_resolves_failure_and_slowness_with_or_without_the_old_report;
}

fn unordered_pass_keeps_a_failure_whose_report_is_gone_unverified(environment: &str) {
    let carried = carried_past_a_later_pass(environment, FindingKind::TestFailure, false, true);

    let key = test_key("alpha", environment, FindingKind::TestFailure, BROKEN);
    assert_held(&carried, &key);
    assert!(finding(&carried.current, &key).reason.contains("report of observation"), "the unavailable report is named");
    let anonymous = finding(&carried.current, &FindingKey::Cell { cell: cell("alpha", environment) });
    assert_eq!(anonymous.status, FindingStatus::Conflicting, "the cell conflict is preserved: {anonymous:?}");
}

fn unordered_pass_keeps_a_slow_test_whose_report_is_gone_unverified(environment: &str) {
    let carried = carried_past_a_later_pass(environment, FindingKind::SlowTest, false, true);

    let key = test_key("alpha", environment, FindingKind::SlowTest, BROKEN);
    assert_held(&carried, &key);
    assert_eq!(carried.previous.duration.as_ref().map(|duration| duration.seconds), Some(7.0));
}

fn unordered_pass_with_both_reports_is_a_conflict_and_still_slow(environment: &str) {
    let failure = carried_past_a_later_pass(environment, FindingKind::TestFailure, false, false);
    let slow = carried_past_a_later_pass(environment, FindingKind::SlowTest, false, false);

    let failing = finding(&failure.current, &test_key("alpha", environment, FindingKind::TestFailure, BROKEN));
    assert_eq!(failing.status, FindingStatus::Conflicting, "{failing:?}");
    let measured = finding(&slow.current, &test_key("alpha", environment, FindingKind::SlowTest, BROKEN));
    assert_eq!(measured.status, FindingStatus::Slow, "{measured:?}");
    assert!(measured.reason.contains("none is ordered after this one"), "{}", measured.reason);
}

fn explicit_retry_resolves_with_or_without_the_old_report(environment: &str) {
    for kind in [FindingKind::TestFailure, FindingKind::SlowTest] {
        for report_gone in [false, true] {
            let carried = carried_past_a_later_pass(environment, kind, true, report_gone);

            let found = finding(&carried.current, &test_key("alpha", environment, kind, BROKEN));
            assert_eq!(found.status, FindingStatus::Resolved, "{kind:?}, report gone: {report_gone}: {found:?}");
            assert_eq!(found.resolved_by, std::slice::from_ref(&carried.later));
        }
    }
}

#[test]
fn a_pass_at_a_descendant_commit_resolves_a_finding_whose_observation_left_the_collection() {
    for (kind, adverse) in [(FindingKind::TestFailure, (BROKEN, "fail", "0.2")), (FindingKind::SlowTest, (BROKEN, "pass", "7.0"))] {
        let first = world();
        admit(&first, 900, 1, 3, Some(&alpha_plan(3)), |_| {});
        let outcome = if kind == FindingKind::TestFailure { "fail" } else { "pass" };
        publish(&first, "alpha", WINDOWS, 3, None, &[&observation("alpha", WINDOWS, outcome, "a1", junit("alpha", &[adverse]), |_| {})]);
        let key = test_key("alpha", WINDOWS, kind, BROKEN);
        let at_c3 = finding(&report(&evaluate(&first, Vec::new()), WINDOWS), &key).clone();
        // The same finding as if it had been observed at C2.
        let mut at_c2 = at_c3.clone();
        for citation in at_c2.latest.iter_mut().map(|latest| &mut latest.citation).chain(&mut at_c2.first_observed) {
            citation.commit = Some(id(2));
        }
        let world = world();
        admit(&world, 900, 1, 3, Some(&alpha_plan(3)), |_| {});
        publish(&world, "alpha", WINDOWS, 3, None, &[&observation("alpha", WINDOWS, "pass", "a2", junit("alpha", &[(BROKEN, "pass", "0.2")]), |_| {})]);

        let descendant = report(&evaluate(&world, vec![retained(ReportEnvironment::Windows, at_c2, Vec::new())]), WINDOWS);
        let same_commit = report(&evaluate(&world, vec![retained(ReportEnvironment::Windows, at_c3, Vec::new())]), WINDOWS);

        assert_eq!(finding(&descendant, &key).status, FindingStatus::Resolved, "{kind:?}: {:?}", finding(&descendant, &key));
        let held = finding(&same_commit, &key);
        assert_eq!(held.status, FindingStatus::Unverified, "{kind:?}: {held:?}");
        assert!(held.reason.contains("no longer among the qualifying observations"), "{}", held.reason);
    }
}

#[test]
fn a_retained_cell_failure_whose_observation_left_the_collection_needs_an_ordered_pass() {
    let first = world();
    admit(&first, 900, 1, 3, Some(&alpha_plan(3)), |_| {});
    // A failed cell whose report names no failed test: an anonymous cell finding.
    publish(&first, "alpha", WINDOWS, 3, None, &[&observation("alpha", WINDOWS, "fail", "a1", junit("alpha", &[(OTHER, "pass", "0.1")]), |_| {})]);
    let key = FindingKey::Cell { cell: cell("alpha", WINDOWS) };
    let at_c3 = finding(&report(&evaluate(&first, Vec::new()), WINDOWS), &key).clone();
    assert_eq!(at_c3.status, FindingStatus::Failing, "{at_c3:?}");
    let mut at_c2 = at_c3.clone();
    for citation in at_c2.latest.iter_mut().map(|latest| &mut latest.citation).chain(&mut at_c2.first_observed) {
        citation.commit = Some(id(2));
    }
    let world = world();
    admit(&world, 900, 1, 3, Some(&alpha_plan(3)), |_| {});
    publish(&world, "alpha", WINDOWS, 3, None, &[&observation("alpha", WINDOWS, "pass", "a2", junit("alpha", &[(OTHER, "pass", "0.1")]), |_| {})]);

    let descendant = report(&evaluate(&world, vec![retained(ReportEnvironment::Windows, at_c2, Vec::new())]), WINDOWS);
    let same_commit = report(&evaluate(&world, vec![retained(ReportEnvironment::Windows, at_c3.clone(), Vec::new())]), WINDOWS);

    assert_eq!(finding(&descendant, &key).status, FindingStatus::Resolved, "{:?}", finding(&descendant, &key));
    let held = finding(&same_commit, &key);
    assert_eq!(held.status, FindingStatus::Unverified, "{held:?}");
    assert!(held.reason.starts_with("awaiting verification") && held.reason.contains("no longer among the qualifying observations"), "{}", held.reason);
    assert!(held.resolved_by.is_empty(), "{held:?}");
    assert_eq!((&held.first_observed, &held.latest), (&at_c3.first_observed, &at_c3.latest), "its evidence references are kept");
    assert_ne!(same_commit.verdict, CoverageVerdict::Green);
}

#[test]
fn a_test_the_whole_tier_listing_no_longer_names_is_no_longer_applicable() {
    let world = world();
    admit(&world, 900, 1, 3, Some(&alpha_plan(3)), |_| {});
    let pass = listed_pass("alpha", WINDOWS, "w1", junit("alpha", &[(OTHER, "pass", "0.1")]), &[OTHER]);
    publish(&world, "alpha", WINDOWS, 3, None, &[&pass]);
    let removed = test_key("alpha", WINDOWS, FindingKind::TestFailure, BROKEN);
    let previous = retained(ReportEnvironment::Windows, retained_failure(removed.clone(), FindingStatus::Failing), Vec::new());

    let windows = report(&evaluate(&world, vec![previous]), WINDOWS);

    let found = finding(&windows, &removed);
    assert_eq!(found.status, FindingStatus::NoLongerApplicable, "{found:?}");
    assert_eq!(found.resolved_by, [pass.id()]);
}

#[test]
fn a_removed_slow_test_the_whole_tier_listing_no_longer_names_is_no_longer_applicable() {
    let world = world();
    admit(&world, 900, 1, 3, Some(&alpha_plan(3)), |_| {});
    let pass = listed_pass("alpha", WINDOWS, "w1", junit("alpha", &[(OTHER, "pass", "0.1")]), &[OTHER]);
    publish(&world, "alpha", WINDOWS, 3, None, &[&pass]);
    let removed = test_key("alpha", WINDOWS, FindingKind::SlowTest, BROKEN);
    let previous = retained(ReportEnvironment::Windows, retained_failure(removed.clone(), FindingStatus::Slow), Vec::new());

    let windows = report(&evaluate(&world, vec![previous]), WINDOWS);

    let found = finding(&windows, &removed);
    assert_eq!(found.status, FindingStatus::NoLongerApplicable, "{found:?}");
    assert_eq!(found.resolved_by, [pass.id()]);
}

#[test]
fn a_listed_slow_test_without_a_current_measurement_stays_unverified() {
    let world = world();
    admit(&world, 900, 1, 3, Some(&alpha_plan(3)), |_| {});
    // The listing still names the test; the report carries no timing of it.
    let pass = listed_pass("alpha", WINDOWS, "w1", junit("alpha", &[(OTHER, "pass", "0.1")]), &[OTHER, BROKEN]);
    publish(&world, "alpha", WINDOWS, 3, None, &[&pass]);
    let listed = test_key("alpha", WINDOWS, FindingKind::SlowTest, BROKEN);
    let previous = retained(ReportEnvironment::Windows, retained_failure(listed.clone(), FindingStatus::Slow), Vec::new());

    let windows = report(&evaluate(&world, vec![previous]), WINDOWS);

    let found = finding(&windows, &listed);
    assert_eq!(found.status, FindingStatus::Unverified, "{found:?}");
    assert!(found.reason.starts_with("awaiting verification"), "{}", found.reason);
}

#[test]
fn a_retained_cell_failure_resolves_on_a_whole_tier_pass_without_inventing_a_test() {
    let world = world();
    admit(&world, 900, 1, 3, Some(&alpha_plan(3)), |_| {});
    let pass = listed_pass("alpha", WINDOWS, "w1", junit("alpha", &[(OTHER, "pass", "0.1")]), &[OTHER]);
    publish(&world, "alpha", WINDOWS, 3, None, &[&pass]);
    let key = FindingKey::Cell { cell: cell("alpha", WINDOWS) };
    let previous = retained(ReportEnvironment::Windows, retained_failure(key.clone(), FindingStatus::Failing), Vec::new());

    let windows = report(&evaluate(&world, vec![previous]), WINDOWS);

    assert_eq!(statuses(&windows), [(key.stable(), FindingStatus::Resolved)], "no test identity is invented");
    assert_eq!(finding(&windows, &key).resolved_by, [pass.id()]);
}

#[test]
fn a_retained_build_whose_consumers_coverage_no_longer_requires_is_no_longer_applicable() {
    let world = world();
    let windows_only = plan(3, vec![planned("alpha", WINDOWS, None)], vec![anchor(WINDOWS, None, &["alpha"], &[], None), anchor(WSL2, None, &[], &[], None)]);
    admit(&world, 900, 1, 3, Some(&windows_only), |_| {});
    let key = FindingKey::Build(BuildIdentity {
        producer: LINUX.to_owned(),
        package: "alpha".to_owned(),
        target: "x86_64-unknown-linux-gnu".to_owned(),
        profile: "test".to_owned(),
        stage: "compile".to_owned(),
    });
    let mut build = retained_failure(key.clone(), FindingStatus::Failing);
    build.impacted_cells = vec![cell("alpha", WSL2)];

    let wsl2 = report(&evaluate(&world, vec![retained(ReportEnvironment::Wsl2, build, Vec::new())]), WSL2);

    let found = finding(&wsl2, &key);
    assert_eq!(found.status, FindingStatus::NoLongerApplicable, "{found:?}");
    assert_eq!(found.reason, "canonical coverage no longer requires any cell that consumed this build");
}

#[test]
fn a_threshold_change_reclassifies_a_retained_slow_test_with_its_reason() {
    let world = world();
    world.repo.file(3, CONFIG_PATH, b"[profile.default]\nslow-timeout = \"10s\"\n");
    admit(&world, 900, 1, 3, Some(&alpha_plan(3)), |_| {});
    let pass = observation("alpha", WINDOWS, "pass", "w1", junit("alpha", &[(OTHER, "pass", "7.0")]), |_| {});
    publish(&world, "alpha", WINDOWS, 3, None, &[&pass]);
    // The earlier evaluation, at a 5 s threshold, found it slow.
    let key = test_key("alpha", WINDOWS, FindingKind::SlowTest, OTHER);
    let mut slow = retained_failure(key.clone(), FindingStatus::Slow);
    slow.duration = Some(evidence_client::failure_reports::SlowMeasurement {
        seconds: 7.0,
        threshold: evidence_client::failure_reports::Threshold { seconds: 5.0, config_blob: world.repo.blob_of(2, CONFIG_PATH), commit: id(2) },
        outcome: "passed".to_owned(),
        reclassified: None,
    });

    let windows = report(&evaluate(&world, vec![retained(ReportEnvironment::Windows, slow, Vec::new())]), WINDOWS);

    let found = finding(&windows, &key);
    assert_eq!(found.status, FindingStatus::Resolved);
    assert!(found.reason.starts_with("reclassified:"), "{}", found.reason);
    let duration = found.duration.as_ref().expect("duration");
    assert_eq!(duration.threshold.seconds, 10.0);
    assert_eq!(duration.reclassified.as_deref(), Some("the threshold changed from 5 s to 10 s"));
}

#[test]
fn a_threshold_change_after_a_state_round_trip_explains_the_reclassification() {
    let world = world();
    admit(&world, 900, 1, 3, Some(&alpha_plan(3)), |_| {});
    let pass = observation("alpha", WINDOWS, "pass", "w1", junit("alpha", &[(OTHER, "pass", "7.0")]), |_| {});
    publish(&world, "alpha", WINDOWS, 3, None, &[&pass]);
    let key = test_key("alpha", WINDOWS, FindingKind::SlowTest, OTHER);
    let at_five = finding(&report(&evaluate(&world, Vec::new()), WINDOWS), &key).clone();
    let five_blob = world.repo.blob_of(3, CONFIG_PATH);
    let mut state = DeliveryState::empty(ReportEnvironment::Windows);
    state.history = vec![FindingRecord::from_finding(&at_five, Vec::new(), &tip())];
    let restored = DeliveryState::parse(&state.to_bytes().expect("bytes")).expect("loads").retained();
    let in_memory = vec![retained(ReportEnvironment::Windows, at_five.clone(), Vec::new())];
    world.repo.file(3, CONFIG_PATH, b"[profile.default]\nslow-timeout = \"10s\"\n");

    let after_state = report(&evaluate(&world, restored.clone()), WINDOWS);
    let after_memory = report(&evaluate(&world, in_memory), WINDOWS);

    assert_eq!(restored[0].finding.duration, at_five.duration, "the measurement and its 5 s threshold survive the state");
    let found = finding(&after_state, &key);
    assert_eq!(found.status, FindingStatus::Resolved);
    assert_eq!(found.reason, "reclassified: the threshold changed from 5 s to 10 s; the current measurement of 7 s is below it");
    let duration = found.duration.as_ref().expect("duration");
    assert_eq!((duration.seconds, duration.threshold.seconds), (7.0, 10.0));
    assert_ne!(duration.threshold.config_blob, five_blob, "the new policy's revision is cited");
    assert_eq!(at_five.duration.as_ref().expect("measured at five").threshold.config_blob, five_blob);
    assert_eq!(found, finding(&after_memory, &key), "persisted history decides exactly as in-memory history");
}

#[test]
fn a_malformed_nextest_config_leaves_slow_unverified_at_its_location_and_failures_reported() {
    let world = world();
    world.repo.file(3, CONFIG_PATH, b"[profile.default]\nslow-timeout = 5\n");
    admit(&world, 900, 1, 3, Some(&alpha_plan(3)), |_| {});
    let failure = observation("alpha", WINDOWS, "fail", "w1", junit("alpha", &[(BROKEN, "fail", "9.0")]), hosted(900, 1));
    publish(&world, "alpha", WINDOWS, 3, None, &[&failure]);

    let windows = report(&evaluate(&world, Vec::new()), WINDOWS);

    match &windows.threshold {
        ThresholdState::Unavailable { location, .. } => assert_eq!(location, ".config/nextest.toml: profile.default.slow-timeout"),
        other => panic!("{other:?}"),
    }
    assert_eq!(statuses(&windows), [(test_key("alpha", WINDOWS, FindingKind::TestFailure, BROKEN).stable(), FindingStatus::Failing)]);
}

// --- coverage --------------------------------------------------------------------------

#[test]
fn overlapping_plans_cannot_hide_a_failing_cell_one_of_them_omits() {
    let world = world();
    let both = plan(3, vec![planned("alpha", WINDOWS, None), planned("beta", WINDOWS, None)], vec![anchor(WINDOWS, None, &["alpha", "beta"], &[], None), anchor(WSL2, None, &[], &[], None)]);
    let alpha_only = plan(3, vec![planned("alpha", WINDOWS, None)], vec![anchor(WINDOWS, None, &["alpha"], &[], None), anchor(WSL2, None, &[], &[], None)]);
    admit(&world, 900, 1, 3, Some(&both), |_| {});
    admit(&world, 901, 1, 3, Some(&alpha_only), |_| {});
    let pass = observation("alpha", WINDOWS, "pass", "w1", junit("alpha", &[(OTHER, "pass", "0.1")]), |_| {});
    let failure = observation("beta", WINDOWS, "fail", "w2", junit("beta", &[(BROKEN, "fail", "0.1")]), hosted(900, 1));
    publish(&world, "alpha", WINDOWS, 3, None, &[&pass]);
    publish(&world, "beta", WINDOWS, 3, None, &[&failure]);

    let windows = report(&evaluate(&world, Vec::new()), WINDOWS);

    assert_eq!(windows.plan_digests.len(), 2);
    assert_eq!(finding(&windows, &test_key("beta", WINDOWS, FindingKind::TestFailure, BROKEN)).status, FindingStatus::Failing);
    assert_eq!((windows.required_cells, windows.proven_cells), (2, 1));
    assert_eq!(windows.verdict, CoverageVerdict::Active);
}

#[test]
fn a_narrowed_pass_resolves_only_the_test_its_filter_names() {
    let world = world();
    const FILTER: &str = "test(=tests::broken)";
    let narrowed_plan = plan(3, vec![planned("alpha", WINDOWS, Some(FILTER))], vec![anchor(WINDOWS, None, &["alpha"], &[], None), anchor(WSL2, None, &[], &[], None)]);
    admit(&world, 900, 1, 3, Some(&narrowed_plan), |_| {});
    let pass = observation("alpha", WINDOWS, "pass", "w1", junit("alpha", &[(BROKEN, "pass", "0.1")]), narrowed(FILTER));
    publish(&world, "alpha", WINDOWS, 3, Some(FILTER), &[&pass]);
    let named = test_key("alpha", WINDOWS, FindingKind::TestFailure, BROKEN);
    let unrelated = test_key("alpha", WINDOWS, FindingKind::TestFailure, OTHER);
    let retained_findings = vec![
        retained(ReportEnvironment::Windows, retained_failure(named.clone(), FindingStatus::Failing), Vec::new()),
        retained(ReportEnvironment::Windows, retained_failure(unrelated.clone(), FindingStatus::Failing), Vec::new()),
    ];

    let windows = report(&evaluate(&world, retained_findings), WINDOWS);

    assert_eq!(finding(&windows, &named).status, FindingStatus::Resolved);
    let other = finding(&windows, &unrelated);
    assert_eq!(other.status, FindingStatus::Unverified);
    assert!(other.reason.starts_with("awaiting verification"), "{}", other.reason);
    assert_eq!(windows.proven_cells, 0, "a narrowed pass never proves the required whole tier");
    assert_ne!(windows.verdict, CoverageVerdict::Green);
}

#[test]
fn a_narrowed_pass_leaves_a_slow_test_its_filter_omits_unverified() {
    let world = world();
    const FILTER: &str = "test(=tests::broken)";
    let narrowed_plan = plan(3, vec![planned("alpha", WINDOWS, Some(FILTER))], vec![anchor(WINDOWS, None, &["alpha"], &[], None), anchor(WSL2, None, &[], &[], None)]);
    admit(&world, 900, 1, 3, Some(&narrowed_plan), |_| {});
    let pass = observation("alpha", WINDOWS, "pass", "w1", junit("alpha", &[(BROKEN, "pass", "0.1")]), narrowed(FILTER));
    publish(&world, "alpha", WINDOWS, 3, Some(FILTER), &[&pass]);
    let omitted = test_key("alpha", WINDOWS, FindingKind::SlowTest, OTHER);
    let previous = retained(ReportEnvironment::Windows, retained_failure(omitted.clone(), FindingStatus::Slow), Vec::new());

    let windows = report(&evaluate(&world, vec![previous]), WINDOWS);

    let found = finding(&windows, &omitted);
    assert_eq!(found.status, FindingStatus::Unverified, "omission by a filter never proves removal: {found:?}");
    assert!(found.reason.starts_with("awaiting verification"), "{}", found.reason);
}

#[test]
fn an_accepted_gap_is_counted_and_never_green() {
    let world = world();
    let mut gap = planned("beta", WINDOWS, None);
    gap["execution"] = json!("omit");
    gap["state"] = json!("accepted-gap");
    let with_gap = plan(3, vec![planned("alpha", WINDOWS, None), gap], vec![anchor(WINDOWS, None, &["alpha", "beta"], &[], None), anchor(WSL2, None, &[], &[], None)]);
    admit(&world, 900, 1, 3, Some(&with_gap), |_| {});
    let pass = observation("alpha", WINDOWS, "pass", "w1", junit("alpha", &[(OTHER, "pass", "0.1")]), |_| {});
    publish(&world, "alpha", WINDOWS, 3, None, &[&pass]);

    let windows = report(&evaluate(&world, Vec::new()), WINDOWS);

    assert_eq!((windows.required_cells, windows.proven_cells, windows.accepted_gaps), (2, 1, 1));
    assert!(windows.unverified.is_empty(), "a gap is not unverified work: {:?}", windows.unverified);
    assert_eq!(windows.verdict, CoverageVerdict::ScopeClear);
}

#[test]
fn a_completely_read_empty_scope_is_scope_clear_and_a_proven_environment_is_green() {
    let world = world();
    let empty = plan(3, Vec::new(), vec![anchor(WINDOWS, None, &[], &[], None), anchor(WSL2, None, &["alpha"], &[], None)]);
    admit(&world, 900, 1, 3, Some(&empty), |_| {});
    let pass = observation("alpha", WSL2, "pass", "l1", junit("alpha", &[(OTHER, "pass", "0.1")]), |_| {});
    let wsl2_plan = plan(3, vec![planned("alpha", WSL2, None)], vec![anchor(WINDOWS, None, &[], &[], None), anchor(WSL2, None, &["alpha"], &[], None)]);
    admit(&world, 901, 1, 3, Some(&wsl2_plan), |_| {});
    publish(&world, "alpha", WSL2, 3, None, &[&pass]);

    let evaluation = evaluate(&world, Vec::new());

    assert!(evaluation.complete, "{:?}", evaluation.events);
    let windows = report(&evaluation, WINDOWS);
    assert_eq!((windows.required_cells, windows.verdict), (0, CoverageVerdict::ScopeClear), "zero cells give zero pass credit");
    let wsl2 = report(&evaluation, WSL2);
    assert_eq!((wsl2.required_cells, wsl2.proven_cells), (1, 1));
    assert_eq!(wsl2.verdict, CoverageVerdict::Green, "{wsl2:?}");
}

/// A certification of `alpha` L1 on WSL2 at C1, stored durably unless
/// `durable` is false. Returns `(certification_sha256, plan_sha256)`.
fn certified(world: &World, durable: bool) -> (String, String) {
    let certified_plan = json!({
        "schema_version": 10, "head": commit(1),
        "cells": [{"package": "alpha", "environment": WSL2, "gate": "L1", "execution": "execute", "state": "pending", "reusable": true}],
        "coverage_anchors": [anchor(WSL2, None, &["alpha"], &[], None)],
    })
    .to_string()
    .into_bytes();
    let run = RunFacts { run_id: 21, attempt: 1, head: commit(1), tree: tree(1) };
    let policy = EnvironmentPolicy::new(WSL2, &["schedule", "workflow_dispatch"]);
    let document = certification_document(&load_strict(&certified_plan, usize::MAX).expect("plan"), WSL2, &run, &[policy], (1, 1), true)
        .expect("certifiable");
    let certification = canonical(&document).into_bytes();
    let (certification_sha256, plan_sha256) = (sha256(&certification), sha256(&certified_plan));
    world.store.insert(&keys().plan(&plan_sha256).expect("plan key").0, certified_plan);
    if durable {
        let key = keys().anchor_certification(WSL2, &certification_sha256, &plan_sha256).expect("key");
        world.store.insert(&key.0, certification);
    }
    (certification_sha256, plan_sha256)
}

macro_rules! inherited_coverage {
    ($($name:ident: durable $durable:expr => $verdict:expr;)*) => {$(
        #[test]
        fn $name() {
            let world = world();
            let (certification, plan_sha) = certified(&world, $durable);
            let inheriting = plan(3, Vec::new(), vec![
                anchor(WINDOWS, None, &[], &[], None),
                anchor(WSL2, Some(1), &["alpha"], &["alpha"], Some((&certification, &plan_sha))),
            ]);
            admit(&world, 900, 1, 3, Some(&inheriting), |_| {});

            let wsl2 = report(&evaluate(&world, Vec::new()), WSL2);

            assert_eq!(wsl2.verdict, $verdict, "{wsl2:#?}");
            if $durable {
                assert_eq!((wsl2.required_cells, wsl2.proven_cells), (1, 1));
            } else {
                assert_eq!(wsl2.proven_cells, 0);
                assert!(wsl2.unverified[0].reason.contains("inherited coverage is unverified"), "{:?}", wsl2.unverified);
            }
        }
    )*};
}

inherited_coverage! {
    failure_report_inherited_coverage_with_a_durable_certification_is_proven: durable true => CoverageVerdict::Green;
    failure_report_inherited_coverage_without_a_durable_certification_is_unverified: durable false => CoverageVerdict::ScopeClear;
}

#[test]
fn interrupted_builds_and_cells_are_unverified_work_with_their_run_and_job() {
    let world = world();
    admit(&world, 900, 1, 3, Some(&alpha_plan(3)), |record| {
        record.builds = vec![build_row("alpha", WINDOWS, &[WINDOWS], "infrastructure")];
        record.cells = vec![cell_row("alpha", WINDOWS, "unavailable", Some("not-executed"), "the job was cancelled")];
    });

    let windows = report(&evaluate(&world, Vec::new()), WINDOWS);

    assert!(windows.findings.is_empty(), "an interruption is never a defect: {:?}", windows.findings);
    let build = windows.unverified.iter().find(|work| work.subject.starts_with("build alpha")).expect("the build");
    assert!(build.reason.contains("interrupted"), "{}", build.reason);
    let cell_work = windows.unverified.iter().find(|work| work.subject == "alpha / windows-latest / L1").expect("the cell");
    assert!(cell_work.reason.contains("unavailable (not-executed)"), "{}", cell_work.reason);
    let source = cell_work.source.as_ref().expect("cited");
    assert_eq!((source.run_id, source.attempt, source.job_id), (Some(900), Some(1), Some(7010)));
}

#[test]
fn a_retained_source_that_is_not_a_main_index_key_is_refused_before_any_read() {
    let world = world();
    let key = test_key("alpha", WINDOWS, FindingKind::TestFailure, BROKEN);
    let previous = retained(ReportEnvironment::Windows, retained_failure(key, FindingStatus::Failing), vec![ObjectKey("rb/runs/by-head/x".to_owned())]);
    let refused = ready(world.client.evaluate_failure_report(&FailureReportRequest { retained: vec![previous], ..FailureReportRequest::new(tip()) }));
    assert!(matches!(refused, Err(EvidenceError::InvalidInput(_))), "{refused:?}");
    assert_eq!(world.store.calls().len(), 0);
}

// --- input robustness at the public boundary --------------------------------------------

/// One loader as reconciliation consumes it: a control and one invalid
/// shape, each proving what is (not) concluded.
macro_rules! robustness {
    ($($name:ident: $setup:expr => $check:expr;)*) => {$(
        #[test]
        fn $name() {
            let world = world();
            let setup: fn(&World) = $setup;
            setup(&world);
            let evaluation = evaluate(&world, Vec::new());
            let check: fn(&FailureReportEvaluation) = $check;
            check(&evaluation);
        }
    )*};
}

fn junit_case(world: &World, report: Vec<u8>) {
    admit(world, 900, 1, 3, Some(&alpha_plan(3)), |_| {});
    let failure = observation("alpha", WINDOWS, "fail", "w1", report, hosted(900, 1));
    publish(world, "alpha", WINDOWS, 3, None, &[&failure]);
}

fn record_case(world: &World, tamper: bool) {
    admit(world, 900, 1, 3, Some(&alpha_plan(3)), |record| record.builds = vec![build_row("alpha", LINUX, &[LINUX, WSL2], "compile-failed")]);
    if tamper {
        let key = keys().run_member(900, 1, "post-merge-record.json").expect("key").0;
        world.store.insert(&key, b"{\"kind\": \"ci_post_merge_record\", \"schema_version\": 2}".to_vec());
    }
}

robustness! {
    failure_report_input_junit_control_names_the_failed_test: |world| junit_case(world, junit("alpha", &[(BROKEN, "fail", "0.1")])) => |evaluation| {
        assert_eq!(report(evaluation, WINDOWS).findings[0].key, test_key("alpha", WINDOWS, FindingKind::TestFailure, BROKEN));
    };
    failure_report_input_truncated_junit_concludes_no_test_and_is_located: |world| junit_case(world, b"<testsuites name=\"nextest-run\"><testsuite name=\"alpha::alpha\">".to_vec()) => |evaluation| {
        let windows = report(evaluation, WINDOWS);
        assert_eq!(statuses(&windows), [(FindingKey::Cell { cell: cell("alpha", WINDOWS) }.stable(), FindingStatus::Failing)]);
        assert!(windows.findings[0].reason.contains("does not read") && windows.findings[0].reason.contains("byte"), "{}", windows.findings[0].reason);
    };
    failure_report_input_nextest_toml_control_is_known: |world| junit_case(world, junit("alpha", &[(BROKEN, "fail", "0.1")])) => |evaluation| {
        assert!(matches!(report(evaluation, WINDOWS).threshold, ThresholdState::Known(_)));
    };
    failure_report_input_duplicate_nextest_key_is_located_and_failures_stay: |world| {
        world.repo.file(3, CONFIG_PATH, b"[profile.default]\nslow-timeout = \"5s\"\nslow-timeout = \"6s\"\n");
        junit_case(world, junit("alpha", &[(BROKEN, "fail", "9.0")]));
    } => |evaluation| {
        let windows = report(evaluation, WINDOWS);
        assert!(matches!(&windows.threshold, ThresholdState::Unavailable { location, .. } if location.starts_with(".config/nextest.toml: byte")), "{:?}", windows.threshold);
        assert_eq!(windows.findings.len(), 1, "no slow finding from an unknown threshold");
        assert_eq!(windows.findings[0].status, FindingStatus::Failing);
    };
    failure_report_input_run_record_control_is_read: |world| record_case(world, false) => |evaluation| {
        assert!(evaluation.complete);
        assert!(report(evaluation, WSL2).findings.iter().any(|finding| matches!(finding.key, FindingKey::Build(_))));
    };
    failure_report_input_a_tampered_run_record_is_invalid_and_concludes_nothing: |world| record_case(world, true) => |evaluation| {
        assert!(!evaluation.complete);
        let event = evaluation.events.iter().find(|event| event.subject == "run 900 attempt 1").expect("named");
        assert!(event.detail.contains("do not verify") && event.detail.contains("post-merge-record.json"), "{}", event.detail);
        for report in &evaluation.reports {
            assert_eq!(report.verdict, CoverageVerdict::Incomplete);
            assert!(report.findings.is_empty(), "nothing from the invalid record: {:?}", report.findings);
        }
    };
}

// --- checkpoint previews -------------------------------------------------------------------

/// Set to regenerate the golden previews instead of comparing them.
const REGENERATE: &str = "EVIDENCE_CLIENT_REGENERATE_PREVIEWS";

fn compare_preview(report: &EnvironmentReport, golden: &[(&str, &str)]) {
    let ctx = RenderContext { repository: context().full_name, date: "2026-11-23".to_owned(), ..RenderContext::default() };
    let files = preview_files(report, &ctx);
    if std::env::var_os(REGENERATE).is_some() {
        let root = biscuit_test_harness::manifest_dir!().join("tests/fixtures/failure_reports/preview");
        for (path, contents) in &files {
            let target = root.join(path);
            std::fs::create_dir_all(target.parent().expect("a parent")).expect("directory");
            std::fs::write(&target, contents).expect("written");
        }
        return;
    }
    let found: Vec<(&str, &str)> = files.iter().map(|(path, contents)| (path.as_str(), contents.as_str())).collect();
    assert_eq!(found.len(), golden.len());
    for ((path, contents), (golden_path, golden_contents)) in found.iter().zip(golden) {
        assert_eq!(path, golden_path);
        assert_eq!(contents.replace("\r\n", "\n"), golden_contents.replace("\r\n", "\n"), "{path} differs; set {REGENERATE}=1 to regenerate");
    }
}

#[test]
fn failure_report_windows_preview_matches_its_golden_files() {
    let world = world();
    admit(&world, 900, 1, 3, Some(&alpha_plan(3)), |record| {
        record.builds = vec![build_row("beta", WINDOWS, &[WINDOWS], "infrastructure")];
    });
    let failure = observation(
        "alpha",
        WINDOWS,
        "fail",
        "w1",
        junit("alpha", &[(BROKEN, "fail", "0.25"), (OTHER, "pass", "7.5")]),
        hosted(900, 1),
    );
    publish(&world, "alpha", WINDOWS, 3, None, &[&failure]);

    let windows = report(&evaluate(&world, Vec::new()), WINDOWS);

    assert_eq!(windows.active().count(), 2, "a failing and a slow test: {:#?}", windows.findings);
    assert!(!windows.unverified.is_empty());
    compare_preview(&windows, &[
        ("windows-latest/spec.md", include_str!("../fixtures/failure_reports/preview/windows-latest/spec.md")),
        ("windows-latest/comment.md", include_str!("../fixtures/failure_reports/preview/windows-latest/comment.md")),
        ("windows-latest/summary.md", include_str!("../fixtures/failure_reports/preview/windows-latest/summary.md")),
    ]);
}

#[test]
fn failure_report_wsl2_preview_matches_its_golden_files() {
    let world = world();
    admit(&world, 900, 1, 3, Some(&alpha_plan(3)), |record| {
        record.builds = vec![build_row("alpha", LINUX, &[LINUX, WSL2], "compile-failed")];
    });
    let failure = observation("beta", WSL2, "fail", "l1", junit("beta", &[(BROKEN, "fail", "0.2")]), |_| {});
    let retry = observation("beta", WSL2, "pass", "l2", junit("beta", &[(BROKEN, "pass", "0.2")]), retry_of(failure.id()));
    let with_beta = plan(
        3,
        vec![planned("alpha", WSL2, None), planned("beta", WSL2, None)],
        vec![anchor(WINDOWS, None, &[], &[], None), anchor(WSL2, None, &["alpha", "beta"], &[], None)],
    );
    // The tip's plan also runs beta, whose earlier failure a retry cleared.
    admit(&world, 901, 1, 3, Some(&with_beta), |_| {});
    let index = publish(&world, "beta", WSL2, 3, None, &[&failure, &retry]);
    let key = test_key("beta", WSL2, FindingKind::TestFailure, BROKEN);
    let previous = retained(ReportEnvironment::Wsl2, retained_failure(key.clone(), FindingStatus::Failing), vec![index]);

    let wsl2 = report(&evaluate(&world, vec![previous]), WSL2);

    assert_eq!(finding(&wsl2, &key).status, FindingStatus::Resolved);
    assert!(wsl2.findings.iter().any(|finding| matches!(&finding.key, FindingKey::Build(build) if build.producer == LINUX)));
    compare_preview(&wsl2, &[
        ("wsl2-ubuntu/spec.md", include_str!("../fixtures/failure_reports/preview/wsl2-ubuntu/spec.md")),
        ("wsl2-ubuntu/comment.md", include_str!("../fixtures/failure_reports/preview/wsl2-ubuntu/comment.md")),
        ("wsl2-ubuntu/summary.md", include_str!("../fixtures/failure_reports/preview/wsl2-ubuntu/summary.md")),
    ]);
}
