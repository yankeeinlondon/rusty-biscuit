//! Level 2 real-terminal capture for sequence task-stream rendering.
//!
//! Feature: `claudine/features/2026-07-11-sequence-plus/` (spec →
//! *Reporting Concurrency*), review-2 finding 4 and review-3 finding 3.
//!
//! ## Shell fixtures vs. prompt fixtures
//!
//! The shell fixtures here exercise the task decorator directly. The prompt
//! fixtures additionally cross the provider protocol, the semantic parser, and
//! the live semantic sink before reaching the same decorator — the hops
//! review-2 found were bypassing it. They stub `claude`, not `goose`, because
//! `goose` carries no `stream_protocol` and so never reaches the semantic
//! spawn at all.
//!
//! Both surviving provider paths are covered here. A third — a
//! post-parser-failure raw fallback — used to exist and is now gone: no
//! `SemanticStreamParser` implementation ever constructed the
//! `StreamParseError::Fatal` that gated it, so neither scripted input nor any
//! real provider stream could reach it. Review-4 finding 6 removed the whole
//! parser error channel rather than leave an emitter no input can drive.
//!
//! ## Why a real pane, when L1 already asserts the frames
//!
//! The L1 suite (`sequence_groups.rs`, `render::task_stream::tests`) is the
//! authority on frame *atomicity* and exact bytes: it captures stdout and
//! stderr as two separate pipes and compares SGR sequences verbatim. That is
//! precisely what it cannot do here — a reader never sees two pipes. They see
//! one pane in which status framing (stderr) and task data (stdout) are
//! **interleaved in arrival order**, folded at the pane's real width, and
//! re-emitted by the terminal's own SGR handling.
//!
//! These tests therefore assert only what the separated-pipe view cannot
//! reach:
//!
//! - a body line's color bar still matches its header's *after* both channels
//!   have been merged by the terminal (`bar_color`);
//! - nothing overflows the pane, so the terminal never hard-wraps a frame and
//!   drops its gutter — the failure mode that made serial work lurch back to
//!   column 0 while parallel work stayed indented;
//! - a provider's Markdown answer (long prose and a fenced code block), sent
//!   as one message, as streamed deltas, or as Codex's final message, folds
//!   inside the gutter of a narrow pane with every word intact;
//! - the degraded shapes (`NO_COLOR`, non-UTF-8 locale) survive an actual
//!   capability handshake rather than a constructed `Terminal`.
//!
//! L1 keeps the byte-equality and torn-escape assertions. This file
//! deliberately makes none.
//!
//! ## Capture caveats honored here
//!
//! - **tmux collapses SGR.** [`bar_color`] reads the active foreground at the
//!   gutter as an indexed or RGB color, so attribution checks compare colors.
//! - **`capture()` sees the visible pane only, never scrollback.** Every
//!   fixture is sized so its whole run fits in the pane, and each run starts
//!   from a cleared pane.
//!
//! Run via the canonical recipe:
//!
//! ```text
//! just test-l2
//! ```

#[allow(deprecated)]
use assert_cmd::cargo::cargo_bin;
use biscuit_test_harness::tmux::TmuxHarness;
use biscuit_test_harness::{CapturedFrame, TerminalHarness, strip_ansi};
use serial_test::serial;
use std::fs;
use std::path::PathBuf;
use std::time::{Duration, Instant};
use test_toolkit::{Backend, Level, require_level};

use crate::common;
use common::{TestWorkspace, augmented_path, clear_no_color, write, write_executable};

/// A parallel group of two named tasks, each printing one identifiable line.
///
/// Two members, not more: the contract under test is "a body line carries its
/// own task's bar", and two tasks with distinct palette entries is the smallest
/// fixture that can fail it.
const PARALLEL_DOC: &str = "\
kind: sequence
sequence:
  - name: alpha
    group:
      name: bundle
      tasks:
        - name: fetch-data
          shell: \"printf 'fetched\\n'\"
        - name: render-page
          shell: \"printf 'rendered\\n'\"
";

/// Two concurrent shell tasks that alternate *delayed* stdout and stderr.
///
/// The delays are the fixture's whole point (review-5 finding 2). With the old
/// buffered runner both tasks were silent until they exited, so the pane showed
/// each task's output as one block ordered by completion. Staggering the sleeps
/// makes the correct arrival order differ from every completion order: the
/// interleave `alpha-out`, `beta-err`, `alpha-err`, `beta-out` is reachable only
/// if each line is framed as it arrives.
///
/// stderr is on both tasks because it is the channel that used to bypass the
/// sink entirely — `Stdio::inherit()` put it on the terminal with no bar, no
/// label, and no coordination with a sibling's writes.
const INTERLEAVED_DOC: &str = "\
kind: sequence
sequence:
  - name: alpha
    group:
      name: bundle
      tasks:
        - name: emit-one
          shell: \"printf 'alpha-out\\n'; sleep 1.2; printf 'alpha-err\\n' >&2\"
        - name: emit-two
          shell: \"sleep 0.6; printf 'beta-err\\n' >&2; sleep 1.2; printf 'beta-out\\n'\"
";

/// A serial shell task followed by a parallel group, each emitting a body line long
/// enough to need folding in a narrow pane.
///
/// The pairing is the point: the same long payload rendered under an invisible
/// bar and under a colored one must fold at the same column and keep the same
/// two-column gutter on every continuation line.
const MIXED_WIDTH_DOC: &str = "\
kind: sequence
sequence:
  - name: ser-task
    shell: \"printf 'alpha bravo charlie delta echo foxtrot golf hotel india juliett\\n'\"
  - name: parallel-step
    group:
      name: parallel-bundle
      tasks:
        - name: par-task
          shell: \"printf 'alpha bravo charlie delta echo foxtrot golf hotel india juliett\\n'\"
";

/// A dynamic source that resolves to nothing — the ratified graceful no-op.
const ZERO_STEP_DOC: &str = "\
---
items: []
sequence: \"{{ items }}\"
---
Work on {{seq}}.
";

/// A parallel group of two **prompt** tasks, both driven by the same scripted
/// provider stub.
///
/// Prompt tasks, not shell: a `shell:` body reaches the pane through the task
/// decorator directly, whereas a prompt task's text first crosses the provider
/// protocol, the semantic parser, and the stdout/stderr merge. Those are the
/// hops that can strip attribution, and only a prompt fixture walks them.
const PARALLEL_PROMPT_DOC: &str = "\
kind: sequence
sequence:
  - name: alpha
    group:
      name: bundle
      tasks:
        - name: task-one
          prompt: one.md
        - name: task-two
          prompt: two.md
";

/// A parallel group whose prompt documents both hand off through `proxy`.
///
/// The first target refuses from `initialize`, before provider launch. The second
/// target succeeds, and the later reader proves that the tolerant group settled
/// before the sequence continued and that declaration-ordered state merge
/// remained sequence-owned across both handoffs.
const PARALLEL_PROXY_FAILURE_DOC: &str = "\
kind: sequence
shared: initial
sequence:
  - name: proxy-group
    group:
      name: bundle
      fail_fast: false
      tasks:
        - name: failing-proxy
          initialize:
            - set: {shared: from-failing}
          sequence:
            - { name: route-failure, prompt: one.md }
        - name: surviving-proxy
          initialize:
            - set: {shared: from-survivor}
          sequence:
            - { name: route-success, prompt: two.md }
  - name: verify-merge
    prompt: reader.md
";

/// A single prompt task whose provider holds a partial Markdown block, then
/// stays alive well past the idle-flush window.
const IDLE_FLUSH_DOC: &str = "\
kind: sequence
sequence:
  - name: alpha
    group:
      name: bundle
      tasks:
        - name: slow-task
          prompt: one.md
";

/// Scripted `claude` stream-json emitting one assistant block, one reasoning
/// delta, and one tool call — the three provider-side shapes whose task
/// attribution review-2 repaired.
///
/// `claude` rather than `goose`: `goose` has no `stream_protocol`, so it never
/// reaches the semantic spawn at all. Every pre-existing sequence fixture stubs
/// `goose` and therefore proves nothing about the provider paths.
const CLAUDE_STREAM_STUB: &str = r#"#!/bin/sh
printf '%s\n' '{"type":"system","subtype":"init","session_id":"stub-1","model":"stub-model"}'
printf '%s\n' '{"type":"content_block_delta","delta":{"type":"thinking_delta","thinking":"weighing-options"}}'
printf '%s\n' '{"type":"assistant","message":{"content":[{"type":"text","text":"body-payload"}]}}'
printf '%s\n' '{"type":"tool_use","name":"Bash","input":{"command":"stub-tool-call"}}'
printf '%s\n' '{"type":"result","subtype":"success","is_error":false,"result":"done"}'
exit 0
"#;

