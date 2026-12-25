//! Recorded lifecycle traces of `claudine compose` and `claudine sequence`,
//! captured through the real binary with a fake provider: the Stage 1 baseline
//! of `2026-10-27-darkmatter-lifecycle-ownership`.
//!
//! Each scenario runs the fixture documents in
//! `tests/fixtures/lifecycle_traces/` and compares one ordered channel,
//! `trace.log` in the fixture directory, with `<id>.trace` line for line. The
//! captured files retain their historical error vocabulary; the comparison
//! applies the explicit public-code migration below while preserving every
//! event, state mutation, launch, and exit in its recorded order.
//!
//! ## The trace channel
//!
//! Every writer appends to the same file, so the lines are totally ordered:
//!
//! - `event <name>` / `event <subject>:<name>` is the first item of every
//!   authored stack (`append_line`). A sequence root is `seq`, a group or leg
//!   its `name`, a prompt step `step`, and a proxy target `target`.
//! - `err <code>` is written where `err` is bound, `err.code` when it has one
//!   and `uncoded: <err.message>` otherwise; `finalize` writes `err none` when
//!   `err` is null. The fixtures keep `err.message` free of paths.
//! - `state <key>=<value>` snapshots a `set` mutation or a loop value.
//! - `shell <event>` is appended by a lifecycle `shell:` action, so its absence
//!   after a stack's earlier lines is the evidence that a shell was refused.
//! - `task <name> …` is appended by a sequence `shell:` task.
//! - `work <fresh|resume> <status>` is appended by the fake provider before it
//!   exits with its scripted status; `resume` means it was launched with `-r`.
//! - `exit <code>` is appended by the test after the process exits.
//!
//! A run is interrupted deterministically by its own child: a provider launch
//! scripted with [`INTERRUPT`], or a sequence `shell:` task, sends `SIGINT` to
//! its parent `claudine` (and only after checking that the parent is
//! `claudine`), exactly what a Ctrl+C delivers to the process. No terminal is
//! involved and no window takes focus.
//!
//! The module is Unix-only: the provider is `launch_recorder`'s `/bin/sh`
//! stub, and the fixture shells are POSIX.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use crate::common::{CliProcessFixture, launch_recorder, sh_quote};

/// The one file every trace writer appends to, relative to the fixture cwd.
const TRACE_FILE: &str = "trace.log";

/// The fake provider's `system`/`result` stream for session `session-1`.
const INIT_EVENT: &str =
    r#"{"type":"system","subtype":"init","session_id":"session-1","model":"claude-test"}"#;
const RESULT_EVENT: &str = r#"{"type":"result","subtype":"success","result":"done","session_id":"session-1","is_error":false}"#;

/// The guarded-shell scenarios approve only the command's shape, so the
/// selected action reads its placeholder live rather than running bytes
/// resolved at pre-flight.
const GUARDED_SHELL_RULES: &str = "template trace-shell start {{ string }}\n";

/// A scenario "document" with this name is not written beside the entry: its
/// lines become the user's `permissions.shell-commands`.
const SHELL_PERMISSIONS: &str = "~/.darkmatter.yaml shell-commands";

/// `trace-shell <event> <value>` appends `shell <event> <value>` to the trace.
/// A template command starts its program directly and refuses `>>`, so the
/// guarded-shell scenarios write through this helper instead of `printf`.
const TRACE_SHELL: &str = "#!/bin/sh\nprintf 'shell %s %s\\n' \"$1\" \"$2\" >> trace.log\n";

/// The `success` scenario's rules. `--yolo` approves no command, so each
/// scenario whose run reaches a `shell:` gives its commands as `exact` rules
/// like these, byte for byte as its fixture spells them.
const SUCCESS_RULES: &str = concat!(
    r#"exact printf 'shell start\n' >> trace.log"#, "\n",
    r#"exact printf 'shell finalize\n' >> trace.log"#, "\n",
);

const CANCELLED_WITH_HANDLER_RULES: &str = concat!(
    r#"exact printf 'task opted waiting\n' >> trace.log; : > opted.ready; i=0; while [ ! -e never.released ]; do i=$((i+1)); [ $i -lt 400 ] || exit 90; sleep 0.01; done; printf 'task opted completed\n' >> trace.log"#, "\n",
    r#"exact i=0; while [ ! -e opted.ready ]; do i=$((i+1)); [ $i -lt 400 ] || exit 91; sleep 0.01; done; printf 'task bad\n' >> trace.log; : > bad.done; exit 1"#, "\n",
    r#"exact printf 'task later\n' >> trace.log"#, "\n",
);

const CANCELLED_WITHOUT_HANDLER_RULES: &str = concat!(
    r#"exact printf 'task inner waiting\n' >> trace.log; : > opted.ready; i=0; while [ ! -e never.released ]; do i=$((i+1)); [ $i -lt 400 ] || exit 90; sleep 0.01; done; printf 'task inner completed\n' >> trace.log"#, "\n",
    r#"exact i=0; while [ ! -e opted.ready ]; do i=$((i+1)); [ $i -lt 400 ] || exit 91; sleep 0.01; done; printf 'task bad\n' >> trace.log; exit 1"#, "\n",
    r#"exact printf 'task later\n' >> trace.log"#, "\n",
);

