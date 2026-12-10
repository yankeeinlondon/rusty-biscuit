//! A real run installs the selected launch identity (`AGENT`, `MODEL`,
//! `YOLO`, and through them `ctx.agent`/`ctx.model`) before it evaluates a
//! document wherever its stage has a selected target, and only there. The
//! dry run must compose each stage with what that stage binds (R7-F2):
//!
//! - `compose`/`inline-compose`: the chosen provider and model;
//! - Phase 1c's probe of a sequence's invocation document at each root
//!   step: that step's planned target;
//! - a root body step and a `prompt:` task at their turn: the task's own
//!   target; one decided at launch leaves what reads it `not checked`;
//! - a `prompt:` document's approval discovery, before any task, binds no
//!   identity, so a read of it fails there whatever the provider.
//!
//! Every launching stage binds `YOLO` to the bypass its launch requests:
//! `--yolo`, or the document's effective `yolo:`, which a caller passes down.
//!
//! Each case pairs a dry run with the real run of an independent copy of
//! the fixture. The real runs use the compiled `claudine-fake-goose`,
//! installed as `goose`, which appends one line per launch to
//! `PROVIDER_MARKER`; no dry run launches it. The `yolo` task rows instead
//! read each live launch's prompt (`FAKE_DIR/launch-<n>.txt`) and the
//! `GOOSE_MODE` it was started with (`FAKE_GOOSE_MODE_LOG`), and record an
//! approved `start` shell with the argument recorder, which no dry run runs.

use std::fs;
use std::path::PathBuf;

use serde_json::Value;

use crate::common::{CliProcessFixture, strip_ansi};

const EMPTY: &str = "body/empty";
const EVALUATION: &str = "expression/arguments/invalid-value";

