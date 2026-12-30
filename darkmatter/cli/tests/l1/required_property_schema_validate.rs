//! `md schema validate` on a document the registered `claudine` host runs as
//! an agent prompt: the default view checks it as a caller launches it, so a
//! required property due only at completion is at most an
//! `output/required-property` warning; `--composed` checks the stored values
//! as a finished artifact. Ordinary Markdown, YAML documents, and another
//! host's documents keep their existing verdict.
//!
//! Each test installs a stand-in host bundle (the shared host fixture's
//! `acme` bundle, renamed, with triggers at Claudine's prompt bundle paths)
//! in its own fixture home, and writes its documents to its own working
//! directory.

use crate::common::{self, CliProcessFixture, write};
use crate::host_fixtures::{Bundle, MANIFEST_NAME};
use serde_json::Value;
use std::path::PathBuf;

/// Selects a `compose` prompt: any document that names an `agent`.
const COMPOSE_TRIGGER: &str = "kind: schema-trigger\nmatch:\n    agent: string(required)\n";
/// Selects an inline prompt: any document with a `prompt` string.
const INLINE_TRIGGER: &str = "kind: schema-trigger\nmatch:\n    prompt: string(required)\n";

/// A prompt whose `spec` the caller must supply at launch and whose `ticket`
/// is due at completion; `ticket` is declared on line 6.
const PROMPT: &str = "---\nagent: claude\n$schema:\n  agent: string\n  spec: string(required; eager)\n  ticket: string(required)\n---\nReview it.\n";
const TICKET_LINE: u64 = 6;
const SPEC: &str = "spec: the spec\n";

/// A fixture whose home registers `host`, a bundle carrying the prompt
/// triggers at Claudine's bundle paths.
fn fixture(host: &str) -> CliProcessFixture {
    let process = CliProcessFixture::new();
    Bundle::acme_named(host)
        .with_file("schemas/composition.yaml", COMPOSE_TRIGGER)
        .with_file("schemas/inline-composition.yaml", INLINE_TRIGGER)
        .write_to(&process.home().join(".host"));
    write(&process.home().join(".darkmatter.yaml"), &format!("register:\n  - ./.host/{MANIFEST_NAME}\n"));
    process
}

/// `PROMPT` with `extra` added to its frontmatter, written to `name`.
fn prompt(process: &CliProcessFixture, name: &str, extra: &str) -> PathBuf {
    document(process, name, &PROMPT.replacen("agent: claude\n", &format!("agent: claude\n{extra}"), 1))
}

fn document(process: &CliProcessFixture, name: &str, text: &str) -> PathBuf {
    let path = process.cwd().join(name);
    write(&path, text);
    path
}

/// One `md schema validate` run without the baseline (no row depends on it).
fn run(process: &CliProcessFixture, args: &[&str]) -> std::process::Output {
    process
        .command()
        .args(["schema", "validate", "--disable", "baseline-schema"])
        .args(args)
        .output()
        .expect("md runs")
}

fn run_json(process: &CliProcessFixture, args: &[&str]) -> (Option<i32>, Value) {
    let mut all = vec!["--output", "json"];
    all.extend_from_slice(args);
    let output = run(process, &all);
    (output.status.code(), common::schema_validate_record(&output.stdout))
}

/// The record's warnings with the registered `code`.
fn warnings<'a>(record: &'a Value, code: &str) -> Vec<&'a Value> {
    record["warnings"].as_array().map_or_else(Vec::new, |rows| rows.iter().filter(|row| row["code"] == code).collect())
}

fn problem_properties(record: &Value) -> Vec<&str> {
    record["problems"].as_array().expect("problems").iter().filter_map(|problem| problem["property"].as_str()).collect()
}

