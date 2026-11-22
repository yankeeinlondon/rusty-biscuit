//! Tests of scope receipts, local inspection, and the decision document.
//!
//! **Parity.** The frozen corpus replays every recorded
//! `local_evidence.verify_scope` call through [`scope::verify_scope`] and
//! every `evidence_index.collect` call through [`inspection::collect`]; the
//! receipts the corpus's hits carry are re-recorded by
//! [`scope::record_scope`] and must equal the note bytes Python wrote.
//! `scripts/ci/test_evidence_index.py`'s cases are ported on real
//! repositories below them.
//!
//! **New behavior** follows: the event check, notes fan-out, receipt field
//! robustness, pending bundles in the listing, and the decision document
//! and its Python-shaped projections.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;

use async_trait::async_trait;
use evidence_client::canonical::{Json, Object, canonical, load_strict};
use evidence_client::git_inputs::{GitObjects, GixObjects, ObjectId, ObjectKind, RawTreeEntry};
use evidence_client::inspection::{self, CommitHistory, RunResult};
use evidence_client::qualification::{
    AcceptedEvidence, CellDecision, CellState, ConsultedVersion, DecisionBinding, Plan, VerificationRequest,
    VerificationResult, accepted_text, blocked_json, decision_document, rejections_file_text,
};
use evidence_client::scope::{self, Revisions, SCOPE_NOTES_REF, ScopeVerification};
use evidence_client::storage::append::APPEND_ROUNDS;
use evidence_client::storage::{ETag, ObjectKey};
use evidence_client::{CellKey, EvidenceError, RepositoryContext, Scope};
use serde_json::Value;

use crate::common::memory::{Fault, MemoryStore, Op};
use crate::common::{Corpus, FrozenRepository, json, ready};

fn corpus() -> Corpus {
    Corpus::new(biscuit_test_harness::manifest_dir!().parent().expect("area directory").join("tests/fixtures/qualification"))
}

/// The frozen repository as the scope port reads it.
struct Frozen(FrozenRepository);

#[async_trait]
impl Revisions for Frozen {
    async fn resolve(&self, name: &str) -> Result<Option<ObjectId>, EvidenceError> {
        Ok(self.0.resolve(name))
    }
}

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

fn lossless(value: &Value) -> Json {
    load_strict(serde_json::to_string(value).expect("serializes").as_bytes(), usize::MAX).expect("loads")
}

fn argument(case: &Value, name: &str) -> String {
    case["arguments"][name].as_str().unwrap_or_else(|| panic!("{}: argument {name}", case["id"])).to_owned()
}

/// A recorded `(receipt, reason)` tuple: the receipt, or the reason.
fn recorded_verification(corpus: &Corpus, case: &Value) -> Result<Value, String> {
    let result = corpus.value(&case["result"]);
    let tuple = result["$tuple"].as_array().expect("a (receipt, reason) tuple");
    if tuple[0].is_null() { Err(tuple[1].as_str().expect("a reason").to_owned()) } else { Ok(tuple[0].clone()) }
}

// ---------------------------------------------------------------------------
// Scope parity
// ---------------------------------------------------------------------------

#[test]
fn every_recorded_scope_verification_is_reproduced() {
    let mut corpus = corpus();
    let cases = corpus.cases("local_evidence.verify_scope");
    assert_eq!(cases.len(), 12, "the corpus's verify_scope cases");
    for case in &cases {
        let repository = Frozen(corpus.repository(case));
        let event = case["arguments"]["event"].as_str();
        let found = ready(scope::verify_scope(&repository, &repository, &argument(case, "base"), &argument(case, "head"), event));
        match (recorded_verification(&corpus, case), found) {
            (Err(reason), ScopeVerification::Miss(found)) => assert_eq!(found, reason, "{}", case["id"]),
            (Ok(receipt), ScopeVerification::Hit(found)) => {
                assert_eq!(canonical(&Json::Object(found.document().clone())), canonical(&lossless(&receipt)), "{}", case["id"]);
                assert_eq!(found.plan_text(), canonical(&lossless(&receipt["plan"])), "{}", case["id"]);
                assert_eq!(found.scope_text(), canonical(&lossless(&receipt["scope"])), "{}", case["id"]);
            }
            (expected, found) => panic!("{}: expected {expected:?}, found {found:?}", case["id"]),
        }
    }
}

