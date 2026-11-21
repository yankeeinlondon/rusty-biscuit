//! The capture of a reusable gate run: where the gates run, what is printed
//! before they start, which runs can never become passing proof under any
//! authority, and which cell-record generation a captured run stages.

use std::sync::atomic::Ordering;

use evidence_client::RepositoryContext;
use evidence_client::activation::{Capabilities, PinReading};
use evidence_client::pending::PendingStore;
use rstest::rstest;

use super::bucket::{MemoryStore, bucket_fake};
use super::orchestration::{
    Call, Fake, Gates, HEAD, MAIN_TIP, OTHER, WSL_EXECUTING, blocked, feature, id, main_push, push,
    record,
};
use crate::ci_push::process::CancelSignal;
use crate::ci_push::{BlockReason, Validation, WithholdReason};

fn gates(fake: &Fake) -> (std::path::PathBuf, std::collections::HashMap<String, String>) {
    match fake.gate_calls().as_slice() {
        [Call::Gates { cwd, variables, .. }] => (cwd.clone(), variables.clone()),
        other => panic!("expected one gate run, got {other:?}"),
    }
}

/// Every bundle the evidence directory holds, each record's JSON.
pub(super) fn staged_records(fake: &Fake) -> Vec<serde_json::Value> {
    let Ok(store) = PendingStore::open(&fake.evidence_root(), &RepositoryContext::rusty_biscuit()) else {
        return Vec::new();
    };
    let mut records = Vec::new();
    for bundle in store.bundles().unwrap() {
        for target in &bundle.manifest().targets {
            let bytes = bundle.member(&target.record).unwrap();
            records.push(serde_json::from_slice(&bytes).unwrap());
        }
    }
    records
}

/// A fake for `authority`: the notes default, or the bucket fixture.
fn under(authority: &str) -> Fake {
    match authority {
        "notes" => Fake::new(),
        state => bucket_fake(&MemoryStore::with_state(if state == "paused" { "paused" } else { "r2" })),
    }
}

/// The push each authority publishes from: main under notes, a branch of
/// this repository otherwise.
fn input(authority: &str) -> String {
    if authority == "notes" { main_push(MAIN_TIP) } else { feature(HEAD) }
}

#[rstest]
#[case::notes("notes")]
#[case::paused("paused")]
#[case::r2("r2")]
fn a_reusable_run_executes_in_the_private_worktree_and_not_the_checkout(#[case] authority: &str) {
    let (outcome, fake) = push(under(authority), "strict", None, &input(authority));
    assert_eq!(outcome.exit_code, 0, "{:#?}", outcome.diagnostics);
    let (cwd, variables) = gates(&fake);
    let worktree = fake.root.parent().unwrap().join("tree-1");
    assert_eq!(cwd, worktree);
    assert_ne!(cwd, fake.root);
    assert_eq!(outcome.gates.as_ref().unwrap().cwd, worktree);
    // Cargo builds outside the worktree, in a target only the hook uses.
    assert_eq!(variables["BISCUIT_CI_TARGET_DIR"], fake.root.join("target").join("ci-push").to_string_lossy());
    // No helper leaves bytecode in the tree the after check inspects.
    assert_eq!(variables["PYTHONDONTWRITEBYTECODE"], "1");
    // Materialized from the outgoing HEAD before the gates, released after.
    let position = |wanted: &dyn Fn(&Call) -> bool| fake.calls.iter().position(wanted).unwrap();
    let materialized = position(&|call| *call == Call::Materialize(id(HEAD)));
    let ran = position(&|call| matches!(call, Call::Gates { .. }));
    assert!(materialized < ran);
    assert_eq!(fake.calls.last(), Some(&Call::Release));
    assert!(!matches!(outcome.validation, Some(Validation::Withheld(_))), "{:?}", outcome.validation);
}

#[test]
fn a_developer_target_directory_is_kept() {
    let mut fake = Fake::new();
    fake.variables.insert("BISCUIT_CI_TARGET_DIR".to_owned(), "/elsewhere".into());
    let (_, fake) = push(fake, "strict", None, &main_push(MAIN_TIP));
    assert!(!gates(&fake).1.contains_key("BISCUIT_CI_TARGET_DIR"), "the gates read the developer's own setting");
}

#[test]
fn the_capture_preflight_is_printed_before_the_gates_run() {
    let (outcome, fake) = push(Fake::new(), "strict", None, &main_push(MAIN_TIP));
    assert_eq!(outcome.exit_code, 0, "{:#?}", outcome.diagnostics);
    let started = fake.emitted_before_gates.expect("the gates ran");
    let preflight = fake.emitted.iter().position(|line| line.starts_with("capture: cells alpha/macos-latest/L1")).unwrap();
    assert!(preflight < started, "{:#?}", fake.emitted);
    let lines = &fake.emitted[preflight];
    assert!(lines.contains("capture: mode native"), "{lines}");
    // The fixture plan has no execution contract, which the preflight names.
    assert!(lines.contains("capture: smoke: contract-unknown"), "{lines}");
}