#[test]
fn required_property_schema_validate_warns_for_a_deferred_property_and_succeeds() {
    let process = fixture("claudine");
    let path = prompt(&process, "doc.md", "");

    let (code, record) = run_json(&process, &[path.to_str().unwrap()]);

    assert_eq!(code, Some(0), "warnings never fail the run: {record}");
    assert_eq!(record["valid"], true, "{record}");
    assert!(record["problems"].as_array().unwrap().is_empty(), "no generic missing finding: {record}");
    let completion = warnings(&record, "output/required-property");
    assert_eq!(completion.len(), 1, "{record}");
    assert_eq!(completion[0]["detail"], serde_json::json!({ "property": "ticket", "problem": "missing", "certainty": "possible" }));
    assert_eq!(completion[0]["severity"], "warn", "{record}");
    assert_eq!(completion[0]["location"]["line"].as_u64(), Some(TICKET_LINE), "at the declaration: {record}");
    assert!(completion[0]["message"].as_str().unwrap().contains("`ticket` may be missing at completion"), "{record}");
    let caller = warnings(&record, "parameters/missing");
    assert_eq!(caller.len(), 1, "the eager input is the caller's to supply: {record}");
    assert_eq!(caller[0]["detail"]["property"], "/spec", "{record}");
    assert_eq!(caller[0]["severity"], "warn", "{record}");

    let output = run(&process, &[path.to_str().unwrap()]);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(0), "{stdout}");
    assert!(stdout.contains("[output/required-property]"), "{stdout}");
    common::assert_report_marks(&stdout, &std::fs::read_to_string(&path).unwrap(), TICKET_LINE as usize, 3);
    assert!(stdout.contains("[parameters/missing]"), "{stdout}");
    // The missing input is shown at its declaration, never at the mapping's
    // first line, where its record is placed.
    common::assert_report_marks(&stdout, &std::fs::read_to_string(&path).unwrap(), 5, 3);
    assert!(!stdout.contains("▶ agent:"), "{stdout}");
}

/// The data output of a prompt's warnings and of a refused setter both
/// conform to the published `md schema validate` output contract.
#[test]
fn required_property_schema_validate_data_output_conforms_to_its_contract() {
    let contract = common::output_schema(include_str!("../../schemas/output/schema-validate.yaml")).expect("the output schema parses");
    let process = fixture("claudine");
    let path = prompt(&process, "doc.md", "");

    let output = run(&process, &["--output", "json", path.to_str().unwrap()]);
    assert_eq!(output.status.code(), Some(0), "{}", String::from_utf8_lossy(&output.stderr));
    let report: Value = serde_json::from_slice(&output.stdout).expect("one JSON report");
    assert_eq!(report["files"][0]["warnings"].as_array().map(Vec::len), Some(2), "both prompt warnings: {report}");
    if let Err(failure) = contract.validate_strict(&report) {
        panic!("{failure:?}\n{report:#}");
    }

    let refused = prompt(&process, "refused.md", SPEC);
    let output = run(&process, &["--composed", "--output", "json", refused.to_str().unwrap(), "ticket=T-1"]);
    assert_eq!(output.status.code(), Some(2), "{}", String::from_utf8_lossy(&output.stderr));
    let report: Value = serde_json::from_slice(&output.stdout).expect("one JSON report");
    if let Err(failure) = contract.validate_strict(&report) {
        panic!("{failure:?}\n{report:#}");
    }
}

#[test]
fn required_property_schema_validate_counts_an_assignment_as_supplied() {
    let process = fixture("claudine");
    let path = prompt(&process, "doc.md", SPEC);

    let (code, record) = run_json(&process, &[path.to_str().unwrap(), "ticket=T-1"]);

    assert_eq!(code, Some(0), "{record}");
    assert_eq!(record["valid"], true, "{record}");
    assert!(record.get("warnings").is_none(), "a supplied value leaves nothing to report: {record}");
}

