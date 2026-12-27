//! L1: decision-level parity between the Rust verifier and the frozen Python
//! verifier on this repository's real evidence.
//!
//! `tests/fixtures/differential/` holds a window of `main`'s history, the
//! per-environment note refs on it, the report bytes those notes cite that
//! were still on disk, real resolved plans, and the decisions the Python made
//! over them (`python.json`). Each scenario test opens that repository
//! (rebuilt once per test binary and fixture content), imports its notes with `migration::import_notes` into the in-memory
//! bucket, evaluates the same plan with `EvidenceClient::evaluate`, and
//! compares every decision dimension with the Python's. A difference is
//! explained only by an entry of an `expected/*.json` fixture; every entry
//! must still be observed, and the computed section must equal the
//! checked-in `report.json`. See `evidence-client/docs/differential.md`.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

use async_trait::async_trait;
use evidence_client::anchors::{EnvironmentPolicy, RunFacts, certification_document};
use evidence_client::canonical::{Json, canonical, load_strict};
use evidence_client::contracts::{ReportReadFailure, ReportReader};
use evidence_client::git_inputs::{GitObjects, GixObjects, ObjectId, RawTreeEntry, install_for_replay};
use evidence_client::migration::{ImportMode, ImportRequest, ImportSources, NoArtifacts, import_notes};
use evidence_client::pending::PendingStore;
use evidence_client::promotion::{PullRequestFacts, PullRequestPage, ReleaseFacts};
use evidence_client::qualification::{PLAN_SIZE_LIMIT, Plan, VerificationResult};
use evidence_client::recording::NativeFiles;
use evidence_client::reuse::{ActionsApi, NoWait, find_validation};
use evidence_client::{
    CellKey, CellState, Clock, EvidenceClient, EvidenceError, Forge, RepositoryContext, Scope, Services,
    VerificationRequest,
};
use serde_json::{Value, json};

use crate::common::memory::MemoryStore;
use crate::common::{json as read_json, ready};

/// Every scenario `manifest.json` lists, each with its own test below.
const SCENARIOS: [&str; 10] = [
    "main-tip-terminal",
    "main-tip-claudine",
    "main-tip-workspace",
    "main-tip-models",
    "merge-146-terminal",
    "merge-146-claudine",
    "merge-146-workspace",
    "merge-146-models",
    "main-tip-nightly",
    "main-tip-pruned",
];

/// The section of `report.json` the whole-run reuse test owns.
const WHOLE_RUN: &str = "whole-run-reuse";

/// When set, each test writes its computed section to this directory
/// instead of comparing it; `just differential-report` assembles them.
const OUT: &str = "EVIDENCE_CLIENT_DIFFERENTIAL_OUT";

// --- The fixture -------------------------------------------------------------

struct Fixture {
    root: PathBuf,
    manifest: Value,
    python: Value,
}

impl Fixture {
    fn load(root: PathBuf) -> Self {
        let manifest = read_json(&root.join("manifest.json"));
        let python = read_json(&root.join("python.json"));
        Self { root, manifest, python }
    }

    fn scenario(&self, name: &str) -> &Value {
        self.manifest["scenarios"]
            .as_array()
            .expect("scenarios")
            .iter()
            .find(|scenario| scenario["name"] == name)
            .unwrap_or_else(|| panic!("manifest.json has no scenario {name}"))
    }
}

/// The fixture's repository, and a scratch directory of this test's own.
///
/// The repository is rebuilt with the `git` program from the fixture's pack,
/// refs, and shallow boundary once per build of this test binary and fixture
/// content, and shared read-only by every scenario process (nextest runs each
/// test in a process of its own): `index-pack` alone is most of a rebuild,
/// and ten processes running it at once contend for the host.
struct Repository {
    _scratch: tempfile::TempDir,
    path: PathBuf,
    scratch: PathBuf,
}

fn git(repo: &Path, args: &[&str], input: Option<&[u8]>) -> Vec<u8> {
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
    output.stdout
}

fn rebuild(fixture: &Fixture) -> Repository {
    install_for_replay(crate::input_identity::POLICY_V1);
    let scratch = tempfile::tempdir().expect("temp dir");
    let path = shared_repository(fixture).join("repo");
    Repository { scratch: scratch.path().to_path_buf(), _scratch: scratch, path }
}

