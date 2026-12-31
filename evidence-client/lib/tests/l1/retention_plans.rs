//! L1: a sweep's classification of `plans/` through the public
//! `certify_retention`, and a protected writer's repair of the plan it
//! cites, over the conditional in-memory store.
//!
//! Lookup records are grouped by repository, integration ref, event,
//! request mode, and exact base, and superseded by a strict descendant head
//! in their group; plan bytes go only when nothing cites them in two sweeps
//! a day apart. Every interleaving is a `MemoryStore` hook and every
//! passage of time the injected clock; nothing sleeps.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use async_trait::async_trait;
use evidence_client::contracts::{CellOutcome, Document, PlanCoverage, PromotedCell, PromotionBoundary};
use evidence_client::git_inputs::ObjectId;
use evidence_client::keys::Keys;
use evidence_client::plan_contract::PolicyDate;
use evidence_client::plan_contract::transport::{
    BUILD_KEY_VERSION, ChangeInventory, CommitPlan, ConflictingSelection, DiffKind, PlanConflict, PlanningContext, Producer,
    ProducerKind, SelectionClaim,
};
use evidence_client::promotion::{PromotionRequest, PullRequestFacts, PullRequestPage, ReleaseFacts};
use evidence_client::retention::{RetentionCertificate, RetentionRequest, SUPERSEDED_PLAN_DAYS};
use evidence_client::storage::plans::get_lookup;
use evidence_client::{CellKey, Clock, EvidenceClient, EvidenceError, Forge, LocalBytes, RepositoryContext, Services};

use crate::common::memory::{Fault, MemoryStore, Op};
use crate::common::{Commits, ready};

/// 2026-11-15T00:00:00Z.
const T0: u64 = 1_794_700_800;
const HOUR: u64 = 3600;
const DAY: u64 = 24 * HOUR;
const TREE: &str = "3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c";

/// Commit `n` of the linear history `c1 <- c2 <- ... <- c9`.
fn commit(n: u8) -> String {
    format!("{n:x}").repeat(40)
}

/// A root commit that shares no history with `c1..c9`.
const UNRELATED: &str = "abababababababababababababababababababab";

fn history() -> Commits {
    let mut commits: BTreeMap<String, (String, Vec<String>)> = (1..=9u8)
        .map(|n| (commit(n), (TREE.to_owned(), if n == 1 { Vec::new() } else { vec![commit(n - 1)] })))
        .collect();
    commits.insert(UNRELATED.to_owned(), (TREE.to_owned(), Vec::new()));
    Commits(commits)
}

struct TestClock(Mutex<u64>);

impl Clock for TestClock {
    fn now(&self) -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_secs(*self.0.lock().expect("lock"))
    }
}

/// No pull request was ever merged; main is at `c3`.
struct Quiet;

