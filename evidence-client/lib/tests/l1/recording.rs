//! L1: turning a finished run into a pending bundle. Collections are built
//! through the public contracts, report files live in a temporary run root
//! read through `NativeFiles`, and nothing is published unless a test asks.
//!
//! The fixture helpers here are shared with `pending.rs`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

use async_trait::async_trait;
use evidence_client::canonical::{Json, load_strict, observation_identity};
use evidence_client::contracts::{Availability, CellRecord, ReferenceKind};
use evidence_client::git_inputs::{GitObjects, InputIdentity, ObjectId, RawTreeEntry, gate_input_identity};
use evidence_client::keys::InputDescriptor;
use evidence_client::pending::{BundleStatus, PendingStore, SourceContext, TargetState};
use evidence_client::promotion::{PullRequestFacts, PullRequestPage, ReleaseFacts};
use evidence_client::qualification::{Plan, input_descriptors};
use evidence_client::recording::{self, NativeFiles, Recorded, RecordingRequest, TestOutcome};
use evidence_client::{
    CellKey, CellState, Clock, EvidenceClient, EvidenceError, Forge, ObjectStore, RepositoryContext, Scope, Services,
    VerificationRequest,
};
use serde_json::{Value, json};

use crate::common::memory::{Fault, MemoryStore, Op};
use crate::common::ready;

pub const HEAD: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
pub const TREE: &str = "cccccccccccccccccccccccccccccccccccccccc";
pub const ENVIRONMENT: &str = "ubuntu-latest";

// --- Fixtures ----------------------------------------------------------------

/// One commit whose root tree is empty: every gate-input identity at it is
/// provable, and every input path is absent.
pub struct EmptyTree;

#[async_trait]
impl GitObjects for EmptyTree {
    async fn commit_tree(&self, commit: &ObjectId) -> Result<Option<ObjectId>, EvidenceError> {
        Ok((commit.0 == HEAD).then(|| ObjectId(TREE.to_owned())))
    }
    async fn tree(&self, tree: &ObjectId) -> Result<Option<Vec<RawTreeEntry>>, EvidenceError> {
        Ok((tree.0 == TREE).then(Vec::new))
    }
    async fn blob(&self, _: &ObjectId) -> Result<Option<Vec<u8>>, EvidenceError> {
        Ok(None)
    }
    async fn is_ancestor(&self, ancestor: &ObjectId, descendant: &ObjectId) -> Result<Option<bool>, EvidenceError> {
        Ok((ancestor.0 == HEAD && descendant.0 == HEAD).then_some(true))
    }
}

struct NoForge;

#[async_trait]
impl Forge for NoForge {
    async fn pull_request(&self, _: u64) -> Result<Option<PullRequestFacts>, EvidenceError> {
        Ok(None)
    }
    async fn merged_pull_requests(&self, _: Option<&str>) -> Result<PullRequestPage, EvidenceError> {
        Err(EvidenceError::Unavailable("this fake lists no merged pull requests".to_owned()))
    }
    async fn branch_head(&self, _: &str) -> Result<Option<ObjectId>, EvidenceError> {
        Err(EvidenceError::Unavailable("this fake has no branches".to_owned()))
    }
    async fn tag_target(&self, _: &str) -> Result<Option<ObjectId>, EvidenceError> {
        Err(EvidenceError::Unavailable("this fake has no tags".to_owned()))
    }
    async fn release(&self, _: &str) -> Result<Option<ReleaseFacts>, EvidenceError> {
        Err(EvidenceError::Unavailable("this fake has no releases".to_owned()))
    }
}

struct Epoch;

impl Clock for Epoch {
    fn now(&self) -> SystemTime {
        SystemTime::UNIX_EPOCH
    }
}

/// A client over `store` that reads local files natively.
pub fn client(store: Arc<MemoryStore>) -> EvidenceClient {
    client_over(store)
}

pub fn client_over(store: Arc<dyn ObjectStore>) -> EvidenceClient {
    client_of(RepositoryContext::rusty_biscuit(), store)
}

