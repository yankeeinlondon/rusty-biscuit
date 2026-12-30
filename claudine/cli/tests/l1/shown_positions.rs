//! What `claudine` prints for a person names no line, column, or offset,
//! while `--json` keeps them. Darkmatter's `shown_positions` holds the
//! template matrix; each test here proves one route of the command.

use std::process::Output;

use crate::common::{CliProcessFixture, strip_ansi};
use serde_json::Value;

fn run(name: &str, files: &[(&str, &str)], args: &[&str]) -> Output {
    let fixture = CliProcessFixture::named(name);
    fixture.seed_user_config();
    for (file, text) in files {
        std::fs::write(fixture.cwd().join(file), text).unwrap();
    }
    fixture.command().env("COLUMNS", "300").args(args).output().expect("claudine runs")
}

fn stderr(output: &Output) -> String {
    let text = strip_ansi(&String::from_utf8_lossy(&output.stderr));
    text.split_whitespace().filter(|word| *word != "┃").collect::<Vec<_>>().join(" ")
}

fn assert_no_position(text: &str) {
    for word in ["line ", "column ", "(char ", "(byte ", ".md:", ".yaml:", ".json:", ".json5:", ".jsonl:"] {
        let numbered = text.split(word).skip(1).any(|rest| rest.starts_with(|ch: char| ch.is_ascii_digit()));
        assert!(!numbered, "`{word}` is followed by a number: {text}");
    }
}

/// A live sequence shows the finding and the line naming what stopped it.
fn stopped(name: &str, data: &str, text: &str, explanation: &str) {
    let sequence = format!("---\nsequence: ./{data}\n---\nhi\n");
    let output = run(name, &[("seq.md", &sequence), (data, text)], &["sequence", "seq.md"]);
    let shown = stderr(&output);
    let (entry, footer) = shown.split_once("The run stopped at:").unwrap_or_else(|| panic!("{shown}"));
    for part in [entry, footer] {
        assert!(part.contains(explanation), "{explanation}: {part}");
    }
    assert_no_position(&shown);
}

#[test]
fn a_yaml_sequence_file_stops_the_run_without_a_position() {
    stopped("shown-yaml", "rows.yaml", "items: [1, 2\n", "did not find expected ',' or ']', while parsing a flow sequence");
}

#[test]
fn a_json_sequence_file_stops_the_run_without_a_position() {
    stopped("shown-json", "rows.json", "{\"items\": [1, 2\n", "ParsingError: ");
}

#[test]
fn a_json5_sequence_file_stops_the_run_without_a_position() {
    stopped("shown-json5", "rows.json5", "{items: [1, 2\n", "ParsingError: ");
}

#[test]
fn a_json_lines_sequence_file_stops_the_run_without_a_position() {
    stopped("shown-jsonl", "rows.jsonl", "{\"a\": 1}\n{\"a\": [1\n", "EOF while parsing a list");
}

#[test]
fn a_repeated_json_lines_key_stops_the_run_without_a_position() {
    stopped("shown-repeat", "rows.jsonl", "{\"a\": 1}\n{\"b\": 1, \"b\": 2}\n", "key");
}

/// The key is the author's text, though it reads like a position.
#[test]
fn a_repeated_key_in_the_stopping_line_is_shown_as_written() {
    let files = [("seq.md", "---\nsequence: ./rows.jsonl\n---\nhi\n"), ("rows.jsonl", "{\"x at line 7 column 8\": 1, \"x at line 7 column 8\": 2}\n")];
    let shown = stderr(&run("shown-quoted", &files, &["sequence", "seq.md"]));
    let footer = shown.split_once("The run stopped at:").unwrap_or_else(|| panic!("{shown}")).1;
    assert!(footer.contains("`x at line 7 column 8`"), "{footer}");
    assert_no_position(&footer.replace("x at line 7 column 8", ""));
}

#[test]
fn a_json_report_keeps_the_position_and_the_parsers_words() {
    let files = [("seq.md", "---\nsequence: ./rows.yaml\n---\nhi\n"), ("rows.yaml", "items: [1, 2\n")];
    let output = run("shown-report", &files, &["sequence", "--dry-run", "--json", "seq.md"]);
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    let text = report.to_string();
    assert!(text.contains("at line 2 column 1, while parsing a flow sequence at line 1 column 8"), "{report:#}");
    assert!(text.contains("\"line\":2"), "{report:#}");
}

const BROKEN: [(&str, &str); 1] = [("doc.md", "---\nagent: goose\nitems: [1, 2\n---\nhi\n")];
const FLOW: &str = "did not find expected ',' or ']', while parsing a flow sequence";

#[test]
fn a_live_composition_shows_its_frontmatter_error_without_a_position() {
    let shown = stderr(&run("shown-live", &BROKEN, &["compose", "doc.md"]));
    assert!(shown.contains(FLOW), "{shown}");
    assert_no_position(&shown);
}

#[test]
fn a_dry_run_shows_a_frontmatter_error_without_a_position() {
    let shown = stderr(&run("shown-dry", &BROKEN, &["compose", "--dry-run", "doc.md"]));
    assert!(shown.contains(FLOW), "{shown}");
    assert_no_position(&shown);
}

/// A codex home whose `config.toml` does not parse, with a provider that ends at once.
fn unreadable_default(name: &str, args: &[&str]) -> Output {
    let fixture = CliProcessFixture::named(name);
    fixture.seed_user_config();
    crate::common::write_executable(&fixture.bin_dir().join("codex"), "#!/bin/sh\nexit 0\n");
    crate::common::write(&fixture.home().join(".codex/config.toml"), "model = [\nb = 1\n");
    crate::common::write(&fixture.cwd().join("doc.md"), "---\nagent: codex\n---\nhi\n");
    fixture.command().env("COLUMNS", "300").args(args).output().expect("claudine runs")
}

#[cfg(unix)]
#[test]
fn a_dry_run_shows_an_unreadable_default_model_without_a_position() {
    let shown = stderr(&unreadable_default("shown-model-dry", &["compose", "--dry-run", "doc.md"]));
    assert!(shown.contains("(not valid TOML)"), "{shown}");
    assert_no_position(&shown);
}

#[cfg(unix)]
#[test]
fn a_launch_shows_an_unreadable_default_model_without_a_position() {
    let shown = stderr(&unreadable_default("shown-model-live", &["compose", "doc.md"]));
    assert!(shown.contains("(not valid TOML)"), "{shown}");
    assert_no_position(&shown);
}

#[cfg(unix)]
#[test]
fn a_json_report_keeps_an_unreadable_default_models_position() {
    let output = unreadable_default("shown-model-json", &["compose", "--dry-run", "--json", "doc.md"]);
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    let row = report["diagnostics"].as_array().unwrap().iter().find(|row| row["code"] == "config.provider_default_unreadable").unwrap();
    for text in [&row["message"], &row["detail"]["reason"]] {
        assert!(text.as_str().unwrap().contains("not valid TOML (line 2, column 3)"), "{row:#}");
    }
}
