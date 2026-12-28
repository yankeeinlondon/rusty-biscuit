//! L1: `EvidenceClient::promote` and main's pointer, over the conditional
//! in-memory store, an in-memory Git that holds trees (so gate-input
//! identities are recomputed for real), and a paged fake forge.
//!
//! The history every test shares, with squash merges (each `M` has the tree
//! of its pull request's head `P`, which main never reaches) and one rebase
//! (`M3` changes `beta` like `P3` but keeps main's newer `alpha`):
//!
//! ```text
//! BASE ── M1 ── M2 ── M3        main
//!   ├─ P1 (alpha v2)            #1, squashed into M1
//!   │      └─ P2 (README)       #2, branched from M1, squashed into M2
//!   └─ P3 (beta v3, alpha v1)   #3, rebased onto M2 as M3
//! ```
//!
//! Crashes are scripted with `MemoryStore` hooks that fail one write; the
//! rerun is the same call.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

use async_trait::async_trait;
use evidence_client::canonical::{load_strict, observation_identity};
use evidence_client::contracts::{
    ArtifactRef, Attachment, Availability, BlobRef, CellIndex, CellOutcome, CellRecord, CellRecordHeader,
    CollectionGroup, CommandGroup, CommandObservation, CommandObservationBody, CommandRun, ContextOutcome, Document, Invocation, MainPointer, PromotionBoundary, ReferenceKind,
};
use evidence_client::git_inputs::{GitObjects, ObjectId, RawTreeEntry};
use evidence_client::keys::{InputDescriptor, Keys, branch_digest};
use evidence_client::promotion::{
    PromotionRequest, PullRequestFacts, PullRequestPage, ReleaseFacts, covered_pull_requests,
};
use evidence_client::qualification::{CellState, CommandPolicy, Plan, VerificationRequest, input_descriptors, resolve_command_proofs};
use evidence_client::recording::staged::cell_identity;
use evidence_client::storage::pointer::{PointerOutcome, advance_pointer};
use evidence_client::{
    CellKey, Clock, EvidenceClient, EvidenceError, Forge, LocalBytes, RepositoryContext, Scope,
    Services,
};
use serde_json::{Value, json};

use crate::attempt_proofs::{LISTING, listing_blob, proven};
use crate::common::memory::{Fault, MemoryStore, Op};
use crate::common::ready;

const MACOS: &str = "macos-latest";
const REPORT: &str = "<testsuites tests=\"10\"/>";

pub(crate) fn id(n: u64) -> String {
    format!("{n:040x}")
}

const BASE: u64 = 1;
const M1: u64 = 21;
const M2: u64 = 22;
const M3: u64 = 23;
const P1: u64 = 11;
const P2: u64 = 12;
const P3: u64 = 13;

fn sha256(bytes: &[u8]) -> String {
    biscuit_hash::sha256_hash_bytes(bytes)
}

fn context() -> RepositoryContext {
    RepositoryContext::rusty_biscuit()
}

fn keys() -> Keys {
    Keys::new(&context())
}

fn cell(package: &str) -> CellKey {
    CellKey { package: package.into(), environment: MACOS.into(), gate: "L1".into() }
}

// --- Git -----------------------------------------------------------------------

/// Commits, trees, and blobs; object IDs are digests of their content, so
/// equal trees share an ID as in Git.
#[derive(Default)]
pub(crate) struct Repo {
    commits: BTreeMap<String, (String, Vec<String>)>,
    trees: BTreeMap<String, Vec<RawTreeEntry>>,
    blobs: BTreeMap<String, Vec<u8>>,
}

impl Repo {
    fn object(kind: &str, content: &[u8]) -> String {
        sha256(&[kind.as_bytes(), content].concat())[..40].to_owned()
    }

    fn tree_of(&mut self, files: &[(Vec<&str>, &str)]) -> String {
        let mut children: BTreeMap<&str, Vec<(Vec<&str>, &str)>> = BTreeMap::new();
        let mut entries = Vec::new();
        for (path, content) in files {
            match path.as_slice() {
                [name] => {
                    let blob = Self::object("blob", content.as_bytes());
                    self.blobs.insert(blob.clone(), content.as_bytes().to_vec());
                    entries.push(RawTreeEntry { mode: 0o100644, name: name.as_bytes().to_vec(), id: ObjectId(blob) });
                }
                [directory, rest @ ..] => children.entry(directory).or_default().push((rest.to_vec(), content)),
                [] => unreachable!(),
            }
        }
        for (directory, files) in children {
            let tree = self.tree_of(&files);
            entries.push(RawTreeEntry { mode: 0o040000, name: directory.as_bytes().to_vec(), id: ObjectId(tree) });
        }
        entries.sort_by(|left, right| left.name.cmp(&right.name));
        let listing: Vec<u8> = entries.iter().flat_map(|entry| [entry.name.clone(), entry.id.0.clone().into_bytes()].concat()).collect();
        let tree = Self::object("tree", &listing);
        self.trees.insert(tree.clone(), entries);
        tree
    }

    pub(crate) fn commit(&mut self, commit: u64, parents: &[u64], files: &[(&str, &str)]) {
        let files: Vec<(Vec<&str>, &str)> = files.iter().map(|(path, content)| (path.split('/').collect(), *content)).collect();
        let tree = self.tree_of(&files);
        self.commits.insert(id(commit), (tree, parents.iter().map(|parent| id(*parent)).collect()));
    }

    pub(crate) fn tree(&self, commit: u64) -> String {
        self.commits[&id(commit)].0.clone()
    }
}

fn history() -> Repo {
    let mut repo = Repo::default();
    repo.commit(BASE, &[], &[("alpha/lib.rs", "v1"), ("beta/lib.rs", "b1"), ("README", "r0")]);
    repo.commit(P1, &[BASE], &[("alpha/lib.rs", "v2"), ("beta/lib.rs", "b1"), ("README", "r0")]);
    repo.commit(M1, &[BASE], &[("alpha/lib.rs", "v2"), ("beta/lib.rs", "b1"), ("README", "r0")]);
    repo.commit(P2, &[M1], &[("alpha/lib.rs", "v2"), ("beta/lib.rs", "b1"), ("README", "r2")]);
    repo.commit(M2, &[M1], &[("alpha/lib.rs", "v2"), ("beta/lib.rs", "b1"), ("README", "r2")]);
    repo.commit(P3, &[BASE], &[("alpha/lib.rs", "v1"), ("beta/lib.rs", "b3"), ("README", "r0")]);
    repo.commit(M3, &[M2], &[("alpha/lib.rs", "v2"), ("beta/lib.rs", "b3"), ("README", "r2")]);
    repo
}

#[async_trait]
impl GitObjects for Repo {
    async fn commit_tree(&self, commit: &ObjectId) -> Result<Option<ObjectId>, EvidenceError> {
        Ok(self.commits.get(&commit.0).map(|(tree, _)| ObjectId(tree.clone())))
    }
    async fn tree(&self, tree: &ObjectId) -> Result<Option<Vec<RawTreeEntry>>, EvidenceError> {
        Ok(self.trees.get(&tree.0).cloned())
    }
    async fn blob(&self, blob: &ObjectId) -> Result<Option<Vec<u8>>, EvidenceError> {
        Ok(self.blobs.get(&blob.0).cloned())
    }
    async fn commit_parents(&self, commit: &ObjectId) -> Result<Option<Vec<ObjectId>>, EvidenceError> {
        Ok(self.commits.get(&commit.0).map(|(_, parents)| parents.iter().cloned().map(ObjectId).collect()))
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
            pending.extend(self.commits[&commit].1.iter().cloned());
        }
        Ok(Some(false))
    }
}

