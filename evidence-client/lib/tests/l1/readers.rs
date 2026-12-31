//! Tests of local inspection and the decision document.
//!
//! **Parity.** The frozen corpus replays every recorded
//! `evidence_index.collect` call through [`inspection::collect`].
//! `scripts/ci/test_evidence_index.py`'s cases are ported on real
//! repositories below them.
//!
//! **New behavior** follows: pending bundles in the listing, and the
//! decision document and its Python-shaped projections.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;

use async_trait::async_trait;
use evidence_client::canonical::{Json, Object, canonical};
use evidence_client::git_inputs::{GitObjects, GixObjects, ObjectId, ObjectKind, RawTreeEntry};
use evidence_client::inspection::{self, CommitHistory, RunResult};
use evidence_client::qualification::{
    AcceptedEvidence, CellDecision, CellState, ConsultedVersion, DecisionBinding, Plan, VerificationRequest,
    VerificationResult, accepted_text, blocked_json, decision_document, rejections_file_text,
};
use evidence_client::storage::append::APPEND_ROUNDS;
use evidence_client::storage::{ETag, ObjectKey};
use evidence_client::{CellKey, EvidenceError, RepositoryContext, Scope};
use serde_json::Value;

use crate::common::memory::{Fault, MemoryStore, Op};
use crate::common::{Corpus, FrozenRepository, json, ready};

fn corpus() -> Corpus {
    Corpus::new(biscuit_test_harness::manifest_dir!().parent().expect("area directory").join("tests/fixtures/qualification"))
}

/// The frozen repository as the inspection port reads it.
struct Frozen(FrozenRepository);

#[async_trait]
impl GitObjects for Frozen {
    async fn commit_tree(&self, commit: &ObjectId) -> Result<Option<ObjectId>, EvidenceError> {
        self.0.commit_tree(commit).await
    }
    async fn tree(&self, tree: &ObjectId) -> Result<Option<Vec<RawTreeEntry>>, EvidenceError> {
        self.0.tree(tree).await
    }
    async fn blob(&self, id: &ObjectId) -> Result<Option<Vec<u8>>, EvidenceError> {
        self.0.blob(id).await
    }
    async fn is_ancestor(&self, ancestor: &ObjectId, descendant: &ObjectId) -> Result<Option<bool>, EvidenceError> {
        self.0.is_ancestor(ancestor, descendant).await
    }
}

impl CommitHistory for Frozen {
    fn commit(&self, id: &ObjectId) -> Result<Option<Vec<u8>>, EvidenceError> {
        Ok(self.0.of_kind(id, ObjectKind::Commit).map(<[u8]>::to_vec))
    }
    fn branch_references(&self) -> Result<Vec<(String, ObjectId)>, EvidenceError> {
        let mut references: Vec<(String, ObjectId)> = self
            .0
            .refs
            .iter()
            .filter(|(name, _)| name.starts_with("refs/heads/") || name.starts_with("refs/remotes/"))
            .map(|(name, id)| (name.clone(), ObjectId(id.clone())))
            .collect();
        references.sort_by_key(|(name, _)| (!name.starts_with("refs/heads/"), name.clone()));
        Ok(references)
    }
}

/// A throwaway repository driven by the `git` binary, as the Python suites
/// built theirs.
struct Repo {
    _temp: tempfile::TempDir,
    path: PathBuf,
}

impl Repo {
    fn new() -> Self {
        let temp = tempfile::tempdir().expect("temp dir");
        let path = temp.path().join("repo");
        std::fs::create_dir(&path).expect("repo dir");
        let repo = Self { _temp: temp, path };
        repo.git(&["init", "-q", "-b", "main"]);
        repo
    }

    fn git(&self, args: &[&str]) -> String {
        let output = Command::new("git")
            .current_dir(&self.path)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", self.path.join("no-global-config"))
            .env("GIT_AUTHOR_DATE", "2026-01-01T00:00:00Z")
            .env("GIT_COMMITTER_DATE", "2026-01-01T00:00:00Z")
            .args(["-c", "user.name=Fixture", "-c", "user.email=fixture@example.invalid", "-c", "commit.gpgsign=false"])
            .args(args)
            .output()
            .expect("git runs");
        assert!(output.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&output.stderr));
        String::from_utf8(output.stdout).expect("UTF-8").trim().to_owned()
    }

    fn commit(&self, message: &str) -> String {
        self.git(&["commit", "-q", "--allow-empty", "-m", message]);
        self.git(&["rev-parse", "HEAD"])
    }

    fn objects(&self) -> GixObjects {
        GixObjects::open(&self.path).expect("opens")
    }
}