#[test]
fn a_recorded_receipt_is_rerecorded_byte_for_byte() {
    let mut corpus = corpus();
    let mut hits = 0;
    for case in corpus.cases("local_evidence.verify_scope") {
        let Ok(receipt) = recorded_verification(&corpus, &case) else { continue };
        hits += 1;
        let frozen = corpus.repository(&case);
        let head = argument(&case, "head");
        let notes = frozen.notes(SCOPE_NOTES_REF).expect("the scope notes ref");
        let note = frozen.of_kind(&notes[&head], ObjectKind::Blob).expect("the note blob").to_vec();
        let repository = Frozen(frozen);
        let plan = canonical(&lossless(&receipt["plan"]));
        let projection = canonical(&lossless(&receipt["scope"]));
        let recorded = ready(scope::record_scope(
            &repository,
            &repository,
            plan.as_bytes(),
            "plan.json",
            projection.as_bytes(),
            "scope.json",
            receipt["base"].as_str().expect("base"),
            &head,
        ))
        .expect("recorded");
        // `git notes add -m` ends the note with one newline.
        assert_eq!(format!("{recorded}\n").as_bytes(), note.as_slice(), "{}", case["id"]);
    }
    assert_eq!(hits, 2, "the corpus's two hits");
}

// ---------------------------------------------------------------------------
// Scope behavior beyond the corpus
// ---------------------------------------------------------------------------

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

/// A version 10 plan the qualification reading and the ported field checks
/// accept.
fn scope_plan(base: &str, head: &str, event: Option<&str>) -> Object {
    let mut plan = Object::new();
    plan.insert("schema_version", Json::uint(10)).insert("base", Json::string(base)).insert("head", Json::string(head));
    for name in [
        "change_class",
        "change_inventory",
        "full_scope",
        "full_scope_gates",
        "areas",
        "source_packages",
        "reverse_dependencies",
        "environments",
        "accepted_evidence",
        "skip_policy",
        "policy_gaps",
        "prohibited_cells",
        "job_estimate",
        "preflight_os",
        "preflight_reason",
        "flags",
    ] {
        plan.insert(name, Json::Null);
    }
    let mut package = Object::new();
    package.insert("package", "alpha");
    plan.insert("packages", Json::Array(vec![Json::Object(package)]))
        .insert("cells", Json::Array(Vec::new()))
        .insert("builds", Json::Array(Vec::new()));
    if let Some(event) = event {
        plan.insert("event", Json::string(event));
    }
    plan
}

fn projection(packages: &[&str]) -> Object {
    let mut scope = Object::new();
    for name in [
        "areas",
        "scheduled_areas",
        "area_rows",
        "area_slugs",
        "source_packages",
        "reverse_dependencies",
        "full_scope",
        "full_scope_gates",
        "change_class",
        "preflight_os",
        "preflight_reason",
        "policy",
        "build_owners",
        "build_slices",
        "build_artifacts",
        "build_runners",
        "job_estimate",
        "flags",
    ] {
        scope.insert(name, Json::Null);
    }
    scope.insert("packages", Json::Array(packages.iter().map(|name| Json::string(name)).collect()));
    scope
}

fn record(repo: &Repo, plan: &Object, scope: &Object, base: &str, head: &str) -> Result<String, EvidenceError> {
    let git = repo.objects();
    ready(scope::record_scope(
        &git,
        &git,
        canonical(&Json::Object(plan.clone())).as_bytes(),
        "plan.json",
        canonical(&Json::Object(scope.clone())).as_bytes(),
        "scope.json",
        base,
        head,
    ))
}

fn verify(repo: &Repo, base: &str, head: &str, event: Option<&str>) -> ScopeVerification {
    let git = repo.objects();
    ready(scope::verify_scope(&git, &git, base, head, event))
}

fn reason(verification: ScopeVerification) -> String {
    match verification {
        ScopeVerification::Miss(reason) => reason,
        ScopeVerification::Hit(_) => panic!("expected a miss"),
    }
}

