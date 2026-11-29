//! A finding about a `prologue:`/`epilogue:` value cites the supplier that
//! won the key (a task's `with:`, a caller setter), never the document's
//! displaced value, in the dry run and the real run; removing the supplier
//! moves the finding back to the authored value. A section that is not a
//! string or a list keeps `dm.directive.parse_failure` and the line of its
//! key in the file that wrote it, an inline prompt's included.

use std::fs;

use serde_json::Value;

use crate::common::CliProcessFixture;

const MISSING: &str = "dm.reference.missing_transclusion";
const SHAPE: &str = "dm.directive.parse_failure";
/// The document's own `prologue:`, on line 3, which exists.
const PROMPT: &str = "---\nagent: goose\nprologue: ./old.md\n---\n\nTask body.\n";

fn stage(name: &str, files: &[(&str, &str)]) -> CliProcessFixture {
    let fixture = CliProcessFixture::named(name);
    fixture.install_fake_provider("goose");
    fs::write(fixture.cwd().join("old.md"), "# Old\n").unwrap();
    for (name, text) in files {
        fs::write(fixture.cwd().join(name), text).unwrap();
    }
    fixture
}

fn run(fixture: &CliProcessFixture, args: &[&str]) -> std::process::Output {
    fixture.command().env("FAKE_DIR", fixture.cwd().join("launches")).args(args).output().unwrap()
}

/// The one error row of a dry run of `args`.
fn dry_error(fixture: &CliProcessFixture, args: &[&str]) -> Value {
    let args: Vec<&str> = args.iter().copied().chain(["--dry-run", "--json"]).collect();
    let output = run(fixture, &args);
    let report: Value = serde_json::from_slice(&output.stdout)
        .unwrap_or_else(|err| panic!("{err}: {}", String::from_utf8_lossy(&output.stderr)));
    assert_eq!(output.status.code(), Some(2), "{report:#?}");
    assert!(!fixture.cwd().join("launches").exists(), "{report:#?}");
    let rows: Vec<&Value> =
        report["diagnostics"].as_array().unwrap().iter().filter(|row| row["severity"] == "error").collect();
    let [row] = rows.as_slice() else { panic!("{report:#?}") };
    (*row).clone()
}

/// Asserts the real run of `args` refuses before launching, its error
/// naming each of `expected`.
fn assert_live_refusal(fixture: &CliProcessFixture, args: &[&str], expected: &[&str]) {
    let output = run(fixture, args);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_ne!(output.status.code(), Some(0), "{stderr}");
    for text in expected {
        assert!(stderr.contains(text), "`{text}` in {stderr}");
    }
    assert!(!fixture.cwd().join("launches").exists(), "{stderr}");
}

fn assert_file_only(row: &Value, file: &str, supplier: &str) {
    assert_eq!(row["code"], MISSING, "{row:#?}");
    assert!(row["source"]["file"].as_str().is_some_and(|path| path.ends_with(file)), "{row:#?}");
    assert!(row["source"]["line"].is_null() && row["source"]["column"].is_null(), "{row:#?}");
    assert!(row["span"].is_null(), "no excerpt of the displaced value: {row:#?}");
    assert!(row["message"].as_str().is_some_and(|message| message.contains(supplier)), "{row:#?}");
}

fn assert_authored(row: &Value, file: &str) {
    assert_eq!(row["code"], MISSING, "{row:#?}");
    assert!(row["source"]["file"].as_str().is_some_and(|path| path.ends_with(file)), "{row:#?}");
    assert_eq!((row["source"]["line"].as_u64(), row["source"]["column"].as_u64()), (Some(3), Some(11)), "{row:#?}");
}

#[test]
fn a_task_with_section_is_cited_at_its_supplier() {
    let sequence = "---\nagent: goose\nsequence:\n  - name: one\n    prompt: ./p.md\n    with:\n      prologue: ./clip.md\n---\n";
    let fixture = stage("section-origin-task-with", &[("p.md", PROMPT), ("seq.md", sequence)]);
    let row = dry_error(&fixture, &["sequence", "seq.md"]);
    assert_file_only(&row, "p.md", "the task's `with.prologue`");
    assert_live_refusal(&fixture, &["sequence", "seq.md"], &["./clip.md"]);

    // Without the `with:`, a missing target of the document's own is at its value.
    let own = "---\nagent: goose\nprologue: ./clip.md\n---\n\nTask body.\n";
    fs::write(fixture.cwd().join("p.md"), own).unwrap();
    let plain = "---\nagent: goose\nsequence:\n  - name: one\n    prompt: ./p.md\n---\n";
    fs::write(fixture.cwd().join("seq.md"), plain).unwrap();
    assert_authored(&dry_error(&fixture, &["sequence", "seq.md"]), "p.md");
}

#[test]
fn a_setter_section_is_cited_at_its_supplier() {
    let fixture = stage("section-origin-setter", &[("doc.md", PROMPT)]);
    let row = dry_error(&fixture, &["compose", "doc.md", "prologue=./clip.md"]);
    assert_file_only(&row, "doc.md", "the command-line setter `prologue=./clip.md`");
    assert_live_refusal(&fixture, &["compose", "doc.md", "prologue=./clip.md"], &["./clip.md"]);
}

#[test]
fn an_inline_prompt_blank_section_keeps_its_code_and_line() {
    let inline = "---\nagent: goose\nprologue:\nprompt: Visible.\n---\n";
    let fixture = stage("section-origin-inline-shape", &[("inl.md", inline)]);
    let row = dry_error(&fixture, &["inline-compose", "inl.md"]);
    assert_eq!(row["code"], SHAPE, "{row:#?}");
    assert!(row["source"]["file"].as_str().is_some_and(|path| path.ends_with("inl.md")), "{row:#?}");
    assert_eq!(row["source"]["line"], 3, "{row:#?}");
    assert!(row["hint"].as_str().is_some_and(|hint| hint.contains("`prologue: []`") && !hint.contains("::file")), "{row:#?}");
    assert_live_refusal(&fixture, &["inline-compose", "inl.md"], &["invalid section value", "prologue:"]);
}