// ---------------------------------------------------------------------------
// Inspection parity
// ---------------------------------------------------------------------------

/// Rebuilds a case's files under `into`, returning the `<tmp>` prefix's
/// replacement map.
fn materialize(corpus: &Corpus, case: &Value, into: &Path) {
    let snapshot = json(&corpus.root.join(case["filesystem"]["file"].as_str().expect("snapshot")));
    for (path, entry) in snapshot["files"].as_object().expect("files") {
        let target = into.join(path.strip_prefix("<tmp>/").expect("under <tmp>"));
        if entry["directory"] == true {
            std::fs::create_dir_all(&target).expect("directory");
        } else {
            std::fs::create_dir_all(target.parent().expect("parent")).expect("parent");
            std::fs::write(&target, corpus.blob(entry["sha256"].as_str().expect("digest"))).expect("file");
        }
    }
}

/// A run as the corpus records it, without its time-dependent members.
fn comparable(run: &Value, tmp: &str) -> Value {
    let mut run = run.clone();
    let object = run.as_object_mut().expect("a run");
    object.remove("recorded");
    // The listing prints native paths; the corpus recorded POSIX ones.
    let path = object["path"].as_str().expect("path").replace(tmp, "<tmp>").replace('\\', "/");
    object.insert("path".to_owned(), Value::from(path));
    for environment in object["environments"].as_array_mut().expect("environments") {
        environment.as_object_mut().expect("environment").remove("recorded");
    }
    run
}

#[test]
fn every_recorded_listing_is_reproduced() {
    let mut corpus = corpus();
    let cases = corpus.cases("evidence_index.collect");
    assert_eq!(cases.len(), 8, "the corpus's collect cases");
    for case in &cases {
        let temp = tempfile::tempdir().expect("temp dir");
        materialize(&corpus, case, temp.path());
        let tmp = temp.path().display().to_string();
        let root = case["arguments"]["root"]["$path"].as_str().expect("root").replace("<tmp>", &tmp);
        let repository = Frozen(corpus.repository(case));
        let runs = inspection::collect(Path::new(&root), Some(&repository));
        let document = inspection::listing_json(Path::new(&root), &runs, &Ok(Vec::new()));
        let found: Value = serde_json::from_str(&canonical(&document)).expect("JSON");
        let mut found: Vec<Value> = found["runs"].as_array().expect("runs").iter().map(|run| comparable(run, &tmp)).collect();
        let mut expected: Vec<Value> =
            corpus.value(&case["result"]).as_array().expect("runs").iter().map(|run| comparable(run, "<tmp>")).collect();
        let by_sha = |run: &Value| run["sha"].as_str().unwrap_or_default().to_owned();
        found.sort_by_key(by_sha);
        expected.sort_by_key(by_sha);
        assert_eq!(found, expected, "{}", case["id"]);
    }
}

// ---------------------------------------------------------------------------
// Inspection: `test_evidence_index.py`, ported
// ---------------------------------------------------------------------------

struct Listing {
    repo: Repo,
    root: PathBuf,
    first: String,
    second: String,
}

impl Listing {
    fn new() -> Self {
        let repo = Repo::new();
        let first = repo.commit("first commit");
        repo.git(&["checkout", "-q", "-b", "feat/listing"]);
        let second = repo.commit("second commit");
        let root = repo._temp.path().join("evidence");
        std::fs::create_dir(&root).expect("root");
        Self { repo, root, first, second }
    }

    fn manifest(&self, sha: &str, environment: &str, records: &[Value]) -> PathBuf {
        let directory = self.root.join(sha).join(environment);
        std::fs::create_dir_all(&directory).expect("environment directory");
        let path = directory.join("manifest.jsonl");
        let text: String = records.iter().map(|record| format!("{record}\n")).collect();
        std::fs::write(&path, text).expect("manifest");
        path
    }

    fn collect(&self) -> Vec<inspection::Run> {
        let git = self.repo.objects();
        inspection::collect(&self.root, Some(&git))
    }
}

fn cell(package: &str, exit_code: i64, duration_s: i64, present: bool) -> Value {
    serde_json::json!({
        "tier": "L1", "package": package, "xml": format!("L1/{package}.xml"), "exit_code": exit_code,
        "environment": "", "duration_s": duration_s, "report_present": present,
    })
}

