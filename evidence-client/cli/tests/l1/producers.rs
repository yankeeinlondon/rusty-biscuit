//! Tests of the producer commands' wiring: flag refusals (exit 2), the
//! `notes` authority on an unconfigured host (exit 7), and a rig leg judged
//! by its captured facts and declined before anything is read from the
//! bucket (exit 3). What they record is proven in the library's `producers`,
//! `recording`, and `capture` tests.

use std::path::Path;
use std::process::{Command, Output};

/// A temporary home, evidence directory, and one-commit Git repository.
pub struct Host {
    temp: tempfile::TempDir,
    pub head: String,
}

impl Host {
    pub fn new() -> Self {
        let temp = tempfile::tempdir().expect("temp");
        for directory in ["home", "repo", "evidence"] {
            std::fs::create_dir_all(temp.path().join(directory)).expect("directory");
        }
        let git = |args: &[&str]| {
            let output = Command::new("git")
                .arg("-C")
                .arg(temp.path().join("repo"))
                .args(["-c", "user.name=t", "-c", "user.email=t@example.invalid", "-c", "commit.gpgsign=false"])
                .args(args)
                .env("HOME", temp.path().join("home"))
                .env("GIT_CONFIG_NOSYSTEM", "1")
                .output()
                .expect("git runs");
            assert!(output.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&output.stderr));
            String::from_utf8_lossy(&output.stdout).trim().to_owned()
        };
        git(&["init", "-q"]);
        git(&["commit", "-q", "--allow-empty", "-m", "one"]);
        let head = git(&["rev-parse", "HEAD"]);
        Self { temp, head }
    }

    pub fn path(&self, relative: &str) -> std::path::PathBuf {
        self.temp.path().join(relative)
    }

    pub fn repo(&self) -> std::path::PathBuf {
        self.path("repo")
    }

    /// `git <args>` in the repository; its trimmed stdout.
    pub fn git(&self, args: &[&str]) -> String {
        let output = Command::new("git")
            .arg("-C")
            .arg(self.repo())
            .args(["-c", "user.name=t", "-c", "user.email=t@example.invalid", "-c", "commit.gpgsign=false"])
            .args(args)
            .env("HOME", self.path("home"))
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .output()
            .expect("git runs");
        assert!(output.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&output.stderr));
        String::from_utf8_lossy(&output.stdout).trim().to_owned()
    }

    /// `evidence-client <args>` with no storage configured and every path
    /// it reads or writes under this host.
    pub fn run(&self, args: &[&str]) -> Output {
        let home = self.path("home");
        let mut command = Command::new(biscuit_test_harness::bin_exe!("evidence-client"));
        command.env("HTTPS_PROXY", crate::common::offline_proxy())
            .env("https_proxy", crate::common::offline_proxy()).env("NO_PROXY", "").env("no_proxy", "");
        command.args(args).env("HOME", &home).env("USERPROFILE", &home).env("BISCUIT_CI_EVIDENCE_DIR", self.path("evidence"));
        for (name, _) in std::env::vars() {
            if name.starts_with("EVIDENCE_") || name.starts_with("GITHUB_") || name == "GH_TOKEN" {
                command.env_remove(name);
            }
        }
        command.output().expect("runs")
    }
}

pub fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

fn write(path: &Path, text: &str) {
    std::fs::write(path, text).expect("write");
}

#[test]
fn record_cells_refuses_a_run_without_a_scope_or_with_a_short_branch() {
    let host = Host::new();
    let report_dir = host.path("evidence").display().to_string();
    let base = ["record-cells", "--plan", "plan.json", "--stage", "stage", "--base", "a", "--head", "b"];
    let common = [&base[..], &["--environment", "macos-latest", "--report-dir", &report_dir]].concat();

    let unscoped = host.run(&common);
    assert_eq!(unscoped.status.code(), Some(2), "{}", stderr(&unscoped));
    assert!(stderr(&unscoped).contains("--pull-request"), "{}", stderr(&unscoped));

    let short = host.run(&[&common[..], &["--branch", "feature"]].concat());
    assert_eq!(short.status.code(), Some(2));
    assert!(stderr(&short).contains("--branch feature is not a full refs/heads/<name> ref"), "{}", stderr(&short));
    assert!(short.stdout.is_empty());

    let relative = host.run(&[&base[..], &["--environment", "macos-latest", "--report-dir", "reports", "--branch", "refs/heads/x"]].concat());
    assert_eq!(relative.status.code(), Some(2));
    assert!(stderr(&relative).contains("--report-dir reports is not an absolute directory"), "{}", stderr(&relative));
}

