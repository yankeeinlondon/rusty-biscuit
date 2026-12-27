//! L1: the qualified observations behind each decision, through
//! `EvidenceClient::observe_cells` and `qualification::observation_supersedes`.
//!
//! Records are built through the public contracts, as a writer publishes
//! them, into the in-memory store. Git is a two-commit history (`OLD`, then
//! `HEAD`) whose trees differ but whose gate inputs are equal, so evidence
//! at `OLD` is prior-local proof for `HEAD`; one fake withholds ancestry.
//!
//! That the serialized verify output is unchanged is proved by the existing
//! replay suites (`qualification::replay_*`, `parity::*`, `differential::*`),
//! which compare decision documents and `verify` output byte for byte; here
//! `observe_cells`' decisions are also compared with `evaluate`'s.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::Arc;
use std::time::SystemTime;

use async_trait::async_trait;
use evidence_client::canonical::{Json, load_strict, observation_identity};
use evidence_client::contracts::{
    Attachment, Availability, BlobRef, CellIndex, CellRecord, CellRecordHeader, CollectionGroup, Document,
    ReferenceKind, blob_key,
};
use evidence_client::git_inputs::{GitObjects, ObjectId, RawTreeEntry};
use evidence_client::keys::{InputDescriptor, Keys};
use evidence_client::promotion::{PullRequestFacts, PullRequestPage, ReleaseFacts};
use evidence_client::contracts::{Observation, ReportReference};
use evidence_client::qualification::{
    Availability as Retention, Candidate, CandidateDocument, CellObservations, ObservedCells, Plan, ProofFile,
    QualifiedObservation, Retained, Source, input_descriptors, observation_supersedes, resolve,
};
use evidence_client::storage::ObjectKey;
use evidence_client::{
    CellKey, CellState, Clock, EvidenceClient, EvidenceError, Forge, LocalBytes, RepositoryContext, Scope, Services,
    VerificationRequest,
};
use serde_json::{Value, json};

use crate::common::memory::{MemoryStore, Op};
use crate::common::ready;

const OLD: &str = "1111111111111111111111111111111111111111";
const HEAD: &str = "2222222222222222222222222222222222222222";
const OLD_TREE: &str = "dddddddddddddddddddddddddddddddddddddddd";
const HEAD_TREE: &str = "cccccccccccccccccccccccccccccccccccccccc";
const REPORT: &[u8] = b"<testsuites tests=\"10\"/>";
const LISTING: &[u8] = b"{\"tests\": [\"alpha::tests::broken\"]}";
const FILTER: &str = "test(=alpha::tests::broken)";

// --- Fakes -----------------------------------------------------------------

/// `OLD` <- `HEAD`. Every tree is empty, so both commits have the same gate
/// input identity. Without `ancestry`, no ancestry question has an answer.
struct Git {
    ancestry: bool,
}

fn commit_tree(commit: &str) -> Option<&'static str> {
    match commit {
        OLD => Some(OLD_TREE),
        HEAD => Some(HEAD_TREE),
        _ => None,
    }
}

#[async_trait]
impl GitObjects for Git {
    async fn commit_tree(&self, commit: &ObjectId) -> Result<Option<ObjectId>, EvidenceError> {
        Ok(commit_tree(&commit.0).map(|tree| ObjectId(tree.to_owned())))
    }
    async fn tree(&self, tree: &ObjectId) -> Result<Option<Vec<RawTreeEntry>>, EvidenceError> {
        Ok([OLD_TREE, HEAD_TREE].contains(&tree.0.as_str()).then(Vec::new))
    }
    async fn blob(&self, _: &ObjectId) -> Result<Option<Vec<u8>>, EvidenceError> {
        Ok(None)
    }
    async fn is_ancestor(&self, ancestor: &ObjectId, descendant: &ObjectId) -> Result<Option<bool>, EvidenceError> {
        if !self.ancestry || commit_tree(&ancestor.0).is_none() || commit_tree(&descendant.0).is_none() {
            return Ok(None);
        }
        Ok(Some(ancestor == descendant || (ancestor.0 == OLD && descendant.0 == HEAD)))
    }
}

