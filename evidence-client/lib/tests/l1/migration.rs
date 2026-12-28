//! L1: the note import (`migration::import_notes`), its journal, and the
//! rollback export (`migration::export_notes`).
//!
//! Every Git fixture is a throwaway repository under a temporary directory,
//! built with the `git` program (commits through `commit-tree`, notes
//! exactly as the note-era publisher attached them) and read back through
//! `GixObjects`. The bucket is the in-memory conditional store.

use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

use async_trait::async_trait;
use evidence_client::canonical::{canonical, load_strict, observation_identity};
use evidence_client::contracts::{
    Availability, CellRecord, Document, DocumentError, HostReportReader, MigrationJournal, ReportReadFailure,
    ReportReader, UNRETAINED_REPORT_SHA256, adapt_receipt, adapt_receipt_retaining,
};
use evidence_client::git_inputs::{GixObjects, InputIdentity, ObjectId, gate_input_identity, identity_v1};
use evidence_client::keys::{InputDescriptor, Keys};
use evidence_client::migration::{
    AUTHORITY_PATH, Authority, ExportAction, GitNotes, ImportMode, ImportOutcome, ImportRequest,
    ImportSources, MainAuthority, MainFileError, NoArtifacts, NoteRepository, export_notes, import_notes,
    read_authority,
};
use evidence_client::pending::{PendingStore, SourceContext};
use evidence_client::promotion::{PullRequestFacts, PullRequestPage, ReleaseFacts};
use evidence_client::qualification::Plan;
use evidence_client::recording::{self, NativeFiles, RecordingRequest};
use evidence_client::{
    CellKey, CellState, Clock, EvidenceClient, EvidenceError, Forge, RepositoryContext, Scope, Services,
    VerificationRequest,
};
use serde_json::{Value, json};

use crate::common::memory::{Fault, MemoryStore, Op};
use crate::common::ready;

const LINUX: &str = "ubuntu-latest";
const MAC: &str = "macos-latest";
const JOURNAL: &str = "rb/control/migration.json";

fn local(environment: &str) -> String {
    format!("refs/notes/ci-local/{environment}")
}

fn remote(environment: &str) -> String {
    format!("refs/notes/ci-remote/{environment}")
}

// --- Fixtures ----------------------------------------------------------------

/// A throwaway repository with commits, notes, and a report directory.
struct Fixture {
    _temp: tempfile::TempDir,
    root: PathBuf,
    repo: PathBuf,
    /// Each [`Fixture::commit`]'s tree, so [`Fixture::tree`] starts no `git`
    /// for it (a start costs 25-47 ms on native Windows).
    trees: Mutex<BTreeMap<String, String>>,
}

fn git_in(repo: &Path, args: &[&str], input: Option<&[u8]>) -> String {
    let mut child = Command::new("git")
        .arg("-C")
        .arg(repo)
        .args(args)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", repo.join("no-global-config"))
        .stdin(if input.is_some() { Stdio::piped() } else { Stdio::null() })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn git");
    if let (Some(bytes), Some(mut stdin)) = (input, child.stdin.take()) {
        use std::io::Write as _;
        stdin.write_all(bytes).expect("git stdin");
    }
    let output = child.wait_with_output().expect("git");
    assert!(output.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&output.stderr));
    String::from_utf8_lossy(&output.stdout).trim().to_owned()
}

fn init(repo: &Path) {
    std::fs::create_dir_all(repo).expect("repo dir");
    git_in(repo, &["init", "-q"], None);
    std::fs::write(
        repo.join(".git").join("config"),
        "[core]\n\trepositoryformatversion = 0\n\tbare = false\n[user]\n\tname = Fixture\n\temail = fixture@example.invalid\n[commit]\n\tgpgsign = false\n",
    )
    .expect("git config");
}

impl Fixture {
    fn new() -> Self {
        let temp = tempfile::tempdir().expect("temp dir");
        let root = temp.path().to_path_buf();
        let repo = root.join("repo");
        init(&repo);
        Self { _temp: temp, root, repo, trees: Mutex::default() }
    }

    fn git(&self, args: &[&str], input: Option<&[u8]>) -> String {
        git_in(&self.repo, args, input)
    }

    /// A commit whose tree holds one file named after `message`.
    fn commit(&self, parent: Option<&str>, message: &str) -> String {
        let blob = self.git(&["hash-object", "-w", "--stdin"], Some(message.as_bytes()));
        let tree = self.git(&["mktree"], Some(format!("100644 blob {blob}\t{message}.txt\n").as_bytes()));
        let mut args = vec!["commit-tree", tree.as_str(), "-m", message];
        if let Some(parent) = parent {
            args.extend(["-p", parent]);
        }
        let commit = self.git(&args, None);
        self.trees.lock().expect("tree cache").insert(commit.clone(), tree);
        commit
    }

    fn tree(&self, commit: &str) -> String {
        if let Some(tree) = self.trees.lock().expect("tree cache").get(commit) {
            return tree.clone();
        }
        self.git(&["rev-parse", &format!("{commit}^{{tree}}")], None)
    }

    fn note(&self, reference: &str, commit: &str, bytes: &[u8]) {
        let blob = self.git(&["hash-object", "-w", "--stdin"], Some(bytes));
        self.git(&["notes", "--ref", reference, "add", "-f", "-C", &blob, commit], None);
    }

    fn refs(&self) -> BTreeMap<String, String> {
        self.git(&["for-each-ref", "--format=%(refname) %(objectname)", "refs/notes/"], None)
            .lines()
            .filter_map(|line| line.split_once(' '))
            .map(|(name, oid)| (name.to_owned(), oid.to_owned()))
            .collect()
    }

    /// An absolute report directory with `files` written into it.
    fn reports(&self, tag: &str, files: &[(&str, &[u8])]) -> String {
        let directory = self.root.join("reports").join(tag);
        std::fs::create_dir_all(&directory).expect("report dir");
        for (name, bytes) in files {
            std::fs::write(directory.join(name), bytes).expect("report");
        }
        directory.display().to_string()
    }

    fn evidence(&self, name: &str) -> PendingStore {
        PendingStore::open(&self.root.join(name), &RepositoryContext::rusty_biscuit()).expect("pending store")
    }
}

fn report(package: &str) -> Vec<u8> {
    format!("<testsuites name=\"{package}\" tests=\"10\"/>").into_bytes()
}

/// One observation of `package`'s `L1` citing `{package}-L1.xml` in
/// `report_dir` with the digest of `bytes`.
struct Obs<'a> {
    package: &'a str,
    outcome: &'a str,
    report_dir: &'a str,
    bytes: &'a [u8],
    run: &'a str,
    retry_of: Option<&'a str>,
}

impl<'a> Obs<'a> {
    fn new(package: &'a str, outcome: &'a str, report_dir: &'a str, bytes: &'a [u8]) -> Self {
        Self { package, outcome, report_dir, bytes, run: "run1", retry_of: None }
    }
}

fn cell(package: &str, outcome: &str) -> Value {
    let passed = outcome == "pass";
    let mut cell = json!({
        "backends": [], "completion": "complete",
        "counts": {"errored": 0, "failed": if passed { 0 } else { 1 }, "passed": if passed { 9 } else { 8 }, "skipped": 1, "total": 10},
        "duration_s": 35, "exit_code": if passed { 0 } else { 100 }, "gate": "L1",
        "gate_input_identity": "deadbeefcafe", "outcome": outcome, "package": package, "report": format!("{package}-L1.xml"),
    });
    if !passed {
        cell["failed_tests"] = json!([format!("{package}::tests::broken")]);
    }
    cell
}

fn observation(observed: &Obs<'_>) -> Value {
    let path = format!("{}-L1.xml", observed.package);
    let mut observation = json!({
        "base": "a".repeat(40),
        "cell": cell(observed.package, observed.outcome),
        "completion": "complete",
        "producer": {"host": {"kernel": "Linux 6.8.0", "os": "Linux", "report_dir": observed.report_dir}, "kind": "hook", "run_id": observed.run},
        "reports": [{"bytes": observed.bytes.len(), "path": path, "sha256": biscuit_hash::sha256_hash_bytes(observed.bytes), "store": "host-dir"}],
        "scope_identity": "0123456789abcdef",
    });
    if let Some(previous) = observed.retry_of {
        observation["retry_of"] = json!(previous);
    }
    let body = lossless(&observation).as_object().expect("object").clone();
    observation["observation_id"] = observation_identity(&body).into();
    observation
}

fn id(observation: &Value) -> String {
    observation["observation_id"].as_str().expect("id").to_owned()
}

fn lossless(value: &Value) -> evidence_client::canonical::Json {
    load_strict(value.to_string().as_bytes(), usize::MAX).expect("loads")
}

/// A canonical version-3 collection, as the note-era publisher wrote one.
fn collection(environment: &str, head: &str, tree: &str, observations: &[Value]) -> Vec<u8> {
    let mut observations = observations.to_vec();
    observations.sort_by_key(id);
    let value = json!({"schema_version": 3, "environment": environment, "head": head, "tree": tree, "observations": observations});
    canonical(&lossless(&value)).into_bytes()
}

