//! The invocation's inline prompt declaration is judged before it composes.

use std::{fs, path::Path, process::Output};

use serde_json::Value;

use crate::common::{CliProcessFixture, strip_ansi};

const PROMPT: &str = "Continue reviewing.";
const BODY: &str = "Chained body marker.";
const STEP: &str = "sequence: [{name: build, prompt: ./ok.md}]\n";

fn markdown(fields: &str) -> String {
    format!("---\nagent: goose\n{fields}---\n{BODY}\n")
}

fn fixture(file: &str, content: &str) -> CliProcessFixture {
    let fixture = CliProcessFixture::named("dry-run-inline-declaration");
    fixture.install_fake_provider("goose");
    fs::write(fixture.cwd().join(file), content).unwrap();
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
    assert_eq!(row["source"]["file"].as_str().and_then(|path| Path::new(path).file_name()).and_then(|name| name.to_str()), Some(file), "{row}");
    assert_eq!(row["source"]["line"].as_u64(), line, "{row}");
    assert_eq!(row["source"]["column"].as_u64(), column, "{row}");
}

fn type_refusal(report: &Value, file: &str, line: u64, actual: &str) {
    let rows = problems(report);
    assert_eq!(rows.len(), 1, "{report:#}");
    let row = rows[0];
    assert_eq!(row["severity"], "error", "{row}");
    assert_eq!(row["code"], "dm.schema.type_mismatch", "{row}");
    assert_eq!(row["expected_type"], "string", "{row}");
    assert_eq!(row["actual_type"], actual, "{row}");
    assert!(row["message"].as_str().unwrap().contains(&format!("`prompt` must be a string, got {actual}")), "{row}");
    located(row, file, Some(line), Some(9));
    assert!(row["hint"].as_str().is_some_and(|hint| hint.contains("prompt:") && hint.contains("string")), "{row}");
}

fn live_refused(fixture: &CliProcessFixture, command: &str, file: &str, message: &str) {
    let output = run(fixture, command, file, &["--silent"]);
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    let stderr = strip_ansi(&String::from_utf8_lossy(&output.stderr));
    assert!(stderr.contains(message), "{stderr}");
    assert!(!fixture.cwd().join("launches").exists(), "{output:?}");
}

macro_rules! sequence_null {
    ($($name:ident: $file:literal, $doc:expr;)*) => {$(
        #[test]
        fn $name() {
            let fixture = fixture($file, &$doc);
            let report = dry(&fixture, "sequence", $file, &[], 2);
            type_refusal(&report, $file, 3, "null");
            live_refused(&fixture, "sequence", $file, "frontmatter `prompt` must be a string, got null");
        }
    )*};
}

sequence_null! {
    sequence_markdown_null_with_explicit_step: "root.md", markdown(&format!("prompt: null\n{STEP}"));
    sequence_markdown_null_with_body_step: "root.md", markdown("prompt: null\nsequence: [{name: build}]\n");
    sequence_formal_yaml_null_with_explicit_step: "root.yaml", format!("kind: sequence\nagent: goose\nprompt: null\n{STEP}");
}

#[test]
fn sequence_root_optional_schema_cannot_erase_the_mode_refusal() {
    let fixture = fixture("root.md", &markdown(&format!("prompt: [review]\n$schema: {{prompt: string}}\n{STEP}")));
    let report = dry(&fixture, "sequence", "root.md", &[], 2);
    type_refusal(&report, "root.md", 3, "array");
    live_refused(&fixture, "sequence", "root.md", "frontmatter `prompt` must be a string, got array");
}

#[test]
fn sequence_root_array_has_one_located_refusal() {
    let fixture = fixture("root.md", &markdown(&format!("prompt: [review]\n{STEP}")));
    let report = dry(&fixture, "sequence", "root.md", &[], 2);
    type_refusal(&report, "root.md", 3, "array");
}

#[test]
fn sequence_root_null_still_previews_the_separate_prompt_file() {
    let fixture = fixture("root.md", &markdown(&format!("prompt: null\n{STEP}")));
    let output = run(&fixture, "sequence", "root.md", &["--dry-run"]);
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    assert!(String::from_utf8_lossy(&output.stdout).contains("Known good task prompt."), "{output:?}");
    assert!(!fixture.cwd().join("launches").exists(), "{output:?}");
}

#[test]
fn sequence_prompt_refusal_keeps_the_live_lifecycle_code() {
    let fixture = fixture("root.md", &markdown(&format!(
        "prompt: null\n{STEP}finalize:\n  - append_line: [\"events.log\", \"{{{{ err.code }}}}\"]\n",
    )));
    live_refused(&fixture, "sequence", "root.md", "frontmatter `prompt` must be a string, got null");
    let cause = fs::read_to_string(fixture.cwd().join("events.log")).unwrap();
    assert_eq!(cause.trim(), "composition.failed");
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
    assert!(rows.iter().any(|row| row["message"].as_str().unwrap().contains("`prompt` must be a string, got array")), "{report:#}");
    assert!(rows.iter().any(|row| row["message"].as_str().unwrap().contains("many") && row["source"]["line"] == 4), "{report:#}");
    assert!(rows.iter().all(|row| row["severity"] == "error"), "{report:#}");
}

