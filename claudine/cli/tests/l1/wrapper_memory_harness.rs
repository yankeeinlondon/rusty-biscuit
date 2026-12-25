//! A direct provider wrapper (`claudine goose "…"`) runs the provider's memory
//! file (`.goosehints`) as its harness document when that file's frontmatter
//! carries a harness key such as `timeout:`.
//!
//! The provider is the compiled `claudine-fake-goose` in marker mode, so each
//! case counts launches portably.

use std::fs;
use std::path::PathBuf;

use crate::common;
use common::CliProcessFixture;

fn fixture(name: &str, memory_file: Option<&str>) -> CliProcessFixture {
    let fixture = CliProcessFixture::named(name);
    fs::copy(
        biscuit_test_harness::bin_exe!("claudine-fake-goose"),
        fixture.bin_dir().join(format!("goose{}", std::env::consts::EXE_SUFFIX)),
    )
    .expect("the fake provider is built with `test-fixtures`");
    if let Some(content) = memory_file {
        fs::write(fixture.cwd().join(".goosehints"), content).unwrap();
    }
    fixture
}

fn marker(fixture: &CliProcessFixture) -> PathBuf {
    fixture.cwd().join("launches.log")
}

fn launches(fixture: &CliProcessFixture) -> usize {
    fs::read_to_string(marker(fixture)).map_or(0, |log| log.lines().count())
}

struct Run {
    code: Option<i32>,
    stderr: String,
}

fn run(fixture: &CliProcessFixture) -> Run {
    run_with(fixture, &[])
}

fn run_with(fixture: &CliProcessFixture, env: &[(&str, &str)]) -> Run {
    let mut command = fixture.command();
    for (key, value) in env {
        command.env(key, value);
    }
    let output = command
        .env("PROVIDER_MARKER", marker(fixture))
        .args(["goose", "hi"])
        .write_stdin("")
        .output()
        .expect("run claudine");
    Run {
        code: output.status.code(),
        stderr: common::strip_ansi(&String::from_utf8_lossy(&output.stderr)),
    }
}

fn memory_file(timeout: &str) -> String {
    format!("---\ntimeout: {timeout}\n---\nProject hints.\n")
}

#[test]
fn a_memory_file_without_harness_keys_launches_once() {
    let fixture = fixture("memory-harness-control", Some("---\ntitle: hints\n---\nProject hints.\n"));
    let run = run(&fixture);
    assert_eq!(run.code, Some(0), "{}", run.stderr);
    assert_eq!(launches(&fixture), 1, "{}", run.stderr);
}

#[test]
fn a_literal_timeout_in_the_memory_file_launches_once() {
    let fixture = fixture("memory-harness-literal", Some(&memory_file("\"60s\"")));
    let run = run(&fixture);
    assert_eq!(run.code, Some(0), "{}", run.stderr);
    assert_eq!(launches(&fixture), 1, "{}", run.stderr);
}

/// The other branch is no duration, so a launch proves the read had the PID.
#[test]
fn a_timeout_reading_the_wrapper_pid_is_delivered_and_launches() {
    let fixture = fixture(
        "memory-harness-pid",
        Some(&memory_file("\"{{ current.claudine_pid > 0 ? '60s' : 'never' }}\"")),
    );
    let run = run(&fixture);
    assert_eq!(run.code, Some(0), "{}", run.stderr);
    assert_eq!(launches(&fixture), 1, "{}", run.stderr);
    assert!(
        !run.stderr.contains("Partial runtime capture"),
        "the wrapper PID always has an answer: {}",
        run.stderr
    );
}

/// The control for the case above: the same template taking its other branch
/// is refused, so that branch is never what launched.
#[test]
fn the_pid_template_branch_that_yields_no_duration_is_refused() {
    let fixture = fixture(
        "memory-harness-pid-control",
        Some(&memory_file("\"{{ current.claudine_pid < 0 ? '60s' : 'never' }}\"")),
    );
    let run = run(&fixture);
    assert_ne!(run.code, Some(0), "{}", run.stderr);
    assert!(run.stderr.contains("never"), "{}", run.stderr);
    assert_eq!(launches(&fixture), 0, "{}", run.stderr);
}

#[test]
fn a_misspelled_current_member_is_refused_before_launch() {
    let fixture = fixture(
        "memory-harness-typo",
        Some(&memory_file("\"{{ current.claudine_pidd > 0 ? '60s' : '1s' }}\"")),
    );
    let run = run(&fixture);
    assert_ne!(run.code, Some(0), "{}", run.stderr);
    assert!(run.stderr.contains("`current.claudine_pidd` is not a member"), "{}", run.stderr);
    assert_eq!(launches(&fixture), 0, "{}", run.stderr);
}

/// The wrapper records its launch model as each attempt's rebuild resolves it,
/// so a model the caller's environment supplies is not a moved launch facet.
#[test]
fn a_harness_memory_file_launches_under_an_ambient_model() {
    let fixture = fixture("memory-harness-model-env", Some(&memory_file("\"60s\"")));
    let run = run_with(&fixture, &[("MODEL", "ambient-model"), ("GOOSE_MODEL", "ambient-goose-model")]);
    assert_eq!(run.code, Some(0), "{}", run.stderr);
    assert_eq!(launches(&fixture), 1, "{}", run.stderr);
}
