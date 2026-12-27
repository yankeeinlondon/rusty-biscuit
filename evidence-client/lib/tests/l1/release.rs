//! L1: release readiness, authorization, recovery, and publication results
//! over the conditional in-memory store, a scripted forge, and a fake
//! publication executor. Interleavings are scripted with store hooks and
//! queued forge answers, never with sleeps.

use std::collections::{BTreeMap, VecDeque};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use async_trait::async_trait;
use evidence_client::canonical::{load_strict, observation_identity};
use evidence_client::contracts::{
    ArtifactRef, Attachment, Availability, BlobRef, CellIndex, CellRecord, CellRecordHeader,
    CollectionGroup, CommandGroup, CommandObservation, CommandObservationBody, CommandRun, Document,
    Invocation, PublicationResult, PublishedState, ReferenceKind, ReleaseAuthorization,
    ReleaseCandidate, ReleaseManifest, blob_key, parse_collection,
};
use evidence_client::git_inputs::ObjectId;
use evidence_client::keys::{InputDescriptor, Keys};
use evidence_client::promotion::{PullRequestFacts, PullRequestPage, ReleaseFacts};
use evidence_client::release::{
    AuthorizationBasis, AuthorizationOutcome, BatchState, CandidateState, ProofState, RecordedState,
    ReleaseCellState, ReleaseExecutor, ReleaseProposal, ReleaseRequest, Verdict, manifest_citations,
};
use evidence_client::storage::ObjectKey;
use evidence_client::{
    CellKey, Clock, EvidenceClient, EvidenceError, Forge, LocalBytes, RepositoryContext, Scope, Services,
};
use serde_json::{Value, json};

use crate::attempt_proofs::{LISTING, listing_blob, proven};
use crate::common::memory::{Fault, MemoryStore, Op};
use crate::common::{Commits, ready};

/// The previous release's commit, the head, and a later main commit.
const PREVIOUS: &str = "1111111111111111111111111111111111111111";
const HEAD: &str = "2222222222222222222222222222222222222222";
const LATER: &str = "3333333333333333333333333333333333333333";
const TREE: &str = "cccccccccccccccccccccccccccccccccccccccc";
const REPORT: &str = "<testsuites tests=\"10\"/>";
const NOW: u64 = 1_800_000_000;
const ENVIRONMENTS: [&str; 4] = ["ubuntu-latest", "macos-latest", "windows-latest", "wsl2-ubuntu"];

// --- The forge, the clock, and the executor --------------------------------

#[derive(Default)]
struct HubState {
    /// Answers to `branch_head("main")`, in order; the last one repeats.
    main: VecDeque<String>,
    tags: BTreeMap<String, String>,
    releases: BTreeMap<String, ReleaseFacts>,
    pull: Option<PullRequestFacts>,
}

#[derive(Default)]
struct Hub(Mutex<HubState>);

impl Hub {
    fn at(main: &str) -> Self {
        let hub = Self::default();
        hub.0.lock().expect("lock").main.push_back(main.to_owned());
        hub.tag("alpha-v0.9.0", PREVIOUS);
        hub.tag("beta-v1.0.0", PREVIOUS);
        hub
    }

    fn main_answers(&self, answers: &[&str]) {
        self.0.lock().expect("lock").main = answers.iter().map(|answer| (*answer).to_owned()).collect();
    }

    fn tag(&self, tag: &str, target: &str) {
        self.0.lock().expect("lock").tags.insert(tag.to_owned(), target.to_owned());
    }

    fn release(&self, tag: &str, id: u64) {
        self.0.lock().expect("lock").releases.insert(tag.to_owned(), ReleaseFacts { tag: tag.to_owned(), id, draft: false });
    }
}

#[async_trait]
impl Forge for Hub {
    async fn pull_request(&self, number: u64) -> Result<Option<PullRequestFacts>, EvidenceError> {
        Ok(self.0.lock().unwrap().pull.clone().filter(|pull| pull.number == number))
    }
    async fn merged_pull_requests(&self, _: Option<&str>) -> Result<PullRequestPage, EvidenceError> {
        panic!("release lists no pull requests")
    }
    async fn branch_head(&self, branch: &str) -> Result<Option<ObjectId>, EvidenceError> {
        assert_eq!(branch, "main");
        let mut state = self.0.lock().expect("lock");
        let answer = if state.main.len() > 1 { state.main.pop_front() } else { state.main.front().cloned() };
        Ok(answer.map(ObjectId))
    }
    async fn tag_target(&self, tag: &str) -> Result<Option<ObjectId>, EvidenceError> {
        Ok(self.0.lock().expect("lock").tags.get(tag).cloned().map(ObjectId))
    }
    async fn release(&self, tag: &str) -> Result<Option<ReleaseFacts>, EvidenceError> {
        Ok(self.0.lock().expect("lock").releases.get(tag).cloned())
    }
}

struct Fixed;

impl Clock for Fixed {
    fn now(&self) -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_secs(NOW)
    }
}

#[async_trait]
impl LocalBytes for Fixed {
    async fn read(&self, path: &Path, _: u64) -> Result<Option<Vec<u8>>, EvidenceError> {
        panic!("release read the local file {}", path.display())
    }
}

/// What the executor saw when it was asked to publish.
#[derive(Debug)]
struct Write {
    tag: String,
    recover: bool,
    /// Store calls made before this write.
    calls_before: usize,
    manifest_present: bool,
    snapshots_present: bool,
}

/// Writes a tag and Release to the hub, as release-plz would.
struct Executor {
    store: Arc<MemoryStore>,
    hub: Arc<Hub>,
    writes: Mutex<Vec<Write>>,
    /// Tags whose Release write "crashes": the tag is created, the Release not.
    crash_after_tag: Vec<String>,
}

impl Executor {
    fn new(world: &World) -> Self {
        Self { store: world.store.clone(), hub: world.hub.clone(), writes: Mutex::new(Vec::new()), crash_after_tag: Vec::new() }
    }

    fn tags(&self) -> Vec<(String, bool)> {
        self.writes.lock().expect("lock").iter().map(|write| (write.tag.clone(), write.recover)).collect()
    }
}

#[async_trait]
impl ReleaseExecutor for Executor {
    async fn publish(&self, candidate: &ReleaseCandidate, head: &ObjectId, recover: bool) -> Result<(), EvidenceError> {
        let keys = self.store.keys();
        let manifest = format!("rb/releases/{}.json", candidate.tag.replace('.', "%2E"));
        self.writes.lock().expect("lock").push(Write {
            tag: candidate.tag.clone(),
            recover,
            calls_before: self.store.calls().len(),
            manifest_present: keys.contains(&manifest),
            snapshots_present: keys.iter().any(|key| key.starts_with("rb/releases/") && key.contains("/tree-")),
        });
        self.hub.tag(&candidate.tag, &head.0);
        if self.crash_after_tag.contains(&candidate.tag) {
            return Err(EvidenceError::Unavailable("the runner died after the tag".to_owned()));
        }
        self.hub.release(&candidate.tag, 900);
        Ok(())
    }
}

struct World {
    store: Arc<MemoryStore>,
    hub: Arc<Hub>,
    client: EvidenceClient,
    keys: Keys,
}

fn world() -> World {
    world_at(HEAD)
}

fn world_at(main: &str) -> World {
    let store = Arc::new(MemoryStore::new());
    let hub = Arc::new(Hub::at(main));
    let git = Commits(BTreeMap::from([
        (PREVIOUS.to_owned(), ("a".repeat(40), Vec::new())),
        (HEAD.to_owned(), (TREE.to_owned(), vec![PREVIOUS.to_owned()])),
        (LATER.to_owned(), ("d".repeat(40), vec![HEAD.to_owned()])),
    ]));
    let services = Services {
        store: store.clone(),
        git: Arc::new(git),
        forge: hub.clone(),
        clock: Arc::new(Fixed),
        local: Arc::new(Fixed),
    };
    let context = RepositoryContext::rusty_biscuit();
    World { keys: Keys::new(&context), client: EvidenceClient::new(context, services), store, hub }
}

