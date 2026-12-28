//! L1: what `main` still owes, derived from the lists of what landed, over the
//! in-memory store and a Git history built commit by commit.
//!
//! `main` starts at [`START`], where every system is complete. Each test lands
//! changes on it with [`World::merge`] (a merge commit), then records results
//! as the machine that produced them would.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use async_trait::async_trait;
use evidence_client::canonical::{canonical, load_strict, observation_identity};
use evidence_client::contracts::{
    Attachment, Availability, BlobRef, CellIndex, CellRecord, CellRecordHeader, CollectionGroup, Document, ReferenceKind,
};
use evidence_client::git_inputs::{GitObjects, ObjectId, RawTreeEntry};
use evidence_client::keys::{InputDescriptor, Keys};
use evidence_client::open_work::{CompleteThrough, OpenWork, complete_through};
use evidence_client::plan_contract::transport::CommitPlan;
use evidence_client::promotion::PullRequestFacts;
use evidence_client::qualification::{Plan, input_descriptors};
use evidence_client::storage::plans::put_plan;
use evidence_client::{CellKey, Clock, EvidenceClient, EvidenceError, RepositoryContext, Scope, Services};
use serde_json::{Value, json};

use crate::common::memory::{Fault, MemoryStore, Op};
use crate::common::ready;
use crate::promotion::{Never, PagedForge, Repo, id};

const WINDOWS: &str = "windows-latest";
const LINUX: &str = "ubuntu-latest";
const WSL: &str = "wsl2-ubuntu";
const PUSH: [&str; 3] = [LINUX, WINDOWS, WSL];
const START: u64 = 1;
const REPORT: &str = "<testsuites tests=\"10\"/>";
const ONE_TEST: &str = "test(=reads_the_file)";
const OTHER_TEST: &str = "test(=another)";

type Files = BTreeMap<String, String>;

/// The history of `main`, still growing while the client reads it.
#[derive(Default)]
struct Git(Mutex<Repo>);

#[async_trait]
impl GitObjects for Git {
    async fn commit_tree(&self, commit: &ObjectId) -> Result<Option<ObjectId>, EvidenceError> {
        ready(self.0.lock().expect("lock").commit_tree(commit))
    }
    async fn tree(&self, tree: &ObjectId) -> Result<Option<Vec<RawTreeEntry>>, EvidenceError> {
        ready(GitObjects::tree(&*self.0.lock().expect("lock"), tree))
    }
    async fn blob(&self, blob: &ObjectId) -> Result<Option<Vec<u8>>, EvidenceError> {
        ready(self.0.lock().expect("lock").blob(blob))
    }
    async fn is_ancestor(&self, ancestor: &ObjectId, descendant: &ObjectId) -> Result<Option<bool>, EvidenceError> {
        ready(self.0.lock().expect("lock").is_ancestor(ancestor, descendant))
    }
    async fn commit_parents(&self, commit: &ObjectId) -> Result<Option<Vec<ObjectId>>, EvidenceError> {
        ready(self.0.lock().expect("lock").commit_parents(commit))
    }
}

struct Noon;

impl Clock for Noon {
    fn now(&self) -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_secs(1_795_000_000)
    }
}

struct World {
    store: Arc<MemoryStore>,
    git: Arc<Git>,
    forge: Arc<PagedForge>,
    client: EvidenceClient,
    /// Files of every commit made so far.
    files: BTreeMap<u64, Files>,
    main: u64,
    lists: BTreeMap<u64, Vec<u8>>,
}

fn context() -> RepositoryContext {
    RepositoryContext::rusty_biscuit()
}

fn keys() -> Keys {
    Keys::new(&context())
}

fn sha256(bytes: &[u8]) -> String {
    biscuit_hash::sha256_hash_bytes(bytes)
}

fn oid(commit: u64) -> ObjectId {
    ObjectId(id(commit))
}

/// `alpha` and `beta`, complete everywhere at [`START`].
fn world() -> World {
    let mut world = unstarted();
    for environment in PUSH {
        ready(world.client.start_complete_at(environment, &oid(START))).expect("a starting commit");
    }
    world.lists.clear();
    world
}