/// The shared rebuild of the fixture's repository. It lives beside the test
/// binary, so `cargo clean` removes it, and is keyed by the binary's path,
/// size, and modification time and by the pack, refs, and boundary it is
/// built from, so an edited fixture is rebuilt without a recompile. The
/// scenario tests start together, so the first process to take the key's
/// lock builds it in a temporary directory and renames it into place while
/// the others wait for it, then removes earlier keys' builds; a finished
/// build is never written again.
fn shared_repository(fixture: &Fixture) -> PathBuf {
    let pack = std::fs::read(fixture.root.join("objects.pack")).expect("objects.pack");
    // One process for every ref: a `git` start costs about 40 ms on Windows.
    let updates: String = fixture.manifest["refs"]
        .as_object()
        .expect("refs")
        .iter()
        .map(|(reference, oid)| format!("update {reference} {}\n", oid.as_str().expect("oid")))
        .collect();
    let boundary: String = fixture.manifest["window"]["boundary"]
        .as_array()
        .expect("boundary")
        .iter()
        .map(|oid| format!("{}\n", oid.as_str().expect("oid")))
        .collect();

    let exe = std::env::current_exe().expect("test binary");
    let metadata = std::fs::metadata(&exe).expect("test binary metadata");
    let modified = metadata.modified().expect("modification time").duration_since(SystemTime::UNIX_EPOCH).unwrap_or_default();
    let mut key = format!("{}\n{}\n{}\n", exe.display(), metadata.len(), modified.as_nanos()).into_bytes();
    key.extend_from_slice(biscuit_hash::sha256_hash_bytes(&pack).as_bytes());
    key.extend_from_slice(updates.as_bytes());
    key.extend_from_slice(boundary.as_bytes());
    let key = biscuit_hash::sha256_hash_bytes(&key)[..16].to_owned();
    let parent = exe.parent().expect("binary directory").join("evidence-client-differential-repositories");
    let shared = parent.join(&key);
    if shared.is_dir() {
        return shared;
    }

    std::fs::create_dir_all(&parent).expect("shared repository directory");
    let lock = std::fs::File::create(parent.join(format!("{key}.lock"))).expect("shared repository lock");
    lock.lock().expect("lock the shared repository");
    if shared.is_dir() {
        return shared;
    }
    let building = tempfile::tempdir_in(&parent).expect("temp dir");
    let path = building.path().join("repo");
    std::fs::create_dir_all(&path).expect("repo dir");
    // No template: its sample hooks are a dozen files nothing reads.
    git(&path, &["init", "-q", "--template="], None);
    git(&path, &["index-pack", "--stdin"], Some(&pack));
    git(&path, &["update-ref", "--stdin"], Some(updates.as_bytes()));
    std::fs::write(path.join(".git").join("shallow"), boundary).expect("shallow");
    std::fs::rename(building.keep(), &shared).expect("put the shared repository in place");
    // Another key is an earlier binary's or fixture's.
    for entry in std::fs::read_dir(&parent).expect("shared repositories").flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let other = name.get(..16).is_some_and(|prefix| prefix != key);
        if other && name.len() == 16 {
            let _ = std::fs::remove_dir_all(entry.path());
        } else if other && name.len() == 21 && name.ends_with(".lock") {
            let _ = std::fs::remove_file(entry.path());
        }
    }
    shared
}

fn blob(git: &GixObjects, oid: &str) -> Vec<u8> {
    ready(git.blob(&ObjectId(oid.to_owned()))).expect("read blob").unwrap_or_else(|| panic!("no blob {oid}"))
}

/// Report directories as the fixture recorded them: a directory that was on
/// the capturing host, and the files in it that were still there.
struct FixtureReports {
    directories: BTreeSet<String>,
    files: BTreeMap<(String, String), Vec<u8>>,
}

impl FixtureReports {
    fn new(fixture: &Fixture, git: &GixObjects) -> Self {
        let reports = &fixture.manifest["reports"];
        let directories = reports["directories"]
            .as_array()
            .expect("directories")
            .iter()
            .map(|directory| directory.as_str().expect("directory").to_owned())
            .collect();
        let files = reports["files"]
            .as_object()
            .expect("files")
            .iter()
            .map(|(key, oid)| {
                let (directory, name) = key.split_once('\n').expect("directory and name");
                ((directory.to_owned(), name.to_owned()), blob(git, oid.as_str().expect("oid")))
            })
            .collect();
        Self { directories, files }
    }
}

impl ReportReader for FixtureReports {
    fn read(&self, report_dir: &str, report_path: &str) -> Result<Vec<u8>, ReportReadFailure> {
        let failure = |message: &str| ReportReadFailure { directory: report_dir.to_owned(), message: message.to_owned() };
        if !self.directories.contains(report_dir) {
            return Err(failure("the directory is not on this host"));
        }
        self.files
            .get(&(report_dir.to_owned(), report_path.to_owned()))
            .cloned()
            .ok_or_else(|| failure("the file is no longer retained"))
    }
}

/// [`GixObjects`] with every commit, tree, and ancestry answer kept: objects
/// never change, and the import and evaluation read each closure's trees
/// once per package and commit, which in a debug build is most of their time.
struct CachedGit {
    inner: GixObjects,
    trees: Mutex<HashMap<ObjectId, Option<Vec<RawTreeEntry>>>>,
    commits: Mutex<HashMap<ObjectId, Option<ObjectId>>>,
    ancestry: Mutex<HashMap<(ObjectId, ObjectId), Option<bool>>>,
}

