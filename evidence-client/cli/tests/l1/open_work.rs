//! L1 tests of the `open-work` commands' own inputs and refusals. What they
//! read and derive is the library's (`lib/tests/l1/open_work.rs`).

use std::process::Output;

use crate::producers::Host;

const COMMIT: &str = "2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b";

#[track_caller]
fn refused(output: &Output, code: i32, detail: &str) {
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(code), "{stderr}");
    assert!(stderr.contains(detail), "{stderr}");
    assert!(output.stdout.is_empty());
}

#[test]
fn every_open_work_command_refuses_while_the_authority_is_unavailable() {
    let host = Host::new();
    let repo = biscuit_test_harness::manifest_dir!().join("../..").display().to_string();
    let out = host.path("open.json");
    let read = host.run(&["open-work", "read", "--head", COMMIT, "--repo", &repo, "--out", &out.display().to_string()]);
    refused(&read, 7, "open-work read refused: the evidence authority is paused");
    assert!(!out.exists());
    let start = host.run(&["open-work", "start-at", "--environment", "wsl2-ubuntu", "--commit", COMMIT, "--repo", &repo]);
    refused(&start, 7, "open-work start-at refused: the evidence authority is paused");
    let advance = host.run(&["open-work", "advance", "--head", COMMIT, "--repo", &repo]);
    refused(&advance, 2, "a protected write requires the EVIDENCE_R2_* writer credential");
}

#[test]
fn open_work_arguments_are_checked_before_anything_is_read() {
    let host = Host::new();
    let repo = host.repo().display().to_string();
    let out = host.path("open.json").display().to_string();
    let read = |head: &str, event: &str| host.run(&["open-work", "read", "--head", head, "--event", event, "--repo", &repo, "--out", &out]);
    refused(&read("main", "push"), 2, "--head \"main\" is not a 40-digit lowercase commit ID");
    refused(&read(COMMIT, "tag"), 2, "--event \"tag\" is not one of");
    let start = |environment: &str, commit: &str| {
        host.run(&["open-work", "start-at", "--environment", environment, "--commit", commit, "--repo", &repo])
    };
    refused(&start("solaris", COMMIT), 2, "solaris");
    refused(&start("wsl2-ubuntu", "2B2B"), 2, "--commit \"2B2B\" is not a 40-digit");
}
