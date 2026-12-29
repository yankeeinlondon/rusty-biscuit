//! Passive findings keep the path of the value that actually supplied them.

use std::{fs, path::Path};

use serde_json::Value;
use biscuit_terminal::components::prose::Prose;
use biscuit_terminal::components::renderable::TerminalRenderable;

use crate::common::{CliProcessFixture, strip_ansi};

fn root(reference: &str) -> String {
    doc(&format!("sequence: \"{reference}\"\n"))
}

fn doc(frontmatter: &str) -> String {
    format!("# Executable fixture\nagent: goose\n{frontmatter}")
}

fn fixture(root: &str, files: &[(&str, &str)]) -> CliProcessFixture {
    let fixture = CliProcessFixture::named("authored-trails");
    fixture.install_fake_provider("goose");
    fs::write(fixture.cwd().join("root.yaml"), root).unwrap();
    fs::write(fixture.cwd().join("ok.md"), "Compose me.\n").unwrap();
    for (file, text) in files {
        fs::write(fixture.cwd().join(file), text).unwrap();
    }
    fixture
}

fn report(fixture: &CliProcessFixture, status: i32) -> Value {
    let output = fixture.command()
        .args(["sequence", "root.yaml", "--goose", "--dry-run", "--json"])
        .output().unwrap();
    assert_eq!(output.status.code(), Some(status), "{output:?}");
    assert!(output.stderr.is_empty(), "{output:?}");
    serde_json::from_slice(&output.stdout).unwrap()
}

fn problem<'a>(report: &'a Value, code: &str) -> &'a Value {
    let rows: Vec<_> = report["diagnostics"].as_array().unwrap().iter()
        .filter(|row| row["severity"] != "info").collect();
    assert_eq!(rows.len(), 1, "{report:#}");
    assert_eq!(rows[0]["code"], code, "{report:#}");
    assert!(rows[0]["title"].is_string(), "{report:#}");
    assert_ne!(rows[0]["message"], "The message for this event could not be prepared.", "{report:#}");
    assert!(rows[0].get("source").is_none(), "{report:#}");
    rows[0]
}

fn located(row: &Value, file: &str, line: u64, column: u64) {
    assert_eq!(row["location"]["file"].as_str().and_then(|path| Path::new(path).file_name())
        .and_then(|name| name.to_str()), Some(file), "{row:#}");
    assert_eq!(row["location"]["line"], line, "{row:#}");
    assert_eq!(row["location"]["column"], column, "{row:#}");
}

fn message(row: &Value) -> String {
    strip_ansi(&Prose::new(row["message"].as_str().unwrap()).render_optimistic(None))
        .split_whitespace().collect::<Vec<_>>().join(" ")
}

fn properties(row: &Value) -> Vec<&str> {
    row["trail"].as_array().unwrap().iter()
        .map(|frame| frame["property"].as_str().unwrap()).collect()
}

#[rstest::rstest]
#[case("./rows::map(incoming, prompt)", "- name: moved\n  prompt: ./ok.md\n  incoming: ./missing.md\n", 3, 13, &["[0].incoming"])]
#[case("./rows::map(incoming, sequence)", "- name: outer\n  incoming: [{name: leaf, prompt: ./missing.md}]\n", 2, 35, &["[0]", "[0].incoming[0].prompt"])]
#[case("./rows::map(incoming, group)", "- name: outer\n  incoming: {tasks: [{name: leaf, prompt: ./missing.md}]}\n", 2, 43, &["[0]", "[0].incoming.tasks[0].prompt"])]
fn a_mapped_reference_publishes_the_same_authored_path_as_its_location(
    #[case] selector: &str, #[case] rows: &str, #[case] line: u64, #[case] column: u64, #[case] expected: &[&str],
) {
    let fixture = fixture(&root(selector), &[("rows", rows)]);
    let result = report(&fixture, 2);
    let row = problem(&result, "sequence/missing-file");
    located(row, "rows", line, column);
    assert_eq!(properties(row), expected, "{row:#}");
}