fn unstarted() -> World {
    let store = Arc::new(MemoryStore::new());
    let git = Arc::new(Git::default());
    let forge =
        Arc::new(PagedForge { pulls: Mutex::default(), per_page: 100, failing_page: None, cursors: Mutex::default() });
    let services = Services {
        store: store.clone(),
        git: git.clone(),
        forge: Arc::new(MainAt(forge.clone(), START)),
        clock: Arc::new(Noon),
        local: Arc::new(Never),
    };
    let mut world = World {
        store,
        git,
        forge,
        client: EvidenceClient::new(context(), services),
        files: BTreeMap::new(),
        main: START,
        lists: BTreeMap::new(),
    };
    let files = [
        ("alpha/Cargo.toml", "[package]\nname = \"alpha\"\n"),
        ("alpha/lib.rs", "a1"),
        ("beta/Cargo.toml", "[package]\nname = \"beta\"\n"),
        ("beta/lib.rs", "b1"),
        ("README", "r1"),
    ];
    world.commit(START, &[], files.iter().map(|(path, text)| ((*path).to_owned(), (*text).to_owned())).collect());
    world
}

/// The forge, whose `main` is a fixed commit.
struct MainAt(Arc<PagedForge>, u64);

#[async_trait]
impl evidence_client::Forge for MainAt {
    async fn pull_request(&self, number: u64) -> Result<Option<PullRequestFacts>, EvidenceError> {
        self.0.pull_request(number).await
    }
    async fn merged_pull_requests(
        &self, cursor: Option<&str>,
    ) -> Result<evidence_client::promotion::PullRequestPage, EvidenceError> {
        self.0.merged_pull_requests(cursor).await
    }
    async fn branch_head(&self, _: &str) -> Result<Option<ObjectId>, EvidenceError> {
        Ok(Some(oid(self.1)))
    }
    async fn tag_target(&self, tag: &str) -> Result<Option<ObjectId>, EvidenceError> {
        self.0.tag_target(tag).await
    }
    async fn release(&self, tag: &str) -> Result<Option<evidence_client::promotion::ReleaseFacts>, EvidenceError> {
        self.0.release(tag).await
    }
}

/// An L1 cell of `package` on each push system, narrowed to `filter`.
fn cells(package: &str, filter: Option<&str>) -> Vec<Value> {
    PUSH.iter()
        .map(|environment| {
            let mut cell = json!({
                "package": package, "environment": environment, "gate": "L1", "reusable": true, "execution": "execute",
            });
            if let Some(filter) = filter {
                cell["test_filter"] = json!(filter);
            }
            cell
        })
        .collect()
}

/// A list of `cells`; selected tests of `alpha` read the README.
fn list(cells: Vec<Value>) -> Value {
    let mut alpha = json!({"package": "alpha", "input_paths": ["alpha"]});
    if cells.iter().any(|cell| cell.get("test_filter").is_some()) {
        alpha["selected_test_reads"] = json!(["README"]);
    }
    json!({
        "schema_version": 14,
        "packages": [
            alpha,
            {"package": "beta", "input_paths": ["beta"]},
        ],
        "cells": cells,
    })
}

impl World {
    fn commit(&mut self, commit: u64, parents: &[u64], files: Files) {
        let entries: Vec<(&str, &str)> = files.iter().map(|(path, text)| (path.as_str(), text.as_str())).collect();
        self.git.0.lock().expect("lock").commit(commit, parents, &entries);
        self.files.insert(commit, files);
    }

    fn changed(&self, from: u64, changes: &[(&str, &str)]) -> Files {
        let mut files = self.files[&from].clone();
        for (path, text) in changes {
            if text.is_empty() {
                files.remove(*path);
            } else {
                files.insert((*path).to_owned(), (*text).to_owned());
            }
        }
        files
    }

    /// Pull request `number`: commit `number * 10` from `base`.
    fn propose(&mut self, number: u64, base: u64, changes: &[(&str, &str)]) -> u64 {
        let head = number * 10;
        self.commit(head, &[base], self.changed(base, changes));
        head
    }

