//! Tests of the read-side commands' wiring: arguments, exit codes, and the
//! bytes on stdout and in the files they name. Behavior is proven in the
//! library's `readers` tests.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const STORE_VARIABLES: [&str; 8] = [
    "EVIDENCE_R2_READ_ENDPOINT",
    "EVIDENCE_R2_READ_BUCKET",
    "EVIDENCE_R2_READ_ACCESS_KEY_ID",
    "EVIDENCE_R2_READ_SECRET_ACCESS_KEY",
    "EVIDENCE_R2_ENDPOINT",
    "EVIDENCE_R2_BUCKET",
    "EVIDENCE_R2_ACCESS_KEY_ID",
    "EVIDENCE_R2_SECRET_ACCESS_KEY",
];

/// A repository with two commits, a private HOME, and no store configured.
struct Fixture {
    dir: tempfile::TempDir,
    repo: PathBuf,
    base: String,
    head: String,
}

impl Fixture {
    fn new() -> Self {
        let dir = tempfile::tempdir().expect("tempdir");
        let repo = dir.path().join("repo");
        std::fs::create_dir(&repo).expect("repo dir");
        let mut fixture = Self { dir, repo, base: String::new(), head: String::new() };
        fixture.git(&["init", "-q", "-b", "main"]);
        fixture.git(&["commit", "-q", "--allow-empty", "-m", "base"]);
        fixture.base = fixture.git(&["rev-parse", "HEAD"]);
        fixture.git(&["commit", "-q", "--allow-empty", "-m", "head"]);
        fixture.head = fixture.git(&["rev-parse", "HEAD"]);
        fixture
    }

    fn git(&self, args: &[&str]) -> String {
        let output = Command::new("git")
            .current_dir(&self.repo)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", self.dir.path().join("no-global-config"))
            .args(["-c", "user.name=Fixture", "-c", "user.email=fixture@example.invalid", "-c", "commit.gpgsign=false"])
            .args(args)
            .output()
            .expect("git runs");
        assert!(output.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&output.stderr));
        String::from_utf8(output.stdout).expect("UTF-8").trim().to_owned()
    }

    fn file(&self, name: &str, text: &str) -> String {
        let path = self.dir.path().join(name);
        std::fs::write(&path, text).expect("file");
        path.display().to_string()
    }

    fn path(&self, name: &str) -> PathBuf {
        self.dir.path().join(name)
    }

    fn run(&self, args: &[&str]) -> Output {
        let mut command = Command::new(biscuit_test_harness::bin_exe!("evidence-client"));
        command.env("HTTPS_PROXY", crate::common::offline_proxy())
            .env("https_proxy", crate::common::offline_proxy()).env("NO_PROXY", "").env("no_proxy", "");
        command
            .current_dir(&self.repo)
            .env("HOME", self.dir.path())
            .env("USERPROFILE", self.dir.path())
            .env("BISCUIT_CI_EVIDENCE_DIR", self.dir.path().join("evidence"))
            .env("GITHUB_API_URL", "https://github.invalid")
            .args(args);
        for name in STORE_VARIABLES {
            command.env_remove(name);
        }
        command.output().expect("run evidence-client")
    }

    /// A plan of one `alpha/macos-latest/L1` cell that the receipt checks accept.
    fn plan(&self) -> String {
        let mut plan = serde_json::json!({
            "schema_version": 10, "base": self.base, "head": self.head,
            "packages": [{"package": "alpha"}], "builds": [],
            "cells": [{"package": "alpha", "environment": "macos-latest", "gate": "L1", "reusable": true}],
        });
        for name in [
            "change_class", "change_inventory", "full_scope", "full_scope_gates", "areas",
            "source_packages", "reverse_dependencies", "environments", "accepted_evidence", "skip_policy",
            "policy_gaps", "prohibited_cells", "job_estimate", "preflight_os", "preflight_reason", "flags",
        ] {
            plan[name] = serde_json::Value::Null;
        }
        plan.to_string()
    }
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[test]
fn verify_refuses_invalid_input_with_exit_2_before_reading_the_authority() {
    let fixture = Fixture::new();
    let plan = fixture.file("plan.json", &fixture.plan());
    let base = fixture.base.clone();
    for (label, args) in [
        ("short head", vec!["verify", "--plan", &plan, "--base", &base, "--head", "abc"]),
        ("unreadable plan", vec!["verify", "--plan", "absent.json", "--base", &base, "--head", &fixture.head]),
        ("bare branch", vec!["verify", "--plan", &plan, "--base", &base, "--head", &fixture.head, "--branch", "main"]),
        (
            "both scopes",
            vec!["verify", "--plan", &plan, "--base", &base, "--head", &fixture.head, "--branch", "refs/heads/x", "--pull-request", "3"],
        ),
    ] {
        let output = fixture.run(&[args.as_slice(), &["--output", "json"]].concat());
        assert_eq!(output.status.code(), Some(2), "{label}: {}", stderr(&output));
        assert!(output.stdout.is_empty(), "{label}");
    }
}

