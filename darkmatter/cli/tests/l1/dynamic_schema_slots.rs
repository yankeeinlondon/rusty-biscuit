//! Schema templates through the real `md` binary, on the shipped artifacts:
//! Claudine's sandboxing schema, whose `os` enum is a `load_data` slot, and
//! the `os.yaml` list it reads.
//!
//! Each test copies both files (read with `include_str!` inside the test, so
//! a change to either runs it) into a fresh Git repository at the fixture
//! `cwd`, beside a document that names the schema, and commits them with a
//! repository `.darkmatter.yaml` whose `permissions.file-read` admits the
//! data file: the control reads it without asking. A cell then changes one
//! thing (the working copy's policy withdraws that entry, the user's
//! `permissions` admit the file, or are invalid) and runs one command.
//! Nothing here has a terminal, so nothing ever prompts; the fixture home
//! holds the user configuration, so the developer's own never applies.

use crate::common;

use common::CliProcessFixture;
use serde_json::{Value, json};
use simplified_schema::SimplifiedSchema;
use std::path::{Path, PathBuf};
use std::process::Output;

const SCHEMA_FILE: &str = "claudine/docs/research/providers/sandboxing/providers/sandboxing.yaml";
const DATA_FILE: &str = "claudine/docs/os.yaml";
const DOCUMENT_FILE: &str = "claudine/docs/research/providers/sandboxing/providers/provider.md";
const APPROVAL_REQUIRED: &str = "dm.schema.slot_approval_required";
/// A `permissions` block pre-approving no read.
const NO_READS: &str = "permissions:\n    file-read: []\n";
/// A `permissions` block admitting exactly the data file.
const DATA_READ: &str = "permissions:\n    file-read:\n        - \"&claudine/docs/os.yaml\"\n";

/// A provider document under the sandboxing schema listing `os_support`.
fn document(os_support: &[&str]) -> String {
    let items: String = os_support.iter().map(|os| format!("  - {os}\n")).collect();
    format!("---\n$schema: ./sandboxing.yaml\nschema_revision: 5\nhas_native_support: true\nos_support:\n{items}---\n\n# Provider\n")
}

/// The shipped `schema` and `data` committed in a repository at the fixture
/// `cwd`, with a valid provider document; `None` when `git` is unavailable.
fn sandbox(name: &str, schema: &str, data: &str) -> Option<CliProcessFixture> {
    let fixture = CliProcessFixture::named(name);
    if !fixture.initialize_repository() {
        return None;
    }
    fixture.write_file(Path::new("cwd").join(SCHEMA_FILE), schema);
    fixture.write_file(Path::new("cwd").join(DATA_FILE), data);
    fixture.write_file(Path::new("cwd").join(DOCUMENT_FILE), &document(&["macOS", "Linux"]));
    fixture.write_file("cwd/.darkmatter.yaml", DATA_READ);
    fixture.write_file("home/.darkmatter.yaml", NO_READS);
    assert!(fixture.commit_all(fixture.cwd()), "the fixture commits");
    Some(fixture)
}

/// Appends an entry to the committed data file and withdraws the
/// repository's permission in the working copy: a narrowing applies at
/// once, so nothing admits the (now dirty) file.
fn dirty_data(fixture: &CliProcessFixture) {
    let path = in_repo(fixture, DATA_FILE);
    let mut text = std::fs::read_to_string(&path).expect("the data file");
    text.push_str("- FreeBSD\n");
    std::fs::write(&path, text).expect("the data file is writable");
    fixture.write_file("cwd/.darkmatter.yaml", NO_READS);
}

fn in_repo(fixture: &CliProcessFixture, relative: &str) -> PathBuf {
    relative.split('/').fold(fixture.cwd().to_path_buf(), |path, segment| path.join(segment))
}

/// `relative` as the slot gate spells it: canonical and simplified.
fn canonical(fixture: &CliProcessFixture, relative: &str) -> String {
    biscuit_file::canonicalize_simplified(&in_repo(fixture, relative)).expect("exists").display().to_string()
}

/// `relative` as the envelope's `read_set` spells it: canonical, in portable
/// forward-slash form (unlike the slot gate's native spelling).
fn read_entry(fixture: &CliProcessFixture, relative: &str) -> String {
    biscuit_file::to_forward_slash_string(&biscuit_file::canonicalize_simplified(&in_repo(fixture, relative)).expect("exists"))
}

fn run(fixture: &CliProcessFixture, args: &[&str]) -> Output {
    fixture.command().args(args).output().expect("md runs")
}

