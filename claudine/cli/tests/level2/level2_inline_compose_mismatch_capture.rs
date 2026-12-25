//! L2 real-terminal *emulator* capture for the inline-compose / sequence
//! mismatch diagnostic.
//!
//! Complements `level1_inline_compose_mismatch_pty.rs` (raw PTY, authoritative
//! for the exact emitted SGR + OSC 8 bytes) by driving the real `claudine`
//! binary inside real terminal emulators (`tmux` and `WezTerm`) and asserting
//! on the surface the emulator actually re-rendered. This is the "Level 2
//! real-terminal capture" the second High finding in
//! `claudine/fixes/2026-06-06-inline-sequence/review-2.md` calls for: it proves
//! the styled diagnostic and the linked document render correctly through an
//! emulator, not just that the string was assembled.
//!
//! - `tmux` (portable, headless): the visible text and SGR contract.
//! - `WezTerm`: the entry re-renders with styling through a real emulator.
//!   (OSC 8 + cyan-SGR fidelity for this error is asserted by the L1 PTY test,
//!   which reads the full raw transcript.)
//!
//! The authored `sequence` key is what makes the document a sequence, so the
//! entry marks it, with its value, between the frontmatter lines beside it;
//! the former full YAML appendix is gone, as the L1 PTY test also asserts.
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
use common::{TestWorkspace, assert_row_is_styled, clear_no_color};

/// Mismatch fixture exercising the YAML fidelity surface (comment, anchor +
/// alias, block scalar, non-canonical order). Both `prompt` and `sequence` are
/// non-null, so this is an inline-compose / sequence mismatch.
const MISMATCH_FIXTURE: &str = "---\n# leading comment\nsequence: &seq\n  - name: Hello\n  - name: Goodbye\nprompt: |-\n  multi\n  line\nalias: *seq\n---\nbody\n";

/// A compact mismatch fixture. Used by the WezTerm test so the full entry
/// stays within the visible pane (the capture has no scrollback).
const MINIMAL_FIXTURE: &str = "---\nprompt: Do something\nsequence: []\n---\nbody\n";

/// A staged workspace with a minimal config (so the first-run wizard never
/// intercepts) and the mismatch fixture document.
struct Staged {
    workspace: TestWorkspace,
    doc: std::path::PathBuf,
}