// --- Plans and requests ----------------------------------------------------

fn l1(package: &str, environment: &str) -> Value {
    json!({"package": package, "environment": environment, "gate": "L1", "reusable": true})
}

/// `package`'s L1 on every environment.
fn l1_everywhere(package: &str) -> Vec<Value> {
    ENVIRONMENTS.iter().map(|environment| l1(package, environment)).collect()
}

fn plan(cells: Vec<Value>) -> Vec<u8> {
    json!({"schema_version": 10, "cells": cells}).to_string().into_bytes()
}

fn alpha() -> ReleaseCandidate {
    ReleaseCandidate::new("alpha", "1.0.0", Some("alpha-v0.9.0"))
}

fn beta() -> ReleaseCandidate {
    ReleaseCandidate::new("beta", "1.1.0", Some("beta-v1.0.0"))
}

fn request_at(head: &str, candidates: Vec<ReleaseCandidate>, plan: Vec<u8>) -> ReleaseRequest {
    ReleaseRequest::new(RepositoryContext::rusty_biscuit(), ObjectId(head.to_owned()), candidates, plan, "plan.json")
        .expect("a valid request")
}

fn request(candidates: Vec<ReleaseCandidate>, plan: Vec<u8>) -> ReleaseRequest {
    request_at(HEAD, candidates, plan)
}

fn key(package: &str, environment: &str, gate: &str) -> CellKey {
    CellKey { package: package.into(), environment: environment.into(), gate: gate.into() }
}

// --- Records ---------------------------------------------------------------

fn sha256(bytes: &[u8]) -> String {
    biscuit_hash::sha256_hash_bytes(bytes)
}

fn lossless(value: &Value) -> evidence_client::canonical::Json {
    load_strict(value.to_string().as_bytes(), usize::MAX).expect("loads")
}

fn tree() -> InputDescriptor {
    InputDescriptor::Tree(ObjectId(TREE.to_owned()))
}

/// A hook's collection of one `package` L1 result at the head.
fn collection(package: &str, environment: &str, outcome: &str, run: &str) -> Vec<u8> {
    let passed = outcome == "pass";
    let mut cell = json!({
        "backends": [], "completion": "complete",
        "counts": {"errored": 0, "failed": if passed { 0 } else { 1 }, "passed": if passed { 9 } else { 8 }, "skipped": 1, "total": 10},
        "duration_s": 35, "exit_code": if passed { 0 } else { 100 }, "gate": "L1",
        "gate_input_identity": "deadbeefcafe", "outcome": outcome, "package": package, "report": "L1.xml",
    });
    if !passed {
        cell["failed_tests"] = json!([format!("{package}::tests::broken")]);
    }
    let mut observation = json!({
        "base": "a".repeat(40),
        "cell": cell,
        "completion": "complete",
        "producer": {"host": {"kernel": "Linux 6.8", "os": "Ubuntu", "report_dir": format!("/evidence/{run}")}, "kind": "hook"},
        "reports": [{"bytes": REPORT.len(), "path": "L1.xml", "sha256": sha256(REPORT.as_bytes()), "store": "host-dir"}],
        "scope_identity": "0123456789abcdef",
    });
    let body = lossless(&observation).as_object().expect("object").clone();
    observation["observation_id"] = observation_identity(&body).into();
    json!({"schema_version": 3, "environment": environment, "head": HEAD, "tree": TREE, "observations": [observation]})
        .to_string()
        .into_bytes()
}

fn header(cell: &CellKey, inputs: &InputDescriptor) -> CellRecordHeader {
    CellRecordHeader {
        repository_id: RepositoryContext::rusty_biscuit().repository_id,
        scope: "main".to_owned(),
        cell: cell.clone(),
        inputs: inputs.segments().expect("segments").join("/"),
    }
}

/// Stores `record` as main's current revision of `cell` under `inputs`.
fn store_record(world: &World, cell: &CellKey, inputs: &InputDescriptor, record: &CellRecord) -> ObjectKey {
    let text = record.to_canonical().expect("canonical");
    let digest = sha256(text.as_bytes());
    let revision = world.keys.revision(&Scope::Main, cell, inputs, &digest).expect("revision key");
    world.store.insert(&revision.0, text.clone().into_bytes());
    let index = CellIndex {
        revision: revision.0.strip_prefix("rb/").expect("segment").to_owned(),
        sha256: digest,
        bytes: text.len() as u64,
    };
    let index_key = world.keys.cell_index(&Scope::Main, cell, inputs).expect("index key");
    world.store.insert(&index_key.0, index.to_canonical().expect("index").into_bytes());
    index_key
}

/// Publishes `outcomes` (one collection each) as main's L1 record of
/// `package` on `environment`, with the report blob.
fn publish_l1(world: &World, package: &str, environment: &str, outcomes: &[&str]) -> ObjectKey {
    let record = l1_record(package, environment, outcomes);
    world.store.insert(&world.keys.blob(&sha256(REPORT.as_bytes())).expect("blob").0, REPORT.as_bytes().to_vec());
    store_record(world, &key(package, environment, "L1"), &tree(), &record)
}

/// Main's L1 record of `package` on `environment`: one collection per outcome.
fn l1_record(package: &str, environment: &str, outcomes: &[&str]) -> CellRecord {
    let cell = key(package, environment, "L1");
    let mut groups = Vec::new();
    let mut attachments = Vec::new();
    for (run, outcome) in outcomes.iter().enumerate() {
        let original = collection(package, environment, outcome, &format!("run{run}"));
        let ids: Vec<String> =
            parse_collection(&original, 1 << 20).expect("valid").observation_ids().map(str::to_owned).collect();
        let ids: Vec<&str> = ids.iter().map(String::as_str).collect();
        groups.push(CollectionGroup::from_original(&original, &ids).expect("a group"));
        for id in ids {
            let digest = sha256(REPORT.as_bytes());
            attachments.push(Attachment {
                observation_id: id.to_owned(),
                reference_kind: ReferenceKind::Report,
                original_reference: "L1.xml".to_owned(),
                original_digest: digest.clone(),
                availability: Availability::Available(BlobRef { key: blob_key(&digest), sha256: digest, bytes: REPORT.len() as u64 }),
            });
        }
    }
    CellRecord::new(header(&cell, &tree()), groups, Vec::new(), attachments).expect("a valid record")
}

fn publish_passes(world: &World, package: &str) {
    for environment in ENVIRONMENTS {
        publish_l1(world, package, environment, &["pass"]);
    }
}

fn artifact(reference: &str, content: &str) -> ArtifactRef {
    ArtifactRef { reference: reference.to_owned(), sha256: sha256(content.as_bytes()), bytes: content.len() as u64 }
}

/// Publishes a passing `gate` command observation of `package` on Linux,
/// recorded at `head` with `dependents` compiled, with both artifacts.
fn publish_command(world: &World, package: &str, gate: &str, dependents: &[&str], head: &str) {
    let record = command_record(world, package, gate, dependents, head);
    store_record(world, &key(package, "ubuntu-latest", gate), &tree(), &record);
}