#[test]
fn a_hook_publish_refuses_a_receipt_that_is_not_record_cells_output() {
    let host = Host::new();
    let repo = host.repo().display().to_string();
    let receipt = host.path("receipt.json");
    let publish = |extra: &[&str]| {
        let args = ["publish-receipt", "--head", "HEAD", "--environment", "macos-latest", "--plan", "plan.json", "--repo", &repo];
        host.run(&[&args[..], extra].concat())
    };

    let missing = publish(&[]);
    assert_eq!(missing.status.code(), Some(2));
    assert!(stderr(&missing).contains("--kind hook needs --receipt and --plan"), "{}", stderr(&missing));

    write(&receipt, "{\"bundle\": 7}");
    let receipt_flag = receipt.display().to_string();
    let malformed = publish(&["--receipt", &receipt_flag]);
    assert_eq!(malformed.status.code(), Some(2));
    assert!(stderr(&malformed).contains("/bundle must be a 64-digit bundle ID"), "{}", stderr(&malformed));

    write(&receipt, &format!("{{\"bundle\":\"{}\",\"test\":\"passed\"}}", "a".repeat(64)));
    let retry = publish(&["--receipt", &receipt_flag, "--retry-of", &"b".repeat(64)]);
    assert_eq!(retry.status.code(), Some(2));
    assert!(stderr(&retry).contains("a hook receipt retries nothing"), "{}", stderr(&retry));
    assert!(stderr(&retry).contains("a deliberate retry is a `just cross-check` leg"), "{}", stderr(&retry));
}

#[test]
fn a_hook_publish_without_a_bundle_keeps_authority_unavailable() {
    let host = Host::new();
    let receipt = host.path("receipt.json");
    write(&receipt, &format!("{{\"bundle\":\"{}\",\"test\":\"passed\"}}", "a".repeat(64)));
    let output = host.run(&[
        "publish-receipt",
        "--receipt",
        &receipt.display().to_string(),
        "--plan",
        "plan.json",
        "--head",
        &host.head,
        "--environment",
        "macos-latest",
        "--repo",
        &host.repo().display().to_string(),
    ]);
    assert_eq!(output.status.code(), Some(3), "{}", stderr(&output));
    assert!(stderr(&output).contains("not pending"), "{}", stderr(&output));
    assert!(output.stdout.is_empty());
}

/// A plan whose execution contracts match the host the test runs on, as
/// `capture begin` classifies it, so a capture of its cells can earn reuse:
/// the leg's environment, a narrowed `beta` cell beside `alpha`, and an
/// archive-only `wsl2-ubuntu` cell. The environment is `wsl2-ubuntu` on a
/// WSL2 guest and `ubuntu-latest` (whatever this host's OS) elsewhere.
struct RigPlan {
    path: std::path::PathBuf,
    environment: &'static str,
}

const NARROWED: &str = "test(=reads_the_fixture)";