#[test]
fn a_receipt_planned_for_another_event_misses_and_the_same_event_hits() {
    let repo = Repo::new();
    let base = repo.commit("base");
    let head = repo.commit("head");
    let receipt = record(&repo, &scope_plan(&base, &head, Some("push")), &projection(&["alpha"]), &base, &head).expect("recorded");
    repo.git(&["notes", "--ref", SCOPE_NOTES_REF, "add", "-m", &receipt, &head]);

    assert!(matches!(verify(&repo, &base, &head, Some("push")), ScopeVerification::Hit(_)));
    assert!(matches!(verify(&repo, &base, &head, None), ScopeVerification::Hit(_)));
    assert_eq!(
        reason(verify(&repo, &base, &head, Some("pull_request"))),
        format!(
            "scope-event-mismatch: the scope note on {} was planned for event 'push', this run is 'pull_request'",
            &head[..9]
        )
    );
}

#[test]
fn a_note_in_a_fanned_out_notes_tree_is_found() {
    let repo = Repo::new();
    let base = repo.commit("base");
    let head = repo.commit("head");
    let receipt = record(&repo, &scope_plan(&base, &head, None), &projection(&["alpha"]), &base, &head).expect("recorded");
    // Build the notes commit by hand: `<2 hex>/<38 hex>`, as Git lays out a large notes tree.
    let note_blob = {
        let path = repo.path.join("note.txt");
        std::fs::write(&path, format!("{receipt}\n")).expect("note");
        repo.git(&["hash-object", "-w", path.to_str().expect("UTF-8 path")])
    };
    let leaf = mktree(&repo, &format!("100644 blob {note_blob}\t{}\n", &head[2..]));
    let root = mktree(&repo, &format!("040000 tree {leaf}\t{}\n", &head[..2]));
    let notes = repo.git(&["commit-tree", &root, "-m", "notes"]);
    repo.git(&["update-ref", SCOPE_NOTES_REF, &notes]);

    assert!(matches!(verify(&repo, &base, &head, None), ScopeVerification::Hit(_)));
}

#[test]
fn a_current_path_replays_only_a_generation_that_states_what_it_needs() {
    use evidence_client::scope::{CurrentScope, PlanNeed, current_scope};
    let repo = Repo::new();
    let base = repo.commit("base");
    // 7, 8, and 9 are stored history: valid receipts that a current path
    // recalculates rather than replays.
    for (generation, dispatch, reporting) in
        [(7, false, false), (8, false, false), (9, false, false), (10, true, false), (11, true, true)]
    {
        let head = repo.commit(&format!("head {generation}"));
        let mut plan = scope_plan(&base, &head, None);
        plan.insert("schema_version", Json::uint(generation));
        if generation < 10 {
            plan.insert("archive_guard", Json::Null);
        }
        if matches!(generation, 9 | 11) {
            plan.insert("environments", Json::Array(Vec::new()));
            for name in ["reporting_environments", "reporting_requirements", "fresh_output_guards"] {
                plan.insert(name, Json::Array(Vec::new()));
            }
        }
        let receipt = record(&repo, &plan, &projection(&["alpha"]), &base, &head).expect("recorded");
        repo.git(&["notes", "--ref", SCOPE_NOTES_REF, "add", "-m", &receipt, &head]);
        for (need, serves) in [(PlanNeed::Dispatch, dispatch), (PlanNeed::Reporting, reporting)] {
            match current_scope(verify(&repo, &base, &head, None), need) {
                CurrentScope::Replay(receipt) => {
                    assert!(serves, "{generation} {need:?}");
                    assert_eq!(receipt.plan_generation(), generation);
                }
                CurrentScope::Recalculate { generation: carried, reason } => {
                    assert!(!serves, "{generation} {need:?}");
                    assert_eq!(carried, generation);
                    assert!(reason.starts_with(&format!("scope-schema: scope receipt carries a version {generation} plan")), "{reason}");
                }
                CurrentScope::Miss(reason) => panic!("{generation} {need:?}: {reason}"),
            }
        }
    }
    let head = repo.commit("unnoted");
    assert!(matches!(current_scope(verify(&repo, &base, &head, None), PlanNeed::Dispatch), CurrentScope::Miss(_)));
}