const CANCELLED_NOT_OPTED_IN_RULES: &str = concat!(
    r#"exact printf 'task opted waiting\n' >> trace.log; : > opted.ready; i=0; while [ ! -e bad.done ]; do i=$((i+1)); [ $i -lt 400 ] || exit 90; sleep 0.01; done; printf 'task opted completed\n' >> trace.log"#, "\n",
    r#"exact i=0; while [ ! -e opted.ready ]; do i=$((i+1)); [ $i -lt 400 ] || exit 91; sleep 0.01; done; printf 'task bad\n' >> trace.log; : > bad.done; exit 1"#, "\n",
    r#"exact printf 'task later\n' >> trace.log"#, "\n",
);

const CANCELLED_ROOT_SEQUENCE_RULES: &str = concat!(
    r#"exact printf 'task interrupt\n' >> trace.log; parent=$(ps -o comm= -p $PPID); case "$parent" in *claudine*) kill -INT $PPID ;; *) printf 'task wrong-parent %s\n' "$parent" >> trace.log; exit 99 ;; esac; i=0; while [ $i -lt 400 ]; do i=$((i+1)); sleep 0.01; done; printf 'task not-cancelled\n' >> trace.log"#, "\n",
    r#"exact printf 'task later\n' >> trace.log"#, "\n",
);

const SEQUENCE_NESTED_GROUP_RULES: &str = concat!(
    r#"exact printf 'task leg-a\n' >> trace.log"#, "\n",
    r#"exact printf 'task leg-b\n' >> trace.log"#, "\n",
    r#"exact printf 'task last\n' >> trace.log"#, "\n",
);

const SHELL_UNLOCKED_BLOCKED_AFTER_START_RULES: &str = concat!(
    r#"exact printf 'shell start\n' >> trace.log"#, "\n",
    r#"exact printf 'shell blocked\n' >> trace.log"#, "\n",
    r#"exact printf 'shell finalize\n' >> trace.log"#, "\n",
);

/// The root's command only: the target's stay locked, which is the scenario.
const SHELL_RELOCKED_AFTER_PROXY_RULES: &str = concat!(
    r#"exact printf 'shell start\n' >> trace.log"#, "\n",
);

const RETRY_IN_INITIALIZE_GROUP_LEG_RULES: &str = concat!(
    r#"exact printf 'task leg\n' >> trace.log"#, "\n",
    r#"exact printf 'task later\n' >> trace.log"#, "\n",
);

/// A provider status that interrupts the run: the launch writes its `work`
/// line and session stream, sends `SIGINT` to its parent `claudine`, and waits
/// (bounded) to be ended by the forwarded interrupt.
const INTERRUPT: i32 = 130;

/// Darkmatter's `MAX_PROXY_HOPS`. The hop scenarios write this many hop
/// documents, so the target the limit refuses exists and the stop is the
/// limit, not a missing file.
const MAX_PROXY_HOPS: usize = 16;

/// Write `<id>.hop-NN.md` for `NN` in `01..=MAX_PROXY_HOPS` from the role
/// template, each proxying to the next from `start`, before its launch.
/// `last_after_launch` moves the hand-off of the last document the chain
/// adopts (hop `MAX_PROXY_HOPS - 1`: the chain counts the origin) to
/// `success`, after its launch, so only one hop launches the provider.
fn write_proxy_hops(directory: &Path, id: &str, last_after_launch: bool) {
    let template = include_str!("../fixtures/lifecycle_traces/proxy-hop-limit.hop.template");
    for hop in 1..=MAX_PROXY_HOPS {
        let before_launch = !(last_after_launch && hop == MAX_PROXY_HOPS - 1);
        let document = template
            .replace("@ID@", id)
            .replace("@BEFORE@", &before_launch.to_string())
            .replace("@HOP@", &format!("{hop:02}"))
            .replace("@NEXT@", &format!("{:02}", hop + 1));
        fs::write(directory.join(format!("{id}.hop-{hop:02}.md")), document).unwrap();
    }
}

struct Scenario {
    id: &'static str,
    /// Exit status of launch `n` (0-based, across every provider launch of the
    /// run); launches past the end repeat the last status.
    provider_exits: &'static [i32],
    args: &'static [&'static str],
    /// `(file name, content)`; the first is the entry document.
    documents: &'static [(&'static str, &'static str)],
    /// Writes generated documents into the fixture directory.
    generate: Option<fn(&Path)>,
    /// Checks beyond the trace, given the fixture after the run and the run's
    /// ANSI-free stderr.
    verify: Option<fn(&CliProcessFixture, &str)>,
    trace: &'static str,
}

