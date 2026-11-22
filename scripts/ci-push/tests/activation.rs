//! The activation a push reads with its authority from one canonical main
//! commit: which plan generation the planner and the overlay are handed,
//! which cell-record generation a captured run stages, and what a refusal
//! withholds. Only main's pin can enable the attempt-proof generations; the
//! runtime table this build compiled can only refuse them.

use evidence_client::activation::{Capabilities, PinReading};
use rstest::rstest;

use super::bucket::{MemoryStore, advised, applied, bucket_fake, pending_bundles};
use super::capture::staged_records;
use super::orchestration::{Call, Fake, HEAD, MAIN_TIP, blocked, feature, main_push, push};
use crate::ci_push::{BlockReason, Validation, WithholdReason};

/// A pin that advertises every generation this build does.
fn capable_pin() -> PinReading {
    PinReading::Read(Capabilities::runtime())
}

fn generation_flags(fake: &Fake, label: &str) -> Vec<Vec<String>> {
    fake.python_args(label)
        .into_iter()
        .map(|args| {
            args.iter()
                .position(|arg| arg == "--plan-generation")
                .map(|at| args[at..=at + 1].to_vec())
                .unwrap_or_default()
        })
        .collect()
}

fn record_versions(fake: &Fake) -> Vec<u64> {
    staged_records(fake).iter().map(|record| record["schema_version"].as_u64().unwrap()).collect()
}

fn gate_variable(fake: &Fake, name: &str) -> Option<String> {
    match fake.gate_calls().as_slice() {
        [Call::Gates { variables, .. }] => variables.get(name).cloned(),
        other => panic!("expected one gate run, got {other:?}"),
    }
}

#[test]
fn an_older_pin_keeps_the_planner_arguments_and_version_1_records_even_when_this_build_is_capable() {
    assert!(Capabilities::runtime().missing().is_empty(), "this build advertises the new generations");
    let mut fake = bucket_fake(&MemoryStore::with_state("r2"));
    fake.pin = PinReading::Read(Capabilities::default());
    let (outcome, fake) = push(fake, "strict", None, &feature(HEAD));
    assert_eq!(outcome.exit_code, 0, "{:#?}", outcome.diagnostics);
    assert!(advised(&fake, "Evidence generations: legacy (pin-not-capable)"), "{:#?}", fake.emitted);
    assert_eq!(generation_flags(&fake, "affected_scope.py --event"), vec![Vec::<String>::new()]);
    assert_eq!(generation_flags(&fake, "affected_scope.py --apply-to"), vec![Vec::<String>::new()]);
    let versions = record_versions(&fake);
    assert!(!versions.is_empty() && versions.iter().all(|version| *version == 1), "{versions:?}");
    assert_eq!(fake.inbox_attempts, 1);
}

#[test]
fn an_enabling_pin_routes_plan_generation_11_and_stages_version_2_records() {
    let mut fake = bucket_fake(&MemoryStore::with_state("r2"));
    fake.pin = capable_pin();
    let (outcome, fake) = push(fake, "strict", None, &feature(HEAD));
    assert_eq!(outcome.exit_code, 0, "{:#?}", outcome.diagnostics);
    assert!(advised(&fake, "Evidence generations: active (enabled)"), "{:#?}", fake.emitted);
    let eleven = vec![vec!["--plan-generation".to_owned(), "11".to_owned()]];
    assert_eq!(generation_flags(&fake, "affected_scope.py --event"), eleven);
    assert_eq!(generation_flags(&fake, "affected_scope.py --apply-to"), eleven);
    let versions = record_versions(&fake);
    assert!(!versions.is_empty() && versions.iter().all(|version| *version == 2), "{versions:?}");
    assert_eq!(fake.inbox_attempts, 1);
    assert!(matches!(outcome.validation, Some(Validation::Published { .. })), "{:?}", outcome.validation);
}

