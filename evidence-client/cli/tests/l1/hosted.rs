//! Tests of `hosted emit` and `hosted ingest`'s wiring: an interrupted gate
//! leaves no artifact, and ingestion is refused before any GitHub request
//! for another repository, a misused flag, or an authority that is not
//! `r2`. The envelope bytes and the run bindings are proven in the
//! library's `hosted` tests.

use crate::producers::{Host, stderr};

#[test]
fn an_interrupted_gate_emits_nothing_and_removes_a_stale_artifact() {
    let host = Host::new();
    let fixture = biscuit_test_harness::manifest_dir!().join("../tests/fixtures/hosted/emit/pass");
    let out = host.path("observation.json");
    std::fs::write(&out, "stale").expect("stale artifact");
    let output = host.run(&[
        "hosted",
        "emit",
        "--plan",
        &fixture.join("plan.json").display().to_string(),
        "--cell",
        "alpha-core/ubuntu-latest/L1",
        "--stage",
        &fixture.join("stage").display().to_string(),
        "--gate-outcome",
        "cancelled",
        "--run-id",
        "777",
        "--attempt",
        "2",
        "--workflow",
        "yankeeinlondon/rusty-biscuit/.github/workflows/ci.yml@refs/pull/9/merge",
        "--out",
        &out.display().to_string(),
        "--repo",
        &host.repo().display().to_string(),
    ]);
    assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
    assert!(
        stderr(&output).contains(
            "hosted emit: no observation for alpha-core/ubuntu-latest/L1: the gate step of alpha-core/ubuntu-latest/L1 ended cancelled"
        ),
        "{}",
        stderr(&output)
    );
    assert!(!out.exists());
    assert!(output.stdout.is_empty(), "no ::warning outside GitHub Actions");
}

#[test]
fn ingest_is_refused_for_another_repository_or_an_attempt_without_a_run() {
    let host = Host::new();
    let other = host.run(&["hosted", "ingest", "--repository", "someone/else", "--run-id", "1"]);
    assert_eq!(other.status.code(), Some(2));
    assert!(stderr(&other).contains("must be yankeeinlondon/rusty-biscuit, not 'someone/else'"), "{}", stderr(&other));
    assert!(other.stdout.is_empty());

    let unscoped = host.run(&["hosted", "ingest", "--repository", "yankeeinlondon/rusty-biscuit", "--attempt", "2", "--recent", "3"]);
    assert_eq!(unscoped.status.code(), Some(2), "{}", stderr(&unscoped));
}

#[test]
fn ingest_on_an_unconfigured_host_is_refused_by_the_notes_authority() {
    let host = Host::new();
    let output = host.run(&[
        "hosted",
        "ingest",
        "--repository",
        "yankeeinlondon/rusty-biscuit",
        "--run-id",
        "1",
        "--repo",
        &host.repo().display().to_string(),
    ]);
    assert_eq!(output.status.code(), Some(7), "{}", stderr(&output));
    assert!(stderr(&output).contains("hosted ingest refused: the evidence authority is notes"), "{}", stderr(&output));
    assert!(output.stdout.is_empty());
}