impl RigPlan {
    fn new(host: &Host) -> Self {
        let probe_plan = host.path("probe-plan.json");
        let probe = serde_json::json!({
            "schema_version": 10, "head": host.head,
            "cells": [{"package": "alpha", "environment": "ubuntu-latest", "gate": "L1", "reusable": true}],
        });
        write(&probe_plan, &probe.to_string());
        let staging = host.path("probe");
        let begun = host.run(&[
            "capture", "begin", "--plan", &probe_plan.display().to_string(), "--cell", "alpha/ubuntu-latest/L1", "--mode",
            "archive", "--checkout", &host.repo().display().to_string(), "--isolation", "disposable-checkout", "--staging",
            &staging.display().to_string(),
        ]);
        assert_eq!(begun.status.code(), Some(0), "{}", stderr(&begun));
        let session: serde_json::Value =
            serde_json::from_slice(&std::fs::read(staging.join("session.json")).expect("session")).expect("json");
        let (os, wsl2) = (session["host"]["os"].as_str().expect("os"), session["host"]["wsl2"] == true);
        let arch = session["host"]["architecture"].as_str().expect("architecture").to_owned();
        let target = match os {
            "linux" => format!("{arch}-unknown-linux-gnu"),
            "macos" => format!("{arch}-apple-darwin"),
            _ => format!("{arch}-pc-windows-msvc"),
        };
        let environment = if wsl2 { "wsl2-ubuntu" } else { "ubuntu-latest" };
        let build = serde_json::json!({
            "host": target, "target": target, "profile": "test", "rustflags": "", "cargo_config": [], "linker": "cc",
            "nextest": "latest", "runtime": {"arch": arch},
        });
        let cells: Vec<serde_json::Value> = [environment, "wsl2-ubuntu"]
            .into_iter()
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .flat_map(|environment| {
                [
                    serde_json::json!({"package": "alpha", "environment": environment, "gate": "L1", "reusable": true}),
                    serde_json::json!({"package": "beta", "environment": environment, "gate": "L1", "reusable": true, "test_filter": NARROWED}),
                ]
            })
            .collect();
        let plan = serde_json::json!({
            "schema_version": 10, "head": host.head,
            "environments": [
                {"name": "ubuntu-latest", "native_key": "ubuntu-latest", "capabilities": {"archive_only": false}, "build": build},
                {"name": "wsl2-ubuntu", "native_key": "ubuntu-latest", "capabilities": {"archive_only": true},
                 "build": {"nextest": "latest", "runtime": {"arch": arch}}},
            ],
            "cells": cells,
        });
        let path = host.path("plan.json");
        write(&path, &plan.to_string());
        std::fs::create_dir_all(host.path("capture")).expect("capture directory");
        Self { path, environment }
    }

    /// `capture begin` for one cell into `capture/<phase>`; the session ID.
    fn capture(&self, host: &Host, phase: &str, cell: &str, extra: &[&str]) -> String {
        let staging = host.path("capture").join(phase);
        let args = [
            "capture", "begin", "--plan", &self.path.display().to_string(), "--cell", cell, "--checkout",
            &host.repo().display().to_string(), "--isolation", "disposable-checkout", "--staging",
            &staging.display().to_string(),
        ];
        let mode = if extra.contains(&"--mode") { Vec::new() } else { vec!["--mode", "archive"] };
        let begun = host.run(&[&args[..], &mode, extra].concat());
        assert_eq!(begun.status.code(), Some(0), "{}", stderr(&begun));
        let printed: serde_json::Value = serde_json::from_slice(&begun.stdout).expect("one JSON line");
        printed["session"].as_str().expect("session").to_owned()
    }

    /// `publish-receipt --kind rig` for `package` on `environment`, with the
    /// archive facts a verified archive leg prints (its verdict unless
    /// `extra` names one), and `extra`.
    fn publish(&self, host: &Host, package: &str, environment: &str, extra: &[&str]) -> std::process::Output {
        let (plan, repo) = (self.path.display().to_string(), host.repo().display().to_string());
        let (capture, evidence) = (host.path("capture").display().to_string(), host.path("evidence").display().to_string());
        let args = [
            "publish-receipt", "--kind", "rig", "--head", &host.head, "--environment", environment, "--plan", &plan,
            "--package", package, "--reports-dir", "reports", "--evidence-dir", &evidence, "--run-id", "1", "--base",
            &host.head, "--exit-code", "0", "--capture", &capture, "--rust", "1.97.1", "--build-key", "0f1e2d3c4b5a6978",
            "--build-digest", "9a8b7c6d5e4f3021", "--archive-sha256", &"5".repeat(64), "--repo", &repo,
        ];
        let verdict: &[&str] = if extra.contains(&"--archive-verdict") { &[] } else { &["--archive-verdict", "verified"] };
        host.run(&[&args[..], verdict, extra].concat())
    }
}