    /// Merges pull request `number`, whose change is `changes`, as commit
    /// `number * 10 + 1` of `main`.
    fn land(&mut self, number: u64, changes: &[(&str, &str)]) -> u64 {
        let merge = number * 10 + 1;
        let (main, head) = (self.main, number * 10);
        self.commit(merge, &[main, head], self.changed(main, changes));
        self.merged_as(number, head, merge);
        merge
    }

    fn merged_as(&mut self, number: u64, head: u64, merge: u64) {
        self.forge.pulls.lock().expect("lock").insert(
            0,
            PullRequestFacts {
                number,
                head_repository_id: context().repository_id,
                head_ref: format!("feature-{number}"),
                head_sha: oid(head),
                merge_commit: Some(oid(merge)),
            },
        );
        self.main = merge;
    }

    fn store_list(&mut self, commit: u64, list: &Value) {
        let bytes = canonical(&load_strict(list.to_string().as_bytes(), usize::MAX).expect("loads")).into_bytes();
        let plan_sha256 = ready(put_plan(self.store.as_ref(), &keys(), &bytes)).expect("stored");
        let record = CommitPlan { head: oid(commit), plan_sha256, recorded_at: 1 };
        self.store.insert(&keys().commit_plan(&id(commit)).expect("key").0, record.to_canonical().expect("canonical"));
        self.lists.insert(commit, bytes);
    }

    /// Proposes and lands `number` in one step, with `list` as its list.
    fn merge(&mut self, number: u64, changes: &[(&str, &str)], list: &Value) -> u64 {
        let head = self.propose(number, self.main, changes);
        self.store_list(head, list);
        self.land(number, changes)
    }

    /// A finished run of `package` at `commit` in `scope`, as `cell_list`'s
    /// cell asks for it.
    fn ran(&self, outcome: &str, scope: &Scope, package: &str, environment: &str, commit: u64, cell_list: &Value) {
        let plan = Plan::from_bytes(cell_list.to_string().as_bytes(), "list").expect("a plan");
        let cell = CellKey { package: package.into(), environment: environment.into(), gate: "L1".into() };
        let planned = plan.cell(&cell).expect("a cell of the list");
        let tree = ObjectId(self.git.0.lock().expect("lock").tree(commit));
        let inputs = ready(input_descriptors(self.git.as_ref(), &plan, planned, &oid(commit), &tree)).expect("inputs");
        let claimed = inputs
            .iter()
            .find_map(|inputs| match inputs {
                InputDescriptor::Identity(identity) | InputDescriptor::NarrowedIdentity { identity, .. } => {
                    Some(identity.clone())
                }
                _ => None,
            })
            .expect("an identity");
        let filter = planned.test_filter.as_ref().map(|filter| filter.expression.as_str());
        let collection = collection(outcome, &cell, &claimed, filter, commit, &tree.0);
        for inputs in &inputs {
            self.record(scope, &cell, inputs, &collection);
        }
    }

    fn passed(&self, scope: &Scope, package: &str, environment: &str, commit: u64, cell_list: &Value) {
        self.ran("pass", scope, package, environment, commit, cell_list);
    }

    fn record(&self, scope: &Scope, cell: &CellKey, inputs: &InputDescriptor, collection: &[u8]) {
        let ids: Vec<String> = evidence_client::contracts::parse_collection(collection, 1 << 20)
            .expect("a valid collection")
            .observation_ids()
            .map(str::to_owned)
            .collect();
        let refs: Vec<&str> = ids.iter().map(String::as_str).collect();
        let attachments = ids
            .iter()
            .map(|observation| Attachment {
                observation_id: observation.clone(),
                reference_kind: ReferenceKind::Report,
                original_reference: "L1.xml".to_owned(),
                original_digest: sha256(REPORT.as_bytes()),
                availability: Availability::Available(BlobRef::of(REPORT.as_bytes())),
            })
            .collect();
        let header = CellRecordHeader {
            repository_id: context().repository_id,
            scope: scope.label(),
            cell: cell.clone(),
            inputs: inputs.segments().expect("segments").join("/"),
        };
        let group = CollectionGroup::from_original(collection, &refs).expect("a group");
        let text = CellRecord::new(header, vec![group], Vec::new(), attachments)
            .expect("a record")
            .to_canonical()
            .expect("canonical");
        let digest = sha256(text.as_bytes());
        let revision = keys().revision(scope, cell, inputs, &digest).expect("revision key");
        let index = CellIndex {
            revision: revision.0.strip_prefix("rb/").expect("segment").to_owned(),
            sha256: digest,
            bytes: text.len() as u64,
        };
        self.store.insert(&keys().blob(&sha256(REPORT.as_bytes())).expect("blob key").0, REPORT);
        self.store.insert(&revision.0, text);
        let index_key = keys().cell_index(scope, cell, inputs).expect("index key");
        self.store.insert(&index_key.0, index.to_canonical().expect("index"));
    }

