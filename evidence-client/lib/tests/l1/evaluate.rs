//! L1: the public `evaluate` operation over a scripted object store.
//!
//! The store records every call, injects errors by key or listed prefix,
//! and, while the evaluation is checking freshness (the second listing of a
//! round), can rewrite an object's version or publish objects it withheld. Records are built through the public contracts, as a writer
//! would publish them.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll};
use std::time::SystemTime;

use async_trait::async_trait;
use bytes::Bytes;
use evidence_client::canonical::{Json, load_strict, observation_identity};
use evidence_client::contracts::{
    Attachment, Availability, BlobRef, CellIndex, CellRecord, CellRecordHeader, CollectionGroup,
    Document, ReferenceKind, blob_key,
};
use evidence_client::git_inputs::ObjectId;
use evidence_client::keys::{InputDescriptor, Keys, branch_digest};
use evidence_client::promotion::{PullRequestFacts, PullRequestPage, ReleaseFacts};
use evidence_client::qualification::{FRESHNESS_ROUNDS, Plan};
use evidence_client::storage::{ETag, ListPage, ObjectBody, ObjectKey, ObjectMeta, PutOutcome};
use evidence_client::{
    CellDecision, CellKey, CellState, Clock, EvidenceClient, EvidenceError, Forge, LocalBytes,
    ObjectStore, RepositoryContext, Scope, Services, VerificationRequest, VerificationResult,
};
use serde_json::{Value, json};

use crate::common::{Commits, ready};

const HEAD: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
const TREE: &str = "cccccccccccccccccccccccccccccccccccccccc";
const REPORT: &str = "<testsuites tests=\"10\"/>";

// --- The scripted store ----------------------------------------------------

/// A stored object's bytes and version, by key.
type Stored = (String, (Vec<u8>, u32));

#[derive(Default)]
struct Script {
    objects: BTreeMap<String, (Vec<u8>, u32)>,
    errors: BTreeMap<String, fn(&str) -> EvidenceError>,
    /// Freshness listings that bump the key's version first, by key.
    rewrites: BTreeMap<String, u32>,
    /// Objects withheld until the first freshness listing of their trigger
    /// key, by trigger: a writer publishing while the reader rechecks freshness.
    held: BTreeMap<String, Vec<Stored>>,
    gets: Vec<String>,
    heads: Vec<String>,
    lists: Vec<String>,
}

#[derive(Default)]
struct ScriptedStore(Mutex<Script>);

impl ScriptedStore {
    fn put(&self, key: &ObjectKey, bytes: impl Into<Vec<u8>>) {
        let mut script = self.0.lock().expect("lock");
        let version = script.objects.get(&key.0).map_or(1, |(_, version)| version + 1);
        script.objects.insert(key.0.clone(), (bytes.into(), version));
    }

    fn fail(&self, key: &ObjectKey, error: fn(&str) -> EvidenceError) {
        self.0.lock().expect("lock").errors.insert(key.0.clone(), error);
    }

    fn rewrite_on_recheck(&self, key: &ObjectKey, times: u32) {
        self.0.lock().expect("lock").rewrites.insert(key.0.clone(), times);
    }

    /// Withholds every object under `prefix` until the first freshness
    /// listing that covers `trigger`, which publishes them before it answers.
    fn hold_until_recheck(&self, trigger: &ObjectKey, prefix: &str) {
        let mut script = self.0.lock().expect("lock");
        let keys: Vec<String> = script.objects.keys().filter(|key| key.starts_with(prefix)).cloned().collect();
        assert!(!keys.is_empty(), "nothing under {prefix} to hold");
        let held = keys
            .into_iter()
            .map(|key| {
                let object = script.objects.remove(&key).expect("present");
                (key, object)
            })
            .collect();
        script.held.insert(trigger.0.clone(), held);
    }

    fn gets(&self) -> Vec<String> {
        self.0.lock().expect("lock").gets.clone()
    }

    fn calls(&self) -> usize {
        let script = self.0.lock().expect("lock");
        script.gets.len() + script.heads.len() + script.lists.len()
    }
}

struct Chunk(Option<Bytes>);

impl futures_core::Stream for Chunk {
    type Item = Result<Bytes, EvidenceError>;
    fn poll_next(mut self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        Poll::Ready(self.0.take().map(Ok))
    }
}

fn meta(key: &str, bytes: &[u8], version: u32) -> ObjectMeta {
    ObjectMeta { key: ObjectKey(key.to_owned()), etag: ETag(format!("\"v{version}\"")), size: bytes.len() as u64 }
}

