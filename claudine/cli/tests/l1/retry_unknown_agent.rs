//! A later attempt (a `retry`, or a `proxy` handoff) whose document names
//! only unknown providers is refused before it launches, as a first launch
//! is, instead of launching the previous attempt's provider. A document that
//! names no provider keeps it.

use std::fs;

use crate::common::{CliProcessFixture, strip_ansi};

/// Runs `compose doc.md` over `stack` (a `success:` stack) with a fake Goose
/// that succeeds, and returns the exit success, the launch count, and the
/// stderr.
fn run(name: &str, stack: &str) -> (bool, usize, String) {
    let fixture = CliProcessFixture::named(name);
    fs::copy(
        biscuit_test_harness::bin_exe!("claudine-fake-goose"),
        fixture.bin_dir().join(format!("goose{}", std::env::consts::EXE_SUFFIX)),
    )
    .expect("the fake provider is built with `test-fixtures`");
    fs::write(fixture.cwd().join("target.md"), "---\n---\nTarget.\n").unwrap();
    fs::write(fixture.cwd().join("doc.md"), format!("---\nagent: goose\nsuccess:\n{stack}---\nBody.\n")).unwrap();
    let marker = fixture.cwd().join("provider-launched.txt");
    let output = fixture.command().env("PROVIDER_MARKER", &marker).args(["compose", "doc.md"]).output().unwrap();
    let launches = fs::read_to_string(&marker).map_or(0, |text| text.lines().count());
    (output.status.success(), launches, strip_ansi(&String::from_utf8_lossy(&output.stderr)))
}

#[test]
fn a_later_attempt_naming_only_unknown_providers_is_refused_before_it_launches() {
    let cases = [
        ("scalar", "  - retry: { max_attempts: 1, with: { agent: nosuch } }\n"),
        ("list", "  - retry: { max_attempts: 1, with: { agent: [nosuch] } }\n"),
        ("rewritten", "  - set_frontmatter: [doc.md, agent, nosuch]\n  - retry: 1\n"),
        ("handoff", "  - proxy: { target: ./target.md, with: { agent: nosuch } }\n"),
    ];
    std::thread::scope(|scope| {
        for (name, stack) in cases {
            scope.spawn(move || {
                let (success, launches, stderr) = run(&format!("unknown-agent-{name}"), stack);
                assert!(!success, "{name}: {stderr}");
                assert_eq!(launches, 1, "{name}: {stderr}");
                // A single unknown name is the unknown-agent refusal; a list of
                // them leaves nothing installed to run.
                assert!(stderr.contains("(agent/unknown)") || stderr.contains("(agent/not-installed)"), "{name}: {stderr}");
                assert!(stderr.contains("`nosuch`"), "{name}: {stderr}");
            });
        }
    });
}

#[test]
fn a_later_attempt_naming_no_provider_or_a_known_one_launches() {
    let cases = [
        ("removed", "  - retry: { max_attempts: 1, with: { agent: null } }\n"),
        ("mixed", "  - retry: { max_attempts: 1, with: { agent: [nosuch, goose] } }\n"),
    ];
    std::thread::scope(|scope| {
        for (name, stack) in cases {
            scope.spawn(move || {
                let (success, launches, stderr) = run(&format!("known-agent-{name}"), stack);
                assert!(success, "{name}: {stderr}");
                assert_eq!(launches, 2, "{name}: {stderr}");
            });
        }
    });
}