#[test]
fn a_receipt_refuses_a_plan_whose_arrays_disagree_with_its_generation() {
    let repo = Repo::new();
    let base = repo.commit("base");
    let head = repo.commit("head");
    let mut older = scope_plan(&base, &head, None);
    older.insert("fresh_output_guards", Json::Array(Vec::new()));
    let refused = record(&repo, &older, &projection(&["alpha"]), &base, &head).expect_err("refused");
    assert!(refused.to_string().contains("carries 'fresh_output_guards', which only version 11 defines"), "{refused}");
    for generation in [11, 9] {
        let mut newer = scope_plan(&base, &head, None);
        newer.insert("schema_version", Json::uint(generation));
        if generation == 9 {
            newer.insert("archive_guard", Json::Null);
        }
        let refused = record(&repo, &newer, &projection(&["alpha"]), &base, &head).expect_err("refused");
        assert!(refused.to_string().contains("missing required field 'reporting_environments'"), "{generation}: {refused}");
    }
}

/// The retired scan scope is required in stored history and unknown in the
/// current generations.
#[test]
fn a_receipt_requires_the_retired_scope_only_in_a_historical_plan() {
    let repo = Repo::new();
    let base = repo.commit("base");
    let head = repo.commit("head");
    let mut current = scope_plan(&base, &head, None);
    current.insert("archive_guard", Json::Null);
    let refused = record(&repo, &current, &projection(&["alpha"]), &base, &head).expect_err("refused");
    assert!(refused.to_string().contains("resolved plan has unknown field 'archive_guard'"), "{refused}");
    let mut stored = scope_plan(&base, &head, None);
    stored.insert("schema_version", Json::uint(8));
    let refused = record(&repo, &stored, &projection(&["alpha"]), &base, &head).expect_err("refused");
    assert!(refused.to_string().contains("resolved plan is missing required field 'archive_guard'"), "{refused}");
    stored.insert("archive_guard", Json::Null);
    record(&repo, &stored, &projection(&["alpha"]), &base, &head).expect("a stored version 8 plan records");
}

/// A carried generation no reader admits misses as `scope-schema` before the
/// plan it labels is read, even when that plan has the old shape and lacks a
/// field every generation requires.
#[test]
fn an_unreadable_carried_generation_misses_before_the_plan_is_read() {
    let valid = corpus_receipt();
    let mut stale = valid.get("plan").and_then(Json::as_object).expect("plan").clone().without("cells");
    stale.insert("archive_guard", Json::Null);
    for generation in [
        Json::uint(12),
        Json::uint(6),
        Json::string("10"),
        Json::Bool(true),
        Json::Null,
        Json::Number(evidence_client::canonical::Number::parse("10.0").expect("number")),
    ] {
        let mut receipt = valid.without("plan").without("plan_schema_version");
        receipt.insert("plan_schema_version", generation.clone()).insert("plan", Json::Object(stale.clone()));
        let problem = first_problem(&receipt);
        assert!(problem.starts_with("scope-schema: scope receipt carries a version "), "{generation:?}: {problem}");
        assert!(problem.ends_with("plan, this tool reads 10 and 11"), "{generation:?}: {problem}");
    }
    let receipt = valid.without("plan_schema_version");
    assert_eq!(first_problem(&receipt), "scope-malformed: scope receipt is missing required field 'plan_schema_version'");
}

fn mktree(repo: &Repo, listing: &str) -> String {
    use std::io::Write as _;
    let mut child = Command::new("git")
        .current_dir(&repo.path)
        .args(["mktree"])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .expect("git mktree");
    child.stdin.take().expect("stdin").write_all(listing.as_bytes()).expect("listing");
    let output = child.wait_with_output().expect("mktree output");
    assert!(output.status.success());
    String::from_utf8(output.stdout).expect("UTF-8").trim().to_owned()
}

