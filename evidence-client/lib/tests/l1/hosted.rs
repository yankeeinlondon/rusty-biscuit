//! Tests of hosted-cell artifacts and their protected import.
//!
//! `hosted emit` is checked byte for byte against envelopes the Python
//! emitter wrote (`tests/fixtures/hosted/emit/`). Ingestion is driven by a
//! fake GitHub ([`FakeGitHub`]) serving one same-repository pull-request run
//! (or, edited, a `main` run) whose artifacts are real zip archives built
//! here; each test breaks one binding and checks that nothing it covers is
//! written.

use std::collections::BTreeMap;
use std::io::Write as _;
use std::path::Path;
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use evidence_client::canonical::{Json, load_strict};
use evidence_client::git_inputs::{GitObjects, ObjectId, RawTreeEntry};
use evidence_client::hosted::{
    ARTIFACT_MAX_PAGES, ArtifactFacts, Collected, EmitRequest, EnvelopeGeneration, IngestFailure, PAGE_SIZE, PLAN_JOB,
    RunArtifacts, RunContext, RunFacts, WORKFLOW_PATH, WRITES_REFUSED_ARTIFACT, archive_members, build_envelope,
    build_envelope_with, collect_run, list_artifacts, publish_collected, recent_runs,
};
use evidence_client::pending::{BundleStatus, PendingStore};
use evidence_client::{EvidenceError, RepositoryContext, Scope};
use serde_json::{Value, json};

use crate::common::memory::MemoryStore;
use crate::common::ready;
use crate::recording::{EmptyTree, HEAD, TREE, client, lossless};

const RUN: u64 = 500;
const PULL: u64 = 9;
const BRANCH: &str = "feature";
/// `main`'s tip as the fake GitHub reports it; [`HEAD`] is its parent.
const TIP: &str = "dddddddddddddddddddddddddddddddddddddddd";

fn repository_id() -> u64 {
    RepositoryContext::rusty_biscuit().repository_id
}

// --- emit --------------------------------------------------------------------

fn emit_fixture(case: &str) -> std::path::PathBuf {
    biscuit_test_harness::manifest_dir!().join("../tests/fixtures/hosted/emit").join(case)
}

fn fixture_run(attempt: u64) -> RunContext {
    RunContext {
        run_id: "777".to_owned(),
        attempt,
        workflow: WORKFLOW_PATH.to_owned(),
        host_os: "Linux".to_owned(),
        host_kernel: "Linux 6.8.0-1017-azure".to_owned(),
    }
}

fn emit(case: &str, outcome: &str, completion: bool, run: &RunContext) -> Result<Vec<u8>, EvidenceError> {
    let root = emit_fixture(case);
    let plan = std::fs::read(root.join("plan.json")).expect("plan");
    let stage = root.join("stage");
    let completion_path = root.join("completion.json");
    let request = EmitRequest {
        plan: &plan,
        cell: "alpha-core/ubuntu-latest/L1",
        stage: &stage,
        completion: completion.then_some(completion_path.as_path()),
        status: None,
        gate_outcome: outcome,
        run,
        checkout: &ObjectId("0".repeat(40)),
    };
    ready(build_envelope(&request, &EmptyTree))
}

#[test]
fn emitted_envelopes_are_byte_identical_to_the_python_emitters() {
    for (case, outcome, completion) in [("pass", "success", true), ("fail", "failure", false)] {
        let expected = std::fs::read(emit_fixture(case).join("envelope.json")).expect("frozen envelope");
        let built = emit(case, outcome, completion, &fixture_run(2)).expect("an envelope");
        assert_eq!(String::from_utf8_lossy(&built), String::from_utf8_lossy(&expected), "{case}");
    }
}

#[test]
fn emit_refuses_what_must_earn_no_observation() {
    let refusal = |result: Result<Vec<u8>, EvidenceError>| match result {
        Err(EvidenceError::InvalidInput(reason)) => reason,
        other => panic!("expected a refusal, got {other:?}"),
    };
    assert!(refusal(emit("pass", "cancelled", true, &fixture_run(2))).contains("interrupted work"));
    assert!(refusal(emit("pass", "success", false, &fixture_run(2))).contains("completion record is absent"));
    assert!(refusal(emit("pass", "success", true, &fixture_run(3))).contains("completion record's attempt"));
    assert!(refusal(emit("pass", "failure", false, &fixture_run(2))).contains("records no failing test"));
}

// --- the fake run --------------------------------------------------------------

fn zip(members: &[(&str, &[u8])]) -> Vec<u8> {
    let mut writer = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    for (name, bytes) in members {
        writer.start_file(*name, options).expect("member");
        writer.write_all(bytes).expect("bytes");
    }
    writer.finish().expect("archive").into_inner()
}

fn plan_value() -> Value {
    plan_at(HEAD)
}

fn plan_at(head: &str) -> Value {
    json!({
        "schema_version": 10,
        "head": head,
        "base": "a".repeat(40),
        "packages": [{"package": "alpha"}],
        "cells": [
            {"package": "alpha", "environment": "ubuntu-latest", "gate": "L1", "reusable": true},
            {"package": "alpha", "environment": "ubuntu-latest", "gate": "lint", "reusable": false, "target_kinds": ["lib"]},
        ],
    })
}

const REPORT: &str = "<testsuites><testsuite name=\"alpha\" tests=\"2\" failures=\"0\" errors=\"0\" skipped=\"0\"><testcase classname=\"alpha\" name=\"one\"/><testcase classname=\"alpha\" name=\"two\"/></testsuite></testsuites>";
const EXPECTED: &str = "{\"schema_version\":2,\"target\":\"x86_64-unknown-linux-gnu\",\"nextest_version\":\"0.9.100\",\"packages\":{}}";

fn completion(gate: &str, reports: &[&str]) -> Vec<u8> {
    completion_at(HEAD, gate, reports)
}

fn completion_at(head: &str, gate: &str, reports: &[&str]) -> Vec<u8> {
    let mut record = json!({
        "schema_version": 1, "package": "alpha", "environment": "ubuntu-latest", "gate": gate, "complete": true,
        "head": head, "run": RUN.to_string(), "attempt": 1, "reports": reports,
    });
    if gate == "L1" {
        record["nextest_version"] = json!("0.9.100");
    }
    serde_json::to_vec_pretty(&record).expect("record")
}

/// The envelope `hosted emit` writes for alpha's passing L1 cell at `head`.
fn envelope(plan: &[u8], completion_record: &[u8], head: &str) -> Vec<u8> {
    envelope_with(plan, completion_record, head, EnvelopeGeneration::V1).expect("an envelope")
}

/// [`envelope`] at `generation`.
fn envelope_with(
    plan: &[u8], completion_record: &[u8], head: &str, generation: EnvelopeGeneration<'_>,
) -> Result<Vec<u8>, EvidenceError> {
    envelope_of(plan, completion_record, head, ("ubuntu-latest", 1, REPORT), generation)
}

/// The version-1 or 2 envelope of alpha's passing L1 cell on `environment`,
/// produced by `attempt` with `report` as its JUnit report.
fn envelope_of(
    plan: &[u8], completion_record: &[u8], head: &str, (environment, attempt, report): (&str, u64, &str), generation: EnvelopeGeneration<'_>,
) -> Result<Vec<u8>, EvidenceError> {
    let temp = tempfile::tempdir().expect("stage");
    let stage = temp.path();
    std::fs::create_dir_all(stage.join("L1")).expect("stage dir");
    std::fs::write(stage.join("L1/alpha.xml"), report).expect("report");
    std::fs::write(stage.join("expected-L1.json"), EXPECTED).expect("listing");
    let record = json!({
        "tier": "L1", "package": "alpha", "xml": "L1/alpha.xml", "exit_code": 0,
        "environment": environment, "duration_s": 3, "report_present": true,
    });
    std::fs::write(stage.join("manifest.jsonl"), format!("{record}\n")).expect("manifest");
    let completion_path = stage.join("completion.json");
    std::fs::write(&completion_path, completion_record).expect("completion");
    let run = RunContext { run_id: RUN.to_string(), attempt, workflow: WORKFLOW_PATH.to_owned(), host_os: "Linux".to_owned(), host_kernel: "Linux 6".to_owned() };
    let cell = format!("alpha/{environment}/L1");
    let request = EmitRequest {
        plan,
        cell: &cell,
        stage,
        completion: Some(&completion_path),
        status: None,
        gate_outcome: "success",
        run: &run,
        checkout: &ObjectId(head.to_owned()),
    };
    ready(build_envelope_with(&request, &MainHistory::reachable(), generation))
}