/// The same semantic shapes with deliberate spacing between channels.
///
/// Separate stdout/stderr reader tasks cannot impose an order on writes that
/// happen in the same scheduler slice. The spacing makes the provider's
/// observable reasoning → body → tool order unambiguous at the real-terminal
/// merge boundary exercised by MM-S10.
///
/// It also answers with the `relay-…` word of the prompt it was given, when
/// there is one, so the pane shows a value the launched document read.
const CLAUDE_ORDERED_STREAM_STUB: &str = r#"#!/bin/sh
relay=$(sed -n 's/.*\(relay-[a-z-]*\).*/\1/p' | head -n 1)
printf '%s\n' '{"type":"system","subtype":"init","session_id":"stub-ordered","model":"stub-model"}'
printf '%s\n' '{"type":"content_block_delta","delta":{"type":"thinking_delta","thinking":"weighing-options"}}'
sleep 0.3
printf '%s\n' '{"type":"assistant","message":{"content":[{"type":"text","text":"body-payload"}]}}'
if [ -n "$relay" ]; then
  printf '{"type":"assistant","message":{"content":[{"type":"text","text":"target-read %s"}]}}\n' "$relay"
fi
sleep 0.3
printf '%s\n' '{"type":"tool_use","name":"Bash","input":{"command":"stub-tool-call"}}'
printf '%s\n' '{"type":"result","subtype":"success","is_error":false,"result":"done"}'
exit 0
"#;

/// Scripted `claude` that emits one *held* Markdown block and then stalls.
///
/// The trailing newline is load-bearing: `AssistantStream::append` streams a
/// partial line immediately, but a complete, non-list, non-sentence-terminated
/// line goes into the block buffer and is held. Only the idle flush can then
/// surface it — which is the path under test.
///
/// The post-stall marker is what makes the test discriminating. The
/// end-of-stream `close()` drain also flushes a held block and also decorates
/// it, so "the block reached the pane with a bar" is true either way. Emitting
/// a later event *after* the stall separates them: an idle flush puts the block
/// ahead of that marker, `close()` puts it behind.
///
/// The stall lasts until the test creates [`IDLE_RELEASE_FILE`], which it does
/// once the block is visible. A fixed stall had to outlast the ticker's
/// *second* tick (cadence and silence window are one value, so the first tick
/// rarely flushes) plus load margin; one too short let `close()` drain the
/// block first.
fn claude_idle_stub() -> String {
    format!(
        r#"#!/bin/sh
printf '%s\n' '{{"type":"system","subtype":"init","session_id":"stub-idle","model":"stub-model"}}'
printf '%s\n' '{{"type":"assistant","message":{{"content":[{{"type":"text","text":"held-idle-block\n"}}]}}}}'
i=0
while [ ! -e "$HOME/{IDLE_RELEASE_FILE}" ] && [ "$i" -lt {IDLE_STALL_POLLS} ]; do sleep 0.05; i=$((i + 1)); done
printf '%s\n' '{{"type":"tool_use","name":"Bash","input":{{"command":"post-stall-marker"}}}}'
printf '%s\n' '{{"type":"result","subtype":"success","is_error":false,"result":"done"}}'
exit 0
"#
    )
}

/// The idle-flush cadence this fixture drives the real binary at.
///
/// Short, because nothing below depends on a tick landing in time: the stub
/// stalls until the flushed block is *seen* in the pane, so a loaded runner
/// that starves the ticker only delays the release instead of failing it.
const IDLE_FLUSH_INTERVAL: &str = "0.5s";

/// File, under the staged `HOME`, whose creation ends [`claude_idle_stub`]'s
/// stall. The test creates it once the idle-flushed block is in the pane.
const IDLE_RELEASE_FILE: &str = "idle-release";

/// Upper bound on [`claude_idle_stub`]'s stall, in 50 ms polls (30 s), so a
/// regressed flush still lets the run finish and fail on the order assertion
/// rather than hang the pane.
const IDLE_STALL_POLLS: u32 = 600;

/// How long the test watches the pane for the idle-flushed block before
/// releasing the stub anyway.
const IDLE_FLUSH_OBSERVE: Duration = Duration::from_secs(25);

/// The shell approvals [`stage`] saves in the staged home, covering every
/// `shell:` task of the fixture documents above: a pane is a terminal, so an
/// unapproved task would prompt instead of running.
///
/// The single `printf` tasks are approved by program: their argument holds
/// the newline the YAML decodes, and an `exact` rule carrying it does not
/// cover them. The `;` scripts are approved as their decoded bytes.
const SHELL_RULES: [&str; 3] = [
    "prefix printf",
    "exact printf 'alpha-out\n'; sleep 1.2; printf 'alpha-err\n' >&2",
    "exact sleep 0.6; printf 'beta-err\n' >&2; sleep 1.2; printf 'beta-out\n'",
];

struct Staged {
    workspace: TestWorkspace,
    bin_dir: PathBuf,
    doc: PathBuf,
    /// The `--<provider>` selector `run_in_pane` passes to `claudine sequence`.
    provider_flag: &'static str,
}

/// Stage a workspace holding `doc_body` plus a `goose` stub.
///
/// A `kind: sequence` body is a YAML sequence and is written to `seq.yaml`:
/// only a YAML sequence may give its rows actions. Anything else is a Markdown
/// sequence document at `seq.md`, whose rows are states.
///
/// `.claudine/config.yaml` is written because a pane is a real TTY: without an
/// existing config the first-run onboarding wizard takes the terminal and the
/// sequence never runs. `.darkmatter.yaml` saves [`SHELL_RULES`].
fn stage(name: &str, doc_body: &str) -> Staged {
    let workspace = TestWorkspace::named(name);
    let root = workspace.path().to_path_buf();

    let bin_dir = root.join("bin");
    fs::create_dir_all(&bin_dir).unwrap();
    write_executable(
        &bin_dir.join("goose"),
        "#!/bin/sh\nprintf 'agent-said\\n'\nexit 0\n",
    );

    write(&root.join(".claudine/config.yaml"), "{}");
    // The commands hold newlines, which `write_shell_permissions` would read
    // as rule separators.
    let rules: Vec<String> = SHELL_RULES
        .iter()
        .map(|rule| serde_json::to_string(rule).unwrap())
        .collect();
    write(
        &root.join(".darkmatter.yaml"),
        &format!("permissions:\n  shell-commands: [{}]\n", rules.join(", ")),
    );
    let doc = root.join(if doc_body.starts_with("kind: sequence") { "seq.yaml" } else { "seq.md" });
    write(&doc, doc_body);

    Staged {
        workspace,
        bin_dir,
        doc,
        provider_flag: "--goose",
    }
}

/// Stage a workspace whose prompt tasks are served by `stub`, a scripted
/// `claude` stream-json script on `PATH`.
///
/// A shell script, not a test-only binary: an L2 probe must not ship as a
/// production bin, and `PATH` interposition is how every other provider
/// fixture in this crate injects a deterministic stream.
fn stage_prompt(name: &str, doc_body: &str, stub: &str) -> Staged {
    let mut staged = stage(name, doc_body);
    let root = staged.workspace.path().to_path_buf();

    write_executable(&staged.bin_dir.join("claude"), stub);
    // Direct-compose members, not inline: these rows are about task stream
    // attribution, and a root `prompt:` would make each member an inline
    // document whose completion verdict demands the agent write the file. The
    // stream stubs emit a transcript and touch nothing.
    for member in ["one.md", "two.md"] {
        write(&root.join(member), "---\ntitle: member\n---\n\nMember.\n");
    }
    write(&staged.doc, doc_body);
    staged.provider_flag = "--claude";
    staged
}

struct Capture {
    frame: CapturedFrame,
    exit_code: i32,
}

/// Bracket- and glob-free exit marker (see `level2_typed_error_render_capture`).
const EXIT_MARKER: &str = "claudine_rc:";

/// The last status Claudine emits before the first step runs.
///
/// Deliberately *not* "Starting pre-flight checks": that one now precedes
/// Phase 1c, so it no longer marks the end of pre-flight. This one does, which
/// is what the frame-slicing helpers need — everything after it is rendered
/// task output.
///
/// Just the label, not the sentence: the narrow-pane fixture folds
/// "Preflight: shell commands approved for all N step(s)…" mid-phrase, so any
/// longer needle silently matches nothing and the region comes back empty.
const PREFLIGHT_DONE_MARKER: &str = "Preflight:";

fn parse_exit_marker(plain: &str) -> Option<i32> {
    plain.lines().find_map(|line| {
        let rest = line.trim_start().strip_prefix(EXIT_MARKER)?;
        let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
        digits.parse().ok()
    })
}

