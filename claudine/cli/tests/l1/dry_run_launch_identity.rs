//! A real run installs the selected launch identity (`AGENT`, `MODEL`,
//! `YOLO`, and through them `ctx.agent`/`ctx.model`) before it evaluates a
//! document wherever its stage has a selected target, and only there. The
//! dry run must compose each stage with what that stage binds (R7-F2):
//!
//! - `compose`/`inline-compose`: the chosen provider and model, and `YOLO`
//!   from `--yolo` or the document's `yolo:`;
//! - Phase 1c's probe of a sequence's invocation document at each root
//!   step: that step's planned target and the `--yolo` flag;
//! - a root body step and a `prompt:` task at their turn: the task's own
//!   target; one decided at launch leaves what reads it `not checked`;
//! - a `prompt:` document's approval discovery, before any task, binds no
//!   identity, so a read of it fails there whatever the provider.
//!
//! Each case pairs a dry run with the real run of an independent copy of
//! the fixture. The real runs use the compiled `claudine-fake-goose`,
//! installed as `goose`, which appends one line per launch to
//! `PROVIDER_MARKER`; no dry run launches it.

use std::fs;
use std::path::PathBuf;

use serde_json::Value;

use crate::common::{CliProcessFixture, strip_ansi};

const EMPTY: &str = "dm.compose.empty_body";
const EVALUATION: &str = "dm.expression.evaluation_failure";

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

/// `args` (the command and its file, then any flags) as a dry run and as a
/// real run of independent copies of `files`.
fn run_side(name: &str, files: &[(&str, String)], args: &[&str], side: &Side) {
    let dry = staged(&format!("{name}-dry"), files);
    let output =
        dry.command().env("PROVIDER_MARKER", marker(&dry)).args(args).args(["--dry-run", "--json"]).output().unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    let envelope: Value = serde_json::from_str(&stdout).unwrap_or_else(|error| panic!("{error}: {stdout}"));
    assert_eq!(launches(&dry), 0, "a dry run launched a provider");
    assert_dry(output.status.code(), &envelope, &side.dry);

    let real = staged(&format!("{name}-real"), files);
    let output = real.command().env("PROVIDER_MARKER", marker(&real)).args(args).output().unwrap();
    let stderr = strip_ansi(&String::from_utf8_lossy(&output.stderr));
    assert_eq!(output.status.code(), Some(side.real), "{stderr}");
    assert_eq!(launches(&real), side.launched, "{stderr}");
}

macro_rules! cases {
    ($($name:ident: $files:expr, [$($arg:expr),*], $side:expr;)*) => {$(
        #[test]
        fn $name() {
            run_side(concat!("identity-", stringify!($name)), &$files, &[$($arg),*], &$side);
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
