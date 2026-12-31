//! L1: the immutable release proposal record and the read-only release
//! comparison, over the conditional in-memory store, a scripted release
//! forge, and a real Git repository written by one `git fast-import` stream.

use std::collections::BTreeMap;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::time::Duration;

use async_trait::async_trait;
use evidence_client::contracts::Document;
use evidence_client::git_inputs::{GixObjects, ObjectId};
use evidence_client::keys::Keys;
use evidence_client::promotion::PullRequestFacts;
use evidence_client::release::ReleaseProposal;
use evidence_client::release::comparison::{
    AssociatedPull, Comparison, ComparisonEvent, ComparisonOutcome, ComparisonReason, ComparisonRequest,
    ComparisonServices, GitFetch, Pause, PullAuthor, PullHeadFetch, ReleaseForge, ReleasePull, compare,
};
use evidence_client::{EvidenceError, RepositoryContext};
use serde_json::{Value, json};

use crate::common::memory::{Fault, MemoryStore, Op};
use crate::common::ready;

const BOT: &str = "release-app[bot]";
const BOT_ID: u64 = 4242;
const PR: u64 = 7;

// --- One repository holding every topology ---------------------------------

/// A commit's name (also its message), first parent, second parent, and
/// fast-import file changes.
type Spec = (&'static str, Option<&'static str>, Option<&'static str>, &'static [&'static str]);

/// `R` is the root and `H` the proven base. Commits named for the same tree
/// share their files and differ only in message.
const STREAM: &[Spec] = &[
    ("R", None, None, &["M 100644 inline version\ndata 2\nv0"]),
    ("H", Some("R"), None, &["M 100644 inline version\ndata 2\nv1"]),
    ("H2", Some("H"), None, &["M 100644 inline advanced\ndata 1\na"]),
    // A one-commit draft, its squash landing, and its merge landing.
    ("P", Some("H"), None, &["M 100644 inline version\ndata 2\nv2"]),
    ("S", Some("H"), None, &["M 100644 inline version\ndata 2\nv2"]),
    ("G", Some("H"), Some("P"), &["M 100644 inline version\ndata 2\nv2"]),
    ("T", Some("S"), None, &["M 100644 inline later\ndata 1\nl"]),
    // A landed tree the draft never had.
    ("W", Some("H"), None, &["M 100644 inline version\ndata 2\nv3"]),
    // The draft's tree on a commit main never admits.
    ("N", Some("H"), None, &["M 100644 inline version\ndata 2\nv2"]),
    // A two-commit draft, its linear rebase, and a rebase whose first tree differs.
    ("Q1", Some("H"), None, &["M 100644 inline version\ndata 2\nv2"]),
    ("Q2", Some("Q1"), None, &["M 100644 inline notes\ndata 1\nq"]),
    ("L1", Some("H"), None, &["M 100644 inline version\ndata 2\nv2"]),
    ("L2", Some("L1"), None, &["M 100644 inline notes\ndata 1\nq"]),
    ("M1", Some("H"), None, &["M 100644 inline other\ndata 1\no"]),
    ("M2", Some("M1"), None, &["D other", "M 100644 inline version\ndata 2\nv2", "M 100644 inline notes\ndata 1\nq"]),
    // A draft that does not descend from H.
    ("X", Some("R"), None, &["M 100644 inline version\ndata 2\nv2"]),
];

fn git(path: &Path) -> Command {
    let mut command = Command::new("git");
    command
        .current_dir(path)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", path.join("no-global-config"))
        .env("GIT_TERMINAL_PROMPT", "0");
    command
}

fn run_git(path: &Path, args: &[&str]) {
    let output = git(path).args(args).output().expect("git");
    assert!(output.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&output.stderr));
}

/// The fixture repository: a shared, read-only build for most tests, or a
/// private one for a test that writes to it.
struct Repository {
    _dir: Option<tempfile::TempDir>,
    path: PathBuf,
    commits: BTreeMap<String, ObjectId>,
    trees: BTreeMap<String, String>,
}

/// Writes `STREAM` into a new repository at `path` and its marks beside it.
fn build(path: &Path) {
    std::fs::create_dir(path).expect("repo dir");
    run_git(path, &["init", "-q"]);
    let marks: BTreeMap<&str, usize> = STREAM.iter().enumerate().map(|(index, entry)| (entry.0, index + 1)).collect();
    let mut stream = String::new();
    for (name, from, merge, changes) in STREAM {
        stream.push_str(&format!(
            "commit refs/heads/{name}\nmark :{}\ncommitter Fixture <fixture@example.com> 0 +0000\ndata {}\n{name}\n",
            marks[name],
            name.len()
        ));
        if let Some(from) = from {
            stream.push_str(&format!("from :{}\n", marks[from]));
        }
        if let Some(merge) = merge {
            stream.push_str(&format!("merge :{}\n", marks[merge]));
        }
        for change in *changes {
            stream.push_str(change);
            stream.push('\n');
        }
        stream.push('\n');
    }
    let mut child = git(path)
        .args(["fast-import", "--quiet"])
        .arg(format!("--export-marks={}", path.join("marks").display()))
        .stdin(Stdio::piped())
        .spawn()
        .expect("git fast-import");
    child.stdin.take().expect("stdin").write_all(stream.as_bytes()).expect("stream");
    assert!(child.wait().expect("fast-import").success(), "fast-import");
}

impl Repository {
    /// The build every test that only reads the repository shares. Each test
    /// is its own process, and a `git` start costs tens of milliseconds on
    /// Windows, so it is built once per build of this test binary (which
    /// holds `STREAM`), beside the binary, by the first process to take the
    /// key's lock, and renamed into place; earlier keys' builds are removed.
    fn shared() -> Self {
        use std::hash::{Hash as _, Hasher as _};
        let exe = std::env::current_exe().expect("test binary");
        let metadata = std::fs::metadata(&exe).expect("test binary metadata");
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        (&exe, metadata.len(), metadata.modified().expect("modification time")).hash(&mut hasher);
        let key = format!("{:016x}", hasher.finish());
        let parent = exe.parent().expect("binary directory").join("evidence-client-release-comparison-repositories");
        let shared = parent.join(&key);
        if !shared.is_dir() {
            std::fs::create_dir_all(&parent).expect("shared repository directory");
            let lock = std::fs::File::create(parent.join(format!("{key}.lock"))).expect("shared repository lock");
            lock.lock().expect("lock the shared repository");
            if !shared.is_dir() {
                let building = tempfile::tempdir_in(&parent).expect("temp dir");
                build(&building.path().join("repo"));
                std::fs::rename(building.keep(), &shared).expect("put the shared repository in place");
                for entry in std::fs::read_dir(&parent).expect("shared repositories").flatten() {
                    let name = entry.file_name().to_string_lossy().into_owned();
                    let other = name.get(..16).is_some_and(|prefix| prefix != key);
                    if other && name.len() == 16 {
                        let _ = std::fs::remove_dir_all(entry.path());
                    } else if other && name.len() == 21 && name.ends_with(".lock") {
                        let _ = std::fs::remove_file(entry.path());
                    }
                }
            }
        }
        Self::load(None, shared.join("repo"))
    }

    /// A repository of this test's own, which it may write to.
    fn private() -> Self {
        let dir = tempfile::tempdir().expect("temp dir");
        let path = dir.path().join("repo");
        build(&path);
        Self::load(Some(dir), path)
    }

    fn load(dir: Option<tempfile::TempDir>, path: PathBuf) -> Self {
        let ids: BTreeMap<String, String> = std::fs::read_to_string(path.join("marks"))
            .expect("marks")
            .lines()
            .filter_map(|line| line.split_once(' '))
            .map(|(mark, id)| (mark.to_owned(), id.to_owned()))
            .collect();
        let commits: BTreeMap<String, ObjectId> = STREAM
            .iter()
            .enumerate()
            .map(|(index, entry)| (entry.0.to_owned(), ObjectId(ids[&format!(":{}", index + 1)].clone())))
            .collect();
        // Read in-process rather than by a `git rev-parse` per tree.
        let objects = GixObjects::open(&path).expect("open fixture");
        let trees = commits
            .iter()
            .map(|(name, id)| {
                let tree = ready(evidence_client::GitObjects::commit_tree(&objects, id)).expect("read").expect("a commit");
                (name.clone(), tree.0)
            })
            .collect();
        Self { _dir: dir, path, commits, trees }
    }

    fn id(&self, name: &str) -> ObjectId {
        self.commits[name].clone()
    }

    fn tree(&self, name: &str) -> String {
        self.trees[name].clone()
    }
}

// --- The forge, the fetch hook, and the pause ------------------------------

#[derive(Default)]
struct ForgeState {
    users: BTreeMap<String, u64>,
    pulls: BTreeMap<u64, ReleasePull>,
    associated: BTreeMap<String, Vec<AssociatedPull>>,
    main: Option<ObjectId>,
    calls: Vec<String>,
}

#[derive(Default)]
struct Hub(Mutex<ForgeState>);

impl Hub {
    fn with<R>(&self, change: impl FnOnce(&mut ForgeState) -> R) -> R {
        change(&mut self.0.lock().expect("lock"))
    }

    fn calls(&self) -> Vec<String> {
        self.with(|state| state.calls.clone())
    }
}

#[async_trait]
impl ReleaseForge for Hub {
    async fn user_id(&self, login: &str) -> Result<Option<u64>, EvidenceError> {
        self.with(|state| {
            state.calls.push(format!("user {login}"));
            Ok(state.users.get(login).copied())
        })
    }
    async fn release_pull(&self, number: u64) -> Result<Option<ReleasePull>, EvidenceError> {
        self.with(|state| {
            state.calls.push(format!("pull {number}"));
            Ok(state.pulls.get(&number).cloned())
        })
    }
    async fn commit_pulls(&self, commit: &ObjectId) -> Result<Vec<AssociatedPull>, EvidenceError> {
        self.with(|state| {
            state.calls.push(format!("commit {}", commit.0));
            Ok(state.associated.get(&commit.0).cloned().unwrap_or_default())
        })
    }
    async fn main_tip(&self) -> Result<Option<ObjectId>, EvidenceError> {
        self.with(|state| {
            state.calls.push("main".to_owned());
            Ok(state.main.clone())
        })
    }
}

#[derive(Default)]
struct Fetches(Mutex<Vec<u64>>);

#[async_trait]
impl PullHeadFetch for Fetches {
    async fn fetch(&self, number: u64) -> Result<(), EvidenceError> {
        self.0.lock().expect("lock").push(number);
        Ok(())
    }
}

/// Records each wait and returns at once.
#[derive(Default)]
struct Waits(Mutex<Vec<Duration>>);

#[async_trait]
impl Pause for Waits {
    async fn pause(&self, delay: Duration) {
        self.0.lock().expect("lock").push(delay);
    }
}

impl Waits {
    fn seconds(&self) -> Vec<u64> {
        self.0.lock().expect("lock").iter().map(Duration::as_secs).collect()
    }
}

// --- The world -------------------------------------------------------------

struct World {
    repo: Repository,
    git: GixObjects,
    context: RepositoryContext,
    store: MemoryStore,
    hub: Hub,
    fetches: Fetches,
    waits: Waits,
}

fn world() -> World {
    world_over(Repository::shared())
}

fn world_over(repo: Repository) -> World {
    let git = GixObjects::open(&repo.path).expect("open fixture");
    let world = World {
        repo,
        git,
        context: RepositoryContext::rusty_biscuit(),
        store: MemoryStore::new(),
        hub: Hub::default(),
        fetches: Fetches::default(),
        waits: Waits::default(),
    };
    world.hub.with(|state| {
        state.users.insert(BOT.to_owned(), BOT_ID);
        state.main = Some(world.repo.id("H"));
    });
    world
}

fn branch(world: &World) -> String {
    format!("release-plz-{}-1234-1", world.repo.id("H").0)
}

impl World {
    fn proposal(&self) -> ReleaseProposal {
        ReleaseProposal {
            repository_id: self.context.repository_id,
            repository: self.context.full_name.clone(),
            pr: PR,
            base: self.repo.id("H").0,
            base_tree: self.repo.tree("H"),
            initial_head: self.repo.id("P").0,
            branch: branch(self),
            bot_id: BOT_ID,
            packages: vec!["alpha".to_owned(), "beta".to_owned()],
        }
    }

    fn record(&self) {
        ready(self.proposal().put(&self.store, &self.context)).expect("record the proposal");
    }

    /// The open App draft at `head`, based on H.
    fn open_pull(&self, head: &str) -> ReleasePull {
        ReleasePull {
            facts: PullRequestFacts {
                number: PR,
                head_repository_id: self.context.repository_id,
                head_ref: format!("refs/heads/{}", branch(self)),
                head_sha: self.repo.id(head),
                merge_commit: None,
            },
            author: PullAuthor { login: BOT.to_owned(), id: BOT_ID, kind: "Bot".to_owned() },
            state: "open".to_owned(),
            base_ref: "main".to_owned(),
            base_sha: self.repo.id("H"),
            base_repository_id: self.context.repository_id,
        }
    }

    fn serve(&self, pull: ReleasePull) {
        self.hub.with(|state| state.pulls.insert(pull.facts.number, pull));
    }

    /// The App draft whose final head is `head`, merged as `landed`, which
    /// GitHub associates with `landed`; main's tip is `tip`.
    fn landed(&self, head: &str, landed: &str, tip: &str) {
        let mut pull = self.open_pull(head);
        pull.state = "closed".to_owned();
        pull.facts.merge_commit = Some(self.repo.id(landed));
        self.serve(pull);
        self.hub.with(|state| {
            state.associated.insert(self.repo.id(landed).0, vec![AssociatedPull { number: PR, author_login: BOT.to_owned() }]);
            state.main = Some(self.repo.id(tip));
        });
    }

    fn request(&self, event: ComparisonEvent, head: &ObjectId) -> ComparisonRequest {
        let pr = (event == ComparisonEvent::PullRequest).then_some(PR);
        ComparisonRequest { event, head: head.clone(), pr, bot_login: Some(BOT.to_owned()) }
    }

    fn compare_request(&self, request: &ComparisonRequest) -> Comparison {
        let services = ComparisonServices {
            context: &self.context,
            store: Ok(&self.store),
            git: &self.git,
            forge: &self.hub,
            fetch: &self.fetches,
            pause: &self.waits,
        };
        ready(compare(&services, request))
    }

    fn pull_request(&self, head: &str) -> Comparison {
        self.compare_request(&self.request(ComparisonEvent::PullRequest, &self.repo.id(head)))
    }

    fn push(&self, head: &str) -> Comparison {
        self.compare_request(&self.request(ComparisonEvent::Push, &self.repo.id(head)))
    }

    fn proposal_key(&self) -> String {
        Keys::new(&self.context).release_proposal(PR).expect("key").0
    }
}

fn outcome(comparison: &Comparison) -> (ComparisonOutcome, ComparisonReason, Option<u64>) {
    (comparison.outcome, comparison.reason, comparison.pr)
}

fn failed(reason: ComparisonReason) -> (ComparisonOutcome, ComparisonReason, Option<u64>) {
    (ComparisonOutcome::Unavailable, reason, Some(PR))
}

fn keys(document: &Value) -> Vec<&str> {
    document.as_object().expect("object").keys().map(String::as_str).collect()
}

// --- The proposal record ---------------------------------------------------

#[test]
fn proposal_record_is_created_once_and_replays_only_identical_bytes() {
    let world = world();
    world.record();
    assert_eq!(ready(ReleaseProposal::get(&world.store, &world.context, PR)).expect("read"), Some(world.proposal()));
    world.record();
    let conflicting = ReleaseProposal { packages: vec!["alpha".to_owned()], ..world.proposal() };
    assert!(matches!(ready(conflicting.put(&world.store, &world.context)), Err(EvidenceError::Integrity(_))));
    assert_eq!(ready(ReleaseProposal::get(&world.store, &world.context, PR)).expect("read"), Some(world.proposal()));
    assert_eq!(world.store.count(Op::PutCreate), 3, "every write is create-only");
    assert_eq!(world.store.count(Op::PutMatch), 0);
}

#[test]
fn proposal_record_concurrent_writers_agree_only_on_equal_bytes() {
    let world = world();
    let key = world.proposal_key();
    let same = world.proposal().to_canonical().expect("canonical");
    // Another writer of the same record wins the race.
    let winner = same.clone();
    world.store.hook(Op::PutCreate, &key.clone(), 1, move |objects| {
        objects.insert(&key, winner.clone().into_bytes());
        None
    });
    world.record();

    let world = world_with_lost_response();
    assert_eq!(ready(ReleaseProposal::get(&world.store, &world.context, PR)).expect("read"), Some(world.proposal()));

    let world = self::world();
    let key = world.proposal_key();
    let other = ReleaseProposal { bot_id: BOT_ID + 1, ..world.proposal() }.to_canonical().expect("canonical");
    world.store.hook(Op::PutCreate, &key.clone(), 1, move |objects| {
        objects.insert(&key, other.clone().into_bytes());
        None
    });
    assert!(matches!(ready(world.proposal().put(&world.store, &world.context)), Err(EvidenceError::Integrity(_))));
}

/// The create commits but its response is lost; the read-back proves it.
fn world_with_lost_response() -> World {
    let world = world();
    let key = world.proposal_key();
    world.store.hook(Op::PutCreate, &key, 1, |_| Some(Fault::LoseResponse(EvidenceError::Unavailable("lost".into()))));
    world.record();
    world
}

#[test]
fn proposal_record_missing_reads_as_absent() {
    let world = world();
    assert_eq!(ready(ReleaseProposal::get(&world.store, &world.context, PR)).expect("read"), None);
}

#[test]
fn proposal_record_of_another_repository_or_pull_request_is_refused() {
    let world = world();
    let foreign = ReleaseProposal { repository_id: 1, ..world.proposal() };
    assert!(matches!(ready(foreign.put(&world.store, &world.context)), Err(EvidenceError::Integrity(_))));
    for stored in [foreign, ReleaseProposal { pr: PR + 1, ..world.proposal() }] {
        world.store.insert(&world.proposal_key(), stored.to_canonical().expect("canonical").into_bytes());
        assert!(matches!(ready(ReleaseProposal::get(&world.store, &world.context, PR)), Err(EvidenceError::Integrity(_))));
    }
}

#[test]
fn proposal_record_malformed_is_refused_on_read_and_write() {
    let world = world();
    let base = world.repo.id("H").0;
    let text = world.proposal().to_canonical().expect("canonical");
    let duplicate = text.replacen("{", &format!("{{\"pr\":{PR},"), 1);
    world.store.insert(&world.proposal_key(), duplicate.into_bytes());
    assert!(matches!(ready(ReleaseProposal::get(&world.store, &world.context, PR)), Err(EvidenceError::Malformed { .. })));

    let other = "f".repeat(40);
    let bad_branches = [
        format!("release-plz-{other}-1-1"),
        format!("release-plz-{base}-01-1"),
        format!("release-plz-{base}-1-0"),
        format!("release-plz-{base}-1"),
        format!("release-plz-{base}-1-1-1"),
        format!("release-plz-{base}--1"),
        format!("release-pr-{base}-1-1"),
        format!("release-plz-{base}-1-x"),
    ];
    let mut bad = bad_branches.map(|branch| ReleaseProposal { branch, ..world.proposal() }).to_vec();
    bad.push(ReleaseProposal { packages: vec!["beta".into(), "alpha".into()], ..world.proposal() });
    bad.push(ReleaseProposal { packages: vec!["alpha".into(), "alpha".into()], ..world.proposal() });
    bad.push(ReleaseProposal { packages: vec![], ..world.proposal() });
    bad.push(ReleaseProposal { initial_head: base.clone(), ..world.proposal() });
    for proposal in bad {
        assert!(proposal.to_canonical().is_err(), "{proposal:?}");
        assert!(matches!(ready(proposal.put(&world.store, &world.context)), Err(EvidenceError::InvalidInput(_))));
        let mut stored: Value = serde_json::from_str(&text).expect("JSON");
        stored["branch"] = Value::from(proposal.branch.clone());
        stored["packages"] = json!(proposal.packages);
        stored["initial_head"] = Value::from(proposal.initial_head.clone());
        world.store.insert(&world.proposal_key(), stored.to_string().into_bytes());
        assert!(
            matches!(ready(ReleaseProposal::get(&world.store, &world.context, PR)), Err(EvidenceError::Malformed { .. })),
            "{proposal:?}"
        );
    }
}

// --- Pull request events ---------------------------------------------------

#[test]
fn comparison_verifies_the_open_draft_at_the_current_base() {
    let world = world();
    world.record();
    world.serve(world.open_pull("P"));

    let result = world.pull_request("P");

    assert_eq!(outcome(&result), (ComparisonOutcome::Verified, ComparisonReason::Verified, Some(PR)));
    let document = result.to_document();
    assert_eq!(keys(&document), ["base", "base_tree", "head", "head_tree", "outcome", "packages", "pr", "reason", "schema_version"]);
    assert_eq!(
        document,
        json!({
            "schema_version": 1, "head": world.repo.id("P").0, "outcome": "verified", "reason": "verified", "pr": PR,
            "base": world.repo.id("H").0, "base_tree": world.repo.tree("H"), "head_tree": world.repo.tree("P"),
            "packages": ["alpha", "beta"],
        })
    );
    assert!(result.warning.is_none());
    assert!(world.waits.seconds().is_empty());
    assert!(world.fetches.0.lock().unwrap().is_empty(), "a present head is not fetched");
    let writes = world.store.calls().iter().filter(|(op, _)| !matches!(op, Op::Get | Op::Head | Op::List)).count();
    assert_eq!(writes, 1, "only the fixture's own record write; the comparison reads");
}

#[test]
fn comparison_retries_a_missing_record_at_2_4_and_8_seconds() {
    let world = world();
    world.serve(world.open_pull("P"));

    let result = world.pull_request("P");

    assert_eq!(outcome(&result), failed(ComparisonReason::RecordMissing));
    assert_eq!(world.waits.seconds(), [2, 4, 8]);
    assert_eq!(world.store.count(Op::Get), 4);
    let document = result.to_document();
    assert_eq!(keys(&document), ["head", "outcome", "pr", "reason", "schema_version"]);
    assert_eq!(document["head"], world.repo.id("P").0);
}

#[test]
fn comparison_reads_a_record_that_appears_on_the_second_read() {
    let world = world();
    world.serve(world.open_pull("P"));
    let key = world.proposal_key();
    let bytes = world.proposal().to_canonical().expect("canonical");
    let mut reads = 0;
    world.store.hook(Op::Get, &key.clone(), 2, move |objects| {
        reads += 1;
        if reads == 2 {
            objects.insert(&key, bytes.clone().into_bytes());
        }
        None
    });

    let result = world.pull_request("P");

    assert_eq!(outcome(&result), (ComparisonOutcome::Verified, ComparisonReason::Verified, Some(PR)));
    assert_eq!(world.waits.seconds(), [2]);
}

#[test]
fn comparison_is_ordinary_unless_the_exact_app_account_authored_it() {
    for change in [
        (|pull: &mut ReleasePull| pull.author.id = BOT_ID + 1) as fn(&mut ReleasePull),
        |pull| pull.author.kind = "User".to_owned(),
        |pull| pull.author.login = "someone".to_owned(),
    ] {
        let world = world();
        world.record();
        let mut pull = world.open_pull("P");
        change(&mut pull);
        world.serve(pull);

        let result = world.pull_request("P");

        assert_eq!(outcome(&result), (ComparisonOutcome::Ordinary, ComparisonReason::OrdinaryChange, None));
        assert_eq!(keys(&result.to_document()), ["head", "outcome", "reason", "schema_version"]);
        assert_eq!(world.store.count(Op::Get), 0, "an ordinary change reads no record");
    }
}

#[test]
fn comparison_refuses_a_retargeted_base_or_foreign_repository() {
    refuses_an_association_change(|pull| pull.base_ref = "release".to_owned());
}

// Each association change builds its own world, so each is its own test.
#[test]
fn comparison_refuses_a_foreign_base_repository() {
    refuses_an_association_change(|pull| pull.base_repository_id = 1);
}

#[test]
fn comparison_refuses_a_foreign_head_repository() {
    refuses_an_association_change(|pull| pull.facts.head_repository_id = 1);
}

#[test]
fn comparison_refuses_an_unknown_head_repository() {
    refuses_an_association_change(|pull| pull.facts.head_repository_id = 0);
}

fn refuses_an_association_change(change: fn(&mut ReleasePull)) {
    let world = world();
    world.record();
    let mut pull = world.open_pull("P");
    change(&mut pull);
    world.serve(pull);
    assert_eq!(outcome(&world.pull_request("P")), failed(ComparisonReason::AssociationMismatch));
}

#[test]
fn comparison_refuses_a_stale_base() {
    // Main has moved past H.
    let world = world();
    world.record();
    world.serve(world.open_pull("P"));
    world.hub.with(|state| state.main = Some(world.repo.id("H2")));
    assert_eq!(outcome(&world.pull_request("P")), failed(ComparisonReason::StaleBase));

    // The pull request's own base is not H.
    let world = self::world();
    world.record();
    let mut pull = world.open_pull("P");
    pull.base_sha = world.repo.id("H2");
    world.serve(pull);
    assert_eq!(outcome(&world.pull_request("P")), failed(ComparisonReason::StaleBase));

    // The head was rebuilt off another base.
    let world = self::world();
    world.record();
    world.serve(world.open_pull("X"));
    assert_eq!(outcome(&world.pull_request("X")), failed(ComparisonReason::StaleBase));
}

#[test]
fn comparison_refuses_a_force_pushed_or_closed_head() {
    let world = world();
    world.record();
    world.serve(world.open_pull("Q2"));
    assert_eq!(outcome(&world.pull_request("P")), failed(ComparisonReason::AssociationMismatch), "event head is not live");

    let world = self::world();
    world.record();
    let mut pull = world.open_pull("P");
    pull.state = "closed".to_owned();
    world.serve(pull);
    assert_eq!(outcome(&world.pull_request("P")), failed(ComparisonReason::AssociationMismatch));
}

#[test]
fn comparison_refuses_a_record_of_another_account_branch_or_base_tree() {
    let world = world();
    let tree = world.repo.tree("P");
    for proposal in [
        ReleaseProposal { bot_id: BOT_ID + 1, ..world.proposal() },
        ReleaseProposal { branch: format!("release-plz-{}-1234-2", world.repo.id("H").0), ..world.proposal() },
        ReleaseProposal { base_tree: tree.clone(), ..world.proposal() },
    ] {
        world.store.insert(&world.proposal_key(), proposal.to_canonical().expect("canonical").into_bytes());
        world.serve(world.open_pull("P"));
        assert_eq!(outcome(&world.pull_request("P")), failed(ComparisonReason::AssociationMismatch), "{proposal:?}");
    }
}

#[test]
fn comparison_classifies_a_malformed_or_foreign_record_as_invalid() {
    let world = world();
    world.serve(world.open_pull("P"));
    for stored in [
        b"{\"kind\":\"release-proposal\"}".to_vec(),
        ReleaseProposal { repository_id: 1, ..world.proposal() }.to_canonical().expect("canonical").into_bytes(),
    ] {
        world.store.insert(&world.proposal_key(), stored);
        let result = world.pull_request("P");
        assert_eq!(outcome(&result), failed(ComparisonReason::RecordInvalid));
        assert!(result.warning.is_some());
    }
    assert!(world.waits.seconds().is_empty(), "an invalid record is not retried");
}

#[test]
fn comparison_storage_unavailable_is_comparison_unavailable() {
    let world = world();
    world.record();
    world.serve(world.open_pull("P"));
    world.store.hook(Op::Get, &world.proposal_key(), 1, |_| Some(Fault::Fail(EvidenceError::Unavailable("outage".into()))));
    let result = world.pull_request("P");
    assert_eq!(outcome(&result), failed(ComparisonReason::ComparisonUnavailable));
    assert!(world.waits.seconds().is_empty(), "an outage is neither missing nor retried");
    assert_eq!(keys(&result.to_document()), ["head", "outcome", "pr", "reason", "schema_version"]);

    let unconfigured = EvidenceError::InvalidInput("no evidence store is configured".into());
    let services = ComparisonServices {
        context: &world.context,
        store: Err(&unconfigured),
        git: &world.git,
        forge: &world.hub,
        fetch: &world.fetches,
        pause: &world.waits,
    };
    let result = ready(compare(&services, &world.request(ComparisonEvent::PullRequest, &world.repo.id("P"))));
    assert_eq!(outcome(&result), failed(ComparisonReason::ComparisonUnavailable));
    assert!(result.warning.unwrap().contains("no evidence store"));
}

#[test]
fn comparison_without_a_bot_login_asks_nothing() {
    let world = world();
    for login in [None, Some("  ".to_owned())] {
        let request = ComparisonRequest { bot_login: login, ..world.request(ComparisonEvent::PullRequest, &world.repo.id("P")) };
        assert_eq!(outcome(&world.compare_request(&request)), failed(ComparisonReason::ComparisonUnavailable));
    }
    assert!(world.hub.calls().is_empty());
    assert!(world.store.calls().is_empty());
}

#[test]
fn comparison_of_an_unknown_bot_account_is_comparison_unavailable() {
    let world = world();
    world.hub.with(|state| state.users.clear());
    assert_eq!(outcome(&world.pull_request("P")), failed(ComparisonReason::ComparisonUnavailable), "unknown bot");
}

#[test]
fn comparison_of_an_absent_pull_request_is_comparison_unavailable() {
    let world = world();
    assert_eq!(outcome(&world.pull_request("P")), failed(ComparisonReason::ComparisonUnavailable), "absent pull request");
}

// --- Push events -----------------------------------------------------------

#[test]
fn comparison_verifies_a_squash_landing() {
    let world = world();
    world.record();
    world.landed("P", "S", "S");

    let result = world.push("S");

    assert_eq!(outcome(&result), (ComparisonOutcome::Verified, ComparisonReason::Verified, Some(PR)));
    assert_eq!(result.head_tree.as_ref().map(|tree| tree.0.clone()), Some(world.repo.tree("S")));
    assert_eq!(result.base, Some(world.repo.id("H")));
    assert!(world.waits.seconds().is_empty());
}

#[test]
fn comparison_verifies_a_merge_landing() {
    let world = world();
    world.record();
    world.landed("P", "G", "G");
    assert_eq!(outcome(&world.push("G")), (ComparisonOutcome::Verified, ComparisonReason::Verified, Some(PR)));
}

#[test]
fn comparison_verifies_a_linear_rebase_tree_for_tree() {
    let world = world();
    world.record();
    world.landed("Q2", "L2", "L2");
    assert_eq!(outcome(&world.push("L2")), (ComparisonOutcome::Verified, ComparisonReason::Verified, Some(PR)));
}

#[test]
fn comparison_refuses_a_rebase_with_a_mismatched_intermediate_tree() {
    let world = world();
    world.record();
    world.landed("Q2", "M2", "M2");
    assert_eq!(world.repo.tree("M2"), world.repo.tree("Q2"), "the final trees agree");
    assert_eq!(outcome(&world.push("M2")), failed(ComparisonReason::TreeMismatch));
}

#[test]
fn comparison_refuses_an_accepted_tree_that_differs_from_the_draft() {
    let world = world();
    world.record();
    world.landed("P", "W", "W");
    assert_eq!(outcome(&world.push("W")), failed(ComparisonReason::TreeMismatch));
}

#[test]
fn comparison_never_lets_a_later_tip_inherit_the_landing() {
    // T is admitted after S; GitHub associates the draft with T as well, but
    // the draft landed as S, so T is not its landing.
    let world = world();
    world.record();
    world.landed("P", "S", "T");
    world.hub.with(|state| {
        state.associated.insert(world.repo.id("T").0, vec![AssociatedPull { number: PR, author_login: BOT.to_owned() }]);
    });
    assert_eq!(outcome(&world.push("T")), failed(ComparisonReason::AssociationMismatch));
    assert_eq!(outcome(&world.push("S")), (ComparisonOutcome::Verified, ComparisonReason::Verified, Some(PR)), "S stays on the chain");

    // N carries the draft's tree but main never admitted it.
    let world = self::world();
    world.record();
    world.landed("P", "N", "S");
    assert_eq!(outcome(&world.push("N")), failed(ComparisonReason::StaleBase));

}

#[test]
fn comparison_push_without_an_app_pull_request_is_ordinary() {
    let world = world();
    world.hub.with(|state| {
        state.associated.insert(world.repo.id("S").0, vec![AssociatedPull { number: 9, author_login: "ken".to_owned() }]);
    });
    let result = world.push("S");
    assert_eq!(outcome(&result), (ComparisonOutcome::Ordinary, ComparisonReason::OrdinaryChange, None));
    assert_eq!(world.hub.calls(), ["user release-app[bot]".to_owned(), format!("commit {}", world.repo.id("S").0)]);
}

#[test]
fn comparison_push_needs_exactly_one_landed_app_pull_request() {
    let world = world();
    world.record();
    world.landed("P", "S", "S");
    let mut twin = world.open_pull("P");
    twin.facts.number = PR + 1;
    twin.facts.merge_commit = Some(world.repo.id("S"));
    world.serve(twin);
    world.hub.with(|state| {
        state.associated.get_mut(&world.repo.id("S").0).unwrap().push(AssociatedPull { number: PR + 1, author_login: BOT.to_owned() });
    });
    let result = world.push("S");
    assert_eq!((result.outcome, result.reason, result.pr), (ComparisonOutcome::Unavailable, ComparisonReason::AssociationMismatch, None));
}

#[test]
fn comparison_push_never_retries_a_missing_record() {
    let world = world();
    world.landed("P", "S", "S");
    assert_eq!(outcome(&world.push("S")), failed(ComparisonReason::RecordMissing));
    assert!(world.waits.seconds().is_empty());
}

#[test]
fn comparison_push_fetches_an_absent_pull_request_head() {
    let world = world();
    world.record();
    world.landed("P", "S", "S");
    let mut pull = world.open_pull("P");
    pull.state = "closed".to_owned();
    pull.facts.merge_commit = Some(world.repo.id("S"));
    pull.facts.head_sha = ObjectId("9".repeat(40));
    world.serve(pull);
    assert_eq!(outcome(&world.push("S")), failed(ComparisonReason::ComparisonUnavailable));
    assert_eq!(*world.fetches.0.lock().unwrap(), [PR]);
}

#[test]
fn comparison_git_fetch_makes_the_pull_request_head_readable() {
    // The candidate holds main only; its origin also holds refs/pull/7/head.
    let world = world_over(Repository::private());
    run_git(&world.repo.path, &["update-ref", &format!("refs/pull/{PR}/head"), &world.repo.id("P").0]);
    let candidate = world.repo.path.parent().expect("temp dir").join("candidate");
    std::fs::create_dir(&candidate).expect("candidate dir");
    run_git(&candidate, &["init", "-q"]);
    run_git(&candidate, &["remote", "add", "origin", &world.repo.path.display().to_string()]);
    run_git(&candidate, &["fetch", "-q", "--no-tags", "origin", "refs/heads/S:refs/heads/main"]);
    let objects = GixObjects::open(&candidate).expect("open candidate");
    let head = world.repo.id("P");
    assert_eq!(ready(evidence_client::GitObjects::commit_tree(&objects, &head)).expect("read"), None);

    ready(GitFetch { repo: candidate.clone() }.fetch(PR)).expect("fetch");

    let tree = ready(evidence_client::GitObjects::commit_tree(&objects, &head)).expect("read");
    assert_eq!(tree.map(|tree| tree.0), Some(world.repo.tree("P")), "an open reader sees the fetched objects");
    assert!(matches!(ready(GitFetch { repo: candidate }.fetch(PR + 1)), Err(EvidenceError::Unavailable(_))));
}

#[test]
fn comparison_store_reads_stay_under_the_proposal_key() {
    let world = world();
    world.record();
    world.landed("P", "S", "S");
    let before = world.store.calls().len();
    world.push("S");
    let calls = world.store.calls()[before..].to_vec();
    assert_eq!(calls, [(Op::Get, world.proposal_key())]);
}
