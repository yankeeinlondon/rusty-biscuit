//! Tests of the producer side of recording: staged hook runs, JUnit counts,
//! receipts, rig legs, and the predecessor a retry names.

use std::path::Path;
use std::sync::Arc;

use evidence_client::canonical::{Json, canonical};
use evidence_client::git_inputs::ObjectId;
use evidence_client::recording::{recorded_retry_predecessor, tested_scope};
use evidence_client::recording::staged::{
    ReceiptContext, ReceiptHost, RigRun, junit_counts, record_cells, rig_receipt, staged_records,
};
use evidence_client::{CellKey, EvidenceError, RepositoryContext, Scope};
use serde_json::{Value, json};

use crate::common::memory::MemoryStore;
use crate::common::ready;
use crate::recording::{
    ENVIRONMENT, EmptyTree, HEAD, Observed, TREE, client, collection, dirs, id_of, lossless, observation, plan, record,
    report_bytes, request,
};

const PASSING: &str = "<testsuites><testsuite name=\"alpha\" tests=\"3\" failures=\"0\" errors=\"0\" skipped=\"1\"><testcase classname=\"alpha\" name=\"one\"/></testsuite></testsuites>";
const FAILING: &str = "<testsuite name=\"alpha\" tests=\"2\" failures=\"1\" errors=\"0\"><testcase classname=\"alpha\" name=\"zeta\"><failure/></testcase><testcase classname=\"alpha\" name=\"beta\"><error/></testcase></testsuite>";

fn invalid(result: Result<impl std::fmt::Debug, EvidenceError>) -> String {
    match result {
        Err(EvidenceError::InvalidInput(reason)) => reason,
        other => panic!("expected InvalidInput, got {other:?}"),
    }
}

// --- JUnit ---------------------------------------------------------------------

#[test]
fn junit_counts_sum_suites_and_name_failing_cases() {
    let passing = junit_counts(PASSING.as_bytes()).expect("counts");
    assert_eq!((passing.total, passing.passed, passing.skipped, passing.failed), (3, 2, 1, 0));
    assert!(passing.failing.is_empty());
    let failing = junit_counts(FAILING.as_bytes()).expect("counts");
    assert_eq!((failing.total, failing.failed, failing.passed), (2, 1, 1));
    assert_eq!(failing.failing, ["alpha::zeta", "alpha::beta"]);
}

#[test]
fn a_report_that_is_not_well_formed_or_counts_non_integers_has_no_counts() {
    for report in [
        "<!DOCTYPE x [<!ENTITY e \"boom\">]><testsuite tests=\"1\"/>",
        "<testsuite tests=\"1\" tests=\"2\"/>",
        "<testsuite tests=\"1\"/><trailing/>",
        "<testsuite tests=\"one\"/>",
        "<testsuite tests=\"1.5\"/>",
        "not xml",
    ] {
        assert_eq!(junit_counts(report.as_bytes()), None, "{report}");
    }
}

// --- the staging manifest ----------------------------------------------------------

fn stage(manifest: &str) -> tempfile::TempDir {
    let temp = tempfile::tempdir().expect("stage");
    std::fs::write(temp.path().join("manifest.jsonl"), manifest).expect("manifest");
    temp
}

const RECORD: &str = "{\"tier\":\"L1\",\"package\":\"alpha\",\"xml\":\"L1/alpha.xml\",\"exit_code\":0,\"environment\":\"ubuntu-latest\",\"duration_s\":4}";

#[test]
fn staged_records_skip_blank_lines_and_other_tiers() {
    let temp = stage(&format!("\n{RECORD}\n\n{{\"tier\":\"lint\"}}\n"));
    let records = staged_records(temp.path()).expect("records");
    assert_eq!(records.len(), 1);
    assert_eq!((records[0].package.as_str(), records[0].exit_code, records[0].report_present), ("alpha", 0, true));
}

#[test]
fn a_malformed_staging_record_is_refused_at_its_line_and_field() {
    let cases = [
        ("{\"tier\":\"L1\",", ":1: "),
        ("[1]", ":1: is not a JSON object"),
        ("{\"package\":\"alpha\"}", ":1: tier is absent"),
        ("{\"tier\":null}", ":1: tier must be a string"),
        (&RECORD.replace("\"exit_code\":0", "\"exit_code\":\"0\""), ":1: exit_code must be an integer"),
    ];
    for (manifest, wanted) in cases {
        let temp = stage(&format!("{manifest}\n"));
        let reason = invalid(staged_records(temp.path()));
        assert!(reason.contains("manifest.jsonl") && reason.contains(wanted), "{manifest}: {reason}");
    }
}

// --- receipts ------------------------------------------------------------------

