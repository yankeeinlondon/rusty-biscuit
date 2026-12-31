//! L1: maintenance evidence (plan rule 9).
//!
//! A maintenance-bearing cell records and is verified against one shared
//! identity (`qualification::maintenance_gate_identity`). These tests drive
//! the public producers (`recording::staged::record_cells`,
//! `hosted::build_envelope`) from staged files in temporary directories and
//! hand what they wrote to the public verifier (`qualification::decide`,
//! `resolve_command_proofs`), over an in-memory repository whose commits
//! change one input at a time.

use std::collections::BTreeMap;
use std::path::Path;

use async_trait::async_trait;
use evidence_client::canonical::{Json, Object, load_strict};
use evidence_client::contracts::{
    ArtifactRef, CommandGroup, CommandObservation, CommandObservationBody, CommandRun, Companion, Invocation, Observation,
    ReportReference,
};
use evidence_client::git_inputs::{GitObjects, InputIdentity, ObjectId, RawTreeEntry};
use evidence_client::hosted::{EmitRequest, RunContext, WORKFLOW_PATH, build_envelope};
use evidence_client::qualification::maintenance::{is_maintenance_report, listing_path, read_case_results, results_path};
use evidence_client::qualification::{
    Availability, Candidate, CandidateDocument, CellState, CommandArtifacts, CommandPolicy, Plan, ProofFile, Retained,
    Source, VerificationRequest, VerificationResult, decide, input_descriptors, maintenance_gate_identity,
    resolve_command_proofs,
};
use evidence_client::recording::staged::{ReceiptContext, ReceiptHost, record_cells};
use evidence_client::keys::InputDescriptor;
use evidence_client::{CellKey, EvidenceError, RepositoryContext, Scope};
use serde_json::{Value, json};

use crate::common::ready;

const PACKAGE: &str = "repo-deps";
const UBUNTU: &str = "ubuntu-latest";
const MACOS: &str = "macos-latest";
const CASES: [&str; 2] = ["space_above_floor", "space_at_floor"];
const FILTER: &str = "test(=reads_the_justfile)";
const INPUTS: [&str; 5] = [
    "ci-planner/lib/src/maintenance/sweep.rs",
    "scripts/Cargo.toml",
    "scripts/ci/companion_suites.py",
    "scripts/sweep-tests.sh",
    "scripts/sweep.sh",
];

// --- An in-memory repository --------------------------------------------------

#[derive(Default)]
struct Repo {
    commits: BTreeMap<String, (String, Vec<String>)>,
    trees: BTreeMap<String, Vec<RawTreeEntry>>,
    blobs: BTreeMap<String, Vec<u8>>,
}

fn object_id(kind: &str, bytes: &[u8]) -> ObjectId {
    let digest = biscuit_hash::sha256_hash_bytes(&[kind.as_bytes(), b"\0", bytes].concat());
    ObjectId(digest[..40].to_owned())
}

impl Repo {
    fn tree_of(&mut self, files: &BTreeMap<String, String>) -> ObjectId {
        let mut directories: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
        let mut entries = Vec::new();
        for (path, content) in files {
            match path.split_once('/') {
                Some((directory, rest)) => {
                    directories.entry(directory.to_owned()).or_default().insert(rest.to_owned(), content.clone());
                }
                None => {
                    let id = object_id("blob", content.as_bytes());
                    self.blobs.insert(id.0.clone(), content.clone().into_bytes());
                    entries.push(RawTreeEntry { mode: 0o100_644, name: path.clone().into_bytes(), id });
                }
            }
        }
        for (directory, inner) in &directories {
            let id = self.tree_of(inner);
            entries.push(RawTreeEntry { mode: 0o040_000, name: directory.clone().into_bytes(), id });
        }
        entries.sort_by(|left, right| left.name.cmp(&right.name));
        let listing: Vec<String> =
            entries.iter().map(|entry| format!("{:o} {} {}", entry.mode, String::from_utf8_lossy(&entry.name), entry.id.0)).collect();
        let id = object_id("tree", listing.join("\n").as_bytes());
        self.trees.insert(id.0.clone(), entries);
        id
    }

    fn commit(&mut self, files: &BTreeMap<String, String>, parents: &[&ObjectId]) -> ObjectId {
        let tree = self.tree_of(files);
        let parents: Vec<String> = parents.iter().map(|parent| parent.0.clone()).collect();
        let id = object_id("commit", format!("{}{}{}", tree.0, parents.join(","), self.commits.len()).as_bytes());
        self.commits.insert(id.0.clone(), (tree.0, parents));
        id
    }

    fn tree(&self, commit: &ObjectId) -> ObjectId {
        ObjectId(self.commits[&commit.0].0.clone())
    }
}

#[async_trait]
impl GitObjects for Repo {
    async fn commit_tree(&self, commit: &ObjectId) -> Result<Option<ObjectId>, EvidenceError> {
        Ok(self.commits.get(&commit.0).map(|(tree, _)| ObjectId(tree.clone())))
    }
    async fn tree(&self, tree: &ObjectId) -> Result<Option<Vec<RawTreeEntry>>, EvidenceError> {
        Ok(self.trees.get(&tree.0).cloned())
    }
    async fn blob(&self, id: &ObjectId) -> Result<Option<Vec<u8>>, EvidenceError> {
        Ok(self.blobs.get(&id.0).cloned())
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
            pending.extend(self.commits[&commit].1.clone());
        }
        Ok(Some(false))
    }
}

fn files() -> BTreeMap<String, String> {
    let mut files: BTreeMap<String, String> = INPUTS.iter().map(|path| ((*path).to_owned(), format!("{path} v1\n"))).collect();
    files.insert("scripts/ci-rollup.rs".to_owned(), "fn main() {}\n".to_owned());
    files.insert("README.md".to_owned(), "readme\n".to_owned());
    files
}

/// A base commit and one child per edited path.
struct History {
    repo: Repo,
    base: ObjectId,
}

impl History {
    fn new() -> Self {
        let mut repo = Repo::default();
        let base = repo.commit(&files(), &[]);
        Self { repo, base }
    }

    /// A child of the base with `path` rewritten.
    fn edit(&mut self, path: &str) -> ObjectId {
        let mut changed = files();
        changed.insert(path.to_owned(), format!("{path} v2\n"));
        let base = self.base.clone();
        self.repo.commit(&changed, &[&base])
    }
}

// --- Plans ----------------------------------------------------------------------

fn attachment(environment: &str, gate: &str, recipe: &str) -> Value {
    let cases: Vec<&str> = if gate == "lint" { Vec::new() } else { CASES.to_vec() };
    json!({
        "name": "sweep",
        "recipe": recipe,
        "environment": environment,
        "counts": null,
        "counts_reason": "a maintenance suite reports one result per listed case",
        "maintenance": {"cases": cases, "inputs": INPUTS},
    })
}

fn companion_only(environment: &str) -> Value {
    json!({
        "package": PACKAGE, "environment": environment, "gate": "L1", "reusable": true, "execution": "execute",
        "companions_only": true, "target_kinds": [], "companions": [attachment(environment, "L1", "bash scripts/sweep-tests.sh")],
    })
}

