//! The one list of tests of a pushed commit under `r2`: computed by the first
//! push of the commit for every system, stored before any gate runs, and read
//! by every later push, which then runs only what has not passed.

use std::sync::Arc;

use rstest::rstest;
use serde_json::{Value, json};

use super::bucket::{MemoryStore, THIS_REPOSITORY, advised, bucket_fake};
use super::capture::{lint_push, stored};
use super::orchestration::{
    BASE_TIP, ELSEWHERE, Fake, Gates, HEAD, MACOS_EXECUTING, MAIN_TIP, OTHER, Transition, WSL_EXECUTING, ZERO, blocked, feature, id, line,
    main_push, push, record,
};
use crate::ci_push::{BlockReason, CommitList, Diagnostic, EvidenceStore, TreeSource, Validation, WithholdReason};

pub(super) const FAILING_REPORT: &str = r#"<testsuites tests="1" failures="1" errors="0"><testsuite name="alpha" tests="1" failures="1"><testcase name="suite::works"><failure>no</failure></testcase></testsuite></testsuites>"#;

/// The list the bucket holds for `commit`.
fn list_of(store: &MemoryStore, commit: &str) -> Option<Value> {
    let record: Value = serde_json::from_slice(&store.object(&format!("rb/plans/commits/{commit}.json"))?).unwrap();
    let plan = store.object(&format!("rb/plans/sha256/{}", record["plan_sha256"].as_str().unwrap())).expect("the listed plan");
    Some(serde_json::from_slice(&plan).unwrap())
}

fn not_stored(outcome: &crate::ci_push::PushOutcome) -> &str {
    match blocked(outcome) {
        BlockReason::NotStored { problem } => problem,
        other => panic!("{other:?}"),
    }
}

#[test]
fn one_push_computes_one_list_and_a_second_push_of_the_commit_runs_nothing() {
    let store = MemoryStore::with_state("r2");
    let (outcome, first) = push(lint_push(&store), "strict", None, &feature(HEAD));
    assert_eq!(outcome.exit_code, 0, "{:#?}", outcome.diagnostics);
    assert_eq!(outcome.lists, [CommitList { commit: id(HEAD), base: id(MAIN_TIP), computed: true }]);
    assert_eq!((first.selections().len(), first.gate_calls().len()), (1, 1));
    assert!(stored(&first));
    let list = list_of(&store, HEAD).expect("a stored list");
    assert_eq!(list["accepted_evidence"], json!([]), "the list says what to test, not what has passed");

    // main moved on, and the commit still has its one list.
    let mut again = lint_push(&store);
    again.tips.insert("main".to_owned(), id(BASE_TIP));
    let (outcome, second) = push(again, "strict", None, &feature(HEAD));
    assert_eq!(outcome.exit_code, 0, "{:#?}", outcome.diagnostics);
    assert_eq!(outcome.lists, [CommitList { commit: id(HEAD), base: id(MAIN_TIP), computed: false }]);
    assert_eq!((outcome.reviews[0].tree, outcome.reviews[0].context.base), (TreeSource::List, id(MAIN_TIP)));
    assert!(second.selections().is_empty(), "the list is read, never computed again");
    assert!(second.gate_calls().is_empty(), "{:#?}", second.emitted);
    assert_eq!(outcome.diagnostics.last(), Some(&Diagnostic::NothingLeftToRun));
    assert_eq!(outcome.validation, None);
    assert_eq!(list_of(&store, HEAD), Some(list));
}

/// A push whose list is `alpha`'s macOS L1 tests, with the build records and
/// toolchain a planned list states: without them no captured pass qualifies.
pub(super) fn tests_push(store: &Arc<MemoryStore>) -> Fake {
    let committed: Value = serde_json::from_str(include_str!("../../../.github/ci/environments.json")).unwrap();
    let mut plan: Value = serde_json::from_str(MACOS_EXECUTING).unwrap();
    plan["environments"] = committed["environments"].clone();
    plan["rust_toolchain"] = json!("1.97.1");
    let plan: &'static str = Box::leak(plan.to_string().into_boxed_str());
    let mut fake = bucket_fake(store);
    fake.plans.insert(id(HEAD), plan);
    fake.gates.plan_document = Some(plan);
    fake
}