struct NoForge;

#[async_trait]
impl Forge for NoForge {
    async fn pull_request(&self, _: u64) -> Result<Option<PullRequestFacts>, EvidenceError> {
        panic!("a main observation never asks the forge about a pull request")
    }
    async fn merged_pull_requests(&self, _: Option<&str>) -> Result<PullRequestPage, EvidenceError> {
        panic!("unused")
    }
    async fn branch_head(&self, _: &str) -> Result<Option<ObjectId>, EvidenceError> {
        panic!("unused")
    }
    async fn tag_target(&self, _: &str) -> Result<Option<ObjectId>, EvidenceError> {
        panic!("unused")
    }
    async fn release(&self, _: &str) -> Result<Option<ReleaseFacts>, EvidenceError> {
        panic!("unused")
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
        panic!("observe read the local file {}", path.display())
    }
}

/// Report availability that is never asked: only failures are resolved.
struct Unchecked;

impl Retention for Unchecked {
    fn report(&self, _: &Observation, _: &ReportReference) -> Retained {
        Retained::Unchecked
    }
    fn proof(&self, _: &Observation, _: ProofFile) -> Retained {
        Retained::Unchecked
    }
}

struct World {
    store: Arc<MemoryStore>,
    git: Arc<Git>,
    client: EvidenceClient,
    keys: Keys,
}

fn world(ancestry: bool) -> World {
    let store = Arc::new(MemoryStore::new());
    let git = Arc::new(Git { ancestry });
    let services = Services {
        store: store.clone(),
        git: git.clone(),
        forge: Arc::new(NoForge),
        clock: Arc::new(Never),
        local: Arc::new(Never),
    };
    let context = RepositoryContext::rusty_biscuit();
    World { store, git, keys: Keys::new(&context), client: EvidenceClient::new(context, services) }
}

// --- Plans, observations, and records --------------------------------------

fn lossless(value: &Value) -> Json {
    load_strict(value.to_string().as_bytes(), usize::MAX).expect("loads")
}

fn sha256(bytes: &[u8]) -> String {
    biscuit_hash::sha256_hash_bytes(bytes)
}

fn cell() -> CellKey {
    CellKey { package: "alpha".into(), environment: "macos-latest".into(), gate: "L1".into() }
}

/// One `alpha` macOS L1 cell with a declared input closure, as a plan of
/// `version`, narrowed to `filter` when given.
fn plan(version: u64, filter: Option<&str>) -> Plan {
    let mut planned = json!({"package": "alpha", "environment": "macos-latest", "gate": "L1", "reusable": true});
    if let Some(filter) = filter {
        planned["test_filter"] = json!(filter);
    }
    let plan = json!({
        "schema_version": version,
        "cells": [planned],
        "packages": [{"package": "alpha", "input_paths": ["alpha"]}],
    });
    Plan::from_value(&lossless(&plan), "plan.json").expect("a valid plan")
}

fn request(plan: Plan) -> VerificationRequest {
    VerificationRequest::every_cell(RepositoryContext::rusty_biscuit(), Scope::Main, ObjectId(HEAD.to_owned()), plan)
        .expect("a valid request")
}

/// A complete `alpha` L1 observation from a hook run `run`; `edit` adjusts
/// it before it is identified.
fn observation(outcome: &str, run: &str, edit: impl FnOnce(&mut Value)) -> Value {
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
    let mut observation = json!({
        "base": "a".repeat(40),
        "cell": cell,
        "completion": "complete",
        "producer": {"host": {"kernel": "Darwin 27.0.0", "os": "MacOS", "report_dir": format!("/evidence/{run}")}, "kind": "hook"},
        "reports": [{"bytes": REPORT.len(), "path": "alpha-L1.xml", "sha256": sha256(REPORT), "store": "host-dir"}],
        "scope_identity": "0123456789abcdef",
    });
    edit(&mut observation);
    let body = lossless(&observation).as_object().expect("object").clone();
    observation["observation_id"] = observation_identity(&body).into();
    observation
}