/// What the dry run concludes.
enum Dry {
    /// Exit 0, no error, and no `not checked` row.
    Clean,
    /// Exit 0, no error, and a `not checked` row naming this check.
    Unchecked(&'static str),
    /// Exit 2 with exactly this one error code.
    Refused(&'static str),
}

/// The dry run's conclusion and the real run's exit code and launches.
struct Side {
    dry: Dry,
    real: i32,
    launched: usize,
}

const fn clean() -> Side {
    Side { dry: Dry::Clean, real: 0, launched: 1 }
}

/// [`clean`] for an inline composition: the fake provider launches but
/// leaves the document unchanged, which the inline run then refuses.
const fn launched_inline() -> Side {
    Side { dry: Dry::Clean, real: 1, launched: 1 }
}

const fn unchecked(check: &'static str) -> Side {
    Side { dry: Dry::Unchecked(check), real: 0, launched: 1 }
}

const fn refused(code: &'static str) -> Side {
    Side { dry: Dry::Refused(code), real: 1, launched: 0 }
}

fn staged(name: &str, files: &[(&str, String)]) -> CliProcessFixture {
    let fixture = CliProcessFixture::named(name);
    fs::copy(
        biscuit_test_harness::bin_exe!("claudine-fake-goose"),
        fixture.bin_dir().join(format!("goose{}", std::env::consts::EXE_SUFFIX)),
    )
    .expect("the fake provider is built with `test-fixtures`");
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

fn assert_dry(code: Option<i32>, envelope: &Value, expected: &Dry) {
    let rows = envelope["diagnostics"].as_array().unwrap();
    let errors: Vec<&str> =
        rows.iter().filter(|row| row["severity"] == "error").filter_map(|row| row["code"].as_str()).collect();
    let unchecked: Vec<&str> =
        rows.iter().filter(|row| row["code"] == "dm.check.not_checked").filter_map(|row| row["message"].as_str()).collect();
    match expected {
        Dry::Clean => {
            assert_eq!(code, Some(0), "{rows:#?}");
            assert!(errors.is_empty() && unchecked.is_empty(), "{rows:#?}");
        }
        Dry::Unchecked(check) => {
            assert_eq!(code, Some(0), "{rows:#?}");
            assert!(errors.is_empty(), "{rows:#?}");
            assert!(unchecked.iter().any(|message| message.contains(&format!("not checked: {check}"))), "{rows:#?}");
        }
        Dry::Refused(expected) => {
            assert_eq!((code, errors.as_slice()), (Some(2), &[*expected][..]), "{rows:#?}");
        }
    }
}

/// `args` (the command and its file, then any flags) as a dry run or as a
/// real run of its own copy of `files`. Each row's two runs are separate tests
/// so their process spawns spread across nextest's workers.
fn run_side(name: &str, files: &[(&str, String)], args: &[&str], side: &Side, dry_run: bool) {
    if dry_run {
        let dry = staged(&format!("{name}-dry"), files);
        let output =
            dry.command().env("PROVIDER_MARKER", marker(&dry)).args(args).args(["--dry-run", "--json"]).output().unwrap();
        let stdout = String::from_utf8_lossy(&output.stdout);
        let envelope: Value = serde_json::from_str(&stdout).unwrap_or_else(|error| panic!("{error}: {stdout}"));
        assert_eq!(launches(&dry), 0, "a dry run launched a provider");
        assert_dry(output.status.code(), &envelope, &side.dry);
        return;
    }

    let real = staged(&format!("{name}-real"), files);
    let output = real.command().env("PROVIDER_MARKER", marker(&real)).args(args).output().unwrap();
    let stderr = strip_ansi(&String::from_utf8_lossy(&output.stderr));
    assert_eq!(output.status.code(), Some(side.real), "{stderr}");
    assert_eq!(launches(&real), side.launched, "{stderr}");
}

macro_rules! cases {
    ($($name:ident: $files:expr, [$($arg:expr),*], $side:expr;)*) => {$(
        mod $name {
            use super::*;

            #[test]
            fn dry() {
                run_side(concat!("identity-", stringify!($name)), &$files, &[$($arg),*], &$side, true);
            }

            #[test]
            fn real() {
                run_side(concat!("identity-", stringify!($name)), &$files, &[$($arg),*], &$side, false);
            }
        }
    )*};
}

/// A body that composes to nothing unless `condition` holds.
fn guarded(condition: &str) -> String {
    format!("::block when=\"{condition}\"\nDo it.\n::end-block\n")
}

/// The division that fails unless `condition` holds, as a template.
fn unless(condition: &str, then: &str) -> String {
    format!("{{{{ {condition} ? {then} : 10 / 0 }}}}")
}

/// A Goose document `doc.md` whose whole body is guarded by `condition`.
fn document(condition: &str) -> Vec<(&'static str, String)> {
    vec![("doc.md", format!("---\nagent: goose\n---\n{}", guarded(condition)))]
}

/// A Goose inline document `doc.md` whose prompt fails unless `condition`.
fn inline(condition: &str) -> Vec<(&'static str, String)> {
    vec![("doc.md", format!("---\nagent: goose\nprompt: \"{}\"\n---\n", unless(condition, "'Read.'")))]
}

// R7-F2.1: a direct chained composition binds the chosen provider.
cases! {
    direct_env_agent_matches: document("env.AGENT == 'goose'"), ["compose", "doc.md"], clean();
    direct_env_agent_differs: document("env.AGENT == 'claude'"), ["compose", "doc.md"], refused(EMPTY);
    direct_ctx_agent_matches: document("ctx.agent == 'goose'"), ["compose", "doc.md"], clean();
    direct_ctx_agent_differs: document("ctx.agent == 'claude'"), ["compose", "doc.md"], refused(EMPTY);
    direct_model_matches: document("env.MODEL == 'fake-model'"), ["compose", "doc.md", "-m", "fake-model"], clean();
    direct_model_differs: document("ctx.model == 'other'"), ["compose", "doc.md", "-m", "fake-model"], refused(EMPTY);
    direct_yolo_matches: document("env.YOLO == 'true'"), ["compose", "doc.md", "--yolo"], clean();
    direct_yolo_differs: document("env.YOLO == 'true'"), ["compose", "doc.md"], refused(EMPTY);
}

// R7-F2.2: an inline composition and its input projection bind it too.
cases! {
    inline_env_agent_matches: inline("env.AGENT == 'goose'"), ["inline-compose", "doc.md"], launched_inline();
    inline_env_agent_differs: inline("env.AGENT == 'claude'"), ["inline-compose", "doc.md"], refused(EVALUATION);
    inline_ctx_agent_matches: inline("ctx.agent == 'goose'"), ["inline-compose", "doc.md"], launched_inline();
    inline_ctx_agent_differs: inline("ctx.agent == 'claude'"), ["inline-compose", "doc.md"], refused(EVALUATION);
}

/// A sequence `seq.md` whose body reads `condition` and whose one step runs
/// `child.md` with Goose, so Phase 1c probes the body at that step.
fn probed(condition: &str) -> Vec<(&'static str, String)> {
    vec![
        ("seq.md", format!("---\nsequence: ./steps.yaml\n---\nStep {}.\n", unless(condition, "1"))),
        ("steps.yaml", "sequence:\n  - name: child\n    prompt: child.md\n".to_string()),
        ("child.md", "---\nagent: goose\n---\nDo it.\n".to_string()),
    ]
}

/// [`probed`], with the read in the root's inline `prompt:`.
fn probed_inline(condition: &str) -> Vec<(&'static str, String)> {
    vec![
        (
            "seq.yaml",
            format!("kind: sequence\nprompt: \"Step {}.\"\nsequence:\n  - name: child\n    prompt: child.md\n", unless(condition, "1")),
        ),
        ("child.md", "---\nagent: goose\n---\nDo it.\n".to_string()),
    ]
}

// R7-F2.3: the invocation document at an explicit step's probe binds that
// step's target and the `--yolo` flag.
cases! {
    probe_agent_matches: probed("env.AGENT == 'goose'"), ["sequence", "seq.md"], clean();
    probe_agent_differs: probed("env.AGENT == 'claude'"), ["sequence", "seq.md"], refused(EVALUATION);
    probe_model_matches: probed("env.MODEL == 'fake-model'"), ["sequence", "seq.md", "-m", "fake-model"], clean();
    probe_model_differs: probed("env.MODEL == 'other'"), ["sequence", "seq.md", "-m", "fake-model"], refused(EVALUATION);
    probe_yolo_matches: probed("env.YOLO == 'true'"), ["sequence", "seq.md", "--yolo"], clean();
    probe_yolo_differs: probed("env.YOLO == 'true'"), ["sequence", "seq.md"], refused(EVALUATION);
    probe_inline_agent_matches: probed_inline("ctx.agent == 'goose'"), ["sequence", "seq.yaml"], clean();
    probe_inline_agent_differs: probed_inline("ctx.agent == 'claude'"), ["sequence", "seq.yaml"], refused(EVALUATION);
}

/// A Goose sequence whose one step composes its own body, guarded by
/// `condition`.
fn body_step(condition: &str) -> Vec<(&'static str, String)> {
    vec![("seq.md", format!("---\nagent: goose\nsequence:\n  - name: step\n---\n{}", guarded(condition)))]
}

/// [`body_step`], composing the root's inline `prompt:`.
fn body_step_inline(condition: &str) -> Vec<(&'static str, String)> {
    vec![(
        "seq.md",
        format!("---\nagent: goose\nprompt: \"{}\"\nsequence:\n  - name: step\n---\n", unless(condition, "'Read.'")),
    )]
}

/// A sequence whose one task runs `child.md`, a Goose document guarded by
/// `condition`.
fn chained(condition: &str) -> Vec<(&'static str, String)> {
    vec![
        ("seq.yaml", "kind: sequence\nsequence:\n  - name: child\n    prompt: child.md\n".to_string()),
        ("child.md", format!("---\nagent: goose\n---\n{}", guarded(condition))),
    ]
}

/// A task whose provider a root `start` `set` decides, so it is decided at
/// launch; its document is guarded by `condition`.
fn decided_late(condition: &str) -> Vec<(&'static str, String)> {
    vec![
        (
            "seq.yaml",
            "kind: sequence\nchoice: claude\nstart:\n  - set:\n      choice: goose\nsequence:\n  - name: child\n    prompt: child.md\n    with:\n      agent: \"{{ choice }}\"\n"
                .to_string(),
        ),
        ("child.md", format!("---\n---\n{}", guarded(condition))),
    ]
}

// R7-F2.4: a root body step and a prompt task keep their target at their
// turn; one decided at launch leaves what reads it unchecked.
cases! {
    body_step_matches: body_step("env.AGENT == 'goose'"), ["sequence", "seq.md"], clean();
    body_step_differs: body_step("env.AGENT == 'claude'"), ["sequence", "seq.md"], refused(EMPTY);
    body_step_inline_matches: body_step_inline("env.AGENT == 'goose'"), ["sequence", "seq.md"], launched_inline();
    body_step_inline_differs: body_step_inline("env.AGENT == 'claude'"), ["sequence", "seq.md"], refused(EVALUATION);
    chained_task_matches: chained("env.AGENT == 'goose'"), ["sequence", "seq.yaml"], clean();
    chained_task_ctx_matches: chained("ctx.agent == 'goose'"), ["sequence", "seq.yaml"], clean();
    chained_task_differs: chained("env.AGENT == 'claude'"), ["sequence", "seq.yaml"], refused(EMPTY);
    decided_at_launch_defers: decided_late("env.AGENT == 'goose'"), ["sequence", "seq.yaml"], unchecked("`::block` condition");
}

/// A sequence whose one task runs `child.md`, a Goose inline document whose
/// prompt fails unless `condition`.
fn referenced_inline(condition: &str) -> Vec<(&'static str, String)> {
    vec![
        ("seq.yaml", "kind: sequence\nsequence:\n  - name: child\n    prompt: child.md\n".to_string()),
        ("child.md", format!("---\nagent: goose\nprompt: \"{}\"\n---\n", unless(condition, "'Read.'"))),
    ]
}

// R7-F2.5: a referenced inline prompt's approval discovery runs before any
// task, with no launch identity, so both comparisons fail there.
cases! {
    referenced_inline_matching_is_refused_early: referenced_inline("env.AGENT == 'goose'"), ["sequence", "seq.yaml"], refused(EVALUATION);
    referenced_inline_differing_is_refused_early: referenced_inline("env.AGENT == 'claude'"), ["sequence", "seq.yaml"], refused(EVALUATION);
}

/// A task with `operation` running `child.md`, a Goose document with its
/// own `loop:` whose body fails unless `env.OPERATION` is `review`.
fn looping_operation(operation: &str) -> Vec<(&'static str, String)> {
    vec![
        ("seq.yaml", format!("kind: sequence\nsequence:\n  - name: child\n    prompt: child.md\n{operation}")),
        (
            "child.md",
            format!("---\nagent: goose\nloop:\n  max: 1\n  until: \"loop.count >= 1\"\n---\nOp {}.\n", unless("env.OPERATION == 'review'", "1")),
        ),
    ]
}

// R7-F2.S1: a looping prompt document composes inside its task's scope,
// whose environment names the task's `operation`.
cases! {
    looping_operation_matches: looping_operation("    operation: review\n"), ["sequence", "seq.yaml"], clean();
    looping_operation_absent: looping_operation(""), ["sequence", "seq.yaml"], refused(EVALUATION);
}

// A launch requests the bypass from its document's effective `yolo`, which a
// caller passes down, and composes `env.YOLO` with it; the dry run predicts
// the same value. These stages compose the invocation document, not a task.
cases! {
    direct_authored_yolo_matches: vec![("doc.md", format!("---\nagent: goose\nyolo: true\n---\n{}", guarded("env.YOLO == 'true'")))],
        ["compose", "doc.md"], clean();
    probe_authored_yolo_matches: vec![
        ("seq.md", format!("---\nyolo: true\nsequence: ./steps.yaml\n---\nStep {}.\n", unless("env.YOLO == 'true'", "1"))),
        ("steps.yaml", "sequence:\n  - name: child\n    prompt: child.md\n".to_string()),
        ("child.md", "---\nagent: goose\n---\nDo it.\n".to_string()),
    ], ["sequence", "seq.md"], clean();
    body_step_authored_yolo_matches: vec![("seq.md", format!("---\nagent: goose\nyolo: true\nsequence:\n  - name: step\n---\n{}", guarded("env.YOLO == 'true'")))],
        ["sequence", "seq.md"], clean();
}

type Files = Vec<(&'static str, String)>;

/// The launched Goose document: `own` frontmatter lines, a `start` shell the
/// fixture approves exactly, and a body that composes to nothing unless
/// `env.YOLO` is `expected`, carrying a token naming the value it read.
fn leaf(own: &str, expected: &str) -> String {
    format!(
        "---\nagent: goose\n{own}start:\n  - shell: argv-recorder yolo\n---\n::block when=\"env.YOLO == '{expected}'\"\nToken {{{{ env.YOLO == 'true' ? 'bypass-on' : 'bypass-off' }}}}.\n::end-block\n"
    )
}

/// A YAML sequence whose one task runs `child.md` ([`leaf`]); `root`,
/// `with`, and `child` are the root's frontmatter lines, the task's `with:`
/// mapping, and the child's own frontmatter lines.
fn task(root: &'static str, with: &'static str, child: &'static str) -> impl Fn(&str) -> Files {
    move |expected| {
        let with = if with.is_empty() { String::new() } else { format!("    with: {{ {with} }}\n") };
        vec![
            ("seq.yaml", format!("kind: sequence\n{root}sequence:\n  - name: child\n    prompt: child.md\n{with}")),
            ("child.md", leaf(child, expected)),
        ]
    }
}

/// A YAML sequence whose task runs the nested sequence `inner.yaml` with
/// `with`, whose own task runs `child.md` ([`leaf`]) with no value of its own.
fn nested(with: &'static str) -> impl Fn(&str) -> Files {
    move |expected| {
        vec![
            ("seq.yaml", format!("kind: sequence\nsequence:\n  - name: inner\n    sequence: inner.yaml\n    with: {{ {with} }}\n")),
            ("inner.yaml", "kind: sequence\nsequence:\n  - name: child\n    prompt: child.md\n".to_string()),
            ("child.md", leaf("", expected)),
        ]
    }
}

fn yolo_command(fixture: &CliProcessFixture) -> assert_cmd::Command {
    use test_toolkit::argv_recorder::ARGV_RECORDER_FILE;
    let mut command = fixture.command();
    command
        .env_remove("GOOSE_MODE")
        .env_remove("CLAUDINE_YOLO")
        .env("FAKE_DIR", fixture.cwd().join("fake"))
        .env("FAKE_GOOSE_MODE_LOG", fixture.cwd().join("goose-mode.log"))
        .env(ARGV_RECORDER_FILE, fixture.cwd().join("argv.bin"));
    command
}

fn staged_yolo(name: &str, files: &Files) -> CliProcessFixture {
    let fixture = staged(name, files);
    fixture.install_argv_recorder("argv-recorder");
    crate::common::write_shell_permissions(fixture.home(), "exact argv-recorder yolo\n");
    fixture
}

/// Each launch's prompt, `GOOSE_MODE`, and each `start` shell's arguments.
fn yolo_effects(fixture: &CliProcessFixture) -> (Vec<String>, Vec<String>, Vec<Vec<String>>) {
    let dir = fixture.cwd().join("fake");
    let prompts =
        (1..).map_while(|n| fs::read_to_string(dir.join(format!("launch-{n}.txt"))).ok()).collect();
    let modes = fs::read_to_string(fixture.cwd().join("goose-mode.log"))
        .map_or_else(|_| Vec::new(), |log| log.lines().map(str::to_string).collect());
    let records = fixture.cwd().join("argv.bin");
    let shells = if records.exists() { test_toolkit::argv_recorder::read_argv_records(&records).unwrap() } else { Vec::new() };
    (prompts, modes, shells)
}

/// Which of a row's three runs a test performs. Each is its own test so the
/// row's process spawns spread across nextest's workers.
#[derive(Clone, Copy)]
enum YoloRun {
    /// The dry run of `files(bypass)`: clean.
    Dry,
    /// The dry run of `files(!bypass)`: the guarded body composes empty.
    DryOther,
    /// The real run of `files(bypass)`.
    Real,
}

/// A dry run has no provider launch or shell effect; the real run of
/// `files(bypass)` launches once with the token and `GOOSE_MODE` of `bypass`
/// and runs its approved shell once.
fn run_yolo(name: &str, files: impl Fn(&str) -> Files, args: &[&str], bypass: bool, run: YoloRun) {
    let (value, other) = if bypass { ("true", "false") } else { ("false", "true") };
    let (suffix, guard, expected) = match run {
        YoloRun::Dry => ("dry", value, Dry::Clean),
        YoloRun::DryOther => ("dry-other", other, Dry::Refused(EMPTY)),
        YoloRun::Real => {
            let real = staged_yolo(&format!("{name}-real"), &files(value));
            let output = yolo_command(&real).args(args).output().unwrap();
            let stderr = strip_ansi(&String::from_utf8_lossy(&output.stderr));
            assert_eq!(output.status.code(), Some(0), "{stderr}");
            let (prompts, modes, shells) = yolo_effects(&real);
            let token = if bypass { "Token bypass-on." } else { "Token bypass-off." };
            assert!(prompts.len() == 1 && prompts[0].contains(token), "{prompts:?}\n{stderr}");
            assert_eq!(modes, [if bypass { "auto" } else { "" }], "{stderr}");
            assert_eq!(shells, [vec!["yolo".to_string()]], "{stderr}");
            return;
        }
    };
    let dry = staged_yolo(&format!("{name}-{suffix}"), &files(guard));
    let output = yolo_command(&dry).args(args).args(["--dry-run", "--json"]).output().unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    let envelope: Value = serde_json::from_str(&stdout).unwrap_or_else(|error| panic!("{error}: {stdout}"));
    assert_eq!(yolo_effects(&dry), (Vec::new(), Vec::new(), Vec::new()), "a dry run launched or ran a shell");
    assert_dry(output.status.code(), &envelope, &expected);
}

macro_rules! yolo_cases {
    ($($name:ident: $files:expr, [$($arg:expr),*], $bypass:expr;)*) => {$(
        mod $name {
            use super::*;

            #[test]
            fn dry() {
                run_yolo(concat!("yolo-", stringify!($name)), $files, &["sequence", "seq.yaml", $($arg),*], $bypass, YoloRun::Dry);
            }

            #[test]
            fn dry_other() {
                run_yolo(concat!("yolo-", stringify!($name)), $files, &["sequence", "seq.yaml", $($arg),*], $bypass, YoloRun::DryOther);
            }

            #[test]
            fn real() {
                run_yolo(concat!("yolo-", stringify!($name)), $files, &["sequence", "seq.yaml", $($arg),*], $bypass, YoloRun::Real);
            }
        }
    )*};
}

// A task's launch requests the bypass from its document's effective `yolo`:
// an invocation request, then the task's immediate `with.yolo`, then the
// child's own defined value, then what its sender passes down. A `with.yolo:
// null` clears the value, leaving it to a fallback such as `default-values`.
// Each row's live launch shows the value in its prompt and its `GOOSE_MODE`.
yolo_cases! {
    yaml_root_true_passes_down: task("yolo: true\n", "", ""), [], true;
    no_yolo_is_off: task("", "", ""), [], false;
    authored_null_child_yields_to_inherited: task("yolo: true\n", "", "yolo: null\n"), [], true;
    child_false_outranks_inherited: task("yolo: true\n", "", "yolo: false\n"), [], false;
    child_true_outranks_parent_false: task("yolo: false\n", "", "yolo: true\n"), [], true;
    with_false_outranks_child_true: task("yolo: true\n", "yolo: false", "yolo: true\n"), [], false;
    with_null_clears_child_and_sender: task("yolo: true\n", "yolo: null", "yolo: true\n"), [], false;
    with_null_lets_a_fallback_fill: task("", "yolo: null", "yolo: false\ndefault-values:\n  yolo: true\n"), [], true;
    invocation_outranks_child_false: task("", "", "yolo: false\n"), ["--yolo"], true;
    invocation_outranks_with_false: task("", "yolo: false", ""), ["--yolo"], true;
    sender_isolated_schema_stops_passing: task("$schema: { yolo: \"boolean(isolated)\" }\nyolo: true\n", "", ""), [], false;
    nested_sequence_passes_received_true: nested("yolo: true"), [], true;
}
