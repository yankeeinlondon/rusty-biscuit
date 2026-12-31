//! `ci_push::run_open_entries`: what `main` owes, run on this machine and
//! stored on `main`.

use std::sync::Arc;

use evidence_client::plan_contract::canonical_plan;
use rstest::rstest;
use serde_json::{Value, json};

use super::bucket::{MemoryStore, THIS_REPOSITORY, advised};
use super::capture::{lint_push, stored};
use super::lists::{FAILING_REPORT, tests_push};
use super::orchestration::{ELSEWHERE, Fake, Gates, HEAD, OTHER, Transition, ZERO, blocked, fixture_plan, id, main_push, open_entries, push, record};
use crate::ci_push::{BlockReason, Diagnostic, EvidenceStore, PushOutcome, Validation, WithholdReason};

type Host = fn(&Arc<MemoryStore>) -> Fake;

/// `fake`'s planned list with `change` applied, as `ci-planner start
/// --open-work` states it: compared with nothing, of a push, with reporting.
fn open_plan(fake: &Fake, change: impl FnOnce(&mut Value)) -> String {
    let mut plan: Value = serde_json::from_str(fake.plans[&id(HEAD)]).unwrap();
    change(&mut plan);
    let request = ci_planner::SelectRequest {
        base: ZERO.to_owned(),
        head: HEAD.to_owned(),
        event: Some("push".to_owned()),
        plan_generation: Some(15),
        ..ci_planner::SelectRequest::default()
    };
    canonical_plan(&fixture_plan(&plan.to_string(), &request).unwrap())
}

fn same(_: &mut Value) {}

/// Adds `alpha`'s lint on Windows, which this macOS host cannot run.
fn with_windows_lint(plan: &mut Value) {
    let mut lint = plan["cells"].as_array().unwrap().iter().find(|cell| cell["gate"] == "lint").expect("a lint").clone();
    lint["environment"] = json!("windows-latest");
    plan["cells"].as_array_mut().unwrap().push(lint);
    plan["job_estimate"] = json!(2);
    plan["preflight_os"] = json!(["macos-latest", "windows-latest"]);
}

fn only_windows(plan: &mut Value) {
    with_windows_lint(plan);
    plan["cells"].as_array_mut().unwrap().retain(|cell| cell["environment"] == "windows-latest");
    plan["job_estimate"] = json!(1);
    plan["preflight_os"] = json!(["windows-latest"]);
}

fn run_entries(fake: Fake) -> (PushOutcome, Fake) {
    let plan = open_plan(&fake, same);
    open_entries(fake, &plan, false)
}

fn problem(outcome: &PushOutcome) -> &str {
    match blocked(outcome) {
        BlockReason::OpenEntries { problem, .. } => problem,
        other => panic!("{other:?}"),
    }
}

fn assert_nothing_open(outcome: &PushOutcome) {
    assert_eq!(outcome.exit_code, 0, "{:#?}", outcome.diagnostics);
    assert_eq!(outcome.diagnostics.last(), Some(&Diagnostic::NothingOpenHere { environment: "macos-latest".to_owned() }));
    assert_eq!(outcome.validation, None);
}

#[rstest]
#[case::lint(lint_push)]
#[case::tests(tests_push)]
fn a_passing_entry_is_stored_on_main_and_never_run_again(#[case] host: Host) {
    let store = MemoryStore::with_state("r2");
    let (outcome, first) = run_entries(host(&store));
    assert_eq!(outcome.exit_code, 0, "{:#?}", outcome.diagnostics);
    assert!(matches!(outcome.validation, Some(Validation::Published { .. })), "{:#?}", outcome.diagnostics);
    assert_eq!(first.gate_calls().len(), 1);
    assert!(first.selections().is_empty(), "the plan is given, not computed");
    assert!(stored(&first));
    let results: Vec<_> = store.writes().into_iter().filter(|key| key.contains("/alpha/")).collect();
    assert!(!results.is_empty() && results.iter().all(|key| key.starts_with("rb/main/") || key.starts_with("rb/revisions/main/")), "{results:?}");
    assert!(outcome.lists.is_empty() && !store.writes().iter().any(|key| key.contains("plans/commits")), "no list is stored");

    let (outcome, second) = run_entries(host(&store));
    assert_nothing_open(&outcome);
    assert!(second.gate_calls().is_empty());
}