fn id(observation: &Value) -> String {
    observation["observation_id"].as_str().expect("identified").to_owned()
}

fn narrowed(observation: &mut Value) {
    observation["cell"]["test_filter"] = json!(FILTER);
}

/// An observation recorded under an identity key names that identity.
fn keyed(inputs: &InputDescriptor) -> impl Fn(&mut Value) + '_ {
    move |observation| {
        let InputDescriptor::Identity(identity) = inputs else { panic!("an identity key") };
        observation["cell"]["gate_input_identity"] = json!(identity);
    }
}

/// A hosted producer of attempt `attempt` of run 900.
fn hosted(attempt: u64) -> impl Fn(&mut Value) {
    move |observation| {
        let host = observation["producer"]["host"].clone();
        observation["producer"] = json!({
            "kind": "hosted", "workflow": evidence_client::hosted::WORKFLOW_PATH, "run_id": "900",
            "attempt": attempt, "host": host,
        });
    }
}

/// A version-3 collection of `observations` tested at `commit`.
fn collection(commit: &str, observations: &[&Value]) -> Vec<u8> {
    let mut observations = observations.to_vec();
    observations.sort_by_key(|observation| id(observation));
    json!({
        "schema_version": 3, "environment": "macos-latest", "head": commit,
        "tree": commit_tree(commit).expect("a known commit"),
        "observations": observations,
    })
    .to_string()
    .into_bytes()
}

/// The canonical record of `collections` for `alpha/macos-latest/L1` under
/// `inputs`: every report attached as [`REPORT`]'s blob, and an expected
/// listing for an observation whose proof cites [`LISTING`] (whose
/// completion record is recorded as unavailable).
fn record_text(inputs: &InputDescriptor, collections: &[Vec<u8>]) -> String {
    let available = |digest: &str, bytes: usize| {
        Availability::Available(BlobRef { key: blob_key(digest), sha256: digest.to_owned(), bytes: bytes as u64 })
    };
    let mut groups = Vec::new();
    let mut attachments = Vec::new();
    for original in collections {
        let value: Value = serde_json::from_slice(original).expect("json");
        let ids: Vec<String> = value["observations"].as_array().expect("observations").iter().map(id).collect();
        let refs: Vec<&str> = ids.iter().map(String::as_str).collect();
        groups.push(CollectionGroup::from_original(original, &refs).expect("a group"));
        for observation in value["observations"].as_array().expect("observations") {
            attachments.push(Attachment {
                observation_id: id(observation),
                reference_kind: ReferenceKind::Report,
                original_reference: "alpha-L1.xml".to_owned(),
                original_digest: sha256(REPORT),
                availability: available(&sha256(REPORT), REPORT.len()),
            });
            if observation.get("proof").is_some() {
                attachments.push(Attachment {
                    observation_id: id(observation),
                    reference_kind: ReferenceKind::ExpectedListing,
                    original_reference: "alpha-L1.expected.json".to_owned(),
                    original_digest: sha256(LISTING),
                    availability: available(&sha256(LISTING), LISTING.len()),
                });
                attachments.push(Attachment {
                    observation_id: id(observation),
                    reference_kind: ReferenceKind::CompletionRecord,
                    original_reference: "alpha-L1.completion.json".to_owned(),
                    original_digest: "a".repeat(64),
                    availability: Availability::Unavailable { reason: "the run's artifact expired".to_owned() },
                });
            }
        }
    }
    let header = CellRecordHeader {
        repository_id: RepositoryContext::rusty_biscuit().repository_id,
        scope: "main".to_owned(),
        cell: cell(),
        inputs: inputs.segments().expect("segments").join("/"),
    };
    CellRecord::new(header, groups, Vec::new(), attachments).expect("a valid record").to_canonical().expect("canonical")
}