fn wait_for_exit_marker(harness: &mut TmuxHarness, deadline: Duration) -> Capture {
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

/// Run `claudine sequence --goose <doc>` in a pane of `cols`x`rows` and
/// capture the finished frame.
///
/// `extra_env` is the capability lever each test pulls; everything else is held
/// fixed so a difference in the capture is attributable to it.
fn run_in_pane(
    harness: &mut TmuxHarness,
    staged: &Staged,
    cols: u32,
    rows: u32,
    extra_env: &[(&str, &str)],
) -> Capture {
    launch_in_pane(harness, staged, cols, rows, extra_env);
    finish_in_pane(harness, Duration::from_secs(45))
}

/// Type [`run_in_pane`]'s command into the pane and return without waiting,
/// for a test that must act while the run is still in flight.
fn launch_in_pane(
    harness: &mut TmuxHarness,
    staged: &Staged,
    cols: u32,
    rows: u32,
    extra_env: &[(&str, &str)],
) {
    harness.resize(cols, rows).expect("resize pane");

    let claudine = cargo_bin("claudine").display().to_string();
    let home = staged.workspace.path().to_string_lossy().into_owned();
    let path = augmented_path(&staged.bin_dir);
    let path = path.to_string_lossy().into_owned();

    // A fixture that does not itself select `NO_COLOR` is asserting the *colored*
    // contract, so an ambient `NO_COLOR` on the host must not reach it. See
    // `common::clear_no_color` for why `extra_env` cannot express this.
    if !extra_env.iter().any(|(key, _)| *key == "NO_COLOR") {
        clear_no_color(harness);
    }

    harness.send_text(b"clear\n").expect("clear pane");
    let _ = biscuit_test_harness::wait_for_prompt(harness);
    harness
        .send_text(format!("cd {}\n", staged.workspace.path().display()).as_bytes())
        .expect("cd into workspace");
    let _ = biscuit_test_harness::wait_for_prompt(harness);
    harness.send_text(b"clear\n").expect("clear pane");
    let _ = biscuit_test_harness::wait_for_prompt(harness);

    let cmd = format!(
        "{claudine} sequence {} {}; echo {EXIT_MARKER}$?",
        staged.provider_flag,
        staged.doc.display()
    );
    let mut env: Vec<(&str, &str)> = vec![("HOME", home.as_str()), ("PATH", path.as_str())];
    env.extend_from_slice(extra_env);
    harness
        .send_command_with_env(&cmd, &env)
        .expect("send claudine command");
}

/// Wait out a [`launch_in_pane`] run and capture its finished frame.
fn finish_in_pane(harness: &mut TmuxHarness, deadline: Duration) -> Capture {
    let capture = wait_for_exit_marker(harness, deadline);
    let _ = biscuit_test_harness::wait_for_prompt(harness);
    capture
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
enum BarColor {
    Indexed(u8),
    Rgb(u8, u8, u8),
}

/// The foreground tmux's semicolon-form SGR leaves active at the gutter.
fn bar_color(line: &str) -> Option<BarColor> {
    let (before_bar, _) = line.split_once('│')?;
    let mut foreground = None;
    for sequence in before_bar.split("\x1b[").skip(1) {
        let Some(end) = sequence.find(|ch| ('@'..='~').contains(&ch)) else { continue };
        if sequence.as_bytes()[end] != b'm' {
            continue;
        }
        let mut params = sequence[..end].split(';');
        while let Some(param) = params.next() {
            match param {
                "" | "0" | "39" => foreground = None,
                "38" | "48" | "58" => {
                    let mode = params.next();
                    let mut channel = || params.next().and_then(|value| value.parse::<u8>().ok());
                    let color = match mode {
                        Some("5") => channel().map(BarColor::Indexed),
                        Some("2") => match (channel(), channel(), channel()) {
                            (Some(red), Some(green), Some(blue)) => Some(BarColor::Rgb(red, green, blue)),
                            _ => None,
                        },
                        _ => break,
                    };
                    if param == "38" && color.is_some() {
                        foreground = color;
                    }
                }
                _ => match param.parse::<u8>() {
                    Ok(code @ 30..=37) => foreground = Some(BarColor::Indexed(code - 30)),
                    Ok(code @ 90..=97) => foreground = Some(BarColor::Indexed(code - 90 + 8)),
                    _ => {}
                },
            }
        }
    }
    foreground
}

#[test]
fn level2_gutter_color_follows_foreground_changes_in_tmux() {
    require_level!(Level::L2, TmuxHarness::available(), Backend::Tmux);

    let mut harness = TmuxHarness::shared_or_spawn().expect("tmux harness");
    // `│` is typed as octal escapes: macOS bash 3.2 garbles typed multibyte input
    // outside a UTF-8 locale.
    harness.send_text(concat!(
        "printf '\\033[1;38;5;45m\\342\\224\\202indexed\\033[0m\\n",
        "\\033[38;2;3;4;5m\\342\\224\\202rgb\\033[0m\\n",
        "\\033[38;5;45mprefix\\033[39m\\342\\224\\202default\\033[0m\\n",
        "\\033[38;2;3;4;5mprefix\\033[0m\\342\\224\\202reset\\n",
        "\\033[38;5;45;48;2;39;0;0m\\342\\224\\202background\\033[0m\\n",
        "\\033[48;5;45m\\342\\224\\202background-only\\033[0m\\n",
        "\\033[31m\\342\\224\\202basic\\033[0m\\n\\033[93m\\342\\224\\202bright\\033[0m\\n'; echo claudine_rc:$?\n",
    ).as_bytes()).expect("paint sample gutters");
    let capture = wait_for_exit_marker(&mut harness, Duration::from_secs(10));
    assert_eq!(capture.exit_code, 0);
    for (visible, expected) in [
        ("│indexed", Some(BarColor::Indexed(45))),
        ("│rgb", Some(BarColor::Rgb(3, 4, 5))),
        ("prefix│default", None),
        ("prefix│reset", None),
        ("│background", Some(BarColor::Indexed(45))),
        ("│background-only", None),
        ("│basic", Some(BarColor::Indexed(1))),
        ("│bright", Some(BarColor::Indexed(11))),
    ] {
        let line = capture.frame.raw.lines().find(|line| strip_ansi(line) == visible)
            .unwrap_or_else(|| panic!("missing `{visible}` in pane: {:?}", capture.frame.raw));
        assert_eq!(bar_color(line), expected, "foreground at {line:?}");
    }
}

/// The column `needle` starts at, counting characters rather than bytes.
///
/// Columns, not bytes: `│` is one column and three UTF-8 bytes, so a byte
/// offset would report the two gutters as different widths when they are not.
fn column_of(line: &str, needle: &str) -> Option<usize> {
    line.find(needle).map(|byte| line[..byte].chars().count())
}

/// Every visible line of the run, from the end of pre-flight to the exit marker.
///
/// Bounding the region matters: the shell prompt and the echoed command line
/// both contain the task names, and an unbounded search would let them satisfy
/// an assertion the rendered frames were supposed to.
fn framed_region(plain: &str) -> Vec<&str> {
    plain
        .lines()
        .skip_while(|line| !line.contains(PREFLIGHT_DONE_MARKER))
        .take_while(|line| !line.trim_start().starts_with(EXIT_MARKER))
        .collect()
}

/// Every *rendered* line of the run, keeping escapes.
fn framed_region_raw<'a>(raw: &'a str, plain_marker: &str) -> Vec<&'a str> {
    raw.lines()
        .skip_while(|line| !line.contains(plain_marker))
        .take_while(|line| !line.contains(EXIT_MARKER))
        .collect()
}

/// The capture's rows with tmux's *soft* wraps undone, escapes intact.
///
/// `capture-pane` emits one row per **pane** row, so a logical line wider than
/// the pane arrives as several rows split at column `cols` — tmux folds by
/// column, not by word, so the break lands mid-word and can fall inside a
/// needle. Any `raw.lines()`/`plain.contains()` search over the rows as
/// captured is therefore a function of where the fold happened to land, which
/// is why such an assertion presents as flaky rather than as broken: the
/// zero-step notice embeds the staged document's absolute path, whose length
/// moves per run (pid, nanosecond stamp, counter), so each run splits the
/// sentence in a different place. Rejoining first makes the search depend on
/// the *text*, not on the geometry.
///
/// A row continues its predecessor exactly when the predecessor filled the
/// pane; tmux trims trailing blanks, so a short row is a real line ending.
///
/// Rows are joined **raw**, keeping their escapes: a `plain`-only dewrap would
/// answer "did the text arrive" and silently lose "was it styled", which is
/// half of what the caller is asserting. Widen with care — a hard-terminated
/// line that happens to be exactly `cols` wide is indistinguishable from a
/// wrapped one and will be joined to its successor.
fn dewrap_rows(raw: &str, cols: usize) -> Vec<String> {
    let mut logical: Vec<String> = Vec::new();
    let mut continues = false;
    for row in raw.lines() {
        match logical.last_mut() {
            Some(previous) if continues => previous.push_str(row),
            _ => logical.push(row.to_string()),
        }
        continues = strip_ansi(row).chars().count() >= cols;
    }
    logical
}

