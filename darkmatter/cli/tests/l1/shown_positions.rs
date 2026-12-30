//! What `md` prints for a person names no line, column, or offset, while a
//! data output keeps them. The template matrix is in the library's
//! `shown_positions`; each test here proves one route of the command.

use crate::common;

use std::process::Output;

use common::{CliProcessFixture, assert_no_written_position};
use serde_json::Value;

const EXPLANATION: &str = "did not find expected ',' or ']', while parsing a flow sequence";

fn fixture(name: &str, files: &[(&str, &str)]) -> CliProcessFixture {
    let fixture = CliProcessFixture::named(name);
    for (file, text) in files {
        fixture.write_file(format!("cwd/{file}"), text);
    }
    fixture
}

fn run(fixture: &CliProcessFixture, args: &[&str]) -> Output {
    fixture.command().args(args).output().expect("md runs")
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).split_whitespace().collect::<Vec<_>>().join(" ")
}

fn assert_shown(output: &Output, explanation: &str) {
    let text = stderr(output);
    assert!(text.contains(explanation), "{text}");
    assert_no_written_position(&text);
    let numbered = text.split(".yaml:").skip(1).any(|rest| rest.starts_with(|ch: char| ch.is_ascii_digit()));
    assert!(!numbered, "{text}");
}

/// A user configuration that is not YAML stops the command before any
/// document entry, so its text is the error itself.
fn broken_configuration(name: &str, args: &[&str]) {
    let fixture = fixture(name, &[("doc.md", "# Head\n")]);
    std::fs::write(fixture.home().join(".darkmatter.yaml"), "permissions:\n  shell-commands: [a\nx: 1\n").unwrap();
    let output = run(&fixture, args);
    assert!(!output.status.success());
    assert_shown(&output, &format!(".darkmatter.yaml: not valid YAML: {EXPLANATION}"));
}

#[test]
fn compose_shows_a_configuration_error_without_its_position() {
    broken_configuration("shown_config_compose", &["compose", "doc.md"]);
}

#[test]
fn validate_refs_shows_a_configuration_error_without_its_position() {
    broken_configuration("shown_config_refs", &["validate", "refs", "doc.md"]);
}

#[test]
fn graph_shows_a_configuration_error_without_its_position() {
    broken_configuration("shown_config_graph", &["graph", "doc.md"]);
}

#[test]
fn init_shows_a_configuration_error_without_its_position() {
    broken_configuration("shown_config_init", &["init"]);
}

#[test]
fn a_shell_refusal_shows_the_setting_without_its_position() {
    let fixture = fixture("shown_config_shell", &[("doc.md", "::shell echo hi\n")]);
    std::fs::write(fixture.home().join(".darkmatter.yaml"), "permissions:\n  network: aswk\n").unwrap();
    assert_shown(&run(&fixture, &["compose", "doc.md"]), ".darkmatter.yaml at `/permissions/network`: \"aswk\" is not one of");
}

/// The refusal quotes the YAML parser's words about the referenced file.
#[test]
fn a_shell_refusal_shows_a_broken_reference_target_without_its_position() {
    let fixture = fixture("shown_config_target", &[("doc.md", "::shell echo hi\n")]);
    std::fs::write(fixture.home().join(".darkmatter.yaml"), "permissions: ./shared.yaml\n").unwrap();
    std::fs::write(fixture.home().join("shared.yaml"), "permissions: [a\nb: 1\n").unwrap();
    assert_shown(&run(&fixture, &["compose", "doc.md"]), &format!("which is not valid YAML (not valid YAML: {EXPLANATION})"));
}

#[test]
fn a_data_output_keeps_a_configuration_errors_position_and_message() {
    let fixture = fixture("shown_config_json", &[]);
    std::fs::write(fixture.home().join(".darkmatter.yaml"), "permissions:\n  shell-commands: [a\nx: 1\n").unwrap();
    let output = run(&fixture, &["init", "--output", "json"]);
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    let record = &report["diagnostics"][0];
    assert_eq!((&record["location"]["line"], &record["location"]["column"]), (&3.into(), &2.into()), "{record:#}");
    let words = "at line 3 column 2, while parsing a flow sequence at line 2 column 19";
    assert!(record["detail"]["parser_message"].as_str().unwrap().contains(words), "{record:#}");
    assert!(record["message"].as_str().unwrap().contains(words), "{record:#}");
}

const BROKEN_DATA: [(&str, &str); 2] = [("doc.md", "{{ load_data(\"people.json5\") }}\n"), ("people.json5", "{\"items\": [1, 2\n")];

#[test]
fn compose_shows_a_data_files_parser_message_without_its_position() {
    let output = run(&fixture("shown_data", &BROKEN_DATA), &["compose", "doc.md"]);
    let text = stderr(&output);
    assert!(text.contains("array") && !text.contains("(char "), "{text}");
    assert_no_written_position(&text);
}

#[test]
fn a_data_output_keeps_a_data_files_position_and_message() {
    let output = run(&fixture("shown_data_json", &BROKEN_DATA), &["compose", "doc.md", "--output", "json"]);
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    let record = &report["diagnostics"][0];
    assert!(record["location"]["line"].is_number() && record["location"]["column"].is_number(), "{record:#}");
    for text in [&record["message"], &record["detail"]["parser_error"]] {
        assert!(text.as_str().unwrap().contains("(char "), "{record:#}");
    }
}

/// The repeated key is the author's text, though it reads like a position.
#[test]
fn a_key_the_parser_quotes_is_shown_as_written() {
    let fixture = fixture("shown_quoted_key", &[("doc.md", "---\nx at line 1 column 2: 1\nx at line 1 column 2: 2\n---\n")]);
    let text = stderr(&run(&fixture, &["compose", "doc.md"]));
    assert!(text.contains("\"x at line 1 column 2\""), "{text}");
    assert_no_written_position(&text.replace("x at line 1 column 2", ""));
}

#[test]
fn clean_shows_a_declined_cleanup_without_its_position() {
    let fixture = fixture("shown_clean", &[("doc.md", "# x\n\n::block when=\"x\"\n\n*a\n")]);
    assert_shown(&run(&fixture, &["clean", "doc.md"]), "cleanup left the document unchanged because of a malformed directive region: `::block when=\"x\"`");
}

/// The record's own text places a warning; the entry shows the file instead.
#[test]
fn a_located_warning_is_shown_without_its_position() {
    let files = [("doc.md", "###### Six\n\n::file ./kid.md\n"), ("kid.md", "# One\n\n## Two\n")];
    let output = run(&fixture("shown_warning", &files), &["compose", "doc.md"]);
    let text = stderr(&output);
    assert!(text.contains("heading/invalid-value"), "{text}");
    assert_no_written_position(&text);
}

/// The compatibility block of a schema definition error keeps its text.
#[test]
fn the_legacy_schema_block_keeps_the_parsers_position() {
    let files = [("doc.md", "---\n$schema: ./schema.yaml\n---\n"), ("schema.yaml", "$schema:\n  a: [1, 2\n")];
    let output = run(&fixture("shown_legacy", &files), &["schema", "validate", "doc.md"]);
    let text = format!("{} {}", String::from_utf8_lossy(&output.stdout), stderr(&output));
    assert!(text.contains("⤫ SchemaError") && text.contains("at line 3 column 1, while parsing a flow sequence at line 2 column 6"), "{text}");
}