/// Publishes `collections` as the main record under `inputs`, with the
/// report and listing blobs, and returns the index key.
fn publish(world: &World, inputs: &InputDescriptor, collections: &[Vec<u8>]) -> ObjectKey {
    let text = record_text(inputs, collections);
    let digest = sha256(text.as_bytes());
    let revision = world.keys.revision(&Scope::Main, &cell(), inputs, &digest).expect("revision key");
    world.store.insert(&revision.0, text.clone().into_bytes());
    let index = CellIndex {
        revision: revision.0.strip_prefix("rb/").expect("segment").to_owned(),
        sha256: digest,
        bytes: text.len() as u64,
    };
    let index_key = world.keys.cell_index(&Scope::Main, &cell(), inputs).expect("index key");
    world.store.insert(&index_key.0, index.to_canonical().expect("index").into_bytes());
    for bytes in [REPORT, LISTING] {
        world.store.insert(&world.keys.blob(&sha256(bytes)).expect("blob key").0, bytes.to_vec());
    }
    index_key
}

fn tree(commit: &str) -> InputDescriptor {
    InputDescriptor::Tree(ObjectId(commit_tree(commit).expect("a known commit").to_owned()))
}

/// The gate-input identity key of the plan's cell, which `OLD` and `HEAD`
/// share.
fn identity(world: &World, plan: &Plan) -> InputDescriptor {
    let planned = plan.cell(&cell()).expect("planned");
    let head = ObjectId(HEAD.to_owned());
    let descriptors = ready(input_descriptors(world.git.as_ref(), plan, planned, &head, &ObjectId(HEAD_TREE.to_owned())))
        .expect("descriptors");
    descriptors
        .into_iter()
        .find(|descriptor| matches!(descriptor, InputDescriptor::Identity(_)))
        .expect("the closure's identity is provable")
}

fn observe(world: &World, request: &VerificationRequest, retained: &[ObjectKey]) -> Result<ObservedCells, EvidenceError> {
    ready(world.client.observe_cells(request, retained))
}

fn of_cell(observed: &ObservedCells) -> &CellObservations {
    observed.resolution.observations.get(&cell()).expect("the cell has qualifying observations")
}

fn survivors(observations: &CellObservations) -> Vec<&str> {
    observations.survivors().map(|observation| observation.identifier.as_str()).collect()
}

fn find<'a>(observations: &'a CellObservations, identifier: &str) -> &'a QualifiedObservation {
    observations.qualified.iter().find(|observation| observation.identifier == identifier).expect("qualified")
}

// --- Tests -----------------------------------------------------------------

#[test]
fn an_exact_tree_pass_is_qualified_with_its_verified_report_and_the_decision_evaluate_makes() {
    let world = world(true);
    let pass = observation("pass", "run1", |_| {});
    let index = publish(&world, &tree(HEAD), &[collection(HEAD, &[&pass])]);
    let request = request(plan(10, None));

    let observed = observe(&world, &request, &[]).expect("observes");

    let cell_observations = of_cell(&observed);
    assert_eq!(survivors(cell_observations), [id(&pass)]);
    let qualified = find(cell_observations, &id(&pass));
    assert_eq!((qualified.origin.as_str(), qualified.outcome.as_str()), ("local", "pass"));
    assert!(qualified.exact_tree && !qualified.narrowed, "{qualified:?}");
    assert_eq!(qualified.commit, ObjectId(HEAD.to_owned()));
    assert_eq!(qualified.reference, format!("r2:{}#{}", index.0, id(&pass)));
    assert!(matches!(&qualified.source, Source::Record { index_key, .. } if *index_key == index.0));
    let reports = &observed.reports[&id(&pass)];
    assert_eq!(reports.len(), 1);
    assert_eq!((reports[0].reference.as_str(), reports[0].bytes.as_slice()), ("alpha-L1.xml", REPORT));
    assert_eq!(reports[0].key, world.keys.blob(&sha256(REPORT)).expect("blob key"));

    // The same request read by `evaluate` decides identically, so the
    // projections every verify output is serialized from are unchanged.
    let evaluated = ready(world.client.evaluate(&request)).expect("evaluates");
    assert_eq!(observed.result, evaluated);
    assert_eq!(observed.result.decisions[0].state, CellState::Accepted);
}