/// The four markers `INTERLEAVED_DOC` emits, in the order they are *produced*.
const INTERLEAVED_ARRIVALS: [&str; 4] = ["alpha-out", "beta-err", "alpha-err", "beta-out"];

/// Which task owns each marker, and which channel it came from.
const INTERLEAVED_OWNERS: [(&str, &str); 4] = [
    ("alpha-out", "emit-one"),
    ("beta-err", "emit-two"),
    ("alpha-err", "emit-one"),
    ("beta-out", "emit-two"),
];

// A cold harness can force optimistic color into the pane. Pin the actual
// capability inputs for the indexed attribution fixtures on warm panes too.
const INDEXED_COLOR_ENV: &[(&str, &str)] = &[
    ("TERM", "xterm-256color"),
    ("COLORTERM", ""),
    ("FORCE_COLOR", "0"),
];

/// The single pane line carrying `marker`, asserting it is carried exactly once
/// and shares that line with no other marker.
///
/// Both halves are the tearing assertion. A marker on two lines means a frame
/// was split mid-line; two markers on one line means two writers spliced into
/// one. Neither can happen while every frame goes through the synchronized sink
/// as a whole line.
fn sole_line_with<'a>(lines: &[&'a str], marker: &str) -> &'a str {
    let carrying: Vec<&&str> = lines.iter().filter(|line| line.contains(marker)).collect();
    assert_eq!(
        carrying.len(),
        1,
        "`{marker}` should occupy exactly one line, saw {}: {carrying:#?}",
        carrying.len()
    );
    let line = *carrying[0];
    for other in INTERLEAVED_ARRIVALS {
        assert!(
            other == marker || !line.contains(other),
            "`{marker}` and `{other}` were spliced into one torn line: {line:?}"
        );
    }
    line
}

/// Two concurrent shell tasks alternating delayed stdout and stderr must reach
/// the pane live, in arrival order, each line attributed to its own task.
///
/// This is the review-5 finding-2 regression, and the pane is the only place it
/// is decidable. The old runner inherited stderr — so half of this output never
/// entered the sink at all — and emitted stdout only after each command
/// returned, so the pane showed two blocks ordered by completion rather than
/// four lines ordered by arrival. Separated pipes cannot show either defect:
/// they have no merged stream to order and no terminal for an un-sunk stderr to
/// tear against.
#[test]
#[serial(level2_terminal)]
fn level2_interleaved_shell_streams_arrive_live_and_attributed_in_tmux() {
    assert_interleaved_shell_attribution(&[
        ("TERM", "xterm-256color"),
        ("COLORTERM", "truecolor"),
        ("FORCE_COLOR", "0"),
    ], true);
}

#[test]
#[serial(level2_terminal)]
fn level2_interleaved_shell_streams_keep_indexed_attribution_in_tmux() {
    assert_interleaved_shell_attribution(INDEXED_COLOR_ENV, false);
}

fn assert_interleaved_shell_attribution(env: &[(&str, &str)], rgb: bool) {
    require_level!(Level::L2, TmuxHarness::available(), Backend::Tmux);

    let mut harness = TmuxHarness::shared_or_spawn().expect("tmux harness");
    let staged = stage("claudine-l2-taskstream-interleaved", INTERLEAVED_DOC);
    let capture = run_in_pane(&mut harness, &staged, 100, 50, env);

    assert_eq!(
        capture.exit_code, 0,
        "the interleaved group must succeed.\nplain:\n{}",
        capture.frame.plain
    );

    let lines = framed_region_raw(&capture.frame.raw, PREFLIGHT_DONE_MARKER);

    // Arrival order, which is also the only order a live stream can produce.
    // A completion-ordered stream groups by task — `alpha-out alpha-err
    // beta-err beta-out` — and fails here.
    let positions: Vec<usize> = INTERLEAVED_ARRIVALS
        .iter()
        .map(|marker| {
            lines
                .iter()
                .position(|line| line.contains(marker))
                .unwrap_or_else(|| panic!("`{marker}` never reached the pane.\nregion:\n{lines:#?}"))
        })
        .collect();
    assert!(
        positions.windows(2).all(|pair| pair[0] < pair[1]),
        "concurrent output is grouped by completion rather than line arrival: \
         {INTERLEAVED_ARRIVALS:?} landed at {positions:?}\nregion:\n{lines:#?}"
    );

    // Attribution, including for stderr — the channel that used to reach the
    // terminal with no bar at all.
    for (marker, task) in INTERLEAVED_OWNERS {
        let header = lines
            .iter()
            .find(|line| line.contains('▶') && line.contains(task))
            .unwrap_or_else(|| panic!("no header for `{task}`.\nregion:\n{lines:#?}"));
        let header_color = bar_color(header)
            .unwrap_or_else(|| panic!("header for `{task}` drew no colored bar: {header:?}"));
        let expected_depth = if rgb {
            matches!(header_color, BarColor::Rgb(..))
        } else {
            matches!(header_color, BarColor::Indexed(16..=255))
        };
        assert!(expected_depth, "header for `{task}` drew an unexpected color: {header:?}");
        let line = sole_line_with(&lines, marker);
        let line_color = bar_color(line)
            .unwrap_or_else(|| panic!("`{marker}` reached the pane with no bar: {line:?}"));
        assert_eq!(
            header_color, line_color,
            "`{marker}` is attributed to a different task than `{task}`, whose \
             command produced it"
        );
    }
}

/// The same interleave with color gone: attribution and ordering must survive
/// on the text alone.
///
/// Color is the redundant channel. Under `NO_COLOR` a reader has only the
/// header and footer naming each task and the arrival order of the lines
/// between them, so both have to hold without a single escape in the region.
#[test]
#[serial(level2_terminal)]
fn level2_interleaved_shell_streams_keep_order_and_names_without_color_in_tmux() {
    require_level!(Level::L2, TmuxHarness::available(), Backend::Tmux);

    let mut harness = TmuxHarness::shared_or_spawn().expect("tmux harness");
    let staged = stage("claudine-l2-taskstream-interleaved-nocolor", INTERLEAVED_DOC);
    let capture = run_in_pane(&mut harness, &staged, 100, 50, &[("NO_COLOR", "1")]);

    assert_eq!(
        capture.exit_code, 0,
        "the interleaved group must succeed under NO_COLOR.\nplain:\n{}",
        capture.frame.plain
    );

    let raw_region = framed_region_raw(&capture.frame.raw, PREFLIGHT_DONE_MARKER);
    for line in &raw_region {
        assert!(
            bar_color(line).is_none(),
            "a bar was still painted under NO_COLOR: {line:?}"
        );
    }

    let lines = framed_region(&capture.frame.plain);
    let positions: Vec<usize> = INTERLEAVED_ARRIVALS
        .iter()
        .map(|marker| {
            lines
                .iter()
                .position(|line| line.contains(marker))
                .unwrap_or_else(|| {
                    panic!("`{marker}` never reached the pane without color.\nregion:\n{lines:#?}")
                })
        })
        .collect();
    assert!(
        positions.windows(2).all(|pair| pair[0] < pair[1]),
        "arrival order was lost without color: {INTERLEAVED_ARRIVALS:?} landed \
         at {positions:?}\nregion:\n{lines:#?}"
    );

    // Each marker still occupies one whole, unspliced line.
    for marker in INTERLEAVED_ARRIVALS {
        sole_line_with(&lines, marker);
    }

    // The attribution that has to carry the whole load once color is gone.
    for task in ["emit-one", "emit-two"] {
        assert!(
            lines
                .iter()
                .any(|line| line.contains('▶') && line.contains(task)),
            "`{task}` has no named header without color.\nregion:\n{lines:#?}"
        );
        assert!(
            lines
                .iter()
                .any(|line| line.contains(task) && line.contains("succeeded")),
            "`{task}` has no named outcome footer without color.\nregion:\n{lines:#?}"
        );
    }
}