impl CachedGit {
    fn open(path: &Path) -> Self {
        Self {
            inner: GixObjects::open(path).expect("open repository"),
            trees: Mutex::default(),
            commits: Mutex::default(),
            ancestry: Mutex::default(),
        }
    }
}

#[async_trait]
impl GitObjects for CachedGit {
    async fn commit_tree(&self, commit: &ObjectId) -> Result<Option<ObjectId>, EvidenceError> {
        if let Some(found) = self.commits.lock().expect("cache").get(commit) {
            return Ok(found.clone());
        }
        let found = self.inner.commit_tree(commit).await?;
        self.commits.lock().expect("cache").insert(commit.clone(), found.clone());
        Ok(found)
    }

    async fn tree(&self, tree: &ObjectId) -> Result<Option<Vec<RawTreeEntry>>, EvidenceError> {
        if let Some(found) = self.trees.lock().expect("cache").get(tree) {
            return Ok(found.clone());
        }
        let found = self.inner.tree(tree).await?;
        self.trees.lock().expect("cache").insert(tree.clone(), found.clone());
        Ok(found)
    }

    async fn blob(&self, id: &ObjectId) -> Result<Option<Vec<u8>>, EvidenceError> {
        self.inner.blob(id).await
    }

    async fn is_ancestor(&self, ancestor: &ObjectId, descendant: &ObjectId) -> Result<Option<bool>, EvidenceError> {
        let key = (ancestor.clone(), descendant.clone());
        if let Some(found) = self.ancestry.lock().expect("cache").get(&key) {
            return Ok(*found);
        }
        let found = self.inner.is_ancestor(ancestor, descendant).await?;
        self.ancestry.lock().expect("cache").insert(key, found);
        Ok(found)
    }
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

/// What the Rust side decided for one scenario.
struct RustDecision {
    plan_value: Value,
    result: VerificationResult,
    /// The plan cells the Rust side evaluated, as labels.
    evaluated: BTreeSet<String>,
}

fn cell_labels(plan: &Value) -> Vec<String> {
    plan["cells"]
        .as_array()
        .expect("cells")
        .iter()
        .map(|cell| label(cell["package"].as_str().expect("package"), cell["environment"].as_str().expect("environment"), cell["gate"].as_str().expect("gate")))
        .collect()
}

/// Imports the fixture's notes as of `head` and evaluates the scenario's
/// plan on `main` at `head`: every cell, or, for a scenario that names
/// `evaluate_like`, the cells of that scenario's packages, imported with
/// that scenario's plan (whose closures for them must be the same).
fn decide(fixture: &Fixture, repository: &Repository, name: &str) -> RustDecision {
    let scenario = fixture.scenario(name);
    let head = scenario["head"].as_str().expect("head");
    let context = RepositoryContext::rusty_biscuit();
    let git = Arc::new(CachedGit::open(&repository.path));
    let plan_bytes = blob(&git.inner, scenario["plan_blob"].as_str().expect("plan blob"));
    let plan = Plan::from_bytes(&plan_bytes, "the scenario's plan").expect("plan");
    let plan_value: Value = serde_json::from_slice(&plan_bytes).expect("plan json");
    let reports = FixtureReports::new(fixture, &git.inner);

    let (import_bytes, evaluated) = match scenario["evaluate_like"].as_str() {
        None => (plan_bytes.clone(), cell_labels(&plan_value).into_iter().collect::<BTreeSet<_>>()),
        Some(like) => {
            let bytes = blob(&git.inner, fixture.scenario(like)["plan_blob"].as_str().expect("plan blob"));
            let like_value: Value = serde_json::from_slice(&bytes).expect("plan json");
            let closure = |plan: &Value, package: &str| {
                plan["packages"].as_array().expect("packages").iter().find(|entry| entry["package"] == package).map(|entry| entry["input_paths"].clone())
            };
            let packages: BTreeSet<String> =
                like_value["cells"].as_array().expect("cells").iter().map(|cell| cell["package"].as_str().expect("package").to_owned()).collect();
            for package in &packages {
                assert_eq!(closure(&plan_value, package), closure(&like_value, package), "{name}: {package}'s closure differs from {like}'s plan");
            }
            let evaluated = plan_value["cells"]
                .as_array()
                .expect("cells")
                .iter()
                .filter(|cell| packages.contains(cell["package"].as_str().expect("package")))
                .map(|cell| label(cell["package"].as_str().expect("package"), cell["environment"].as_str().expect("environment"), cell["gate"].as_str().expect("gate")))
                .collect();
            (bytes, evaluated)
        }
    };
    let request = ImportRequest {
        context: context.clone(),
        plan: Plan::from_bytes(&import_bytes, "the import's plan").expect("plan"),
        plan_sha256: biscuit_hash::sha256_hash_bytes(&import_bytes),
        main_tip: ObjectId(head.to_owned()),
    };
    let store = Arc::new(MemoryStore::new());
    // Staging durability and recovery are the pending tests' subject; flushed, staging took most of this
    // test's time on macOS, and its 140 acknowledgment files about a quarter of it on Windows.
    let staging = PendingStore::open_unrecoverable(&repository.scratch.join("staging"), &context).expect("staging");
    let sources =
        ImportSources { git: git.as_ref(), revisions: &git.inner, reports: &reports, artifacts: &NoArtifacts, pending: None };
    let outcome = ready(import_notes(&request, &sources, ImportMode::Import { store: store.as_ref(), staging: &staging, authority: evidence_client::migration::Authority::Paused, inventory: None }))
        .expect("import");
    assert_eq!(outcome.journal.state, "reconciled", "{name}: the import completed every write");

    let services = Services {
        store,
        git,
        forge: Arc::new(NoForge),
        clock: Arc::new(Epoch),
        local: Arc::new(NativeFiles),
    };
    let client = EvidenceClient::new(context.clone(), services);
    let cells: Vec<CellKey> = plan
        .cells()
        .iter()
        .map(|planned| planned.cell.clone())
        .filter(|cell| evaluated.contains(&label(&cell.package, &cell.environment, &cell.gate)))
        .collect();
    let verification = VerificationRequest::new(context, Scope::Main, ObjectId(head.to_owned()), plan, cells).expect("request");
    let result = ready(client.evaluate(&verification)).expect("evaluate");
    RustDecision { plan_value, result, evaluated }
}

fn to_value(json: &Json) -> Value {
    serde_json::from_str(&canonical(json)).expect("canonical JSON is JSON")
}

fn label(package: &str, environment: &str, gate: &str) -> String {
    format!("{package}/{environment}/{gate}")
}

// --- Dimensions --------------------------------------------------------------

/// One decision dimension: every key either side decided, with each side's
/// value (`null` where that side decided nothing).
type Dimension = BTreeMap<String, (Value, Value)>;

fn insert(dimension: &mut Dimension, key: String, python: Option<Value>, rust: Option<Value>) {
    let entry = dimension.entry(key).or_insert((Value::Null, Value::Null));
    if let Some(python) = python {
        entry.0 = python;
    }
    if let Some(rust) = rust {
        entry.1 = rust;
    }
}

/// The code a rejection begins with.
fn code(message: &str) -> &str {
    message.split_once(':').map_or(message, |(code, _)| code)
}

/// The evidence a rejection is about, as both verifiers name it: the
/// observation (`observation <12 hex>`), else the commit a whole note was
/// tested on (`on <9 hex>`), else nothing (a failed cell names neither).
fn subject(message: &str) -> String {
    let hex_after = |marker: &str, length: usize| {
        message.find(marker).map(|position| {
            message[position + marker.len()..].chars().take_while(char::is_ascii_hexdigit).take(length).collect::<String>()
        })
    };
    if let Some(id) = hex_after(" observation ", 12).filter(|id| id.len() == 12) {
        return format!("observation {id}");
    }
    for marker in [" was tested on ", " test inputs on "] {
        if let Some(commit) = hex_after(marker, 9).filter(|commit| commit.len() == 9) {
            return format!("on {commit}");
        }
    }
    String::new()
}

/// The plan cells a Python rejection names. Messages name a cell either as
/// `package/environment/gate` or as `package/gate observation <id>`, whose
/// environment is the note's.
fn python_rejection_cells(message: &str, cells: &BTreeSet<String>, observations: &BTreeMap<String, String>) -> Vec<String> {
    let mut found = Vec::new();
    for token in message.split(|c: char| c.is_whitespace() || c == ',' || c == ';' || c == '(' || c == ')') {
        if cells.contains(token) && !found.contains(&token.to_owned()) {
            found.push(token.to_owned());
        }
    }
    if found.is_empty()
        && let Some(position) = message.find(" observation ")
    {
        let id: String = message[position + 13..].chars().take_while(char::is_ascii_hexdigit).collect();
        if let Some(cell) = observations.get(&id).filter(|cell| cells.contains(*cell)) {
            found.push(cell.clone());
        }
    }
    found
}

/// Every observation in the fixture's notes, by its 12-digit prefix, as the
/// plan label its note credits.
fn observation_cells(fixture: &Fixture, git: &GixObjects) -> BTreeMap<String, String> {
    let mut cells = BTreeMap::new();
    for (reference, notes) in fixture.manifest["notes"].as_object().expect("notes") {
        let environment = reference.rsplit('/').next().expect("environment");
        for note in notes.as_object().expect("ref notes").values() {
            let document: Value = serde_json::from_slice(&blob(git, note.as_str().expect("blob"))).expect("note json");
            for observation in document["observations"].as_array().into_iter().flatten() {
                let id = observation["observation_id"].as_str().expect("id");
                let cell = &observation["cell"];
                cells.insert(
                    id[..12].to_owned(),
                    label(cell["package"].as_str().expect("package"), environment, cell["gate"].as_str().expect("gate")),
                );
            }
        }
    }
    cells
}

/// The comparison of one scenario, dimension by dimension.
fn dimensions(fixture: &Fixture, repository: &Repository, name: &str, rust: &RustDecision) -> BTreeMap<&'static str, Dimension> {
    let python = &fixture.python["scenarios"][name];
    let plan_cells = &rust.evaluated;
    let git = GixObjects::open(&repository.path).expect("open repository");
    let observations = observation_cells(fixture, &git);
    let mut out: BTreeMap<&'static str, Dimension> = BTreeMap::new();