#[test]
fn a_v8_plan_inherits_proof_from_an_earlier_commit_with_equal_gate_inputs() {
    let world = world(true);
    let plan = plan(8, None);
    let inputs = identity(&world, &plan);
    let pass = observation("pass", "run1", keyed(&inputs));
    publish(&world, &inputs, &[collection(OLD, &[&pass])]);

    let observed = observe(&world, &request(plan), &[]).expect("observes");

    let qualified = find(of_cell(&observed), &id(&pass));
    assert_eq!(qualified.origin, "prior-local");
    assert!(!qualified.exact_tree, "the tested tree is not the head's: {qualified:?}");
    assert_eq!(qualified.commit, ObjectId(OLD.to_owned()));
    assert_eq!(observed.result.decisions[0].state, CellState::Accepted, "{:?}", observed.result.decisions);
}

#[test]
fn narrowed_proof_qualifies_only_on_the_exact_tree() {
    // A record keyed by a narrowed input holds only its own tree, so a
    // narrowed result of another tree is handed to the resolver directly.
    let plan = plan(10, Some(FILTER));
    let head = observation("fail", "run1", narrowed);
    let old = observation("fail", "run2", narrowed);
    let candidate = |commit: &str, observation: &Value| Candidate {
        environment: "macos-latest".to_owned(),
        commit: ObjectId(commit.to_owned()),
        rank: 0,
        source: Source::Note,
        document: CandidateDocument::Value(lossless(
            &serde_json::from_slice::<Value>(&collection(commit, &[observation])).expect("json"),
        )),
        found_for: vec![cell()],
        proofs: BTreeMap::new(),
    };
    let candidates = [candidate(HEAD, &head), candidate(OLD, &old)];
    let wanted = BTreeSet::from([cell()]);

    let resolution =
        ready(resolve(&plan, &ObjectId(HEAD.to_owned()), &wanted, &candidates, &Git { ancestry: true }, &Unchecked))
            .expect("resolves");

    let cell_observations = &resolution.observations[&cell()];
    assert_eq!(cell_observations.qualified.len(), 1, "{cell_observations:?}");
    let qualified = find(cell_observations, &id(&head));
    assert!(qualified.narrowed && qualified.exact_tree, "{qualified:?}");
    assert_eq!(qualified.test_filter, Some(crate::common::test_input(FILTER)));
    assert_eq!(qualified.origin, "local");
    assert!(
        resolution.rejections.iter().any(|rejection| rejection.message.starts_with("gate-inputs-changed:")),
        "the earlier narrowed result is refused: {:?}",
        resolution.rejections
    );
}

#[test]
fn unordered_attempts_of_one_commit_all_stay_in_the_frontier() {
    let world = world(true);
    let failure = observation("fail", "run1", |_| {});
    let pass = observation("pass", "run2", |_| {});
    publish(&world, &tree(HEAD), &[collection(HEAD, &[&failure]), collection(HEAD, &[&pass])]);

    let observed = observe(&world, &request(plan(10, None)), &[]).expect("observes");

    let cell_observations = of_cell(&observed);
    let mut frontier = survivors(cell_observations);
    frontier.sort_unstable();
    let mut expected = [id(&failure), id(&pass)];
    expected.sort_unstable();
    assert_eq!(frontier, expected);
    assert!(observed.resolution.conflicts.contains(&cell()), "the projection still reports the conflict");
}

#[test]
fn an_explicit_retry_supersedes_its_predecessor() {
    let world = world(true);
    let failure = observation("fail", "run1", |_| {});
    let retry = observation("pass", "run2", |observation| observation["retry_of"] = json!(id(&failure)));
    publish(&world, &tree(HEAD), &[collection(HEAD, &[&failure, &retry])]);

    let observed = observe(&world, &request(plan(10, None)), &[]).expect("observes");

    let cell_observations = of_cell(&observed);
    assert_eq!(cell_observations.qualified.len(), 2, "both attempts qualified before ordering");
    assert_eq!(survivors(cell_observations), [id(&retry)]);
    assert_eq!(find(cell_observations, &id(&retry)).retries, [id(&failure)]);
    let (newer, older) = (find(cell_observations, &id(&retry)), find(cell_observations, &id(&failure)));
    assert!(ready(observation_supersedes(newer, older, world.git.as_ref())).expect("orders"));
    assert!(!ready(observation_supersedes(older, newer, world.git.as_ref())).expect("orders"));
}