/// The body a task actually printed must carry that task's own bar color,
/// **after** the terminal has merged the status and data channels into one
/// visible stream.
///
/// This is the assertion the L1 suite structurally cannot make. `sequence_groups.rs`
/// compares a header captured from the stderr pipe against a body captured from
/// the stdout pipe; a reader has neither pipe. Here both lines come out of the
/// same pane, in arrival order, re-rendered by tmux — which is the only place
/// the claim "you can tell whose output this is" is actually true or false.
#[test]
#[serial(level2_terminal)]
fn level2_parallel_task_bodies_carry_their_own_bar_color_in_tmux() {
    require_level!(Level::L2, TmuxHarness::available(), Backend::Tmux);

    let mut harness = TmuxHarness::shared_or_spawn().expect("tmux harness");
    let staged = stage("claudine-l2-taskstream-color", PARALLEL_DOC);
    let capture = run_in_pane(&mut harness, &staged, 100, 50, INDEXED_COLOR_ENV);

    assert_eq!(
        capture.exit_code, 0,
        "the parallel group must succeed.\nplain:\n{}",
        capture.frame.plain
    );

    let lines = framed_region_raw(&capture.frame.raw, PREFLIGHT_DONE_MARKER);
    let mut colors = Vec::new();
    for (task, payload) in [("fetch-data", "fetched"), ("render-page", "rendered")] {
        let header = lines
            .iter()
            .find(|line| line.contains('▶') && line.contains(task))
            .unwrap_or_else(|| panic!("no header for `{task}`.\nraw region:\n{lines:#?}"));
        let body = lines
            .iter()
            .find(|line| line.contains(payload))
            .unwrap_or_else(|| panic!("`{payload}` never reached the pane.\nraw region:\n{lines:#?}"));

        let header_color = bar_color(header)
            .unwrap_or_else(|| panic!("header for `{task}` drew no colored bar: {header:?}"));
        let body_color = bar_color(body)
            .unwrap_or_else(|| panic!("body for `{task}` drew no colored bar: {body:?}"));
        assert_eq!(
            header_color, body_color,
            "`{task}`'s body line is attributed to a different task than its \
             header once both channels reach the same pane"
        );
        colors.push(body_color);
    }

    assert_ne!(
        colors[0], colors[1],
        "two concurrent tasks painted the same bar, so their interleaved body \
         lines are indistinguishable in the pane"
    );
}

/// Every line a *prompt* task emits — assistant body, reasoning, tool status —
/// must still name its owner once it has crossed the provider protocol and the
/// stdout/stderr merge.
///
/// This is the review-3 finding-3 gap. The shell fixtures above prove the bar
/// renderer; they never reach `run_child_stream_semantic`, because `goose` has
/// no stream protocol. A `claude` stub does, so this is the only case in which
/// the parser, the live semantic sink, and the task decorator are all in the
/// path at once — and the pane is the only place their combined output is
/// judged, since a reader has neither pipe.
///
/// Reasoning and tool lines are *status* (stderr) while the body is *data*
/// (stdout). The channel split itself is asserted at L1
/// (`stream_io.rs`, `sequence_groups.rs::parallel_prompt_task_splits_data_and_status`);
/// what only a pane can show is that both channels still carry the same bar
/// after being interleaved.
#[test]
#[serial(level2_terminal)]
fn level2_parallel_prompt_streams_keep_task_attribution_in_tmux() {
    require_level!(Level::L2, TmuxHarness::available(), Backend::Tmux);

    let mut harness = TmuxHarness::shared_or_spawn().expect("tmux harness");
    let staged = stage_prompt(
        "claudine-l2-prompt-attribution",
        PARALLEL_PROMPT_DOC,
        CLAUDE_STREAM_STUB,
    );
    // A tall pane, because `capture()` has no scrollback and a prompt run
    // renders two system-prompt panels on top of the task stream.
    let capture = run_in_pane(&mut harness, &staged, 110, 130, INDEXED_COLOR_ENV);

    assert_eq!(
        capture.exit_code, 0,
        "the parallel prompt group must succeed.\nplain:\n{}",
        capture.frame.plain
    );

    let lines = framed_region_raw(&capture.frame.raw, PREFLIGHT_DONE_MARKER);
    let mut header_colors = Vec::new();
    for task in ["task-one", "task-two"] {
        let header = lines
            .iter()
            .find(|line| line.contains('▶') && line.contains(task))
            .unwrap_or_else(|| panic!("no header for `{task}`.\nraw region:\n{lines:#?}"));
        header_colors.push(
            bar_color(header)
                .unwrap_or_else(|| panic!("header for `{task}` drew no colored bar: {header:?}")),
        );
    }
    assert_ne!(
        header_colors[0], header_colors[1],
        "two concurrent prompt tasks painted the same bar, so their interleaved \
         provider output is indistinguishable in the pane"
    );

    // Each of the three repaired provider paths emits one identifiable marker.
    // Both tasks run the same stub, so each marker must appear once per task —
    // and the set of bars painting it must be exactly the set of task bars.
    for (path, marker) in [
        ("assistant body (data)", "body-payload"),
        ("provider reasoning (status)", "weighing-options"),
        ("provider tool status (status)", "stub-tool-call"),
    ] {
        let painted: Vec<BarColor> = lines
            .iter()
            .filter(|line| line.contains(marker))
            .map(|line| {
                bar_color(line).unwrap_or_else(|| {
                    panic!("`{path}` reached the pane with no bar at all: {line:?}")
                })
            })
            .collect();
        let mut distinct = painted.clone();
        distinct.sort();
        distinct.dedup();
        let mut expected = header_colors.clone();
        expected.sort();
        assert_eq!(
            distinct, expected,
            "`{path}` (marker `{marker}`) is not attributed to both owning \
             tasks: saw bars {painted:?}, task bars are {header_colors:?}\
             \nraw region:\n{lines:#?}"
        );
    }

    // Textual attribution must survive alongside the color, per the spec's
    // degradation rule — the footer names the task that produced the stream.
    let plain = framed_region(&capture.frame.plain).join("\n");
    for task in ["task-one", "task-two"] {
        assert!(
            plain
                .lines()
                .any(|line| line.contains(task) && line.contains("succeeded")),
            "`{task}` has no named outcome footer.\nregion:\n{plain}"
        );
    }
}

/// **MM-S10.** A target failure reached through `proxy` remains attributed to
/// its parallel task, while its sibling settles normally and the containing
/// sequence performs its declaration-ordered state merge before continuing.
/// Provider stdout and stderr markers from the surviving task remain on its
/// attributed stream, and status markers retain their order after the terminal
/// merges both channels. Assistant Markdown may flush after a later status
/// event, so no unsupported cross-channel total order is asserted. The value
/// the surviving router authors reaches its target, whose provider answers
/// with it on that task's stream.
#[test]
#[serial(level2_terminal)]
fn level2_mega_merge_s10_parallel_proxy_failure_task_integrity() {
    require_level!(Level::L2, TmuxHarness::available(), Backend::Tmux);

    let mut harness = TmuxHarness::shared_or_spawn().expect("tmux harness");
    let staged = stage_prompt(
        "claudine-l2-parallel-proxy-failure",
        PARALLEL_PROXY_FAILURE_DOC,
        CLAUDE_ORDERED_STREAM_STUB,
    );
    let root = staged.workspace.path();
    write(
        &root.join("one.md"),
        "---\ninitialize:\n  - {proxy: '@failed-target.md'}\n---\n\nFirst router.\n",
    );
    write(
        &root.join("two.md"),
        "---\nhanded: from-second-router\ninitialize:\n  - {proxy: '@success-target.md'}\n---\n\nSecond router.\n",
    );
    write(
        &root.join("failed-target.md"),
        "---\ninitialize:\n  - {error: 'the target refuses to run'}\n---\n\nThis target must not launch.\n",
    );
    write(
        &root.join("success-target.md"),
        "---\ntitle: successful proxied target\n---\n\nSuccessful target reads relay-{{ handed }}.\n",
    );
    write(
        &root.join("reader.md"),
        "---\nstart:\n  info: 'shared is {{ shared }}'\n---\n\nRead merged state.\n",
    );

    let capture = run_in_pane(&mut harness, &staged, 120, 160, INDEXED_COLOR_ENV);
    assert_eq!(
        capture.exit_code, 0,
        "the tolerant group must continue after the failed proxied target.\nplain:\n{}",
        capture.frame.plain
    );

    let plain = framed_region(&capture.frame.plain).join("\n");
    for (task, outcome) in [("failing-proxy", "failed"), ("surviving-proxy", "succeeded")] {
        assert!(
            plain.lines().any(|line| line.contains(task) && line.contains(outcome)),
            "`{task}` must settle with `{outcome}` under its own attribution.\nregion:\n{plain}"
        );
    }
    assert!(
        plain.contains("step 2/2 succeeded"),
        "the post-group verification step must settle successfully.\nregion:\n{plain}"
    );
    assert!(
        plain.contains("shared is from-survivor"),
        "the later-declared surviving task must win the deterministic state merge, \
         and the next step must observe it.\nregion:\n{plain}"
    );
    assert_eq!(
        plain.matches("body-payload").count(),
        2,
        "only the surviving proxy target and the post-group reader may launch; \
         the refused target must not.\nregion:\n{plain}"
    );

    let raw_lines = framed_region_raw(&capture.frame.raw, PREFLIGHT_DONE_MARKER);
    let survivor_header = raw_lines
        .iter()
        .find(|line| line.contains('▶') && line.contains("surviving-proxy"))
        .expect("surviving proxy header");
    let survivor_bar = bar_color(survivor_header).expect("surviving proxy colored bar");
    let marker_position = |marker: &str| {
        raw_lines
            .iter()
            .position(|line| line.contains(marker) && bar_color(line) == Some(survivor_bar))
            .unwrap_or_else(|| panic!("`{marker}` missing from the surviving task's stream"))
    };
    let reasoning = marker_position("weighing-options");
    let _body = marker_position("body-payload");
    let tool = marker_position("stub-tool-call");
    let _inherited = marker_position("target-read relay-from-second-router");
    assert!(
        reasoning < tool,
        "the terminal must preserve order within the surviving provider's status \
         stream; positions were reasoning={reasoning}, tool={tool}"
    );
}