/// `behavior` for [`launch_recorder::install`]: append a `work` line, emit the
/// session stream (with a result only on success), exit with the scripted
/// status. Runs after the recorder consumed stdin; `$n` is the launch index.
fn provider_behavior(trace: &Path, exits: &[i32]) -> String {
    let exits = if exits.is_empty() { vec![0] } else { exits.to_vec() };
    let exits = exits.iter().map(i32::to_string).collect::<Vec<_>>().join(" ");
    let trace = sh_quote(&trace.to_string_lossy());
    format!(
        "mode=fresh\n\
         for arg in \"$@\"; do [ \"$arg\" = -r ] && mode=resume; done\n\
         set -- {exits}\n\
         i=0; code=0\n\
         for e in \"$@\"; do code=$e; [ \"$i\" -eq \"$n\" ] && break; i=$((i + 1)); done\n\
         printf 'work %s %s\\n' \"$mode\" \"$code\" >> {trace}\n\
         printf '%s\\n' {init}\n\
         if [ \"$code\" -eq {INTERRUPT} ]; then\n\
           parent=$(ps -o comm= -p \"$PPID\")\n\
           case \"$parent\" in *claudine*) kill -INT \"$PPID\" ;; *) printf 'work wrong-parent %s\\n' \"$parent\" >> {trace}; exit 99 ;; esac\n\
           i=0; while [ \"$i\" -lt 400 ]; do i=$((i + 1)); sleep 0.01; done\n\
           printf 'work not-interrupted\\n' >> {trace}\n\
         fi\n\
         if [ \"$code\" -eq 0 ]; then printf '%s\\n' {result}; fi\n\
         exit \"$code\"",
        init = sh_quote(INIT_EVENT),
        result = sh_quote(RESULT_EVENT),
    )
}

/// The non-comment lines of a `.trace` fixture. Only CRLF is normalized, so a
/// Windows checkout with `autocrlf` compares equal; nothing else is rewritten.
fn expected_lines(trace: &str) -> Vec<&str> {
    trace
        .lines()
        .map(|line| line.strip_suffix('\r').unwrap_or(line))
        .filter(|line| !line.starts_with('#'))
        .collect()
}

/// Keep the historical capture immutable while checking the exact event code
/// selected at each failure site by the current public contract.
fn public_expected_lines(scenario: &Scenario) -> Vec<String> {
    expected_lines(scenario.trace).into_iter().map(|line| {
        let current = match line {
            "err provider.exited" => "err agent/exited",
            "err provider.interrupted" => "err session/interrupted",
            "err composition.shell_approval" => "err shell/not-approved/non-interactive",
            "err composition.invalid_file_reference" => "err sequence/missing-file",
            "err uncoded: success downgraded" | "err uncoded: blocked downgraded" => "err lifecycle/failed",
            "err uncoded: shell commands are forbidden during initialize and before preflight completes; move the command to start or a later event" => "err lifecycle/not-allowed",
            "err composition.failed" => match scenario.id {
                "cancelled-with-handler" | "cancelled-without-handler" | "cancelled-not-opted-in" => "err shell/failed",
                "guarded-shell-null" => "err parameters/missing",
                "resume-incompatible" => "err lifecycle/not-allowed/resume",
                "retry-in-initialize-group-leg" => "err lifecycle/not-allowed",
                "shell-locked-blocked" | "shell-relocked-after-proxy" => "err transclude/missing-file",
                id => panic!("unmapped legacy failure in {id}: {line}"),
            },
            line if line.starts_with("err uncoded: invalid file path: nope-") => "err transclude/missing-file",
            line => line,
        };
        current.to_string()
    }).collect()
}

fn header<'a>(trace: &'a str, key: &str) -> Option<&'a str> {
    trace
        .lines()
        .find_map(|line| line.strip_suffix('\r').unwrap_or(line).strip_prefix(&format!("# {key}: ")))
}

