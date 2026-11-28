//! Tests of `hosted emit`, `hosted command-proof`, `hosted ingest`, and
//! `hosted source-receipt`'s wiring: an interrupted gate leaves no
//! artifact, a capture's proof is asked for explicitly, ingestion is refused
//! before any GitHub request for another repository, a misused flag, or an
//! authority that is not `r2` (and still writes a requested run-record
//! receipt), and a source receipt validates its inputs before any request. The envelope bytes, proofs, and run bindings are proven in the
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
    assert_eq!(host.run(&partial).status.code(), Some(2), "a capture needs its session");

    let mut partial_rust = emit_args(&fixture, &out, &repo);
    partial_rust.extend(["--envelope-version", "2"]);
    partial_rust.extend(&capture[..6]);
    assert_eq!(host.run(&partial_rust).status.code(), Some(2), "the Rust facts travel together");

    // A Bash-only row's capture carries no Rust facts; it parses, and fails
    // only on the staging directory this fixture never created.
    let mut bash_only = emit_args(&fixture, &out, &repo);
    bash_only.extend(["--envelope-version", "2", "--capture-staging", "/tmp/staging", "--capture-session", "s", "--tool", "jq=1.7.1"]);
    let parsed = host.run(&bash_only);
    assert_ne!(parsed.status.code(), Some(2), "{}", stderr(&parsed));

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

#[test]
fn a_source_receipt_out_is_exact_attempt_only_and_written_even_when_ingestion_cannot_start() {
    let host = Host::new();
    let receipt = host.path("receipt.json");
    let out = receipt.display().to_string();
    let base = ["hosted", "ingest", "--repository", "yankeeinlondon/rusty-biscuit", "--source-receipt-out", &out];
    for misuse in [&["--recent", "3"][..], &["--run-id", "900"][..]] {
        let output = host.run(&[&base[..], misuse].concat());
        assert_eq!(output.status.code(), Some(2), "{misuse:?}: {}", stderr(&output));
        assert!(!receipt.exists(), "{misuse:?}: a misused flag writes nothing");
    }

    // No writer credential: nothing is ingested, and the receipt says why.
    let repo = host.repo().display().to_string();
    let output = host.run(&[&base[..], &["--run-id", "900", "--attempt", "2", "--repo", &repo]].concat());
    assert_eq!(output.status.code(), Some(2), "{}", stderr(&output));
    let written: serde_json::Value = serde_json::from_slice(&std::fs::read(&receipt).expect("the receipt")).expect("JSON");
    assert_eq!(written["kind"], "ci_run_record_receipt");
    assert_eq!((written["run_id"].as_u64(), written["attempt"].as_u64()), (Some(900), Some(2)));
    assert_eq!(written["state"], "refused");
    assert!(written["reasons"][0].as_str().is_some_and(|reason| reason.contains("a protected write requires")), "{written}");
}

fn source_receipt_args<'a>(out: &'a str, extra: &[&'a str]) -> Vec<&'a str> {
    let mut args = vec![
        "hosted", "source-receipt", "--repository", "yankeeinlondon/rusty-biscuit", "--source-run-id", "900",
        "--source-attempt", "2", "--ingestion-run-id", "5000", "--ingestion-attempt", "1", "--ingestion-event",
        "workflow_run", "--ingest-outcome", "failure", "--certify-outcome", "skipped", "--out", out,
    ];
    args.extend_from_slice(extra);
    args
}

#[test]
fn source_receipt_validates_its_inputs_before_reading_github_and_writes_nothing_on_failure() {
    let host = Host::new();
    let out = host.path("source.json");
    let out_text = out.display().to_string();

    // Control: valid inputs reach GitHub, which is unreachable here.
    let output = host.run(&source_receipt_args(&out_text, &[]));
    assert_eq!(output.status.code(), Some(5), "{}", stderr(&output));
    assert!(stderr(&output).contains("hosted source-receipt: cannot read run 900"), "{}", stderr(&output));
    assert!(!out.exists());

    // A malformed run-record receipt is refused, located, before any request.
    let receipt = host.path("receipt.json");
    std::fs::write(&receipt, r#"{"kind":"ci_run_record_receipt","schema_version":1,"repository_id":1131837348}"#).expect("receipt");
    std::fs::write(&out, "stale").expect("stale");
    let receipt_text = receipt.display().to_string();
    let output = host.run(&source_receipt_args(&out_text, &["--receipt", &receipt_text]));
    assert_eq!(output.status.code(), Some(2), "{}", stderr(&output));
    assert!(stderr(&output).contains(&format!("invalid input: {receipt_text}: the run-record receipt:")), "{}", stderr(&output));
    assert!(stderr(&output).contains("/run_id"), "located: {}", stderr(&output));
    assert!(!out.exists(), "nothing is written, and a stale file is removed");

    let unknown: Vec<&str> = source_receipt_args(&out_text, &[]).into_iter().map(|arg| if arg == "failure" { "neutral" } else { arg }).collect();
    let output = host.run(&unknown);
    assert_eq!(output.status.code(), Some(2), "{}", stderr(&output));
    assert!(!out.exists());
}