/// The record [`publish_command`] stores, with both artifact blobs stored.
fn command_record(world: &World, package: &str, gate: &str, dependents: &[&str], head: &str) -> CellRecord {
    let dependents: Vec<String> = dependents.iter().map(|name| (*name).to_owned()).collect();
    let mut status = json!({"package": package, "job": gate, "environment": "ubuntu-latest", "result": "success"});
    if gate == "check" {
        status["dependents"] = json!(dependents);
    }
    let status = status.to_string();
    let completion = format!(
        r#"{{"schema_version":1,"package":"{package}","environment":"ubuntu-latest","gate":"{gate}","complete":true,"head":"{head}","run":"500","attempt":1,"reports":[]}}"#
    );
    let body = CommandObservationBody {
        repository_id: RepositoryContext::rusty_biscuit().repository_id,
        environment: "ubuntu-latest".to_owned(),
        head: head.to_owned(),
        tree: TREE.to_owned(),
        run: CommandRun { workflow: ".github/workflows/ci.yml".to_owned(), run_id: "500".to_owned(), attempt: 1 },
        package: package.to_owned(),
        gate: gate.to_owned(),
        gate_input_identity: "deadbeefcafe".to_owned(),
        invocation: Invocation {
            command: format!("just {gate}"),
            target_kinds: if gate == "check" { vec!["lib".to_owned()] } else { Vec::new() },
            dependents,
            companions: Vec::new(),
        },
        outcome: "pass".to_owned(),
        status: artifact("status.json", &status),
        completion: Some(artifact("completion.json", &completion)),
        retry_of: None,
    };
    let observation = CommandObservation::new(body).expect("a valid command observation");
    let mut attachments = Vec::new();
    for (kind, reference, content) in [
        (ReferenceKind::CommandStatus, "status.json", &status),
        (ReferenceKind::CommandCompletion, "completion.json", &completion),
    ] {
        let blob = BlobRef::of(content.as_bytes());
        world.store.insert(&world.keys.blob(&blob.sha256).expect("blob").0, content.clone().into_bytes());
        attachments.push(Attachment {
            observation_id: observation.id().to_owned(),
            reference_kind: kind,
            original_reference: reference.to_owned(),
            original_digest: blob.sha256.clone(),
            availability: Availability::Available(blob),
        });
    }
    let cell = key(package, "ubuntu-latest", gate);
    let groups = vec![CommandGroup::new(vec![observation]).expect("a group")];
    CellRecord::new(header(&cell, &tree()), Vec::new(), groups, attachments).expect("a valid record")
}

fn readiness(world: &World, request: &ReleaseRequest) -> evidence_client::release::ReadinessReport {
    ready(world.client.release_ready(request)).expect("readiness completes")
}

fn state(report: &evidence_client::release::ReadinessReport, cell: &CellKey) -> ReleaseCellState {
    report.cells.iter().find(|decided| &decided.cell == cell).unwrap_or_else(|| panic!("{cell:?} in {report:?}")).state
}

fn codes(report: &evidence_client::release::ReadinessReport, cell: &CellKey) -> Vec<String> {
    let decided = report.cells.iter().find(|decided| &decided.cell == cell).expect("cell");
    decided.reasons.iter().map(|reason| reason.split(':').next().unwrap_or_default().to_owned()).collect()
}

fn manifest(world: &World, tag: &str) -> Option<(Vec<u8>, ReleaseManifest)> {
    let key = world.keys.release(tag).expect("release key");
    let bytes = world.store.bytes(&key.0)?.to_vec();
    let manifest = ReleaseManifest::load(&bytes).expect("a valid manifest");
    Some((bytes, manifest))
}

fn writes(world: &World) -> usize {
    world.store.count(Op::PutCreate) + world.store.count(Op::PutMatch) + world.store.count(Op::Delete)
}

// --- Readiness -------------------------------------------------------------

#[test]
fn an_empty_scope_is_a_successful_no_op_that_reads_nothing() {
    let world = world();
    let empty = request(Vec::new(), plan(l1_everywhere("alpha")));

    let report = readiness(&world, &empty);
    assert_eq!(report.verdict, Verdict::NothingToRelease);
    let authorized = ready(world.client.authorize_release(&empty)).expect("authorizes");
    assert_eq!(authorized.outcome, AuthorizationOutcome::NothingToRelease);
    assert!(world.store.calls().is_empty(), "{:?}", world.store.calls());
    let document = authorized.to_document(world.client.context());
    assert_eq!(ReleaseAuthorization::load(document.to_canonical().expect("canonical").as_bytes()), Ok(document));
}

#[test]
fn a_ready_scope_reads_main_by_point_lookup_and_never_lists() {
    let world = world();
    publish_passes(&world, "alpha");
    let report = readiness(&world, &request(vec![alpha()], plan(l1_everywhere("alpha"))));

    assert_eq!(report.verdict, Verdict::Ready, "{report:?}");
    assert_eq!(report.environments.len(), 4);
    assert!(report.environments.iter().all(|row| row.state == ReleaseCellState::Pass && row.cells == 1));
    assert_eq!(world.store.count(Op::List), 0);
    assert_eq!(writes(&world), 0);
    for (op, key) in world.store.calls() {
        let main = ["rb/main/", "rb/revisions/main/", "rb/blobs/", "rb/legacy/"].iter().any(|prefix| key.starts_with(prefix));
        assert!(main, "readiness read {op:?} {key}, which is not main's evidence");
    }
    let document = report.to_document(world.client.context());
    assert_eq!(document.as_object().and_then(|object| object.get("verdict")).and_then(|value| value.as_str()), Some("ready"));
}

#[test]
fn a_publication_package_without_cells_on_an_environment_is_not_ready() {
    let world = world();
    publish_passes(&world, "alpha");
    let three = vec![l1("alpha", "ubuntu-latest"), l1("alpha", "macos-latest"), l1("alpha", "windows-latest")];
    let report = readiness(&world, &request(vec![alpha()], plan(three)));

    assert_eq!(report.verdict, Verdict::NotReady);
    assert!(report.cells.iter().all(|decided| decided.state == ReleaseCellState::Pass));
    let wsl: Vec<_> = report.environments.iter().filter(|row| row.environment == "wsl2-ubuntu").collect();
    assert_eq!(wsl.len(), 1);
    assert!(wsl[0].no_required_cells && wsl[0].cells == 0, "{wsl:?}");
}

#[test]
fn lint_is_required_on_linux_only() {
    let world = world();
    publish_passes(&world, "alpha");
    let mut cells = l1_everywhere("alpha");
    cells.push(json!({"package": "alpha", "environment": "ubuntu-latest", "gate": "lint", "reusable": false}));
    let with_lint = request(vec![alpha()], plan(cells.clone()));
    let lint = key("alpha", "ubuntu-latest", "lint");

    let unproven = readiness(&world, &with_lint);
    assert_eq!(state(&unproven, &lint), ReleaseCellState::Missing, "an unproven lint does not pass");
    assert_eq!(unproven.verdict, Verdict::NotReady);
    let macos = unproven.environments.iter().find(|row| row.environment == "macos-latest").expect("macOS");
    assert_eq!(macos.state, ReleaseCellState::Pass, "macOS needs no lint");

    publish_command(&world, "alpha", "lint", &[], HEAD);
    let proven = readiness(&world, &with_lint);
    assert_eq!(state(&proven, &lint), ReleaseCellState::Pass, "{proven:?}");
    assert_eq!(proven.verdict, Verdict::Ready);

    cells.push(json!({"package": "alpha", "environment": "macos-latest", "gate": "lint", "reusable": false}));
    let error = ReleaseRequest::new(RepositoryContext::rusty_biscuit(), ObjectId(HEAD.into()), vec![alpha()], plan(cells), "plan.json")
        .expect_err("lint off Linux is refused");
    assert!(matches!(&error, EvidenceError::InvalidInput(message) if message.contains("lint runs on ubuntu-latest only")), "{error}");
}

#[test]
fn an_unchanged_consumer_compiles_only_inside_its_owning_check_cell() {
    let world = world();
    publish_passes(&world, "alpha");
    let mut cells = l1_everywhere("alpha");
    cells.push(json!({"package": "alpha", "environment": "ubuntu-latest", "gate": "check", "reusable": false,
                      "target_kinds": ["lib"], "dependents": ["gamma"]}));
    let check = key("alpha", "ubuntu-latest", "check");
    let scope = request(vec![alpha()], plan(cells));

    // A dependent check proves only the admitted head, even at the same tree.
    publish_command(&world, "alpha", "check", &["gamma"], PREVIOUS);
    let elsewhere = readiness(&world, &scope);
    assert_eq!(state(&elsewhere, &check), ReleaseCellState::Missing);
    assert!(codes(&elsewhere, &check).contains(&"gate-inputs-changed".to_owned()), "{elsewhere:?}");

    publish_command(&world, "alpha", "check", &["gamma"], HEAD);
    let report = readiness(&world, &scope);
    assert_eq!(state(&report, &check), ReleaseCellState::Pass, "{report:?}");
    assert_eq!(report.verdict, Verdict::Ready);
    // The consumer is proven inside alpha's check; nothing invents its cells.
    assert!(report.cells.iter().all(|decided| decided.cell.package == "alpha"));
    assert!(report.environments.iter().all(|row| row.package == "alpha"));
}

