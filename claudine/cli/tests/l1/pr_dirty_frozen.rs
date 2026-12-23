//! The frozen derivative of `prompts/_pr/dirty.md`, composed through
//! `claudine compose` with stdin closed, as an unattended caller runs it.
//!
//! The fixture under `tests/fixtures/frozen_prompts/pr_dirty/` keeps the live
//! prompt's `$schema`, `start` guard order, and handoff shape, and replaces
//! `git add .` with an `append_line` of `staged` to `recorder.log`. Its
//! `commit.md` and `_pr/push.md` stubs append `commit` and `push` there from
//! `initialize` and then `skip`, so every action the flow takes is one line in
//! that file and no agent launches. `goose` is the compiled fake provider, so
//! any launch would add a line to the launch marker.

use crate::common::{CliProcessFixture, strip_ansi, write};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Stdio;

const REPORT: &str = "---\nstatus: running\n---\n# PR report\n";

struct DirtyFlow {
    fixture: CliProcessFixture,
    recorder: PathBuf,
    launches: PathBuf,
    report: PathBuf,
}

struct Outcome {
    success: bool,
    /// stdout and stderr with ANSI, box gutters, and wrapping removed.
    output: String,
}

impl DirtyFlow {
    /// A dirty repository holding the staged fixture as `prompts/_pr/dirty.md`,
    /// `prompts/commit.md`, and `prompts/_pr/push.md`, and a report file.
    fn new(name: &str, dirty: &Path, commit: &Path, push: &Path) -> Self {
        let fixture = CliProcessFixture::named(name);
        fixture.initialize_repository();
        fixture.install_fake_provider("goose");
        for (source, staged) in [
            (dirty, "prompts/_pr/dirty.md"),
            (commit, "prompts/commit.md"),
            (push, "prompts/_pr/push.md"),
        ] {
            let text = fs::read_to_string(source)
                .unwrap_or_else(|error| panic!("read {}: {error}", source.display()));
            write(&fixture.cwd().join(staged), &text);
        }
        write(&fixture.cwd().join("work.txt"), "uncommitted\n");
        // File actions may write only inside the launch repository.
        let report = fixture.cwd().join("report.md");
        write(&report, REPORT);
        Self {
            recorder: fixture.cwd().join("recorder.log"),
            launches: fixture.workspace_path().join("launches.txt"),
            report,
            fixture,
        }
    }

    /// `claudine compose prompts/_pr/dirty.md --goose base=main report=<report>
    /// <setters>`, with stdin closed.
    fn run(&self, setters: &[&str]) -> Outcome {
        let report = format!("report={}", self.report.display());
        let output = self
            .fixture
            .command_std()
            .env("PROVIDER_MARKER", &self.launches)
            .stdin(Stdio::null())
            .args(["compose", "prompts/_pr/dirty.md", "--goose", "base=main", &report])
            .args(setters)
            .output()
            .expect("claudine runs");
        assert!(
            !self.fixture.audio_spool().exists(),
            "the prompt's `say` must publish no audio"
        );
        Outcome {
            success: output.status.success(),
            output: strip_ansi(&format!(
                "{}{}",
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            ))
            .replace(['┃', '│'], " ")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" "),
        }
    }

    /// Every line the flow appended to `recorder.log`, in order.
    fn recorded(&self) -> Vec<String> {
        fs::read_to_string(&self.recorder)
            .unwrap_or_default()
            .lines()
            .map(str::to_owned)
            .collect()
    }

    fn provider_launches(&self) -> usize {
        fs::read_to_string(&self.launches).map_or(0, |log| log.lines().count())
    }

    fn report(&self) -> String {
        fs::read_to_string(&self.report).unwrap()
    }
}

#[test]
fn pr_dirty_frozen_commit_stages_then_hands_off_to_commit_once() {
    let fixtures = biscuit_test_harness::manifest_dir!().join("tests/fixtures/frozen_prompts/pr_dirty");
    let flow = DirtyFlow::new(
        "pr-dirty-commit",
        &fixtures.join("_pr/dirty.md"),
        &fixtures.join("commit.md"),
        &fixtures.join("_pr/push.md"),
    );

    let outcome = flow.run(&["uncommitted=commit"]);

    assert!(outcome.success, "{}", outcome.output);
    assert_eq!(flow.recorded(), ["staged", "commit"], "{}", outcome.output);
    assert_eq!(flow.provider_launches(), 0, "{}", outcome.output);
    assert_eq!(flow.report(), REPORT, "the commit route leaves the report alone");
}

#[test]
fn pr_dirty_frozen_abort_follows_the_abort_branch_and_takes_no_action() {
    let fixtures = biscuit_test_harness::manifest_dir!().join("tests/fixtures/frozen_prompts/pr_dirty");
    let flow = DirtyFlow::new(
        "pr-dirty-abort",
        &fixtures.join("_pr/dirty.md"),
        &fixtures.join("commit.md"),
        &fixtures.join("_pr/push.md"),
    );

    let outcome = flow.run(&["uncommitted=abort"]);

    assert!(!outcome.success, "the abort branch ends with `error`:\n{}", outcome.output);
    assert!(
        outcome.output.contains("stopped at the caller's request"),
        "{}",
        outcome.output
    );
    let report = flow.report();
    assert!(report.contains("status: error"), "{report}");
    assert!(report.contains("summary:"), "{report}");
    assert!(flow.recorded().is_empty(), "{:?}\n{}", flow.recorded(), outcome.output);
    assert_eq!(flow.provider_launches(), 0, "{}", outcome.output);
}

#[test]
fn pr_dirty_frozen_unattended_without_uncommitted_refuses_before_any_action() {
    let fixtures = biscuit_test_harness::manifest_dir!().join("tests/fixtures/frozen_prompts/pr_dirty");
    let flow = DirtyFlow::new(
        "pr-dirty-missing",
        &fixtures.join("_pr/dirty.md"),
        &fixtures.join("commit.md"),
        &fixtures.join("_pr/push.md"),
    );

    let outcome = flow.run(&[]);

    assert!(!outcome.success, "{}", outcome.output);
    assert!(outcome.output.contains("(parameters/missing)"), "{}", outcome.output);
    assert!(outcome.output.contains("uncommitted"), "{}", outcome.output);
    assert!(!flow.recorder.exists(), "{:?}\n{}", flow.recorded(), outcome.output);
    assert_eq!(flow.provider_launches(), 0, "{}", outcome.output);
    assert_eq!(flow.report(), REPORT, "the refusal leaves the report alone");
}