pub fn client_of(context: RepositoryContext, store: Arc<dyn ObjectStore>) -> EvidenceClient {
    let services = Services {
        store,
        git: Arc::new(EmptyTree),
        forge: Arc::new(NoForge),
        clock: Arc::new(Epoch),
        local: Arc::new(NativeFiles),
    };
    EvidenceClient::new(context, services)
}

pub fn lossless(value: &Value) -> Json {
    load_strict(value.to_string().as_bytes(), usize::MAX).expect("loads")
}

pub fn plan(value: Value) -> Plan {
    Plan::from_value(&lossless(&crate::common::plan_sample(value)), "plan.json").expect("a valid plan")
}

/// A plan of reusable `L1` cells on [`ENVIRONMENT`], with no closures.
pub fn plain_plan(packages: &[&str]) -> Plan {
    let cells: Vec<Value> = packages
        .iter()
        .map(|package| json!({"package": package, "environment": ENVIRONMENT, "gate": "L1", "reusable": true}))
        .collect();
    plan(json!({"cells": cells}))
}

pub fn cell(package: &str) -> CellKey {
    CellKey { package: package.into(), environment: ENVIRONMENT.into(), gate: "L1".into() }
}

pub fn report_bytes(package: &str) -> Vec<u8> {
    format!("<testsuites name=\"{package}\" tests=\"10\"/>").into_bytes()
}

/// One hook observation of `package`'s `L1` that cites `path` with the
/// digest and length of `report`.
pub struct Observed<'a> {
    pub package: &'a str,
    pub outcome: &'a str,
    pub path: &'a str,
    pub report: &'a [u8],
    pub identity: &'a str,
    pub filter: Option<&'a str>,
    /// Keeps otherwise equal observations apart.
    pub run: &'a str,
}

impl<'a> Observed<'a> {
    pub fn new(package: &'a str, outcome: &'a str, report: &'a [u8]) -> Self {
        Self { package, outcome, path: "", report, identity: "deadbeefcafe", filter: None, run: "run1" }
    }
}

pub fn observation(observed: &Observed<'_>) -> Value {
    let passed = observed.outcome == "pass";
    let path = if observed.path.is_empty() { format!("{}-L1.xml", observed.package) } else { observed.path.to_owned() };
    let mut cell = json!({
        "backends": [], "completion": "complete",
        "counts": {"errored": 0, "failed": if passed { 0 } else { 1 }, "passed": if passed { 9 } else { 8 }, "skipped": 1, "total": 10},
        "duration_s": 35, "exit_code": if passed { 0 } else { 100 }, "gate": "L1",
        "gate_input_identity": observed.identity, "outcome": observed.outcome, "package": observed.package, "report": path,
    });
    if !passed {
        cell["failed_tests"] = json!([format!("{}::tests::broken", observed.package)]);
    }
    if let Some(filter) = observed.filter {
        cell["test_filter"] = json!(filter);
    }
    let mut observation = json!({
        "base": "a".repeat(40),
        "cell": cell,
        "completion": "complete",
        "producer": {"host": {"kernel": "Linux 6.8.0", "os": "Linux", "report_dir": format!("/evidence/{}", observed.run)}, "kind": "hook"},
        "reports": [{"bytes": observed.report.len(), "path": path, "sha256": biscuit_hash::sha256_hash_bytes(observed.report), "store": "host-dir"}],
        "scope_identity": "0123456789abcdef",
    });
    let body = lossless(&observation).as_object().expect("object").clone();
    observation["observation_id"] = observation_identity(&body).into();
    observation
}

pub fn id_of(observation: &Value) -> String {
    observation["observation_id"].as_str().expect("id").to_owned()
}

/// A version-3 collection at [`HEAD`] and [`TREE`], observations in ID order.
pub fn collection(observations: &[Value]) -> Vec<u8> {
    let mut observations = observations.to_vec();
    observations.sort_by_key(id_of);
    json!({"schema_version": 3, "environment": ENVIRONMENT, "head": HEAD, "tree": TREE, "observations": observations})
        .to_string()
        .into_bytes()
}