/// A held Markdown block surfaced by the idle flush must still carry its task's
/// bar when it lands, mid-run, in a real pane.
///
/// The stub emits one complete non-terminal line and then stalls, so the block
/// buffer sits untouched and only `flush_idle` can release it. The stall is
/// what makes the assertion honest: the marker appears while the provider is
/// still running, so it cannot have come from the end-of-stream drain.
///
/// `CLAUDINE_IDLE_FLUSH_INTERVAL` is what makes that honesty cheap. The ticker's
/// cadence and silence window are one knob defaulting to 30s. The override
/// moves the *clock*, not the mechanism, and the stall ends only once the
/// flushed block is in the pane (or a 30s bound passes), so the flush still has
/// to arrive ahead of an event the stub emits only after its stall. Only a real
/// binary in a real pane can be observed here, which is why the seam has to be
/// an env var rather than a constructor argument.
#[test]
#[serial(level2_terminal)]
fn level2_prompt_idle_flush_keeps_the_task_bar_in_tmux() {
    require_level!(Level::L2, TmuxHarness::available(), Backend::Tmux);

    let mut harness = TmuxHarness::shared_or_spawn().expect("tmux harness");
    let staged = stage_prompt(
        "claudine-l2-prompt-idleflush",
        IDLE_FLUSH_DOC,
        &claude_idle_stub(),
    );
    let env = [INDEXED_COLOR_ENV, &[("CLAUDINE_IDLE_FLUSH_INTERVAL", IDLE_FLUSH_INTERVAL)]].concat();
    launch_in_pane(
        &mut harness,
        &staged,
        110,
        130,
        &env,
    );
    // Hold the provider until the block is visible: while it stalls, only the
    // idle flush can put the block in the pane. Release it either way, so a
    // block that never surfaced fails on the order assertion below.
    let observe_until = Instant::now() + IDLE_FLUSH_OBSERVE;
    while Instant::now() < observe_until
        && !harness.capture().expect("capture pane").plain.contains("held-idle-block")
    {
        std::thread::sleep(Duration::from_millis(50));
    }
    fs::write(staged.workspace.path().join(IDLE_RELEASE_FILE), b"").expect("release the stub");
    let capture = finish_in_pane(&mut harness, Duration::from_secs(60));

    assert_eq!(
        capture.exit_code, 0,
        "the stalled prompt task must still succeed.\nplain:\n{}",
        capture.frame.plain
    );

    let lines = framed_region_raw(&capture.frame.raw, PREFLIGHT_DONE_MARKER);
    let header = lines
        .iter()
        .find(|line| line.contains('▶') && line.contains("slow-task"))
        .unwrap_or_else(|| panic!("no header for `slow-task`.\nraw region:\n{lines:#?}"));
    let header_color = bar_color(header)
        .unwrap_or_else(|| panic!("`slow-task`'s header drew no colored bar: {header:?}"));

    let flushed_at = lines
        .iter()
        .position(|line| line.contains("held-idle-block"))
        .unwrap_or_else(|| {
            panic!("the held block never reached the pane.\nraw region:\n{lines:#?}")
        });
    let flushed_color = bar_color(lines[flushed_at]).unwrap_or_else(|| {
        panic!(
            "the idle-flushed block reached the pane with no bar: {:?}",
            lines[flushed_at]
        )
    });
    assert_eq!(
        header_color, flushed_color,
        "the idle flush surfaced the held block under a different task's bar \
         than the header that announced it"
    );

    // Proof that this was the idle flush and not the end-of-stream drain: the
    // block is ahead of an event the provider only emitted after its stall.
    let post_stall_at = lines
        .iter()
        .position(|line| line.contains("post-stall-marker"))
        .unwrap_or_else(|| {
            panic!("the post-stall marker never reached the pane.\nraw region:\n{lines:#?}")
        });
    assert!(
        flushed_at < post_stall_at,
        "the held block surfaced only after the provider resumed, so `close()` \
         drained it and the idle flush never ran.\nraw region:\n{lines:#?}"
    );
}

/// Serial and parallel work must occupy identical geometry at a narrow width.
///
/// Regression guard, at the only level that could see the defect. The invisible
/// bar takes `BlockQuote`'s custom-prefix path, which folds nothing on its own;
/// with `Layout::default()`'s `word_wrap: None` a serial body line ran past the
/// pane edge and the *terminal* wrapped it, dropping the two-column gutter and
/// restarting the continuation at column 0. Separated pipes cannot show this —
/// they have no width to overflow. A 44-column pane can.
#[test]
#[serial(level2_terminal)]
fn level2_serial_and_parallel_share_one_left_edge_at_narrow_width_in_tmux() {
    require_level!(Level::L2, TmuxHarness::available(), Backend::Tmux);

    const COLS: usize = 44;

    let mut harness = TmuxHarness::shared_or_spawn().expect("tmux harness");
    let staged = stage("claudine-l2-taskstream-narrow", MIXED_WIDTH_DOC);
    let capture = run_in_pane(&mut harness, &staged, COLS as u32, 60, &[]);

    assert_eq!(
        capture.exit_code, 0,
        "the mixed serial/parallel sequence must succeed.\nplain:\n{}",
        capture.frame.plain
    );

    let lines = framed_region(&capture.frame.plain);
    assert!(
        !lines.is_empty(),
        "no framed region in the pane.\nplain:\n{}",
        capture.frame.plain
    );

    // Nothing may reach the pane edge. A frame that does was folded by the
    // terminal rather than the renderer, and the terminal does not re-emit the
    // gutter.
    for line in &lines {
        assert!(
            line.chars().count() <= COLS,
            "a frame overflowed the {COLS}-column pane, so the terminal — not \
             the renderer — folded it: {line:?}\nregion:\n{lines:#?}"
        );
    }

    // Both payloads fold, and every fragment keeps its own gutter.
    let serial_body: Vec<&&str> = lines
        .iter()
        .filter(|line| line.starts_with("  ") && line.contains("alpha bravo"))
        .collect();
    let parallel_fragments: Vec<&&str> = lines
        .iter()
        .filter(|line| line.starts_with("│ "))
        .filter(|line| line.contains("alpha bravo") || line.contains("juliett"))
        .collect();
    assert!(
        !serial_body.is_empty(),
        "the serial task's body never rendered under an invisible bar.\nregion:\n{lines:#?}"
    );
    assert!(
        !parallel_fragments.is_empty(),
        "the parallel task's body never rendered under a colored bar.\nregion:\n{lines:#?}"
    );

    // The alignment contract: the first content column is the same in both
    // modes, so the stream does not lurch sideways when execution switches.
    let serial_column = column_of(serial_body[0], "alpha bravo")
        .expect("the serial body line contains its payload");
    let parallel_column = lines
        .iter()
        .find(|line| line.starts_with("│ ") && line.contains("alpha bravo"))
        .and_then(|line| column_of(line, "alpha bravo"))
        .expect("the parallel body line contains its payload");
    assert_eq!(
        serial_column, parallel_column,
        "serial and parallel bodies start at different columns, so the stream \
         lurches when execution switches modes.\nregion:\n{lines:#?}"
    );

    // The continuation of the folded serial line must still be inside the
    // gutter — this is the exact byte pattern the defect produced (a fragment
    // beginning at column 0).
    let juliett = lines
        .iter()
        .find(|line| line.contains("juliett") && !line.contains("alpha bravo"))
        .unwrap_or_else(|| panic!("the long payload never folded.\nregion:\n{lines:#?}"));
    assert!(
        juliett.starts_with("  ") || juliett.starts_with("│ "),
        "a folded continuation escaped its gutter and restarted at column 0: \
         {juliett:?}\nregion:\n{lines:#?}"
    );
}

