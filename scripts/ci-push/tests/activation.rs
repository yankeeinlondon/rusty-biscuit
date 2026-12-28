//! The activation a push reads with its authority from one canonical main
//! commit: which plan generation the planner and the overlay are handed,
//! which cell-record generation a captured run stages, and what a refusal
//! withholds. Only main's pin can enable the attempt-proof generations; the
//! runtime table this build compiled can only refuse them.

use evidence_client::activation::{Capabilities, PinReading};
use rstest::rstest;

use super::bucket::{MemoryStore, advised, bucket_fake, pending_bundles};
use super::capture::{staged_records, stored};
use super::orchestration::{Call, Fake, HEAD, MAIN_TIP, blocked, feature, main_push, push};
use crate::ci_push::{BlockReason, Validation};

/// A pin that advertises every generation this build does.
fn capable_pin() -> PinReading {
    PinReading::Read(Capabilities::runtime())
}

/// The generation each planner request asked for (`None`: the default).
fn requested_generations(fake: &Fake) -> Vec<Option<u32>> {
    fake.selections().iter().map(|(_, request)| request.plan_generation).collect()
}

/// The generation of the reviewed plan the overlay produced.
fn reviewed_generation(fake: &Fake) -> u64 {
    fake.reviewed_field("schema_version").as_u64().unwrap()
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
    assert_eq!(requested_generations(&fake), [None]);
    assert_eq!(reviewed_generation(&fake), 14);
    let versions = record_versions(&fake);
    assert!(!versions.is_empty() && versions.iter().all(|version| *version == 1), "{versions:?}");
    assert!(stored(&fake));
}

#[test]
fn an_enabling_pin_routes_the_reporting_generation_and_stages_version_2_records() {
    let mut fake = bucket_fake(&MemoryStore::with_state("r2"));
    fake.pin = capable_pin();
    let (outcome, fake) = push(fake, "strict", None, &feature(HEAD));
    assert_eq!(outcome.exit_code, 0, "{:#?}", outcome.diagnostics);
    assert!(advised(&fake, "Evidence generations: active (enabled)"), "{:#?}", fake.emitted);
    assert_eq!(requested_generations(&fake), [Some(15)]);
    assert_eq!(reviewed_generation(&fake), 15);
    let versions = record_versions(&fake);
    assert!(!versions.is_empty() && versions.iter().all(|version| *version == 2), "{versions:?}");
    assert!(stored(&fake));
    assert!(matches!(outcome.validation, Some(Validation::Published { .. })), "{:?}", outcome.validation);
}

/// A client main may have moved past can store no list, so the push stops
/// before anything is planned or run.
#[rstest]
#[case::runtime_not_capable(capable_pin(), Capabilities::default(), "refused (runtime-not-capable)")]
#[case::pin_invalid(PinReading::Invalid("truncated".to_owned()), Capabilities::runtime(), "refused (pin-invalid)")]
fn a_refusal_blocks_the_push_before_it_plans(#[case] pin: PinReading, #[case] runtime: Capabilities, #[case] announced: &str) {
    let store = MemoryStore::with_state("r2");
    let mut fake = bucket_fake(&store);
    fake.pin = pin;
    fake.runtime = runtime;
    let (outcome, fake) = push(fake, "warn", None, &feature(HEAD));
    assert_eq!(outcome.exit_code, 1, "{:#?}", outcome.diagnostics);
    assert!(advised(&fake, &format!("Evidence generations: {announced}")), "{:#?}", fake.emitted);
    let BlockReason::NotStored { problem } = blocked(&outcome) else { panic!("{:#?}", outcome.diagnostics) };
    assert!(problem.contains("update the branch from main"), "{problem}");
    assert!(fake.selections().is_empty() && fake.gate_calls().is_empty());
    assert!(store.reads().is_empty() && store.writes().is_empty());
}

/// The same refusal on a push to another repository, which has no list: the
/// gates run and record nothing.
#[test]
fn a_refusal_on_another_repositorys_push_reuses_and_records_nothing() {
    let store = MemoryStore::with_state("r2");
    let mut fake = bucket_fake(&store);
    fake.url = Some(super::orchestration::ELSEWHERE.to_owned());
    fake.pin = capable_pin();
    fake.runtime = Capabilities::default();
    let (outcome, fake) = push(fake, "strict", None, &feature(HEAD));
    assert_eq!(outcome.exit_code, 0, "{:#?}", outcome.diagnostics);
    assert!(advised(&fake, "Evidence reuse and publication are refused"), "{:#?}", fake.emitted);
    assert_eq!(requested_generations(&fake), [None]);
    assert_eq!(fake.reviewed_field("accepted_evidence"), serde_json::json!([]));
    assert_eq!(gate_variable(&fake, "BISCUIT_CI_STAGE_PUBLIC_PROOF"), None);
    assert!(matches!(outcome.validation, Some(Validation::Withheld(_))), "{:?}", outcome.validation);
    assert!(pending_bundles(&fake).is_empty());
    assert!(store.reads().is_empty() && store.writes().is_empty());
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
    assert_eq!(requested_generations(&fake), [None]);
    assert_eq!(fake.reviewed_field("accepted_evidence"), serde_json::json!([]));
    assert!(matches!(outcome.validation, Some(Validation::Paused { .. })), "{:?}", outcome.validation);
    let versions = record_versions(&fake);
    assert!(!versions.is_empty() && versions.iter().all(|version| *version == 1), "{versions:?}");
    assert!(store.writes().is_empty());
}

#[test]
fn notes_ignores_an_enabling_pin() {
    let mut fake = Fake::new();
    fake.pin = capable_pin();
    let (outcome, fake) = push(fake, "strict", None, &main_push(MAIN_TIP));
    assert_eq!(outcome.exit_code, 0, "{:#?}", outcome.diagnostics);
    assert!(advised(&fake, "Evidence generations: legacy (authority-notes)"), "{:#?}", fake.emitted);
    assert_eq!(requested_generations(&fake), [None]);
    assert_eq!(fake.python_args("local_evidence.py verify").len(), 1);
    assert_eq!(fake.python_args("observation_notes.py publish-receipt").len(), 1);
}