#[test]
fn a_failure_whose_attachments_expired_stays_visible_without_bytes() {
    let world = world(true);
    let proof = json!({
        "nextest_version": "0.9.100", "target": "aarch64-apple-darwin",
        "expected_listing_digest": sha256(LISTING), "completion_record_digest": "a".repeat(64),
    });
    let failure = observation("fail", "run1", |observation| {
        hosted(1)(observation);
        observation["proof"] = proof;
    });
    publish(&world, &tree(HEAD), &[collection(HEAD, &[&failure])]);
    let request = request(plan(10, None));

    let retained = observe(&world, &request, &[]).expect("observes");
    assert_eq!(retained.reports[&id(&failure)][0].bytes, REPORT, "a failure's report is read too");
    assert_eq!(retained.listings[&id(&failure)].bytes, LISTING);

    world.store.with(|objects| {
        objects.remove(&world.keys.blob(&sha256(REPORT)).expect("blob key").0);
        objects.remove(&world.keys.blob(&sha256(LISTING)).expect("blob key").0);
    });
    let expired = observe(&world, &request, &[]).expect("observes");

    let qualified = find(of_cell(&expired), &id(&failure));
    assert_eq!(qualified.outcome, "fail");
    assert_eq!(qualified.cell_entry.get("failed_tests"), Some(&lossless(&json!(["alpha::tests::broken"]))));
    assert!(expired.reports.is_empty() && expired.listings.is_empty(), "no bytes once expired");
    assert!(expired.result.failures.contains(&cell()), "the failure still blocks");
}

#[test]
fn an_index_swapped_between_reads_is_read_again_and_never_returned_stale() {
    let world = world(true);
    let pass = observation("pass", "run1", |_| {});
    let index = publish(&world, &tree(HEAD), &[collection(HEAD, &[&pass])]);
    let request = request(plan(10, None));
    let rewrite = |objects: &mut crate::common::memory::Objects, key: &str| {
        let bytes = objects.bytes(key).expect("present");
        objects.insert(key, bytes);
        None
    };

    // The index is rewritten after the round's first listing found it.
    let key = index.0.clone();
    world.store.hook(Op::Get, &index.0, 1, move |objects| rewrite(objects, &key));
    let observed = observe(&world, &request, &[]).expect("a stable second round");
    assert_eq!(observed.result.rounds, 2);
    let version = world.store.with(|objects| objects.etag(&index.0));
    let consulted = observed.result.consulted.iter().find(|read| read.key == index).expect("consulted");
    assert_eq!(consulted.etag, version, "the rechecked version is the one returned");

    let key = index.0.clone();
    world.store.hook(Op::Get, &index.0, u32::MAX, move |objects| rewrite(objects, &key));
    let churn = observe(&world, &request, &[]);
    assert!(matches!(churn, Err(EvidenceError::Unavailable(_))), "{churn:?}");
}

#[test]
fn without_git_ancestry_attempts_on_different_commits_stay_unordered() {
    let plan = plan(10, None);
    let inputs = identity(&world(true), &plan);
    let failure = observation("fail", "run1", keyed(&inputs));
    let pass = observation("pass", "run2", |_| {});
    let decide = |ancestry: bool| {
        let world = world(ancestry);
        publish(&world, &inputs, &[collection(OLD, &[&failure])]);
        publish(&world, &tree(HEAD), &[collection(HEAD, &[&pass])]);
        let observed = observe(&world, &request(plan.clone()), &[]).expect("observes");
        let mut frontier: Vec<String> = survivors(of_cell(&observed)).into_iter().map(str::to_owned).collect();
        frontier.sort_unstable();
        frontier
    };

    assert_eq!(decide(true), [id(&pass)], "control: the head's pass descends from the failure");
    let mut both = vec![id(&failure), id(&pass)];
    both.sort_unstable();
    assert_eq!(decide(false), both, "missing ancestry orders nothing");
}