#[test]
fn verify_with_unavailable_authority_exits_7_and_writes_no_rejections() {
    let fixture = Fixture::new();
    let plan = fixture.file("plan.json", &fixture.plan());
    let rejections = fixture.path("rejected.json");
    let output = fixture.run(&[
        "verify", "--cells", "--plan", &plan, "--base", &fixture.base, "--head", &fixture.head, "--rejections",
        &rejections.display().to_string(), "--output", "json",
    ]);
    assert_eq!(output.status.code(), Some(7), "{}", stderr(&output));
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).expect("one JSON value");
    assert_eq!(value["error"]["exit_code"], 7);
    assert!(value["error"]["message"].as_str().is_some_and(|message| message.contains("authority is paused")), "{value}");
    assert!(!rejections.exists());
}

#[test]
fn verify_advisory_needs_a_version_11_plan_before_reading_the_authority() {
    let fixture = Fixture::new();
    let advisory = fixture.path("advisory.json");
    let target = advisory.display().to_string();
    let plan = fixture.file("plan.json", &fixture.plan());
    let output = fixture.run(&[
        "verify", "--plan", &plan, "--base", &fixture.base, "--head", &fixture.head, "--advisory", &target, "--output", "json",
    ]);
    assert_eq!(output.status.code(), Some(2), "{}", stderr(&output));
    assert!(!advisory.exists());

    let mut reporting: serde_json::Value = serde_json::from_str(include_str!(
        "../../../../scripts/ci/fixtures/resolved-plan/plan-v11-reporting.json"
    ))
    .expect("JSON");
    reporting["base"] = fixture.base.clone().into();
    reporting["head"] = fixture.head.clone().into();
    let plan = fixture.file("plan.json", &reporting.to_string());
    let output = fixture.run(&[
        "verify", "--plan", &plan, "--base", &fixture.base, "--head", &fixture.head, "--advisory", &target, "--output", "json",
    ]);
    assert_eq!(output.status.code(), Some(7), "the control passes input validation: {}", stderr(&output));
    assert!(!advisory.exists(), "no evaluation, no advisory");
}