#[test]
fn editing_the_checkout_during_an_isolated_run_does_not_withhold_it() {
    let mut fake = Fake::new();
    fake.gates = Gates { head_after: Some(id(OTHER)), dirty_after: true, ..Gates::default() };
    let (outcome, fake) = push(fake, "strict", None, &main_push(MAIN_TIP));
    assert_eq!(outcome.exit_code, 0, "{:#?}", outcome.diagnostics);
    assert!(matches!(outcome.validation, Some(Validation::Published { .. })), "{:?}", outcome.validation);
    assert_eq!(fake.python_args("observation_notes.py publish-receipt").len(), 1);
}

/// A dirty working tree runs as smoke in the checkout and can never
/// become proof, under any authority.
#[rstest]
#[case::notes("notes")]
#[case::paused("paused")]
#[case::r2("r2")]
fn a_dirty_working_tree_runs_as_smoke_and_records_nothing(#[case] authority: &str) {
    let mut fake = under(authority);
    fake.dirty = true;
    let (outcome, fake) = push(fake, "strict", None, &input(authority));
    assert_eq!(outcome.exit_code, 0, "{:#?}", outcome.diagnostics);
    assert_eq!(gates(&fake).0, fake.root, "a smoke run uses the checkout");
    assert!(!fake.emitted.iter().any(|line| line.starts_with("capture: cells")), "a smoke run is not captured");
    assert_eq!(outcome.validation, Some(Validation::Withheld(WithholdReason::InitialDirty)));
    assert!(fake.python_args("local_evidence.py record-cells").is_empty());
    assert!(fake.python_args("observation_notes.py publish-receipt").is_empty());
    assert!(staged_records(&fake).is_empty());
    assert_eq!(fake.inbox_attempts, 0);
}

/// The private worktree itself was not the outgoing tree: before the gates
/// (its capture is smoke) or after them.
#[rstest]
#[case::notes_before("notes", true)]
#[case::notes_after("notes", false)]
#[case::paused_after("paused", false)]
#[case::r2_before("r2", true)]
#[case::r2_after("r2", false)]
fn a_worktree_that_is_not_the_outgoing_tree_proves_nothing(#[case] authority: &str, #[case] before: bool) {
    let mut fake = under(authority);
    if before {
        fake.checkout.dirty_before.store(true, Ordering::SeqCst);
    } else {
        fake.gates.tree_dirtied = true;
    }
    let (outcome, fake) = push(fake, "strict", None, &input(authority));
    assert_eq!(outcome.exit_code, 0, "{:#?}", outcome.diagnostics);
    if before {
        assert!(fake.emitted.iter().any(|line| line.contains("capture: smoke: dirty-checkout")), "{:#?}", fake.emitted);
    }
    assert_eq!(outcome.validation, Some(Validation::Withheld(WithholdReason::SnapshotChanged)));
    assert!(fake.python_args("observation_notes.py publish-receipt").is_empty());
    assert!(staged_records(&fake).is_empty());
    assert_eq!(fake.inbox_attempts, 0);
}

#[rstest]
#[case::notes("notes")]
#[case::r2("r2")]
fn a_refused_constraint_runs_and_captures_nothing(#[case] authority: &str) {
    let mut fake = under(authority);
    fake.plans.insert(id(HEAD), WSL_EXECUTING);
    fake.constraint("wsl.json", &record("wsl2-ubuntu", ""));
    let (outcome, fake) = push(fake, "strict", None, &input(authority));
    assert_eq!(outcome.exit_code, 1, "{:#?}", outcome.diagnostics);
    assert!(matches!(blocked(&outcome), BlockReason::Constraint { .. }));
    assert!(fake.gate_calls().is_empty());
    assert!(!fake.calls.contains(&Call::Materialize(id(HEAD))));
    assert!(staged_records(&fake).is_empty());
    assert_eq!(fake.inbox_attempts, 0);
}

#[rstest]
#[case::notes("notes")]
#[case::paused("paused")]
#[case::r2("r2")]
fn an_interrupted_run_stages_and_submits_nothing(#[case] authority: &str) {
    let mut fake = under(authority);
    fake.gates.signal = Some(CancelSignal::Interrupt);
    let (outcome, fake) = push(fake, "warn", None, &input(authority));
    assert_eq!(outcome.exit_code, 130);
    assert_eq!(outcome.validation, Some(Validation::Withheld(WithholdReason::Interrupted)));
    assert!(staged_records(&fake).is_empty());
    assert_eq!(fake.inbox_attempts, 0);
    assert_eq!(fake.calls.last(), Some(&Call::Release), "the worktree is released after an interruption");
}