#[rstest]
#[case::runtime_not_capable(capable_pin(), Capabilities::default(), "refused (runtime-not-capable)", 0)]
#[case::runtime_not_capable_failing_gates(capable_pin(), Capabilities::default(), "refused (runtime-not-capable)", 3)]
#[case::pin_invalid(PinReading::Invalid("truncated".to_owned()), Capabilities::runtime(), "refused (pin-invalid)", 0)]
fn a_refusal_verifies_and_writes_nothing_and_leaves_the_gates_status_alone(
    #[case] pin: PinReading,
    #[case] runtime: Capabilities,
    #[case] announced: &str,
    #[case] code: i32,
) {
    let store = MemoryStore::with_state("r2");
    let mut fake = bucket_fake(&store);
    fake.pin = pin;
    fake.runtime = runtime;
    fake.gates.code = code;
    let (outcome, fake) = push(fake, "strict", None, &feature(HEAD));
    assert_eq!(outcome.exit_code, if code == 0 { 0 } else { 3 }, "{:#?}", outcome.diagnostics);
    if code != 0 {
        assert_eq!(blocked(&outcome), &BlockReason::GateFailed { exit_code: 3 });
    }
    assert!(advised(&fake, &format!("Evidence generations: {announced}")), "{:#?}", fake.emitted);
    assert!(advised(&fake, "Evidence reuse and publication are refused"), "{:#?}", fake.emitted);
    // No credit: nothing was read to verify, and the overlay saw empty projections.
    assert!(store.gets().is_empty(), "{:?}", store.gets());
    assert!(fake.python_args("local_evidence.py verify").is_empty());
    assert_eq!(applied(&fake, "--accepted-cells"), serde_json::json!([]));
    assert_eq!(applied(&fake, "--evidence-rejections"), serde_json::json!([]));
    assert_eq!(generation_flags(&fake, "affected_scope.py --event"), vec![Vec::<String>::new()]);
    // No writes: nothing staged, submitted, or published.
    assert_eq!(gate_variable(&fake, "BISCUIT_CI_STAGE_PUBLIC_PROOF"), None);
    assert_eq!(outcome.validation, Some(Validation::Withheld(WithholdReason::ActivationRefused)));
    assert!(pending_bundles(&fake).is_empty());
    assert_eq!(fake.inbox_attempts, 0);
    assert!(store.writes().is_empty());
    assert!(fake.python_args("observation_notes.py publish-receipt").is_empty());
}

#[test]
fn a_rollback_to_paused_after_activation_is_legacy_and_keeps_the_paused_behavior() {
    let store = MemoryStore::with_state("paused");
    let mut fake = bucket_fake(&store);
    fake.pin = capable_pin();
    let (outcome, fake) = push(fake, "strict", None, &feature(HEAD));
    assert_eq!(outcome.exit_code, 0, "{:#?}", outcome.diagnostics);
    assert!(advised(&fake, "Evidence generations: legacy (authority-paused)"), "{:#?}", fake.emitted);
    assert!(advised(&fake, "Evidence reuse and publication are paused"), "{:#?}", fake.emitted);
    assert_eq!(generation_flags(&fake, "affected_scope.py --event"), vec![Vec::<String>::new()]);
    assert_eq!(applied(&fake, "--accepted-cells"), serde_json::json!([]));
    assert!(matches!(outcome.validation, Some(Validation::Paused { .. })), "{:?}", outcome.validation);
    let versions = record_versions(&fake);
    assert!(!versions.is_empty() && versions.iter().all(|version| *version == 1), "{versions:?}");
    assert_eq!(fake.inbox_attempts, 0);
    assert!(store.writes().is_empty());
}

#[test]
fn notes_ignores_an_enabling_pin() {
    let mut fake = Fake::new();
    fake.pin = capable_pin();
    let (outcome, fake) = push(fake, "strict", None, &main_push(MAIN_TIP));
    assert_eq!(outcome.exit_code, 0, "{:#?}", outcome.diagnostics);
    assert!(advised(&fake, "Evidence generations: legacy (authority-notes)"), "{:#?}", fake.emitted);
    assert_eq!(generation_flags(&fake, "affected_scope.py --event"), vec![Vec::<String>::new()]);
    assert_eq!(fake.python_args("local_evidence.py verify").len(), 1);
    assert_eq!(fake.python_args("observation_notes.py publish-receipt").len(), 1);
}