fn stderr_of(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

/// Stdout as its one JSON value, having checked the exit status, that
/// stderr stayed empty (a data output never prompts or prints there), and
/// that the value satisfies `schema_text`.
fn data_output(output: &Output, status: i32, schema_text: &str) -> Value {
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(status), "{stdout}\n{}", stderr_of(output));
    assert!(output.stderr.is_empty(), "a data output owns stderr: {}", stderr_of(output));
    let value: Value = serde_json::from_str(&stdout).unwrap_or_else(|error| panic!("{error}: {stdout}"));
    let schema = SimplifiedSchema::try_from(schema_text).expect("the output schema parses");
    if let Err(failure) = schema.validate_strict(&value) {
        panic!("{failure:?}\n{value:#}");
    }
    value
}

/// The `grants_needed` of a record as `(kind, target, scope)` rows.
fn grants(record: &Value) -> Vec<(String, String, String)> {
    record["grants_needed"]
        .as_array()
        .unwrap_or_else(|| panic!("grants_needed is a list: {record:#}"))
        .iter()
        .map(|grant| {
            let field = |key: &str| grant[key].as_str().unwrap_or_default().to_string();
            (field("kind"), field("target"), field("scope"))
        })
        .collect()
}

/// The approvals an unpermitted `os.yaml` needs, in prompt order: this
/// file for this run, then always (saved to the user's permissions).
fn data_file_grants(fixture: &CliProcessFixture) -> Vec<(String, String, String)> {
    let file = canonical(fixture, DATA_FILE);
    [("file", &file, "once"), ("file", &file, "persisted")]
        .into_iter()
        .map(|(kind, target, scope)| (kind.to_string(), target.clone(), scope.to_string()))
        .collect()
}

fn diagnostic_codes(records: &Value) -> Vec<&str> {
    records.as_array().expect("a list").iter().filter_map(|record| record["code"].as_str()).collect()
}

#[test]
fn compose_resolves_the_shipped_schema_and_reports_its_data_file_read() {
    let Some(fixture) = sandbox(
        "slots-compose-control",
        include_str!("../../../../claudine/docs/research/providers/sandboxing/providers/sandboxing.yaml"),
        include_str!("../../../../claudine/docs/os.yaml"),
    ) else {
        return;
    };
    let output = run(&fixture, &["compose", DOCUMENT_FILE, "--output", "json"]);
    let report = data_output(&output, 0, include_str!("../../schemas/output/compose.yaml"));
    assert_eq!(report["outcome"], "success", "{report:#}");
    assert_eq!(report["diagnostics"], json!([]), "{report:#}");
    assert_eq!(report["read_set"], json!([read_entry(&fixture, DATA_FILE)]), "{report:#}");
}

