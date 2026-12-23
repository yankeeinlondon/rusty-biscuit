//! A real `claudine sequence` composes the invocation document for every
//! root step before any task starts (Phase 1c's probe), whatever the step
//! names; a step naming another executable accepts an empty body. What that
//! probe proves (a missing `::file`/`::code`/`::toc-linking`, `prologue:`,
//! or `epilogue:` target, in the body or the inline `prompt:`, a division
//! by zero, an unterminated `::block`) stops the run, so the dry run reports
//! it under the root even when every task names its own prompt (R6-F4).
//!
//! Each case pairs a dry run with the real run of an independent copy of
//! the fixture. A target the root `initialize` creates is there when the
//! probe reads it, so the dry run leaves it `not checked`; one the root's
//! `start` or an earlier task writes comes after the probe, so both runs
//! refuse. A directive in a document the probe does not compose (a
//! referenced sequence, a selected root sequence source, a group file, a
//! group catalog) is not reported, and both runs proceed; one in a task's
//! own prompt is that task's row alone, beside any root row.
//!
//! The probe is per position: in a plan mixing a step that composes the
//! root's body with steps naming any other executable, the body step's
//! preview is the probe at its position and every other position is still
//! probed, while a cause every position meets is one row. A root
//! `interactive: true` is refused under every flag, so both runs name the
//! same remedy: remove the key first.
//!
//! The real runs use the compiled `claudine-fake-goose`, which appends one
//! line per launch to `PROVIDER_MARKER`; no dry run launches it.

use std::fs;
use std::path::PathBuf;

use serde_json::Value;

use crate::common::{CliProcessFixture, strip_ansi};

/// What the dry run concludes.
enum Dry {
    /// Exit 0, no error, and no `not checked` row.
    Clean,
    /// Exit 0, no error, and a `not checked` row naming this check.
    Unchecked(&'static str),
    /// Exit 2 with exactly these errors in the specified file.
    Refused {
        errors: &'static [(&'static str, Option<usize>)],
        file: &'static str,
    },
}

/// The dry run's conclusion and the real run's exit code and launches.
struct Side {
    dry: Dry,
    real: i32,
    launched: usize,
}

const MISSING: &str = "transclude/missing-file";
const EVALUATION: &str = "expression/arguments/invalid-value";
const PARSE: &str = "directive/unclosed";

const fn clean() -> Side {
    Side { dry: Dry::Clean, real: 0, launched: 1 }
}

const fn unchecked(check: &'static str) -> Side {
    Side { dry: Dry::Unchecked(check), real: 0, launched: 1 }
}

const fn refused(errors: &'static [(&'static str, Option<usize>)]) -> Side {
    refused_in("seq.md", errors)
}