fn receipt(version: u64, environment: &str, head: &str, tree: &str, report_dir: &str, cells: &[Value]) -> Value {
    json!({
        "base": "a".repeat(40), "cells": cells, "completion": "complete", "environment": environment, "head": head,
        "host": {"kernel": "Linux 6.8.0", "os": "Linux", "report_dir": report_dir},
        "schema_version": version, "scope_identity": "0123456789abcdef", "tree": tree,
    })
}

fn plan() -> (Plan, String) {
    let cells: Vec<Value> = ["alpha", "beta", "gamma", "delta"]
        .iter()
        .map(|package| json!({"package": package, "environment": LINUX, "gate": "L1", "reusable": true}))
        .collect();
    let value = json!({ "schema_version": 10, "cells": cells });
    let text = value.to_string();
    (Plan::from_bytes(text.as_bytes(), "plan.json").expect("plan"), biscuit_hash::sha256_hash_bytes(text.as_bytes()))
}

fn request(tip: &str) -> ImportRequest {
    let (plan, plan_sha256) = plan();
    ImportRequest { context: RepositoryContext::rusty_biscuit(), plan, plan_sha256, main_tip: ObjectId(tip.to_owned()) }
}

/// A [`ReportReader`] that counts its reads.
struct Counting {
    inner: HostReportReader,
    reads: Cell<usize>,
}

impl Counting {
    fn new() -> Self {
        Self { inner: HostReportReader::new("/nonexistent-home"), reads: Cell::new(0) }
    }
}

impl ReportReader for Counting {
    fn read(&self, report_dir: &str, report_path: &str) -> Result<Vec<u8>, ReportReadFailure> {
        self.reads.set(self.reads.get() + 1);
        self.inner.read(report_dir, report_path)
    }
}

fn run(
    fixture: &Fixture,
    tip: &str,
    store: &MemoryStore,
    staging: &PendingStore,
    reports: &dyn ReportReader,
    pending: Option<&PendingStore>,
) -> Result<ImportOutcome, EvidenceError> {
    let git = GixObjects::open(&fixture.repo).expect("open fixture");
    let sources = ImportSources { git: &git, revisions: &git, reports, artifacts: &NoArtifacts, pending };
    ready(import_notes(&request(tip), &sources, ImportMode::Import { store, staging, authority: evidence_client::migration::Authority::Paused, inventory: None }))
}

fn import(fixture: &Fixture, tip: &str, store: &MemoryStore) -> ImportOutcome {
    let staging = fixture.evidence("staging");
    run(fixture, tip, store, &staging, &Counting::new(), None).expect("import")
}

fn disposition<'a>(outcome: &'a ImportOutcome, id: &str, reference: &str) -> &'a str {
    outcome
        .journal
        .records
        .iter()
        .find(|record| record.id == id && record.reference == reference)
        .map(|record| record.disposition.as_str())
        .unwrap_or_else(|| panic!("no record {id} on {reference}: {:#?}", outcome.journal.records))
}

fn keys() -> Keys {
    Keys::new(&RepositoryContext::rusty_biscuit())
}

fn cell_key(package: &str, environment: &str) -> CellKey {
    CellKey { package: package.into(), environment: environment.into(), gate: "L1".into() }
}

fn record_at(store: &MemoryStore, package: &str, environment: &str, tree: &str) -> CellRecord {
    let inputs = InputDescriptor::Tree(ObjectId(tree.to_owned()));
    ready(recording::read_record(store, &keys(), &Scope::Main, &cell_key(package, environment), &inputs))
        .expect("read")
        .unwrap_or_else(|| panic!("no record of {package} at {tree}"))
}

fn writes(store: &MemoryStore) -> usize {
    store.count(Op::PutCreate) + store.count(Op::PutMatch)
}

// --- Import ------------------------------------------------------------------

#[test]
fn import_keeps_collection_ids_and_bytes_and_leaves_every_note_ref_unchanged() {
    let fixture = Fixture::new();
    let a = fixture.commit(None, "a");
    let b = fixture.commit(Some(&a), "b");
    let bytes = report("alpha");
    let dir = fixture.reports("b", &[("alpha-L1.xml", &bytes)]);
    let passed = observation(&Obs::new("alpha", "pass", &dir, &bytes));
    let note = collection(LINUX, &b, &fixture.tree(&b), std::slice::from_ref(&passed));
    fixture.note(&local(LINUX), &b, &note);
    fixture.note(&remote(LINUX), &b, &note);
    // Frozen history: the retired scope-receipt ref. It names no
    // environment, so the import neither reads it nor moves it.
    fixture.note("refs/notes/ci-local/scope", &b, b"{\"scope\":true}");
    let before = fixture.refs();

    let store = MemoryStore::new();
    let outcome = import(&fixture, &b, &store);

    assert_eq!(fixture.refs(), before, "the import never moves a note ref");
    assert_eq!(outcome.journal.state, "reconciled");
    let refs: Vec<&str> = outcome.journal.refs.iter().map(|found| found.name.as_str()).collect();
    assert_eq!(refs, [local(LINUX), remote(LINUX)], "a note ref that names no environment is not read");
    assert_eq!(disposition(&outcome, &id(&passed), &local(LINUX)), "imported");
    let note_blob = fixture.git(&["hash-object", "--stdin"], Some(&note));
    assert_eq!(disposition(&outcome, &note_blob, &remote(LINUX)), "duplicate");

    let record = record_at(&store, "alpha", LINUX, &fixture.tree(&b));
    let group = &record.groups()[0];
    assert_eq!(group.observations()[0].id(), id(&passed), "the original observation ID");
    let stored: Value = serde_json::from_str(&record.to_canonical().expect("canonical")).expect("json");
    assert_eq!(stored["groups"][0]["collection_sha256"].as_str().expect("digest"), biscuit_hash::sha256_hash_bytes(&note), "the note's exact bytes");
    let blob = keys().blob(&biscuit_hash::sha256_hash_bytes(&bytes)).expect("blob key");
    assert_eq!(store.bytes(&blob.0).as_deref(), Some(bytes.as_slice()), "the retrieved report bytes");
    assert!(!store.keys().iter().any(|key| key.starts_with("rb/legacy/")));
}

/// `collection`, a version-3 note's bytes, as the version-4 note a host
/// publishes when it also holds a lint record of the same head.
fn with_command(collection: &[u8]) -> Vec<u8> {
    let mut note: Value = serde_json::from_slice(collection).expect("JSON");
    let text = |name: &str| note[name].as_str().expect("text").to_owned();
    let (environment, head, tree) = (text("environment"), text("head"), text("tree"));
    let record = crate::command_records::record_with(|body| {
        body.environment = environment;
        body.head = head;
        body.tree = tree;
    });
    note["schema_version"] = json!(4);
    note["commands"] = json!([serde_json::from_str::<Value>(&canonical(&record.to_json())).expect("JSON")]);
    canonical(&lossless(&note)).into_bytes()
}

#[test]
fn import_reads_a_version_4_note_as_the_version_3_collection_inside_it() {
    let fixture = Fixture::new();
    let head = fixture.commit(None, "a");
    let tree = fixture.tree(&head);
    let bytes = report("alpha");
    let dir = fixture.reports("a", &[("alpha-L1.xml", &bytes)]);
    let passed = observation(&Obs::new("alpha", "pass", &dir, &bytes));
    let plain = collection(LINUX, &head, &tree, std::slice::from_ref(&passed));
    fixture.note(&local(LINUX), &head, &with_command(&plain));

    let store = MemoryStore::new();
    let outcome = import(&fixture, &head, &store);

    assert_eq!(disposition(&outcome, &id(&passed), &local(LINUX)), "imported");
    assert_eq!(outcome.journal.records.len(), 1, "the lint record is not journaled: {:#?}", outcome.journal.records);
    assert_eq!(outcome.journal.records[0].generation, "collection");
    let record = record_at(&store, "alpha", LINUX, &tree);
    assert!(record.command_groups().is_empty());
    let stored: Value = serde_json::from_str(&record.to_canonical().expect("canonical")).expect("json");
    assert_eq!(stored["groups"][0]["collection_sha256"], json!(biscuit_hash::sha256_hash_bytes(&plain)));
}

#[test]
fn import_rejects_a_malformed_version_4_note() {
    let fixture = Fixture::new();
    let head = fixture.commit(None, "a");
    let bytes = report("alpha");
    let dir = fixture.reports("a", &[("alpha-L1.xml", &bytes)]);
    let passed = observation(&Obs::new("alpha", "pass", &dir, &bytes));
    let plain = collection(LINUX, &head, &fixture.tree(&head), &[passed]);
    let mut note: Value = serde_json::from_slice(&with_command(&plain)).expect("JSON");
    note["commands"][0]["members"] = json!({});
    fixture.note(&local(LINUX), &head, note.to_string().as_bytes());

    let store = MemoryStore::new();
    let outcome = import(&fixture, &head, &store);

    let [record] = outcome.journal.records.as_slice() else { panic!("{:#?}", outcome.journal.records) };
    assert_eq!((record.generation.as_str(), record.disposition.as_str()), ("collection", "rejected"));
    assert!(record.justification.starts_with("/commands/0/members: "), "{}", record.justification);
}