fn plan_value(filter: Option<&str>) -> Value {
    let mut cell = json!({"package": "alpha", "environment": ENVIRONMENT, "gate": "L1", "reusable": true});
    if let Some(filter) = filter {
        cell["test_filter"] = json!(filter);
    }
    json!({"cells": [cell, {"package": "alpha", "environment": "wsl2-ubuntu", "gate": "L1", "reusable": true}]})
}

struct Receipt {
    stage: tempfile::TempDir,
    retained: tempfile::TempDir,
}

impl Receipt {
    fn new(manifest: &str) -> Self {
        let stage = stage(manifest);
        std::fs::create_dir_all(stage.path().join("L1")).expect("L1");
        std::fs::write(stage.path().join("L1/alpha.xml"), PASSING).expect("report");
        let retained = tempfile::tempdir().expect("retained");
        std::fs::create_dir_all(retained.path().join("L1")).expect("L1");
        std::fs::write(retained.path().join("L1/alpha.xml"), PASSING).expect("report");
        Self { stage, retained }
    }

    fn host(&self) -> ReceiptHost {
        ReceiptHost { os: "Linux".to_owned(), kernel: "Linux 6".to_owned(), report_dir: self.retained.path().display().to_string() }
    }

    fn record(&self, filter: Option<&str>, prior: Option<&[u8]>) -> Result<Json, EvidenceError> {
        let value = lossless(&plan_value(filter));
        let parsed = plan(plan_value(filter));
        let (base, head, tree) = (ObjectId("a".repeat(40)), ObjectId(HEAD.to_owned()), ObjectId(TREE.to_owned()));
        let context = ReceiptContext {
            plan_value: &value,
            plan: &parsed,
            environment: ENVIRONMENT,
            base: &base,
            head: &head,
            tree: &tree,
            completion: "complete",
        };
        ready(record_cells(&EmptyTree, &context, &self.host(), self.stage.path(), prior))
    }
}

fn cells(receipt: &Json) -> Vec<Value> {
    let value: Value = serde_json::from_str(&canonical(receipt)).expect("json");
    value["cells"].as_array().expect("cells").clone()
}

#[test]
fn a_hook_receipt_measures_each_staged_cell_and_carries_the_plans_filter() {
    let receipt = Receipt::new(RECORD).record(Some("test(alpha::fast)"), None).expect("receipt");
    let cells = cells(&receipt);
    assert_eq!(cells.len(), 1);
    assert_eq!(cells[0]["completion"], "complete");
    assert_eq!(cells[0]["outcome"], "pass");
    assert_eq!(cells[0]["counts"]["passed"], 2);
    assert_eq!(cells[0]["test_filter"], "test(alpha::fast)");
    assert_eq!(cells[0]["gate_input_identity"].as_str().map(str::len), Some(64));
}

#[test]
fn a_prior_same_head_receipt_contributes_the_cells_this_run_did_not_execute() {
    let fixture = Receipt::new(RECORD);
    let mut prior: Value = serde_json::from_str(&canonical(&fixture.record(None, None).expect("receipt"))).expect("json");
    let mut carried = prior["cells"][0].clone();
    carried["package"] = json!("beta");
    carried["report"] = json!("L1/alpha.xml");
    prior["cells"] = json!([carried]);
    let merged = fixture.record(None, Some(prior.to_string().as_bytes())).expect("merged");
    let packages: Vec<String> = cells(&merged).iter().map(|cell| cell["package"].as_str().expect("package").to_owned()).collect();
    assert_eq!(packages, ["alpha", "beta"]);

    prior["head"] = json!("d".repeat(40));
    assert!(invalid(fixture.record(None, Some(prior.to_string().as_bytes()))).contains("does not match the current head"));
}

#[test]
fn a_receipt_refuses_an_unretained_report_and_a_run_that_staged_nothing() {
    let fixture = Receipt::new(RECORD);
    std::fs::remove_file(fixture.retained.path().join("L1/alpha.xml")).expect("remove");
    assert!(invalid(fixture.record(None, None)).contains("does not retain L1/alpha.xml"));
    assert!(invalid(Receipt::new("{\"tier\":\"lint\"}\n").record(None, None)).contains("staged no L1/L2/browser report"));
}

// --- rig legs ------------------------------------------------------------------

fn rig(environment: &str, package: &str, report: &Path) -> Result<Json, EvidenceError> {
    let value = lossless(&plan_value(None));
    let parsed = plan(plan_value(None));
    let (base, head, tree) = (ObjectId("a".repeat(40)), ObjectId(HEAD.to_owned()), ObjectId(TREE.to_owned()));
    let context = ReceiptContext {
        plan_value: &value,
        plan: &parsed,
        environment,
        base: &base,
        head: &head,
        tree: &tree,
        completion: "complete",
    };
    let run = RigRun { package, report, exit_code: 0, duration_s: 9, host_label: "", build_key: &"1".repeat(64), build_digest: &"2".repeat(64) };
    ready(rig_receipt(&EmptyTree, &context, &run))
}

