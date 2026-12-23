//! The invocation's inline prompt declaration is judged before it composes.

use std::{fs, path::Path, process::Output};

use rstest::rstest;
use serde_json::Value;

use crate::common::{CliProcessFixture, strip_ansi};

const PROMPT: &str = "Continue reviewing.";
const BODY: &str = "Chained body marker.";
const STEP: &str = "sequence: [{name: build, prompt: ./ok.md}]\n";
const WRAPPED_STEP: &str = "sequence: ./steps.yaml\n";
const BODY_STEP: &str = "sequence: [{name: review}]\n";
const REPAIR: &str = "prompt: Review this draft.";

fn markdown(fields: &str) -> String {
    format!("---\nagent: goose\n{fields}---\n{BODY}\n")
}

fn bodyless_sequence(file: &str, declaration: &str) -> String {
    if file.ends_with(".md") {
        format!("---\nagent: goose\n{declaration}{BODY_STEP}---\n")
    } else {
        format!("kind: sequence\nagent: goose\n{declaration}{BODY_STEP}")
    }
}

fn fixture(file: &str, content: &str) -> CliProcessFixture {
    let fixture = CliProcessFixture::named("dry-run-inline-declaration");
    fixture.install_fake_provider("goose");
    fs::write(fixture.cwd().join(file), content).unwrap();
    if content.contains(WRAPPED_STEP) {
        fs::write(fixture.cwd().join("steps.yaml"), format!("kind: sequence\n{STEP}")).unwrap();
    }
    fs::write(fixture.cwd().join("ok.md"), "Known good task prompt.\n").unwrap();
    fixture
}

fn run(fixture: &CliProcessFixture, command: &str, file: &str, extra: &[&str]) -> Output {
    fixture.command().env("PROVIDER_MARKER", fixture.cwd().join("launches"))
        .args([command, file, "--goose"]).args(extra).output().unwrap()
}

fn dry(fixture: &CliProcessFixture, command: &str, file: &str, opts: &[&str], status: i32) -> Value {
    let args = [&["--dry-run", "--json"][..], opts].concat();
    let output = run(fixture, command, file, &args);
    assert_eq!(output.status.code(), Some(status), "{output:?}");
    assert!(output.stderr.is_empty(), "{output:?}");
    assert!(!fixture.cwd().join("launches").exists(), "{output:?}");
    serde_json::from_slice(&output.stdout).unwrap()
}

fn problems(report: &Value) -> Vec<&Value> {
    report["diagnostics"].as_array().unwrap().iter().filter(|row| row["severity"] != "info").collect()
}

fn located(row: &Value, file: &str, line: Option<u64>, column: Option<u64>) {
    assert_eq!(row["location"]["file"].as_str().and_then(|path| Path::new(path).file_name()).and_then(|name| name.to_str()), Some(file), "{row}");
    assert_eq!(row["location"]["line"].as_u64(), line, "{row}");
    assert_eq!(row["location"]["column"].as_u64(), column, "{row}");
}

fn type_refusal(report: &Value, file: &str, line: u64, actual: &str) {
    let rows = problems(report);
    assert_eq!(rows.len(), 1, "{report:#}");
    let row = rows[0];
    assert_eq!(row["severity"], "error", "{row}");
    assert_eq!(row["code"], "parameters/invalid-type", "{row}");
    assert_eq!(row["detail"]["expected_type"], "string", "{row}");
    assert_eq!(row["detail"]["actual_type"], actual, "{row}");
    assert_eq!(row["detail"]["reason"], "prompt_wrong_type", "{row}");
    assert!(row["message"].as_str().unwrap().contains(&format!("`prompt` must be string, but it is {actual}")), "{row}");
    located(row, file, Some(line), Some(9));
}

fn live_refused(fixture: &CliProcessFixture, command: &str, file: &str, message: &str) {
    let output = run(fixture, command, file, &["--silent"]);
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    let stderr = strip_ansi(&String::from_utf8_lossy(&output.stderr));
    assert!(stderr.contains(message), "{stderr}");
    assert!(!fixture.cwd().join("launches").exists(), "{output:?}");
}