/// A Git-note pass recorded under the version 1 rules proves only the tree it
/// ran on; one recorded under today's rules is also reusable by its inputs.
#[test]
fn import_never_records_a_version_1_digest_under_an_input_identity() {
    let fixture = Fixture::new();
    let head = fixture.commit(None, "a");
    let git = GixObjects::open(&fixture.repo).expect("open fixture");
    let commit = ObjectId(head.clone());
    let paths = vec!["a.txt".to_owned()];
    let packages: Vec<Value> = ["alpha", "beta"].iter().map(|name| json!({"package": name, "input_paths": paths})).collect();
    let cells: Vec<Value> = ["alpha", "beta"]
        .iter()
        .map(|package| json!({"package": package, "environment": LINUX, "gate": "L1", "reusable": true}))
        .collect();
    let text = json!({"schema_version": 14, "packages": packages, "cells": cells}).to_string();
    let plan = Plan::from_bytes(text.as_bytes(), "plan.json").expect("plan");
    let current = |package: &str| {
        let inputs = plan.cell_inputs(package, "L1").expect("a declared closure");
        match ready(gate_input_identity(&git, &commit, &inputs)).expect("readable") {
            InputIdentity::Proved(identity) => identity,
            InputIdentity::Unproved(reason) => panic!("{package}: {reason:?}"),
        }
    };
    let InputIdentity::Proved(version_1) =
        ready(identity_v1::gate_input_identity(&git, &commit, &paths, Some("L1"))).expect("readable")
    else {
        panic!("version 1 proves this tree")
    };
    let recorded = [("alpha", version_1.clone()), ("beta", current("beta"))];
    assert_ne!(version_1, current("alpha"));

    let mut observations = Vec::new();
    for (package, identity) in &recorded {
        let bytes = report(package);
        let dir = fixture.reports(package, &[(&format!("{package}-L1.xml"), &bytes)]);
        let mut passed = observation(&Obs::new(package, "pass", &dir, &bytes));
        passed["cell"]["gate_input_identity"] = json!(identity);
        passed.as_object_mut().expect("object").remove("observation_id");
        let body = lossless(&passed).as_object().expect("object").clone();
        passed["observation_id"] = observation_identity(&body).into();
        observations.push(passed);
    }
    fixture.note(&local(LINUX), &head, &collection(LINUX, &head, &fixture.tree(&head), &observations));

    let store = MemoryStore::new();
    let staging = fixture.evidence("staging");
    let reports = Counting::new();
    let sources = ImportSources { git: &git, revisions: &git, reports: &reports, artifacts: &NoArtifacts, pending: None };
    let request = ImportRequest {
        context: RepositoryContext::rusty_biscuit(),
        plan_sha256: biscuit_hash::sha256_hash_bytes(text.as_bytes()),
        plan: Plan::from_bytes(text.as_bytes(), "plan.json").expect("plan"),
        main_tip: commit.clone(),
    };
    let mode = ImportMode::Import {
        store: &store,
        staging: &staging,
        authority: evidence_client::migration::Authority::Paused,
        inventory: None,
    };
    ready(import_notes(&request, &sources, mode)).expect("import");

    let by_identity = |package: &str, identity: String| {
        ready(recording::read_record(&store, &keys(), &Scope::Main, &cell_key(package, LINUX), &InputDescriptor::Identity(identity)))
            .expect("read")
            .is_some()
    };
    record_at(&store, "alpha", LINUX, &fixture.tree(&head));
    assert!(!by_identity("alpha", version_1), "the version 1 digest is no key");
    assert!(!by_identity("alpha", current("alpha")), "a version 1 pass earns no version 2 identity");
    assert!(by_identity("beta", current("beta")));
}

#[test]
fn import_adapts_a_version_2_receipt_exactly_once() {
    let fixture = Fixture::new();
    let a = fixture.commit(None, "a");
    let bytes = report("alpha");
    let dir = fixture.reports("a", &[("alpha-L1.xml", &bytes)]);
    let tree = fixture.tree(&a);
    let document = receipt(2, LINUX, &a, &tree, &dir, &[cell("alpha", "pass")]);
    let text = document.to_string();
    fixture.note(&local(LINUX), &a, text.as_bytes());
    fixture.note(&remote(LINUX), &a, text.as_bytes());
    let adapted = adapt_receipt(&lossless(&document), &HostReportReader::new("/nonexistent-home")).expect("adapts");

    let store = MemoryStore::new();
    let staging = fixture.evidence("staging");
    let reader = Counting::new();
    let first = run(&fixture, &a, &store, &staging, &reader, None).expect("import");
    // One read adapts the local copy and one retrieves the bytes the record
    // cites; the remote copy is a duplicate and is never adapted.
    assert_eq!(reader.reads.get(), 2);
    let observation = &adapted.observation_ids[0];
    assert_eq!(disposition(&first, observation, &local(LINUX)), "imported");
    let imported = first.journal.records.iter().find(|record| &record.id == observation).expect("record");
    assert_eq!(imported.generation, "receipt");
    let record = record_at(&store, "alpha", LINUX, &tree);
    assert_eq!(record.groups()[0].observations()[0].id(), observation, "the adapter's observation ID");

    let calls = writes(&store);
    let second = run(&fixture, &a, &store, &staging, &reader, None).expect("rerun");
    assert_eq!(reader.reads.get(), 2, "a written receipt is never adapted again");
    assert_eq!(writes(&store), calls);
    assert_eq!(second.journal, first.journal);
}

#[test]
fn import_writes_a_version_1_receipt_unchanged_as_an_exact_tree_legacy_record() {
    let fixture = Fixture::new();
    let a = fixture.commit(None, "a");
    let tree = fixture.tree(&a);
    let text = receipt(1, MAC, &a, &tree, "~/ci-evidence/a", &[cell("alpha", "pass")]).to_string();
    fixture.note(&local(MAC), &a, text.as_bytes());

    let store = MemoryStore::new();
    let outcome = import(&fixture, &a, &store);

    let key = keys().legacy(MAC, &ObjectId(tree.clone())).expect("legacy key");
    assert_eq!(store.bytes(&key.0).as_deref(), Some(text.as_bytes()), "the payload is unchanged");
    let stored: Value = serde_json::from_slice(&store.bytes(&key.0).expect("legacy")).expect("json");
    assert_eq!((stored["head"].as_str(), stored["tree"].as_str(), stored["environment"].as_str()), (Some(a.as_str()), Some(tree.as_str()), Some(MAC)));
    let record = outcome.journal.records.iter().find(|record| record.generation == "legacy-receipt").expect("record");
    assert_eq!(record.disposition, "imported");
    assert_eq!(record.write.as_deref(), Some(key.0.as_str()));
    let write = outcome.journal.write(&key.0).expect("write");
    assert_eq!(write.acknowledged[0].revision, biscuit_hash::sha256_hash_bytes(text.as_bytes()));
}

struct NoForge;

#[async_trait]
impl Forge for NoForge {
    async fn pull_request(&self, _: u64) -> Result<Option<PullRequestFacts>, EvidenceError> {
        Ok(None)
    }
    async fn merged_pull_requests(&self, _: Option<&str>) -> Result<PullRequestPage, EvidenceError> {
        Err(EvidenceError::Unavailable("no forge".to_owned()))
    }
    async fn branch_head(&self, _: &str) -> Result<Option<ObjectId>, EvidenceError> {
        Err(EvidenceError::Unavailable("no forge".to_owned()))
    }
    async fn tag_target(&self, _: &str) -> Result<Option<ObjectId>, EvidenceError> {
        Err(EvidenceError::Unavailable("no forge".to_owned()))
    }
    async fn release(&self, _: &str) -> Result<Option<ReleaseFacts>, EvidenceError> {
        Err(EvidenceError::Unavailable("no forge".to_owned()))
    }
}

struct Epoch;

impl Clock for Epoch {
    fn now(&self) -> SystemTime {
        SystemTime::UNIX_EPOCH
    }
}

fn client(fixture: &Fixture, store: Arc<MemoryStore>) -> EvidenceClient {
    let services = Services {
        store,
        git: Arc::new(GixObjects::open(&fixture.repo).expect("open")),
        forge: Arc::new(NoForge),
        clock: Arc::new(Epoch),
        local: Arc::new(NativeFiles),
    };
    EvidenceClient::new(RepositoryContext::rusty_biscuit(), services)
}

