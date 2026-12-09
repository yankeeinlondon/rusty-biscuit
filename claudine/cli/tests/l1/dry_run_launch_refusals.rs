//! Refusals a real `sequence` or `compose` run makes before it launches
//! anything, each paired with the dry run that must prove the same:
//!
//! - a forwarded provider argument the resolved provider's researched
//!   switch types refuse (`agent/unsupported`);
//! - a command the built-in shell blacklist refuses, which no approval can
//!   grant (`shell/not-approved/rejected`): a task
//!   `shell:` command, a later task's templated command, a root or prompt
//!   lifecycle `shell` action, a `compose` document's `start` action, a
//!   body `::shell` line, and a `$( … )` task list;
//! - Phase 1c's probe of a looping root, which binds no `loop` values, so a
//!   read of one there fails or passes as it does in the real run.
//!
//! Each row has separate dry-run and live test cases. The
//! real runs use the compiled `claudine-fake-goose`, installed as `goose`
//! and `claude`, which appends one line per launch to `PROVIDER_MARKER`; no
//! dry run launches it. A blacklisted command writes `ran.txt` if it ever
//! runs; no run creates it. Shell rows pass `--yolo` to both runs, which
//! approves no command: [`CONTROL_RULES`] approve the controls' commands.
//!
//! The last rows prove that a task that fails to launch reaches the root
//! `failure` event with the launch failure's own code.

use std::fs;
use std::path::PathBuf;

use serde_json::Value;

use crate::common::CliProcessFixture;

const TAIL: &str = "agent/unsupported";
const SHELL: &str = "shell/not-approved/rejected";
const EVALUATION: &str = "expression/invalid-type";