#[test]
fn narrowed_evidence_never_stands_in_for_a_full_tier_cell() {
    let world = world();
    publish_passes(&world, "alpha");
    let cell = key("alpha", "ubuntu-latest", "L1");
    // Only narrowed evidence exists for the Linux cell.
    world.store.with(|objects| {
        let index = world.keys.cell_index(&Scope::Main, &cell, &tree()).expect("index").0;
        objects.remove(&index);
    });
    let indexes = [crate::common::test_input("alpha::reads_docs"), crate::common::test_code("alpha::reads_docs")].map(|filter| {
        let narrowed = InputDescriptor::narrowed(&filter, ObjectId(TREE.into()));
        let index = world.keys.cell_index(&Scope::Main, &cell, &narrowed).expect("narrowed index");
        world.store.insert(&index.0, b"{}".to_vec());
        index.0
    });

    let report = readiness(&world, &request(vec![alpha()], plan(l1_everywhere("alpha"))));
    assert_eq!(state(&report, &cell), ReleaseCellState::Missing);
    assert_eq!(report.verdict, Verdict::NotReady);
    assert!(world.store.calls().iter().all(|(_, key)| !indexes.contains(key)), "a full cell never probes a narrowed key");
}

#[test]
fn an_accepted_capability_gap_does_not_count_for_release() {
    let world = world();
    publish_passes(&world, "alpha");
    let mut cells = l1_everywhere("alpha");
    cells.push(json!({"package": "alpha", "environment": "macos-latest", "gate": "L2", "reusable": false,
                      "gap": {"governed": true, "reason": "no GUI terminal on hosted macOS"}}));
    let report = readiness(&world, &request(vec![alpha()], plan(cells)));

    let gap = key("alpha", "macos-latest", "L2");
    assert_eq!(state(&report, &gap), ReleaseCellState::Gap);
    assert_eq!(codes(&report, &gap), ["capability-gap"]);
    assert_eq!(report.verdict, Verdict::NotReady);
    let l2_index = world.keys.cell_index(&Scope::Main, &gap, &tree()).expect("index").0;
    assert!(world.store.calls().iter().all(|(_, key)| key != &l2_index), "a gap cell is not looked up");
}

#[test]
fn a_malformed_gap_is_invalid_input() {
    for gap in [json!(null), json!(true), json!({"governed": "yes"}), json!({"reason": "no GUI"}), json!({"governed": true, "reason": 7})] {
        let mut cells = l1_everywhere("alpha");
        cells.push(json!({"package": "alpha", "environment": "macos-latest", "gate": "L2", "reusable": false, "gap": gap}));
        let error = ReleaseRequest::new(RepositoryContext::rusty_biscuit(), ObjectId(HEAD.into()), vec![alpha()], plan(cells), "plan.json")
            .expect_err("a malformed gap is refused");
        assert!(matches!(&error, EvidenceError::InvalidInput(message) if message.contains("/cells/4/gap")), "{gap}: {error}");
    }
}

#[test]
fn failures_conflicts_and_outages_are_never_ready() {
    let world = world();
    publish_passes(&world, "alpha");
    publish_l1(&world, "alpha", "macos-latest", &["fail"]);
    publish_l1(&world, "alpha", "windows-latest", &["pass", "fail"]);
    let scope = request(vec![alpha()], plan(l1_everywhere("alpha")));

    let report = readiness(&world, &scope);
    assert_eq!(state(&report, &key("alpha", "macos-latest", "L1")), ReleaseCellState::Fail);
    assert_eq!(state(&report, &key("alpha", "windows-latest", "L1")), ReleaseCellState::Conflict);
    assert_eq!(report.verdict, Verdict::NotReady);

    world.store.hook(Op::Get, "rb/main/", u32::MAX, |_| Some(Fault::Fail(EvidenceError::Unavailable("R2 is down".into()))));
    let outage = readiness(&world, &scope);
    assert_eq!(outage.verdict, Verdict::NotReady);
    assert!(outage.unavailable.as_deref().is_some_and(|why| why.contains("R2 is down")), "{outage:?}");
    assert!(outage.cells.iter().all(|decided| decided.state == ReleaseCellState::Unavailable));
    let authorized = ready(world.client.authorize_release(&scope)).expect("an outage is a refusal");
    assert_eq!(authorized.outcome, AuthorizationOutcome::NotReady);
}

// --- Authorization ---------------------------------------------------------

#[test]
fn authorization_pins_exact_records_and_creates_one_manifest_per_tag() {
    let world = world();
    publish_passes(&world, "alpha");
    publish_passes(&world, "beta");
    let mut cells = l1_everywhere("alpha");
    cells.extend(l1_everywhere("beta"));
    let scope = request(vec![alpha(), beta()], plan(cells));

    let authorized = ready(world.client.authorize_release(&scope)).expect("authorizes");
    assert_eq!(authorized.outcome, AuthorizationOutcome::Authorized(AuthorizationBasis::Fresh), "{authorized:?}");
    let (alpha_bytes, prepared) = manifest(&world, "alpha-v1.0.0").expect("alpha's manifest");
    let (beta_bytes, _) = manifest(&world, "beta-v1.1.0").expect("beta's manifest");
    assert_eq!(alpha_bytes, beta_bytes, "a batch has one manifest, stored at every tag");
    assert_eq!(prepared.head, HEAD);
    assert_eq!(prepared.lead_tag, "alpha-v1.0.0");
    assert_eq!(prepared.required_cells, 8);
    assert_eq!(prepared.batch[0].previous_target.as_deref(), Some(PREVIOUS));
    assert_eq!(prepared.authorization.time, NOW);

    let citations = ready(manifest_citations(world.store.as_ref(), world.client.context(), &prepared))
        .expect("reads")
        .expect("every pin page verifies");
    assert_eq!(citations.snapshots.len(), 8);
    for snapshot in &citations.snapshots {
        let pinned = world.store.bytes(&snapshot.0).expect("pinned");
        let record = CellRecord::load(&pinned).expect("the exact record bytes");
        let index = world.keys.cell_index(&Scope::Main, &record.header().cell, &tree()).expect("index");
        let current: CellIndex = CellIndex::load(&world.store.bytes(&index.0).expect("index")).expect("index");
        assert_eq!(current.sha256, sha256(&pinned), "the pin is main's verified revision");
    }
    assert_eq!(citations.blobs.iter().collect::<Vec<_>>(), [&sha256(REPORT.as_bytes())]);
    assert!(world.store.bytes(&citations.plan.expect("plan").0).is_some());

    // An unchanged rerun rechecks and writes nothing new.
    let before = writes(&world);
    let again = ready(world.client.authorize_release(&scope)).expect("authorizes");
    assert_eq!(again.outcome, AuthorizationOutcome::Authorized(AuthorizationBasis::Rechecked));
    assert_eq!(again.manifest, authorized.manifest);
    assert_eq!(world.store.count(Op::PutCreate) + world.store.count(Op::PutMatch), before + 2, "only the identical manifests are re-put");
    assert_eq!(world.store.bytes(&world.keys.release("alpha-v1.0.0").expect("key").0).expect("kept").to_vec(), alpha_bytes);
}

