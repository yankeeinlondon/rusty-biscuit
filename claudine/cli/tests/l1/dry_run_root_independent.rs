//! A check that stops a real run does not stop the dry run's later checks
//! that do not read what it failed on (R7-F1). A real `claudine sequence`
//! stops at the first refusal of its pre-flight walk, its approval
//! discovery, the root's own verdict, or Phase 1c's probe at a step's
//! position; the dry run reports each independent defect beside it:
//!
//! - a missing `::file` beside a division by zero in a YAML task's
//!   Markdown prompt, both in the body and in an inline `prompt:`;
//! - a division by zero at each of two step positions, each row naming the
//!   step it was met at;
//! - a missing `::file` in a task's prompt beside a root whose verdict
//!   failed, and in a root body step's inline `prompt:`;
//! - a directive shape approval discovery cannot approve beside a division
//!   by zero, on `compose`, at a root body step, and at an explicit step.
//!
//! Each fixture is checked with both defects, with each alone, and fixed.
//! Every case pairs the dry run with the real run of an independent copy,
//! and assert its exit code and launches of the compiled `claudine-fake-goose`
//! (one `PROVIDER_MARKER` line each).

use std::fs;
use std::path::PathBuf;

use serde_json::Value;

use crate::common::{CliProcessFixture, strip_ansi};

const MISSING: &str = "transclude/missing-file";
const EVALUATION: &str = "expression/arguments/invalid-value";
const SHAPE: &str = "shell/malformed";

/// One error row: its code, the file it names, and its line when proven.
type Error = (&'static str, &'static str, Option<u64>);

/// What one fixture's two runs conclude.
struct Expected {
    /// The dry run's error rows, in report order.
    errors: &'static [Error],
    /// A `not checked` row whose message contains this, when `Some`.
    unchecked: Option<&'static str>,
    /// The real run's exit code and launches.
    real: (i32, usize),
}

const fn refused(errors: &'static [Error]) -> Expected {
    Expected { errors, unchecked: None, real: (1, 0) }
}

const fn refused_unchecked(errors: &'static [Error], check: &'static str) -> Expected {
    Expected { errors, unchecked: Some(check), real: (1, 0) }
}

const fn launches(count: usize) -> Expected {
    Expected { errors: &[], unchecked: None, real: (0, count) }
}