#[test]
fn import_journals_missing_report_bytes_as_unavailable_and_keeps_failure_history() {
    let fixture = Fixture::new();
    let a = fixture.commit(None, "a");
    let gone = fixture.root.join("expired").display().to_string();
    let (alpha, beta) = (report("alpha"), report("beta"));
    let passed = observation(&Obs::new("alpha", "pass", &gone, &alpha));
    let failed = observation(&Obs::new("beta", "fail", &gone, &beta));
    fixture.note(&local(LINUX), &a, &collection(LINUX, &a, &fixture.tree(&a), &[passed.clone(), failed.clone()]));

    let store = Arc::new(MemoryStore::new());
    let outcome = import(&fixture, &a, &store);

    for observed in [&passed, &failed] {
        let record = outcome.journal.records.iter().find(|record| record.id == id(observed)).expect("record");
        assert_eq!(record.disposition, "unavailable");
        assert!(record.write.is_some(), "imported for its history");
        assert!(record.justification.contains("can never qualify as a pass"), "{}", record.justification);
    }
    let record = record_at(&store, "alpha", LINUX, &fixture.tree(&a));
    assert!(record.attachments().iter().all(|attachment| matches!(attachment.availability, Availability::Unavailable { .. })));

    let (plan, _) = plan();
    let cells = vec![cell_key("alpha", LINUX), cell_key("beta", LINUX)];
    let verification = VerificationRequest::new(RepositoryContext::rusty_biscuit(), Scope::Main, ObjectId(a.clone()), plan, cells)
        .expect("request");
    let result = ready(client(&fixture, store).evaluate(&verification)).expect("evaluates");
    assert_ne!(result.decisions[0].state, CellState::Accepted, "a pass without its bytes never qualifies");
    assert_eq!(result.decisions[1].state, CellState::Rejected, "the imported failure stays visible");
}

/// A version-2 receipt on one commit with an `L1` cell per `(package,
/// outcome, retained)`, imported with only the retained reports on disk.
struct V2Import {
    fixture: Fixture,
    commit: String,
    store: Arc<MemoryStore>,
    outcome: ImportOutcome,
    /// Each cell's adapted observation ID, by package.
    ids: BTreeMap<String, String>,
}

fn import_v2(cells: &[(&str, &str, bool)]) -> V2Import {
    let fixture = Fixture::new();
    let commit = fixture.commit(None, "a");
    let retained: Vec<(String, Vec<u8>)> = cells
        .iter()
        .filter(|(_, _, kept)| *kept)
        .map(|(package, _, _)| (format!("{package}-L1.xml"), report(package)))
        .collect();
    let files: Vec<(&str, &[u8])> = retained.iter().map(|(name, bytes)| (name.as_str(), bytes.as_slice())).collect();
    let dir = fixture.reports("a", &files);
    let cell_values: Vec<Value> = cells.iter().map(|(package, outcome, _)| cell(package, outcome)).collect();
    let document = receipt(2, LINUX, &commit, &fixture.tree(&commit), &dir, &cell_values);
    fixture.note(&local(LINUX), &commit, document.to_string().as_bytes());
    let adapted = adapt_receipt_retaining(&lossless(&document), &HostReportReader::new("/nonexistent-home")).expect("adapts");
    let ids = adapted
        .collection
        .as_object()
        .and_then(|collection| collection.get("observations"))
        .and_then(evidence_client::canonical::Json::as_array)
        .expect("observations")
        .iter()
        .map(|observation| {
            let observation = observation.as_object().expect("observation");
            let package = observation.get("cell").and_then(|cell| cell.as_object()?.get("package")?.as_str()).expect("package");
            (package.to_owned(), observation.get("observation_id").and_then(|id| id.as_str()).expect("id").to_owned())
        })
        .collect();
    let store = Arc::new(MemoryStore::new());
    let outcome = import(&fixture, &commit, &store);
    V2Import { fixture, commit, store, outcome, ids }
}

impl V2Import {
    fn record(&self, package: &str) -> &evidence_client::contracts::JournalRecord {
        let id = &self.ids[package];
        self.outcome.journal.records.iter().find(|record| &record.id == id).unwrap_or_else(|| panic!("no record of {package}"))
    }

    fn evaluate(&self, packages: &[&str]) -> Vec<CellState> {
        let (plan, _) = plan();
        let cells = packages.iter().map(|package| cell_key(package, LINUX)).collect();
        let verification =
            VerificationRequest::new(RepositoryContext::rusty_biscuit(), Scope::Main, ObjectId(self.commit.clone()), plan, cells)
                .expect("request");
        let result = ready(client(&self.fixture, self.store.clone()).evaluate(&verification)).expect("evaluates");
        result.decisions.iter().map(|decision| decision.state).collect()
    }

    /// Asserts `package`'s cell is in the bucket with `outcome`, its report
    /// attachment available exactly when `proved`.
    fn assert_retained(&self, package: &str, outcome: &str, proved: bool) {
        let expected = if proved { "imported" } else { "unavailable" };
        let journaled = self.record(package);
        assert_eq!((journaled.disposition.as_str(), journaled.outcome.as_deref()), (expected, Some(outcome)), "{package}");
        assert!(journaled.write.is_some(), "{package} is written for its history");
        let record = record_at(&self.store, package, LINUX, &self.fixture.tree(&self.commit));
        let observation = &record.groups()[0].observations()[0];
        assert_eq!((observation.id(), observation.outcome()), (self.ids[package].as_str(), outcome));
        let attachments = record.attachments();
        assert_eq!(attachments.len(), 1, "{package}");
        assert_eq!(matches!(attachments[0].availability, Availability::Available(_)), proved, "{package}: {attachments:?}");
        if !proved {
            assert_eq!(attachments[0].original_digest, UNRETAINED_REPORT_SHA256);
            assert!(journaled.justification.contains("can never qualify as a pass"), "{}", journaled.justification);
        }
    }

    fn assert_reconciled_with_writes(&self) {
        assert_eq!(self.outcome.journal.state, "reconciled");
        assert!(!self.outcome.journal.writes.is_empty(), "the receipt's cells are written");
        assert!(writes(&self.store) > 1, "cell writes, not only the journal");
    }
}

#[test]
fn import_keeps_a_version_2_failure_whose_report_is_gone() {
    let imported = import_v2(&[("beta", "fail", false)]);

    imported.assert_reconciled_with_writes();
    imported.assert_retained("beta", "fail", false);
    assert_eq!(imported.evaluate(&["beta"]), [CellState::Rejected], "the failure stays visible");
}

#[test]
fn import_keeps_a_version_2_pass_whose_report_is_gone_unproved() {
    let imported = import_v2(&[("alpha", "pass", false)]);

    imported.assert_reconciled_with_writes();
    imported.assert_retained("alpha", "pass", false);
    assert_ne!(imported.evaluate(&["alpha"])[0], CellState::Accepted, "a pass without its report never qualifies");
}

macro_rules! mixed_version_2_receipt {
    ($($name:ident: pass retained $pass:literal, fail retained $fail:literal;)+) => {$(
        #[test]
        fn $name() {
            let imported = import_v2(&[("alpha", "pass", $pass), ("beta", "fail", $fail)]);

            imported.assert_reconciled_with_writes();
            imported.assert_retained("alpha", "pass", $pass);
            imported.assert_retained("beta", "fail", $fail);
            let states = imported.evaluate(&["alpha", "beta"]);
            assert_eq!(states[0] == CellState::Accepted, $pass, "only a retained pass can qualify: {states:?}");
            assert_eq!(states[1], CellState::Rejected, "the failure stays visible");
        }
    )+};
}

mixed_version_2_receipt! {
    import_keeps_a_mixed_version_2_receipts_failure_when_the_pass_report_is_gone: pass retained false, fail retained true;
    import_keeps_a_mixed_version_2_receipts_pass_proof_when_the_failure_report_is_gone: pass retained true, fail retained false;
}

#[test]
fn retaining_adaptation_of_a_fully_readable_receipt_is_the_strict_adaptation() {
    let fixture = Fixture::new();
    let a = fixture.commit(None, "a");
    let (alpha, beta) = (report("alpha"), report("beta"));
    let dir = fixture.reports("a", &[("alpha-L1.xml", &alpha), ("beta-L1.xml", &beta)]);
    let document = lossless(&receipt(2, LINUX, &a, &fixture.tree(&a), &dir, &[cell("alpha", "pass"), cell("beta", "fail")]));
    let reader = HostReportReader::new("/nonexistent-home");

    let strict = adapt_receipt(&document, &reader).expect("adapts");
    let retaining = adapt_receipt_retaining(&document, &reader).expect("adapts");

    assert_eq!(retaining, strict, "identical bytes and observation IDs");
    std::fs::remove_file(Path::new(&dir).join("beta-L1.xml")).expect("remove report");
    let codes: Vec<String> = adapt_receipt(&document, &reader).expect_err("strict refuses").iter().map(|problem| problem.code.clone()).collect();
    assert_eq!(codes, ["report-unavailable"], "the strict adapter is unchanged");
    let partial = adapt_receipt_retaining(&document, &reader).expect("retains");
    let kept = partial.observation_ids.iter().filter(|id| strict.observation_ids.contains(id)).count();
    assert_eq!((partial.observation_ids.len(), kept), (2, 1), "the readable cell keeps its ID");
}