/// The decline a leg whose captured facts qualify reaches next: the fixture
/// repository has no `origin/main` and the leg names no branch, so its head
/// has no scope; the scope is decided only after the facts.
const PAST_THE_FACTS: &str = "has no verified scope: origin/main does not resolve";

/// The decline a leg that has a scope reaches next: the fixture leg ran
/// no tests, so it fetched no JUnit report.
const PAST_THE_SCOPE: &str = "the remote run produced no JUnit report";

fn declined(output: &std::process::Output, environment: &str, reason: &str) {
    assert_eq!(output.status.code(), Some(3), "{}", stderr(output));
    let text = stderr(output);
    assert!(text.contains(&format!("cross-check: publishing no {environment} observation - ")), "{text}");
    assert!(text.contains(reason), "expected {reason:?} in: {text}");
}

#[test]
fn a_rig_leg_is_judged_by_its_captured_facts_not_by_its_producer() {
    let host = Host::new();
    let rig = RigPlan::new(&host);
    let cell = format!("alpha/{}/L1", rig.environment);
    let before = rig.capture(&host, "before", &cell, &[]);
    let after = rig.capture(&host, "after", &cell, &[]);

    let admitted = rig.publish(&host, "alpha", rig.environment, &[
        "--capture-session", &before, "--capture-after", &after, "--proof-writes", "attempt-proof",
    ]);
    declined(&admitted, rig.environment, PAST_THE_FACTS);

    // The scope follows the head, never the producer: an unmerged
    // same-repository branch head records under its branch, including
    // with attempt proofs, and a head `origin/main` reaches records on main.
    let facts = ["--capture-session", before.as_str(), "--capture-after", after.as_str(), "--proof-writes", "attempt-proof"];
    let on = |extra: &[&str]| rig.publish(&host, "alpha", rig.environment, &[&facts[..], extra].concat());
    declined(&on(&["--branch", "refs/heads/feature"]), rig.environment, PAST_THE_SCOPE);
    declined(&on(&["--branch", "refs/heads/main"]), rig.environment, "so it is not main's history");
    let short = on(&["--branch", "feature"]);
    assert_eq!(short.status.code(), Some(2), "{}", stderr(&short));
    assert!(stderr(&short).contains("--branch feature is not a full refs/heads/<name> ref"), "{}", stderr(&short));
    let tree = host.git(&["rev-parse", "HEAD^{tree}"]);
    let unrelated = host.git(&["commit-tree", &tree, "-m", "another main"]);
    host.git(&["update-ref", "refs/remotes/origin/main", &unrelated]);
    declined(&on(&[]), rig.environment, "has no verified scope: origin/main does not reach it");
    declined(&on(&["--branch", "refs/heads/feature"]), rig.environment, PAST_THE_SCOPE);
    host.git(&["update-ref", "refs/remotes/origin/main", &host.head]);
    declined(&on(&[]), rig.environment, PAST_THE_SCOPE);
    host.git(&["update-ref", "-d", "refs/remotes/origin/main"]);

    // A version-1 record has no proof of where it ran, so it keeps the two
    // environments its readers credit, before any fact is read.
    let legacy = rig.publish(&host, "alpha", "macos-latest", &["--capture-session", &before, "--capture-after", &after]);
    declined(&legacy, "macos-latest", "macos-latest is not a rig environment for a version-1 record");

    let incomplete = host.run(&["publish-receipt", "--kind", "rig", "--head", "HEAD", "--environment", "wsl2-ubuntu"]);
    assert_eq!(incomplete.status.code(), Some(2));
    assert!(stderr(&incomplete).contains("--kind rig needs --plan, --package"), "{}", stderr(&incomplete));
}