    fn try_open(&self) -> Result<OpenWork, EvidenceError> {
        ready(self.client.open_work(&oid(self.main), &PUSH))
    }

    /// `package environment @landed-commit` of every open entry.
    fn open(&self) -> Vec<String> {
        let open = self.try_open().expect("derived");
        let landed = |list: usize| self.files.keys().find(|commit| oid(**commit) == open.lists[list].commit).expect("known");
        open.open.iter().map(|entry| format!("{} {} @{}", entry.cell.package, entry.cell.environment, landed(entry.list))).collect()
    }

    fn advance(&self) -> Vec<CompleteThrough> {
        ready(self.client.advance_complete(&oid(self.main), &PUSH)).expect("advanced")
    }

    fn complete(&self, environment: &str) -> String {
        ready(complete_through(self.store.as_ref(), &keys(), environment)).expect("read").expect("set").commit.0
    }
}

fn collection(outcome: &str, cell: &CellKey, claimed: &str, filter: Option<&str>, head: u64, tree: &str) -> Vec<u8> {
    let passed = outcome == "pass";
    let mut row = json!({
        "backends": [], "completion": "complete",
        "counts": {"errored": 0, "failed": if passed { 0 } else { 1 }, "passed": if passed { 9 } else { 8 }, "skipped": 1, "total": 10},
        "duration_s": 35, "exit_code": if passed { 0 } else { 100 }, "gate": cell.gate,
        "gate_input_identity": claimed, "outcome": outcome, "package": cell.package, "report": "L1.xml",
    });
    if !passed {
        row["failed_tests"] = json!(["tests::broken"]);
    }
    if let Some(filter) = filter {
        row["test_filter"] = json!(filter);
    }
    let mut observation = json!({
        "base": "a".repeat(40),
        "cell": row,
        "completion": "complete",
        "producer": {"host": {"kernel": "1", "os": "Host", "report_dir": format!("/evidence/{head}")}, "kind": "hook"},
        "reports": [{"bytes": REPORT.len(), "path": "L1.xml", "sha256": sha256(REPORT.as_bytes()), "store": "host-dir"}],
        "scope_identity": "0123456789abcdef",
    });
    let body = load_strict(observation.to_string().as_bytes(), usize::MAX).expect("loads");
    observation["observation_id"] = observation_identity(body.as_object().expect("object")).into();
    json!({"schema_version": 3, "environment": cell.environment, "head": id(head), "tree": tree, "observations": [observation]})
        .to_string()
        .into_bytes()
}

const ALPHA_2: &[(&str, &str)] = &[("alpha/lib.rs", "a2")];
const BETA_2: &[(&str, &str)] = &[("beta/lib.rs", "b2")];

fn pr(number: u64) -> Scope {
    Scope::PullRequest(number)
}

#[test]
fn a_merge_owes_only_the_systems_its_pull_request_did_not_test() {
    let mut world = world();
    let alpha = list(cells("alpha", None));
    world.merge(1, ALPHA_2, &alpha);
    world.passed(&pr(1), "alpha", LINUX, 10, &alpha);
    assert_eq!(world.open(), ["alpha windows-latest @11", "alpha wsl2-ubuntu @11"]);

    // A second machine stores the Windows result after the push.
    world.passed(&pr(1), "alpha", WINDOWS, 10, &alpha);
    assert_eq!(world.open(), ["alpha wsl2-ubuntu @11"]);

    world.passed(&pr(1), "alpha", WSL, 10, &alpha);
    let open = world.try_open().expect("derived");
    assert!(open.open.is_empty() && open.lists.is_empty(), "{open:?}");
}

