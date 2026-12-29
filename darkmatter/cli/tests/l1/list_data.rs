//! Authored lists read through `load_data` by the real `md` binary: a list
//! composes to its rendered rows, and a classified list failure reaches the JSON
//! envelope and the Markdown-mode report with its place in the list source.
//! The rendering and failure matrix lives in the library's `list_data`
//! suite; each test here spawns `md` once.

use crate::common;

use common::CliProcessFixture;
use serde_json::{Value, json};
use std::path::Path;
use std::process::Output;

fn stderr_of(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

/// How the read set and `data_location.file` name a file that exists.
fn read_entry(path: &Path) -> String {
    biscuit_file::to_forward_slash_string(&biscuit_file::canonicalize_simplified(path).expect("the file exists"))
}

/// The one JSON envelope of `md compose doc.md --output json`.
#[track_caller]
fn compose_json(fixture: &CliProcessFixture, status: i32) -> Value {
    let output = fixture.command().args(["compose", "doc.md", "--output", "json"]).output().expect("md runs");
    assert!(output.stderr.is_empty(), "{}", stderr_of(&output));
    let text = String::from_utf8_lossy(&output.stdout);
    let envelope: Value = serde_json::from_str(&text).unwrap_or_else(|error| panic!("{error}: {text}"));
    assert_eq!(output.status.code(), Some(status), "{envelope:#}");
    envelope
}

#[test]
fn a_list_composes_to_its_rendered_rows() {
    let fixture = CliProcessFixture::named("list_data_rows");
    let list = fixture.write_file(
        "cwd/roster.yaml",
        "kind: list\ntemplate:\n    slug: \"{{ kebab_case(name) }}\"\n    file: \"{{ slug }}.md\"\nlist: [Wezterm, Ghostty]\n",
    );
    fixture.write_file("cwd/doc.md", "{{ as_csv(map(load_data('./roster.yaml'), row => row.id + '=' + row.file)) }}\n");

    let envelope = compose_json(&fixture, 0);
    assert_eq!(envelope["outcome"], "success", "{envelope:#}");
    assert_eq!(envelope["document"].as_str().map(str::trim_end), Some("wezterm=wezterm.md, ghostty=ghostty.md"));
    assert_eq!(envelope["diagnostics"], json!([]), "{envelope:#}");
    assert_eq!(envelope["read_set"], json!([read_entry(&list)]), "{envelope:#}");
}

#[test]
fn an_invalid_row_reports_its_code_and_list_position() {
    let fixture = CliProcessFixture::named("list_data_invalid_row");
    let list = fixture.write_file("cwd/rows.yaml", "kind: list\nlist:\n    - a\n    - 3\n");
    fixture.write_file("cwd/doc.md", "Rows: {{ load_data('./rows.yaml') }}\n");

    let envelope = compose_json(&fixture, 1);
    assert_eq!(envelope["outcome"], "failure", "{envelope:#}");
    let records = envelope["diagnostics"].as_array().expect("diagnostics");
    assert_eq!(records.len(), 1, "{envelope:#}");
    assert_eq!(records[0]["code"], "list/invalid-type", "{envelope:#}");
    assert_eq!(
        records[0]["detail"]["data_location"],
        json!({ "file": read_entry(&list), "pointer": "/list/1", "line": 4, "column": 7 }),
        "{envelope:#}"
    );
    assert_eq!(envelope["read_set"], json!([read_entry(&list)]), "{envelope:#}");
}

/// The Markdown-mode report is the expression-failure block: it names the
/// unmet requirement's pointer in the list and the call site.
#[test]
fn an_unmet_requirement_is_reported_on_stderr() {
    let fixture = CliProcessFixture::named("list_data_requirement");
    fixture.write_file("cwd/needs.yaml", "kind: list\n$schema:\n    topic: string(required)\nlist: [a]\n");
    fixture.write_file("cwd/doc.md", "Rows: {{ load_data('./needs.yaml') }}\n");

    let output = fixture.command().args(["compose", "doc.md"]).output().expect("md runs");
    let stderr = stderr_of(&output);
    assert_eq!(output.status.code(), Some(1), "{stderr}");
    assert!(output.stdout.is_empty(), "no document: {}", String::from_utf8_lossy(&output.stdout));
    assert!(stderr.contains("A caller input does not satisfy the list's `$schema` requirements."), "{stderr}");
    assert!(stderr.contains("data: needs.yaml (/$schema/topic)"), "{stderr}");
    assert!(stderr.contains("┃ doc.md\n┃\n┃ ▶ Rows: {{ load_data("), "{stderr}");
}

/// A format 4 `acme` registration in the fixture home whose `crew` kind is
/// a list keeping its rows under `members`.
fn register_crew_list(fixture: &CliProcessFixture) {
    let crew = "\
kind: yaml-schema
$schema:
    kind: literal(crew; required)
    members: string[](required)
list-rendering:
    rows-property: members
    execution-keys: []
    reserved-keys: []
    execution-only-keys: []
    reserved-template-keys: []
";
    let bundle = crate::host_fixtures::Bundle::acme().with_format(4).with_file("schemas/crew.yaml", crew);
    for (file, text) in bundle.files_with_manifest() {
        fixture.write_file(format!("home/.acme/{file}"), &text);
    }
    fixture.write_file("home/.darkmatter.yaml", "register:\n  - ./.acme/darkmatter-host.yaml\n");
}

/// A registered list written with the built-in `list:` rows key is refused
/// at that key, with both edits in the message.
#[test]
fn rows_under_list_in_a_registered_list_kind_are_refused_at_the_key() {
    let fixture = CliProcessFixture::named("list_data_wrong_rows_key");
    register_crew_list(&fixture);
    let list = fixture.write_file("cwd/team.yaml", "kind: crew\nlist: [ada]\n");
    fixture.write_file("cwd/doc.md", "Rows: {{ load_data('./team.yaml') }}\n");

    let envelope = compose_json(&fixture, 1);
    let records = envelope["diagnostics"].as_array().expect("diagnostics");
    assert_eq!(records.len(), 1, "{envelope:#}");
    assert_eq!(records[0]["code"], "list/unknown", "{envelope:#}");
    assert_eq!(
        records[0]["detail"]["data_location"],
        json!({ "file": read_entry(&list), "pointer": "/list", "line": 2, "column": 7 }),
        "{envelope:#}"
    );
    assert_eq!(records[0]["detail"]["reason"], "wrong_rows_key", "{envelope:#}");
    assert_eq!(records[0]["detail"]["suggestion"], "members", "{envelope:#}");
    let message = records[0]["message"].as_str().unwrap_or_default();
    assert!(message.contains("Rename `list:` to `members:`") && message.contains("set `kind: list`"), "{envelope:#}");
}