#[test]
fn a_retained_index_key_is_read_at_its_own_revision_and_grants_no_credit() {
    let world = world(true);
    // The finding's original record, under a key the head no longer probes.
    let other_inputs = InputDescriptor::Identity("e".repeat(64));
    let failure = observation("fail", "run1", keyed(&other_inputs));
    let pass = observation("pass", "run2", keyed(&other_inputs));
    let retained = publish(&world, &other_inputs, &[collection(OLD, &[&failure]), collection(OLD, &[&pass])]);

    let observed = observe(&world, &request(plan(10, None)), std::slice::from_ref(&retained)).expect("observes");

    assert!(observed.resolution.observations.is_empty() && observed.resolution.accepted.is_empty());
    assert_eq!(observed.result.decisions[0].state, CellState::Missing);
    let [record] = observed.retained.as_slice() else { panic!("one retained record: {:?}", observed.retained) };
    assert_eq!(record.index, retained);
    assert_eq!(record.coordinates.inputs, other_inputs);
    let mut identifiers: Vec<&str> = record.observations.iter().map(|observation| observation.identifier.as_str()).collect();
    identifiers.sort_unstable();
    let mut expected = [id(&failure), id(&pass)];
    expected.sort_unstable();
    assert_eq!(identifiers, expected);
    assert!(record.observations.iter().all(|observation| observation.origin == "retained" && !observation.exact_tree));
    assert_eq!(observed.reports[&id(&failure)][0].bytes, REPORT);
    assert!(observed.result.consulted.iter().any(|read| read.key == retained), "the retained key is rechecked");

    let absent = world.keys.cell_index(&Scope::Main, &cell(), &InputDescriptor::Identity("f".repeat(64))).expect("key");
    let observed = observe(&world, &request(plan(10, None)), std::slice::from_ref(&absent)).expect("observes");
    assert!(observed.retained[0].observations.is_empty());
    assert!(observed.retained[0].problems[0].starts_with("retained-record-absent:"), "{:?}", observed.retained);
}

#[test]
fn only_main_reads_and_main_index_keys_are_observed() {
    let world = world(true);
    let pull = VerificationRequest::every_cell(
        RepositoryContext::rusty_biscuit(),
        Scope::PullRequest(7),
        ObjectId(HEAD.to_owned()),
        plan(10, None),
    )
    .expect("a valid request");
    assert!(matches!(observe(&world, &pull, &[]), Err(EvidenceError::InvalidInput(_))));

    let request = request(plan(10, None));
    let pull_index = world.keys.cell_index(&Scope::PullRequest(7), &cell(), &tree(HEAD)).expect("key");
    let blob = world.keys.blob(&sha256(REPORT)).expect("key");
    for key in [pull_index, blob, ObjectKey("rb/main/not-an-index".to_owned())] {
        let refused = observe(&world, &request, std::slice::from_ref(&key));
        assert!(matches!(refused, Err(EvidenceError::InvalidInput(_))), "{}: {refused:?}", key.0);
    }
    assert_eq!(world.store.calls().len(), 0, "refused before any read");
}

#[test]
fn qualified_observations_carry_their_hosted_attempt() {
    let world = world(true);
    let (first, second) = (observation("fail", "run1", hosted(1)), observation("fail", "run1", hosted(2)));
    publish(&world, &tree(HEAD), &[collection(HEAD, &[&first]), collection(HEAD, &[&second])]);

    let observed = observe(&world, &request(plan(10, None)), &[]).expect("observes");

    let cell_observations = of_cell(&observed);
    assert_eq!(survivors(cell_observations), [id(&second)], "a later attempt of the same run supersedes");
    let attempt = find(cell_observations, &id(&second)).hosted.as_ref().expect("a hosted attempt");
    assert_eq!((attempt.run_id.as_str(), attempt.attempt), ("900", 2));
}