/// A failure leaves the entry open: each later push of the commit runs it
/// again, and the first pass replaces every failure before it, so the next
/// push runs nothing.
#[rstest]
#[case::lint(lint_push, |gates: &mut Gates| gates.lint_fails = true)]
#[case::tests(tests_push, |gates: &mut Gates| gates.report = Some(("alpha-L1.xml", FAILING_REPORT)))]
fn a_failed_entry_runs_again_until_it_passes(#[case] host: fn(&Arc<MemoryStore>) -> Fake, #[case] fail: fn(&mut Gates)) {
    let store = MemoryStore::with_state("r2");
    for attempt in 1..=2 {
        let mut failing = host(&store);
        fail(&mut failing.gates);
        failing.gates.code = 1;
        let (outcome, fake) = push(failing, "strict", None, &feature(HEAD));
        assert_eq!(blocked(&outcome), &BlockReason::GateFailed { exit_code: 1 }, "{:#?}", outcome.diagnostics);
        assert!(matches!(outcome.validation, Some(Validation::Published { .. })), "attempt {attempt}: {:#?}", outcome.diagnostics);
        assert_eq!(fake.gate_calls().len(), 1, "attempt {attempt}");
    }
    let (outcome, passing) = push(host(&store), "strict", None, &feature(HEAD));
    assert_eq!(outcome.exit_code, 0, "{:#?}", outcome.diagnostics);
    assert_eq!((passing.selections().len(), passing.gate_calls().len()), (0, 1));
    let (outcome, last) = push(host(&store), "strict", None, &feature(HEAD));
    assert_eq!(outcome.exit_code, 0, "{:#?}", outcome.diagnostics);
    assert!(last.gate_calls().is_empty(), "{:#?}", last.emitted);
    assert_eq!(outcome.diagnostics.last(), Some(&Diagnostic::NothingLeftToRun));
}

#[rstest]
#[case::branch(feature(HEAD))]
#[case::main(main_push(MAIN_TIP))]
fn a_list_is_planned_for_every_system_whichever_branch_is_pushed(#[case] input: String) {
    let store = MemoryStore::with_state("r2");
    let (outcome, fake) = push(bucket_fake(&store), "scope-only", None, &input);
    assert_eq!(outcome.exit_code, 0, "{:#?}", outcome.diagnostics);
    let (_, request) = fake.selections()[0];
    assert_eq!((request.event.as_deref(), request.all_environments), (Some("pull_request"), true));
    assert_eq!(list_of(&store, HEAD).expect("a stored list")["head"], HEAD);
    assert!(fake.gate_calls().is_empty());
}

#[test]
fn every_pushed_commit_gets_its_list_before_auto_decides_and_one_commit_gets_one() {
    let store = MemoryStore::with_state("r2");
    let branch = |name: &str, commit: &str| line(&format!("refs/heads/{name}"), commit, &format!("refs/heads/{name}"), ZERO);
    let input = [branch("feature", HEAD), branch("second", OTHER), branch("third", HEAD)].concat();
    let (outcome, fake) = push(bucket_fake(&store), "auto", None, &input);
    assert_eq!(outcome.exit_code, 0, "{:#?}", outcome.diagnostics);
    assert_eq!(outcome.reviews.len(), 3);
    assert_eq!(outcome.lists.iter().map(|list| list.commit).collect::<Vec<_>>(), [id(HEAD), id(OTHER)]);
    assert_eq!(fake.selections().len(), 2);
    assert!(list_of(&store, HEAD).is_some() && list_of(&store, OTHER).is_some());
    assert!(outcome.diagnostics.contains(&Diagnostic::NoGateRuns) && fake.gate_calls().is_empty());
}

#[test]
fn a_commit_with_two_pull_requests_is_compared_with_main() {
    let store = MemoryStore::with_state("r2");
    let mut fake = bucket_fake(&store);
    fake.gh_by_branch.insert(
        "feature".to_owned(),
        r#"[{"number": 13, "baseRefName": "parent"}, {"number": 12, "baseRefName": "main"}]"#,
    );
    fake.tips.insert("parent".to_owned(), id(BASE_TIP));
    let (outcome, fake) = push(fake, "scope-only", None, &feature(HEAD));
    assert_eq!(outcome.exit_code, 0, "{:#?}", outcome.diagnostics);
    assert_eq!(outcome.lists, [CommitList { commit: id(HEAD), base: id(MAIN_TIP), computed: true }]);
    assert_eq!(fake.selections().len(), 1);
}

#[rstest]
#[case::notes("notes", THIS_REPOSITORY)]
#[case::paused("paused", THIS_REPOSITORY)]
#[case::another_repository("r2", ELSEWHERE)]
fn no_list_is_stored_unless_the_bucket_is_this_repositorys_authority(#[case] state: &'static str, #[case] url: &str) {
    let store = MemoryStore::with_state(state);
    let mut fake = bucket_fake(&store);
    fake.url = Some(url.to_owned());
    let (outcome, fake) = push(fake, "scope-only", None, &feature(HEAD));
    assert_eq!(outcome.exit_code, 0, "{:#?}", outcome.diagnostics);
    assert!(outcome.lists.is_empty() && store.writes().is_empty());
    assert!(!fake.selections()[0].1.all_environments);
}

#[rstest]
#[case::list_refused("plans/commits", "the bucket refused")]
#[case::plan_refused("plans/sha256", "the bucket refused")]
fn a_list_that_cannot_be_stored_stops_the_push_in_every_mode(#[case] part: &'static str, #[case] expected: &str) {
    for mode in ["scope-only", "warn", "auto", "strict"] {
        let store = MemoryStore::with_state("r2");
        store.refuse(Some(part));
        let (outcome, fake) = push(bucket_fake(&store), mode, None, &feature(HEAD));
        assert_eq!(outcome.exit_code, 1, "{mode}");
        let problem = not_stored(&outcome);
        assert!(problem.contains("the list of tests of 111111111 could not be stored") && problem.contains(expected), "{problem}");
        assert!(outcome.lists.is_empty() && fake.gate_calls().is_empty());
    }
}

