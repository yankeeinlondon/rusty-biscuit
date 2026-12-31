//! `import-notes` and `export-notes` wiring, spawning the binary. The
//! import's and export's behavior against a bucket is proven in the
//! library's `migration` tests; a configured store here is never reachable,
//! so these cases stop before any request.

use std::path::Path;
use std::process::{Command, Output, Stdio};

use serde_json::{Value, json};

const VARIABLES: [&str; 8] = [
    "EVIDENCE_R2_ENDPOINT",
    "EVIDENCE_R2_BUCKET",
    "EVIDENCE_R2_ACCESS_KEY_ID",
    "EVIDENCE_R2_SECRET_ACCESS_KEY",
    "EVIDENCE_R2_READ_ENDPOINT",
    "EVIDENCE_R2_READ_BUCKET",
    "EVIDENCE_R2_READ_ACCESS_KEY_ID",
    "EVIDENCE_R2_READ_SECRET_ACCESS_KEY",
];

fn git(repo: &Path, args: &[&str], input: Option<&[u8]>) -> String {
    let mut child = Command::new("git")
        .arg("-C")
        .arg(repo)
        .args(args)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", repo.join("no-global-config"))
        .stdin(if input.is_some() { Stdio::piped() } else { Stdio::null() })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn git");
    if let (Some(bytes), Some(mut stdin)) = (input, child.stdin.take()) {
        use std::io::Write as _;
        stdin.write_all(bytes).expect("git stdin");
    }
    let output = child.wait_with_output().expect("git");
    assert!(output.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&output.stderr));
    String::from_utf8_lossy(&output.stdout).trim().to_owned()
}

/// A repository with one commit carrying a version-1 receipt note, and a
/// plan whose head is that commit.
struct Fixture {
    temp: tempfile::TempDir,
}

impl Fixture {
    fn new() -> Self {
        let temp = tempfile::tempdir().expect("temp dir");
        let repo = temp.path().join("repo");
        std::fs::create_dir_all(&repo).expect("repo dir");
        git(&repo, &["init", "-q"], None);
        std::fs::write(
            repo.join(".git").join("config"),
            "[core]\n\trepositoryformatversion = 0\n\tbare = false\n[user]\n\tname = Fixture\n\temail = fixture@example.invalid\n[commit]\n\tgpgsign = false\n",
        )
        .expect("git config");
        let blob = git(&repo, &["hash-object", "-w", "--stdin"], Some(b"a"));
        let tree = git(&repo, &["mktree"], Some(format!("100644 blob {blob}\ta.txt\n").as_bytes()));
        let commit = git(&repo, &["commit-tree", &tree, "-m", "a"], None);
        let receipt = json!({
            "base": "a".repeat(40), "cells": [], "completion": "complete", "environment": "macos-latest", "head": commit,
            "host": {"kernel": "Darwin", "os": "MacOS", "report_dir": "~/ci-evidence"},
            "schema_version": 1, "scope_identity": "0123456789abcdef", "tree": tree,
        });
        let note = git(&repo, &["hash-object", "-w", "--stdin"], Some(receipt.to_string().as_bytes()));
        git(&repo, &["notes", "--ref", "refs/notes/ci-local/macos-latest", "add", "-f", "-C", &note, &commit], None);
        let plan = json!({"schema_version": 10, "head": commit, "cells": [{"package": "alpha", "environment": "macos-latest", "gate": "L1", "reusable": true}]});
        std::fs::write(temp.path().join("plan.json"), plan.to_string()).expect("plan");
        std::fs::write(temp.path().join("headless.json"), json!({"schema_version": 10, "cells": []}).to_string()).expect("plan");
        Self { temp }
    }

    fn path(&self, name: &str) -> String {
        self.temp.path().join(name).display().to_string()
    }

    fn command(&self, args: &[&str]) -> Output {
        let mut command = Command::new(biscuit_test_harness::bin_exe!("evidence-client"));
        command.args(args).env("HOME", self.temp.path()).env("USERPROFILE", self.temp.path());
        for name in VARIABLES.iter().chain(["GITHUB_TOKEN", "GH_TOKEN", "BISCUIT_CI_EVIDENCE_DIR"].iter()) {
            command.env_remove(name);
        }
        command.output().expect("run evidence-client")
    }
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[test]
fn import_notes_dry_run_prints_the_inventory_and_writes_nothing() {
    let fixture = Fixture::new();
    let evidence = fixture.path("evidence");
    let output = fixture.command(&[
        "import-notes", "--dry-run", "--plan", &fixture.path("plan.json"), "--repo", &fixture.path("repo"),
        "--evidence-dir", &evidence, "--output", "json",
    ]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let report: Value = serde_json::from_slice(&output.stdout).expect("one JSON value");
    assert_eq!(report["kind"], "migration_import");
    assert_eq!(report["dry_run"], true);
    assert_eq!(report["dispositions"]["imported"], 1);
    assert_eq!(report["journal"]["kind"], "migration_journal");
    assert_eq!(report["journal"]["writes"][0]["kind"], "legacy");
    assert_eq!(report["journal"]["writes"][0]["state"], "pending");
    assert!(!Path::new(&evidence).exists(), "a dry run creates nothing");
}

#[test]
fn import_notes_refuses_a_plan_without_main_s_tip_with_exit_2_and_empty_stdout() {
    let fixture = Fixture::new();
    let output = fixture.command(&[
        "import-notes", "--dry-run", "--plan", &fixture.path("headless.json"), "--repo", &fixture.path("repo"),
        "--evidence-dir", &fixture.path("evidence"), "--output", "json",
    ]);
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    assert!(stderr(&output).contains("/head"), "{}", stderr(&output));
}

#[test]
fn import_notes_without_a_store_refuses_to_write_with_exit_2() {
    let fixture = Fixture::new();
    let output = fixture.command(&[
        "import-notes", "--plan", &fixture.path("plan.json"), "--repo", &fixture.path("repo"),
        "--evidence-dir", &fixture.path("evidence"), "--output", "json",
    ]);
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    assert!(stderr(&output).contains("writer credential"), "{}", stderr(&output));
    assert!(!fixture.temp.path().join("evidence").exists(), "nothing is staged before the store is known");
}

#[test]
fn export_notes_accepts_a_repository_and_then_needs_the_store() {
    let fixture = Fixture::new();
    let output = fixture.command(&["export-notes", "--repo", &fixture.path("repo"), "--output", "json"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    assert!(stderr(&output).contains("no evidence store is configured"), "{}", stderr(&output));
}

#[test]
fn export_notes_refuses_a_target_that_is_not_a_repository_with_exit_2() {
    let fixture = Fixture::new();
    let output = fixture.command(&["export-notes", "--repo", &fixture.path("missing"), "--output", "json"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    assert!(stderr(&output).contains("is not a Git repository"), "{}", stderr(&output));
    let output = fixture.command(&["export-notes", "--output", "json"]);
    assert_eq!(output.status.code(), Some(2), "--repo is required");
}