#[test]
fn a_source_change_between_readiness_and_authorization_reevaluates() {
    let world = world();
    publish_passes(&world, "alpha");
    let index = world.keys.cell_index(&Scope::Main, &key("alpha", "ubuntu-latest", "L1"), &tree()).expect("index").0;
    // The first head of the index is evaluation's own freshness check; the
    // second is authorization's recheck, which another writer beats.
    let mut heads = 0;
    let rewritten = index.clone();
    world.store.hook(Op::Head, &index, 2, move |objects| {
        heads += 1;
        if heads == 2 {
            let bytes = objects.bytes(&rewritten).expect("index");
            objects.insert(&rewritten, bytes);
        }
        None
    });

    let authorized = ready(world.client.authorize_release(&request(vec![alpha()], plan(l1_everywhere("alpha"))))).expect("authorizes");
    assert_eq!(authorized.outcome, AuthorizationOutcome::Authorized(AuthorizationBasis::Fresh));
    let (_, prepared) = manifest(&world, "alpha-v1.0.0").expect("manifest");
    assert_eq!(prepared.authorization.rounds, 2, "the changed source forced a second round");
    let readiness = authorized.readiness.expect("the decision");
    let consulted = readiness.consulted.iter().find(|version| version.key.0 == index).expect("consulted");
    assert_eq!(consulted.etag, world.store.with(|objects| objects.etag(&index)), "the manifest binds the current version");
}

#[test]
fn a_record_changed_after_pinning_is_pinned_again_beside_the_old_snapshot() {
    let world = world();
    publish_passes(&world, "alpha");
    let cell = key("alpha", "ubuntu-latest", "L1");
    // Another writer appends a pass to the Ubuntu record just as its first
    // snapshot is pinned: the final check finds the index changed.
    let changed = world_at(HEAD);
    let index = publish_l1(&changed, "alpha", "ubuntu-latest", &["pass", "pass"]);
    let appended: Vec<(String, Vec<u8>)> =
        changed.store.keys().into_iter().map(|key| (key.clone(), changed.store.bytes(&key).expect("present").to_vec())).collect();
    let pinned = "rb/releases/alpha-v1%2E0%2E0/alpha/ubuntu-latest/";
    world.store.hook(Op::PutCreate, pinned, 1, move |objects| {
        for (key, bytes) in &appended {
            objects.insert(key, bytes.clone());
        }
        None
    });

    let authorized = ready(world.client.authorize_release(&request(vec![alpha()], plan(l1_everywhere("alpha"))))).expect("authorizes");

    assert_eq!(authorized.outcome, AuthorizationOutcome::Authorized(AuthorizationBasis::Fresh), "{authorized:?}");
    let (_, prepared) = manifest(&world, "alpha-v1.0.0").expect("manifest");
    assert_eq!(prepared.authorization.rounds, 2, "the changed record forced a second round");
    let snapshots: Vec<String> = world.store.keys().into_iter().filter(|key| key.starts_with(pinned)).collect();
    assert_eq!(snapshots.len(), 2, "each version of the record has its own snapshot: {snapshots:?}");
    let current = CellIndex::load(&world.store.bytes(&index.0).expect("index")).expect("index");
    let citations = ready(manifest_citations(world.store.as_ref(), world.client.context(), &prepared))
        .expect("reads")
        .expect("every pin page verifies");
    let cited: Vec<&ObjectKey> = citations.snapshots.iter().filter(|snapshot| snapshot.0.starts_with(pinned)).collect();
    assert_eq!(cited.len(), 1);
    assert!(cited[0].0.ends_with(&format!("/{}.json", current.sha256)), "the manifest pins the new version: {cited:?}");
    let old = snapshots.iter().find(|key| **key != cited[0].0).expect("the first snapshot");
    let old_bytes = world.store.bytes(old).expect("retained");
    assert!(old.ends_with(&format!("/{}.json", sha256(&old_bytes))), "the first snapshot keeps its own bytes");
    assert_eq!(CellRecord::load(&old_bytes).expect("a record").header().cell, cell);
}

#[test]
fn main_advanced_before_authorization_is_refused_without_a_write() {
    let world = world_at(LATER);
    publish_passes(&world, "alpha");
    let authorized = ready(world.client.authorize_release(&request(vec![alpha()], plan(l1_everywhere("alpha"))))).expect("decides");

    assert_eq!(authorized.outcome, AuthorizationOutcome::MainAdvanced);
    assert_eq!(writes(&world), 0);
    assert!(!authorized.to_document(world.client.context()).reasons.is_empty());

    // Main moving between the pins and the final check also refuses, and
    // leaves no manifest.
    let world = world_at(HEAD);
    publish_passes(&world, "alpha");
    world.hub.main_answers(&[HEAD, LATER]);
    let authorized = ready(world.client.authorize_release(&request(vec![alpha()], plan(l1_everywhere("alpha"))))).expect("decides");
    assert_eq!(authorized.outcome, AuthorizationOutcome::MainAdvanced);
    assert!(manifest(&world, "alpha-v1.0.0").is_none());
}

#[test]
fn a_failed_pin_blocks_the_release_before_any_external_write() {
    let world = world();
    publish_passes(&world, "alpha");
    world.store.hook(Op::PutCreate, "rb/releases/", 1, |_| Some(Fault::Fail(EvidenceError::Unavailable("R2 refused the pin".into()))));
    let executor = Executor::new(&world);

    let error = ready(world.client.publish_release(&request(vec![alpha()], plan(l1_everywhere("alpha"))), &executor))
        .expect_err("a failed pin blocks");
    assert!(matches!(error, EvidenceError::Unavailable(_)), "{error}");
    assert!(manifest(&world, "alpha-v1.0.0").is_none());
    assert!(executor.tags().is_empty());
    assert!(!world.hub.0.lock().expect("lock").tags.contains_key("alpha-v1.0.0"));
}

#[test]
fn a_prepared_release_whose_head_went_stale_before_any_tag_is_retained() {
    let world = world();
    publish_passes(&world, "alpha");
    let scope = request(vec![alpha()], plan(l1_everywhere("alpha")));
    ready(world.client.authorize_release(&scope)).expect("authorizes");
    let (bytes, _) = manifest(&world, "alpha-v1.0.0").expect("manifest");

    world.hub.main_answers(&[LATER]);
    let stale = ready(world.client.authorize_release(&scope)).expect("decides");
    assert_eq!(stale.outcome, AuthorizationOutcome::StalePreparedRelease);
    assert!(stale.candidates.iter().all(|entry| entry.state == CandidateState::Stale));
    let document = stale.to_document(world.client.context());
    assert_eq!(document.outcome, "stale-prepared-release");
    assert!(document.reasons[0].starts_with("stale-prepared-release:"));

    // Asking for the same version at the new tip never reassigns it.
    let moved = ready(world.client.authorize_release(&request_at(LATER, vec![alpha()], plan(l1_everywhere("alpha"))))).expect("decides");
    assert_eq!(moved.outcome, AuthorizationOutcome::StalePreparedRelease);
    assert_eq!(moved.head.0, HEAD);
    assert_eq!(manifest(&world, "alpha-v1.0.0").expect("retained").0, bytes);
}

#[test]
fn a_partly_tagged_batch_recovers_its_authorized_head_without_main() {
    let world = world();
    publish_passes(&world, "alpha");
    publish_passes(&world, "beta");
    let mut cells = l1_everywhere("alpha");
    cells.extend(l1_everywhere("beta"));
    let scope = request(vec![alpha(), beta()], plan(cells));
    ready(world.client.authorize_release(&scope)).expect("authorizes");
    world.hub.tag("alpha-v1.0.0", HEAD);
    world.hub.release("alpha-v1.0.0", 41);
    world.hub.main_answers(&[LATER]);

    let executor = Executor::new(&world);
    let run = ready(world.client.publish_release(&scope, &executor)).expect("recovers");
    assert_eq!(run.authorization.outcome, AuthorizationOutcome::Authorized(AuthorizationBasis::Recovery));
    assert_eq!(run.authorization.head.0, HEAD);
    let states: Vec<_> = run.authorization.candidates.iter().map(|entry| (entry.candidate.tag.as_str(), entry.state)).collect();
    assert_eq!(states, [("alpha-v1.0.0", CandidateState::Complete), ("beta-v1.1.0", CandidateState::New)]);
    assert_eq!(executor.tags(), [("beta-v1.1.0".to_owned(), false)]);
    assert_eq!(world.hub.0.lock().expect("lock").tags["beta-v1.1.0"], HEAD);
    assert!(run.records.iter().all(|record| record.state == RecordedState::Published), "{:?}", run.records);
}