    // Accepted cells and the observation each selected, before plan policy.
    let python_accepted: BTreeMap<String, &Value> = python["accepted"]
        .as_array()
        .expect("accepted")
        .iter()
        .map(|entry| (label(entry["package"].as_str().expect("package"), entry["environment"].as_str().expect("environment"), entry["gate"].as_str().expect("gate")), entry))
        .collect();
    // A cell the Rust side did not evaluate must be one the Python neither
    // accepted nor blocked, or the subset would hide a disagreement.
    for key in python_accepted.keys() {
        assert!(plan_cells.contains(key), "{name}: the Python accepted {key}, which the Rust side does not evaluate");
    }
    let rust_accepted: BTreeMap<String, &evidence_client::qualification::AcceptedEvidence> = rust
        .result
        .accepted_evidence
        .iter()
        .map(|accepted| (label(&accepted.cell.package, &accepted.cell.environment, &accepted.cell.gate), accepted))
        .collect();
    let accepted = out.entry("accepted").or_default();
    for (key, entry) in &python_accepted {
        insert(accepted, key.clone(), Some(json!({"origin": entry["origin"]})), None);
    }
    for (key, entry) in &rust_accepted {
        insert(accepted, key.clone(), None, Some(json!({"origin": entry.origin})));
    }
    let selected = out.entry("selected").or_default();
    for (key, entry) in &python_accepted {
        let Some(found) = rust_accepted.get(key) else { continue };
        let python_id = if entry["evidence"]["schema_version"] == 1 { json!("legacy") } else { entry["evidence"]["observation"].clone() };
        let rust_id = if found.legacy { json!("legacy") } else { json!(found.identifier) };
        insert(selected, key.clone(), Some(python_id), Some(rust_id));
    }