// --- Forge ---------------------------------------------------------------------

/// Merged pull requests served `per_page` at a time, cursor `page-<n>`.
pub(crate) struct PagedForge {
    pub(crate) pulls: Mutex<Vec<PullRequestFacts>>,
    pub(crate) per_page: usize,
    pub(crate) failing_page: Option<usize>,
    pub(crate) cursors: Mutex<Vec<Option<String>>>,
}

impl PagedForge {
    fn set(&self, pulls: Vec<PullRequestFacts>) {
        *self.pulls.lock().expect("lock") = pulls;
    }

    fn cursors(&self) -> Vec<Option<String>> {
        self.cursors.lock().expect("lock").clone()
    }
}

#[async_trait]
impl Forge for PagedForge {
    async fn pull_request(&self, number: u64) -> Result<Option<PullRequestFacts>, EvidenceError> {
        Ok(self.pulls.lock().expect("lock").iter().find(|pull| pull.number == number).cloned())
    }
    async fn merged_pull_requests(&self, cursor: Option<&str>) -> Result<PullRequestPage, EvidenceError> {
        self.cursors.lock().expect("lock").push(cursor.map(str::to_owned));
        let page = cursor.map_or(0, |cursor| cursor.strip_prefix("page-").expect("our cursor").parse().expect("a number"));
        if self.failing_page == Some(page) {
            return Err(EvidenceError::Unavailable(format!("page {page}: 502 Bad Gateway")));
        }
        let pulls = self.pulls.lock().expect("lock").clone();
        let start = page * self.per_page;
        let end = (start + self.per_page).min(pulls.len());
        Ok(PullRequestPage {
            pulls: pulls.get(start..end).unwrap_or_default().to_vec(),
            next: (end < pulls.len()).then(|| format!("page-{}", page + 1)),
        })
    }
    async fn branch_head(&self, branch: &str) -> Result<Option<ObjectId>, EvidenceError> {
        Ok((branch == "main").then(|| ObjectId(id(M3))))
    }
    async fn tag_target(&self, _: &str) -> Result<Option<ObjectId>, EvidenceError> {
        Err(EvidenceError::Unavailable("not used".into()))
    }
    async fn release(&self, _: &str) -> Result<Option<ReleaseFacts>, EvidenceError> {
        Err(EvidenceError::Unavailable("not used".into()))
    }
}

pub(crate) struct Never;

impl Clock for Never {
    fn now(&self) -> SystemTime {
        SystemTime::UNIX_EPOCH
    }
}

#[async_trait]
impl LocalBytes for Never {
    async fn read(&self, path: &Path, _: u64) -> Result<Option<Vec<u8>>, EvidenceError> {
        panic!("promotion read the local file {}", path.display())
    }
}

/// Merged pull request `number` with head `head`, merged as `merge`.
fn merged(number: u64, head: u64, merge: u64, head_ref: &str) -> PullRequestFacts {
    PullRequestFacts {
        number,
        head_repository_id: context().repository_id,
        head_ref: head_ref.to_owned(),
        head_sha: ObjectId(id(head)),
        merge_commit: Some(ObjectId(id(merge))),
    }
}

/// The three merges of the shared history, newest first as the forge lists them.
fn all_merged() -> Vec<PullRequestFacts> {
    vec![
        merged(3, P3, M3, "feature-3"),
        merged(2, P2, M2, "refs/heads/feature-2"),
        merged(1, P1, M1, "refs/heads/feature-1"),
    ]
}

// --- The world -----------------------------------------------------------------

struct World {
    store: Arc<MemoryStore>,
    repo: Arc<Repo>,
    forge: Arc<PagedForge>,
    client: EvidenceClient,
}

fn world(pulls: Vec<PullRequestFacts>) -> World {
    world_with(pulls, 100, None)
}

fn world_with(pulls: Vec<PullRequestFacts>, per_page: usize, failing_page: Option<usize>) -> World {
    let store = Arc::new(MemoryStore::new());
    let repo = Arc::new(history());
    let forge = Arc::new(PagedForge { pulls: Mutex::new(pulls), per_page, failing_page, cursors: Mutex::default() });
    let services = Services {
        store: store.clone(),
        git: repo.clone(),
        forge: forge.clone(),
        clock: Arc::new(Never),
        local: Arc::new(Never),
    };
    World { store, repo, forge, client: EvidenceClient::new(context(), services) }
}

/// `alpha` and `beta` L1 on macOS, each with its own directory as closure.
fn plan_bytes() -> Vec<u8> {
    json!({
        "schema_version": 10,
        "packages": [
            {"package": "alpha", "input_paths": ["alpha"]},
            {"package": "beta", "input_paths": ["beta"]},
        ],
        "cells": [
            {"package": "alpha", "environment": MACOS, "gate": "L1", "reusable": true},
            {"package": "beta", "environment": MACOS, "gate": "L1", "reusable": true},
        ],
    })
    .to_string()
    .into_bytes()
}

fn plan() -> Plan {
    Plan::from_bytes(&plan_bytes(), "plan.json").expect("a valid plan")
}

fn request(head: u64) -> PromotionRequest {
    PromotionRequest::every_cell(context(), ObjectId(id(head)), &plan_bytes(), "plan.json").expect("a valid request")
}

fn promote(world: &World, head: u64) -> Result<PromotionBoundary, EvidenceError> {
    ready(world.client.promote(&request(head)))
}

/// The input keys a writer at `head` records `package` under.
fn descriptors(world: &World, package: &str, head: u64) -> Vec<InputDescriptor> {
    let plan = plan();
    let planned = plan.cell(&cell(package)).expect("a plan cell");
    let tree = ObjectId(world.repo.tree(head));
    ready(input_descriptors(world.repo.as_ref(), &plan, planned, &ObjectId(id(head)), &tree)).expect("descriptors")
}

fn identity(world: &World, package: &str, head: u64) -> InputDescriptor {
    let first = descriptors(world, package, head).remove(0);
    assert!(matches!(first, InputDescriptor::Identity(_)), "{package} has a closure");
    first
}

// --- Evidence ------------------------------------------------------------------