/// What the dry run reports and what the real run does.
enum Expect {
    /// The dry run reports exactly `code` as its one error; the real run
    /// exits 1 having launched nothing.
    Refused(&'static str),
    /// The dry run reports no error; the real run launches this many times.
    Clean(usize),
}

enum RunMode {
    DryRun,
    Live,
}

fn staged(name: &str, files: &[(&str, &str)]) -> CliProcessFixture {
    let fixture = CliProcessFixture::named(name);
    for provider in ["goose", "claude", "opencode"] {
        fixture.install_fake_provider(provider);
    }
    for (path, text) in files {
        fs::write(fixture.cwd().join(path), text).unwrap();
    }
    fixture
}

fn marker(fixture: &CliProcessFixture) -> PathBuf {
    fixture.cwd().join("provider-launched.txt")
}

fn launches(fixture: &CliProcessFixture) -> usize {
    fs::read_to_string(marker(fixture)).map_or(0, |log| log.lines().count())
}

fn command(fixture: &CliProcessFixture) -> assert_cmd::Command {
    let mut command = fixture.command();
    for var in ["OPENCODE_MODEL", "MODEL", "CLAUDINE_TIMEOUT", "CLAUDINE_STEP_TIMEOUT"] {
        command.env_remove(var);
    }
    command.env("PROVIDER_MARKER", marker(fixture));
    command
}

/// The dry run's error codes and exit status.
fn dry_run(fixture: &CliProcessFixture, args: &[&str]) -> (Option<i32>, Vec<String>, Value) {
    // Claudine's own flags go before an authored `--`, after which every
    // word is the provider's.
    let split = args.iter().position(|arg| *arg == "--").unwrap_or(args.len());
    let (own, provider) = args.split_at(split);
    let output = command(fixture).args(own).args(["--dry-run", "--json"]).args(provider).output().unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    let envelope: Value = serde_json::from_str(&stdout).unwrap_or_else(|error| panic!("{error}: {stdout}"));
    let errors = envelope["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|row| row["severity"] == "error")
        .filter_map(|row| row["code"].as_str().map(str::to_string))
        .collect();
    (output.status.code(), errors, envelope)
}

fn cell(name: &str, files: &[(&str, &str)], args: &[&str], expect: Expect, mode: RunMode) {
    cell_approving(name, files, args, expect, mode, None);
}

/// [`cell`] with `rules` as the user's `permissions.shell-commands`.
fn cell_approving(name: &str, files: &[(&str, &str)], args: &[&str], expect: Expect, mode: RunMode, rules: Option<&str>) {
    let fixture = staged(name, files);
    if let Some(rules) = rules {
        crate::common::write_shell_permissions(fixture.home(), rules);
    }
    match mode {
        RunMode::DryRun => {
            let (status, errors, envelope) = dry_run(&fixture, args);
            assert_eq!(launches(&fixture), 0, "a dry run launched a provider");
            assert!(!fixture.cwd().join("ran.txt").exists(), "a dry run ran a command");
            match expect {
                Expect::Refused(code) => assert_eq!((status, errors.as_slice()), (Some(2), &[code.to_string()][..]), "{envelope:#}"),
                Expect::Clean(_) => {
                    assert_eq!(status, Some(0), "{envelope:#}");
                    assert!(errors.is_empty(), "{envelope:#}");
                }
            }
        }
        RunMode::Live => {
            let output = command(&fixture).args(args).output().unwrap();
            let stderr = String::from_utf8_lossy(&output.stderr);
            assert!(!fixture.cwd().join("ran.txt").exists(), "a blacklisted command ran: {stderr}");
            let expected = match expect {
                Expect::Refused(_) => (Some(1), 0),
                Expect::Clean(count) => (Some(0), count),
            };
            assert_eq!((output.status.code(), launches(&fixture)), expected, "{stderr}");
        }
    }
}

/// A command source that prints one task name. The source is spawned as a
/// program, not through a shell: Windows has no `echo` program, and `cmd`
/// is blacklisted, so it runs `hostname`, which prints one line.
#[cfg(not(windows))]
const ECHO_STEP: &str = "echo step";
#[cfg(windows)]
const ECHO_STEP: &str = "hostname";

macro_rules! rows {
    ($($name:ident: $files:expr, [$($arg:expr),*], $expect:expr;)*) => {$(
        #[rstest::rstest]
        #[case::dry_run(RunMode::DryRun)]
        #[case::live(RunMode::Live)]
        fn $name(#[case] mode: RunMode) {
            cell(stringify!($name), $files, &[$($arg),*], $expect, mode);
        }
    )*};
}

/// A root with no `agent`, so every provider reads the arguments after the
/// file, and one task whose document runs Claude, which reads `-c` as a
/// switch with no value while Codex reads `-c x=y` as one with a value.
const TAIL_SEQUENCE: &[(&str, &str)] = &[
    ("seq.yaml", "kind: sequence\nsequence:\n  - name: child\n    prompt: child.md\n"),
    ("child.md", "---\nagent: claude\n---\nDo it.\n"),
];
/// A document either provider may run; only Claude is installed.
const TAIL_DOCUMENT: &[(&str, &str)] = &[("doc.md", "---\nagent: [claude, codex]\n---\nDo it.\n")];

rows! {
    a_sequence_task_whose_provider_refuses_a_forwarded_argument_is_refused:
        TAIL_SEQUENCE, ["sequence", "seq.yaml", "-c", "x=y"], Expect::Refused(TAIL);
    a_sequence_argument_after_double_dash_is_forwarded_as_written:
        TAIL_SEQUENCE, ["sequence", "seq.yaml", "--", "-c", "x=y"], Expect::Clean(1);
    a_document_whose_provider_refuses_a_forwarded_argument_is_refused:
        TAIL_DOCUMENT, ["compose", "doc.md", "-c", "x=y"], Expect::Refused(TAIL);
    a_document_argument_after_double_dash_is_forwarded_as_written:
        TAIL_DOCUMENT, ["compose", "doc.md", "--", "-c", "x=y"], Expect::Clean(1);
}

const CHILD: (&str, &str) = ("child.md", "---\nagent: goose\n---\nDo it.\n");

/// `command` as a sequence's first task.
fn task_shell(command: &str) -> Vec<(&'static str, String)> {
    vec![
        ("seq.yaml", format!("kind: sequence\nsequence:\n  - name: step\n    shell: {command}\n  - name: child\n    prompt: child.md\n")),
        (CHILD.0, CHILD.1.to_string()),
    ]
}

/// `command` as a later task's command, templated on an earlier output.
fn templated_shell(program: &str) -> Vec<(&'static str, String)> {
    vec![
        (
            "seq.yaml",
            format!(
                "kind: sequence\nsequence:\n  - name: first\n    shell: echo seq.yaml\n  - name: later\n    shell: \"{program} if={{{{ seq.outputs.first }}}} of=ran.txt\"\n  - name: child\n    prompt: child.md\n"
            ),
        ),
        (CHILD.0, CHILD.1.to_string()),
    ]
}

/// `command` in the root's `start` event.
fn root_start(command: &str) -> Vec<(&'static str, String)> {
    vec![
        ("seq.yaml", format!("kind: sequence\nstart:\n  - shell: {command}\nsequence:\n  - name: child\n    prompt: child.md\n")),
        (CHILD.0, CHILD.1.to_string()),
    ]
}

/// `command` in the `start` event of a task's prompt document.
fn prompt_start(command: &str) -> Vec<(&'static str, String)> {
    vec![
        ("seq.yaml", "kind: sequence\nsequence:\n  - name: child\n    prompt: child.md\n".to_string()),
        ("child.md", format!("---\nagent: goose\nstart:\n  - shell: {command}\n---\nDo it.\n")),
    ]
}

/// `command` in a document's own `start` event.
fn document_start(command: &str) -> Vec<(&'static str, String)> {
    vec![("doc.md", format!("---\nagent: goose\nstart:\n  - shell: {command}\n---\nDo it.\n"))]
}

/// `command` as a body `::shell` line of a sequence task's document.
fn body_shell(command: &str) -> Vec<(&'static str, String)> {
    vec![
        ("seq.yaml", "kind: sequence\nsequence:\n  - name: child\n    prompt: child.md\n".to_string()),
        ("child.md", format!("---\nagent: goose\n---\nDo it.\n\n::shell {command}\n")),
    ]
}

/// `command` as the root's `$( … )` task list: each line it prints is a
/// step composing the root's body.
fn shell_source(command: &str) -> Vec<(&'static str, String)> {
    vec![("seq.md", format!("---\nagent: goose\nsequence: \"$({command})\"\n---\nDo it.\n"))]
}

/// A command that writes `ran.txt` when it runs, which the built-in
/// blacklist refuses (`dd`), and one it does not.
const BLACKLISTED: &str = "dd if=seq.yaml of=ran.txt";
const ALLOWED: &str = "echo allowed";

/// The user's rules for the shell rows: they approve the controls' commands
/// and the earlier task of [`templated_shell`], never a blacklisted one.
const CONTROL_RULES: &str = "exact echo allowed\nexact echo seq.yaml\nexact echo step\nexact hostname\n";

fn shell_cell(name: &str, files: Vec<(&'static str, String)>, args_in: &[&str], expect: Expect, mode: RunMode) {
    let files: Vec<(&str, &str)> = files.iter().map(|(path, text)| (*path, text.as_str())).collect();
    let mut args = args_in.to_vec();
    args.push("--yolo");
    cell_approving(name, &files, &args, expect, mode, Some(CONTROL_RULES));
}

macro_rules! shell_rows {
    ($($name:ident: $files:expr, [$($arg:expr),*], $expect:expr;)*) => {$(
        #[rstest::rstest]
        #[case::dry_run(RunMode::DryRun)]
        #[case::live(RunMode::Live)]
        fn $name(#[case] mode: RunMode) {
            shell_cell(stringify!($name), $files, &[$($arg),*], $expect, mode);
        }
    )*};
}

shell_rows! {
    a_blacklisted_task_command_is_refused:
        task_shell(BLACKLISTED), ["sequence", "seq.yaml"], Expect::Refused(SHELL);
    an_allowed_task_command_runs:
        task_shell(ALLOWED), ["sequence", "seq.yaml"], Expect::Clean(1);
    a_blacklisted_program_in_a_later_templated_command_is_refused:
        templated_shell("dd"), ["sequence", "seq.yaml"], Expect::Refused(SHELL);
    a_blacklisted_root_start_action_is_refused:
        root_start(BLACKLISTED), ["sequence", "seq.yaml"], Expect::Refused(SHELL);
    an_allowed_root_start_action_runs:
        root_start(ALLOWED), ["sequence", "seq.yaml"], Expect::Clean(1);
    a_blacklisted_prompt_start_action_is_refused:
        prompt_start(BLACKLISTED), ["sequence", "seq.yaml"], Expect::Refused(SHELL);
    an_allowed_prompt_start_action_runs:
        prompt_start(ALLOWED), ["sequence", "seq.yaml"], Expect::Clean(1);
    a_blacklisted_body_shell_line_is_refused:
        body_shell(BLACKLISTED), ["sequence", "seq.yaml"], Expect::Refused(SHELL);
    a_blacklisted_shell_source_is_refused:
        shell_source("dd if=seq.md of=ran.txt"), ["sequence", "seq.md"], Expect::Refused(SHELL);
    an_allowed_shell_source_runs:
        shell_source(ECHO_STEP), ["sequence", "seq.md"], Expect::Clean(1);
    a_blacklisted_document_start_action_is_refused:
        document_start(BLACKLISTED), ["compose", "doc.md"], Expect::Refused(SHELL);
    an_allowed_document_start_action_runs:
        document_start(ALLOWED), ["compose", "doc.md"], Expect::Clean(1);
}

/// A refused `::shell` that is indented, on line 8 at column 3.
fn indented_body_shell() -> Vec<(&'static str, String)> {
    vec![
        ("seq.yaml", "kind: sequence\nsequence:\n  - name: child\n    prompt: child.md\n".to_string()),
        ("child.md", format!("---\nagent: goose\n---\nDo it.\n\n- item\n\n  ::shell {BLACKLISTED}\n")),
    ]
}

/// A refused body `::shell` is published at the directive's own column: an
/// indented directive is not at column 1.
#[test]
fn an_indented_blacklisted_body_shell_line_is_located_at_its_directive_in_a_dry_run() {
    let files = indented_body_shell();
    let files: Vec<(&str, &str)> = files.iter().map(|(path, text)| (*path, text.as_str())).collect();
    let fixture = staged("an_indented_blacklisted_body_shell_line_dry", &files);
    let (status, errors, envelope) = dry_run(&fixture, &["sequence", "seq.yaml", "--yolo"]);
    assert_eq!((status, errors.as_slice()), (Some(2), &[SHELL.to_string()][..]), "{envelope:#}");
    let row = envelope["diagnostics"].as_array().unwrap().iter().find(|row| row["code"] == SHELL).unwrap();
    assert_eq!((row["location"]["line"].as_u64(), row["location"]["column"].as_u64()), (Some(8), Some(3)), "{row:#}");
}

/// The real run's report names the same position.
#[test]
fn an_indented_blacklisted_body_shell_line_is_located_at_its_directive_in_a_live_run() {
    let files = indented_body_shell();
    let files: Vec<(&str, &str)> = files.iter().map(|(path, text)| (*path, text.as_str())).collect();
    let fixture = staged("an_indented_blacklisted_body_shell_line_live", &files);
    let output = command(&fixture).args(["sequence", "seq.yaml", "--yolo"]).output().unwrap();
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!((output.status.code(), launches(&fixture)), (Some(1), 0), "{stderr}");
    assert!(stderr.lines().any(|line| line.trim_start_matches(['┃', ' ']).trim_end() == "child.md:8:3"), "{stderr}");
}

/// The root's `loop:`, which ends after two passes.
const LOOP: &str = "loop:\n  max: 2\n  until: \"loop.count >= 2\"\n";

/// A looping root whose body reads `read` and whose one step runs another
/// document, so Phase 1c probes the root's body before any pass.
fn probed(read: &str) -> Vec<(&'static str, String)> {
    vec![
        ("seq.yaml", format!("kind: sequence\n{LOOP}prompt: 'Pass {{{{ {read} }}}}.'\nsequence:\n  - name: child\n    prompt: child.md\n")),
        (CHILD.0, CHILD.1.to_string()),
    ]
}

/// A looping root whose one step composes its body, which reads `read`.
fn body_step(read: &str) -> Vec<(&'static str, String)> {
    vec![("seq.md", format!("---\nagent: goose\n{LOOP}sequence:\n  - name: step\n---\nPass {{{{ {read} }}}}.\n"))]
}

fn loop_cell(name: &str, files: Vec<(&'static str, String)>, expect: Expect, mode: RunMode) {
    let files: Vec<(&str, &str)> = files.iter().map(|(path, text)| (*path, text.as_str())).collect();
    cell(name, &files, &["sequence", files[0].0], expect, mode);
}

macro_rules! loop_rows {
    ($($name:ident: $files:expr, $expect:expr;)*) => {$(
        #[rstest::rstest]
        #[case::dry_run(RunMode::DryRun)]
        #[case::live(RunMode::Live)]
        fn $name(#[case] mode: RunMode) {
            loop_cell(stringify!($name), $files, $expect, mode);
        }
    )*};
}

loop_rows! {
    // The probe reads `loop.count` with no pass bound: `null`, which
    // arithmetic refuses and interpolation renders as nothing.
    a_looping_root_probe_refuses_arithmetic_on_an_unbound_loop_value:
        probed("loop.count + 1"), Expect::Refused(EVALUATION);
    a_looping_root_probe_interpolates_an_unbound_loop_value:
        probed("loop.count"), Expect::Clean(2);
    a_looping_root_body_step_is_probed_with_no_loop_bound:
        body_step("loop.count + 1"), Expect::Refused(EVALUATION);
    a_looping_root_body_step_interpolates_an_unbound_loop_value:
        body_step("loop.count"), Expect::Clean(2);
}

/// A sequence whose one task cannot launch its document, and a root
/// `failure` handler that records what it saw only for `code`.
fn launch_failure(document: &str, code: &str) -> Vec<(&'static str, String)> {
    vec![
        (
            "seq.yaml",
            format!(
                "kind: sequence\nsequence:\n  - name: child\n    prompt: child.md\nfailure:\n  - when: \"err.code == '{code}'\"\n    then:\n      - append_line: [handled.txt, \"{{{{ err.code }}}} {{{{ err.type }}}}\"]\n"
            ),
        ),
        ("child.md", document.to_string()),
    ]
}

/// The real run of `files`, and what its `failure` handler recorded.
fn handled(name: &str, files: Vec<(&'static str, String)>) -> (Option<i32>, usize, Option<String>) {
    let fixture = staged(name, &files.iter().map(|(path, text)| (*path, text.as_str())).collect::<Vec<_>>());
    let live = command(&fixture).args(["sequence", "seq.yaml"]).output().unwrap();
    let recorded = fs::read_to_string(fixture.cwd().join("handled.txt")).ok();
    (live.status.code(), launches(&fixture), recorded)
}

const NO_MODEL: &str = "---\nagent: opencode\n---\nDo it.\n";
const INTERACTIVE_TIMEOUT: &str = "---\nagent: goose\ninteractive: true\ntimeout: 5m\n---\nDo it.\n";

#[test]
fn a_task_without_a_model_reaches_failure_as_model_required() {
    let launch = launch_failure(NO_MODEL, "agent/missing");
    assert_eq!(
        handled("launch-model", launch),
        (Some(1), 0, Some("agent/missing agent\n".to_string()))
    );
}

#[test]
fn a_task_with_an_interactive_timeout_reaches_failure_with_its_code() {
    let launch = launch_failure(INTERACTIVE_TIMEOUT, "session/conflict");
    assert_eq!(
        handled("launch-timeout", launch),
        (Some(1), 0, Some("session/conflict session\n".to_string()))
    );
}

/// An internal-error handler does not catch an author-correctable launch refusal.
#[test]
fn a_handler_for_an_internal_error_does_not_see_a_typed_launch_failure() {
    let launch = launch_failure(NO_MODEL, "internal/bug");
    assert_eq!(handled("launch-catch-all", launch), (Some(1), 0, None));
}