#[rstest::rstest]
#[case("./bad.md", "./missing.md", 2)]
#[case("./bad.md", "./ok.md", 0)]
fn only_editing_the_supplier_changes_the_missing_reference(
    #[case] overwritten: &str, #[case] incoming: &str, #[case] status: i32,
) {
    let source = format!("- name: moved\n  prompt: {overwritten}\n  incoming: {incoming}\n");
    let fixture = fixture(&root("./rows::map(incoming, prompt)"), &[("rows", &source)]);
    let result = report(&fixture, status);
    if status == 2 {
        let row = problem(&result, "sequence/missing-file");
        located(row, "rows", 3, 13);
        assert_eq!(properties(row), ["[0].incoming"]);
        assert!(row.to_string().contains("./missing.md"), "{row:#}");
        assert!(!row.to_string().contains("./bad.md"), "{row:#}");
    } else {
        assert!(result["diagnostics"].as_array().unwrap().is_empty(), "{result:#}");
    }
}

#[test]
fn a_standalone_prompt_reference_names_the_terminal_field() {
    let fixture = fixture(&doc("sequence: [{name: moved, task: ./task.yaml}]\n"), &[
        ("task.yaml", "kind: task\nprompt: ./missing.md\n"),
    ]);
    let result = report(&fixture, 2);
    let row = problem(&result, "sequence/missing-file");
    located(row, "task.yaml", 2, 9);
    assert_eq!(properties(row), ["sequence[0].task", "prompt"], "{row:#}");
}

#[rstest::rstest]
#[case("./rows", "- name: moved\n  prompt: ./ok.md\n  with: 3\n", "lifecycle/invalid-type", 3, 9, "with takes a mapping", &["[0].with"])]
#[case("./rows::map(incoming, with)", "- name: moved\n  prompt: ./ok.md\n  with: {}\n  incoming: 3\n", "lifecycle/invalid-type", 4, 13, "with takes a mapping", &["[0].incoming"])]
#[case("./rows::map(incoming, when)", "- name: moved\n  prompt: ./ok.md\n  when: 'true'\n  incoming: 3\n", "expression/malformed", 4, 13, "when guard", &["[0].incoming"])]
#[case("./rows::map(incoming, group)", "- name: outer\n  incoming: {tasks: [{name: leaf, prompt: ./ok.md, when: 3}]}\n", "expression/malformed", 2, 58, "when guard", &["[0]", "[0].incoming.tasks[0].when"])]
#[case("./rows::map(incoming, sequence)", "- name: outer\n  incoming: [{name: leaf, prompt: ./ok.md, with: 3}]\n", "lifecycle/invalid-type", 2, 50, "with takes a mapping", &["[0]", "[0].incoming[0].with"])]
fn a_grammar_report_uses_the_authored_address_and_names_the_construct(
    #[case] selector: &str, #[case] rows: &str, #[case] code: &str, #[case] line: u64,
    #[case] column: u64, #[case] construct: &str, #[case] expected: &[&str],
) {
    let fixture = fixture(&root(selector), &[("rows", rows)]);
    let result = report(&fixture, 2);
    let row = problem(&result, code);
    located(row, "rows", line, column);
    assert_eq!(properties(row), expected, "{row:#}");
    let message = message(row);
    assert!(message.contains(construct) && message.contains("number"), "{message}");
    if code == "expression/malformed" {
        // The guard's message names the field where the author wrote the value.
        assert!(message.contains(&format!("at {} is", expected.last().unwrap())), "{message}");
    }
    assert!(!message.contains("sequence[") && !message.contains("root.yaml"), "{message}");
}