#[async_trait]
impl ObjectStore for ScriptedStore {
    async fn get(&self, key: &ObjectKey, limit: u64) -> Result<Option<ObjectBody>, EvidenceError> {
        let mut script = self.0.lock().expect("lock");
        script.gets.push(key.0.clone());
        if let Some(error) = script.errors.get(&key.0) {
            return Err(error(&key.0));
        }
        Ok(script.objects.get(&key.0).map(|(bytes, version)| ObjectBody {
            meta: meta(&key.0, bytes, *version),
            limit,
            chunks: Box::pin(Chunk(Some(Bytes::from(bytes.clone())))),
        }))
    }
    async fn head(&self, key: &ObjectKey) -> Result<Option<ObjectMeta>, EvidenceError> {
        let mut script = self.0.lock().expect("lock");
        script.heads.push(key.0.clone());
        Ok(script.objects.get(&key.0).map(|(bytes, version)| meta(&key.0, bytes, *version)))
    }
    async fn list_page(&self, prefix: &ObjectKey, _: Option<&str>) -> Result<ListPage, EvidenceError> {
        let mut script = self.0.lock().expect("lock");
        script.lists.push(prefix.0.clone());
        if let Some(error) = script.errors.get(&prefix.0) {
            return Err(error(&prefix.0));
        }
        let recheck = script.lists.iter().filter(|listed| **listed == prefix.0).count() % 2 == 0;
        let Script { objects, rewrites, held, .. } = &mut *script;
        if recheck {
            held.retain(|trigger, withheld| {
                let covered = trigger.starts_with(&prefix.0);
                if covered {
                    objects.append(&mut withheld.drain(..).collect());
                }
                !covered
            });
            for (key, remaining) in rewrites.iter_mut().filter(|(key, remaining)| **remaining > 0 && key.starts_with(&prefix.0)) {
                *remaining -= 1;
                if let Some((_, version)) = objects.get_mut(key) {
                    *version += 1;
                }
            }
        }
        let listed = objects.iter().filter(|(key, _)| key.starts_with(&prefix.0));
        Ok(ListPage { objects: listed.map(|(key, (bytes, version))| meta(key, bytes, *version)).collect(), continuation: None })
    }
    async fn put_create(&self, key: &ObjectKey, _: Bytes) -> Result<PutOutcome, EvidenceError> {
        panic!("evaluate wrote {}", key.0)
    }
    async fn put_match(&self, key: &ObjectKey, _: &ETag, _: Bytes) -> Result<PutOutcome, EvidenceError> {
        panic!("evaluate wrote {}", key.0)
    }
    async fn delete(&self, key: &ObjectKey) -> Result<(), EvidenceError> {
        panic!("evaluate deleted {}", key.0)
    }
}

struct Facts(Option<PullRequestFacts>);

