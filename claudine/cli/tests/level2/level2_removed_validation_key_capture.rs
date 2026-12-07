//! L2 real-terminal *emulator* capture for the removed validation/handler key
//! diagnostic.
//!
//! Complements `compose_removed_validation_keys.rs` (L1, non-TTY/user-boundary
//! diagnostic) by driving the real `claudine` binary inside real terminal
//! emulators (`tmux` and `WezTerm`) and asserting on the bytes the emulator
//! actually re-rendered. This is the "Level 2 real-terminal capture" the High
//! finding in `claudine/features/2026-06-21-remove-validations/review-2.md`
//! calls for: it proves the styled removed-key diagnostic and its authored
//! source excerpt (the offending key's flagged frontmatter line) render
//! correctly through an emulator, not just that the non-TTY diagnostic string
//! was assembled.
//!
//! - `tmux` (portable, headless): the visible-text and SGR contract — the
//!   classified header, the offending `pre_checks` key, and the excerpt row
//!   of its authored line all reach the pane, and SGR escapes prove a genuine
//!   styled real-terminal capture.
//! - `WezTerm`: the entry and its excerpt row re-render through a real
//!   emulator, and `frame.raw` carries SGR escapes.
//!
//! Skip-clean via `Harness::available()`; `BISCUIT_TEST_LEVEL_REQUIRED=2`
//! turns a missing backend into a hard failure. Run via `just test-l2`.

#[allow(deprecated)]
use assert_cmd::cargo::cargo_bin;
use biscuit_test_harness::tmux::TmuxHarness;
use biscuit_test_harness::wezterm::WezTermHarness;
use biscuit_test_harness::{CapturedFrame, TerminalHarness};
use serial_test::serial;
use std::fs;
use std::time::{Duration, Instant};
use test_toolkit::{Backend, Level, require_level};

use crate::common;
use common::{
    TestWorkspace, assert_row_is_styled, augmented_path, clear_no_color, write_executable,
};

/// Removed-key fixture exercising the excerpt surface. `pre_checks` is a
/// retired validation/handler key, so `compose` fails fast with the
/// `RemovedValidationKey` diagnostic during prepare — before the provider is
/// ever launched.
const REMOVED_KEY_FIXTURE: &str = "---\npre_checks:\n  - command: test\n---\nBody\n";

/// The entry's excerpt row: the offending key's authored line, flagged.
const EXCERPT_ROW: &str = "▶ pre_checks:";

/// The last flagged row of the excerpt, the removed key's value.
const LAST_FLAGGED_ROW: &str = "▶   - command: test";

/// A staged workspace with a minimal config (so the first-run wizard never
/// intercepts), a `goose` provider stub on `PATH` (so resolution succeeds up to
/// the point the removed-key scan fires — matching the L1
/// `compose_removed_validation_keys.rs` driver), and the fixture document.
struct Staged {
    workspace: TestWorkspace,
    doc: std::path::PathBuf,
    /// Augmented `PATH` string pointing at the stub `bin` dir, kept alive for
    /// the lifetime of the staging so the harness command can resolve `goose`.
    path: String,
    home: String,
}

fn stage() -> Staged {
    let workspace = TestWorkspace::named("claudine-removed-key-l2");
    let bin_dir = workspace.path().join("bin");
    fs::create_dir_all(&bin_dir).unwrap();

    // Minimal config so the first-run setup wizard does not intercept.
    let claudine_dir = workspace.path().join(".claudine");
    fs::create_dir_all(&claudine_dir).unwrap();
    fs::write(claudine_dir.join("config.yaml"), "{}").unwrap();

    // Provider stub: present for resolution, never launched — the removed-key
    // scan fires during prepare, before the provider spawns.
    write_executable(&bin_dir.join("goose"), "#!/bin/sh\nexit 0\n");

    let doc = workspace.path().join("doc.md");
    fs::write(&doc, REMOVED_KEY_FIXTURE).unwrap();

    let path = augmented_path(&bin_dir)
        .to_string_lossy()
        .into_owned();
    let home = workspace.path().to_string_lossy().into_owned();

    Staged {
        workspace,
        doc,
        path,
        home,
    }
}