#[test]
fn a_failed_entry_is_open_again_at_the_next_merge_that_does_not_touch_its_package() {
    let mut world = world();
    let (alpha, beta) = (list(cells("alpha", None)), list(cells("beta", None)));
    let first = world.merge(1, ALPHA_2, &alpha);
    world.passed(&pr(1), "alpha", LINUX, 10, &alpha);
    world.passed(&pr(1), "alpha", WSL, 10, &alpha);
    world.ran("fail", &Scope::Main, "alpha", WINDOWS, first, &alpha);
    world.advance();
    assert_eq!(world.complete(LINUX), id(11));
    assert_eq!(world.complete(WINDOWS), id(START), "the failure keeps Windows where it was");

    world.merge(2, BETA_2, &beta);
    for system in PUSH {
        world.passed(&pr(2), "beta", system, 20, &beta);
    }
    assert_eq!(world.open(), ["alpha windows-latest @11"]);

    // The next run at the new head passes it: nothing is left.
    world.passed(&Scope::Main, "alpha", WINDOWS, 21, &alpha);
    assert_eq!(world.open(), [""; 0]);
    world.advance();
    assert_eq!(world.complete(WINDOWS), id(21));
}

#[test]
fn two_quick_merges_leave_nothing_untested_when_the_first_run_never_started() {
    let mut world = world();
    let (alpha, beta) = (list(cells("alpha", None)), list(cells("beta", None)));
    world.merge(1, ALPHA_2, &alpha);
    world.passed(&pr(1), "alpha", LINUX, 10, &alpha);
    world.merge(2, BETA_2, &beta);
    world.passed(&pr(2), "beta", LINUX, 20, &beta);
    assert_eq!(
        world.open(),
        ["alpha windows-latest @11", "alpha wsl2-ubuntu @11", "beta windows-latest @21", "beta wsl2-ubuntu @21"]
    );
}

#[test]
fn a_pull_requests_pass_does_not_close_an_entry_whose_inputs_landed_differently() {
    let mut world = world();
    let alpha = list(cells("alpha", None));
    // Both branch from START and change different files of alpha.
    let second = world.propose(2, START, &[("alpha/more.rs", "m1")]);
    world.store_list(second, &alpha);
    world.merge(1, ALPHA_2, &alpha);
    for system in PUSH {
        world.passed(&pr(1), "alpha", system, 10, &alpha);
        world.passed(&pr(2), "alpha", system, second, &alpha);
    }
    assert_eq!(world.open(), [""; 0]);
    world.land(2, &[("alpha/more.rs", "m1")]);
    assert_eq!(world.open(), ["alpha ubuntu-latest @21", "alpha windows-latest @21", "alpha wsl2-ubuntu @21"]);
    for system in PUSH {
        world.passed(&Scope::Main, "alpha", system, 21, &alpha);
    }
    assert_eq!(world.open(), [""; 0], "a pass at the landed commit closes it");
}

#[test]
fn a_pass_at_a_later_commit_closes_the_earlier_entry() {
    let mut world = world();
    let alpha = list(cells("alpha", None));
    world.merge(1, ALPHA_2, &alpha);
    world.merge(2, &[("alpha/lib.rs", "a3")], &alpha);
    // The later list covers the earlier entry, so it is asked for once.
    assert_eq!(world.open(), ["alpha ubuntu-latest @21", "alpha windows-latest @21", "alpha wsl2-ubuntu @21"]);
    for system in PUSH {
        world.passed(&Scope::Main, "alpha", system, 21, &alpha);
    }
    assert_eq!(world.open(), [""; 0]);
}