#[rstest::rstest]
#[case("./rows::map(incoming, agent)", "- name: moved\n  prompt: ./ok.md\n  agent: ignored\n  incoming: goose\n", 4, 3, "seq.agent", &["[0].incoming"])]
#[case("./rows::map(incoming, model)", "- name: moved\n  prompt: ./ok.md\n  model: ignored\n  incoming: local\n", 4, 3, "seq.model", &["[0].incoming"])]
#[case("./rows::map(incoming, sequence)", "- name: outer\n  incoming: [{name: leaf, prompt: ./ok.md, model: local}]\n", 2, 44, "seq.model", &["[0]", "[0].incoming[0].model"])]
fn a_selection_advisory_names_its_authored_key(
    #[case] selector: &str, #[case] rows: &str, #[case] line: u64, #[case] column: u64, #[case] key: &str, #[case] expected: &[&str],
) {
    let fixture = fixture(&root(selector), &[("rows", rows)]);
    let result = report(&fixture, 1);
    let row = problem(&result, "parameters/invalid-value");
    located(row, "rows", line, column);
    assert_eq!(properties(row), expected, "{row:#}");
    assert!(message(row).contains(key), "{row:#}");
}

#[rstest::rstest]
#[case("20s", "bogus", 2)]
#[case("bogus", "bogus", 2)]
#[case("bogus", "20s", 0)]
fn a_launch_check_inherits_the_authored_row_and_keeps_the_operand_value_position(
    #[case] overwritten: &str, #[case] incoming: &str, #[case] status: i32,
) {
    let rows = format!("release:\n  - name: moved\n    prompt: ./ok.md\n    with: {{timeout: {overwritten}}}\n    incoming: {{timeout: {incoming}}}\n");
    let fixture = fixture(&root("./rows -> release::map(incoming, with)"), &[
        ("rows", &rows),
    ]);
    let result = report(&fixture, status);
    if status == 2 {
        let row = problem(&result, "parameters/invalid-value");
        located(row, "rows", 5, 25);
        assert_eq!(properties(row), ["release[0]"], "{row:#}");
    } else {
        assert!(result["diagnostics"].as_array().unwrap().is_empty(), "{result:#}");
    }
}

#[test]
fn human_dry_run_and_live_report_locate_the_selected_occurrence() {
    let source = "- name: outer\n  incoming: {tasks: [{name: leaf, prompt: ./missing.md}]}\n";
    let fixture = fixture(&root("./rows::map(incoming, group)"), &[("rows", source)]);
    let marker = fixture.cwd().join("launches");
    let message = |dry: bool| {
        let mut command = fixture.command();
        command.args(["sequence", "root.yaml", "--goose"]).env("PROVIDER_MARKER", &marker);
        if dry { command.arg("--dry-run"); }
        let output = command.output().unwrap();
        assert_eq!(output.status.code(), Some(if dry { 2 } else { 1 }), "{output:?}");
        strip_ansi(&String::from_utf8_lossy(&output.stderr)).split_whitespace().collect::<Vec<_>>().join(" ")
    };
    let dry = message(true);
    assert!(dry.contains("task outer → leaf ([0].incoming.tasks[0])"), "{dry}");
    assert!(dry.contains("rows ┃ ┃ - name: outer ┃ ▶ incoming: {tasks: [{name: leaf, prompt: ./missing.md}]} ┃ ^"), "{dry}");
    let live = message(false);
    assert!(live.contains("task outer → leaf ([0].incoming.tasks[0])"), "{live}");
    assert!(live.contains("rows ┃ ┃ - name: outer ┃ ▶ incoming: {tasks: [{name: leaf, prompt: ./missing.md}]} ┃ ^"), "{live}");
    assert!(live.contains("The run stopped at: prompt file `./missing.md` could not be resolved: file not found"), "{live}");
    assert!(!marker.exists());
}

#[rstest::rstest]
#[case("template: {prompt: ./missing.md}\nsequence: [{name: moved}]\n", "", "root.yaml", 3, 20, &["template.prompt"])]
#[case("sequence: \"./rows::map(incoming, sequence)\"\n", "- name: outer\n  template: {prompt: ./missing.md}\n  incoming: [{name: leaf}]\n", "rows", 2, 22, &["[0]", "[0].template.prompt"])]
fn a_template_reference_points_to_its_value(#[case] fm: &str, #[case] rows: &str, #[case] file: &str,
    #[case] line: u64, #[case] column: u64, #[case] expected: &[&str],
) {
    let fixture = fixture(&doc(fm), &[("rows", rows)]);
    let result = report(&fixture, 2);
    let row = problem(&result, "sequence/missing-file");
    located(row, file, line, column);
    assert_eq!(properties(row), expected, "{row:#}");
}

