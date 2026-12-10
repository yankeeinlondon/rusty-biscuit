//! F3/L1: a YOLO request (`--yolo`/`-y`, `CLAUDINE_YOLO=true`, or authored
//! `yolo: true`) asks only for the provider's own permission bypass. It
//! approves no Claudine shell command: an unapproved command is refused before
//! it or the provider runs, and an approved one runs exactly as it would
//! without the request.
//!
//! A refusal raised once the launch is known and its approval window is open
//! marks `err.detail.provider_bypass_requested` and adds the YOLO guidance; a
//! sequence's known-graph gate runs before any launch is selected and keeps
//! the ordinary guidance.
//!
//! The provider is the compiled `claudine-fake-goose` installed as `goose`,
//! in its marker mode, with `FAKE_GOOSE_MODE_LOG` recording the `GOOSE_MODE`
//! of each launch. The command witness is the compiled
//! `claudine-argv-recorder` installed as `argv-recorder`.

use std::fs;
use std::path::PathBuf;
use std::process::Stdio;

use test_toolkit::argv_recorder::{ARGV_RECORDER_FILE, read_argv_records};

use crate::common::{self, CliProcessFixture, strip_ansi};

const CODE: &str = "shell/not-approved/non-interactive";
const MISSING: &str = "needs approval, and this run could not ask for it";
const GUIDANCE: &str = "YOLO applies to the provider's tool permissions. Claudine requires separate approval for this command.";

/// How a run asks for the provider bypass.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Request {
    None,
    Flag(&'static str),
    Env,
    Authored,
}

impl Request {
    fn requested(self) -> bool {
        self != Request::None
    }

    /// The frontmatter line the document authors for this request.
    fn frontmatter(self) -> &'static str {
        if self == Request::Authored { "yolo: true\n" } else { "" }
    }
}

struct Run {
    code: Option<i32>,
    /// Stdout and stderr, ANSI-stripped, gutters dropped, and whitespace
    /// collapsed, since the renderer wraps prose to the terminal's width.
    output: String,
    commands: Vec<Vec<String>>,
    /// One `GOOSE_MODE` per provider launch.
    modes: Vec<String>,
}

struct Case {
    fixture: CliProcessFixture,
    request: Request,
}

impl Case {
    fn new(name: &str, request: Request, files: &[(&str, String)]) -> Self {
        let fixture = CliProcessFixture::named(name);
        fixture.install_fake_provider("goose");
        fixture.install_argv_recorder("argv-recorder");
        for (path, text) in files {
            fs::write(fixture.cwd().join(path), text).unwrap();
        }
        Self { fixture, request }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.fixture.cwd().join(name)
    }

    /// Runs `args` under the case's request with exactly `rules` approved,
    /// starting from empty witnesses.
    fn run(&self, args: &[&str], rules: &str, env: &[(&str, &str)]) -> Run {
        common::write_shell_permissions(self.fixture.home(), rules);
        let (records, modes, marker) = (self.path("argv.bin"), self.path("modes.log"), self.path("launches.log"));
        for path in [&records, &modes, &marker] {
            let _ = fs::remove_file(path);
        }
        let mut command = self.fixture.command_std();
        command
            .stdin(Stdio::null())
            .env("PROVIDER_MARKER", &marker)
            .env("FAKE_GOOSE_MODE_LOG", &modes)
            .env(ARGV_RECORDER_FILE, &records)
            .envs(env.iter().copied())
            .args(args);
        match self.request {
            Request::Flag(flag) => {
                command.arg(flag);
            }
            Request::Env => {
                command.env("CLAUDINE_YOLO", "true");
            }
            Request::None | Request::Authored => {}
        }
        let output = command.output().unwrap();
        Run {
            code: output.status.code(),
            output: collapse(&format!(
                "{}{}",
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            )),
            commands: if records.exists() { read_argv_records(&records).expect("whole records") } else { Vec::new() },
            modes: fs::read_to_string(&modes).map_or_else(|_| Vec::new(), |log| log.lines().map(str::to_string).collect()),
        }
    }
}