#[test]
fn import_reconciles_every_source_record_and_never_imports_pull_request_commits() {
    let fixture = Fixture::new();
    let a = fixture.commit(None, "a");
    let b = fixture.commit(Some(&a), "b");
    let c = fixture.commit(Some(&b), "c");
    let pull = fixture.commit(Some(&a), "pull-request");
    let packages: [(&str, Vec<u8>); 3] = [("alpha", report("alpha")), ("beta", report("beta")), ("gamma", report("gamma"))];
    let files: Vec<(String, &[u8])> = packages.iter().map(|(package, bytes)| (format!("{package}-L1.xml"), bytes.as_slice())).collect();
    let files: Vec<(&str, &[u8])> = files.iter().map(|(name, bytes)| (name.as_str(), *bytes)).collect();
    let dir = fixture.reports("all", &files);
    let bytes = |package: &str| packages.iter().find(|(name, _)| *name == package).expect("package").1.as_slice();

    let old_pass = observation(&Obs::new("alpha", "pass", &dir, bytes("alpha")));
    fixture.note(&local(LINUX), &a, &collection(LINUX, &a, &fixture.tree(&a), std::slice::from_ref(&old_pass)));
    let new_pass = observation(&Obs { run: "run2", ..Obs::new("alpha", "pass", &dir, bytes("alpha")) });
    let failure = observation(&Obs::new("beta", "fail", &dir, bytes("beta")));
    fixture.note(&local(LINUX), &b, &collection(LINUX, &b, &fixture.tree(&b), &[new_pass.clone(), failure.clone()]));
    let first_try = observation(&Obs::new("gamma", "fail", &dir, bytes("gamma")));
    let first_id = id(&first_try);
    let retry = observation(&Obs { run: "run3", retry_of: Some(&first_id), ..Obs::new("gamma", "pass", &dir, bytes("gamma")) });
    fixture.note(&local(LINUX), &c, &collection(LINUX, &c, &fixture.tree(&c), &[first_try.clone(), retry.clone()]));
    let unmerged = observation(&Obs { run: "run4", ..Obs::new("alpha", "fail", &dir, bytes("alpha")) });
    fixture.note(&local(LINUX), &pull, &collection(LINUX, &pull, &fixture.tree(&pull), std::slice::from_ref(&unmerged)));
    fixture.note(&local(MAC), &a, b"{not json");
    // `d` repeats `c`'s tree, so their version-1 receipts share one key.
    let d = fixture.commit(Some(&c), "c");
    assert_eq!(fixture.tree(&d), fixture.tree(&c));
    for commit in [&c, &d] {
        let text = receipt(1, MAC, commit, &fixture.tree(commit), "~/ci-evidence", &[cell("alpha", "pass")]).to_string();
        fixture.note(&local(MAC), commit, text.as_bytes());
    }

    let store = MemoryStore::new();
    let staging = fixture.evidence("staging");
    let outcome = run(&fixture, &d, &store, &staging, &Counting::new(), None).expect("import");

    let linux = local(LINUX);
    assert_eq!(disposition(&outcome, &id(&old_pass), &linux), "superseded-not-imported");
    assert_eq!(disposition(&outcome, &id(&new_pass), &linux), "imported");
    assert_eq!(disposition(&outcome, &id(&failure), &linux), "imported");
    assert_eq!(disposition(&outcome, &id(&retry), &linux), "imported");
    assert_eq!(disposition(&outcome, &first_id, &linux), "imported", "a retry keeps its predecessor");
    let pull_note = fixture.git(&["notes", "--ref", &linux, "list", &pull], None);
    assert_eq!(disposition(&outcome, &pull_note, &linux), "rejected");
    let malformed = fixture.git(&["notes", "--ref", &local(MAC), "list", &a], None);
    assert_eq!(disposition(&outcome, &malformed, &local(MAC)), "rejected");
    assert!(!outcome.journal.records.iter().any(|record| record.id == id(&unmerged)), "an open pull request's note is not read");

    let noted: BTreeSet<(String, String)> = outcome.journal.refs.iter().flat_map(|found| {
        fixture.git(&["notes", "--ref", &found.name, "list"], None).lines().map(|line| {
            (found.name.clone(), line.split_whitespace().nth(1).expect("commit").to_owned())
        }).collect::<Vec<_>>()
    }).collect();
    let reconciled: BTreeSet<(String, String)> =
        outcome.journal.records.iter().map(|record| (record.reference.clone(), record.commit.clone())).collect();
    assert_eq!(reconciled, noted, "every note has a record");
    assert!(outcome.journal.records.iter().all(|record| !record.justification.is_empty()));
    let superseded = outcome.journal.records.iter().find(|record| record.id == id(&old_pass)).expect("record");
    assert!(superseded.justification.contains(&id(&new_pass)[..12]), "{}", superseded.justification);
    assert!(!store.keys().iter().any(|key| key.contains(&fixture.tree(&pull))), "nothing of the pull request is written");
    let legacy: Vec<&str> = outcome
        .journal
        .records
        .iter()
        .filter(|record| record.generation == "legacy-receipt")
        .map(|record| record.disposition.as_str())
        .collect();
    assert_eq!(legacy, ["imported", "superseded-not-imported"]);

    let calls = writes(&store);
    let again = run(&fixture, &d, &store, &staging, &Counting::new(), None).expect("rerun");
    assert_eq!(again.journal, outcome.journal, "unwritten notes are planned again to the same records");
    assert_eq!(writes(&store), calls);
}

/// Three notes, each its own bundle, on one line of history.
fn three_bundles() -> (Fixture, String) {
    let fixture = Fixture::new();
    let packages = ["alpha", "beta", "gamma"];
    let reports: Vec<(String, Vec<u8>)> = packages.iter().map(|package| (format!("{package}-L1.xml"), report(package))).collect();
    let files: Vec<(&str, &[u8])> = reports.iter().map(|(name, bytes)| (name.as_str(), bytes.as_slice())).collect();
    let dir = fixture.reports("all", &files);
    let mut parent: Option<String> = None;
    for (package, (_, bytes)) in packages.iter().zip(&reports) {
        let commit = fixture.commit(parent.as_deref(), package);
        let observed = observation(&Obs::new(package, "pass", &dir, bytes));
        fixture.note(&local(LINUX), &commit, &collection(LINUX, &commit, &fixture.tree(&commit), &[observed]));
        parent = Some(commit);
    }
    (fixture, parent.expect("tip"))
}

/// Compares the acknowledged bytes across independent stores, whose
/// revision attempt IDs and ETags differ.
fn acknowledged_content(journal: &MigrationJournal, store: &MemoryStore) -> MigrationJournal {
    let mut journal = journal.clone();
    for write in &mut journal.writes {
        for known in &mut write.acknowledged {
            known.etag = "-".to_owned();
            if known.revision.starts_with("rb/revisions/") {
                let record = store.bytes(&known.revision).expect("acknowledged revision");
                known.revision = biscuit_hash::sha256_hash_bytes(&record);
            }
        }
    }
    journal
}

#[test]
fn import_resumes_after_an_interrupted_write_without_repeating_an_effect() {
    let (fixture, tip) = three_bundles();
    let control = MemoryStore::new();
    let uninterrupted = import(&fixture, &tip, &control);

    let store = MemoryStore::new();
    let mut seen = 0;
    store.hook(Op::PutCreate, "rb/revisions/", u32::MAX, move |_| {
        seen += 1;
        (seen == 2).then(|| Fault::Fail(EvidenceError::Unavailable("injected outage".to_owned())))
    });
    let staging = fixture.evidence("staging");
    let reader = Counting::new();
    let error = run(&fixture, &tip, &store, &staging, &reader, None).expect_err("the outage stops the import");
    assert!(matches!(error, EvidenceError::Unavailable(_)), "{error}");
    let interrupted: MigrationJournal =
        MigrationJournal::load(&store.bytes(JOURNAL).expect("a journal was saved")).expect("valid journal");
    assert_eq!(interrupted.state, "in-progress");
    assert_eq!(interrupted.writes.iter().filter(|write| write.state == "complete").count(), 1);

    let written: BTreeMap<String, _> = store
        .keys()
        .into_iter()
        .filter(|key| key != JOURNAL)
        .map(|key| {
            let etag = store.with(|objects| objects.etag(&key));
            (key, etag)
        })
        .collect();
    let fresh_staging = fixture.evidence("fresh-runner");
    let resumed = run(&fixture, &tip, &store, &fresh_staging, &reader, None).expect("resume on another runner");
    for (key, etag) in &written {
        assert_eq!(&store.with(|objects| objects.etag(key)), etag, "{key} was written again");
    }
    assert_eq!(resumed.journal.state, "reconciled");
    assert_eq!(acknowledged_content(&resumed.journal, &store), acknowledged_content(&uninterrupted.journal, &control), "the same final evidence");

    let calls = writes(&store);
    let again = run(&fixture, &tip, &store, &staging, &reader, None).expect("third run");
    assert_eq!(writes(&store), calls, "a second full run is a no-op");
    assert_eq!(again.completed, 0);
    assert_eq!(again.journal, resumed.journal);
}