#[test]
fn a_tag_whose_release_is_missing_is_recovered_without_moving_the_tag() {
    let world = world();
    publish_passes(&world, "alpha");
    let scope = request(vec![alpha()], plan(l1_everywhere("alpha")));
    let mut executor = Executor::new(&world);
    executor.crash_after_tag = vec!["alpha-v1.0.0".to_owned()];
    let crashed = ready(world.client.publish_release(&scope, &executor));
    assert!(crashed.is_err(), "the executor died after the tag");

    let recorded = ready(world.client.record_publication("alpha-v1.0.0")).expect("records");
    assert_eq!(recorded.state, RecordedState::Tagged);
    let recovery = ready(world.client.authorize_release(&scope)).expect("authorizes");
    assert_eq!(recovery.outcome, AuthorizationOutcome::Authorized(AuthorizationBasis::Recovery));
    assert_eq!(recovery.candidates[0].state, CandidateState::Recover);

    let executor = Executor::new(&world);
    let run = ready(world.client.publish_release(&scope, &executor)).expect("recovers");
    assert_eq!(executor.tags(), [("alpha-v1.0.0".to_owned(), true)]);
    assert_eq!(run.records[0].state, RecordedState::Published);
    let result = run.records[0].result.as_ref().expect("result");
    let states: Vec<_> = result.entries.iter().map(|entry| entry.state).collect();
    assert_eq!(states, [PublishedState::Tagged, PublishedState::Published]);
}

#[test]
fn a_publication_result_is_appended_once_per_state_and_never_rewritten() {
    let world = world();
    publish_passes(&world, "alpha");
    let scope = request(vec![alpha()], plan(l1_everywhere("alpha")));
    ready(world.client.authorize_release(&scope)).expect("authorizes");
    let key = world.keys.release_result("alpha-v1.0.0").expect("key").0;

    let untagged = ready(world.client.record_publication("alpha-v1.0.0")).expect("records");
    assert_eq!(untagged.state, RecordedState::NotPublished);
    assert!(world.store.bytes(&key).is_none(), "no tag, nothing recorded");

    world.hub.tag("alpha-v1.0.0", HEAD);
    world.hub.release("alpha-v1.0.0", 77);
    let first = ready(world.client.record_publication("alpha-v1.0.0")).expect("records");
    assert!(first.appended);
    let stored = world.store.bytes(&key).expect("stored").to_vec();
    let rerun = ready(world.client.record_publication("alpha-v1.0.0")).expect("records");
    assert!(!rerun.appended, "an idempotent rerun writes nothing");
    assert_eq!(world.store.bytes(&key).expect("stored").to_vec(), stored);
    let result = PublicationResult::load(&stored).expect("valid");
    assert_eq!(result.entries.len(), 1);
    assert_eq!(result.entries[0].release_id, Some(77));

    // A concurrent recorder's append is merged, not overwritten.
    let other = {
        let mut result = result.clone();
        let mut entry = result.entries[0].clone();
        entry.state = PublishedState::Tagged;
        entry.release_id = None;
        result.entries.push(entry);
        result.to_canonical().expect("canonical")
    };
    world.store.insert(&key, other.into_bytes());
    let merged = ready(world.client.record_publication("alpha-v1.0.0")).expect("records");
    assert!(merged.appended);
    assert_eq!(merged.result.expect("result").entries.len(), 3);

    world.hub.tag("alpha-v1.0.0", LATER);
    let conflict = ready(world.client.record_publication("alpha-v1.0.0")).expect("decides");
    assert_eq!(conflict.state, RecordedState::Conflict);
    assert!(!conflict.appended);
}

#[test]
fn no_external_write_happens_before_pins_and_a_verified_authorization() {
    let world = world();
    publish_passes(&world, "alpha");
    let scope = request(vec![alpha()], plan(l1_everywhere("alpha")));

    // Not ready: the executor is never reached.
    world.store.with(|objects| {
        let index = world.keys.cell_index(&Scope::Main, &key("alpha", "wsl2-ubuntu", "L1"), &tree()).expect("index").0;
        objects.remove(&index);
    });
    let executor = Executor::new(&world);
    let refused = ready(world.client.publish_release(&scope, &executor)).expect("decides");
    assert_eq!(refused.authorization.outcome, AuthorizationOutcome::NotReady);
    assert!(executor.tags().is_empty());
    assert_eq!(writes(&world), 0, "nothing is pinned for a scope that is not ready");

    publish_l1(&world, "alpha", "wsl2-ubuntu", &["pass"]);
    let run = ready(world.client.publish_release(&scope, &executor)).expect("publishes");
    assert!(run.authorization.is_authorized());
    let observed = executor.writes.lock().expect("lock");
    assert_eq!(observed.len(), 1);
    assert!(observed[0].manifest_present && observed[0].snapshots_present, "{observed:?}");
    let calls = world.store.calls();
    let last_store_write = calls
        .iter()
        .rposition(|(op, key)| *op == Op::PutCreate && !key.starts_with("rb/release-results/"))
        .expect("pins and manifests were written");
    assert!(last_store_write < observed[0].calls_before, "every pin and manifest precedes the tag");
    let main_reads = calls.len();
    assert!(main_reads >= observed[0].calls_before);
}

// --- Reconciliation and the distribution proof -------------------------------

fn batch_states(reconciliation: &evidence_client::release::Reconciliation) -> Vec<(&str, BatchState)> {
    reconciliation.batches.iter().map(|batch| (batch.lead_tag.as_str(), batch.state)).collect()
}

#[test]
fn reconciliation_records_each_prepared_batch_and_never_tags() {
    let world = world();
    publish_passes(&world, "alpha");
    publish_passes(&world, "beta");
    let mut cells = l1_everywhere("alpha");
    cells.extend(l1_everywhere("beta"));
    let scope = request(vec![alpha(), beta()], plan(cells.clone()));

    // Nothing authorized yet: both candidates are unprepared.
    let unprepared = ready(world.client.reconcile_publication(&scope)).expect("reconciles");
    assert!(unprepared.batches.is_empty());
    assert_eq!(unprepared.unprepared, ["alpha-v1.0.0", "beta-v1.1.0"]);
    assert!(!unprepared.is_consistent());

    ready(world.client.authorize_release(&scope)).expect("authorizes");
    let prepared = ready(world.client.reconcile_publication(&scope)).expect("reconciles");
    assert_eq!(batch_states(&prepared), [("alpha-v1.0.0", BatchState::Prepared)]);
    assert!(prepared.unprepared.is_empty());

    // One tag of the batch exists: partial, whatever main's tip is now.
    world.hub.tag("alpha-v1.0.0", HEAD);
    world.hub.release("alpha-v1.0.0", 41);
    world.hub.main_answers(&[LATER]);
    let partial = ready(world.client.reconcile_publication(&scope)).expect("reconciles");
    assert_eq!(batch_states(&partial), [("alpha-v1.0.0", BatchState::Partial)]);
    let tags: Vec<_> = partial.batches[0].records.iter().map(|record| (record.tag.as_str(), record.state)).collect();
    assert_eq!(tags, [("alpha-v1.0.0", RecordedState::Published), ("beta-v1.1.0", RecordedState::NotPublished)]);
    assert!(world.store.bytes(&world.keys.release_result("alpha-v1.0.0").expect("key").0).is_some(), "the result was recorded");
    assert!(!world.hub.0.lock().expect("lock").tags.contains_key("beta-v1.1.0"), "reconciliation never tags");

    world.hub.tag("beta-v1.1.0", HEAD);
    world.hub.release("beta-v1.1.0", 42);
    let complete = ready(world.client.reconcile_publication(&scope)).expect("reconciles");
    assert_eq!(batch_states(&complete), [("alpha-v1.0.0", BatchState::Complete)]);
    assert!(complete.is_consistent());
    let document = complete.to_document(world.client.context());
    assert_eq!(document.as_object().and_then(|root| root.get("consistent")).and_then(|value| value.as_bool()), Some(true));

    world.hub.tag("beta-v1.1.0", LATER);
    let conflict = ready(world.client.reconcile_publication(&scope)).expect("reconciles");
    assert_eq!(batch_states(&conflict), [("alpha-v1.0.0", BatchState::Conflict)]);
}