    // Rejection codes per plan cell and the evidence each is about,
    // counted; a rejection that names no plan cell concerns evidence the
    // plan does not ask about.
    let rejections = out.entry("rejections").or_default();
    let codes = |messages: &mut dyn Iterator<Item = &str>| {
        let mut counted: BTreeMap<String, u64> = BTreeMap::new();
        for message in messages {
            for cell in python_rejection_cells(message, plan_cells, &observations) {
                let key = format!("{cell} {} {}", code(message), subject(message));
                *counted.entry(key.trim_end().to_owned()).or_default() += 1;
            }
        }
        counted
    };
    let python_codes = codes(&mut python["rejections"].as_array().expect("rejections").iter().map(|message| message.as_str().expect("message")));
    let rust_codes = codes(&mut rust.result.rejections.iter().map(String::as_str));
    for (key, count) in &python_codes {
        insert(rejections, key.clone(), Some(json!(count)), None);
    }
    for (key, count) in &rust_codes {
        insert(rejections, key.clone(), None, Some(json!(count)));
    }

    // Conflicts: cells whose results nothing orders.
    let conflicts = out.entry("conflicts").or_default();
    let conflicting = |key: &String| key.split(' ').nth(1) == Some("conflicting-evidence");
    let cell_of = |key: &String| key.split(' ').next().expect("cell").to_owned();
    for key in python_codes.keys().filter(|key| conflicting(key)) {
        insert(conflicts, cell_of(key), Some(json!(true)), None);
    }
    for key in rust_codes.keys().filter(|key| conflicting(key)) {
        insert(conflicts, cell_of(key), None, Some(json!(true)));
    }

    // Blockers, with the sentence naming the evidence that blocks.
    let blocked = out.entry("blockers").or_default();
    for entry in python["blocked"].as_array().expect("blocked") {
        let entry = entry.as_array().expect("blocked entry");
        let key = label(entry[0].as_str().expect("package"), entry[1].as_str().expect("environment"), entry[2].as_str().expect("gate"));
        assert!(plan_cells.contains(&key), "{name}: the Python blocked {key}, which the Rust side does not evaluate");
        insert(blocked, key, Some(entry[3].clone()), None);
    }
    for (cell, why) in &rust.result.blocked {
        insert(blocked, label(&cell.package, &cell.environment, &cell.gate), None, Some(json!(why)));
    }