#[test]
fn selected_tests_stay_open_until_they_or_the_whole_suite_pass_on_that_tree() {
    let mut world = world();
    let one = list(cells("alpha", Some(ONE_TEST)));
    let whole = list(cells("alpha", None));
    world.merge(1, &[("README", "r2")], &one);
    // The whole suite passed before the README changed: the selected test,
    // which reads it, is still owed.
    world.passed(&Scope::Main, "alpha", WINDOWS, START, &whole);
    assert!(world.open().contains(&"alpha windows-latest @11".to_owned()), "{:?}", world.open());
    world.passed(&Scope::Main, "alpha", WINDOWS, 11, &whole);
    world.passed(&pr(1), "alpha", LINUX, 10, &one);
    assert_eq!(world.open(), ["alpha wsl2-ubuntu @11"]);
}

#[test]
fn a_later_list_of_other_tests_covers_nothing_and_a_whole_suite_covers_everything() {
    let mut world = world();
    world.merge(1, &[("README", "r2")], &list(cells("alpha", Some(ONE_TEST))));
    world.merge(2, &[("README", "r3")], &list(cells("alpha", Some(OTHER_TEST))));
    let windows = |world: &World| world.open().into_iter().filter(|entry| entry.contains(WINDOWS)).collect::<Vec<_>>();
    assert_eq!(windows(&world), ["alpha windows-latest @11", "alpha windows-latest @21"]);
    world.merge(3, ALPHA_2, &list(cells("alpha", None)));
    assert_eq!(windows(&world), ["alpha windows-latest @31"]);
}

#[test]
fn an_accepted_gap_and_a_removed_package_owe_nothing() {
    let mut world = world();
    let mut alpha = cells("alpha", None);
    alpha[2]["execution"] = json!("omit");
    alpha[2]["reusable"] = json!(false);
    world.merge(1, ALPHA_2, &list(alpha));
    assert_eq!(world.open(), ["alpha ubuntu-latest @11", "alpha windows-latest @11"]);

    world.merge(2, &[("alpha/Cargo.toml", ""), ("alpha/lib.rs", "")], &list(Vec::new()));
    assert_eq!(world.open(), [""; 0]);
}

#[test]
fn a_companion_no_result_ever_proves_does_not_keep_an_entry_open() {
    let mut world = world();
    let mut alpha = cells("alpha", None);
    alpha[0]["companions"] = json!([{"name": "test_schema.py"}]);
    let with_companion = list(alpha);
    world.merge(1, ALPHA_2, &with_companion);
    for system in PUSH {
        world.passed(&pr(1), "alpha", system, 10, &with_companion);
    }
    assert_eq!(world.open(), [""; 0]);
}

#[test]
fn a_landed_commit_without_a_list_is_an_error_naming_the_command_and_starts_nothing() {
    let mut world = world();
    world.propose(1, START, ALPHA_2);
    world.land(1, ALPHA_2);
    let error = world.try_open().expect_err("no list");
    assert_eq!(error.exit_code(), 7);
    let text = error.to_string();
    for part in ["pull request #1", &id(10), &format!("just store-list --base {}", id(START))] {
        assert!(text.contains(part), "{part}: {text}");
    }
    assert!(ready(world.client.advance_complete(&oid(11), &PUSH)).is_err());
    assert_eq!(world.complete(WINDOWS), id(START));
}

#[test]
fn a_direct_push_uses_its_own_list_for_every_commit_since_its_base() {
    let mut world = world();
    world.commit(5, &[START], world.changed(START, ALPHA_2));
    world.commit(6, &[5], world.changed(5, BETA_2));
    world.main = 6;
    let error = world.try_open().expect_err("no list").to_string();
    assert!(error.contains(&format!("{} was pushed to main", id(6))), "{error}");

    let mut pushed = list(cells("alpha", None));
    pushed["base"] = json!(id(START));
    world.store_list(6, &pushed);
    assert_eq!(world.open().len(), 3);
    assert_eq!(world.try_open().expect("derived").lists[0].pull_request, None);

    // A list that starts at the commit before leaves the first one unlisted.
    let mut world = self::world();
    world.commit(5, &[START], world.changed(START, ALPHA_2));
    world.commit(6, &[5], world.changed(5, BETA_2));
    world.main = 6;
    pushed["base"] = json!(id(5));
    world.store_list(6, &pushed);
    let error = world.try_open().expect_err("commit 5 has none").to_string();
    assert!(error.contains(&format!("{} was pushed to main", id(5))), "{error}");
}

