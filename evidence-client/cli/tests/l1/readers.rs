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

fn projection() -> String {
    let mut scope = serde_json::json!({"packages": ["alpha"]});
    for name in [
        "areas", "scheduled_areas", "area_rows", "area_slugs", "source_packages", "reverse_dependencies",
        "full_scope", "full_scope_gates", "change_class", "preflight_os", "preflight_reason", "policy",
        "build_owners", "build_slices", "build_artifacts", "build_runners", "job_estimate", "flags",
    ] {
        scope[name] = serde_json::Value::Null;
    }
    scope.to_string()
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
fn a_recorded_scope_receipt_misses_until_noted_then_writes_both_documents() {
    let fixture = Fixture::new();
    let plan_text = fixture.plan();
    let plan = fixture.file("plan.json", &plan_text);
    let scope = fixture.file("scope.json", &projection());
    let (plan_out, scope_out, reason) = (fixture.path("plan-out.json"), fixture.path("scope-out.json"), fixture.path("reason.txt"));
    let verify = || {
        fixture.run(&[
            "scope-verify", "--base", &fixture.base, "--head", &fixture.head, "--event", "push", "--plan-out",
            &plan_out.display().to_string(), "--scope-out", &scope_out.display().to_string(), "--reason-out",
            &reason.display().to_string(),
        ])
    };

    let recorded = fixture.run(&["scope-record", "--plan", &plan, "--scope", &scope, "--base", &fixture.base, "--head", &fixture.head]);
    assert_eq!(recorded.status.code(), Some(0), "{}", stderr(&recorded));
    let receipt = String::from_utf8(recorded.stdout).expect("UTF-8");
    assert!(receipt.ends_with("}\n") && receipt.matches('\n').count() == 1, "one canonical line: {receipt:?}");

    let missed = verify();
    assert_eq!(missed.status.code(), Some(3));
    let why = std::fs::read_to_string(&reason).expect("reason");
    assert!(why.starts_with("scope-missing: no scope receipt on ") && why.ends_with('\n'), "{why:?}");
    assert_eq!(stderr(&missed), format!("scope-verify: {why}"));
    assert!(!plan_out.exists() && !scope_out.exists());

    fixture.git(&["notes", "--ref", "refs/notes/ci-local/scope", "add", "-m", receipt.trim_end(), &fixture.head]);
    let missed = verify();
    assert_eq!(missed.status.code(), Some(3), "the plan carries no event");
    assert!(std::fs::read_to_string(&reason).expect("reason").starts_with("scope-event-mismatch:"));

    let hit = fixture.run(&[
        "scope-verify", "--base", &fixture.base, "--head", &fixture.head, "--plan-out", &plan_out.display().to_string(),
        "--scope-out", &scope_out.display().to_string(),
    ]);
    assert_eq!(hit.status.code(), Some(0), "{}", stderr(&hit));
    assert!(hit.stdout.is_empty());
    let receipt: serde_json::Value = serde_json::from_str(&receipt).expect("JSON");
    let written: serde_json::Value = serde_json::from_slice(&std::fs::read(&plan_out).expect("plan-out")).expect("JSON");
    assert_eq!(written, receipt["plan"]);
    assert!(std::fs::read(&scope_out).expect("scope-out").starts_with(b"{\"area_rows\":null,"));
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

#[test]
fn scope_verify_replays_a_version_11_receipt() {
    let fixture = Fixture::new();
    let mut reporting: serde_json::Value = serde_json::from_str(include_str!(
        "../../../../scripts/ci/fixtures/resolved-plan/plan-v11-reporting.json"
    ))
    .expect("JSON");
    reporting["base"] = fixture.base.clone().into();
    reporting["head"] = fixture.head.clone().into();
    let plan = fixture.file("plan.json", &reporting.to_string());
    let mut projection: serde_json::Value = serde_json::from_str(&projection()).unwrap();
    // The reporting-only package holds no dispatch work, so no projection names it.
    projection["packages"] = serde_json::json!(["alpha", "gamma", "schematic-gen"]);
    let scope = fixture.file("scope.json", &projection.to_string());
    let recorded = fixture.run(&["scope-record", "--plan", &plan, "--scope", &scope, "--base", &fixture.base, "--head", &fixture.head]);
    assert_eq!(recorded.status.code(), Some(0), "{}", stderr(&recorded));
    let receipt = String::from_utf8(recorded.stdout).unwrap();
    fixture.git(&["notes", "--ref", "refs/notes/ci-local/scope", "add", "-m", receipt.trim_end(), &fixture.head]);
    let plan_out = fixture.path("plan-out.json");
    let output = fixture.run(&[
        "scope-verify", "--base", &fixture.base, "--head", &fixture.head, "--event", "pull_request",
        "--plan-out", plan_out.to_str().unwrap(), "--scope-out", fixture.path("scope-out.json").to_str().unwrap(),
    ]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let written: serde_json::Value = serde_json::from_slice(&std::fs::read(&plan_out).unwrap()).unwrap();
    assert_eq!(written["schema_version"], 11);
}

#[test]
fn scope_verify_leaves_an_old_plan_for_the_current_planner_to_recalculate() {
    let fixture = Fixture::new();
    let mut old_plan: serde_json::Value = serde_json::from_str(&fixture.plan()).unwrap();
    old_plan["schema_version"] = serde_json::json!(8);
    old_plan["archive_guard"] = serde_json::json!({"selected": false, "reason": "nothing eligible changed"});
    let plan = fixture.file("plan.json", &old_plan.to_string());
    let scope = fixture.file("scope.json", &projection());
    let recorded = fixture.run(&[
        "scope-record", "--plan", &plan, "--scope", &scope, "--base", &fixture.base, "--head", &fixture.head,
    ]);
    assert_eq!(recorded.status.code(), Some(0), "{}", stderr(&recorded));
    let receipt = String::from_utf8(recorded.stdout).unwrap();
    fixture.git(&["notes", "--ref", "refs/notes/ci-local/scope", "add", "-m", receipt.trim_end(), &fixture.head]);

    let plan_out = fixture.path("plan-out.json");
    let scope_out = fixture.path("scope-out.json");
    let reason = fixture.path("reason.txt");
    let output = fixture.run(&[
        "scope-verify", "--base", &fixture.base, "--head", &fixture.head,
        "--plan-out", plan_out.to_str().unwrap(), "--scope-out", scope_out.to_str().unwrap(),
        "--reason-out", reason.to_str().unwrap(),
    ]);
    assert_eq!(output.status.code(), Some(3), "{}", stderr(&output));
    assert!(!plan_out.exists() && !scope_out.exists());
    assert!(
        std::fs::read_to_string(reason).unwrap().starts_with("scope-schema: scope receipt carries a version 8 plan"),
        "a stored generation is recalculated, never replayed"
    );
}

#[test]
fn scope_commands_refuse_unknown_events_and_unresolvable_revisions() {
    let fixture = Fixture::new();
    let plan = fixture.file("plan.json", &fixture.plan());
    let scope = fixture.file("scope.json", &projection());
    let recorded = fixture.run(&["scope-record", "--plan", &plan, "--scope", &scope, "--base", "no-such-ref", "--head", &fixture.head]);
    assert_eq!(recorded.status.code(), Some(2), "{}", stderr(&recorded));
    assert!(recorded.stdout.is_empty());
    let verify = fixture.run(&[
        "scope-verify", "--base", &fixture.base, "--head", &fixture.head, "--event", "merge_group", "--plan-out", "p", "--scope-out",
        "s",
    ]);
    assert_eq!(verify.status.code(), Some(2), "{}", stderr(&verify));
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