#[test]
fn recording_refuses_unresolvable_revisions_and_non_object_documents_before_writing() {
    let repo = Repo::new();
    let base = repo.commit("base");
    let head = repo.commit("head");
    let git = repo.objects();
    let attempt = |plan: &[u8], scope: &[u8], base: &str, head: &str| {
        ready(scope::record_scope(&git, &git, plan, "plan.json", scope, "scope.json", base, head))
    };
    let plan_text = canonical(&Json::Object(scope_plan(&base, &head, None)));
    let scope_text = canonical(&Json::Object(projection(&["alpha"])));
    for (label, result) in [
        ("unresolvable base", attempt(plan_text.as_bytes(), scope_text.as_bytes(), "no-such-ref", &head)),
        ("absent head", attempt(plan_text.as_bytes(), scope_text.as_bytes(), &base, &"f".repeat(40))),
        ("plan not an object", attempt(b"[]", scope_text.as_bytes(), &base, &head)),
        ("scope not an object", attempt(plan_text.as_bytes(), b"null", &base, &head)),
        ("scope not JSON", attempt(plan_text.as_bytes(), b"{", &base, &head)),
        ("other packages", attempt(plan_text.as_bytes(), canonical(&Json::Object(projection(&["beta"]))).as_bytes(), &base, &head)),
    ] {
        assert!(matches!(result, Err(EvidenceError::InvalidInput(_))), "{label}: {result:?}");
    }
}

/// The corpus's exact hit, as a mutable receipt.
fn corpus_receipt() -> Object {
    let corpus = corpus();
    let case = corpus
        .cases("local_evidence.verify_scope")
        .into_iter()
        .find(|case| case["id"] == "ScopeReceiptTests.test_the_exact_identity_is_a_hit_carrying_both_documents-000")
        .expect("the exact-identity case");
    let receipt = recorded_verification(&corpus, &case).expect("a hit");
    lossless(&receipt).as_object().expect("an object").clone()
}

fn first_problem(receipt: &Object) -> String {
    scope::validate_scope_receipt(&Json::Object(receipt.clone())).into_iter().next().unwrap_or_default()
}

/// Robustness of the receipt's fields: absent, null, wrong type, and empty
/// each produce a coded problem, so `scope-verify` misses and `scope-record`
/// writes nothing.
#[test]
fn every_receipt_field_refuses_absent_null_wrong_type_and_empty_values() {
    let valid = corpus_receipt();
    assert_eq!(first_problem(&valid), "", "the recorded receipt is valid");
    let shapes = |name: &str| -> Vec<(String, Option<Json>)> {
        vec![
            (format!("{name} absent"), None),
            (format!("{name} null"), Some(Json::Null)),
            (format!("{name} wrong type"), Some(Json::Bool(false))),
            (format!("{name} empty"), Some(Json::string(""))),
        ]
    };
    for name in ["base", "head", "tree", "plan", "scope", "schema_version", "plan_schema_version"] {
        for (label, value) in shapes(name) {
            let receipt = match value {
                None => valid.without(name),
                Some(value) => {
                    let mut receipt = valid.without(name);
                    receipt.insert(name, value);
                    receipt
                }
            };
            let problem = first_problem(&receipt);
            let code = problem.split(':').next().unwrap_or_default();
            assert!(scope::SCOPE_REJECTIONS.contains(&code), "{label}: {problem:?}");
        }
    }
    let mut scope = valid.get("scope").and_then(Json::as_object).expect("scope").clone();
    scope = scope.without("packages");
    let mut receipt = valid.without("scope");
    receipt.insert("scope", Json::Object(scope));
    assert_eq!(first_problem(&receipt), "scope-malformed: the carried scope projection lacks 'packages'");
    assert_eq!(first_problem(&Object::new()), "scope-malformed: scope receipt is missing required field 'schema_version'");
}

#[test]
fn a_version_python_compares_equal_to_1_is_version_1() {
    let mut receipt = corpus_receipt().without("schema_version");
    receipt.insert("schema_version", Json::Number(evidence_client::canonical::Number::parse("1.0").expect("number")));
    assert_eq!(first_problem(&receipt), "");
    let mut receipt = corpus_receipt().without("schema_version");
    receipt.insert("schema_version", Json::Bool(true));
    assert_eq!(first_problem(&receipt), "");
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