#[test]
fn a_rebase_merge_covers_each_commit_it_created() {
    let mut world = world();
    // Pull request 3 has two commits, 30 then 32, rebased as 33 and 34.
    world.commit(30, &[START], world.changed(START, ALPHA_2));
    world.commit(32, &[30], world.changed(30, BETA_2));
    world.store_list(32, &list(cells("alpha", None)));
    world.commit(33, &[START], world.changed(START, &[("alpha/lib.rs", "a2"), ("README", "r2")]));
    world.commit(34, &[33], world.changed(33, BETA_2));
    world.merged_as(3, 32, 34);
    assert_eq!(world.open().len(), 3);

    // A direct push below the rebased commits is not part of it.
    let mut world = self::world();
    world.commit(4, &[START], world.changed(START, &[("README", "r9")]));
    world.commit(30, &[START], world.changed(START, ALPHA_2));
    world.store_list(30, &list(cells("alpha", None)));
    world.commit(33, &[4], world.changed(4, ALPHA_2));
    world.merged_as(3, 30, 33);
    let error = world.try_open().expect_err("commit 4 has no list").to_string();
    assert!(error.contains(&format!("{} was pushed to main", id(4))), "{error}");
}

#[test]
fn a_system_without_a_starting_commit_is_an_error_never_every_package() {
    let mut world = unstarted();
    world.merge(1, ALPHA_2, &list(cells("alpha", None)));
    let error = world.try_open().expect_err("nothing recorded");
    assert_eq!(error.exit_code(), 7);
    assert!(error.to_string().contains("open-work start-at --environment ubuntu-latest"), "{error}");
}

#[test]
fn a_starting_commit_must_be_on_main_and_never_moves_backward() {
    let mut world = unstarted();
    world.commit(5, &[START], world.changed(START, ALPHA_2));
    let error = ready(world.client.start_complete_at(WINDOWS, &oid(5))).expect_err("not on main");
    assert!(error.to_string().contains("is not a commit of main"), "{error}");
    assert!(ready(world.client.start_complete_at("solaris", &oid(START))).is_err());
    ready(world.client.start_complete_at(WINDOWS, &oid(START))).expect("set");

    let mut world = self::world();
    let alpha = list(cells("alpha", None));
    world.merge(1, ALPHA_2, &alpha);
    for system in PUSH {
        world.passed(&pr(1), "alpha", system, 10, &alpha);
    }
    world.advance();
    assert_eq!(world.complete(WINDOWS), id(11));
    let error = ready(world.client.start_complete_at(WINDOWS, &oid(START))).expect_err("backward");
    assert!(error.to_string().contains("already complete through"), "{error}");
    assert_eq!(world.complete(WINDOWS), id(11));
}

#[test]
fn an_older_head_run_again_owes_nothing_and_moves_nothing_back() {
    let mut world = world();
    let alpha = list(cells("alpha", None));
    world.merge(1, ALPHA_2, &alpha);
    world.merge(2, BETA_2, &list(cells("beta", None)));
    let beta = list(cells("beta", None));
    for system in PUSH {
        world.passed(&pr(1), "alpha", system, 10, &alpha);
        world.passed(&pr(2), "beta", system, 20, &beta);
    }
    world.advance();
    let open = ready(world.client.open_work(&oid(11), &PUSH)).expect("derived");
    assert!(open.open.is_empty(), "{open:?}");
    ready(world.client.advance_complete(&oid(11), &PUSH)).expect("a no-op");
    assert_eq!(world.complete(LINUX), id(21));
}

