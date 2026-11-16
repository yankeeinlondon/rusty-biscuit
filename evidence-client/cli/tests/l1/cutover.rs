//! `operator cutover`'s wiring: with no storage configured the authority is
//! `notes` without any request, and a partial configuration is refused
//! before anything runs. The stored states are proven in the library's
//! `cutover` tests.

use std::process::Command;

const READER: [&str; 4] = [
    "EVIDENCE_R2_READ_ENDPOINT",
    "EVIDENCE_R2_READ_BUCKET",
    "EVIDENCE_R2_READ_ACCESS_KEY_ID",
    "EVIDENCE_R2_READ_SECRET_ACCESS_KEY",
];
const WRITER: [&str; 4] =
    ["EVIDENCE_R2_ENDPOINT", "EVIDENCE_R2_BUCKET", "EVIDENCE_R2_ACCESS_KEY_ID", "EVIDENCE_R2_SECRET_ACCESS_KEY"];

fn cutover(home: &std::path::Path) -> Command {
    let mut command = Command::new(biscuit_test_harness::bin_exe!("evidence-client"));
    command.args(["operator", "cutover", "--output", "json"]).env("HOME", home).env("USERPROFILE", home);
    for name in READER.iter().chain(WRITER.iter()) {
        command.env_remove(name);
    }
    command
}

#[test]
fn an_unconfigured_host_reads_the_notes_authority() {
    let home = tempfile::tempdir().expect("home");
    let output = cutover(home.path()).output().expect("run");
    assert_eq!(output.status.code(), Some(0), "{}", String::from_utf8_lossy(&output.stderr));
    let reading: serde_json::Value = serde_json::from_slice(&output.stdout).expect("one JSON value");
    assert_eq!(reading["kind"], "cutover_reading");
    assert_eq!(reading["authority"], "notes");
    assert_eq!(reading["source"], "unconfigured");
    assert!(reading["state"].is_null());
}

#[test]
fn a_partial_configuration_is_refused_with_exit_2_and_empty_stdout() {
    let home = tempfile::tempdir().expect("home");
    let output = cutover(home.path()).env("EVIDENCE_R2_ENDPOINT", "https://evidence.invalid").output().expect("run");
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    assert!(String::from_utf8_lossy(&output.stderr).contains("EVIDENCE_R2_"), "{}", String::from_utf8_lossy(&output.stderr));
}
