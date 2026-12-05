//! A real run shows a tolerated inclusion failure with the same fix a dry run
//! reports: the authored construct, the authored position, and the hint, once,
//! before the provider starts. Applying the fix clears the warning.

use std::fs;

use crate::common::{CliProcessFixture, strip_ansi};

/// A fixture whose `goose` appends one line to the returned marker per launch.
///
/// A built binary, not a script: a `.cmd` shim cannot carry Claudine's prompt
/// argument on Windows.
fn marker_fixture(name: &str) -> (CliProcessFixture, std::path::PathBuf) {
    let fixture = CliProcessFixture::named(name);
    fs::copy(
        biscuit_test_harness::bin_exe!("claudine-fake-goose"),
        fixture.bin_dir().join(format!("goose{}", std::env::consts::EXE_SUFFIX)),
    )
    .expect("the fake provider is built with `test-fixtures`");
    let marker = fixture.cwd().join("provider-launched.txt");
    (fixture, marker)
}

/// The exit status and ANSI-free stderr of `command` over `doc.md`, with how
/// often the provider launched.
fn run(fixture: &CliProcessFixture, marker: &std::path::Path, command: &str) -> (Option<i32>, String, usize) {
    let _ = fs::remove_file(marker);
    let output = fixture
        .command()
        .env("PROVIDER_MARKER", marker)
        .args([command, "--goose", "doc.md"])
        .output()
        .unwrap();
    let launches = fs::read_to_string(marker).map_or(0, |log| log.lines().count());
    (output.status.code(), strip_ansi(&String::from_utf8_lossy(&output.stderr)), launches)
}

/// Runs `command` over `document` and asserts one warning naming `lines`, then
/// that writing `fix` leaves no warning. The fake provider edits nothing, so
/// `inline-compose` exits 1 after the launch.
fn assert_warning_with_fix(name: &str, command: &str, document: &str, lines: &[&str], fix: (&str, &str)) {
    let expected = (Some(i32::from(command == "inline-compose")), 1);
    let (fixture, marker) = marker_fixture(name);
    fs::write(fixture.cwd().join("doc.md"), document).unwrap();
    fs::write(fixture.cwd().join("notes.txt"), "notes\n").unwrap();

    let (code, stderr, launches) = run(&fixture, &marker, command);

    assert_eq!((code, launches), expected, "{stderr}");
    assert_eq!(stderr.matches("■ Warning:").count(), 1, "{stderr}");
    for line in lines {
        assert!(stderr.contains(line), "missing {line:?}: {stderr}");
    }
    assert!(!stderr.contains("system/file/not-readable"), "{stderr}");
    if command == "inline-compose" {
        assert!(stderr.contains("(output/unchanged)"), "the fake provider leaves the body unchanged: {stderr}");
    } else {
        assert!(!stderr.contains("■ Error:"), "{stderr}");
    }

    fs::write(fixture.cwd().join(fix.0), fix.1).unwrap();
    let (code, stderr, launches) = run(&fixture, &marker, command);
    assert_eq!((code, launches), expected, "{stderr}");
    assert!(!stderr.contains("■ Warning:"), "{stderr}");
}

#[test]
fn compose_shows_the_hint_of_a_tolerated_missing_target() {
    assert_warning_with_fix(
        "live-warning-compose",
        "compose",
        "---\nignore_invalid: true\n---\n# Doc\n\n::file ./clip.md\n",
        &[
            "(transclude/missing-file)",
            "File not found: ./clip.md",
            "::file ./clip.md",
            "doc.md:6:1",
            "create clip.md, or correct the `::file` reference",
            "failure: no-match",
        ],
        ("clip.md", "Clip.\n"),
    );
}

#[test]
fn inline_compose_shows_the_hint_of_a_tolerated_section_target() {
    assert_warning_with_fix(
        "live-warning-inline",
        "inline-compose",
        "---\nignore_invalid: true\nprompt: Write it.\nprologue: ./clip.md\n---\n# Doc\n",
        &[
            "(transclude/missing-file)",
            "File not found: ./clip.md",
            "prologue: ./clip.md",
            "doc.md:4:11",
            "create clip.md, or correct the `prologue:` reference",
            "failure: no-match",
        ],
        ("clip.md", "Clip.\n"),
    );
}

#[test]
fn compose_shows_the_hint_of_a_tolerated_unsupported_target() {
    assert_warning_with_fix(
        "live-warning-unsupported",
        "compose",
        "---\nignore_invalid: true\n---\n# Doc\n\n::file ./notes.txt\n",
        &["(transclude/invalid-option)", "Unsupported file type for transclusion", "include a Markdown file"],
        ("doc.md", "---\nignore_invalid: true\n---\n# Doc\n\n::code ./notes.txt\n"),
    );
}