fn mixed(environment: &str, filter: Option<&str>) -> Value {
    let mut cell = json!({
        "package": PACKAGE, "environment": environment, "gate": "L1", "reusable": true, "execution": "execute",
        "target_kinds": ["lib", "test"], "companions": [attachment(environment, "L1", "bash scripts/sweep-tests.sh")],
    });
    if let Some(filter) = filter {
        cell["test_filter"] = filter.into();
    }
    cell
}

fn ordinary(environment: &str) -> Value {
    json!({"package": PACKAGE, "environment": environment, "gate": "L1", "reusable": true, "target_kinds": ["lib", "test"]})
}

fn plan_value(head: &ObjectId, cells: Vec<Value>) -> Value {
    json!({
        "schema_version": 12,
        "base": "0".repeat(40),
        "head": head.0,
        "packages": [{"package": PACKAGE, "input_paths": ["scripts"]}],
        "cells": cells,
    })
}

fn lossless(value: &Value) -> Json {
    load_strict(serde_json::to_string(value).expect("serializes").as_bytes(), usize::MAX).expect("loads")
}

fn plan(value: &Value) -> Plan {
    Plan::from_value(&lossless(value), "plan").expect("a valid plan")
}

fn key(environment: &str, gate: &str) -> CellKey {
    CellKey { package: PACKAGE.to_owned(), environment: environment.to_owned(), gate: gate.to_owned() }
}

// --- Staged runs ------------------------------------------------------------------

fn write(root: &Path, relative: &str, bytes: &[u8]) {
    let path = root.join(relative);
    std::fs::create_dir_all(path.parent().expect("parent")).expect("directory");
    std::fs::write(path, bytes).expect("write");
}

/// The planned record's identity, as the plan carries it.
fn record_identity(plan: &Plan, cell: &CellKey) -> String {
    plan.cell(cell).expect("planned").companions[0].identity.clone()
}

/// `companions.json` for `cell` with each case's outcome.
fn results(plan: &Plan, cell: &CellKey, outcomes: &[(&str, &str)]) -> Value {
    let cases: serde_json::Map<String, Value> =
        outcomes.iter().map(|(case, outcome)| ((*case).to_owned(), json!({"outcome": outcome, "duration_s": 0.5}))).collect();
    let failed = outcomes.iter().filter(|(_, outcome)| *outcome == "fail").count();
    json!({"sweep": {
        "cell": format!("{}/{}/{}", cell.package, cell.environment, cell.gate),
        "identity": record_identity(plan, cell),
        "outcome": if failed == 0 { "success" } else { "failure" },
        "counts": {"total": outcomes.len(), "passed": outcomes.len() - failed, "failed": failed, "skipped": 0, "errored": 0},
        "cases": cases,
    }})
}

fn passing(plan: &Plan, cell: &CellKey) -> Value {
    results(plan, cell, &[(CASES[0], "pass"), (CASES[1], "pass")])
}

fn stage_cases(stage: &Path, cell: &CellKey, results: Option<&Value>) {
    write(stage, &listing_path(PACKAGE, &cell.gate), br#"{"cell":"listing"}"#);
    if let Some(results) = results {
        write(stage, &results_path(PACKAGE, &cell.gate), serde_json::to_string(results).expect("JSON").as_bytes());
    }
}

const JUNIT: &str = r#"<testsuites><testsuite name="repo-deps" tests="1" failures="0" errors="0" skipped="0"><testcase classname="repo-deps" name="reads_the_justfile"/></testsuite></testsuites>"#;

/// The nextest half of a mixed cell: a manifest record and its report.
fn stage_junit(stage: &Path) {
    write(stage, "L1/repo-deps.xml", JUNIT.as_bytes());
    let record = json!({"tier": "L1", "package": PACKAGE, "xml": "L1/repo-deps.xml", "exit_code": 0, "duration_s": 2, "report_present": true});
    write(stage, "manifest.jsonl", format!("{record}\n").as_bytes());
}

/// `record_cells` over `stage` for a run of `plan_value` on `environment`
/// at `head`.
fn record(
    history: &History,
    plan_value: &Value,
    environment: &str,
    head: &ObjectId,
    stage: &Path,
    completion: &str,
) -> Result<Json, EvidenceError> {
    let value = lossless(plan_value);
    let plan = Plan::from_value(&value, "plan").expect("plan");
    let tree = history.repo.tree(head);
    let base = ObjectId("0".repeat(40));
    let context = ReceiptContext { plan_value: &value, plan: &plan, environment, base: &base, head, tree: &tree, completion };
    let host = ReceiptHost { os: "Linux".to_owned(), kernel: "6.8".to_owned(), report_dir: stage.display().to_string() };
    ready(record_cells(&history.repo, &context, &host, stage, None))
}

fn receipt_cell(receipt: &Json) -> Object {
    let cells = receipt.as_object().and_then(|receipt| receipt.get("cells")).and_then(Json::as_array).expect("cells");
    assert_eq!(cells.len(), 1, "{cells:?}");
    cells[0].as_object().expect("a cell").clone()
}

fn text<'a>(cell: &'a Object, name: &str) -> &'a str {
    cell.get(name).and_then(Json::as_str).unwrap_or_default()
}

/// A receipt of a passing companion-only run on `environment` at `head`.
fn companion_only_receipt(history: &History, environment: &str, head: &ObjectId) -> Json {
    let value = plan_value(head, vec![companion_only(environment)]);
    let stage = tempfile::tempdir().expect("temp");
    stage_cases(stage.path(), &key(environment, "L1"), Some(&passing(&plan(&value), &key(environment, "L1"))));
    record(history, &value, environment, head, stage.path(), "complete").expect("records")
}

// --- Deciding ---------------------------------------------------------------------

struct NoReports;

impl Availability for NoReports {
    fn report(&self, _: &Observation, _: &ReportReference) -> Retained {
        Retained::Unretrievable
    }
    fn proof(&self, _: &Observation, _: ProofFile) -> Retained {
        Retained::Unretrievable
    }
}

fn note(receipt: &Json, environment: &str, commit: &ObjectId) -> Candidate {
    Candidate {
        environment: environment.to_owned(),
        commit: commit.clone(),
        rank: 0,
        source: Source::Note,
        document: CandidateDocument::Text(evidence_client::canonical::canonical(receipt)),
        found_for: Vec::new(),
        proofs: BTreeMap::new(),
    }
}

fn decide_at(history: &History, plan_value: &Value, head: &ObjectId, candidates: &[Candidate]) -> VerificationResult {
    let request = VerificationRequest::every_cell(RepositoryContext::rusty_biscuit(), Scope::Main, head.clone(), plan(plan_value))
        .expect("request");
    ready(decide(&request, candidates, &history.repo, &NoReports)).expect("decides")
}