#[test]
fn a_mapped_child_can_read_template_selection_data_from_its_authored_parent() {
    let source = "- name: outer\n  template: {agent: goose}\n  incoming: [{name: leaf, prompt: ./ok.md}]\n";
    let fixture = fixture(&root("./rows::map(incoming, sequence)"), &[("rows", source)]);
    let result = report(&fixture, 1);
    let row = problem(&result, "parameters/invalid-value");
    located(row, "rows", 2, 14);
    assert_eq!(properties(row), ["[0]", "[0].template.agent"], "{row:#}");
}

#[test]
fn a_template_overlay_retains_the_launch_value_position() {
    let fixture = fixture(&doc("template: {with: {timeout: bogus}}\nsequence: [{name: moved, prompt: ./ok.md}]\n"), &[]);
    let result = report(&fixture, 2);
    let row = problem(&result, "parameters/invalid-value");
    located(row, "root.yaml", 3, 28);
    assert_eq!(properties(row), ["sequence[0]"], "{row:#}");
}

#[test]
fn a_template_overlay_grammar_failure_points_to_the_written_field() {
    let fixture = fixture(&doc("template: {prompt: ./ok.md, with: 3}\nsequence: [{name: moved}]\n"), &[]);
    let result = report(&fixture, 2);
    let row = problem(&result, "lifecycle/invalid-type");
    located(row, "root.yaml", 3, 35);
    assert_eq!(properties(row), ["template.with"], "{row:#}");
}

#[rstest::rstest]
#[case("loop: {while: 'true', max: 0}", "lifecycle/invalid-value", 81, "[0].incoming.loop.max", "a loop runs at least one pass")]
#[case("start: 3", "lifecycle/invalid-type", 61, "[0].incoming.start", "takes a list of actions or a dictionary of verbs")]
fn a_selected_container_grammar_message_matches_its_authored_source(
    #[case] control: &str, #[case] code: &str, #[case] column: u64,
    #[case] property: &str, #[case] cause: &str,
) {
    let rows = format!("- name: outer\n  incoming: {{tasks: [{{name: leaf, prompt: ./ok.md}}], {control}}}\n");
    let fixture = fixture(&root("./rows::map(incoming, group)"), &[("rows", &rows)]);
    let result = report(&fixture, 2);
    let row = problem(&result, code);
    located(row, "rows", 2, column);
    assert_eq!(properties(row), [property], "{row:#}");
    let message = message(row);
    assert!(message.contains(cause), "{message}");
    assert!(!message.contains("[0].group") && !message.contains("root.yaml"), "{message}");
}

#[test]
fn a_mapped_declaration_failure_uses_the_authored_operand() {
    let rows = "- name: outer\n  sequence: [{name: leaf, prompt: ./ok.md}]\n  incoming: 3\n";
    let fixture = fixture(&root("./rows::map(incoming, template)"), &[("rows", rows)]);
    let result = report(&fixture, 2);
    let row = problem(&result, "sequence/invalid-type");
    located(row, "rows", 3, 13);
    assert_eq!(properties(row), ["[0].incoming"], "{row:#}");
    let message = message(row);
    assert!(message.contains("declaration template") && message.contains("Write it as a mapping"), "{message}");
    assert!(!message.contains("[0].template"), "{message}");
}

