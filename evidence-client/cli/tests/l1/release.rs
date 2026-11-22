//! The release commands' wiring: a request with nothing to release
//! completes without touching the store or GitHub, and invalid inputs are
//! refused before anything runs. Behavior is proven in the library's tests.

use std::path::Path;
use std::process::{Command, Output};

const REQUEST: &str = r#"{"candidates":[],"head":"2222222222222222222222222222222222222222","kind":"release_request","repository_id":1131837348,"schema_version":1}"#;
const PLAN: &str = r#"{"schema_version":10,"cells":[]}"#;

/// `evidence-client` with a writer configuration that is never dialed, a
/// private HOME, and an empty repository.
fn evidence_client(dir: &Path) -> Command {
    let repo = dir.join("repo");
    std::fs::create_dir_all(&repo).expect("repo dir");
    let init = Command::new("git").args(["init", "--quiet"]).current_dir(&repo).output().expect("git init");
    assert!(init.status.success(), "{}", String::from_utf8_lossy(&init.stderr));
    let mut command = Command::new(biscuit_test_harness::bin_exe!("evidence-client"));
    command
        .current_dir(&repo)
        .env("HOME", dir)
        .env("USERPROFILE", dir)
        .env("EVIDENCE_R2_ENDPOINT", "https://evidence.invalid")
        .env("EVIDENCE_R2_BUCKET", "evidence")
        .env("EVIDENCE_R2_ACCESS_KEY_ID", "key")
        .env("EVIDENCE_R2_SECRET_ACCESS_KEY", "secret")
        .env_remove("EVIDENCE_R2_READ_ENDPOINT")
        .env_remove("EVIDENCE_R2_READ_BUCKET")
        .env_remove("EVIDENCE_R2_READ_ACCESS_KEY_ID")
        .env_remove("EVIDENCE_R2_READ_SECRET_ACCESS_KEY")
        .env("GITHUB_API_URL", "https://github.invalid");
    command
}

fn files(dir: &Path, request: &str) -> (String, String) {
    let request_path = dir.join("request.json");
    let plan_path = dir.join("plan.json");
    std::fs::write(&request_path, request).expect("request");
    std::fs::write(&plan_path, PLAN).expect("plan");
    (request_path.display().to_string(), plan_path.display().to_string())
}

fn run(dir: &Path, args: &[&str]) -> Output {
    evidence_client(dir).args(args).output().expect("run evidence-client")
}

#[test]
fn nothing_to_release_completes_as_one_json_value() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (request, plan) = files(dir.path(), REQUEST);

    for command in [&["release", "ready"][..], &["release", "authorize"][..]] {
        let mut args = command.to_vec();
        args.extend(["--request", &request, "--plan", &plan, "--output", "json"]);
        let output = run(dir.path(), &args);
        assert_eq!(output.status.code(), Some(0), "{command:?}: {}", String::from_utf8_lossy(&output.stderr));
        assert!(output.stderr.is_empty(), "{command:?}: {}", String::from_utf8_lossy(&output.stderr));
        let document: serde_json::Value = serde_json::from_slice(&output.stdout).expect("JSON on stdout");
        let (kind, field) = if command[1] == "ready" {
            ("release_readiness", "verdict")
        } else {
            ("release_authorization", "outcome")
        };
        assert_eq!(document["kind"], kind);
        assert_eq!(document[field], "nothing-to-release");
    }
}

#[test]
fn an_invalid_request_is_refused_with_exit_2_and_empty_stdout() {
    let dir = tempfile::tempdir().expect("tempdir");
    let other_repository = REQUEST.replace("1131837348", "42");
    let (request, plan) = files(dir.path(), &other_repository);

    let output = run(dir.path(), &["release", "ready", "--request", &request, "--plan", &plan, "--output", "json"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    assert!(String::from_utf8_lossy(&output.stderr).contains("/repository_id"));

    let missing = dir.path().join("absent.json").display().to_string();
    let output = run(dir.path(), &["plan", "put", &missing]);
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
}

#[test]
fn reconcile_and_distribution_proof_refuse_invalid_input_with_exit_2_and_empty_stdout() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (request, plan) = files(dir.path(), &REQUEST.replace("1131837348", "42"));
    let output = run(dir.path(), &["release", "reconcile", "--request", &request, "--plan", &plan, "--output", "json"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    assert!(String::from_utf8_lossy(&output.stderr).contains("/repository_id"));

    let output = run(dir.path(), &["release", "distribution-proof", "--tag", "", "--output", "json"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());

    // A writer command run with the read-only credential.
    let (request, plan) = files(dir.path(), REQUEST);
    let output = evidence_client(dir.path())
        .env_remove("EVIDENCE_R2_ENDPOINT")
        .env_remove("EVIDENCE_R2_BUCKET")
        .env_remove("EVIDENCE_R2_ACCESS_KEY_ID")
        .env_remove("EVIDENCE_R2_SECRET_ACCESS_KEY")
        .env("EVIDENCE_R2_READ_ENDPOINT", "https://evidence.invalid")
        .env("EVIDENCE_R2_READ_BUCKET", "evidence")
        .env("EVIDENCE_R2_READ_ACCESS_KEY_ID", "key")
        .env("EVIDENCE_R2_READ_SECRET_ACCESS_KEY", "secret")
        .args(["release", "reconcile", "--request", &request, "--plan", &plan, "--output", "json"])
        .output()
        .expect("run");
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    assert!(String::from_utf8_lossy(&output.stderr).contains("writer credential"));
}

#[test]
fn distribution_proof_without_storage_is_invalid_input_not_absence() {
    let dir = tempfile::tempdir().expect("tempdir");
    let output = evidence_client(dir.path())
        .env_remove("EVIDENCE_R2_ENDPOINT")
        .env_remove("EVIDENCE_R2_BUCKET")
        .env_remove("EVIDENCE_R2_ACCESS_KEY_ID")
        .env_remove("EVIDENCE_R2_SECRET_ACCESS_KEY")
        .args(["release", "distribution-proof", "--tag", "alpha-v1.0.0", "--output", "json"])
        .output()
        .expect("run");
    assert_eq!(output.status.code(), Some(2), "{}", String::from_utf8_lossy(&output.stderr));
    assert!(output.stdout.is_empty());
    assert!(String::from_utf8_lossy(&output.stderr).contains("no evidence store is configured"));
}