#[rstest]
#[case::markdown_with_explicit_step("root.md", markdown(&format!("prompt: null\n{WRAPPED_STEP}")), "Known good task prompt.")]
#[case::markdown_with_body_step("root.md", markdown(&format!("prompt: null\n{BODY_STEP}")), BODY)]
#[case::formal_yaml_with_explicit_step("root.yaml", format!("kind: sequence\nagent: goose\nprompt: null\n{STEP}"), "Known good task prompt.")]
fn sequence_null_leaves_the_chained_prompt_available(#[case] file: &str, #[case] source: String, #[case] expected: &str) {
    let fixture = fixture(file, &source);
    let output = run(&fixture, "sequence", file, &["--dry-run"]);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert_eq!(String::from_utf8_lossy(&output.stdout).trim(), expected, "{output:?}");
    assert!(!fixture.cwd().join("launches").exists(), "{output:?}");

    let live = run(&fixture, "sequence", file, &["--silent"]);
    assert_eq!(live.status.code(), Some(0), "{live:?}");
    assert_eq!(fs::read_to_string(fixture.cwd().join("launches")).unwrap().lines().count(), 1);
}

#[rstest]
#[case::formal_yaml("root.yaml", "prompt: [review]\n", "array")]
#[case::bodyless_markdown("root.md", "prompt: [review]\n", "array")]
fn a_bodyless_root_gets_a_string_edit(#[case] file: &str, #[case] declaration: &str, #[case] actual: &str) {
    let fixture = fixture(file, &bodyless_sequence(file, declaration));
    let report = dry(&fixture, "sequence", file, &[], 2);
    type_refusal(&report, file, 3, actual);
}

#[rstest]
#[case::formal_yaml("root.yaml", "prompt: [review]\n", "array")]
#[case::bodyless_markdown("root.md", "prompt: [review]\n", "array")]
fn live_preflight_gives_a_bodyless_root_the_string_edit(#[case] file: &str, #[case] declaration: &str, #[case] actual: &str) {
    let fixture = fixture(file, &bodyless_sequence(file, declaration));
    let output = run(&fixture, "sequence", file, &["--silent"]);
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    assert!(output.stdout.is_empty(), "{output:?}");
    let stderr = strip_ansi(&String::from_utf8_lossy(&output.stderr));
    let stderr = stderr.split_whitespace().collect::<Vec<_>>().join(" ");
    let message = format!("`prompt` must be string, but it is {actual}");
    assert_eq!(stderr.matches(&message).count(), 1, "{stderr}");
    assert!(stderr.contains(&format!("{message}. Write a value of that type.")), "{stderr}");
    assert_eq!(stderr.matches(&format!("┃ {file}:3:9 ┃ ")).count(), 1, "{stderr}");
    assert_eq!(stderr.matches("┃ ▶ prompt: [review] ┃ ^").count(), 1, "{stderr}");
    assert!(!stderr.contains("remove it"), "{stderr}");
    assert!(!fixture.cwd().join("launches").exists(), "{output:?}");
}

#[rstest]
#[case::formal_yaml("root.yaml", "", "sequence/missing", "a YAML file has no body")]
#[case::formal_yaml_null("root.yaml", "prompt: null\n", "sequence/missing", "a YAML file has no body")]
#[case::bodyless_markdown("root.md", "", "sequence/missing", "has nothing to run for its rows")]
#[case::bodyless_markdown_null("root.md", "prompt: null\n", "sequence/missing", "has nothing to run for its rows")]
fn a_bodyless_root_still_needs_an_action(#[case] file: &str, #[case] declaration: &str, #[case] code: &str, #[case] cause: &str) {
    let fixture = fixture(file, &bodyless_sequence(file, declaration));
    let report = dry(&fixture, "sequence", file, &[], 2);
    let rows = problems(&report);
    assert_eq!(rows.len(), 1, "{report:#}");
    assert_eq!(rows[0]["code"], code, "{report:#}");
    assert!(rows[0]["message"].as_str().unwrap().contains(cause), "{report:#}");
}

#[rstest]
#[case::formal_yaml("root.yaml")]
#[case::bodyless_markdown("root.md")]
fn the_suggested_string_supplies_the_implicit_prompt(#[case] file: &str) {
    let fixture = fixture(file, &bodyless_sequence(file, &format!("{REPAIR}\n")));
    let output = run(&fixture, "sequence", file, &["--dry-run"]);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert!(String::from_utf8_lossy(&output.stdout).lines().any(|line| line == "Review this draft."), "{output:?}");
    assert!(!fixture.cwd().join("launches").exists(), "{output:?}");
}