#[rstest]
#[case::lint(lint_push, |gates: &mut Gates| gates.lint_fails = true)]
#[case::tests(tests_push, |gates: &mut Gates| gates.report = Some(("alpha-L1.xml", FAILING_REPORT)))]
fn a_failed_entry_stays_open_until_a_pass_replaces_it(#[case] host: Host, #[case] fail: fn(&mut Gates)) {
    let store = MemoryStore::with_state("r2");
    let mut failing = host(&store);
    fail(&mut failing.gates);
    failing.gates.code = 1;
    let (outcome, _) = run_entries(failing);
    assert_eq!(outcome.exit_code, 1, "{:#?}", outcome.diagnostics);
    assert!(problem(&outcome).contains("stays open"), "{}", problem(&outcome));
    assert!(matches!(outcome.validation, Some(Validation::Published { .. })), "{:#?}", outcome.diagnostics);

    let (outcome, passing) = run_entries(host(&store));
    assert_eq!(outcome.exit_code, 0, "{:#?}", outcome.diagnostics);
    assert_eq!(passing.gate_calls().len(), 1);
    let (outcome, last) = run_entries(host(&store));
    assert_nothing_open(&outcome);
    assert!(last.gate_calls().is_empty());
}

#[test]
fn another_systems_entries_are_neither_run_nor_stored() {
    let store = MemoryStore::with_state("r2");
    let fake = lint_push(&store);
    let plan = open_plan(&fake, with_windows_lint);
    let (outcome, fake) = open_entries(fake, &plan, false);
    assert_eq!((outcome.exit_code, fake.gate_calls().len()), (0, 1), "{:#?}", outcome.diagnostics);
    assert!(store.records().iter().all(|record| record["cell"]["environment"] == "macos-latest"));

    let fake = lint_push(&MemoryStore::with_state("r2"));
    let plan = open_plan(&fake, only_windows);
    let (outcome, fake) = open_entries(fake, &plan, false);
    assert_nothing_open(&outcome);
    assert!(fake.gate_calls().is_empty() && !stored(&fake));
}

#[test]
fn a_preview_names_this_machines_entries_and_runs_nothing() {
    let store = MemoryStore::with_state("r2");
    let fake = lint_push(&store);
    let plan = open_plan(&fake, with_windows_lint);
    let (outcome, fake) = open_entries(fake, &plan, true);
    assert_eq!(outcome.exit_code, 0, "{:#?}", outcome.diagnostics);
    assert!(advised(&fake, "This machine (macos-latest) would run 1 of them: alpha/lint."), "{:#?}", fake.emitted);
    assert_eq!(fake.reviewed.len(), 1);
    assert!(fake.gate_calls().is_empty() && store.writes().is_empty());
}

fn no_writer(fake: &mut Fake) {
    fake.store = EvidenceStore::Unconfigured;
}

#[rstest]
#[case::notes("notes", |_: &mut Fake| {}, "not kept in Cloudflare R2")]
#[case::paused("paused", |_: &mut Fake| {}, "not kept in Cloudflare R2")]
#[case::no_writer("r2", no_writer, "cannot store results")]
#[case::dirty("r2", |fake: &mut Fake| fake.dirty = true, "uncommitted work")]
#[case::another_commit("r2", |fake: &mut Fake| fake.head = id(OTHER), "the checkout is at 222222222")]
#[case::not_on_main("r2", |fake: &mut Fake| { fake.tips.insert("main".to_owned(), id(&"9".repeat(40))); }, "is not a commit of origin/main")]
#[case::no_main("r2", |fake: &mut Fake| { fake.tips.clear(); }, "the tip of main cannot be read")]
#[case::another_repository("r2", |fake: &mut Fake| fake.url = Some(ELSEWHERE.to_owned()), "is not this repository")]
#[case::unknown_system("r2", |fake: &mut Fake| fake.environment = None, "operating system")]
#[case::changed_while_checked("r2", |fake: &mut Fake| fake.transition = Some(("render", Transition::Dirty)), "uncommitted work")]
#[case::constraint("r2", |fake: &mut Fake| fake.constraint("mac.json", &record("macos-latest", "")), "no macos-latest here")]
fn a_run_that_could_not_be_stored_on_main_starts_nothing(
    #[case] state: &'static str, #[case] change: fn(&mut Fake), #[case] expected: &str,
) {
    let store = MemoryStore::with_state(state);
    let mut fake = lint_push(&store);
    fake.authority = super::bucket::reading(state);
    change(&mut fake);
    let (outcome, fake) = run_entries(fake);
    assert_eq!(outcome.exit_code, 1, "{:#?}", outcome.diagnostics);
    assert!(problem(&outcome).contains(expected), "{}", problem(&outcome));
    assert!(fake.gate_calls().is_empty() && store.writes().is_empty());
}

