use std::process::Command;

#[test]
fn hosted_empty_secrets_do_not_select_authority() {
    assert_unavailable_with_endpoint("");
}

#[test]
fn hosted_partial_secrets_do_not_select_authority() {
    assert_unavailable_with_endpoint("https://evidence.invalid");
}

fn assert_unavailable_with_endpoint(endpoint: &str) {
    let home = tempfile::tempdir().unwrap();
    let mut command = Command::new(biscuit_test_harness::bin_exe!("evidence-client"));
    command.args(["operator", "cutover", "--output", "json"])
        .env("HOME", home.path()).env("USERPROFILE", home.path())
        .env("GITHUB_ACTIONS", "true").env("GITHUB_TOKEN", "")
        .env("HTTPS_PROXY", crate::common::offline_proxy()).env("https_proxy", crate::common::offline_proxy())
        .env("NO_PROXY", "").env("no_proxy", "");
    for name in evidence_client::config::WRITER_VARIABLES.into_iter().chain(evidence_client::config::READER_VARIABLES) {
        command.env(name, "");
    }
    let output = command.env("EVIDENCE_R2_ENDPOINT", endpoint).output().unwrap();
    assert_eq!(output.status.code(), Some(0), "{}", String::from_utf8_lossy(&output.stderr));
    let reading: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(reading["schema_version"], 1);
    assert_eq!(reading["repository_id"], 1131837348);
    assert_eq!(reading["authority"], "paused");
    assert_eq!(reading["source"], "unavailable");
    assert!(reading.get("commit").is_none());
}