#[test]
fn import_reconciles_local_pending_bundles_without_publishing_them() {
    let fixture = Fixture::new();
    let a = fixture.commit(None, "a");
    let tree = fixture.tree(&a);
    let bytes = report("delta");
    let run_root = fixture.root.join("run");
    std::fs::create_dir_all(&run_root).expect("run root");
    std::fs::write(run_root.join("delta-L1.xml"), &bytes).expect("report");
    let pending_obs = observation(&Obs::new("delta", "fail", "/elsewhere", &bytes));
    let recording_request = RecordingRequest {
        context: RepositoryContext::rusty_biscuit(),
        scope: Scope::Main,
        source: SourceContext {
            repository_id: RepositoryContext::rusty_biscuit().repository_id,
            reference: "refs/heads/main".to_owned(),
            head: ObjectId(a.clone()),
            tree: ObjectId(tree.clone()),
        },
        plan: plan().0,
        collection: collection(LINUX, &a, &tree, &[pending_obs]),
        run_root,
    };
    let host = fixture.evidence("host");
    let git = GixObjects::open(&fixture.repo).expect("open");
    let recorded = ready(recording::record(&recording_request, &git, &NativeFiles, &host)).expect("records");

    let store = MemoryStore::new();
    let staging = fixture.evidence("staging");
    let outcome = run(&fixture, &a, &store, &staging, &Counting::new(), Some(&host)).expect("import");

    assert_eq!(outcome.journal.pending.len(), 1);
    let entry = &outcome.journal.pending[0];
    assert_eq!(entry.bundle, recorded.bundle.id());
    assert_eq!((entry.scope.as_str(), entry.head.as_str(), entry.acknowledged), ("main", a.as_str(), 0));
    assert!(entry.targets >= 1);
    assert!(host.bundle(recorded.bundle.id()).expect("readable").is_some(), "the bundle stays pending");
    assert!(!store.keys().iter().any(|key| key.contains("/delta/")), "activation replays it, not the import");
}

#[test]
fn import_dry_run_plans_the_inventory_and_writes_nothing() {
    let (fixture, tip) = three_bundles();
    let store = MemoryStore::new();
    let git = GixObjects::open(&fixture.repo).expect("open");
    let reader = Counting::new();
    let sources = ImportSources { git: &git, revisions: &git, reports: &reader, artifacts: &NoArtifacts, pending: None };
    let outcome = ready(import_notes(&request(&tip), &sources, ImportMode::DryRun { store: Some(&store) })).expect("inventory");
    assert!(outcome.dry_run);
    assert_eq!(writes(&store), 0);
    assert!(store.keys().is_empty());
    assert_eq!(outcome.journal.writes.len(), 3);
    assert!(outcome.journal.writes.iter().all(|write| write.state == "pending" && write.acknowledged.is_empty()));
    assert_eq!(outcome.journal.count("imported"), 3);
    assert!(!fixture.root.join("staging").exists(), "nothing is staged locally");
}

#[test]
fn a_changed_note_ref_invalidates_inventory_and_reconciliation_resumes_from_a_new_pin() {
    let (fixture, tip) = three_bundles();
    let store = MemoryStore::new();
    let git = GixObjects::open(&fixture.repo).expect("open");
    let reader = Counting::new();
    let sources = ImportSources { git: &git, revisions: &git, reports: &reader, artifacts: &NoArtifacts, pending: None };
    let request = request(&tip);
    let staging = fixture.evidence("staging");
    let dry_run = || ready(import_notes(&request, &sources, ImportMode::DryRun { store: Some(&store) }))
        .expect("inventory").journal;
    let import = |inventory| ready(import_notes(&request, &sources, ImportMode::Import {
        store: &store, staging: &staging, authority: Authority::Paused, inventory: Some(inventory),
    }));
    let first = dry_run();
    assert_eq!(import(&first).expect("initial migration").journal.state, "reconciled");

    let bytes = report("delta");
    let dir = fixture.reports("later", &[("delta-L1.xml", &bytes)]);
    let later = observation(&Obs::new("delta", "fail", &dir, &bytes));
    fixture.note(&remote(LINUX), &tip,
        &collection(LINUX, &tip, &fixture.tree(&tip), std::slice::from_ref(&later)));
    let before = writes(&store);
    let error = import(&first).expect_err("stale inventory");
    assert!(error.to_string().contains("inventory no longer matches"), "{error}");
    assert_eq!(writes(&store), before, "no bucket writes after inventory moves");
    let refreshed = dry_run();
    assert_ne!(refreshed.refs, first.refs);
    let outcome = import(&refreshed).expect("incremental import");
    assert_eq!(outcome.journal.state, "reconciled");
    assert_eq!(outcome.completed, 1);
    assert_eq!(disposition(&outcome, &id(&later), &remote(LINUX)), "imported");
}

struct GitAuthority<'a>(&'a Fixture);

#[async_trait]
impl MainAuthority for GitAuthority<'_> {
    async fn main_commit(&self, _: &RepositoryContext) -> Result<ObjectId, MainFileError> {
        Ok(ObjectId(self.0.git(&["rev-parse", "refs/heads/main"], None)))
    }

    async fn file(&self, _: &RepositoryContext, commit: &ObjectId, path: &str) -> Result<Vec<u8>, MainFileError> {
        Ok(self.0.git(&["show", &format!("{}:{path}", commit.0)], None).into_bytes())
    }
}

#[test]
fn cutover_and_rollback_follow_only_the_committed_main_ref() {
    let fixture = Fixture::new();
    let context = RepositoryContext::rusty_biscuit();
    let mut parent = None;
    for word in ["notes", "paused", "r2", "paused", "notes"] {
        let document = json!({"kind": "cutover_state", "schema_version": 1, "state": word, "reason": "fixture"});
        let blob = fixture.git(&["hash-object", "-w", "--stdin"], Some(document.to_string().as_bytes()));
        let (directory, file) = AUTHORITY_PATH.rsplit_once('/').unwrap();
        let ci = fixture.git(&["mktree"], Some(format!("100644 blob {blob}\t{file}\n").as_bytes()));
        let github = fixture.git(&["mktree"], Some(format!("040000 tree {ci}\t{}\n", directory.split_once('/').unwrap().1).as_bytes()));
        let tree = fixture.git(&["mktree"], Some(format!("040000 tree {github}\t.github\n").as_bytes()));
        let mut args = vec!["commit-tree", &tree, "-m", word];
        if let Some(previous) = parent.as_deref() {
            args.extend(["-p", previous]);
        }
        let head = fixture.git(&args, None);
        fixture.git(&["update-ref", "refs/heads/main", &head], None);
        let reading = ready(read_authority(&GitAuthority(&fixture), &context, None));
        assert_eq!(reading.authority.as_str(), word);
        assert_eq!(reading.commit, Some(ObjectId(head.clone())));
        parent = Some(head);
    }
}

#[test]
fn a_later_pass_without_proof_does_not_drop_the_latest_qualifying_pass() {
    let fixture = Fixture::new();
    let a = fixture.commit(None, "same-tree");
    let b = fixture.commit(Some(&a), "same-tree");
    let tree = fixture.tree(&b);
    let bytes = report("alpha");
    let kept = fixture.reports("retained", &[("alpha-L1.xml", &bytes)]);
    let missing = fixture.root.join("expired").display().to_string();
    let earlier = observation(&Obs::new("alpha", "pass", &kept, &bytes));
    let later = observation(&Obs { run: "later", ..Obs::new("alpha", "pass", &missing, &bytes) });
    fixture.note(&local(LINUX), &a, &collection(LINUX, &a, &tree, std::slice::from_ref(&earlier)));
    fixture.note(&local(LINUX), &b, &collection(LINUX, &b, &tree, std::slice::from_ref(&later)));
    let store = Arc::new(MemoryStore::new());
    let imported = import(&fixture, &b, &store);
    assert_eq!(disposition(&imported, &id(&earlier), &local(LINUX)), "imported");
    assert_eq!(disposition(&imported, &id(&later), &local(LINUX)), "unavailable");
    let verification = VerificationRequest::every_cell(
        RepositoryContext::rusty_biscuit(), Scope::Main, ObjectId(b), plan().0,
    ).expect("verification");
    let decisions = ready(client(&fixture, store).evaluate(&verification)).expect("evaluate");
    assert_eq!(decisions.accepted_evidence[0].identifier, id(&earlier));
}

#[test]
fn import_refuses_once_the_authority_is_r2() {
    let (fixture, tip) = three_bundles();
    let store = MemoryStore::new();
    let staging = fixture.evidence("staging");
    let git = GixObjects::open(&fixture.repo).expect("open fixture");
    let reports = Counting::new();
    let sources = ImportSources { git: &git, revisions: &git, reports: &reports, artifacts: &NoArtifacts, pending: None };
    let error = ready(import_notes(&request(&tip), &sources, ImportMode::Import {
        store: &store, staging: &staging, authority: evidence_client::migration::Authority::R2, inventory: None,
    })).expect_err("refused");
    assert!(error.to_string().contains("already r2"), "{error}");
    assert_eq!(writes(&store), 0);
}