fn state(result: &VerificationResult, cell: &CellKey) -> (CellState, Vec<String>) {
    let decision = result.decisions.iter().find(|decision| &decision.cell == cell).expect("decided");
    (decision.state, decision.reasons.clone())
}

fn has_code(reasons: &[String], code: &str) -> bool {
    reasons.iter().any(|reason| reason.starts_with(&format!("{code}:")))
}

// --- The shared identity -------------------------------------------------------

#[test]
fn the_identity_is_domain_tagged_and_binds_inputs_invocation_and_environment() {
    let mut history = History::new();
    let base = history.base.clone();
    let identity = |history: &History, value: &Value, cell: &CellKey, head: &ObjectId| {
        let plan = plan(value);
        let planned = plan.cell(cell).expect("planned").clone();
        match ready(maintenance_gate_identity(&history.repo, &plan, &planned, head)).expect("reads") {
            Some(InputIdentity::Proved(identity)) => identity,
            other => panic!("{other:?}"),
        }
    };
    let ubuntu = key(UBUNTU, "L1");
    let at_base = identity(&history, &plan_value(&base, vec![companion_only(UBUNTU)]), &ubuntu, &base);
    assert_eq!(evidence_client::qualification::MAINTENANCE_IDENTITY_DOMAIN, "maintenance-gate-input/v1");
    assert_eq!(at_base.len(), 64);

    let unrelated = history.edit("README.md");
    assert_eq!(identity(&history, &plan_value(&unrelated, vec![companion_only(UBUNTU)]), &ubuntu, &unrelated), at_base);
    for path in INPUTS {
        let edited = history.edit(path);
        assert_ne!(identity(&history, &plan_value(&edited, vec![companion_only(UBUNTU)]), &ubuntu, &edited), at_base, "{path}");
    }
    let mut renamed = companion_only(UBUNTU);
    renamed["companions"][0]["recipe"] = "bash scripts/sweep-tests.sh --verbose".into();
    assert_ne!(identity(&history, &plan_value(&base, vec![renamed]), &ubuntu, &base), at_base, "the invocation is bound");
    let macos = identity(&history, &plan_value(&base, vec![companion_only(MACOS)]), &key(MACOS, "L1"), &base);
    assert_ne!(macos, at_base, "each environment has its own identity");
    let mixed_identity = identity(&history, &plan_value(&base, vec![mixed(UBUNTU, None)]), &ubuntu, &base);
    assert_ne!(mixed_identity, at_base, "a mixed cell also binds its ordinary Cargo inputs");
    let rust = history.edit("scripts/ci-rollup.rs");
    assert_eq!(identity(&history, &plan_value(&rust, vec![companion_only(UBUNTU)]), &ubuntu, &rust), at_base);
    assert_ne!(identity(&history, &plan_value(&rust, vec![mixed(UBUNTU, None)]), &ubuntu, &rust), mixed_identity);

    let ordinary_plan = plan(&plan_value(&base, vec![ordinary(UBUNTU)]));
    let planned = ordinary_plan.cell(&ubuntu).expect("planned").clone();
    assert_eq!(ready(maintenance_gate_identity(&history.repo, &ordinary_plan, &planned, &base)).expect("reads"), None);
}

#[test]
fn lookups_key_maintenance_cells_by_their_shared_identity() {
    let history = History::new();
    let base = history.base.clone();
    let tree = history.repo.tree(&base);
    let value = plan_value(&base, vec![companion_only(UBUNTU), mixed(MACOS, Some(FILTER))]);
    let plan = plan(&value);
    let planned = plan.cell(&key(UBUNTU, "L1")).expect("planned").clone();
    let descriptors = ready(input_descriptors(&history.repo, &plan, &planned, &base, &tree)).expect("reads");
    let Some(InputIdentity::Proved(expected)) =
        ready(maintenance_gate_identity(&history.repo, &plan, &planned, &base)).expect("reads")
    else {
        panic!("proved")
    };
    assert_eq!(descriptors, vec![InputDescriptor::Identity(expected), InputDescriptor::Tree(tree.clone())]);
    let narrowed = plan.cell(&key(MACOS, "L1")).expect("planned").clone();
    let descriptors = ready(input_descriptors(&history.repo, &plan, &narrowed, &base, &tree)).expect("reads");
    assert_eq!(descriptors, vec![InputDescriptor::narrowed(&crate::common::test_input(FILTER), tree)]);
}

// --- The recorder -------------------------------------------------------------

#[test]
fn a_companion_only_l1_is_recorded_from_its_staged_case_results() {
    let history = History::new();
    let base = history.base.clone();
    let receipt = companion_only_receipt(&history, UBUNTU, &base);
    let cell = receipt_cell(&receipt);
    let value = plan_value(&base, vec![companion_only(UBUNTU)]);
    let plan = plan(&value);
    let planned = plan.cell(&key(UBUNTU, "L1")).expect("planned").clone();
    let Some(InputIdentity::Proved(expected)) =
        ready(maintenance_gate_identity(&history.repo, &plan, &planned, &base)).expect("reads")
    else {
        panic!("proved")
    };
    assert_eq!(text(&cell, "report"), "companions/L1/repo-deps/companions.json");
    assert!(is_maintenance_report(text(&cell, "report")));
    assert_eq!(text(&cell, "gate_input_identity"), expected);
    assert_eq!((text(&cell, "outcome"), text(&cell, "completion")), ("pass", "complete"));
    assert_eq!(
        evidence_client::canonical::canonical(cell.get("counts").expect("counts")),
        r#"{"errored":0,"failed":0,"passed":2,"skipped":0,"total":2}"#
    );
    assert_eq!(evidence_client::canonical::canonical(cell.get("duration_s").expect("duration")), "1.0");
    assert!(!cell.contains("failed_tests") && !cell.contains("test_filter"), "{cell:?}");
}

