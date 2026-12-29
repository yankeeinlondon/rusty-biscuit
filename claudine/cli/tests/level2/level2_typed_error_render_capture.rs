//! Level 2 real-terminal capture for typed error propagation.
//!
//! Feature: `claudine/features/2026-07-13-error-propogation/` (Phase 7).
//!
//! Drives the real `claudine` binary through real terminal panes and asserts
//! the property the feature exists to deliver: **a typed failure reaches the
//! user as a rendered `StatusBlock`, not the generic `Error:` line**. Tmux
//! provides portable route and automatic-color coverage; WezTerm verifies
//! automatic OSC 8 selection in a terminal known to advertise it.
//!
//! ## Why these need a terminal
//!
//! `effective_diagnostic_render.rs` already proves the block renders headlessly.
//! What it cannot prove is the part whose contract *is* the terminal: that the
//! block survives a real TTY with its red SGR and OSC 8 link intact, and that
//! the same information still arrives when `NO_COLOR` suppresses both. Those are
//! different code paths (`ColorDepth` resolution and the walker's
//! `strip_escape_codes` pass), and only a real pane exercises them.
//!
//! ## What each route pins
//!
//! Alongside the rendering, every route re-asserts the three properties
//! `characterization_error_routes.rs` froze in Phase 1 — **exit code**,
//! **lifecycle event order**, and **exactly-once emission** — so an L2 rendering
//! change cannot quietly perturb them. The exit code is read back through the
//! pane (`; echo RC[$?]`) rather than from a child handle, because the whole
//! point is to observe what the interactive surface actually did.
//!
//! ## Assertion style
//!
//! Snapshots assert **actionable content** — the authored reference, the
//! document, the contract that was violated — never a `to_string()` substring.
//! Colour is asserted on the block's specific red triple (`251;44;54`) in both
//! semicolon and ITU colon forms; a broad `38;2;` match is deliberately avoided
//! because it also matches the blue OSC 8 link and would pass on a block that
//! rendered no red at all.

#[allow(deprecated)]
use assert_cmd::cargo::cargo_bin;
use biscuit_test_harness::tmux::TmuxHarness;
use biscuit_test_harness::wezterm::WezTermHarness;
use biscuit_test_harness::{CapturedFrame, TerminalHarness};
use serial_test::serial;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use test_toolkit::{Backend, Level, require_level};

use crate::common;
use common::{TestWorkspace, augmented_path, clear_no_color, write, write_executable};

// --- Fixtures -------------------------------------------------------------