/// One hook observation of `package` L1 claiming the gate-input identity
/// `claimed`; `run` keeps observations apart.
fn observation(package: &str, outcome: &str, run: &str, retry_of: Option<&str>, claimed: &str) -> Value {
    let passed = outcome == "pass";
    let report = format!("{package}-L1.xml");
    let mut cell = json!({
        "backends": [], "completion": "complete",
        "counts": {"errored": 0, "failed": if passed { 0 } else { 1 }, "passed": if passed { 9 } else { 8 }, "skipped": 1, "total": 10},
        "duration_s": 35, "exit_code": if passed { 0 } else { 100 }, "gate": "L1",
        "gate_input_identity": claimed, "outcome": outcome, "package": package, "report": report,
    });
    if !passed {
        cell["failed_tests"] = json!([format!("{package}::tests::broken")]);
    }
    let mut observation = json!({
        "base": "a".repeat(40),
        "cell": cell,
        "completion": "complete",
        "producer": {"host": {"kernel": "Darwin 27.0.0", "os": "MacOS", "report_dir": format!("/evidence/{run}")}, "kind": "hook"},
        "reports": [{"bytes": REPORT.len(), "path": report, "sha256": sha256(REPORT.as_bytes()), "store": "host-dir"}],
        "scope_identity": "0123456789abcdef",
    });
    if let Some(retry_of) = retry_of {
        observation["retry_of"] = json!(retry_of);
    }
    let body = load_strict(observation.to_string().as_bytes(), usize::MAX).expect("loads");
    observation["observation_id"] = observation_identity(body.as_object().expect("object")).into();
    observation
}

fn collection(world: &World, head: u64, mut observations: Vec<Value>) -> Vec<u8> {
    observations.sort_by(|left, right| left["observation_id"].as_str().cmp(&right["observation_id"].as_str()));
    json!({"schema_version": 3, "environment": MACOS, "head": id(head), "tree": world.repo.tree(head), "observations": observations})
        .to_string()
        .into_bytes()
}

/// A failure and the passing rerun that retries it, observed at `head`.
fn retried(world: &World, package: &str, head: u64, run: &str) -> Vec<u8> {
    let claimed = claimed(world, package, head);
    let failure = observation(package, "fail", run, None, &claimed);
    let rerun = observation(package, "pass", &format!("{run}-rerun"), failure["observation_id"].as_str(), &claimed);
    collection(world, head, vec![failure, rerun])
}

fn passed(world: &World, package: &str, head: u64, run: &str) -> Vec<u8> {
    passed_claiming(world, package, head, run, &claimed(world, package, head))
}

/// A pass at `head` whose producer recorded `claimed` as its identity.
fn passed_claiming(world: &World, package: &str, head: u64, run: &str, claimed: &str) -> Vec<u8> {
    collection(world, head, vec![observation(package, "pass", run, None, claimed)])
}

/// The identity a producer at `head` records in its observation.
fn claimed(world: &World, package: &str, head: u64) -> String {
    match identity(world, package, head) {
        InputDescriptor::Identity(identity) => identity,
        other => panic!("{other:?}"),
    }
}

fn record(scope: &Scope, package: &str, inputs: &InputDescriptor, collections: &[Vec<u8>]) -> CellRecord {
    let mut groups = Vec::new();
    let mut attachments = Vec::new();
    for original in collections {
        let ids: Vec<String> = evidence_client::contracts::parse_collection(original, 1 << 20)
            .expect("a valid collection")
            .observation_ids()
            .map(str::to_owned)
            .collect();
        let refs: Vec<&str> = ids.iter().map(String::as_str).collect();
        groups.push(CollectionGroup::from_original(original, &refs).expect("a group"));
        for observation in ids {
            attachments.push(Attachment {
                observation_id: observation,
                reference_kind: ReferenceKind::Report,
                original_reference: format!("{package}-L1.xml"),
                original_digest: sha256(REPORT.as_bytes()),
                availability: Availability::Available(BlobRef::of(REPORT.as_bytes())),
            });
        }
    }
    let header = CellRecordHeader {
        repository_id: context().repository_id,
        scope: scope.label(),
        cell: cell(package),
        inputs: inputs.segments().expect("segments").join("/"),
    };
    CellRecord::new(header, groups, Vec::new(), attachments).expect("a valid record")
}

/// Stores `collections` as `package`'s record in `scope` under `inputs`,
/// as a writer leaves it: blob, revision, index.
fn publish(world: &World, scope: &Scope, package: &str, inputs: &InputDescriptor, collections: &[Vec<u8>]) {
    store_record(world, scope, package, inputs, &record(scope, package, inputs, collections));
}

/// Stores `record` as `package`'s record in `scope` under `inputs`, with
/// the report blob.
fn store_record(world: &World, scope: &Scope, package: &str, inputs: &InputDescriptor, record: &CellRecord) {
    let text = record.to_canonical().expect("canonical");
    let digest = sha256(text.as_bytes());
    let revision = keys().revision(scope, &cell(package), inputs, &digest).expect("revision key");
    let index = CellIndex { revision: revision.0.strip_prefix("rb/").expect("segment").to_owned(), sha256: digest, bytes: text.len() as u64 };
    world.store.insert(&keys().blob(&sha256(REPORT.as_bytes())).expect("blob key").0, REPORT);
    world.store.insert(&revision.0, text);
    world.store.insert(&keys().cell_index(scope, &cell(package), inputs).expect("index key").0, index.to_canonical().expect("index"));
}

/// Publishes under every key the writer at `head` would use.
fn publish_everywhere(world: &World, scope: &Scope, package: &str, head: u64, collections: &[Vec<u8>]) {
    for inputs in descriptors(world, package, head) {
        publish(world, scope, package, &inputs, collections);
    }
}

fn branch(name: &str) -> Scope {
    Scope::Branch { digest: branch_digest(context().repository_id, name) }
}

/// What each pull request of the shared history recorded: #1 a retried
/// `alpha` pass at P1, #2 an `alpha` pass at P2, and #3 (before its pull
/// request existed, so under its branch) a `beta` pass and an `alpha` pass
/// at P3, whose `alpha` main has since moved past.
fn record_history(world: &World) {
    publish_everywhere(world, &Scope::PullRequest(1), "alpha", P1, &[retried(world, "alpha", P1, "pr1")]);
    publish_everywhere(world, &Scope::PullRequest(2), "alpha", P2, &[passed(world, "alpha", P2, "pr2")]);
    publish_everywhere(world, &branch("feature-3"), "beta", P3, &[passed(world, "beta", P3, "pr3")]);
    publish_everywhere(world, &branch("feature-3"), "alpha", P3, &[passed(world, "alpha", P3, "pr3")]);
}

/// Main's record of `package` under `inputs`, if any.
fn main_record(world: &World, package: &str, inputs: &InputDescriptor) -> Option<CellRecord> {
    let index = world.store.bytes(&keys().cell_index(&Scope::Main, &cell(package), inputs).expect("key").0)?;
    let index = CellIndex::load(&index).expect("a valid index");
    let revision = world.store.bytes(&format!("rb/{}", index.revision)).expect("the named revision");
    index.verify(&revision).expect("the named bytes");
    Some(CellRecord::load(&revision).expect("a valid record"))
}

fn stored_boundary(world: &World, head: u64) -> Option<Vec<u8>> {
    world.store.bytes(&keys().promotion(&ObjectId(id(head))).expect("key").0).map(|bytes| bytes.to_vec())
}

fn outcomes(boundary: &PromotionBoundary) -> Vec<(String, CellOutcome)> {
    boundary.cells.iter().map(|cell| (cell.cell.package.clone(), cell.outcome)).collect()
}

fn writes_under(world: &World, prefix: &str) -> usize {
    world
        .store
        .calls()
        .iter()
        .filter(|(op, key)| matches!(op, Op::PutCreate | Op::PutMatch) && key.starts_with(prefix))
        .count()
}