#[test]
fn an_untagged_batch_behind_main_is_reported_stale_and_kept() {
    let world = world();
    publish_passes(&world, "alpha");
    let scope = request(vec![alpha()], plan(l1_everywhere("alpha")));
    ready(world.client.authorize_release(&scope)).expect("authorizes");
    let (bytes, _) = manifest(&world, "alpha-v1.0.0").expect("manifest");
    world.hub.main_answers(&[LATER]);

    let stale = ready(world.client.reconcile_publication(&scope)).expect("reconciles");
    assert_eq!(batch_states(&stale), [("alpha-v1.0.0", BatchState::StalePrepared)]);
    assert_eq!(BatchState::StalePrepared.as_str(), "stale-prepared-release");
    assert_eq!(stale.batches[0].head.0, HEAD);
    assert_eq!(manifest(&world, "alpha-v1.0.0").expect("retained").0, bytes);
}

#[test]
fn the_distribution_proof_binds_the_manifest_head_to_the_tag_and_its_release() {
    let world = world();
    let absent = ready(world.client.distribution_proof("alpha-v1.0.0")).expect("decides");
    assert_eq!((absent.state, absent.head.as_ref()), (ProofState::Absent, None));

    publish_passes(&world, "alpha");
    ready(world.client.authorize_release(&request(vec![alpha()], plan(l1_everywhere("alpha"))))).expect("authorizes");
    let (bytes, _) = manifest(&world, "alpha-v1.0.0").expect("manifest");
    let writes_before = writes(&world);
    let untagged = ready(world.client.distribution_proof("alpha-v1.0.0")).expect("decides");
    assert_eq!(untagged.state, ProofState::Unpublished);
    assert!(untagged.reasons[0].starts_with("tag-missing:"), "{:?}", untagged.reasons);

    world.hub.tag("alpha-v1.0.0", HEAD);
    let tagged = ready(world.client.distribution_proof("alpha-v1.0.0")).expect("decides");
    assert_eq!(tagged.state, ProofState::Unpublished);
    assert!(tagged.reasons[0].starts_with("release-missing:"), "{:?}", tagged.reasons);

    world.hub.release("alpha-v1.0.0", 77);
    let proven = ready(world.client.distribution_proof("alpha-v1.0.0")).expect("decides");
    assert_eq!(proven.state, ProofState::Proven);
    assert_eq!(proven.release_id, Some(77));
    let document: Value =
        serde_json::from_str(&evidence_client::canonical::canonical(&proven.to_document(world.client.context()))).expect("JSON");
    assert_eq!(
        document["proof"],
        json!({"kind": "r2-authorization", "tag": "alpha-v1.0.0", "head": HEAD, "manifest": {"sha256": sha256(&bytes), "bytes": bytes.len()}, "release_id": 77})
    );
    assert_eq!(writes(&world), writes_before, "the proof is read-only");

    world.hub.tag("alpha-v1.0.0", LATER);
    let moved = ready(world.client.distribution_proof("alpha-v1.0.0")).expect("decides");
    assert_eq!(moved.state, ProofState::Conflict);
    assert!(moved.reasons[0].starts_with("tag-conflict:"));
    let document: Value =
        serde_json::from_str(&evidence_client::canonical::canonical(&moved.to_document(world.client.context()))).expect("JSON");
    assert!(document["proof"].is_null(), "only a proven tag carries a proof");

    // A stored manifest that does not validate is an error, never absence.
    world.store.insert(&world.keys.release("alpha-v1.0.0").expect("key").0, b"{}".as_slice());
    assert!(ready(world.client.distribution_proof("alpha-v1.0.0")).is_err());
}

fn reviewed_request() -> ReleaseRequest {
    let scope = json!({
        "schema_version": 10, "head": HEAD, "release_scope": {"packages": ["alpha"]},
        "cells": l1_everywhere("alpha"),
    });
    let comparison = json!({
        "head": LATER, "base": HEAD, "event": "push",
        "release_comparison": {
            "outcome": "conforming", "head": LATER, "base": HEAD, "pr": 7,
            "verdict": {
                "schema_version": 1, "outcome": "conforming", "base": HEAD, "base_tree": TREE,
                "head": LATER, "head_tree": "d".repeat(40), "violations": [],
                "packages": [{"name": "alpha", "to": "1.0.0"}],
            }
        }
    });
    let mut result = request_at(LATER, vec![alpha()], scope.to_string().into_bytes());
    result.require_review(Some(comparison.to_string().as_bytes())).expect("attach reviewed comparison");
    result
}

fn store_reviewed_proposal(world: &World) {
    let context = world.client.context();
    let proposal = ReleaseProposal {
        repository_id: context.repository_id,
        repository: context.full_name.clone(),
        pr: 7, base: HEAD.into(), base_tree: TREE.into(), initial_head: LATER.into(),
        branch: format!("release-plz-{HEAD}-7-1"), bot_id: 42, packages: vec!["alpha".into()],
    };
    ready(proposal.put(world.store.as_ref(), context)).expect("stored proposal");
    assert_eq!(ready(ReleaseProposal::get(world.store.as_ref(), context, 7)).unwrap(), Some(proposal.clone()));
    ready(proposal.put(world.store.as_ref(), context)).expect("same bytes replay");
    let conflicting = ReleaseProposal { bot_id: 43, ..proposal };
    assert!(ready(conflicting.put(world.store.as_ref(), context)).is_err());
    world.hub.0.lock().unwrap().pull = Some(PullRequestFacts {
        number: 7, head_repository_id: context.repository_id, head_ref: format!("refs/heads/release-plz-{HEAD}-7-1"),
        head_sha: ObjectId(LATER.into()), merge_commit: Some(ObjectId(LATER.into())),
    });
}

#[test]
fn reviewed_release_pins_the_proven_base_and_publishes_the_accepted_commit() {
    let world = world_at(LATER);
    for (attempt, environment) in ENVIRONMENTS.into_iter().enumerate() {
        let index_key = publish_l1(&world, "alpha", environment, &["pass"]);
        let mut index = CellIndex::load(&world.store.bytes(&index_key.0).unwrap()).unwrap();
        let record = world.store.bytes(&format!("rb/{}", index.revision)).unwrap();
        let revision = world.keys.revision(&Scope::Main, &key("alpha", environment, "L1"), &tree(),
                                           &format!("00000000000040008000{:012x}", attempt + 1)).unwrap();
        index.revision = revision.0.strip_prefix("rb/").unwrap().to_owned();
        world.store.insert(&revision.0, record.to_vec());
        world.store.insert(&index_key.0, index.to_canonical().unwrap().into_bytes());
    }
    store_reviewed_proposal(&world);
    let request = reviewed_request();
    let executor = Executor::new(&world);
    let result = ready(world.client.publish_release(&request, &executor)).expect("publication");
    assert_eq!(result.authorization.outcome, AuthorizationOutcome::Authorized(AuthorizationBasis::Fresh));
    assert_eq!(executor.tags(), [("alpha-v1.0.0".to_owned(), false)]);
    let manifest = ready(world.client.prepared_release("alpha-v1.0.0")).unwrap().unwrap();
    assert_eq!(manifest.schema_version(), 2);
    assert_eq!(manifest.head, LATER);
    assert_eq!(manifest.tree, "d".repeat(40));
    let approval = manifest.approval.as_ref().expect("reviewed manifest");
    assert_eq!(approval.base, HEAD);
    assert_eq!(approval.base_tree, TREE);
    assert_eq!(result.authorization.readiness.as_ref().unwrap().head.0, HEAD);
    let citation = world.keys.release_guard(&approval.guard.sha256).unwrap();
    assert!(approval.guard.matches(&world.store.bytes(&citation.0).unwrap()));
    let pin_key = evidence_client::release::pin_page_key(world.client.context(), &manifest.lead_tag,
                                                      &manifest.pins[0].sha256).unwrap();
    let pins = evidence_client::contracts::PinPage::load(&world.store.bytes(&pin_key.0).unwrap()).unwrap();
    assert_eq!(pins.pins().len(), ENVIRONMENTS.len());
    for pin in pins.pins() {
        let revision = pin.revision.as_ref().expect("full revision key");
        let index = CellIndex::load(&world.store.bytes(&pin.index).expect("index")).expect("index document");
        assert_eq!(revision, &format!("rb/{}", index.revision));
        assert!(!revision.ends_with(&format!("/{}.json", index.sha256)));
        assert_eq!(pin.record.sha256, index.sha256);
        let bytes = world.store.bytes(revision).expect("revision bytes");
        assert!(pin.record.matches(&bytes));
        assert_eq!(world.store.bytes(&pin.snapshot).expect("snapshot bytes"), bytes);
    }
    let proof = ready(world.client.distribution_proof("alpha-v1.0.0")).expect("distribution proof");
    assert_eq!(proof.state, ProofState::Proven);
    assert_eq!(proof.head.unwrap().0, LATER);
    assert_eq!(proof.approval.as_ref().unwrap().pr, 7);
}