#[async_trait]
impl Forge for Quiet {
    async fn pull_request(&self, _: u64) -> Result<Option<PullRequestFacts>, EvidenceError> {
        Ok(None)
    }
    async fn merged_pull_requests(&self, _: Option<&str>) -> Result<PullRequestPage, EvidenceError> {
        Ok(PullRequestPage { pulls: Vec::new(), next: None })
    }
    async fn branch_head(&self, _: &str) -> Result<Option<ObjectId>, EvidenceError> {
        Ok(Some(ObjectId(commit(3))))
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

fn context() -> RepositoryContext {
    RepositoryContext::rusty_biscuit()
}

fn keys() -> Keys {
    Keys::new(&context())
}

struct World {
    store: Arc<MemoryStore>,
    clock: Arc<TestClock>,
    client: EvidenceClient,
}

fn world_on(store: MemoryStore) -> World {
    let store = Arc::new(store);
    let clock = Arc::new(TestClock(Mutex::new(T0)));
    let services = Services {
        store: store.clone(),
        git: Arc::new(history()),
        forge: Arc::new(Quiet),
        clock: clock.clone(),
        local: Arc::new(NoLocal),
    };
    World { store, clock, client: EvidenceClient::new(context(), services) }
}

fn world() -> World {
    world_on(MemoryStore::new())
}

impl World {
    fn sweep(&self, at: u64) -> Result<RetentionCertificate, EvidenceError> {
        *self.clock.0.lock().expect("lock") = at;
        ready(self.client.certify_retention(&RetentionRequest::sweep(context())))
    }

    fn sweep_at(&self, at: u64) -> RetentionCertificate {
        self.sweep(at).expect("the sweep completes")
    }

    fn has(&self, key: &str) -> bool {
        self.store.bytes(key).is_some()
    }

    /// Stores plan bytes and returns their key and digest.
    fn plan(&self, name: &str) -> (String, String) {
        let bytes = format!("{{\"plan\":\"{name}\"}}");
        let sha = sha256(bytes.as_bytes());
        let key = keys().plan(&sha).expect("plan key").0;
        self.store.insert(&key, bytes);
        (key, sha)
    }

    /// Stores `lookup`'s record and returns its key.
    fn publish(&self, lookup: &Lookup) -> String {
        self.store.insert(&lookup.key, lookup.bytes.clone());
        lookup.key.clone()
    }
}

fn sha256(bytes: &[u8]) -> String {
    biscuit_hash::sha256_hash_bytes(bytes)
}

fn plans(certificate: &RetentionCertificate) -> &PlanCoverage {
    certificate.plans.as_ref().expect("a sweep covers plans")
}

fn deleted(certificate: &RetentionCertificate) -> Vec<&str> {
    certificate.deleted.iter().map(|entry| entry.key.as_str()).collect()
}

// --- Lookup records ----------------------------------------------------------------

/// One lookup record's identity and bytes.
struct Lookup {
    context: String,
    key: String,
    bytes: Vec<u8>,
}

/// What distinguishes one test lookup from another.
struct Shape {
    head: String,
    base: Option<String>,
    integration_ref: &'static str,
    /// Splits two lookups of one group and head into separate contexts.
    all_environments: bool,
}

fn shape(head: u8, base: u8) -> Shape {
    Shape { head: commit(head), base: Some(commit(base)), integration_ref: "refs/heads/main", all_environments: false }
}

fn lookup(shape: &Shape, selection: &str, started_at: u64) -> Lookup {
    let (diff_kind, inventory) = match shape.base {
        Some(_) => (DiffKind::Computed, ChangeInventory::new(&["alpha/src/lib.rs".to_owned()], &[], &[])),
        None => (DiffKind::UnavailableBase, ChangeInventory::new(&[], &[], &[])),
    };
    let planning = PlanningContext {
        repository_id: context().repository_id,
        integration_ref: shape.integration_ref.to_owned(),
        base: shape.base.clone().map(ObjectId),
        head: ObjectId(shape.head.clone()),
        tree: ObjectId(TREE.to_owned()),
        diff_kind,
        change_inventory_sha256: inventory.sha256(),
        event: "push".to_owned(),
        request_mode: None,
        full_workspace: false,
        all_environments: shape.all_environments,
        environments: Vec::new(),
        whole_run_proof: None,
        planner_policy_sha256: "5e".repeat(32),
        approval_state_sha256: "6f".repeat(32),
        post_merge_proof: None,
        resolved_plan_version: 11,
        build_key_version: BUILD_KEY_VERSION,
    };
    let claim = SelectionClaim {
        context: planning,
        selection_sha256: selection.to_owned(),
        selection_bytes: 64,
        policy_evaluated_on: PolicyDate::parse("2026-11-14").expect("date"),
        next_policy_boundary: None,
        exclusion_expiries: Vec::new(),
    };
    let envelope =
        claim.publish(Producer { kind: ProducerKind::WorkflowRun, id: format!("{started_at}/1"), started_at });
    let context = envelope.context_sha256().expect("digest");
    let key = keys().plan_context(&context).expect("lookup key").0;
    Lookup { context, key, bytes: envelope.to_canonical().expect("a valid lookup").into_bytes() }
}

/// A completed promotion boundary at `c<head>` that cites the plan `sha`.
fn boundary(head: u8, sha: &str) -> (String, Vec<u8>) {
    let boundary = PromotionBoundary {
        repository_id: context().repository_id,
        head: commit(head),
        previous: None,
        plan_sha256: sha.to_owned(),
        pull_requests: Vec::new(),
        cells: vec![PromotedCell {
            cell: CellKey { package: "alpha".into(), environment: "macos-latest".into(), gate: "L1".into() },
            outcome: CellOutcome::Missing,
        }],
        sources: Vec::new(),
    };
    let key = keys().promotion(&ObjectId(commit(head))).expect("key").0;
    (key, boundary.to_canonical().expect("a valid boundary").into_bytes())
}

/// A historical coverage certification of `wsl2-ubuntu`, which cites the
/// plan `sha` by its key alone.
fn certification(sha: &str) -> String {
    keys().anchor_certification("wsl2-ubuntu", &"a".repeat(64), sha).expect("certification key").0
}

// --- Supersession -------------------------------------------------------------------

#[test]
fn plans_on_the_same_head_never_supersede_each_other() {
    let world = world();
    let (_, sha) = world.plan("selection");
    let first = world.publish(&lookup(&shape(2, 1), &sha, T0));
    let second = world.publish(&lookup(&Shape { all_environments: true, ..shape(2, 1) }, &sha, T0 + HOUR));

    world.sweep_at(T0);
    let later = world.sweep_at(T0 + 30 * DAY);

    assert!(world.has(&first) && world.has(&second));
    assert_eq!(plans(&later).lookups.retained, 2, "{later:?}");
    assert_eq!(plans(&later).lookups.superseded + plans(&later).lookups.deleted, 0);
}

#[test]
fn plans_on_unrelated_histories_never_supersede_each_other() {
    let world = world();
    let (_, sha) = world.plan("selection");
    let ours = world.publish(&lookup(&shape(2, 1), &sha, T0));
    let unrelated = Shape { head: UNRELATED.to_owned(), ..shape(2, 1) };
    let theirs = world.publish(&lookup(&unrelated, &sha, T0));

    world.sweep_at(T0);
    let later = world.sweep_at(T0 + 30 * DAY);

    assert!(world.has(&ours) && world.has(&theirs));
    assert_eq!(plans(&later).lookups.retained, 2, "{later:?}");
}

#[test]
fn plans_on_a_different_integration_base_never_supersede() {
    let world = world();
    let (_, sha) = world.plan("selection");
    let older = world.publish(&lookup(&shape(2, 1), &sha, T0));
    let newer = world.publish(&lookup(&shape(4, 2), &sha, T0));
    let other_ref = world.publish(&lookup(&Shape { integration_ref: "refs/heads/next", ..shape(5, 1) }, &sha, T0));

    world.sweep_at(T0);
    let later = world.sweep_at(T0 + 30 * DAY);

    assert!(world.has(&older) && world.has(&newer) && world.has(&other_ref));
    assert_eq!(plans(&later).lookups.retained, 3, "{later:?}");
}

/// `c2` and `c3` both descend from `c1`; `c2`'s run started first, so the
/// period runs from it, and `c3` supersedes `c2` only from its later start.
#[test]
fn plans_with_two_successors_are_superseded_from_the_earliest_start() {
    let world = world();
    let (_, sha) = world.plan("selection");
    let oldest = world.publish(&lookup(&shape(1, 1), &sha, T0 - DAY));
    let middle = world.publish(&lookup(&shape(2, 1), &sha, T0));
    let newest = world.publish(&lookup(&shape(3, 1), &sha, T0 + 5 * DAY));

    let first = world.sweep_at(T0);
    assert_eq!(plans(&first).lookups.superseded, 2, "{first:?}");
    let due = world.sweep_at(T0 + SUPERSEDED_PLAN_DAYS * DAY);

    assert_eq!(deleted(&due), [oldest.as_str()]);
    assert!(world.has(&middle) && world.has(&newest));
    assert_eq!(plans(&due).lookups, evidence_client::contracts::LookupCounts { retained: 1, superseded: 1, protected: 0, deleted: 1 });
}

/// The fork of the store after the first sweep, as a second world.
fn fork(world: &World) -> World {
    world_on(world.store.fork())
}

#[test]
fn plans_superseded_14_days_ago_are_deleted_and_13_days_23_hours_are_kept() {
    let world = world();
    let (selection, sha) = world.plan("selection");
    let older = lookup(&shape(1, 1), &sha, T0 - DAY);
    world.publish(&older);
    world.publish(&lookup(&shape(2, 1), &sha, T0));
    world.sweep_at(T0 + DAY);
    let early = fork(&world);

    let kept = early.sweep_at(T0 + 14 * DAY - HOUR);
    assert!(early.has(&older.key), "{kept:?}");
    assert_eq!(plans(&kept).lookups.superseded, 1);

    let due = world.sweep_at(T0 + 14 * DAY);
    assert_eq!(deleted(&due), [older.key.as_str()]);
    // The pruned lookup now reads as absent: a lookup miss, so fresh
    // selection schedules whatever the head needs (the planner's side of
    // that is tested with the planner).
    assert!(ready(get_lookup(world.store.as_ref(), &keys(), &older.context)).expect("reads").is_none());
    // Its selection is still named by the newer lookup.
    assert!(world.has(&selection));
}

#[test]
fn deleting_the_intermediate_successor_does_not_reset_supersession() {
    let world = world();
    let (_, sha) = world.plan("selection");
    let oldest = world.publish(&lookup(&shape(1, 1), &sha, T0 - DAY));
    let middle = world.publish(&lookup(&shape(2, 1), &sha, T0));
    world.publish(&lookup(&shape(3, 1), &sha, T0 + 10 * DAY));
    world.sweep_at(T0 + DAY);

    // The intermediate successor goes (as its own supersession would
    // eventually delete it); only `c3`, started ten days later, remains.
    world.store.with(|objects| objects.remove(&middle));
    let carried = world.sweep_at(T0 + 2 * DAY + HOUR);
    assert!(world.has(&oldest), "{carried:?}");
    let due = world.sweep_at(T0 + SUPERSEDED_PLAN_DAYS * DAY);

    assert_eq!(deleted(&due), [oldest.as_str()], "the period still runs from c2's start");
}

#[test]
fn conflict_markers_are_never_deleted() {
    let world = world();
    let (_, sha) = world.plan("selection");
    let older = lookup(&shape(1, 1), &sha, T0 - DAY);
    world.publish(&older);
    world.publish(&lookup(&shape(2, 1), &sha, T0));
    let producer = |started_at: u64| Producer { kind: ProducerKind::WorkflowRun, id: format!("{started_at}/1"), started_at };
    let marker = PlanConflict {
        context_sha256: older.context.clone(),
        published: ConflictingSelection { selection_sha256: sha.clone(), producer: producer(T0 - DAY) },
        conflicting: ConflictingSelection { selection_sha256: "9c".repeat(32), producer: producer(T0 - DAY + HOUR) },
        recorded_at: T0 - DAY + 2 * HOUR,
    };
    let marker_key = keys().plan_conflict(&older.context).expect("marker key").0;
    world.store.insert(&marker_key, marker.to_canonical().expect("a valid marker"));

    world.sweep_at(T0);
    let due = world.sweep_at(T0 + 20 * DAY);
    let after = world.sweep_at(T0 + 40 * DAY);

    assert_eq!(deleted(&due), [older.key.as_str()]);
    assert!(world.has(&marker_key), "the marker fences its context");
    assert_eq!((plans(&due).conflicts, plans(&after).conflicts), (1, 1));
    assert!(after.deleted.is_empty());
}

// --- Plan bytes ---------------------------------------------------------------------

#[test]
fn plans_cited_only_by_digest_are_kept() {
    let world = world();
    let (promoted, promoted_sha) = world.plan("promoted");
    let (certified, certified_sha) = world.plan("certified");
    let (key, bytes) = boundary(2, &promoted_sha);
    world.store.insert(&key, bytes);
    world.store.insert(&certification(&certified_sha), "{}");

    world.sweep_at(T0);
    let later = world.sweep_at(T0 + 2 * DAY);

    assert!(world.has(&promoted) && world.has(&certified), "{later:?}");
    assert_eq!(plans(&later).bytes.cited, 2);
    assert!(later.preserved.iter().any(|entry| entry.key == promoted));
}

#[test]
fn a_commit_s_list_is_kept_and_a_record_naming_another_commit_withholds_every_plan_deletion() {
    let world = world();
    let (list, sha) = world.plan("list");
    let record = CommitPlan { head: ObjectId(commit(1)), plan_sha256: sha, recorded_at: T0 };
    let key = keys().commit_plan(&commit(1)).expect("key").0;
    world.store.insert(&key, record.to_canonical().expect("valid"));

    world.sweep_at(T0);
    let later = world.sweep_at(T0 + 40 * DAY);
    assert!(world.has(&list) && world.has(&key), "{later:?}");
    assert_eq!(plans(&later).bytes.cited, 1);
    assert!(later.preserved.iter().any(|entry| entry.key == key));

    let foreign = keys().commit_plan(&commit(2)).expect("key").0;
    world.store.insert(&foreign, record.to_canonical().expect("valid"));
    let withheld = world.sweep_at(T0 + 42 * DAY);
    assert!(plans(&withheld).withheld.iter().any(|why| why.contains(&foreign)), "{withheld:?}");
}

/// The production rollout records this certificate before plan publication
/// starts, so a clean store must certify complete coverage: nothing withheld.
#[test]
fn a_clean_store_is_certified_with_nothing_withheld_and_every_plan_counted() {
    let world = world();
    let (selection, selection_sha) = world.plan("selection");
    let (promoted, promoted_sha) = world.plan("promoted");
    let published = world.publish(&lookup(&shape(2, 1), &selection_sha, T0));
    let (key, bytes) = boundary(3, &promoted_sha);
    world.store.insert(&key, bytes);

    let certificate = world.sweep_at(T0);

    let coverage = plans(&certificate);
    assert_eq!(coverage.withheld, Vec::<String>::new(), "{certificate:?}");
    assert_eq!((coverage.lookups.retained, coverage.lookups.deleted, coverage.conflicts), (1, 0, 0), "{coverage:?}");
    assert_eq!((coverage.bytes.cited, coverage.bytes.unreferenced, coverage.bytes.deleted), (2, 0, 0), "{coverage:?}");
    assert!(certificate.complete && certificate.deleted.is_empty(), "{certificate:?}");
    assert_eq!(certificate.preserved.len(), 3, "the lookup and both plans: {certificate:?}");
    assert!(world.has(&selection) && world.has(&promoted) && world.has(&published));
}

#[test]
fn orphan_uploads_are_marked_first_and_deleted_a_day_later() {
    let world = world();
    let (orphan, _) = world.plan("orphan");

    let first = world.sweep_at(T0);
    assert_eq!(plans(&first).bytes.unreferenced, 1);
    let soon = world.sweep_at(T0 + DAY - HOUR);
    assert!(world.has(&orphan), "{soon:?}");
    let (late, _) = world.plan("uploaded after the first sweep");
    let second = world.sweep_at(T0 + DAY);
    assert_eq!(deleted(&second), [orphan.as_str()]);
    assert!(world.has(&late), "first seen unreferenced now");
    let third = world.sweep_at(T0 + 2 * DAY);
    assert_eq!(deleted(&third), [late.as_str()]);
}

#[test]
fn a_selection_is_kept_until_its_lookup_is_gone_for_two_sweeps() {
    let world = world();
    let (old_selection, old_sha) = world.plan("old selection");
    let (_, new_sha) = world.plan("new selection");
    world.publish(&lookup(&shape(1, 1), &old_sha, T0 - DAY));
    world.publish(&lookup(&shape(2, 1), &new_sha, T0));
    world.sweep_at(T0);

    let lookup_goes = world.sweep_at(T0 + 14 * DAY);
    assert_eq!(lookup_goes.deleted.len(), 1, "only the lookup: {lookup_goes:?}");
    assert!(world.has(&old_selection));
    let bytes_go = world.sweep_at(T0 + 15 * DAY);
    assert_eq!(deleted(&bytes_go), [old_selection.as_str()]);
}

#[test]
fn a_partial_listing_of_plans_deletes_nothing() {
    let world = world();
    let (orphan, _) = world.plan("orphan");
    world.sweep_at(T0);
    world.store.hook(Op::List, "rb/plans/", 1, |_| {
        Some(Fault::Fail(EvidenceError::Unavailable("503: the listing page was not served".to_owned())))
    });

    let error = world.sweep(T0 + DAY).expect_err("an incomplete listing fails the sweep");

    assert!(matches!(error, EvidenceError::Unavailable(_)), "{error:?}");
    assert!(world.has(&orphan));
    assert_eq!(world.sweep_at(T0 + DAY + HOUR).deleted.len(), 1, "the next complete sweep deletes it");
}

/// Calls `insert` on the `n`th listing of `prefix` (1-based), before it is
/// served.
fn on_listing(world: &World, prefix: &str, n: usize, insert: impl Fn(&mut crate::common::memory::Objects) + Send + 'static) {
    let mut calls = 0;
    world.store.hook(Op::List, prefix, u32::MAX, move |objects| {
        calls += 1;
        if calls == n {
            insert(objects);
        }
        None
    });
}

#[test]
fn a_citation_written_during_the_sweep_keeps_the_bytes() {
    let world = world();
    let (orphan, sha) = world.plan("orphan");
    world.sweep_at(T0);
    // The third listing of `rb/promotions/` (after the pin scan's and the
    // classification's) is the plan recheck's, once the bytes were found
    // due.
    let (key, bytes) = boundary(2, &sha);
    on_listing(&world, "rb/promotions/", 3, move |objects| {
        objects.insert(&key, bytes.clone());
    });

    let sweep = world.sweep_at(T0 + DAY);

    assert!(world.has(&orphan), "{sweep:?}");
    assert!(sweep.deleted.is_empty());
}

#[test]
fn a_lookup_written_during_the_sweep_keeps_the_selection() {
    let world = world();
    let (orphan, sha) = world.plan("selection uploaded before its lookup");
    world.sweep_at(T0);
    let late = lookup(&shape(2, 1), &sha, T0 + DAY);
    on_listing(&world, "rb/plans/", 2, move |objects| {
        objects.insert(&late.key, late.bytes.clone());
    });

    let sweep = world.sweep_at(T0 + DAY);

    assert!(world.has(&orphan), "{sweep:?}");
    assert!(sweep.deleted.is_empty());
}

#[test]
fn a_partial_deletion_is_recorded_and_the_next_sweep_finishes_it() {
    let world = world();
    let (first, _) = world.plan("first orphan");
    let (second, _) = world.plan("second orphan");
    let (earlier, later) = if first < second { (first, second) } else { (second, first) };
    world.sweep_at(T0);
    world.store.hook(Op::Delete, &later, 1, |_| {
        Some(Fault::Fail(EvidenceError::Unavailable("503: the delete was not served".to_owned())))
    });

    let partial = world.sweep_at(T0 + DAY);
    assert_eq!(deleted(&partial), [earlier.as_str()]);
    assert!(partial.sweep.is_none(), "the pointer stays on the baseline");
    assert!(!plans(&partial).withheld.is_empty() && world.has(&later));

    let finished = world.sweep_at(T0 + DAY + HOUR);
    assert_eq!(deleted(&finished), [later.as_str()]);
}

#[test]
fn an_unreadable_lookup_protects_every_plan_and_nothing_else() {
    let world = world();
    let (orphan, _) = world.plan("orphan");
    let (_, sha) = world.plan("selection");
    let older = world.publish(&lookup(&shape(1, 1), &sha, T0 - 20 * DAY));
    world.publish(&lookup(&shape(2, 1), &sha, T0 - 20 * DAY));
    let garbled = keys().plan_context(&"0".repeat(64)).expect("lookup key").0;
    world.store.insert(&garbled, "{\"kind\":\"plan_context\"");
    let stray = keys().blob(&"b".repeat(64)).expect("blob key").0;
    world.store.insert(&stray, "stray");
    world.sweep_at(T0);

    let sweep = world.sweep_at(T0 + DAY);

    assert!(world.has(&orphan) && world.has(&older) && world.has(&garbled));
    assert_eq!(deleted(&sweep), [stray.as_str()], "blob retention goes ahead: {sweep:?}");
    let coverage = plans(&sweep);
    assert!(coverage.withheld.iter().any(|reason| reason.contains(&garbled)), "{coverage:?}");
    assert_eq!((coverage.lookups.protected, coverage.bytes.protected), (2, 1));
}

#[test]
fn a_plan_supersession_survives_in_the_stored_sweep_and_certificate() {
    let world = world();
    let (_, sha) = world.plan("selection");
    world.publish(&lookup(&shape(1, 1), &sha, T0 - DAY));
    world.publish(&lookup(&shape(2, 1), &sha, T0));

    let sweep = world.sweep_at(T0);

    let stored = evidence_client::contracts::StoredCertificate::load(&world.store.bytes(&sweep.key.0).expect("stored")).expect("valid");
    assert_eq!(stored.plans.as_ref(), sweep.plans.as_ref());
    assert_eq!(stored.schema_version(), 2);
    let manifest = world.store.bytes(&sweep.sweep.expect("recorded").0).expect("manifest");
    let manifest = evidence_client::contracts::SweepManifest::load(&manifest).expect("valid");
    assert_eq!(manifest.schema_version(), 3);
    assert_eq!(manifest.plans.expect("version 3 covers plans").superseded.len(), 1);
}

// --- A protected writer's repair ---------------------------------------------------

/// A sweep deletes the plan between a promotion boundary's write and the
/// promoter's check of it; the promoter restores the bytes before it
/// reports the boundary, so the citation never dangles.
#[test]
fn a_promoter_restores_the_plan_a_sweep_deleted_after_the_boundary_was_written() {
    let world = world();
    let plan = br#"{"schema_version":10,"packages":[],"cells":[]}"#.to_vec();
    let key = keys().plan(&sha256(&plan)).expect("plan key").0;
    let removed = key.clone();
    world.store.hook(Op::Head, &key, 1, move |objects| {
        objects.remove(&removed);
        None
    });
    let request = PromotionRequest::every_cell(context(), ObjectId(commit(3)), &plan, "plan.json").expect("a request");

    let boundary = ready(world.client.promote(&request)).expect("promotion completes");

    assert_eq!(boundary.plan_sha256, sha256(&plan));
    assert_eq!(world.store.bytes(&key).as_deref(), Some(plan.as_slice()), "the cited plan was restored");
    let puts = world.store.calls().iter().filter(|(op, called)| *op == Op::PutCreate && *called == key).count();
    assert_eq!(puts, 2, "stored once, then restored");
}

// --- Documents -----------------------------------------------------------------------

#[test]
fn plan_retention_documents_refuse_invalid_shapes() {
    use evidence_client::contracts::{DocumentError, PlanSupersessionPage, StoredCertificate, SweepManifest};
    let invalid = |text: &str| PlanSupersessionPage::load(text.as_bytes()).is_err();
    let entry = |context: &str, successor: &str| format!(r#"{{"context":"{context}","started_at":5,"successor":"{successor}"}}"#);
    let page = |entries: &[String]| format!(r#"{{"entries":[{}],"kind":"plan_supersession_page","schema_version":1}}"#, entries.join(","));
    let (a, b, c) = ("a".repeat(64), "b".repeat(64), "c".repeat(64));
    assert!(!invalid(&page(&[entry(&a, &b), entry(&b, &c)])), "the control loads");
    assert!(invalid(&page(&[])), "empty");
    assert!(invalid(&page(&[entry(&b, &c), entry(&a, &b)])), "unsorted");
    assert!(invalid(&page(&[entry(&a, &b), entry(&a, &c)])), "repeated context");
    assert!(invalid(&page(&[entry(&a, &a)])), "a lookup superseding itself");
    assert!(invalid(&page(&[entry(&a, &b).replace("\"started_at\":5", "\"started_at\":0")])), "no start");

    // A version-2 sweep certificate needs `plans`; version 1 refuses it; a
    // version-3 manifest needs `plans` and a version-2 one refuses it.
    let world = world();
    let sweep = world.sweep_at(T0);
    let certificate = String::from_utf8(world.store.bytes(&sweep.key.0).expect("stored").to_vec()).expect("UTF-8");
    let manifest = String::from_utf8(world.store.bytes(&sweep.sweep.expect("recorded").0).expect("stored").to_vec()).expect("UTF-8");
    let plans_member = certificate.split(",\"plans\":").nth(1).expect("plans").split(",\"preserved\"").next().expect("member").to_owned();
    let without = certificate.replace(&format!(",\"plans\":{plans_member}"), "");
    assert!(matches!(StoredCertificate::load(without.as_bytes()), Err(DocumentError::Invalid(_))));
    let as_v1 = certificate.replace("\"schema_version\":2", "\"schema_version\":1");
    assert!(StoredCertificate::load(as_v1.as_bytes()).is_err());
    let manifest_v2 = manifest.replace("\"schema_version\":3", "\"schema_version\":2");
    assert!(SweepManifest::load(manifest_v2.as_bytes()).is_err(), "version 2 has no plans");
    let stripped = manifest_v2.replace("\"plans\":{\"superseded\":[],\"unreferenced\":[]},", "");
    assert_eq!(SweepManifest::load(stripped.as_bytes()).expect("version 2 still reads").schema_version(), 2);
}