fn reads_under(calls: &[(Op, String)], prefix: &str) -> usize {
    calls.iter().filter(|(op, key)| *op == Op::Get && key.starts_with(prefix)).count()
}

fn crash() -> Option<Fault> {
    Some(Fault::Fail(EvidenceError::Unauthorized("the process died here".into())))
}

// --- Enumeration ---------------------------------------------------------------

#[test]
fn every_forge_page_is_read_and_each_merged_pull_request_promoted() {
    let world = world_with(all_merged(), 1, None);
    record_history(&world);

    let boundary = promote(&world, M3).expect("promotion completes");

    assert_eq!(world.forge.cursors(), [None, Some("page-1".into()), Some("page-2".into())]);
    assert_eq!(boundary.covered().collect::<Vec<_>>(), [1, 2, 3]);
    assert_eq!(boundary.previous, None);
    assert_eq!(outcomes(&boundary), [("alpha".into(), CellOutcome::Promoted), ("beta".into(), CellOutcome::Promoted)]);
    // #1 and #2 both proved alpha at M3's identity: both groups survive.
    let alpha = main_record(&world, "alpha", &identity(&world, "alpha", M3)).expect("alpha promoted");
    let heads: Vec<&str> = alpha.groups().iter().map(CollectionGroup::head).collect();
    assert_eq!(heads.len(), 2);
    assert!(heads.contains(&id(P1).as_str()) && heads.contains(&id(P2).as_str()), "{heads:?}");
    assert!(main_record(&world, "beta", &identity(&world, "beta", M3)).is_some(), "beta came from #3's branch");
    let scopes: Vec<(&str, &str)> =
        boundary.sources.iter().map(|source| (source.cell.package.as_str(), source.scope.as_str())).collect();
    assert_eq!(
        scopes,
        [
            ("alpha", "prs/1"),
            ("alpha", "prs/2"),
            ("beta", branch("feature-3").label().as_str()),
        ]
    );
    // The boundary is stored as returned, and names the plan it used.
    let stored = PromotionBoundary::load(&stored_boundary(&world, M3).expect("stored")).expect("valid");
    assert_eq!(stored, boundary);
    assert!(world.store.bytes(&keys().plan(&boundary.plan_sha256).expect("key").0).is_some());
    // Main's pointer names the head being certified, at the identity key.
    let pointer = MainPointer::load(&world.store.bytes(&keys().latest(&cell("alpha")).expect("key").0).expect("a pointer"))
        .expect("valid");
    assert_eq!(pointer.head, id(M3));
    assert_eq!(pointer.inputs, identity(&world, "alpha", M3).segments().expect("segments").join("/"));
}

#[test]
fn a_direct_push_with_no_pull_requests_completes_an_empty_boundary() {
    let world = world(Vec::new());

    let boundary = promote(&world, M1).expect("promotion completes");

    assert!(boundary.pull_requests.is_empty() && boundary.sources.is_empty());
    assert_eq!(boundary.missed().count(), 2);
    assert!(stored_boundary(&world, M1).is_some());
    assert_eq!(writes_under(&world, "rb/main/"), 0);
    assert_eq!(writes_under(&world, "rb/revisions/"), 0);
}

#[test]
fn an_absent_record_is_a_miss_and_the_boundary_still_completes() {
    let world = world(vec![merged(1, P1, M1, "refs/heads/feature-1")]);
    record_history(&world);

    let boundary = promote(&world, M1).expect("promotion completes");

    assert_eq!(boundary.covered().collect::<Vec<_>>(), [1]);
    assert_eq!(outcomes(&boundary), [("alpha".into(), CellOutcome::Promoted), ("beta".into(), CellOutcome::Missing)]);
    assert_eq!(boundary.missed().cloned().collect::<Vec<_>>(), [cell("beta")]);
    assert!(world.store.bytes(&keys().latest(&cell("beta")).expect("key").0).is_none());
}

/// Selected tests are not the tier, whichever reason selected them: a merge
/// carries nothing of them to a plan that asks for the whole cell.
#[test]
fn a_scope_that_holds_nothing_is_listed_once_and_never_read() {
    let world = world(all_merged());

    promote(&world, M3).unwrap();

    let calls = world.store.calls();
    for scope in ["rb/prs/", "rb/branches/"] {
        assert_eq!(reads_under(&calls, scope), 0, "{scope}: {calls:?}");
    }
    let mut listed: Vec<&String> =
        calls.iter().filter(|(op, key)| *op == Op::List && !key.starts_with("rb/promotions/")).map(|(_, key)| key).collect();
    let every = listed.len();
    listed.sort();
    listed.dedup();
    assert!(!listed.is_empty() && listed.len() == every, "{calls:?}");
}

#[test]
fn a_narrowed_pass_is_never_promoted_to_a_whole_cell() {
    for filter in [crate::common::test_input("test(=one)"), crate::common::test_code("test(=one)")] {
        let world = world(vec![merged(1, P1, M1, "refs/heads/feature-1")]);
        let mut observed = observation("alpha", "pass", "run-1", None, &claimed(&world, "alpha", P1));
        observed.as_object_mut().expect("object").remove("observation_id");
        observed["cell"]["test_filter"] = json!(filter.expression);
        if filter.kind == evidence_client::contracts::FilterKind::TestCode {
            observed["cell"]["filter_kind"] = json!(filter.kind.as_str());
        }
        let body = load_strict(observed.to_string().as_bytes(), usize::MAX).expect("loads");
        observed["observation_id"] = observation_identity(body.as_object().expect("object")).into();
        let inputs = InputDescriptor::narrowed(&filter, ObjectId(world.repo.tree(P1)));
        publish(&world, &Scope::PullRequest(1), "alpha", &inputs, &[collection(&world, P1, vec![observed])]);

        let boundary = promote(&world, M1).expect("promotion completes");

        assert_eq!(outcomes(&boundary)[0], ("alpha".into(), CellOutcome::Missing), "{filter}");
        assert!(world.store.bytes(&keys().latest(&cell("alpha")).expect("key").0).is_none(), "{filter}");
        assert!(main_record(&world, "alpha", &inputs).is_none(), "{filter}");
    }
}

#[test]
fn a_pull_request_merged_after_the_head_waits_for_the_next_promotion() {
    let world = world(all_merged());
    record_history(&world);

    let boundary = promote(&world, M1).expect("promotion completes");

    assert_eq!(boundary.covered().collect::<Vec<_>>(), [1]);
}

// --- Squash, rebase, and input comparison --------------------------------------

#[test]
fn a_squash_merge_promotes_evidence_from_a_head_main_never_reaches() {
    let world = world(vec![merged(1, P1, M1, "refs/heads/feature-1")]);
    record_history(&world);
    assert_eq!(ready(world.repo.is_ancestor(&ObjectId(id(P1)), &ObjectId(id(M1)))).expect("git"), Some(false));

    let boundary = promote(&world, M1).expect("promotion completes");

    // The squash commit has the head's tree, so both keys carry it.
    assert_eq!(boundary.sources.len(), 2);
    for inputs in descriptors(&world, "alpha", M1) {
        let main = main_record(&world, "alpha", &inputs).expect("promoted under every key");
        let source = record(&Scope::PullRequest(1), "alpha", &inputs, &[retried(&world, "alpha", P1, "pr1")]);
        // The original group, its head, tree, and retry link, byte for byte;
        // nothing claims a test ran at the merge commit.
        assert_eq!(main.groups(), source.groups());
        assert_eq!(main.attachments(), source.attachments());
        assert_eq!(main.groups()[0].head(), id(P1));
        assert_eq!(main.header().scope, "main");
    }
}

