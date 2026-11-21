//! Tests of `hosted emit`, `hosted command-proof`, and `hosted ingest`'s
//! wiring: an interrupted gate leaves no artifact, a capture's proof is
//! asked for explicitly, and ingestion is refused before any GitHub request
//! for another repository, a misused flag, or an authority that is not
//! `r2`. The envelope bytes, proofs, and run bindings are proven in the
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
fn ingest_on_an_unconfigured_host_requires_the_writer_credential() {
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
    assert_eq!(output.status.code(), Some(2), "{}", stderr(&output));
    assert!(stderr(&output).contains("hosted ingest: invalid input: a protected write requires"), "{}", stderr(&output));
    assert!(output.stdout.is_empty());
}

fn emit_args<'a>(fixture: &'a str, out: &'a str, repo: &'a str) -> Vec<&'a str> {
    vec![
        "hosted", "emit", "--plan", fixture, "--cell", "alpha-core/ubuntu-latest/L1", "--stage", fixture,
        "--gate-outcome", "success", "--run-id", "777", "--attempt", "2", "--workflow",
        "yankeeinlondon/rusty-biscuit/.github/workflows/ci.yml@refs/pull/9/merge", "--out", out, "--repo", repo,
    ]
}

#[test]
fn a_capture_is_carried_only_by_an_explicit_version_2_envelope() {
    let host = Host::new();
    let (out, repo) = (host.path("observation.json").display().to_string(), host.repo().display().to_string());
    let fixture = biscuit_test_harness::manifest_dir!().join("../tests/fixtures/hosted/emit/pass").display().to_string();
    let capture = ["--capture-staging", "/tmp/staging", "--capture-session", "s", "--rust", "r", "--target", "t", "--profile", "p", "--linker", "l"];

    let mut version_1 = emit_args(&fixture, &out, &repo);
    version_1.extend(capture);
    let refused = host.run(&version_1);
    assert_eq!(refused.status.code(), Some(1), "{}", stderr(&refused));
    assert!(stderr(&refused).contains("travels only in --envelope-version 2"), "{}", stderr(&refused));

    let mut partial = emit_args(&fixture, &out, &repo);
    partial.extend(["--envelope-version", "2", "--capture-staging", "/tmp/staging"]);
    assert_eq!(host.run(&partial).status.code(), Some(2), "a capture needs its session and facts");

    let mut unknown = emit_args(&fixture, &out, &repo);
    unknown.extend(["--envelope-version", "3"]);
    assert_eq!(host.run(&unknown).status.code(), Some(2));
}

#[test]
fn a_command_proof_without_a_capture_writes_nothing() {
    let host = Host::new();
    let out = host.path("attempt-proof.json");
    std::fs::write(&out, "stale").expect("stale proof");
    let status = host.path("status.json");
    std::fs::write(&status, r#"{"package":"alpha","job":"lint","environment":"ubuntu-latest","result":"success"}"#).expect("status");
    let output = host.run(&[
        "hosted", "command-proof", "--plan", &status.display().to_string(), "--cell", "alpha/ubuntu-latest/lint",
        "--status", &status.display().to_string(), "--command-argv", r#"["just","_lint","alpha"]"#,
        "--run-id", "777", "--attempt", "1", "--workflow", "yankeeinlondon/rusty-biscuit/.github/workflows/ci.yml@refs/heads/main",
        "--out", &out.display().to_string(), "--repo", &host.repo().display().to_string(),
    ]);
    assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
    assert!(stderr(&output).contains("needs --capture-staging and --capture-session"), "{}", stderr(&output));
    assert!(!out.exists(), "a refused proof removes a stale one");
}