fn check(scenario: &Scenario) {
    assert_eq!(header(scenario.trace, "scenario"), Some(scenario.id), "trace header names another scenario");
    let entry = scenario.documents[0].0;
    assert_eq!(header(scenario.trace, "doc"), Some(entry), "trace header names another entry document");

    let fixture = CliProcessFixture::named("lifecycle-traces");
    fixture.seed_user_config();
    for (name, content) in scenario.documents {
        if *name == SHELL_PERMISSIONS {
            crate::common::write_shell_permissions(fixture.home(), content);
        } else {
            fs::write(fixture.cwd().join(name), content).unwrap();
        }
    }
    if let Some(generate) = scenario.generate {
        generate(fixture.cwd());
    }
    let trace_path = fixture.cwd().join(TRACE_FILE);
    launch_recorder::install(&fixture, "claude", &provider_behavior(&trace_path, scenario.provider_exits));
    let helper = fixture.bin_dir().join("trace-shell");
    fs::write(&helper, TRACE_SHELL).unwrap();
    fs::set_permissions(&helper, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();

    let output = fixture.command().args(scenario.args).arg(entry).output().unwrap();

    let mut observed: Vec<String> =
        fs::read_to_string(&trace_path).unwrap_or_default().lines().map(str::to_owned).collect();
    let code = output.status.code().map_or_else(|| format!("{:?}", output.status), |code| code.to_string());
    observed.push(format!("exit {code}"));
    assert_eq!(
        observed,
        public_expected_lines(scenario),
        "scenario {}; stderr:\n{}",
        scenario.id,
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(!fixture.audio_spool().exists(), "scenario {} published audio", scenario.id);
    if let Some(verify) = scenario.verify {
        verify(&fixture, &crate::common::strip_ansi(&String::from_utf8_lossy(&output.stderr)));
    }
}

/// The refusal of `resume-incompatible` as its `failure` handler read it
/// (`failures.log`: one `[err.code, err.detail, err.message]` per failure)
/// and as the report drew it.
fn verify_resume_refusal(fixture: &CliProcessFixture, stderr: &str) {
    let failures = fs::read_to_string(fixture.cwd().join("failures.log")).unwrap();
    let failures: Vec<serde_json::Value> = failures.lines().map(|line| serde_json::from_str(line).unwrap()).collect();
    assert_eq!(failures.len(), 2, "one record per failure: {failures:?}");
    assert_eq!(failures[0][0], "agent/exited", "{failures:?}");
    let (code, detail, message) = (&failures[1][0], &failures[1][1], failures[1][2].as_str().unwrap());
    assert_eq!(code, "lifecycle/not-allowed/resume");
    // Closed detail: the changes in comparison order with their safe values, and no prose member.
    assert_eq!(
        *detail,
        serde_json::json!({
            "reason": "resume_incompatible",
            "changed": [
                { "property": "model", "before": "claude-model-one", "after": "claude-model-two" },
                { "property": "interactivity", "before": "non-interactive", "after": "interactive" },
                { "property": "structured_output", "before": "true:false", "after": "false:false" },
            ],
            "certain": true,
        })
    );
    const OPENING: &str = "`resume` was refused: the refreshed document no longer matches the session it would continue, because these launch settings changed:";
    const BULLETS: [&str; 3] = [
        "- the model: `claude-model-one` became `claude-model-two`",
        "- interactive or non-interactive mode: `non-interactive` became `interactive`",
        "- the structured-output mode: `true:false` became `false:false`",
    ];
    const REMEDY: &str = "A live session keeps the settings it was opened with, so it cannot continue under these. Use `retry` instead of `resume` to start a new session with the refreshed settings.";
    const UNPREPARED: &str = "The message for this event could not be prepared.";
    assert_eq!(message, format!("{OPENING}\n\n{}\n\n{REMEDY}", BULLETS.join("\n")), "the message is the template's prose alone");
    assert!(!message.contains("::code") && !message.contains("resume: \"continue\""), "{message}");

    let entry = stderr.find("■ Error: Resume Refused After Launch Settings Changed").map(|at| &stderr[at..]).unwrap_or_else(|| panic!("{stderr}"));
    let words = crate::common::report_words(entry);
    assert!(words.starts_with("■ Error: Resume Refused After Launch Settings Changed (lifecycle/not-allowed/resume)"), "{stderr}");
    assert!(words.contains(&format!("{OPENING} {} {REMEDY} resume-incompatible.md", BULLETS.join(" "))), "{stderr}");
    assert_eq!(stderr.matches("(lifecycle/not-allowed/resume)").count(), 1, "{stderr}");
    assert!(!stderr.contains(UNPREPARED), "{stderr}");
    // The producer captures no source site, so the entry ends at its one location link.
    let rows: Vec<&str> = entry.lines().map(str::trim_end).filter(|row| !row.is_empty()).collect();
    assert_eq!(rows.iter().filter(|row| **row == "┃ resume-incompatible.md").count(), 1, "{stderr}");
    assert_eq!(rows.last(), Some(&"┃ resume-incompatible.md"), "{stderr}");
    assert!(!entry.contains('▶') && !entry.contains('│') && !entry.contains("resume: \"continue\""), "{stderr}");

    let trace = fs::read_to_string(fixture.cwd().join(TRACE_FILE)).unwrap();
    assert_eq!(trace.lines().filter(|line| line.starts_with("work ")).collect::<Vec<_>>(), ["work fresh 1"], "the refused resume launched no provider");
}

/// One `#[test]` per scenario. Each fixture path is a literal inside its own
/// `#[test] fn`, which is what lets CI map a fixture edit to that one test.
/// Also emits [`SCENARIOS`] for the fixture-directory guard.
macro_rules! scenarios {
    ($(
        #[test]
        fn $name:ident() {
            id: $id:literal,
            exits: [$($exit:expr),* $(,)?],
            args: [$($arg:literal),* $(,)?],
            documents: [$(($file:literal, $content:expr)),+ $(,)?],
            $(generate: $generate:expr,)?
            $(verify: $verify:expr,)?
            trace: $trace:expr $(,)?
        }
    )*) => {
        $(
            #[test]
            fn $name() {
                check(&Scenario {
                    id: $id,
                    provider_exits: &[$($exit),*],
                    args: &[$($arg),*],
                    documents: &[$(($file, $content)),+],
                    generate: None $(.or(Some($generate as fn(&Path))))?,
                    verify: None $(.or(Some($verify as fn(&CliProcessFixture, &str))))?,
                    trace: $trace,
                });
            }
        )*

        const SCENARIOS: &[&str] = &[$($id),*];
    };
}

scenarios! {
    #[test]
    fn success() {
        id: "success",
        exits: [0],
        args: ["compose", "--claude", "--yolo"],
        documents: [
            ("success.md", include_str!("../fixtures/lifecycle_traces/success.md")),
            ("~/.darkmatter.yaml shell-commands", SUCCESS_RULES),
        ],
        trace: include_str!("../fixtures/lifecycle_traces/success.trace"),
    }

    #[test]
    fn blocked_preflight() {
        id: "blocked-preflight",
        exits: [0],
        args: ["compose", "--claude"],
        documents: [("blocked-preflight.md", include_str!("../fixtures/lifecycle_traces/blocked-preflight.md"))],
        trace: include_str!("../fixtures/lifecycle_traces/blocked-preflight.trace"),
    }

    #[test]
    fn blocked_refused_handoff() {
        id: "blocked-refused-handoff",
        exits: [0],
        args: ["compose", "--claude"],
        documents: [("blocked-refused-handoff.md", include_str!("../fixtures/lifecycle_traces/blocked-refused-handoff.md"))],
        trace: include_str!("../fixtures/lifecycle_traces/blocked-refused-handoff.trace"),
    }

    #[test]
    fn catch_initialize() {
        id: "catch-initialize",
        exits: [0],
        args: ["compose", "--claude"],
        documents: [("catch-initialize.md", include_str!("../fixtures/lifecycle_traces/catch-initialize.md"))],
        trace: include_str!("../fixtures/lifecycle_traces/catch-initialize.trace"),
    }

    #[test]
    fn catch_start() {
        id: "catch-start",
        exits: [0],
        args: ["compose", "--claude"],
        documents: [("catch-start.md", include_str!("../fixtures/lifecycle_traces/catch-start.md"))],
        trace: include_str!("../fixtures/lifecycle_traces/catch-start.trace"),
    }

    #[test]
    fn catch_blocked() {
        id: "catch-blocked",
        exits: [0],
        args: ["compose", "--claude"],
        documents: [("catch-blocked.md", include_str!("../fixtures/lifecycle_traces/catch-blocked.md"))],
        trace: include_str!("../fixtures/lifecycle_traces/catch-blocked.trace"),
    }

    #[test]
    fn catch_success() {
        id: "catch-success",
        exits: [0],
        args: ["compose", "--claude"],
        documents: [("catch-success.md", include_str!("../fixtures/lifecycle_traces/catch-success.md"))],
        trace: include_str!("../fixtures/lifecycle_traces/catch-success.trace"),
    }

    #[test]
    fn catch_failure() {
        id: "catch-failure",
        exits: [1],
        args: ["compose", "--claude"],
        documents: [("catch-failure.md", include_str!("../fixtures/lifecycle_traces/catch-failure.md"))],
        trace: include_str!("../fixtures/lifecycle_traces/catch-failure.trace"),
    }

    #[test]
    fn catch_finalize() {
        id: "catch-finalize",
        exits: [0],
        args: ["compose", "--claude"],
        documents: [("catch-finalize.md", include_str!("../fixtures/lifecycle_traces/catch-finalize.md"))],
        trace: include_str!("../fixtures/lifecycle_traces/catch-finalize.trace"),
    }

    #[test]
    fn catch_loop() {
        id: "catch-loop",
        exits: [0],
        args: ["compose", "--claude"],
        documents: [("catch-loop.md", include_str!("../fixtures/lifecycle_traces/catch-loop.md"))],
        trace: include_str!("../fixtures/lifecycle_traces/catch-loop.trace"),
    }

    #[test]
    fn downgrade_success() {
        id: "downgrade-success",
        exits: [0],
        args: ["compose", "--claude"],
        documents: [("downgrade-success.md", include_str!("../fixtures/lifecycle_traces/downgrade-success.md"))],
        trace: include_str!("../fixtures/lifecycle_traces/downgrade-success.trace"),
    }

    #[test]
    fn downgrade_blocked() {
        id: "downgrade-blocked",
        exits: [0],
        args: ["compose", "--claude"],
        documents: [("downgrade-blocked.md", include_str!("../fixtures/lifecycle_traces/downgrade-blocked.md"))],
        trace: include_str!("../fixtures/lifecycle_traces/downgrade-blocked.trace"),
    }

    #[test]
    fn finalize_error() {
        id: "finalize-error",
        exits: [0],
        args: ["compose", "--claude"],
        documents: [("finalize-error.md", include_str!("../fixtures/lifecycle_traces/finalize-error.md"))],
        trace: include_str!("../fixtures/lifecycle_traces/finalize-error.trace"),
    }

    #[test]
    fn retry_admitted() {
        id: "retry-admitted",
        exits: [1, 0],
        args: ["compose", "--claude"],
        documents: [("retry-admitted.md", include_str!("../fixtures/lifecycle_traces/retry-admitted.md"))],
        trace: include_str!("../fixtures/lifecycle_traces/retry-admitted.trace"),
    }

    #[test]
    fn retry_exhausted() {
        id: "retry-exhausted",
        exits: [1],
        args: ["compose", "--claude"],
        documents: [("retry-exhausted.md", include_str!("../fixtures/lifecycle_traces/retry-exhausted.md"))],
        trace: include_str!("../fixtures/lifecycle_traces/retry-exhausted.trace"),
    }

    #[test]
    fn retry_in_finalize() {
        id: "retry-in-finalize",
        exits: [1, 0],
        args: ["compose", "--claude"],
        documents: [("retry-in-finalize.md", include_str!("../fixtures/lifecycle_traces/retry-in-finalize.md"))],
        trace: include_str!("../fixtures/lifecycle_traces/retry-in-finalize.trace"),
    }

    #[test]
    fn retry_in_initialize() {
        id: "retry-in-initialize",
        exits: [0],
        args: ["compose", "--claude"],
        documents: [("retry-in-initialize.md", include_str!("../fixtures/lifecycle_traces/retry-in-initialize.md"))],
        trace: include_str!("../fixtures/lifecycle_traces/retry-in-initialize.trace"),
    }

    #[test]
    fn retry_in_preflight_blocked() {
        id: "retry-in-preflight-blocked",
        exits: [0],
        args: ["compose", "--claude"],
        documents: [("retry-in-preflight-blocked.md", include_str!("../fixtures/lifecycle_traces/retry-in-preflight-blocked.md"))],
        trace: include_str!("../fixtures/lifecycle_traces/retry-in-preflight-blocked.trace"),
    }

    #[test]
    fn retry_in_start() {
        id: "retry-in-start",
        exits: [0],
        args: ["compose", "--claude"],
        documents: [("retry-in-start.md", include_str!("../fixtures/lifecycle_traces/retry-in-start.md"))],
        trace: include_str!("../fixtures/lifecycle_traces/retry-in-start.trace"),
    }

    #[test]
    fn resume_admitted() {
        id: "resume-admitted",
        exits: [1, 0],
        args: ["compose", "--claude"],
        documents: [("resume-admitted.md", include_str!("../fixtures/lifecycle_traces/resume-admitted.md"))],
        trace: include_str!("../fixtures/lifecycle_traces/resume-admitted.trace"),
    }

    #[test]
    fn resume_no_session() {
        id: "resume-no-session",
        exits: [0],
        args: ["compose", "--claude"],
        documents: [("resume-no-session.md", include_str!("../fixtures/lifecycle_traces/resume-no-session.md"))],
        trace: include_str!("../fixtures/lifecycle_traces/resume-no-session.trace"),
    }

    #[test]
    fn resume_incompatible() {
        id: "resume-incompatible",
        exits: [1, 0],
        args: ["compose", "--claude"],
        documents: [("resume-incompatible.md", include_str!("../fixtures/lifecycle_traces/resume-incompatible.md"))],
        verify: verify_resume_refusal,
        trace: include_str!("../fixtures/lifecycle_traces/resume-incompatible.trace"),
    }

    #[test]
    fn proxy_adopted() {
        id: "proxy-adopted",
        exits: [0],
        args: ["compose", "--claude"],
        documents: [
            ("proxy-adopted.md", include_str!("../fixtures/lifecycle_traces/proxy-adopted.md")),
            ("proxy-adopted.target.md", include_str!("../fixtures/lifecycle_traces/proxy-adopted.target.md")),
        ],
        trace: include_str!("../fixtures/lifecycle_traces/proxy-adopted.trace"),
    }

    #[test]
    fn proxy_target_bootstrap_failed() {
        id: "proxy-target-bootstrap-failed",
        exits: [0],
        args: ["compose", "--claude"],
        documents: [
            ("proxy-target-bootstrap-failed.md", include_str!("../fixtures/lifecycle_traces/proxy-target-bootstrap-failed.md")),
            ("proxy-target-bootstrap-failed.target.md", include_str!("../fixtures/lifecycle_traces/proxy-target-bootstrap-failed.target.md")),
        ],
        trace: include_str!("../fixtures/lifecycle_traces/proxy-target-bootstrap-failed.trace"),
    }

    #[test]
    fn loop_break() {
        id: "loop-break",
        exits: [0],
        args: ["compose", "--claude"],
        documents: [("loop-break.md", include_str!("../fixtures/lifecycle_traces/loop-break.md"))],
        trace: include_str!("../fixtures/lifecycle_traces/loop-break.trace"),
    }

    #[test]
    fn cancelled_with_handler() {
        id: "cancelled-with-handler",
        exits: [],
        args: ["sequence", "--claude", "--yolo"],
        documents: [
            ("cancelled-with-handler.yaml", include_str!("../fixtures/lifecycle_traces/cancelled-with-handler.yaml")),
            ("~/.darkmatter.yaml shell-commands", CANCELLED_WITH_HANDLER_RULES),
        ],
        trace: include_str!("../fixtures/lifecycle_traces/cancelled-with-handler.trace"),
    }

    #[test]
    fn cancelled_without_handler() {
        id: "cancelled-without-handler",
        exits: [],
        args: ["sequence", "--claude", "--yolo"],
        documents: [
            ("cancelled-without-handler.yaml", include_str!("../fixtures/lifecycle_traces/cancelled-without-handler.yaml")),
            ("~/.darkmatter.yaml shell-commands", CANCELLED_WITHOUT_HANDLER_RULES),
        ],
        trace: include_str!("../fixtures/lifecycle_traces/cancelled-without-handler.trace"),
    }

    #[test]
    fn cancelled_not_opted_in() {
        id: "cancelled-not-opted-in",
        exits: [],
        args: ["sequence", "--claude", "--yolo"],
        documents: [
            ("cancelled-not-opted-in.yaml", include_str!("../fixtures/lifecycle_traces/cancelled-not-opted-in.yaml")),
            ("~/.darkmatter.yaml shell-commands", CANCELLED_NOT_OPTED_IN_RULES),
        ],
        trace: include_str!("../fixtures/lifecycle_traces/cancelled-not-opted-in.trace"),
    }

    #[test]
    fn skip() {
        id: "skip",
        exits: [0],
        args: ["compose", "--claude"],
        documents: [("skip.md", include_str!("../fixtures/lifecycle_traces/skip.md"))],
        trace: include_str!("../fixtures/lifecycle_traces/skip.trace"),
    }

    #[test]
    fn sequence_nested_group() {
        id: "sequence-nested-group",
        exits: [0],
        args: ["sequence", "--claude", "--yolo"],
        documents: [
            ("sequence-nested-group.yaml", include_str!("../fixtures/lifecycle_traces/sequence-nested-group.yaml")),
            ("sequence-nested-group.step.md", include_str!("../fixtures/lifecycle_traces/sequence-nested-group.step.md")),
            ("~/.darkmatter.yaml shell-commands", SEQUENCE_NESTED_GROUP_RULES),
        ],
        trace: include_str!("../fixtures/lifecycle_traces/sequence-nested-group.trace"),
    }

    #[test]
    fn shell_locked_blocked() {
        id: "shell-locked-blocked",
        exits: [0],
        args: ["compose", "--claude", "--yolo"],
        documents: [("shell-locked-blocked.md", include_str!("../fixtures/lifecycle_traces/shell-locked-blocked.md"))],
        trace: include_str!("../fixtures/lifecycle_traces/shell-locked-blocked.trace"),
    }

    #[test]
    fn shell_unlocked_blocked_after_start() {
        id: "shell-unlocked-blocked-after-start",
        exits: [0],
        args: ["compose", "--claude", "--yolo"],
        documents: [
            ("shell-unlocked-blocked-after-start.md", include_str!("../fixtures/lifecycle_traces/shell-unlocked-blocked-after-start.md")),
            ("~/.darkmatter.yaml shell-commands", SHELL_UNLOCKED_BLOCKED_AFTER_START_RULES),
        ],
        trace: include_str!("../fixtures/lifecycle_traces/shell-unlocked-blocked-after-start.trace"),
    }

    #[test]
    fn shell_relocked_after_proxy() {
        id: "shell-relocked-after-proxy",
        exits: [0],
        args: ["compose", "--claude", "--yolo"],
        documents: [
            ("shell-relocked-after-proxy.md", include_str!("../fixtures/lifecycle_traces/shell-relocked-after-proxy.md")),
            ("shell-relocked-after-proxy.target.md", include_str!("../fixtures/lifecycle_traces/shell-relocked-after-proxy.target.md")),
            ("~/.darkmatter.yaml shell-commands", SHELL_RELOCKED_AFTER_PROXY_RULES),
        ],
        trace: include_str!("../fixtures/lifecycle_traces/shell-relocked-after-proxy.trace"),
    }

    #[test]
    fn guarded_shell_present() {
        id: "guarded-shell-present",
        exits: [0],
        args: ["compose", "--claude"],
        documents: [
            ("guarded-shell-present.md", include_str!("../fixtures/lifecycle_traces/guarded-shell-present.md")),
            ("~/.darkmatter.yaml shell-commands", GUARDED_SHELL_RULES),
        ],
        trace: include_str!("../fixtures/lifecycle_traces/guarded-shell-present.trace"),
    }

    #[test]
    fn guarded_shell_null() {
        id: "guarded-shell-null",
        exits: [0],
        args: ["compose", "--claude"],
        documents: [
            ("guarded-shell-null.md", include_str!("../fixtures/lifecycle_traces/guarded-shell-null.md")),
            ("~/.darkmatter.yaml shell-commands", GUARDED_SHELL_RULES),
        ],
        trace: include_str!("../fixtures/lifecycle_traces/guarded-shell-null.trace"),
    }

    #[test]
    fn resume_in_preflight_blocked() {
        id: "resume-in-preflight-blocked",
        exits: [0],
        args: ["compose", "--claude"],
        documents: [
            ("resume-in-preflight-blocked.md", include_str!("../fixtures/lifecycle_traces/resume-in-preflight-blocked.md")),
        ],
        trace: include_str!("../fixtures/lifecycle_traces/resume-in-preflight-blocked.trace"),
    }

    #[test]
    fn defer_in_preflight_blocked() {
        id: "defer-in-preflight-blocked",
        exits: [0],
        args: ["compose", "--claude"],
        documents: [
            ("defer-in-preflight-blocked.md", include_str!("../fixtures/lifecycle_traces/defer-in-preflight-blocked.md")),
        ],
        trace: include_str!("../fixtures/lifecycle_traces/defer-in-preflight-blocked.trace"),
    }

    #[test]
    fn resume_in_initialize() {
        id: "resume-in-initialize",
        exits: [0],
        args: ["compose", "--claude"],
        documents: [
            ("resume-in-initialize.md", include_str!("../fixtures/lifecycle_traces/resume-in-initialize.md")),
        ],
        trace: include_str!("../fixtures/lifecycle_traces/resume-in-initialize.trace"),
    }

    #[test]
    fn proxy_in_initialize() {
        id: "proxy-in-initialize",
        exits: [0],
        args: ["compose", "--claude"],
        documents: [
            ("proxy-in-initialize.md", include_str!("../fixtures/lifecycle_traces/proxy-in-initialize.md")),
            ("proxy-in-initialize.target.md", include_str!("../fixtures/lifecycle_traces/proxy-in-initialize.target.md")),
        ],
        trace: include_str!("../fixtures/lifecycle_traces/proxy-in-initialize.trace"),
    }

    #[test]
    fn cancelled_root_document() {
        id: "cancelled-root-document",
        exits: [INTERRUPT],
        args: ["compose", "--claude"],
        documents: [
            ("cancelled-root-document.md", include_str!("../fixtures/lifecycle_traces/cancelled-root-document.md")),
        ],
        trace: include_str!("../fixtures/lifecycle_traces/cancelled-root-document.trace"),
    }

    #[test]
    fn cancelled_root_document_unauthored() {
        id: "cancelled-root-document-unauthored",
        exits: [INTERRUPT],
        args: ["compose", "--claude"],
        documents: [
            ("cancelled-root-document-unauthored.md", include_str!("../fixtures/lifecycle_traces/cancelled-root-document-unauthored.md")),
        ],
        trace: include_str!("../fixtures/lifecycle_traces/cancelled-root-document-unauthored.trace"),
    }

    #[test]
    fn cancelled_root_sequence() {
        id: "cancelled-root-sequence",
        exits: [],
        args: ["sequence", "--claude", "--yolo"],
        documents: [
            ("cancelled-root-sequence.yaml", include_str!("../fixtures/lifecycle_traces/cancelled-root-sequence.yaml")),
            ("~/.darkmatter.yaml shell-commands", CANCELLED_ROOT_SEQUENCE_RULES),
        ],
        trace: include_str!("../fixtures/lifecycle_traces/cancelled-root-sequence.trace"),
    }

    #[test]
    fn proxy_hop_limit() {
        id: "proxy-hop-limit",
        exits: [0],
        args: ["compose", "--claude"],
        documents: [
            ("proxy-hop-limit.md", include_str!("../fixtures/lifecycle_traces/proxy-hop-limit.md")),
        ],
        generate: |directory: &Path| write_proxy_hops(directory, "proxy-hop-limit", false),
        trace: include_str!("../fixtures/lifecycle_traces/proxy-hop-limit.trace"),
    }

    #[test]
    fn proxy_hop_limit_after_launch() {
        id: "proxy-hop-limit-after-launch",
        exits: [0],
        args: ["compose", "--claude"],
        documents: [
            ("proxy-hop-limit-after-launch.md", include_str!("../fixtures/lifecycle_traces/proxy-hop-limit-after-launch.md")),
        ],
        generate: |directory: &Path| write_proxy_hops(directory, "proxy-hop-limit-after-launch", true),
        trace: include_str!("../fixtures/lifecycle_traces/proxy-hop-limit-after-launch.trace"),
    }

    #[test]
    fn retry_in_initialize_group_leg() {
        id: "retry-in-initialize-group-leg",
        exits: [],
        args: ["sequence", "--claude", "--yolo"],
        documents: [
            ("retry-in-initialize-group-leg.yaml", include_str!("../fixtures/lifecycle_traces/retry-in-initialize-group-leg.yaml")),
            ("~/.darkmatter.yaml shell-commands", RETRY_IN_INITIALIZE_GROUP_LEG_RULES),
        ],
        trace: include_str!("../fixtures/lifecycle_traces/retry-in-initialize-group-leg.trace"),
    }

    #[test]
    fn retry_in_initialize_root_sequence() {
        id: "retry-in-initialize-root-sequence",
        exits: [],
        args: ["sequence", "--claude", "--yolo"],
        documents: [
            ("retry-in-initialize-root-sequence.yaml", include_str!("../fixtures/lifecycle_traces/retry-in-initialize-root-sequence.yaml")),
        ],
        trace: include_str!("../fixtures/lifecycle_traces/retry-in-initialize-root-sequence.trace"),
    }
}

/// Every `<id>.trace` in the fixture directory has a test and every test has
/// its `.trace`; every other fixture file belongs to a scenario (`<id>.md`, `<id>.yaml`,
/// or a document with an additional role suffix).
#[test]
fn every_trace_fixture_has_exactly_one_test() {
    let directory = biscuit_test_harness::manifest_dir!().join("tests/fixtures/lifecycle_traces");
    let files: Vec<String> = fs::read_dir(&directory)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    let traces: BTreeSet<&str> = files.iter().filter_map(|name| name.strip_suffix(".trace")).collect();
    let tested: BTreeSet<&str> = SCENARIOS.iter().copied().collect();
    assert_eq!(SCENARIOS.len(), tested.len(), "a scenario id is used by two tests");
    assert_eq!(traces, tested, "trace fixtures and scenario tests differ");
    let orphans: Vec<&String> = files
        .iter()
        .filter(|name| {
            !name.ends_with(".trace")
                && !tested.iter().any(|id| {
                    name.strip_prefix(id)
                        .is_some_and(|rest| {
                            rest.starts_with('.')
                                && (rest.ends_with(".md") || rest.ends_with(".yaml") || rest.ends_with(".template"))
                        })
                })
        })
        .collect();
    assert!(orphans.is_empty(), "fixture files no scenario runs: {orphans:?}");
}