fn collapse(text: &str) -> String {
    strip_ansi(text).replace(['┃', '│'], " ").split_whitespace().collect::<Vec<_>>().join(" ")
}

fn record(args: &[&str]) -> Vec<String> {
    args.iter().map(|arg| arg.to_string()).collect()
}

/// The unapproved run dispatched nothing and was refused with `guidance`
/// marked or not.
#[track_caller]
fn assert_refused(run: &Run, marked: bool) {
    assert_eq!(run.code, Some(1), "{}", run.output);
    assert!(run.output.contains(MISSING), "{}", run.output);
    assert_eq!(run.output.contains(GUIDANCE), marked, "{}", run.output);
    assert!(run.commands.is_empty(), "an unapproved run ran a command: {:?}\n{}", run.commands, run.output);
    assert!(run.modes.is_empty(), "an unapproved run launched its provider: {:?}\n{}", run.modes, run.output);
}

/// The approved run ran `commands` and launched the provider once with
/// `mode`.
#[track_caller]
fn assert_ran(run: &Run, commands: &[&[&str]], mode: &str) {
    assert_eq!(run.code, Some(0), "{}", run.output);
    let expected: Vec<Vec<String>> = commands.iter().map(|args| record(args)).collect();
    assert_eq!(run.commands, expected, "{}", run.output);
    assert_eq!(run.modes, [mode], "{}", run.output);
}

fn bypass_mode(request: Request) -> &'static str {
    if request.requested() { "auto" } else { "" }
}

/// Runs the checked-in reproduction, a `yolo: true` sequence whose one task
/// runs `git --version`, from a non-repository directory with `rules`
/// approved.
fn reproduce(name: &str, sequence: &str, request: Request, rules: &str) -> (Option<i32>, String) {
    let fixture = CliProcessFixture::named(name);
    fs::write(fixture.cwd().join("sequence.yaml"), sequence).unwrap();
    common::write_shell_permissions(fixture.home(), rules);
    // `git` runs the task; Git for Windows is outside the minimal system set.
    let mut command = fixture.command_builder().host_path().build_std();
    command.stdin(Stdio::null()).args(["sequence", "sequence.yaml"]);
    match request {
        Request::Flag(flag) => {
            command.arg(flag);
        }
        Request::Env => {
            command.env("CLAUDINE_YOLO", "true");
        }
        Request::None | Request::Authored => {}
    }
    let output = command.output().unwrap();
    let text = collapse(&format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    ));
    (output.status.code(), text)
}

#[track_caller]
fn assert_reproduction_refused((code, output): (Option<i32>, String)) {
    assert_eq!(code, Some(1), "{output}");
    assert!(output.contains(CODE), "{output}");
    assert!(output.contains(MISSING), "{output}");
    assert!(!output.contains("git version"), "{output}");
}

#[track_caller]
fn assert_reproduction_ran((code, output): (Option<i32>, String)) {
    assert_eq!(code, Some(0), "{output}");
    assert!(output.contains("git version"), "{output}");
}

#[test]
fn reproduction_without_a_flag_is_refused() {
    let sequence = include_str!("../../../fixes/2026-12-07-yolo-approves-no-shell-command/reproduction/sequence.yaml");
    assert_reproduction_refused(reproduce("yolo-repro-none", sequence, Request::None, ""));
}

#[test]
fn reproduction_with_the_flag_is_refused() {
    let sequence = include_str!("../../../fixes/2026-12-07-yolo-approves-no-shell-command/reproduction/sequence.yaml");
    assert_reproduction_refused(reproduce("yolo-repro-flag", sequence, Request::Flag("--yolo"), ""));
}

#[test]
fn reproduction_with_the_environment_is_refused() {
    let sequence = include_str!("../../../fixes/2026-12-07-yolo-approves-no-shell-command/reproduction/sequence.yaml");
    assert_reproduction_refused(reproduce("yolo-repro-env", sequence, Request::Env, ""));
}