type Members = Vec<(String, Vec<u8>)>;
type ListingEdit = Box<dyn Fn(&str, &mut Value)>;
type ArchiveEdit = Box<dyn Fn(&str, Vec<u8>) -> Vec<u8>>;
type ScenarioEdit<'a> = (&'a str, &'a dyn Fn(&mut Scenario));
type RunEdit = (&'static str, Box<dyn FnOnce(&mut Value)>);

/// Everything one fake run serves. Each test edits one part.
struct Scenario {
    run: Value,
    pull: Value,
    /// The pull requests GitHub lists for the run's head commit.
    commit_pulls: Value,
    tree: String,
    /// `(name, members)`, listed in this order with IDs from 1.
    artifacts: Vec<(String, Members)>,
    /// Applied to each listed artifact's JSON.
    listing: ListingEdit,
    /// Applied to each archive after it is zipped.
    archive: ArchiveEdit,
    unlisted: bool,
    /// `main`'s tip.
    tip: String,
    /// Every attempt's exact-attempt job listing.
    jobs: Vec<Value>,
}

fn scenario() -> Scenario {
    scenario_testing(HEAD)
}

/// The pull-request run, its plan and evidence at `tested` (the run's own
/// head is always [`HEAD`]).
fn scenario_testing(tested: &str) -> Scenario {
    let plan = serde_json::to_vec(&plan_at(tested)).expect("plan");
    let l1_completion = completion_at(tested, "L1", &["L1/alpha.xml"]);
    let status = serde_json::to_vec(&json!({"package": "alpha", "job": "lint", "environment": "ubuntu-latest", "result": "success"})).expect("status");
    let members = |pairs: &[(&str, &[u8])]| pairs.iter().map(|(name, bytes)| ((*name).to_owned(), bytes.to_vec())).collect();
    Scenario {
        run: json!({
            "id": RUN, "run_attempt": 1, "path": WORKFLOW_PATH, "event": "pull_request", "status": "completed",
            "head_sha": HEAD, "head_branch": BRANCH,
            "repository": {"id": repository_id(), "full_name": "yankeeinlondon/rusty-biscuit"},
            "head_repository": {"id": repository_id()},
            "pull_requests": [{"number": PULL, "head": {"sha": HEAD, "ref": BRANCH}, "base": {"repo": {"id": repository_id()}}}],
        }),
        pull: json!({"number": PULL, "head": {"ref": BRANCH, "sha": HEAD, "repo": {"id": repository_id()}}, "base": {"repo": {"id": repository_id()}}}),
        commit_pulls: json!([]),
        tree: TREE.to_owned(),
        artifacts: vec![
            ("ci-resolved-plan".to_owned(), members(&[("resolved-plan.json", &plan)])),
            ("observation-alpha-L1-ubuntu-latest".to_owned(), members(&[("observation.json", &envelope(&plan, &l1_completion, tested))])),
            ("junit-alpha-L1-ubuntu-latest".to_owned(), members(&[("L1/alpha.xml", REPORT.as_bytes()), ("expected-L1.json", EXPECTED.as_bytes())])),
            ("completion-alpha-L1-ubuntu-latest".to_owned(), members(&[("completion.json", &l1_completion)])),
            ("status-alpha-lint-ubuntu-latest".to_owned(), members(&[("status.json", &status)])),
            ("completion-alpha-lint-ubuntu-latest".to_owned(), members(&[("completion.json", &completion_at(tested, "lint", &[]))])),
        ],
        listing: Box::new(|_, _| {}),
        archive: Box::new(|_, archive| archive),
        unlisted: false,
        tip: TIP.to_owned(),
        jobs: Vec::new(),
    }
}

/// The run as a `event` run of branch `branch`, which names no pull request.
fn on_branch(mut scenario: Scenario, event: &str, branch: &str) -> Scenario {
    scenario.run["event"] = json!(event);
    scenario.run["head_branch"] = json!(branch);
    scenario.run["pull_requests"] = json!([]);
    scenario
}

/// [`EmptyTree`]'s objects plus `main`'s history: [`HEAD`] and [`TIP`] (both
/// of tree [`TREE`]), where `HEAD` is `TIP`'s parent unless `ancestry` says
/// otherwise (`None`: the objects cannot tell).
struct MainHistory {
    ancestry: Option<bool>,
}

impl MainHistory {
    fn reachable() -> Self {
        Self { ancestry: Some(true) }
    }
}

#[async_trait]
impl GitObjects for MainHistory {
    async fn commit_tree(&self, commit: &ObjectId) -> Result<Option<ObjectId>, EvidenceError> {
        Ok((commit.0 == HEAD || commit.0 == TIP).then(|| ObjectId(TREE.to_owned())))
    }
    async fn tree(&self, tree: &ObjectId) -> Result<Option<Vec<RawTreeEntry>>, EvidenceError> {
        EmptyTree.tree(tree).await
    }
    async fn blob(&self, id: &ObjectId) -> Result<Option<Vec<u8>>, EvidenceError> {
        EmptyTree.blob(id).await
    }
    async fn is_ancestor(&self, ancestor: &ObjectId, descendant: &ObjectId) -> Result<Option<bool>, EvidenceError> {
        Ok(match (ancestor.0.as_str(), descendant.0.as_str()) {
            (left, right) if left == right && (left == HEAD || left == TIP) => Some(true),
            (HEAD, TIP) => self.ancestry,
            (TIP, HEAD) => Some(false),
            _ => None,
        })
    }
}

struct FakeGitHub {
    run: Json,
    pull: Json,
    commit_pulls: Json,
    commit: Json,
    listed: Vec<Value>,
    pages: Mutex<Vec<usize>>,
    tip: Json,
    archives: BTreeMap<u64, Vec<u8>>,
    unlisted: bool,
    jobs: Json,
    downloads: Mutex<Vec<u64>>,
}

impl FakeGitHub {
    fn new(scenario: &Scenario) -> Self {
        let mut listed = Vec::new();
        let mut archives = BTreeMap::new();
        for (index, (name, members)) in scenario.artifacts.iter().enumerate() {
            let id = index as u64 + 1;
            let pairs: Vec<(&str, &[u8])> = members.iter().map(|(name, bytes)| (name.as_str(), bytes.as_slice())).collect();
            let archive = (scenario.archive)(name, zip(&pairs));
            let mut artifact = json!({
                "id": id, "name": name, "size_in_bytes": archive.len(), "expired": false,
                "digest": format!("sha256:{}", biscuit_hash::sha256_hash_bytes(&zip(&pairs))),
                "workflow_run": {"id": RUN, "head_sha": HEAD},
            });
            (scenario.listing)(name, &mut artifact);
            listed.push(artifact);
            archives.insert(id, archive);
        }
        Self {
            run: lossless(&scenario.run),
            pull: lossless(&scenario.pull),
            commit_pulls: lossless(&scenario.commit_pulls),
            commit: lossless(&json!({"tree": {"sha": scenario.tree}})),
            listed,
            pages: Mutex::new(Vec::new()),
            tip: lossless(&json!({"ref": "refs/heads/main", "object": {"sha": scenario.tip, "type": "commit"}})),
            archives,
            unlisted: scenario.unlisted,
            jobs: lossless(&json!({"total_count": scenario.jobs.len(), "jobs": scenario.jobs})),
            downloads: Mutex::new(Vec::new()),
        }
    }
}

#[async_trait]
impl RunArtifacts for FakeGitHub {
    async fn run(&self, _: u64, attempt: Option<u64>) -> Result<Json, EvidenceError> {
        match attempt {
            Some(attempt) => {
                let mut run: Value = serde_json::from_str(&evidence_client::canonical::canonical(&self.run)).expect("json");
                run["run_attempt"] = json!(attempt.min(1));
                Ok(lossless(&run))
            }
            None => Ok(self.run.clone()),
        }
    }
    async fn artifact_page(&self, _: u64, page: usize) -> Result<Json, EvidenceError> {
        if self.unlisted {
            return Err(EvidenceError::Unavailable("GitHub GET artifacts: HTTP 502".to_owned()));
        }
        self.pages.lock().expect("lock").push(page);
        let batch: Vec<&Value> = self.listed.iter().skip((page - 1) * PAGE_SIZE).take(PAGE_SIZE).collect();
        Ok(lossless(&json!({"total_count": self.listed.len(), "artifacts": batch})))
    }
    async fn attempt_jobs_page(&self, _: u64, _: u64, _: usize) -> Result<Json, EvidenceError> {
        Ok(self.jobs.clone())
    }
    async fn pull_request(&self, _: u64) -> Result<Json, EvidenceError> {
        Ok(self.pull.clone())
    }
    async fn commit_pulls(&self, _: &str) -> Result<Json, EvidenceError> {
        Ok(self.commit_pulls.clone())
    }
    async fn commit(&self, _: &str) -> Result<Json, EvidenceError> {
        Ok(self.commit.clone())
    }
    async fn branch_head(&self, _: &str) -> Result<Json, EvidenceError> {
        Ok(self.tip.clone())
    }
    async fn recent_runs(&self, _: usize) -> Result<Json, EvidenceError> {
        let listed = |id: u64, event: &str, branch: Value| {
            json!({"id": id, "event": event, "head_branch": branch, "path": WORKFLOW_PATH, "status": "completed", "repository": {"id": repository_id()}})
        };
        let run: Value = serde_json::from_str(&evidence_client::canonical::canonical(&self.run)).expect("json");
        Ok(lossless(&json!({"workflow_runs": [
            listed(400, "push", json!("main")),
            listed(410, "schedule", json!("main")),
            listed(420, "push", json!("elsewhere")),
            listed(430, "workflow_run", json!("main")),
            listed(440, "schedule", Value::Null),
            run,
        ]})))
    }
    async fn download(&self, artifact: u64, _: u64) -> Result<Vec<u8>, EvidenceError> {
        self.downloads.lock().expect("lock").push(artifact);
        self.archives.get(&artifact).cloned().ok_or_else(|| EvidenceError::Unavailable("no archive".to_owned()))
    }
}

fn collect(scenario: &Scenario, attempt: Option<u64>) -> Result<Collected, IngestFailure> {
    collect_with(scenario, attempt, &EmptyTree)
}

fn collect_with(scenario: &Scenario, attempt: Option<u64>, git: &dyn GitObjects) -> Result<Collected, IngestFailure> {
    let github = FakeGitHub::new(scenario);
    ready(collect_run(&github, &RepositoryContext::rusty_biscuit(), git, RUN, attempt))
}

/// Publishes `collected` to a fresh memory store and returns its keys.
fn published_keys(collected: &Collected, git: &dyn GitObjects) -> Vec<String> {
    let store = Arc::new(MemoryStore::new());
    let temp = tempfile::tempdir().expect("evidence dir");
    let pending = PendingStore::open(&temp.path().join("evidence"), &RepositoryContext::rusty_biscuit()).expect("pending");
    let outcomes = ready(publish_collected(collected, &client(store.clone()), git, &pending, &temp.path().join("scratch")));
    assert_eq!(outcomes.len(), 1);
    let result = outcomes[0].result.as_ref().expect("published");
    assert_eq!(result.status, BundleStatus::Published);
    store.keys()
}

fn refusal(result: Result<Collected, IngestFailure>) -> String {
    match result {
        Err(IngestFailure::Refused(reason)) => reason,
        other => panic!("expected a refusal, got {:?}", other.map(|collected| collected.rejected)),
    }
}

fn rejected(scenario: &Scenario) -> Collected {
    let collected = collect(scenario, None).expect("collected");
    assert!(!collected.rejected.is_empty(), "something must be rejected");
    collected
}

fn observations(collected: &Collected) -> usize {
    collected.groups.iter().map(|group| group.observation_ids.len()).sum()
}

// --- ingest --------------------------------------------------------------------

#[test]
fn a_valid_run_is_written_to_its_pull_requests_prefix_with_its_command_observation() {
    let collected = collect(&scenario(), None).expect("collected");
    assert_eq!(collected.rejected, Vec::<String>::new());
    assert_eq!(collected.scope, Scope::PullRequest(PULL));
    assert_eq!(observations(&collected), 1);
    assert_eq!(collected.groups[0].commands.len(), 1);
    assert!(collected.digests.iter().all(|digest| digest.verified_by_github));

    let store = Arc::new(MemoryStore::new());
    let temp = tempfile::tempdir().expect("evidence dir");
    let pending = PendingStore::open(&temp.path().join("evidence"), &RepositoryContext::rusty_biscuit()).expect("pending");
    let outcomes = ready(publish_collected(&collected, &client(store.clone()), &EmptyTree, &pending, &temp.path().join("scratch")));
    assert_eq!(outcomes.len(), 1);
    let result = outcomes[0].result.as_ref().expect("published");
    assert_eq!(result.status, BundleStatus::Published);
    let keys = store.keys();
    assert!(keys.iter().any(|key| key.starts_with("rb/prs/9/alpha/ubuntu-latest/L1/")), "{keys:?}");
    assert!(keys.iter().any(|key| key.starts_with("rb/prs/9/alpha/ubuntu-latest/lint/")), "{keys:?}");
    assert!(keys.iter().all(|key| !key.starts_with("rb/main/")), "{keys:?}");
}

#[test]
fn a_run_is_refused_unless_github_reports_this_repositorys_ci_pull_request_run() {
    let edits: [ScenarioEdit<'_>; 7] = [
        ("another attempt", &|_| {}),
        ("another repository", &|scenario| scenario.run["repository"]["id"] = json!(42)),
        ("fork", &|scenario| scenario.run["head_repository"]["id"] = json!(42)),
        ("pull_request", &|scenario| scenario.run["event"] = json!("release")),
        ("not .github/workflows/ci.yml", &|scenario| scenario.run["path"] = json!(".github/workflows/other.yml")),
        ("same-repository pull request", &|scenario| scenario.pull["head"]["ref"] = json!("elsewhere")),
        ("local tree", &|scenario| scenario.tree = "d".repeat(40)),
    ];
    for (expected, edit) in edits {
        let mut broken = scenario();
        edit(&mut broken);
        let attempt = (expected == "another attempt").then_some(2);
        let reason = refusal(collect(&broken, attempt));
        let wanted = match expected {
            "another attempt" => "not the requested 2",
            "another repository" => "belongs to repository 42",
            "fork" => "fork",
            other => other,
        };
        assert!(reason.contains(wanted), "{expected}: {reason}");
    }
}

/// GitHub lists only open pull requests on a run, so one merged before its
/// evidence was read leaves the run naming none.
#[test]
fn a_run_whose_pull_request_already_merged_is_matched_by_its_head_commit() {
    let entry = |number: u64, head: &str, branch: &str, base: u64| {
        json!({"number": number, "head": {"sha": head, "ref": branch}, "base": {"repo": {"id": base}}})
    };
    let mut merged = scenario();
    merged.run["pull_requests"] = json!([]);
    merged.commit_pulls = json!([
        entry(PULL + 1, &"d".repeat(40), BRANCH, repository_id()),
        entry(PULL + 2, HEAD, "elsewhere", repository_id()),
        entry(PULL + 3, HEAD, BRANCH, 42),
        entry(PULL, HEAD, BRANCH, repository_id()),
    ]);
    let collected = collect(&merged, None).expect("collected");
    assert_eq!(collected.scope, Scope::PullRequest(PULL));
    assert_eq!(observations(&collected), 1);

    merged.pull["head"]["repo"]["id"] = json!(42);
    assert!(refusal(collect(&merged, None)).contains("same-repository pull request"), "the pull request itself is still checked");

    merged.commit_pulls = json!([]);
    assert!(refusal(collect(&merged, None)).contains("names 0 pull requests"));
    merged.commit_pulls = json!([entry(PULL, HEAD, BRANCH, repository_id()), entry(PULL + 1, HEAD, BRANCH, repository_id())]);
    assert!(refusal(collect(&merged, None)).contains("names 2 pull requests"));
}

/// A run whose scope job withheld evidence writes still uploads its status
/// and completion records for the area audits; none of them is imported.
#[test]
fn a_run_whose_activation_withheld_evidence_writes_is_refused_whole() {
    let mut refused = scenario();
    refused.artifacts.push((
        WRITES_REFUSED_ARTIFACT.to_owned(),
        vec![("refused.json".to_owned(), br#"{"reason":"runtime-not-capable","state":"refused"}"#.to_vec())],
    ));
    let reason = refusal(collect(&refused, None));
    assert!(reason.contains("withheld evidence writes"), "{reason}");

    let mut elsewhere = scenario();
    elsewhere.artifacts.push((WRITES_REFUSED_ARTIFACT.to_owned(), Members::new()));
    elsewhere.listing = Box::new(|name, artifact| {
        if name == WRITES_REFUSED_ARTIFACT {
            artifact["workflow_run"]["id"] = json!(RUN + 1);
        }
    });
    let collected = collect(&elsewhere, None).expect("another run's marker does not refuse this one");
    assert_eq!(observations(&collected), 1);
}

#[test]
fn an_artifact_github_lists_under_another_run_or_head_is_rejected() {
    let mut broken = scenario();
    broken.listing = Box::new(|name, artifact| {
        if name.starts_with("observation-") {
            artifact["workflow_run"]["head_sha"] = json!("e".repeat(40));
        }
    });
    let collected = rejected(&broken);
    assert!(collected.rejected[0].contains("another run or head"), "{:?}", collected.rejected);
    assert_eq!(observations(&collected), 0);
}

#[test]
fn an_expired_observation_reports_missing_proof_and_preserves_other_outputs() {
    let mut broken = scenario();
    broken.listing = Box::new(|name, artifact| {
        if name.starts_with("observation-") {
            artifact["expired"] = json!(true);
        }
    });
    let collected = rejected(&broken);
    assert!(collected.rejected.iter().any(|reason| reason.contains("has expired; proof is missing")));
    assert!(collected.plan.is_some());
    assert_eq!(observations(&collected), 0);
    assert_eq!(collected.groups[0].commands.len(), 1);
}

#[test]
fn an_envelope_not_bound_to_the_runs_plan_is_rejected() {
    let mut broken = scenario();
    let mut other = plan_value();
    other["base"] = json!("f".repeat(40));
    broken.artifacts[0].1[0].1 = serde_json::to_vec(&other).expect("plan");
    let collected = rejected(&broken);
    assert!(collected.rejected.iter().any(|reason| reason.contains("not bound to the run's resolved plan")), "{:?}", collected.rejected);
    assert_eq!(observations(&collected), 0);
}

#[test]
fn an_envelope_in_another_cells_artifact_is_rejected() {
    let mut broken = scenario();
    broken.artifacts[1].0 = "observation-alpha-L1-macos-latest".to_owned();
    let collected = rejected(&broken);
    assert!(collected.rejected[0].contains("not the cell its artifact names"), "{:?}", collected.rejected);
}

#[test]
fn a_zip_member_that_leaves_the_archive_is_rejected() {
    let mut broken = scenario();
    broken.artifacts[2].1.push(("../escape.xml".to_owned(), b"x".to_vec()));
    let collected = rejected(&broken);
    assert!(collected.rejected[0].contains("not a relative path inside the archive"), "{:?}", collected.rejected);
    assert_eq!(observations(&collected), 0);
}

#[test]
fn an_archive_whose_bytes_are_not_githubs_digest_is_rejected() {
    let mut broken = scenario();
    broken.archive = Box::new(|name, archive| {
        if name.starts_with("junit-") {
            zip(&[("L1/alpha.xml", REPORT.as_bytes()), ("expected-L1.json", EXPECTED.as_bytes()), ("extra", b"x")])
        } else {
            archive
        }
    });
    let collected = rejected(&broken);
    assert!(collected.rejected[0].contains("not GitHub's recorded digest"), "{:?}", collected.rejected);
}

#[test]
fn a_report_whose_bytes_differ_from_the_observation_is_rejected() {
    let mut broken = scenario();
    broken.artifacts[2].1[0].1 = REPORT.replace("two", "too").into_bytes();
    let collected = rejected(&broken);
    assert!(collected.rejected[0].contains("differs from the digest the observation recorded"), "{:?}", collected.rejected);
}

#[test]
fn a_completion_record_other_than_the_proofs_is_rejected() {
    let mut broken = scenario();
    broken.artifacts[3].1[0].1 = completion("L1", &["L1/alpha.xml", "L1/other.xml"]);
    let collected = rejected(&broken);
    assert!(collected.rejected[0].contains("differs from the proof"), "{:?}", collected.rejected);
    assert_eq!(observations(&collected), 0);
}

#[test]
fn a_lint_status_that_does_not_bind_its_cell_is_rejected_and_the_rest_still_pass() {
    let mut broken = scenario();
    broken.artifacts[4].1[0].1 = serde_json::to_vec(&json!({"package": "beta", "job": "lint", "environment": "ubuntu-latest", "result": "success"})).expect("status");
    let collected = rejected(&broken);
    assert!(collected.rejected[0].starts_with("status-alpha-lint-ubuntu-latest"), "{:?}", collected.rejected);
    assert_eq!(observations(&collected), 1);
    assert!(collected.groups[0].commands.is_empty());
}

#[test]
fn a_run_without_a_digest_records_the_computed_one_and_a_listing_failure_is_unlisted() {
    let mut undigested = scenario();
    undigested.listing = Box::new(|_, artifact| artifact["digest"] = Value::Null);
    let collected = collect(&undigested, None).expect("collected");
    assert!(collected.rejected.is_empty(), "{:?}", collected.rejected);
    assert!(collected.digests.iter().all(|digest| !digest.verified_by_github && digest.sha256.len() == 64));

    let mut unlisted = scenario();
    unlisted.unlisted = true;
    assert!(matches!(collect(&unlisted, None), Err(IngestFailure::Unlisted(reason)) if reason.contains("HTTP 502")));
}

// --- artifact listing capacity ------------------------------------------------

/// The shipped full plan (planned by the retired Python planner for
/// `--resolved-plan --event workflow_dispatch --all`) executes 286 L1 cells, and each uploads these
/// four artifacts: the run's smallest full-scope inventory.
const FULL_PLAN_L1_CELLS: usize = 286;
const L1_UPLOADS: [&str; 4] = ["junit", "status", "completion", "observation"];
const FULL_PLAN_ENVIRONMENTS: [&str; 4] = ["ubuntu-latest", "macos-latest", "windows-latest", "wsl2-ubuntu"];

fn full_plan_inventory() -> Vec<String> {
    (0..FULL_PLAN_L1_CELLS)
        .flat_map(|cell| {
            let environment = FULL_PLAN_ENVIRONMENTS[cell % FULL_PLAN_ENVIRONMENTS.len()];
            L1_UPLOADS.map(|prefix| format!("{prefix}-package-{:03}-L1-{environment}", cell / FULL_PLAN_ENVIRONMENTS.len()))
        })
        .collect()
}

/// Serves `rows` in pages of `page_len`, each page carrying `total` (`None`:
/// no `total_count` field), and records the pages requested.
struct PagedListing {
    rows: Vec<Value>,
    total: Option<Value>,
    page_len: usize,
    pages: Mutex<Vec<usize>>,
}

impl PagedListing {
    fn of(count: usize) -> Self {
        let rows = (1..=count as u64)
            .map(|id| json!({"id": id, "name": format!("artifact-{id}"), "size_in_bytes": 1, "expired": false,
                             "digest": null, "workflow_run": {"id": RUN, "head_sha": HEAD}}))
            .collect();
        Self { rows, total: Some(json!(count)), page_len: PAGE_SIZE, pages: Mutex::new(Vec::new()) }
    }

    fn with_total(mut self, total: Option<Value>) -> Self {
        self.total = total;
        self
    }

    fn list(&self) -> Result<usize, String> {
        ready(list_artifacts(self, RUN)).map(|listed| listed.len())
    }

    fn pages(&self) -> Vec<usize> {
        self.pages.lock().expect("lock").clone()
    }
}

#[async_trait]
impl RunArtifacts for PagedListing {
    async fn run(&self, _: u64, _: Option<u64>) -> Result<Json, EvidenceError> {
        unreachable!()
    }
    async fn artifact_page(&self, _: u64, page: usize) -> Result<Json, EvidenceError> {
        self.pages.lock().expect("lock").push(page);
        let batch: Vec<&Value> = self.rows.iter().skip((page - 1) * self.page_len).take(self.page_len).collect();
        let mut body = json!({"artifacts": batch});
        if let Some(total) = &self.total {
            body["total_count"] = total.clone();
        }
        Ok(lossless(&body))
    }
    async fn attempt_jobs_page(&self, _: u64, _: u64, _: usize) -> Result<Json, EvidenceError> {
        unreachable!()
    }
    async fn pull_request(&self, _: u64) -> Result<Json, EvidenceError> {
        unreachable!()
    }
    async fn commit_pulls(&self, _: &str) -> Result<Json, EvidenceError> {
        unreachable!()
    }
    async fn commit(&self, _: &str) -> Result<Json, EvidenceError> {
        unreachable!()
    }
    async fn branch_head(&self, _: &str) -> Result<Json, EvidenceError> {
        unreachable!()
    }
    async fn recent_runs(&self, _: usize) -> Result<Json, EvidenceError> {
        unreachable!()
    }
    async fn download(&self, _: u64, _: u64) -> Result<Vec<u8>, EvidenceError> {
        unreachable!()
    }
}

#[test]
fn a_full_scope_runs_inventory_is_listed_completely_and_its_cells_still_import() {
    let inventory = full_plan_inventory();
    assert_eq!(inventory.len(), 1_144);
    let mut full = scenario();
    full.artifacts.extend(inventory.iter().map(|name| (name.clone(), Vec::new())));
    let github = FakeGitHub::new(&full);
    let collected = ready(collect_run(&github, &RepositoryContext::rusty_biscuit(), &EmptyTree, RUN, None)).expect("collected");
    assert_eq!(collected.listing.len(), 6 + inventory.len());
    assert_eq!(github.pages.lock().expect("lock").clone(), (1..=12).collect::<Vec<_>>());
    assert_eq!(observations(&collected), 1);
    assert_eq!(collected.groups[0].commands.len(), 1);
    assert!(collected.rejected.iter().all(|reason| !reason.contains("alpha")), "{:?}", collected.rejected);
}

#[test]
fn an_artifact_listing_ends_at_its_total_count_and_its_page_cap() {
    for (count, pages) in [(0, 1), (999, 10), (1_000, 10), (1_144, 12), (ARTIFACT_MAX_PAGES * PAGE_SIZE, ARTIFACT_MAX_PAGES)] {
        let listing = PagedListing::of(count);
        assert_eq!(listing.list(), Ok(count), "{count}");
        assert_eq!(listing.pages(), (1..=pages).collect::<Vec<_>>(), "{count}: a full last page needs no further request");
    }
    let capacity = ARTIFACT_MAX_PAGES * PAGE_SIZE;
    let over = PagedListing::of(PAGE_SIZE).with_total(Some(json!(capacity + 1)));
    let error = over.list().expect_err("over the cap");
    assert!(error.contains(&format!("has {} artifacts, more than {capacity}", capacity + 1)), "{error}");
    assert_eq!(over.pages(), vec![1]);
}

#[test]
fn an_incomplete_or_miscounted_artifact_listing_is_refused() {
    let short = PagedListing::of(150).with_total(Some(json!(250)));
    let error = short.list().expect_err("short");
    assert!(error.contains("page 2: /total_count is 250, but 150 artifacts are listed"), "{error}");
    let over_counted = PagedListing::of(150).with_total(Some(json!(120)));
    let error = over_counted.list().expect_err("more listed than counted");
    assert!(error.contains("page 2: /total_count is 120, but 150 artifacts are listed"), "{error}");
    let mut oversized = PagedListing::of(PAGE_SIZE + 1);
    oversized.page_len = PAGE_SIZE + 1;
    let error = oversized.list().expect_err("oversized page");
    assert!(error.contains(&format!("/artifacts holds more than {PAGE_SIZE} artifacts")), "{error}");
    for (label, total) in [
        ("absent", None),
        ("null", Some(Value::Null)),
        ("a string", Some(json!("5"))),
        ("negative", Some(json!(-1))),
        ("fractional", Some(json!(1.5))),
        ("a boolean", Some(json!(true))),
    ] {
        let error = PagedListing::of(5).with_total(total).list().expect_err(label);
        assert!(error.contains("page 1: /total_count"), "{label}: {error}");
    }
}

#[test]
fn recovery_lists_this_repositorys_pull_request_runs_and_mains_push_and_schedule_runs() {
    let github = FakeGitHub::new(&scenario());
    assert_eq!(ready(recent_runs(&github, &RepositoryContext::rusty_biscuit(), 5)), Ok(vec![RUN, 410, 400]));
}

#[test]
fn a_push_run_on_main_is_written_to_main_and_nothing_under_prs() {
    let git = MainHistory::reachable();
    let collected = collect_with(&on_branch(scenario(), "push", "main"), None, &git).expect("collected");
    assert_eq!(collected.rejected, Vec::<String>::new());
    assert_eq!(collected.scope, Scope::Main);
    assert_eq!(observations(&collected), 1);
    assert_eq!(collected.groups[0].commands.len(), 1);

    let keys = published_keys(&collected, &git);
    assert!(keys.iter().any(|key| key.starts_with("rb/main/alpha/ubuntu-latest/L1/")), "{keys:?}");
    assert!(keys.iter().any(|key| key.starts_with("rb/main/alpha/ubuntu-latest/lint/")), "{keys:?}");
    assert!(keys.iter().all(|key| !key.starts_with("rb/prs/")), "{keys:?}");
}

#[test]
fn a_schedule_run_on_main_is_written_to_main() {
    let git = MainHistory::reachable();
    let collected = collect_with(&on_branch(scenario(), "schedule", "main"), None, &git).expect("collected");
    assert_eq!(collected.rejected, Vec::<String>::new());
    assert_eq!(collected.scope, Scope::Main);
    let keys = published_keys(&collected, &git);
    assert!(keys.iter().any(|key| key.starts_with("rb/main/alpha/ubuntu-latest/L1/")), "{keys:?}");
}

#[test]
fn a_main_run_whose_head_is_not_verified_as_mains_history_is_refused() {
    let run = on_branch(scenario(), "push", "main");
    let unreachable = refusal(collect_with(&run, None, &MainHistory { ancestry: Some(false) }));
    assert!(unreachable.contains("is not reachable from main's tip"), "{unreachable}");
    let unverifiable = refusal(collect_with(&run, None, &MainHistory { ancestry: None }));
    assert!(unverifiable.contains("cannot verify"), "{unverifiable}");
}

#[test]
fn a_push_or_schedule_run_of_another_branch_is_refused() {
    for event in ["push", "schedule", "workflow_dispatch"] {
        let reason = refusal(collect_with(&on_branch(scenario(), event, "elsewhere"), None, &MainHistory::reachable()));
        assert!(reason.contains("only main's are imported"), "{event}: {reason}");
    }
    let reason = refusal(collect_with(&on_branch(scenario(), "workflow_run", "main"), None, &MainHistory::reachable()));
    assert!(reason.contains("only pull_request runs and push, schedule, workflow_dispatch runs of main"), "{reason}");
}

#[test]
fn a_main_run_that_tested_mains_later_tip_is_written_at_that_tip() {
    let git = MainHistory::reachable();
    let collected = collect_with(&on_branch(scenario_testing(TIP), "push", "main"), None, &git).expect("collected");
    assert_eq!(collected.rejected, Vec::<String>::new());
    assert_eq!((collected.run.head_sha.as_str(), collected.head.as_str()), (HEAD, TIP));
    assert_eq!(observations(&collected), 1);
    let keys = published_keys(&collected, &git);
    assert!(keys.iter().any(|key| key.starts_with("rb/main/alpha/ubuntu-latest/L1/")), "{keys:?}");

    // A pull-request run may not test another head than its own.
    let pull = rejected(&scenario_testing(TIP));
    assert!(pull.rejected.iter().any(|reason| reason.contains("plans another head than the run's")), "{:?}", pull.rejected);
    assert_eq!(observations(&pull), 0);
}

// --- scoped plan names ---------------------------------------------------------

/// `main`'s push run at `attempt`, whose plan is uploaded as each of
/// `plans` (physical names) and whose scope job last ran in `scope_attempt`.
fn scoped(attempt: u64, plans: &[&str], scope_attempt: u64) -> Scenario {
    let mut scenario = on_branch(scenario(), "push", "main");
    scenario.run["run_attempt"] = json!(attempt);
    let (_, members) = scenario.artifacts.remove(0);
    for (index, name) in plans.iter().enumerate() {
        scenario.artifacts.insert(index, ((*name).to_owned(), members.clone()));
    }
    scenario.jobs = vec![
        crate::common::stub_forge::job(70, PLAN_JOB, scope_attempt),
        crate::common::stub_forge::job(71, "area-ci (alpha) / Check required results", attempt),
    ];
    scenario
}

fn plan_rejections(collected: &Collected) -> Vec<&String> {
    collected.rejected.iter().filter(|reason| reason.contains("ci-resolved-plan")).collect()
}

#[test]
fn a_scoped_runs_current_attempt_plan_is_collected() {
    let collected = collect_with(&scoped(1, &["ci-resolved-plan-1"], 1), None, &MainHistory::reachable()).expect("collected");
    assert_eq!(collected.rejected, Vec::<String>::new());
    assert!(collected.plan.is_some());
    assert_eq!(observations(&collected), 1);
}

#[test]
fn a_retained_scope_jobs_earlier_plan_is_collected_for_the_later_attempt() {
    let collected = collect_with(&scoped(2, &["ci-resolved-plan-1"], 1), None, &MainHistory::reachable()).expect("collected");
    assert_eq!(plan_rejections(&collected), Vec::<&String>::new());
    assert!(collected.plan.is_some(), "{:?}", collected.rejected);
}

#[test]
fn a_rerun_scope_job_never_falls_back_to_an_older_attempts_plan() {
    let collected = collect_with(&scoped(2, &["ci-resolved-plan-1"], 2), None, &MainHistory::reachable()).expect("collected");
    assert!(collected.plan.is_none());
    assert!(collected.groups.is_empty());
    assert!(
        collected.rejected.iter().any(|reason| reason.contains("ran again in attempt 2")),
        "{:?}",
        collected.rejected
    );
}

#[test]
fn an_ambiguous_scoped_plan_is_rejected() {
    let collected = collect_with(&scoped(1, &["ci-resolved-plan-1", "ci-resolved-plan-1"], 1), None, &MainHistory::reachable())
        .expect("collected");
    assert!(collected.plan.is_none());
    assert!(collected.rejected.iter().any(|reason| reason.contains("listed more than once")), "{:?}", collected.rejected);
}

#[test]
fn the_unsuffixed_plan_wins_and_a_pull_request_never_reads_an_attempt_plan() {
    // The historical name is read as before, whatever the job listing says.
    let mut legacy = scoped(1, &["ci-resolved-plan", "ci-resolved-plan-1"], 1);
    legacy.jobs.clear();
    let collected = collect_with(&legacy, None, &MainHistory::reachable()).expect("collected");
    assert_eq!(collected.rejected, Vec::<String>::new());
    assert_eq!(observations(&collected), 1);

    let mut pull = scenario();
    pull.artifacts[0].0 = "ci-resolved-plan-1".to_owned();
    let collected = collect(&pull, None).expect("collected");
    assert!(collected.plan.is_none());
    assert_eq!(collected.rejected, Vec::<String>::new());
}

// --- archives and field shapes ------------------------------------------------------

#[test]
fn archive_members_refuse_unsafe_and_oversized_members() {
    assert_eq!(archive_members(&zip(&[("a/b.xml", b"ok")]), 16).expect("members")["a/b.xml"], b"ok");
    for (name, bytes, wanted) in [
        ("/abs.xml", &b"x"[..], "not a relative path"),
        ("a\\b.xml", b"x", "not a relative path"),
        ("big.xml", b"0123456789abcdefg", "over the 16-byte limit"),
    ] {
        let reason = archive_members(&zip(&[(name, bytes)]), 16).expect_err(name);
        assert!(reason.contains(wanted), "{name}: {reason}");
    }
    let mut writer = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    writer.add_symlink("link", "/etc/passwd", zip::write::SimpleFileOptions::default()).expect("symlink");
    let archive = writer.finish().expect("archive").into_inner();
    assert!(archive_members(&archive, 16).expect_err("symlink").contains("symbolic link"));
    assert!(archive_members(b"not a zip", 16).expect_err("garbage").contains("not a zip archive"));
}

fn parse_run(edit: impl FnOnce(&mut Value)) -> Result<RunFacts, String> {
    let mut run = scenario().run;
    edit(&mut run);
    RunFacts::parse(&lossless(&run), "/actions/runs/500")
}

#[test]
fn a_run_document_field_is_located_when_absent_null_mistyped_or_empty() {
    assert!(parse_run(|_| {}).is_ok());
    let cases: [RunEdit; 5] = [
        ("/head_sha is absent", Box::new(|run| drop(run.as_object_mut().expect("object").remove("head_sha")))),
        ("/head_sha is null", Box::new(|run| run["head_sha"] = Value::Null)),
        ("/head_sha must be a string", Box::new(|run| run["head_sha"] = json!(7))),
        ("/pull_requests/0 must be an object", Box::new(|run| run["pull_requests"] = json!([7]))),
        ("/head_sha is empty", Box::new(|run| run["head_sha"] = json!(""))),
    ];
    for (wanted, edit) in cases {
        let reason = parse_run(edit).expect_err(wanted);
        assert!(reason.contains(wanted) && reason.starts_with("GitHub /actions/runs/500"), "{wanted}: {reason}");
    }
}

#[test]
fn an_artifact_digest_may_be_absent_or_null_and_is_otherwise_strict() {
    let artifact = |digest: Option<Value>| {
        let mut value = json!({"id": 1, "name": "x", "size_in_bytes": 1, "expired": false, "workflow_run": {"id": RUN, "head_sha": HEAD}});
        if let Some(digest) = digest {
            value["digest"] = digest;
        }
        ArtifactFacts::parse(&lossless(&value), "listing", "/artifacts/0")
    };
    assert_eq!(artifact(None).expect("absent").digest, None);
    assert_eq!(artifact(Some(Value::Null)).expect("null").digest, None);
    for bad in [json!(7), json!(""), json!("md5:00")] {
        assert!(artifact(Some(bad.clone())).expect_err("bad digest").contains("/artifacts/0/digest"), "{bad}");
    }
    let parsed = load_strict(b"{\"expired\":\"no\"}", 64).expect("json");
    assert!(ArtifactFacts::parse(&parsed, "listing", "/artifacts/0").expect_err("expired").contains("/expired must be a boolean"));
}

#[test]
fn the_emitted_fixture_reads_as_an_envelope() {
    let bytes = std::fs::read(emit_fixture("pass").join("envelope.json")).expect("envelope");
    let value = load_strict(&bytes, 1 << 20).expect("strict JSON");
    assert_eq!(value.as_object().and_then(|object| object.get("schema_version")).and_then(Json::as_u64), Some(1));
    assert!(Path::new(&emit_fixture("pass").join("stage/manifest.jsonl")).is_file());
}

#[test]
fn audit_receipt_retains_failed_build_and_runner_loss_without_reports() {
    let mut fixture = scenario();
    fixture.artifacts.clear();
    let collected = collect(&fixture, None).unwrap();
    assert!(collected.plan.is_none());
    assert!(collected.groups.is_empty());
    let jobs: Vec<_> = [
        json!({"name":"build (windows-latest)","conclusion":"failure"}),
        json!({"name":"area-ci (queue) / test (queue, L1, macos-latest, macos-latest)",
            "conclusion":"failure","reason":"lost-runner"}),
    ].into_iter().map(|value| load_strict(value.to_string().as_bytes(), usize::MAX).unwrap()).collect();
    let store = MemoryStore::new();
    let context = RepositoryContext::rusty_biscuit();
    let outcome = evidence_client::canonical::Object::new();
    let persist = || ready(evidence_client::hosted::record_audit(&store, &context, &collected, &jobs, &outcome)).unwrap();
    let first = persist();
    assert!(first.0.starts_with(&format!("rb/runs/{}/{}/audit/", collected.run.id, collected.run.attempt)));
    let bytes = store.bytes(&first.0).unwrap();
    assert_eq!(persist(), first);
    assert_eq!(store.bytes(&first.0).unwrap(), bytes);
    let receipt: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(receipt["plan_present"], false);
    assert_eq!(receipt["environments"]["windows-latest"][0]["conclusion"], "failure");
    assert_eq!(receipt["environments"]["macos-latest"][0]["reason"], "lost-runner");
}

#[test]
fn historical_schedule_context_requires_its_committed_policy_and_no_certification() {
    use evidence_client::anchors::historical_anchors;
    use evidence_client::git_inputs::TreeEntry;
    use evidence_client::actions_api::ActionsApi;

    struct HistoricalGit { policy: bool }
    #[async_trait]
    impl GitObjects for HistoricalGit {
        async fn commit_tree(&self, id: &ObjectId) -> Result<Option<ObjectId>, EvidenceError> {
            MainHistory::reachable().commit_tree(id).await
        }
        async fn is_ancestor(&self, ancestor: &ObjectId, head: &ObjectId) -> Result<Option<bool>, EvidenceError> {
            MainHistory::reachable().is_ancestor(ancestor, head).await
        }
        async fn tree_entry(&self, _: &ObjectId, path: &str) -> Result<Option<TreeEntry>, EvidenceError> {
            assert_eq!(path, evidence_client::anchors::ENVIRONMENTS_PATH);
            Ok(self.policy.then(|| TreeEntry { id: ObjectId(TREE.to_owned()), mode: "100644".to_owned(), kind: "blob".to_owned() }))
        }
        async fn tree(&self, _: &ObjectId) -> Result<Option<Vec<RawTreeEntry>>, EvidenceError> { Ok(None) }
        async fn blob(&self, _: &ObjectId) -> Result<Option<Vec<u8>>, EvidenceError> {
            Ok(Some(br#"{"environments":[{"name":"wsl2-ubuntu","events":["schedule"]},{"name":"windows-latest","events":["schedule"]}]}"#.to_vec()))
        }
    }
    struct HistoricalActions<'a>(&'a FakeGitHub);
    #[async_trait]
    impl ActionsApi for HistoricalActions<'_> {
        async fn get(&self, path: &str) -> Result<Json, EvidenceError> {
            if path.contains("/workflows/ci.yml/runs?event=schedule") {
                return Ok(Json::Object({
                    let mut list = evidence_client::canonical::Object::new();
                    list.insert("workflow_runs", Json::Array(vec![self.0.run.clone()]));
                    list
                }));
            }
            assert!(path.contains("/jobs?filter=latest"), "{path}");
            Ok(lossless(&json!({"jobs":[{"name":"area / coverage-audit","conclusion":"success"}]})))
        }
    }

    let mut fixture = on_branch(scenario(), "schedule", "main");
    fixture.run["conclusion"] = json!("success");
    fixture.artifacts.clear();
    let context = RepositoryContext::rusty_biscuit();
    let github = FakeGitHub::new(&fixture);
    let head = ObjectId(TIP.to_owned());
    let anchors = ready(historical_anchors(&HistoricalActions(&github), &github, &HistoricalGit { policy: true }, &context, &head)).unwrap();
    assert_eq!(anchors.len(), 1);
    assert_eq!(anchors[0].environments, ["wsl2-ubuntu", "windows-latest"]);
    assert!(ready(historical_anchors(&HistoricalActions(&github), &github, &HistoricalGit { policy: false }, &context, &head)).unwrap().is_empty());
    fixture.artifacts.push(("ci-coverage-v1-windows-latest-example".to_owned(), Vec::new()));
    let github = FakeGitHub::new(&fixture);
    assert!(ready(historical_anchors(&HistoricalActions(&github), &github, &HistoricalGit { policy: true }, &context, &head)).unwrap().is_empty(),
        "a certification on Windows makes the old audit ineligible for WSL2 fallback");
}

// --- version 2: attempt proofs -------------------------------------------------

const LISTING_MEMBER: &str = "junit-alpha-L1-ubuntu-latest/expected-L1.json";

/// A case name, the reason it must produce, and its one edit to an envelope.
type ShapeCase = (&'static str, &'static str, Box<dyn FnOnce(&mut Value)>);

/// A proof of alpha's L1 attempt at [`HEAD`] citing its expected listing.
fn hosted_proof() -> evidence_client::contracts::AttemptProof {
    use evidence_client::contracts::{Selection, SupplementalRef};
    let mut proof = crate::attempt_proofs::sample_proof();
    proof.binding.cell = evidence_client::CellKey {
        package: "alpha".to_owned(), environment: "ubuntu-latest".to_owned(), gate: "L1".to_owned(),
    };
    proof.binding.head = HEAD.to_owned();
    proof.binding.tree = TREE.to_owned();
    proof.coverage.selection = Selection::Tests { filter: None, listing: LISTING_MEMBER.to_owned() };
    proof.coverage.companions = Vec::new();
    proof.coverage.references = vec![SupplementalRef {
        name: LISTING_MEMBER.to_owned(), sha256: biscuit_hash::sha256_hash_bytes(EXPECTED.as_bytes()), bytes: EXPECTED.len() as u64,
    }];
    proof
}

fn emit_v2(proof: Option<&evidence_client::contracts::AttemptProof>) -> Result<Vec<u8>, EvidenceError> {
    let plan = serde_json::to_vec(&plan_value()).expect("plan");
    envelope_with(&plan, &completion("L1", &["L1/alpha.xml"]), HEAD, EnvelopeGeneration::V2 { attempt_proof: proof })
}

/// [`scenario`] whose observation artifact holds `members`.
fn observing(members: Vec<(&str, Vec<u8>)>) -> Scenario {
    let mut scenario = scenario();
    scenario.artifacts[1].1 = members.into_iter().map(|(name, bytes)| (name.to_owned(), bytes)).collect();
    scenario
}

fn edited(envelope: &[u8], edit: impl FnOnce(&mut Value)) -> Vec<u8> {
    let mut value: Value = serde_json::from_slice(envelope).expect("JSON");
    edit(&mut value);
    serde_json::to_vec(&value).expect("JSON")
}

#[test]
fn a_version_1_envelope_is_the_default_and_version_2_is_written_only_when_asked() {
    let plan = serde_json::to_vec(&plan_value()).expect("plan");
    let record = completion("L1", &["L1/alpha.xml"]);
    let v1 = envelope(&plan, &record, HEAD);
    assert_eq!(envelope_with(&plan, &record, HEAD, EnvelopeGeneration::V1).expect("v1"), v1);
    let v1: Value = serde_json::from_slice(&v1).expect("JSON");
    assert_eq!(v1["schema_version"], 1);
    assert!(v1.get("attempt_proofs").is_none());

    let empty: Value = serde_json::from_slice(&emit_v2(None).expect("v2")).expect("JSON");
    assert_eq!((empty["schema_version"].clone(), empty["attempt_proofs"].clone()), (json!(2), json!({})));
    assert_eq!(empty["observation"], v1["observation"], "the observation and its ID do not change");

    let proven: Value = serde_json::from_slice(&emit_v2(Some(&hosted_proof())).expect("v2")).expect("JSON");
    let id = v1["observation"]["observation_id"].as_str().expect("ID");
    let collection = evidence_client::hosted::envelope_collection_id(
        "ubuntu-latest", HEAD, TREE, &lossless(&v1["observation"]),
    );
    assert_eq!(proven["attempt_proofs"][id]["binding"]["original"]["collection_id"], json!(collection));
}

#[test]
fn emit_refuses_a_proof_that_does_not_supplement_its_envelope() {
    let refused = |edit: fn(&mut evidence_client::contracts::AttemptProof)| {
        let mut proof = hosted_proof();
        edit(&mut proof);
        emit_v2(Some(&proof)).expect_err("refused").to_string()
    };
    assert!(refused(|proof| proof.binding.cell.gate = "L2".to_owned()).contains("/binding"));
    assert!(refused(|proof| proof.binding.head = "e".repeat(40)).contains("/binding"));
    assert!(refused(|proof| proof.execution.tools.nextest = None).contains("nextest"));
    assert!(refused(|proof| {
        proof.coverage.references[0].name = "status-alpha-lint-ubuntu-latest/status.json".to_owned();
        proof.coverage.selection = evidence_client::contracts::Selection::Tests { filter: None, listing: "status-alpha-lint-ubuntu-latest/status.json".to_owned() };
    }).contains("not a member of this cell's artifacts"));
    assert!(refused(|proof| proof.coverage.references[0].bytes += 1).contains("absent or differ"));
}

#[test]
fn a_version_2_envelope_is_collected_with_its_proof_bound_to_the_run_collection() {
    let collected = collect(&observing(vec![("observation.json", emit_v2(Some(&hosted_proof())).expect("v2"))]), None).expect("collected");
    assert_eq!(collected.rejected, Vec::<String>::new());
    let group = &collected.groups[0];
    let id = &group.observation_ids[0];
    let proof = &group.attempt_proofs[id];
    let collection = evidence_client::canonical::identity(std::str::from_utf8(&group.collection).expect("UTF-8"));
    assert_eq!(proof.binding.original, evidence_client::contracts::OriginalContext::Collection(collection));
    assert_eq!(group.proof_members[LISTING_MEMBER], EXPECTED.as_bytes());
    assert!(published_keys(&collected, &EmptyTree).iter().any(|key| key.starts_with("rb/prs/9/alpha/ubuntu-latest/L1/")));
}

#[test]
fn hosted_proof_map_shapes_and_members_are_refused_per_envelope() {
    let v2 = emit_v2(Some(&hosted_proof())).expect("v2");
    let id = serde_json::from_slice::<Value>(&v2).expect("JSON")["observation"]["observation_id"].as_str().expect("ID").to_owned();
    let entry = serde_json::from_slice::<Value>(&v2).expect("JSON")["attempt_proofs"][&id].clone();
    let at_proof = |edit: fn(&mut Value)| {
        let id = id.clone();
        move |value: &mut Value| edit(&mut value["attempt_proofs"][&id])
    };
    let cases: Vec<ShapeCase> = vec![
        ("null map", "/attempt_proofs", Box::new(|value: &mut Value| value["attempt_proofs"] = Value::Null)),
        ("missing map", "needs exactly attempt_proofs", Box::new(|value: &mut Value| { value.as_object_mut().expect("object").remove("attempt_proofs"); })),
        ("map on version 1", "not an observation envelope", Box::new(|value: &mut Value| value["schema_version"] = json!(1))),
        ("unknown version", "is not 1 or 2", Box::new(|value: &mut Value| value["schema_version"] = json!(3))),
        ("malformed ID", "/attempt_proofs/XYZ", Box::new(move |value: &mut Value| value["attempt_proofs"] = json!({"XYZ": entry}))),
        ("orphan ID", "does not retain", Box::new({
            let id = id.clone();
            move |value: &mut Value| {
                let proof = value["attempt_proofs"].as_object_mut().expect("map").remove(&id).expect("entry");
                value["attempt_proofs"]["e".repeat(64)] = proof;
            }
        })),
        ("binding mismatch", "/binding", Box::new(at_proof(|proof| proof["binding"]["original"]["collection_id"] = json!("f".repeat(64))))),
        ("missing member", "is absent or differs from the attempt proof", Box::new(at_proof(|proof| {
            let absent = "junit-alpha-L1-ubuntu-latest/absent.json";
            proof["coverage"]["references"][0]["name"] = json!(absent);
            proof["coverage"]["selection"]["listing"] = json!(absent);
        }))),
        ("tampered member", "is absent or differs from the attempt proof", Box::new(at_proof(|proof| {
            proof["coverage"]["references"][0]["sha256"] = json!("d".repeat(64));
        }))),
    ];
    for (name, wanted, edit) in cases {
        let collected = rejected(&observing(vec![("observation.json", edited(&v2, edit))]));
        assert!(collected.rejected.iter().any(|reason| reason.contains(wanted)), "{name}: {:?}", collected.rejected);
        assert_eq!(observations(&collected), 0, "{name}");
    }
}

#[test]
fn an_equal_duplicate_hosted_proof_collapses_and_a_conflicting_one_is_rejected() {
    let v2 = emit_v2(Some(&hosted_proof())).expect("v2");
    let collected = collect(&observing(vec![("a.json", v2.clone()), ("b.json", v2.clone())]), None).expect("collected");
    assert_eq!(collected.rejected, Vec::<String>::new());
    assert_eq!((observations(&collected), collected.groups[0].attempt_proofs.len()), (1, 1));

    let mut other = hosted_proof();
    other.execution.tools.rust = Some("1.92.0".to_owned());
    let conflicting = emit_v2(Some(&other)).expect("v2");
    let collected = collect(&observing(vec![("a.json", v2), ("b.json", conflicting)]), None).expect("collected");
    assert!(collected.rejected.iter().any(|reason| reason.contains("differs from another envelope's")), "{:?}", collected.rejected);
    assert_eq!((observations(&collected), collected.groups[0].attempt_proofs.len()), (1, 1));
}

// --- capture: hosted producers' attempt proofs ----------------------------------

use evidence_client::contracts::{
    ArchiveProof, ArchiveVerdict, CellRecord, CheckOutcome, Document as _, ExecutionMode, Isolation, OriginalContext,
    ReferenceKind, Selection, ToolVersion, Tools,
};
use evidence_client::hosted::{
    ATTEMPT_PROOF_FILE, CommandProofRequest, attempt_proof_artifact, HostedCapture, captured_command_proof, captured_test_proof, proof_document,
};
use evidence_client::recording::capture::{
    self, ActualBuild, BeginRequest, CheckoutFacts, CheckoutInspector, HostFacts, HostPlatform,
};
use evidence_client::{CellKey, CellState, VerificationRequest};

const FAILING: &str = "<testsuites><testsuite name=\"alpha\" tests=\"2\" failures=\"1\" errors=\"0\" skipped=\"0\"><testcase classname=\"alpha\" name=\"one\"/><testcase classname=\"alpha\" name=\"two\"><failure message=\"broken\"/></testcase></testsuite></testsuites>";
const WSL2: &str = "wsl2-ubuntu";

/// A clean disposable checkout of [`HEAD`].
struct Clean;

impl CheckoutInspector for Clean {
    fn inspect(&self, _: &Path, _: &ObjectId) -> Result<CheckoutFacts, EvidenceError> {
        Ok(CheckoutFacts {
            head: Some(ObjectId(HEAD.into())),
            tree: Some(ObjectId(TREE.into())),
            expected_tree: Some(ObjectId(TREE.into())),
            ..CheckoutFacts::default()
        })
    }
}

/// An x86_64 Linux host, inside WSL2 when `.0`.
struct Linux(bool);

impl HostFacts for Linux {
    fn platform(&self) -> Result<HostPlatform, EvidenceError> {
        HostPlatform::new("linux", self.0, "x86_64")
    }
}

/// [`plan_value`] with the four environment contracts and alpha's WSL2 L1.
fn proof_plan() -> Vec<u8> {
    let mut plan = plan_value();
    plan["environments"] = crate::execution::environments();
    plan["cells"][1]["companions"] = json!([{"name": "ui-suite"}]);
    plan["cells"].as_array_mut().expect("cells").push(json!({"package": "alpha", "environment": WSL2, "gate": "L1", "reusable": true}));
    serde_json::to_vec(&plan).expect("plan")
}

fn parsed_plan(bytes: &[u8]) -> evidence_client::qualification::Plan {
    evidence_client::qualification::Plan::from_value(&load_strict(bytes, usize::MAX).expect("plan"), "plan.json").expect("a valid plan")
}

fn completion_in(environment: &str, gate: &str) -> Vec<u8> {
    let mut record: Value = serde_json::from_slice(&completion(gate, if gate == "L1" { &["L1/alpha.xml"] } else { &[] })).expect("record");
    record["environment"] = json!(environment);
    serde_json::to_vec_pretty(&record).expect("record")
}

/// One hosted cell's attempt: its capture session, staged reports, and
/// the outputs its producer uploads.
struct Attempt {
    temp: tempfile::TempDir,
    environment: &'static str,
    capture: HostedCapture,
    passed: bool,
}

impl Attempt {
    /// Binds alpha's L1 (or `gate`) on `environment` before the gate, as
    /// `capture begin` does on the runner.
    fn begin(environment: &'static str, gate: &str, mode: ExecutionMode, archive: Option<ArchiveVerdict>, passed: bool) -> Self {
        let temp = tempfile::tempdir().expect("attempt");
        std::fs::create_dir_all(temp.path().join("checkout")).expect("checkout");
        let request = BeginRequest {
            plan: proof_plan(),
            native_environment: None,
            cells: vec![CellKey { package: "alpha".into(), environment: environment.into(), gate: gate.into() }],
            mode,
            checkout: temp.path().join("checkout"),
            isolation: Isolation::DisposableCheckout,
            predecessors: Vec::new(),
            filters: Default::default(),
            features: None,
            outputs: vec!["target".into()],
            staging: temp.path().join("staging"),
        };
        let session = capture::begin(&request, &Clean, &Linux(environment == WSL2)).expect("bound");
        let capture = HostedCapture {
            staging: session.staging().to_path_buf(),
            session: session.id().to_owned(),
            tools: Tools { rust: Some("rustc 1.97.1".into()), nextest: (gate == "L1").then(|| "0.9.100".into()), others: Vec::new() },
            build: ActualBuild {
                target: "x86_64-unknown-linux-gnu".into(),
                profile: "test".into(),
                flags: Vec::new(),
                config_sha256: capture::cargo_config_identity(&Json::Array(Vec::new())).expect("identity"),
                linker: "cc".into(),
            },
            archive: archive.map(|verdict| ArchiveProof { verdict, build_key: "a1a1a1a1a1a1a1a1".into(), archive_sha256: "e".repeat(64) }),
        };
        let attempt = Self { temp, environment, capture, passed };
        attempt.stage();
        attempt
    }

    fn path(&self, name: &str) -> std::path::PathBuf {
        self.temp.path().join(name)
    }

    fn report(&self) -> &'static str {
        if self.passed { REPORT } else { FAILING }
    }

    fn stage(&self) {
        let stage = self.path("stage");
        std::fs::create_dir_all(stage.join("L1")).expect("stage");
        std::fs::write(stage.join("L1/alpha.xml"), self.report()).expect("report");
        std::fs::write(stage.join("expected-L1.json"), EXPECTED).expect("listing");
        let record = json!({
            "tier": "L1", "package": "alpha", "xml": "L1/alpha.xml", "exit_code": if self.passed { 0 } else { 100 },
            "environment": self.environment, "duration_s": 3, "report_present": true,
        });
        std::fs::write(stage.join("manifest.jsonl"), format!("{record}\n")).expect("manifest");
        if self.passed {
            std::fs::write(self.path("completion.json"), completion_in(self.environment, "L1")).expect("completion");
        }
    }

    fn run() -> RunContext {
        RunContext { run_id: RUN.to_string(), attempt: 1, workflow: WORKFLOW_PATH.to_owned(), host_os: "Linux".into(), host_kernel: "Linux 6".into() }
    }

    /// The envelope `hosted emit --envelope-version 2` writes after
    /// capturing the attempt's proof, and that proof.
    fn emit(&self) -> (Vec<u8>, Option<evidence_client::contracts::AttemptProof>) {
        let plan = proof_plan();
        let stage = self.path("stage");
        let completion = self.path("completion.json");
        let run = Self::run();
        let cell = format!("alpha/{}/L1", self.environment);
        let request = EmitRequest {
            plan: &plan,
            cell: &cell,
            stage: &stage,
            completion: self.passed.then_some(completion.as_path()),
            status: None,
            gate_outcome: if self.passed { "success" } else { "failure" },
            run: &run,
            checkout: &ObjectId(HEAD.to_owned()),
        };
        let captured = ready(captured_test_proof(&request, &MainHistory::reachable(), &self.capture, &Clean)).expect("captured");
        let envelope = ready(build_envelope_with(&request, &MainHistory::reachable(), EnvelopeGeneration::V2 { attempt_proof: captured.proof.as_ref() }))
            .expect("an envelope");
        (envelope, captured.proof)
    }

    /// `main`'s post-merge run whose only cell is this attempt's, its
    /// observation artifact holding `envelope`.
    fn run_of(&self, envelope: Vec<u8>) -> Scenario {
        let environment = self.environment;
        let mut scenario = on_branch(scenario(), "push", "main");
        let owned = |pairs: &[(&str, &[u8])]| pairs.iter().map(|(name, bytes)| ((*name).to_owned(), bytes.to_vec())).collect::<Members>();
        let mut artifacts = vec![
            ("ci-resolved-plan".to_owned(), owned(&[("resolved-plan.json", &proof_plan())])),
            (format!("observation-alpha-L1-{environment}"), owned(&[("observation.json", &envelope)])),
            (format!("junit-alpha-L1-{environment}"), owned(&[("L1/alpha.xml", self.report().as_bytes()), ("expected-L1.json", EXPECTED.as_bytes())])),
        ];
        if self.passed {
            artifacts.push((format!("completion-alpha-L1-{environment}"), owned(&[("completion.json", &completion_in(environment, "L1"))])));
        }
        scenario.artifacts = artifacts;
        scenario
    }
}

fn collect_main(scenario: &Scenario) -> Collected {
    collect_with(scenario, None, &MainHistory::reachable()).expect("collected")
}

/// Publishes `collected` to a fresh store, which it returns.
fn publish(collected: &Collected) -> Arc<MemoryStore> {
    let store = Arc::new(MemoryStore::new());
    let temp = tempfile::tempdir().expect("evidence dir");
    let pending = PendingStore::open(&temp.path().join("evidence"), &RepositoryContext::rusty_biscuit()).expect("pending");
    for outcome in ready(publish_collected(collected, &client(store.clone()), &MainHistory::reachable(), &pending, &temp.path().join("scratch"))) {
        assert_eq!(outcome.result.expect("published").status, BundleStatus::Published);
    }
    store
}

/// The cell record stored for `cell` (alpha's on `environment`).
fn stored_record(store: &MemoryStore, environment: &str, gate: &str) -> CellRecord {
    let prefix = format!("rb/revisions/main/alpha/{environment}/{gate}/");
    let keys: Vec<String> = store.keys().into_iter().filter(|key| key.starts_with(&prefix)).collect();
    let [key] = keys.as_slice() else { panic!("one revision under {prefix}: {:?}", store.keys()) };
    CellRecord::load(&store.bytes(key).expect("the revision")).expect("a cell record")
}

/// `main`'s decision of alpha's L1 on `environment`, and its reasons.
fn decided(store: Arc<MemoryStore>, environment: &str) -> (CellState, Option<ExecutionMode>, Vec<String>) {
    decided_in(store, environment, &proof_plan())
}

/// [`decided`] against `plan`.
fn decided_in(store: Arc<MemoryStore>, environment: &str, plan: &[u8]) -> (CellState, Option<ExecutionMode>, Vec<String>) {
    let request = VerificationRequest::every_cell(RepositoryContext::rusty_biscuit(), Scope::Main, ObjectId(HEAD.to_owned()), parsed_plan(plan))
        .expect("request");
    let result = ready(client(store).evaluate(&request)).expect("evaluates");
    let wanted = CellKey { package: "alpha".into(), environment: environment.into(), gate: "L1".into() };
    let decision = result.decisions.iter().find(|decision| decision.cell == wanted).expect("decided");
    let mode = result.accepted_evidence.iter().find(|accepted| accepted.cell == wanted).and_then(|accepted| accepted.execution);
    (decision.state, mode, decision.reasons.clone())
}

/// Alpha's passing L1 on ubuntu-latest captured natively at a host
/// (`run` keeps the local and rig attempts apart) and staged as a
/// capture bundle, then appended as the hook or a rig does.
fn captured_bundle(run: &str) -> Arc<MemoryStore> {
    let attempt = Attempt::begin("ubuntu-latest", "L1", ExecutionMode::Native, None, true);
    let plan = parsed_plan(&proof_plan());
    let identity = ready(evidence_client::recording::staged::cell_identity(&EmptyTree, &plan, None, &ObjectId(HEAD.to_owned()), "alpha", "L1"))
        .expect("the plan's identity");
    let root = attempt.path("run");
    std::fs::create_dir_all(&root).expect("run root");
    std::fs::write(root.join("alpha-L1.xml"), REPORT).expect("report");
    std::fs::write(root.join("alpha-L1.expected.json"), EXPECTED).expect("listing");
    let observed = crate::recording::observation(&crate::recording::Observed {
        identity: &identity,
        run,
        ..crate::recording::Observed::new("alpha", "pass", REPORT.as_bytes())
    });
    let collection = json!({"schema_version": 3, "environment": "ubuntu-latest", "head": HEAD, "tree": TREE, "observations": [observed]});
    let request = capture::FinishRequest {
        staging: attempt.capture.staging.clone(),
        session: attempt.capture.session.clone(),
        context: RepositoryContext::rusty_biscuit(),
        scope: Scope::Main,
        reference: "refs/heads/main".into(),
        collection: Some(collection.to_string().into_bytes()),
        commands: Vec::new(),
        run_root: root,
        outcome: capture::AttemptOutcome::Completed,
        tools: attempt.capture.tools.clone(),
        build: attempt.capture.build.clone(),
        archive: None,
        companions: Vec::new(),
        writes: capture::ProofWrites::AttemptProof,
        retried: Vec::new(),
    };
    let pending = PendingStore::open(&attempt.path("evidence"), &RepositoryContext::rusty_biscuit()).expect("pending");
    let finished = ready(capture::finish(&request, &Clean, &EmptyTree, &evidence_client::recording::NativeFiles, &pending)).expect("finished");
    assert_eq!(finished.proofs.len(), 1, "{:?}", finished.unproved);
    let store = Arc::new(MemoryStore::new());
    assert_eq!(ready(client(store.clone()).append(&finished.bundle)).expect("appended").status, BundleStatus::Published);
    store
}

#[test]
fn the_same_complete_work_from_a_hosted_rig_or_local_source_earns_the_same_qualification() {
    let hosted = Attempt::begin("ubuntu-latest", "L1", ExecutionMode::Native, None, true);
    let (envelope, proof) = hosted.emit();
    let proof = proof.expect("a passing attempt is proved");
    assert_eq!(
        proof.coverage.references.iter().map(|reference| reference.name.as_str()).collect::<Vec<_>>(),
        [LISTING_MEMBER],
        "the hosted proof cites the junit artifact's listing member"
    );
    let collected = collect_main(&hosted.run_of(envelope));
    assert_eq!(collected.rejected, Vec::<String>::new());
    let store = publish(&collected);
    let record = stored_record(&store, "ubuntu-latest", "L1");
    assert_eq!(record.generation(), 2);
    let id = &collected.groups[0].observation_ids[0];
    assert!(
        record.attachments().iter().any(|attachment| attachment.observation_id == *id
            && attachment.reference_kind == ReferenceKind::AttemptProofMember
            && attachment.original_reference == LISTING_MEMBER),
        "the cited member is bound by an attempt-proof-member attachment"
    );
    let hosted = decided(store, "ubuntu-latest");

    let local = decided(captured_bundle("local1"), "ubuntu-latest");
    let rig = decided(captured_bundle("rig1"), "ubuntu-latest");
    assert_eq!(hosted, (CellState::Accepted, Some(ExecutionMode::Native), hosted.2.clone()), "{hosted:?}");
    assert_eq!((local.0, local.1), (hosted.0, hosted.1), "local: {local:?}");
    assert_eq!((rig.0, rig.1), (hosted.0, hosted.1), "rig: {rig:?}");
}

#[test]
fn a_relocated_archive_qualifies_only_when_its_verification_accepted_it() {
    let verified = Attempt::begin(WSL2, "L1", ExecutionMode::Archive, Some(ArchiveVerdict::Verified), true);
    let (envelope, _) = verified.emit();
    let state = decided(publish(&collect_main(&verified.run_of(envelope))), WSL2);
    assert_eq!((state.0, state.1), (CellState::Accepted, Some(ExecutionMode::Archive)), "{state:?}");

    let rejected = Attempt::begin(WSL2, "L1", ExecutionMode::Archive, Some(ArchiveVerdict::Rejected), true);
    let (envelope, _) = rejected.emit();
    let state = decided(publish(&collect_main(&rejected.run_of(envelope))), WSL2);
    assert_ne!(state.0, CellState::Accepted, "{state:?}");
    assert!(state.2.iter().any(|reason| reason.contains("execution-archive")), "{state:?}");

    // A guest that ran natively relocated nothing it verified.
    let native = Attempt::begin(WSL2, "L1", ExecutionMode::Native, None, true);
    let (envelope, _) = native.emit();
    let state = decided(publish(&collect_main(&native.run_of(envelope))), WSL2);
    assert_ne!(state.0, CellState::Accepted, "{state:?}");
    assert!(state.2.iter().any(|reason| reason.contains("execution-mode")), "{state:?}");
}

#[test]
fn a_failed_gate_records_a_retained_failing_proof() {
    let failed = Attempt::begin("ubuntu-latest", "L1", ExecutionMode::Native, None, false);
    let (envelope, proof) = failed.emit();
    let proof = proof.expect("a failed attempt keeps its proof");
    assert_eq!(proof.checkout.after.tree, CheckOutcome::Unchecked, "nothing completed, so nothing was checked after");
    let collected = collect_main(&failed.run_of(envelope));
    assert_eq!(collected.rejected, Vec::<String>::new());
    let record = stored_record(&publish(&collected), "ubuntu-latest", "L1");
    let id = &collected.groups[0].observation_ids[0];
    assert_eq!(record.generation(), 2);
    assert!(record.attempt_proofs().contains_key(id), "the failing observation keeps its proof");
}

// --- a companion-only (Bash-only) cell ---------------------------------------

const CASE_LISTING: &str = "companions/L1/alpha/companions-expected.json";
const CASE_RESULTS: &str = "companions/L1/alpha/companions.json";

/// The companion record of alpha's `sweep` check on `environment`, with
/// its attachment's `cases`.
fn sweep_record(environment: &str, cases: &[&str]) -> Value {
    json!({
        "name": "sweep", "recipe": "bash scripts/sweep-tests.sh", "environment": environment, "counts": null,
        "counts_reason": "a maintenance suite reports one result per listed case",
        "maintenance": {"cases": cases, "inputs": ["scripts/sweep.sh"]},
    })
}

/// A version-13 plan whose two cells are alpha's companion-only L1 on
/// ubuntu-latest and on WSL2, each running the registered `sweep` check
/// with `cases` and no Cargo work, as the planner writes a sweep-only push:
/// native requirement rows with no profile, beside the four environment
/// contracts and the committed toolchain.
fn companion_plan_with(cases: &[&str]) -> Vec<u8> {
    let mut environments = crate::execution::environments().as_array().expect("environments").clone();
    environments.sort_by(|left, right| left["name"].as_str().cmp(&right["name"].as_str()));
    let on = [("ubuntu-latest"), (WSL2)];
    let cells: Vec<Value> = on
        .iter()
        .map(|environment| {
            json!({
                "package": "alpha", "environment": environment, "gate": "L1", "reusable": true, "execution": "execute",
                "companions_only": true, "target_kinds": [], "companions": [sweep_record(environment, cases)],
            })
        })
        .collect();
    let requirements: Vec<Value> = on
        .iter()
        .map(|environment| {
            json!({
                "package": "alpha", "area": "alpha", "environment": environment, "gate": "L1",
                "coverage": {
                    "mode": "native", "target_kinds": [], "features": "", "companions": ["sweep"], "gap": null,
                    "companions_only": true, "invocation": {"check_args": "-p alpha", "runner_tools": []},
                },
            })
        })
        .collect();
    let plan = json!({
        "schema_version": 13, "head": HEAD, "base": "a".repeat(40), "packages": [{"package": "alpha"}],
        "cells": cells, "environments": environments.clone(), "reporting_environments": environments,
        "reporting_requirements": requirements, "fresh_output_guards": [],
        "rust_toolchain": crate::execution::TOOLCHAIN,
    });
    serde_json::to_vec(&plan).expect("plan")
}

fn companion_plan() -> Vec<u8> {
    companion_plan_with(&["one", "two"])
}

/// A Bash-only row's attempt on `environment`: captured with `--mode
/// native` and only the tools `capture observe --tools-only` reports (no
/// compiler, target, or nextest), its case listing and results staged, its
/// completion record (no nextest version) and status written.
struct CompanionAttempt {
    temp: tempfile::TempDir,
    environment: &'static str,
    capture: HostedCapture,
    listing: Vec<u8>,
    results: Vec<u8>,
    completion: Vec<u8>,
    status: Vec<u8>,
    head: ObjectId,
}

impl CompanionAttempt {
    fn begin() -> Self {
        Self::on("ubuntu-latest")
    }

    fn on(environment: &'static str) -> Self {
        let temp = tempfile::tempdir().expect("attempt");
        std::fs::create_dir_all(temp.path().join("checkout")).expect("checkout");
        let key = CellKey { package: "alpha".into(), environment: environment.into(), gate: "L1".into() };
        let request = BeginRequest {
            plan: companion_plan(),
            native_environment: None,
            cells: vec![key.clone()],
            mode: ExecutionMode::Native,
            checkout: temp.path().join("checkout"),
            isolation: Isolation::DisposableCheckout,
            predecessors: Vec::new(),
            filters: Default::default(),
            features: None,
            outputs: vec!["target".into()],
            staging: temp.path().join("staging"),
        };
        let session = capture::begin(&request, &Clean, &Linux(environment == WSL2)).expect("a Bash-only cell binds");
        assert!(session.reusable(), "a native Bash-only session is not refused on WSL2: {:?}", session.preflight());
        let capture = HostedCapture {
            staging: session.staging().to_path_buf(),
            session: session.id().to_owned(),
            tools: Tools { rust: None, nextest: None, others: vec![ToolVersion { name: "jq".into(), version: "1.7.1".into() }] },
            build: ActualBuild {
                target: String::new(),
                profile: String::new(),
                flags: Vec::new(),
                config_sha256: capture::cargo_config_identity(&Json::Array(Vec::new())).expect("identity"),
                linker: String::new(),
            },
            archive: None,
        };
        let identity = parsed_plan(&companion_plan()).cell(&key).expect("planned").companions[0].identity.clone();
        let cell = format!("alpha/{environment}/L1");
        let listing = serde_json::to_vec(&json!({"cell": cell, "suites": {"sweep": {
            "identity": identity, "recipe": "bash scripts/sweep-tests.sh", "cases": ["one", "two"]}}}))
        .expect("listing");
        let results = serde_json::to_vec(&json!({"sweep": {
            "cell": cell, "identity": identity, "outcome": "success", "duration_s": 0.5,
            "counts": {"total": 2, "passed": 2, "failed": 0, "skipped": 0, "errored": 0},
            "cases": {"one": {"outcome": "pass", "duration_s": 0.25}, "two": {"outcome": "pass", "duration_s": 0.25}},
        }}))
        .expect("results");
        let mut record: Value = serde_json::from_slice(&completion("L1", &[CASE_RESULTS])).expect("record");
        record["environment"] = json!(environment);
        record.as_object_mut().expect("record").remove("nextest_version");
        let completion = serde_json::to_vec_pretty(&record).expect("record");
        let status = serde_json::to_vec(&json!({
            "package": "alpha", "job": "L1", "environment": environment, "result": "success",
            "companions": {"sweep": {"outcome": "success", "duration_s": 0.5}},
        }))
        .expect("status");
        let attempt = Self { temp, environment, capture, listing, results, completion, status, head: ObjectId(HEAD.to_owned()) };
        attempt.write_status(&attempt.status.clone());
        for (relative, bytes) in [
            (format!("stage/{CASE_LISTING}"), &attempt.listing),
            (format!("stage/{CASE_RESULTS}"), &attempt.results),
            ("completion.json".to_owned(), &attempt.completion),
        ] {
            let path = attempt.temp.path().join(relative);
            std::fs::create_dir_all(path.parent().expect("parent")).expect("directory");
            std::fs::write(path, bytes).expect("write");
        }
        attempt
    }

    /// Replaces the producer status the capture and the upload read.
    fn write_status(&self, bytes: &[u8]) {
        std::fs::write(self.temp.path().join("status.json"), bytes).expect("status");
    }

    fn cell(&self) -> String {
        format!("alpha/{}/L1", self.environment)
    }

    /// `hosted emit --envelope-version 2` with the capture's facts: the
    /// envelope carrying the proof as `edit` leaves it, the proof the
    /// capture recorded, and why the capture recorded none.
    fn emit_with(
        &self,
        edit: impl FnOnce(&mut Option<evidence_client::contracts::AttemptProof>),
    ) -> (Vec<u8>, Option<evidence_client::contracts::AttemptProof>, Vec<String>) {
        let plan = companion_plan();
        let (stage, completion, status) =
            (self.temp.path().join("stage"), self.temp.path().join("completion.json"), self.temp.path().join("status.json"));
        let run = Attempt::run();
        let cell = self.cell();
        let request = EmitRequest {
            plan: &plan,
            cell: &cell,
            stage: &stage,
            completion: Some(&completion),
            status: Some(&status),
            gate_outcome: "success",
            run: &run,
            checkout: &self.head,
        };
        let captured = ready(captured_test_proof(&request, &MainHistory::reachable(), &self.capture, &Clean)).expect("captured");
        let mut carried = captured.proof.clone();
        edit(&mut carried);
        let envelope = ready(build_envelope_with(&request, &MainHistory::reachable(), EnvelopeGeneration::V2 { attempt_proof: carried.as_ref() }))
            .expect("an envelope");
        (envelope, captured.proof, captured.unproved)
    }

    fn emit(&self) -> (Vec<u8>, Option<evidence_client::contracts::AttemptProof>, Vec<String>) {
        self.emit_with(|_| {})
    }

    /// `main`'s run whose only cell is this attempt's; its junit artifact
    /// holds the staged `members` of the case listing and results.
    fn run_with(&self, envelope: Vec<u8>, members: &[&str]) -> Scenario {
        let environment = self.environment;
        let mut scenario = on_branch(scenario(), "push", "main");
        let owned = |pairs: &[(&str, &[u8])]| pairs.iter().map(|(name, bytes)| ((*name).to_owned(), bytes.to_vec())).collect::<Members>();
        let status = std::fs::read(self.temp.path().join("status.json")).expect("status");
        let staged: Vec<(&str, &[u8])> = [(CASE_LISTING, self.listing.as_slice()), (CASE_RESULTS, self.results.as_slice())]
            .into_iter()
            .filter(|(name, _)| members.contains(name))
            .collect();
        scenario.artifacts = vec![
            ("ci-resolved-plan".to_owned(), owned(&[("resolved-plan.json", &companion_plan())])),
            (format!("observation-alpha-L1-{environment}"), owned(&[("observation.json", &envelope)])),
            (format!("junit-alpha-L1-{environment}"), owned(&staged)),
            (format!("completion-alpha-L1-{environment}"), owned(&[("completion.json", &self.completion)])),
            (format!("status-alpha-L1-{environment}"), owned(&[("status.json", &status)])),
        ];
        scenario
    }

    fn run_of(&self, envelope: Vec<u8>) -> Scenario {
        self.run_with(envelope, &[CASE_LISTING, CASE_RESULTS])
    }

    /// The version-13 decision of this attempt's cell after its run is
    /// collected and published, against `plan`.
    fn decided(&self, envelope: Vec<u8>, plan: &[u8]) -> (CellState, Option<ExecutionMode>, Vec<String>) {
        let collected = collect_main(&self.run_of(envelope));
        assert_eq!(collected.rejected, Vec::<String>::new());
        decided_in(publish(&collected), self.environment, plan)
    }
}

#[test]
fn a_bash_only_cell_earns_a_toolchain_free_attempt_proof_that_qualifies_under_version_13() {
    for environment in ["ubuntu-latest", WSL2] {
        let attempt = CompanionAttempt::on(environment);
        let (envelope, proof, unproved) = attempt.emit();
        assert_eq!(unproved, Vec::<String>::new(), "{environment}");
        let proof = proof.expect("a Bash-only cell's attempt is proved");
        let execution = &proof.execution;
        assert!(execution.toolchain_free(), "{environment}: {execution:?}");
        assert_eq!((execution.mode, execution.tools.nextest.as_deref(), execution.archive.as_ref()), (ExecutionMode::Native, None, None));
        assert_eq!(execution.platform.wsl2, environment == WSL2, "the proof keeps the host it ran on");
        let listing = format!("junit-alpha-L1-{environment}/{CASE_LISTING}");
        assert!(
            matches!(&proof.coverage.selection, evidence_client::contracts::Selection::Tests { filter: None, listing: named } if *named == listing),
            "{environment}: {:?}",
            proof.coverage.selection
        );
        assert!(proof.coverage.references.iter().any(|reference| reference.name == listing), "the case listing is cited");
        assert_eq!(proof.coverage.companions.iter().map(|companion| (companion.name.as_str(), companion.outcome.as_str())).collect::<Vec<_>>(), [("sweep", "pass")]);
        let document: Value = serde_json::from_slice(&envelope).expect("envelope");
        assert_eq!(document["observation"]["proof"]["expected_listing_digest"], json!(biscuit_hash::sha256_hash_bytes(&attempt.listing)));
        assert_eq!(document["observation"]["reports"][0]["path"], json!(CASE_RESULTS));

        // Emitted, stored, then qualified on its own environment.
        let collected = collect_main(&attempt.run_of(envelope.clone()));
        assert_eq!(collected.rejected, Vec::<String>::new(), "{environment}");
        let id = collected.groups[0].observation_ids[0].clone();
        let store = publish(&collected);
        let revisions: Vec<String> = store
            .keys()
            .into_iter()
            .filter(|key| key.starts_with(&format!("rb/revisions/main/alpha/{environment}/L1/")))
            .collect();
        assert!(!revisions.is_empty(), "{environment}");
        for key in &revisions {
            let record = CellRecord::load(&store.bytes(key).expect("the revision")).expect("a cell record");
            assert_eq!(record.generation(), 2, "{key}");
            assert!(record.attempt_proof(&id).is_some_and(|stored| stored.execution.toolchain_free()), "{key}");
        }
        let state = decided_in(store, environment, &companion_plan());
        assert_eq!((state.0, state.1), (CellState::Accepted, Some(ExecutionMode::Native)), "{environment}: {state:?}");
    }
}

type ProofEdit = fn(&mut evidence_client::contracts::AttemptProof);

/// Each edit is applied to a passing Bash-only proof on `environment`, which
/// must then be refused with a reason starting with `code`.
fn assert_refused_after(edits: &[(&'static str, &str, ProofEdit)]) {
    let plan = companion_plan();
    for &(environment, code, edit) in edits {
        let attempt = CompanionAttempt::on(environment);
        let (envelope, _, _) = attempt.emit_with(|proof| edit(proof.as_mut().expect("proved")));
        let state = attempt.decided(envelope, &plan);
        assert_ne!(state.0, CellState::Accepted, "{environment} {code}: {state:?}");
        assert!(state.2.iter().any(|reason| reason.starts_with(code)), "{environment} {code}: {state:?}");
    }
}

#[test]
fn a_bash_only_proof_still_binds_its_platform() {
    assert_refused_after(&[
        (WSL2, "execution-platform", |proof| proof.execution.platform.wsl2 = false),
        ("ubuntu-latest", "execution-platform", |proof| proof.execution.platform.os = "macos".into()),
    ]);
}

#[test]
fn a_bash_only_proof_still_binds_its_checkout_and_selection() {
    use evidence_client::contracts::CheckOutcome as Check;
    assert_refused_after(&[
        ("ubuntu-latest", "execution-checkout", |proof| proof.checkout.after.tracked = Check::Fail),
        ("ubuntu-latest", "execution-filter", |proof| {
            if let evidence_client::contracts::Selection::Tests { filter, .. } = &mut proof.coverage.selection {
                *filter = Some(crate::common::test_input("test(=one)"));
            }
        }),
    ]);
}

#[test]
fn a_bash_only_cell_without_its_proof_its_check_or_its_cases_is_not_proved() {
    let plan = companion_plan();
    // Without an attempt proof a reporting plan still proves nothing.
    let attempt = CompanionAttempt::begin();
    let (envelope, _, _) = attempt.emit_with(|proof| *proof = None);
    let state = attempt.decided(envelope, &plan);
    assert_ne!(state.0, CellState::Accepted, "{state:?}");
    assert!(state.2.iter().any(|reason| reason.contains("carries no attempt proof")), "{state:?}");

    // A status that records no run of the planned check proves no companion.
    let attempt = CompanionAttempt::begin();
    attempt.write_status(&serde_json::to_vec(&json!({
        "package": "alpha", "job": "L1", "environment": "ubuntu-latest", "result": "success",
    })).expect("status"));
    let (envelope, proof, unproved) = attempt.emit();
    assert!(unproved.iter().any(|reason| reason.contains("sweep")), "{unproved:?}");
    assert!(proof.is_some_and(|proof| proof.coverage.companions.is_empty()));
    let state = attempt.decided(envelope, &plan);
    assert!(state.2.iter().any(|reason| reason.starts_with("execution-companions")), "{state:?}");

    // A plan whose attachment names other cases is not what this run proved.
    let attempt = CompanionAttempt::begin();
    let (envelope, _, _) = attempt.emit();
    let state = attempt.decided(envelope, &companion_plan_with(&["one", "three"]));
    assert_ne!(state.0, CellState::Accepted, "{state:?}");

}

#[test]
fn a_bash_only_upload_missing_its_case_listing_is_refused_at_import() {
    let attempt = CompanionAttempt::begin();
    let (envelope, _, _) = attempt.emit();
    let collected = collect_main(&attempt.run_with(envelope, &[CASE_RESULTS]));
    assert!(!collected.rejected.is_empty(), "{collected:?}");
    assert_eq!(observations(&collected), 0);
}

#[test]
fn a_toolchain_free_proof_never_proves_a_cell_with_cargo_work() {
    let attempt = Attempt::begin("ubuntu-latest", "L1", ExecutionMode::Native, None, true);
    let plan = proof_plan();
    let stage = attempt.path("stage");
    let completion = attempt.path("completion.json");
    let run = Attempt::run();
    let request = EmitRequest {
        plan: &plan,
        cell: "alpha/ubuntu-latest/L1",
        stage: &stage,
        completion: Some(&completion),
        status: None,
        gate_outcome: "success",
        run: &run,
        checkout: &ObjectId(HEAD.to_owned()),
    };
    let captured = ready(captured_test_proof(&request, &MainHistory::reachable(), &attempt.capture, &Clean)).expect("captured");
    let mut proof = captured.proof.expect("proved");
    proof.execution.tools.rust = None;
    proof.execution.tools.nextest = None;
    proof.execution.platform.target = None;
    proof.execution.build = None;
    let envelope = ready(build_envelope_with(&request, &MainHistory::reachable(), EnvelopeGeneration::V2 { attempt_proof: Some(&proof) }))
        .expect("a toolchain-free proof is a valid proof");
    let state = decided(publish(&collect_main(&attempt.run_of(envelope))), "ubuntu-latest");
    assert_ne!(state.0, CellState::Accepted, "{state:?}");
    assert!(state.2.iter().any(|reason| reason.contains("records no Rust toolchain")), "{state:?}");
}

#[test]
fn a_hosted_proof_cites_no_nested_member_but_the_staged_case_files() {
    // A passing proof whose listing reference is renamed to `name`, with the
    // listing's bytes staged there: admitted exactly when `name` is a
    // member of this cell's artifacts.
    let attempt = Attempt::begin("ubuntu-latest", "L1", ExecutionMode::Native, None, true);
    let (_, proof) = attempt.emit();
    let proof = proof.expect("proved");
    let plan = proof_plan();
    let stage = attempt.path("stage");
    for directory in ["companions/L1/alpha", "companions/L1/beta"] {
        std::fs::create_dir_all(stage.join(directory)).expect("directory");
    }
    for member in [CASE_LISTING, CASE_RESULTS, "companions/L1/beta/companions-expected.json", "companions/L1/alpha/other.json"] {
        std::fs::write(stage.join(member), EXPECTED).expect("listing bytes");
    }
    let completion = attempt.path("completion.json");
    let run = Attempt::run();
    let request = EmitRequest {
        plan: &plan,
        cell: "alpha/ubuntu-latest/L1",
        stage: &stage,
        completion: Some(&completion),
        status: None,
        gate_outcome: "success",
        run: &run,
        checkout: &ObjectId(HEAD.to_owned()),
    };
    let emitted = |name: &str| {
        let mut renamed = proof.clone();
        renamed.coverage.references[0].name = name.to_owned();
        renamed.coverage.selection = Selection::Tests { filter: None, listing: name.to_owned() };
        ready(build_envelope_with(&request, &MainHistory::reachable(), EnvelopeGeneration::V2 { attempt_proof: Some(&renamed) }))
    };
    for admitted in [
        LISTING_MEMBER.to_owned(),
        format!("junit-alpha-L1-ubuntu-latest/{CASE_LISTING}"),
        format!("junit-alpha-L1-ubuntu-latest/{CASE_RESULTS}"),
    ] {
        emitted(&admitted).unwrap_or_else(|error| panic!("{admitted}: {error}"));
    }
    for forged in [
        format!("junit-alpha-L1-ubuntu-latest/companions/L1/alpha/../alpha/{}", "companions.json"),
        format!("junit-alpha-L1-ubuntu-latest/./{CASE_LISTING}"),
        format!("junit-alpha-L1-ubuntu-latest//{CASE_LISTING}"),
        "junit-alpha-L1-ubuntu-latest/companions/L1/beta/companions-expected.json".to_owned(),
        "junit-alpha-L1-ubuntu-latest/companions/L1/alpha/other.json".to_owned(),
        "junit-alpha-L1-ubuntu-latest/companions/lint/alpha/companions.json".to_owned(),
        format!("junit-alpha-lint-ubuntu-latest/{CASE_LISTING}"),
        format!("completion-alpha-L1-ubuntu-latest/{CASE_LISTING}"),
    ] {
        let error = emitted(&forged).expect_err(&forged);
        assert!(error.to_string().contains("not a member of this cell's artifacts"), "{forged}: {error}");
    }
}

#[test]
fn incomplete_or_forged_hosted_test_proofs_earn_nothing() {
    // A pass whose completion record is not in the run cannot be collected.
    let attempt = Attempt::begin("ubuntu-latest", "L1", ExecutionMode::Native, None, true);
    let (envelope, _) = attempt.emit();
    let mut missing = attempt.run_of(envelope.clone());
    missing.artifacts.retain(|(name, _)| !name.starts_with("completion-"));
    let collected = collect_main(&missing);
    assert!(collected.rejected.iter().any(|reason| reason.contains("absent or differs from the proof")), "{:?}", collected.rejected);
    assert_eq!(observations(&collected), 0);

    // A junit member that differs from the bytes the proof cites.
    let mut tampered = attempt.run_of(envelope.clone());
    tampered.artifacts[2].1[1].1 = b"{\"tampered\":true}".to_vec();
    let collected = collect_main(&tampered);
    assert_eq!(observations(&collected), 0, "{:?}", collected.rejected);

    // An envelope produced by another run is not this run's evidence.
    let other: Vec<u8> = edited(&envelope, |value| {
        value["observation"]["producer"]["run_id"] = json!("501");
        let body = lossless(&value["observation"]).as_object().expect("object").clone();
        let identified = evidence_client::hosted::with_identity(&body);
        value["observation"] = serde_json::from_str(&evidence_client::canonical::canonical(&identified)).expect("JSON");
    });
    let collected = collect_main(&attempt.run_of(other));
    assert!(collected.rejected.iter().any(|reason| reason.contains("belongs to another run")), "{:?}", collected.rejected);
    assert_eq!(observations(&collected), 0);
}

#[test]
fn a_version_1_run_still_writes_version_1_records() {
    let collected = collect_main(&on_branch(scenario(), "push", "main"));
    assert!(collected.groups.iter().all(|group| group.attempt_proofs.is_empty()));
    let store = publish(&collected);
    assert_eq!(stored_record(&store, "ubuntu-latest", "L1").generation(), 1);
    assert_eq!(stored_record(&store, "ubuntu-latest", "lint").generation(), 1);
}

/// Alpha's lint attempt on ubuntu-latest, captured: its status with
/// `result`, and the proof `hosted command-proof` writes for it.
fn lint_proof(result: &str, run: &str) -> (Vec<u8>, Vec<u8>) {
    let (status, proof, _) = lint_proof_in(result, run, 1);
    (status, proof)
}

/// [`lint_proof`] of `run`'s attempt `number`, and the completion record
/// that attempt wrote.
fn lint_proof_in(result: &str, run: &str, number: u64) -> (Vec<u8>, Vec<u8>, Vec<u8>) {
    let attempt = Attempt::begin("ubuntu-latest", "lint", ExecutionMode::Native, None, true);
    let status = serde_json::to_vec(&json!({
        "package": "alpha", "job": "lint", "environment": "ubuntu-latest", "result": result,
        "companions": {"ui-suite": {"outcome": if result == "success" { "success" } else { "failure" }, "duration_s": 1.0}},
    }))
    .expect("status");
    std::fs::write(attempt.path("status.json"), &status).expect("status");
    let mut record: Value = serde_json::from_slice(&completion("lint", &[])).expect("record");
    record["run"] = json!(run);
    record["attempt"] = json!(number);
    let record = serde_json::to_vec(&record).expect("record");
    std::fs::write(attempt.path("completion.json"), &record).expect("completion");
    let plan = proof_plan();
    let completion = (result == "success").then(|| attempt.path("completion.json"));
    let context = RunContext { run_id: run.to_owned(), attempt: number, ..Attempt::run() };
    let request = CommandProofRequest {
        plan: &plan,
        cell: "alpha/ubuntu-latest/lint",
        status: &attempt.path("status.json"),
        completion: completion.as_deref(),
        argv: vec!["just".into(), "_lint".into(), "alpha".into()],
        run: &context,
        checkout: &ObjectId(HEAD.to_owned()),
    };
    let captured = ready(captured_command_proof(&request, &MainHistory::reachable(), &attempt.capture, &Clean)).expect("captured");
    (status, proof_document(&captured.proof.expect("a finished command is proved")), record)
}

/// `main`'s run of [`scenario`] whose lint status artifact holds `status`
/// and, when given, whose lint proof artifact holds `proof`. A failed lint
/// leaves no completion record.
fn lint_run(status: &[u8], proof: Option<&[u8]>) -> Scenario {
    let mut scenario = on_branch(scenario(), "push", "main");
    scenario.artifacts.retain(|(name, _)| !name.ends_with("-L1-ubuntu-latest"));
    let failed = serde_json::from_slice::<Value>(status).expect("status")["result"] == "failure";
    let artifact = scenario.artifacts.iter_mut().find(|(name, _)| name == "status-alpha-lint-ubuntu-latest").expect("status artifact");
    artifact.1 = vec![("status.json".to_owned(), status.to_vec())];
    if failed {
        scenario.artifacts.retain(|(name, _)| name != "completion-alpha-lint-ubuntu-latest");
    }
    if let Some(proof) = proof {
        let name = attempt_proof_artifact("alpha", "lint", "ubuntu-latest");
        scenario.artifacts.push((name, vec![(ATTEMPT_PROOF_FILE.to_owned(), proof.to_vec())]));
    }
    scenario.artifacts[0].1[0].1 = proof_plan();
    scenario
}

#[test]
fn a_command_proof_travels_in_its_own_artifact_and_is_stored_with_its_command() {
    let (status, proof) = lint_proof("success", &RUN.to_string());
    let collected = collect_main(&lint_run(&status, Some(&proof)));
    assert_eq!(collected.rejected, Vec::<String>::new());
    let group = &collected.groups[0];
    let id = group.commands[0].observation.id().to_owned();
    let held = &group.attempt_proofs[&id];
    assert!(matches!(&held.binding.original, OriginalContext::Run(run) if run.run_id == RUN.to_string()), "a command proof keeps its run");
    assert_eq!(
        (held.coverage.companions.len(), held.coverage.companions[0].outcome.as_str(), held.coverage.references[0].name.as_str()),
        (1, "pass", "status-alpha-lint-ubuntu-latest/status.json"),
        "the companion outcome is the status writer's, cited by its member"
    );
    let record = stored_record(&publish(&collected), "ubuntu-latest", "lint");
    assert_eq!(record.generation(), 2);
    assert!(record.attempt_proofs().contains_key(&id));

    let (status, proof) = lint_proof("failure", &RUN.to_string());
    let collected = collect_main(&lint_run(&status, Some(&proof)));
    assert_eq!(collected.rejected, Vec::<String>::new());
    let group = &collected.groups[0];
    assert_eq!(group.commands[0].observation.body().outcome, "fail");
    assert!(group.attempt_proofs.contains_key(group.commands[0].observation.id()), "a failed command keeps its proof");
}

#[test]
fn a_command_proof_from_another_run_or_with_a_tampered_member_is_rejected() {
    let (status, proof) = lint_proof("success", "501");
    let collected = collect_main(&lint_run(&status, Some(&proof)));
    assert!(collected.rejected.iter().any(|reason| reason.contains("attempt-proof.json") && reason.contains("/binding")), "{:?}", collected.rejected);
    assert!(collected.groups.iter().all(|group| group.commands.is_empty()), "the cell is rejected whole");

    let (status, proof) = lint_proof("success", &RUN.to_string());
    let mut proof: Value = serde_json::from_slice(&proof).expect("proof");
    proof["coverage"]["selection"]["argv"] = json!([]);
    let collected = collect_main(&lint_run(&status, Some(&serde_json::to_vec(&proof).expect("JSON"))));
    assert!(collected.rejected.iter().any(|reason| reason.contains("attempt-proof.json")), "{:?}", collected.rejected);

    // The proof cites the status for its companion outcome, so a status
    // rewritten after the proof was taken proves nothing.
    let (status, proof) = lint_proof("success", &RUN.to_string());
    let mut tampered: Value = serde_json::from_slice(&status).expect("status");
    tampered["companions"]["ui-suite"]["duration_s"] = json!(2.0);
    let collected = collect_main(&lint_run(&serde_json::to_vec(&tampered).expect("JSON"), Some(&proof)));
    assert!(
        collected.rejected.iter().any(|reason| reason.contains("status-alpha-lint-ubuntu-latest/status.json is absent or differs from the attempt proof")),
        "{:?}",
        collected.rejected
    );
    assert!(collected.groups.iter().all(|group| group.commands.is_empty()));
}

// --- names every attempt uploads ------------------------------------------------

/// The lint producer's job ID in attempt `k` is `LINT_JOB + k`.
const LINT_JOB: u64 = 80;

/// Alpha's JUnit report as attempt `attempt` wrote it: passing, and unlike
/// any other attempt's.
fn attempt_report(attempt: u64) -> String {
    REPORT.replace("name=\"two\"", &format!("name=\"two-{attempt}\""))
}

/// Alpha's `gate` completion record on `environment`, written by `attempt`.
fn record_of(environment: &str, gate: &str, attempt: u64) -> Vec<u8> {
    let reports: &[&str] = if gate == "L1" { &["L1/alpha.xml"] } else { &[] };
    let mut record: Value = serde_json::from_slice(&completion(gate, reports)).expect("record");
    record["environment"] = json!(environment);
    record["attempt"] = json!(attempt);
    serde_json::to_vec_pretty(&record).expect("record")
}

/// Alpha's lint status written by `attempt` with `result`, and the
/// `binding.json` a scoped run writes beside it.
fn bound_status(result: &str, attempt: u64, plan: &[u8]) -> Members {
    let status = serde_json::to_vec(&json!({"package": "alpha", "job": "lint", "environment": "ubuntu-latest", "result": result})).expect("status");
    let binding = json!({
        "kind": "ci_artifact_binding", "schema_version": 1, "run_id": RUN, "source_attempt": attempt,
        "admitted_head": HEAD, "plan_sha256": biscuit_hash::sha256_hash_bytes(plan), "artifact": "status-alpha-lint-ubuntu-latest",
        "area": null, "producer_job_id": LINT_JOB + attempt, "members": {"status.json": biscuit_hash::sha256_hash_bytes(&status)},
    });
    vec![("status.json".to_owned(), status), ("binding.json".to_owned(), serde_json::to_vec(&binding).expect("binding"))]
}

fn rerun_plan(environment: &str) -> Vec<u8> {
    let mut plan = plan_value();
    plan["cells"][0]["environment"] = json!(environment);
    serde_json::to_vec(&plan).expect("plan")
}

/// Everything `attempt` uploaded: alpha's passing L1 on `environment` and
/// its lint with result `lint` (with a completion record only on success).
fn uploads_of(attempt: u64, environment: &str, lint: &str, plan: &[u8]) -> Vec<(String, Members)> {
    let report = attempt_report(attempt);
    let l1 = record_of(environment, "L1", attempt);
    let envelope = envelope_of(plan, &l1, HEAD, (environment, attempt, &report), EnvelopeGeneration::V1).expect("an envelope");
    let owned = |pairs: &[(&str, &[u8])]| pairs.iter().map(|(name, bytes)| ((*name).to_owned(), bytes.to_vec())).collect::<Members>();
    let mut uploads = vec![
        (format!("observation-alpha-L1-{environment}"), owned(&[("observation.json", &envelope)])),
        (format!("junit-alpha-L1-{environment}"), owned(&[("L1/alpha.xml", report.as_bytes()), ("expected-L1.json", EXPECTED.as_bytes())])),
        (format!("completion-alpha-L1-{environment}"), owned(&[("completion.json", &l1)])),
        ("status-alpha-lint-ubuntu-latest".to_owned(), bound_status(lint, attempt, plan)),
    ];
    if lint == "success" {
        uploads.push(("completion-alpha-lint-ubuntu-latest".to_owned(), owned(&[("completion.json", &record_of("ubuntu-latest", "lint", attempt))])));
    }
    uploads
}

/// Attempt 2 of the pull-request run, alpha's lint ending `first` in
/// attempt 1 and `second` in attempt 2. GitHub lists attempt 2's uploads
/// and, before each whose name starts with one of `repeated`, attempt 1's
/// upload of the same name.
fn rerun(environment: &str, repeated: &[&str], [first, second]: [&str; 2]) -> Scenario {
    let plan = rerun_plan(environment);
    let mut scenario = scenario();
    scenario.run["run_attempt"] = json!(2);
    scenario.artifacts = vec![("ci-resolved-plan".to_owned(), vec![("resolved-plan.json".to_owned(), plan.clone())])];
    scenario.artifacts.extend(uploads_of(1, environment, first, &plan).into_iter().filter(|(name, _)| repeated.iter().any(|prefix| name.starts_with(prefix))));
    scenario.artifacts.extend(uploads_of(2, environment, second, &plan));
    scenario.jobs = vec![crate::common::stub_forge::job(LINT_JOB + 2, "lint (alpha, lint, ubuntu-latest, ubuntu-latest)", 2)];
    scenario
}

/// A command's outcome, run attempt, and completion record's attempt.
type CommandRead = (String, u64, Option<u64>);

/// The producer attempt of each collected observation, and each command's
/// [`CommandRead`].
fn attempts_read(collected: &Collected) -> (Vec<u64>, Vec<CommandRead>) {
    let mut observed = Vec::new();
    let mut commands = Vec::new();
    for group in &collected.groups {
        if !group.collection.is_empty() {
            let document: Value = serde_json::from_slice(&group.collection).expect("collection");
            observed.extend(document["observations"].as_array().expect("observations").iter().map(|observation| {
                observation["producer"]["attempt"].as_u64().expect("attempt")
            }));
        }
        for command in &group.commands {
            let body = command.observation.body();
            let completion = command.completion.as_ref().map(|bytes| serde_json::from_slice::<Value>(bytes).expect("record")["attempt"].as_u64().expect("attempt"));
            commands.push((body.outcome.clone(), body.run.attempt, completion));
        }
    }
    (observed, commands)
}

fn report_read(collected: &Collected) -> Option<String> {
    collected.groups.iter().find_map(|group| group.files.get("L1/alpha.xml")).map(|bytes| String::from_utf8(bytes.clone()).expect("UTF-8"))
}

#[test]
fn each_repeated_name_is_read_from_the_upload_of_the_attempt_being_imported() {
    let cases: [(&str, &[&str], [&str; 2]); 10] = [
        ("ubuntu-latest", &["observation-"], ["failure", "success"]),
        (WSL2, &["observation-"], ["failure", "success"]),
        ("ubuntu-latest", &["junit-"], ["failure", "success"]),
        (WSL2, &["junit-"], ["failure", "success"]),
        ("ubuntu-latest", &["completion-alpha-L1-"], ["failure", "success"]),
        (WSL2, &["completion-alpha-L1-"], ["failure", "success"]),
        ("ubuntu-latest", &["status-"], ["failure", "success"]),
        ("ubuntu-latest", &["completion-alpha-lint-"], ["success", "success"]),
        ("ubuntu-latest", &["observation-", "junit-", "completion-", "status-"], ["success", "success"]),
        (WSL2, &["observation-", "junit-", "completion-", "status-"], ["failure", "success"]),
    ];
    for (environment, repeated, lint) in cases {
        let label = format!("{environment} {repeated:?} {lint:?}");
        let collected = collect(&rerun(environment, repeated, lint), None).expect("collected");
        assert_eq!(collected.rejected, Vec::<String>::new(), "{label}");
        assert_eq!(
            attempts_read(&collected),
            (vec![2], vec![("pass".to_owned(), 2, Some(2))]),
            "{label}: attempt 2's observation, and its lint pass with attempt 2's completion"
        );
        assert_eq!(report_read(&collected), Some(attempt_report(2)), "{label}");
    }

    // A rerun lint failure writes no completion record; attempt 1's is
    // another attempt's and is not paired with it.
    let collected = collect(&rerun("ubuntu-latest", &["completion-alpha-lint-"], ["success", "failure"]), None).expect("collected");
    assert_eq!(collected.rejected, Vec::<String>::new());
    assert_eq!(attempts_read(&collected).1, vec![("fail".to_owned(), 2, None)]);

    // Two uploads holding the bytes the observation recorded are the same
    // evidence, whichever is read.
    let mut copied = rerun("ubuntu-latest", &[], ["success", "success"]);
    let junit = copied.artifacts.iter().find(|(name, _)| name.starts_with("junit-")).expect("junit").clone();
    copied.artifacts.push(junit);
    let collected = collect(&copied, None).expect("collected");
    assert_eq!(collected.rejected, Vec::<String>::new());
    assert_eq!(report_read(&collected), Some(attempt_report(2)));
}

/// `scenario` with a second copy of attempt 2's upload of `name`.
fn twice(mut scenario: Scenario, name: &str) -> Scenario {
    let index = scenario.artifacts.iter().rposition(|(listed, _)| listed == name).expect("listed");
    let copy = scenario.artifacts[index].clone();
    scenario.artifacts.push(copy);
    scenario
}

fn rejection<'a>(collected: &'a Collected, prefix: &str) -> &'a str {
    collected.rejected.iter().find(|reason| reason.starts_with(prefix)).unwrap_or_else(|| panic!("{prefix}: {:?}", collected.rejected))
}

#[test]
fn uploads_no_verified_identity_tells_apart_are_refused_never_chosen() {
    let lint = ["success", "success"];
    let collected = collect(&twice(rerun("ubuntu-latest", &[], lint), "observation-alpha-L1-ubuntu-latest"), None).expect("collected");
    assert!(rejection(&collected, "observation-alpha-L1-ubuntu-latest").contains("2 of its 2 uploads are attributed to attempt 2"));
    assert_eq!(attempts_read(&collected), (vec![], vec![("pass".to_owned(), 2, Some(2))]));

    let collected = collect(&twice(rerun(WSL2, &[], lint), "observation-alpha-L1-wsl2-ubuntu"), None).expect("collected");
    assert!(rejection(&collected, "observation-alpha-L1-wsl2-ubuntu").contains("2 of its 2 uploads are attributed to attempt 2"));
    assert_eq!(observations(&collected), 0);

    // Neither upload holds the report or completion record the observation recorded.
    for (repeated, member, reason) in [
        ("junit-", "L1/alpha.xml", "differs from the digest the observation recorded"),
        ("completion-alpha-L1-", "completion.json", "completion.json is absent or differs from the proof"),
    ] {
        let mut tampered = rerun("ubuntu-latest", &[repeated], lint);
        let current = tampered.artifacts.iter_mut().rev().find(|(name, _)| name.starts_with(repeated)).expect("attempt 2's");
        current.1.iter_mut().find(|(name, _)| name == member).expect("member").1 = b"rewritten".to_vec();
        let collected = collect(&tampered, None).expect("collected");
        assert!(rejection(&collected, "observation-alpha-L1-ubuntu-latest").contains(reason), "{repeated}: {:?}", collected.rejected);
        assert_eq!(observations(&collected), 0, "{repeated}");
    }

    // Two statuses bound to attempt 2, or statuses bound to no attempt (a
    // run from before every event bound its statuses), leave the command
    // unread.
    let collected = collect(&twice(rerun("ubuntu-latest", &[], lint), "status-alpha-lint-ubuntu-latest"), None).expect("collected");
    assert!(rejection(&collected, "status-alpha-lint-ubuntu-latest").contains("2 of its 2 uploads are attributed to attempt 2"));
    assert_eq!(attempts_read(&collected), (vec![2], vec![]));
    let mut unbound = rerun("ubuntu-latest", &["status-"], lint);
    for (name, members) in &mut unbound.artifacts {
        if name == "status-alpha-lint-ubuntu-latest" {
            members.retain(|(member, _)| member != "binding.json");
        }
    }
    let collected = collect(&unbound, None).expect("collected");
    assert!(rejection(&collected, "status-alpha-lint-ubuntu-latest").contains("an upload holds no binding.json"), "{:?}", collected.rejected);
    assert_eq!(attempts_read(&collected), (vec![2], vec![]));

    let collected = collect(&twice(rerun("ubuntu-latest", &[], lint), "completion-alpha-lint-ubuntu-latest"), None).expect("collected");
    assert!(rejection(&collected, "completion-alpha-lint-ubuntu-latest").contains("2 of its 2 uploads may be attempt 2's"));
    assert_eq!(attempts_read(&collected), (vec![2], vec![]));
}

/// [`lint_run`] as attempt 2 of `main`'s run, with attempt 2's passing lint
/// status and completion and one proof upload per attempt in `proofs`.
fn lint_rerun(proofs: &[u64]) -> (Scenario, Vec<Vec<u8>>) {
    let produced: Vec<(Vec<u8>, Vec<u8>, Vec<u8>)> = [1, 2].map(|attempt| lint_proof_in("success", &RUN.to_string(), attempt)).into();
    let (status, _, completion) = &produced[1];
    let mut scenario = lint_run(status, None);
    scenario.run["run_attempt"] = json!(2);
    scenario.artifacts.iter_mut().find(|(name, _)| name == "completion-alpha-lint-ubuntu-latest").expect("completion").1 =
        vec![("completion.json".to_owned(), completion.clone())];
    let name = attempt_proof_artifact("alpha", "lint", "ubuntu-latest");
    for attempt in proofs {
        scenario.artifacts.push((name.clone(), vec![(ATTEMPT_PROOF_FILE.to_owned(), produced[*attempt as usize - 1].1.clone())]));
    }
    (scenario, produced.into_iter().map(|(_, proof, _)| proof).collect())
}

#[test]
fn a_command_proof_is_read_from_the_attempt_it_proves() {
    let proved_attempt = |collected: &Collected| -> Vec<u64> {
        collected.groups.iter().flat_map(|group| group.attempt_proofs.values()).map(|proof| match &proof.binding.original {
            OriginalContext::Run(run) => run.attempt,
            other => panic!("a command proof keeps its run: {other:?}"),
        }).collect()
    };
    let (both, _) = lint_rerun(&[1, 2]);
    let collected = collect_main(&both);
    assert_eq!(collected.rejected, Vec::<String>::new());
    assert_eq!(attempts_read(&collected).1, vec![("pass".to_owned(), 2, Some(2))]);
    assert_eq!(proved_attempt(&collected), vec![2]);

    // Attempt 1's proof alone proves attempt 1's command; attempt 2's is
    // still imported, without a proof.
    let (earlier, _) = lint_rerun(&[1]);
    let collected = collect_main(&earlier);
    assert_eq!(collected.rejected, Vec::<String>::new());
    assert_eq!(attempts_read(&collected).1, vec![("pass".to_owned(), 2, Some(2))]);
    assert_eq!(proved_attempt(&collected), Vec::<u64>::new());

    let (doubled, _) = lint_rerun(&[2, 2]);
    let collected = collect_main(&doubled);
    assert!(rejection(&collected, "attempt-proof-alpha-lint-ubuntu-latest").contains("2 of its 2 uploads may be attempt 2's"), "{:?}", collected.rejected);
    assert!(collected.groups.iter().all(|group| group.commands.is_empty()), "the cell is rejected whole");
}

// --- a repeated unsuffixed plan ----------------------------------------------------

/// [`rerun_plan`] for ubuntu-latest, planned from merge base `base`.
fn plan_from(base: char) -> Vec<u8> {
    let mut plan: Value = serde_json::from_slice(&rerun_plan("ubuntu-latest")).expect("plan");
    plan["base"] = json!(base.to_string().repeat(40));
    serde_json::to_vec(&plan).expect("plan")
}

/// A pull-request run whose "re-run all jobs" ran the scope job again:
/// attempt `k` uploaded `ci-resolved-plan` holding `plans[k - 1]` and its
/// passing L1 and lint, all bound to that plan. `imported` is the attempt
/// whose exact-attempt job listing GitHub serves.
fn rerun_all(plans: [&[u8]; 2], imported: u64) -> Scenario {
    let mut scenario = scenario();
    scenario.run["run_attempt"] = json!(2);
    scenario.artifacts.clear();
    for (attempt, plan) in [1, 2].into_iter().zip(plans) {
        scenario.artifacts.push(("ci-resolved-plan".to_owned(), vec![("resolved-plan.json".to_owned(), plan.to_vec())]));
        scenario.artifacts.extend(uploads_of(attempt, "ubuntu-latest", "success", plan));
    }
    scenario.jobs = vec![crate::common::stub_forge::job(LINT_JOB + imported, "lint (alpha, lint, ubuntu-latest, ubuntu-latest)", imported)];
    scenario
}

#[test]
fn a_repeated_unsuffixed_plan_is_read_from_the_upload_the_imported_attempt_is_bound_to() {
    let (first, second) = (plan_from('a'), plan_from('b'));

    // Control: one plan upload.
    let collected = collect(&rerun("ubuntu-latest", &[], ["success", "success"]), None).expect("collected");
    assert_eq!(collected.rejected, Vec::<String>::new());
    assert_eq!(collected.plan_member, Some(rerun_plan("ubuntu-latest")));

    // Attempt 2, the latest, is read with its own plan whichever upload is
    // listed first.
    for listed_last in [true, false] {
        let mut scenario = rerun_all([&first, &second], 2);
        if !listed_last {
            scenario.artifacts.reverse();
        }
        let collected = collect(&scenario, None).expect("collected");
        assert_eq!(collected.rejected, Vec::<String>::new(), "listed last: {listed_last}");
        assert_eq!(collected.plan_member.as_deref(), Some(second.as_slice()), "listed last: {listed_last}");
        assert_eq!(attempts_read(&collected), (vec![2], vec![("pass".to_owned(), 2, Some(2))]), "listed last: {listed_last}");
    }

    // Attempt 1, imported after attempt 2 ran, is read with attempt 1's plan.
    let collected = collect(&rerun_all([&first, &second], 1), Some(1)).expect("collected");
    assert_eq!(collected.rejected, Vec::<String>::new());
    assert_eq!(collected.plan_member.as_deref(), Some(first.as_slice()));
    assert_eq!(attempts_read(&collected), (vec![1], vec![("pass".to_owned(), 1, Some(1))]));

    // Identical uploads are one plan.
    let collected = collect(&rerun_all([&second, &second], 2), None).expect("collected");
    assert_eq!(collected.rejected, Vec::<String>::new());
    assert_eq!(collected.plan_member.as_deref(), Some(second.as_slice()));
    assert_eq!(attempts_read(&collected), (vec![2], vec![("pass".to_owned(), 2, Some(2))]));
}

#[test]
fn a_repeated_unsuffixed_plan_no_binding_of_the_attempt_tells_apart_is_refused() {
    let (first, second) = (plan_from('a'), plan_from('b'));
    let refused = |collected: &Collected| {
        assert!(collected.plan.is_none(), "{:?}", collected.rejected);
        assert!(collected.groups.is_empty());
        rejection(collected, "ci-resolved-plan").to_owned()
    };

    // Attempt 2 left no observation or bound status, so nothing it wrote
    // names its plan.
    let mut silent = rerun_all([&first, &second], 2);
    let attempt_two = silent.artifacts.iter().rposition(|(name, _)| name == "ci-resolved-plan").expect("attempt 2's plan");
    let mut index = 0;
    silent.artifacts.retain(|(name, _)| {
        index += 1;
        index <= attempt_two + 1 || !(name.starts_with("observation-") || name.starts_with("status-"))
    });
    assert!(refused(&collect(&silent, None).expect("collected")).contains("no verified binding of attempt 2 names"));

    // The envelopes bind the plan's value, which both uploads share, and the
    // statuses carry no binding: the bytes cannot be told apart.
    let pretty = serde_json::to_vec_pretty(&serde_json::from_slice::<Value>(&second).expect("plan")).expect("plan");
    let mut unbound = rerun_all([&second, &second], 2);
    let attempt_two = unbound.artifacts.iter().rposition(|(name, _)| name == "ci-resolved-plan").expect("attempt 2's plan");
    unbound.artifacts[attempt_two].1[0].1 = pretty;
    for (name, members) in &mut unbound.artifacts {
        if name == "status-alpha-lint-ubuntu-latest" {
            members.retain(|(member, _)| member != "binding.json");
        }
    }
    assert!(refused(&collect(&unbound, None).expect("collected")).contains("cannot be told apart"));
}

#[test]
fn a_hook_projection_publishes_a_bash_only_cells_case_files_and_still_needs_a_cargo_cells_listing() {
    use evidence_client::recording::public_staging::project_hook;
    let temp = tempfile::tempdir().expect("reports");
    let (private, public) = (temp.path().join("private"), temp.path().join("public"));
    let attempt = CompanionAttempt::begin();
    for (member, bytes) in [(CASE_LISTING, &attempt.listing), (CASE_RESULTS, &attempt.results)] {
        let path = private.join(member);
        std::fs::create_dir_all(path.parent().expect("parent")).expect("directory");
        std::fs::write(path, bytes).expect("member");
    }
    let receipt = |report: &str| {
        lossless(&json!({"environment": "ubuntu-latest", "head": HEAD, "cells": [
            {"package": "alpha", "gate": "L1", "completion": "complete", "report": report},
        ]}))
    };
    let (_, listings) = project_hook(&receipt(CASE_RESULTS), &private, &public).expect("a Bash-only cell projects");
    assert!(listings.selected.is_empty(), "a companion-only cell ran no nextest, so it has no test listing");
    assert_eq!(listings.cases.values().collect::<Vec<_>>(), [&attempt.listing], "the bundle keeps the case listing for its submission");
    for (member, bytes) in [(CASE_LISTING, &attempt.listing), (CASE_RESULTS, &attempt.results)] {
        assert_eq!(&std::fs::read(public.join(member)).expect("published"), bytes, "{member} is copied unchanged");
    }
    // A Cargo report still needs the runner's listing.
    std::fs::create_dir_all(private.join("L1")).expect("directory");
    std::fs::write(private.join("L1/alpha.xml"), REPORT).expect("report");
    assert!(project_hook(&receipt("L1/alpha.xml"), &private, &temp.path().join("other")).is_err());
}