const fn refused_in(file: &'static str, errors: &'static [(&'static str, Option<usize>)]) -> Side {
    Side { dry: Dry::Refused { errors, file }, real: 1, launched: 0 }
}

/// One explicit task running its own prompt.
const CHILD: &str = "  - name: child\n    prompt: child.md\n";

/// The invocation document `seq.md`: `frontmatter`, the `tasks` list, then
/// `body`; `child.md` is the prompt the tasks run, and `extra` files sit
/// beside them.
fn root(frontmatter: &str, tasks: &str, body: &str, extra: &[(&'static str, &str)]) -> Vec<(&'static str, String)> {
    let mut files = vec![
        ("seq.md", format!("---\nagent: goose\n{frontmatter}sequence:{tasks}---\n\n{body}")),
        ("child.md", "Do it.\n".to_string()),
    ];
    if tasks.lines().any(|line| line.starts_with("    ")) {
        // The compatibility wrapper keeps the probe at the original Markdown location.
        let padding = "\n".repeat(tasks.lines().count().saturating_sub(1));
        files[0].1 = format!("---\nagent: goose\n{frontmatter}sequence: ./steps.yaml\n{padding}---\n\n{body}");
        files.push(("steps.yaml", format!("sequence:{tasks}")));
    }
    files.extend(extra.iter().map(|(path, text)| (*path, (*text).to_string())));
    files
}

/// [`root`] with the one [`CHILD`] task.
fn with_child(frontmatter: &str, body: &str, extra: &[(&'static str, &str)]) -> Vec<(&'static str, String)> {
    root(frontmatter, &format!("\n{CHILD}"), body, extra)
}

const FILE: &str = "Root:\n\n::file gen/notes.md\n";
const CODE: &str = "::code gen/x.rs\n";
const TOC: &str = "::toc-linking gen/toc.md\n";
const INLINE: &str = "prompt: \"Read:\\n\\n::file gen/notes.md\\n\"\n";
const NOTES: (&str, &str) = ("gen/notes.md", "Notes.");
const CREATES_NOTES: &str = "initialize:\n  - ensure_file: [gen/notes.md, \"Notes.\"]\n";
const MISSING_DIRECTIVE: &str = "\n::file gen/missing.md\n";

fn staged(name: &str, files: &[(&str, String)]) -> CliProcessFixture {
    let fixture = CliProcessFixture::named(name);
    fs::copy(
        biscuit_test_harness::bin_exe!("claudine-fake-goose"),
        fixture.bin_dir().join(format!("goose{}", std::env::consts::EXE_SUFFIX)),
    )
    .expect("the fake provider is built with `test-fixtures`");
    for (path, text) in files {
        let path = fixture.cwd().join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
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
    let text = |row: &Value, key: &str| row[key].as_str().unwrap_or_default().to_string();
    let errors: Vec<&Value> = rows.iter().filter(|row| row["severity"] == "error").collect();
    let unchecked: Vec<String> =
        rows.iter().filter(|row| row["code"] == "dm.check.not_checked").map(|row| text(row, "message")).collect();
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
        Dry::Refused { errors: expected, file } => {
            assert_eq!(code, Some(2), "{rows:#?}");
            let found: Vec<(String, Option<usize>)> = errors
                .iter()
                .map(|row| (text(row, "code"), row["location"]["line"].as_u64().map(|line| line as usize)))
                .collect();
            let wanted: Vec<(String, Option<usize>)> =
                expected.iter().map(|(code, line)| ((*code).to_string(), *line)).collect();
            assert_eq!(found, wanted, "{rows:#?}");
            for row in &errors {
                assert!(text(&row["location"], "file").ends_with(file), "located in {file}: {rows:#?}");
            }
        }
    }
}

fn run_side(name: &str, files: &[(&str, String)], side: &Side) {
    run_side_with(name, files, side, &[]);
}

/// [`run_side`], with `live` added to the real run's arguments.
fn run_side_with(name: &str, files: &[(&str, String)], side: &Side, live: &[&str]) {
    let dry = staged(&format!("{name}-dry"), files);
    let output =
        dry.command().env("PROVIDER_MARKER", marker(&dry)).args(["sequence", "seq.md", "--dry-run", "--json"]).output().unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    let envelope: Value = serde_json::from_str(&stdout).unwrap_or_else(|error| panic!("{error}: {stdout}"));
    assert_eq!(launches(&dry), 0, "a dry run launched a provider");
    assert_dry(output.status.code(), &envelope, &side.dry);

    let real = staged(&format!("{name}-real"), files);
    // Approves [`SHELL`]'s command, which `--yolo` does not.
    crate::common::write_shell_permissions(real.home(), "exact echo hi\n");
    let output =
        real.command().env("PROVIDER_MARKER", marker(&real)).args(["sequence", "seq.md"]).args(live).output().unwrap();
    let stderr = strip_ansi(&String::from_utf8_lossy(&output.stderr));
    assert_eq!(output.status.code(), Some(side.real), "{stderr}");
    assert_eq!(launches(&real), side.launched, "{stderr}");
}

macro_rules! cases {
    ($($name:ident: $files:expr, $side:expr;)*) => {$(
        #[test]
        fn $name() {
            run_side(concat!("root-probe-", stringify!($name)), &$files, &$side);
        }
    )*};
}

// R6-F4.1: a body inclusion, missing, present, and created by `initialize`.
cases! {
    file_missing: with_child("", FILE, &[]), refused(&[(MISSING, Some(10))]);
    file_present: with_child("", FILE, &[NOTES]), clean();
    file_initialized: with_child(CREATES_NOTES, FILE, &[]), unchecked("transclusion");
    code_missing: with_child("", CODE, &[]), refused(&[(MISSING, Some(8))]);
    code_present: with_child("", CODE, &[("gen/x.rs", "fn main() {}\n")]), clean();
    code_initialized: with_child("initialize:\n  - ensure_file: [gen/x.rs, \"fn main() {}\"]\n", CODE, &[]), unchecked("transclusion");
    toc_missing: with_child("", TOC, &[]), refused(&[(MISSING, Some(8))]);
    toc_present: with_child("", TOC, &[("gen/toc.md", "# A\n\n## B\n")]), clean();
    toc_initialized: with_child("initialize:\n  - ensure_file: [gen/toc.md, \"# A\"]\n", TOC, &[]), unchecked("transclusion");
}

// R6-F4.2: a section named in the root frontmatter, located at its value.
cases! {
    prologue_missing: with_child("prologue: gen/pro.md\n", "", &[]), refused(&[(MISSING, Some(3))]);
    prologue_present: with_child("prologue: gen/pro.md\n", "", &[("gen/pro.md", "Before.")]), clean();
    epilogue_missing: with_child("epilogue: gen/epi.md\n", "", &[]), refused(&[(MISSING, Some(3))]);
    epilogue_present: with_child("epilogue: gen/epi.md\n", "", &[("gen/epi.md", "After.")]), clean();
}

// R6-F4.3: the root's inline `prompt:`, whose generated body carries no line.
cases! {
    inline_missing: with_child(INLINE, "", &[]), refused(&[(MISSING, None)]);
    inline_present: with_child(INLINE, "", &[NOTES]), clean();
    inline_initialized: with_child(&format!("{CREATES_NOTES}{INLINE}"), "", &[]), unchecked("transclusion");
}

// R6-F4.4: other failures the probe proves, the permissive controls, and
// writers that come after the probe.
cases! {
    divisor_zero: with_child("divisor: 0\n", "{{ 10 / divisor }}\n", &[]), refused(&[(EVALUATION, Some(9))]);
    divisor_nonzero: with_child("divisor: 2\n", "{{ 10 / divisor }}\n", &[]), clean();
    divisor_on_a_later_step: root(
        "divisor: 0\n",
        &format!("\n{CHILD}  - name: second\n    prompt: child.md\n"),
        "{{ seq.index == 2 ? 10 / divisor : 1 }}\n",
        &[],
    ), refused(&[(EVALUATION, Some(11))]);
    divisor_initialized: with_child("divisor: 0\ninitialize:\n  - set: { divisor: 2 }\n", "{{ 10 / divisor }}\n", &[]), unchecked("interpolation");
    unterminated_block: with_child("", "::block when=\"true\"\nHello.\n", &[]), refused(&[(PARSE, Some(8))]);
    empty_body: with_child("", "", &[]), clean();
    empty_plan: root("", " []\n", FILE, &[]), Side { dry: Dry::Clean, real: 0, launched: 0 };
    start_writer: with_child("start:\n  - ensure_file: [gen/notes.md, \"Notes.\"]\n", FILE, &[]), refused(&[(MISSING, Some(12))]);
    task_writer: root(
        "",
        &format!("\n  - name: writer\n    side_effect:\n      ensure_file: [gen/notes.md, \"Notes.\"]\n{CHILD}"),
        FILE,
        &[],
    ), refused(&[(MISSING, Some(13))]);
    // A root step composing the root's body makes the probe in its own
    // preview: one row, not two.
    body_step: root("", &format!("\n  - name: body\n{CHILD}"), FILE, &[]), refused(&[(MISSING, Some(11))]);
}

/// A clean dry run and a real run that launches the provider `launched`
/// times.
const fn clean_launching(launched: usize) -> Side {
    Side { dry: Dry::Clean, real: 0, launched }
}

/// A division by zero at the second or at the first step's position.
const ZERO_AT_TWO: &str = "{{ seq.index == 2 ? 10 / divisor : 1 }}\n";
const ZERO_AT_ONE: &str = "{{ seq.index == 1 ? 10 / divisor : 1 }}\n";

/// A root step composing the root's own body.
const BODY: &str = "  - name: body\n";

/// `steps` under `sequence:`, with the root's `divisor` and `body`.
fn mixed(divisor: u32, steps: &[&str], body: &str) -> Vec<(&'static str, String)> {
    root(&format!("divisor: {divisor}\n"), &format!("\n{}", steps.concat()), body, &[])
}

// R6-F4.4a: a plan mixing a root body step and an explicit step probes each
// position: the body step's preview its own, the probe the other's. The
// row is at the expression in `seq.md`, under the root or the body step.
cases! {
    body_then_prompt_fails_at_the_prompt: mixed(0, &[BODY, CHILD], ZERO_AT_TWO), refused(&[(EVALUATION, Some(10))]);
    body_then_prompt_fails_at_the_body: mixed(0, &[BODY, CHILD], ZERO_AT_ONE), refused(&[(EVALUATION, Some(10))]);
    body_then_prompt_nonzero: mixed(2, &[BODY, CHILD], ZERO_AT_TWO), clean_launching(2);
    prompt_then_body_fails_at_the_prompt: mixed(0, &[CHILD, BODY], ZERO_AT_ONE), refused(&[(EVALUATION, Some(10))]);
    prompt_then_body_fails_at_the_body: mixed(0, &[CHILD, BODY], ZERO_AT_TWO), refused(&[(EVALUATION, Some(10))]);
    prompt_then_body_nonzero: mixed(2, &[CHILD, BODY], ZERO_AT_ONE), clean_launching(2);
}

// R6-F4.5a: two steps of one kind, the failure moved between positions,
// and a cause every position meets alike, which is one row.
cases! {
    two_bodies_fail_at_the_second: mixed(0, &[BODY, "  - name: again\n"], ZERO_AT_TWO), refused(&[(EVALUATION, Some(9))]);
    two_bodies_fail_at_the_first: mixed(0, &[BODY, "  - name: again\n"], ZERO_AT_ONE), refused(&[(EVALUATION, Some(9))]);
    two_bodies_nonzero: mixed(2, &[BODY, "  - name: again\n"], ZERO_AT_TWO), clean_launching(2);
    two_prompts_fail_at_the_first: root(
        "divisor: 0\n",
        &format!("\n{CHILD}  - name: second\n    prompt: child.md\n"),
        ZERO_AT_ONE,
        &[],
    ), refused(&[(EVALUATION, Some(11))]);
    prompt_then_body_missing_file: root("", &format!("\n{CHILD}{BODY}"), FILE, &[]), refused(&[(MISSING, Some(11))]);
    two_bodies_missing_file: root("", &format!("\n{BODY}  - name: again\n"), FILE, &[]), refused(&[(MISSING, Some(10))]);
    prompt_then_body_constant: mixed(0, &[CHILD, BODY], "{{ 10 / divisor }}\n"), refused(&[(EVALUATION, Some(10))]);
}

/// A root `sequence: sub.md` source whose one step composes `sub.md`'s
/// body, and the invocation document's `body`.
fn sourced_body_step(body: &str) -> Vec<(&'static str, String)> {
    let sub: &str = "---\nagent: goose\nsequence:\n  - name: body\n---\n\nSub body.\n";
    root("", " sub.md\n", body, &[("sub.md", sub)])
}

// R6-F4.S1: a root step without an executable needs a prompt from the
// invocation document. The structural refusal belongs to the authored row.
cases! {
    sourced_body_step_empty_root: sourced_body_step(""), refused_in("sub.md", &[("sequence/missing", Some(4))]);
    sourced_body_step_root_with_body: sourced_body_step("Root.\n"), clean();
}

/// The explicit step of each executable kind R6-F4.4b names, and what a
/// real run launches for it.
const SHELL: &str = "  - name: run\n    shell: echo hi\n";
const SIDE_EFFECT: &str = "  - name: write\n    side_effect:\n      ensure_file: [out.txt, \"x\"]\n";
const GROUP: &str = "  - name: g\n    group:\n      tasks:\n        - name: leg\n          prompt: child.md\n";
const INNER: &str = "  - name: inner\n    sequence:\n      - name: leaf\n        prompt: child.md\n";
const TASK_FILE: &str = "  - name: boxed\n    task: box.yaml\n";

/// [`mixed`] with the body step first and `step` second, plus the task
/// file `task:` names.
fn body_then(step: &str, divisor: u32) -> Vec<(&'static str, String)> {
    let mut files = mixed(divisor, &[BODY, step], ZERO_AT_TWO);
    files.push(("box.yaml", "kind: task\nprompt: child.md\n".to_string()));
    files
}

// R6-F4.4b: whatever the second step names, its position is probed; with a
// nonzero divisor the real run completes (a command or side effect is only
// `not checked` in the dry run). Each kind is its own test.
macro_rules! kinds {
    ($($name:ident: $step:expr, line $line:expr, $control:expr, $launched:expr;)*) => {$(
        mod $name {
            use super::*;

            #[test]
            fn refused_at_its_position() {
                run_side_with(
                    concat!("root-probe-kind-", stringify!($name)),
                    &body_then($step, 0),
                    &refused(&[(EVALUATION, Some($line))]),
                    &["--yolo"],
                );
            }

            #[test]
            fn nonzero_completes() {
                run_side_with(
                    concat!("root-probe-kind-ok-", stringify!($name)),
                    &body_then($step, 2),
                    &Side { dry: $control, real: 0, launched: $launched },
                    &["--yolo"],
                );
            }
        }
    )*};
}

kinds! {
    kind_prompt: CHILD, line 10, Dry::Clean, 2;
    kind_shell: SHELL, line 10, Dry::Unchecked("command"), 1;
    kind_side_effect: SIDE_EFFECT, line 11, Dry::Unchecked("side effect"), 1;
    kind_group: GROUP, line 13, Dry::Clean, 2;
    kind_inline_sequence: INNER, line 12, Dry::Clean, 2;
    kind_task_file: TASK_FILE, line 10, Dry::Clean, 2;
}

/// A root whose one task is `task`, with `file` holding `text` and the
/// missing directive in its body.
fn placed(task: &str, file: &'static str, text: &str) -> Vec<(&'static str, String)> {
    let source = if file.ends_with(".yaml") {
        let prompt = serde_json::to_string(MISSING_DIRECTIVE).unwrap();
        format!("{text}prompt: {prompt}\n")
    } else {
        format!("---\n{text}---\n{MISSING_DIRECTIVE}")
    };
    root("", task, "", &[(file, &source)])
}

const DECLARES_CHILD: &str = "sequence:\n  - name: child\n    prompt: child.md\n";

// R6-F4.5: a document the probe does not compose, only read for its tasks.
cases! {
    referenced_sequence: placed("\n  - name: inner\n    sequence: sub.yaml\n", "sub.yaml", DECLARES_CHILD), clean();
    root_sequence_source: placed(" sub.md\n", "sub.md", DECLARES_CHILD), clean();
    group_file: placed(
        "\n  - name: g\n    group: g.md\n",
        "g.md",
        "kind: group\ntasks:\n  - name: leg\n    prompt: child.md\n",
    ), clean();
    group_catalog: placed(
        "\n  - name: g\n    group: g@cat.md\n",
        "cat.md",
        "kind: group-catalog\ngroups:\n  - name: g\n    tasks:\n      - name: leg\n        prompt: child.md\n",
    ), clean();
}

/// A dry run and a real run of one fixture.
struct Paired {
    /// The dry run's error rows as `(file name, under a task)`.
    errors: Vec<(String, bool)>,
    dry: Option<i32>,
    real: Option<i32>,
    launched: usize,
}

fn paired(name: &str, files: &[(&str, String)]) -> Paired {
    let dry = staged(&format!("{name}-dry"), files);
    let output = dry.command().args(["sequence", "seq.md", "--dry-run", "--json"]).output().unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    let envelope: Value = serde_json::from_str(&stdout).unwrap_or_else(|error| panic!("{error}: {stdout}"));
    let errors = envelope["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|row| row["severity"] == "error")
        .map(|row| {
            let file = row["location"]["file"].as_str().unwrap_or_default();
            let in_task = row.get("trail").and_then(Value::as_array).is_some_and(|trail| !trail.is_empty());
            (file.rsplit(['/', '\\']).next().unwrap_or_default().to_string(), in_task)
        })
        .collect();
    let real = staged(&format!("{name}-real"), files);
    let live = real.command().env("PROVIDER_MARKER", marker(&real)).args(["sequence", "seq.md"]).output().unwrap();
    Paired { errors, dry: output.status.code(), real: live.status.code(), launched: launches(&real) }
}

// R6-F4.1: the root's finding does not hide the named task's own.
#[test]
fn root_and_task_findings_are_both_kept() {
    let mut files = with_child("", FILE, &[]);
    files[1].1 = "Child:\n\n::file gen/other.md\n".to_string();
    let run = paired("root-probe-both", &files);
    assert_eq!(run.errors, [("seq.md".to_string(), false), ("child.md".to_string(), true)]);
    assert_eq!((run.dry, run.real, run.launched), (Some(2), Some(1), 0));
}

// R6-F4.5: a directive in the task's prompt alone is that task's one row,
// never the root's.
#[test]
fn a_task_prompt_reference_is_the_tasks_alone() {
    let mut files = with_child("", "", &[]);
    files[1].1 = "Child:\n\n::file gen/other.md\n".to_string();
    let run = paired("root-probe-task-only", &files);
    assert_eq!(run.errors, [("child.md".to_string(), true)]);
    assert_eq!((run.dry, run.real, run.launched), (Some(2), Some(1), 0));
}

/// The dry run's exit code and its rows, and the real run's exit code,
/// stderr, and launches, both with `flags`.
fn interactive_runs(name: &str, files: &[(&str, String)], flags: &[&str]) -> (Option<i32>, Vec<Value>, Option<i32>, String, usize) {
    let dry = staged(&format!("{name}-dry"), files);
    let output = dry.command().args(["sequence", "seq.md", "--dry-run", "--json"]).args(flags).output().unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    let envelope: Value = serde_json::from_str(&stdout).unwrap_or_else(|error| panic!("{error}: {stdout}"));
    let rows = envelope["diagnostics"].as_array().cloned().unwrap_or_default();
    let real = staged(&format!("{name}-real"), files);
    let live =
        real.command().env("PROVIDER_MARKER", marker(&real)).args(["sequence", "seq.md"]).args(flags).output().unwrap();
    let stderr = strip_ansi(&String::from_utf8_lossy(&live.stderr));
    (output.status.code(), rows, live.status.code(), stderr, launches(&real))
}

// R6-F4.6a: no flag overrides a root `interactive: true`, so both remedies
// remove the key first; once it is gone, every form launches.
macro_rules! interactive_root {
    ($($name:ident: $flags:expr;)*) => {$(
        mod $name {
            use super::*;

            #[test]
            fn refused_with_the_key() {
                let files = with_child("interactive: true\n", "", &[]);
                let (dry, rows, real, stderr, launched) =
                    interactive_runs(concat!("root-interactive-", stringify!($name)), &files, $flags);
                assert_eq!(dry, Some(2), "{rows:#?}");
                let errors: Vec<&Value> = rows.iter().filter(|row| row["severity"] == "error").collect();
                let [row] = errors.as_slice() else { panic!("one error row: {rows:#?}") };
                assert_eq!(row["code"], "sequence/not-allowed", "{row:#?}");
                assert_eq!(row["detail"]["reason"], "interactive_rejected", "{row:#?}");
                assert_eq!((real, launched), (Some(1), 0), "{stderr}");
                // The block gives the same remedy, whatever the line wraps.
                let collapsed: String = stderr.chars().filter(|c| !c.is_whitespace() && *c != '┃').collect();
                assert!(collapsed.contains("Removethekey,thenchooseasessionmodeforeachrunoreachtask"), "{stderr}");
            }

            #[test]
            fn launches_without_it() {
                let (dry, rows, real, stderr, launched) =
                    interactive_runs(concat!("root-interactive-ok-", stringify!($name)), &with_child("", "", &[]), $flags);
                assert_eq!(dry, Some(0), "{rows:#?}");
                assert_eq!((real, launched), (Some(0), 1), "{stderr}");
            }
        }
    )*};
}

interactive_root! {
    interactive_no_flag: &[];
    interactive_flag: &["--interactive"];
    interactive_no_interactive_flag: &["--no-interactive"];
}