#[rstest]
#[case::markdown_body("root.md", markdown(BODY_STEP), BODY)]
#[case::formal_yml_explicit_task("root.yml", format!("kind: sequence\nagent: goose\n{STEP}"), "Known good task prompt.")]
fn omission_leaves_an_existing_prompt_available(#[case] file: &str, #[case] source: String, #[case] prompt: &str) {
    let fixture = fixture(file, &source);
    let output = run(&fixture, "sequence", file, &["--dry-run"]);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert_eq!(String::from_utf8_lossy(&output.stdout).trim(), prompt, "{output:?}");
    assert!(!fixture.cwd().join("launches").exists(), "{output:?}");
}

#[test]
fn sequence_root_optional_schema_cannot_erase_the_mode_refusal() {
    let fixture = fixture("root.md", &markdown(&format!("prompt: [review]\n$schema: {{prompt: string}}\n{WRAPPED_STEP}")));
    let report = dry(&fixture, "sequence", "root.md", &[], 2);
    type_refusal(&report, "root.md", 3, "array");
    live_refused(&fixture, "sequence", "root.md", "`prompt` must be string, but it is array");
}

#[test]
fn sequence_root_array_has_one_located_refusal() {
    let fixture = fixture("root.md", &markdown(&format!("prompt: [review]\n{WRAPPED_STEP}")));
    let report = dry(&fixture, "sequence", "root.md", &[], 2);
    type_refusal(&report, "root.md", 3, "array");
}

#[rstest]
#[case::markdown("root.md", markdown(&format!("prompt: [review]\n{WRAPPED_STEP}")))]
#[case::formal_yml("root.yml", format!("kind: sequence\nagent: goose\nprompt: [review]\n{STEP}"))]
fn sequence_root_array_still_previews_the_separate_prompt_file(#[case] file: &str, #[case] source: String) {
    let fixture = fixture(file, &source);
    let output = run(&fixture, "sequence", file, &["--dry-run"]);
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    assert_eq!(String::from_utf8_lossy(&output.stdout).trim(), "Known good task prompt.", "{output:?}");
    let stderr = strip_ansi(&String::from_utf8_lossy(&output.stderr));
    let stderr = stderr.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(stderr.contains("`prompt` must be string, but it is array. Write a value of that type."), "{stderr}");
    assert_eq!(stderr.matches(&format!("┃ {file}:3:9 ┃ ")).count(), 1, "{stderr}");
    assert_eq!(stderr.matches("┃ ▶ prompt: [review] ┃ ^").count(), 1, "{stderr}");
    assert!(!stderr.contains("remove it"), "{stderr}");
    assert!(!fixture.cwd().join("launches").exists(), "{output:?}");
}

#[test]
fn sequence_prompt_refusal_keeps_the_live_lifecycle_code() {
    let fixture = fixture("root.md", &markdown(&format!(
        "prompt: [review]\n{WRAPPED_STEP}finalize:\n  - append_line: [\"events.log\", \"{{{{ err.code }}}}\"]\n",
    )));
    live_refused(&fixture, "sequence", "root.md", "`prompt` must be string, but it is array");
    let cause = fs::read_to_string(fixture.cwd().join("events.log")).unwrap();
    assert_eq!(cause.trim(), "parameters/invalid-type");
}

macro_rules! inline_type {
    ($($name:ident: $fields:literal, $actual:literal;)*) => {$(
        #[test]
        fn $name() {
            let fixture = fixture("doc.md", &markdown($fields));
            let report = dry(&fixture, "inline-compose", "doc.md", &[], 2);
            type_refusal(&report, "doc.md", 3, $actual);
        }
    )*};
}

inline_type! {
    direct_inline_array: "prompt: [review]\n", "array";
    direct_inline_optional_array: "prompt: [review]\n$schema: {prompt: string}\n", "array";
    direct_inline_null: "prompt: null\n", "null";
}

#[test]
fn direct_inline_wrong_type_preserves_an_independent_schema_problem() {
    let fixture = fixture("doc.md", &markdown("prompt: [review]\ncount: many\n$schema: {prompt: string, count: 'number(required)'}\n"));
    let report = dry(&fixture, "inline-compose", "doc.md", &[], 2);
    let rows = problems(&report);
    assert_eq!(rows.len(), 2, "{report:#}");
    assert!(rows.iter().any(|row| row["detail"]["reason"] == "prompt_wrong_type"), "{report:#}");
    assert!(rows.iter().any(|row| row["message"].as_str().unwrap().contains("many") && row["location"]["line"] == 4), "{report:#}");
    assert!(rows.iter().all(|row| row["severity"] == "error"), "{report:#}");
}