pub fn source() -> SourceContext {
    SourceContext {
        repository_id: RepositoryContext::rusty_biscuit().repository_id,
        reference: "refs/heads/feature".to_owned(),
        head: ObjectId(HEAD.to_owned()),
        tree: ObjectId(TREE.to_owned()),
    }
}

pub fn request(scope: Scope, plan: Plan, collection: Vec<u8>, run_root: &Path) -> RecordingRequest {
    RecordingRequest {
        context: RepositoryContext::rusty_biscuit(),
        scope,
        source: source(),
        plan,
        collection,
        run_root: run_root.to_path_buf(),
    }
}

/// A run directory and an evidence directory, both temporary.
pub struct Dirs {
    _temp: tempfile::TempDir,
    pub run: PathBuf,
    pub evidence: PathBuf,
}

pub fn dirs() -> Dirs {
    let temp = tempfile::tempdir().expect("temp dir");
    let run = temp.path().join("run");
    let evidence = temp.path().join("evidence");
    std::fs::create_dir_all(&run).expect("run root");
    Dirs { run, evidence, _temp: temp }
}

impl Dirs {
    pub fn write(&self, relative: &str, bytes: &[u8]) {
        let path = self.run.join(relative);
        std::fs::create_dir_all(path.parent().expect("parent")).expect("parent dir");
        std::fs::write(path, bytes).expect("report");
    }

    pub fn store(&self) -> PendingStore {
        PendingStore::open(&self.evidence, &RepositoryContext::rusty_biscuit()).expect("pending store")
    }
}

pub fn record(dirs: &Dirs, request: &RecordingRequest) -> Result<Recorded, EvidenceError> {
    ready(recording::record(request, &EmptyTree, &NativeFiles, &dirs.store()))
}

/// The staged record of each target, by `(package, inputs)`.
pub fn records(recorded: &Recorded) -> BTreeMap<(String, String), CellRecord> {
    recorded
        .bundle
        .manifest()
        .targets
        .iter()
        .map(|target| {
            let record = recorded.bundle.record(target).expect("a staged record");
            ((target.cell.package.clone(), target.inputs.clone()), record)
        })
        .collect()
}

fn tree_inputs() -> String {
    format!("tree-{TREE}")
}

fn pending_entries(dirs: &Dirs) -> Vec<String> {
    let directory = dirs.evidence.join("pending-upload").join("rb");
    match std::fs::read_dir(&directory) {
        Ok(entries) => entries.map(|entry| entry.expect("entry").file_name().to_string_lossy().into_owned()).collect(),
        Err(_) => Vec::new(),
    }
}

// --- Tests -----------------------------------------------------------------