    // Scope: which cells the plan reuses once evidence is applied.
    let scope = out.entry("scope").or_default();
    let rust_states: BTreeMap<String, CellState> = rust
        .result
        .decisions
        .iter()
        .map(|decision| (label(&decision.cell.package, &decision.cell.environment, &decision.cell.gate), decision.state))
        .collect();
    for cell in python["scope"].as_array().expect("scope") {
        let key = label(cell["package"].as_str().expect("package"), cell["environment"].as_str().expect("environment"), cell["gate"].as_str().expect("gate"));
        if !plan_cells.contains(&key) {
            continue;
        }
        let reused = |yes: bool| json!(if yes { "reuse" } else { "execute" });
        let rust_reused = rust_states.get(&key) == Some(&CellState::Accepted);
        insert(scope, key, Some(reused(cell["state"] == "reused")), Some(reused(rust_reused)));
    }

    // Certification over the plan with each verifier's reuse applied.
    if let Some(certifications) = python.get("certifications").and_then(Value::as_object) {
        let certified = out.entry("certification").or_default();
        let scenario = fixture.scenario(name);
        let head = scenario["head"].as_str().expect("head");
        let table_bytes = blob(&git, scenario["environments_blob"].as_str().expect("environments blob"));
        let table = EnvironmentPolicy::table(&table_bytes, "environments.json").expect("table");
        let tree = ready(git.commit_tree(&ObjectId(head.to_owned()))).expect("tree").expect("head commit").0;
        let run = RunFacts {
            run_id: fixture.manifest["certification_run"]["run_id"].as_u64().expect("run id"),
            attempt: fixture.manifest["certification_run"]["attempt"].as_u64().expect("attempt"),
            head: head.to_owned(),
            tree,
        };
        let applied = applied_plan(&rust.plan_value, &rust_states);
        let areas: BTreeSet<&str> = applied["packages"]
            .as_array()
            .expect("packages")
            .iter()
            .filter(|package| package["gates"].as_array().is_some_and(|gates| !gates.is_empty()))
            .map(|package| package["area"].as_str().expect("area"))
            .collect();
        let audits = (areas.len() as u64, areas.len() as u64);
        let plan_json = load_strict(applied.to_string().as_bytes(), PLAN_SIZE_LIMIT).expect("applied plan");
        for (environment, document) in certifications {
            let built = certification_document(&plan_json, environment, &run, &table, audits, true).expect("certification");
            // The Python wrote certification version 1; the current writer
            // emits the same document under the current generation.
            let mut python = without_plan_identity(document);
            python["schema_version"] = json!(evidence_client::contracts::CERTIFICATION_SCHEMA_VERSION);
            insert(certified, environment.clone(), Some(python), Some(without_plan_identity(&to_value(&built))));
        }
    }
    out
}

/// `plan` with each cell the Rust verifier accepts marked reused, as
/// `ci_planner::selection::cells::mark_reused` marks it, in the two fields certification
/// reads.
fn applied_plan(plan: &Value, states: &BTreeMap<String, CellState>) -> Value {
    let mut applied = plan.clone();
    for cell in applied["cells"].as_array_mut().expect("cells") {
        let key = label(cell["package"].as_str().expect("package"), cell["environment"].as_str().expect("environment"), cell["gate"].as_str().expect("gate"));
        if states.get(&key) == Some(&CellState::Accepted) {
            cell["state"] = json!("reused");
            cell["execution"] = json!("reuse");
        }
    }
    applied
}

/// The plan identity hashes the whole applied plan, whose evidence entries
/// name each verifier's own transport; every other field is compared.
fn without_plan_identity(document: &Value) -> Value {
    let mut document = document.clone();
    document.as_object_mut().expect("certification").remove("plan_identity");
    document
}

// --- Expected changes and the report -----------------------------------------

struct Expected {
    class: String,
    scenario: String,
    dimension: String,
    key: String,
    python: Value,
    rust: Value,
}

fn expected_changes(root: &Path) -> Vec<Expected> {
    let mut found = Vec::new();
    let directory = root.join("expected");
    let mut files: Vec<PathBuf> = std::fs::read_dir(&directory)
        .unwrap_or_else(|error| panic!("{}: {error}", directory.display()))
        .map(|entry| entry.expect("entry").path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "json"))
        .collect();
    files.sort();
    for file in files {
        let document = read_json(&file);
        let class = document["class"].as_str().expect("class").to_owned();
        assert_eq!(
            file.file_stem().and_then(|stem| stem.to_str()),
            Some(class.as_str()),
            "{}: an expected-change file is named after its class",
            file.display()
        );
        assert!(document["justification"].as_str().is_some_and(|text| !text.is_empty()), "{}: a justification", file.display());
        for entry in document["entries"].as_array().expect("entries") {
            assert!(entry["why"].as_str().is_some_and(|text| !text.is_empty()), "{}: every entry says why: {entry}", file.display());
            found.push(Expected {
                class: class.clone(),
                scenario: entry["scenario"].as_str().expect("scenario").to_owned(),
                dimension: entry["dimension"].as_str().expect("dimension").to_owned(),
                key: entry["key"].as_str().expect("key").to_owned(),
                python: entry["python"].clone(),
                rust: entry["rust"].clone(),
            });
        }
    }
    found
}

