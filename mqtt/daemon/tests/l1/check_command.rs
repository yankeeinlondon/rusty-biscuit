use std::fs;
use std::path::Path;
use std::process::{Command, Output};

use tempfile::TempDir;

const CONFIG: &str = r#"version = 1
data_dir = "data"
runtime_dir = "run"

[[profiles]]
id = "venice"
url = "mqtts://127.0.0.1:1"
protocol = "3.1.1"
client_id = "rb-venice-history"
username = "historian"
password_file = "venice-password"
subscriptions = [{ filter = "zigbee2mqtt/#", qos = 1 }]
"#;

fn mqttd(cwd: &Path, args: &[&str]) -> Output {
    let program = biscuit_test_harness::bin_exe!("mqttd");
    Command::new(program).args(args).current_dir(cwd).output().expect("run mqttd")
}

fn workspace(config: &str) -> TempDir {
    let directory = tempfile::tempdir().expect("temp dir");
    fs::write(directory.path().join("config.toml"), config).unwrap();
    fs::write(directory.path().join("venice-password"), "hunter2\n").unwrap();
    directory
}

/// Run `check` and return its exit code and standard error, having confirmed
/// that it wrote nothing to standard output or to the workspace.
fn check(directory: &TempDir) -> (Option<i32>, String) {
    let listing = || {
        let entries = fs::read_dir(directory.path()).unwrap();
        let mut names: Vec<_> = entries.map(|entry| entry.unwrap().file_name()).collect();
        names.sort();
        names
    };
    let before = listing();
    let output = mqttd(directory.path(), &["check", "--config", "config.toml"]);
    assert_eq!(listing(), before, "check must create nothing");
    assert!(output.stdout.is_empty());
    (output.status.code(), String::from_utf8(output.stderr).unwrap())
}

/// The broker address refuses connections, so success also shows that `check`
/// did not need one.
#[test]
fn a_valid_configuration_passes_without_connecting_or_creating_anything() {
    let (code, stderr) = check(&workspace(CONFIG));
    assert_eq!(code, Some(0), "{stderr}");
}

#[test]
fn an_invalid_value_is_reported_at_its_location() {
    let (code, stderr) = check(&workspace(&CONFIG.replace("qos = 1", "qos = 2")));
    assert_eq!(code, Some(1));
    for expected in ["config.toml:12:", "profiles[0].subscriptions[0].qos", "mqtt.config.invalid"] {
        assert!(stderr.contains(expected), "{expected:?} missing from {stderr}");
    }
}

#[test]
fn a_duplicate_key_is_reported_at_its_location() {
    let (code, stderr) = check(&workspace(&CONFIG.replace("version = 1\n", "version = 1\nversion = 1\n")));
    assert_eq!(code, Some(1));
    assert!(stderr.contains("config.toml:2:1: version"), "{stderr}");
}

#[test]
fn a_missing_password_file_is_reported_by_key_and_not_by_path() {
    let directory = workspace(CONFIG);
    fs::remove_file(directory.path().join("venice-password")).unwrap();
    let (code, stderr) = check(&directory);
    assert_eq!(code, Some(1));
    assert!(stderr.contains("profiles[0].password_file"), "{stderr}");
    assert!(!stderr.contains("venice-password"), "{stderr}");
}

#[test]
fn unusable_arguments_exit_with_2() {
    let directory = tempfile::tempdir().unwrap();
    for args in [&[][..], &["check"], &["run-away"]] {
        assert_eq!(mqttd(directory.path(), args).status.code(), Some(2), "{args:?}");
    }
}