#[test]
fn schema_aggregate_events_locate_literal_input_keys_beside_prompt_refusal() {
    let text = markdown("prompt: [review]\ncount: {bad: 4}\ncount.bad: many\n$schema: {prompt: string, 'count.bad': 'number(required)'}\n");
    let fixture = fixture("doc.md", &text);
    let report = dry(&fixture, "inline-compose", "doc.md", &[], 2);
    let rows = problems(&report);
    assert_eq!(rows.len(), 2, "{report:#}");
    let input = rows.iter().find(|row| row["detail"]["property"] == "/count.bad").unwrap();
    assert_eq!(input["code"], "parameters/invalid-type");
    assert_eq!(input["location"]["line"], 5, "{report:#}");
}

#[test]
fn direct_inline_wrong_type_preserves_an_independent_section_refusal() {
    let fixture = fixture("doc.md", &markdown("prompt: [review]\nprologue: ./gone.md\n"));
    let report = dry(&fixture, "inline-compose", "doc.md", &[], 2);
    let rows = problems(&report);
    assert_eq!(rows.len(), 2, "{report:#}");
    assert!(rows.iter().any(|row| row["detail"]["reason"] == "prompt_wrong_type"), "{report:#}");
    assert!(rows.iter().any(|row| row["code"] == "transclude/missing-file" && row["location"]["line"] == 4), "{report:#}");
}

#[test]
fn sequence_root_string_dropped_by_a_local_schema_uses_the_chained_body() {
    let fixture = fixture("root.md", &markdown("prompt: Continue.\n$schema: {prompt: 'enum(confirm)'}\nsequence: [{name: body}]\n"));
    let report = dry(&fixture, "sequence", "root.md", &[], 1);
    let rows = problems(&report);
    assert_eq!(rows.len(), 1, "{report:#}");
    assert_eq!(rows[0]["code"], "parameters/invalid-value", "{report:#}");
    assert_eq!(rows[0]["detail"]["consequence"], "dropped", "{report:#}");
    assert!(report["diagnostics"].as_array().unwrap().iter().any(|row| row["message"].as_str().unwrap().contains("so it composes the body")), "{report:#}");
    let live = run(&fixture, "sequence", "root.md", &["--silent"]);
    assert_eq!(live.status.code(), Some(0), "{live:?}");
    assert_eq!(fs::read_to_string(fixture.cwd().join("launches")).unwrap().lines().count(), 1);
}

#[test]
fn direct_inline_missing_names_its_file_without_inventing_a_position() {
    let fixture = fixture("doc.md", &markdown(""));
    let report = dry(&fixture, "inline-compose", "doc.md", &[], 2);
    let rows = problems(&report);
    assert_eq!(rows.len(), 1, "{report:#}");
    let row = rows[0];
    assert_eq!(row["code"], "parameters/missing", "{row}");
    assert_eq!(row["detail"]["reason"], "prompt_missing", "{row}");
    located(row, "doc.md", None, None);
    assert!(row["message"].as_str().is_some_and(|message| message.contains("prompt:") && message.contains("prompt=")), "{row}");
}

#[test]
fn direct_inline_absence_can_be_filled_by_the_caller() {
    let fixture = fixture("doc.md", &markdown(""));
    let setter = format!("prompt={PROMPT}");
    let report = dry(&fixture, "inline-compose", "doc.md", &[&setter], 0);
    assert!(problems(&report).is_empty(), "{report:#}");
}

#[test]
fn caller_string_cannot_hide_a_wrong_authored_prompt_type() {
    let fixture = fixture("doc.md", &markdown("prompt: [review]\n"));
    let setter = format!("prompt={PROMPT}");
    let report = dry(&fixture, "inline-compose", "doc.md", &[&setter], 2);
    type_refusal(&report, "doc.md", 3, "array");
}

#[test]
fn direct_inline_sequence_mismatch_takes_priority_over_prompt_type() {
    let fixture = fixture("doc.md", &markdown("prompt: [review]\nsequence: []\n"));
    let report = dry(&fixture, "inline-compose", "doc.md", &[], 2);
    let rows = problems(&report);
    assert_eq!(rows.len(), 1, "{report:#}");
    assert_eq!(rows[0]["code"], "command/invalid-value", "{report:#}");
    assert_eq!(rows[0]["detail"]["reason"], "inline_compose_sequence", "{report:#}");
    assert!(rows[0]["message"].as_str().unwrap().contains("Run it with `claudine sequence` instead"), "{report:#}");
    located(rows[0], "doc.md", Some(4), Some(11));
    live_refused(&fixture, "inline-compose", "doc.md", "(command/invalid-value)");
}