/// One section of `report.json`: per-dimension counts, the expected
/// changes observed, and every unexplained mismatch.
fn section(name: &str, dimensions: &BTreeMap<&'static str, Dimension>, expected: &[Expected]) -> Value {
    let mine: Vec<&Expected> = expected.iter().filter(|entry| entry.scenario == name).collect();
    let mut used = BTreeSet::new();
    let mut counts = serde_json::Map::new();
    let mut unexplained = Vec::new();
    let mut observed = Vec::new();
    for (dimension, entries) in dimensions {
        let (mut agreed, mut explained, mut differing) = (0, 0, 0);
        for (key, (python, rust)) in entries {
            if python == rust {
                agreed += 1;
                continue;
            }
            let explanation = mine.iter().position(|entry| {
                entry.dimension == *dimension && &entry.key == key && &entry.python == python && &entry.rust == rust
            });
            match explanation {
                Some(index) => {
                    used.insert(index);
                    explained += 1;
                    observed.push(json!({"class": mine[index].class, "dimension": dimension, "key": key, "python": python, "rust": rust}));
                }
                None => {
                    differing += 1;
                    unexplained.push(json!({"dimension": dimension, "key": key, "python": python, "rust": rust}));
                }
            }
        }
        counts.insert(
            (*dimension).to_owned(),
            json!({"compared": entries.len(), "agreed": agreed, "expected": explained, "unexplained": differing}),
        );
    }
    let stale: Vec<Value> = mine
        .iter()
        .enumerate()
        .filter(|(index, _)| !used.contains(index))
        .map(|(_, entry)| json!({"class": entry.class, "dimension": entry.dimension, "key": entry.key}))
        .collect();
    json!({
        "dimensions": counts,
        "expected_changes": observed,
        "stale_expectations": stale,
        "unexplained": unexplained,
    })
}

/// Compares `computed` with `report.json`'s section, or writes it out for
/// `just differential-report` to assemble.
fn settle(root: &Path, name: &str, computed: &Value) {
    if let Some(out) = std::env::var_os(OUT) {
        let path = Path::new(&out).join(format!("{name}.json"));
        std::fs::write(&path, serde_json::to_string_pretty(computed).expect("json") + "\n").expect("write section");
        return;
    }
    assert_eq!(computed["unexplained"], json!([]), "{name}: unexplained differences:\n{:#}", computed["unexplained"]);
    assert_eq!(computed["stale_expectations"], json!([]), "{name}: expected changes no longer observed:\n{:#}", computed["stale_expectations"]);
    let report = read_json(&root.join("report.json"));
    assert_eq!(&report["sections"][name], computed, "{name}: report.json is out of date; run `just differential-report`");
}

fn scenario(root: PathBuf, name: &str) {
    let fixture = Fixture::load(root);
    let repository = rebuild(&fixture);
    let rust = decide(&fixture, &repository, name);
    let dimensions = dimensions(&fixture, &repository, name, &rust);
    let expected = expected_changes(&fixture.root);
    settle(&fixture.root, name, &section(name, &dimensions, &expected));
}

// --- Tests -------------------------------------------------------------------

#[test]
fn differential_main_tip_terminal_decisions_match_the_python() {
    let root = biscuit_test_harness::manifest_dir!().parent().expect("area directory").join("tests/fixtures/differential");
    scenario(root, "main-tip-terminal");
}

#[test]
fn differential_main_tip_claudine_decisions_match_the_python() {
    let root = biscuit_test_harness::manifest_dir!().parent().expect("area directory").join("tests/fixtures/differential");
    scenario(root, "main-tip-claudine");
}

#[test]
fn differential_main_tip_workspace_decisions_match_the_python() {
    let root = biscuit_test_harness::manifest_dir!().parent().expect("area directory").join("tests/fixtures/differential");
    scenario(root, "main-tip-workspace");
}

#[test]
fn differential_main_tip_models_decisions_match_the_python() {
    let root = biscuit_test_harness::manifest_dir!().parent().expect("area directory").join("tests/fixtures/differential");
    scenario(root, "main-tip-models");
}

#[test]
fn differential_merge_146_terminal_decisions_match_the_python() {
    let root = biscuit_test_harness::manifest_dir!().parent().expect("area directory").join("tests/fixtures/differential");
    scenario(root, "merge-146-terminal");
}

#[test]
fn differential_merge_146_claudine_decisions_match_the_python() {
    let root = biscuit_test_harness::manifest_dir!().parent().expect("area directory").join("tests/fixtures/differential");
    scenario(root, "merge-146-claudine");
}

