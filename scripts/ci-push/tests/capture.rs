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

/// Whether the push stored a result in the bucket.
pub(super) fn stored(fake: &Fake) -> bool {
    fake.memory.as_ref().is_some_and(|memory| !memory.records().is_empty())
}

/// Every record's JSON, of the bundles still pending in the evidence
/// directory and of the results in the bucket.
pub(super) fn staged_records(fake: &Fake) -> Vec<serde_json::Value> {
    let mut records = fake.memory.as_ref().map(|memory| memory.records()).unwrap_or_default();
    let Ok(store) = PendingStore::open(&fake.evidence_root(), &RepositoryContext::rusty_biscuit()) else {
        return records;
    };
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
    assert!(fake.python_args("observation_notes.py publish-receipt").is_empty());
    assert!(staged_records(&fake).is_empty());
    assert!(!stored(&fake));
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
    assert_eq!(outcome.exit_code, u8::from(authority == "r2"), "{:#?}", outcome.diagnostics);
    if before {
        assert!(fake.emitted.iter().any(|line| line.contains("capture: smoke: dirty-checkout")), "{:#?}", fake.emitted);
    }
    assert_eq!(outcome.validation, Some(Validation::Withheld(WithholdReason::SnapshotChanged)));
    assert!(fake.python_args("observation_notes.py publish-receipt").is_empty());
    assert!(staged_records(&fake).is_empty());
    assert!(!stored(&fake));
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
    assert!(!stored(&fake));
}

#[rstest]
#[case::notes("notes")]
#[case::paused("paused")]
#[case::r2("r2")]
fn an_interrupted_run_stages_and_stores_nothing(#[case] authority: &str) {
    let mut fake = under(authority);
    fake.gates.signal = Some(CancelSignal::Interrupt);
    let (outcome, fake) = push(fake, "warn", None, &input(authority));
    assert_eq!(outcome.exit_code, 130);
    assert_eq!(outcome.validation, Some(Validation::Withheld(WithholdReason::Interrupted)));
    assert!(staged_records(&fake).is_empty());
    assert!(!stored(&fake));
    assert_eq!(fake.calls.last(), Some(&Call::Release), "the worktree is released after an interruption");
}