#[test]
fn a_failed_case_is_attributed_by_suite_and_case() {
    let history = History::new();
    let base = history.base.clone();
    let value = plan_value(&base, vec![companion_only(UBUNTU)]);
    let stage = tempfile::tempdir().expect("temp");
    let cell = key(UBUNTU, "L1");
    stage_cases(stage.path(), &cell, Some(&results(&plan(&value), &cell, &[(CASES[0], "pass"), (CASES[1], "fail")])));
    let receipt = record(&history, &value, UBUNTU, &base, stage.path(), "complete").expect("records");
    let cell = receipt_cell(&receipt);
    assert_eq!((text(&cell, "outcome"), text(&cell, "completion")), ("fail", "complete"));
    assert_eq!(evidence_client::canonical::canonical(cell.get("failed_tests").expect("named")), r#"["sweep::space_at_floor"]"#);
    assert_eq!(evidence_client::canonical::canonical(cell.get("exit_code").expect("exit")), "1");
}

#[test]
fn missing_case_results_leave_the_cell_partial_and_never_reusable() {
    let history = History::new();
    let base = history.base.clone();
    let value = plan_value(&base, vec![companion_only(UBUNTU)]);
    let stage = tempfile::tempdir().expect("temp");
    stage_cases(stage.path(), &key(UBUNTU, "L1"), None);
    let receipt = record(&history, &value, UBUNTU, &base, stage.path(), "complete").expect("records");
    let cell = receipt_cell(&receipt);
    assert_eq!((text(&cell, "outcome"), text(&cell, "completion")), ("fail", "partial"));
    let result = decide_at(&history, &value, &base, &[note(&receipt, UBUNTU, &base)]);
    let (decided, reasons) = state(&result, &key(UBUNTU, "L1"));
    assert_ne!(decided, CellState::Accepted, "{reasons:?}");
    assert!(has_code(&result.rejections, "incomplete-run"), "{:?}", result.rejections);
}

#[test]
fn a_cell_this_run_did_not_perform_is_not_recorded() {
    let history = History::new();
    let base = history.base.clone();
    let value = plan_value(&base, vec![companion_only(UBUNTU), companion_only(MACOS)]);
    let stage = tempfile::tempdir().expect("temp");
    let error = record(&history, &value, UBUNTU, &base, stage.path(), "complete").expect_err("nothing staged");
    assert!(error.to_string().contains("nothing to publish"), "{error}");
    // Only the run's own environment is recorded, even with both staged.
    stage_cases(stage.path(), &key(UBUNTU, "L1"), Some(&passing(&plan(&value), &key(UBUNTU, "L1"))));
    let receipt = record(&history, &value, UBUNTU, &base, stage.path(), "complete").expect("records");
    assert_eq!(text(&receipt_cell(&receipt), "package"), PACKAGE);
}

#[test]
fn a_mixed_cell_aggregates_its_rust_report_and_case_results_once() {
    let history = History::new();
    let base = history.base.clone();
    let value = plan_value(&base, vec![mixed(UBUNTU, Some(FILTER))]);
    let stage = tempfile::tempdir().expect("temp");
    stage_junit(stage.path());
    stage_cases(stage.path(), &key(UBUNTU, "L1"), Some(&results(&plan(&value), &key(UBUNTU, "L1"), &[(CASES[0], "pass"), (CASES[1], "fail")])));
    let receipt = record(&history, &value, UBUNTU, &base, stage.path(), "complete").expect("records");
    let cell = receipt_cell(&receipt);
    assert_eq!(text(&cell, "report"), "companions/L1/repo-deps/companions.json");
    assert_eq!(text(&cell, "test_filter"), FILTER);
    assert_eq!(
        evidence_client::canonical::canonical(cell.get("counts").expect("counts")),
        r#"{"errored":0,"failed":1,"passed":2,"skipped":0,"total":3}"#
    );
    assert_eq!(text(&cell, "outcome"), "fail");
    assert_eq!(evidence_client::canonical::canonical(cell.get("failed_tests").expect("named")), r#"["sweep::space_at_floor"]"#);
    assert_eq!(evidence_client::canonical::canonical(cell.get("cargo_reports").expect("named")), r#"["L1/repo-deps.xml"]"#);

    // Its observation cites the nextest report before the case results, as
    // a hosted mixed observation does, and its cell keeps the hosted shape.
    let reader = evidence_client::contracts::HostReportReader::new(stage.path());
    let adapted = evidence_client::contracts::adapt_receipt(&receipt, &reader).expect("adapts");
    let observation = &adapted.collection.as_object().and_then(|c| c.get("observations")).and_then(Json::as_array).expect("observations")[0];
    let observation = observation.as_object().expect("an observation");
    let cited: Vec<&str> = observation
        .get("reports").and_then(Json::as_array).expect("reports").iter()
        .map(|report| report.as_object().and_then(|report| report.get("path")).and_then(Json::as_str).expect("a path"))
        .collect();
    assert_eq!(cited, ["L1/repo-deps.xml", "companions/L1/repo-deps/companions.json"]);
    assert!(!observation.get("cell").and_then(Json::as_object).expect("cell").contains("cargo_reports"));

    // A nextest report the host no longer holds refuses the adaptation at
    // the field that named it.
    std::fs::remove_file(stage.path().join("L1/repo-deps.xml")).expect("removed");
    let problems = evidence_client::contracts::adapt_receipt(&receipt, &reader).expect_err("refused");
    assert!(problems.iter().any(|problem| problem.code == "report-unavailable" && problem.pointer == "/cells/0/cargo_reports"), "{problems:?}");

    // Without its case results the mixed cell is partial, whatever nextest said.
    let stage = tempfile::tempdir().expect("temp");
    stage_junit(stage.path());
    let receipt = record(&history, &value, UBUNTU, &base, stage.path(), "complete").expect("records");
    assert_eq!(text(&receipt_cell(&receipt), "completion"), "partial");
}

#[test]
fn ordinary_receipts_keep_their_nextest_report_names() {
    let history = History::new();
    let base = history.base.clone();
    let value = plan_value(&base, vec![ordinary(UBUNTU)]);
    let stage = tempfile::tempdir().expect("temp");
    stage_junit(stage.path());
    // A stray companion directory is not this plan's business.
    stage_cases(stage.path(), &key(UBUNTU, "L1"), None);
    let receipt = record(&history, &value, UBUNTU, &base, stage.path(), "complete").expect("records");
    let cell = receipt_cell(&receipt);
    assert_eq!(text(&cell, "report"), "L1/repo-deps.xml");
    assert!(!is_maintenance_report(text(&cell, "report")));
    assert!(!cell.contains("cargo_reports"));
}

#[test]
fn a_receipt_cell_names_its_nextest_reports_only_as_a_non_empty_list_beside_its_report() {
    let history = History::new();
    let base = history.base.clone();
    let value = plan_value(&base, vec![mixed(UBUNTU, Some(FILTER))]);
    let stage = tempfile::tempdir().expect("temp");
    stage_junit(stage.path());
    stage_cases(stage.path(), &key(UBUNTU, "L1"), Some(&passing(&plan(&value), &key(UBUNTU, "L1"))));
    let receipt = record(&history, &value, UBUNTU, &base, stage.path(), "complete").expect("records");
    assert!(evidence_client::contracts::validate_receipt(&receipt).is_empty());
    let report = text(&receipt_cell(&receipt), "report").to_owned();
    for malformed in [json!([]), json!(["L1/repo-deps.xml", ""]), json!("L1/repo-deps.xml"), json!([report])] {
        let mut changed: Value = serde_json::from_str(&evidence_client::canonical::canonical(&receipt)).expect("json");
        changed["cells"][0]["cargo_reports"] = malformed.clone();
        let changed = load_strict(changed.to_string().as_bytes(), usize::MAX).expect("loads");
        let problems = evidence_client::contracts::validate_receipt(&changed);
        assert!(
            problems.iter().any(|problem| problem.code == "malformed-receipt" && problem.pointer == "/cells/0/cargo_reports"),
            "{malformed}: {problems:?}"
        );
    }
}

// --- The case-result reader: robustness ------------------------------------

#[test]
fn every_malformed_case_result_is_refused_with_its_location() {
    let history = History::new();
    let base = history.base.clone();
    let value = plan_value(&base, vec![companion_only(UBUNTU)]);
    let plan = plan(&value);
    let cell = key(UBUNTU, "L1");
    let planned = plan.cell(&cell).expect("planned").clone();
    let good = passing(&plan, &cell);
    let read = |bytes: &[u8]| read_case_results(bytes, &planned, "companions.json");
    assert!(read(serde_json::to_string(&good).expect("JSON").as_bytes()).is_ok(), "control");

    let edit = |change: &dyn Fn(&mut Value)| {
        let mut value = good.clone();
        change(&mut value);
        serde_json::to_string(&value).expect("JSON")
    };
    let cases: Vec<(&str, String, &str)> = vec![
        ("null document", "null".to_owned(), "a JSON object"),
        ("empty document", "{}".to_owned(), "/sweep is absent"),
        ("suite null", edit(&|value| value["sweep"] = Value::Null), "/sweep must be an object"),
        ("wrong cell", edit(&|value| value["sweep"]["cell"] = "repo-deps/macos-latest/L1".into()), "/sweep/cell"),
        ("cell absent", edit(&|value| { value["sweep"].as_object_mut().expect("o").remove("cell"); }), "/sweep/cell"),
        ("wrong identity", edit(&|value| value["sweep"]["identity"] = "0".repeat(64).into()), "/sweep/identity"),
        ("cases null", edit(&|value| value["sweep"]["cases"] = Value::Null), "/sweep/cases"),
        ("cases a list", edit(&|value| value["sweep"]["cases"] = json!([])), "/sweep/cases"),
        ("cases empty", edit(&|value| value["sweep"]["cases"] = json!({})), "is absent; the plan lists"),
        ("missing case", edit(&|value| { value["sweep"]["cases"].as_object_mut().expect("o").remove(CASES[1]); }), "space_at_floor is absent"),
        ("extra case", edit(&|value| value["sweep"]["cases"]["space_bogus"] = json!({"outcome": "pass", "duration_s": 0})), "space_bogus is not a case"),
        ("skipped case", edit(&|value| value["sweep"]["cases"][CASES[0]]["outcome"] = "skip".into()), "/outcome must be"),
        ("case null", edit(&|value| value["sweep"]["cases"][CASES[0]] = Value::Null), "space_above_floor must be an object"),
        ("duration a string", edit(&|value| value["sweep"]["cases"][CASES[0]]["duration_s"] = "1".into()), "duration_s"),
        ("duration negative", edit(&|value| value["sweep"]["cases"][CASES[0]]["duration_s"] = json!(-1)), "duration_s"),
        ("counts absent", edit(&|value| { value["sweep"].as_object_mut().expect("o").remove("counts"); }), "/sweep/counts must be"),
        ("counts inconsistent", edit(&|value| value["sweep"]["counts"]["passed"] = json!(1)), "/sweep/counts/passed"),
        ("counts a string", edit(&|value| value["sweep"]["counts"]["total"] = "2".into()), "/sweep/counts/total"),
        ("counts extra", edit(&|value| value["sweep"]["counts"]["flaky"] = json!(0)), "exactly total"),
        ("outcome contradicts", edit(&|value| value["sweep"]["outcome"] = "failure".into()), "/sweep/outcome"),
        ("trailing content", format!("{} {{}}", serde_json::to_string(&good).expect("JSON")), "strict JSON"),
    ];
    for (name, bytes, located) in cases {
        let error = read(bytes.as_bytes()).expect_err(name);
        assert!(error.to_string().contains(located), "{name}: {error}");
    }
    let duplicate = format!(r#"{{"sweep":{},"sweep":{}}}"#, good["sweep"], good["sweep"]);
    assert!(read(duplicate.as_bytes()).expect_err("duplicate").to_string().contains("strict JSON"));
    // A failing case is valid input, never a pass.
    let failing = results(&plan, &cell, &[(CASES[0], "fail"), (CASES[1], "pass")]);
    let read = read(serde_json::to_string(&failing).expect("JSON").as_bytes()).expect("valid");
    assert!(!read.passed_all());
    assert_eq!(read.failing, vec!["sweep::space_above_floor".to_owned()]);
}

#[test]
fn malformed_case_results_refuse_the_receipt() {
    let history = History::new();
    let base = history.base.clone();
    let value = plan_value(&base, vec![companion_only(UBUNTU)]);
    let stage = tempfile::tempdir().expect("temp");
    let mut bad = passing(&plan(&value), &key(UBUNTU, "L1"));
    bad["sweep"]["cases"][CASES[0]]["outcome"] = "skip".into();
    stage_cases(stage.path(), &key(UBUNTU, "L1"), Some(&bad));
    let error = record(&history, &value, UBUNTU, &base, stage.path(), "complete").expect_err("refused");
    assert!(error.to_string().contains("companions/L1/repo-deps/companions.json: /sweep/cases/space_above_floor/outcome"), "{error}");
}

#[test]
fn the_plan_reader_refuses_malformed_maintenance_fields_with_their_location() {
    let base = ObjectId("a".repeat(40));
    assert!(Plan::from_value(&lossless(&plan_value(&base, vec![companion_only(UBUNTU)])), "plan").is_ok(), "control");
    let edit = |change: &dyn Fn(&mut Value)| {
        let mut cell = companion_only(UBUNTU);
        change(&mut cell);
        Plan::from_value(&lossless(&plan_value(&base, vec![cell])), "plan").expect_err("refused").to_string()
    };
    let cases: Vec<(&str, String, &str)> = vec![
        ("maintenance null", edit(&|cell| cell["companions"][0]["maintenance"] = Value::Null), "/cells/0/companions/0/maintenance"),
        ("maintenance a list", edit(&|cell| cell["companions"][0]["maintenance"] = json!([])), "/cells/0/companions/0/maintenance"),
        ("cases absent", edit(&|cell| { cell["companions"][0]["maintenance"].as_object_mut().expect("o").remove("cases"); }), "maintenance/cases: invalid-plan: is required"),
        ("inputs null", edit(&|cell| cell["companions"][0]["maintenance"]["inputs"] = Value::Null), "maintenance/inputs"),
        ("case not a string", edit(&|cell| cell["companions"][0]["maintenance"]["cases"] = json!([1])), "maintenance/cases/0"),
        ("marker null", edit(&|cell| cell["companions_only"] = Value::Null), "/cells/0/companions_only"),
        ("marker false", edit(&|cell| cell["companions_only"] = false.into()), "/cells/0/companions_only"),
        ("marker a string", edit(&|cell| cell["companions_only"] = "true".into()), "/cells/0/companions_only"),
        ("execution a number", edit(&|cell| cell["execution"] = json!(1)), "/cells/0/execution"),
    ];
    for (name, error, located) in cases {
        assert!(error.contains(located), "{name}: {error}");
    }
    let mut absent = companion_only(UBUNTU);
    absent.as_object_mut().expect("o").remove("companions_only");
    absent["companions"][0].as_object_mut().expect("o").remove("maintenance");
    let plan = plan(&plan_value(&base, vec![absent]));
    let planned = plan.cell(&key(UBUNTU, "L1")).expect("planned");
    assert!(!planned.companions_only && !planned.maintenance_bearing(), "absence is ordinary work");
}

// --- Qualification ------------------------------------------------------------

#[test]
fn a_maintenance_result_is_reused_on_its_own_environment_while_its_inputs_hold() {
    let mut history = History::new();
    let base = history.base.clone();
    let receipt = companion_only_receipt(&history, UBUNTU, &base);
    let candidates = [note(&receipt, UBUNTU, &base)];

    let exact = decide_at(&history, &plan_value(&base, vec![companion_only(UBUNTU)]), &base, &candidates);
    assert_eq!(state(&exact, &key(UBUNTU, "L1")).0, CellState::Accepted, "{:?}", exact.rejections);

    let unrelated = history.edit("README.md");
    let later = decide_at(&history, &plan_value(&unrelated, vec![companion_only(UBUNTU)]), &unrelated, &candidates);
    let (decided, reasons) = state(&later, &key(UBUNTU, "L1"));
    assert_eq!(decided, CellState::Accepted, "{reasons:?} {:?}", later.rejections);
    let accepted = later.accepted_evidence.iter().find(|accepted| accepted.cell == key(UBUNTU, "L1")).expect("accepted");
    assert_eq!(accepted.origin, "prior-local");
}

#[test]
fn a_changed_script_fixture_runner_or_registration_input_misses() {
    let mut history = History::new();
    let base = history.base.clone();
    let receipt = companion_only_receipt(&history, UBUNTU, &base);
    let candidates = [note(&receipt, UBUNTU, &base)];
    for path in ["scripts/sweep.sh", "scripts/sweep-tests.sh", "scripts/ci/companion_suites.py", "ci-planner/lib/src/maintenance/sweep.rs"] {
        let edited = history.edit(path);
        let result = decide_at(&history, &plan_value(&edited, vec![companion_only(UBUNTU)]), &edited, &candidates);
        let (decided, reasons) = state(&result, &key(UBUNTU, "L1"));
        assert_ne!(decided, CellState::Accepted, "{path}");
        assert!(has_code(&reasons, "gate-inputs-changed"), "{path}: {reasons:?}");
    }
}

#[test]
fn an_exact_tree_result_of_an_old_invocation_is_refused() {
    let history = History::new();
    let base = history.base.clone();
    let receipt = companion_only_receipt(&history, UBUNTU, &base);
    for change in ["recipe", "cases"] {
        let mut cell = companion_only(UBUNTU);
        if change == "recipe" {
            cell["companions"][0]["recipe"] = "bash scripts/sweep-tests.sh --strict".into();
        } else {
            cell["companions"][0]["maintenance"]["cases"] = json!([CASES[0]]);
        }
        let result = decide_at(&history, &plan_value(&base, vec![cell]), &base, &[note(&receipt, UBUNTU, &base)]);
        let (decided, reasons) = state(&result, &key(UBUNTU, "L1"));
        assert_ne!(decided, CellState::Accepted, "{change}");
        assert!(has_code(&reasons, "gate-inputs-changed"), "{change}: {reasons:?}");
    }
}

#[test]
fn a_result_from_another_bash_host_is_refused() {
    let history = History::new();
    let base = history.base.clone();
    let macos = companion_only_receipt(&history, MACOS, &base);
    let result = decide_at(&history, &plan_value(&base, vec![companion_only(UBUNTU)]), &base, &[note(&macos, MACOS, &base)]);
    assert_ne!(state(&result, &key(UBUNTU, "L1")).0, CellState::Accepted);

    // A narrowed maintenance result never crosses hosts the way a
    // document-only reader's does.
    let value = plan_value(&base, vec![mixed(MACOS, Some(FILTER))]);
    let stage = tempfile::tempdir().expect("temp");
    stage_junit(stage.path());
    stage_cases(stage.path(), &key(MACOS, "L1"), Some(&passing(&plan(&value), &key(MACOS, "L1"))));
    let receipt = record(&history, &value, MACOS, &base, stage.path(), "complete").expect("records");
    let ubuntu_plan = plan_value(&base, vec![mixed(UBUNTU, Some(FILTER))]);
    let result = decide_at(&history, &ubuntu_plan, &base, &[note(&receipt, MACOS, &base)]);
    let (decided, reasons) = state(&result, &key(UBUNTU, "L1"));
    assert_ne!(decided, CellState::Accepted);
    assert!(has_code(&reasons, "maintenance-host"), "{reasons:?}");
}

#[test]
fn a_provisional_run_is_refused() {
    let history = History::new();
    let base = history.base.clone();
    let value = plan_value(&base, vec![companion_only(UBUNTU)]);
    let stage = tempfile::tempdir().expect("temp");
    stage_cases(stage.path(), &key(UBUNTU, "L1"), Some(&passing(&plan(&value), &key(UBUNTU, "L1"))));
    let receipt = record(&history, &value, UBUNTU, &base, stage.path(), "partial").expect("records");
    let result = decide_at(&history, &value, &base, &[note(&receipt, UBUNTU, &base)]);
    assert_ne!(state(&result, &key(UBUNTU, "L1")).0, CellState::Accepted);
    assert!(has_code(&result.rejections, "incomplete-run"), "{:?}", result.rejections);
}

#[test]
fn a_historical_ordinary_receipt_still_qualifies_unchanged() {
    let history = History::new();
    let base = history.base.clone();
    let value = plan_value(&base, vec![ordinary(UBUNTU)]);
    let stage = tempfile::tempdir().expect("temp");
    stage_junit(stage.path());
    let receipt = record(&history, &value, UBUNTU, &base, stage.path(), "complete").expect("records");
    let bytes = evidence_client::canonical::canonical(&receipt);
    let result = decide_at(&history, &value, &base, &[note(&receipt, UBUNTU, &base)]);
    assert_eq!(state(&result, &key(UBUNTU, "L1")).0, CellState::Accepted, "{:?}", result.rejections);
    assert_eq!(evidence_client::canonical::canonical(&receipt), bytes, "the receipt is read, never rewritten");

    // Old owner L1 evidence proves no maintenance check.
    let maintained = plan_value(&base, vec![mixed(UBUNTU, None)]);
    let result = decide_at(&history, &maintained, &base, &[note(&receipt, UBUNTU, &base)]);
    let (decided, reasons) = state(&result, &key(UBUNTU, "L1"));
    assert_ne!(decided, CellState::Accepted);
    assert!(has_code(&reasons, "maintenance-unproved"), "{reasons:?}");
}

#[test]
fn a_maintenance_result_never_satisfies_a_plain_l1_even_on_the_exact_tree() {
    let history = History::new();
    let base = history.base.clone();
    let companion = companion_only_receipt(&history, UBUNTU, &base);
    let value = plan_value(&base, vec![mixed(UBUNTU, None)]);
    let stage = tempfile::tempdir().expect("temp");
    stage_junit(stage.path());
    stage_cases(stage.path(), &key(UBUNTU, "L1"), Some(&passing(&plan(&value), &key(UBUNTU, "L1"))));
    let mixed_receipt = record(&history, &value, UBUNTU, &base, stage.path(), "complete").expect("records");
    // The plain plan is the plan after the registration is removed: no
    // attachment names the suite.
    let plain = plan_value(&base, vec![ordinary(UBUNTU)]);
    for (name, receipt) in [("companion-only", &companion), ("mixed", &mixed_receipt)] {
        let result = decide_at(&history, &plain, &base, &[note(receipt, UBUNTU, &base)]);
        let (decided, reasons) = state(&result, &key(UBUNTU, "L1"));
        assert_ne!(decided, CellState::Accepted, "{name}");
        assert!(has_code(&reasons, "maintenance-mismatch"), "{name}: {reasons:?}");
    }
}

#[test]
fn a_mixed_narrowed_cell_needs_its_exact_tree_and_filter() {
    let mut history = History::new();
    let base = history.base.clone();
    let value = plan_value(&base, vec![mixed(UBUNTU, Some(FILTER))]);
    let stage = tempfile::tempdir().expect("temp");
    stage_junit(stage.path());
    stage_cases(stage.path(), &key(UBUNTU, "L1"), Some(&passing(&plan(&value), &key(UBUNTU, "L1"))));
    let receipt = record(&history, &value, UBUNTU, &base, stage.path(), "complete").expect("records");
    let candidates = [note(&receipt, UBUNTU, &base)];

    let exact = decide_at(&history, &value, &base, &candidates);
    assert_eq!(state(&exact, &key(UBUNTU, "L1")).0, CellState::Accepted, "{:?}", exact.rejections);

    let unrelated = history.edit("README.md");
    let later = decide_at(&history, &plan_value(&unrelated, vec![mixed(UBUNTU, Some(FILTER))]), &unrelated, &candidates);
    let (decided, reasons) = state(&later, &key(UBUNTU, "L1"));
    assert_ne!(decided, CellState::Accepted);
    assert!(has_code(&reasons, "gate-inputs-changed"), "{reasons:?}");

    let other_filter = decide_at(&history, &plan_value(&base, vec![mixed(UBUNTU, Some("test(=other)"))]), &base, &candidates);
    assert_ne!(state(&other_filter, &key(UBUNTU, "L1")).0, CellState::Accepted);

    // A legacy companion beside the attachment keeps the cell executing.
    let mut legacy = mixed(UBUNTU, Some(FILTER));
    legacy["companions"].as_array_mut().expect("list").push(json!({"name": "test_schema.py", "recipe": "python3 x"}));
    let result = decide_at(&history, &plan_value(&base, vec![legacy]), &base, &candidates);
    let (decided, reasons) = state(&result, &key(UBUNTU, "L1"));
    assert_ne!(decided, CellState::Accepted);
    assert!(has_code(&reasons, "not-reusable"), "{reasons:?}");
}

#[test]
fn a_companion_only_l1_supplies_no_compile_coverage_for_its_check() {
    let history = History::new();
    let base = history.base.clone();
    let receipt = companion_only_receipt(&history, UBUNTU, &base);
    let check = json!({"package": PACKAGE, "environment": UBUNTU, "gate": "check", "reusable": true, "target_kinds": ["lib"]});
    let value = plan_value(&base, vec![companion_only(UBUNTU), check]);
    let result = decide_at(&history, &value, &base, &[note(&receipt, UBUNTU, &base)]);
    assert_eq!(state(&result, &key(UBUNTU, "L1")).0, CellState::Accepted);
    let (decided, reasons) = state(&result, &key(UBUNTU, "check"));
    assert_ne!(decided, CellState::Accepted);
    assert!(has_code(&reasons, "check-not-covered"), "{reasons:?}");
}

// --- Command proofs -------------------------------------------------------------

fn lint_cell() -> Value {
    json!({
        "package": PACKAGE, "environment": UBUNTU, "gate": "lint", "reusable": false, "companions_only": true,
        "target_kinds": [], "companions": [attachment(UBUNTU, "lint", "bash -n scripts/sweep.sh")],
    })
}

const STATUS: &str = r#"{"package":"repo-deps","job":"lint","environment":"ubuntu-latest","result":"success"}"#;

fn completion_record(head: &ObjectId) -> String {
    format!(
        r#"{{"schema_version":1,"package":"repo-deps","environment":"ubuntu-latest","gate":"lint","complete":true,"head":"{}","run":"500","attempt":1,"reports":[]}}"#,
        head.0
    )
}

fn artifact(reference: &str, content: &str) -> ArtifactRef {
    ArtifactRef {
        reference: reference.to_owned(),
        sha256: evidence_client::canonical::identity(content),
        bytes: content.len() as u64,
    }
}

fn lint_decision(history: &History, observed_at: &ObjectId, head: &ObjectId, policy: CommandPolicy) -> Vec<String> {
    let value = plan_value(head, vec![lint_cell()]);
    let plan = plan(&value);
    let cell = key(UBUNTU, "lint");
    let planned = plan.cell(&cell).expect("planned").clone();
    // The producer's recorded identity is the shared one at its own head.
    let at_observation = self::plan(&plan_value(observed_at, vec![lint_cell()]));
    let recorded = match ready(maintenance_gate_identity(&history.repo, &at_observation, &planned, observed_at)).expect("reads") {
        Some(InputIdentity::Proved(identity)) => identity,
        other => panic!("{other:?}"),
    };
    let body = CommandObservationBody {
        repository_id: RepositoryContext::rusty_biscuit().repository_id,
        environment: UBUNTU.to_owned(),
        head: observed_at.0.clone(),
        tree: history.repo.tree(observed_at).0,
        run: CommandRun { workflow: WORKFLOW_PATH.to_owned(), run_id: "500".to_owned(), attempt: 1 },
        package: PACKAGE.to_owned(),
        gate: "lint".to_owned(),
        gate_input_identity: recorded,
        invocation: Invocation {
            command: "lint".to_owned(),
            target_kinds: Vec::new(),
            dependents: Vec::new(),
            companions: vec![Companion { name: "sweep".to_owned(), identity: planned.companions[0].identity.clone() }],
        },
        outcome: "pass".to_owned(),
        status: artifact("status-repo-deps-lint-ubuntu-latest/status.json", STATUS),
        completion: Some(artifact("completion-repo-deps-lint-ubuntu-latest/completion.json", &completion_record(observed_at))),
        retry_of: None,
    };
    let observation = CommandObservation::new(body).expect("a valid command observation");
    let artifacts = BTreeMap::from([(
        observation.id().to_owned(),
        CommandArtifacts {
            status: Some(STATUS.as_bytes().to_vec()),
            completion: Some(completion_record(observed_at).into_bytes()),
            ..CommandArtifacts::default()
        },
    )]);
    let groups = [CommandGroup::new(vec![observation]).expect("a group")];
    let decided =
        ready(resolve_command_proofs(&plan, head, &cell, &groups, &artifacts, &history.repo, policy)).expect("resolves");
    let mut reasons = decided.reasons.clone();
    reasons.insert(0, format!("state: {:?}", decided.state));
    reasons
}

#[test]
fn release_readiness_reuses_a_syntax_lint_only_under_its_identity_and_scheduling_never_does() {
    let mut history = History::new();
    let base = history.base.clone();
    let accepted = lint_decision(&history, &base, &base, CommandPolicy::Release);
    assert_eq!(accepted[0], "state: Accepted", "{accepted:?}");

    let unrelated = history.edit("README.md");
    assert_eq!(lint_decision(&history, &base, &unrelated, CommandPolicy::Release)[0], "state: Accepted");

    let edited = history.edit("scripts/sweep.sh");
    let refused = lint_decision(&history, &base, &edited, CommandPolicy::Release);
    assert_ne!(refused[0], "state: Accepted");
    assert!(has_code(&refused, "gate-inputs-changed"), "{refused:?}");

    // Scheduling credits a lint's Clippy, never its syntax checks, and only
    // with a captured run, which this record has none of.
    let scheduled = lint_decision(&history, &base, &base, CommandPolicy::Scheduling);
    assert_ne!(scheduled[0], "state: Accepted");
    assert!(has_code(&scheduled, "execution-unproved"), "{scheduled:?}");
}

// --- Hosted envelopes ------------------------------------------------------------

fn run() -> RunContext {
    RunContext {
        run_id: "777".to_owned(),
        attempt: 1,
        workflow: WORKFLOW_PATH.to_owned(),
        host_os: "Linux".to_owned(),
        host_kernel: "Linux 6.8".to_owned(),
    }
}

fn hosted_completion(head: &ObjectId, nextest: bool, reports: &[&str]) -> Vec<u8> {
    let mut record = json!({
        "schema_version": 1, "package": PACKAGE, "environment": UBUNTU, "gate": "L1", "complete": true,
        "head": head.0, "run": "777", "attempt": 1, "reports": reports,
    });
    if nextest {
        record["nextest_version"] = "0.9.100".into();
    }
    serde_json::to_vec(&record).expect("JSON")
}

fn emit(history: &History, value: &Value, stage: &Path, completion: &[u8]) -> Result<Json, EvidenceError> {
    let plan_bytes = serde_json::to_vec(value).expect("JSON");
    let completion_path = stage.join("completion.json");
    std::fs::write(&completion_path, completion).expect("completion");
    let head = ObjectId(value["head"].as_str().expect("head").to_owned());
    let request = EmitRequest {
        plan: &plan_bytes,
        cell: "repo-deps/ubuntu-latest/L1",
        stage,
        completion: Some(&completion_path),
        status: None,
        gate_outcome: "success",
        run: &run(),
        checkout: &head,
    };
    let bytes = ready(build_envelope(&request, &history.repo))?;
    Ok(load_strict(&bytes, 1 << 20).expect("an envelope"))
}

fn observation_of(envelope: &Json) -> Object {
    envelope.as_object().and_then(|envelope| envelope.get("observation")).and_then(Json::as_object).expect("observation").clone()
}

#[test]
fn a_hosted_companion_only_cell_proves_through_its_case_listing() {
    let history = History::new();
    let base = history.base.clone();
    let value = plan_value(&base, vec![companion_only(UBUNTU)]);
    let stage = tempfile::tempdir().expect("temp");
    stage_cases(stage.path(), &key(UBUNTU, "L1"), Some(&passing(&plan(&value), &key(UBUNTU, "L1"))));
    let envelope = emit(&history, &value, stage.path(), &hosted_completion(&base, false, &[])).expect("an envelope");
    let observation = observation_of(&envelope);
    let proof = observation.get("proof").and_then(Json::as_object).expect("a proof");
    assert!(!proof.contains("nextest_version") && !proof.contains("target"), "{proof:?}");
    let listing = std::fs::read(stage.path().join(listing_path(PACKAGE, "L1"))).expect("listing");
    assert_eq!(proof.get("expected_listing_digest").and_then(Json::as_str), Some(biscuit_hash::sha256_hash_bytes(&listing).as_str()));
    assert!(proof.contains("completion_record_digest"));
    let reports = observation.get("reports").and_then(Json::as_array).expect("reports");
    let paths: Vec<&str> = reports.iter().filter_map(|report| report.as_object()?.get("path")?.as_str()).collect();
    assert_eq!(paths, vec!["companions/L1/repo-deps/companions.json"]);

    // Without its case report the cell earns no observation.
    let empty = tempfile::tempdir().expect("temp");
    stage_cases(empty.path(), &key(UBUNTU, "L1"), None);
    let error = emit(&history, &value, empty.path(), &hosted_completion(&base, false, &[])).expect_err("refused");
    assert!(error.to_string().contains("stages no case report"), "{error}");
}

#[test]
fn a_hosted_mixed_cell_requires_both_its_nextest_proof_and_its_case_report() {
    let history = History::new();
    let base = history.base.clone();
    let value = plan_value(&base, vec![mixed(UBUNTU, None)]);
    let stage = tempfile::tempdir().expect("temp");
    stage_junit(stage.path());
    write(stage.path(), "expected-L1.json", br#"{"schema_version":2,"target":"x86_64-unknown-linux-gnu","nextest_version":"0.9.100","packages":{}}"#);
    let completion = hosted_completion(&base, true, &["L1/repo-deps.xml"]);
    let error = emit(&history, &value, stage.path(), &completion).expect_err("no case report");
    assert!(error.to_string().contains("stages no case report"), "{error}");

    stage_cases(stage.path(), &key(UBUNTU, "L1"), Some(&passing(&plan(&value), &key(UBUNTU, "L1"))));
    let observation = observation_of(&emit(&history, &value, stage.path(), &completion).expect("an envelope"));
    let proof = observation.get("proof").and_then(Json::as_object).expect("a proof");
    assert_eq!(proof.get("nextest_version").and_then(Json::as_str), Some("0.9.100"));
    assert_eq!(proof.get("target").and_then(Json::as_str), Some("x86_64-unknown-linux-gnu"));
    let paths: Vec<String> = observation
        .get("reports")
        .and_then(Json::as_array)
        .expect("reports")
        .iter()
        .filter_map(|report| report.as_object()?.get("path")?.as_str().map(str::to_owned))
        .collect();
    assert_eq!(paths, vec!["L1/repo-deps.xml".to_owned(), "companions/L1/repo-deps/companions.json".to_owned()]);
    let cell = observation.get("cell").and_then(Json::as_object).expect("cell");
    assert_eq!(text(cell, "report"), "companions/L1/repo-deps/companions.json");

    // The Cargo proof keeps its nextest provenance: none, and it is refused.
    let error = emit(&history, &value, stage.path(), &hosted_completion(&base, false, &["L1/repo-deps.xml"])).expect_err("nextest");
    assert!(error.to_string().contains("nextest version"), "{error}");
}
