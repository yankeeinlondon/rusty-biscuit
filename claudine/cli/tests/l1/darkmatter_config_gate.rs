//! Darkmatter's user configuration at Claudine's startup: a file that does not
//! load stops the run before any provider launches or command runs, with a
//! located error; a missing file is created at its defaults and reported once,
//! by the run that created it.
//!
//! The provider is the compiled `claudine-fake-goose` in its marker mode (one
//! line per launch in `PROVIDER_MARKER`), and the document's frontmatter
//! command is the compiled `claudine-argv-recorder`, so a run that composed or
//! launched anything leaves a record.

use std::fs;

use test_toolkit::argv_recorder::ARGV_RECORDER_FILE;

use crate::common::{self, CliProcessFixture};

const DOCUMENT: &str = "---\nprompt: Say hello\nprobe: \"$(argv-recorder ran)\"\n---\nHello.\n";

struct Run {
    success: bool,
    stderr: String,
    launches: usize,
    commands_ran: bool,
}

/// Composes the document with `args` before the file; the user's permissions
/// approve its command where the fixture keeps a user configuration.
fn run(fixture: &CliProcessFixture, args: &[&str]) -> Run {
    run_document(fixture, DOCUMENT, args)
}

/// [`run`] over `document` instead of [`DOCUMENT`].
fn run_document(fixture: &CliProcessFixture, document: &str, args: &[&str]) -> Run {
    let suffix = std::env::consts::EXE_SUFFIX;
    for (binary, name) in [
        (biscuit_test_harness::bin_exe!("claudine-fake-goose"), "goose"),
        (biscuit_test_harness::bin_exe!("claudine-argv-recorder"), "argv-recorder"),
    ] {
        fs::copy(binary, fixture.bin_dir().join(format!("{name}{suffix}")))
            .expect("fixture binaries are built with `test-fixtures`");
    }
    let text = document;
    let document = fixture.cwd().join("hello.md");
    fs::write(&document, text).unwrap();
    let marker = fixture.cwd().join("provider-runs.log");
    let records = fixture.cwd().join("argv.bin");
    let output = fixture
        .command()
        .env("PROVIDER_MARKER", &marker)
        .env(ARGV_RECORDER_FILE, &records)
        .args(["compose", "--goose"])
        .args(args)
        .arg(&document)
        .output()
        .unwrap();
    Run {
        success: output.status.success(),
        stderr: common::strip_ansi(&String::from_utf8_lossy(&output.stderr)),
        launches: fs::read_to_string(&marker).map_or(0, |log| log.lines().count()),
        commands_ran: records.exists(),
    }
}

#[test]
fn a_user_file_that_does_not_load_stops_before_anything_is_dispatched() {
    let fixture = CliProcessFixture::named("dm-config-broken");
    fixture.seed_user_config();
    let config = fixture.home().join(".darkmatter.yaml");
    fs::write(&config, "register: []\nnot-a-setting: 1\n").unwrap();

    let run = run(&fixture, &[]);

    assert!(!run.success, "{}", run.stderr);
    assert_eq!(run.launches, 0, "no provider launched");
    assert!(!run.commands_ran, "no command ran");
    let location = format!("{}:2:16", biscuit_file::to_forward_slash_string(&config));
    let message = common::report_words(&run.stderr).replace('\\', "/");
    let squeezed: String = message.split_whitespace().collect();
    let location: String = location.split_whitespace().collect();
    assert!(message.contains("(config/invalid-value)"), "{}", run.stderr);
    assert!(squeezed.contains(&location), "file, line, and column: {}", run.stderr);
}

#[test]
fn a_missing_user_file_is_created_at_its_defaults_and_reported_once() {
    let fixture = CliProcessFixture::named("dm-config-missing");
    fixture.seed_user_config();
    let fixture = fixture.without_darkmatter_config();
    let config = fixture.home().join(".darkmatter.yaml");

    // The created defaults pre-approve no command and `--yolo` approves none,
    // so this document runs none.
    let document = "---\nprompt: Say hello\n---\nHello.\n";
    let first = run_document(&fixture, document, &["--yolo"]);
    let second = run_document(&fixture, document, &["--yolo"]);

    assert!(first.success, "{}", first.stderr);
    assert_eq!(first.launches, 1);
    assert_eq!(first.stderr.matches("created").count(), 1, "{}", first.stderr);
    assert!(first.stderr.contains(&config.display().to_string()), "{}", first.stderr);
    assert!(!first.stderr.contains("does not exist"), "{}", first.stderr);
    let text = fs::read_to_string(&config).expect("the created user file");
    assert!(text.contains("permissions:") && text.contains("register: []"), "{text}");
    assert!(second.success, "{}", second.stderr);
    assert!(!second.stderr.contains("created"), "only the creating run reports it: {}", second.stderr);
}