/// Route 1 — the motivating incident. `initialize` proxies to a target that does
/// not exist; `composition::resolve_proxy_target` probes existence and returns a
/// typed `HarnessError::PathResolutionFailed`, which the composition wrapper
/// carries as `#[source]`.
const INITIALIZE_PROXY_DOC: &str = "\
---
title: initialize proxy
initialize:
  - {append_line: [\"events.log\", \"initialize\"]}
  - {proxy: \"no/such/target.md\"}
start:
  - {append_line: [\"events.log\", \"start\"]}
failure:
  - {append_line: [\"events.log\", \"failure\"]}
finalize:
  - {append_line: [\"events.log\", \"finalize\"]}
---
Body
";

/// Route 2 — proxy hand-off from a terminal (`failure`) event. Since the
/// file-resolution feature converged the proxy routes, terminal-control dispatch
/// resolves the target through the same existence-checking `resolve_proxy_target`
/// as the initialize route, so a missing target fails *at* resolution. The
/// terminal lifecycle still runs to `finalize` (the abort path fires `finalize`
/// once before propagating), so this route keeps its full `start`/`failure`/
/// `finalize` marker sequence while now failing with the shared
/// `sequence/missing-file` entry before any adopted-document read.
const TERMINAL_PROXY_DOC: &str = "\
---
title: failure proxy
start:
  - {append_line: [\"events.log\", \"start\"]}
failure:
  - {append_line: [\"events.log\", \"failure\"]}
  - {proxy: \"no/such/target.md\"}
finalize:
  - {append_line: [\"events.log\", \"finalize\"]}
---
Body
";

/// Route 4 — a schema-validation failure. `reviewers` is declared `number` and
/// supplied as a string.
///
/// The value is deliberately **present**: a required-*missing* value opens the
/// biscuit-tui prompt loop on a real TTY (that is the whole point of the loop),
/// which would hang this capture rather than render a block. A type violation on
/// a supplied value fails validation outright, so it is the schema shape that
/// has a non-interactive rendering contract to assert.
const SCHEMA_FAILURE_DOC: &str = "\
---
title: schema failure
$schema:
    reviewers: \"number(required)\"
reviewers: \"not-a-number\"
---
Body
";

/// Route 5 — a Darkmatter transclusion failure. `::file` names a chapter that
/// does not exist. The Claudine wrapper must preserve the classified
/// reference and its source evidence.
const TRANSCLUSION_DOC: &str = "\
---
title: transclusion
---
::file ./missing-chapter.md
";

/// Route 6 — harness pre-flight failure. A blacklisted `::shell` directive is
/// rejected before `start`, carrying a typed `HarnessError`.
const PREFLIGHT_SHELL_DOC: &str = "\
---
title: preflight shell denial
start:
  - {append_line: [\"events.log\", \"start\"]}
---

::shell rm -rf /
";

/// Route 7's document is irrelevant — the failure is an argument-shape rejection
/// that never reaches composition.
const TRIVIAL_DOC: &str = "\
---
title: trivial
---
Body
";

const ERROR_HEADING: &str = "■ Error:";
const BODY_GUTTER: char = '┃';

/// The block header's red, as truecolor SGR. Asserted in every form a terminal
/// may normalize it into rather than by a broad `38;2;` prefix — see the module
/// doc.
const RED_SGR_FORMS: [&str; 3] = ["38;2;251;44;54", "38:2::251:44:54", "38:2:251:44:54"];

// --- Staging --------------------------------------------------------------

struct Staged {
    workspace: TestWorkspace,
    bin_dir: PathBuf,
    doc: PathBuf,
}

impl Staged {
    /// Ordered lifecycle markers, or empty when the route failed before any
    /// stack ran.
    fn events(&self) -> Vec<String> {
        let Some(path) = find_events_log(self.workspace.path()) else {
            return Vec::new();
        };
        fs::read_to_string(path)
            .unwrap_or_default()
            .lines()
            .filter(|line| !line.is_empty())
            .map(str::to_string)
            .collect()
    }
}

/// Search for the marker file rather than assuming a fixed location: the wrapper
/// may switch CWD to a discovered repo root, which moves where a relative
/// `append_line` target lands.
fn find_events_log(dir: &Path) -> Option<PathBuf> {
    let entries = fs::read_dir(dir).ok()?;
    let mut subdirs = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            subdirs.push(path);
        } else if path.file_name().is_some_and(|n| n == "events.log") {
            return Some(path);
        }
    }
    subdirs.into_iter().find_map(|d| find_events_log(&d))
}

/// Stage an isolated workspace holding `doc_body`, with a `claude` shim that
/// exits `provider_exit`.
fn stage(name: &str, doc_body: &str, provider_exit: i32) -> Staged {
    let workspace = TestWorkspace::named(name);
    let root = workspace.path().to_path_buf();
    let bin_dir = root.join("bin");
    fs::create_dir_all(&bin_dir).unwrap();
    write_executable(
        &bin_dir.join("claude"),
        &format!("#!/bin/sh\nexit {provider_exit}\n"),
    );

    let claudine_dir = root.join(".claudine");
    fs::create_dir_all(&claudine_dir).unwrap();
    write(&claudine_dir.join("config.yaml"), "{}");

    let doc = root.join("route.md");
    write(&doc, doc_body);

    Staged {
        workspace,
        bin_dir,
        doc,
    }
}

// --- Capture --------------------------------------------------------------

struct Capture {
    frame: CapturedFrame,
    exit_code: i32,
}

impl Capture {
    /// Error headings can wrap before the first gutter row. Count only
    /// headings followed by a body, and keep all heading rows for code checks.
    fn error_headings(&self) -> Vec<String> {
        let mut headings = Vec::new();
        let mut pending: Option<String> = None;
        for line in self.frame.plain.lines().map(str::trim) {
            if line.starts_with(ERROR_HEADING) {
                pending = Some(line.to_string());
            } else if line.starts_with(BODY_GUTTER) {
                if let Some(heading) = pending.take() {
                    headings.push(heading);
                }
            } else if line.is_empty() || line.starts_with('■') {
                pending = None;
            } else if let Some(heading) = &mut pending {
                heading.push(' ');
                heading.push_str(line);
            }
        }
        headings
    }

    fn has_status_block(&self) -> bool {
        !self.error_headings().is_empty()
    }

    fn has_generic_error_line(&self) -> bool {
        self.frame
            .plain
            .lines()
            .any(|line| line.trim_start().starts_with("Error:"))
    }

    fn assert_error_codes(&self, expected: &[&str]) {
        let headings = self.error_headings();
        assert_eq!(headings.len(), expected.len(), "unexpected error entries:\n{}", self.frame.plain);
        for (heading, code) in headings.iter().zip(expected) {
            assert!(heading.contains(&format!("({code})")), "expected ({code}) in {heading:?}:\n{}", self.frame.plain);
        }
    }

    fn has_red_sgr(&self) -> bool {
        RED_SGR_FORMS
            .iter()
            .any(|form| self.frame.raw.contains(form))
    }

    /// Whether an OSC 8 hyperlink introducer reached the pane.
    fn has_osc8_link(&self) -> bool {
        self.frame.raw.contains("\x1b]8;;")
    }

    fn assert_contains(&self, needle: &str, why: &str) {
        assert!(
            self.frame.plain.contains(needle),
            "{why}: expected {needle:?} in the rendered pane.\nplain:\n{}",
            self.frame.plain
        );
    }

    fn assert_error_body_contains(&self, needle: &str, why: &str) {
        let body = self.frame.plain.lines().map(str::trim_start)
            .skip_while(|line| !line.starts_with(ERROR_HEADING))
            .skip_while(|line| !line.starts_with(BODY_GUTTER))
            .map_while(|line| line.strip_prefix(BODY_GUTTER))
            .flat_map(str::split_whitespace).collect::<Vec<_>>().join(" ");
        assert!(body.contains(needle), "{why}: expected {needle:?} in the classified entry.\nplain:\n{}", self.frame.plain);
    }
}

/// The exit-code marker echoed after the command.
///
/// Deliberately bracket- and glob-free: a `RC[$?]` shape is expanded by zsh's
/// filename globbing into `no matches found` before the exit code is ever
/// printed, so a marker's syntax has to survive whichever login shell the pane
/// happens to run.
const EXIT_MARKER: &str = "claudine_rc:";

/// Wait until a `claudine_rc:<digits>` line appears, then return the frame.
///
/// The command line echoed into the pane contains the literal
/// `claudine_rc:$?`, whose suffix is not digits and therefore cannot match — so
/// this distinguishes the shell's *output* from the keystrokes that produced it
/// without any settle-time guesswork.
fn wait_for_exit_marker<H: TerminalHarness>(harness: &mut H, deadline: Duration) -> Capture {
    let stop = Instant::now() + deadline;
    loop {
        let frame = harness.capture().expect("capture pane");
        if let Some(exit_code) = parse_exit_marker(&frame.plain) {
            return Capture { frame, exit_code };
        }
        if Instant::now() >= stop {
            panic!(
                "the `{EXIT_MARKER}<code>` exit marker did not appear within \
                 {deadline:?}.\nplain:\n{}",
                frame.plain
            );
        }
        harness.settle();
    }
}

fn parse_exit_marker(plain: &str) -> Option<i32> {
    plain.lines().find_map(|line| {
        let rest = line.trim_start().strip_prefix(EXIT_MARKER)?;
        let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
        digits.parse().ok()
    })
}

/// Run `claudine compose --claude <doc>` in a real pane and capture the result.
///
/// `env` is applied on top of the isolation defaults (`HOME`, `PATH`), so a case
/// can select its colour contract (`FORCE_COLOR` vs `NO_COLOR`).
fn run_in_pane(
    harness: &mut TmuxHarness,
    staged: &Staged,
    env: &[(&str, &str)],
    extra_args: &[&str],
) -> Capture {
    // A tall pane: `capture()` reads the *visible* region only (tmux keeps no
    // scrollback for us), and route 2 renders a full lifecycle — system prompt,
    // agent prompt, hand-off — ahead of its block. On a default 40-row pane the
    // earlier emission would scroll away and the classification check would
    // undercount, turning a real duplicate-emission regression into a pass.
    let _ = harness.resize(120, 200);

    // A fixture that does not itself select `NO_COLOR` is asserting the *colored*
    // contract, so an ambient `NO_COLOR` on the host must not reach it. See
    // `common::clear_no_color` for why the env list cannot express this.
    if !env.iter().any(|(key, _)| *key == "NO_COLOR") {
        clear_no_color(harness);
    }

    let claudine = cargo_bin("claudine").display().to_string();
    let home = staged.workspace.path().to_string_lossy().into_owned();
    let path = augmented_path(&staged.bin_dir);
    let path = path.to_string_lossy().into_owned();

    harness.send_text(b"clear\n").expect("clear pane");
    let _ = biscuit_test_harness::wait_for_prompt(harness);
    harness
        .send_text(format!("cd {}\n", staged.workspace.path().display()).as_bytes())
        .expect("cd into workspace");
    let _ = biscuit_test_harness::wait_for_prompt(harness);

    let args = extra_args.join(" ");
    let cmd = format!(
        "{claudine} compose --claude {} {args}; echo {EXIT_MARKER}$?",
        staged.doc.display()
    );

    let mut full_env: Vec<(&str, &str)> = vec![("HOME", home.as_str()), ("PATH", path.as_str())];
    full_env.extend_from_slice(env);

    harness
        .send_command_with_env(&cmd, &full_env)
        .expect("send claudine command");

    let capture = wait_for_exit_marker(harness, Duration::from_secs(30));
    let _ = biscuit_test_harness::wait_for_prompt(harness);
    capture
}

/// Run the automatic-capability fixture in WezTerm and retain scrollback so
/// the document link remains available even when the block exceeds the
/// viewport.
fn run_in_wezterm_pane(harness: &mut WezTermHarness, staged: &Staged) -> Capture {
    let claudine = cargo_bin("claudine").display().to_string();
    let home = staged.workspace.path().to_string_lossy().into_owned();
    let path = augmented_path(&staged.bin_dir);
    let path = path.to_string_lossy().into_owned();

    harness
        .send_text(b"clear; printf '\\033[3J'\n")
        .expect("clear pane and scrollback");
    let _ = biscuit_test_harness::wait_for_prompt(harness);
    harness
        .send_text(format!("cd {}\n", staged.workspace.path().display()).as_bytes())
        .expect("cd into workspace");
    let _ = biscuit_test_harness::wait_for_prompt(harness);

    let cmd = format!(
        "{claudine} compose --claude {}; echo {EXIT_MARKER}$?",
        staged.doc.display()
    );
    harness
        .send_command_with_env(
            &cmd,
            &[
                ("HOME", home.as_str()),
                ("PATH", path.as_str()),
                ("COLUMNS", "100"),
                // Depth only: OSC 8 detection never reads `COLORTERM`, so the
                // link still rests on the pane's own WezTerm identity.
                ("COLORTERM", "truecolor"),
            ],
        )
        .expect("send claudine command");

    let mut capture = wait_for_exit_marker(harness, Duration::from_secs(30));
    let _ = biscuit_test_harness::wait_for_prompt(harness);
    capture.frame = harness
        .capture_scrollback(200)
        .expect("capture WezTerm scrollback");
    capture
}

/// The styled contract: a real TTY with colour enabled.
const TTY_COLOR: [(&str, &str); 2] = [("FORCE_COLOR", "1"), ("COLUMNS", "100")];

/// The plain contract: a real TTY with colour suppressed.
const TTY_NO_COLOR: [(&str, &str); 2] = [("NO_COLOR", "1"), ("COLUMNS", "100")];

/// The auto-detect contract: a real TTY with `NO_COLOR`, `FORCE_COLOR`, and
/// `CLICOLOR_FORCE` absent, so the wrapper's `Terminal::new()` probe — not
/// `Terminal::new_optimistic()` — decides depth. `FORCE_COLOR=1` short-circuits
/// `cli/src/log.rs::compute_terminal` into its forced-styling arm and never
/// reaches that probe; only this const exercises the third arm, which is what
/// an unforced `claudine` process actually runs in a real pane.
///
/// `COLORTERM=truecolor` is the capability that probe reads. The pane's own
/// value is whatever the terminal server was started with, so the fixture
/// states it instead of inheriting it.
const TTY_AUTO: [(&str, &str); 2] = [("COLUMNS", "100"), ("COLORTERM", "truecolor")];

const COLOR_OVERRIDES_ABSENT_MARKER: &str = "claudine_color_overrides_absent";

const LINK_IDENTITY_ABSENT_MARKER: &str = "claudine_link_identity_absent";

/// Remove the color overrides installed by the terminal harness, then verify
/// the interactive shell will not export any of them to Claudine.
fn unset_and_prove_color_overrides_absent<H: TerminalHarness>(harness: &mut H) {
    harness
        .send_text(b"unset NO_COLOR FORCE_COLOR CLICOLOR_FORCE\n")
        .expect("unset color overrides");
    let _ = biscuit_test_harness::wait_for_prompt(harness);

    let probe = format!(
        "if [ -z \"${{NO_COLOR+x}}\" ] && [ -z \"${{FORCE_COLOR+x}}\" ] && \
         [ -z \"${{CLICOLOR_FORCE+x}}\" ]; then echo \
         {COLOR_OVERRIDES_ABSENT_MARKER}; fi\n"
    );
    harness
        .send_text(probe.as_bytes())
        .expect("probe color overrides");
    await_probe_marker(
        harness,
        COLOR_OVERRIDES_ABSENT_MARKER,
        "NO_COLOR, FORCE_COLOR, or CLICOLOR_FORCE remained set in the \
         automatic-TTY pane.",
    );
}

/// Remove every terminal identifier OSC 8 detection accepts, then verify the
/// pane's `TERM` names no link-capable terminal either.
///
/// The variables are unset in the pane because the detector takes a set but
/// empty `VTE_VERSION` or `WT_SESSION` as support, which a per-command
/// assignment cannot undo. `TERM` is tmux's own choice for the pane and stays
/// as it is; the probe only reports it.
fn unset_and_prove_link_identity_absent(harness: &mut TmuxHarness) {
    harness
        .send_text(b"unset TERM_PROGRAM VTE_VERSION WT_SESSION\n")
        .expect("unset link identity");
    let _ = biscuit_test_harness::wait_for_prompt(harness);

    let probe = format!(
        "if [ -z \"${{TERM_PROGRAM+x}}\" ] && [ -z \"${{VTE_VERSION+x}}\" ] && \
         [ -z \"${{WT_SESSION+x}}\" ]; then case \"$TERM\" in \
         *kitty*|*wezterm*|*alacritty*) ;; *) echo \
         {LINK_IDENTITY_ABSENT_MARKER};; esac; fi\n"
    );
    harness
        .send_text(probe.as_bytes())
        .expect("probe link identity");
    await_probe_marker(
        harness,
        LINK_IDENTITY_ABSENT_MARKER,
        "TERM_PROGRAM, VTE_VERSION, or WT_SESSION remained set, or TERM names \
         a link-capable terminal, in the automatic-TTY tmux pane.",
    );
}

/// Wait for a pane probe to print `marker` on a line of its own, panicking
/// with `unmet` when it never does.
fn await_probe_marker<H: TerminalHarness>(harness: &mut H, marker: &str, unmet: &str) {
    let stop = Instant::now() + Duration::from_secs(5);
    loop {
        let frame = harness.capture().expect("capture pane probe");
        if frame.plain.lines().any(|line| line.trim() == marker) {
            let _ = biscuit_test_harness::wait_for_prompt(harness);
            return;
        }
        if Instant::now() >= stop {
            panic!("{unmet}\nplain:\n{}", frame.plain);
        }
        harness.settle();
    }
}

// --- Route 1: `initialize` proxy resolution -------------------------------

/// The motivating incident, rendered in a real terminal.
///
/// Before this feature the same run produced a single generic line — the typed
/// `HarnessError` was in the chain the whole time, but the walker's own downcast
/// list could not see it.
#[test]
#[serial(level2_terminal)]
fn level2_initialize_proxy_renders_status_block_in_tmux() {
    require_level!(Level::L2, TmuxHarness::available(), Backend::Tmux);

    let mut harness = TmuxHarness::shared_or_spawn().expect("tmux harness");
    let staged = stage("claudine-l2-init-proxy", INITIALIZE_PROXY_DOC, 0);
    let capture = run_in_pane(&mut harness, &staged, &TTY_COLOR, &[]);

    assert!(
        capture.has_status_block(),
        "the motivating failure must render a StatusBlock in a real terminal.\nplain:\n{}",
        capture.frame.plain
    );
    assert!(
        !capture.has_generic_error_line(),
        "the motivating failure must not fall back to the generic `Error:` line.\nplain:\n{}",
        capture.frame.plain
    );

    // Actionable content: the authored reference, the surface that authored it,
    // the document it lives in, and the contract it violated.
    capture.assert_contains("no/such/target.md", "the authored reference must be named");
    capture.assert_contains("initialize", "the authoring event must be named");
    capture.assert_contains("route.md", "the authoring document must be named");
    capture.assert_contains("no file exists there", "the resolution failure must be stated");

    // The pre-migration flattened report text must be gone.
    assert!(
        !capture.frame.plain.contains("lifecycle initialize proxy:"),
        "the pre-migration flattened report text survived.\nplain:\n{}",
        capture.frame.plain
    );

    // Pinned by the Phase 1 characterization baseline.
    assert_eq!(
        capture.exit_code, 1,
        "initialize-proxy resolution failure must exit 1.\nplain:\n{}",
        capture.frame.plain
    );
    assert_eq!(
        staged.events(),
        vec!["initialize", "finalize"],
        "the resolution failure aborts before `start`, but the source still receives its owed `finalize`"
    );
    capture.assert_error_codes(&["sequence/missing-file"]);
}

/// The styled surface: red header SGR and an OSC 8 link to the document both
/// survive a real TTY.
#[test]
#[serial(level2_terminal)]
fn level2_initialize_proxy_block_carries_red_sgr_and_osc8_link_in_tmux() {
    require_level!(Level::L2, TmuxHarness::available(), Backend::Tmux);

    let mut harness = TmuxHarness::shared_or_spawn().expect("tmux harness");
    let staged = stage("claudine-l2-init-proxy-styled", INITIALIZE_PROXY_DOC, 0);
    let capture = run_in_pane(&mut harness, &staged, &TTY_COLOR, &[]);

    assert!(
        capture.has_red_sgr(),
        "the block header must render its red SGR ({RED_SGR_FORMS:?}) through tmux.\nraw:\n{}",
        capture.frame.raw
    );
    assert!(
        capture.has_osc8_link(),
        "the block must link the authoring document with an OSC 8 hyperlink.\nraw:\n{}",
        capture.frame.raw
    );
}

/// The plain surface: `NO_COLOR` in a real TTY carries the **same information**
/// with none of the bytes.
///
/// This is the pairing that makes the assertion meaningful — the styled test
/// above proves the red and the link are reachable, so their absence here is a
/// suppression, not an artifact of a block that never rendered.
#[test]
#[serial(level2_terminal)]
fn level2_initialize_proxy_block_is_plain_under_no_color_in_tmux() {
    require_level!(Level::L2, TmuxHarness::available(), Backend::Tmux);

    let mut harness = TmuxHarness::shared_or_spawn().expect("tmux harness");
    let staged = stage("claudine-l2-init-proxy-plain", INITIALIZE_PROXY_DOC, 0);
    let capture = run_in_pane(&mut harness, &staged, &TTY_NO_COLOR, &[]);

    assert!(
        capture.has_status_block(),
        "the block must still render under NO_COLOR.\nplain:\n{}",
        capture.frame.plain
    );
    assert!(
        !capture.has_red_sgr(),
        "NO_COLOR must suppress the block's red SGR.\nraw:\n{}",
        capture.frame.raw
    );
    assert!(
        !capture.has_osc8_link(),
        "NO_COLOR must suppress the block's OSC 8 hyperlink.\nraw:\n{}",
        capture.frame.raw
    );

    // Same information, none of the bytes.
    capture.assert_contains("no/such/target.md", "plain output lost the reference");
    capture.assert_contains("route.md", "plain output lost the document");
    capture.assert_contains("no file exists there", "plain output lost the failure");
    assert_eq!(capture.exit_code, 1, "NO_COLOR must not change the exit code");
    capture.assert_error_codes(&["sequence/missing-file"]);
}

/// Automatic TTY color detection — the branch `FORCE_COLOR=1` bypasses.
///
/// `level2_initialize_proxy_block_carries_red_sgr_and_osc8_link_in_tmux` pins
/// the styled block through `FORCE_COLOR=1`, which selects
/// `Terminal::new_optimistic` in `cli/src/log.rs::compute_terminal` and never
/// probes the pane. The spec's Testing Strategy requires L2 to cover "TTY,
/// `NO_COLOR`, `FORCE_COLOR`, and piped stderr variants ... where their output
/// contracts differ"; the auto-detect arm (`Terminal::new()`) is the TTY case
/// proper, and it is the code path an unforced `claudine` process actually
/// runs in a real pane. Unsetting all three overrides — rather than reusing
/// `TTY_COLOR` — is what makes this distinct from the forced-color test: a
/// regression that breaks `is_tty`/depth detection while leaving
/// `FORCE_COLOR=1` working would pass the existing suite and fail this case.
#[test]
#[serial(level2_terminal)]
fn level2_initialize_proxy_block_auto_detects_tty_color_in_tmux() {
    require_level!(Level::L2, TmuxHarness::available(), Backend::Tmux);

    let mut harness = TmuxHarness::shared_or_spawn().expect("tmux harness");
    unset_and_prove_color_overrides_absent(&mut harness);
    unset_and_prove_link_identity_absent(&mut harness);
    let staged = stage("claudine-l2-init-proxy-auto", INITIALIZE_PROXY_DOC, 0);
    let capture = run_in_pane(&mut harness, &staged, &TTY_AUTO, &[]);

    assert!(
        capture.has_status_block(),
        "the block must render under automatic TTY detection.\nplain:\n{}",
        capture.frame.plain
    );
    assert!(
        capture.has_red_sgr(),
        "the wrapper must recognise its real stderr TTY and enable the red \
         SGR ({RED_SGR_FORMS:?}) without FORCE_COLOR.\nraw:\n{}",
        capture.frame.raw
    );
    assert!(
        !capture.has_osc8_link(),
        "an unforced tmux pane with no known outer-terminal identifier must \
         not imply OSC 8 support.\nraw:\n{}",
        capture.frame.raw
    );

    let normalized_plain: String = capture
        .frame
        .plain
        .chars()
        .filter(|ch| !ch.is_whitespace())
        .collect();
    assert!(
        normalized_plain.contains("route.md") && !normalized_plain.contains("route.md]("),
        "a terminal without detected OSC 8 support prints a link's text alone.\nplain:\n{}",
        capture.frame.plain
    );

    // Same actionable content the forced-colour and plain cases pin: the
    // authored reference and the resolution-failure reason.
    capture.assert_contains("no/such/target.md", "the authored reference must be named");
    capture.assert_contains("no file exists there", "the resolution failure must be stated");
    capture.assert_error_codes(&["sequence/missing-file"]);
}

/// Automatic OSC 8 selection in a terminal whose own identity advertises the
/// capability. No color or link override is supplied to Claudine.
#[test]
#[serial(level2_terminal)]
fn level2_initialize_proxy_block_auto_detects_osc8_in_wezterm() {
    require_level!(Level::L2, WezTermHarness::available(), Backend::WezTerm);

    let mut harness = WezTermHarness::shared_or_spawn().expect("attach/spawn WezTerm");
    unset_and_prove_color_overrides_absent(&mut harness);
    let staged = stage(
        "claudine-l2-init-proxy-auto-wezterm",
        INITIALIZE_PROXY_DOC,
        0,
    );
    let capture = run_in_wezterm_pane(&mut harness, &staged);

    assert!(
        capture.has_status_block(),
        "the block must render under automatic WezTerm detection.\nplain:\n{}",
        capture.frame.plain
    );
    assert!(
        capture.has_red_sgr(),
        "WezTerm must enable the red SGR ({RED_SGR_FORMS:?}) without \
         FORCE_COLOR.\nraw:\n{}",
        capture.frame.raw
    );
    assert!(
        capture.has_osc8_link(),
        "WezTerm must enable the OSC 8 document link without FORCE_COLOR.\nraw:\n{}",
        capture.frame.raw
    );
    capture.assert_contains("no/such/target.md", "the authored reference must be named");
    capture.assert_contains("no file exists there", "the resolution failure must be stated");
    capture.assert_error_codes(&["sequence/missing-file"]);
}

// --- Route 2: terminal/recovery proxy resolution --------------------------

/// Proxy hand-off from a terminal (`failure`) event.
///
/// This route is why Phase 7 is not a formality. It reached the pane as a
/// generic `Error: failed to load Markdown: …` line until the `Box`
/// un-downcastability recorded in `decisions.md` D-7 was fixed at its live site:
/// `Report::from(Box<CompositionError>)` publishes `Box<CompositionError>` to
/// the cause chain, so `as_diagnostic`'s downcast allowlist — keyed on the
/// concrete type — could not see it. The typed error was present and the
/// registry listed it; it was simply unreachable.
#[test]
#[serial(level2_terminal)]
fn level2_terminal_proxy_renders_status_block_in_tmux() {
    require_level!(Level::L2, TmuxHarness::available(), Backend::Tmux);

    let mut harness = TmuxHarness::shared_or_spawn().expect("tmux harness");
    let staged = stage("claudine-l2-term-proxy", TERMINAL_PROXY_DOC, 3);
    let capture = run_in_pane(&mut harness, &staged, &TTY_COLOR, &[]);

    assert!(
        capture.has_status_block(),
        "the terminal-proxy failure must render a StatusBlock.\nplain:\n{}",
        capture.frame.plain
    );
    assert!(
        !capture.has_generic_error_line(),
        "the terminal-proxy failure must not fall back to the generic `Error:` line.\nplain:\n{}",
        capture.frame.plain
    );

    capture.assert_contains("target.md", "the unresolvable target must be named");

    // Pinned by the Phase 1 characterization baseline: the `failure` stack's
    // proxy fails at resolution, but the abort path still fires `finalize` once
    // before propagating, so the full terminal marker sequence
    // (`start`/`failure`/`finalize`) is preserved. The exactly-once emission and
    // exit code stay pinned so the resolver convergence cannot perturb them.
    assert_eq!(
        capture.exit_code, 1,
        "terminal-proxy failure must exit 1.\nplain:\n{}",
        capture.frame.plain
    );
    assert_eq!(
        staged.events(),
        vec!["start", "failure", "finalize"],
        "the terminal proxy route must run its full terminal lifecycle"
    );
    capture.assert_error_codes(&["agent/exited", "sequence/missing-file"]);
}

/// Both proxy routes use the same resolver and expose the same classified
/// failure, target facts, and recovery guidance. The event and property paths
/// still identify their respective authoring sites.
#[test]
#[serial(level2_terminal)]
fn level2_proxy_routes_share_identity_across_routes_in_tmux() {
    require_level!(Level::L2, TmuxHarness::available(), Backend::Tmux);

    let mut harness = TmuxHarness::shared_or_spawn().expect("tmux harness");

    let init_staged = stage("claudine-l2-parity-init", INITIALIZE_PROXY_DOC, 0);
    let init = run_in_pane(&mut harness, &init_staged, &TTY_COLOR, &[]);
    // The terminal route must not inherit the initialize route's exit marker
    // or error block when asserting its own exactly-once emission.
    drop(harness);
    let mut harness = TmuxHarness::new();
    harness.spawn_shell().expect("isolated terminal proxy pane");
    let term_staged = stage("claudine-l2-parity-term", TERMINAL_PROXY_DOC, 3);
    let term = run_in_pane(&mut harness, &term_staged, &TTY_COLOR, &[]);

    // Full AC5 identity: both routes render the SAME typed failure. The
    // per-route `property` is the one intentional structured difference (see the
    // dotted-path assertion below).
    for (name, capture, property) in [
        ("initialize", &init, "initialize[*].proxy"),
        ("terminal", &term, "failure[*].proxy"),
    ] {
        assert!(
            capture.has_status_block(),
            "proxy route `{name}` must render a StatusBlock.\nplain:\n{}",
            capture.frame.plain
        );
        assert!(
            !capture.has_generic_error_line(),
            "proxy route `{name}` must not reach the generic `Error:` line.\nplain:\n{}",
            capture.frame.plain
        );
        assert_eq!(
            capture.exit_code, 1,
            "proxy route `{name}` must exit 1.\nplain:\n{}",
            capture.frame.plain
        );
        let expected_codes: &[&str] = if name == "initialize" {
            &["sequence/missing-file"]
        } else {
            &["agent/exited", "sequence/missing-file"]
        };
        capture.assert_error_codes(expected_codes);
        assert!(
            capture.frame.plain.contains("target.md"),
            "proxy route `{name}` must name the unresolvable target.\nplain:\n{}",
            capture.frame.plain
        );
        // The resolver reports the same failure before either route reads its target.
        assert!(
            capture.error_headings().iter().any(|heading| {
                heading.starts_with("■ Error: Sequence Target Is Missing: no/such/target.md")
                    && heading.contains("(sequence/missing-file)")
            }),
            "proxy route `{name}` must fail AT resolution with the shared \
             classified missing-target headline.\nplain:\n{}",
            capture.frame.plain
        );
        assert!(
            !capture.frame.plain.contains("failed to load Markdown"),
            "proxy route `{name}` must not fall through to the adopted-document \
             read — the routes converged on the resolution-time failure.\nplain:\n{}",
            capture.frame.plain
        );
        // The structured `property` path reaches the block as its full dotted
        // form — not the bare word `proxy`, which also appears in the fixture,
        // hint, and surrounding prose. Anchoring on the whole path ties the
        // assertion to the rendered structured field.
        assert!(
            capture.frame.plain.contains(property),
            "proxy route `{name}` must name its `{property}` property.\nplain:\n{}",
            capture.frame.plain
        );
        assert!(
            capture.frame.plain.contains("no file exists there"),
            "proxy route `{name}` must state the resolution failure.\nplain:\n{}",
            capture.frame.plain
        );
        // Identical remedy: both routes select the same template.
        assert!(
            capture.frame.plain.contains("Create the file, or"),
            "proxy route `{name}` must carry the shared missing-target remedy.\nplain:\n{}",
            capture.frame.plain
        );
    }

    // Match the event label rather than the event name embedded in the
    // independently asserted property path. StatusBlock gutters are terminal
    // layout, not semantic separators within wrapped prose.
    let normalize_wrapped_block = |plain: &str| {
        plain
            .lines()
            .map(|line| {
                line.trim_start()
                    .strip_prefix(BODY_GUTTER)
                    .unwrap_or(line)
                    .trim()
            })
            .collect::<Vec<_>>()
            .join(" ")
    };
    let init_plain = normalize_wrapped_block(&init.frame.plain);
    let term_plain = normalize_wrapped_block(&term.frame.plain);
    assert!(
        init_plain.contains("in the initialize event"),
        "the initialize route must render its structured event label separately \
         from the property path.\nplain:\n{}",
        init.frame.plain
    );
    assert!(
        term_plain.contains("in the failure event"),
        "the terminal route must render its structured event label separately \
         from the property path.\nplain:\n{}",
        term.frame.plain
    );
}

// --- Route 3: composition source lookup -----------------------------------

/// The composition source document itself cannot be found.
///
/// An explicit path is never reinterpreted as an autocomplete query, even on a
/// real TTY. This case verifies that the typed resolution evidence survives the
/// terminal rendering path.
#[test]
#[serial(level2_terminal)]
fn level2_composition_source_lookup_renders_status_block_in_tmux() {
    require_level!(Level::L2, TmuxHarness::available(), Backend::Tmux);

    let mut harness = TmuxHarness::shared_or_spawn().expect("tmux harness");
    let mut staged = stage("claudine-l2-source-lookup", TRIVIAL_DOC, 0);
    // Point the run at a document that was never written.
    staged.doc = staged.workspace.path().join("no-such-document.md");

    let capture = run_in_pane(&mut harness, &staged, &TTY_COLOR, &[]);

    assert!(
        capture.has_status_block(),
        "a missing composition source must render a StatusBlock.\nplain:\n{}",
        capture.frame.plain
    );
    assert!(
        !capture.has_generic_error_line(),
        "a missing composition source must not reach the generic `Error:` line.\nplain:\n{}",
        capture.frame.plain
    );
    capture.assert_contains(
        "■ Error: Missing File for Parameter",
        "the block must identify the typed resolution failure",
    );
    capture.assert_contains(
        "no-such-document.md",
        "the block must name the document that could not be found",
    );
    capture.assert_contains(
        "failure: no-match",
        "the entry states the resolution failure class",
    );
    capture.assert_contains(
        "Create the file, or correct the path.",
        "the entry gives a corrective action",
    );
    assert!(
        !capture.frame.plain.contains("No files matched"),
        "an explicit path must not be reinterpreted as autocomplete.\nplain:\n{}",
        capture.frame.plain
    );
    assert_eq!(
        capture.exit_code, 1,
        "a missing composition source must exit 1.\nplain:\n{}",
        capture.frame.plain
    );
    assert!(
        staged.events().is_empty(),
        "source lookup precedes every lifecycle event; got {:?}",
        staged.events()
    );
    capture.assert_error_codes(&["parameters/missing-file"]);
}

// --- Route 4: schema failure ----------------------------------------------

/// A `$schema`-declared required property is never supplied.
///
/// The file-reference half of this route has its own dedicated L2 suite
/// (`level2_invalid_file_reference_capture.rs`, which asserts the headline,
/// focused excerpt, OSC 8 link, and "Did you mean?" suggestions); this covers
/// the schema half so the pair is complete without duplicating it.
#[test]
#[serial(level2_terminal)]
fn level2_schema_failure_renders_status_block_in_tmux() {
    require_level!(Level::L2, TmuxHarness::available(), Backend::Tmux);

    let mut harness = TmuxHarness::shared_or_spawn().expect("tmux harness");
    let staged = stage("claudine-l2-schema", SCHEMA_FAILURE_DOC, 0);
    let capture = run_in_pane(&mut harness, &staged, &TTY_COLOR, &[]);

    assert!(
        capture.has_status_block(),
        "a schema failure must render a StatusBlock.\nplain:\n{}",
        capture.frame.plain
    );
    assert!(
        !capture.has_generic_error_line(),
        "a schema failure must not reach the generic `Error:` line.\nplain:\n{}",
        capture.frame.plain
    );
    capture.assert_contains("/reviewers", "the offending property must be named");
    capture.assert_contains("▶ reviewers: \"not-a-number\"", "the authored value must be marked");
    capture.assert_contains("not-a-number", "the rejected value must be named");
    capture.assert_contains(
        "is not of type",
        "the violated type constraint must be stated",
    );
    assert_eq!(
        capture.exit_code, 1,
        "a schema failure must exit 1.\nplain:\n{}",
        capture.frame.plain
    );
    capture.assert_error_codes(&["parameters/invalid-type"]);
}

// --- Route 5: Darkmatter transclusion -------------------------------------

/// A failed transclusion retains the shared classified entry, including the
/// authored source and its resolved path.
#[test]
#[serial(level2_terminal)]
fn level2_transclusion_failure_renders_darkmatter_block_in_tmux() {
    require_level!(Level::L2, TmuxHarness::available(), Backend::Tmux);

    let mut harness = TmuxHarness::shared_or_spawn().expect("tmux harness");
    let staged = stage("claudine-l2-transclusion", TRANSCLUSION_DOC, 0);
    let capture = run_in_pane(&mut harness, &staged, &TTY_COLOR, &[]);

    assert!(
        capture.has_status_block(),
        "a transclusion failure must render a StatusBlock.\nplain:\n{}",
        capture.frame.plain
    );
    assert!(
        !capture.has_generic_error_line(),
        "a transclusion failure must not reach the generic `Error:` line.\nplain:\n{}",
        capture.frame.plain
    );

    // Darkmatter's own entry, not a flattened `Display` line: it names the
    // authored reference and shows the directive in place beneath its location,
    // which the catch-all arm cannot produce.
    capture.assert_contains("missing-chapter.md", "the authored reference must be named");
    capture.assert_contains(
        "or correct the",
        "Darkmatter's own hint must survive the Claudine wrapper",
    );
    capture.assert_contains("::file", "the hint names the directive that wrote the reference");
    capture.assert_contains("┃ route.md", "the entry names the directive's file");
    capture.assert_contains(
        "▶ ::file ./missing-chapter.md",
        "the excerpt marks the directive, whose `./` reference is relative to the located document",
    );
    assert_eq!(
        capture.exit_code, 1,
        "a transclusion failure must exit 1.\nplain:\n{}",
        capture.frame.plain
    );
    capture.assert_error_codes(&["transclude/missing-file"]);
}

// --- Route 6: harness pre-flight ------------------------------------------

/// A blacklisted `::shell` directive is rejected at pre-flight.
#[test]
#[serial(level2_terminal)]
fn level2_preflight_shell_denial_renders_status_block_in_tmux() {
    require_level!(Level::L2, TmuxHarness::available(), Backend::Tmux);

    let mut harness = TmuxHarness::shared_or_spawn().expect("tmux harness");
    let staged = stage("claudine-l2-preflight", PREFLIGHT_SHELL_DOC, 0);
    let capture = run_in_pane(&mut harness, &staged, &TTY_COLOR, &[]);

    assert!(
        capture.has_status_block(),
        "a pre-flight shell denial must render a StatusBlock.\nplain:\n{}",
        capture.frame.plain
    );
    assert!(
        !capture.has_generic_error_line(),
        "a pre-flight shell denial must not reach the generic `Error:` line.\nplain:\n{}",
        capture.frame.plain
    );

    // Actionable: which command, and why it was refused.
    capture.assert_contains("rm -rf /", "the refused command must be named");
    capture.assert_contains("dangerous command", "the reason for refusal must be stated");

    assert_eq!(
        capture.exit_code, 1,
        "a pre-flight shell denial must exit 1.\nplain:\n{}",
        capture.frame.plain
    );
    assert!(
        staged.events().is_empty(),
        "pre-flight precedes `start`, so no lifecycle marker may fire; got {:?}",
        staged.events()
    );
    capture.assert_error_codes(&["shell/not-approved/rejected"]);
}

// --- Route 7: caller argument validation ---------------------------------

/// A reserved positional-argument name fails before document composition.
#[test]
#[serial(level2_terminal)]
fn level2_reserved_argv_renders_a_classified_error_in_tmux() {
    require_level!(Level::L2, TmuxHarness::available(), Backend::Tmux);

    let mut harness = TmuxHarness::shared_or_spawn().expect("tmux harness");
    let staged = stage("claudine-l2-reserved-argv", TRIVIAL_DOC, 0);
    let capture = run_in_pane(&mut harness, &staged, &TTY_COLOR, &["argv=x"]);

    assert_eq!(capture.exit_code, 1, "{}", capture.frame.plain);
    assert!(!capture.has_generic_error_line(), "{}", capture.frame.plain);
    capture.assert_error_codes(&["command/invalid-value"]);
    capture.assert_contains("Invalid Command Argument", "the classified title must render");
    capture.assert_error_body_contains("is reserved for the words after the file", "the entry explains why argv is refused");
    capture.assert_error_body_contains("Pass the values as bare words after the file instead", "the entry gives the caller a valid alternative");
    assert!(staged.events().is_empty(), "argument validation must precede the lifecycle");
}

fn stage_inline(name: &str, document: &str, replacement: Option<&str>) -> Staged {
    let staged = stage(name, document, 0);
    let write_document = replacement.map_or(String::new(), |_| {
        "printf '%s' \"$CLAUDINE_AGENT_DOCUMENT\" > \"$CLAUDINE_TEST_DOC\"\n".to_string()
    });
    write_executable(
        &staged.bin_dir.join("claude"),
        &format!(
            "#!/bin/sh\n{write_document}\
             printf '%s\\n' '{{\"type\":\"system\",\"subtype\":\"init\",\"session_id\":\"typed-error\",\"model\":\"claude-sonnet-4\"}}'\n\
             printf '%s\\n' '{{\"type\":\"assistant\",\"message\":{{\"content\":[{{\"type\":\"text\",\"text\":\"I completed the requested edit.\"}}]}}}}'\n\
             printf '%s\\n' '{{\"type\":\"result\",\"subtype\":\"success\",\"stop_reason\":\"end_turn\",\"num_turns\":1,\"duration_ms\":10,\"usage\":{{\"input_tokens\":1,\"output_tokens\":1}}}}'\n"
        ),
    );
    staged
}

fn run_inline_in_pane(
    harness: &mut TmuxHarness,
    staged: &Staged,
    replacement: Option<&str>,
) -> Capture {
    let _ = harness.resize(120, 200);
    let claudine = cargo_bin("claudine").display().to_string();
    let home = staged.workspace.path().to_string_lossy().into_owned();
    let path = augmented_path(&staged.bin_dir).to_string_lossy().into_owned();
    let document = staged.doc.to_string_lossy().into_owned();

    harness.send_text(b"clear\n").expect("clear pane");
    let _ = biscuit_test_harness::wait_for_prompt(harness);

    let command = format!(
        "{} inline-compose --claude --no-interactive {}; echo {EXIT_MARKER}$?",
        common::sh_quote(&claudine),
        common::sh_quote(&document)
    );
    let mut env = vec![
        ("HOME", home.as_str()),
        ("PATH", path.as_str()),
        ("NO_COLOR", "1"),
        ("COLUMNS", "100"),
        ("CLAUDINE_TEST_DOC", document.as_str()),
    ];
    if let Some(replacement) = replacement {
        env.push(("CLAUDINE_AGENT_DOCUMENT", replacement));
    }
    // Multiline YAML and the host PATH must not pass through the interactive
    // line editor or the terminal's bounded canonical input buffer.
    let script = staged.workspace.path().join("run-inline.sh");
    let mut source = format!("cd {} || exit 1\n", common::sh_quote(&home));
    for (key, value) in env {
        source.push_str(&format!("export {key}={}\n", common::sh_quote(value)));
    }
    source.push_str(&command);
    std::fs::write(&script, source).expect("stage inline invocation");
    harness
        .send_text(
            format!("/bin/sh {}\n", common::sh_quote(&script.to_string_lossy())).as_bytes(),
        )
        .expect("send inline composition");
    let capture = wait_for_exit_marker(harness, Duration::from_secs(30));
    let _ = biscuit_test_harness::wait_for_prompt(harness);
    capture
}

#[test]
#[serial(level2_terminal)]
fn level2_completion_schema_failure_renders_the_full_plain_status_report() {
    require_level!(Level::L2, TmuxHarness::available(), Backend::Tmux);
    let initial = "---\n$schema:\n  prompt: 'string(required; eager)'\n  products: 'string(required)'\nprompt: Write the report.\n---\nOriginal body.\n";
    let replacement = "---\n$schema:\n  prompt: 'string(required; eager)'\n  products: 'string(required)'\nprompt: Write the report.\n---\nUpdated body.\n";
    let staged = stage_inline("claudine-l2-completion-schema", initial, Some(replacement));
    let mut harness = TmuxHarness::shared_or_spawn().expect("tmux harness");
    let capture = run_inline_in_pane(&mut harness, &staged, Some(replacement));

    assert!(capture.has_status_block(), "{}", capture.frame.plain);
    assert!(!capture.has_generic_error_line(), "{}", capture.frame.plain);
    capture.assert_error_codes(&["output/invalid-value"]);
    capture.assert_contains("Document Does Not Satisfy Its Schema", "the classified title must render");
    capture.assert_contains("prompt: string (valid)", "the satisfied input and type must render");
    capture.assert_contains("products: string (missing)", "the missing output and type must render");
    capture.assert_error_body_contains("`products` is required but missing", "the specific problem must render");
    assert_eq!(capture.exit_code, 1, "{}", capture.frame.plain);
}

#[test]
#[serial(level2_terminal)]
fn level2_unchanged_inline_body_renders_the_plain_typed_error() {
    require_level!(Level::L2, TmuxHarness::available(), Backend::Tmux);
    let initial = "---\nprompt: Write the report.\n---\nOriginal body.\n";
    let staged = stage_inline("claudine-l2-body-unchanged", initial, None);
    let mut harness = TmuxHarness::shared_or_spawn().expect("tmux harness");
    let capture = run_inline_in_pane(&mut harness, &staged, None);

    assert!(capture.has_status_block(), "{}", capture.frame.plain);
    assert!(!capture.has_generic_error_line(), "{}", capture.frame.plain);
    capture.assert_error_codes(&["output/unchanged"]);
    capture.assert_contains("Agent Output Is Unchanged", "the classified title must render");
    capture.assert_error_body_contains("The agent did not change the body of", "the entry names the unchanged body");
    capture.assert_contains("route.md", "the entry names the document");
    assert_eq!(capture.exit_code, 1, "{}", capture.frame.plain);
}