/// Poll the pane until `marker` (after escape stripping) appears, returning the
/// frame that first contains it. Panics on timeout.
fn wait_for_pane_marker(harness: &mut TmuxHarness, marker: &str, deadline: Duration) -> CapturedFrame {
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

/// The removed-key diagnostic, rendered through a real terminal emulator, shows
/// the styled `parameters/removed` entry, names the offending `pre_checks` key,
/// and excerpts the key's authored frontmatter line, flagged, under the
/// location that names its file line.
#[test]
#[serial(level2_terminal)]
fn level2_tmux_removed_key_renders_styled_diagnostic_with_yaml() {
    require_level!(Level::L2, TmuxHarness::available(), Backend::Tmux);

    let mut harness = TmuxHarness::shared_or_spawn().expect("tmux harness");
    // This fixture asserts a *colored* surface under `FORCE_COLOR=1`, which an
    // ambient `NO_COLOR` out-votes — see `common::clear_no_color`.
    clear_no_color(&mut harness);
    let staged = stage();
    let claudine = cargo_bin("claudine").display().to_string();

    harness.send_text(b"clear\n").expect("clear pane");
    let _ = biscuit_test_harness::wait_for_prompt(&mut harness);
    harness
        .send_text(format!("cd {}\n", staged.workspace.path().display()).as_bytes())
        .expect("cd into workspace");
    let _ = biscuit_test_harness::wait_for_prompt(&mut harness);

    let cmd = format!("{claudine} compose --goose {}", staged.doc.display());
    harness
        .send_command_with_env(
            &cmd,
            &[
                ("HOME", staged.home.as_str()),
                ("PATH", staged.path.as_str()),
                ("FORCE_COLOR", "1"),
                // Deterministic width so the YAML block is not soft-wrapped.
                ("COLUMNS", "100"),
            ],
        )
        .expect("send compose --goose");

    // The excerpt's last flagged row proves the full diagnostic + excerpt
    // rendered.
    let frame = wait_for_pane_marker(&mut harness, LAST_FLAGGED_ROW, Duration::from_secs(15));

    // Visible-text contract (assert on `plain`): the classified header, the
    // offending removed key, and the lifecycle-event replacement guidance.
    // The pane draws inline code as styling, without its backticks.
    assert!(
        frame.plain.contains("(parameters/removed)"),
        "the entry header must carry its classification.\nplain:\n{}",
        frame.plain,
    );
    assert!(
        frame.plain.contains("Removed Parameter: pre_checks") && frame.plain.contains("pre_checks has been removed."),
        "diagnostic must carry the removed-key title and statement.\nplain:\n{}",
        frame.plain,
    );
    assert!(
        frame.plain.contains("pre_checks"),
        "diagnostic must name the offending removed key `pre_checks`.\nplain:\n{}",
        frame.plain,
    );
    assert!(
        frame.plain.contains("Run checks in the initialize or start lifecycle event instead."),
        "diagnostic must carry the lifecycle-event replacement guidance.\nplain:\n{}",
        frame.plain,
    );

    // The excerpt flags the offending key's authored line once, below the
    // location naming its file line (the frontmatter opener is line 1), with
    // no line-number gutter.
    let rows: Vec<&str> = frame.plain.lines().map(str::trim).collect();
    let location = rows.iter().position(|row| *row == "┃ doc.md:2");
    let flagged: Vec<usize> = rows.iter().enumerate().filter(|(_, row)| row.contains(EXCERPT_ROW)).map(|(at, _)| at).collect();
    assert!(
        matches!((location, flagged.as_slice()), (Some(location), [flagged]) if location < *flagged)
            && rows.iter().filter(|row| **row == "┃ doc.md:2").count() == 1,
        "the authored `pre_checks:` line must be flagged once below `doc.md:2`.\nplain:\n{}",
        frame.plain,
    );
    assert!(
        !frame.plain.contains('│'),
        "a placed excerpt has no line-number gutter.\nplain:\n{}",
        frame.plain,
    );

    // Styling contract, anchored on the offending YAML row. A bare
    // `frame.raw.contains(ESC)` is satisfied by any escape anywhere in the pane
    // — a colored shell prompt included — so it can hold on a run that rendered
    // the diagnostic with no styling at all.
    assert_row_is_styled(
        &frame.raw,
        "pre_checks:",
        "removed-validation-key diagnostic (tmux)",
    );
}

/// WezTerm re-renders the entry's authored source excerpt. The excerpt is
/// gated on TTY output, but `FORCE_COLOR=1` forces the render path even
/// through the `2>&1 | sed` pipe that keeps the entry within WezTerm's short
/// visible pane.
#[test]
#[serial(level2_terminal)]
fn level2_wezterm_removed_key_renders_yaml_codeblock() {
    require_level!(Level::L2, WezTermHarness::available(), Backend::WezTerm);

    let mut harness = WezTermHarness::shared_or_spawn().expect("attach/spawn WezTerm");
    // This fixture asserts a *colored* surface under `FORCE_COLOR=1`, which an
    // ambient `NO_COLOR` out-votes — see `common::clear_no_color`.
    clear_no_color(&mut harness);
    let staged = stage();
    let claudine = cargo_bin("claudine").display().to_string();

    harness.send_text(b"clear\n").expect("clear pane");
    let _ = biscuit_test_harness::wait_for_prompt(&mut harness);
    harness
        .send_text(format!("cd {}\n", staged.workspace.path().display()).as_bytes())
        .expect("cd into workspace");
    let _ = biscuit_test_harness::wait_for_prompt(&mut harness);

    let cmd = format!(
        "{claudine} compose --goose {} 2>&1 | sed -n '1,80p'",
        staged.doc.display()
    );
    harness
        .send_command_with_env(
            &cmd,
            &[
                ("HOME", staged.home.as_str()),
                ("PATH", staged.path.as_str()),
                ("FORCE_COLOR", "1"),
                ("COLUMNS", "100"),
            ],
        )
        .expect("send compose --goose");
    let _ = biscuit_test_harness::wait_for_prompt(&mut harness);
    std::thread::sleep(Duration::from_millis(400));

    let frame = harness.capture().expect("capture failed");

    // Visible-text contract: the offending `pre_checks:` key line is excerpted
    // in the re-rendered pane.
    assert!(
        frame.plain.contains(EXCERPT_ROW),
        "the entry must excerpt the authored offending key line `pre_checks:`.\nplain:\n{}",
        frame.plain,
    );

    // Styling contract: WezTerm re-rendered a *styled* surface, proving a
    // genuine real-terminal capture rather than a plain string.
    assert!(
        frame.raw.contains('\u{1b}'),
        "expected the entry to carry styling (escape sequences) \
         through WezTerm.\nraw:\n{}",
        frame.raw,
    );
}