fn set_modified(path: &Path, seconds: u64) {
    let file = std::fs::File::options().write(true).open(path).expect("open");
    file.set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_secs(seconds)).expect("mtime");
}

#[test]
fn runs_are_named_by_branch_and_subject_newest_first() {
    let listing = Listing::new();
    let older = listing.manifest(&listing.first, "macos-latest", &[cell("sniff", 0, 10, true)]);
    listing.manifest(&listing.second, "macos-latest", &[cell("sniff", 0, 10, true), cell("tree-hugger", 0, 50, true)]);
    set_modified(&older, 1_000_000);

    let runs = listing.collect();

    assert_eq!(runs.iter().map(|run| run.sha.as_str()).collect::<Vec<_>>(), [&listing.second, &listing.first]);
    assert_eq!(runs[0].branch.as_deref(), Some("feat/listing"));
    assert_eq!(runs[0].subject.as_deref(), Some("second commit"));
    assert_eq!(runs[0].commit_date.as_deref(), Some("2026-01-01T00:00:00Z"));
    assert_eq!((runs[0].cells, runs[0].duration_s, runs[0].result), (2, 60, RunResult::Pass));
    assert_eq!(runs[1].branch.as_deref(), Some("main"));
}

#[test]
fn a_run_behind_its_branch_tip_is_named_relative_to_it() {
    let listing = Listing::new();
    listing.manifest(&listing.second, "macos-latest", &[cell("a", 0, 10, true)]);
    listing.repo.commit("third commit");

    let runs = listing.collect();

    assert_eq!(runs[0].branch.as_deref(), Some("feat/listing~1"));
}

#[test]
fn a_failed_cell_outranks_a_missing_report() {
    let listing = Listing::new();
    listing.manifest(&listing.first, "macos-latest", &[cell("a", 0, 10, false), cell("b", 101, 10, true)]);
    listing.manifest(&listing.second, "macos-latest", &[cell("a", 0, 10, false)]);

    let results: BTreeMap<String, RunResult> = listing.collect().into_iter().map(|run| (run.sha, run.result)).collect();

    assert_eq!(results[&listing.first], RunResult::Fail);
    assert_eq!(results[&listing.second], RunResult::Partial);
}

#[test]
fn environments_combine_under_one_commit() {
    let listing = Listing::new();
    listing.manifest(&listing.second, "macos-latest", &[cell("a", 0, 10, true)]);
    listing.manifest(&listing.second, "wsl2-ubuntu", &[cell("a", 0, 10, true), cell("b", 0, 10, true)]);

    let runs = listing.collect();

    let names: Vec<&str> = runs[0].environments.iter().map(|environment| environment.environment.as_str()).collect();
    assert_eq!(names, ["macos-latest", "wsl2-ubuntu"]);
    assert_eq!(runs[0].cells, 3);
}

#[test]
fn an_unknown_commit_and_a_torn_manifest_line_are_still_listed() {
    let listing = Listing::new();
    let unknown = "f".repeat(40);
    let manifest = listing.manifest(&unknown, "macos-latest", &[cell("a", 0, 10, true)]);
    let mut text = std::fs::read_to_string(&manifest).expect("manifest");
    text.push_str("{\"tier\": \"L1\", \"pack");
    std::fs::write(&manifest, text).expect("torn line");

    let runs = listing.collect();

    assert_eq!(runs.len(), 1);
    assert_eq!((runs[0].branch.as_ref(), runs[0].subject.as_ref()), (None, None));
    assert_eq!(runs[0].cells, 1);
}

#[test]
fn a_directory_without_a_manifest_is_empty() {
    let listing = Listing::new();
    std::fs::create_dir_all(listing.root.join(&listing.first).join("macos-latest")).expect("directory");

    let runs = listing.collect();

    assert_eq!(runs[0].result, RunResult::Empty);
    assert!(runs[0].environments.is_empty());
}

#[test]
fn a_missing_root_lists_nothing() {
    let listing = Listing::new();
    let git = listing.repo.objects();
    assert!(inspection::collect(&listing.root.join("absent"), Some(&git)).is_empty());
    assert!(inspection::collect(&listing.root.join("absent"), None).is_empty());
}

