//! `evidence-client activation` prints the library's decision for this
//! binary; the rule itself is tested in the library's `activation` suite.

use std::process::{Command, Output};

/// The tables plan Rule 15 requires and nothing else, as a pin would carry
/// them.
const MINIMAL_PIN: &str = r#"{"compatibility":{"kind":"compatibility","schema_version":1,"client_version":"0.1.0",
"existing":{"resolved-plan":13},
"introduced":{"cell_record":2,"attempt_proof":1,"inbox_submission":2,"hosted_observation_envelope":2}}}"#;

fn activation(args: &[&str]) -> Output {
    Command::new(biscuit_test_harness::bin_exe!("evidence-client"))
        .arg("activation")
        .args(args)
        .output()
        .expect("run evidence-client")
}

fn decision(output: &Output) -> serde_json::Value {
    assert_eq!(output.status.code(), Some(0), "{}", String::from_utf8_lossy(&output.stderr));
    serde_json::from_slice(&output.stdout).expect("one JSON value on stdout")
}

#[test]
fn an_offline_r2_decision_with_a_capable_pin_is_active() {
    let directory = tempfile::tempdir().unwrap();
    let pin = directory.path().join("evidence-client-pin.json");
    std::fs::write(&pin, MINIMAL_PIN).unwrap();
    let output = activation(&["--authority", "r2", "--pin", pin.to_str().unwrap()]);
    assert_eq!(decision(&output), serde_json::json!({
        "state": "active", "reason": "enabled", "authority": "r2",
        "detail": "canonical main's authority is r2 and its pin advertises the attempt-proof generations",
        "plan_generation": 13, "proof_writes": "attempt-proof", "envelope_version": 2,
        "credit": true, "writes": true,
    }));
}

#[test]
fn an_invalid_pin_file_is_refused_without_naming_its_path() {
    let directory = tempfile::tempdir().unwrap();
    let pin = directory.path().join("evidence-client-pin.json");
    std::fs::write(&pin, r#"{"compatibility":{"existing":[],"introduced":{}}}"#).unwrap();
    let missing = directory.path().join("absent.json");
    for path in [&pin, &missing] {
        let output = activation(&["--authority", "r2", "--pin", path.to_str().unwrap()]);
        let decided = decision(&output);
        assert_eq!((decided["state"].as_str(), decided["reason"].as_str()), (Some("refused"), Some("pin-invalid")));
        assert_eq!((decided["credit"].as_bool(), decided["writes"].as_bool()), (Some(false), Some(false)));
        assert!(!decided["detail"].as_str().unwrap().contains(directory.path().to_str().unwrap()), "{decided}");
    }
}

#[test]
fn a_pin_without_an_authority_is_a_usage_error() {
    let output = activation(&["--pin", "pin.json"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
}

#[test]
fn reading_main_offline_is_a_paused_legacy_decision() {
    let home = tempfile::tempdir().unwrap();
    let output = Command::new(biscuit_test_harness::bin_exe!("evidence-client"))
        .arg("activation")
        .env("HOME", home.path()).env("USERPROFILE", home.path())
        .env("GITHUB_ACTIONS", "true").env("GITHUB_TOKEN", "")
        .env("HTTPS_PROXY", crate::common::offline_proxy()).env("https_proxy", crate::common::offline_proxy())
        .env("NO_PROXY", "").env("no_proxy", "")
        .output()
        .expect("run evidence-client");
    let decided = decision(&output);
    assert_eq!((decided["state"].as_str(), decided["reason"].as_str()), (Some("legacy"), Some("authority-paused")));
    assert_eq!(decided["plan_generation"], 12);
}