#[test]
fn a_pass_and_a_failure_in_two_cells_become_one_target_per_cell() {
    let dirs = dirs();
    let (alpha, beta) = (report_bytes("alpha"), report_bytes("beta"));
    dirs.write("alpha-L1.xml", &alpha);
    dirs.write("beta-L1.xml", &beta);
    let pass = observation(&Observed::new("alpha", "pass", &alpha));
    let fail = observation(&Observed::new("beta", "fail", &beta));
    let bytes = collection(&[pass.clone(), fail.clone()]);

    let recorded = record(&dirs, &request(Scope::PullRequest(7), plain_plan(&["alpha", "beta"]), bytes.clone(), &dirs.run))
        .expect("recorded");

    assert_eq!(recorded.test, TestOutcome::Failed);
    let manifest = recorded.bundle.manifest();
    assert_eq!(manifest.scope, "prs/7");
    assert_eq!(manifest.source, source());
    assert_eq!(manifest.collection.sha256, biscuit_hash::sha256_hash_bytes(&bytes), "the original bytes, as written");
    let records = records(&recorded);
    let keys: Vec<(String, String)> = records.keys().cloned().collect();
    assert_eq!(keys, [("alpha".to_owned(), tree_inputs()), ("beta".to_owned(), tree_inputs())]);
    for ((package, _), record) in &records {
        let (observed, report) = if package == "alpha" { (&pass, &alpha) } else { (&fail, &beta) };
        assert_eq!(record.header().scope, "prs/7");
        assert_eq!(record.header().cell, cell(package));
        assert_eq!(record.groups().len(), 1);
        let group = &record.groups()[0];
        assert_eq!(group.collection_sha256(), manifest.collection.sha256);
        let ids: Vec<&str> = group.observations().iter().map(|observation| observation.id()).collect();
        assert_eq!(ids, [id_of(observed)], "each cell's record retains only its own observations");
        let attachment = &record.attachments()[0];
        assert_eq!(attachment.reference_kind, ReferenceKind::Report);
        assert_eq!(attachment.original_reference, format!("{package}-L1.xml"));
        let Availability::Available(blob) = &attachment.availability else {
            panic!("the local report was retained: {attachment:?}");
        };
        assert!(blob.matches(report));
        assert!(manifest.member(&blob.sha256).is_some(), "the report bytes are a staged member");
    }
    assert!(records[&("alpha".to_owned(), tree_inputs())].proof_blobs(&id_of(&pass)).is_some());
}

#[test]
fn the_writer_records_under_exactly_the_keys_the_reader_probes() {
    let dirs = dirs();
    let plan = plan(json!({
        "packages": [{"package": "alpha", "input_paths": ["alpha"]}],
        "cells": [
            {"package": "alpha", "environment": ENVIRONMENT, "gate": "L1", "reusable": true},
            {"package": "beta", "environment": ENVIRONMENT, "gate": "L1", "reusable": true, "test_filter": "test(beta::fast)"},
            {"package": "gamma", "environment": ENVIRONMENT, "gate": "L1", "reusable": true},
        ],
    }));
    let inputs = plan.cell_inputs("alpha", "L1").expect("alpha declares a closure");
    let InputIdentity::Proved(identity) =
        ready(gate_input_identity(&EmptyTree, &ObjectId(HEAD.to_owned()), &inputs)).expect("git answers")
    else {
        panic!("every identity is provable at an empty tree");
    };
    let reports: Vec<Vec<u8>> = ["alpha", "beta", "gamma"].iter().map(|package| report_bytes(package)).collect();
    for (package, report) in ["alpha", "beta", "gamma"].iter().zip(&reports) {
        dirs.write(&format!("{package}-L1.xml"), report);
    }
    let alpha = observation(&Observed { identity: &identity, ..Observed::new("alpha", "pass", &reports[0]) });
    let beta = observation(&Observed { filter: Some("test(beta::fast)"), ..Observed::new("beta", "pass", &reports[1]) });
    let gamma = observation(&Observed::new("gamma", "pass", &reports[2]));
    let request = request(Scope::Main, plan.clone(), collection(&[alpha, beta, gamma]), &dirs.run);

    let recorded = record(&dirs, &request).expect("recorded");

    let head = ObjectId(HEAD.to_owned());
    let tree = ObjectId(TREE.to_owned());
    for planned in plan.cells() {
        let probed: Vec<String> = ready(input_descriptors(&EmptyTree, &plan, planned, &head, &tree))
            .expect("descriptors")
            .iter()
            .map(|descriptor| descriptor.segments().expect("segments").join("/"))
            .collect();
        let mut written: Vec<String> = recorded
            .bundle
            .manifest()
            .targets
            .iter()
            .filter(|target| target.cell == planned.cell)
            .map(|target| target.inputs.clone())
            .collect();
        let mut expected = probed.clone();
        written.sort();
        expected.sort();
        assert_eq!(written, expected, "{}: the writer's keys are the reader's", planned.cell.package);
    }
    let narrowed = InputDescriptor::narrowed(&crate::common::test_input("test(beta::fast)"), tree.clone()).segments().expect("segments").join("/");
    let keys: Vec<(String, String)> = records(&recorded).into_keys().collect();
    assert_eq!(
        keys,
        [
            ("alpha".to_owned(), identity.clone()),
            ("alpha".to_owned(), tree_inputs()),
            ("beta".to_owned(), narrowed),
            ("gamma".to_owned(), tree_inputs()),
        ],
        "a closure adds its identity key; a narrowed cell has only its filter key"
    );
}