#[test]
fn the_root_override_matches_the_hook() {
    let home = Path::new("/home/someone");
    let override_ = |value: &'static str| move |name: &str| (name == "BISCUIT_CI_EVIDENCE_DIR").then(|| value.to_owned());
    assert_eq!(inspection::evidence_root(override_(" /tmp/evidence "), Some(home)), Some(PathBuf::from("/tmp/evidence")));
    assert_eq!(
        inspection::evidence_root(override_("  "), Some(home)),
        Some(home.join(".rusty-biscuit").join("ci-evidence"))
    );
    assert_eq!(inspection::evidence_root(|_: &str| None, None), None);
}

#[test]
fn durations_read_at_a_glance() {
    assert_eq!(inspection::format_duration(42), "42s");
    assert_eq!(inspection::format_duration(600), "10m");
    assert_eq!(inspection::format_duration(3725), "1h02m");
}

// ---------------------------------------------------------------------------
// Inspection beyond the Python
// ---------------------------------------------------------------------------

/// The manifest fields the listing counts, at the Python's semantics: a
/// value `int()` refuses counts as 0 duration instead of stopping the
/// listing, and only an exact `false` is a missing report.
#[test]
fn manifest_fields_count_with_the_python_semantics() {
    let listing = Listing::new();
    listing.manifest(
        &listing.first,
        "macos-latest",
        &[
            serde_json::json!({"exit_code": 0.0, "duration_s": "12", "report_present": null}),
            serde_json::json!({"exit_code": false, "duration_s": 2.9}),
            serde_json::json!({"exit_code": null, "duration_s": []}),
            serde_json::json!({"exit_code": "0", "report_present": 0}),
            serde_json::json!({}),
            serde_json::json!(["not", "a", "record"]),
        ],
    );

    let environment = listing.collect()[0].environments[0].clone();

    assert_eq!(environment.cells, 5);
    assert_eq!(environment.failed, 2, "null and \"0\" are not 0");
    assert_eq!(environment.missing_reports, 0);
    assert_eq!(environment.duration_s, 14);
}

#[test]
fn the_json_listing_keeps_the_python_members_and_layout() {
    let listing = Listing::new();
    listing.manifest(&listing.first, "macos-latest", &[cell("a", 0, 10, true)]);
    let runs = listing.collect();
    let text = inspection::indented_text(&inspection::listing_json(&listing.root, &runs, &Ok(Vec::new())));
    let keys: Vec<&str> = text.lines().filter_map(|line| line.trim_start().strip_prefix('"')?.split_once("\": ").map(|(key, _)| key)).collect();
    assert_eq!(
        keys,
        [
            "root", "runs", "sha", "path", "environments", "environment", "cells", "failed", "missing_reports",
            "duration_s", "recorded", "recorded", "branch", "subject", "commit_date", "cells", "failed", "duration_s",
            "result", "pending"
        ]
    );
    assert!(text.starts_with("{\n  \"root\": "), "{text}");
    assert!(text.ends_with("\n  ],\n  \"pending\": []\n}"), "{text}");
}

#[test]
fn the_pending_upload_directory_is_not_a_run_and_its_bundles_report_acknowledgments() {
    use crate::recording::{Observed, client, collection, dirs, observation, plain_plan, record, report_bytes, request};
    let dirs = dirs();
    let (alpha, beta) = (report_bytes("alpha"), report_bytes("beta"));
    dirs.write("alpha-L1.xml", &alpha);
    dirs.write("beta-L1.xml", &beta);
    let observations = [observation(&Observed::new("alpha", "pass", &alpha)), observation(&Observed::new("beta", "pass", &beta))];
    let recorded =
        record(&dirs, &request(Scope::Main, plain_plan(&["alpha", "beta"]), collection(&observations), &dirs.run)).expect("recorded");

    let context = RepositoryContext::rusty_biscuit();
    let staged = inspection::pending(&dirs.evidence, &context).expect("readable");
    assert_eq!(staged.len(), 1);
    assert_eq!(staged[0].bundle, recorded.bundle.id());
    assert!(staged[0].targets.iter().all(|target| !target.acknowledged));
    assert!(inspection::collect(&dirs.evidence, None).is_empty(), "pending-upload is not a run");

    let store = Arc::new(MemoryStore::new());
    store.hook(Op::PutCreate, "rb/main/alpha/", APPEND_ROUNDS, |_| {
        Some(Fault::Fail(EvidenceError::Unavailable("connection reset".to_owned())))
    });
    let _ = ready(client(store).append(&recorded.bundle)).expect("append ran");
    let partly = inspection::pending(&dirs.evidence, &context).expect("readable");
    let acknowledged: Vec<(&str, bool)> =
        partly[0].targets.iter().map(|target| (target.cell.package.as_str(), target.acknowledged)).collect();
    assert_eq!(acknowledged, [("alpha", false), ("beta", true)]);

    let empty = tempfile::tempdir().expect("temp dir");
    assert!(inspection::pending(empty.path(), &context).expect("readable").is_empty());
    assert!(!empty.path().join("pending-upload").exists(), "nothing is created");
}