/// With color gone, the pane must still say whose output each frame is.
///
/// The spec's degradation rule: attribution never depends on color alone. A
/// real `NO_COLOR` pane is where that is decided, because the capability
/// handshake — not a constructed `Terminal` — chooses the render path.
#[test]
#[serial(level2_terminal)]
fn level2_no_color_pane_keeps_textual_attribution_in_tmux() {
    require_level!(Level::L2, TmuxHarness::available(), Backend::Tmux);

    let mut harness = TmuxHarness::shared_or_spawn().expect("tmux harness");
    let staged = stage("claudine-l2-taskstream-nocolor", PARALLEL_DOC);
    let capture = run_in_pane(&mut harness, &staged, 100, 50, &[("NO_COLOR", "1")]);

    assert_eq!(
        capture.exit_code, 0,
        "the parallel group must succeed under NO_COLOR.\nplain:\n{}",
        capture.frame.plain
    );

    let raw_region = framed_region_raw(&capture.frame.raw, PREFLIGHT_DONE_MARKER);
    for line in &raw_region {
        assert!(
            bar_color(line).is_none(),
            "a bar was still painted under NO_COLOR: {line:?}"
        );
    }

    // Attribution has to survive in the text itself: each task announces and
    // closes by name.
    let plain_region = framed_region(&capture.frame.plain);
    let joined = plain_region.join("\n");
    for task in ["fetch-data", "render-page"] {
        assert!(
            plain_region
                .iter()
                .any(|line| line.contains('▶') && line.contains(task)),
            "`{task}` has no named header without color.\nregion:\n{joined}"
        );
        assert!(
            plain_region
                .iter()
                .any(|line| line.contains(task) && line.contains("succeeded")),
            "`{task}` has no named outcome footer without color.\nregion:\n{joined}"
        );
    }
    for payload in ["fetched", "rendered"] {
        assert!(
            joined.contains(payload),
            "`{payload}` never reached the pane without color.\nregion:\n{joined}"
        );
    }
}

/// A non-UTF-8 locale must degrade the header marker to its ASCII twin.
///
/// The capability is locale-derived, so only a process that actually inherits
/// the locale exercises the branch — a constructed `Terminal` sets the flag
/// directly and proves nothing about the wiring.
///
/// Every capability override that could select an optimistic terminal is
/// pinned inline on the command, so the fixture is deterministic under both a
/// cold and a warm tmux server (whose environments differ — a cold server
/// inherits the harness's `FORCE_COLOR=1` export, a warm one keeps whatever it
/// was started with):
///
/// - `FORCE_COLOR=1` pins the forced-color optimistic path — exactly the path
///   review-6 caught hardcoding `supports_unicode: true` past the locale;
/// - `NO_COLOR` is unset by `run_in_pane` (`clear_no_color`), keeping the run
///   off the plain path so color forcing is actually in effect;
/// - `LC_ALL`/`LANG`/`LC_CTYPE` pin the locale itself, covering the whole
///   `LC_ALL > LC_CTYPE > LANG` precedence chain claudine's detection reads.
#[test]
#[serial(level2_terminal)]
fn level2_non_utf8_locale_uses_the_ascii_header_glyph_in_tmux() {
    require_level!(Level::L2, TmuxHarness::available(), Backend::Tmux);

    let mut harness = TmuxHarness::shared_or_spawn().expect("tmux harness");
    let staged = stage("claudine-l2-taskstream-ascii", PARALLEL_DOC);
    let capture = run_in_pane(
        &mut harness,
        &staged,
        100,
        50,
        &[
            ("FORCE_COLOR", "1"),
            ("LC_ALL", "C"),
            ("LANG", "C"),
            ("LC_CTYPE", "C"),
        ],
    );

    assert_eq!(
        capture.exit_code, 0,
        "the parallel group must succeed under a C locale.\nplain:\n{}",
        capture.frame.plain
    );

    let region = framed_region(&capture.frame.plain);
    let joined = region.join("\n");
    for task in ["fetch-data", "render-page"] {
        assert!(
            region
                .iter()
                .any(|line| line.contains("> ") && line.contains(task)),
            "`{task}`'s header did not fall back to the ASCII marker.\nregion:\n{joined}"
        );
    }
    assert!(
        !joined.contains('▶'),
        "the Unicode header marker survived a non-UTF-8 locale.\nregion:\n{joined}"
    );
}

/// A dynamic source resolving to nothing renders a styled notice and exits `0`.
///
/// The notice is a terminal-rendered `Prose`, so "styled" is a claim about what
/// a terminal emits. Asserted semantically — that the line carries *some* SGR —
/// rather than by byte, because tmux re-emits escapes in its own form.
///
/// The notice embeds the staged document's absolute path and so overruns the
/// pane; both assertions run against [`dewrap_rows`] rather than the captured
/// rows, because tmux's fold otherwise lands somewhere inside `0 steps` on
/// whichever runs the temp path is long enough to push it there.
#[test]
#[serial(level2_terminal)]
fn level2_zero_step_sequence_renders_a_styled_notice_in_tmux() {
    require_level!(Level::L2, TmuxHarness::available(), Backend::Tmux);

    /// Shared by the run and the reflow — they describe the same pane.
    const COLS: u32 = 100;

    let mut harness = TmuxHarness::shared_or_spawn().expect("tmux harness");
    let staged = stage("claudine-l2-taskstream-zerostep", ZERO_STEP_DOC);
    // The capability is stated, and forcing switched off, so the styling is
    // what detection gives a terminal of that capability on a cold pane and a
    // warm one alike.
    let capture = run_in_pane(
        &mut harness,
        &staged,
        COLS,
        50,
        &[
            ("TERM", "xterm-256color"),
            ("COLORTERM", "truecolor"),
            ("FORCE_COLOR", "0"),
        ],
    );

    assert_eq!(
        capture.exit_code, 0,
        "an empty dynamic source is a graceful no-op.\nplain:\n{}",
        capture.frame.plain
    );

    let rows = dewrap_rows(&capture.frame.raw, COLS as usize);
    let notice = rows
        .iter()
        .find(|row| strip_ansi(row).contains("0 steps"))
        .unwrap_or_else(|| {
            panic!(
                "the zero-step notice never reached the pane.\nplain:\n{}",
                capture.frame.plain
            )
        });
    assert!(
        notice.contains('\u{1b}'),
        "the zero-step notice rendered unstyled: {notice:?}"
    );
}

/// One prompt task, framed by a colored bar, whose provider answers in
/// Markdown long enough to need folding in a narrow pane.
const MARKDOWN_PROMPT_DOC: &str = "\
kind: sequence
sequence:
  - name: alpha
    group:
      name: bundle
      tasks:
        - name: md-task
          prompt: one.md
";

/// A single paragraph of distinct words, several times wider than the pane.
///
/// Every word is distinct and shorter than the pane, so the content check can
/// demand each one, in order, whole: a word split across rows, dropped, or
/// duplicated by a fold fails it.
const MD_PARAGRAPH: &str = "Aurora basil cobalt dune ember fjord garnet harbor indigo \
jasper kelp lumen meadow nectar opal pepper quartz raven saffron tundra umber velvet \
willow xenon yarrow zephyr anchor bramble cinder dapple estuary fennel.";

/// The fenced code block's body lines, each short enough to fit the panel.
///
/// Short on purpose: darkmatter pads a code panel to the supplied width but
/// does not fold a code line wider than it, so a long line would test that
/// separate behavior rather than the gutter inset.
const MD_CODE_LINES: [&str; 3] = ["fn gutter_probe() -> u32 {", "    let inset = 2;", "}"];

/// The provider's whole answer: [`MD_PARAGRAPH`], a blank line, then a fenced
/// `rust` block of [`MD_CODE_LINES`], as JSON string content.
fn md_answer_json() -> String {
    let code = MD_CODE_LINES.join("\\n");
    format!("{MD_PARAGRAPH}\\n\\n```rust\\n{code}\\n```\\n")
}