fn stage(fixture: &str) -> Staged {
    let workspace = TestWorkspace::named("claudine-inline-mismatch-l2");
    let claudine_dir = workspace.path().join(".claudine");
    fs::create_dir_all(&claudine_dir).unwrap();
    fs::write(claudine_dir.join("config.yaml"), "{}").unwrap();

    let doc = workspace.path().join("doc.md");
    fs::write(&doc, fixture).unwrap();

    Staged { workspace, doc }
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

/// The mismatch diagnostic, rendered through a real terminal emulator, shows
/// the styled classified entry, the linked document, and the authored
/// `sequence` key marked between its neighbors, and no YAML appendix.
#[test]
#[serial(level2_terminal)]
fn level2_tmux_mismatch_renders_styled_diagnostic_with_yaml() {
    require_level!(Level::L2, TmuxHarness::available(), Backend::Tmux);

    let mut harness = TmuxHarness::shared_or_spawn().expect("tmux harness");
    // This fixture asserts a *colored* surface under `FORCE_COLOR=1`, which an
    // ambient `NO_COLOR` out-votes — see `common::clear_no_color`.
    clear_no_color(&mut harness);
    let staged = stage(MISMATCH_FIXTURE);
    let home = staged.workspace.path().to_string_lossy().into_owned();
    let claudine = cargo_bin("claudine").display().to_string();

    harness.send_text(b"clear\n").expect("clear pane");
    let _ = biscuit_test_harness::wait_for_prompt(&mut harness);
    harness
        .send_text(format!("cd {}\n", staged.workspace.path().display()).as_bytes())
        .expect("cd into workspace");
    let _ = biscuit_test_harness::wait_for_prompt(&mut harness);

    let cmd = format!("{claudine} inline-compose {}", staged.doc.display());
    harness
        .send_command_with_env(
            &cmd,
            &[
                ("HOME", home.as_str()),
                ("FORCE_COLOR", "1"),
                // Deterministic width so the YAML block is not soft-wrapped.
                ("COLUMNS", "100"),
            ],
        )
        .expect("send inline-compose");

    // The remedy is the entry's last sentence of prose, so it proves the entry
    // rendered. The pane draws inline code as styling, without its backticks.
    let frame = wait_for_pane_marker(
        &mut harness,
        "Run it with claudine sequence instead.",
        Duration::from_secs(15),
    );

    // Visible-text contract (assert on `plain`): the classified entry explains
    // the conflict, directs the user to `claudine sequence`, and identifies the
    // document.
    assert!(
        frame.plain.contains("(command/invalid-value)"),
        "the entry header must carry its classification.\nplain:\n{}",
        frame.plain,
    );
    let flat = frame.plain.split_whitespace().filter(|word| *word != "┃").collect::<Vec<_>>().join(" ");
    assert!(
        flat.contains("its sequence key makes it an inline sequence"),
        "the entry must name the authored `sequence` key.\nplain:\n{}",
        frame.plain,
    );
    assert!(
        frame.plain.contains("claudine sequence"),
        "diagnostic must direct the user to `claudine sequence`.\nplain:\n{}",
        frame.plain,
    );
    assert!(
        frame.plain.contains("doc.md"),
        "the linked document name must be visible.\nplain:\n{}",
        frame.plain,
    );
    // The authored `sequence` key and its value are marked, with the two
    // frontmatter lines on each side and the line link; nothing proves a
    // column, so there is no caret, and the rest of the block stays out.
    let rows: Vec<&str> = frame.plain.lines().filter_map(|line| line.trim_start().strip_prefix('┃'))
        .map(|row| row.strip_prefix(' ').unwrap_or(row).trim_end()).collect();
    let link = rows.iter().position(|row| row.ends_with("doc.md:3")).unwrap_or_else(|| panic!("no location link.\nplain:\n{}", frame.plain));
    assert_eq!(
        rows[link + 1..],
        ["  ---", "  # leading comment", "▶ sequence: &seq", "▶   - name: Hello", "▶   - name: Goodbye", "  prompt: |-", "    multi"],
        "the authored `sequence` excerpt.\nplain:\n{}",
        frame.plain,
    );
    for fragment in ["line", "alias: *seq"] {
        assert!(
            !rows[link + 1..].iter().any(|row| row.trim() == fragment),
            "frontmatter outside the context (`{fragment}`) is not shown.\nplain:\n{}",
            frame.plain,
        );
    }

    // Styling contract, anchored on the diagnostic's own row. A bare
    // `frame.raw.contains(ESC)` is satisfied by any escape anywhere in the pane
    // — a colored shell prompt included — so it can hold on a run that rendered
    // the diagnostic with no styling at all.
    assert_row_is_styled(
        &frame.raw,
        "claudine sequence",
        "inline-mismatch diagnostic (tmux)",
    );
}

/// WezTerm re-renders the styled mismatch entry. OSC 8 link fidelity is
/// asserted by the L1 PTY test instead.
#[test]
#[serial(level2_terminal)]
fn level2_wezterm_mismatch_renders_yaml_codeblock() {
    require_level!(Level::L2, WezTermHarness::available(), Backend::WezTerm);

    let mut harness = WezTermHarness::shared_or_spawn().expect("attach/spawn WezTerm");
    // This fixture asserts a *colored* surface under `FORCE_COLOR=1`, which an
    // ambient `NO_COLOR` out-votes — see `common::clear_no_color`.
    clear_no_color(&mut harness);
    let staged = stage(MINIMAL_FIXTURE);
    let home = staged.workspace.path().to_string_lossy().into_owned();
    let claudine = cargo_bin("claudine").display().to_string();

    harness.send_text(b"clear\n").expect("clear pane");
    let _ = biscuit_test_harness::wait_for_prompt(&mut harness);
    harness
        .send_text(format!("cd {}\n", staged.workspace.path().display()).as_bytes())
        .expect("cd into workspace");
    let _ = biscuit_test_harness::wait_for_prompt(&mut harness);

    let cmd = format!(
        "{claudine} inline-compose {} 2>&1 | sed -n '1,80p'",
        staged.doc.display()
    );
    harness
        .send_command_with_env(
            &cmd,
            &[
                ("HOME", home.as_str()),
                ("FORCE_COLOR", "1"),
                ("COLUMNS", "100"),
            ],
        )
        .expect("send inline-compose");
    let _ = biscuit_test_harness::wait_for_prompt(&mut harness);
    std::thread::sleep(Duration::from_millis(400));

    let frame = harness.capture().expect("capture failed");

    // Visible-text contract: the classified entry, its guidance, and the
    // marked `sequence` key reach the re-rendered pane, and no YAML appendix
    // follows it.
    assert!(
        frame.plain.contains("(command/invalid-value)"),
        "the entry header must carry its classification.\nplain:\n{}",
        frame.plain,
    );
    assert!(
        frame.plain.contains("claudine sequence"),
        "the entry must direct the user to `claudine sequence`.\nplain:\n{}",
        frame.plain,
    );
    assert!(
        frame.plain.contains("▶ sequence: []"),
        "the authored `sequence` key is marked.\nplain:\n{}",
        frame.plain,
    );
    assert_eq!(
        frame.plain.matches("prompt: Do something").count(),
        1,
        "the neighboring line is context, shown once with no appendix.\nplain:\n{}",
        frame.plain,
    );

    // Styling contract: WezTerm re-rendered a *styled* surface, proving a
    // genuine real-terminal capture rather than a plain string.
    assert!(
        frame.raw.contains('\u{1b}'),
        "expected the entry to carry styling (escape sequences) through \
         WezTerm.\nraw:\n{}",
        frame.raw,
    );
}