/// The recorded keys are the ones `evaluate` probes.
#[test]
fn a_published_recording_is_accepted_by_evaluate() {
    let dirs = dirs();
    let plan = plan(json!({
        "packages": [{"package": "alpha", "input_paths": ["alpha"]}],
        "cells": [
            {"package": "alpha", "environment": ENVIRONMENT, "gate": "L1", "reusable": true},
            {"package": "beta", "environment": ENVIRONMENT, "gate": "L1", "reusable": true, "test_filter": "test(beta::fast)"},
        ],
    }));
    let inputs = plan.cell_inputs("alpha", "L1").expect("closure");
    let InputIdentity::Proved(identity) =
        ready(gate_input_identity(&EmptyTree, &ObjectId(HEAD.to_owned()), &inputs)).expect("git answers")
    else {
        panic!("provable");
    };
    let (alpha, beta) = (report_bytes("alpha"), report_bytes("beta"));
    dirs.write("alpha-L1.xml", &alpha);
    dirs.write("beta-L1.xml", &beta);
    let observations = [
        observation(&Observed { identity: &identity, ..Observed::new("alpha", "pass", &alpha) }),
        observation(&Observed { filter: Some("test(beta::fast)"), ..Observed::new("beta", "pass", &beta) }),
    ];
    let recorded = record(&dirs, &request(Scope::Main, plan.clone(), collection(&observations), &dirs.run)).expect("recorded");
    let store = Arc::new(MemoryStore::new());
    let client = client(store.clone());

    let appended = ready(client.append(&recorded.bundle)).expect("appended");
    assert_eq!(appended.status, BundleStatus::Published, "{appended:?}");

    let verification = VerificationRequest::every_cell(RepositoryContext::rusty_biscuit(), Scope::Main, ObjectId(HEAD.to_owned()), plan)
        .expect("request");
    let result = ready(client.evaluate(&verification)).expect("evaluates");
    for decision in &result.decisions {
        assert_eq!(decision.state, CellState::Accepted, "{decision:?}");
    }
}

#[test]
fn a_missing_local_report_keeps_a_failure_and_records_an_unprovable_pass() {
    let dirs = dirs();
    let (alpha, beta) = (report_bytes("alpha"), report_bytes("beta"));
    let pass = observation(&Observed::new("alpha", "pass", &alpha));
    let fail = observation(&Observed::new("beta", "fail", &beta));

    let recorded = record(&dirs, &request(Scope::Main, plain_plan(&["alpha", "beta"]), collection(&[pass.clone(), fail.clone()]), &dirs.run))
        .expect("a run without its reports is still recordable");

    assert_eq!(recorded.test, TestOutcome::Failed);
    let records = records(&recorded);
    for record in records.values() {
        assert_eq!(record.groups()[0].observations().len(), 1, "the observation is kept");
        let Availability::Unavailable { reason } = &record.attachments()[0].availability else {
            panic!("no local bytes: {:?}", record.attachments());
        };
        assert!(reason.contains("no local file"), "{reason}");
    }
    let alpha_record = &records[&("alpha".to_owned(), tree_inputs())];
    assert!(alpha_record.proof_blobs(&id_of(&pass)).is_none(), "a pass without bytes can never prove");
    assert_eq!(recorded.bundle.manifest().members.len(), 3, "the collection and two records; no blob");
}