/// Scripted `claude` delivering the answer as one `assistant` message — the
/// shape `claude -p --output-format stream-json` emits without partial
/// messages, so the whole Markdown reaches the renderer at once.
fn claude_markdown_message_stub() -> String {
    let answer = md_answer_json();
    format!(
        r#"#!/bin/sh
printf '%s\n' '{{"type":"system","subtype":"init","session_id":"stub-md","model":"stub-model"}}'
printf '%s\n' '{{"type":"assistant","message":{{"content":[{{"type":"text","text":"{answer}"}}]}}}}'
printf '%s\n' '{{"type":"result","subtype":"success","is_error":false,"result":"done"}}'
exit 0
"#
    )
}

/// Scripted `claude` streaming the same answer as `text_delta` chunks, a few
/// words at a time, with a pause between them.
///
/// The chunks split the paragraph mid-line, as a real stream does, so the
/// renderer sees partial lines with no newline yet — the streaming shape the
/// cached renderer options serve. The pauses keep each chunk a separate read.
fn claude_markdown_delta_stub() -> String {
    let mut script = String::from(
        "#!/bin/sh\nprintf '%s\\n' '{\"type\":\"system\",\"subtype\":\"init\",\"session_id\":\"stub-md-delta\",\"model\":\"stub-model\"}'\n",
    );
    let words: Vec<&str> = MD_PARAGRAPH.split(' ').collect();
    let mut chunks: Vec<String> = words.chunks(4).map(|chunk| format!("{} ", chunk.join(" "))).collect();
    if let Some(last) = chunks.last_mut() {
        *last = last.trim_end().to_string();
    }
    let code = MD_CODE_LINES.join("\\n");
    chunks.push(format!("\\n\\n```rust\\n{code}\\n```\\n"));
    for chunk in chunks {
        script.push_str(&format!(
            "printf '%s\\n' '{{\"type\":\"content_block_delta\",\"delta\":{{\"type\":\"text_delta\",\"text\":\"{chunk}\"}}}}'\nsleep 0.05\n"
        ));
    }
    script.push_str(
        "printf '%s\\n' '{\"type\":\"result\",\"subtype\":\"success\",\"is_error\":false,\"result\":\"done\"}'\nexit 0\n",
    );
    script
}

/// Scripted `codex` whose answer arrives through its `--output-last-message`
/// file, which Claudine renders as the final message after the stream ends.
fn codex_markdown_final_stub() -> String {
    let answer = md_answer_json();
    format!(
        r#"#!/bin/sh
case "$1" in app-server) exit 2;; esac
if [ ! -t 0 ]; then cat > /dev/null 2>&1; fi
sink=none
prev=
for a in "$@"; do
  if [ "$prev" = '--output-last-message' ]; then sink="$a"; fi
  prev="$a"
done
if [ "$sink" != none ]; then printf '{answer}' > "$sink"; fi
printf '%s\n' '{{"type":"thread.started","thread_id":"codex-md-thread"}}'
printf '%s\n' '{{"type":"turn.started"}}'
printf '%s\n' '{{"type":"turn.completed","usage":{{"input_tokens":1,"output_tokens":1}},"status":"completed"}}'
exit 0
"#
    )
}

/// The narrow pane every Markdown-in-gutter row runs in.
const MD_COLS: usize = 50;

/// The rows carrying the provider's answer: from the paragraph's first word to
/// the code block's closing line, inclusive.
///
/// Bounded to the answer on purpose. The rows around it are status — the
/// compose banner and prompt panels before the stream opens (unframed), and
/// the run trailer after it — whose layout is not the Markdown rendering under
/// test.
fn answer_rows<'a>(lines: &[&'a str]) -> Vec<&'a str> {
    let first_word = MD_PARAGRAPH.split(' ').next().expect("paragraph has words");
    let start = lines
        .iter()
        .position(|line| line.contains(first_word))
        .unwrap_or_else(|| panic!("the answer never reached the pane.\nregion:\n{lines:#?}"));
    let inner_code = start
        + lines[start..]
            .iter()
            .position(|line| line.contains(MD_CODE_LINES[1].trim()))
            .unwrap_or_else(|| panic!("the code block never reached the pane.\nregion:\n{lines:#?}"));
    let end = inner_code
        + lines[inner_code..]
            .iter()
            .position(|line| line.contains(MD_CODE_LINES[2].trim()))
            .unwrap_or_else(|| panic!("the code block never closed.\nregion:\n{lines:#?}"));
    lines[start..=end].to_vec()
}

/// Assert that the Markdown answer reached the pane whole and inside the
/// task's gutter.
///
/// - **Gutter.** Every answer row starts with the task's bar. A line the
///   renderer did not fold to the inset width overflows the pane, and the
///   terminal's own wrap restarts its continuation at column 0 — no bar.
/// - **Width.** No row is wider than the pane.
/// - **Content.** Every paragraph word appears, whole and in order, and every
///   code line appears.
fn assert_markdown_inside_the_gutter(capture: &Capture, shape: &str) {
    assert_eq!(
        capture.exit_code, 0,
        "the {shape} Markdown task must succeed.\nplain:\n{}",
        capture.frame.plain
    );
    let region: Vec<&str> = capture.frame.plain.lines().collect();
    let rows = answer_rows(&region);
    let joined = rows.join("\n");

    for row in &rows {
        assert!(
            row.chars().count() <= MD_COLS,
            "{shape}: a row is wider than the {MD_COLS}-column pane: {row:?}\nrows:\n{joined}"
        );
        assert!(
            row.starts_with('│'),
            "{shape}: a row escaped the task gutter, so the terminal rather than \
             the renderer folded it: {row:?}\nrows:\n{joined}"
        );
    }

    let words: Vec<&str> = rows
        .iter()
        .flat_map(|row| row.trim_start_matches('│').split_whitespace())
        .collect();
    let mut cursor = 0;
    for expected in MD_PARAGRAPH.split(' ') {
        let found = words[cursor..]
            .iter()
            .position(|word| *word == expected)
            .unwrap_or_else(|| {
                panic!(
                    "{shape}: paragraph word `{expected}` is missing, split, or out of \
                     order.\nrows:\n{joined}"
                )
            });
        cursor += found + 1;
    }

    for code_line in MD_CODE_LINES {
        assert!(
            rows.iter().any(|row| row.contains(code_line.trim())),
            "{shape}: code line `{code_line}` is missing.\nrows:\n{joined}"
        );
    }
}

/// A complete assistant message — long prose and a fenced code block — stays
/// inside its task's gutter in a narrow pane.
///
/// Level 1 proves the renderer wraps to a supplied width; only a pane proves
/// the sequence task hands it the *inset* width, so the bar it prepends
/// afterwards never pushes a row past the edge.
#[test]
#[serial(level2_terminal)]
fn level2_markdown_message_stays_inside_the_task_gutter_in_a_narrow_pane() {
    require_level!(Level::L2, TmuxHarness::available(), Backend::Tmux);

    let mut harness = TmuxHarness::shared_or_spawn().expect("tmux harness");
    let staged = stage_prompt(
        "claudine-l2-md-message",
        MARKDOWN_PROMPT_DOC,
        &claude_markdown_message_stub(),
    );
    let capture = run_in_pane(&mut harness, &staged, MD_COLS as u32, 200, &[]);
    assert_markdown_inside_the_gutter(&capture, "assistant message");
}

/// The same answer streamed as `text_delta` chunks, through the renderer's
/// cached options, stays inside the gutter too.
#[test]
#[serial(level2_terminal)]
fn level2_streamed_markdown_stays_inside_the_task_gutter_in_a_narrow_pane() {
    require_level!(Level::L2, TmuxHarness::available(), Backend::Tmux);

    let mut harness = TmuxHarness::shared_or_spawn().expect("tmux harness");
    let staged = stage_prompt(
        "claudine-l2-md-stream",
        MARKDOWN_PROMPT_DOC,
        &claude_markdown_delta_stub(),
    );
    let capture = run_in_pane(&mut harness, &staged, MD_COLS as u32, 200, &[]);
    assert_markdown_inside_the_gutter(&capture, "streamed");
}

/// A final message rendered after the stream ends — Codex's
/// `--output-last-message` answer — stays inside the gutter as well.
#[test]
#[serial(level2_terminal)]
fn level2_final_markdown_message_stays_inside_the_task_gutter_in_a_narrow_pane() {
    require_level!(Level::L2, TmuxHarness::available(), Backend::Tmux);

    let mut harness = TmuxHarness::shared_or_spawn().expect("tmux harness");
    let mut staged = stage_prompt("claudine-l2-md-final", MARKDOWN_PROMPT_DOC, "#!/bin/sh\nexit 1\n");
    write_executable(&staged.bin_dir.join("codex"), &codex_markdown_final_stub());
    staged.provider_flag = "--codex";
    let capture = run_in_pane(&mut harness, &staged, MD_COLS as u32, 200, &[]);
    assert_markdown_inside_the_gutter(&capture, "final message");
}