#[test]
fn a_bucket_or_key_that_does_not_answer_stops_the_push_before_it_plans() {
    let store = MemoryStore::with_state("r2");
    store.outage();
    let mut keyless = bucket_fake(&MemoryStore::with_state("r2"));
    keyless.store = EvidenceStore::Unconfigured;
    for (fake, expected) in [(bucket_fake(&store), "did not answer"), (keyless, "this machine has no writer key")] {
        let (outcome, fake) = push(fake, "warn", None, &feature(HEAD));
        assert_eq!(outcome.exit_code, 1, "{:#?}", outcome.diagnostics);
        assert!(not_stored(&outcome).contains(expected), "{}", not_stored(&outcome));
        assert!(fake.selections().is_empty() && fake.gate_calls().is_empty());
    }
}

/// Two machines can compute a list of one commit at once. The stored one
/// stays, and the next push reads it.
#[test]
fn a_different_list_already_stored_is_kept_and_named() {
    let store = MemoryStore::with_state("r2");
    let (outcome, _) = push(bucket_fake(&store), "scope-only", None, &feature(HEAD));
    assert_eq!(outcome.exit_code, 0, "{:#?}", outcome.diagnostics);
    let kept = list_of(&store, HEAD);
    store.hide_once(&format!("rb/plans/commits/{HEAD}.json"));
    let mut fake = bucket_fake(&store);
    fake.plans.insert(id(HEAD), WSL_EXECUTING);
    let (outcome, _) = push(fake, "scope-only", None, &feature(HEAD));
    assert_eq!(outcome.exit_code, 1, "{:#?}", outcome.diagnostics);
    assert!(not_stored(&outcome).contains("a commit has one list"), "{}", not_stored(&outcome));
    assert_eq!(list_of(&store, HEAD), kept);
}

#[test]
fn a_dirty_checkout_stores_the_committed_list_and_none_of_its_results() {
    let store = MemoryStore::with_state("r2");
    let mut fake = bucket_fake(&store);
    fake.dirty = true;
    let (outcome, fake) = push(fake, "strict", None, &feature(HEAD));
    assert_eq!(outcome.exit_code, 0, "{:#?}", outcome.diagnostics);
    assert_eq!(outcome.reviews[0].tree, TreeSource::Temporary);
    assert!(list_of(&store, HEAD).is_some());
    assert_eq!(outcome.validation, Some(Validation::Withheld(WithholdReason::InitialDirty)));
    assert!(!stored(&fake));
}

/// An edit made while the checkout is planned in place may be in the list.
#[test]
fn a_checkout_that_changes_while_its_list_is_computed_stores_nothing() {
    let store = MemoryStore::with_state("r2");
    let mut fake = bucket_fake(&store);
    fake.transition = Some(("plan", Transition::Dirty));
    let (outcome, _) = push(fake, "scope-only", None, &feature(HEAD));
    assert_eq!(outcome.exit_code, 2, "{:#?}", outcome.diagnostics);
    assert!(blocked(&outcome).to_string().contains("push again"), "{}", blocked(&outcome));
    assert!(store.writes().is_empty());
}

/// The list names every system, and a ban on one binds only a push whose own
/// run starts it.
#[rstest]
#[case::pull_request(feature(HEAD), 0)]
#[case::main(main_push(MAIN_TIP), 1)]
fn a_constraint_binds_only_the_systems_the_push_starts(#[case] input: String, #[case] exit_code: u8) {
    let mut plan: Value = serde_json::from_str(WSL_EXECUTING).unwrap();
    for environment in plan["environments"].as_array_mut().unwrap() {
        let starts = if environment["name"] == "wsl2-ubuntu" { json!(["push"]) } else { json!(["pull_request", "push"]) };
        environment["events"] = starts;
    }
    let store = MemoryStore::with_state("r2");
    let mut fake = bucket_fake(&store);
    fake.plans.insert(id(HEAD), Box::leak(plan.to_string().into_boxed_str()));
    fake.constraint("wsl.json", &record("wsl2-ubuntu", ""));
    let (outcome, _) = push(fake, "scope-only", None, &input);
    assert_eq!(outcome.exit_code, exit_code, "{:#?}", outcome.diagnostics);
    assert_eq!(list_of(&store, HEAD).is_some(), exit_code == 0, "a refused push stores nothing");
}

#[test]
fn results_kept_after_a_failed_store_are_named_with_their_retry() {
    let store = MemoryStore::with_state("r2");
    let fake = lint_push(&store);
    store.refuse(Some("/lint/"));
    let (outcome, fake) = push(fake, "warn", None, &feature(HEAD));
    assert_eq!(outcome.exit_code, 1, "{:#?}", outcome.diagnostics);
    assert!(not_stored(&outcome).contains("Once they are stored, push again"), "{}", not_stored(&outcome));
    assert!(advised(&fake, "evidence-client publish-bundle --bundle"), "{:#?}", fake.emitted);
    assert!(list_of(&store, HEAD).is_some(), "the list went out first");
}
