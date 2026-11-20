use std::{fs, path::PathBuf};

use serde_json::json;

use crate::common::{CliProcessFixture, helper_command, strip_ansi, write};

const PLAN: &str = "---\nkind: plan\nphase: 1\ntotal_phases: 2\n---\n\n# Plan\n";

fn fixture() -> CliProcessFixture {
    let fixture = CliProcessFixture::named("phase-helper").without_darkmatter_config();
    let output = helper_command("git")
        .arg("-C").arg(fixture.cwd())
        .args(["init", "-q", "--initial-branch=phase-fixture"]).output().unwrap();
    assert!(output.status.success(), "{output:?}");
    write(&fixture.cwd().join("feature with spaces/plan.md"), PLAN);
    let output = helper_command("git").arg("-C").arg(fixture.cwd())
        .args(["-c", "user.name=Fixture", "-c", "user.email=fixture@example.invalid",
            "commit", "-q", "--allow-empty", "-m", "fixture"])
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", if cfg!(windows) { "NUL" } else { "/dev/null" })
        .output().unwrap();
    assert!(output.status.success(), "{output:?}");
    fixture
}

fn paths(fixture: &CliProcessFixture) -> (PathBuf, PathBuf, PathBuf) {
    (
        fixture.cwd().join("feature with spaces/plan.md"),
        fixture.cwd().join("feature with spaces/implementation-log.md"),
        fixture.cwd().join(".git/rusty-biscuit/implementation-phases/feature with spaces/plan.md.json"),
    )
}

fn begin(fixture: &CliProcessFixture) -> assert_cmd::Command {
    let mut command = fixture.command();
    command.args([
        "implementation-phase", "begin", "--plan", "feature with spaces/plan.md",
        "--log", "feature with spaces/implementation-log.md", "--mode", "worktree",
        "--expected-phase", "1",
    ]);
    command
}

#[test]
fn hidden_helper_round_trips_a_runner_attempt_without_configuration_or_git_writes() {
    let fixture = fixture();
    let (plan, log, journal) = paths(&fixture);
    let first_head = fs::read(fixture.cwd().join(".git/refs/heads/phase-fixture")).unwrap();
    let index_path = fixture.cwd().join(".git/index");
    let first_index = fs::read(&index_path).ok();
    let output = begin(&fixture).output().unwrap();
    assert!(output.status.success(), "{output:?}");
    assert!(output.stderr.is_empty(), "{output:?}");
    let stdout = String::from_utf8(output.stdout).unwrap();
    let attempt = stdout.trim();
    let id = uuid::Uuid::parse_str(attempt).unwrap();
    assert_eq!(id.get_version(), Some(uuid::Version::Random));
    let opened = fs::read_to_string(&log).unwrap();
    let result = json!({
        "phase": 1, "id": attempt, "status": "complete",
        "checks": [{"command": "just test", "evidence": "fixture receipt", "outcome": "passed"}]
    });
    fs::write(&log, opened.replacen("\n---\n", &format!("\nphase_result: {result}\n---\n"), 1)).unwrap();
    fixture.command().args([
        "implementation-phase", "finish", "--plan", "feature with spaces/plan.md",
        "--log", "feature with spaces/implementation-log.md", "--mode", "worktree",
        "--phase", "1", "--attempt", attempt, "--implemented-by", "codex/test-model",
    ]).assert().success().stdout("");
    let path = fs::read_to_string(plan).unwrap();
    assert!(path.contains("phase: 2") && path.contains(attempt));
    let journal: serde_json::Value = serde_json::from_slice(&fs::read(journal).unwrap()).unwrap();
    assert_eq!(journal["state"]["kind"], "advanced");
    assert_eq!(fs::read(fixture.cwd().join(".git/refs/heads/phase-fixture")).unwrap(), first_head);
    assert_eq!(fs::read(index_path).ok(), first_index);
}

#[test]
fn hidden_helper_reports_invalid_plan_before_opening_an_attempt() {
    let fixture = fixture();
    let (plan, log, journal) = paths(&fixture);
    let index_path = fixture.cwd().join(".git/index");
    let index = fs::read(&index_path).ok();
    let invalid = PLAN.replace("phase: 1", "phase: '1'");
    fs::write(&plan, &invalid).unwrap();
    let output = begin(&fixture).output().unwrap();
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    let stderr = strip_ansi(&String::from_utf8_lossy(&output.stderr));
    assert!(stderr.contains("plan.md") && stderr.contains("phase must be a positive integer"), "{stderr}");
    assert!(!log.exists() && !journal.exists());
    assert_eq!(fs::read_to_string(plan).unwrap(), invalid);
    assert_eq!(fs::read(index_path).ok(), index);
}

#[test]
fn hidden_helper_reports_invalid_journal_before_opening_an_attempt() {
    let fixture = fixture();
    let (plan, log, journal) = paths(&fixture);
    let head_path = fixture.cwd().join(".git/refs/heads/phase-fixture");
    let index_path = fixture.cwd().join(".git/index");
    let original_head = fs::read(&head_path).unwrap();
    let index = fs::read(&index_path).ok();
    let invalid = r#"{"version": 1, "version": 2}"#;
    write(&journal, invalid);
    let output = begin(&fixture).output().unwrap();
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    let stderr = strip_ansi(&String::from_utf8_lossy(&output.stderr));
    assert!(stderr.contains("plan.md.json") && stderr.contains("line 1"), "{stderr}");
    assert!(!log.exists());
    assert_eq!(fs::read_to_string(journal).unwrap(), invalid);
    assert_eq!(fs::read_to_string(plan).unwrap(), PLAN);
    assert_eq!(fs::read(head_path).unwrap(), original_head);
    assert_eq!(fs::read(index_path).ok(), index);
}
