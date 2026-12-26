//! L1: retention through the public `certify_retention`, over the
//! conditional in-memory store.
//!
//! Every interleaving is scripted with `MemoryStore` hooks and every
//! passage of time by advancing the injected clock; nothing sleeps. A
//! concurrent writer's or sweep's result is computed on a fork of the store
//! and replayed by the hook at the scripted moment. Each `scenario_*` test
//! is listed in `tests/fixtures/retention/certification-report.json` with
//! the invariants it asserts: no lost indexed append, no erased unresolved
//! failure or dependency, and no pass with missing bytes.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use async_trait::async_trait;
use bytes::Bytes;
use evidence_client::canonical::{load_strict, observation_identity};
use evidence_client::contracts::{
    Attachment, Availability, BatchMember, BlobRef, CellIndex, CellOutcome, CellRecord, CellRecordHeader,
    CollectionGroup, ContentRef, ContextOrigin, ContextOutcome, Document, InventoryEntry, MergedPullRequest, PageRef, Pin, PinPage, PromotedCell,
    PromotionBoundary, PromotionSource, ReferenceKind, ReleaseAuthorizationCheck, ReleaseCandidate, ReleaseManifest, SourceContext, StoredCertificate,
    SweepManifest, SweepPointer, parse_collection,
};
use evidence_client::git_inputs::ObjectId;
use evidence_client::keys::{InputDescriptor, Keys, branch_digest};
use evidence_client::promotion::{PullRequestFacts, PullRequestPage, ReleaseFacts};
use evidence_client::qualification::Plan;
use evidence_client::release::pin_page_key;
use evidence_client::retention::{CertifiedRequest, RETENTION_ROUNDS, RetentionCertificate, RetentionRequest};
use evidence_client::storage::append::{AppendReceipt, BlobSource, append_record};
use evidence_client::{
    CellKey, CellState, Clock, EvidenceClient, EvidenceError, Forge, LocalBytes, RepositoryContext, Scope, Services,
    VerificationRequest, VerificationResult,
};
use serde_json::{Value, json};

use crate::attempt_proofs::{LISTING, listing_blob, proven};
use crate::common::memory::{Fault, MemoryStore, Op};
use crate::common::{Commits, ready};

/// 2026-11-15T00:00:00Z.
const T0: u64 = 1_794_700_800;
const HOUR: u64 = 3600;
const DAY: u64 = 24 * HOUR;

const T1: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const T2: &str = "eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee";

/// Commit `n` of the linear history `c1 <- c2 <- ... <- c9`.
fn commit(n: u8) -> String {
    format!("{n:x}").repeat(40)
}

// --- The world ------------------------------------------------------------

struct TestClock(Mutex<u64>);

impl Clock for TestClock {
    fn now(&self) -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_secs(*self.0.lock().expect("lock"))
    }
}

struct Facts(BTreeMap<u64, PullRequestFacts>);