#[test]
fn an_incomplete_remote_capture_publishes_nothing() {
    let host = Host::new();
    let rig = RigPlan::new(&host);
    let cell = format!("alpha/{}/L1", rig.environment);
    let before = rig.capture(&host, "before", &cell, &[]);
    let attempt = ["--proof-writes", "attempt-proof"];
    let publish = |extra: &[&str]| rig.publish(&host, "alpha", rig.environment, &[&attempt[..], extra].concat());

    declined(&publish(&[]), rig.environment, "the remote captured no facts before its tests");
    declined(&publish(&["--capture-session", &before]), rig.environment, "the remote recorded no facts after its tests");
    declined(
        &publish(&["--capture-session", &before, "--capture-after", &"0".repeat(64)]),
        rig.environment,
        "the remote's after capture is unusable",
    );
    declined(
        &publish(&["--capture-session", &"0".repeat(64), "--capture-after", &before]),
        rig.environment,
        "the remote's before capture is unusable",
    );

    // The run left an untracked file behind: the after session says so.
    write(&host.repo().join("stray.txt"), "left by the run\n");
    let after = rig.capture(&host, "after", &cell, &[]);
    declined(
        &publish(&["--capture-session", &before, "--capture-after", &after]),
        rig.environment,
        "the remote checkout changed during the run: untracked files are present: stray.txt",
    );
    std::fs::remove_file(host.repo().join("stray.txt")).expect("restore");

    // An archive leg whose archive nothing verified.
    let clean_after = {
        std::fs::remove_dir_all(host.path("capture").join("after")).expect("reset");
        rig.capture(&host, "after", &cell, &[])
    };
    let unverified = rig.publish(&host, "alpha", rig.environment, &[
        "--capture-session", &before, "--capture-after", &clean_after, "--proof-writes", "attempt-proof",
        "--archive-verdict", "rejected",
    ]);
    declined(&unverified, rig.environment, "the remote recorded no verified archive");
}

#[test]
fn a_leg_at_another_commit_of_the_same_files_is_told_to_push_the_head() {
    let mut host = Host::new();
    let tree = host.git(&["rev-parse", "HEAD^{tree}"]);
    let shipped = host.git(&["commit-tree", &tree, "-m", "shipped to the rig"]);
    host.git(&["checkout", "--quiet", "--detach", &shipped]);
    let head = std::mem::replace(&mut host.head, shipped);
    let rig = RigPlan::new(&host);
    let cell = format!("alpha/{}/L1", rig.environment);
    let before = rig.capture(&host, "before", &cell, &[]);
    let after = rig.capture(&host, "after", &cell, &[]);
    host.head = head;
    let output = rig.publish(&host, "alpha", rig.environment, &[
        "--capture-session", &before, "--capture-after", &after, "--proof-writes", "attempt-proof",
    ]);
    declined(&output, rig.environment, "whose files are the same as this head's");
    assert!(stderr(&output).contains("push the head"), "{}", stderr(&output));
}

#[test]
fn a_smoke_capture_never_publishes_and_a_native_wsl2_leg_is_smoke() {
    let host = Host::new();
    let rig = RigPlan::new(&host);
    let native = ["--mode", "native"];
    let before = rig.capture(&host, "before", "alpha/wsl2-ubuntu/L1", &native);
    let after = rig.capture(&host, "after", "alpha/wsl2-ubuntu/L1", &native);
    let output = rig.publish(&host, "alpha", "wsl2-ubuntu", &["--capture-session", &before, "--capture-after", &after]);
    declined(&output, "wsl2-ubuntu", "the run was smoke and proves nothing: ");
    assert!(stderr(&output).contains("native-on-archive-only"), "{}", stderr(&output));

    for phase in ["before", "after"] {
        std::fs::remove_dir_all(host.path("capture").join(phase)).expect("reset");
    }
    write(&host.repo().join("stray.txt"), "here before the run\n");
    let cell = format!("alpha/{}/L1", rig.environment);
    let before = rig.capture(&host, "before", &cell, &[]);
    let after = rig.capture(&host, "after", &cell, &[]);
    let dirty = rig.publish(&host, "alpha", rig.environment, &[
        "--capture-session", &before, "--capture-after", &after, "--proof-writes", "attempt-proof",
    ]);
    declined(&dirty, rig.environment, "dirty-checkout: untracked files are present: stray.txt");
}