// --- Journal -------------------------------------------------------------------

fn journal_value() -> Value {
    let sha = "e".repeat(64);
    json!({
        "kind": "migration_journal", "schema_version": 1, "state": "reconciled",
        "main_tip": "c".repeat(40), "plan_sha256": sha,
        "refs": [{"ref": "refs/notes/ci-local/ubuntu-latest", "oid": "d".repeat(40)}],
        "records": [{
            "id": "f".repeat(64), "ref": "refs/notes/ci-local/ubuntu-latest", "commit": "c".repeat(40), "note": "b".repeat(40),
            "environment": LINUX, "generation": "collection", "disposition": "imported", "justification": "newest",
            "package": "alpha", "gate": "L1", "outcome": "pass", "write": sha,
        }],
        "writes": [{
            "id": sha, "kind": "bundle", "state": "complete", "targets": ["rb/main/alpha/ubuntu-latest/L1/tree-x.json"],
            "acknowledged": [{"index": "rb/main/alpha/ubuntu-latest/L1/tree-x.json", "revision": "rb/revisions/x.json", "etag": "\"1\""}],
        }],
        "pending": [{"bundle": "a".repeat(64), "scope": "main", "head": "c".repeat(40), "targets": 2, "acknowledged": 1}],
    })
}

fn load(value: &Value) -> Result<MigrationJournal, DocumentError> {
    MigrationJournal::load(value.to_string().as_bytes())
}

#[test]
fn journal_round_trips_through_its_canonical_form() {
    let journal = load(&journal_value()).expect("valid");
    let text = journal.to_canonical().expect("canonical");
    assert_eq!(MigrationJournal::load(text.as_bytes()).expect("reloads"), journal);
    assert_eq!(keys().migration_journal().expect("key").0, JOURNAL);
}

#[test]
fn journal_loader_refuses_duplicate_keys_trailing_content_and_other_versions() {
    let text = journal_value().to_string();
    let duplicate = text.replacen("\"state\":", "\"state\":\"in-progress\",\"state\":", 1);
    let error = MigrationJournal::load(duplicate.as_bytes()).expect_err("duplicate key");
    assert_eq!(error.problems()[0].code, "duplicate-key", "{error}");
    let error = MigrationJournal::load(format!("{text} {{}}").as_bytes()).expect_err("trailing content");
    assert_eq!(error.problems()[0].code, "trailing-content", "{error}");
    let mut later = journal_value();
    later["schema_version"] = json!(2);
    assert!(matches!(load(&later), Err(DocumentError::Incompatible { .. })));
}

/// Every load-bearing field, by JSON pointer, with a wrong-typed value and
/// whether an empty string is a distinct refusal.
const FIELDS: &[(&str, Wrong, bool)] = &[
    ("/state", Wrong::Number, true),
    ("/main_tip", Wrong::Number, true),
    ("/plan_sha256", Wrong::Number, true),
    ("/refs", Wrong::Text, false),
    ("/refs/0/ref", Wrong::Number, true),
    ("/refs/0/oid", Wrong::Number, true),
    ("/records", Wrong::Text, false),
    ("/records/0/id", Wrong::Number, true),
    ("/records/0/ref", Wrong::Number, true),
    ("/records/0/commit", Wrong::Number, true),
    ("/records/0/note", Wrong::Number, true),
    ("/records/0/environment", Wrong::Number, true),
    ("/records/0/generation", Wrong::Number, true),
    ("/records/0/disposition", Wrong::Number, true),
    ("/records/0/justification", Wrong::Number, true),
    ("/records/0/write", Wrong::Number, true),
    ("/writes", Wrong::Text, false),
    ("/writes/0/id", Wrong::Number, true),
    ("/writes/0/kind", Wrong::Number, true),
    ("/writes/0/state", Wrong::Number, true),
    ("/writes/0/targets", Wrong::Text, false),
    ("/writes/0/acknowledged", Wrong::Text, false),
    ("/writes/0/acknowledged/0/index", Wrong::Number, true),
    ("/writes/0/acknowledged/0/revision", Wrong::Number, true),
    ("/writes/0/acknowledged/0/etag", Wrong::Number, true),
    ("/pending", Wrong::Text, false),
    ("/pending/0/bundle", Wrong::Number, true),
    ("/pending/0/scope", Wrong::Number, true),
    ("/pending/0/head", Wrong::Number, true),
    ("/pending/0/targets", Wrong::Text, false),
    ("/pending/0/acknowledged", Wrong::Text, false),
];

#[derive(Clone, Copy)]
enum Wrong {
    Number,
    Text,
}

fn edit(pointer: &str, change: impl FnOnce(&mut serde_json::Map<String, Value>, &str)) -> Value {
    let mut value = journal_value();
    let (parent, name) = pointer.rsplit_once('/').expect("a member pointer");
    let object = value.pointer_mut(parent).and_then(Value::as_object_mut).expect("parent object");
    change(object, name);
    value
}

fn located(value: &Value, pointer: &str, code: &str, case: &str) {
    let error = load(value).expect_err(case);
    assert!(
        error.problems().iter().any(|problem| problem.pointer == pointer && problem.code == code),
        "{case} at {pointer}: expected {code}, got {error}"
    );
}

#[test]
fn journal_refuses_each_absent_null_wrongly_typed_or_empty_field_at_its_location() {
    for (pointer, wrong, empty) in FIELDS {
        located(&edit(pointer, |object, name| drop(object.remove(name))), pointer, "missing-field", "absent");
        located(&edit(pointer, |object, name| drop(object.insert(name.to_owned(), Value::Null))), pointer, "null-field", "null");
        let wrong = match wrong {
            Wrong::Number => json!(7),
            Wrong::Text => json!("seven"),
        };
        located(&edit(pointer, |object, name| drop(object.insert(name.to_owned(), wrong))), pointer, "invalid-field", "wrong type");
        if *empty {
            located(&edit(pointer, |object, name| drop(object.insert(name.to_owned(), json!("")))), pointer, "invalid-field", "empty");
        }
    }
}

/// One broken invariant: the edit, then the pointer and code it is refused at.
type Broken = (fn(&mut Value), &'static str, &'static str);

#[test]
fn a_journaled_filter_keeps_its_kind_and_a_kind_needs_its_filter() {
    let with = |filter: Value, kind: Value| {
        edit("/records/0/id", |record, _| {
            for (name, value) in [("package", json!("alpha")), ("gate", json!("L1")), ("outcome", json!("pass")), ("test_filter", filter), ("filter_kind", kind)] {
                if value != json!("absent") {
                    record.insert(name.to_owned(), value);
                }
            }
        })
    };
    for (kind, expected) in [("test-code", crate::common::test_code("test(=a)")), ("test-input", crate::common::test_input("test(=a)")), ("absent", crate::common::test_input("test(=a)"))] {
        let journal = load(&with(json!("test(=a)"), json!(kind))).unwrap_or_else(|error| panic!("{kind}: {error}"));
        assert_eq!(journal.records[0].test_filter, Some(expected), "{kind}");
        let text = journal.to_canonical().expect("canonical");
        assert_eq!(text.contains("filter_kind"), kind == "test-code", "only the newer kind is spelled out: {text}");
        assert_eq!(MigrationJournal::load(text.as_bytes()).expect("reloads"), journal);
    }
    let at = "/records/0/filter_kind";
    located(&with(json!("absent"), json!("test-code")), at, "invalid-field", "a kind alone");
    located(&with(json!("test(=a)"), json!("other")), at, "invalid-field", "an unknown kind");
    located(&with(json!("test(=a)"), json!(null)), at, "null-field", "a null kind");
    located(&with(json!("test(=a)"), json!(1)), at, "invalid-field", "a numeric kind");
}

