//! Integration replay of mixed attempts of one scoped `main` request.
//!
//! Each scenario under `scripts/ci/fixtures/run-records/replay/` (see its
//! README) is the GitHub record of run 900: every attempt's run facts and
//! exact-attempt jobs, and every artifact each attempt uploaded, written by
//! the real CI writers. Every completed attempt is replayed in order, as
//! `evidence-ingest.yml` does: ingestion (`collect_run`, then
//! `publish_collected` into the conditional memory store), then
//! `validate_attempt` and `certify_attempt`, and the anchors actually
//! written are compared, environment by environment, with the expected
//! table. The producers' observation, JUnit, and completion artifacts are
//! emitted here by the Rust emitter (`hosted::build_envelope`) from each
//! uploaded L1 status, because their bytes are fixed by the plan and the
//! producer's attempt alone and the Python record never reads them.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use async_trait::async_trait;
use evidence_client::anchors::{AttemptReport, BuildStatus, EnvironmentPolicy, OutcomeKind, SliceProof};
use evidence_client::contracts::{AnchorEnvelope, Document};
use evidence_client::git_inputs::{GitObjects, ObjectId, RawTreeEntry};
use evidence_client::hosted::{EmitRequest, RunContext, WORKFLOW_PATH, build_envelope, collect_run, publish_collected};
use evidence_client::pending::{BundleStatus, PendingStore};
use evidence_client::run_records::{Admission, ArtifactBinding};
use evidence_client::qualification::Plan;
use evidence_client::{CellKey, CellState, EvidenceClient, EvidenceError, RepositoryContext, Scope, Services, VerificationRequest};
use serde_json::{Value, json};

use crate::certify_attempt::{FixedClock, NoForge, publish_at};
use crate::common::memory::{Fault, MemoryStore, Op};
use crate::common::ready;
use crate::common::stub_forge::{StubForge, lossless};

const RUN: u64 = 900;
/// The environment table's order; every environment plans pushes.
const ENVIRONMENTS: [&str; 4] = ["ubuntu-latest", "windows-latest", "macos-latest", "wsl2-ubuntu"];
const WINDOWS: &str = "windows-latest";
const WSL2: &str = "wsl2-ubuntu";
const PASSING: &str = "<testsuites><testsuite name=\"t\" tests=\"2\" failures=\"0\" errors=\"0\" skipped=\"0\"><testcase classname=\"t\" name=\"one\"/><testcase classname=\"t\" name=\"two\"/></testsuite></testsuites>";
const FAILING: &str = "<testsuites><testsuite name=\"t\" tests=\"2\" failures=\"1\" errors=\"0\" skipped=\"0\"><testcase classname=\"t\" name=\"one\"/><testcase classname=\"t\" name=\"two\"><failure message=\"broken\"/></testcase></testsuite></testsuites>";
const EXPECTED: &str = "{\"schema_version\":2,\"target\":\"x86_64-unknown-linux-gnu\",\"nextest_version\":\"0.9.100\",\"packages\":{}}";

fn context() -> RepositoryContext {
    RepositoryContext::rusty_biscuit()
}