#[test]
fn required_property_schema_validate_composed_judges_the_stored_artifact() {
    let process = fixture("claudine");
    let missing = prompt(&process, "missing.md", SPEC);
    let invalid = prompt(&process, "invalid.md", &format!("{SPEC}ticket: 5\n"));
    let finished = prompt(&process, "finished.md", &format!("{SPEC}ticket: T-1\n"));

    let (code, record) = run_json(&process, &["--composed", missing.to_str().unwrap()]);
    assert_eq!(code, Some(1), "{record}");
    assert_eq!(problem_properties(&record), ["ticket"], "{record}");
    assert!(warnings(&record, "output/required-property").is_empty(), "no completion analysis: {record}");

    let (code, record) = run_json(&process, &["--composed", invalid.to_str().unwrap()]);
    assert_eq!(code, Some(1), "{record}");
    let problem = &record["problems"][0];
    assert_eq!(problem["path"], "/ticket", "{record}");
    assert_eq!(problem["kind"], "type", "{record}");

    let (code, record) = run_json(&process, &["--composed", finished.to_str().unwrap()]);
    assert_eq!(code, Some(0), "{record}");
    assert_eq!(record["valid"], true, "{record}");
}

#[test]
fn required_property_schema_validate_refuses_an_assignment_with_composed() {
    let process = fixture("claudine");
    let path = prompt(&process, "doc.md", SPEC);

    let output = run(&process, &["--composed", "--output", "json", path.to_str().unwrap(), "ticket=T-1"]);
    assert_eq!(output.status.code(), Some(2), "{}", String::from_utf8_lossy(&output.stderr));
    let report: Value = serde_json::from_slice(&output.stdout).expect("one JSON report");
    assert_eq!(report["files"], serde_json::json!([]), "nothing was validated: {report}");
    let refusal = &report["diagnostics"][0];
    assert_eq!(refusal["code"], "parameters/invalid-value", "{report}");
    assert_eq!(refusal["detail"]["reason"], "composed_setter", "{report}");
    assert_eq!(refusal["detail"]["property"], "ticket", "{report}");
    assert_eq!(refusal["detail"]["setter_argument"], "ticket=T-1", "{report}");
    assert!(refusal["message"].as_str().unwrap().contains("a setter cannot supply `ticket`"), "{report}");

    let output = run(&process, &["--composed", path.to_str().unwrap(), "ticket=T-1"]);
    let stderr = common::unwrapped(&String::from_utf8_lossy(&output.stderr));
    assert_eq!(output.status.code(), Some(2), "{stderr}");
    assert!(stderr.contains("parameters/invalid-value"), "{stderr}");
    assert!(stderr.contains("a setter cannot supply"), "{stderr}");
}

#[test]
fn required_property_schema_validate_keeps_other_documents_unchanged() {
    let process = fixture("claudine");
    // No `agent`: an ordinary Markdown document, judged as before with and
    // without `--composed`, assignments included.
    let ordinary = document(&process, "notes.md", "---\n$schema:\n  ticket: string(required)\n---\nNotes.\n");
    for args in [vec![ordinary.to_str().unwrap()], vec!["--composed", ordinary.to_str().unwrap(), "title=x"]] {
        let (code, record) = run_json(&process, &args);
        assert_eq!(code, Some(1), "{args:?}: {record}");
        assert_eq!(problem_properties(&record), ["ticket"], "{args:?}: {record}");
    }

    let yaml = document(&process, "data.yaml", "$schema:\n  ticket: string(required)\nagent: claude\n");
    let (code, record) = run_json(&process, &[yaml.to_str().unwrap()]);
    assert_eq!(code, Some(1), "{record}");
    assert_eq!(problem_properties(&record), ["ticket"], "{record}");
    let output = run(&process, &["--composed", yaml.to_str().unwrap(), "ticket=T-1"]);
    assert_eq!(output.status.code(), Some(2), "the YAML assignment restriction stands");
    assert!(String::from_utf8_lossy(&output.stderr).contains("cannot be used with a YAML document"));
}

#[test]
fn required_property_schema_validate_keeps_another_hosts_prompt_unchanged() {
    let process = fixture("acme");
    let path = prompt(&process, "doc.md", SPEC);

    let (code, record) = run_json(&process, &[path.to_str().unwrap()]);

    assert_eq!(code, Some(1), "another host's document is not a Claudine prompt: {record}");
    assert_eq!(problem_properties(&record), ["ticket"], "{record}");
    assert!(warnings(&record, "output/required-property").is_empty(), "{record}");
}