#[test]
fn a_rebase_merge_promotes_only_the_cells_whose_inputs_still_match() {
    let world = world(vec![merged(3, P3, M3, "feature-3")]);
    record_history(&world);

    let boundary = promote(&world, M3).expect("promotion completes");

    // beta is unchanged by the rebase; alpha at P3 predates main's alpha.
    assert_eq!(outcomes(&boundary), [("alpha".into(), CellOutcome::Missing), ("beta".into(), CellOutcome::Promoted)]);
    let beta = main_record(&world, "beta", &identity(&world, "beta", M3)).expect("beta promoted by identity");
    assert_eq!(beta.groups()[0].head(), id(P3));
    assert_eq!(beta.groups()[0].tree(), world.repo.tree(P3));
    // M3's tree differs from P3's, so the exact-tree key found nothing.
    let tree = InputDescriptor::Tree(ObjectId(world.repo.tree(M3)));
    assert!(main_record(&world, "beta", &tree).is_none());
    assert!(main_record(&world, "alpha", &identity(&world, "alpha", M3)).is_none());
}

/// [`plan_bytes`] with `beta`'s macOS L1 a companion-only cell whose one
/// maintenance attachment declares `inputs`.
fn maintenance_plan_bytes(inputs: &[&str]) -> Vec<u8> {
    let mut plan: Value = serde_json::from_slice(&plan_bytes()).expect("plan");
    plan["cells"][1] = json!({
        "package": "beta", "environment": MACOS, "gate": "L1", "reusable": true, "execution": "execute",
        "companions_only": true, "target_kinds": [],
        "companions": [{
            "name": "sweep", "recipe": "bash scripts/sweep-tests.sh", "environment": MACOS, "counts": null,
            "counts_reason": "a maintenance suite reports one result per listed case",
            "maintenance": {"cases": ["space_at_floor"], "inputs": inputs},
        }],
    });
    plan.to_string().into_bytes()
}

/// The input keys a writer at `head` records `beta` under for `plan`.
fn maintenance_descriptors(world: &World, plan: &[u8], head: u64) -> Vec<InputDescriptor> {
    let plan = Plan::from_bytes(plan, "plan.json").expect("a valid plan");
    let planned = plan.cell(&cell("beta")).expect("a plan cell");
    assert!(planned.maintenance_bearing());
    let tree = ObjectId(world.repo.tree(head));
    ready(input_descriptors(world.repo.as_ref(), &plan, planned, &ObjectId(id(head)), &tree)).expect("descriptors")
}

#[test]
fn a_rebase_merge_promotes_a_maintenance_result_by_its_maintenance_identity() {
    // `beta/lib.rs` is the same at P3 and M3, the trees differ, and the
    // ordinary closure identity is not what a maintenance cell records.
    let plan = maintenance_plan_bytes(&["beta/lib.rs"]);
    let world = world(vec![merged(3, P3, M3, "feature-3")]);
    let at_pull = maintenance_descriptors(&world, &plan, P3);
    let InputDescriptor::Identity(claimed) = &at_pull[0] else { panic!("{at_pull:?}") };
    assert_ne!(InputDescriptor::Identity(claimed.clone()), identity(&world, "beta", P3), "domain-tagged, not the closure's");
    let pass = collection(&world, P3, vec![observation("beta", "pass", "pr3", None, claimed)]);
    for inputs in &at_pull {
        publish(&world, &branch("feature-3"), "beta", inputs, std::slice::from_ref(&pass));
    }

    let request = PromotionRequest::every_cell(context(), ObjectId(id(M3)), &plan, "plan.json").expect("a valid request");
    let boundary = ready(world.client.promote(&request)).expect("promotion completes");

    let at_head = maintenance_descriptors(&world, &plan, M3);
    assert_eq!(at_head[0], at_pull[0], "the declared input is unchanged, so the key is too");
    assert!(outcomes(&boundary).contains(&("beta".into(), CellOutcome::Promoted)), "{boundary:?}");
    let beta = main_record(&world, "beta", &at_head[0]).expect("promoted by its maintenance identity");
    assert_eq!(beta.groups()[0].head(), id(P3));
    assert!(main_record(&world, "beta", &at_head[1]).is_none(), "M3's tree differs from P3's");

    // An attachment that also declares the README (r0 at P3, r2 at M3)
    // keys M3's lookup elsewhere: nothing is promoted.
    let plan = maintenance_plan_bytes(&["README", "beta/lib.rs"]);
    let changed = self::world(vec![merged(3, P3, M3, "feature-3")]);
    let at_pull = maintenance_descriptors(&changed, &plan, P3);
    let InputDescriptor::Identity(claimed) = &at_pull[0] else { panic!("{at_pull:?}") };
    let pass = collection(&changed, P3, vec![observation("beta", "pass", "pr3", None, claimed)]);
    for inputs in &at_pull {
        publish(&changed, &branch("feature-3"), "beta", inputs, std::slice::from_ref(&pass));
    }
    let request = PromotionRequest::every_cell(context(), ObjectId(id(M3)), &plan, "plan.json").expect("a valid request");
    let boundary = ready(changed.client.promote(&request)).expect("promotion completes");
    assert!(outcomes(&boundary).contains(&("beta".into(), CellOutcome::Missing)), "{boundary:?}");
}

#[test]
fn only_groups_whose_committed_inputs_match_the_head_are_promoted() {
    let world = world(vec![merged(1, P1, M1, "refs/heads/feature-1")]);
    let at_head = identity(&world, "alpha", M1);
    let claimed = claimed(&world, "alpha", M1);
    // A record at M1's key holding a matching group, a group whose alpha
    // differs, and a group whose head Git does not hold, each claiming M1's
    // identity: a producer's claim is never taken as proof of equal inputs.
    let unknown = json!({"schema_version": 3, "environment": MACOS, "head": id(99), "tree": id(98),
        "observations": [observation("alpha", "pass", "unknown", None, &claimed)]})
    .to_string()
    .into_bytes();
    publish(
        &world,
        &Scope::PullRequest(1),
        "alpha",
        &at_head,
        &[passed(&world, "alpha", P1, "same"), passed_claiming(&world, "alpha", P3, "older", &claimed), unknown],
    );

    let boundary = promote(&world, M1).expect("promotion completes");

    let main = main_record(&world, "alpha", &at_head).expect("the matching group is promoted");
    assert_eq!(main.groups().len(), 1);
    assert_eq!(main.groups()[0].head(), id(P1));
    let mut found: Vec<(String, ContextOutcome)> = boundary.sources[0]
        .contexts
        .iter()
        .map(|context| (context.head.clone(), context.outcome))
        .collect();
    found.sort_by(|left, right| left.0.cmp(&right.0));
    let mut want = vec![
        (id(P1), ContextOutcome::Promoted),
        (id(P3), ContextOutcome::InputsDiffer),
        (id(99), ContextOutcome::InputsUnproved),
    ];
    want.sort_by(|left, right| left.0.cmp(&right.0));
    assert_eq!(found, want);
}