#[test]
fn a_rig_receipt_is_one_complete_planned_l1_cell_on_a_rig_host() {
    let temp = tempfile::tempdir().expect("proof");
    let report = temp.path().join("alpha.xml");
    std::fs::write(&report, PASSING).expect("report");
    let receipt: Value = serde_json::from_str(&canonical(&rig("wsl2-ubuntu", "alpha", &report).expect("receipt"))).expect("json");
    assert_eq!(receipt["host"]["os"], "Linux");
    assert_eq!(receipt["host"]["report_dir"], temp.path().display().to_string());
    assert_eq!(receipt["cells"][0]["build"], json!({"key": "1".repeat(64), "digest": "2".repeat(64)}));

    assert!(invalid(rig(ENVIRONMENT, "alpha", &report)).contains("is not a rig environment"));
    assert!(invalid(rig("wsl2-ubuntu", "beta", &report)).contains("no beta/wsl2-ubuntu/L1 cell"));
    std::fs::write(&report, "<testsuite tests=\"x\"/>").expect("report");
    assert!(invalid(rig("wsl2-ubuntu", "alpha", &report)).contains("no usable report"));
}

// --- retry predecessors ------------------------------------------------------------

#[test]
fn the_retry_predecessor_is_the_recorded_failure_at_this_head_in_the_retrys_scope() {
    let context = RepositoryContext::rusty_biscuit();
    let branch = Scope::Branch { digest: evidence_client::keys::branch_digest(context.repository_id, "feature") };
    let cell = CellKey { package: "alpha".into(), environment: ENVIRONMENT.into(), gate: "L1".into() };
    let (head, tree) = (ObjectId(HEAD.to_owned()), ObjectId(TREE.to_owned()));
    for (recorded_in, other) in [(Scope::Main, branch.clone()), (branch.clone(), Scope::Main)] {
        let dirs = dirs();
        let report = report_bytes("alpha");
        dirs.write("alpha-L1.xml", &report);
        let failure = observation(&Observed::new("alpha", "fail", &report));
        let plan = plan(json!({"cells": [{"package": "alpha", "environment": ENVIRONMENT, "gate": "L1", "reusable": true}]}));
        let recorded = record(&dirs, &request(recorded_in.clone(), plan, collection(std::slice::from_ref(&failure)), &dirs.run)).expect("recorded");
        let store = Arc::new(MemoryStore::new());
        let read = |scope: &Scope, head: &ObjectId| ready(recorded_retry_predecessor(store.as_ref(), &context, scope, &cell, head, &tree)).expect("read");

        assert_eq!(read(&recorded_in, &head), None);
        ready(client(store.clone()).append(&recorded.bundle)).expect("appended");
        assert_eq!(read(&recorded_in, &head), Some(id_of(&failure)), "{}", recorded_in.label());
        assert_eq!(read(&other, &head), None, "a retry under {} never names {}'s failure", other.label(), recorded_in.label());
        assert_eq!(read(&recorded_in, &ObjectId("e".repeat(40))), None);
    }
}

/// A run's scope comes from where its commit is, never from who ran it:
/// `main` once `origin/main` reaches the head, the named branch otherwise,
/// and nothing for an unreached head on no branch or on a local `main`.
#[test]
fn a_run_records_main_only_for_main_s_history_and_otherwise_its_named_branch() {
    let context = RepositoryContext::rusty_biscuit();
    let head = ObjectId(HEAD.to_owned());
    let elsewhere = ObjectId("e".repeat(40));
    let scope = |main: Option<&ObjectId>, branch: Option<&str>| ready(tested_scope(&context, &EmptyTree, &head, main, branch));
    let feature = Scope::Branch { digest: evidence_client::keys::branch_digest(context.repository_id, "feature") };

    for branch in [None, Some("feature"), Some("main")] {
        assert_eq!(scope(Some(&head), branch).expect("main's history"), (Scope::Main, "refs/heads/main".to_owned()));
    }
    for main in [None, Some(&elsewhere)] {
        assert_eq!(scope(main, Some("feature")).expect("an unmerged branch head"), (feature.clone(), "refs/heads/feature".to_owned()));
        assert!(invalid(scope(main, None)).contains("has no verified scope"));
        assert!(invalid(scope(main, Some("main"))).contains("is not main's history"));
    }
    assert!(invalid(scope(None, None)).contains("origin/main does not resolve"));
    assert!(invalid(scope(Some(&elsewhere), None)).contains("origin/main does not reach it"));
}