/// The forge reports `refs/heads/<branch>`; the record holds the bare branch.
#[test]
fn reviewed_release_verify_and_pin_compares_the_full_ref_of_the_recorded_branch() {
    for head_ref in [format!("release-plz-{HEAD}-7-1"), format!("refs/heads/release-plz-{HEAD}-7-2")] {
        let world = world_at(LATER);
        publish_passes(&world, "alpha");
        store_reviewed_proposal(&world);
        world.hub.0.lock().unwrap().pull.as_mut().expect("pull").head_ref = head_ref.clone();
        let writes_before = writes(&world);

        let result = ready(world.client.authorize_release(&reviewed_request()));

        assert!(matches!(result, Err(EvidenceError::Integrity(_))), "{head_ref}: {result:?}");
        assert_eq!(writes(&world), writes_before, "{head_ref}: nothing is pinned");
    }
}

#[test]
fn reviewed_release_replaces_unstarted_selection_and_recovers_after_first_tag() {
    let world = world_at(LATER);
    publish_passes(&world, "alpha");
    store_reviewed_proposal(&world);
    let request = reviewed_request();
    let prepared = ready(world.client.authorize_release(&request)).expect("first authorization");
    let initial = prepared.manifest.unwrap();
    let indexes = world.store.keys();
    let index = indexes.iter().find(|key| key.starts_with("rb/main/")).expect("readiness index");
    let same_record = world.store.bytes(index).unwrap();
    world.store.insert(index, same_record);
    let retry = ready(world.client.authorize_release(&request)).expect("reauthorization");
    assert_eq!(retry.outcome, AuthorizationOutcome::Authorized(AuthorizationBasis::Reevaluated));
    assert_ne!(retry.manifest.as_ref(), Some(&initial));
    let selector = world.keys.release_selector("alpha-v1.0.0").unwrap();
    let selected = world.store.bytes(&selector.0).unwrap();
    world.hub.tag("alpha-v1.0.0", LATER);
    world.hub.main_answers(&[PREVIOUS]);
    let executor = Executor::new(&world);
    let mut recovery = request.clone();
    recovery.require_review(None).unwrap();
    let result = ready(world.client.publish_release(&recovery, &executor)).expect("recovered");
    assert_eq!(result.authorization.outcome, AuthorizationOutcome::Authorized(AuthorizationBasis::Recovery));
    assert_eq!(executor.tags(), [("alpha-v1.0.0".to_owned(), true)]);
    assert_eq!(world.store.bytes(&selector.0).unwrap(), selected);
}

#[test]
fn strict_publication_refuses_unreviewed_or_stale_requests_before_the_executor() {
    let world = world_at(LATER);
    publish_passes(&world, "alpha");
    let mut ordinary = request_at(LATER, vec![alpha()], plan(l1_everywhere("alpha")));
    ordinary.require_review(None).unwrap();
    let executor = Executor::new(&world);
    let result = ready(world.client.publish_release(&ordinary, &executor)).expect("refused");
    assert_eq!(result.authorization.outcome, AuthorizationOutcome::Refused);
    assert!(executor.tags().is_empty());
    assert_eq!(writes(&world), 0);
    let reviewed = reviewed_request();
    let result = ready(world.client.publish_release(&reviewed, &executor));
    assert!(matches!(result, Err(EvidenceError::Integrity(_))));
    assert!(executor.tags().is_empty());
    world.hub.main_answers(&[HEAD]);
    let stale = ready(world.client.publish_release(&reviewed, &executor)).expect("stale");
    assert_eq!(stale.authorization.outcome, AuthorizationOutcome::MainAdvanced);
    assert!(executor.tags().is_empty());
    assert_eq!(writes(&world), 0);
}

#[test]
fn authorization_pins_the_blobs_an_attempt_proof_cites() {
    let world = world();
    publish_passes(&world, "alpha");
    publish_passes(&world, "beta");
    let source = l1_record("alpha", "macos-latest", &["pass"]);
    let pass = source.groups()[0].observations()[0].id().to_owned();
    let proof = crate::execution::qualifying(&source, &pass);
    store_record(&world, &key("alpha", "macos-latest", "L1"), &tree(), &crate::attempt_proofs::with_proofs(&source, vec![(pass, proof)]));
    world.store.insert(&world.keys.blob(&listing_blob().sha256).expect("blob").0, LISTING.as_bytes().to_vec());
    let mut cells = l1_everywhere("alpha");
    cells.extend(l1_everywhere("beta"));
    // A proof is qualified against the plan's environment records.
    let plan = json!({"schema_version": 10, "cells": cells, "environments": crate::execution::environments()});
    let scope = request(vec![alpha(), beta()], plan.to_string().into_bytes());

    let authorized = ready(world.client.authorize_release(&scope)).expect("authorizes");

    assert_eq!(authorized.outcome, AuthorizationOutcome::Authorized(AuthorizationBasis::Fresh), "{authorized:?}");
    let (_, prepared) = manifest(&world, "alpha-v1.0.0").expect("alpha's manifest");
    let citations = ready(manifest_citations(world.store.as_ref(), world.client.context(), &prepared))
        .expect("reads")
        .expect("every pin page verifies");
    let mut expected = vec![sha256(REPORT.as_bytes()), listing_blob().sha256];
    expected.sort();
    assert_eq!(citations.blobs.iter().cloned().collect::<Vec<_>>(), expected, "the proof's member blob is pinned");
}

#[test]
fn a_proven_command_pass_pins_the_blobs_its_attempt_proof_cites() {
    let world = world();
    publish_passes(&world, "alpha");
    let source = command_record(&world, "alpha", "lint", &[], HEAD);
    let id = source.command_groups()[0].observations()[0].id().to_owned();
    let lint = key("alpha", "ubuntu-latest", "lint");
    store_record(&world, &lint, &tree(), &proven(&source, &[id.as_str()]));
    world.store.insert(&world.keys.blob(&listing_blob().sha256).expect("blob").0, LISTING.as_bytes().to_vec());
    let mut cells = l1_everywhere("alpha");
    cells.push(json!({"package": "alpha", "environment": "ubuntu-latest", "gate": "lint", "reusable": false}));

    let report = readiness(&world, &request(vec![alpha()], plan(cells)));

    assert_eq!(state(&report, &lint), ReleaseCellState::Pass, "{report:?}");
    let decided = report.cells.iter().find(|decided| decided.cell == lint).expect("lint");
    let blobs = &decided.evidence.as_ref().expect("evidence").blobs;
    assert_eq!(blobs.len(), 3, "status, completion, and the proof's listing: {blobs:?}");
    assert!(blobs.iter().any(|blob| blob.sha256 == listing_blob().sha256));
}