#[async_trait]
impl Forge for Facts {
    async fn pull_request(&self, _: u64) -> Result<Option<PullRequestFacts>, EvidenceError> {
        Ok(self.0.clone())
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

struct Never;

impl Clock for Never {
    fn now(&self) -> SystemTime {
        SystemTime::UNIX_EPOCH
    }
}

#[async_trait]
impl LocalBytes for Never {
    async fn read(&self, path: &Path, _: u64) -> Result<Option<Vec<u8>>, EvidenceError> {
        panic!("evaluate read the local file {}", path.display())
    }
}

/// A same-repository pull request 7 from `feature`.
fn pull_request(repository_id: u64) -> PullRequestFacts {
    PullRequestFacts {
        number: 7,
        head_repository_id: repository_id,
        head_ref: "refs/heads/feature".to_owned(),
        head_sha: ObjectId(HEAD.to_owned()),
        merge_commit: None,
    }
}

struct World {
    store: Arc<ScriptedStore>,
    client: EvidenceClient,
    keys: Keys,
}

fn world() -> World {
    world_with(Some(pull_request(RepositoryContext::rusty_biscuit().repository_id)))
}

fn world_with(facts: Option<PullRequestFacts>) -> World {
    let store = Arc::new(ScriptedStore::default());
    let git = Commits(BTreeMap::from([(HEAD.to_owned(), (TREE.to_owned(), Vec::new()))]));
    let services = Services {
        store: store.clone(),
        git: Arc::new(git),
        forge: Arc::new(Facts(facts)),
        clock: Arc::new(Never),
        local: Arc::new(Never),
    };
    let context = RepositoryContext::rusty_biscuit();
    World { store, keys: Keys::new(&context), client: EvidenceClient::new(context, services) }
}

// --- Plans, observations, and records --------------------------------------

fn cell(environment: &str) -> CellKey {
    CellKey { package: "alpha".into(), environment: environment.into(), gate: "L1".into() }
}

fn plan(filter: &str) -> Plan {
    let plan = json!({"cells": [
        {"package": "alpha", "environment": "macos-latest", "gate": "L1", "reusable": true, "test_filter": filter},
    ]});
    Plan::from_value(&lossless(&crate::common::plan_sample(plan)), "plan.json").expect("a valid plan")
}

/// A plan of one full-tier `alpha` L1 cell per environment.
fn plan_in(environments: &[&str]) -> Plan {
    let cells: Vec<Value> = environments
        .iter()
        .map(|environment| json!({"package": "alpha", "environment": environment, "gate": "L1", "reusable": true}))
        .collect();
    Plan::from_value(&lossless(&json!({"schema_version": 10, "cells": cells})), "plan.json").expect("a valid plan")
}

fn lossless(value: &Value) -> Json {
    load_strict(value.to_string().as_bytes(), usize::MAX).expect("loads")
}

fn request(scope: Scope, plan: Plan) -> VerificationRequest {
    VerificationRequest::every_cell(RepositoryContext::rusty_biscuit(), scope, ObjectId(HEAD.to_owned()), plan)
        .expect("a valid request")
}

fn sha256(bytes: &[u8]) -> String {
    biscuit_hash::sha256_hash_bytes(bytes)
}

/// A pre-push hook's version-3 collection holding one `alpha` L1 result
/// whose report is [`REPORT`]; `run` keeps two collections apart.
fn collection(environment: &str, outcome: &str, run: &str) -> Vec<u8> {
    collection_with(environment, outcome, run, None)
}

/// [`collection`], narrowed to `filter` when given.
fn collection_with(environment: &str, outcome: &str, run: &str, filter: Option<&str>) -> Vec<u8> {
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
    if let Some(filter) = filter {
        cell["test_filter"] = json!(filter);
    }
    let mut observation = json!({
        "base": "a".repeat(40),
        "cell": cell,
        "completion": "complete",
        "producer": {"host": {"kernel": "Darwin 27.0.0", "os": "MacOS", "report_dir": format!("/evidence/{run}")}, "kind": "hook"},
        "reports": [{"bytes": REPORT.len(), "path": "alpha-L1.xml", "sha256": sha256(REPORT.as_bytes()), "store": "host-dir"}],
        "scope_identity": "0123456789abcdef",
    });
    let body = lossless(&observation).as_object().expect("object").clone();
    observation["observation_id"] = observation_identity(&body).into();
    let collection = json!({
        "schema_version": 3, "environment": environment, "head": HEAD, "tree": TREE,
        "observations": [observation],
    });
    collection.to_string().into_bytes()
}

fn scope_text(scope: &Scope) -> String {
    match scope {
        Scope::Main => "main".to_owned(),
        Scope::PullRequest(number) => format!("prs/{number}"),
        Scope::Branch { digest } => format!("branches/{digest}"),
    }
}

/// How a published record's report attachment reads.
#[derive(Clone, Copy, PartialEq)]
enum Report {
    Stored,
    Unavailable,
    /// The attachment names a blob whose stored bytes are not its digest.
    Tampered,
}

/// Publishes `collections` as the record of `key_cell` under `inputs`, with
/// the report blob, and returns the index key.
fn publish(world: &World, scope: &Scope, key_cell: &CellKey, inputs: &InputDescriptor, collections: &[Vec<u8>], report: Report) -> ObjectKey {
    let text = record_text(scope, key_cell, inputs, collections, report);
    let index_key = store_record(world, scope, key_cell, inputs, &text);
    let blob = world.keys.blob(&sha256(REPORT.as_bytes())).expect("blob key");
    match report {
        Report::Stored => world.store.put(&blob, REPORT.as_bytes()),
        Report::Tampered => world.store.put(&blob, b"other bytes".as_slice()),
        Report::Unavailable => {}
    }
    index_key
}

/// The canonical record of `collections` for `key_cell` under `inputs`,
/// each report attached as [`REPORT`]'s blob unless `report` is unavailable.
fn record_text(scope: &Scope, key_cell: &CellKey, inputs: &InputDescriptor, collections: &[Vec<u8>], report: Report) -> String {
    let mut groups = Vec::new();
    let mut attachments = Vec::new();
    for original in collections {
        let ids: Vec<String> = evidence_client::contracts::parse_collection(original, 1 << 20)
            .expect("valid")
            .observation_ids()
            .map(str::to_owned)
            .collect();
        let ids: Vec<&str> = ids.iter().map(String::as_str).collect();
        groups.push(CollectionGroup::from_original(original, &ids).expect("a group"));
        for id in ids {
            let digest = sha256(REPORT.as_bytes());
            attachments.push(Attachment {
                observation_id: id.to_owned(),
                reference_kind: ReferenceKind::Report,
                original_reference: "alpha-L1.xml".to_owned(),
                original_digest: digest.clone(),
                availability: match report {
                    Report::Unavailable => Availability::Unavailable { reason: "the host directory is gone".to_owned() },
                    _ => Availability::Available(BlobRef { key: blob_key(&digest), sha256: digest, bytes: REPORT.len() as u64 }),
                },
            });
        }
    }
    let header = CellRecordHeader {
        repository_id: RepositoryContext::rusty_biscuit().repository_id,
        scope: scope_text(scope),
        cell: key_cell.clone(),
        inputs: inputs.segments().expect("segments").join("/"),
    };
    let record = CellRecord::new(header, groups, Vec::new(), attachments).expect("a valid record");
    record.to_canonical().expect("canonical")
}

/// Stores `text` as the current revision of `key_cell` under `inputs`, as a
/// writer would whatever the text says, and returns the index key.
fn store_record(world: &World, scope: &Scope, key_cell: &CellKey, inputs: &InputDescriptor, text: &str) -> ObjectKey {
    let digest = sha256(text.as_bytes());
    let revision = world.keys.revision(scope, key_cell, inputs, &digest).expect("revision key");
    world.store.put(&revision, text.as_bytes());
    let index = CellIndex {
        revision: revision.0.strip_prefix("rb/").expect("segment").to_owned(),
        sha256: digest,
        bytes: text.len() as u64,
    };
    let index_key = world.keys.cell_index(scope, key_cell, inputs).expect("index key");
    world.store.put(&index_key, index.to_canonical().expect("index").as_bytes());
    index_key
}

fn tree() -> InputDescriptor {
    InputDescriptor::Tree(ObjectId(TREE.to_owned()))
}

fn evaluate(world: &World, request: &VerificationRequest) -> Result<VerificationResult, EvidenceError> {
    ready(world.client.evaluate(request))
}

fn only(result: &VerificationResult) -> &CellDecision {
    assert_eq!(result.decisions.len(), 1, "{result:?}");
    &result.decisions[0]
}

fn codes(decision: &CellDecision) -> Vec<&str> {
    decision.reasons.iter().map(|reason| reason.split(':').next().unwrap_or_default()).collect()
}

/// Bytes no observation cites.
const OTHER: &[u8] = b"bytes the observation never cited";

/// Evaluates a main pass whose only attachment `rebind` has rewritten, with
/// [`OTHER`] stored as a blob that matches its digest.
fn attachment_test(rebind: impl FnOnce(&mut Value)) -> (World, VerificationResult) {
    let world = world();
    let text = record_text(&Scope::Main, &cell("macos-latest"), &tree(), &[collection("macos-latest", "pass", "run1")], Report::Stored);
    let mut record: Value = serde_json::from_str(&text).expect("json");
    rebind(&mut record["attachments"][0]);
    store_record(&world, &Scope::Main, &cell("macos-latest"), &tree(), &record.to_string());
    // The blob the wrapper names exists, and its bytes are its digest.
    world.store.put(&world.keys.blob(&sha256(OTHER)).expect("blob key"), OTHER);
    let result = evaluate(&world, &request(Scope::Main, plan(""))).expect("evaluates");
    (world, result)
}

/// A version-1 receipt for `macos-latest` at the head's tree.
fn store_legacy_receipt(world: &World) -> ObjectKey {
    let receipt = json!({
        "base": "a".repeat(40),
        "cells": [{"backends": [], "completion": "complete",
                   "counts": {"errored": 0, "failed": 0, "passed": 9, "skipped": 1, "total": 10},
                   "duration_s": 35, "exit_code": 0, "gate": "L1", "gate_input_identity": "deadbeefcafe",
                   "outcome": "pass", "package": "alpha", "report": "alpha-L1.xml"}],
        "completion": "complete", "environment": "macos-latest", "head": HEAD,
        "host": {"kernel": "Darwin 27.0.0", "os": "MacOS", "report_dir": "~/ci-evidence/bbbbbbbbb"},
        "schema_version": 1, "scope_identity": "0123456789abcdef", "tree": TREE,
    });
    let legacy = world.keys.legacy("macos-latest", &ObjectId(TREE.to_owned())).expect("legacy key");
    world.store.put(&legacy, receipt.to_string().as_bytes());
    legacy
}

/// `alpha`'s macOS L1 plus `beta`'s macOS L1 narrowed to `filter` and its L2.
fn sibling_plan(filter: &str) -> Plan {
    let plan = json!({"cells": [
        {"package": "alpha", "environment": "macos-latest", "gate": "L1", "reusable": true},
        {"package": "beta", "environment": "macos-latest", "gate": "L1", "reusable": true, "test_filter": filter},
        {"package": "beta", "environment": "macos-latest", "gate": "L2", "reusable": true},
    ]});
    Plan::from_value(&lossless(&crate::common::plan_sample(plan)), "plan.json").expect("a valid plan")
}

fn beta(gate: &str) -> CellKey {
    CellKey { package: "beta".into(), environment: "macos-latest".into(), gate: gate.into() }
}

/// [`collection_with`], as `beta`'s result at `gate`.
fn beta_collection(gate: &str, run: &str, filter: Option<&str>) -> Vec<u8> {
    let mut value: Value = serde_json::from_slice(&collection_with("macos-latest", "pass", run, filter)).expect("json");
    let observation = &mut value["observations"][0];
    observation["cell"]["package"] = json!("beta");
    observation["cell"]["gate"] = json!(gate);
    observation.as_object_mut().expect("object").remove("observation_id");
    let body = lossless(observation).as_object().expect("object").clone();
    observation["observation_id"] = observation_identity(&body).into();
    value.to_string().into_bytes()
}

// --- Tests -----------------------------------------------------------------

#[test]
fn a_published_pass_reads_only_its_index_revision_and_report() {
    let world = world();
    let index = publish(&world, &Scope::Main, &cell("macos-latest"), &tree(), &[collection("macos-latest", "pass", "run1")], Report::Stored);
    let result = evaluate(&world, &request(Scope::Main, plan(""))).expect("evaluates");

    let decision = only(&result);
    assert_eq!(decision.state, CellState::Accepted, "{decision:?}");
    let evidence = decision.evidence.as_ref().expect("evidence");
    let revision = evidence.get("evidence").and_then(Json::as_object).and_then(|evidence| evidence.get("revision"));
    assert!(revision.is_some(), "a record-sourced entry names its revision: {evidence:?}");
    assert_eq!(result.rounds, 1);
    assert_eq!(result.policy_digest, evidence_client::git_inputs::policy_digest());
    let consulted: Vec<(&str, Option<&str>)> =
        result.consulted.iter().map(|version| (version.key.0.as_str(), version.etag.as_ref().map(|etag| etag.0.as_str()))).collect();
    assert_eq!(consulted, [(index.0.as_str(), Some("\"v1\""))], "only the index is a consulted version; no legacy probe after a pass");
    let gets = world.store.gets();
    assert_eq!(gets.len(), 3, "index, revision, and report blob: {gets:?}");
}

#[test]
fn a_pull_request_reader_reads_main_its_prefix_and_its_branch_before_deciding() {
    let world = world();
    let context = RepositoryContext::rusty_biscuit();
    publish(&world, &Scope::Main, &cell("macos-latest"), &tree(), &[collection("macos-latest", "pass", "main")], Report::Stored);
    publish(&world, &Scope::PullRequest(7), &cell("macos-latest"), &tree(), &[collection("macos-latest", "fail", "pr")], Report::Stored);
    let result = evaluate(&world, &request(Scope::PullRequest(7), plan(""))).expect("evaluates");

    let decision = only(&result);
    assert_eq!(decision.state, CellState::Rejected, "a failure in the PR's own prefix is never hidden by main: {decision:?}");
    assert!(codes(decision).contains(&"conflicting-evidence"), "{decision:?}");
    let branch = Scope::Branch { digest: branch_digest(context.repository_id, "feature") };
    let expected: BTreeSet<String> = [Scope::Main, Scope::PullRequest(7), branch]
        .iter()
        .map(|scope| world.keys.cell_index(scope, &cell("macos-latest"), &tree()).expect("key").0)
        .collect();
    let consulted: BTreeSet<String> = result.consulted.iter().map(|version| version.key.0.clone()).filter(|key| !key.contains("/legacy/")).collect();
    assert_eq!(consulted, expected);
}

#[test]
fn one_observation_found_under_two_keys_is_one_candidate() {
    let world = world();
    let failure = collection("macos-latest", "fail", "run1");
    publish(&world, &Scope::Main, &cell("macos-latest"), &tree(), std::slice::from_ref(&failure), Report::Stored);
    publish(&world, &Scope::PullRequest(7), &cell("macos-latest"), &tree(), &[failure], Report::Stored);
    let result = evaluate(&world, &request(Scope::PullRequest(7), plan(""))).expect("evaluates");

    let failed: Vec<&String> = result.rejections.iter().filter(|rejection| rejection.starts_with("failed-cell")).collect();
    assert_eq!(failed.len(), 1, "the Python reads one note once: {:?}", result.rejections);
    assert_eq!(only(&result).state, CellState::Rejected);
}

#[test]
fn a_pull_request_reader_is_verified_with_the_forge() {
    for facts in [None, Some(pull_request(42))] {
        let world = world_with(facts);
        let error = evaluate(&world, &request(Scope::PullRequest(7), plan(""))).expect_err("refused");
        assert!(matches!(error, EvidenceError::InvalidInput(_)), "{error:?}");
        assert_eq!(world.store.calls(), 0);
    }
}

#[test]
fn an_unavailable_attachment_keeps_a_failure_visible_and_proves_no_pass() {
    let world = world();
    publish(
        &world,
        &Scope::Main,
        &cell("macos-latest"),
        &tree(),
        &[collection("macos-latest", "fail", "first"), collection("macos-latest", "pass", "second")],
        Report::Unavailable,
    );
    let result = evaluate(&world, &request(Scope::Main, plan(""))).expect("evaluates");
    let decision = only(&result);
    assert_ne!(decision.state, CellState::Accepted, "{decision:?}");
    let codes = codes(decision);
    assert!(codes.contains(&"failed-cell"), "{codes:?}");
    assert!(codes.contains(&"observation-report-unavailable"), "{codes:?}");
}

#[test]
fn a_blob_whose_bytes_are_not_its_digest_proves_nothing() {
    let world = world();
    publish(&world, &Scope::Main, &cell("macos-latest"), &tree(), &[collection("macos-latest", "pass", "run1")], Report::Tampered);
    let result = evaluate(&world, &request(Scope::Main, plan(""))).expect("evaluates");
    let decision = only(&result);
    assert_ne!(decision.state, CellState::Accepted);
    assert_eq!(codes(decision), ["observation-report-unavailable"], "{decision:?}");
}

#[test]
fn evidence_that_changes_while_read_is_evaluated_again() {
    let world = world();
    let index = publish(&world, &Scope::Main, &cell("macos-latest"), &tree(), &[collection("macos-latest", "pass", "run1")], Report::Stored);
    world.store.rewrite_on_recheck(&index, 1);
    let result = evaluate(&world, &request(Scope::Main, plan(""))).expect("evaluates");
    assert_eq!(result.rounds, 2);
    assert_eq!(only(&result).state, CellState::Accepted);
    assert_eq!(result.consulted[0].etag, Some(ETag("\"v2\"".to_owned())), "the result names the version it decided on");
}

#[test]
fn evidence_that_keeps_changing_is_unavailable_after_the_last_round() {
    let world = world();
    let index = publish(&world, &Scope::Main, &cell("macos-latest"), &tree(), &[collection("macos-latest", "pass", "run1")], Report::Stored);
    world.store.rewrite_on_recheck(&index, FRESHNESS_ROUNDS);
    let error = evaluate(&world, &request(Scope::Main, plan(""))).expect_err("never settles");
    assert!(matches!(error, EvidenceError::Unavailable(_)), "{error:?}");
    let reads = world.store.gets().iter().filter(|key| **key == index.0).count();
    assert_eq!(reads, FRESHNESS_ROUNDS as usize);
}

#[test]
fn missing_malformed_unauthorized_transport_and_incompatible_are_distinct() {
    let index_key = |world: &World| world.keys.cell_index(&Scope::Main, &cell("macos-latest"), &tree()).expect("key");

    let world = self::world();
    let missing = evaluate(&world, &request(Scope::Main, plan(""))).expect("evaluates");
    assert_eq!(only(&missing).state, CellState::Missing);
    assert!(missing.consulted.iter().all(|version| version.etag.is_none()), "absences are recorded too");

    let world = self::world();
    world.store.put(&index_key(&world), b"{not json".as_slice());
    let malformed = evaluate(&world, &request(Scope::Main, plan(""))).expect("evaluates");
    assert_eq!(only(&malformed).state, CellState::Rejected);
    assert_eq!(codes(only(&malformed)), ["malformed-record"]);

    let world = self::world();
    world.store.fail(&index_key(&world), |key| EvidenceError::Unauthorized(key.to_owned()));
    let error = evaluate(&world, &request(Scope::Main, plan(""))).expect_err("unauthorized");
    assert!(matches!(error, EvidenceError::Unauthorized(_)), "{error:?}");

    let world = self::world();
    world.store.fail(&index_key(&world), |_| EvidenceError::Unavailable("connection reset".to_owned()));
    let error = evaluate(&world, &request(Scope::Main, plan(""))).expect_err("transport");
    assert!(matches!(error, EvidenceError::Unavailable(_)), "{error:?}");

    let world = self::world();
    let future = format!(r#"{{"bytes":1,"kind":"cell_index","revision":"x","schema_version":99,"sha256":"{}"}}"#, "a".repeat(64));
    world.store.put(&index_key(&world), future.as_bytes());
    let error = evaluate(&world, &request(Scope::Main, plan(""))).expect_err("incompatible");
    assert!(matches!(error, EvidenceError::IncompatibleVersion { .. }), "{error:?}");
}

#[test]
fn a_legacy_receipt_is_probed_by_exact_tree_when_nothing_modern_passes() {
    let world = world();
    let legacy = store_legacy_receipt(&world);
    let result = evaluate(&world, &request(Scope::Main, plan(""))).expect("evaluates");
    let decision = only(&result);
    assert_eq!(decision.state, CellState::Accepted, "{decision:?}");
    let evidence = decision.evidence.as_ref().expect("evidence");
    let source = evidence.get("evidence").and_then(Json::as_object).expect("its evidence");
    assert_eq!(source.get("schema_version").and_then(Json::as_number).and_then(|n| n.integer_text()), Some("1"));
    assert!(result.consulted.iter().any(|version| version.key == legacy && version.etag.is_some()));
}

#[test]
fn a_narrowed_cell_probes_its_filter_in_every_environment() {
    let world = world();
    let result = evaluate(&world, &request(Scope::Main, plan("test(alpha::fast)"))).expect("evaluates");
    assert_eq!(only(&result).state, CellState::Missing);
    let narrowed = InputDescriptor::narrowed(&crate::common::test_input("test(alpha::fast)"), ObjectId(TREE.to_owned()));
    let expected: BTreeSet<String> = ["ubuntu-latest", "windows-latest", "macos-latest", "wsl2-ubuntu"]
        .iter()
        .map(|environment| world.keys.cell_index(&Scope::Main, &cell(environment), &narrowed).expect("key").0)
        .collect();
    let consulted: BTreeSet<String> = result.consulted.iter().map(|version| version.key.0.clone()).collect();
    assert!(world.store.gets().is_empty(), "a key no listing holds is never fetched");
    assert_eq!(consulted, expected, "a narrowed cell reads no whole-tier key and no legacy receipt");
}

/// The filter a host's own run carried: its own cell's when the plan has one
/// that runs tests, else that of the changed-input cell it stood in for.
#[test]
fn a_hosts_run_carries_its_own_cells_filter_before_another_environments() {
    let (input, code) = (crate::common::test_input("(binary_id(=alpha::l1))"), crate::common::test_code("(binary_id(=alpha::l1))"));
    let on = |environment: &str, filter: Option<&evidence_client::contracts::TestFilter>| {
        let mut row = json!({"package": "alpha", "environment": environment, "gate": "L1", "reusable": true});
        if let Some(filter) = filter {
            row["test_filter"] = json!(filter.expression);
            row["filter_kind"] = json!(filter.kind.as_str());
        }
        row
    };
    let mut checks_only = on("macos-latest", None);
    checks_only["companions_only"] = json!(true);
    checks_only["companions"] = json!([{"name": "test_schema.py"}]);
    let here = |cells: Vec<Value>| {
        let plan = Plan::from_value(&lossless(&crate::common::plan_sample(json!({"cells": cells}))), "plan.json").expect("a valid plan");
        plan.test_filter_here(&cell("macos-latest")).cloned()
    };
    let linux = |filter| on("ubuntu-latest", Some(filter));
    for (why, cells, expected) in [
        ("no cell of its own", vec![linux(&input)], Some(&input)),
        ("its own cell runs no tests", vec![linux(&input), checks_only], Some(&input)),
        ("its own whole tier", vec![linux(&input), on("macos-latest", None)], None),
        ("its own selected tests", vec![linux(&input), on("macos-latest", Some(&code))], Some(&code)),
        ("another environment's changed code", vec![linux(&code)], None),
        ("another package", vec![json!({"package": "beta", "environment": "ubuntu-latest", "gate": "L1", "reusable": true, "test_filter": input.expression})], None),
    ] {
        assert_eq!(here(cells).as_ref(), expected, "{why}");
    }
}

#[test]
fn a_test_code_cell_probes_only_its_own_environment() {
    let world = world();
    let filter = "(binary_id(=alpha::l1))";
    let code = json!({"cells": [{"package": "alpha", "environment": "macos-latest", "gate": "L1", "reusable": true,
                                 "test_filter": filter, "filter_kind": "test-code"}]});
    let plan = Plan::from_value(&lossless(&crate::common::plan_sample(code)), "plan.json").expect("a valid plan");
    let result = evaluate(&world, &request(Scope::Main, plan)).expect("evaluates");
    assert_eq!(only(&result).state, CellState::Missing);
    let narrowed = InputDescriptor::narrowed(&crate::common::test_code(filter), ObjectId(TREE.to_owned()));
    let own = world.keys.cell_index(&Scope::Main, &cell("macos-latest"), &narrowed).expect("key").0;
    assert_eq!(result.consulted.iter().map(|version| &version.key.0).collect::<Vec<_>>(), [&own]);
}

#[test]
fn an_empty_request_is_a_successful_no_op() {
    let world = world();
    let empty = VerificationRequest::new(RepositoryContext::rusty_biscuit(), Scope::Main, ObjectId(HEAD.to_owned()), plan(""), Vec::new())
        .expect("valid");
    let result = evaluate(&world, &empty).expect("evaluates");
    assert!(result.decisions.is_empty());
    assert_eq!(result.policy_digest, evidence_client::git_inputs::policy_digest());
    assert_eq!(world.store.calls(), 0);
}

#[test]
fn invalid_input_is_refused_before_any_store_call() {
    let world = world();
    let invalid = VerificationRequest::from_plan_bytes(
        RepositoryContext::rusty_biscuit(),
        Scope::Main,
        ObjectId(HEAD.to_owned()),
        br#"{"cells": [{"package": "alpha"}]}"#,
        "plan.json",
        Vec::new(),
    );
    assert!(matches!(invalid, Err(EvidenceError::InvalidInput(_))));

    let mut other = RepositoryContext::rusty_biscuit();
    other.repository_id += 1;
    let foreign = VerificationRequest::every_cell(other, Scope::Main, ObjectId(HEAD.to_owned()), plan("")).expect("valid");
    assert!(matches!(evaluate(&world, &foreign), Err(EvidenceError::InvalidInput(_))));

    let unknown = VerificationRequest::every_cell(RepositoryContext::rusty_biscuit(), Scope::Main, ObjectId("e".repeat(40)), plan(""))
        .expect("valid");
    assert!(matches!(evaluate(&world, &unknown), Err(EvidenceError::InvalidInput(_))));
    assert_eq!(world.store.calls(), 0);
}

#[test]
fn a_failure_published_at_an_absent_pull_request_key_before_the_recheck_is_seen() {
    let world = world();
    publish(&world, &Scope::Main, &cell("macos-latest"), &tree(), &[collection("macos-latest", "pass", "main")], Report::Stored);
    let pr_index = publish(&world, &Scope::PullRequest(7), &cell("macos-latest"), &tree(), &[collection("macos-latest", "fail", "pr")], Report::Stored);
    // The failure's index and revision are written while the first round's
    // freshness recheck is running, after that round read the key as absent.
    world.store.hold_until_recheck(&pr_index, "rb/prs/7/");

    let result = evaluate(&world, &request(Scope::PullRequest(7), plan(""))).expect("evaluates");

    let decision = only(&result);
    assert_ne!(decision.state, CellState::Accepted, "the new failure invalidates main's pass: {decision:?}");
    assert!(codes(decision).contains(&"conflicting-evidence"), "{decision:?}");
    assert_eq!(result.rounds, 2, "the change at an absent key reruns the evaluation");
    let pr_reads = world.store.gets().iter().filter(|key| **key == pr_index.0).count();
    assert_eq!(pr_reads, 1, "not listed in round 1, read in round 2");
    let recorded = result.consulted.iter().find(|version| version.key == pr_index).expect("the PR key is consulted");
    assert!(recorded.etag.is_some(), "the result names the version it decided on: {recorded:?}");
}

#[test]
fn a_branch_reader_reads_main_and_its_branch_only() {
    let world = world();
    let context = RepositoryContext::rusty_biscuit();
    let branch = Scope::Branch { digest: branch_digest(context.repository_id, "feature") };
    publish(&world, &Scope::Main, &cell("macos-latest"), &tree(), &[collection("macos-latest", "pass", "main")], Report::Stored);
    publish(&world, &branch, &cell("macos-latest"), &tree(), &[collection("macos-latest", "fail", "branch")], Report::Stored);
    publish(&world, &Scope::PullRequest(7), &cell("macos-latest"), &tree(), &[collection("macos-latest", "fail", "pr")], Report::Stored);

    let result = evaluate(&world, &request(branch.clone(), plan(""))).expect("evaluates");

    let decision = only(&result);
    assert_eq!(decision.state, CellState::Rejected, "{decision:?}");
    let expected: BTreeSet<String> = [Scope::Main, branch]
        .iter()
        .map(|scope| world.keys.cell_index(scope, &cell("macos-latest"), &tree()).expect("key").0)
        .collect();
    let consulted: BTreeSet<String> = result.consulted.iter().map(|version| version.key.0.clone()).filter(|key| !key.contains("/legacy/")).collect();
    assert_eq!(consulted, expected);
    assert!(world.store.gets().iter().all(|key| !key.contains("/prs/")), "a branch reader never reads a pull request prefix");
}

#[test]
fn an_attachment_bound_to_a_digest_the_observation_never_cited_proves_nothing() {
    let other = sha256(OTHER);
    let blob = json!({"key": blob_key(&other), "sha256": other, "bytes": OTHER.len()});
    let wrapper_only = |attachment: &mut Value| attachment["blob"] = blob.clone();
    let original_too = |attachment: &mut Value| {
        attachment["blob"] = blob.clone();
        attachment["original_digest"] = json!(other);
    };
    for (case, rebind) in [("blob digest", &wrapper_only as &dyn Fn(&mut Value)), ("original digest", &original_too)] {
        let (world, result) = attachment_test(rebind);
        let decision = only(&result);
        assert_eq!(decision.state, CellState::Rejected, "{case}: {decision:?}");
        assert_eq!(codes(decision), ["malformed-record"], "{case}: {decision:?}");
        let other_key = world.keys.blob(&other).expect("blob key").0;
        assert!(!world.store.gets().contains(&other_key), "{case}: a blob no observation cites is never fetched");
    }
}

#[test]
fn verified_blobs_are_cached_within_one_evaluation_only() {
    let world = world();
    for environment in ["ubuntu-latest", "macos-latest"] {
        publish(&world, &Scope::Main, &cell(environment), &tree(), &[collection(environment, "pass", environment)], Report::Stored);
    }
    let blob = world.keys.blob(&sha256(REPORT.as_bytes())).expect("blob key");
    let blob_reads = || world.store.gets().iter().filter(|key| **key == blob.0).count();
    let request = request(Scope::Main, plan_in(&["ubuntu-latest", "macos-latest"]));

    let first = evaluate(&world, &request).expect("evaluates");
    assert!(first.decisions.iter().all(|decision| decision.state == CellState::Accepted), "{first:?}");
    assert_eq!(blob_reads(), 1, "two cells resting on one blob fetch it once");

    world.store.put(&blob, b"other bytes".as_slice());
    let second = evaluate(&world, &request).expect("evaluates");
    assert_eq!(blob_reads(), 2, "the next evaluation reads the blob again");
    for decision in &second.decisions {
        assert_eq!(codes(decision), ["observation-report-unavailable"], "and verifies it again: {decision:?}");
    }
}

#[test]
fn a_narrowed_pass_from_any_environment_credits_the_narrowed_cell() {
    let world = world();
    let filter = "test(alpha::fast)";
    let narrowed = InputDescriptor::narrowed(&crate::common::test_input(filter), ObjectId(TREE.to_owned()));
    publish(&world, &Scope::Main, &cell("ubuntu-latest"), &narrowed, &[collection_with("ubuntu-latest", "pass", "linux", Some(filter))], Report::Stored);

    let result = evaluate(&world, &request(Scope::Main, plan(filter))).expect("evaluates");

    let decision = only(&result);
    assert_eq!(decision.state, CellState::Accepted, "{decision:?}");
}

#[test]
fn narrowed_evidence_never_credits_a_full_tier_cell() {
    let filter = "test(alpha::fast)";
    let narrowed = InputDescriptor::narrowed(&crate::common::test_input(filter), ObjectId(TREE.to_owned()));

    // At its own key, a full-tier reader never looks.
    let world = world();
    let index = publish(&world, &Scope::Main, &cell("macos-latest"), &narrowed, &[collection_with("macos-latest", "pass", "n", Some(filter))], Report::Stored);
    let result = evaluate(&world, &request(Scope::Main, plan(""))).expect("evaluates");
    assert_eq!(only(&result).state, CellState::Missing, "{result:?}");
    assert!(!world.store.gets().contains(&index.0) && result.consulted.iter().all(|version| version.key != index));

    // Written under the whole tier's key by a writer that ignored the
    // contract, it is refused, never credited.
    let world = self::world();
    let text = record_text(&Scope::Main, &cell("macos-latest"), &narrowed, &[collection_with("macos-latest", "pass", "n", Some(filter))], Report::Stored);
    let mut record: Value = serde_json::from_str(&text).expect("json");
    record["inputs"] = json!(tree().segments().expect("segments").join("/"));
    store_record(&world, &Scope::Main, &cell("macos-latest"), &tree(), &record.to_string());
    world.store.put(&world.keys.blob(&sha256(REPORT.as_bytes())).expect("blob key"), REPORT.as_bytes());
    let result = evaluate(&world, &request(Scope::Main, plan(""))).expect("evaluates");
    let decision = only(&result);
    assert_eq!(decision.state, CellState::Rejected, "{decision:?}");
    assert_eq!(codes(decision), ["malformed-record"], "{decision:?}");
}

#[test]
fn a_legacy_pass_never_hides_a_modern_failure() {
    let world = world();
    publish(&world, &Scope::Main, &cell("macos-latest"), &tree(), &[collection("macos-latest", "fail", "modern")], Report::Stored);
    let legacy = store_legacy_receipt(&world);

    let result = evaluate(&world, &request(Scope::Main, plan(""))).expect("evaluates");

    let decision = only(&result);
    assert_ne!(decision.state, CellState::Accepted, "{decision:?}");
    assert!(world.store.gets().contains(&legacy.0), "a failing modern cell still probes legacy");
}

#[test]
fn a_legacy_probe_for_one_cell_leaves_modern_passes_of_its_environment_accepted() {
    let world = world();
    let filter = "test(beta::fast)";
    let narrowed = InputDescriptor::narrowed(&crate::common::test_input(filter), ObjectId(TREE.to_owned()));
    publish(&world, &Scope::Main, &beta("L1"), &narrowed, &[beta_collection("L1", "n", Some(filter))], Report::Stored);
    publish(&world, &Scope::Main, &beta("L2"), &tree(), &[beta_collection("L2", "l2", None)], Report::Stored);
    // Nothing modern exists for alpha, so its L1 probes the receipt.
    let legacy = store_legacy_receipt(&world);

    let result = evaluate(&world, &request(Scope::Main, sibling_plan(filter))).expect("evaluates");

    for decision in &result.decisions {
        assert_eq!(decision.state, CellState::Accepted, "{decision:?}");
    }
    assert!(world.store.gets().contains(&legacy.0), "alpha probed the receipt");
}

#[test]
fn a_legacy_receipt_never_credits_a_narrowed_cell() {
    let world = world();
    store_legacy_receipt(&world);

    let result = evaluate(&world, &request(Scope::Main, sibling_plan("test(beta::fast)"))).expect("evaluates");

    let state = |cell: &CellKey| result.decisions.iter().find(|decision| &decision.cell == cell).expect("decided").state;
    assert_eq!(state(&cell("macos-latest")), CellState::Accepted, "{result:?}");
    assert_ne!(state(&beta("L1")), CellState::Accepted, "a whole-environment receipt never stands in for a narrowed cell: {result:?}");
}