#[test]
fn inputs_prints_each_cells_keys_without_storage() {
    let fixture = Fixture::new();
    let plan = fixture.file("plan.json", &fixture.plan());
    let tree = fixture.git(&["rev-parse", "HEAD^{tree}"]);
    let output = fixture.run(&["inputs", "--plan", &plan, "--head", &fixture.head, "--output", "json"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).expect("one JSON value");
    assert_eq!(value["tree"], tree.as_str());
    assert_eq!(value["cells"][0]["gate"], "L1");
    assert_eq!(value["cells"][0]["inputs"], serde_json::json!([format!("tree-{tree}")]));

    let output = fixture.run(&["inputs", "--plan", &plan, "--head", &fixture.head, "--cell", "alpha/L1"]);
    assert_eq!(output.status.code(), Some(2), "{}", stderr(&output));
    let output = fixture.run(&["inputs", "--plan", &plan, "--head", &fixture.head, "--cell", "beta/macos-latest/L1"]);
    assert_eq!(output.status.code(), Some(2), "{}", stderr(&output));
}

#[test]
fn a_version_11_plan_is_read_and_a_mislabeled_one_refused_at_its_location() {
    let fixture = Fixture::new();
    let mut reporting: serde_json::Value = serde_json::from_str(include_str!(
        "../../../../scripts/ci/fixtures/resolved-plan/plan-v11-reporting.json"
    ))
    .expect("JSON");
    let plan = fixture.file("plan.json", &reporting.to_string());
    let output = fixture.run(&["inputs", "--plan", &plan, "--head", &fixture.head, "--output", "json"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));

    reporting.as_object_mut().unwrap().remove("fresh_output_guards");
    let plan = fixture.file("plan.json", &reporting.to_string());
    let output = fixture.run(&["inputs", "--plan", &plan, "--head", &fixture.head, "--output", "json"]);
    assert_eq!(output.status.code(), Some(2), "{}", stderr(&output));
    assert!(output.stdout.is_empty());
    assert!(stderr(&output).contains(&format!("{plan}: /fresh_output_guards: invalid-plan: ")), "{}", stderr(&output));
}

/// The scope-note commands were retired with the note transport; their
/// names are now usage errors that write nothing.
#[test]
fn the_retired_scope_commands_are_usage_errors() {
    let fixture = Fixture::new();
    for command in ["scope-record", "scope-verify"] {
        let output = fixture.run(&[command, "--base", &fixture.base, "--head", &fixture.head]);
        assert_eq!(output.status.code(), Some(2), "{command}: {}", stderr(&output));
        assert!(output.stdout.is_empty(), "{command}");
        assert!(stderr(&output).contains(&format!("unrecognized subcommand '{command}'")), "{}", stderr(&output));
    }
}

fn manifest(root: &Path, sha: &str, line: &str) {
    let directory = root.join(sha).join("macos-latest");
    std::fs::create_dir_all(&directory).expect("directory");
    std::fs::write(directory.join("manifest.jsonl"), format!("{line}\n")).expect("manifest");
}

#[test]
fn inspect_prints_the_python_json_document_or_a_listing() {
    let fixture = Fixture::new();
    let empty = fixture.run(&["inspect"]);
    assert_eq!(empty.status.code(), Some(0), "{}", stderr(&empty));
    assert!(String::from_utf8_lossy(&empty.stdout).contains("No evidence recorded."));

    let root = fixture.path("evidence");
    manifest(&root, &fixture.head, r#"{"exit_code": 0, "duration_s": 5, "report_present": true}"#);
    let listed = fixture.run(&["inspect", "--json", "--limit", "1"]);
    assert_eq!(listed.status.code(), Some(0), "{}", stderr(&listed));
    let text = String::from_utf8(listed.stdout).expect("UTF-8");
    assert!(text.starts_with("{\n  \"root\": ") && text.ends_with("}\n"), "{text}");
    let value: serde_json::Value = serde_json::from_str(&text).expect("JSON");
    assert_eq!(value["runs"][0]["sha"], fixture.head.as_str());
    assert_eq!(value["runs"][0]["subject"], "head");
    assert_eq!(value["runs"][0]["result"], "pass");
    assert_eq!(value["pending"], serde_json::json!([]));

    let human = fixture.run(&["inspect", "--output", "plain"]);
    assert_eq!(human.status.code(), Some(0), "{}", stderr(&human));
    assert!(String::from_utf8_lossy(&human.stdout).contains(&fixture.head[..10]));
}