#[test]
fn direct_inline_wrong_type_preserves_an_independent_section_refusal() {
    let fixture = fixture("doc.md", &markdown("prompt: [review]\nprologue: ./gone.md\n"));
    let report = dry(&fixture, "inline-compose", "doc.md", &[], 2);
    let rows = problems(&report);
    assert_eq!(rows.len(), 2, "{report:#}");
    assert!(rows.iter().any(|row| row["message"].as_str().unwrap().contains("`prompt` must be a string, got array")), "{report:#}");
    assert!(rows.iter().any(|row| row["code"] == "dm.reference.missing_transclusion" && row["source"]["line"] == 4), "{report:#}");
}

#[test]
fn sequence_root_string_dropped_by_a_local_schema_uses_the_chained_body() {
    let fixture = fixture("root.md", &markdown("prompt: Continue.\n$schema: {prompt: 'enum(confirm)'}\nsequence: [{name: body}]\n"));
    let report = dry(&fixture, "sequence", "root.md", &[], 2);
    let rows = problems(&report);
    assert_eq!(rows.len(), 1, "{report:#}");
    assert_eq!(rows[0]["code"], "composition.optional_dropped", "{report:#}");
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
    assert_eq!(row["code"], "dm.schema.missing_required", "{row}");
    assert!(row["message"].as_str().unwrap().contains("missing a `prompt` property"), "{row}");
    located(row, "doc.md", None, None);
    assert!(row["hint"].as_str().is_some_and(|hint| hint.contains("prompt:") && hint.contains("prompt=")), "{row}");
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
    assert_eq!(rows[0]["code"], "composition.inline_sequence_mismatch", "{report:#}");
    assert!(rows[0]["message"].as_str().unwrap().contains("configured as a sequence"), "{report:#}");
    assert!(rows[0]["hint"].as_str().is_some_and(|hint| hint.contains("claudine sequence")), "{report:#}");
    located(rows[0], "doc.md", Some(4), Some(11));
    live_refused(&fixture, "inline-compose", "doc.md", "inline-compose on a sequence");
}

#[test]
fn direct_inline_sequence_mismatch_rejects_a_string_prompt() {
    let fixture = fixture("doc.md", &markdown(&format!("prompt: {PROMPT}\nsequence: []\n")));
    let report = dry(&fixture, "inline-compose", "doc.md", &[], 2);
    let rows = problems(&report);
    assert_eq!(rows.len(), 1, "{report:#}");
    assert!(rows[0]["message"].as_str().unwrap().contains("configured as a sequence"), "{report:#}");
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
    sequence_chained_absent: "sequence", STEP;
    sequence_inline_string: "sequence", &format!("prompt: {PROMPT}\n{STEP}");
}

const REFERENCED_PROMPT: &str = "sequence: [{name: explicit, prompt: ./child.md}]\n";
const NESTED_BODY: &str = "sequence: [{name: nested, sequence: 'child.md -> rows'}]\n";

macro_rules! child_uses_body {
    ($($name:ident: $step:expr, $fields:literal;)*) => {$(
        #[test]
        fn $name() {
            let fixture = fixture("root.md", &markdown($step));
            fs::write(fixture.cwd().join("child.md"), markdown($fields)).unwrap();
            let output = run(&fixture, "sequence", "root.md", &["--dry-run"]);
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
    let fixture = fixture("root.md", &markdown(REFERENCED_PROMPT));
    fs::write(fixture.cwd().join("child.md"), markdown("prompt: [review]\n")).unwrap();
    let report = dry(&fixture, "sequence", "root.md", &[], 2);
    let rows = problems(&report);
    assert_eq!(rows.len(), 1, "{report:#}");
    assert_eq!(rows[0]["code"], "composition.schema_validation", "{report:#}");
    located(rows[0], "child.md", Some(3), Some(9));
}

#[test]
fn nested_body_array_keeps_its_located_schema_verdict() {
    let fixture = fixture("root.md", &markdown(NESTED_BODY));
    fs::write(fixture.cwd().join("child.md"), markdown("prompt: [review]\nrows: [{name: inner}]\n")).unwrap();
    let report = dry(&fixture, "sequence", "root.md", &[], 2);
    let rows = problems(&report);
    assert_eq!(rows.len(), 1, "{report:#}");
    assert_eq!(rows[0]["code"], "composition.schema_validation", "{report:#}");
    located(rows[0], "child.md", Some(3), Some(9));
}