#[rstest::rstest]
#[case("agent", 21)]
#[case("model", 21)]
fn a_provider_hint_refusal_locates_the_effective_overlay(#[case] key: &str, #[case] column: u64) {
    let source = format!("- name: moved\n  prompt: ./ok.md\n  incoming: {{{key}: true}}\n");
    let fixture = fixture(&root("./rows::map(incoming, with)"), &[("rows", &source)]);
    let output = fixture.command().args(["sequence", "root.yaml", "--dry-run", "--json"]).output().unwrap();
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    let result: Value = serde_json::from_slice(&output.stdout).unwrap();
    let row = problem(&result, "parameters/invalid-type");
    located(row, "rows", 3, column);
    assert_eq!(properties(row), ["[0]"], "{row:#}");
    let message = message(row);
    assert!(message.contains(&format!("with.{key} must be string | string[], but it is boolean")) && !message.contains("root.yaml"), "{message}");
}

#[test]
fn launch_refusals_keep_the_overlay_supplier_of_their_setting() {
    let source = "- name: moved\n  prompt: ./prompt.md\n  incoming: {interactive: true, timeout: 20s}\n";
    let fixture = fixture(&root("./rows::map(incoming, with)"), &[
        ("rows", source), ("prompt.md", "---\nprompt: Compose me.\n---\nBody.\n"),
    ]);
    let result = report(&fixture, 2);
    let errors: Vec<_> = result["diagnostics"].as_array().unwrap().iter()
        .filter(|row| row["severity"] != "info").collect();
    assert_eq!(errors.len(), 2, "{result:#}");
    for (code, column) in [("agent/unsupported", 14), ("session/conflict", 33)] {
        let row = errors.iter().copied().find(|row| row["code"] == code).unwrap();
        located(row, "rows", 3, column);
        assert_eq!(properties(row), ["[0]"], "{row:#}");
    }
}

#[test]
fn a_computed_list_has_a_declaration_but_no_authored_row() {
    let fixture = fixture(&doc("items: [{name: moved, prompt: ./missing.md}]\nsequence: '{{ items }}'\n"), &[]);
    let result = report(&fixture, 2);
    let row = problem(&result, "sequence/missing-file");
    assert!(row["location"]["file"].as_str().is_some_and(|file| file.ends_with("root.yaml")), "{row:#}");
    assert!(row["location"].get("line").is_none() && row["location"].get("column").is_none(), "{row:#}");
    assert_eq!(properties(row), ["sequence"], "{row:#}");
}

#[test]
fn a_referenced_child_of_a_template_container_points_to_the_written_list() {
    let fixture = fixture(&doc("template: {sequence: [{name: leaf, prompt: ./missing.md}]}\nsequence: [{name: outer}]\n"), &[]);
    let result = report(&fixture, 2);
    let row = problem(&result, "sequence/missing-file");
    located(row, "root.yaml", 3, 44);
    assert_eq!(properties(row), ["sequence[0]", "template.sequence[0].prompt"], "{row:#}");
}

#[rstest::rstest]
#[case("with", "{}")]
#[case("when", "'true'")]
fn correcting_the_selected_grammar_operand_clears_its_refusal(#[case] field: &str, #[case] fixed: &str) {
    let rows = format!("- name: moved\n  prompt: ./ok.md\n  {field}: 3\n  incoming: {fixed}\n");
    let fixture = fixture(&root(&format!("./rows::map(incoming, {field})")), &[("rows", &rows)]);
    let result = report(&fixture, 0);
    assert!(result["diagnostics"].as_array().unwrap().is_empty(), "{result:#}");
}

#[test]
fn a_task_without_selection_data_produces_no_step_data_warning() {
    let fixture = fixture(&root("./rows::map(incoming, with)"), &[
        ("rows", "- name: moved\n  prompt: ./ok.md\n  incoming: {agent: goose, timeout: 20s}\n"),
    ]);
    let result = report(&fixture, 0);
    assert!(result["diagnostics"].as_array().unwrap().is_empty(), "{result:#}");
}

#[test]
fn a_repaired_template_container_previews_its_own_child() {
    let fixture = fixture(&doc("template: {sequence: [{name: leaf, prompt: ./ok.md}]}\nsequence: [{name: outer}]\n"), &[]);
    let result = report(&fixture, 0);
    assert!(result["diagnostics"].as_array().unwrap().is_empty(), "{result:#}");
}