#[test]
fn differential_merge_146_workspace_decisions_match_the_python() {
    let root = biscuit_test_harness::manifest_dir!().parent().expect("area directory").join("tests/fixtures/differential");
    scenario(root, "merge-146-workspace");
}

#[test]
fn differential_merge_146_models_decisions_match_the_python() {
    let root = biscuit_test_harness::manifest_dir!().parent().expect("area directory").join("tests/fixtures/differential");
    scenario(root, "merge-146-models");
}

#[test]
fn differential_main_tip_nightly_decisions_and_certifications_match_the_python() {
    let root = biscuit_test_harness::manifest_dir!().parent().expect("area directory").join("tests/fixtures/differential");
    scenario(root, "main-tip-nightly");
}

#[test]
fn differential_main_tip_with_pruned_reports_keeps_durable_blobs() {
    let root = biscuit_test_harness::manifest_dir!().parent().expect("area directory").join("tests/fixtures/differential");
    scenario(root, "main-tip-pruned");
}

/// The GitHub answers `tapes.json` recorded, by endpoint.
struct Tape(BTreeMap<String, Value>);

#[async_trait]
impl ActionsApi for Tape {
    async fn get(&self, endpoint: &str) -> Result<Json, EvidenceError> {
        let value = self.0.get(endpoint).ok_or_else(|| EvidenceError::Unavailable(format!("no tape for {endpoint}")))?;
        Ok(load_strict(value.to_string().as_bytes(), usize::MAX).expect("tape json"))
    }
}

#[test]
fn differential_whole_run_reuse_matches_the_python() {
    let root = biscuit_test_harness::manifest_dir!().parent().expect("area directory").join("tests/fixtures/differential");
    let fixture = Fixture::load(root);
    let tapes = read_json(&fixture.root.join("tapes.json"));
    let tape = Tape(tapes["receipts"].as_object().expect("receipts").clone().into_iter().collect());
    let repository = fixture.manifest["repository"].as_str().expect("repository");
    let mut dimension = Dimension::new();
    for (entry, decided) in fixture.manifest["merges"].as_array().expect("merges").iter().zip(fixture.python["whole_run_reuse"].as_array().expect("reuse")) {
        let merge = entry["merge"].as_str().expect("merge");
        assert_eq!(decided["merge"], merge, "python.json decides the manifest's merges in order");
        let found = ready(find_validation(
            repository,
            merge,
            entry["before"].as_str().expect("before"),
            entry["tree"].as_str().expect("tree"),
            &tape,
            &mut NoWait,
        ))
        .expect("find_validation");
        let rust = json!({"run_id": found.run_id.map(|id| id.to_string()).unwrap_or_default(), "reason": found.reason.message()});
        insert(&mut dimension, merge.to_owned(), Some(json!({"run_id": decided["run_id"], "reason": decided["reason"]})), Some(rust));
    }
    let dimensions = BTreeMap::from([("whole_run_reuse", dimension)]);
    let expected = expected_changes(&fixture.root);
    settle(&fixture.root, WHOLE_RUN, &section(WHOLE_RUN, &dimensions, &expected));
}

#[test]
fn differential_tests_cover_every_fixture_scenario_and_report_section() {
    let root = biscuit_test_harness::manifest_dir!().parent().expect("area directory").join("tests/fixtures/differential");
    let fixture = Fixture::load(root);
    let listed: Vec<&str> = fixture.manifest["scenarios"]
        .as_array()
        .expect("scenarios")
        .iter()
        .map(|scenario| scenario["name"].as_str().expect("name"))
        .collect();
    assert_eq!(listed, SCENARIOS, "each manifest scenario has its own test above");
    if std::env::var_os(OUT).is_some() {
        return;
    }
    let report = read_json(&fixture.root.join("report.json"));
    for (file, field) in [("manifest.json", "manifest_sha256"), ("python.json", "python_sha256")] {
        let bytes = std::fs::read(fixture.root.join(file)).expect("fixture file");
        assert_eq!(
            report["fixture"][field].as_str(),
            Some(biscuit_hash::sha256_hash_bytes(&bytes).as_str()),
            "report.json was written for another {file}; run `just differential-report`"
        );
    }
    let mut sections: Vec<&str> = SCENARIOS.to_vec();
    sections.push(WHOLE_RUN);
    let mut written: Vec<&str> = report["sections"].as_object().expect("sections").keys().map(String::as_str).collect();
    written.sort_unstable();
    sections.sort_unstable();
    assert_eq!(written, sections, "report.json has one section per test");
    let unexplained: u64 = report["sections"]
        .as_object()
        .expect("sections")
        .values()
        .map(|section| section["unexplained"].as_array().expect("unexplained").len() as u64)
        .sum();
    assert_eq!(unexplained, 0, "the checked-in report shows zero unexplained mismatches");
    assert_eq!(report["totals"]["unexplained"], 0);
    assert_eq!(report["totals"]["stale_expectations"], 0);
}
