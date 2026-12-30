//! `md schema validate` against Darkmatter's baseline lifecycle action
//! types: the tolerant-parsing cases of `md compose`, judged by the schema.
//! An action `md` does not run (`say`) passes untyped, while a malformed
//! supported action and a forbidden one are schema errors at their event.

use crate::common;
use crate::common::CliProcessFixture;
use serde_json::Value;

/// The file record `md schema validate --output json` writes for one
/// document whose frontmatter is `frontmatter`, and the exit status.
fn validate(name: &str, frontmatter: &str) -> (Option<i32>, Value) {
    let fixture = CliProcessFixture::named(name);
    fixture.write_file("cwd/doc.md", &format!("---\n{frontmatter}---\nBody\n"));
    let output = fixture
        .command()
        .args(["schema", "validate", "--output", "json", "doc.md"])
        .output()
        .expect("md runs");
    (output.status.code(), common::schema_validate_record(&output.stdout))
}

/// The JSON pointers of the record's problems.
fn problem_paths(record: &Value) -> Vec<String> {
    record["problems"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|problem| problem["path"].as_str().map(str::to_string))
        .collect()
}

fn assert_valid(name: &str, frontmatter: &str) {
    let (status, record) = validate(name, frontmatter);
    assert_eq!(record["valid"], Value::Bool(true), "{frontmatter}{record}");
    assert_eq!(status, Some(0), "{record}");
}

/// Invalid, with at least one problem under `event`'s pointer.
fn assert_error_at(name: &str, frontmatter: &str, event: &str) {
    let (status, record) = validate(name, frontmatter);
    assert_eq!(record["valid"], Value::Bool(false), "{frontmatter}{record}");
    assert_eq!(status, Some(1), "{record}");
    let pointer = format!("/{event}");
    let paths = problem_paths(&record);
    assert!(
        paths.iter().any(|path| path == &pointer || path.starts_with(&format!("{pointer}/"))),
        "a problem at `{event}`: {paths:?} {record}"
    );
}

#[test]
fn another_hosts_verb_in_composed_passes_untyped() {
    assert_valid("fallback-say", "composed:\n  - say: hi\n");
}

#[test]
fn a_malformed_info_long_form_in_composed_is_a_schema_error_at_composed() {
    assert_error_at("fallback-info-long", "composed:\n  - info: { text: hi, bogus: 1 }\n", "composed");
}

#[test]
fn a_shell_in_initialize_is_a_schema_error_at_initialize() {
    assert_error_at("fallback-initialize-shell", "initialize:\n  - shell: \"echo hi\"\n", "initialize");
}

#[test]
fn a_short_form_info_in_composed_is_valid() {
    assert_valid("fallback-info-short", "composed:\n  - info: hi\n");
}

/// A lifecycle call scalar the schema refuses is reported as the lifecycle
/// classifies it, as `md compose` reports it: the registered expression code
/// at the offending operand, in the data record and the text report alike.
#[test]
fn lifecycle_call_form_schema_validate_reports_a_refused_call_at_its_operand() {
    let fixture = CliProcessFixture::named("lifecycle-call-form-validate");
    fixture.write_file("cwd/x.md", "---\nvalue: 1\n---\n");
    fixture.write_file("cwd/doc.md", "---\ncomposed:\n  - merge_frontmatter('./x.md', 5)\n---\nBody\n");
    let json = fixture.command().args(["schema", "validate", "--output", "json", "doc.md"]).output().expect("md runs");
    assert_eq!(json.status.code(), Some(1));
    let record = common::schema_validate_record(&json.stdout);
    let problems = record["problems"].as_array().expect("problems");
    assert_eq!(problems.len(), 1, "{record}");
    // `  - merge_frontmatter('./x.md', ` is 32 characters: the operand is column 33.
    let problem = &problems[0];
    assert_eq!(
        (&problem["code"], &problem["path"], &problem["line"], &problem["column"]),
        (&Value::from("expression/arguments/invalid-type"), &Value::from("/composed/0"), &Value::from(3), &Value::from(33)),
        "{record}"
    );
    assert_eq!(problem["detail"]["name"], "merge_frontmatter", "{record}");

    let text = fixture.command().args(["schema", "validate", "--output", "plain", "doc.md"]).output().expect("md runs");
    assert_eq!(text.status.code(), Some(1));
    let text = String::from_utf8_lossy(&text.stdout);
    assert!(text.contains("[expression/arguments/invalid-type]"), "{text}");
    common::assert_report_marks(&text, "---\ncomposed:\n  - merge_frontmatter('./x.md', 5)\n---\nBody\n", 3, 33);
}

/// Every refused call scalar gets its own classified row, across events and
/// within one: no second refused call keeps a `parameters/*` problem at its
/// scalar's start.
#[test]
fn lifecycle_call_form_schema_validate_reports_every_refused_call() {
    let fixture = CliProcessFixture::named("lifecycle-call-form-validate-many");
    fixture.write_file("cwd/x.md", "---\nvalue: 1\n---\n");
    fixture.write_file(
        "cwd/doc.md",
        "---\ncomposed:\n  - merge_frontmatter('./x.md', 5)\n  - warn(keys(true))\nfailed:\n  - keys(true)\n---\nBody\n",
    );
    let json = fixture.command().args(["schema", "validate", "--output", "json", "doc.md"]).output().expect("md runs");
    assert_eq!(json.status.code(), Some(1));
    let record = common::schema_validate_record(&json.stdout);
    let rows: Vec<_> = record["problems"]
        .as_array()
        .expect("problems")
        .iter()
        .map(|problem| (problem["path"].clone(), problem["code"].clone(), problem["line"].clone(), problem["column"].clone()))
        .collect();
    let invalid = Value::from("expression/arguments/invalid-type");
    // Columns: `  - merge_frontmatter('./x.md', ` is 32 characters, `  - warn(keys(` 14, `  - keys(` 9.
    assert_eq!(
        rows,
        [
            (Value::from("/composed/0"), invalid.clone(), Value::from(3), Value::from(33)),
            (Value::from("/composed/1"), invalid.clone(), Value::from(4), Value::from(15)),
            (Value::from("/failed/0"), invalid, Value::from(6), Value::from(10)),
        ],
        "{record}"
    );
}