// ---------------------------------------------------------------------------
// The decision document
// ---------------------------------------------------------------------------

fn alpha(gate: &str) -> CellKey {
    CellKey { package: "alpha".to_owned(), environment: "macos-latest".to_owned(), gate: gate.to_owned() }
}

fn decided() -> (VerificationRequest, VerificationResult) {
    let plan = Plan::from_bytes(
        br#"{"schema_version":8,"cells":[{"package":"alpha","environment":"macos-latest","gate":"L1","reusable":true},{"package":"alpha","environment":"macos-latest","gate":"L2","reusable":true}]}"#,
        "plan.json",
    )
    .expect("plan");
    let request = VerificationRequest::every_cell(RepositoryContext::rusty_biscuit(), Scope::PullRequest(12), ObjectId("1".repeat(40)), plan)
        .expect("request");
    let mut entry = Object::new();
    entry.insert("package", "alpha").insert("gate", "L1").insert("environment", "macos-latest").insert("measurements", "caf\u{e9}");
    let result = VerificationResult {
        known_failures: Default::default(),
        decisions: vec![
            CellDecision {
                cell: alpha("L1"),
                state: CellState::Accepted,
                reasons: Vec::new(),
                evidence: Some(entry.clone()),
                blocker: None,
                candidates: vec!["obs-1".to_owned()],
            },
            CellDecision {
                cell: alpha("L2"),
                state: CellState::Rejected,
                reasons: vec!["newer-failure: alpha/macos-latest/L2 failed".to_owned()],
                evidence: None,
                blocker: Some("a newer failure".to_owned()),
                candidates: vec!["obs-2".to_owned()],
            },
        ],
        accepted_evidence: vec![AcceptedEvidence {
            cell: alpha("L1"),
            entry,
            identifier: "obs-1".to_owned(),
            origin: "local".to_owned(),
            legacy: false,
            test_filter: None,
            execution: None,
        }],
        rejections: vec!["newer-failure: alpha/macos-latest/L2 failed".to_owned(), "stale: \u{e9}".to_owned()],
        blocked: BTreeMap::from([(alpha("L2"), "a newer failure".to_owned())]),
        policy_digest: "d".repeat(64),
        consulted: vec![
            ConsultedVersion { key: ObjectKey("rb/main/alpha/x".to_owned()), etag: Some(ETag("\"e1\"".to_owned())) },
            ConsultedVersion { key: ObjectKey("rb/prs/12/alpha/x".to_owned()), etag: None },
        ],
        rounds: 1,
        ..VerificationResult::default()
    };
    (request, result)
}

#[test]
fn the_decision_document_binds_the_request_and_carries_every_cell_and_projection() {
    let (request, result) = decided();
    let binding = DecisionBinding { plan_sha256: "a".repeat(64), base: None, tree: ObjectId("2".repeat(40)) };
    let document = decision_document(&RepositoryContext::rusty_biscuit(), &request, &result, &binding);
    let value: Value = serde_json::from_str(&canonical(&document)).expect("JSON");

    assert_eq!((value["kind"].as_str(), value["schema_version"].as_u64()), (Some("decision"), Some(1)));
    assert_eq!(value["repository"]["id"], 1_131_837_348_u64);
    assert_eq!(value["scope"], "prs/12");
    assert_eq!((value["plan_sha256"].as_str(), value["base"].is_null()), (Some("a".repeat(64).as_str()), true));
    assert_eq!((value["head"].as_str(), value["tree"].as_str()), (Some("1".repeat(40).as_str()), Some("2".repeat(40).as_str())));
    assert_eq!(value["rounds"], 1);
    assert_eq!(value["consulted"][1], serde_json::json!({"key": "rb/prs/12/alpha/x", "etag": null}));
    assert_eq!(value["cells"][0]["state"], "accepted");
    assert_eq!(value["cells"][0]["evidence"]["gate"], "L1");
    assert_eq!(value["cells"][1]["state"], "rejected");
    assert_eq!(value["cells"][1]["blocker"], "a newer failure");
    assert_eq!(value["accepted"].as_array().map(Vec::len), Some(1));
    assert_eq!(value["rejections"][1], "stale: \u{e9}");
    assert_eq!(
        value["blocked"],
        serde_json::json!([{"package": "alpha", "environment": "macos-latest", "gate": "L2", "reason": "a newer failure"}])
    );
    assert_eq!(blocked_json(&VerificationResult::default()), Json::Array(Vec::new()));
}