#[test]
fn required_property_schema_validate_help_describes_composed() {
    use clap::CommandFactory as _;
    let command = darkmatter_cli::args::Cli::command();
    let validate = command
        .find_subcommand("schema")
        .and_then(|schema| schema.find_subcommand("validate"))
        .expect("`md schema validate` exists");
    let composed = validate.get_arguments().find(|argument| argument.get_id() == "composed").expect("`--composed` is declared");
    assert_eq!(composed.get_long(), Some("composed"));
    let help = composed.get_help().expect("help text").to_string();
    assert!(help.contains("finished artifact") && help.contains("recognized Claudine prompt"), "{help}");
}

/// A union prompt whose `mode: a` arm demands `revision`; `extra` follows.
fn union_prompt(process: &CliProcessFixture, name: &str, extra: &str) -> PathBuf {
    let text = format!(
        "---\nagent: claude\n$schema:\n  - agent: string\n    mode: literal(a)\n    revision: string(required)\n  - agent: string\n    mode: literal(b)\n    note: string\nmode: a\n{extra}---\nReview it.\n"
    );
    document(process, name, &text)
}

#[test]
fn required_property_schema_validate_keeps_an_arm_a_lifecycle_write_can_select() {
    let process = fixture("claudine");
    let written = union_prompt(&process, "written.md", "initialize:\n  - set: { mode: b }\n");
    let unwritten = union_prompt(&process, "unwritten.md", "");

    let (code, record) = run_json(&process, &[written.to_str().unwrap()]);
    assert_eq!(code, Some(0), "{record}");
    assert!(warnings(&record, "output/required-property").is_empty(), "arm b stays viable: {record}");

    let (code, record) = run_json(&process, &[unwritten.to_str().unwrap()]);
    assert_eq!(code, Some(0), "{record}");
    let completion = warnings(&record, "output/required-property");
    assert_eq!(completion.len(), 1, "control: arm a alone demands `revision`: {record}");
    assert_eq!(completion[0]["detail"]["property"], "revision", "{record}");
}

/// A completion warning is placed at the property's authored declaration
/// whatever shape `$schema` takes: the supporting alternative's key in a root
/// union, or the `$schema` reference with the referenced file's declaration
/// related to it.
#[test]
fn required_property_schema_validate_locates_referenced_and_union_declarations() {
    let process = fixture("claudine");
    write(&process.cwd().join("schema.yaml"), "$schema:\n  ticket: string(required)\n");
    write(
        &process.cwd().join("union.yaml"),
        "$schema:\n  - mode: literal(a)\n    note: string\n  - mode: literal(b)\n    ticket: string(required)\n",
    );
    // (case, frontmatter after `agent`, line, related (file, line))
    let cases = [
        ("referenced schema", "$schema: ./schema.yaml\n", 3, Some(("schema.yaml", 2))),
        (
            "root union",
            "$schema:\n  - mode: literal(a)\n    ticket: string(required)\n  - mode: literal(b)\n    note: string\nmode: a\n",
            5,
            None,
        ),
        ("referenced root union", "$schema: ./union.yaml\nmode: b\n", 3, Some(("union.yaml", 5))),
    ];
    for (case, frontmatter, line, related) in cases {
        let path = document(&process, "doc.md", &format!("---\nagent: claude\n{frontmatter}---\nReview it.\n"));

        let (code, record) = run_json(&process, &[path.to_str().unwrap()]);

        assert_eq!(code, Some(0), "{case}: {record}");
        let completion = warnings(&record, "output/required-property");
        assert_eq!(completion.len(), 1, "{case}: {record}");
        assert_eq!(completion[0]["location"]["line"].as_u64(), Some(line), "{case}: at the declaration: {record}");
        let found: Vec<(String, Option<u64>)> = completion[0]["related"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|related| {
                let file = related["file"].as_str().unwrap_or_default();
                (file.rsplit(['/', '\\']).next().unwrap_or_default().to_string(), related["line"].as_u64())
            })
            .collect();
        let expected: Vec<(String, Option<u64>)> =
            related.into_iter().map(|(file, line)| (file.to_string(), Some(line))).collect();
        assert_eq!(found, expected, "{case}: the referenced declaration: {record}");
    }
}