#[test]
fn compose_rejects_a_value_outside_the_resolved_list_naming_its_members() {
    let Some(fixture) = sandbox(
        "slots-compose-beos",
        include_str!("../../../../claudine/docs/research/providers/sandboxing/providers/sandboxing.yaml"),
        include_str!("../../../../claudine/docs/os.yaml"),
    ) else {
        return;
    };
    fixture.write_file(Path::new("cwd").join(DOCUMENT_FILE), &document(&["macOS", "BeOS"]));
    let output = run(&fixture, &["compose", DOCUMENT_FILE]);
    assert_eq!(output.status.code(), Some(1), "{}", stderr_of(&output));
    assert!(output.stdout.is_empty(), "no document is written");
    let stderr = stderr_of(&output);
    assert!(stderr.contains(r#""BeOS" is not one of "macOS", "Linux" or "Windows""#), "{stderr}");
    assert!(!stderr.contains("slot_"), "an ordinary validation problem: {stderr}");
}

#[test]
fn compose_data_output_on_a_dirty_data_file_fails_naming_the_grants_needed() {
    let Some(fixture) = sandbox(
        "slots-compose-dirty",
        include_str!("../../../../claudine/docs/research/providers/sandboxing/providers/sandboxing.yaml"),
        include_str!("../../../../claudine/docs/os.yaml"),
    ) else {
        return;
    };
    dirty_data(&fixture);
    let output = run(&fixture, &["compose", DOCUMENT_FILE, "--output", "json"]);
    let report = data_output(&output, 1, include_str!("../../schemas/output/compose.yaml"));
    assert_eq!(report["outcome"], "failure", "{report:#}");
    assert_eq!(report["document"], Value::Null, "{report:#}");
    assert_eq!(diagnostic_codes(&report["diagnostics"]), [APPROVAL_REQUIRED], "{report:#}");
    let record = &report["diagnostics"][0];
    assert_eq!(record["source"]["file"], read_entry(&fixture, SCHEMA_FILE), "{record:#}");
    assert_eq!(record["source"]["line"], 8, "the slot's line in the schema: {record:#}");
    assert_eq!(grants(record), data_file_grants(&fixture), "{record:#}");
    assert_eq!(report["read_set"], json!([]), "nothing unapproved was read: {report:#}");
}

/// An inline `$schema` slot is left to the slot resolver: neither the
/// reference check nor frontmatter interpolation reads its data file first.
#[test]
fn compose_reads_nothing_for_an_unapproved_inline_slot() {
    let fixture = CliProcessFixture::named("slots-compose-inline");
    fixture.write_file("home/.darkmatter.yaml", NO_READS);
    fixture.write_file(Path::new("cwd").join("names.yaml"), "- Linux\n");
    fixture.write_file(
        Path::new("cwd").join("doc.md"),
        "---\n$schema:\n    os: \"enum({{ load_data('./names.yaml', 'string[]') }})\"\nos: Linux\n---\n\nBody.\n",
    );
    let output = run(&fixture, &["compose", "doc.md", "--output", "json"]);
    let report = data_output(&output, 1, include_str!("../../schemas/output/compose.yaml"));
    assert_eq!(diagnostic_codes(&report["diagnostics"]), [APPROVAL_REQUIRED], "{report:#}");
    assert_eq!(report["read_set"], json!([]), "nothing unapproved was read: {report:#}");
}

#[test]
fn compose_without_a_terminal_never_prompts_and_reports_the_approval_needed() {
    let Some(fixture) = sandbox(
        "slots-compose-no-terminal",
        include_str!("../../../../claudine/docs/research/providers/sandboxing/providers/sandboxing.yaml"),
        include_str!("../../../../claudine/docs/os.yaml"),
    ) else {
        return;
    };
    dirty_data(&fixture);
    let output = fixture.command().args(["compose", DOCUMENT_FILE]).write_stdin("1\n").output().expect("md runs");
    assert_eq!(output.status.code(), Some(1), "{}", stderr_of(&output));
    let stderr = stderr_of(&output);
    assert!(stderr.contains("the read needs approval"), "{stderr}");
    assert!(!stderr.contains("Allow"), "no prompt was shown: {stderr}");
}

/// The user's `permissions.file-read` admits the data file the repository's
/// working copy no longer admits: the union of the scopes reads it, dirty.
#[test]
fn compose_with_user_permissions_reads_the_dirty_data_file() {
    let Some(fixture) = sandbox(
        "slots-compose-persisted",
        include_str!("../../../../claudine/docs/research/providers/sandboxing/providers/sandboxing.yaml"),
        include_str!("../../../../claudine/docs/os.yaml"),
    ) else {
        return;
    };
    dirty_data(&fixture);
    fixture.write_file("home/.darkmatter.yaml", &format!("# approved by hand\n{DATA_READ}"));
    let output = run(&fixture, &["compose", DOCUMENT_FILE, "--output", "json"]);
    let report = data_output(&output, 0, include_str!("../../schemas/output/compose.yaml"));
    assert_eq!(report["read_set"], json!([read_entry(&fixture, DATA_FILE)]), "{report:#}");
}

/// Matrix 2's wiring cell: invalid user `permissions` decide nothing, so
/// the data file the repository admits is refused with the configuration's
/// error, never read.
#[test]
fn compose_with_invalid_permissions_refuses_every_read() {
    let Some(fixture) = sandbox(
        "slots-compose-permissions-invalid",
        include_str!("../../../../claudine/docs/research/providers/sandboxing/providers/sandboxing.yaml"),
        include_str!("../../../../claudine/docs/os.yaml"),
    ) else {
        return;
    };
    fixture.write_file("home/.darkmatter.yaml", "permissions:\n    file-read:\n        - /absolute/os.yaml\n");
    let output = run(&fixture, &["compose", DOCUMENT_FILE, "--output", "json"]);
    let report = data_output(&output, 1, include_str!("../../schemas/output/compose.yaml"));
    assert_eq!(diagnostic_codes(&report["diagnostics"]), ["dm.config.invalid"], "{report:#}");
    assert_eq!(report["read_set"], json!([]), "{report:#}");
}

/// A schema file argument resolves its slot as a document naming it would:
/// the repository's permissions admit the data file, so the file is valid,
/// and the record carries no slot count.
#[test]
fn schema_validate_of_the_shipped_schema_file_resolves_its_slot() {
    let Some(fixture) = sandbox(
        "slots-validate-schema-file",
        include_str!("../../../../claudine/docs/research/providers/sandboxing/providers/sandboxing.yaml"),
        include_str!("../../../../claudine/docs/os.yaml"),
    ) else {
        return;
    };
    let output = run(&fixture, &["schema", "validate", SCHEMA_FILE, "--output", "json"]);
    let report = data_output(&output, 0, include_str!("../../schemas/output/schema-validate.yaml"));
    let record = &report["files"][0];
    assert_eq!(record["valid"], true, "{report:#}");
    assert!(record.get("slots").is_none(), "a schema file is resolved, never counted: {report:#}");
    assert!(record.get("error").is_none(), "{report:#}");
}

/// With its data file gone the slot fails, so the schema file's check is
/// unavailable: exit 1, the slot's record at the slot, never a "valid
/// template".
#[test]
fn schema_validate_of_the_shipped_schema_file_without_its_data_is_unavailable() {
    let schema = include_str!("../../../../claudine/docs/research/providers/sandboxing/providers/sandboxing.yaml");
    let Some(fixture) = sandbox("slots-validate-schema-file-missing", schema, include_str!("../../../../claudine/docs/os.yaml")) else {
        return;
    };
    std::fs::remove_file(in_repo(&fixture, DATA_FILE)).expect("the data file is removable");
    let output = run(&fixture, &["schema", "validate", SCHEMA_FILE, "--output", "json"]);
    let report = data_output(&output, 1, include_str!("../../schemas/output/schema-validate.yaml"));
    let record = &report["files"][0];
    assert_eq!(record["valid"], false, "{report:#}");
    assert_eq!(record["error"], "slots", "{report:#}");
    assert!(record.get("slots").is_none(), "{report:#}");
    assert_eq!(diagnostic_codes(&record["diagnostics"]), ["dm.schema.slot_failed"], "{report:#}");
    assert_eq!(record["diagnostics"][0]["source"]["file"], json!(read_entry(&fixture, SCHEMA_FILE)), "{report:#}");
    assert_eq!(record["diagnostics"][0]["span"], first_slot_span(schema), "{report:#}");
}

/// A data file nothing admits needs approval, and a data output never
/// prompts: approval required, naming the approvals that would allow it.
#[test]
fn schema_validate_of_the_shipped_schema_file_with_a_dirty_data_file_needs_approval() {
    let Some(fixture) = sandbox(
        "slots-validate-schema-file-dirty",
        include_str!("../../../../claudine/docs/research/providers/sandboxing/providers/sandboxing.yaml"),
        include_str!("../../../../claudine/docs/os.yaml"),
    ) else {
        return;
    };
    dirty_data(&fixture);
    let output = run(&fixture, &["schema", "validate", SCHEMA_FILE, "--output", "json"]);
    let report = data_output(&output, 1, include_str!("../../schemas/output/schema-validate.yaml"));
    let record = &report["files"][0];
    assert_eq!(record["error"], "slots", "{report:#}");
    assert_eq!(diagnostic_codes(&record["diagnostics"]), [APPROVAL_REQUIRED], "{report:#}");
    assert_eq!(grants(record), data_file_grants(&fixture), "{report:#}");
}

/// The same refusal on a formatted output: the failure header, the slot's
/// record as a coded entry under the file naming the approvals that would
/// allow it, and no "checked as written" note.
#[test]
fn schema_validate_of_a_schema_file_with_a_dirty_data_file_prints_the_slot_failure() {
    let Some(fixture) = sandbox(
        "slots-validate-schema-file-plain",
        include_str!("../../../../claudine/docs/research/providers/sandboxing/providers/sandboxing.yaml"),
        include_str!("../../../../claudine/docs/os.yaml"),
    ) else {
        return;
    };
    dirty_data(&fixture);
    let output = run(&fixture, &["schema", "validate", SCHEMA_FILE, "--output", "plain"]);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(1), "{stdout}\n{}", stderr_of(&output));
    assert!(stdout.contains("could not be checked: its schema's slots did not resolve"), "{stdout}");
    assert!(stdout.contains(&format!("\n    ■ Error ({APPROVAL_REQUIRED})\n")), "{stdout}");
    assert!(stdout.contains("    ┃ allowed by: "), "{stdout}");
    assert!(!output.stdout.contains(&0x1b), "{stdout:?}");
    assert!(!stdout.contains("checked as written"), "{stdout}");
}

#[test]
fn schema_validate_of_a_document_resolves_with_the_repository_permissions() {
    let Some(fixture) = sandbox(
        "slots-validate-document-clean",
        include_str!("../../../../claudine/docs/research/providers/sandboxing/providers/sandboxing.yaml"),
        include_str!("../../../../claudine/docs/os.yaml"),
    ) else {
        return;
    };
    let output = run(&fixture, &["schema", "validate", DOCUMENT_FILE, "--output", "json"]);
    let report = data_output(&output, 0, include_str!("../../schemas/output/schema-validate.yaml"));
    assert_eq!(report["files"][0]["valid"], true, "{report:#}");
    assert!(report["files"][0].get("slots").is_none(), "a document is not a template: {report:#}");
}

#[test]
fn schema_validate_of_a_document_with_an_unapproved_slot_is_unavailable_never_valid() {
    let Some(fixture) = sandbox(
        "slots-validate-document-dirty",
        include_str!("../../../../claudine/docs/research/providers/sandboxing/providers/sandboxing.yaml"),
        include_str!("../../../../claudine/docs/os.yaml"),
    ) else {
        return;
    };
    dirty_data(&fixture);
    let output = run(&fixture, &["schema", "validate", DOCUMENT_FILE, "--output", "json"]);
    let report = data_output(&output, 1, include_str!("../../schemas/output/schema-validate.yaml"));
    assert_eq!(report["outcome"], "failure", "{report:#}");
    let record = &report["files"][0];
    assert_eq!(record["valid"], false, "{report:#}");
    assert_eq!(record["error"], "slots", "{report:#}");
    assert_eq!(record["problems"], json!([]), "{report:#}");
    assert_eq!(diagnostic_codes(&record["diagnostics"]), [APPROVAL_REQUIRED], "{report:#}");
    assert_eq!(grants(record), data_file_grants(&fixture), "{report:#}");
    assert_eq!(grants(&record["diagnostics"][0]), data_file_grants(&fixture), "{report:#}");
}

#[test]
fn clean_with_an_unapproved_slot_never_reports_the_document_clean() {
    let Some(fixture) = sandbox(
        "slots-clean-dirty",
        include_str!("../../../../claudine/docs/research/providers/sandboxing/providers/sandboxing.yaml"),
        include_str!("../../../../claudine/docs/os.yaml"),
    ) else {
        return;
    };
    dirty_data(&fixture);
    let before = std::fs::read_to_string(in_repo(&fixture, DOCUMENT_FILE)).expect("the document");
    let output = run(&fixture, &["clean", DOCUMENT_FILE, "--save", "--output", "json"]);
    let report = data_output(&output, 1, include_str!("../../schemas/output/clean.yaml"));
    assert_eq!(report["outcome"], "failure", "{report:#}");
    assert_eq!(diagnostic_codes(&report["run_diagnostics"]), [APPROVAL_REQUIRED], "{report:#}");
    assert_eq!(grants(&report["run_diagnostics"][0]), data_file_grants(&fixture), "{report:#}");
    let after = std::fs::read_to_string(in_repo(&fixture, DOCUMENT_FILE)).expect("the document");
    assert_eq!(before, after, "nothing is saved");
}

#[test]
fn clean_of_a_document_valid_under_the_resolved_list_reports_no_findings() {
    let Some(fixture) = sandbox(
        "slots-clean-control",
        include_str!("../../../../claudine/docs/research/providers/sandboxing/providers/sandboxing.yaml"),
        include_str!("../../../../claudine/docs/os.yaml"),
    ) else {
        return;
    };
    let output = run(&fixture, &["clean", DOCUMENT_FILE, "--output", "json"]);
    let report = data_output(&output, 0, include_str!("../../schemas/output/clean.yaml"));
    assert!(report.get("outcome").is_none(), "{report:#}");
    assert_eq!(report["diagnostics"], json!([]), "{report:#}");
}

/// A reference check never asks: an unapproved slot defers the document's
/// schema, so the graph is reported as usual.
#[test]
fn graph_defers_an_unapproved_slot() {
    let Some(fixture) = sandbox(
        "slots-graph-dirty",
        include_str!("../../../../claudine/docs/research/providers/sandboxing/providers/sandboxing.yaml"),
        include_str!("../../../../claudine/docs/os.yaml"),
    ) else {
        return;
    };
    dirty_data(&fixture);
    let output = run(&fixture, &["graph", DOCUMENT_FILE, "--output", "json"]);
    let report = data_output(&output, 0, include_str!("../../schemas/output/graph.yaml"));
    assert!(report.get("outcome").is_none(), "{report:#}");
}

#[test]
fn validate_refs_defers_an_unapproved_slot() {
    let Some(fixture) = sandbox(
        "slots-validate-refs-dirty",
        include_str!("../../../../claudine/docs/research/providers/sandboxing/providers/sandboxing.yaml"),
        include_str!("../../../../claudine/docs/os.yaml"),
    ) else {
        return;
    };
    dirty_data(&fixture);
    let output = run(&fixture, &["validate", "refs", DOCUMENT_FILE, "--output", "json"]);
    let report = data_output(&output, 0, include_str!("../../schemas/output/validate-refs.yaml"));
    assert!(report.get("outcome").is_none(), "{report:#}");
}

/// Marks the fixture `cwd` a repository without spawning `git`, so its
/// `schemas/` folder is a schema root.
fn mark_repository(fixture: &CliProcessFixture) {
    fixture.write_file("cwd/.git/HEAD", "ref: refs/heads/main\n");
    std::fs::create_dir_all(fixture.cwd().join(".git/objects")).expect("objects");
    std::fs::create_dir_all(fixture.cwd().join(".git/refs")).expect("refs");
}

/// A slot in a kind definition is refused: the YAML document claiming the
/// kind cannot be checked, and its record names the prohibition's code.
#[test]
fn schema_validate_names_the_code_of_a_slot_in_a_kind_definition() {
    let fixture = CliProcessFixture::named("slots-validate-kind");
    mark_repository(&fixture);
    fixture.write_file(
        "cwd/schemas/roster.yaml",
        "kind: yaml-schema\ntypes:\n    platform:\n        name: enum({{ load_data(\"./names.yaml\") }}; required)\n$schema:\n    kind: literal(roster; required)\n    platforms: platform[](required)\n",
    );
    fixture.write_file("cwd/roster.yaml", "kind: roster\nplatforms:\n    - name: slack\n");
    let output = run(&fixture, &["schema", "validate", "roster.yaml", "--output", "json"]);
    let report = data_output(&output, 1, include_str!("../../schemas/output/schema-validate.yaml"));
    let record = &report["files"][0];
    assert_eq!(record["error"], "schema", "{report:#}");
    assert_eq!(record["code"], "dm.schema.slot_not_allowed_in_kind", "{report:#}");
}

/// A slot in a baseline is refused before any file is validated, with its
/// own code rather than the generic baseline failure.
#[test]
fn schema_validate_names_the_code_of_a_slot_in_the_baseline() {
    let fixture = CliProcessFixture::named("slots-validate-baseline");
    fixture.write_file("cwd/base.yaml", "$schema:\n    title: enum({{ load_data(\"./titles.yaml\") }})\n");
    fixture.write_file("cwd/doc.md", "---\ntitle: x\n---\n# H\n");
    let output = run(&fixture, &["schema", "validate", "--schema", "base.yaml", "doc.md", "--output", "json"]);
    let report = data_output(&output, 1, include_str!("../../schemas/output/schema-validate.yaml"));
    assert_eq!(report["files"], json!([]), "{report:#}");
    assert_eq!(diagnostic_codes(&report["diagnostics"]), ["dm.schema.slot_not_allowed_in_baseline"], "{report:#}");
}

/// A repository whose `a.trigger.yaml` selects `topic: sandbox` and declares
/// `os` as an enum read from `data/os.yaml`, beside `docs/doc.md` with
/// `frontmatter` and any `extra` files, under permissions (repository and
/// user) admitting no read; `None` when `git` is unavailable.
fn overridden_trigger(name: &str, frontmatter: &str, extra: &[(&str, &str)]) -> Option<CliProcessFixture> {
    let fixture = CliProcessFixture::named(name);
    if !fixture.initialize_repository() {
        return None;
    }
    fixture.write_file(
        "cwd/schemas/a.trigger.yaml",
        "kind: schema-trigger\nmatch:\n  topic: literal(sandbox; required)\n$schema:\n    os: enum({{ load_data(\"../data/os.yaml\", \"string[]\") }}; required)\n",
    );
    for (relative, text) in extra {
        fixture.write_file(Path::new("cwd").join(relative), text);
    }
    fixture.write_file("cwd/docs/doc.md", &format!("---\n{frontmatter}---\n\nBody.\n"));
    fixture.write_file("cwd/.darkmatter.yaml", NO_READS);
    fixture.write_file("home/.darkmatter.yaml", NO_READS);
    assert!(fixture.commit_all(fixture.cwd()), "the fixture commits");
    fixture.write_file("cwd/data/os.yaml", "- macOS\n- Linux\n");
    Some(fixture)
}

/// The document's inline `os: string` replaces the trigger's dynamic `os`.
fn document_override(name: &str) -> Option<CliProcessFixture> {
    overridden_trigger(name, "$schema:\n    os: string\ntopic: sandbox\nos: Windows\n", &[])
}

/// `b.trigger.yaml`, layered above `a.trigger.yaml`, replaces its `os`.
fn trigger_override(name: &str) -> Option<CliProcessFixture> {
    overridden_trigger(
        name,
        "topic: sandbox\nos: Windows\n",
        &[("schemas/b.trigger.yaml", "kind: schema-trigger\nmatch:\n  topic: literal(sandbox; required)\n$schema:\n    os: string\n")],
    )
}

#[test]
fn compose_succeeds_without_reading_a_trigger_slot_the_document_redeclares() {
    let Some(fixture) = document_override("slots-compose-document-override") else {
        return;
    };
    let output = run(&fixture, &["compose", "docs/doc.md", "--output", "json"]);
    let report = data_output(&output, 0, include_str!("../../schemas/output/compose.yaml"));
    assert_eq!(report["read_set"], json!([]), "the discarded slot read nothing: {report:#}");
}

#[test]
fn compose_succeeds_without_reading_a_trigger_slot_a_later_trigger_redeclares() {
    let Some(fixture) = trigger_override("slots-compose-trigger-override") else {
        return;
    };
    let output = run(&fixture, &["compose", "docs/doc.md", "--output", "json"]);
    let report = data_output(&output, 0, include_str!("../../schemas/output/compose.yaml"));
    assert_eq!(report["read_set"], json!([]), "the discarded slot read nothing: {report:#}");
}

#[test]
fn schema_validate_is_valid_when_the_document_redeclares_the_trigger_slot_property() {
    let Some(fixture) = document_override("slots-validate-document-override") else {
        return;
    };
    let output = run(&fixture, &["schema", "validate", "docs/doc.md", "--output", "json"]);
    let report = data_output(&output, 0, include_str!("../../schemas/output/schema-validate.yaml"));
    assert_eq!(report["files"][0]["valid"], true, "{report:#}");
}

#[test]
fn schema_validate_is_valid_when_a_later_trigger_redeclares_the_slot_property() {
    let Some(fixture) = trigger_override("slots-validate-trigger-override") else {
        return;
    };
    let output = run(&fixture, &["schema", "validate", "docs/doc.md", "--output", "json"]);
    let report = data_output(&output, 0, include_str!("../../schemas/output/schema-validate.yaml"));
    assert_eq!(report["files"][0]["valid"], true, "{report:#}");
}

#[test]
fn clean_reports_no_findings_when_the_document_redeclares_the_trigger_slot_property() {
    let Some(fixture) = document_override("slots-clean-document-override") else {
        return;
    };
    let output = run(&fixture, &["clean", "docs/doc.md", "--output", "json"]);
    let report = data_output(&output, 0, include_str!("../../schemas/output/clean.yaml"));
    assert_eq!(report["diagnostics"], json!([]), "{report:#}");
}

/// The control: with nothing replacing `os`, the trigger's unapproved slot
/// still fails the composition.
#[test]
fn compose_still_needs_approval_for_a_selected_trigger_slot_with_no_override() {
    let Some(fixture) = overridden_trigger("slots-compose-no-override", "topic: sandbox\nos: Windows\n", &[]) else {
        return;
    };
    let output = run(&fixture, &["compose", "docs/doc.md", "--output", "json"]);
    let report = data_output(&output, 1, include_str!("../../schemas/output/compose.yaml"));
    assert_eq!(diagnostic_codes(&report["diagnostics"]), [APPROVAL_REQUIRED], "{report:#}");
    assert_eq!(report["read_set"], json!([]), "{report:#}");
}

/// The byte range of the first `{{ … }}` in `text`, as a JSON span.
fn first_slot_span(text: &str) -> Value {
    let start = text.find("{{").expect("a slot");
    let end = start + text[start..].find("}}").expect("a closed slot") + 2;
    json!({ "start": start, "end": end })
}

/// Asserts `records` is one record with `code` at `file` (relative to the
/// fixture `cwd`), `line`, and `column`, spanning the first slot of `text`.
fn assert_slot_record(fixture: &CliProcessFixture, records: &Value, code: &str, file: &str, (line, column): (u64, u64), text: &str) {
    assert_eq!(diagnostic_codes(records), [code], "{records:#}");
    let record = &records[0];
    assert_eq!(record["source"]["file"], json!(read_entry(fixture, file)), "{record:#}");
    assert_eq!((&record["source"]["line"], &record["source"]["column"]), (&json!(line), &json!(column)), "{record:#}");
    assert_eq!(record["span"], first_slot_span(text), "{record:#}");
}

const WRONG_SHAPE: &str = "dm.schema.slot_wrong_shape";
const INLINE_DOCUMENT: &str = "---\ntitle: Inline\n$schema:\n  os: enum({{ 123 }})\nos: Linux\n---\n\nBody.\n";

/// A repository holding `docs/doc.md` as `INLINE_DOCUMENT`, whose inline
/// `$schema` slot yields a number where an enum takes strings.
fn inline_document(name: &str) -> Option<CliProcessFixture> {
    let fixture = CliProcessFixture::named(name);
    if !fixture.initialize_repository() {
        return None;
    }
    fixture.write_file("cwd/docs/doc.md", INLINE_DOCUMENT);
    assert!(fixture.commit_all(fixture.cwd()), "the fixture commits");
    Some(fixture)
}

/// R1-F3.1: the inline slot is reported in the document, at the slot.
#[test]
fn compose_reports_an_inline_slot_failure_at_the_slot_in_the_document() {
    let Some(fixture) = inline_document("slots-position-compose-inline") else {
        return;
    };
    let output = run(&fixture, &["compose", "docs/doc.md", "--output", "json"]);
    let report = data_output(&output, 1, include_str!("../../schemas/output/compose.yaml"));
    assert_slot_record(&fixture, &report["diagnostics"], WRONG_SHAPE, "docs/doc.md", (4, 12), INLINE_DOCUMENT);
}

/// R1-F3.2.
#[test]
fn schema_validate_reports_an_inline_slot_failure_at_the_slot_in_the_document() {
    let Some(fixture) = inline_document("slots-position-validate-inline") else {
        return;
    };
    let output = run(&fixture, &["schema", "validate", "docs/doc.md", "--output", "json"]);
    let report = data_output(&output, 1, include_str!("../../schemas/output/schema-validate.yaml"));
    let record = &report["files"][0];
    assert_eq!(record["error"], "slots", "{report:#}");
    assert_slot_record(&fixture, &record["diagnostics"], WRONG_SHAPE, "docs/doc.md", (4, 12), INLINE_DOCUMENT);
}

/// R1-F3.24: `md clean` reports the same position.
#[test]
fn clean_reports_an_inline_slot_failure_at_the_slot_in_the_document() {
    let Some(fixture) = inline_document("slots-position-clean-inline") else {
        return;
    };
    let output = run(&fixture, &["clean", "docs/doc.md", "--output", "json"]);
    let report = data_output(&output, 1, include_str!("../../schemas/output/clean.yaml"));
    assert_slot_record(&fixture, &report["run_diagnostics"], WRONG_SHAPE, "docs/doc.md", (4, 12), INLINE_DOCUMENT);
}

const TRIGGER_TEXT: &str = "kind: schema-trigger\nmatch:\n  topic: literal(sandbox; required)\n$schema:\n    os: enum({{ load_data(\"../data/os.yaml\", \"string[]\") }}; required)\n";

/// R1-F3.3: a selected trigger's unapproved slot read is reported in the
/// trigger file, at the slot.
#[test]
fn compose_reports_a_trigger_slot_failure_at_the_slot_in_the_trigger_file() {
    let Some(fixture) = overridden_trigger("slots-position-compose-trigger", "topic: sandbox\nos: Windows\n", &[]) else {
        return;
    };
    let output = run(&fixture, &["compose", "docs/doc.md", "--output", "json"]);
    let report = data_output(&output, 1, include_str!("../../schemas/output/compose.yaml"));
    assert_slot_record(&fixture, &report["diagnostics"], APPROVAL_REQUIRED, "schemas/a.trigger.yaml", (5, 14), TRIGGER_TEXT);
}

/// R1-F3.4.
#[test]
fn schema_validate_reports_a_trigger_slot_failure_at_the_slot_in_the_trigger_file() {
    let Some(fixture) = overridden_trigger("slots-position-validate-trigger", "topic: sandbox\nos: Windows\n", &[]) else {
        return;
    };
    let output = run(&fixture, &["schema", "validate", "docs/doc.md", "--output", "json"]);
    let report = data_output(&output, 1, include_str!("../../schemas/output/schema-validate.yaml"));
    let record = &report["files"][0];
    assert_slot_record(&fixture, &record["diagnostics"], APPROVAL_REQUIRED, "schemas/a.trigger.yaml", (5, 14), TRIGGER_TEXT);
}
