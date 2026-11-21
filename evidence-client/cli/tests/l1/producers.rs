//! Tests of the producer commands' wiring: flag refusals (exit 2), the
//! `notes` authority on an unconfigured host (exit 7), and a rig leg
//! declined before anything is read from the bucket (exit 3). What they
//! record is proven in the library's `producers` and `recording` tests.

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

#[test]
fn a_rig_publish_declines_a_dirty_remote_before_reading_the_authority() {
    let host = Host::new();
    let tree = String::from_utf8(
        Command::new("git").arg("-C").arg(host.repo()).args(["rev-parse", "HEAD^{tree}"]).output().expect("git").stdout,
    )
    .expect("utf-8");
    let rig = |extra: &[&str]| {
        let args = [
            "publish-receipt", "--kind", "rig", "--head", &host.head, "--environment", "wsl2-ubuntu", "--plan", "plan.json",
            "--package", "alpha", "--reports-dir", "reports", "--evidence-dir", "evidence", "--run-id", "1", "--base",
            &host.head, "--exit-code", "0", "--tested-tree", tree.trim(),
        ];
        let repo = host.repo().display().to_string();
        host.run(&[&args[..], extra, &["--repo", &repo]].concat())
    };

    let dirty = rig(&["--remote-dirty"]);
    assert_eq!(dirty.status.code(), Some(3), "{}", stderr(&dirty));
    assert!(
        stderr(&dirty).contains("cross-check: publishing no wsl2-ubuntu observation - the remote worktree was dirty"),
        "{}",
        stderr(&dirty)
    );
    let filtered = rig(&["--run-filters", "-E test(x)"]);
    assert_eq!(filtered.status.code(), Some(3));
    assert!(stderr(&filtered).contains("narrowed by '-E test(x)'"), "{}", stderr(&filtered));

    let incomplete = host.run(&["publish-receipt", "--kind", "rig", "--head", "HEAD", "--environment", "wsl2-ubuntu"]);
    assert_eq!(incomplete.status.code(), Some(2));
    assert!(stderr(&incomplete).contains("--kind rig needs --plan, --package"), "{}", stderr(&incomplete));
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