#[test]
fn reproduction_without_a_flag_runs_an_approved_command() {
    let sequence = include_str!("../../../fixes/2026-12-07-yolo-approves-no-shell-command/reproduction/sequence.yaml");
    assert_reproduction_ran(reproduce("yolo-repro-none-ok", sequence, Request::None, "exact git --version"));
}

#[test]
fn reproduction_with_the_flag_runs_an_approved_command() {
    let sequence = include_str!("../../../fixes/2026-12-07-yolo-approves-no-shell-command/reproduction/sequence.yaml");
    assert_reproduction_ran(reproduce("yolo-repro-flag-ok", sequence, Request::Flag("--yolo"), "exact git --version"));
}

#[test]
fn reproduction_with_the_environment_runs_an_approved_command() {
    let sequence = include_str!("../../../fixes/2026-12-07-yolo-approves-no-shell-command/reproduction/sequence.yaml");
    assert_reproduction_ran(reproduce("yolo-repro-env-ok", sequence, Request::Env, "exact git --version"));
}

/// Direct `compose` of a body `::shell`, refused with empty permissions and
/// run once approved.
fn direct(name: &str, request: Request) {
    let document = format!("---\nagent: goose\n{}---\nDo it.\n\n::shell argv-recorder ran\n", request.frontmatter());
    let case = Case::new(name, request, &[("doc.md", document)]);
    let args = ["compose", "doc.md"];

    assert_refused(&case.run(&args, "", &[]), request.requested());
    assert_ran(&case.run(&args, "exact argv-recorder ran", &[]), &[&["ran"]], bypass_mode(request));
}

#[test]
fn direct_without_a_request() {
    direct("yolo-direct-none", Request::None);
}

#[test]
fn direct_with_the_flag() {
    direct("yolo-direct-flag", Request::Flag("--yolo"));
}

#[test]
fn direct_with_the_environment() {
    direct("yolo-direct-env", Request::Env);
}

#[test]
fn direct_with_authored_yolo() {
    direct("yolo-direct-authored", Request::Authored);
}

/// `inline-compose` of a `::shell` directive in the document's generated
/// `prompt`, with the provider writing back into the document.
fn inline(name: &str, request: Request) {
    let document = format!(
        "---\nagent: goose\n{}prompt: |\n  Update the notes.\n\n  ::shell argv-recorder ran\n---\nOriginal notes.\n",
        request.frontmatter()
    );
    let case = Case::new(name, request, &[("notes.md", document.clone())]);
    let target = case.path("notes.md");
    let target = target.to_str().unwrap();
    let args = ["inline-compose", "notes.md"];
    let env = [("FAKE_INLINE_DOCUMENT", target)];

    assert_refused(&case.run(&args, "", &env), request.requested());
    assert_eq!(fs::read_to_string(target).unwrap(), document, "a refused run edited the document");

    // An inline run grants the provider its own file edits, which for Goose is
    // `GOOSE_MODE=auto` with or without a YOLO request; the mode is not a
    // bypass witness here.
    assert_ran(&case.run(&args, "exact argv-recorder ran", &env), &[&["ran"]], "auto");
    assert!(fs::read_to_string(target).unwrap().contains("Agent-written body."), "the writeback was lost");
}

#[test]
fn inline_without_a_request() {
    inline("yolo-inline-none", Request::None);
}

#[test]
fn inline_with_the_short_flag() {
    inline("yolo-inline-short-flag", Request::Flag("-y"));
}

#[test]
fn inline_with_the_environment() {
    inline("yolo-inline-env", Request::Env);
}

#[test]
fn inline_with_authored_yolo() {
    inline("yolo-inline-authored", Request::Authored);
}