/// A constraint on another system does not bind this machine's run.
#[test]
fn another_systems_constraint_does_not_bind() {
    let store = MemoryStore::with_state("r2");
    let fake = lint_push(&store);
    fake.constraint("windows.json", &record("windows-latest", ""));
    let plan = open_plan(&fake, with_windows_lint);
    let (outcome, fake) = open_entries(fake, &plan, false);
    assert_eq!((outcome.exit_code, fake.gate_calls().len()), (0, 1), "{:#?}", outcome.diagnostics);
}

/// WSL2's tests are proved only by GitHub's archive, and an environment's
/// results only by a host of its architecture.
#[rstest]
#[case::archive_only(|macos: &mut Value| macos["capabilities"]["archive_only"] = json!(true), "test archive GitHub builds")]
#[case::architecture(|macos: &mut Value| macos["build"]["runtime"]["arch"] = json!("x86_64"), "this machine is macos aarch64")]
fn a_machine_whose_results_would_prove_nothing_runs_nothing(#[case] change: fn(&mut Value), #[case] expected: &str) {
    let store = MemoryStore::with_state("r2");
    let fake = tests_push(&store);
    let plan = open_plan(&fake, |plan| {
        let environments = plan["environments"].as_array_mut().unwrap();
        change(environments.iter_mut().find(|environment| environment["name"] == "macos-latest").unwrap());
    });
    let (outcome, fake) = open_entries(fake, &plan, false);
    assert_eq!(outcome.exit_code, 1, "{:#?}", outcome.diagnostics);
    assert!(problem(&outcome).contains(expected), "{}", problem(&outcome));
    assert!(fake.gate_calls().is_empty());
}

#[test]
fn a_plan_that_is_not_of_open_entries_is_refused() {
    let store = MemoryStore::with_state("r2");
    let fake = lint_push(&store);
    let plan = open_plan(&fake, |plan| plan["base"] = json!(OTHER));
    let (outcome, fake) = open_entries(fake, &plan, false);
    assert!(problem(&outcome).contains("not a plan of main's open entries"), "{}", problem(&outcome));
    let (outcome, fake) = open_entries(fake, "{", false);
    assert!(problem(&outcome).contains("not JSON"), "{}", problem(&outcome));
    assert!(fake.gate_calls().is_empty());
}

#[rstest]
#[case::bucket_refuses(|_: &mut Fake, store: &MemoryStore| store.refuse(Some("/lint/")), "Once they are stored, run this again")]
#[case::gates_leave_changes(|fake: &mut Fake, _: &MemoryStore| fake.gates.tree_dirtied = true, "could not be recorded")]
fn a_pass_that_is_not_stored_is_a_failure(#[case] change: fn(&mut Fake, &MemoryStore), #[case] expected: &str) {
    let store = MemoryStore::with_state("r2");
    let mut fake = lint_push(&store);
    change(&mut fake, &store);
    let (outcome, fake) = run_entries(fake);
    assert_eq!((outcome.exit_code, fake.gate_calls().len()), (1, 1), "{:#?}", outcome.diagnostics);
    assert!(problem(&outcome).contains(expected), "{}", problem(&outcome));
}

/// The hook itself still stores nothing of a push to `main`, whose new tip
/// `origin/main` does not reach yet.
#[test]
fn a_push_to_main_still_withholds_its_results() {
    let store = MemoryStore::with_state("r2");
    let mut fake = lint_push(&store);
    fake.url = Some(THIS_REPOSITORY.to_owned());
    let (outcome, fake) = push(fake, "strict", None, &main_push(super::orchestration::MAIN_TIP));
    assert_eq!(outcome.validation, Some(Validation::Withheld(WithholdReason::MainDestination)), "{:#?}", outcome.diagnostics);
    assert!(!stored(&fake));
}