// --- Idempotence and merging -----------------------------------------------------

#[test]
fn promoting_identical_inputs_again_writes_nothing_new() {
    let world = world(vec![merged(1, P1, M1, "refs/heads/feature-1")]);
    record_history(&world);
    let first = promote(&world, M1).expect("promotion completes");
    let bytes = stored_boundary(&world, M1).expect("stored");
    let before = world.store.calls().len();

    // A completed head returns its boundary without another write.
    assert_eq!(promote(&world, M1).expect("again"), first);
    assert_eq!(writes_under_since(&world, before), 0);

    // Without the boundary, the rerun merges into records that already hold
    // everything: no new revision, and the same boundary bytes.
    let revisions = world.store.keys().iter().filter(|key| key.starts_with("rb/revisions/main/")).count();
    world.store.with(|objects| objects.remove(&keys().promotion(&ObjectId(id(M1))).expect("key").0));
    assert_eq!(promote(&world, M1).expect("rerun"), first);
    assert_eq!(stored_boundary(&world, M1).expect("stored"), bytes);
    assert_eq!(world.store.keys().iter().filter(|key| key.starts_with("rb/revisions/main/")).count(), revisions);
}

fn writes_under_since(world: &World, from: usize) -> usize {
    world.store.calls()[from..].iter().filter(|(op, _)| matches!(op, Op::PutCreate | Op::PutMatch)).count()
}

#[test]
fn promotion_merges_into_an_existing_main_record_and_keeps_both() {
    let world = world(vec![merged(1, P1, M1, "refs/heads/feature-1")]);
    record_history(&world);
    let at_head = identity(&world, "alpha", M1);
    publish(&world, &Scope::Main, "alpha", &at_head, &[passed(&world, "alpha", M1, "post-merge")]);

    promote(&world, M1).expect("promotion completes");

    let main = main_record(&world, "alpha", &at_head).expect("main");
    let mut heads: Vec<&str> = main.groups().iter().map(CollectionGroup::head).collect();
    heads.sort_unstable();
    assert_eq!(heads, [id(P1).as_str(), id(M1).as_str()]);
}

#[test]
fn a_fork_pull_request_is_covered_and_its_evidence_never_read() {
    let fork = PullRequestFacts { head_repository_id: 4242, ..merged(1, P1, M1, "refs/heads/feature-1") };
    let world = world(vec![fork]);
    // Fork jobs hold no credentials; even a record under the number is not read.
    publish_everywhere(&world, &Scope::PullRequest(1), "alpha", P1, &[passed(&world, "alpha", P1, "fork")]);
    let calls = world.store.calls().len();

    let boundary = promote(&world, M1).expect("promotion completes");

    assert_eq!(boundary.covered().collect::<Vec<_>>(), [1]);
    assert!(boundary.sources.is_empty());
    assert_eq!(boundary.missed().count(), 2);
    let after = world.store.calls()[calls..].to_vec();
    assert_eq!(reads_under(&after, "rb/prs/"), 0);
    assert_eq!(reads_under(&after, "rb/branches/"), 0);
}

// --- Errors leave no boundary ------------------------------------------------------

#[test]
fn a_forge_page_that_cannot_be_read_leaves_no_boundary() {
    let world = world_with(all_merged(), 1, Some(1));
    record_history(&world);

    let error = promote(&world, M3).expect_err("an unread page is not a short listing");

    assert!(matches!(error, EvidenceError::Unavailable(_)), "{error:?}");
    assert!(world.store.keys().iter().all(|key| !key.starts_with("rb/promotions/")));
    assert_eq!(writes_under(&world, "rb/main/"), 0);
}

#[test]
fn a_storage_error_or_missing_blob_leaves_no_boundary() {
    let world = world(vec![merged(1, P1, M1, "refs/heads/feature-1")]);
    record_history(&world);
    world.store.hook(Op::Get, "rb/prs/1/", 1, |_| Some(Fault::Fail(EvidenceError::Unauthorized("rb/prs/1".into()))));

    let error = promote(&world, M1).expect_err("a failed lookup is not a miss");
    assert!(matches!(error, EvidenceError::Unauthorized(_)), "{error:?}");
    assert!(stored_boundary(&world, M1).is_none());

    world.store.with(|objects| objects.remove(&keys().blob(&sha256(REPORT.as_bytes())).expect("key").0));
    let error = promote(&world, M1).expect_err("a cited blob is gone");
    assert!(matches!(error, EvidenceError::Missing(_)), "{error:?}");
    assert!(stored_boundary(&world, M1).is_none());
}

#[test]
fn forge_facts_that_cannot_be_verified_leave_no_boundary() {
    let unmerged = PullRequestFacts { merge_commit: None, ..merged(1, P1, M1, "refs/heads/feature-1") };
    let unknown = merged(2, P2, 77, "refs/heads/feature-2");
    let conflicting = vec![merged(1, P1, M1, "refs/heads/feature-1"), merged(1, P1, M2, "refs/heads/feature-1")];
    for (name, pulls, malformed) in [
        ("listed without a merge commit", vec![unmerged], true),
        ("merge commit Git cannot place", vec![unknown], false),
        ("listed twice with different facts", conflicting, true),
    ] {
        let world = world(pulls);
        let error = promote(&world, M2).expect_err(name);
        let class = if malformed { matches!(error, EvidenceError::Malformed { .. }) } else { matches!(error, EvidenceError::Unavailable(_)) };
        assert!(class, "{name}: {error:?}");
        assert!(stored_boundary(&world, M2).is_none(), "{name}");
    }
}

// --- Crashes, replay, and restart ----------------------------------------------------

#[test]
fn a_crash_after_each_copied_cell_converges_on_replay() {
    let control = world(all_merged());
    record_history(&control);
    promote(&control, M3).expect("the uninterrupted promotion");
    let promoted = |world: &World| -> Vec<(String, Vec<u8>)> {
        world
            .store
            .keys()
            .into_iter()
            .filter(|key| key.starts_with("rb/main/") || key.starts_with("rb/promotions/"))
            .map(|key| {
                let bytes = world.store.bytes(&key).expect("listed");
                let proof = if key.ends_with("/latest.json") {
                    let pointer = MainPointer::load(&bytes).expect("valid pointer");
                    let revision = world.store.bytes(&format!("rb/{}", pointer.revision)).expect("pointed revision");
                    pointer.verify(&revision).expect("pointer binding");
                    [pointer.head, pointer.inputs, pointer.sha256].join("/").into_bytes()
                } else if key.starts_with("rb/main/") {
                    let index = CellIndex::load(&bytes).expect("valid index");
                    let revision = world.store.bytes(&format!("rb/{}", index.revision)).expect("indexed revision");
                    index.verify(&revision).expect("index binding");
                    revision.to_vec()
                } else {
                    bytes.to_vec()
                };
                (key, proof)
            })
            .collect()
    };
    let expected = promoted(&control);

    // Lookups run alpha then beta; pointers follow every copy; the plan and
    // the boundary come last.
    for (point, op, prefix) in [
        ("before any copy", Op::PutCreate, "rb/revisions/main/"),
        ("after alpha was copied", Op::PutCreate, "rb/main/beta/"),
        ("after both cells were copied", Op::PutCreate, "rb/main/alpha/macos-latest/L1/latest.json"),
        ("after alpha's pointer", Op::PutCreate, "rb/main/beta/macos-latest/L1/latest.json"),
        ("before the plan", Op::PutCreate, "rb/plans/"),
        ("before the boundary", Op::PutCreate, "rb/promotions/"),
    ] {
        let world = world(all_merged());
        record_history(&world);
        world.store.hook(op, prefix, 1, |_| crash());

        promote(&world, M3).expect_err(point);
        assert!(stored_boundary(&world, M3).is_none(), "{point}: no boundary after a crash");

        let boundary = promote(&world, M3).unwrap_or_else(|error| panic!("{point}: replay: {error}"));
        assert_eq!(boundary.covered().collect::<Vec<_>>(), [1, 2, 3], "{point}");
        assert_eq!(promoted(&world), expected, "{point}: replay converges on the same indexed evidence");
        let writes = writes_under(&world, "rb/revisions/main/");
        assert_eq!(promote(&world, M3).expect("completed replay"), boundary);
        assert_eq!(writes_under(&world, "rb/revisions/main/"), writes, "{point}: completed boundary does not write again");
    }
}