#[async_trait]
impl Forge for Facts {
    async fn pull_request(&self, number: u64) -> Result<Option<PullRequestFacts>, EvidenceError> {
        Ok(self.0.get(&number).cloned())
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

struct NoLocal;

#[async_trait]
impl LocalBytes for NoLocal {
    async fn read(&self, path: &Path, _: u64) -> Result<Option<Vec<u8>>, EvidenceError> {
        panic!("retention read the local file {}", path.display())
    }
}

struct World {
    store: Arc<MemoryStore>,
    clock: Arc<TestClock>,
    client: EvidenceClient,
    keys: Keys,
}

fn context() -> RepositoryContext {
    RepositoryContext::rusty_biscuit()
}

/// Commits `c1..=c9` in one line, each with tree [`T1`] except those in
/// `on_t2`.
fn history(on_t2: &[u8]) -> Commits {
    let commits = (1..=9u8)
        .map(|n| {
            let tree = if on_t2.contains(&n) { T2 } else { T1 };
            let parents = if n == 1 { Vec::new() } else { vec![commit(n - 1)] };
            (commit(n), (tree.to_owned(), parents))
        })
        .collect();
    Commits(commits)
}

fn world_with(store: MemoryStore, git: Commits, pulls: &[PullRequestFacts]) -> World {
    let store = Arc::new(store);
    let clock = Arc::new(TestClock(Mutex::new(T0)));
    let services = Services {
        store: store.clone(),
        git: Arc::new(git),
        forge: Arc::new(Facts(pulls.iter().map(|facts| (facts.number, facts.clone())).collect())),
        clock: clock.clone(),
        local: Arc::new(NoLocal),
    };
    World { store, clock, client: EvidenceClient::new(context(), services), keys: Keys::new(&context()) }
}

fn world() -> World {
    world_with(MemoryStore::new(), history(&[]), &[])
}

impl World {
    fn at(&self, seconds: u64) {
        *self.clock.0.lock().expect("lock") = seconds;
    }

    fn sweep(&self) -> Result<RetentionCertificate, EvidenceError> {
        ready(self.client.certify_retention(&RetentionRequest::sweep(context())))
    }

    fn sweep_at(&self, seconds: u64) -> RetentionCertificate {
        self.at(seconds);
        self.sweep().expect("the sweep completes")
    }

    fn close(&self, number: u64) -> Result<RetentionCertificate, EvidenceError> {
        ready(self.client.certify_retention(&RetentionRequest::pull_request_closed(context(), number)))
    }

    /// The observation IDs the index at `scope`/`environment`/`tree` names.
    fn indexed(&self, scope: &Scope, environment: &str, tree: &str) -> BTreeSet<String> {
        let record = self.indexed_record(scope, environment, tree);
        record.observation_ids().into_iter().map(str::to_owned).collect()
    }

    fn indexed_record(&self, scope: &Scope, environment: &str, tree: &str) -> CellRecord {
        let index_key = self.keys.cell_index(scope, &cell(environment), &inputs(tree)).expect("index key");
        let index = CellIndex::load(&self.store.bytes(&index_key.0).expect("the index exists")).expect("an index");
        let revision = self.store.bytes(&format!("rb/{}", index.revision)).expect("the revision exists");
        CellRecord::load(&revision).expect("a record")
    }

    fn evaluate(&self, head: &str, environments: &[&str]) -> VerificationResult {
        let cells: Vec<Value> = environments
            .iter()
            .map(|environment| json!({"package": "alpha", "environment": environment, "gate": "L1", "reusable": true}))
            .collect();
        let plan = Plan::from_value(&lossless(&json!({"schema_version": 10, "cells": cells})), "plan.json").expect("a plan");
        let request = VerificationRequest::every_cell(context(), Scope::Main, ObjectId(head.to_owned()), plan)
            .expect("a request");
        ready(self.client.evaluate(&request)).expect("evaluates")
    }

    fn has(&self, key: &str) -> bool {
        self.store.bytes(key).is_some()
    }

    fn blob(&self, run: &str) -> String {
        self.keys.blob(&sha256(report(run).as_bytes())).expect("blob key").0
    }
}

fn state(result: &VerificationResult, environment: &str) -> CellState {
    result
        .decisions
        .iter()
        .find(|decision| decision.cell.environment == environment)
        .unwrap_or_else(|| panic!("no decision for {environment}: {result:?}"))
        .state
}

fn reasons(result: &VerificationResult, environment: &str) -> Vec<String> {
    result
        .decisions
        .iter()
        .find(|decision| decision.cell.environment == environment)
        .map(|decision| decision.reasons.clone())
        .unwrap_or_default()
}

// --- Observations and records ---------------------------------------------

fn lossless(value: &Value) -> evidence_client::canonical::Json {
    load_strict(value.to_string().as_bytes(), usize::MAX).expect("loads")
}

fn sha256(bytes: &[u8]) -> String {
    biscuit_hash::sha256_hash_bytes(bytes)
}

fn cell(environment: &str) -> CellKey {
    CellKey { package: "alpha".into(), environment: environment.into(), gate: "L1".into() }
}

fn inputs(tree: &str) -> InputDescriptor {
    InputDescriptor::Tree(ObjectId(tree.to_owned()))
}

/// The report run `run` produced; no two runs share bytes.
fn report(run: &str) -> String {
    format!("<testsuites tests=\"10\" name=\"{run}\"/>")
}

/// One pre-push observation of `alpha` L1 by run `run`.
fn observation(outcome: &str, run: &str, retry_of: Option<&str>) -> Value {
    let passed = outcome == "pass";
    let mut cell = json!({
        "backends": [], "completion": "complete",
        "counts": {"errored": 0, "failed": if passed { 0 } else { 1 }, "passed": if passed { 9 } else { 8 }, "skipped": 1, "total": 10},
        "duration_s": 35, "exit_code": if passed { 0 } else { 100 }, "gate": "L1",
        "gate_input_identity": "deadbeefcafe", "outcome": outcome, "package": "alpha", "report": "alpha-L1.xml",
    });
    if !passed {
        cell["failed_tests"] = json!(["alpha::tests::broken"]);
    }
    let content = report(run);
    let mut observation = json!({
        "base": "a".repeat(40),
        "cell": cell,
        "completion": "complete",
        "producer": {"host": {"kernel": "Darwin 27.0.0", "os": "MacOS", "report_dir": format!("/evidence/{run}")}, "kind": "hook"},
        "reports": [{"bytes": content.len(), "path": "alpha-L1.xml", "sha256": sha256(content.as_bytes()), "store": "host-dir"}],
        "scope_identity": "0123456789abcdef",
    });
    if let Some(retry_of) = retry_of {
        observation["retry_of"] = json!(retry_of);
    }
    let body = lossless(&observation).as_object().expect("object").clone();
    observation["observation_id"] = observation_identity(&body).into();
    observation
}

fn id_of(observation: &Value) -> String {
    observation["observation_id"].as_str().expect("an id").to_owned()
}

/// One original collection: its bytes and the run of each observation.
struct Collection {
    bytes: Vec<u8>,
    runs: BTreeMap<String, String>,
}

fn collection(environment: &str, head: &str, tree: &str, observations: &[(&Value, &str)]) -> Collection {
    let mut members: Vec<&Value> = observations.iter().map(|(observation, _)| *observation).collect();
    members.sort_by_key(|observation| id_of(observation));
    let bytes = json!({"schema_version": 3, "environment": environment, "head": head, "tree": tree, "observations": members})
        .to_string()
        .into_bytes();
    let runs = observations.iter().map(|(observation, run)| (id_of(observation), (*run).to_owned())).collect();
    Collection { bytes, runs }
}

/// A collection of one observation with no retry link.
fn single(environment: &str, head: &str, tree: &str, outcome: &str, run: &str) -> (Collection, String) {
    let observation = observation(outcome, run, None);
    let id = id_of(&observation);
    (collection(environment, head, tree, &[(&observation, run)]), id)
}

fn record(scope: &Scope, environment: &str, tree: &str, collections: &[&Collection]) -> CellRecord {
    let mut groups = Vec::new();
    let mut attachments = Vec::new();
    for collection in collections {
        let ids: Vec<String> =
            parse_collection(&collection.bytes, 1 << 20).expect("valid").observation_ids().map(str::to_owned).collect();
        let ids: Vec<&str> = ids.iter().map(String::as_str).collect();
        groups.push(CollectionGroup::from_original(&collection.bytes, &ids).expect("a group"));
        for id in ids {
            let content = report(&collection.runs[id]);
            attachments.push(Attachment {
                observation_id: id.to_owned(),
                reference_kind: ReferenceKind::Report,
                original_reference: "alpha-L1.xml".to_owned(),
                original_digest: sha256(content.as_bytes()),
                availability: Availability::Available(BlobRef::of(content.as_bytes())),
            });
        }
    }
    let header = CellRecordHeader {
        repository_id: context().repository_id,
        scope: scope.label(),
        cell: cell(environment),
        inputs: format!("tree-{tree}"),
    };
    CellRecord::new(header, groups, Vec::new(), attachments).expect("a valid record")
}

/// A producer's retained report bytes.
struct Reports(BTreeMap<String, Bytes>);

impl Reports {
    fn of(collections: &[&Collection]) -> Self {
        Self(
            collections
                .iter()
                .flat_map(|collection| collection.runs.values())
                .map(|run| {
                    let content = report(run);
                    (sha256(content.as_bytes()), Bytes::from(content))
                })
                .collect(),
        )
    }
}

#[async_trait]
impl BlobSource for Reports {
    async fn blob(&self, sha256: &str) -> Result<Option<Bytes>, EvidenceError> {
        Ok(self.0.get(sha256).cloned())
    }
}

/// Appends `collections` to the cell record of `environment` at `tree`, as
/// a producer would.
fn append(
    store: &MemoryStore,
    scope: &Scope,
    environment: &str,
    tree: &str,
    collections: &[&Collection],
) -> AppendReceipt {
    let record = record(scope, environment, tree, collections);
    let keys = Keys::new(&context());
    ready(append_record(store, &keys, scope, &inputs(tree), &record, &Reports::of(collections))).expect("appends")
}

/// The objects under `prefix` in `store`, with their bytes.
fn objects_under(store: &MemoryStore, prefix: &str) -> BTreeMap<String, Bytes> {
    store
        .keys()
        .into_iter()
        .filter(|key| key.starts_with(prefix))
        .map(|key| {
            let bytes = store.bytes(&key).expect("present");
            (key, bytes)
        })
        .collect()
}

/// Replays into `objects` everything under `prefixes` that `fork` holds and
/// differs from what `objects` holds, as the concurrent writer left it.
fn replay(objects: &mut crate::common::memory::Objects, fork: &BTreeMap<String, Bytes>) {
    for (key, bytes) in fork {
        if objects.bytes(key).as_ref() != Some(bytes) {
            objects.insert(key, bytes.clone());
        }
    }
}

fn evidence_of(store: &MemoryStore) -> BTreeMap<String, Bytes> {
    let mut objects = objects_under(store, "rb/");
    objects.retain(|key, _| !key.starts_with("rb/maintenance/"));
    objects
}

fn keys_of(entries: &[InventoryEntry]) -> Vec<&str> {
    entries.iter().map(|entry| entry.key.as_str()).collect()
}

/// `macos-latest` at [`T1`]: a pass on `c1` superseded by a pass on `c2`,
/// appended one after the other. Returns the two pass IDs.
fn two_passes(store: &MemoryStore) -> (String, String) {
    let (first, p0) = single("macos-latest", &commit(1), T1, "pass", "run-p0");
    let (second, p1) = single("macos-latest", &commit(2), T1, "pass", "run-p1");
    append(store, &Scope::Main, "macos-latest", T1, &[&first]);
    append(store, &Scope::Main, "macos-latest", T1, &[&second]);
    (p0, p1)
}

// --- Lifecycle ------------------------------------------------------------------

#[test]
fn retention_compaction_writes_a_fresh_key_even_when_the_record_reproduces_earlier_bytes() {
    let world = world();
    let (older, _) = single("macos-latest", &commit(1), T1, "pass", "older");
    let (newer, _) = single("macos-latest", &commit(2), T1, "pass", "newer");
    let early = append(&world.store, &Scope::Main, "macos-latest", T1, &[&newer]);
    let bytes = world.store.bytes(&early.revision.0).expect("original revision");
    append(&world.store, &Scope::Main, "macos-latest", T1, &[&older]);

    let first = world.sweep_at(T0);
    assert_eq!(first.compacted.len(), 1);
    let binding = CellIndex::load(&world.store.bytes(&early.index.0).expect("index")).expect("index binding");
    let fresh = format!("rb/{}", binding.revision);
    assert_ne!(fresh, early.revision.0);
    assert_eq!(world.store.bytes(&fresh), Some(bytes));

    let second = world.sweep_at(T0 + DAY);
    assert!(second.deleted.iter().any(|entry| entry.key == early.revision.0));
    assert!(world.has(&fresh));
    let result = world.evaluate(&commit(2), &["macos-latest"]);
    assert_eq!(state(&result, "macos-latest"), CellState::Accepted);
}

/// Run records, their admitted-commit index, historical anchor
/// certifications, and the plans they cite are never deletion candidates: a
/// sweep that does delete a released revision leaves every one of them.
#[test]
fn a_sweep_that_deletes_keeps_every_run_record_index_entry_certification_and_plan() {
    let world = world();
    let head = ObjectId(commit(4));
    let plan = world.keys.plan(&"d".repeat(64)).expect("plan key").0;
    let mut kept = vec![plan];
    for attempt in [1, 2] {
        for member in evidence_client::keys::RUN_MEMBERS {
            kept.push(world.keys.run_member(900, attempt, member).expect("member key").0);
        }
        for entry in evidence_client::keys::RUN_INDEX_ENTRIES {
            kept.push(world.keys.run_index(&head, 900, attempt, entry).expect("index key").0);
        }
    }
    kept.push(world.keys.anchor_certification("wsl2-ubuntu", &"a".repeat(64), &"d".repeat(64)).expect("certification key").0);
    kept.push(format!("rb/runs/900/1/audit/{}.json", "e".repeat(64)));
    for key in &kept {
        world.store.insert(key, format!("{{\"key\":\"{key}\"}}"));
    }
    let (older, _) = single("macos-latest", &commit(1), T1, "pass", "older");
    let (newer, _) = single("macos-latest", &commit(2), T1, "pass", "newer");
    let early = append(&world.store, &Scope::Main, "macos-latest", T1, &[&newer]);
    append(&world.store, &Scope::Main, "macos-latest", T1, &[&older]);

    world.sweep_at(T0);
    let second = world.sweep_at(T0 + DAY);

    assert!(second.deleted.iter().any(|entry| entry.key == early.revision.0), "the sweep deletes: {second:?}");
    assert!(second.deleted.iter().all(|entry| !entry.key.starts_with("rb/runs/") && !entry.key.starts_with("rb/plans/")));
    for key in &kept {
        assert_eq!(world.store.bytes(key), Some(Bytes::from(format!("{{\"key\":\"{key}\"}}"))), "{key} is kept unchanged");
    }
}

#[test]
fn a_sweep_compacts_superseded_observations_and_keeps_unresolved_failures() {
    let world = world();
    let (p0, p1) = two_passes(&world.store);
    // A failure retried by a pass in the same collection: the pass
    // supersedes it, and keeps it as its retry predecessor.
    let failure = observation("fail", "run-f", None);
    let retry = observation("pass", "run-r", Some(&id_of(&failure)));
    let retried = collection("ubuntu-latest", &commit(3), T1, &[(&failure, "run-f"), (&retry, "run-r")]);
    append(&world.store, &Scope::Main, "ubuntu-latest", T1, &[&retried]);
    // An unresolved failure on a descendant of a pass.
    let (old_pass, _) = single("windows-latest", &commit(2), T1, "pass", "run-w0");
    let (new_failure, f_w) = single("windows-latest", &commit(3), T1, "fail", "run-w1");
    append(&world.store, &Scope::Main, "windows-latest", T1, &[&old_pass]);
    append(&world.store, &Scope::Main, "windows-latest", T1, &[&new_failure]);
    let before = world.indexed(&Scope::Main, "windows-latest", T1);

    let certificate = world.sweep_at(T0);

    assert_eq!(world.indexed(&Scope::Main, "macos-latest", T1), BTreeSet::from([p1.clone()]), "{certificate:?}");
    assert_eq!(
        world.indexed(&Scope::Main, "ubuntu-latest", T1),
        BTreeSet::from([id_of(&failure), id_of(&retry)]),
        "a retained retry keeps its predecessor"
    );
    // The latest pass stays beside the failure that superseded it.
    assert_eq!(world.indexed(&Scope::Main, "windows-latest", T1), before);
    assert!(before.contains(&f_w));
    assert_eq!(keys_of(&certificate.compacted), [world.keys.cell_index(&Scope::Main, &cell("macos-latest"), &inputs(T1)).expect("key").0]);
    assert!(certificate.deleted.is_empty() && certificate.sealed.is_empty());
    assert!(certificate.complete, "{certificate:?}");
    assert!(certificate.cancelled.iter().any(|reason| reason.contains("no complete sweep")), "{certificate:?}");
    assert!(certificate.sweep.is_some());
    assert_eq!(state(&world.evaluate(&commit(2), &["macos-latest"]), "macos-latest"), CellState::Accepted);
    assert!(!world.indexed(&Scope::Main, "macos-latest", T1).contains(&p0));
}

/// A failure of `alpha` L1 by attempt `attempt` of hosted run `run_id`, alone
/// in its collection on `c3`, as hosted ingestion stores each attempt.
fn hosted_failure(run_id: &str, attempt: u64) -> (Collection, String) {
    let run = format!("hosted-{run_id}-{attempt}");
    let mut failure = observation("fail", &run, None);
    let host = failure["producer"]["host"].clone();
    failure["producer"] = json!({"kind": "hosted", "workflow": evidence_client::hosted::WORKFLOW_PATH, "run_id": run_id, "attempt": attempt, "host": host});
    let body = lossless(&failure).as_object().expect("object").without("observation_id");
    failure["observation_id"] = observation_identity(&body).into();
    let id = id_of(&failure);
    (collection("windows-latest", &commit(3), T1, &[(&failure, &run)]), id)
}

#[test]
fn a_sweep_releases_an_earlier_hosted_attempt_only_within_its_own_run() {
    let world = world();
    let (first, f1) = hosted_failure("900", 1);
    let (second, f2) = hosted_failure("900", 2);
    let (other, f3) = hosted_failure("901", 1);
    append(&world.store, &Scope::Main, "windows-latest", T1, &[&first]);
    append(&world.store, &Scope::Main, "windows-latest", T1, &[&second]);
    append(&world.store, &Scope::Main, "windows-latest", T1, &[&other]);

    world.sweep_at(T0);

    // Attempt 2 of run 900 supersedes attempt 1; run 901 is another run,
    // which nothing orders against either.
    assert_eq!(world.indexed(&Scope::Main, "windows-latest", T1), BTreeSet::from([f2, f3]));
    assert!(!world.indexed(&Scope::Main, "windows-latest", T1).contains(&f1));
}

/// The full lifecycle of a released observation: compaction, sealing and
/// revision deletion a day later, grace, and two-sweep blob deletion.
/// Returns the store's listing call count.
fn lifecycle(page_size: Option<usize>) -> usize {
    let store = match page_size {
        Some(size) => MemoryStore::new().with_page_size(size),
        None => MemoryStore::new(),
    };
    let world = world_with(store, history(&[]), &[]);
    let (_, p1) = two_passes(&world.store);
    let previous = objects_under(&world.store, "rb/revisions/");
    let revisions: Vec<String> = previous.keys().cloned().collect();
    assert_eq!(revisions.len(), 2, "each append wrote a revision");

    // Day 0: compaction leaves both earlier revisions unindexed.
    let first = world.sweep_at(T0);
    assert_eq!(first.compacted.len(), 1);
    assert!(revisions.iter().all(|key| world.has(key)), "nothing is deleted by a first sweep");
    let index = world.keys.cell_index(&Scope::Main, &cell("macos-latest"), &inputs(T1)).expect("index");
    let compacted = CellIndex::load(&world.store.bytes(&index.0).expect("indexed")).expect("index binding");
    assert_eq!(compacted.schema_version(), 2);
    let compacted_key = format!("rb/{}", compacted.revision);
    assert!(!previous.contains_key(&compacted_key));

    // An hour later: too soon to compare against.
    let soon = world.sweep_at(T0 + HOUR);
    assert!(soon.deleted.is_empty() && soon.sweep.is_none(), "{soon:?}");
    assert!(soon.cancelled.iter().any(|reason| reason.contains("less than 24 hours")), "{soon:?}");

    // Day 1: both released revisions are sealed, then deleted; the released
    // pass's report survives in the grace copies' references.
    let day1 = world.sweep_at(T0 + DAY);
    assert!(day1.cancelled.is_empty(), "{day1:?}");
    let mut deleted: Vec<&str> = keys_of(&day1.deleted);
    deleted.sort_unstable();
    assert_eq!(deleted, revisions.iter().map(String::as_str).collect::<Vec<_>>());
    assert_eq!(day1.sealed.len(), 2);
    for (sealed, original) in day1.sealed.iter().zip(&revisions) {
        let digest = sha256(&previous[original]);
        let expected = original.strip_suffix(".json").expect("revision suffix")
            .replacen("rb/", "rb/superseded/2026-11-16/", 1);
        assert_eq!(sealed.key, format!("{expected}/{digest}.json"));
        assert!(world.has(&sealed.key) && !world.has(original));
    }
    assert!(world.has(&world.blob("run-p0")));
    assert!(world.has(&compacted_key), "the live attempt survives pruning");

    // Fifteen days later the grace copies are prune-eligible: the report is
    // unreferenced for the first time, and kept.
    let day16 = world.sweep_at(T0 + 16 * DAY);
    assert!(day16.deleted.is_empty(), "{day16:?}");
    assert!(world.has(&world.blob("run-p0")));

    // A day after that it is unreferenced in both sweeps, and goes.
    let day17 = world.sweep_at(T0 + 17 * DAY);
    assert_eq!(keys_of(&day17.deleted), [world.blob("run-p0")]);
    assert!(!world.has(&world.blob("run-p0")) && world.has(&world.blob("run-p1")));
    assert_eq!(world.indexed(&Scope::Main, "macos-latest", T1), BTreeSet::from([p1]));
    assert_eq!(state(&world.evaluate(&commit(2), &["macos-latest"]), "macos-latest"), CellState::Accepted);
    world.store.count(Op::List)
}

#[test]
fn two_complete_sweeps_a_day_apart_seal_then_delete_and_blobs_need_two_more() {
    lifecycle(None);
}

#[test]
fn paged_listings_are_consumed_to_their_last_page() {
    let unpaged = lifecycle(None);
    for size in [1, 2] {
        let paged = lifecycle(Some(size));
        assert!(paged > unpaged, "page size {size}: {paged} listing calls, unpaged {unpaged}");
    }
}

#[test]
fn a_second_sweep_within_a_day_deletes_nothing() {
    let world = world();
    two_passes(&world.store);
    world.sweep_at(T0);
    let revisions = objects_under(&world.store, "rb/revisions/");
    let early = world.sweep_at(T0 + DAY - 1);
    assert!(early.deleted.is_empty() && early.sealed.is_empty() && early.sweep.is_none(), "{early:?}");
    assert_eq!(objects_under(&world.store, "rb/revisions/"), revisions);
    let on_time = world.sweep_at(T0 + DAY);
    assert_eq!(on_time.deleted.len(), 2, "{on_time:?}");
}

#[test]
fn an_erroring_or_truncated_listing_cancels_everything() {
    for (prefix, error) in [
        ("rb/blobs/", EvidenceError::Unavailable("listing failed".to_owned())),
        ("rb/releases/", EvidenceError::Malformed { key: "rb/releases/".to_owned(), reason: "a truncated page without a continuation".to_owned() }),
        ("rb/revisions/", EvidenceError::Unauthorized("rb/revisions/".to_owned())),
    ] {
        let world = world();
        two_passes(&world.store);
        world.sweep_at(T0);
        // A later pass the sweep would compact the record to.
        let (later, _) = single("macos-latest", &commit(3), T1, "pass", "run-p2");
        append(&world.store, &Scope::Main, "macos-latest", T1, &[&later]);
        let before = evidence_of(&world.store);
        world.at(T0 + DAY);
        let message = error.to_string();
        let mut error = Some(error);
        world.store.hook(Op::List, prefix, 1, move |_| error.take().map(Fault::Fail));
        let refused = world.sweep().expect_err("a listing that cannot be completed fails the sweep");
        assert_eq!(refused.to_string(), message);
        assert_eq!(evidence_of(&world.store), before, "{prefix}: nothing was compacted, sealed, or deleted");
        assert_eq!(world.store.count(Op::Delete), 0);
    }
}

#[test]
fn an_unreadable_record_or_unknown_pinned_document_cancels_deletion() {
    for (key, bytes) in [
        (format!("rb/revisions/main/alpha/macos-latest/L1/tree-{T1}/{}.json", sha256(b"{}")), b"{}".to_vec()),
        (format!("rb/promotions/{}.json", commit(2)), b"{}".to_vec()),
        ("rb/legacy/macos-latest/x.json".to_owned(), b"{}".to_vec()),
        ("rb/releases/v1.json".to_owned(), b"{}".to_vec()),
        ("rb/main/alpha/stray.txt".to_owned(), b"x".to_vec()),
    ] {
        let world = world();
        two_passes(&world.store);
        world.sweep_at(T0);
        world.store.insert(&key, bytes);
        let revisions = objects_under(&world.store, "rb/revisions/");
        let certificate = world.sweep_at(T0 + DAY);
        assert!(!certificate.complete, "{key}: {certificate:?}");
        assert!(certificate.cancelled.iter().any(|reason| reason.contains(key.as_str())), "{key}: {certificate:?}");
        assert!(certificate.deleted.is_empty() && certificate.sealed.is_empty() && certificate.sweep.is_none());
        assert_eq!(objects_under(&world.store, "rb/revisions/"), revisions, "{key}");
    }
}

#[test]
fn a_stale_certificate_is_recalculated_and_endless_change_is_unavailable() {
    let world = world();
    two_passes(&world.store);
    world.sweep_at(T0);
    let index = world.keys.cell_index(&Scope::Main, &cell("macos-latest"), &inputs(T1)).expect("key").0;
    // Every recheck finds the index rewritten (same bytes, a new version).
    world.store.hook(Op::Head, &index, u32::MAX, {
        let index = index.clone();
        move |objects| {
            let bytes = objects.bytes(&index).expect("index");
            objects.insert(&index, bytes);
            None
        }
    });
    world.at(T0 + DAY);
    let error = world.sweep().expect_err("never stable");
    assert!(matches!(error, EvidenceError::Unavailable(_)), "{error:?}");
    assert!(error.to_string().contains(&RETENTION_ROUNDS.to_string()));
    assert_eq!(world.store.count(Op::Delete), 0);
}

#[test]
fn retention_rechecks_the_index_immediately_before_pruning_a_revision() {
    let world = world();
    two_passes(&world.store);
    world.sweep_at(T0);
    let index = world.keys.cell_index(&Scope::Main, &cell("macos-latest"), &inputs(T1)).expect("index").0;
    let mut checks = 0;
    world.store.hook(Op::Head, &index, 2, {
        let index = index.clone();
        move |objects| {
            checks += 1;
            if checks == 2 {
                let bytes = objects.bytes(&index).expect("index");
                objects.insert(&index, bytes);
            }
            None
        }
    });
    let sweep = world.sweep_at(T0 + DAY);
    assert!(sweep.deleted.is_empty());
    assert!(sweep.sweep.is_none(), "a raced sweep cannot become the next baseline");
    assert_eq!(state(&world.evaluate(&commit(2), &["macos-latest"]), "macos-latest"), CellState::Accepted);
}

#[test]
fn the_stored_certificate_manifest_and_pointer_name_each_other() {
    let world = world();
    two_passes(&world.store);
    world.sweep_at(T0);
    let certificate = world.sweep_at(T0 + DAY);

    let stored = StoredCertificate::load(&world.store.bytes(&certificate.key.0).expect("stored")).expect("valid");
    assert_eq!(certificate.key.0, format!("rb/maintenance/certificates/{}.json", sha256(&world.store.bytes(&certificate.key.0).expect("bytes"))));
    assert_eq!(stored.request, CertifiedRequest::Sweep);
    assert_eq!((stored.time, stored.rounds, stored.complete), (T0 + DAY, 1, true));
    let pages = |references: &[PageRef]| -> Vec<InventoryEntry> {
        references
            .iter()
            .flat_map(|reference| {
                let key = world.keys.inventory_page(&reference.sha256).expect("page key");
                reference.verify(&world.store.bytes(&key.0).expect("page")).expect("verifies").entries().to_vec()
            })
            .collect()
    };
    assert_eq!(pages(&stored.consulted), certificate.consulted);
    assert_eq!(pages(&stored.preserved), certificate.preserved);
    assert_eq!(pages(&stored.deleted), certificate.deleted);
    assert_eq!(pages(&stored.sealed), certificate.sealed);
    assert!(certificate.consulted.iter().any(|entry| entry.key == "rb/maintenance/sweeps/latest.json"));

    let pointer = SweepPointer::load(&world.store.bytes("rb/maintenance/sweeps/latest.json").expect("pointer")).expect("valid");
    let sweep = certificate.sweep.expect("a sweep");
    assert_eq!(sweep.0, format!("rb/maintenance/sweeps/{}.json", pointer.sweep));
    let manifest: SweepManifest = pointer.verify(&world.store.bytes(&sweep.0).expect("manifest")).expect("verifies");
    assert_eq!(certificate.key.0, format!("rb/maintenance/certificates/{}.json", manifest.certificate));
    assert!(manifest.previous.is_some() && manifest.unindexed.is_empty(), "{manifest:?}");
}

#[test]
fn retention_v1_sweep_is_readable_but_requires_two_fresh_observations() {
    let world = world();
    let stray = world.blob("historical-orphan");
    world.store.insert(&stray, report("historical-orphan"));
    let first = world.sweep_at(T0).sweep.expect("first sweep");
    let bytes = world.store.bytes(&first.0).expect("manifest");
    // The written manifest is version 3; version 1 had no `plans`.
    let historic = String::from_utf8(bytes.to_vec()).expect("UTF-8")
        .replace("\"plans\":{\"superseded\":[],\"unreferenced\":[]},", "")
        .replace("\"schema_version\":3", "\"schema_version\":1");
    let digest = sha256(historic.as_bytes());
    world.store.insert(&world.keys.sweep(&digest).expect("sweep key").0, historic.clone());
    let pointer_key = world.keys.sweep_pointer().expect("pointer key");
    world.store.insert(&pointer_key.0, json!({
        "kind": "sweep_pointer", "schema_version": 1, "sweep": digest, "bytes": historic.len(), "time": T0,
    }).to_string());
    let stored = SweepManifest::load(historic.as_bytes()).expect("historical manifest");
    assert_eq!(stored.to_canonical().expect("round trip"), historic);

    let fresh = world.sweep_at(T0 + DAY);
    assert!(fresh.complete && fresh.sweep.is_some());
    assert!(fresh.deleted.is_empty());
    assert!(world.has(&stray));
    let pointer = SweepPointer::load(&world.store.bytes(&pointer_key.0).expect("current")).expect("pointer");
    assert_eq!(pointer.schema_version(), 2);
    let next = world.sweep_at(T0 + 2 * DAY);
    assert_eq!(keys_of(&next.deleted), [stray.as_str()]);
}

#[test]
fn retention_preserves_a_valid_legacy_receipt_while_pruning_uncited_blobs() {
    let world = world();
    let receipt = world.keys.legacy("macos-latest", &ObjectId(T1.to_owned())).expect("legacy key");
    world.store.insert(&receipt.0, json!({
        "schema_version": 1, "environment": "macos-latest", "head": commit(1), "tree": T1,
    }).to_string());
    let stray = world.blob("stray");
    world.store.insert(&stray, report("stray"));
    world.sweep_at(T0);
    let sweep = world.sweep_at(T0 + DAY);
    assert!(sweep.complete);
    assert_eq!(keys_of(&sweep.deleted), [stray.as_str()]);
    assert!(world.has(&receipt.0));
}

// --- Pull-request cleanup ---------------------------------------------------------

fn pull_request(number: u64, merged: bool) -> PullRequestFacts {
    PullRequestFacts {
        number,
        head_repository_id: context().repository_id,
        head_ref: "refs/heads/feature".to_owned(),
        head_sha: ObjectId(commit(3)),
        merge_commit: merged.then(|| ObjectId(commit(4))),
    }
}

/// PR 7's evidence: a macOS failure resolved by a later pass, an unresolved
/// Ubuntu failure, and a branch-prefix pass. Returns the Ubuntu failure's ID.
fn pull_request_evidence(store: &MemoryStore) -> String {
    let scope = Scope::PullRequest(7);
    let (failure, _) = single("macos-latest", &commit(1), T1, "fail", "pr-f1");
    let (pass, _) = single("macos-latest", &commit(2), T1, "pass", "pr-p2");
    append(store, &scope, "macos-latest", T1, &[&failure]);
    append(store, &scope, "macos-latest", T1, &[&pass]);
    let (unresolved, id) = single("ubuntu-latest", &commit(2), T1, "fail", "pr-f3");
    append(store, &scope, "ubuntu-latest", T1, &[&unresolved]);
    let branch = Scope::Branch { digest: branch_digest(context().repository_id, "feature") };
    let (early, _) = single("macos-latest", &commit(1), T1, "pass", "br-p1");
    append(store, &branch, "macos-latest", T1, &[&early]);
    id
}

#[test]
fn closing_an_unmerged_pull_request_keeps_only_its_unresolved_failures() {
    let world = world_with(MemoryStore::new(), history(&[]), &[pull_request(7, false)]);
    let unresolved = pull_request_evidence(&world.store);
    let main_before = objects_under(&world.store, "rb/main/");

    let certificate = world.close(7).expect("cleans");

    assert_eq!(certificate.request, CertifiedRequest::PullRequestClosed { number: 7, merged: false });
    let scope = Scope::PullRequest(7);
    assert!(world.indexed(&scope, "macos-latest", T1).is_empty(), "resolved history is disposable");
    assert_eq!(world.indexed(&scope, "ubuntu-latest", T1), BTreeSet::from([unresolved]));
    let branch = Scope::Branch { digest: branch_digest(context().repository_id, "feature") };
    assert!(world.indexed(&branch, "macos-latest", T1).is_empty());
    assert_eq!(certificate.compacted.len(), 2, "{certificate:?}");
    // Indexes stay as stable entry points; nothing outside the PR changes.
    assert!(world.has(&world.keys.cell_index(&scope, &cell("macos-latest"), &inputs(T1)).expect("key").0));
    assert_eq!(objects_under(&world.store, "rb/main/"), main_before);
    assert!(certificate.deleted.is_empty() && certificate.sweep.is_none());
}

#[test]
fn a_merged_pull_request_is_cleaned_only_once_a_completed_boundary_covers_it() {
    let world = world_with(MemoryStore::new(), history(&[]), &[pull_request(7, true)]);
    pull_request_evidence(&world.store);
    let (other, other_bytes) = boundary(5, &[6, 8]);
    world.store.insert(&other, other_bytes);
    let before = evidence_of(&world.store);

    let certificate = world.close(7).expect("answers");

    assert_eq!(certificate.request, CertifiedRequest::PullRequestClosed { number: 7, merged: true });
    assert!(!certificate.complete && certificate.cancelled[0].contains("promotion"), "{certificate:?}");
    assert!(certificate.consulted.is_empty() && certificate.compacted.is_empty());
    assert_eq!(evidence_of(&world.store), before);

    // A boundary that does not validate is no acknowledgment, and no error.
    let damaged = world.keys.promotion(&ObjectId(commit(6))).expect("key").0;
    world.store.insert(&damaged, b"{}".to_vec());
    let unreadable = world.close(7).expect("answers");
    assert!(unreadable.cancelled[0].contains(&damaged), "{unreadable:?}");
    world.store.with(|objects| objects.remove(&damaged));
    assert_eq!(evidence_of(&world.store), before);

    let (covering, covering_bytes) = boundary(6, &[7]);
    world.store.insert(&covering, covering_bytes);
    let acknowledged = world.close(7).expect("cleans");
    assert_eq!(acknowledged.compacted.len(), 2, "{acknowledged:?}");
}

#[test]
fn closing_a_pull_request_the_forge_does_not_know_is_invalid() {
    let world = world();
    let error = world.close(9).expect_err("unknown");
    assert!(matches!(error, EvidenceError::InvalidInput(_)), "{error:?}");
    let other = RetentionRequest::sweep(RepositoryContext { repository_id: 1, ..context() });
    assert!(matches!(ready(world.client.certify_retention(&other)), Err(EvidenceError::InvalidInput(_))));
}

// --- Release and promotion documents -----------------------------------------------

/// A completed promotion boundary at `c<head>` covering the merged pull
/// requests `numbers`: its key and bytes.
fn boundary(head: u8, numbers: &[u64]) -> (String, Vec<u8>) {
    let boundary = PromotionBoundary {
        repository_id: context().repository_id,
        head: commit(head),
        previous: None,
        plan_sha256: "e".repeat(64),
        pull_requests: numbers
            .iter()
            .map(|&number| MergedPullRequest {
                number,
                head_repository_id: context().repository_id,
                head_ref: format!("refs/heads/feature-{number}"),
                head_sha: commit(3),
                merge_commit: commit(head),
            })
            .collect(),
        cells: vec![PromotedCell { cell: cell("macos-latest"), outcome: CellOutcome::Missing }],
        sources: Vec::new(),
    };
    let key = Keys::new(&context()).promotion(&ObjectId(commit(head))).expect("key").0;
    (key, boundary.to_canonical().expect("a valid boundary").into_bytes())
}

/// What [`release`] stored.
struct Released {
    manifest: String,
    pin_page: String,
    snapshot: String,
    /// Cited by the snapshot's record and its pin.
    report: String,
    /// Cited by the pin alone, as a proof blob is.
    proof: String,
}

/// A prepared release `alpha-v1.0.0` pinning an Ubuntu pass by run `run`:
/// its blobs, record snapshot, pin page, and manifest. No index cites any
/// of it.
fn release(world: &World, run: &str) -> Released {
    let tag = "alpha-v1.0.0";
    let (pass, observation) = single("ubuntu-latest", &commit(2), T1, "pass", run);
    let report_bytes = report(run);
    let proof_bytes = format!("proof of {run}");
    let report_key = world.blob(run);
    let proof_key = world.keys.blob(&sha256(proof_bytes.as_bytes())).expect("blob key").0;
    world.store.insert(&report_key, report_bytes.clone());
    world.store.insert(&proof_key, proof_bytes.clone());

    let snapshot = record(&Scope::Main, "ubuntu-latest", T1, &[&pass]).to_canonical().expect("canonical");
    let snapshot_key = world
        .keys
        .release_record(tag, &cell("ubuntu-latest"), &inputs(T1), &sha256(snapshot.as_bytes()))
        .expect("key")
        .0;
    world.store.insert(&snapshot_key, snapshot.clone());
    let mut blobs = vec![ContentRef::of(report_bytes.as_bytes()), ContentRef::of(proof_bytes.as_bytes())];
    blobs.sort_by(|left, right| left.sha256.cmp(&right.sha256));
    let pin = Pin {
        revision: None,
        cell: cell("ubuntu-latest"),
        observation,
        index: world.keys.cell_index(&Scope::Main, &cell("ubuntu-latest"), &inputs(T1)).expect("key").0,
        index_etag: "\"1\"".to_owned(),
        snapshot: snapshot_key.clone(),
        record: ContentRef::of(snapshot.as_bytes()),
        blobs,
    };
    let page = PinPage::new(vec![pin]).expect("a page");
    let reference = page.reference().expect("reference");
    let pin_page = pin_page_key(&context(), tag, &reference.sha256).expect("key").0;
    world.store.insert(&pin_page, page.to_canonical().expect("canonical"));

    let manifest = ReleaseManifest {
        approval: None,
        repository_id: context().repository_id,
        head: commit(2),
        tree: T1.to_owned(),
        batch: vec![BatchMember { candidate: ReleaseCandidate::new("alpha", "1.0.0", None), previous_target: None }],
        lead_tag: tag.to_owned(),
        plan: ContentRef::of(b"{}"),
        policy_digest: "f".repeat(64),
        required_cells: 1,
        pins: vec![reference],
        consulted: Vec::new(),
        authorization: ReleaseAuthorizationCheck { main_head: commit(2), time: T0, rounds: 1 },
    };
    let manifest_key = world.keys.release(tag).expect("key").0;
    world.store.insert(&manifest_key, manifest.to_canonical().expect("a valid manifest"));
    Released { manifest: manifest_key, pin_page, snapshot: snapshot_key, report: report_key, proof: proof_key }
}

#[test]
fn retention_holds_the_exact_revision_and_blobs_cited_by_a_promotion() {
    let world = world();
    let scope = Scope::PullRequest(7);
    let (older, _) = single("macos-latest", &commit(1), T1, "pass", "promoted");
    let (newer, _) = single("macos-latest", &commit(2), T1, "pass", "newer");
    let prior = append(&world.store, &scope, "macos-latest", T1, &[&older]);
    let bytes = world.store.bytes(&prior.revision.0).expect("revision");
    let record = CellRecord::load(&bytes).expect("record");
    let origin = record.groups()[0].collection_id().to_owned();
    let (key, boundary) = boundary(5, &[7]);
    let mut boundary = PromotionBoundary::load(&boundary).expect("boundary");
    boundary.cells[0].outcome = CellOutcome::Promoted;
    boundary.sources.push(PromotionSource {
        pull_request: 7,
        scope: scope.label(),
        cell: cell("macos-latest"),
        inputs: format!("tree-{T1}"),
        index: prior.index.0.strip_prefix("rb/").expect("repository").to_owned(),
        etag: prior.etag.0,
        revision: prior.revision.0.strip_prefix("rb/").expect("repository").to_owned(),
        sha256: sha256(&bytes),
        contexts: vec![SourceContext {
            origin: ContextOrigin::Collection(origin),
            environment: "macos-latest".to_owned(),
            head: commit(1),
            tree: T1.to_owned(),
            outcome: ContextOutcome::Promoted,
        }],
    });
    world.store.insert(&key, boundary.to_canonical().expect("completed promotion"));
    append(&world.store, &scope, "macos-latest", T1, &[&newer]);

    world.sweep_at(T0);
    let next = world.sweep_at(T0 + DAY);
    assert!(next.complete, "{next:?}");
    assert_eq!(world.store.bytes(&prior.revision.0), Some(bytes));
    assert!(world.has(&world.blob("promoted")));
    assert!(next.preserved.iter().any(|entry| entry.key == prior.revision.0));
}

#[test]
fn a_valid_promotion_boundary_and_release_manifest_do_not_cancel_deletion() {
    let world = world();
    two_passes(&world.store);
    world.sweep_at(T0);
    let (key, bytes) = boundary(5, &[7]);
    world.store.insert(&key, bytes);
    release(&world, "run-x");

    let certificate = world.sweep_at(T0 + DAY);

    assert!(certificate.complete && certificate.cancelled.is_empty(), "{certificate:?}");
    assert_eq!(certificate.deleted.len(), 2, "the superseded revision and its blob go: {certificate:?}");
}

#[test]
fn scenario_release_manifest_citations_survive_sweeps() {
    let world = world();
    let released = release(&world, "run-x");
    let stray = world.blob("run-z");
    world.store.insert(&stray, report("run-z"));

    world.sweep_at(T0);
    let certificate = world.sweep_at(T0 + DAY);
    world.sweep_at(T0 + 2 * DAY);

    assert!(certificate.complete && certificate.cancelled.is_empty(), "{certificate:?}");
    assert_eq!(keys_of(&certificate.deleted), [stray.as_str()], "only the uncited blob goes");
    for key in [&released.manifest, &released.pin_page, &released.snapshot, &released.report, &released.proof] {
        assert!(world.has(key), "{key} is cited by a release and kept");
    }
    for key in [&released.snapshot, &released.report, &released.proof] {
        assert!(certificate.preserved.iter().any(|entry| entry.key == **key), "{key}: {certificate:?}");
    }
}

#[test]
fn an_invalid_release_manifest_or_promotion_boundary_cancels_deletion() {
    fn foreign(key: &str, bytes: &[u8]) -> Vec<u8> {
        let text = String::from_utf8(bytes.to_vec()).expect("utf-8");
        let own = format!("\"repository_id\":{}", context().repository_id);
        let replaced = text.replace(&own, "\"repository_id\":42");
        assert_ne!(replaced, text, "{key} names its repository");
        replaced.into_bytes()
    }
    /// Stores one damaged document in a world and returns its key.
    type Damage = fn(&World) -> String;
    let cases: [(&str, Damage); 6] = [
        ("another repository's boundary", |world: &World| {
            let (key, bytes) = boundary(5, &[7]);
            world.store.insert(&key, foreign(&key, &bytes));
            key
        }),
        ("a boundary under another head's key", |world: &World| {
            let (_, bytes) = boundary(5, &[7]);
            let key = world.keys.promotion(&ObjectId(commit(6))).expect("key").0;
            world.store.insert(&key, bytes);
            key
        }),
        ("another repository's manifest", |world: &World| {
            let released = release(world, "run-x");
            let bytes = world.store.bytes(&released.manifest).expect("manifest");
            world.store.insert(&released.manifest, foreign(&released.manifest, &bytes));
            released.manifest
        }),
        ("a manifest whose pin page is gone", |world: &World| {
            let released = release(world, "run-x");
            world.store.with(|objects| objects.remove(&released.pin_page));
            released.pin_page
        }),
        ("a manifest whose snapshot is gone", |world: &World| {
            let released = release(world, "run-x");
            world.store.with(|objects| objects.remove(&released.snapshot));
            released.snapshot
        }),
        ("a snapshot whose bytes are not its key's", |world: &World| {
            let released = release(world, "run-x");
            let moved = format!("{}/{}.json", released.snapshot.rsplit_once('/').expect("a digest").0, "0".repeat(64));
            let bytes = world.store.bytes(&released.snapshot).expect("snapshot");
            world.store.insert(&moved, bytes);
            moved
        }),
    ];
    for (case, damage) in cases {
        let world = world();
        two_passes(&world.store);
        world.sweep_at(T0);
        let key = damage(&world);
        let revisions = objects_under(&world.store, "rb/revisions/");
        let certificate = world.sweep_at(T0 + DAY);
        assert!(!certificate.complete, "{case}: {certificate:?}");
        assert!(certificate.cancelled.iter().any(|reason| reason.contains(key.as_str())), "{case}: {certificate:?}");
        assert!(certificate.deleted.is_empty() && certificate.sweep.is_none(), "{case}");
        assert_eq!(objects_under(&world.store, "rb/revisions/"), revisions, "{case}");
    }
}

// --- Scripted interleavings ------------------------------------------------------

#[test]
fn scenario_append_loses_cas_to_compaction() {
    let world = world();
    let (p0, p1) = two_passes(&world.store);
    let index = world.keys.cell_index(&Scope::Main, &cell("macos-latest"), &inputs(T1)).expect("key").0;
    // What the sweep's compaction writes, computed on a fork.
    let fork = world_with(world.store.fork(), history(&[]), &[]);
    fork.sweep_at(T0);
    let compaction: BTreeMap<String, Bytes> = objects_under(&fork.store, "rb/")
        .into_iter()
        .filter(|(key, _)| *key == index || key.starts_with("rb/revisions/"))
        .collect();

    // The compaction lands between the producer's read and its index write.
    world.store.hook(Op::PutMatch, &index, 1, move |objects| {
        replay(objects, &compaction);
        None
    });
    let (late, f3) = single("macos-latest", &commit(3), T1, "fail", "run-f3");
    let receipt = append(&world.store, &Scope::Main, "macos-latest", T1, &[&late]);

    assert_eq!(receipt.rounds, 2, "the append lost one index race and merged again");
    assert_eq!(world.indexed(&Scope::Main, "macos-latest", T1), BTreeSet::from([p1, f3.clone()]), "no lost indexed append");
    assert!(!world.indexed(&Scope::Main, "macos-latest", T1).contains(&p0));
    let result = world.evaluate(&commit(3), &["macos-latest"]);
    assert_eq!(state(&result, "macos-latest"), CellState::Rejected, "{result:?}");

    // The next sweep keeps the failure it never classified away.
    world.sweep_at(T0 + HOUR);
    assert!(world.indexed(&Scope::Main, "macos-latest", T1).contains(&f3));
}

#[test]
fn scenario_compaction_loses_cas_to_append() {
    let world = world();
    let (p0, p1) = two_passes(&world.store);
    let index = world.keys.cell_index(&Scope::Main, &cell("macos-latest"), &inputs(T1)).expect("key").0;
    // A producer's append, computed on a fork.
    let fork = world.store.fork();
    let (late, f3) = single("macos-latest", &commit(3), T1, "fail", "run-f3");
    append(&fork, &Scope::Main, "macos-latest", T1, &[&late]);
    let appended = objects_under(&fork, "rb/");

    // The append lands between the sweep's read and its index write.
    world.store.hook(Op::PutMatch, &index, 1, move |objects| {
        replay(objects, &appended);
        None
    });
    let index_writes = || world.store.calls().iter().filter(|(op, key)| *op == Op::PutMatch && *key == index).count();
    let before = index_writes();
    let certificate = world.sweep_at(T0);

    assert_eq!(world.indexed(&Scope::Main, "macos-latest", T1), BTreeSet::from([p1, f3]), "no lost indexed append");
    assert!(!world.indexed(&Scope::Main, "macos-latest", T1).contains(&p0));
    assert_eq!(certificate.compacted.len(), 1, "{certificate:?}");
    assert_eq!(index_writes() - before, 2, "one lost race, then the compaction over the merged record");
    let result = world.evaluate(&commit(3), &["macos-latest"]);
    assert_eq!(state(&result, "macos-latest"), CellState::Rejected, "{result:?}");
}

#[test]
fn scenario_cleanup_encounters_unindexed_new_revision() {
    let world = world();
    two_passes(&world.store);
    // A producer that wrote its blobs and revision and crashed before its
    // index write: the revision holds a failure no index names.
    let fork = world.store.fork();
    let (crashed, f3) = single("macos-latest", &commit(3), T1, "fail", "run-f3");
    append(&fork, &Scope::Main, "macos-latest", T1, &[&crashed]);
    let mut orphan: BTreeMap<String, Bytes> = objects_under(&fork, "rb/revisions/");
    orphan.retain(|key, _| world.store.bytes(key).is_none());
    orphan.extend(objects_under(&fork, "rb/blobs/"));
    let orphan_key = orphan.keys().find(|key| key.starts_with("rb/revisions/")).expect("the orphan").clone();
    world.store.with(|objects| replay(objects, &orphan));

    let first = world.sweep_at(T0);
    assert!(world.has(&orphan_key), "a first sighting is never a deletion: {first:?}");

    // A revision uploaded after that sweep is new to the next one, so it is
    // not a candidate even though everything in it is released.
    let (stale, _) = single("macos-latest", &commit(1), T1, "pass", "run-p0b");
    let fresh = record(&Scope::Main, "macos-latest", T1, &[&stale]);
    let text = fresh.to_canonical().expect("canonical");
    let fresh_key = world.keys.revision(&Scope::Main, &cell("macos-latest"), &inputs(T1), &sha256(text.as_bytes())).expect("key").0;
    world.store.insert(&fresh_key, text);
    world.store.insert(&world.blob("run-p0b"), report("run-p0b"));
    let day1 = world.sweep_at(T0 + DAY);

    assert!(world.has(&orphan_key), "an unindexed revision holding an unresolved failure is kept: {day1:?}");
    assert!(world.has(&world.blob("run-f3")), "and so is every blob it cites");
    assert!(world.has(&fresh_key), "a newly uploaded, unclassified revision is not a candidate: {day1:?}");
    assert!(day1.preserved.iter().any(|entry| entry.key == orphan_key));
    assert_eq!(day1.deleted.len(), 2, "only the revisions the first sweep found released go: {day1:?}");
    assert!(!world.indexed(&Scope::Main, "macos-latest", T1).contains(&f3), "the failure was never indexed");
}

#[test]
fn scenario_producer_restores_deleted_blob() {
    let world = world();
    let cited = world.blob("run-x");
    world.store.insert(&cited, report("run-x"));
    world.sweep_at(T0);
    // The day-1 sweep lists before the producer writes, so it deletes the
    // blob the producer is about to cite: shown on a fork of this store.
    let fork = world_with(world.store.fork(), history(&[]), &[]);
    let decided = fork.sweep_at(T0 + DAY);
    assert_eq!(keys_of(&decided.deleted), [cited.as_str()], "{decided:?}");

    // That delete lands after the producer's index write and before its
    // post-write check, which finds the blob gone and uploads it again.
    world.store.hook(Op::Head, &cited, 1, {
        let cited = cited.clone();
        move |objects| {
            objects.remove(&cited);
            None
        }
    });
    let (pass, _) = single("ubuntu-latest", &commit(1), T1, "pass", "run-x");
    let receipt = append(&world.store, &Scope::Main, "ubuntu-latest", T1, &[&pass]);
    assert_eq!(receipt.restored, [sha256(report("run-x").as_bytes())]);
    assert!(world.has(&cited));
    let result = world.evaluate(&commit(1), &["ubuntu-latest"]);
    assert_eq!(state(&result, "ubuntu-latest"), CellState::Accepted, "{result:?}");

    // Referenced again, the blob survives every later sweep.
    world.sweep_at(T0 + 2 * DAY);
    world.sweep_at(T0 + 3 * DAY);
    assert!(world.has(&cited));
}

#[test]
fn scenario_producer_crashes_before_restore() {
    let (world, cited) = race_a_writer_against_blob_deletion();
    assert!(!world.has(&cited));
    let result = world.evaluate(&commit(1), &["ubuntu-latest", "macos-latest"]);
    assert_ne!(state(&result, "ubuntu-latest"), CellState::Accepted, "no pass with missing bytes: {result:?}");
    assert_eq!(state(&result, "macos-latest"), CellState::Rejected, "{result:?}");
    assert!(
        reasons(&result, "macos-latest").iter().any(|reason| reason.starts_with("failed-cell")),
        "the failure's metadata stays visible: {result:?}"
    );

    // Later sweeps keep both observations: the pass is unproved, not superseded.
    let pass_ids = world.indexed(&Scope::Main, "ubuntu-latest", T1);
    let failure_ids = world.indexed(&Scope::Main, "macos-latest", T1);
    world.sweep_at(T0 + 2 * DAY);
    world.sweep_at(T0 + 3 * DAY);
    assert_eq!(world.indexed(&Scope::Main, "ubuntu-latest", T1), pass_ids);
    assert_eq!(world.indexed(&Scope::Main, "macos-latest", T1), failure_ids);
}

/// A blob unreferenced in two sweeps a day apart, and a writer that cites it
/// (an Ubuntu pass and a macOS failure) between the second sweep's recheck
/// and its delete: the accepted residual race. Returns the blob key.
fn race_a_writer_against_blob_deletion() -> (World, String) {
    let world = world();
    let cited = world.blob("run-x");
    world.store.insert(&cited, report("run-x"));
    world.sweep_at(T0);

    let fork = world.store.fork();
    let (pass, _) = single("ubuntu-latest", &commit(1), T1, "pass", "run-x");
    let (failure, _) = single("macos-latest", &commit(1), T1, "fail", "run-x");
    append(&fork, &Scope::Main, "ubuntu-latest", T1, &[&pass]);
    append(&fork, &Scope::Main, "macos-latest", T1, &[&failure]);
    let written: BTreeMap<String, Bytes> =
        objects_under(&fork, "rb/").into_iter().filter(|(key, _)| key.starts_with("rb/main/") || key.starts_with("rb/revisions/")).collect();
    world.store.hook(Op::Delete, &cited, 1, move |objects| {
        replay(objects, &written);
        None
    });
    let certificate = world.sweep_at(T0 + DAY);
    assert_eq!(keys_of(&certificate.deleted), [cited.as_str()], "{certificate:?}");
    (world, cited)
}

#[test]
fn scenario_release_pin_appears_during_classification() {
    let world = world();
    let pinned = world.blob("run-x");
    world.store.insert(&pinned, report("run-x"));
    let (pass, _) = single("macos-latest", &commit(1), T1, "pass", "run-p");
    append(&world.store, &Scope::Main, "macos-latest", T1, &[&pass]);
    world.sweep_at(T0);

    // While the sweep verifies the pass's report, a release snapshot citing
    // the unreferenced blob is written.
    let (cited, _) = single("ubuntu-latest", &commit(1), T1, "pass", "run-x");
    let snapshot = record(&Scope::Main, "ubuntu-latest", T1, &[&cited]).to_canonical().expect("canonical");
    let snapshot_key = world
        .keys
        .release_record("alpha-v1.0.0", &cell("ubuntu-latest"), &inputs(T1), &sha256(snapshot.as_bytes()))
        .expect("key")
        .0;
    world.store.hook(Op::Get, &world.blob("run-p"), 1, {
        let snapshot_key = snapshot_key.clone();
        move |objects| {
            objects.insert(&snapshot_key, snapshot.clone());
            None
        }
    });
    let certificate = world.sweep_at(T0 + DAY);

    assert_eq!(certificate.rounds, 2, "the changed release listing invalidated the first calculation");
    assert!(world.has(&pinned), "a pinned blob is never deleted: {certificate:?}");
    assert!(certificate.deleted.is_empty());
    assert!(certificate.preserved.iter().any(|entry| entry.key == snapshot_key));
    assert!(certificate.preserved.iter().any(|entry| entry.key == pinned));
    // A pin never expires.
    world.sweep_at(T0 + 2 * DAY);
    world.sweep_at(T0 + 40 * DAY);
    assert!(world.has(&pinned));
}

#[test]
fn scenario_inputs_change_and_later_revert() {
    // c1, c2 at T1; c3 changes the inputs to T2 and fails; c4 reverts to T1.
    let world = world_with(MemoryStore::new(), history(&[3]), &[]);
    let (p0, p1) = two_passes(&world.store);
    let (changed, f3) = single("macos-latest", &commit(3), T2, "fail", "run-f3");
    append(&world.store, &Scope::Main, "macos-latest", T2, &[&changed]);

    world.sweep_at(T0);
    world.sweep_at(T0 + DAY);
    world.sweep_at(T0 + 2 * DAY);

    assert_eq!(world.indexed(&Scope::Main, "macos-latest", T1), BTreeSet::from([p1]), "the pass at the old inputs stays");
    assert!(!world.indexed(&Scope::Main, "macos-latest", T1).contains(&p0));
    assert_eq!(world.indexed(&Scope::Main, "macos-latest", T2), BTreeSet::from([f3]), "the failure at the changed inputs stays");
    let reverted = world.evaluate(&commit(4), &["macos-latest"]);
    assert_eq!(state(&reverted, "macos-latest"), CellState::Accepted, "{reverted:?}");
    let changed = world.evaluate(&commit(3), &["macos-latest"]);
    assert_eq!(state(&changed, "macos-latest"), CellState::Rejected, "{changed:?}");
}

#[test]
fn scenario_consulted_version_changes_and_reverts() {
    let world = world();
    two_passes(&world.store);
    world.sweep_at(T0);
    let index = world.keys.cell_index(&Scope::Main, &cell("macos-latest"), &inputs(T1)).expect("key").0;
    // At the recheck, the index is replaced and then restored to its exact
    // bytes: the content is back, the version is not.
    world.store.hook(Op::Head, &index, 1, {
        let index = index.clone();
        move |objects| {
            let original = objects.bytes(&index).expect("index");
            objects.insert(&index, Bytes::from_static(b"{\"kind\":\"cell_index\"}"));
            objects.insert(&index, original);
            None
        }
    });
    let certificate = world.sweep_at(T0 + DAY);
    assert_eq!(certificate.rounds, 2, "{certificate:?}");
    assert_eq!(certificate.deleted.len(), 2, "recalculated against the new version: {certificate:?}");
    let consulted = certificate.consulted.iter().find(|entry| entry.key == index).expect("consulted");
    assert_eq!(consulted.etag, world.store.with(|objects| objects.etag(&index)).map(|etag| etag.0));
}

#[test]
fn scenario_close_races_with_late_upload() {
    let world = world_with(MemoryStore::new(), history(&[]), &[pull_request(7, false)]);
    let unresolved = pull_request_evidence(&world.store);
    let scope = Scope::PullRequest(7);
    let index = world.keys.cell_index(&scope, &cell("macos-latest"), &inputs(T1)).expect("key").0;
    // A late producer's pass lands between the cleanup's read and its index write.
    let fork = world.store.fork();
    let (late, p4) = single("macos-latest", &commit(3), T1, "pass", "pr-p4");
    append(&fork, &scope, "macos-latest", T1, &[&late]);
    let appended = objects_under(&fork, "rb/");
    world.store.hook(Op::PutMatch, &index, 1, move |objects| {
        replay(objects, &appended);
        None
    });

    let certificate = world.close(7).expect("cleans");

    assert_eq!(world.indexed(&scope, "macos-latest", T1), BTreeSet::from([p4.clone()]), "the late upload stays: {certificate:?}");
    assert_eq!(world.indexed(&scope, "ubuntu-latest", T1), BTreeSet::from([unresolved]));
    // An upload after the close still has an index to append to.
    let (later, p5) = single("macos-latest", &commit(4), T1, "pass", "pr-p5");
    append(&world.store, &scope, "macos-latest", T1, &[&later]);
    assert_eq!(world.indexed(&scope, "macos-latest", T1), BTreeSet::from([p4, p5]));
}

// --- The certification report ------------------------------------------------------

#[test]
fn the_certification_report_lists_every_scenario_and_each_one_exists() {
    let report: Value =
        serde_json::from_str(include_str!("../../../tests/fixtures/retention/certification-report.json")).expect("json");
    let source = include_str!("retention.rs");
    let defined: BTreeSet<&str> =
        source.split("#[test]\nfn ").skip(1).filter_map(|rest| rest.split('(').next()).collect();
    assert_eq!(report["kind"], "retention_certification_report");
    let invariants: Vec<&str> = report["invariants"]
        .as_array()
        .expect("invariants")
        .iter()
        .map(|invariant| invariant["id"].as_str().expect("an invariant id"))
        .collect();
    assert_eq!(invariants, ["no-lost-indexed-append", "no-erased-unresolved-failure", "no-pass-with-missing-bytes"]);

    let mut listed = BTreeSet::new();
    for scenario in report["scenarios"].as_array().expect("scenarios") {
        let test = scenario["test"].as_str().expect("a test");
        let name = test.strip_prefix("retention::").expect("a retention test");
        assert!(defined.contains(name), "{test} is in the report and not defined");
        let asserted = scenario["asserts"].as_array().expect("asserts");
        assert!(!asserted.is_empty(), "{test} asserts nothing");
        for invariant in asserted {
            let invariant = invariant.as_str().expect("an invariant");
            assert!(invariants.contains(&invariant), "{test} asserts the unknown invariant {invariant}");
        }
        assert!(listed.insert(name), "{test} is listed twice");
    }
    for clause in report["clauses"].as_array().expect("clauses") {
        for test in clause["tests"].as_array().expect("tests") {
            let test = test.as_str().expect("a test");
            let name = test.strip_prefix("retention::").expect("a retention test");
            assert!(defined.contains(name), "{test} is in the report and not defined");
        }
    }
    let unlisted: Vec<&&str> =
        defined.iter().filter(|name| name.starts_with("scenario_") && !listed.contains(**name)).collect();
    assert!(unlisted.is_empty(), "scenario tests missing from the report: {unlisted:?}");
}

#[test]
fn a_sweep_compacts_a_version_2_record_and_keeps_its_proof_and_member_blob() {
    let world = world();
    let (first, p0) = single("macos-latest", &commit(1), T1, "pass", "run-p0");
    let (second, p1) = single("macos-latest", &commit(2), T1, "pass", "run-p1");
    append(&world.store, &Scope::Main, "macos-latest", T1, &[&first]);
    let v2 = proven(&record(&Scope::Main, "macos-latest", T1, &[&second]), &[p1.as_str()]);
    let mut blobs = Reports::of(&[&second]);
    blobs.0.insert(listing_blob().sha256, Bytes::from(LISTING));
    ready(append_record(world.store.as_ref(), &world.keys, &Scope::Main, &inputs(T1), &v2, &blobs)).expect("appends");

    let certificate = world.sweep_at(T0);

    assert_eq!(certificate.compacted.len(), 1, "{certificate:?}");
    let compacted = world.indexed_record(&Scope::Main, "macos-latest", T1);
    assert_eq!(compacted.observation_ids(), BTreeSet::from([p1.as_str()]), "{p0} is superseded");
    assert_eq!(compacted.generation(), 2, "compaction keeps the generation");
    assert_eq!(compacted.attempt_proof(&p1), v2.attempt_proof(&p1));
    for day in [1, 16, 17] {
        world.sweep_at(T0 + day * DAY);
    }
    assert!(!world.has(&world.blob("run-p0")), "the superseded pass's report is deleted");
    let member = world.keys.blob(&listing_blob().sha256).expect("blob key").0;
    assert!(world.has(&member), "a blob the retained proof cites is kept");
    assert_eq!(world.indexed_record(&Scope::Main, "macos-latest", T1).attempt_proof(&p1), v2.attempt_proof(&p1));
}
