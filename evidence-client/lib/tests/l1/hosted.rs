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
    ArtifactFacts, Collected, EmitRequest, IngestFailure, RunArtifacts, RunContext, RunFacts, WORKFLOW_PATH,
    archive_members, build_envelope, collect_run, publish_collected, recent_runs,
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
        "schema_version": 8,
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
    let temp = tempfile::tempdir().expect("stage");
    let stage = temp.path();
    std::fs::create_dir_all(stage.join("L1")).expect("stage dir");
    std::fs::write(stage.join("L1/alpha.xml"), REPORT).expect("report");
    std::fs::write(stage.join("expected-L1.json"), EXPECTED).expect("listing");
    std::fs::write(
        stage.join("manifest.jsonl"),
        "{\"tier\":\"L1\",\"package\":\"alpha\",\"xml\":\"L1/alpha.xml\",\"exit_code\":0,\"environment\":\"ubuntu-latest\",\"duration_s\":3,\"report_present\":true}\n",
    )
    .expect("manifest");
    let completion_path = stage.join("completion.json");
    std::fs::write(&completion_path, completion_record).expect("completion");
    let run = RunContext { run_id: RUN.to_string(), attempt: 1, workflow: WORKFLOW_PATH.to_owned(), host_os: "Linux".to_owned(), host_kernel: "Linux 6".to_owned() };
    let request = EmitRequest {
        plan,
        cell: "alpha/ubuntu-latest/L1",
        stage,
        completion: Some(&completion_path),
        gate_outcome: "success",
        run: &run,
        checkout: &ObjectId(head.to_owned()),
    };
    ready(build_envelope(&request, &MainHistory::reachable())).expect("an envelope")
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
        tree: TREE.to_owned(),
        artifacts: vec![
            ("ci-resolved-plan".to_owned(), members(&[("resolved-plan.json", &plan)])),
            ("observation-alpha-L1-ubuntu-latest".to_owned(), members(&[("observation.json", &envelope(&plan, &l1_completion, tested))])),
            ("junit-alpha-L1-ubuntu-latest".to_owned(), members(&[("L1/alpha.xml", REPORT.as_bytes()), ("expected-L1.json", EXPECTED.as_bytes())])),
            ("completion-alpha-L1-ubuntu-latest".to_owned(), members(&[("completion.json", &l1_completion)])),
            ("status-alpha-lint".to_owned(), members(&[("status.json", &status)])),
            ("completion-alpha-lint-ubuntu-latest".to_owned(), members(&[("completion.json", &completion_at(tested, "lint", &[]))])),
        ],
        listing: Box::new(|_, _| {}),
        archive: Box::new(|_, archive| archive),
        unlisted: false,
        tip: TIP.to_owned(),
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
    commit: Json,
    page: Json,
    tip: Json,
    archives: BTreeMap<u64, Vec<u8>>,
    unlisted: bool,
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
            commit: lossless(&json!({"tree": {"sha": scenario.tree}})),
            page: lossless(&json!({"total_count": listed.len(), "artifacts": listed})),
            tip: lossless(&json!({"ref": "refs/heads/main", "object": {"sha": scenario.tip, "type": "commit"}})),
            archives,
            unlisted: scenario.unlisted,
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
    async fn artifact_page(&self, _: u64, _: usize) -> Result<Json, EvidenceError> {
        if self.unlisted {
            return Err(EvidenceError::Unavailable("GitHub GET artifacts: HTTP 502".to_owned()));
        }
        Ok(self.page.clone())
    }
    async fn pull_request(&self, _: u64) -> Result<Json, EvidenceError> {
        Ok(self.pull.clone())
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
    assert!(collected.rejected[0].starts_with("status-alpha-lint"), "{:?}", collected.rejected);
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
    use evidence_client::reuse::ActionsApi;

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