#[test]
fn a_second_promotion_starts_at_the_last_completed_boundary() {
    let world = world(vec![merged(1, P1, M1, "refs/heads/feature-1")]);
    record_history(&world);
    promote(&world, M1).expect("first promotion");
    world.forge.set(vec![merged(2, P2, M2, "refs/heads/feature-2"), merged(1, P1, M1, "refs/heads/feature-1")]);
    let calls = world.store.calls().len();

    let boundary = promote(&world, M2).expect("second promotion");

    assert_eq!(boundary.previous, Some(id(M1)));
    assert_eq!(boundary.covered().collect::<Vec<_>>(), [2]);
    assert_eq!(reads_under(&world.store.calls()[calls..], "rb/prs/1/"), 0, "#1 is not read again");
    let covered = ready(covered_pull_requests(world.store.as_ref(), &keys(), &context())).expect("covered");
    assert_eq!(covered, BTreeMap::from([(1, ObjectId(id(M1))), (2, ObjectId(id(M2)))]));
}

#[test]
fn a_promotion_that_failed_leaves_its_pull_requests_to_the_next_head() {
    let world = world(vec![merged(1, P1, M1, "refs/heads/feature-1")]);
    record_history(&world);
    world.store.hook(Op::PutCreate, "rb/promotions/", 1, |_| crash());
    promote(&world, M1).expect_err("the first run crashed");
    world.forge.set(vec![merged(2, P2, M2, "refs/heads/feature-2"), merged(1, P1, M1, "refs/heads/feature-1")]);

    let boundary = promote(&world, M2).expect("the next head");

    assert_eq!(boundary.previous, None);
    assert_eq!(boundary.covered().collect::<Vec<_>>(), [1, 2]);
}

// --- Main's pointer --------------------------------------------------------------------

fn pointer(head: u64, revision: &str) -> MainPointer {
    let sha = sha256(revision.as_bytes());
    let attempt = format!("{}4{}8{}", &sha[..12], &sha[13..16], &sha[17..32]);
    MainPointer {
        head: id(head),
        inputs: format!("tree-{}", id(5)),
        revision: format!("revisions/main/alpha/{MACOS}/L1/tree-{}/{attempt}.json", id(5)),
        sha256: sha,
        bytes: 100,
    }
}

fn advance(world: &World, to: &MainPointer) -> PointerOutcome {
    ready(advance_pointer(world.store.as_ref(), &keys(), world.repo.as_ref(), &cell("alpha"), to)).expect("advance")
}

fn stored_pointer(world: &World) -> MainPointer {
    MainPointer::load(&world.store.bytes(&keys().latest(&cell("alpha")).expect("key").0).expect("a pointer")).expect("valid")
}

#[test]
fn the_pointer_never_moves_backward() {
    let world = world(Vec::new());
    assert_eq!(advance(&world, &pointer(M2, "a")), PointerOutcome::Created);
    assert_eq!(advance(&world, &pointer(M3, "b")), PointerOutcome::Advanced);

    assert_eq!(advance(&world, &pointer(M1, "c")), PointerOutcome::Refused);
    // A head Git cannot place is not a descendant either.
    assert_eq!(advance(&world, &pointer(77, "d")), PointerOutcome::Refused);
    assert_eq!(stored_pointer(&world), pointer(M3, "b"));
}

#[test]
fn an_equal_pointer_is_unchanged_and_an_equal_head_may_name_a_newer_revision() {
    let world = world(Vec::new());
    advance(&world, &pointer(M1, "a"));
    let writes = writes_under(&world, "rb/main/");

    assert_eq!(advance(&world, &pointer(M1, "a")), PointerOutcome::Unchanged);
    assert_eq!(writes_under(&world, "rb/main/"), writes);
    assert_eq!(advance(&world, &pointer(M1, "b")), PointerOutcome::Advanced);
    assert_eq!(stored_pointer(&world), pointer(M1, "b"));
}

#[test]
fn a_pointer_writer_that_loses_the_race_decides_again_by_ancestry() {
    let latest = keys().latest(&cell("alpha")).expect("key").0;
    for (rival, expected, survivor) in [
        // A newer run won: the loser must not move the pointer back.
        (pointer(M3, "rival"), PointerOutcome::Refused, pointer(M3, "rival")),
        // An older run won: the loser's descendant head still advances it.
        (pointer(M1, "rival"), PointerOutcome::Advanced, pointer(M2, "ours")),
    ] {
        let world = world(Vec::new());
        advance(&world, &pointer(M1, "start"));
        let text = rival.to_canonical().expect("canonical");
        let key = latest.clone();
        world.store.hook(Op::PutMatch, &latest, 1, move |objects| {
            objects.insert(&key, text.clone());
            None
        });

        assert_eq!(advance(&world, &pointer(M2, "ours")), expected);
        assert_eq!(stored_pointer(&world), survivor);
    }
}

#[test]
fn a_late_same_repository_import_replays_a_completed_merge_boundary() {
    let world = world(all_merged());
    ready(world.client.promote(&request(M2))).unwrap();
    ready(world.client.promote(&request(M3))).unwrap();
    let before = stored_boundary(&world, M3).unwrap();
    let late = passed(&world, "alpha", P2, "late-pr2");
    publish_everywhere(&world, &Scope::PullRequest(2), "alpha", P2, &[late]);
    let descriptor = descriptors(&world, "alpha", M3)[0].clone();
    assert!(main_record(&world, "alpha", &descriptor).is_none());
    ready(world.client.reconcile_late(&Scope::PullRequest(2), &ObjectId(id(P2)), "refs/heads/feature-2")).unwrap();
    assert!(main_record(&world, "alpha", &descriptor).is_some());
    assert_eq!(stored_boundary(&world, M3).unwrap(), before);
}