/// A sequence task launching a referenced prompt whose `start` sets a value
/// from a command and runs a second command behind a guard reading it. The
/// known graph is audited before any launch is selected, so its refusal keeps
/// the ordinary guidance under every request. Each row's refused and approved
/// runs are separate tests so their process spawns spread across nextest's
/// workers.
fn sequence(name: &str, request: Request, approved: bool) {
    let child = format!(
        "---\nagent: goose\n{}start:\n  - set:\n      probe: \"$(argv-recorder set)::ok\"\n  - when: \"probe\"\n    then:\n      - shell: argv-recorder guarded\n---\nDo it.\n",
        request.frontmatter()
    );
    let files = [
        ("seq.yaml", "kind: sequence\nsequence:\n  - name: child\n    prompt: child.md\n".to_string()),
        ("child.md", child),
    ];
    let case = Case::new(name, request, &files);
    let args = ["sequence", "seq.yaml"];

    if approved {
        assert_ran(
            &case.run(&args, "exact argv-recorder set\nexact argv-recorder guarded", &[]),
            &[&["set"], &["guarded"]],
            bypass_mode(request),
        );
    } else {
        // Only the guarded command is unapproved, and the `set` before it
        // does not run either.
        assert_refused(&case.run(&args, "exact argv-recorder set", &[]), false);
    }
}

macro_rules! sequence_cases {
    ($($row:ident: $request:expr;)*) => {$(
        mod $row {
            use super::*;

            #[test]
            fn refused() {
                sequence(concat!("yolo-", stringify!($row), "-refused"), $request, false);
            }

            #[test]
            fn approved() {
                sequence(concat!("yolo-", stringify!($row), "-approved"), $request, true);
            }
        }
    )*};
}

sequence_cases! {
    sequence_without_a_request: Request::None;
    sequence_with_the_flag: Request::Flag("--yolo");
    sequence_with_the_environment: Request::Env;
    sequence_with_authored_yolo: Request::Authored;
}

/// A document that authors `initialize` boots in stages: `initialize` runs,
/// then its `start` command is refused by the lifecycle audit, carrying the
/// request its frontmatter alone made.
#[test]
fn a_staged_initialize_refusal_carries_the_authored_request() {
    let document = "---\nagent: goose\nyolo: true\ninitialize:\n  - {append_line: ['events.log', 'initialize']}\nstart:\n  - shell: argv-recorder ran\n---\nDo it.\n";
    let case = Case::new("yolo-staged-initialize", Request::Authored, &[("doc.md", document.to_string())]);

    let run = case.run(&["compose", "doc.md"], "", &[]);

    assert_refused(&run, true);
    assert!(run.output.contains(CODE), "{}", run.output);
    let events = fs::read_to_string(case.path("events.log")).unwrap_or_default();
    assert_eq!(events.lines().collect::<Vec<_>>(), ["initialize"], "{}", run.output);
}

/// A lifecycle `shell` action is refused by the run's lifecycle audit, where
/// `blocked` reads the fact as a boolean.
#[test]
fn a_blocked_handler_reads_the_fact_from_the_lifecycle_audit() {
    let document = concat!(
        "---\nagent: goose\n",
        "start:\n  - shell: argv-recorder ran\n",
        "blocked:\n",
        "  - when: \"err.code == 'shell/not-approved/non-interactive' && err.detail.reason == 'approval_required' && err.detail.provider_bypass_requested == true\"\n",
        "    stdout: \"bypass requested\"\n",
        "---\nDo it.\n",
    );
    for request in [Request::Flag("--yolo"), Request::None] {
        let marked = request.requested();
        let case = Case::new(&format!("yolo-lifecycle-{marked}"), request, &[("doc.md", document.to_string())]);
        let run = case.run(&["compose", "doc.md"], "", &[]);
        assert_refused(&run, marked);
        assert_eq!(run.output.contains("bypass requested"), marked, "{}", run.output);
    }
}

/// The known graph is audited before any task's launch is selected, so its
/// refusal keeps the ordinary guidance under an explicit and an inherited
/// request.
#[test]
fn a_known_graph_refusal_keeps_the_ordinary_guidance() {
    let files = [
        ("seq.yaml", "kind: sequence\nyolo: true\nsequence:\n  - name: child\n    prompt: child.md\n".to_string()),
        ("child.md", "---\nagent: goose\n---\n::shell argv-recorder ran\n".to_string()),
    ];
    let case = Case::new("yolo-known-graph", Request::Flag("--yolo"), &files);

    assert_refused(&case.run(&["sequence", "seq.yaml"], "", &[]), false);
}