#[test]
fn advancing_promotes_each_landed_list_and_a_lost_write_is_finished_by_the_rerun() {
    let mut world = world();
    let alpha = list(cells("alpha", None));
    world.merge(1, ALPHA_2, &alpha);
    for system in PUSH {
        world.passed(&pr(1), "alpha", system, 10, &alpha);
    }
    world.store.hook(Op::PutMatch, "rb/complete/windows-latest", 1, |_| {
        Some(Fault::Fail(EvidenceError::Unauthorized("the process died here".into())))
    });
    assert!(ready(world.client.advance_complete(&oid(11), &PUSH)).is_err());
    assert_eq!(world.complete(WINDOWS), id(START));
    world.advance();
    assert_eq!(world.complete(WINDOWS), id(11));
    assert!(world.store.bytes(&keys().promotion(&oid(11)).expect("key").0).is_some(), "the landing was promoted");
    assert!(world.store.keys().iter().any(|key| key.starts_with("rb/main/alpha/windows-latest/L1/")));
}

#[test]
fn the_document_reads_back_and_every_malformed_shape_is_a_located_error() {
    let mut world = world();
    world.merge(1, ALPHA_2, &list(cells("alpha", None)));
    let open = world.try_open().expect("derived");
    let text = open.to_canonical().expect("canonical");
    assert_eq!(OpenWork::from_bytes(text.as_bytes(), "open.json").expect("reads"), open);

    let edited = |edit: &dyn Fn(&mut Value)| {
        let mut value: Value = serde_json::from_str(&text).expect("json");
        edit(&mut value);
        value.to_string()
    };
    let cases: Vec<(&str, String, &str)> = vec![
        ("empty", String::new(), "open.json"),
        ("a list", "[]".into(), "open.json"),
        ("truncated", text[..text.len() / 2].to_owned(), "open.json"),
        ("another version", edited(&|value| value["schema_version"] = json!(2)), "version 2"),
        ("another kind", edited(&|value| value["kind"] = json!("decision")), "/kind"),
        ("unknown field", edited(&|value| value["extra"] = json!(1)), "/extra"),
        ("missing head", edited(&|value| { value.as_object_mut().unwrap().remove("head"); }), "/head"),
        ("null open", edited(&|value| value["open"] = Value::Null), "/open"),
        ("wrong type", edited(&|value| value["open"] = json!("x")), "/open"),
        ("unknown system", edited(&|value| value["open"][0]["environment"] = json!("solaris")), "/open/0/environment"),
        ("unknown gate", edited(&|value| value["open"][0]["gate"] = json!("L9")), "/open/0/gate"),
        ("no such list", edited(&|value| value["open"][0]["list"] = json!(7)), "/open/0/list"),
        ("negative list", edited(&|value| value["open"][0]["list"] = json!(-1)), "/open/0/list"),
        ("twice", edited(&|value| { let first = value["open"][0].clone(); value["open"].as_array_mut().unwrap().push(first); }), "/open/3"),
        ("system twice", edited(&|value| { let first = value["complete"][0].clone(); value["complete"].as_array_mut().unwrap().push(first); }), "/complete"),
        ("open on a system it does not name", edited(&|value| { value["complete"].as_array_mut().unwrap().remove(0); }), "/open/0/environment"),
    ];
    for (name, text, located) in cases {
        let error = OpenWork::from_bytes(text.as_bytes(), "open.json").expect_err(name).to_string();
        assert!(error.contains(located), "{name}: {error}");
    }
}

#[test]
fn a_damaged_complete_record_is_an_error_never_a_missing_one() {
    let world = world();
    let key = keys().complete_through(WINDOWS).expect("key").0;
    let valid: Value = serde_json::from_slice(&world.store.bytes(&key).expect("stored")).expect("json");
    let edited = |field: &str, value: Value| {
        let mut document = valid.clone();
        document[field] = value;
        document.to_string()
    };
    for damaged in [
        String::new(),
        "{}".to_owned(),
        edited("environment", json!(LINUX)),
        edited("environment", json!("solaris")),
        edited("commit", json!("main")),
        edited("recorded_at", json!(0)),
        edited("recorded_at", json!("soon")),
        edited("extra", json!(1)),
    ] {
        world.store.insert(&key, damaged.clone());
        let error = world.try_open().expect_err(&damaged);
        assert!(!matches!(error, EvidenceError::Missing(_)) && error.to_string().contains(&key), "{damaged}: {error}");
    }
}