#[test]
fn direct_inline_sequence_mismatch_rejects_a_string_prompt() {
    let fixture = fixture("doc.md", &markdown(&format!("prompt: {PROMPT}\nsequence: []\n")));
    let report = dry(&fixture, "inline-compose", "doc.md", &[], 2);
    let rows = problems(&report);
    assert_eq!(rows.len(), 1, "{report:#}");
    assert_eq!(rows[0]["detail"]["reason"], "inline_compose_sequence", "{report:#}");
}

macro_rules! clean_control {
    ($($name:ident: $command:literal, $fields:expr;)*) => {$(
        #[test]
        fn $name() {
            let fixture = fixture("doc.md", &markdown($fields));
            let report = dry(&fixture, $command, "doc.md", &[], 0);
            assert!(problems(&report).is_empty(), "{report:#}");
        }
    )*};
}

clean_control! {
    direct_inline_string: "inline-compose", &format!("prompt: {PROMPT}\n$schema: {{prompt: string}}\n");
    direct_chained_absent: "compose", "";
    direct_chained_null: "compose", "prompt: null\n";
    sequence_chained_absent: "sequence", WRAPPED_STEP;
    sequence_inline_string: "sequence", &format!("prompt: {PROMPT}\n{WRAPPED_STEP}");
}

const REFERENCED_PROMPT: &str = "sequence: [{name: explicit, prompt: ./child.md}]\n";
const NESTED_BODY: &str = "sequence: [{name: nested, sequence: 'child.md -> rows'}]\n";

macro_rules! child_uses_body {
    ($($name:ident: $step:expr, $fields:literal;)*) => {$(
        #[test]
        fn $name() {
            let fixture = fixture("root.yaml", &format!("kind: sequence\nagent: goose\n{}", $step));
            fs::write(fixture.cwd().join("child.md"), markdown($fields)).unwrap();
            let output = run(&fixture, "sequence", "root.yaml", &["--dry-run"]);
            assert_eq!(output.status.code(), Some(0), "{output:?}");
            assert!(String::from_utf8_lossy(&output.stdout).contains(BODY), "{output:?}");
            assert!(!fixture.cwd().join("launches").exists(), "{output:?}");
        }
    )*};
}

child_uses_body! {
    referenced_prompt_without_declaration_uses_its_body: REFERENCED_PROMPT, "";
    referenced_prompt_null_uses_its_body: REFERENCED_PROMPT, "prompt: null\n";
    nested_body_without_declaration_uses_its_body: NESTED_BODY, "rows: [{name: inner}]\n";
    nested_body_null_uses_its_body: NESTED_BODY, "prompt: null\nrows: [{name: inner}]\n";
}

#[test]
fn referenced_prompt_array_keeps_its_located_schema_verdict() {
    let fixture = fixture("root.yaml", &format!("kind: sequence\nagent: goose\n{REFERENCED_PROMPT}"));
    fs::write(fixture.cwd().join("child.md"), markdown("prompt: [review]\n")).unwrap();
    let report = dry(&fixture, "sequence", "root.yaml", &[], 2);
    let rows = problems(&report);
    assert_eq!(rows.len(), 1, "{report:#}");
    assert_eq!(rows[0]["code"], "parameters/invalid-type", "{report:#}");
    located(rows[0], "child.md", Some(3), Some(9));
}

#[test]
fn nested_body_array_keeps_its_located_schema_verdict() {
    let fixture = fixture("root.yaml", &format!("kind: sequence\nagent: goose\n{NESTED_BODY}"));
    fs::write(fixture.cwd().join("child.md"), markdown("prompt: [review]\nrows: [{name: inner}]\n")).unwrap();
    let report = dry(&fixture, "sequence", "root.yaml", &[], 2);
    let rows = problems(&report);
    assert_eq!(rows.len(), 1, "{report:#}");
    assert_eq!(rows[0]["code"], "parameters/invalid-type", "{report:#}");
    located(rows[0], "child.md", Some(3), Some(9));
}