#[test]
fn mismatched_local_bytes_are_recorded_as_unavailable() {
    let dirs = dirs();
    let alpha = report_bytes("alpha");
    dirs.write("alpha-L1.xml", b"<testsuites tests=\"11\"/>");
    let pass = observation(&Observed::new("alpha", "pass", &alpha));

    let recorded = record(&dirs, &request(Scope::Main, plain_plan(&["alpha"]), collection(std::slice::from_ref(&pass)), &dirs.run)).expect("recorded");

    let record = records(&recorded).into_values().next().expect("one record");
    let Availability::Unavailable { reason } = &record.attachments()[0].availability else {
        panic!("other bytes are never retained as these: {:?}", record.attachments());
    };
    assert!(reason.contains("other than the ones the observation recorded"), "{reason}");
    assert!(record.proof_blobs(&id_of(&pass)).is_none());
}

#[test]
fn an_invalid_run_is_refused_before_anything_is_staged() {
    let dirs = dirs();
    let alpha = report_bytes("alpha");
    dirs.write("alpha-L1.xml", &alpha);
    let pass = observation(&Observed::new("alpha", "pass", &alpha));
    let valid = collection(std::slice::from_ref(&pass));
    let mut other_head = serde_json::from_slice::<Value>(&valid).expect("json");
    other_head["head"] = json!("d".repeat(40));
    let mut foreign_branch = request(Scope::Branch { digest: "e".repeat(64) }, plain_plan(&["alpha"]), valid.clone(), &dirs.run);
    foreign_branch.source.reference = "refs/heads/feature".to_owned();
    let filtered = collection(&[observation(&Observed { filter: Some("test(alpha::x)"), ..Observed::new("alpha", "pass", &alpha) })]);

    let cases: Vec<(&str, RecordingRequest)> = vec![
        ("not JSON", request(Scope::Main, plain_plan(&["alpha"]), b"{not json".to_vec(), &dirs.run)),
        ("not a collection", request(Scope::Main, plain_plan(&["alpha"]), br#"{"schema_version":3}"#.to_vec(), &dirs.run)),
        ("another head", request(Scope::Main, plain_plan(&["alpha"]), other_head.to_string().into_bytes(), &dirs.run)),
        ("a filter the plan does not name", request(Scope::Main, plain_plan(&["alpha"]), filtered, &dirs.run)),
        ("a branch digest of another branch", foreign_branch),
        ("a relative run root", request(Scope::Main, plain_plan(&["alpha"]), valid, Path::new("run"))),
    ];
    for (name, request) in cases {
        let error = record(&dirs, &request).expect_err(name);
        assert!(matches!(error, EvidenceError::InvalidInput(_)), "{name}: {error:?}");
        assert!(pending_entries(&dirs).is_empty(), "{name}: nothing is staged: {:?}", pending_entries(&dirs));
    }
}

#[test]
fn a_failure_outside_the_plan_is_reported_and_blocks_no_planned_cell() {
    let dirs = dirs();
    let (alpha, gamma) = (report_bytes("alpha"), report_bytes("gamma"));
    dirs.write("alpha-L1.xml", &alpha);
    dirs.write("gamma-L1.xml", &gamma);
    let pass = observation(&Observed::new("alpha", "pass", &alpha));
    let fail = observation(&Observed::new("gamma", "fail", &gamma));

    let recorded = record(&dirs, &request(Scope::Main, plain_plan(&["alpha"]), collection(&[pass, fail.clone()]), &dirs.run)).expect("recorded");
    assert_eq!(recorded.outside_plan, [cell("gamma")]);
    assert_eq!(recorded.test, TestOutcome::Failed, "the run did fail");
    assert_eq!(records(&recorded).into_keys().map(|(package, _)| package).collect::<Vec<_>>(), ["alpha"]);
    let manifest = recorded.bundle.manifest();
    assert!(manifest.members.iter().all(|member| recorded.bundle.member(member).expect("member") != gamma), "its report is not kept");

    let only = record(&dirs, &request(Scope::Main, plain_plan(&["alpha"]), collection(&[fail]), &dirs.run)).expect("recorded");
    assert_eq!(only.outside_plan, [cell("gamma")]);
    assert!(only.bundle.manifest().targets.is_empty(), "a run with nothing on the plan records nothing");
}

#[test]
fn report_paths_resolve_natively_against_the_run_root() {
    let dirs = dirs();
    let report = report_bytes("alpha");
    dirs.write("L1/nested/alpha.xml", &report);
    std::fs::write(dirs.run.parent().expect("temp").join("outside.xml"), &report).expect("outside");
    let absolute = dirs.run.join("L1").join("nested").join("alpha.xml");
    let absolute = absolute.to_str().expect("a Unicode temp path");
    // A path spelled for the other family of hosts is never read here, even
    // when a file of that name could exist below the reader's directory.
    let foreign = if cfg!(windows) { "/evidence/alpha.xml" } else { r"C:\evidence\alpha.xml" };
    let cases = [
        ("L1/nested/alpha.xml", None),
        ("./L1/nested/alpha.xml", None),
        (absolute, None),
        ("../outside.xml", Some("leaves the run root")),
        (foreign, Some("native to another host")),
        ("@alpha.xml", Some("is not a report path")),
    ];
    for (path, refused) in cases {
        let observed = observation(&Observed { path, ..Observed::new("alpha", "pass", &report) });
        let recorded = record(&dirs, &request(Scope::Main, plain_plan(&["alpha"]), collection(&[observed]), &dirs.run))
            .unwrap_or_else(|error| panic!("{path}: {error:?}"));
        let record = records(&recorded).into_values().next().expect("one record");
        let attachment = &record.attachments()[0];
        assert_eq!(attachment.original_reference, path, "the reference is kept as the observation spells it");
        match (refused, &attachment.availability) {
            (None, Availability::Available(blob)) => assert!(blob.matches(&report), "{path}"),
            (Some(expected), Availability::Unavailable { reason }) => assert!(reason.contains(expected), "{path}: {reason}"),
            (_, availability) => panic!("{path}: {availability:?}"),
        }
    }
}

#[test]
fn the_test_outcome_stays_apart_from_the_publication_outcome() {
    type Refusal = fn() -> EvidenceError;
    let refusals: [(&str, Refusal); 2] = [
        ("unauthorized", || EvidenceError::Unauthorized("rb/".to_owned())),
        ("unavailable", || EvidenceError::Unavailable("connection reset".to_owned())),
    ];
    for (name, refusal) in refusals {
        let dirs = dirs();
        let alpha = report_bytes("alpha");
        dirs.write("alpha-L1.xml", &alpha);
        let pass = observation(&Observed::new("alpha", "pass", &alpha));
        let recorded = record(&dirs, &request(Scope::Main, plain_plan(&["alpha"]), collection(&[pass]), &dirs.run)).expect("recorded");
        let store = Arc::new(MemoryStore::new());
        for op in [Op::PutCreate, Op::PutMatch, Op::Get, Op::Head] {
            store.hook(op, "rb/", u32::MAX, move |_| Some(Fault::Fail(refusal())));
        }

        let outcome = ready(recording::publish(&client(store), &recorded));

        assert_eq!(outcome.test, TestOutcome::Passed, "{name}: a refused upload never changes the run's result");
        let appended = outcome.publication.expect("a storage refusal is a target outcome");
        assert_eq!(appended.status, BundleStatus::Retained, "{name}");
        let class_kept = appended.targets.iter().all(|target| {
            matches!(
                (&target.state, name),
                (TargetState::Failed(EvidenceError::Unauthorized(_)), "unauthorized")
                    | (TargetState::Failed(EvidenceError::Unavailable(_)), "unavailable")
            )
        });
        assert!(class_kept, "{name}: {appended:?}");
        let kept = dirs.store().bundle(&outcome.bundle_id).expect("readable").expect("the bundle stays pending");
        assert!(kept.acknowledgments().expect("state").acknowledged.is_empty(), "{name}: nothing unreconciled is acknowledged");
        assert!(kept.manifest().members.iter().all(|member| kept.member(member).is_ok()), "{name}: local proof is intact");
    }
}