fn staged(name: &str, files: &[(&str, String)]) -> CliProcessFixture {
    let fixture = CliProcessFixture::named(name);
    fixture.install_fake_provider("goose");
    for (path, text) in files {
        let path = fixture.cwd().join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    // Whatever `has_alias` answers, the file it names exists.
    for name in ["zz.md", "true.md", "false.md"] {
        fs::write(fixture.cwd().join(name), "Included.\n").unwrap();
    }
    fixture
}

fn marker(fixture: &CliProcessFixture) -> PathBuf {
    fixture.cwd().join("provider-launched.txt")
}

fn launched(fixture: &CliProcessFixture) -> usize {
    fs::read_to_string(marker(fixture)).map_or(0, |log| log.lines().count())
}

/// The fixture's command with no `SHELL`, so `has_alias` answers `false`
/// without starting a login shell.
fn command_for(fixture: &CliProcessFixture) -> assert_cmd::Command {
    let mut command = fixture.command();
    command.env("PROVIDER_MARKER", marker(fixture)).env_remove("SHELL");
    command
}

/// A parameters row sends a reason token and carries the authored wording in
/// its message; other families still send prose as the reason.
fn said(row: &Value) -> String {
    format!(
        "{} {}",
        row["detail"]["reason"].as_str().unwrap_or_default(),
        row["message"].as_str().unwrap_or_default()
    )
}

fn file_name(row: &Value) -> String {
    let file = row["location"]["file"].as_str().unwrap_or_default();
    file.rsplit(['/', '\\']).next().unwrap_or_default().to_string()
}

#[test]
fn malformed_root_list_keeps_root_lifecycle_and_links_task_deferral() {
    let files = [("seq.md", "---\nkind: sequence\nagent: goose\nsequence:\nstart: 5\n---\n".to_string())];
    let rows = run(
        "root-independent-invalid-list",
        "sequence",
        "seq.md",
        &files,
        &refused_unchecked(&[
            (LIFECYCLE_INVALID, "seq.md", Some(5)),
            ("sequence/invalid-type", "seq.md", Some(4)),
        ], "tasks"),
    );
    let tasks = rows.iter().find(|row| row["code"] == "dm.check.not_checked").unwrap();
    assert_eq!(tasks["related"][0]["source"]["line"], 4);
    assert!(relates(&tasks["related"][0]["message"], &rows[1]), "{rows:#?}");
}

fn malformed_root(
    name: &str,
    file: &str,
    list: &str,
    settings: &str,
    body: &str,
    args: &[&str],
) -> Vec<Value> {
    let data = format!("kind: sequence\nagent: goose\n{list}{settings}");
    let text = if file.ends_with(".md") { format!("---\n{data}---\n{body}") } else { data };
    let fixture = staged(name, &[(file, text), ("child.md", "Do it.\n".into())]);
    let output = command_for(&fixture).args(["sequence", file, "--dry-run", "--json"]).args(args).output().unwrap();
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(output.status.code(), Some(2), "{report:#?}");
    assert_eq!(launched(&fixture), 0);
    report["diagnostics"].as_array().unwrap().clone()
}

/// The `lifecycle/not-allowed` refusal of a root `when:` that guards nothing.
fn is_misplaced_when(row: &Value) -> bool {
    row["code"] == "lifecycle/not-allowed" && row["detail"]["reason"] == "misplaced_when"
}

macro_rules! unread_shape_cases {
    ($($name:ident: $file:literal, $value:literal, $kind:literal, $line:literal;)*) => {$(
        #[test]
        fn $name() {
            let rows = malformed_root(stringify!($name), $file, concat!("sequence:", $value, "\n"), "when: true\n", "", &[]);
            let errors: Vec<_> = rows.iter().filter(|row| row["severity"] == "error").collect();
            assert_eq!(errors.len(), 2, "{rows:#?}");
            let placement = errors.iter().find(|row| is_misplaced_when(row)).unwrap();
            assert_eq!(placement["location"]["line"], $line + 1, "{rows:#?}");
            let shape = errors.iter().find(|row| row["code"] == "sequence/invalid-type").unwrap();
            assert_eq!(shape["detail"]["actual_type"], $kind, "{rows:#?}");
            assert_eq!(shape["location"]["line"], $line, "{rows:#?}");
            assert_eq!(file_name(shape), $file, "{rows:#?}");
            let unchecked: Vec<_> = rows.iter().filter(|row| row["code"] == "dm.check.not_checked").collect();
            assert_eq!(unchecked.len(), 1, "{rows:#?}");
            for coordinate in ["file", "line", "column"] { assert_eq!(unchecked[0]["related"][0]["source"][coordinate], shape["location"][coordinate]); }
            // A templated cause relates its message's lead paragraph.
            let cause = unchecked[0]["related"][0]["message"].as_str().unwrap();
            assert!(!cause.is_empty() && shape["message"].as_str().unwrap().starts_with(cause), "{rows:#?}");
        }
    )*};
}

unread_shape_cases! {
    yaml_bare_null_list: "seq.yaml", "", "null", 3;
    yaml_explicit_null_list: "seq.yaml", " null", "null", 3;
    yaml_mapping_list: "seq.yaml", " {name: child}", "object", 3;
    markdown_explicit_null_list: "seq.md", " null", "null", 4;
    markdown_mapping_list: "seq.md", " {name: child}", "object", 4;
    markdown_number_list: "seq.md", " 5", "number", 4;
    markdown_boolean_list: "seq.md", " true", "boolean", 4;
}

macro_rules! independent_root_cases {
    ($($name:ident: $setting:literal, $body:literal, $args:expr, $message:literal, $line:expr;)*) => {$(
        #[test]
        fn $name() {
            let rows = malformed_root(stringify!($name), "seq.md", "sequence: null\n", $setting, $body, $args);
            let errors: Vec<_> = rows.iter().filter(|row| row["severity"] == "error").collect();
            assert_eq!(errors.len(), 2, "{rows:#?}");
            assert_eq!(errors.iter().filter(|row| row["code"] == "sequence/invalid-type").count(), 1);
            let other = errors.iter().find(|row| row["code"] != "sequence/invalid-type").unwrap();
            assert!(said(other).contains($message), "{rows:#?}");
            if let Some(line) = $line {
                assert_eq!(other["location"]["line"].as_u64(), Some(line), "{rows:#?}");
            }
        }
    )*};
}

independent_root_cases! {
    invalid_list_and_retired_read: "", "{{ outputs }}\n", &[], "outputs", Some(6);
    invalid_list_and_template_setter: "", "", &["template={}"], "a setter supplies values", None;
    invalid_list_and_authored_template: "template: {}\n", "", &[], "declares the document's own inline", Some(5);
    invalid_list_and_authored_state: "$state: {}\n", "", &[], "declares the document's own inline", Some(5);
    invalid_list_and_removed_fail_fast: "fail_fast: false\n", "", &[], "fail_fast", Some(5);
    invalid_list_and_interactive: "interactive: true\n", "", &[], "interactive", Some(5);
}

macro_rules! other_list_cases {
    ($($name:ident: $list:literal, $errors:literal, $unchecked:literal, $blocking_code:expr;)*) => {$(
        #[test]
        fn $name() {
            let rows = malformed_root(stringify!($name), "seq.md", $list, "when: true\n", "Do it.\n", &[]);
            let errors: Vec<_> = rows.iter().filter(|row| row["severity"] == "error").collect();
            assert_eq!(errors.len(), $errors, "{rows:#?}");
            assert!(errors.iter().any(|row| is_misplaced_when(row)), "{rows:#?}");
            for row in errors.iter().filter(|row| row["code"] == "sequence/invalid-type") {
                assert_eq!(row["detail"]["property"], "sequence[0]", "{rows:#?}");
                assert_eq!(row["trail"][0]["frame"], "task", "{rows:#?}");
            }
            let tasks: Vec<_> = rows.iter().filter(|row| row["code"] == "dm.check.not_checked"
                && row["message"].as_str().unwrap().starts_with("not checked: tasks (")).collect();
            assert_eq!(tasks.len(), if $unchecked { 1 } else { 0 }, "{rows:#?}");
            if let Some(code) = $blocking_code {
                let blocker = errors.iter().find(|row| row["code"] == code).unwrap();
                assert!(relates(&tasks[0]["related"][0]["message"], blocker), "{blocker:#}");
            }
        }
    )*};
}

other_list_cases! {
    valid_list_and_misplaced_when: "sequence: [{name: child}]\n", 1, false, None::<&str>;
    empty_list_and_misplaced_when: "sequence: []\n", 1, false, None::<&str>;
    mixed_list_and_misplaced_when: "sequence: [null, {name: child}]\n", 2, false, None::<&str>;
    missing_list_file_and_misplaced_when: "sequence: ./missing.yaml\n", 2, true, Some("sequence/missing-file");
    command_list_and_misplaced_when: "sequence: '$(must-not-run)'\n", 1, true, None::<&str>;
    deferred_list_and_misplaced_when: "sequence: \"{{ has_alias('zz') ? [] : [] }}\"\n", 1, true, None::<&str>;
    undefined_list_and_misplaced_when: "", 2, true, Some("sequence/missing");
}

fn referenced_list_report(name: &str, list: &str, selected_data: bool) -> Value {
    let data = if selected_data {
        "kind: sequence\nsequence: null\nstart: 5\nrows: [{name: inner}]\n"
    } else {
        "kind: sequence\nsequence:\nstart: 5\n"
    };
    let (root, source) = if list.starts_with("sequence: [") {
        ("seq.yaml", format!("kind: sequence\nagent: goose\n{list}"))
    } else {
        ("seq.md", format!("---\nagent: goose\n{list}---\nDo it.\n"))
    };
    let fixture = staged(name, &[
        (root, source),
        ("data.yaml", data.into()),
        ("child.md", "Do it.\n".into()),
    ]);
    let output = command_for(&fixture).args(["sequence", root, "--dry-run", "--json"]).output().unwrap();
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(output.status.code(), Some(if selected_data { 0 } else { 2 }), "{report:#?}");
    assert_eq!(launched(&fixture), 0);
    report
}

fn assert_referenced_list_refusal(report: &Value) {
    let rows = report["diagnostics"].as_array().unwrap();
    let errors: Vec<_> = rows.iter().filter(|row| row["severity"] == "error").collect();
    assert_eq!(errors.len(), 2, "{rows:#?}");
    assert_eq!(errors[0]["code"], LIFECYCLE_INVALID, "{rows:#?}");
    assert_eq!(file_name(errors[0]), "data.yaml", "{rows:#?}");
    assert_eq!(errors[0]["location"]["line"], 3, "{rows:#?}");
    assert_eq!(file_name(errors[1]), "data.yaml", "{rows:#?}");
    assert_eq!(errors[1]["location"]["line"], 2, "{rows:#?}");
    let unchecked = rows.iter().find(|row| row["code"] == "dm.check.not_checked"
        && row["message"].as_str().unwrap().starts_with("not checked: tasks (")).unwrap();
    for coordinate in ["file", "line", "column"] { assert_eq!(unchecked["related"][0]["source"][coordinate], errors[1]["location"][coordinate]); }
    assert!(relates(&unchecked["related"][0]["message"], errors[1]), "{rows:#?}");
}

/// Whether `related` names `row`'s cause: a templated row relates its
/// message's lead paragraph, a legacy one its reason.
fn relates(related: &Value, row: &Value) -> bool {
    related == &row["detail"]["reason"]
        || related.as_str().is_some_and(|cause| !cause.is_empty() && row["message"].as_str().unwrap_or_default().starts_with(cause))
}

#[test]
fn invalid_whole_reference_keeps_its_lifecycle_refusal() {
    let report = referenced_list_report("invalid-whole-reference", "sequence: ./data.yaml\n", false);
    assert_referenced_list_refusal(&report);
}

#[test]
fn invalid_nested_reference_keeps_its_lifecycle_refusal_on_its_task() {
    let report = referenced_list_report(
        "invalid-nested-reference",
        "sequence: [{name: inner, sequence: ./data.yaml}, {name: survivor, prompt: ./child.md}]\n",
        false,
    );
    assert_referenced_list_refusal(&report);
    let rows = report["diagnostics"].as_array().unwrap();
    let error = rows.iter().find(|row| row["code"] == LIFECYCLE_INVALID).unwrap();
    assert_eq!(error["trail"][0]["label"], "inner", "{report:#?}");
}

#[test]
fn a_selected_data_list_has_no_referenced_lifecycle_owner() {
    let report = referenced_list_report("selected-data-list", "sequence: './data.yaml -> rows'\n", true);
    assert_eq!(report["summary"]["errors"], 0, "{report:#?}");
    assert_eq!(report["summary"]["warnings"], 0, "{report:#?}");
}

/// Runs `command` on `file` dry and for real, each in its own copy of
/// `files`, and checks both against `expected`; the dry run's rows.
fn run(name: &str, command: &str, file: &str, files: &[(&str, String)], expected: &Expected) -> Vec<Value> {
    let dry = staged(&format!("{name}-dry"), files);
    let output = command_for(&dry).args([command, file, "--dry-run", "--json"]).output().unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    let envelope: Value = serde_json::from_str(&stdout).unwrap_or_else(|error| panic!("{error}: {stdout}"));
    assert_eq!(launched(&dry), 0, "a dry run launched a provider");
    let rows = envelope["diagnostics"].as_array().cloned().unwrap_or_default();
    let errors: Vec<(String, String, Option<u64>)> = rows
        .iter()
        .filter(|row| row["severity"] == "error")
        .map(|row| (row["code"].as_str().unwrap_or_default().to_string(), file_name(row), row["location"]["line"].as_u64()))
        .collect();
    let wanted: Vec<(String, String, Option<u64>)> =
        expected.errors.iter().map(|(code, file, line)| ((*code).to_string(), (*file).to_string(), *line)).collect();
    assert_eq!(errors, wanted, "{rows:#?}");
    let code = if expected.errors.is_empty() { 0 } else { 2 };
    assert_eq!(output.status.code(), Some(code), "{rows:#?}");
    if let Some(check) = expected.unchecked {
        assert!(
            rows.iter().any(|row| row["code"] == "dm.check.not_checked"
                && row["message"].as_str().is_some_and(|message| message.contains(check))),
            "a `{check}` not checked row: {rows:#?}"
        );
    }

    let real = staged(&format!("{name}-real"), files);
    let output = command_for(&real).args([command, file]).output().unwrap();
    let stderr = strip_ansi(&String::from_utf8_lossy(&output.stderr));
    assert_eq!((output.status.code(), launched(&real)), (Some(expected.real.0), expected.real.1), "{stderr}");
    rows
}

macro_rules! cases {
    ($($name:ident: $command:expr, $file:expr, $files:expr, $expected:expr;)*) => {$(
        #[test]
        fn $name() {
            run(concat!("root-independent-", stringify!($name)), $command, $file, &$files, &$expected);
        }
    )*};
}

const NOTES: (&str, &str) = ("gen/notes.md", "Notes.\n");

/// A YAML sequence calling a Markdown prompt with its own composition inputs.
fn explicit(frontmatter: &str, body: &str, extra: &[(&'static str, &str)]) -> Vec<(&'static str, String)> {
    let mut files = vec![
        ("seq.yaml", "kind: sequence\nagent: goose\nsequence:\n  - name: child\n    prompt: child.md\n".to_string()),
        ("child.md", format!("---\n{frontmatter}---\n\n{body}")),
    ];
    files.extend(extra.iter().map(|(path, text)| (*path, (*text).to_string())));
    files
}

const BOTH: &str = "Root:\n\n::file gen/notes.md\n\n{{ 10 / divisor }}\n";

// R7-F1.1: both failures in the Markdown prompt a YAML task composes.
cases! {
    body_both: "sequence", "seq.yaml", explicit("divisor: 0\n", BOTH, &[]),
        refused(&[(MISSING, "child.md", Some(7)), (EVALUATION, "child.md", Some(9))]);
    body_include_alone: "sequence", "seq.yaml", explicit("divisor: 2\n", BOTH, &[]), refused(&[(MISSING, "child.md", Some(7))]);
    body_divisor_alone: "sequence", "seq.yaml", explicit("divisor: 0\n", BOTH, &[NOTES]), refused(&[(EVALUATION, "child.md", Some(9))]);
    body_fixed: "sequence", "seq.yaml", explicit("divisor: 2\n", BOTH, &[NOTES]), launches(1);
}

const INLINE: &str = "prompt: \"Read:\\n\\n::file gen/notes.md\\n\\n{{ 10 / divisor }}\\n\"\n";

// R7-F1.2: both failures in the task document's inline `prompt:`.
cases! {
    inline_both: "sequence", "seq.yaml", explicit(&format!("divisor: 0\n{INLINE}"), "", &[]),
        refused(&[(EVALUATION, "child.md", Some(3)), (MISSING, "child.md", None)]);
    inline_include_alone: "sequence", "seq.yaml", explicit(&format!("divisor: 2\n{INLINE}"), "", &[]),
        refused(&[(MISSING, "child.md", None)]);
    inline_divisor_alone: "sequence", "seq.yaml", explicit(&format!("divisor: 0\n{INLINE}"), "", &[NOTES]),
        refused(&[(EVALUATION, "child.md", Some(3))]);
    inline_fixed: "sequence", "seq.yaml", explicit(&format!("divisor: 2\n{INLINE}"), "", &[NOTES]), Expected { errors: &[], unchecked: None, real: (1, 1) };
}

/// Two state rows, each position dividing by its own value in the common action.
fn two_steps(first: u32, second: u32) -> Vec<(&'static str, String)> {
    vec![
        (
            "seq.md",
            format!(
                "---\nagent: goose\nfirst: {first}\nsecond: {second}\nsequence:\n  - name: one\n  \
                 - name: two\n---\n\n{{{{ seq.index == 1 ? 10 / first : 1 }}}}\n\n\
                 {{{{ seq.index == 2 ? 10 / second : 1 }}}}\n"
            ),
        ),
    ]
}

/// The step named by the probe row of `rows` at `line`.
fn step_at(rows: &[Value], line: u64) -> (&str, &str) {
    let row = rows
        .iter()
        .find(|row| row["severity"] == "error" && row["location"]["line"].as_u64() == Some(line))
        .unwrap_or_else(|| panic!("an error at line {line}: {rows:#?}"));
    let task = &row["trail"][0];
    (task["label"].as_str().unwrap(), task["property"].as_str().unwrap())
}

// R7-F1.3: each position's own failure is its own row, naming its step.
#[test]
fn both_positions_fail() {
    let rows = run(
        "root-independent-positions-both",
        "sequence",
        "seq.md",
        &two_steps(0, 0),
        &refused(&[(EVALUATION, "seq.md", Some(10)), (EVALUATION, "seq.md", Some(12))]),
    );
    assert_eq!(step_at(&rows, 10), ("one", "sequence[0]"), "{rows:#?}");
    assert_eq!(step_at(&rows, 12), ("two", "sequence[1]"), "{rows:#?}");
}

cases! {
    first_position_fails: "sequence", "seq.md", two_steps(0, 2), refused(&[(EVALUATION, "seq.md", Some(10))]);
    second_position_fails: "sequence", "seq.md", two_steps(2, 0), refused(&[(EVALUATION, "seq.md", Some(12))]);
    no_position_fails: "sequence", "seq.md", two_steps(2, 2), launches(2);
    // A cause every position meets alike is one row.
    every_position_alike: "sequence", "seq.md", {
        let mut files = two_steps(2, 2);
        files[0].1 = files[0].1.replace("{{ seq.index == 1 ? 10 / first : 1 }}", "{{ 10 / (first - 2) }}");
        files
    }, refused(&[(EVALUATION, "seq.md", Some(10))]);
}

/// A YAML root expression and the task prompt's body probe independent inputs.
fn failed_owner(divisor: u32, child_body: &str) -> Vec<(&'static str, String)> {
    vec![
        (
            "seq.yaml",
            format!(
                "kind: sequence\nagent: goose\ndivisor: {divisor}\nprobe: \"Value: {{{{ 10 / divisor }}}}\"\nsequence:\n  - name: child\n    \
                 prompt: child.md\n"
            ),
        ),
        ("child.md", format!("Child.\n\n{child_body}")),
    ]
}

// R7-F1.S1: a task prompt's missing inclusion is walked before the root's
// verdict, which a real run's pre-flight stops at first.
cases! {
    owner_and_task_include: "sequence", "seq.yaml", failed_owner(0, "::file gen/other.md\n"),
        refused(&[(EVALUATION, "seq.yaml", None), (MISSING, "child.md", Some(3))]);
    owner_alone: "sequence", "seq.yaml", failed_owner(0, ""), refused(&[(EVALUATION, "seq.yaml", None)]);
    task_include_alone: "sequence", "seq.yaml", failed_owner(2, "::file gen/other.md\n"), refused(&[(MISSING, "child.md", Some(3))]);
    owner_fixed: "sequence", "seq.yaml", failed_owner(2, ""), launches(1);
}

/// A root whose one step composes its own inline `prompt:`.
fn inline_body_step(divisor: u32, extra: &[(&'static str, &str)]) -> Vec<(&'static str, String)> {
    let mut files = vec![("seq.md", format!("---\nagent: goose\ndivisor: {divisor}\n{INLINE}sequence:\n  - name: body\n---\n"))];
    files.extend(extra.iter().map(|(path, text)| (*path, (*text).to_string())));
    files
}

// R7-F1.S2: a root body step composing a root whose verdict failed still
// has its inclusions walked; its preview is not checked.
cases! {
    body_step_owner_both: "sequence", "seq.md", inline_body_step(0, &[]),
        refused_unchecked(&[(EVALUATION, "seq.md", Some(4)), (MISSING, "seq.md", None)], "preview (seq.md failed its own checks)");
    body_step_include_alone: "sequence", "seq.md", inline_body_step(2, &[]), refused(&[(MISSING, "seq.md", None)]);
    body_step_owner_alone: "sequence", "seq.md", inline_body_step(0, &[NOTES]), refused(&[(EVALUATION, "seq.md", Some(4))]);
    // An inline composition of the document asks the agent to write its
    // body, which the fake provider does not: the step launches, then fails.
    body_step_owner_fixed: "sequence", "seq.md", inline_body_step(2, &[NOTES]), Expected { errors: &[], unchecked: None, real: (1, 1) };
}

/// A document whose `::file` target reads a shell probe, a shape approval
/// discovery cannot approve, beside a division by zero; `shaped` keeps the
/// probe, else the target is literal.
fn shaped_body(shaped: bool, divisor: u32) -> (String, String) {
    let topic = if shaped { "\"{{ has_alias('zz') }}\"" } else { "zz" };
    (format!("divisor: {divisor}\ntopic: {topic}\n"), "::file ./{{ topic }}.md\n\n{{ 10 / divisor }}\n".to_string())
}

fn shaped_compose(shaped: bool, divisor: u32) -> Vec<(&'static str, String)> {
    let (frontmatter, body) = shaped_body(shaped, divisor);
    vec![("doc.md", format!("---\nagent: goose\n{frontmatter}---\n\n{body}"))]
}

fn shaped_sequence(shaped: bool, divisor: u32, step: &str) -> Vec<(&'static str, String)> {
    let (frontmatter, body) = shaped_body(shaped, divisor);
    vec![("seq.md", format!("---\nagent: goose\n{frontmatter}sequence:\n{step}---\n\n{body}"))]
}

const BODY_STEP: &str = "  - name: body\n";
fn shaped_prompt_task(shaped: bool, divisor: u32) -> Vec<(&'static str, String)> {
    let (frontmatter, body) = shaped_body(shaped, divisor);
    explicit(&frontmatter, &body, &[])
}

// R7-F1.S3: approval discovery judges the shape, not what the composition
// evaluates: `compose`, a root body step, and an explicit step's position
// report both.
cases! {
    compose_shape_both: "compose", "doc.md", shaped_compose(true, 0), refused(&[(SHAPE, "doc.md", None), (EVALUATION, "doc.md", Some(9))]);
    compose_shape_alone: "compose", "doc.md", shaped_compose(true, 2), refused(&[(SHAPE, "doc.md", None)]);
    compose_divisor_alone: "compose", "doc.md", shaped_compose(false, 0), refused(&[(EVALUATION, "doc.md", Some(9))]);
    compose_fixed: "compose", "doc.md", shaped_compose(false, 2), launches(1);
    body_step_shape_both: "sequence", "seq.md", shaped_sequence(true, 0, BODY_STEP),
        refused(&[(SHAPE, "seq.md", None), (EVALUATION, "seq.md", Some(11))]);
    body_step_shape_alone: "sequence", "seq.md", shaped_sequence(true, 2, BODY_STEP), refused(&[(SHAPE, "seq.md", None)]);
    body_step_divisor_alone: "sequence", "seq.md", shaped_sequence(false, 0, BODY_STEP), refused(&[(EVALUATION, "seq.md", Some(11))]);
    body_step_fixed: "sequence", "seq.md", shaped_sequence(false, 2, BODY_STEP), launches(1);
    explicit_shape_both: "sequence", "seq.yaml", shaped_prompt_task(true, 0),
        refused(&[(SHAPE, "child.md", None), (EVALUATION, "child.md", Some(8))]);
    explicit_shape_alone: "sequence", "seq.yaml", shaped_prompt_task(true, 2), refused(&[(SHAPE, "child.md", None)]);
    explicit_divisor_alone: "sequence", "seq.yaml", shaped_prompt_task(false, 0), refused(&[(EVALUATION, "child.md", Some(8))]);
    explicit_fixed: "sequence", "seq.yaml", shaped_prompt_task(false, 2), launches(1);
}

const LIFECYCLE_INVALID: &str = "lifecycle/invalid-type";
const RETIRED_READ: &str = "lifecycle/removed";
const PARAMETER_TYPE: &str = "parameters/invalid-type";
const SCHEMA_INVALID: &str = "parameters/invalid-value";

macro_rules! authored_identity_cases {
    ($($name:ident: $list:literal, $settings:literal, $body:literal, $expected:expr;)*) => {$(
        #[test]
        fn $name() {
            let files = [
                ("seq.md", concat!("---\nkind: sequence\nagent: goose\n", $settings, "sequence: ", $list, "\n---\n", $body).into()),
                ("child.md", "Do it.\n".into()),
            ];
            run(stringify!($name), "sequence", "seq.md", &files, &$expected);
        }
    )*};
}

authored_identity_cases! {
    authored_identity_body_at_one_probe: "[{name: a}]", "", "{{ outputs }}\n",
        refused(&[(RETIRED_READ, "seq.md", Some(6))]);
    authored_identity_body_at_two_probes: "[{name: a}, {name: b}]", "", "Text {{ (outputs) }}\n",
        refused(&[(RETIRED_READ, "seq.md", Some(6))]);
    authored_identity_body_step: "[{name: a}, {name: b}]", "", "{{ outputs }}\n",
        refused(&[(RETIRED_READ, "seq.md", Some(6))]);
    authored_identity_frontmatter_at_probe: "[{name: a}]", "value: '{{ outputs }}'\n", "Do it.\n",
        refused(&[(RETIRED_READ, "seq.md", Some(4))]);
    authored_identity_frontmatter_at_body_step: "[{name: a}]", "value: '{{ outputs }}'\n", "Do it.\n",
        refused(&[(RETIRED_READ, "seq.md", Some(4))]);
    authored_identity_start_argument_at_body_step: "[{name: a}]", "start: [{stdout: '{{ outputs }}'}]\n", "Do it.\n",
        refused(&[(RETIRED_READ, "seq.md", Some(4))]);
    authored_identity_two_static_reads: "[{name: a}]", "", "{{ outputs }}\n{{ outputs }}\n",
        refused(&[(RETIRED_READ, "seq.md", Some(6)), (RETIRED_READ, "seq.md", Some(7))]);
    authored_identity_replacement_control: "[{name: a}]", "", "Outputs {{ seq.outputs }}\n",
        launches(1);
    authored_identity_stack_at_explicit_step: "[{name: a}]", "start: 5\n", "Do it.\n",
        refused(&[(LIFECYCLE_INVALID, "seq.md", Some(4))]);
    authored_identity_stack_at_body_step: "[{name: a}]", "start: 5\n", "Do it.\n",
        refused(&[(LIFECYCLE_INVALID, "seq.md", Some(4))]);
    authored_identity_owner_and_duration_fallback: "[{name: a}]", "step_timeout_warn: true\ntimeout_warn: banana\n", "Do it.\n",
        refused(&[(PARAMETER_TYPE, "seq.md", Some(4)), ("parameters/invalid-value", "seq.md", Some(5))]);
}

#[test]
fn authored_identity_mixed_nested_shape_and_schema() {
    let files = [
        ("seq.yaml", "kind: sequence\nagent: goose\nsequence: [{name: nested, sequence: ./nested.yaml}]\n".into()),
        ("nested.yaml", "kind: sequence\nsequence: null\nstart: 5\nmode: true\n".into()),
    ];
    let rows = run(
        "authored-identity-mixed-nested",
        "sequence",
        "seq.yaml",
        &files,
        &refused(&[
            (LIFECYCLE_INVALID, "nested.yaml", Some(3)),
            ("sequence/invalid-type", "nested.yaml", Some(2)),
            (SCHEMA_INVALID, "nested.yaml", Some(4)),
        ]),
    );
    let row = rows.iter().find(|row| row["code"] == SCHEMA_INVALID).unwrap();
    assert_eq!(row["detail"]["reason"], "constraint_violation", "{row:#}");
    let schema = row["message"].as_str().unwrap();
    assert!(schema.contains("/mode") && !schema.contains("/sequence") && !schema.contains("/start"), "{schema}");
}

#[test]
fn authored_identity_root_grammar_survives_an_independent_guard() {
    let rows = malformed_root(
        "independent-root-grammar", "seq.yaml", "sequence: null\n",
        "when: true\ntemplate: {}\n$state: {}\nloop: 5\n", "", &[],
    );
    let errors: Vec<_> = rows.iter().filter(|row| row["severity"] == "error").collect();
    assert_eq!(errors.len(), 5, "{rows:#?}");
    assert_eq!(errors[0]["location"]["line"], 4, "{rows:#?}");
    assert_eq!(errors[0]["code"], "lifecycle/not-allowed", "{rows:#?}");
    assert_eq!(errors[0]["detail"]["reason"], "misplaced_when", "{rows:#?}");
    for (key, line) in [("template", 5), ("$state", 6)] {
        assert!(errors.iter().any(|row| row["location"]["line"] == line && row["detail"]["property"] == key
            && row["detail"]["description"].as_str().is_some_and(|text| text.contains(&format!("`{key}` declares the document's own inline")))), "{rows:#?}");
    }
    assert_eq!(errors[3]["location"]["line"], 7, "{rows:#?}");
    assert_eq!(errors[3]["detail"]["reason"], "loop_invalid", "{rows:#?}");
    assert_eq!(errors[4]["code"], "sequence/invalid-type");
    assert_eq!(errors[4]["location"]["line"], 3);
}

#[test]
fn authored_identity_two_nested_occurrences_keep_their_own_body_error() {
    let files = [
        ("seq.yaml", "kind: sequence\nagent: goose\nsequence: [{name: first, sequence: ./nested.md}, {name: second, sequence: ./nested.md}]\n".into()),
        ("nested.md", "---\nkind: sequence\nagent: goose\nsequence: [{name: body}]\n---\n{{ outputs }}\n".into()),
    ];
    let rows = run(
        "authored-identity-two-nested", "sequence", "seq.yaml", &files,
        &refused(&[(RETIRED_READ, "nested.md", Some(6)), (RETIRED_READ, "nested.md", Some(6))]),
    );
    let owners: Vec<_> = rows.iter().filter(|row| row["code"] == RETIRED_READ)
        .map(|row| row["trail"][0]["label"].as_str().unwrap()).collect();
    assert_eq!(owners, ["first", "second"]);
}

#[test]
fn authored_identity_nested_valid_list_reports_one_stack_error() {
    let files = [
        ("seq.yaml", "kind: sequence\nagent: goose\nsequence: [{name: nested, sequence: ./nested.md}]\n".into()),
        ("nested.md", "---\nkind: sequence\nsequence: [{name: body}]\nstart: 5\n---\nDo it.\n".into()),
    ];
    run("authored-identity-nested-stack", "sequence", "seq.yaml", &files,
        &refused(&[(LIFECYCLE_INVALID, "nested.md", Some(4))]));
}

#[test]
fn authored_identity_root_grammar_and_two_distinct_body_columns() {
    let files = [
        ("seq.md", "---\nagent: goose\nsequence: [{name: body}]\n---\n{{ outputs }} / {{ outputs }}\n".into()),
    ];
    let rows = run(
        "authored-identity-two-columns", "sequence", "seq.md", &files,
        &refused(&[(RETIRED_READ, "seq.md", Some(5)), (RETIRED_READ, "seq.md", Some(5))]),
    );
    let columns: Vec<_> = rows.iter().filter(|row| row["code"] == RETIRED_READ)
        .map(|row| row["location"]["column"].as_u64().unwrap()).collect();
    assert_eq!(columns, [1, 17]);
}

#[test]
fn authored_identity_retired_read_in_another_file_is_independent() {
    let files = [
        ("seq.md", "---\nagent: goose\nsequence: [{name: a}]\n---\n::file ./include.md\n{{ false ? outputs : 'safe' }}\n".into()),
        ("child.md", "Do it.\n".into()),
        ("include.md", "{{ outputs }}\n".into()),
    ];
    run(
        "authored-identity-included-read", "sequence", "seq.md", &files,
        &refused(&[(RETIRED_READ, "seq.md", Some(6)), (RETIRED_READ, "include.md", Some(1))]),
    );
}

macro_rules! non_owner_duration_controls {
    ($($test:ident: $command:literal, $filename:literal, [$($file:literal => $content:literal),+];)*) => {$(
        #[test]
        fn $test() {
            let files = [$(($file, $content.into())),+];
            run(stringify!($test), $command, $filename, &files,
                &refused(&[(PARAMETER_TYPE, "doc.md", Some(3))]));
        }
    )*}
}

non_owner_duration_controls! {
    authored_identity_direct_duration_type: "compose", "doc.md",
        ["doc.md" => "---\nagent: goose\nstep_timeout_warn: true\n---\nDo it.\n"];
    authored_identity_inline_duration_type: "inline-compose", "doc.md",
        ["doc.md" => "---\nagent: goose\nstep_timeout_warn: true\nprompt: Do it.\n---\n"];
    authored_identity_referenced_duration_type: "sequence", "seq.yaml",
        ["seq.yaml" => "kind: sequence\nagent: goose\nsequence: [{name: a, prompt: ./doc.md}]\n",
        "doc.md" => "---\nagent: goose\nstep_timeout_warn: true\n---\nDo it.\n"];
}

#[test]
fn authored_identity_yaml_root_reports_one_stack_error() {
    let files = [
        ("seq.yaml", "kind: sequence\nagent: goose\nsequence: [{name: a, prompt: ./child.md}]\nstart: 5\n".into()),
        ("child.md", "Do it.\n".into()),
    ];
    run("authored-identity-yaml-stack", "sequence", "seq.yaml", &files,
        &refused(&[(LIFECYCLE_INVALID, "seq.yaml", Some(4))]));
}

#[test]
fn authored_identity_invalid_root_events_are_independent() {
    let files = [(
        "seq.yaml",
        "kind: sequence\nsequence: null\nstart: 5\nfailure: 6\n".into(),
    )];
    run(
        "independent-root-events", "sequence", "seq.yaml", &files,
        &refused(&[
            (LIFECYCLE_INVALID, "seq.yaml", Some(3)),
            (LIFECYCLE_INVALID, "seq.yaml", Some(4)),
            ("sequence/invalid-type", "seq.yaml", Some(2)),
        ]),
    );
}

#[test]
fn authored_identity_a_valid_root_event_keeps_its_authored_read_after_another_fails() {
    let files = [(
        "seq.yaml",
        "kind: sequence\nsequence: null\nstart: 5\nfinalize:\n  - when: outputs\n    then: [{stdout: Done}]\n".into(),
    )];
    run(
        "independent-root-event-read", "sequence", "seq.yaml", &files,
        &refused(&[
            (LIFECYCLE_INVALID, "seq.yaml", Some(3)),
            (RETIRED_READ, "seq.yaml", Some(5)),
            ("sequence/invalid-type", "seq.yaml", Some(2)),
        ]),
    );
}

/// Run a passive sequence check with a compiled provider sentinel.
fn sequence_report(name: &str, root: &str, files: &[(&str, String)]) -> (Option<i32>, Value) {
    let fixture = staged(name, files);
    let output = command_for(&fixture).args(["sequence", root, "--dry-run", "--json"]).output().unwrap();
    let report = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(launched(&fixture), 0);
    assert!(!fixture.cwd().join("command-ran").exists());
    (output.status.code(), report)
}

#[test]
fn schema_aggregate_events_publish_every_root_owner_problem() {
    let template = "kind: sequence\nagent: goose\n$schema: {count: 'number(required)', limit: 'number(min(1); required)'}\ncount: COUNT\nlimit: LIMIT\nsequence:\n  - name: ready\n    shell: echo ready\n";
    let clean = template.replace("COUNT", "2").replace("LIMIT", "1");
    let (status, control) = sequence_report("aggregate-schema-valid", "seq.yaml", &[("seq.yaml", clean)]);
    assert_eq!(status, Some(0), "{control}");

    let invalid = template.replace("COUNT", "abc").replace("LIMIT", "0");
    let (status, report) = sequence_report("aggregate-schema-invalid", "seq.yaml", &[("seq.yaml", invalid)]);
    assert_eq!(status, Some(2), "{report}");
    let findings = report["diagnostics"].as_array().unwrap();
    let schema: Vec<_> = findings.iter().filter(|row| {
        matches!(row["code"].as_str(), Some("parameters/invalid-type" | "parameters/invalid-value"))
    }).collect();
    assert_eq!(schema.len(), 1, "{report}");
    assert_eq!(schema[0]["code"], "parameters/invalid-type");
    assert_eq!(schema[0]["detail"]["property"], "/count");
    let problems = schema[0]["detail"]["validation_problems"].as_array().expect("ordered validation summaries");
    assert_eq!(problems.len(), 2);
    assert_eq!(problems[0]["property"], "/count");
    assert_eq!(problems[0]["location"]["line"], 4);
    assert_eq!(problems[1]["code"], "parameters/invalid-value");
    assert_eq!(problems[1]["property"], "/limit");
    assert_eq!(problems[1]["schema_path"], "/properties/limit/minimum");
    assert_eq!(problems[1]["minimum"], 1);
    assert_eq!(problems[1]["location"]["line"], 5);
}

struct InvocationInclusion {
    file: &'static str,
    list: &'static str,
    settings: &'static str,
    body: &'static str,
    extra: &'static [(&'static str, &'static str)],
    list_error: Option<&'static str>,
    unchecked: bool,
    line: Option<u64>,
    body_task: Option<&'static str>,
}

fn invocation_inclusion(name: &str, case: InvocationInclusion, target_present: bool) {
    let InvocationInclusion { file, list, settings, body, extra, list_error, unchecked, line, body_task } = case;
    let data = format!("kind: sequence\nagent: goose\n{list}{settings}");
    let text = if file.ends_with(".md") { format!("---\n{data}---\n{body}") } else { data };
    let mut files = vec![(file, text), ("child.md", "Do it.\n".into())];
    files.extend(extra.iter().map(|(file, text)| (*file, (*text).to_string())));
    if target_present {
        files.push(("included.md", "Included content.\n".into()));
    }
    let (exit, report) = sequence_report(name, file, &files);
    let rows = report["diagnostics"].as_array().unwrap();
    let errors: Vec<_> = rows.iter().filter(|row| row["severity"] == "error").collect();
    let inclusions: Vec<_> = errors.iter().copied().filter(|row| {
        row["detail"]["reference"].as_str().is_some_and(|reference| reference.contains("included.md"))
    }).collect();
    let expected_inclusions = usize::from(!target_present);
    assert_eq!(inclusions.len(), expected_inclusions, "{report:#}");
    for row in inclusions {
        assert_eq!(file_name(row), file, "{report:#}");
        assert_eq!(row["trail"][0]["label"].as_str(), body_task, "{report:#}");
        assert_eq!(row["location"]["line"].as_u64(), line, "{report:#}");
    }
    assert_eq!(errors.len(), expected_inclusions + usize::from(list_error.is_some()), "{report:#}");
    assert_eq!(exit, Some(if errors.is_empty() { 0 } else { 2 }), "{report:#}");
    let tasks: Vec<_> = rows.iter().filter(|row| row["code"] == "dm.check.not_checked"
        && row["message"].as_str().unwrap().starts_with("not checked: tasks (")).collect();
    assert_eq!(tasks.len(), usize::from(unchecked), "{report:#}");
    if let Some(code) = list_error {
        let error = errors.iter().find(|row| row["code"] == code).unwrap_or_else(|| panic!("{report:#}"));
        if code == "frontmatter/malformed" {
            assert_eq!(file_name(error), "broken.yaml", "{report:#}");
            assert_eq!(error["location"]["line"], 1, "{report:#}");
            assert_eq!(error["detail"]["reason"], "source_yaml_syntax", "{report:#}");
        }
        if let Some(task) = tasks.first() {
            for coordinate in ["file", "line", "column"] { assert_eq!(task["related"][0]["source"][coordinate], error["location"][coordinate], "{report:#}"); }
            // A templated cause relates its message's lead paragraph; a
            // legacy one relates its reason.
            let cause = task["related"][0]["message"].as_str().unwrap();
            if code == "frontmatter/malformed" || code.starts_with("sequence/") {
                assert!(!cause.is_empty() && error["message"].as_str().unwrap().starts_with(cause), "{report:#}");
            } else {
                assert_eq!(task["related"][0]["message"], error["detail"]["reason"], "{report:#}");
            }
        }
    }
}

const NULL_LIST: &str = "sequence:\n";
const LIST_SHAPE: &str = "sequence/invalid-type";
const FILE_INCLUSION: &str = "::file ./included.md\n";

// Separate nextest cases keep the missing-file probe and the positive control
// independently timed and verify that changing the target changes only its own row.
macro_rules! invocation_inclusion_cases {
    ($($name:ident: $file:literal, $list:expr, $settings:literal, $body:expr, $extra:expr, $error:expr, $unchecked:literal, $line:expr, $body_task:expr;)*) => {$(
        mod $name {
            use super::*;

            const CASE: InvocationInclusion = InvocationInclusion {
                file: $file, list: $list, settings: $settings, body: $body,
                extra: $extra, list_error: $error, unchecked: $unchecked, line: $line, body_task: $body_task,
            };

            #[test]
            fn missing_target() {
                invocation_inclusion(concat!(stringify!($name), "-missing"), CASE, false);
            }

            #[test]
            fn existing_target() {
                invocation_inclusion(concat!(stringify!($name), "-existing"), CASE, true);
            }
        }
    )*};
}

invocation_inclusion_cases! {
    unread_file: "seq.md", NULL_LIST, "", FILE_INCLUSION, &[], Some(LIST_SHAPE), true, Some(6), None;
    unread_code: "seq.md", NULL_LIST, "", "::code ./included.md\n", &[], Some(LIST_SHAPE), true, Some(6), None;
    unread_toc: "seq.md", NULL_LIST, "", "::toc-linking ./included.md\n", &[], Some(LIST_SHAPE), true, Some(6), None;
    unread_prologue: "seq.md", NULL_LIST, "prologue: ./included.md\n", "Body.\n", &[], Some(LIST_SHAPE), true, Some(5), None;
    unread_epilogue: "seq.md", NULL_LIST, "epilogue: ./included.md\n", "Body.\n", &[], Some(LIST_SHAPE), true, Some(5), None;
    unread_inline_prompt: "seq.md", NULL_LIST, "prompt: |\n  ::file ./included.md\n", "", &[], Some(LIST_SHAPE), true, None, None;
    unread_yaml_section: "seq.yaml", NULL_LIST, "prologue: ./included.md\n", "", &[], Some(LIST_SHAPE), true, None, None;
    absent_list: "seq.md", "", "", FILE_INCLUSION, &[], Some("sequence/missing"), true, Some(5), None;
    missing_list: "seq.md", "sequence: ./absent.yaml\n", "", FILE_INCLUSION, &[], Some("sequence/missing-file"), true, Some(6), None;
    parse_refused_list: "seq.md", "sequence: ./broken.yaml\n", "", FILE_INCLUSION, &[("broken.yaml", "[unfinished")], Some("frontmatter/malformed"), true, Some(6), None;
    skipped_command_list: "seq.md", "sequence: '$(echo ran > command-ran)'\n", "", FILE_INCLUSION, &[], None, true, Some(6), None;
    deferred_expression_list: "seq.md", "sequence: \"{{ has_alias('zz') ? [] : [] }}\"\n", "", FILE_INCLUSION, &[], None, true, Some(6), None;
    readable_whole_list: "seq.md", "sequence: ./data.yaml\n", "", FILE_INCLUSION, &[("data.yaml", "kind: sequence\nsequence: [{name: child, prompt: ./child.md}]\n")], None, false, Some(6), None;
    readable_selected_list: "seq.md", "sequence: './data.yaml -> rows'\n", "", FILE_INCLUSION, &[("data.yaml", "sequence: null\nmode: true\nrows: [{name: child}]\n")], None, false, Some(6), Some("child");
}

#[test]
fn unavailable_list_keeps_its_own_independent_schema_problem() {
    let files = [("seq.md", "---\nkind: sequence\nsequence: null\nmode: true\n---\n".into())];
    assert_unavailable_owner("unavailable-root-schema", &files, "seq.md", "seq.md", None);
}

#[test]
fn readable_list_keeps_its_owners_schema_problem_beside_a_misplaced_guard() {
    let files = [("seq.md", "---\nkind: sequence\nsequence: []\nmode: true\nwhen: true\n---\nUnused body.\n".into())];
    let (exit, report) = sequence_report("readable-owner-guard-schema", "seq.md", &files);
    let rows = report["diagnostics"].as_array().unwrap();
    let errors: Vec<_> = rows.iter().filter(|row| row["severity"] == "error").collect();
    assert_eq!(exit, Some(2), "{report:#}");
    assert_eq!(errors.len(), 2, "{report:#}");
    for line in [4, 5] {
        let count = errors.iter().filter(|row| file_name(row) == "seq.md" && row["location"]["line"] == line).count();
        assert_eq!(count, 1, "{report:#}");
    }
}

#[test]
fn unavailable_whole_list_keeps_the_referenced_owners_schema_problem() {
    let files = [
        ("seq.md", "---\nkind: sequence\nsequence: ./list.md\n---\n".into()),
        ("list.md", "---\nkind: sequence\nsequence: null\nmode: true\n---\n".into()),
    ];
    assert_unavailable_owner("unavailable-whole-owner-schema", &files, "seq.md", "list.md", None);
}

#[test]
fn unavailable_nested_list_keeps_the_owners_schema_problem_at_its_task() {
    let files = [
        ("seq.yaml", "kind: sequence\nsequence: [{name: nested, sequence: ./list.yaml}]\n".into()),
        ("list.yaml", "kind: sequence\nsequence: null\nmode: true\n".into()),
    ];
    assert_unavailable_owner("unavailable-nested-owner-schema", &files, "seq.yaml", "list.yaml", Some("nested"));
}

#[test]
fn unavailable_referenced_list_keeps_schema_beside_the_removed_read_and_misplaced_guard() {
    let files = [
        ("seq.md", "---\nsequence: ./list.md\n---\n".into()),
        ("list.md", "---\nkind: sequence\nsequence: null\nmode: true\nwhen: true\nold: '{{ outputs }}'\n---\n".into()),
    ];
    let (exit, report) = sequence_report("unavailable-whole-owner-grammar-read-schema", "seq.md", &files);
    let rows = report["diagnostics"].as_array().unwrap();
    let errors: Vec<_> = rows.iter().filter(|row| row["severity"] == "error").collect();
    assert_eq!(exit, Some(2), "{report:#}");
    assert_eq!(errors.len(), 4, "{report:#}");
    for line in [3, 4, 5, 6] {
        let count = errors.iter().filter(|row| file_name(row) == "list.md" && row["location"]["line"] == line).count();
        assert_eq!(count, 1, "{report:#}");
    }
}

#[test]
fn unavailable_list_leaves_the_invocation_walk_unchecked_under_invalid_policy() {
    let fixture = staged("unavailable-list-invalid-policy", &[
        ("seq.md", format!("---\nsequence: null\n---\n{FILE_INCLUSION}")),
    ]);
    fs::write(fixture.home().join(".darkmatter.yaml"), "permissions:\n  network: aswk\n").unwrap();
    let output = command_for(&fixture).args(["sequence", "seq.md", "--dry-run", "--json"]).output().unwrap();
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    let rows = report["diagnostics"].as_array().unwrap();
    assert_eq!(output.status.code(), Some(2), "{report:#}");
    assert_eq!(launched(&fixture), 0);
    let config = rows.iter().find(|row| row["code"] == "config/invalid-value").unwrap();
    assert_eq!(file_name(config), ".darkmatter.yaml", "{report:#}");
    let unchecked = rows.iter().find(|row| row["code"] == "dm.check.not_checked"
        && row["message"].as_str().unwrap().starts_with("not checked: transclusion (")).unwrap();
    for coordinate in ["file", "line", "column"] { assert_eq!(unchecked["related"][0]["source"][coordinate], config["location"][coordinate], "{report:#}"); }
    assert_eq!(rows.iter().filter(|row| row["severity"] == "error").count(), 2, "{report:#}");
    assert!(rows.iter().all(|row| row["code"] != MISSING), "{report:#}");
}

fn assert_unavailable_owner(name: &str, files: &[(&str, String)], root: &str, owner: &str, task: Option<&str>) {
    let (exit, report) = sequence_report(name, root, files);
    let rows = report["diagnostics"].as_array().unwrap();
    let errors: Vec<_> = rows.iter().filter(|row| row["severity"] == "error").collect();
    assert_eq!(exit, Some(2), "{report:#}");
    assert_eq!(errors.len(), 2, "{report:#}");
    let first_line = if owner.ends_with(".md") { 3 } else { 2 };
    for (code, line) in [(LIST_SHAPE, first_line), (SCHEMA_INVALID, first_line + 1)] {
        let row = errors.iter().find(|row| row["code"] == code).unwrap_or_else(|| panic!("{report:#}"));
        assert_eq!(file_name(row), owner, "{report:#}");
        assert_eq!(row["location"]["line"], line, "{report:#}");
        assert_eq!(row["trail"][0]["label"].as_str(), task, "{report:#}");
        if code == SCHEMA_INVALID {
            let message = said(row);
            assert!(message.contains("/mode") && !message.contains("/sequence"), "{report:#}");
        }
    }
}

mod mixed_owner {
    use super::*;

    struct Site {
        file: &'static str,
        line: Option<u64>,
        task: Option<&'static str>,
    }

    fn check(
        name: &str,
        files: &[(&str, String)],
        item_phrase: &str,
        items: &[Site],
        owners: &[Site],
    ) {
        let (exit, report) = sequence_report(name, "seq.yaml", files);
        let diagnostics = report["diagnostics"].as_array().unwrap();
        let errors: Vec<_> = diagnostics.iter().filter(|row| row["severity"] == "error").collect();
        assert_eq!(exit, Some(if items.is_empty() && owners.is_empty() { 0 } else { 2 }), "{report:#}");
        assert_eq!(errors.len(), items.len() + owners.len(), "{report:#}");

        let (owner_rows, item_rows): (Vec<_>, Vec<_>) = errors.into_iter()
            .partition(|row| row["code"] == SCHEMA_INVALID);
        assert_eq!(owner_rows.len(), owners.len(), "{report:#}");
        assert_eq!(item_rows.len(), items.len(), "{report:#}");
        for (row, site) in owner_rows.into_iter().zip(owners) {
            assert_site(row, site, &report);
            let message = said(row);
            assert!(message.contains("/mode"), "{report:#}");
            assert!(!message.contains("/sequence/"), "{report:#}");
        }
        for (row, site) in item_rows.into_iter().zip(items) {
            assert_site(row, site, &report);
            assert!(said(row).contains(item_phrase), "{report:#}");
        }
    }

    fn assert_site(row: &Value, site: &Site, report: &Value) {
        assert_eq!(file_name(row), site.file, "{report:#}");
        assert_eq!(row["location"]["line"].as_u64(), site.line, "{report:#}");
        assert_eq!(row["trail"][0]["label"].as_str(), site.task, "{report:#}");
    }

    fn root(mode: &str, plan: &str) -> String {
        // Source references are allowed on an unkinded YAML root. Keep the
        // same mode constraint there as on the declared sequence kind.
        if plan.starts_with('\n') {
            format!("kind: sequence\nagent: goose\nmode: {mode}\nsequence:{plan}\n")
        } else {
            format!("# Executable source\nagent: goose\nmode: {mode}\nsequence:{plan}\n$schema: {{mode: 'enum(append, replace; required)'}}\n")
        }
    }

    fn child(mode: &str, first: &str) -> String {
        format!("kind: sequence\nmode: {mode}\nsequence:\n  - {first}\n  - {{name: good, prompt: ./child.md}}\n")
    }

    const MODE: Site = Site { file: "seq.yaml", line: Some(3), task: None };
    const FIRST: Site = Site { file: "seq.yaml", line: Some(5), task: Some("step-1") };
    const PROMPT: (&str, &str) = ("child.md", "Do it.\n");

    macro_rules! direct_cases {
        ($($name:ident: $mode:literal, $plan:literal, $items:expr, $owners:expr;)*) => {
            $(#[test]
            fn $name() {
                check(stringify!($name), &[("seq.yaml", root($mode, $plan)), (PROMPT.0, PROMPT.1.into())],
                    "is `null`", $items, $owners);
            })*
        };
    }

    direct_cases! {
        direct: "true", "\n  - null\n  - {name: good, prompt: ./child.md}", &[FIRST], &[MODE];
        direct_valid_mode: "append", "\n  - null\n  - {name: good, prompt: ./child.md}", &[FIRST], &[];
        direct_repaired_item: "true", "\n  - {name: fixed, prompt: ./child.md}\n  - {name: good, prompt: ./child.md}", &[], &[MODE];
        all_invalid: "true", "\n  - null\n  - null", &[FIRST, Site { file: "seq.yaml", line: Some(6), task: Some("step-2") }], &[MODE];
        inline_nested: "true", "\n  - name: nested\n    sequence:\n      - null\n      - {name: good, prompt: ./child.md}",
            &[Site { file: "seq.yaml", line: Some(7), task: Some("nested") }], &[MODE];
    }

    #[test]
    fn inline_group() {
        check("mixed-inline-group", &[
            ("seq.yaml", root("true", "\n  - name: fan\n    group:\n      tasks:\n        - null\n        - {name: good, prompt: ./child.md}")),
            (PROMPT.0, PROMPT.1.into()),
        ], "must be an object, got null", &[Site { file: "seq.yaml", line: Some(8), task: Some("fan") }], &[MODE]);
    }

    #[test]
    fn repaired_inline_group() {
        check("repaired-inline-group", &[
            ("seq.yaml", root("true", "\n  - name: fan\n    group:\n      tasks:\n        - {name: fixed, prompt: ./child.md}\n        - {name: good, prompt: ./child.md}")),
            (PROMPT.0, PROMPT.1.into()),
        ], "", &[], &[MODE]);
    }

    #[test]
    fn whole_reference() {
        check("mixed-whole-reference", &[
            ("seq.yaml", root("append", " ./owner.yaml")), ("owner.yaml", child("true", "null")),
            (PROMPT.0, PROMPT.1.into()),
        ], "is `null`", &[Site { file: "owner.yaml", line: Some(4), task: Some("step-1") }],
            &[Site { file: "owner.yaml", line: Some(2), task: None }]);
    }

    #[test]
    fn referenced_owner_with_valid_mode_keeps_only_the_item_refusal() {
        check("clean-referenced-mode", &[
            ("seq.yaml", root("append", " ./owner.yaml")), ("owner.yaml", child("append", "null")),
            (PROMPT.0, PROMPT.1.into()),
        ], "is `null`", &[Site { file: "owner.yaml", line: Some(4), task: Some("step-1") }], &[]);
    }

    #[test]
    fn repeated_nested_reference() {
        check("mixed-repeated-nested", &[
            ("seq.yaml", root("append", "\n  - {name: first, sequence: ./owner.yaml}\n  - {name: second, sequence: ./owner.yaml}")),
            ("owner.yaml", child("true", "null")), (PROMPT.0, PROMPT.1.into()),
        ], "is `null`", &[
            Site { file: "owner.yaml", line: Some(4), task: Some("first") },
            Site { file: "owner.yaml", line: Some(4), task: Some("second") },
        ], &[
            Site { file: "owner.yaml", line: Some(2), task: Some("first") },
            Site { file: "owner.yaml", line: Some(2), task: Some("second") },
        ]);
    }


    macro_rules! sourced_cases {
        ($($name:ident: $root:expr, $other:expr, $phrase:literal, $item:expr;)*) => {
            $(#[test]
            fn $name() {
                let mut files = vec![("seq.yaml", $root), (PROMPT.0, PROMPT.1.into())];
                files.extend($other);
                check(stringify!($name), &files, $phrase, &[$item], &[MODE]);
            })*
        };
    }

    sourced_cases! {
        plain_data: root("true", " ./steps.yaml"),
            [("steps.yaml", "- null\n- {name: good, prompt: ./child.md}\n".into())],
            "is `null`", Site { file: "steps.yaml", line: Some(1), task: Some("step-1") };
        offset_data: root("true", " './steps.yaml -> rows'"),
            [("steps.yaml", "rows:\n  - null\n  - {name: good, prompt: ./child.md}\n".into())],
            "is `null`", Site { file: "steps.yaml", line: Some(2), task: Some("step-1") };
        list_expression: root("true", " '{{ rows }}'").replace("sequence:", "rows: [null, {name: good, prompt: ./child.md}]\nsequence:"),
            [], "is `null`", Site { file: "seq.yaml", line: None, task: Some("step-1") };
        external_task: root("true", "\n  - {name: outside, task: ./task.yaml}"),
            [("task.yaml", "kind: task\nprompt: null\n".into())],
            "must be a non-empty file reference", Site { file: "task.yaml", line: Some(2), task: Some("outside") };
        external_group: root("true", "\n  - {name: fan, group: ./group.yaml}"),
            [("group.yaml", "kind: group\ntasks:\n  - null\n  - {name: good, prompt: ./child.md}\n".into())],
            "must be an object, got null", Site { file: "group.yaml", line: Some(3), task: Some("fan") };
        catalog: root("true", "\n  - {name: fan, group: selected@./catalog.yaml}"),
            [("catalog.yaml", "kind: group-catalog\ngroups:\n  - name: selected\n    tasks:\n      - null\n      - {name: good, prompt: ./child.md}\n".into())],
            "must be an object, got null", Site { file: "catalog.yaml", line: Some(5), task: Some("fan") };
        wrong_item_type: root("true", "\n  - []\n  - {name: good, prompt: ./child.md}"),
            [], "must be a string or object", FIRST;
        malformed_prompt: root("true", "\n  - name: bad\n    prompt: null\n  - {name: good, prompt: ./child.md}"),
            [], "must be a non-empty file reference", Site { file: "seq.yaml", line: Some(6), task: Some("bad") };
        malformed_overlay: root("true", "\n  - name: bad\n    prompt: ./child.md\n    with: 5\n  - {name: good, prompt: ./child.md}"),
            [], "but this one was written as number", Site { file: "seq.yaml", line: Some(7), task: Some("bad") };
        malformed_nested_list: root("true", "\n  - name: bad\n    sequence: null\n  - {name: good, prompt: ./child.md}"),
            [], "must be a list or file reference", Site { file: "seq.yaml", line: Some(6), task: Some("bad") };
    }

    #[test]
    fn external_entries_with_valid_shapes_keep_only_the_owner_refusal() {
        check("clean-external-entries", &[
            ("seq.yaml", root("true", "\n  - {name: one, task: ./task.yaml}\n  - {name: two, group: ./group.yaml}\n  - {name: three, group: selected@./catalog.yaml}")),
            ("task.yaml", "kind: task\nprompt: ./child.md\n".into()),
            ("group.yaml", "kind: group\ntasks: [{name: one, prompt: ./child.md}]\n".into()),
            ("catalog.yaml", "kind: group-catalog\ngroups:\n  - name: selected\n    tasks: [{name: one, prompt: ./child.md}]\n".into()),
            (PROMPT.0, PROMPT.1.into()),
        ], "", &[], &[MODE]);
    }

    #[test]
    fn data_list_with_valid_owner_mode_keeps_the_data_refusal() {
        check("clean-data-mode", &[
            ("seq.yaml", root("append", " './steps.yaml -> rows'")),
            ("steps.yaml", "rows:\n  - null\n  - {name: good, prompt: ./child.md}\n".into()),
            (PROMPT.0, PROMPT.1.into()),
        ], "is `null`", &[Site { file: "steps.yaml", line: Some(2), task: Some("step-1") }], &[]);
    }


    macro_rules! field_cases {
        ($($name:ident: $fields:literal, $line:literal, $description:literal;)*) => {
            $(#[test]
            fn $name() {
                let plan = format!("\n  - name: bad\n    {}\n  - {{name: good, prompt: ./child.md}}", $fields);
                check(stringify!($name), &[("seq.yaml", root("true", &plan)), (PROMPT.0, PROMPT.1.into())],
                    $description, &[Site { file: "seq.yaml", line: Some($line), task: Some("bad") }], &[MODE]);
            })*
        };
    }

    field_cases! {
        prompt_wrong_type: "prompt: 10", 6, "must be a non-empty file reference";
        when_wrong_type: "prompt: ./child.md\n    when: [4]", 7, "not an expression string";
        when_empty: "prompt: ./child.md\n    when: ''", 7, "is empty";
        when_unparsable: "prompt: ./child.md\n    when: 'n >='", 7, "is not valid expression syntax";
        nested_list_wrong_type: "sequence: 4", 6, "must be a list or file reference";
        nested_stack_wrong_type: "sequence: [{name: sibling, prompt: ./child.md}]\n    start: 5", 7, "must be a list of actions or a dictionary";
        nested_stack_item_wrong_type: "sequence: [{name: sibling, prompt: ./child.md}]\n    start:\n      - null", 8, "must be a verb name or a dictionary";
        group_stack_wrong_type: "group:\n      start: 5\n      tasks: [{name: sibling, prompt: ./child.md}]", 7, "must be a list of actions or a dictionary";
        nested_loop_wrong_type: "sequence: [{name: sibling, prompt: ./child.md}]\n    loop: 5", 7, "must be an object with";
        nested_loop_guard_wrong_type: "sequence: [{name: sibling, prompt: ./child.md}]\n    loop:\n      while: []", 8, "must be a string";
        nested_loop_cap_wrong_type: "sequence: [{name: sibling, prompt: ./child.md}]\n    loop:\n      while: 'true'\n      max: []", 9, "must be a positive integer";
        group_loop_wrong_type: "group:\n      loop: 5\n      tasks: [{name: sibling, prompt: ./child.md}]", 7, "must be an object with";
        group_wrong_type: "group: 4", 6, "must be an inline group object or a file reference";
        group_tasks_wrong_type: "group:\n      tasks: 4", 7, "must be a list";
        group_tasks_empty: "group:\n      tasks: []", 7, "must declare at least one task";
        group_tasks_absent: "group: {}", 6, "must declare at least one task";
        group_fail_fast_wrong_type: "group:\n      fail_fast: [false]\n      tasks: [{name: sibling, prompt: ./child.md}]", 7, "must be a boolean";
        group_variables_wrong_type: "group:\n      variables: 5\n      tasks: [{name: sibling, prompt: ./child.md}]", 7, "must be an object";
        group_max_parallel_wrong_type: "group:\n      max_parallel: []\n      tasks: [{name: sibling, prompt: ./child.md}]", 7, "must be an integer";
        group_max_parallel_fraction: "group:\n      max_parallel: 1.5\n      tasks: [{name: sibling, prompt: ./child.md}]", 7, "must be an integer";
        group_max_parallel_zero: "group:\n      max_parallel: 0\n      tasks: [{name: sibling, prompt: ./child.md}]", 7, "must be an integer";
        group_leg_name_wrong_type: "group:\n      tasks:\n        - name: []\n          prompt: ./child.md", 8, "must be a non-empty string";
        group_leg_name_empty: "group:\n      tasks:\n        - name: ''\n          prompt: ./child.md", 8, "must be a non-empty string";
        removed_task_key: "prompt: ./child.md\n    setup: null", 7, "`/sequence/0/setup` has been removed";
        removed_group_key: "group:\n      execution: serial\n      tasks: [{name: sibling, prompt: ./child.md}]", 7, "`/sequence/0/group/execution` has been removed";
        unknown_group_key: "group:\n      max_paralel: 2\n      tasks: [{name: sibling, prompt: ./child.md}]", 7, "The schema does not declare max_paralel";
        unknown_leg_keys: "group:\n      tasks:\n        - name: one\n          prompt: ./child.md\n          bogus: 2\n          extra: 3", 10, "The schema does not declare";
    }

    #[test]
    fn malformed_item_keeps_its_readable_sibling_preview() {
        let fixture = staged("mixed-owner-sibling-preview", &[
            ("seq.yaml", root("append", "\n  - null\n  - {name: good, prompt: ./child.md}")),
            (PROMPT.0, PROMPT.1.into()),
        ]);
        let output = command_for(&fixture).args(["sequence", "seq.yaml", "--dry-run"]).output().unwrap();
        assert_eq!(output.status.code(), Some(2));
        assert_eq!(launched(&fixture), 0);
        assert!(String::from_utf8_lossy(&output.stdout).contains(PROMPT.1.trim()), "{output:?}");
    }

    fn assert_body_checks_retain_only_the_graph_failure(root: &str, files: &[(&str, String)], owner: &str, row: u64) {
        let (exit, report) = sequence_report("own-body-graph-schema", root, files);
        let diagnostics = report["diagnostics"].as_array().unwrap();
        let errors: Vec<_> = diagnostics.iter().filter(|row| row["severity"] == "error").collect();
        assert_eq!(exit, Some(2), "{report:#}");
        assert_eq!(errors.len(), 2, "{report:#}");
        let bad_item = errors.iter().find(|error| said(error).contains("is `null`")).unwrap();
        assert_eq!(file_name(bad_item), owner, "{report:#}");
        assert_eq!(bad_item["location"]["line"], row, "{report:#}");
        let inclusion = errors.iter().find(|error| error["code"] == MISSING).unwrap();
        assert_eq!(file_name(inclusion), owner, "{report:#}");
        assert!(diagnostics.iter().all(|row| row["code"] != SCHEMA_INVALID
            && !row["message"].as_str().unwrap().starts_with("not checked: preview")), "{report:#}");
    }

    #[test]
    fn root_body_reuses_the_graph_refusal_of_a_later_item() {
        let source = "---\nagent: goose\nmode: append\nsequence:\n  - name: body\n  - null\n---\n::file ./missing.md\n".into();
        assert_body_checks_retain_only_the_graph_failure("seq.md", &[("seq.md", source)], "seq.md", 6);
    }

    #[test]
    fn referenced_body_reuses_only_its_own_occurrences_graph_refusal() {
        let files = [
            ("seq.yaml", root("append", "\n  - {name: nested, sequence: './owner.md -> rows'}")),
            ("owner.md", "---\nagent: goose\nmode: append\nrows:\n  - null\n  - name: body\n---\n::file ./missing.md\n".into()),
        ];
        assert_body_checks_retain_only_the_graph_failure("seq.yaml", &files, "owner.md", 5);
    }

    #[test]
    fn independent_list_constraint_survives_a_task_failure() {
        let files = [
            ("seq.yaml", "agent: goose\n$schema:\n  sequence: 'unknown[](required; min(2))'\nsequence:\n  - {name: unavailable, prompt: ./does-not-exist.md}\n".into()),
        ];
        let (exit, report) = sequence_report("independent-list-constraint", "seq.yaml", &files);
        let errors: Vec<_> = report["diagnostics"].as_array().unwrap().iter().filter(|row| row["severity"] == "error").collect();
        assert_eq!(exit, Some(2), "{report:#}");
        assert_eq!(errors.len(), 2, "{report:#}");
        assert_eq!(errors[0]["code"], SCHEMA_INVALID, "{report:#}");
        assert!(said(&errors[0]).contains("/sequence"), "{report:#}");
        assert_eq!(errors[0]["location"]["line"], 4, "{report:#}");
        assert_eq!(errors[1]["code"], "sequence/missing-file", "{report:#}");
    }

    #[test]
    fn stronger_group_minimum_survives_the_graph_refusal_of_an_empty_group() {
        let files = [
            ("seq.yaml", root("true", "\n  - name: bad\n    group:\n      tasks: []\n  - {name: good, prompt: ./child.md}").replace(
                "sequence:", "$schema:\n  sequence: step[](required)@./strong.yaml\nsequence:",
            )),
            ("strong.yaml", "kind: schema\nname: custom-list\ntypes:\n  step:\n    name: string\n    prompt: string\n    group:\n      tasks: unknown[](required; min(2))\n".into()),
            (PROMPT.0, PROMPT.1.into()),
        ];
        let (exit, report) = sequence_report("stronger-group-minimum", "seq.yaml", &files);
        let errors: Vec<_> = report["diagnostics"].as_array().unwrap().iter().filter(|row| row["severity"] == "error").collect();
        assert_eq!(exit, Some(2), "{report:#}");
        assert_eq!(errors.len(), 2, "{report:#}");
        assert_eq!(errors[0]["code"], SCHEMA_INVALID, "{report:#}");
        let message = said(&errors[0]);
        assert!(message.contains("/mode") && message.contains("`/sequence/0/group/tasks` breaks a rule of its declaration; the fewest items allowed is 2"), "{report:#}");
        assert!(said(&errors[1]).contains("must declare at least one task"), "{report:#}");
        assert_eq!(errors[1]["location"]["line"], 9, "{report:#}");
    }

    #[test]
    fn a_union_value_constraint_survives_the_graphs_group_type_refusal() {
        let files = [
            ("seq.yaml", root("true", "\n  - name: bad\n    group: 4\n  - {name: good, prompt: ./child.md}").replace(
                "sequence:", "$schema:\n  sequence: step[](required)@./strong.yaml\nsequence:",
            )),
            ("strong.yaml", "kind: schema\nname: custom-list\ntypes:\n  step:\n    name: string\n    prompt: string\n    group:\n      - number(min(5))\n      - string(no-coerce)\n".into()),
            (PROMPT.0, PROMPT.1.into()),
        ];
        let (exit, report) = sequence_report("independent-union-constraint", "seq.yaml", &files);
        let errors: Vec<_> = report["diagnostics"].as_array().unwrap().iter().filter(|row| row["severity"] == "error").collect();
        assert_eq!(exit, Some(2), "{report:#}");
        assert_eq!(errors.len(), 2, "{report:#}");
        let owner = said(&errors[0]);
        assert!(owner.contains("/mode") && owner.contains("/sequence/0/group"), "{report:#}");
        assert!(said(&errors[1]).contains("must be an inline group object or a file reference"), "{report:#}");
        assert_eq!(errors[1]["location"]["line"], 8, "{report:#}");
    }

    #[test]
    fn narrowed_owner_verdict_leaves_the_independent_duration_checks() {
        let files = [("seq.md", "---\nagent: goose\nstep_timeout_warn: true\ntimeout_warn: banana\nsequence:\n  - null\n  - name: body\n---\nBody.\n".into())];
        let (exit, report) = sequence_report("narrowed-owner-duration", "seq.md", &files);
        let errors: Vec<_> = report["diagnostics"].as_array().unwrap().iter().filter(|row| row["severity"] == "error").collect();
        assert_eq!(exit, Some(2), "{report:#}");
        assert_eq!(errors.len(), 3, "{report:#}");
        let owner = errors.iter().find(|row| row["code"] == PARAMETER_TYPE).unwrap();
        let message = said(owner);
        assert!(message.contains("/step_timeout_warn") && !message.contains("/sequence"), "{report:#}");
        assert_eq!(owner["location"]["line"], 3, "{report:#}");
        assert_eq!(errors.iter().filter(|row| row["location"]["line"] == 4).count(), 1, "{report:#}");
        assert_eq!(errors.iter().filter(|row| row["location"]["line"] == 6).count(), 1, "{report:#}");
    }
}

#[test]
fn pending_section_leaves_the_invalid_invocation_list_refusal_intact() {
    let rows = malformed_root(
        "pending-section-unread-list", "seq.md", "sequence: null\n",
        "prologue: '$(echo ./zz.md)'\n", "Visible.\n", &[],
    );
    assert_eq!(rows.iter().filter(|row| row["code"] == "sequence/invalid-type").count(), 1, "{rows:#?}");
    assert!(!rows.iter().any(|row| row["code"] == "transclude/not-ready"), "{rows:#?}");
    assert!(!rows.iter().any(|row| row["code"] == "transclude/missing-file"), "{rows:#?}");
    assert!(rows.iter().any(|row| row["code"] == "dm.check.not_checked"
        && row["message"].as_str().unwrap() == "not checked: transclusion (reads `prologue`, which is not known until the document runs)"), "{rows:#?}");
}