#[rstest::rstest]
#[case("dd if=root.yaml of=marker\n", 3, 13, "[0].incoming")]
#[case("\n    - echo safe\n    - dd if=root.yaml of=marker\n", 5, 7, "[0].incoming[1]")]
fn a_mapped_shell_refusal_and_its_unchecked_row_share_the_authored_operand(
    #[case] command: &str, #[case] line: u64, #[case] column: u64, #[case] property: &str,
) {
    let source = format!("- name: moved\n  shell: echo safe\n  incoming: {command}");
    let fixture = fixture(&root("./rows::map(incoming, shell)"), &[("rows", &source)]);
    let result = report(&fixture, 2);
    let row = problem(&result, "shell/not-approved/rejected");
    located(row, "rows", line, column);
    assert_eq!(properties(row), [property], "{row:#}");
    let unchecked = result["diagnostics"].as_array().unwrap().iter()
        .find(|row| row["code"] == "dm.check.not_checked").unwrap();
    let related = &unchecked["related"][0]["source"];
    for field in ["file", "line", "column"] {
        assert_eq!(related[field], row["location"][field], "{result:#}");
    }
    assert!(!fixture.cwd().join("marker").exists());
}

#[test]
fn a_discarded_shell_command_cannot_create_a_refusal() {
    let source = "- name: moved\n  shell: dd if=root.yaml of=marker\n  incoming: echo safe\n";
    let fixture = fixture(&root("./rows::map(incoming, shell)"), &[("rows", source)]);
    let result = report(&fixture, 0);
    let rows = result["diagnostics"].as_array().unwrap();
    assert_eq!(rows.len(), 1, "{result:#}");
    assert_eq!(rows[0]["code"], "dm.check.not_checked");
    assert_eq!(properties(&rows[0]), ["[0]"]);
    assert!(!fixture.cwd().join("marker").exists());
}

#[rstest::rstest]
#[case("5", 2)]
#[case("false", 0)]
fn a_launch_schema_refusal_points_to_the_overlay_it_validated(#[case] incoming: &str, #[case] status: i32) {
    let source = format!("- name: moved\n  prompt: ./prompt.md\n  incoming: {{yolo: {incoming}}}\n");
    let fixture = fixture(&root("./rows::map(incoming, with)"), &[
        ("rows", &source), ("prompt.md", "---\nagent: goose\nyolo: true\n---\nCompose me.\n"),
    ]);
    let result = report(&fixture, status);
    if status == 2 {
        let row = problem(&result, "parameters/invalid-type");
        located(row, "rows", 3, 20);
        assert_eq!(properties(row), ["[0]"], "{row:#}");
        assert!(!row["message"].as_str().unwrap().contains("prompt.md"), "{row:#}");
    } else {
        assert!(result["diagnostics"].as_array().unwrap().is_empty(), "{result:#}");
    }
}

#[rstest::rstest]
#[case("no-such-provider", 2)]
#[case("goose", 0)]
fn an_unresolved_provider_points_to_the_overlay_it_read(#[case] incoming: &str, #[case] status: i32) {
    let source = format!("- name: moved\n  prompt: ./ok.md\n  incoming: {{agent: {incoming}}}\n");
    let fixture = fixture(&root("./rows::map(incoming, with)"), &[("rows", &source)]);
    let output = fixture.command().args(["sequence", "root.yaml", "--dry-run", "--json"]).output().unwrap();
    assert_eq!(output.status.code(), Some(status), "{output:?}");
    let result: Value = serde_json::from_slice(&output.stdout).unwrap();
    if status == 2 {
        let row = problem(&result, "agent/unknown");
        located(row, "rows", 3, 21);
        assert_eq!(properties(row), ["[0]"], "{row:#}");
    } else {
        assert!(result["diagnostics"].as_array().unwrap().is_empty(), "{result:#}");
    }
}