#[test]
fn promotion_moves_an_attempt_proof_to_main_byte_for_byte() {
    let world = world(vec![merged(1, P1, M1, "refs/heads/feature-1")]);
    record_history(&world);
    let collections = [retried(&world, "alpha", P1, "pr1")];
    let proven_at = |scope: &Scope, inputs: &InputDescriptor| {
        let source = record(scope, "alpha", inputs, &collections);
        let rerun = source.groups()[0]
            .observations()
            .iter()
            .find(|observation| observation.outcome() == "pass")
            .expect("the rerun")
            .id()
            .to_owned();
        proven(&source, &[rerun.as_str()])
    };
    for inputs in descriptors(&world, "alpha", P1) {
        store_record(&world, &Scope::PullRequest(1), "alpha", &inputs, &proven_at(&Scope::PullRequest(1), &inputs));
    }
    world.store.insert(&keys().blob(&listing_blob().sha256).expect("blob key").0, LISTING);

    promote(&world, M1).expect("promotion completes");

    let proofs = |record: &CellRecord| -> serde_json::Value {
        serde_json::from_str::<serde_json::Value>(&record.to_canonical().expect("canonical")).expect("JSON")["attempt_proofs"].clone()
    };
    for inputs in descriptors(&world, "alpha", M1) {
        let main = main_record(&world, "alpha", &inputs).expect("promoted");
        let source = proven_at(&Scope::PullRequest(1), &inputs);
        assert_eq!(main.header().scope, "main");
        assert_eq!(main.generation(), 2);
        assert_eq!(proofs(&main), proofs(&source), "the proof moves without being rewritten");
        assert!(!proofs(&main).as_object().expect("a map").is_empty());
    }
}

// --- Evidence read at another commit -------------------------------------------

/// A pass of selected tests counts at another commit exactly when the
/// package's inputs, and the paths the plan says those tests read, are the
/// same there. `P3` and `M3` differ in `alpha` and `README` and agree in
/// `beta`.
#[test]
fn a_pass_of_selected_tests_qualifies_where_its_inputs_are_unchanged() {
    let filter = crate::common::test_input("test(=one)");
    let plan = |generation: u64, reads: Option<&[&str]>| {
        let listed = |package: &str| {
            let mut record = json!({"package": package, "input_paths": [package]});
            if let Some(reads) = reads {
                record["selected_test_reads"] = json!(reads);
            }
            record
        };
        let cell = |package| json!({"package": package, "environment": MACOS, "gate": "L1", "reusable": true, "test_filter": filter.expression});
        let document = json!({
            "schema_version": generation,
            "packages": [listed("alpha"), listed("beta")],
            "cells": [cell("alpha"), cell("beta")],
        });
        Plan::from_bytes(document.to_string().as_bytes(), "plan.json").expect("a valid plan")
    };
    let cases: [(u64, Option<&[&str]>, CellState); 4] = [
        (14, Some(&["docs/absent.md"]), CellState::Accepted),
        (14, Some(&["README"]), CellState::Missing),
        (14, None, CellState::Missing),
        (12, None, CellState::Missing),
    ];
    for (generation, reads, beta) in cases {
        let world = world(Vec::new());
        let plan = plan(generation, reads);
        for package in ["alpha", "beta"] {
            let planned = plan.cell(&cell(package)).expect("a plan cell");
            let recorded = ready(cell_identity(world.repo.as_ref(), &plan, Some(planned), &ObjectId(id(P3)), package, "L1")).expect("an identity");
            let mut observed = observation(package, "pass", "run-1", None, &recorded);
            observed.as_object_mut().expect("object").remove("observation_id");
            observed["cell"]["test_filter"] = json!(filter.expression);
            let body = load_strict(observed.to_string().as_bytes(), usize::MAX).expect("loads");
            observed["observation_id"] = observation_identity(body.as_object().expect("object")).into();
            let collections = [collection(&world, P3, vec![observed])];
            let tree = ObjectId(world.repo.tree(P3));
            let keys = ready(input_descriptors(world.repo.as_ref(), &plan, planned, &ObjectId(id(P3)), &tree)).expect("keys");
            for inputs in keys {
                publish(&world, &Scope::Main, package, &inputs, &collections);
            }
        }
        for (head, expected) in [(P3, [CellState::Accepted, CellState::Accepted]), (M3, [CellState::Missing, beta])] {
            let request = VerificationRequest::every_cell(context(), Scope::Main, ObjectId(id(head)), plan.clone()).expect("valid");
            let result = ready(world.client.evaluate(&request)).expect("evaluates");
            let states: Vec<CellState> = result.decisions.iter().map(|decision| decision.state).collect();
            assert_eq!(states, expected, "version {generation} reading {reads:?} at {head}: {:?}", result.decisions);
        }
    }
}

/// `beta`'s check compiles its unchanged dependent `alpha`, whose files
/// differ between `P3` and `M3` and agree between `M1` and `M2`. A failure
/// needs no artifacts, so its verdict shows whether the inputs matched.
#[test]
fn a_check_of_dependents_is_compared_by_their_files_too() {
    let check = CellKey { gate: "check".into(), ..cell("beta") };
    let plan = |stated: bool| {
        let mut seam = json!({"dependents": ["alpha"], "check_args": "-p alpha", "native": []});
        if stated {
            seam["input_paths"] = json!(["alpha"]);
        }
        let document = json!({
            "schema_version": 14,
            "packages": [{"package": "beta", "input_paths": ["beta"], "dependent_seam": seam}],
            "cells": [{"package": "beta", "environment": MACOS, "gate": "check", "reusable": true, "dependents": ["alpha"]}],
        });
        Plan::from_bytes(document.to_string().as_bytes(), "plan.json").expect("a valid plan")
    };
    let world = world(Vec::new());
    let decide = |stated: bool, ran: u64, head: u64| {
        let status = br#"{"package":"beta","job":"check","environment":"macos-latest","result":"failure","dependents":["alpha"]}"#;
        let failed = CommandObservation::new(CommandObservationBody {
            repository_id: context().repository_id,
            environment: MACOS.into(),
            head: id(ran),
            tree: world.repo.tree(ran),
            run: CommandRun { workflow: "local:capture".into(), run_id: "1".repeat(64), attempt: 1 },
            package: "beta".into(),
            gate: "check".into(),
            gate_input_identity: "deadbeefcafe".into(),
            invocation: Invocation { command: "check".into(), target_kinds: Vec::new(), dependents: vec!["alpha".into()], companions: Vec::new() },
            outcome: "fail".into(),
            status: ArtifactRef { reference: "status.json".into(), sha256: sha256(status), bytes: status.len() as u64 },
            completion: None,
            retry_of: None,
        })
        .expect("a valid observation");
        let groups = [CommandGroup::new(vec![failed]).expect("a group")];
        let decided = ready(resolve_command_proofs(
            &plan(stated), &ObjectId(id(head)), &check, &groups, &BTreeMap::new(), world.repo.as_ref(), CommandPolicy::Scheduling,
        ))
        .expect("resolves");
        assert!(decided.failed || decided.reasons[0].starts_with("gate-inputs-changed: "), "{decided:?}");
        decided.failed
    };
    assert!(decide(true, M1, M2), "neither beta nor alpha changed");
    assert!(!decide(true, P3, M3), "only the dependent changed");
    assert!(!decide(false, M1, M2), "a plan that does not state the dependent's files proves only its exact tree");
    assert!(decide(false, P1, M1), "one tree");
}