#[test]
fn journal_refuses_each_broken_invariant_at_its_location() {
    let cases: &[Broken] = &[
        (|v| v["refs"][0]["ref"] = json!("refs/notes/ci-local/scope"), "/refs/0/ref", "invalid-field"),
        (|v| v["refs"] = json!([v["refs"][0], v["refs"][0]]), "/refs", "invalid-field"),
        (|v| drop(v["records"][0].as_object_mut().map(|o| o.remove("gate"))), "/records/0/package", "invalid-field"),
        (
            |v| {
                let record = v["records"][0].as_object_mut().expect("record");
                for name in ["package", "gate", "outcome"] {
                    record.remove(name);
                }
                record.insert("test_filter".to_owned(), json!("x"));
            },
            "/records/0/package",
            "invalid-field",
        ),
        (|v| drop(v["records"][0].as_object_mut().map(|o| o.remove("write"))), "/records/0/write", "missing-field"),
        (
            |v| {
                v["records"][0]["disposition"] = json!("unavailable");
                v["records"][0].as_object_mut().map(|o| o.remove("write"));
            },
            "/records/0/write",
            "missing-field",
        ),
        (|v| v["records"][0]["disposition"] = json!("rejected"), "/records/0/write", "invalid-field"),
        (|v| v["records"][0]["write"] = json!("a".repeat(64)), "/records/0/write", "invalid-field"),
        (|v| v["writes"][0]["kind"] = json!("legacy"), "/writes/0/targets", "invalid-field"),
        (|v| v["writes"][0]["acknowledged"] = json!([]), "/writes/0/state", "invalid-field"),
        (|v| v["writes"][0]["acknowledged"][0]["index"] = json!("rb/main/other.json"), "/writes/0/acknowledged", "invalid-field"),
        (|v| v["writes"][0]["targets"] = json!([]), "/writes/0/targets", "invalid-field"),
        (
            |v| {
                v["writes"][0]["state"] = json!("pending");
                v["writes"][0]["acknowledged"] = json!([]);
            },
            "/state",
            "invalid-field",
        ),
        (|v| v["pending"][0]["acknowledged"] = json!(3), "/pending/0/acknowledged", "invalid-field"),
    ];
    for (index, (change, pointer, code)) in cases.iter().enumerate() {
        let mut value = journal_value();
        change(&mut value);
        located(&value, pointer, code, &format!("case {index}"));
    }
}

// --- Export --------------------------------------------------------------------

struct InterruptAfterNoteWrite<'a>(&'a GitNotes);

impl NoteRepository for InterruptAfterNoteWrite<'_> {
    fn has_commit(&self, commit: &ObjectId) -> Result<bool, EvidenceError> {
        self.0.has_commit(commit)
    }

    fn read(&self, reference: &str, commit: &ObjectId) -> Result<Option<Vec<u8>>, EvidenceError> {
        self.0.read(reference, commit)
    }

    fn write(&self, reference: &str, commit: &ObjectId, bytes: &[u8]) -> Result<(), EvidenceError> {
        self.0.write(reference, commit, bytes)?;
        Err(EvidenceError::Unavailable("interrupted after the note write".to_owned()))
    }
}

#[test]
fn export_writes_post_cutover_failures_back_to_notes_in_an_isolated_repository() {
    let fixture = Fixture::new();
    let a = fixture.commit(None, "a");
    let b = fixture.commit(Some(&a), "b");
    let bytes = report("alpha");
    let dir = fixture.reports("a", &[("alpha-L1.xml", &bytes)]);
    let imported = observation(&Obs::new("alpha", "pass", &dir, &bytes));
    fixture.note(&local(LINUX), &a, &collection(LINUX, &a, &fixture.tree(&a), std::slice::from_ref(&imported)));
    let store = Arc::new(MemoryStore::new());
    import(&fixture, &b, &store);
    let source_refs = fixture.refs();

    // After cutover, a failure is recorded in the bucket only.
    let run_root = fixture.root.join("run");
    std::fs::create_dir_all(&run_root).expect("run root");
    std::fs::write(run_root.join("alpha-L1.xml"), &bytes).expect("report");
    let failure = observation(&Obs { run: "after", ..Obs::new("alpha", "fail", "/elsewhere", &bytes) });
    let tree = fixture.tree(&b);
    let after = RecordingRequest {
        context: RepositoryContext::rusty_biscuit(),
        scope: Scope::Main,
        source: SourceContext {
            repository_id: RepositoryContext::rusty_biscuit().repository_id,
            reference: "refs/heads/main".to_owned(),
            head: ObjectId(b.clone()),
            tree: ObjectId(tree.clone()),
        },
        plan: plan().0,
        collection: collection(LINUX, &b, &tree, std::slice::from_ref(&failure)),
        run_root,
    };
    let git = GixObjects::open(&fixture.repo).expect("open");
    let host = fixture.evidence("host");
    let recorded = ready(recording::record(&after, &git, &NativeFiles, &host)).expect("records");
    ready(recording::publish(&client(&fixture, store.clone()), &recorded)).publication.expect("published");
    let verification = VerificationRequest::every_cell(
        RepositoryContext::rusty_biscuit(), Scope::Main, ObjectId(b.clone()), plan().0,
    ).expect("verification");
    let decisions = ready(client(&fixture, store.clone()).evaluate(&verification)).expect("evaluate failure");
    assert!(decisions.blocked.contains_key(&CellKey {
        package: "alpha".to_owned(), environment: LINUX.to_owned(), gate: "L1".to_owned(),
    }), "an R2-only failure keeps the cell scheduled");

    let target = fixture.root.join("target");
    git_in(&fixture.root, &["clone", "-q", "--no-checkout", fixture.repo.to_str().expect("utf-8 path"), "target"], None);
    // A clone does not copy `[user]`, and a note is a commit: without an
    // identity, Linux hosts whose account has an empty full name refuse it.
    git_in(&target, &["config", "user.name", "Fixture"], None);
    git_in(&target, &["config", "user.email", "fixture@example.invalid"], None);
    let notes = GitNotes::open(&target).expect("a Git repository");
    let context = RepositoryContext::rusty_biscuit();
    let error = ready(export_notes(&context, &*store, &InterruptAfterNoteWrite(&notes)))
        .expect_err("the exporter lost its response after the write");
    assert!(error.to_string().contains("interrupted after the note write"));
    let pinned = git_in(&target, &["rev-parse", &local(LINUX)], None);
    let exported = ready(export_notes(&context, &*store, &notes)).expect("resumes export");

    assert_eq!(exported.len(), 1, "{exported:?}");
    assert_eq!(exported[0].action, ExportAction::Unchanged);
    assert_eq!(git_in(&target, &["rev-parse", &local(LINUX)], None), pinned);
    assert_eq!(exported[0].commit.0, b);
    assert_eq!(exported[0].observations, [id(&failure)]);
    let note = git_in(&target, &["notes", "--ref", &local(LINUX), "show", &b], None);
    let written: Value = serde_json::from_str(&note).expect("a collection");
    let ids: Vec<&str> = written["observations"].as_array().expect("observations").iter().map(|o| o["observation_id"].as_str().expect("id")).collect();
    assert_eq!(ids, [id(&failure).as_str()], "only the post-cutover failure, in note form");
    assert_eq!(written["observations"][0]["cell"]["outcome"], "fail");
    assert_eq!(fixture.refs(), source_refs, "the source repository's notes are untouched");

    // A host's version-4 note there keeps its command records: the export
    // leaves it alone and says so.
    let held = with_command(&collection(LINUX, &b, &tree, &[]));
    let blob = git_in(&target, &["hash-object", "-w", "--stdin"], Some(&held));
    git_in(&target, &["notes", "--ref", &local(LINUX), "add", "-f", "-C", &blob, &b], None);
    let exported = ready(export_notes(&context, &*store, &notes)).expect("exports");
    assert!(matches!(&exported[0].action, ExportAction::Skipped(why) if why.contains("not a version-3 collection")), "{exported:?}");
    assert_eq!(git_in(&target, &["notes", "--ref", &local(LINUX), "list", &b], None), blob);
}

#[test]
fn export_without_a_journal_is_missing() {
    let fixture = Fixture::new();
    let notes = GitNotes::open(&fixture.repo).expect("repo");
    let error = ready(export_notes(&RepositoryContext::rusty_biscuit(), &MemoryStore::new(), &notes)).expect_err("no journal");
    assert!(matches!(error, EvidenceError::Missing(ref key) if key == JOURNAL), "{error}");
    assert!(matches!(GitNotes::open(&fixture.root), Err(EvidenceError::InvalidInput(_))));
}

/// A rerun lists a junit name once per attempt that uploaded it; the copy a
/// note's observation cites is found by its recorded digest, never by
/// listing position.
#[test]
fn a_hosted_member_is_read_from_the_upload_holding_the_recorded_bytes() {
    use evidence_client::migration::{ArtifactReader as _, HostedArtifacts};
    let run = json!({"id": 600, "run_attempt": 2, "head_sha": "a".repeat(40)});
    let forge = crate::common::stub_forge::StubForge::new(run)
        .artifact("junit-alpha-L1-ubuntu-latest", &[("L1/alpha.xml", b"attempt 1")])
        .artifact("junit-alpha-L1-ubuntu-latest", &[("L1/alpha.xml", b"attempt 2")]);
    let reader = HostedArtifacts::new(&forge);
    let read = |digest: &str| ready(reader.member("600", "junit-alpha-L1-ubuntu-latest", "L1/alpha.xml", digest));
    assert_eq!(read(&biscuit_hash::sha256_hash_bytes(b"attempt 2")), Ok(b"attempt 2".to_vec()));
    assert_eq!(read(&biscuit_hash::sha256_hash_bytes(b"attempt 1")), Ok(b"attempt 1".to_vec()));
    assert!(read(&"0".repeat(64)).is_ok_and(|bytes| bytes.starts_with(b"attempt")), "no copy matches: the caller refuses whichever is returned");
}