fn read_json(path: &Path) -> Value {
    serde_json::from_slice(&std::fs::read(path).unwrap_or_else(|error| panic!("{}: {error}", path.display())))
        .unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

// --- the fixture -----------------------------------------------------------------

/// An artifact's name and its members' exact bytes.
type Upload = (String, BTreeMap<String, Vec<u8>>);

struct Attempt {
    run: Value,
    jobs: Vec<Value>,
    uploads: Vec<Upload>,
    /// `main`'s tip when the attempt completed and was ingested.
    tip: String,
}

/// One scenario directory: `main`'s history and each attempt.
struct Fixture {
    commits: BTreeMap<String, (String, Vec<String>)>,
    attempts: Vec<Attempt>,
}

impl Fixture {
    fn load(root: &Path) -> Self {
        let history = read_json(&root.join("history.json"));
        let commits = history["commits"]
            .as_array()
            .expect("commits")
            .iter()
            .map(|commit| {
                let parents = commit["parents"].as_array().expect("parents").iter().map(|p| p.as_str().expect("sha").to_owned());
                (commit["sha"].as_str().expect("sha").to_owned(), (commit["tree"].as_str().expect("tree").to_owned(), parents.collect()))
            })
            .collect();
        let mut attempts = Vec::new();
        for number in 1.. {
            let run = root.join("github").join(format!("run-attempt-{number}.json"));
            if !run.is_file() {
                break;
            }
            let pages = read_json(&root.join("github").join(format!("jobs-attempt-{number}.json")));
            let jobs = pages.as_array().expect("pages").iter().flat_map(|page| page["jobs"].as_array().expect("jobs").clone()).collect();
            let tip = history["main_tip_after_attempt"][number.to_string()].as_str().expect("a tip per attempt").to_owned();
            attempts.push(Attempt { run: read_json(&run), jobs, uploads: uploads(&root.join("uploads").join(format!("attempt-{number}"))), tip });
        }
        Self { commits, attempts }
    }

    fn uploads_through(&self, attempt: usize) -> impl Iterator<Item = (u64, &Upload)> {
        self.attempts[..attempt].iter().zip(1..).flat_map(|(facts, number)| facts.uploads.iter().map(move |upload| (number, upload)))
    }
}

/// `attempt-<k>/<artifact>/<member>`; an attempt that uploaded nothing has no directory.
fn uploads(directory: &Path) -> Vec<Upload> {
    let Ok(entries) = std::fs::read_dir(directory) else { return Vec::new() };
    let mut names: Vec<PathBuf> = entries.map(|entry| entry.expect("entry").path()).collect();
    names.sort();
    names
        .into_iter()
        .map(|artifact| {
            let mut members = BTreeMap::new();
            collect_members(&artifact, &artifact, &mut members);
            (artifact.file_name().expect("name").to_string_lossy().into_owned(), members)
        })
        .collect()
}

fn collect_members(root: &Path, directory: &Path, members: &mut BTreeMap<String, Vec<u8>>) {
    for entry in std::fs::read_dir(directory).expect("artifact") {
        let path = entry.expect("member").path();
        if path.is_dir() {
            collect_members(root, &path, members);
        } else {
            let name = path.strip_prefix(root).expect("inside").to_string_lossy().replace('\\', "/");
            members.insert(name, std::fs::read(&path).expect("bytes"));
        }
    }
}

/// `main`'s history: the fixture's commits, each tree empty.
struct History(BTreeMap<String, (String, Vec<String>)>);

#[async_trait]
impl GitObjects for History {
    async fn commit_tree(&self, commit: &ObjectId) -> Result<Option<ObjectId>, EvidenceError> {
        Ok(self.0.get(&commit.0).map(|(tree, _)| ObjectId(tree.clone())))
    }
    async fn tree(&self, tree: &ObjectId) -> Result<Option<Vec<RawTreeEntry>>, EvidenceError> {
        Ok(self.0.values().any(|(known, _)| *known == tree.0).then(Vec::new))
    }
    async fn blob(&self, _: &ObjectId) -> Result<Option<Vec<u8>>, EvidenceError> {
        Ok(None)
    }
    async fn is_ancestor(&self, ancestor: &ObjectId, descendant: &ObjectId) -> Result<Option<bool>, EvidenceError> {
        if !self.0.contains_key(&ancestor.0) || !self.0.contains_key(&descendant.0) {
            return Ok(None);
        }
        let mut pending = vec![descendant.0.clone()];
        while let Some(commit) = pending.pop() {
            if commit == ancestor.0 {
                return Ok(Some(true));
            }
            pending.extend(self.0.get(&commit).map(|(_, parents)| parents.clone()).unwrap_or_default());
        }
        Ok(Some(false))
    }
}

// --- the producers' observation artifacts ------------------------------------------

/// The observation, JUnit, and completion artifacts the producer of an
/// uploaded L1 `status-*` writes in `attempt`, emitted by `hosted emit`.
fn producer_outputs(plan: &[u8], head: &str, git: &History, attempt: u64, status: &Value) -> Vec<Upload> {
    let (package, environment) = (status["package"].as_str().expect("package"), status["environment"].as_str().expect("environment"));
    let passed = status["result"] == "success";
    let report = if passed { PASSING } else { FAILING };
    let xml = format!("L1/{package}.xml");
    let temp = tempfile::tempdir().expect("stage");
    let stage = temp.path().join("stage");
    std::fs::create_dir_all(stage.join("L1")).expect("stage");
    std::fs::write(stage.join(&xml), report).expect("report");
    std::fs::write(stage.join("expected-L1.json"), EXPECTED).expect("listing");
    let record = json!({
        "tier": "L1", "package": package, "xml": xml, "exit_code": if passed { 0 } else { 100 },
        "environment": environment, "duration_s": 3, "report_present": true,
    });
    std::fs::write(stage.join("manifest.jsonl"), format!("{record}\n")).expect("manifest");
    let completion = serde_json::to_vec_pretty(&json!({
        "schema_version": 1, "package": package, "environment": environment, "gate": "L1", "complete": true,
        "head": head, "run": RUN.to_string(), "attempt": attempt, "reports": [xml], "nextest_version": "0.9.100",
    }))
    .expect("completion");
    let completion_path = temp.path().join("completion.json");
    std::fs::write(&completion_path, &completion).expect("completion");
    let run = RunContext { run_id: RUN.to_string(), attempt, workflow: WORKFLOW_PATH.to_owned(), host_os: "Linux".to_owned(), host_kernel: "Linux 6".to_owned() };
    let cell = format!("{package}/{environment}/L1");
    let request = EmitRequest {
        plan,
        cell: &cell,
        stage: &stage,
        completion: passed.then_some(completion_path.as_path()),
        status: None,
        gate_outcome: if passed { "success" } else { "failure" },
        run: &run,
        checkout: &ObjectId(head.to_owned()),
    };
    let envelope = ready(build_envelope(&request, git)).unwrap_or_else(|error| panic!("{cell}: {error}"));
    let members = |pairs: &[(&str, &[u8])]| pairs.iter().map(|(name, bytes)| ((*name).to_owned(), bytes.to_vec())).collect();
    let mut outputs = vec![
        (format!("observation-{package}-L1-{environment}"), members(&[("observation.json", &envelope)])),
        (format!("junit-{package}-L1-{environment}"), members(&[(&xml, report.as_bytes()), ("expected-L1.json", EXPECTED.as_bytes())])),
    ];
    if passed {
        outputs.push((format!("completion-{package}-L1-{environment}"), members(&[("completion.json", &completion)])));
    }
    outputs
}

/// The completion record a passing lint producer uploads in `attempt`.
fn lint_completion(head: &str, attempt: u64, status: &Value) -> Option<Upload> {
    let (package, environment) = (status["package"].as_str().expect("package"), status["environment"].as_str().expect("environment"));
    let record = serde_json::to_vec_pretty(&json!({
        "schema_version": 1, "package": package, "environment": environment, "gate": "lint", "complete": true,
        "head": head, "run": RUN.to_string(), "attempt": attempt, "reports": [],
    }))
    .expect("completion");
    (status["result"] == "success")
        .then(|| (format!("completion-{package}-lint-{environment}"), BTreeMap::from([("completion.json".to_owned(), record)])))
}

// --- the replay ------------------------------------------------------------------

/// What one attempt's ingestion and certification did.
struct Replayed {
    /// Every rejection `collect_run` reported.
    rejected: Vec<String>,
    /// Observations published, per environment.
    published: BTreeMap<String, usize>,
    /// The IDs of the observations published, per environment.
    published_ids: BTreeMap<String, Vec<String>>,
    /// `Ok` with the certification report, or the global refusal.
    certified: Result<AttemptReport, String>,
    /// Anchor PUTs this attempt made, in order.
    anchor_writes: Vec<String>,
    /// After the attempt: environment to `(head, certifying attempt)`.
    anchors: BTreeMap<String, (String, u64)>,
}

struct Replay {
    fixture: Fixture,
    store: Arc<MemoryStore>,
    client: EvidenceClient,
    git: Arc<History>,
    plan: Vec<u8>,
    head: String,
}

impl Replay {
    /// The scenario at `root`, with the hook's durable passes of the plan's
    /// reused cells already on `main` (the evidence the plan reused).
    fn new(root: &Path) -> Self {
        let fixture = Fixture::load(root);
        let (_, plan_members) = fixture.attempts[0].uploads.iter().find(|(name, _)| name == "ci-resolved-plan-1").expect("attempt 1's plan");
        let plan = plan_members["resolved-plan.json"].clone();
        let plan_value: Value = serde_json::from_slice(&plan).expect("plan");
        let head = plan_value["head"].as_str().expect("head").to_owned();
        let store = Arc::new(MemoryStore::new());
        let git = Arc::new(History(fixture.commits.clone()));
        let tree = fixture.commits[&head].0.clone();
        for cell in plan_value["cells"].as_array().expect("cells").iter().filter(|cell| cell["state"] == "reused") {
            let (package, environment) = (cell["package"].as_str().expect("package"), cell["environment"].as_str().expect("environment"));
            publish_at(&store, &Scope::Main, (&head, &tree), environment, package, "L1", &[("pass", "hook-1")]);
        }
        let services = Services {
            store: store.clone(),
            git: git.clone(),
            forge: Arc::new(NoForge),
            clock: Arc::new(FixedClock),
            local: Arc::new(NoForge),
        };
        Self { fixture, store, client: EvidenceClient::new(context(), services), git, plan, head }
    }

    /// GitHub as it stood when `attempt` (from 1) completed: its run facts
    /// and every earlier one, each attempt's jobs, `main`'s tip then, and
    /// every artifact uploaded so far, a repeated name listed once per upload.
    fn forge(&self, attempt: usize) -> StubForge {
        let facts = &self.fixture.attempts[..attempt];
        let mut forge = StubForge::new(facts[0].run.clone()).tip(&facts[attempt - 1].tip);
        for (number, facts) in (1..).zip(facts) {
            forge = forge.attempt(facts.run.clone()).jobs(number, facts.jobs.clone());
        }
        for (commit, (tree, _)) in &self.fixture.commits {
            forge = forge.tree(commit, tree);
        }
        for (number, (name, members)) in self.fixture.uploads_through(attempt) {
            let mut listed = vec![(name.clone(), members.clone())];
            if name.starts_with("status-") {
                let status: Value = serde_json::from_slice(&members["status.json"]).expect("status");
                if status["job"] == "lint" {
                    listed.extend(lint_completion(&self.head, number, &status));
                } else {
                    listed.extend(producer_outputs(&self.plan, &self.head, &self.git, number, &status));
                }
            }
            for (name, members) in listed {
                let members: Vec<(&str, &[u8])> = members.iter().map(|(name, bytes)| (name.as_str(), bytes.as_slice())).collect();
                forge = forge.artifact(&name, &members);
            }
        }
        forge
    }

    fn anchors(&self) -> BTreeMap<String, (String, u64)> {
        ENVIRONMENTS
            .iter()
            .filter_map(|environment| {
                let envelope = AnchorEnvelope::load(&self.store.bytes(&format!("rb/anchors/{environment}.json"))?).expect("a valid anchor");
                let attempt = envelope.certification().expect("its certification").attempt;
                Some(((*environment).to_owned(), (envelope.head, attempt)))
            })
            .collect()
    }

    /// Ingests, validates, and certifies `attempt` (from 1).
    fn attempt(&self, attempt: usize) -> Replayed {
        let forge = self.forge(attempt);
        let number = attempt as u64;
        let git = self.git.as_ref();
        let collected = ready(collect_run(&forge, &context(), git, RUN, Some(number)))
            .unwrap_or_else(|failure| panic!("attempt {attempt} is not importable: {failure:?}"));
        let temp = tempfile::tempdir().expect("evidence dir");
        // Staging durability is the pending tests' subject; flushed, it took most of an attempt's time on macOS.
        let pending = PendingStore::open_unflushed(&temp.path().join("evidence"), &context()).expect("pending");
        let mut published = BTreeMap::new();
        let mut published_ids = BTreeMap::new();
        for outcome in ready(publish_collected(&collected, &self.client, git, &pending, &temp.path().join("scratch"))) {
            let result = outcome.result.unwrap_or_else(|error| panic!("{}: {error}", outcome.environment));
            assert_eq!(result.status, BundleStatus::Published, "{}", outcome.environment);
            published.insert(outcome.environment.clone(), outcome.observation_ids.len());
            published_ids.insert(outcome.environment, outcome.observation_ids);
        }
        let calls = self.store.calls().len();
        let certified = ready(self.client.validate_attempt(&forge, RUN, number)).map_err(|refusal| refusal.reason().to_owned()).map(|validated| {
            let table: Vec<EnvironmentPolicy> = ENVIRONMENTS.iter().map(|name| EnvironmentPolicy::new(name, &["push"])).collect();
            ready(self.client.certify_attempt(&forge, &validated, &table))
        });
        let anchor_writes = self.store.calls()[calls..]
            .iter()
            .filter(|(op, key)| matches!(op, Op::PutCreate | Op::PutMatch) && key.starts_with("rb/anchors/"))
            .map(|(_, key)| key.clone())
            .collect();
        Replayed { rejected: collected.rejected, published, published_ids, certified, anchor_writes, anchors: self.anchors() }
    }
}

fn report(replayed: &Replayed) -> &AttemptReport {
    replayed.certified.as_ref().unwrap_or_else(|refusal| panic!("refused: {refusal}"))
}

fn outcomes(replayed: &Replayed) -> Vec<(&str, OutcomeKind)> {
    report(replayed).environments.iter().map(|outcome| (outcome.environment.as_str(), outcome.outcome)).collect()
}

fn reasons(replayed: &Replayed, environment: &str) -> String {
    let outcome = report(replayed).environments.iter().find(|outcome| outcome.environment == environment).expect("an outcome");
    outcome.reasons.join(" | ")
}

/// `environment → (head, certifying attempt)` for `heads`.
fn anchored(heads: &[(&str, &str, u64)]) -> BTreeMap<String, (String, u64)> {
    heads.iter().map(|(environment, head, attempt)| ((*environment).to_owned(), ((*head).to_owned(), *attempt))).collect()
}

fn anchor_keys(environments: &[&str]) -> Vec<String> {
    environments.iter().map(|environment| format!("rb/anchors/{environment}.json")).collect()
}

/// Both run-record schemas every attempt-bound artifact carries, read by
/// the Rust readers: `ci_admission` v1, `ci_artifact_binding` v1, and the
/// slice and build status members a binding covers.
fn assert_artifact_schemas(fixture: &Fixture) {
    for (attempt, (name, members)) in fixture.uploads_through(fixture.attempts.len()) {
        let source = format!("attempt-{attempt}/{name}");
        if let Some(bytes) = members.get("admission.json") {
            let admission = Admission::parse(bytes, &source).unwrap_or_else(|error| panic!("{error}"));
            assert_eq!(admission.attempt, attempt, "{source}");
        }
        if let Some(bytes) = members.get("binding.json") {
            let binding = ArtifactBinding::parse(bytes, &source).unwrap_or_else(|error| panic!("{error}"));
            assert_eq!(binding.source_attempt, attempt, "{source}");
            binding.check_members(members, &source).unwrap_or_else(|error| panic!("{error}"));
        }
        if let Some(bytes) = members.get("coverage-proof.json") {
            SliceProof::parse(bytes, &source).unwrap_or_else(|error| panic!("{error}"));
        }
        if let Some(bytes) = members.get("build-status.json") {
            BuildStatus::parse(bytes, &source).unwrap_or_else(|error| panic!("{error}"));
        }
    }
}

// --- the scenarios ----------------------------------------------------------------

#[test]
fn a_delayed_admission_advances_every_environment_at_the_admitted_head_never_the_trigger() {
    let root = biscuit_test_harness::manifest_dir!().join("../../scripts/ci/fixtures/run-records/replay/delayed-admission");
    let replay = Replay::new(&root);
    assert_artifact_schemas(&replay.fixture);
    let trigger = replay.fixture.attempts[0].run["head_sha"].as_str().expect("trigger").to_owned();
    assert_ne!(trigger, replay.head, "main moved while the request was queued");

    let first = replay.attempt(1);
    assert_eq!(first.rejected, Vec::<String>::new());
    assert_eq!(first.published.values().sum::<usize>(), 6, "every executed L1 observation is ingested");
    let report = report(&first);
    assert_eq!(report.admitted_head.as_deref(), Some(replay.head.as_str()));
    assert_eq!(outcomes(&first), ENVIRONMENTS.map(|environment| (environment, OutcomeKind::Created)));
    assert_eq!(first.anchors, anchored(&ENVIRONMENTS.map(|environment| (environment, replay.head.as_str(), 1))));
    assert!(first.anchors.values().all(|(head, _)| *head != trigger), "no anchor names the triggering head");
    assert_eq!(first.anchor_writes, anchor_keys(&ENVIRONMENTS));

    let forge = replay.forge(1);
    let validated = ready(replay.client.validate_attempt(&forge, RUN, 1)).expect("validated");
    let admission = &validated.admission.admission;
    assert_eq!((admission.triggering_head.as_str(), admission.admitted_head.as_str()), (trigger.as_str(), replay.head.as_str()));
}

#[test]
fn a_lost_runner_retry_at_the_current_head_advances_what_attempt_2_proved() {
    let root = biscuit_test_harness::manifest_dir!().join("../../scripts/ci/fixtures/run-records/replay/lost-runner-retry");
    let replay = Replay::new(&root);
    assert_artifact_schemas(&replay.fixture);
    let head = replay.head.as_str();

    let first = replay.attempt(1);
    assert_eq!(first.rejected, Vec::<String>::new());
    assert_eq!(
        outcomes(&first),
        [
            ("ubuntu-latest", OutcomeKind::Created),
            (WINDOWS, OutcomeKind::Blocked),
            ("macos-latest", OutcomeKind::Created),
            (WSL2, OutcomeKind::Created),
        ]
    );
    assert!(reasons(&first, WINDOWS).contains("alpha/L1: its producer status is unavailable"), "{}", reasons(&first, WINDOWS));
    assert_eq!(first.anchor_writes, anchor_keys(&["ubuntu-latest", "macos-latest", WSL2]));

    // The retry reran the admission job, so every job ran again in attempt 2
    // and re-uploaded its unsuffixed status and build-status names beside
    // attempt 1's: only the attempt-2 binding is read.
    let second = replay.attempt(2);
    assert_eq!(second.rejected, Vec::<String>::new(), "each repeated name is read from attempt 2's own upload");
    assert_eq!(
        second.published,
        BTreeMap::from([("ubuntu-latest".to_owned(), 2), (WINDOWS.to_owned(), 1), ("macos-latest".to_owned(), 2), (WSL2.to_owned(), 1)]),
    );
    assert_eq!(
        outcomes(&second),
        [
            ("ubuntu-latest", OutcomeKind::Unchanged),
            (WINDOWS, OutcomeKind::Created),
            ("macos-latest", OutcomeKind::Unchanged),
            (WSL2, OutcomeKind::Unchanged),
        ]
    );
    assert_eq!(second.published.get(WINDOWS), Some(&1), "the retried Windows observation is ingested");
    assert_eq!(second.anchor_writes, anchor_keys(&[WINDOWS]));
    assert_eq!(
        second.anchors,
        anchored(&[("ubuntu-latest", head, 1), (WINDOWS, head, 2), ("macos-latest", head, 1), (WSL2, head, 1)])
    );
    let forge = replay.forge(2);
    let validated = ready(replay.client.validate_attempt(&forge, RUN, 2)).expect("validated");
    assert_eq!(validated.admission.admission.attempt, 2, "attempt 2 is certified on its own admission");
}

/// Attempt 1 of `lost-runner-retry` as if the Windows `alpha` L1 producer
/// had kept its runner and failed: its status is attempt 2's with result
/// `failure`, bound to attempt 1's job, so the replay emits a failing
/// observation and report under the same unsuffixed names attempt 2 reuses.
fn failed_then_retried(replay: &mut Replay) {
    let name = "status-alpha-L1-windows-latest";
    let (_, members) = replay.fixture.attempts[1].uploads.iter().find(|(upload, _)| upload == name).expect("attempt 2's status").clone();
    let mut status: Value = serde_json::from_slice(&members["status.json"]).expect("status");
    status["result"] = json!("failure");
    let status = serde_json::to_vec(&status).expect("status");
    let mut binding: Value = serde_json::from_slice(&members["binding.json"]).expect("binding");
    let job = replay.fixture.attempts[0].jobs.iter().find(|job| job["name"].as_str().is_some_and(|job| job.contains("alpha, L1, windows-latest"))).expect("attempt 1's job");
    binding["source_attempt"] = json!(1);
    binding["producer_job_id"] = job["id"].clone();
    binding["members"]["status.json"] = json!(biscuit_hash::sha256_hash_bytes(&status));
    let binding = serde_json::to_vec(&binding).expect("binding");
    let upload = (name.to_owned(), BTreeMap::from([("status.json".to_owned(), status), ("binding.json".to_owned(), binding)]));
    replay.fixture.attempts[0].uploads.push(upload);
}

#[test]
fn a_failed_producer_rerun_certifies_the_later_attempts_pass_and_keeps_the_earlier_failure() {
    let root = biscuit_test_harness::manifest_dir!().join("../../scripts/ci/fixtures/run-records/replay/lost-runner-retry");
    let mut replay = Replay::new(&root);
    failed_then_retried(&mut replay);
    assert_artifact_schemas(&replay.fixture);
    let head = replay.head.as_str().to_owned();

    let first = replay.attempt(1);
    assert_eq!(first.rejected, Vec::<String>::new());
    assert_eq!(first.published.get(WINDOWS), Some(&1), "attempt 1's failing Windows observation is ingested");
    assert_eq!(outcomes(&first)[1], (WINDOWS, OutcomeKind::Blocked));
    assert_eq!(first.anchor_writes, anchor_keys(&["ubuntu-latest", "macos-latest", WSL2]));
    let failed = first.published_ids[WINDOWS].clone();

    // Every producer ran again in attempt 2 and uploaded its observation,
    // report, completion, and status under the names attempt 1 used.
    let second = replay.attempt(2);
    assert_eq!(second.rejected, Vec::<String>::new(), "no upload of attempt 2 is refused for sharing attempt 1's name");
    assert_eq!(
        second.published,
        BTreeMap::from([("ubuntu-latest".to_owned(), 2), (WINDOWS.to_owned(), 1), ("macos-latest".to_owned(), 2), (WSL2.to_owned(), 1)]),
        "every observation attempt 2 executed is ingested"
    );
    assert_ne!(second.published_ids[WINDOWS], failed, "attempt 2 ingests its own observation, not attempt 1's");
    // Attempt 2 is a later attempt of the same run and cell, so its pass
    // supersedes attempt 1's failure and Windows certifies on attempt 2.
    assert_eq!(
        outcomes(&second),
        [
            ("ubuntu-latest", OutcomeKind::Unchanged),
            (WINDOWS, OutcomeKind::Created),
            ("macos-latest", OutcomeKind::Unchanged),
            (WSL2, OutcomeKind::Unchanged),
        ]
    );
    assert_eq!(second.anchor_writes, anchor_keys(&[WINDOWS]));
    assert_eq!(
        second.anchors,
        anchored(&[("ubuntu-latest", &head, 1), (WINDOWS, &head, 2), ("macos-latest", &head, 1), (WSL2, &head, 1)])
    );
    let stored: Vec<_> = replay.store.keys().iter().filter_map(|key| replay.store.bytes(key)).collect();
    assert!(
        failed.iter().all(|id| stored.iter().any(|bytes| bytes.windows(id.len()).any(|window| window == id.as_bytes()))),
        "attempt 1's failing observation is still stored, not overwritten: {failed:?}"
    );

    // Re-reading attempt 1 after attempt 2 uploaded `ci-resolved-plan-2` and
    // its repeated names still selects attempt 1's own uploads.
    let forge = replay.forge(2);
    let again = ready(collect_run(&forge, &context(), replay.git.as_ref(), RUN, Some(1))).expect("attempt 1 is importable after attempt 2");
    assert_eq!(again.rejected, Vec::<String>::new());
    let windows = again.groups.iter().find(|group| group.environment == WINDOWS).expect("attempt 1's Windows group");
    assert_eq!(windows.observation_ids, failed);

    // The next plan's evidence read sees the same order: the cell is
    // credited by attempt 2's pass, and attempt 1's failure is not current.
    let plan = Plan::from_value(&lossless(&serde_json::from_slice::<Value>(&replay.plan).expect("plan")), "plan").expect("a valid plan");
    let request = VerificationRequest::every_cell(context(), Scope::Main, ObjectId(head.clone()), plan).expect("request");
    let result = ready(replay.client.evaluate(&request)).expect("evaluates");
    let cell = CellKey { package: "alpha".to_owned(), environment: WINDOWS.to_owned(), gate: "L1".to_owned() };
    let decided = result.decisions.iter().find(|decision| decision.cell == cell).expect("the Windows cell");
    assert_eq!(decided.state, CellState::Accepted, "{decided:?}");
    assert!(!result.blocking_evidence.contains_key(&cell) && !result.known_failures.contains_key(&cell), "{result:?}");
}

#[test]
fn a_push_in_the_pre_post_race_leaves_attempt_2_refused_and_writes_nothing() {
    let root = biscuit_test_harness::manifest_dir!().join("../../scripts/ci/fixtures/run-records/replay/pre-post-race");
    let replay = Replay::new(&root);
    assert_artifact_schemas(&replay.fixture);
    let head = replay.head.as_str();
    assert!(replay.fixture.attempts[1].uploads.is_empty(), "the stale attempt uploaded nothing");
    assert_ne!(replay.fixture.attempts[1].tip, head, "main moved past the admitted head");

    let first = replay.attempt(1);
    assert_eq!(first.anchor_writes, anchor_keys(&["ubuntu-latest", "macos-latest", WSL2]));

    let second = replay.attempt(2);
    let refusal = second.certified.as_ref().expect_err("attempt 2 is refused globally");
    assert!(refusal.contains("ci-resolved-plan-2 is missing"), "{refusal}");
    assert!(second.published.is_empty(), "nothing of attempt 2 is ingested");
    assert!(second.rejected.iter().any(|reason| reason.contains("ci-resolved-plan")), "{:?}", second.rejected);
    assert_eq!(second.anchor_writes, Vec::<String>::new());
    assert_eq!(second.anchors, first.anchors, "attempt 1's anchors stand; attempt 1's plan never stands in for attempt 2");
    assert_eq!(second.anchors, anchored(&[("ubuntu-latest", head, 1), ("macos-latest", head, 1), (WSL2, head, 1)]));
}

#[test]
fn a_partial_rerun_advances_from_retained_outputs_and_a_stale_slice_never_fills_the_missing_one() {
    let root = biscuit_test_harness::manifest_dir!().join("../../scripts/ci/fixtures/run-records/replay/partial-rerun");
    let replay = Replay::new(&root);
    assert_artifact_schemas(&replay.fixture);
    let head = replay.head.as_str();

    // Attempt 1's Windows anchor write fails in the bucket, so attempt 2 is
    // the first to certify Windows.
    replay.store.hook(Op::PutCreate, "rb/anchors/windows-latest.json", 1, |_| {
        Some(Fault::Fail(EvidenceError::Unavailable("the bucket refused the write".to_owned())))
    });
    let first = replay.attempt(1);
    assert_eq!(
        outcomes(&first),
        [
            ("ubuntu-latest", OutcomeKind::Created),
            (WINDOWS, OutcomeKind::Error),
            ("macos-latest", OutcomeKind::Created),
            (WSL2, OutcomeKind::Blocked),
        ]
    );
    assert!(reasons(&first, WSL2).contains("beta/L1: the slice says failed"), "{}", reasons(&first, WSL2));

    let listed: Vec<String> = replay.fixture.uploads_through(2).map(|(_, (name, _))| name.clone()).collect();
    assert!(listed.contains(&"ci-results-beta-1".to_owned()) && !listed.contains(&"ci-results-beta-2".to_owned()), "{listed:?}");
    let second = replay.attempt(2);
    assert_eq!(
        outcomes(&second),
        [
            ("ubuntu-latest", OutcomeKind::Unchanged),
            (WINDOWS, OutcomeKind::Created),
            ("macos-latest", OutcomeKind::Unchanged),
            (WSL2, OutcomeKind::Blocked),
        ]
    );
    let wsl2 = reasons(&second, WSL2);
    assert!(wsl2.contains("beta/L1: ci-results-beta: ") && wsl2.contains("ci-results-beta-2 is not listed"), "{wsl2}");
    assert!(wsl2.contains("ci-results-beta-1: attempt 2 lists no producer job"), "the stale slice is refused, not read: {wsl2}");
    assert_eq!(second.anchor_writes, anchor_keys(&[WINDOWS]));
    assert_eq!(
        second.anchors,
        anchored(&[("ubuntu-latest", head, 1), (WINDOWS, head, 2), ("macos-latest", head, 1)])
    );
}