#[test]
fn the_decision_document_carries_typed_blocking_evidence_beside_the_legacy_projections() {
    use evidence_client::qualification::{BlockingEvidence, BlockingKind, EvidenceReference};
    let (request, mut result) = decided();
    let binding = DecisionBinding { plan_sha256: "a".repeat(64), base: None, tree: ObjectId("2".repeat(40)) };
    let mut failure = Object::new();
    failure.insert("package", "alpha").insert("gate", "L2").insert("environment", "macos-latest").insert("reason", "a newer failure");
    result.known_failures = BTreeMap::from([(alpha("L2"), failure)]);
    let legacy = |document: &Json| -> Vec<String> {
        let value: Value = serde_json::from_str(&canonical(document)).expect("JSON");
        ["blocked", "known_failures", "accepted"].iter().map(|member| value[member].to_string()).collect()
    };
    let before = legacy(&decision_document(&RepositoryContext::rusty_biscuit(), &request, &result, &binding));
    let reference = |identifier: &str| EvidenceReference { identifier: identifier.to_owned(), source: format!("r2:rb/main/alpha/x#{identifier}") };
    let typed = BlockingEvidence::new(BlockingKind::Conflict, "a newer failure".to_owned(), [reference("obs-3"), reference("obs-2")]).expect("cited");
    let zeta = CellKey { package: "zeta".to_owned(), ..alpha("L1") };
    result.blocking_evidence = BTreeMap::from([(zeta.clone(), typed.clone()), (alpha("L2"), typed)]);

    let document = decision_document(&RepositoryContext::rusty_biscuit(), &request, &result, &binding);
    let value: Value = serde_json::from_str(&canonical(&document)).expect("JSON");

    assert_eq!(legacy(&document), before, "the legacy members are unchanged");
    assert!(value["cells"][0]["blocking_evidence"].is_null(), "present and null for an unblocked cell");
    let typed = serde_json::json!({
        "kind": "conflict",
        "reason": "a newer failure",
        "references": [
            {"identifier": "obs-3", "source": "r2:rb/main/alpha/x#obs-3"},
            {"identifier": "obs-2", "source": "r2:rb/main/alpha/x#obs-2"},
        ],
    });
    assert_eq!(value["cells"][1]["blocking_evidence"], typed);
    let entries = value["blocking_evidence"].as_array().expect("a top-level array");
    let keys: Vec<(&str, &str, &str)> = entries
        .iter()
        .map(|entry| (entry["package"].as_str().unwrap(), entry["environment"].as_str().unwrap(), entry["gate"].as_str().unwrap()))
        .collect();
    assert_eq!(keys, [("alpha", "macos-latest", "L2"), ("zeta", "macos-latest", "L1")], "sorted and unique by cell");
    let mut first = entries[0].clone();
    for member in ["package", "environment", "gate"] {
        first.as_object_mut().unwrap().remove(member);
    }
    assert_eq!(first, typed);
    let empty = decision_document(&RepositoryContext::rusty_biscuit(), &request, &VerificationResult::default(), &binding);
    let empty: Value = serde_json::from_str(&canonical(&empty)).expect("JSON");
    assert_eq!(empty["blocking_evidence"], serde_json::json!([]));
}

#[test]
fn the_projections_have_the_python_bytes() {
    let (_, result) = decided();
    // json.dumps(accepted, separators=(",", ":")): stored member order, ASCII escapes.
    assert_eq!(
        accepted_text(&result),
        r#"[{"package":"alpha","gate":"L1","environment":"macos-latest","measurements":"caf\u00e9"}]"#
    );
    // json.dumps(rejections, indent=0).
    assert_eq!(rejections_file_text(&result), "[\n\"newer-failure: alpha/macos-latest/L2 failed\",\n\"stale: \\u00e9\"\n]");
    assert_eq!(rejections_file_text(&VerificationResult::default()), "[]");
}
