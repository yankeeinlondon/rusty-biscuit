//! Level 2 real-terminal capture for the `$schema` parse (`SchemaParse`) report.
//!
//! Drives `claudine compose` through a real tmux pane against a prompt whose
//! inline `$schema` mapping has a grammar error (a `,` constraint separator
//! where `;` is required) and asserts the user-visible diagnostic — the
//! coded entry, its marked declaration between the neighboring frontmatter
//! lines, and the prompt location — reaches the rendered terminal surface
//! with styling.

#[allow(deprecated)]
use assert_cmd::cargo::cargo_bin;
use biscuit_test_harness::tmux::TmuxHarness;
use biscuit_test_harness::{CapturedFrame, TerminalHarness};
use serial_test::serial;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use test_toolkit::{Backend, Level, require_level};

use crate::common;
use common::{
    TestWorkspace, assert_row_is_styled, augmented_path, clear_no_color, write_executable,
};

// A bad constraint separator (`,` instead of `;`) in the `spec` type string is
// a grammar error attributed to `$schema.spec`, on file line 3.
const SCHEMA_DOC: &str = "\
---
$schema:
    spec: file(required, match(**/*spec*.md))
spec: \"x\"
---
Plan.
";

struct Staged {
    workspace: TestWorkspace,
    bin_dir: PathBuf,
    doc: PathBuf,
    launch_count: PathBuf,
}

fn stage(name: &str) -> Staged {
    let workspace = TestWorkspace::named(name);
    let bin_dir = workspace.path().join("bin");
    fs::create_dir_all(&bin_dir).unwrap();

    let claudine_dir = workspace.path().join(".claudine");
    fs::create_dir_all(&claudine_dir).unwrap();
    fs::write(claudine_dir.join("config.yaml"), "{}").unwrap();

    let launch_count = workspace.path().join("provider-launched.txt");
    write_provider_stub(&bin_dir);

    let doc = workspace.path().join("plan.md");
    fs::write(&doc, SCHEMA_DOC).unwrap();

    Staged {
        workspace,
        bin_dir,
        doc,
        launch_count,
    }
}

fn write_provider_stub(bin_dir: &Path) {
    let script = "#!/bin/sh\nprintf launched >> \"$CLAUDINE_PROVIDER_LAUNCH_COUNT\"\nexit 0\n";
    write_executable(&bin_dir.join("goose"), script);
}

fn wait_for_pane_marker(
    harness: &mut TmuxHarness,
    marker: &str,
    deadline: Duration,
) -> CapturedFrame {
    let stop = Instant::now() + deadline;
    loop {
        let frame = harness.capture().expect("capture pane");
        if frame.plain.contains(marker) {
            return frame;
        }
        if Instant::now() >= stop {
            panic!(
                "marker {marker:?} did not appear within {deadline:?}.\nplain:\n{}",
                frame.plain
            );
        }
        harness.settle();
    }
}

fn capture_command(harness: &mut TmuxHarness, staged: &Staged) -> CapturedFrame {
    // This fixture runs under `FORCE_COLOR=1`, which an ambient `NO_COLOR` would
    // out-vote — see `common::clear_no_color`.
    clear_no_color(harness);

    let claudine = cargo_bin("claudine").display().to_string();
    let home = staged.workspace.path().to_string_lossy().into_owned();
    let path = augmented_path(&staged.bin_dir);
    let path = path.to_string_lossy().into_owned();
    let launch_count = staged.launch_count.to_string_lossy().into_owned();

    harness.send_text(b"clear\n").expect("clear pane");
    let _ = biscuit_test_harness::wait_for_prompt(harness);

    harness
        .send_text(format!("cd {}\n", staged.workspace.path().display()).as_bytes())
        .expect("cd into workspace");
    let _ = biscuit_test_harness::wait_for_prompt(harness);

    let cmd = format!("{claudine} compose --goose {}", staged.doc.display());
    harness
        .send_command_with_env(
            &cmd,
            &[
                ("HOME", home.as_str()),
                ("PATH", path.as_str()),
                ("FORCE_COLOR", "1"),
                ("COLUMNS", "100"),
                ("CLAUDINE_PROVIDER_LAUNCH_COUNT", launch_count.as_str()),
            ],
        )
        .expect("send claudine command");

    let frame = wait_for_pane_marker(harness, "▶     spec: file(required, match(**/*spec*.md))", Duration::from_secs(15));
    let _ = biscuit_test_harness::wait_for_prompt(harness);
    frame
}

#[test]
#[serial(level2_terminal)]
fn level2_schema_parse_renders_authored_line_in_tmux() {
    require_level!(Level::L2, TmuxHarness::available(), Backend::Tmux);

    let mut harness = TmuxHarness::shared_or_spawn().expect("tmux harness");
    let staged = stage("claudine-schema-parse-l2");
    let frame = capture_command(&mut harness, &staged);

    for needle in [
        "is not what the grammar takes at that place",
        "┃ - ;",
        "┃ - )",
        "constraint list",
        "spec",
        "┃ plan.md",
    ] {
        assert!(
            frame.plain.contains(needle),
            "schema-parse diagnostic missing {needle:?}.\nplain:\n{}",
            frame.plain
        );
    }

    assert!(frame.plain.contains("■ Error: Malformed Schema: spec (schema/malformed)"), "{}", frame.plain);
    let marked: Vec<&str> = frame.plain.lines().map(str::trim_start).filter(|line| line.starts_with("┃  ▶")).map(str::trim_end).collect();
    assert_eq!(marked, ["┃  ▶     spec: file(required, match(**/*spec*.md))"], "only the authored line is marked: {}", frame.plain);
    let rows: Vec<&str> = frame.plain.lines().filter_map(|line| line.trim_start().strip_prefix('┃'))
        .map(str::trim_end).filter(|row| !row.is_empty()).collect();
    let link = rows.iter().position(|row| *row == " plan.md").unwrap_or_else(|| panic!("no location link: {}", frame.plain));
    assert_eq!(
        rows[link + 1..],
        ["    ---", "    $schema:", "  ▶     spec: file(required, match(**/*spec*.md))", "    spec: \"x\"", "    ---"],
        "the declaration sits between the frontmatter lines beside it: {}", frame.plain
    );
    assert!(!frame.plain.lines().any(|line| line.trim_start().trim_start_matches('┃').trim() == "^"),
        "a highlighted excerpt has no caret: {}", frame.plain);
    assert_row_is_styled(&frame.raw, "■ Error", "schema-parse marker");
    assert!(
        !staged.launch_count.exists(),
        "schema parse error should fail before provider launch"
    );
}