/// A run whose results cannot be stored does not go out, and a failed gate
/// keeps its own status.
#[rstest]
#[case::passed_not_stored(0, true, 1)]
#[case::failed_stored(3, false, 3)]
#[case::failed_not_stored(3, true, 3)]
fn results_that_cannot_be_stored_block_a_push_that_passed(
    #[case] code: i32,
    #[case] refused: bool,
    #[case] exit_code: u8,
) {
    let mut fake = under("r2");
    fake.gates.code = code;
    fake.memory.as_ref().unwrap().refuse(refused.then_some("/L1/"));
    let (outcome, fake) = push(fake, "strict", None, &feature(HEAD));
    assert_eq!(outcome.exit_code, exit_code, "{:#?}", outcome.diagnostics);
    assert_eq!(stored(&fake), !refused, "a complete run is evidence whether it passed or failed");
    let expected = if refused { "RecordedLocally" } else { "Published" };
    assert!(format!("{:?}", outcome.validation).contains(expected), "{:?}", outcome.validation);
    if code != 0 {
        assert_eq!(blocked(&outcome), &BlockReason::GateFailed { exit_code });
    } else {
        assert!(matches!(blocked(&outcome), BlockReason::NotStored { .. }), "{:#?}", outcome.diagnostics);
        assert!(super::bucket::advised(&fake, "evidence-client publish-bundle --bundle"), "{:#?}", fake.emitted);
        assert_eq!(super::bucket::pending_bundles(&fake).len(), 1, "kept for the retry");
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
#[case::paused(under("paused"))]
#[case::r2_with_an_unread_pin(under("r2"))]
fn legacy_writes_are_the_default_and_stage_version_1_records(#[case] mut fake: Fake) {
    fake.pin = PinReading::Unread;
    let (outcome, fake) = push(fake, "strict", None, &feature(HEAD));
    assert_eq!(outcome.exit_code, 0, "{:#?}", outcome.diagnostics);
    let records = staged_records(&fake);
    assert!(!records.is_empty(), "{:#?}", outcome.diagnostics);
    for record in records {
        assert_eq!(record["schema_version"], 1, "{record}");
        assert!(record.get("attempt_proofs").is_none(), "{record}");
    }
}

#[rstest]
#[case::a_capable_pin(activated())]
#[case::no_pin(under("r2"))]
fn attempt_proof_writes_stage_version_2_records(#[case] fake: Fake) {
    let (outcome, fake) = push(fake, "strict", None, &feature(HEAD));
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

/// The settings the hook records are compared with the contract the
/// committed environment table derives for the cell: an unconfigured gate environment proves the
/// contract's spelling (`cc`, the plan's config identity), and a linker
/// override in it is recorded as observed, so the verifier refuses it.
#[rstest]
#[case::unconfigured("{}", true)]
#[case::linker_override(r#"{"CARGO_TARGET_AARCH64_APPLE_DARWIN_LINKER":"clang"}"#, false)]
fn the_hook_records_the_build_settings_its_gates_observed(#[case] build_env: &'static str, #[case] matches: bool) {
    let mut fake = activated();
    fake.gates = Gates { build_env, ..Gates::default() };
    let (outcome, fake) = push(fake, "strict", None, &feature(HEAD));
    assert_eq!(outcome.exit_code, 0, "{:#?}", outcome.diagnostics);
    // The fixture plan's environments carry no build records; the verifier
    // reads the committed ones.
    let committed: serde_json::Value = serde_json::from_str(include_str!("../../../.github/ci/environments.json")).unwrap();
    let mut document: serde_json::Value = serde_json::from_str(super::orchestration::MACOS_EXECUTING).unwrap();
    document["environments"] = committed["environments"].clone();
    let plan = evidence_client::qualification::Plan::from_bytes(&serde_json::to_vec(&document).unwrap(), "plan").unwrap();
    let contract = plan.execution_contract("macos-latest").unwrap();
    let records = staged_records(&fake);
    let proofs: Vec<serde_json::Value> = records
        .iter()
        .flat_map(|record| record["attempt_proofs"].as_object().into_iter().flat_map(|proofs| proofs.values().cloned()))
        .collect();
    assert!(!proofs.is_empty(), "{records:#?}");
    for proof in proofs {
        let build = &proof["execution"]["build"];
        assert_eq!(build["profile"], contract.profile.as_str(), "{proof}");
        assert_eq!(build["config_sha256"], contract.config_sha256.as_str(), "{proof}");
        assert_eq!(build["flags"], serde_json::json!(contract.rustflags), "{proof}");
        let linker = build["linker"].as_str().unwrap();
        assert_eq!(linker == contract.linker, matches, "{proof}");
        if !matches {
            assert_eq!(linker, "clang", "{proof}");
        }
    }
}

/// A build no proof can spell withholds an attempt-proof run's bundle, with
/// the reason, and leaves a legacy run's version-1 records as they were.
#[test]
fn a_withheld_build_withholds_only_the_attempt_proof_generation() {
    let withheld = r#"{"CARGO_PROFILE_TEST_OPT_LEVEL":"3"}"#;
    let mut legacy = under("r2");
    legacy.pin = PinReading::Unread;
    legacy.gates = Gates { build_env: withheld, ..Gates::default() };
    let (outcome, legacy) = push(legacy, "strict", None, &feature(HEAD));
    assert_eq!(outcome.exit_code, 0, "{:#?}", outcome.diagnostics);
    let records = staged_records(&legacy);
    assert!(!records.is_empty() && records.iter().all(|record| record["schema_version"] == 1), "{records:#?}");

    let mut active = activated();
    active.gates = Gates { build_env: withheld, ..Gates::default() };
    let (outcome, active) = push(active, "strict", None, &feature(HEAD));
    assert_eq!(outcome.exit_code, 1, "nothing is stored, so the push stops: {:#?}", outcome.diagnostics);
    assert!(matches!(blocked(&outcome), BlockReason::NotStored { .. }), "{:#?}", outcome.diagnostics);
    assert!(staged_records(&active).is_empty());
    assert!(
        format!("{:?}", outcome.diagnostics).contains("the build settings are withheld: CARGO_PROFILE_TEST_OPT_LEVEL is set"),
        "{:#?}",
        outcome.diagnostics
    );
}

/// [`MACOS_EXECUTING`](super::orchestration::MACOS_EXECUTING) with an
/// executing `alpha` lint on macOS that owes the `frontend` suite.
fn with_lint() -> &'static str {
    let mut plan: serde_json::Value = serde_json::from_str(super::orchestration::MACOS_EXECUTING).unwrap();
    plan["packages"][0]["gates"] = serde_json::json!(["L1", "lint"]);
    plan["cells"].as_array_mut().unwrap().push(serde_json::json!({
        "area": "pkg", "compile_coverage_from": "lint", "environment": "macos-latest", "execution": "execute",
        "gate": "lint", "origin": "ci", "package": "alpha", "reusable": false, "state": "pending",
        "selection_reason": "source change", "target_kinds": ["lib", "test"],
        "companions": [{"counts": null, "counts_reason": "fixture", "environment": "macos-latest", "name": "frontend",
            "recipe": "just frontend"}],
    }));
    Box::leak(plan.to_string().into_boxed_str())
}

/// A hook lint cell records a command observation whose run is the capture
/// session, built and proved as the planned lint (`dev`, `-D warnings`),
/// with its companion suite's activity, and the session's ID reaches the
/// gates so `completion.py` binds the same run.
#[test]
fn a_hook_lint_cell_stages_a_local_command_observation_with_its_companion() {
    let mut fake = activated();
    let plan = with_lint();
    fake.plans.insert(id(HEAD), plan);
    fake.gates = Gates { lint: true, plan_document: Some(plan), ..Gates::default() };
    let (outcome, fake) = push(fake, "strict", None, &feature(HEAD));
    assert_eq!(outcome.exit_code, 0, "{:#?}", outcome.diagnostics);
    let run_id = gates(&fake).1.get("BISCUIT_CI_RUN_ID").cloned().expect("the session ID reaches the gates");
    assert!(
        !fake.emitted.iter().any(|line| line.contains("capture: unproved") || line.contains("not recorded")),
        "{:#?} {:#?}",
        fake.emitted,
        outcome.diagnostics
    );
    let records = staged_records(&fake);
    let lint: Vec<&serde_json::Value> = records.iter().filter(|record| record["cell"]["gate"] == "lint").collect();
    assert!(!lint.is_empty(), "{records:#?}");
    for record in lint {
        let text = record.to_string();
        assert!(text.contains(evidence_client::recording::staged::LOCAL_COMMAND_WORKFLOW), "{record:#}");
        assert!(text.contains(&run_id), "the capture session is the command's run: {record:#}");
        let proof = record["attempt_proofs"].as_object().and_then(|proofs| proofs.values().next()).expect("a proof");
        assert_eq!(proof["execution"]["build"]["profile"], "dev", "{proof}");
        assert_eq!(proof["execution"]["build"]["flags"], serde_json::json!(["-D", "warnings"]), "{proof}");
        assert_eq!(proof["coverage"]["companions"][0]["name"], "frontend", "{proof}");
        assert_eq!(proof["coverage"]["companions"][0]["outcome"], "pass", "{proof}");
        assert_eq!(proof["coverage"]["selection"]["argv"], serde_json::json!(["just", "_lint", "alpha"]), "{proof}");
    }
}

/// [`MACOS_EXECUTING`](super::orchestration::MACOS_EXECUTING) with an
/// executing macOS lint of `alpha` and the build settings a lint's proof is
/// compared with.
fn with_macos_lint() -> &'static str {
    let mut plan: serde_json::Value = serde_json::from_str(super::orchestration::MACOS_EXECUTING).unwrap();
    let shared: serde_json::Value =
        serde_json::from_str(include_str!("../../ci/fixtures/command-record/macos-lint.json")).unwrap();
    for environment in plan["environments"].as_array_mut().unwrap() {
        let settings = shared["plan"]["environments"].as_array().unwrap().iter().find(|known| known["name"] == environment["name"]);
        environment["build"] = settings.expect("a known environment")["build"].clone();
    }
    plan["rust_toolchain"] = serde_json::json!("1.97.1");
    plan["packages"][0]["gates"] = serde_json::json!(["L1", "lint"]);
    plan["cells"].as_array_mut().unwrap().push(serde_json::json!({
        "area": "pkg", "compile_coverage_from": "lint", "environment": "macos-latest", "execution": "execute",
        "gate": "lint", "origin": "ci", "package": "alpha", "reusable": true, "state": "pending",
        "selection_reason": "source change", "target_kinds": ["lib", "test"],
    }));
    Box::leak(plan.to_string().into_boxed_str())
}

/// A pull-request push of [`with_macos_lint`] under `notes`.
fn macos_lint_push(gates: Gates) -> (crate::ci_push::PushOutcome, Fake) {
    let plan = with_macos_lint();
    let mut fake = under("notes");
    fake.plans.insert(id(HEAD), plan);
    fake.gates = Gates { lint: true, plan_document: Some(plan), ..gates };
    push(fake, "strict", None, &feature(HEAD))
}

/// The records handed to `publish-receipt`, and what the qualifier decides
/// about `alpha`'s macOS lint from them.
fn noted_lint(fake: &Fake) -> (Vec<evidence_client::contracts::CommandRecord>, evidence_client::qualification::CellDecision) {
    use evidence_client::canonical::load_strict;
    use evidence_client::qualification::{Plan, decide_lint};

    let [bytes] = fake.published_commands.as_slice() else { panic!("one list of records: {:#?}", fake.emitted) };
    let list = load_strict(bytes, usize::MAX).unwrap();
    let records: Vec<_> = list
        .as_array()
        .unwrap()
        .iter()
        .map(|record| evidence_client::contracts::CommandRecord::read(record, "").expect("a valid record"))
        .collect();
    let plan = Plan::from_value(&load_strict(&fake.reviewed[0], usize::MAX).unwrap(), "plan").unwrap();
    let located: Vec<_> = records.iter().map(|record| (record.clone(), "refs/notes/ci-local/macos-latest".to_owned())).collect();
    let head = evidence_client::git_inputs::ObjectId(HEAD.to_owned());
    let cell = cell_key("alpha", "macos-latest", "lint");
    let (decision, _) =
        evidence_client::git_inputs::read_now(decide_lint(&plan, &head, &cell, &located, &super::bucket::FakeGit)).unwrap();
    (records, decision)
}

/// Under `notes` a macOS push records the lint it ran, and the verifier's own
/// decision credits it to the macOS cell.
#[test]
fn a_notes_push_publishes_a_macos_lint_that_satisfies_the_macos_cell() {
    let (outcome, fake) = macos_lint_push(Gates::default());
    assert_eq!(outcome.exit_code, 0, "{:#?}", outcome.diagnostics);
    assert_eq!(gates(&fake).1["BISCUIT_CI_STAGE_PUBLIC_PROOF"], "commands", "a note cites no listing");
    let (records, decision) = noted_lint(&fake);
    assert_eq!(records.len(), 1);
    assert_eq!(records[0].observation.body().environment, "macos-latest", "recorded where it ran");
    assert_eq!(records[0].members.len(), 2, "{:?}", records[0].members.keys());
    assert_eq!(decision.state, evidence_client::CellState::Accepted, "{decision:?}");
    assert!(decision.evidence.is_some(), "{decision:?}");
    assert!(super::bucket::pending_bundles(&fake).is_empty(), "nothing is staged for a bucket");
    assert!(matches!(outcome.validation, Some(Validation::Published { .. })));
}

#[test]
fn a_failed_lint_is_recorded_and_credits_nothing() {
    let failing = Gates { code: 1, lint_fails: true, ..Gates::default() };
    let (_, fake) = macos_lint_push(failing);
    let (records, decision) = noted_lint(&fake);
    assert_eq!(records[0].observation.body().outcome, "fail");
    assert_ne!(decision.state, evidence_client::CellState::Accepted);
    assert!(decision.evidence.is_none(), "{decision:?}");
}

/// A lint that cannot be recorded costs the lint, never the test receipt.
#[test]
fn a_withheld_lint_build_leaves_the_receipt_published() {
    let (outcome, fake) = macos_lint_push(Gates { build_env: r#"{"CARGO_PROFILE_DEV_OPT_LEVEL":"3"}"#, ..Gates::default() });
    assert_eq!(outcome.exit_code, 0, "{:#?}", outcome.diagnostics);
    assert!(fake.published_commands.is_empty());
    assert_eq!(fake.published.len(), 1);
    assert!(format!("{:?}", outcome.diagnostics).contains("CARGO_PROFILE_DEV_OPT_LEVEL"), "{:#?}", outcome.diagnostics);
}

/// The part of a run beside its lint.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Beside {
    /// A passing L1 cell.
    Tests,
    /// An L1 cell whose staged report the recorder refuses.
    RefusedTests,
    /// No cell: the plan holds the lint alone.
    Nothing,
}

/// A fake whose branch push runs `alpha`'s macOS lint
/// under `authority`, with every proof generation enabled off `notes`.
fn lint_run(authority: &str, beside: Beside, gates: Gates) -> Fake {
    let mut plan: serde_json::Value = serde_json::from_str(with_macos_lint()).unwrap();
    if beside == Beside::Nothing {
        plan["cells"].as_array_mut().unwrap().retain(|cell| cell["gate"] == "lint");
        plan["packages"][0]["gates"] = serde_json::json!(["lint"]);
        plan["builds"] = serde_json::json!([]);
    }
    let plan: &'static str = Box::leak(plan.to_string().into_boxed_str());
    let mut fake = under(authority);
    fake.pin = PinReading::Read(Capabilities::runtime());
    fake.plans.insert(id(HEAD), plan);
    fake.gates = Gates {
        lint: true,
        manifest: beside != Beside::Nothing,
        report: if beside == Beside::Nothing { None } else { gates.report },
        manifest_text: (beside == Beside::RefusedTests).then_some("{\"cell\": \"alpha\"}\n"),
        plan_document: Some(plan),
        ..gates
    };
    fake
}

/// A push to this repository's `feature` branch whose list is `alpha`'s macOS
/// lint alone, against `store`.
pub(super) fn lint_push(store: &std::sync::Arc<MemoryStore>) -> Fake {
    let mut fake = lint_run("r2", Beside::Nothing, Gates::default());
    let bucket = bucket_fake(store);
    fake.store = bucket.store;
    fake.memory = bucket.memory;
    fake
}

/// The gates of each bundle still pending, one entry per bundle, and one
/// entry for the results in the bucket.
fn bundle_gates(fake: &Fake) -> Vec<std::collections::BTreeSet<String>> {
    let Ok(store) = PendingStore::open(&fake.evidence_root(), &RepositoryContext::rusty_biscuit()) else { return Vec::new() };
    let mut bundles: Vec<_> = store
        .bundles()
        .unwrap()
        .iter()
        .map(|bundle| bundle.manifest().targets.iter().map(|target| target.cell.gate.clone()).collect())
        .collect();
    if stored(fake) {
        let records = fake.memory.as_ref().unwrap().records();
        bundles.push(records.iter().map(|record| record["cell"]["gate"].as_str().unwrap().to_owned()).collect());
    }
    bundles.sort();
    bundles
}

fn gate_sets(bundles: &[&str]) -> Vec<std::collections::BTreeSet<String>> {
    bundles.iter().map(|gates| gates.split(' ').map(str::to_owned).collect()).collect()
}

/// A run whose only work was a lint records it, passed or failed, under
/// every authority: in the note, in the bucket, or kept.
#[rstest]
#[case::notes_pass("notes", false)]
#[case::notes_fail("notes", true)]
#[case::r2_pass("r2", false)]
#[case::r2_fail("r2", true)]
#[case::paused_pass("paused", false)]
#[case::paused_fail("paused", true)]
fn a_lint_is_recorded_without_any_test(#[case] authority: &str, #[case] fails: bool) {
    let gates = Gates { lint_fails: fails, code: i32::from(fails), ..Gates::default() };
    let (outcome, fake) = push(lint_run(authority, Beside::Nothing, gates), "warn", None, &feature(HEAD));
    assert!(fake.published.is_empty(), "no receipt is invented for the tests");
    if authority == "notes" {
        assert!(matches!(outcome.validation, Some(Validation::Published { cells: Some(0), .. })), "{:#?}", outcome.diagnostics);
        assert!(super::bucket::advised(&fake, "Published 1 macos-latest lint or check result(s)"), "{:#?}", fake.emitted);
        let (records, decision) = noted_lint(&fake);
        assert_eq!(records.len(), 1);
        assert_eq!(decision.state == evidence_client::CellState::Accepted, !fails, "{decision:?}");
        return;
    }
    assert_eq!(bundle_gates(&fake), gate_sets(&["lint"]), "{:#?}", outcome.diagnostics);
    let records = staged_records(&fake);
    let text = serde_json::to_string(&records).unwrap();
    assert!(text.contains(if fails { r#""outcome":"fail""# } else { r#""outcome":"pass""# }), "{text}");
    // A paused authority keeps the generation without proofs, which credits
    // nothing once reuse resumes.
    let proofs = usize::from(authority == "r2");
    assert!(records.iter().all(|record| record["attempt_proofs"].as_object().map_or(0, serde_json::Map::len) == proofs), "{text}");
    if authority == "r2" {
        assert!(stored(&fake));
        assert!(matches!(outcome.validation, Some(Validation::Published { cells: Some(0), .. })), "{:#?}", outcome.diagnostics);
    } else {
        assert!(!stored(&fake));
        assert!(matches!(outcome.validation, Some(Validation::Paused { .. })), "{:#?}", outcome.diagnostics);
    }
}

#[rstest]
#[case::notes("notes")]
#[case::r2("r2")]
#[case::paused("paused")]
fn a_lint_is_recorded_on_a_host_without_nextest(#[case] authority: &str) {
    let gates = Gates { nextest: false, ..Gates::default() };
    let (outcome, fake) = push(lint_run(authority, Beside::Nothing, gates), "strict", None, &feature(HEAD));
    assert!(!matches!(outcome.validation, Some(Validation::Withheld(_) | Validation::RecordFailed { .. })), "{:#?}", outcome.diagnostics);
    assert_eq!(fake.published_commands.len() + bundle_gates(&fake).len(), 1);
}

/// A nextest result names the version it ran, so without one the tests are
/// refused; the lint beside them is not.
#[test]
fn tests_without_a_nextest_version_are_refused_and_their_lint_is_stored() {
    let mut fake = lint_run("r2", Beside::Tests, Gates { nextest: false, ..Gates::default() });
    fake.public_listing = true;
    let (outcome, fake) = push(fake, "strict", None, &feature(HEAD));
    assert!(matches!(outcome.validation, Some(Validation::RecordFailed { .. })), "{:#?}", outcome.diagnostics);
    assert!(super::bucket::advised(&fake, "records the nextest version"), "{:#?}", fake.emitted);
    assert_eq!(bundle_gates(&fake), gate_sets(&["lint"]));
    assert!(stored(&fake));
}

/// The recorder refuses the test report: the run says so, and the lint is
/// still evidence.
#[rstest]
#[case::notes("notes", 0)]
#[case::r2("r2", 1)]
#[case::paused("paused", 0)]
fn a_lint_outlives_a_refused_test_receipt(#[case] authority: &str, #[case] submissions: usize) {
    let (outcome, fake) = push(lint_run(authority, Beside::RefusedTests, Gates::default()), "strict", None, &feature(HEAD));
    assert!(matches!(outcome.validation, Some(Validation::RecordFailed { .. })), "{:#?}", outcome.diagnostics);
    assert!(super::bucket::advised(&fake, "record-cells refused the staged reports"), "{:#?}", fake.emitted);
    assert!(fake.published.is_empty());
    assert_eq!(stored(&fake), submissions == 1);
    if authority == "notes" {
        assert_eq!(noted_lint(&fake).1.state, evidence_client::CellState::Accepted);
    } else {
        assert_eq!(bundle_gates(&fake), gate_sets(&["lint"]));
    }
}

/// Tests that cannot be made public (no selected listing was staged) stay in
/// the full local bundle, and the lint is stored from a bundle that claims
/// no test. A paused run stores nothing, so one bundle keeps both.
#[rstest]
#[case::r2_projected("r2", true, &["L1 lint"], 1, "Published")]
#[case::r2_unprojected("r2", false, &["L1 lint", "lint"], 1, "RecordedLocally")]
#[case::paused_unprojected("paused", false, &["L1 lint"], 0, "Paused")]
fn a_lint_outlives_tests_that_cannot_be_made_public(
    #[case] authority: &str, #[case] listing: bool, #[case] bundles: &[&str], #[case] submissions: usize, #[case] expected: &str,
) {
    let mut fake = lint_run(authority, Beside::Tests, Gates::default());
    fake.public_listing = listing;
    let (outcome, fake) = push(fake, "strict", None, &feature(HEAD));
    assert!(format!("{:?}", outcome.validation.unwrap()).starts_with(expected), "{:#?}", outcome.diagnostics);
    assert_eq!(bundle_gates(&fake), gate_sets(bundles), "{:#?}", outcome.diagnostics);
    assert_eq!(stored(&fake), submissions == 1);
    let alone = super::bucket::advised(&fake, "Stored 1 macos-latest lint or check result(s)");
    assert_eq!(alone, expected == "RecordedLocally", "{:#?}", fake.emitted);
}

/// Nothing is published for a lint whose build cannot be stated or that the
/// plan gives another environment alone.
#[rstest]
#[case::notes("notes")]
#[case::r2("r2")]
fn a_lint_alone_that_proves_nothing_is_not_recorded(#[case] authority: &str) {
    let withheld = Gates { build_env: r#"{"CARGO_PROFILE_DEV_OPT_LEVEL":"3"}"#, ..Gates::default() };
    let (outcome, fake) = push(lint_run(authority, Beside::Nothing, withheld), "strict", None, &feature(HEAD));
    assert!(matches!(outcome.validation, Some(Validation::RecordFailed { .. })), "{:#?}", outcome.diagnostics);
    assert!(super::bucket::advised(&fake, "CARGO_PROFILE_DEV_OPT_LEVEL"), "{:#?}", fake.emitted);
    assert!(fake.published_commands.is_empty() && bundle_gates(&fake).is_empty());
    assert!(!stored(&fake));

    let mut elsewhere = lint_run(authority, Beside::Nothing, Gates::default());
    let mut plan: serde_json::Value = serde_json::from_str(elsewhere.plans[&id(HEAD)]).unwrap();
    plan["cells"][0]["environment"] = serde_json::json!("ubuntu-latest");
    elsewhere.plans.insert(id(HEAD), Box::leak(plan.to_string().into_boxed_str()));
    let (outcome, fake) = push(elsewhere, "strict", None, &feature(HEAD));
    if authority == "r2" {
        assert_eq!((outcome.exit_code, &outcome.gates), (0, &None), "nothing on the list is this machine's to run");
        assert_eq!(outcome.diagnostics.last(), Some(&crate::ci_push::Diagnostic::NothingLeftToRun));
    } else {
        assert_eq!(outcome.validation, Some(Validation::Withheld(WithholdReason::EmptyManifest)), "{:#?}", outcome.diagnostics);
    }
    assert!(fake.published_commands.is_empty() && bundle_gates(&fake).is_empty());
}

/// A check is evidence where a bundle carries it. A Git note carries none,
/// so there the run has nothing to record.
#[rstest]
#[case::notes("notes")]
#[case::r2("r2")]
#[case::paused("paused")]
fn a_check_alone_is_kept_where_the_authority_carries_checks(#[case] authority: &str) {
    let mut fake = lint_run(authority, Beside::Nothing, Gates::default());
    let mut plan: serde_json::Value = serde_json::from_str(fake.plans[&id(HEAD)]).unwrap();
    plan["packages"][0]["gates"] = serde_json::json!(["check"]);
    plan["cells"] = serde_json::json!([{
        "area": "pkg", "compile_coverage_from": "check", "environment": "macos-latest", "execution": "execute",
        "gate": "check", "origin": "ci", "package": "alpha", "reusable": false, "state": "pending",
        "selection_reason": "source change", "target_kinds": ["example"],
    }]);
    let plan: &'static str = Box::leak(plan.to_string().into_boxed_str());
    fake.plans.insert(id(HEAD), plan);
    fake.gates = Gates { lint: false, check: true, plan_document: Some(plan), ..fake.gates };
    let (outcome, fake) = push(fake, "strict", None, &feature(HEAD));
    assert_eq!(outcome.exit_code, 0, "{:#?}", outcome.diagnostics);
    if authority == "notes" {
        assert_eq!(outcome.validation, Some(Validation::Withheld(WithholdReason::EmptyManifest)), "{:#?}", outcome.diagnostics);
        return;
    }
    assert_eq!(bundle_gates(&fake), gate_sets(&["check"]), "{:#?}", outcome.diagnostics);
    assert_eq!(stored(&fake), authority == "r2");
}

/// The maintenance attachment of a lint cell is no test result: beside a
/// lint it costs nothing, and alone it leaves the run empty.
#[rstest]
#[case::notes("notes")]
#[case::r2("r2")]
#[case::paused("paused")]
fn a_lint_cells_maintenance_result_is_not_a_test_result(#[case] authority: &str) {
    let gates = Gates { lint_maintenance: true, ..Gates::default() };
    let (outcome, fake) = push(lint_run(authority, Beside::Nothing, gates.clone()), "strict", None, &feature(HEAD));
    assert!(!matches!(outcome.validation, Some(Validation::Withheld(_) | Validation::RecordFailed { .. })), "{:#?}", outcome.diagnostics);
    assert_eq!(fake.published_commands.len() + bundle_gates(&fake).len(), 1);

    let mut alone = lint_run(authority, Beside::Nothing, gates);
    alone.gates.lint = false;
    let (outcome, fake) = push(alone, "strict", None, &feature(HEAD));
    assert_eq!(outcome.validation, Some(Validation::Withheld(WithholdReason::EmptyManifest)), "{:#?}", outcome.diagnostics);
    assert!(super::bucket::advised(&fake, "no test report, maintenance check result, lint, or check"), "{:#?}", fake.emitted);
}

/// The test binary the narrowed fixture plans select.
const NARROWED: &str = "(binary_id(=alpha::l1))";

/// [`with_lint`] with `alpha`'s macOS L1 narrowed to one changed test
/// binary: one capture of a narrowed tier beside a whole lint.
fn narrowed_with_lint() -> &'static str {
    let mut plan: serde_json::Value = serde_json::from_str(with_lint()).unwrap();
    plan["cells"][0]["test_filter"] = serde_json::json!(NARROWED);
    plan["cells"][0]["filter_kind"] = serde_json::json!("test-code");
    plan["cells"][0]["selectors"] = serde_json::json!([{ "binary_id": "alpha::l1", "match": "binary" }]);
    Box::leak(plan.to_string().into_boxed_str())
}

/// The hook binds each cell's own planned selection from the reviewed
/// plan: the narrowed L1 cell's proof states its filter, the lint beside
/// it is proved as the planned command, and neither selection is smoke.
#[test]
fn a_hook_capture_binds_each_planned_cells_own_filter() {
    let mut fake = activated();
    let plan = narrowed_with_lint();
    fake.plans.insert(id(HEAD), plan);
    fake.gates = Gates { lint: true, plan_document: Some(plan), ..Gates::default() };
    let (outcome, fake) = push(fake, "strict", None, &feature(HEAD));
    assert_eq!(outcome.exit_code, 0, "{:#?}", outcome.diagnostics);
    // The fixture's environments carry no build records, so the run is
    // smoke for `contract-unknown`; its selection must not be a reason.
    assert!(fake.emitted.iter().any(|line| line.contains("capture: cells alpha/macos-latest/L1, alpha/macos-latest/lint")), "{:#?}", fake.emitted);
    assert!(!fake.emitted.iter().any(|line| line.contains("filter-mismatch")), "{:#?}", fake.emitted);
    let records = staged_records(&fake);
    let proof_of = |gate: &str| {
        let record = records.iter().find(|record| record["cell"]["gate"] == gate).unwrap_or_else(|| panic!("a {gate} record: {records:#?}"));
        record["attempt_proofs"].as_object().and_then(|proofs| proofs.values().next()).cloned().expect("a proof")
    };
    assert_eq!(proof_of("L1")["coverage"]["selection"]["filter"], NARROWED);
    assert_eq!(proof_of("lint")["coverage"]["selection"]["argv"], serde_json::json!(["just", "_lint", "alpha"]));
}

/// The cells and filters the hook binds are exactly what `just ci-local`
/// runs from the same plan: each narrowed cell with its own filter, and a
/// reused failure rerun whether or not it is narrowed.
#[test]
fn the_hook_selection_is_what_the_plan_runs_here_with_each_cells_filter() {
    let failed = serde_json::json!({"execution": "reuse", "evidence": {"outcome": "fail"}});
    let selected = selection_of(vec![
        plan_cell("alpha", "macos-latest", "L1", serde_json::json!({"test_filter": NARROWED, "filter_kind": "test-code"})),
        plan_cell("alpha", "macos-latest", "L2", serde_json::json!({"test_filter": "test(=level2)", "filter_kind": "test-code"})),
        plan_cell("alpha", "macos-latest", "lint", serde_json::json!({})),
        plan_cell("beta", "macos-latest", "L1", failed),
        plan_cell("gamma", "macos-latest", "L1",
            serde_json::json!({"test_filter": NARROWED, "filter_kind": "test-code", "execution": "reuse", "evidence": {"outcome": "fail"}})),
        plan_cell("delta", "macos-latest", "L1", serde_json::json!({"execution": "reuse", "evidence": {"outcome": "pass"}})),
        plan_cell("alpha", "ubuntu-latest", "L1", serde_json::json!({"test_filter": "test(=elsewhere)", "filter_kind": "test-code"})),
    ]);
    let key = |package: &str, gate: &str| cell_key(package, "macos-latest", gate);
    assert_eq!(selected.head, HEAD);
    assert_eq!(selected.cells, [key("alpha", "L1"), key("alpha", "L2"), key("alpha", "lint"), key("beta", "L1"), key("gamma", "L1")]);
    assert_eq!(selected.filters, std::collections::BTreeMap::from([
        (key("alpha", "L1"), NARROWED.to_owned()),
        (key("alpha", "L2"), "test(=level2)".to_owned()),
        (key("gamma", "L1"), NARROWED.to_owned()),
    ]));
}

fn cell_key(package: &str, environment: &str, gate: &str) -> evidence_client::keys::CellKey {
    evidence_client::keys::CellKey { package: package.into(), environment: environment.into(), gate: gate.into() }
}

/// A plan cell that executes unless `extra` says otherwise.
fn plan_cell(package: &str, environment: &str, gate: &str, extra: serde_json::Value) -> serde_json::Value {
    let mut cell = serde_json::json!({"package": package, "environment": environment, "gate": gate, "execution": "execute"});
    cell.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
    cell
}

/// What a macOS hook binds from a plan of `cells`.
fn selection_of(cells: Vec<serde_json::Value>) -> crate::ci_push::capture::Selected {
    let plan = serde_json::json!({"head": HEAD, "cells": cells});
    crate::ci_push::capture::selection(plan.to_string().as_bytes(), "macos-latest").unwrap()
}

/// A Linux cell narrowed to a changed file's readers is bound here only
/// where this host's run can satisfy it.
#[test]
fn another_environments_cell_is_bound_only_where_this_host_can_satisfy_it() {
    let reader = |extra: serde_json::Value| {
        let mut cell = plan_cell("alpha", "ubuntu-latest", "L1", serde_json::json!({"test_filter": NARROWED, "filter_kind": "test-input"}));
        cell.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
        cell
    };
    let none = serde_json::json!({});
    let bound = [cell_key("alpha", "ubuntu-latest", "L1")];
    let mut unkinded = reader(none.clone());
    unkinded.as_object_mut().unwrap().remove("filter_kind");
    for (why, cells, expected) in [
        ("the plan has no L1 cell here", vec![reader(none.clone())], &bound[..]),
        ("a filter written before kinds existed", vec![unkinded], &bound[..]),
        ("another package's cell here is no obstacle", vec![reader(none.clone()), plan_cell("beta", "macos-latest", "L1", serde_json::json!({"execution": "omitted"}))], &bound[..]),
        ("this host's own cell decides, even when it does not run", vec![reader(none.clone()), plan_cell("alpha", "macos-latest", "L1", serde_json::json!({"execution": "reuse", "evidence": {"outcome": "pass"}}))], &[]),
        ("changed test code proves its own environment", vec![reader(serde_json::json!({"filter_kind": "test-code"}))], &[]),
        ("already satisfied", vec![reader(serde_json::json!({"execution": "reuse", "evidence": {"outcome": "pass"}}))], &[]),
        ("maintenance checks prove their own environment", vec![reader(serde_json::json!({"companions": [{"name": "sweep", "maintenance": {"cases": []}}]}))], &[]),
        ("the whole tier of another environment", vec![plan_cell("alpha", "ubuntu-latest", "L1", none.clone())], &[]),
    ] {
        let selected = selection_of(cells);
        assert_eq!(selected.cells, expected, "{why}");
        assert_eq!(selected.filters.len(), expected.len(), "{why}");
    }
    for (version, expected) in [(13, &bound[..]), (14, &[]), (15, &[])] {
        let plan = serde_json::json!({"schema_version": version, "head": HEAD, "cells": [reader(none.clone())]});
        let selected = crate::ci_push::capture::selection(plan.to_string().as_bytes(), "macos-latest").unwrap();
        assert_eq!(selected.cells, expected, "a version-{version} plan");
    }
}

/// A lint proves only the environment it ran on.
#[test]
fn another_environments_lint_is_never_bound_here() {
    let lint = |environment: &str| plan_cell("alpha", environment, "lint", serde_json::json!({}));
    let selected = selection_of(vec![lint("ubuntu-latest"), lint("macos-latest"), lint("windows-latest")]);
    assert_eq!(selected.cells, [cell_key("alpha", "macos-latest", "lint")]);
    assert!(selection_of(vec![lint("ubuntu-latest")]).cells.is_empty());
}

/// A Node companion suite installs its dependencies into the private
/// worktree, and pnpm installs the whole workspace from any member: the root
/// and every `pnpm-workspace.yaml` member gain `node_modules`. Each must be a
/// declared output, or the after-check refuses the run as ignored-input
/// contamination; nothing broader may be, or an ignored input would pass.
/// The workspace file is read here so a new member fails this test rather
/// than silently stranding the hook's cells as unproved.
#[test]
fn every_node_companion_install_is_a_declared_capture_output() {
    let registry = include_str!("../../../ci-planner/lib/src/tables/suite_registry.json");
    let workspace = include_str!("../../../pnpm-workspace.yaml");
    let members: Vec<&str> = workspace
        .lines()
        .skip_while(|line| *line != "packages:")
        .skip(1)
        .map_while(|line| line.strip_prefix("  - "))
        .map(str::trim)
        .collect();
    for (project, recipe) in [
        ("homelab/server/frontend", "cd homelab && just test-frontend"),
        ("tools/test-audit", "pnpm --dir tools/test-audit test"),
    ] {
        assert!(registry.contains(recipe), "the companion registry still runs {project} with `{recipe}`");
        assert!(members.contains(&project), "{project} installs through the pnpm workspace: {members:?}");
    }
    let mut expected: Vec<String> = vec!["target".to_owned(), "node_modules".to_owned()];
    expected.extend(members.iter().map(|member| format!("{member}/node_modules")));
    expected.sort();
    let mut declared: Vec<String> = super::super::capture::OUTPUTS.iter().map(|output| (*output).to_owned()).collect();
    declared.sort();
    assert_eq!(declared, expected, "the hook declares exactly `target` and the workspace's install directories");

    // A rig leg's capture runs the same companions in its checkout.
    let rig = include_str!("../../cross-check.sh");
    let list = rig.split_once("\nNODE_OUTPUTS=(").and_then(|(_, rest)| rest.split_once(')')).map(|(list, _)| list);
    let mut rig_declared: Vec<String> = ["target"].into_iter().chain(list.expect("cross-check.sh declares NODE_OUTPUTS").split_whitespace()).map(str::to_owned).collect();
    rig_declared.sort();
    assert_eq!(rig_declared, expected, "cross-check.sh declares `target` and exactly the workspace's install directories");
}
