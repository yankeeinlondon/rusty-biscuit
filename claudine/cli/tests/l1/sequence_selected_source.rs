//! Selected task rows keep their physical address through execution.

use std::fs;
use std::process::Output;

use serde_json::{Value, json};

use crate::common::{CliProcessFixture, strip_ansi};

fn write(fixture: &CliProcessFixture, file: &str, text: impl AsRef<[u8]>) {
    let path = fixture.cwd().join(file);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn run(fixture: &CliProcessFixture, root: &str) -> Output {
    let output = fixture.command().args(["sequence", "--goose", "--yolo"]).arg(root).output().unwrap();
    assert!(!fixture.audio_spool().exists());
    output
}

fn stderr(output: &Output) -> String {
    strip_ansi(&String::from_utf8_lossy(&output.stderr)).split_whitespace().collect::<Vec<_>>().join(" ")
}

fn assert_runs(fixture: &CliProcessFixture, output: &Output, trace: &[&str]) {
    assert_eq!(output.status.code(), Some(0), "{}", stderr(output));
    assert_eq!(fs::read_to_string(fixture.cwd().join("ran.trace")).unwrap().lines().collect::<Vec<_>>(), trace);
}

/// A selected row's implicit relative write lands beside the selected file.
fn assert_runs_beside(fixture: &CliProcessFixture, output: &Output, dir: &str) {
    assert_eq!(output.status.code(), Some(0), "{}", stderr(output));
    assert_eq!(fs::read_to_string(fixture.cwd().join(dir).join("ran.trace")).unwrap().trim(), "ran");
    assert!(!fixture.cwd().join("ran.trace").exists());
}

fn append() -> Value {
    json!({"name": "inner", "side_effect": {"append_line": ["ran.trace", "ran"]}})
}

fn selected_fixture(ext: &str, option: Value) -> CliProcessFixture {
    let fixture = CliProcessFixture::named("selected-sequence-source");
    let mut row = option;
    row["label"] = json!("fan");
    let (text, offset) = match ext {
        "yaml" => (format!("items:\n  - {row}\n"), " -> items"),
        "json" => (json!({"items": [row]}).to_string(), " -> items"),
        "json5" => (format!("// rows\n{{ items: [{row},], }}\n"), " -> items"),
        "md" => (format!("---\nitems:\n  - {row}\n---\n"), " -> items"),
        "jsonl" | "ndjson" => (format!("\n{row}\n"), ""),
        _ => unreachable!("unsupported fixture format"),
    };
    write(&fixture, &format!("tasks.{ext}"), text);
    write(&fixture, "root.yaml", format!("sequence: 'tasks.{ext}{offset}::name(label)'\n"));
    fixture
}

macro_rules! source_cases {
    ($($module:ident: $extension:literal),+ $(,)?) => {$(
        mod $module {
            use super::*;

            #[test]
            fn inline_sequence() {
                let fixture = selected_fixture($extension, json!({"sequence": [append()]}));
                assert_runs(&fixture, &run(&fixture, "root.yaml"), &["ran"]);
            }

            #[test]
            fn sequence_reference() {
                let fixture = selected_fixture($extension, json!({"sequence": "./child.yaml"}));
                write(&fixture, "child.yaml", json!({"kind": "sequence", "sequence": [append()]}).to_string());
                assert_runs(&fixture, &run(&fixture, "root.yaml"), &["ran"]);
            }

            #[test]
            fn prompt_dispatch() {
                let fixture = selected_fixture($extension, json!({"prompt": "./child.yaml"}));
                write(&fixture, "child.yaml", json!({"kind": "sequence", "sequence": [append()]}).to_string());
                assert_runs(&fixture, &run(&fixture, "root.yaml"), &["ran"]);
            }

            #[test]
            fn inline_group() {
                let fixture = selected_fixture($extension, json!({"group": {"name": "group", "tasks": [append()]}}));
                assert_runs(&fixture, &run(&fixture, "root.yaml"), &["ran"]);
            }

            #[test]
            fn standalone_task() {
                let fixture = selected_fixture($extension, json!({"task": "./task.yaml"}));
                write(&fixture, "task.yaml", json!({"kind": "task", "sequence": [append()]}).to_string());
                assert_runs(&fixture, &run(&fixture, "root.yaml"), &["ran"]);
            }

            #[test]
            fn direct_side_effect() {
                let fixture = selected_fixture($extension, append());
                assert_runs(&fixture, &run(&fixture, "root.yaml"), &["ran"]);
            }
        }
    )+};
}

source_cases!(yaml: "yaml", json: "json", json5: "json5", markdown: "md", jsonl: "jsonl", ndjson: "ndjson");

#[test]
fn whole_yaml_sequence() {
    let fixture = CliProcessFixture::named("whole-formal-sequence");
    write(&fixture, "root.yaml", format!("kind: sequence\nsequence:\n  - {{name: fan, sequence: [{}]}}\n", append()));
    assert_runs(&fixture, &run(&fixture, "root.yaml"), &["ran"]);
}

#[test]
fn whole_json_sequence() {
    let fixture = CliProcessFixture::named("whole-formal-sequence");
    write(&fixture, "root.yaml", "sequence: './tasks.json'\n");
    write(&fixture, "tasks.json", json!({"kind": "sequence", "sequence": [{"name": "fan", "sequence": [append()]}]}).to_string());
    assert_runs(&fixture, &run(&fixture, "root.yaml"), &["ran"]);
}

#[test]
fn blank_jsonl_line_does_not_shift_group_address() {
    let fixture = CliProcessFixture::named("edited-jsonl-group");
    write(&fixture, "root.yaml", "sequence: 'tasks.jsonl::name(label)'\n");
    let edit = json!({"label": "edit", "side_effect": {"append_line": ["tasks.jsonl", ""]}});
    let group = json!({"label": "fan", "group": {"name": "fan", "tasks": [append()]}});
    write(&fixture, "tasks.jsonl", format!("{edit}\n\n{group}\n"));
    assert_runs(&fixture, &run(&fixture, "root.yaml"), &["ran"]);
}

#[test]
fn selected_declaration_is_read_before_initialize() {
    let fixture = CliProcessFixture::named("edited-selected-declaration");
    write(&fixture, "root.yaml", "sequence: './tasks.yaml -> items'\n");
    write(&fixture, "tasks.yaml", format!(r#"items:
  - name: edit
    side_effect: {{ append_line: [tasks.yaml, '    $schema: {{rank: "number(max(0))"}}'] }}
  - name: fan
    with: {{rank: 1}}
    initialize: [{{append_line: [initialized.trace, ran]}}]
    sequence: [{}]
"#, append()));
    let output = run(&fixture, "root.yaml");
    assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
    let diagnostic = stderr(&output);
    assert!(diagnostic.contains("parameters/invalid-value") && diagnostic.contains("greater than the maximum of 0"), "{diagnostic}");
    assert!(diagnostic.contains("items[1]") && diagnostic.contains("tasks.yaml"), "{diagnostic}");
    assert!(!fixture.cwd().join("initialized.trace").exists());
    assert!(!fixture.cwd().join("ran.trace").exists());
}

#[test]
fn selected_schema_reference_uses_the_selected_files_directory() {
    let fixture = CliProcessFixture::named("selected-schema-relative-resolution");
    write(&fixture, "root.yaml", "sequence: './data/tasks.yaml -> items'\n");
    write(&fixture, "schema.yaml", "$schema: {rank: 'number(max(0))'}\n");
    write(&fixture, "data/schema.yaml", "$schema: {rank: 'number(min(1))'}\n");
    write(&fixture, "data/tasks.yaml", format!(r#"items:
  - name: fan
    with: {{rank: 1}}
    $schema: ./schema.yaml
    sequence: [{}]
"#, append()));
    assert_runs_beside(&fixture, &run(&fixture, "root.yaml"), "data");
}

#[test]
fn selected_reread_keeps_frozen_children() {
    let fixture = CliProcessFixture::named("edited-selected-roster");
    write(&fixture, "root.yaml", "sequence: './tasks.yaml -> items'\n");
    write(&fixture, "tasks.yaml", format!(r#"items:
  - name: edit
    side_effect: {{ append_line: [tasks.yaml, '      - {{name: added, side_effect: {{append_line: [ran.trace, added]}}}}'] }}
  - name: fan
    sequence:
      - {}
"#, append()));
    assert_runs(&fixture, &run(&fixture, "root.yaml"), &["ran"]);
}

#[test]
fn selected_reread_refuses_a_new_shell() {
    let fixture = CliProcessFixture::named("edited-selected-shell");
    write(&fixture, "root.yaml", "sequence: './tasks.yaml -> items'\n");
    write(&fixture, "tasks.yaml", format!(r#"items:
  - name: edit
    side_effect: {{ append_line: [tasks.yaml, '      - {{name: added, shell: "echo new shell"}}'] }}
  - name: fan
    sequence:
      - {}
"#, append()));
    let output = run(&fixture, "root.yaml");
    assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
    let diagnostic = stderr(&output);
    assert!(diagnostic.replace("┃ ", "").contains("The shell command `echo new shell` first appeared after sequence approval closed"), "{diagnostic}");
    assert!(!fixture.cwd().join("ran.trace").exists());
}

#[test]
fn projection_maps_the_executable_at_each_depth() {
    let fixture = CliProcessFixture::named("mapped-sequence-executable");
    write(&fixture, "root.yaml", "sequence: './tasks.yaml -> items::map(steps,sequence)'\n");
    let selected = json!({"name": "fan", "steps": [{"name": "nested", "sequence": [append()]}]});
    write(&fixture, "tasks.yaml", format!("items:\n  - {selected}\n"));
    assert_runs(&fixture, &run(&fixture, "root.yaml"), &["ran"]);
}

#[test]
fn selected_reference_uses_the_selected_files_directory() {
    let fixture = CliProcessFixture::named("selected-sequence-relative-resolution");
    write(&fixture, "root.yaml", "sequence: './data/tasks.yaml -> items'\n");
    write(&fixture, "data/tasks.yaml", "items:\n  - {name: fan, sequence: './child.yaml'}\n");
    write(&fixture, "child.yaml", json!({"kind": "sequence", "sequence": []}).to_string());
    write(&fixture, "data/child.yaml", json!({"kind": "sequence", "sequence": [append()]}).to_string());
    assert_runs_beside(&fixture, &run(&fixture, "root.yaml"), "data");
}

#[test]
fn nested_selection_keeps_its_own_reference_directory() {
    let fixture = CliProcessFixture::named("nested-selection-relative-resolution");
    write(&fixture, "root.yaml", "kind: sequence\nsequence:\n  - {name: out, sequence: './data/tasks.yaml -> items'}\n");
    write(&fixture, "data/tasks.yaml", "items:\n  - {name: fan, sequence: './child.yaml'}\n");
    write(&fixture, "child.yaml", "kind: sequence\nsequence: []\nstart: [{stdout: incorrect}]\n");
    write(&fixture, "data/child.yaml", "kind: sequence\nsequence: []\nstart: [{stdout: correct}]\n");
    let output = run(&fixture, "root.yaml");
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(String::from_utf8_lossy(&output.stdout).trim(), "correct");
}

#[test]
fn selected_group_leg_keeps_its_address() {
    let fixture = selected_fixture("jsonl", json!({"group": {
        "name": "fan", "tasks": [{"name": "leg", "sequence": [append()]}]
    }}));
    assert_runs(&fixture, &run(&fixture, "root.yaml"), &["ran"]);
}

#[test]
fn selected_groups_reread_when_their_data_file_changes() {
    let fixture = CliProcessFixture::named("edited-selected-group");
    write(&fixture, "root.yaml", "sequence: './tasks.yaml -> items'\n");
    write(&fixture, "tasks.yaml", format!(r#"items:
  - name: edit
    side_effect: {{ append_line: [tasks.yaml, '      start: [{{append_line: [ran.trace, refreshed]}}]'] }}
  - name: fan
    group:
      name: fan
      tasks: [{}]
"#, append()));
    assert_runs(&fixture, &run(&fixture, "root.yaml"), &["refreshed", "ran"]);
}

#[test]
fn selected_group_start_reads_refreshed_variables() {
    let fixture = CliProcessFixture::named("selected-group-variables");
    write(&fixture, "root.yaml", "sequence: './tasks.yaml -> items'\n");
    write(&fixture, "tasks.yaml", format!(r#"items:
  - name: edit
    side_effect: {{ append_line: [tasks.yaml, '      variables: {{marker: refreshed}}'] }}
  - name: fan
    group:
      name: fan
      start: [{{append_line: [ran.trace, '{{{{ group.marker }}}}']}}]
      tasks: [{}]
"#, append()));
    assert_runs(&fixture, &run(&fixture, "root.yaml"), &["refreshed", "ran"]);
}

macro_rules! deferred_cases {
    ($($test:ident: $field:literal),+ $(,)?) => {$(
        #[test]
        fn $test() {
            let fixture = CliProcessFixture::named("deferred-selected-executable");
            write(&fixture, "root.yaml", "sequence: './tasks.yaml -> items'\n");
            write(&fixture, "tasks.yaml", concat!(
                "items:\n",
                "  - {name: decide, side_effect: {set: {target: './child.yaml'}}}\n",
                "  - {name: fan, ", $field, ": '{{ target }}'}\n",
            ));
            write(&fixture, "child.yaml", json!({"kind": "sequence", "sequence": [append()]}).to_string());
            assert_runs(&fixture, &run(&fixture, "root.yaml"), &["ran"]);
        }
    )+};
}

deferred_cases!(deferred_sequence: "sequence", deferred_prompt: "prompt");

#[test]
fn expression_tasks_use_their_frozen_row_values() {
    let fixture = CliProcessFixture::named("computed-sequence-source");
    write(&fixture, "root.yaml", format!(r#"kind: sequence
rows:
  - {{name: edit, side_effect: {{set: {{rows: []}}}}}}
  - name: fan
    sequence:
      - {{name: nested, sequence: [{}]}}
sequence: '{{{{ rows }}}}'
"#, append()));
    assert_runs(&fixture, &run(&fixture, "root.yaml"), &["ran"]);
}

macro_rules! expression_cases {
    ($($test:ident: $row:expr),+ $(,)?) => {$(
        #[test]
        fn $test() {
            let fixture = CliProcessFixture::named("computed-sequence-source");
            let row = $row;
            write(&fixture, "root.yaml", format!("kind: sequence\nrows: [{row}]\nsequence: '{{{{ rows }}}}'\n"));
            write(&fixture, "child.yaml", json!({"kind": "sequence", "sequence": [append()]}).to_string());
            assert_runs(&fixture, &run(&fixture, "root.yaml"), &["ran"]);
        }
    )+};
}

expression_cases!(
    expression_sequence_reference: json!({"name": "fan", "sequence": "./child.yaml"}),
    expression_prompt_dispatch: json!({"name": "fan", "prompt": "./child.yaml"}),
    expression_group_leg: json!({
        "name": "outer", "group": {"name": "outer", "tasks": [{"name": "leg", "sequence": [append()]}]}
    }),
);