/// Submission is advisory: its result never decides the hook's status,
/// which is the gates' alone.
#[rstest]
#[case::passed_submission_failed(0, true, 0)]
#[case::failed_submission_succeeded(3, false, 3)]
#[case::failed_submission_failed(3, true, 3)]
fn the_submission_result_never_rewrites_the_gate_status(
    #[case] code: i32,
    #[case] submission_fails: bool,
    #[case] exit_code: u8,
) {
    let mut fake = under("r2");
    fake.gates.code = code;
    fake.inbox_failure = submission_fails;
    let (outcome, fake) = push(fake, "strict", None, &feature(HEAD));
    assert_eq!(outcome.exit_code, exit_code, "{:#?}", outcome.diagnostics);
    assert_eq!(fake.inbox_attempts, 1, "a complete run is evidence whether it passed or failed");
    let expected = if submission_fails { "RecordedLocally" } else { "Published" };
    assert!(format!("{:?}", outcome.validation).contains(expected), "{:?}", outcome.validation);
    if code != 0 {
        assert_eq!(blocked(&outcome), &BlockReason::GateFailed { exit_code });
    }
}

#[test]
fn a_run_with_no_capturable_cell_withholds_validation() {
    // The macOS plan leaves nothing for a Windows host to run.
    let mut fake = Fake::new();
    fake.environment = Some("windows-latest");
    let (outcome, fake) = push(fake, "strict", None, &main_push(MAIN_TIP));
    assert_eq!(outcome.exit_code, 0, "{:#?}", outcome.diagnostics);
    assert_eq!(gates(&fake).0, fake.root.parent().unwrap().join("tree-1"), "still isolated");
    assert_eq!(outcome.validation, Some(Validation::Withheld(WithholdReason::CaptureUnavailable)));
    assert!(fake.python_args("observation_notes.py publish-receipt").is_empty());
}

/// `r2` with a pin that advertises every generation this build does.
fn activated() -> Fake {
    let mut fake = under("r2");
    fake.pin = PinReading::Read(Capabilities::runtime());
    fake
}

#[rstest]
#[case::paused("paused")]
#[case::r2("r2")]
fn legacy_writes_are_the_default_and_stage_version_1_records(#[case] authority: &str) {
    let fake = under(authority);
    assert_eq!(fake.pin, PinReading::Absent);
    let (outcome, fake) = push(fake, "strict", None, &feature(HEAD));
    assert_eq!(outcome.exit_code, 0, "{:#?}", outcome.diagnostics);
    let records = staged_records(&fake);
    assert!(!records.is_empty(), "{:#?}", outcome.diagnostics);
    for record in records {
        assert_eq!(record["schema_version"], 1, "{record}");
        assert!(record.get("attempt_proofs").is_none(), "{record}");
    }
}

#[test]
fn attempt_proof_writes_stage_version_2_records() {
    let (outcome, fake) = push(activated(), "strict", None, &feature(HEAD));
    assert_eq!(outcome.exit_code, 0, "{:#?}", outcome.diagnostics);
    let records = staged_records(&fake);
    assert!(!records.is_empty(), "{:#?}", outcome.diagnostics);
    for record in records {
        assert_eq!(record["schema_version"], 2, "{record}");
        assert!(record.get("attempt_proofs").is_some(), "{record}");
    }
}

#[test]
fn a_hook_l1_observation_is_proved_by_the_listing_the_gates_ran_with() {
    let (outcome, fake) = push(activated(), "strict", None, &feature(HEAD));
    assert_eq!(outcome.exit_code, 0, "{:#?}", outcome.diagnostics);
    assert!(!fake.emitted.iter().any(|line| line.contains("capture: unproved")), "{:#?}", fake.emitted);
    let records = staged_records(&fake);
    // The fixture plan's only cell is alpha/macos-latest/L1.
    let proofs: Vec<&serde_json::Value> = records
        .iter()
        .flat_map(|record| record["attempt_proofs"].as_object().into_iter().flat_map(|proofs| proofs.values()))
        .collect();
    assert!(!proofs.is_empty(), "{records:#?}");
    for proof in proofs {
        assert_eq!(proof.pointer("/coverage/selection/listing").and_then(serde_json::Value::as_str), Some("alpha-L1.expected.json"), "{proof}");
    }
}