#[test]
fn only_the_planned_narrowing_of_a_cell_can_publish_a_filtered_rig_leg() {
    let host = Host::new();
    let rig = RigPlan::new(&host);
    let cell = format!("beta/{}/L1", rig.environment);
    let attempt = ["--proof-writes", "attempt-proof"];

    let before = rig.capture(&host, "before", &cell, &["--filter", NARROWED]);
    let after = rig.capture(&host, "after", &cell, &["--filter", NARROWED]);
    let narrowed = rig.publish(&host, "beta", rig.environment, &[&["--capture-session", &before, "--capture-after", &after][..], &attempt].concat());
    declined(&narrowed, rig.environment, PAST_THE_FACTS);

    for phase in ["before", "after"] {
        std::fs::remove_dir_all(host.path("capture").join(phase)).expect("reset");
    }
    let other = "nextest arguments: level2_";
    let before = rig.capture(&host, "before", &cell, &["--filter", other]);
    let after = rig.capture(&host, "after", &cell, &["--filter", other]);
    let filtered = rig.publish(&host, "beta", rig.environment, &[&["--capture-session", &before, "--capture-after", &after][..], &attempt].concat());
    declined(&filtered, rig.environment, "filter-mismatch");
}

#[test]
fn retry_predecessor_prints_an_empty_line_when_the_authority_is_not_r2() {
    let host = Host::new();
    let repo = host.repo().display().to_string();
    let args = ["retry-predecessor", "--head", &host.head, "--environment", "wsl2-ubuntu", "--package", "alpha", "--repo", &repo];
    let output = host.run(&args);
    assert_eq!(output.status.code(), Some(7), "{}", stderr(&output));
    assert_eq!(output.stdout, b"\n");

    let unresolved = host.run(&["retry-predecessor", "--head", "nope", "--environment", "wsl2-ubuntu", "--package", "alpha", "--repo", &repo]);
    assert_eq!(unresolved.status.code(), Some(2));
    assert!(unresolved.stdout.is_empty());
}

#[test]
fn inbox_submit_refuses_when_authority_is_unavailable() {
    let host = Host::new();
    let output = host.run(&["inbox", "submit", "--bundle", &"a".repeat(64), "--repo", &host.repo().display().to_string()]);
    assert_eq!(output.status.code(), Some(7), "{}", stderr(&output));
    assert!(stderr(&output).contains("inbox submit refused: the evidence authority is paused"), "{}", stderr(&output));
    assert!(output.stdout.is_empty());
}

#[test]
fn direct_writes_refuse_when_authority_is_unavailable_and_a_fetch_without_a_store_writes_no_file() {
    let host = Host::new();
    let bundle = host.run(&["publish-bundle", "--bundle", &"a".repeat(64)]);
    assert!(stderr(&bundle).contains("publish-bundle refused: the evidence authority is paused"), "{}", stderr(&bundle));
    let list = host.path("plan.json");
    write(&list, "{}");
    let published = host.run(&["plan", "publish", &list.display().to_string()]);
    assert!(stderr(&published).contains("plan publish refused: the evidence authority is paused"), "{}", stderr(&published));

    let out = host.path("fetched.json");
    let fetched = host.run(&["plan", "fetch", "--commit", &host.head, "--out", &out.display().to_string()]);
    assert_eq!(fetched.status.code(), Some(2));
    assert!(stderr(&fetched).contains("no evidence store is configured"), "{}", stderr(&fetched));
    assert!(!out.exists());
}
