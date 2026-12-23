//! Host registration through `md`: a user registration in the fixture home's
//! `~/.darkmatter.yaml` names a format 3 `darkmatter-host` bundle, loaded
//! once per invocation; the host one of whose triggers matches a document
//! layers its triggers into `md schema validate`, `md clean`, `md compose`,
//! and `md schema triggers`, and a registration that does not load (missing,
//! an unsupported format version, or a member that fails its digest) is one located
//! typed registration warning per run (stderr for a formatted output,
//! `diagnostics` for a data output, whose stderr stays empty) and no host
//! applies. A whole YAML document whose `kind` a registered host defines is
//! judged by that definition, and two matched triggers of one host that
//! disagree on a property are one `integration/conflict` record naming
//! both trigger files.

use crate::common;
use crate::host_fixtures::{Bundle, MANIFEST_NAME, companion_of};

use common::CliProcessFixture;
use serde_json::Value;
use std::process::Output;

/// Matched by the `widget` trigger; `size: big` breaks the host's `size: number`.
const WIDGET_DOCUMENT: &str = "---\nwidget:\n  size: big\n---\n# Widget\n\nBody.\n";
/// No host's trigger matches it.
const NOTES: &str = "---\ntitle: Notes\n---\n# Notes\n\nBody.\n";
const REGISTRATION: &str = "integration/malformed";

/// The `acme` bundle without its expression catalog and companion, so the
/// manifest lines these tests locate refusals at stay fixed; host function
/// scope is covered by `compose_host_scope`.
fn acme() -> Bundle {
    let bundle = Bundle::acme();
    let companion = companion_of("schemas/functions.yaml");
    bundle.without_file("schemas/functions.yaml").without_file(&companion)
}

/// A fixture whose home registers `bundle` (installed under `home/.acme/`)
/// and, when `missing`, a second entry naming no manifest.
fn registered_bundle(name: &str, bundle: &Bundle, missing: bool) -> CliProcessFixture {
    let fixture = CliProcessFixture::named(name);
    for (file, text) in bundle.files_with_manifest() {
        fixture.write_file(format!("home/.acme/{file}"), &text);
    }
    let missing = if missing { "  - ./.missing/darkmatter-host.yaml\n" } else { "" };
    fixture.write_file("home/.darkmatter.yaml", &format!("register:\n  - ./.acme/{MANIFEST_NAME}\n{missing}"));
    fixture.write_file("cwd/widget.md", WIDGET_DOCUMENT);
    fixture.write_file("cwd/notes.md", NOTES);
    fixture
}

/// A fixture whose home registers the acme host and, when `missing`, a
/// second entry naming no manifest.
fn registered(name: &str, missing: bool) -> CliProcessFixture {
    registered_bundle(name, &acme(), missing)
}

fn run(fixture: &CliProcessFixture, args: &[&str]) -> Output {
    fixture.command().args(args).output().expect("md runs")
}

fn stderr_of(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

/// Stdout's one JSON value, judged against `schema_text`, with stderr empty.
fn data_value(output: &Output, schema_text: &str) -> Value {
    assert!(output.stderr.is_empty(), "a data output owns stderr too: {}", stderr_of(output));
    let value: Value = serde_json::from_slice(&output.stdout).expect("one JSON value");
    let schema = crate::common::output_schema(schema_text).expect("the schema file parses");
    if let Err(failure) = schema.validate_strict(&value) {
        panic!("{failure:?}\n{value:#}");
    }
    value
}

fn registration_records(diagnostics: &Value) -> usize {
    diagnostics.as_array().expect("diagnostics").iter().filter(|record| record["code"] == "integration/missing-file").count()
}

#[test]
fn schema_validate_applies_the_registered_schema_of_an_identified_document() {
    let _ = include_str!("../../../lib/tests/host_fixtures/mod.rs");
    let fixture = registered("host-validate", false);

    let output = run(&fixture, &["schema", "validate", "--output", "json", "widget.md", "notes.md"]);

    assert_eq!(output.status.code(), Some(1), "the widget is invalid: {}", String::from_utf8_lossy(&output.stdout));
    let value = data_value(&output, include_str!("../../schemas/output/schema-validate.yaml"));
    let files = value["files"].as_array().expect("one record per file");
    assert_eq!(files[0]["valid"], false, "{value:#}");
    let problems: Vec<&str> = files[0]["problems"].as_array().unwrap().iter().filter_map(|problem| problem["path"].as_str()).collect();
    assert_eq!(problems, ["/widget/size"], "{value:#}");
    assert_eq!(files[1]["valid"], true, "no host judges the notes: {value:#}");
}

#[test]
fn compose_applies_the_registered_schema_and_composes_unrelated_documents() {
    let _ = include_str!("../../../lib/tests/host_fixtures/mod.rs");
    let fixture = registered("host-compose", false);

    let widget = run(&fixture, &["compose", "widget.md"]);
    let notes = run(&fixture, &["compose", "notes.md"]);

    assert_eq!(widget.status.code(), Some(1), "{}", stderr_of(&widget));
    assert!(stderr_of(&widget).contains("size"), "{}", stderr_of(&widget));
    assert!(notes.status.success(), "{}", stderr_of(&notes));
    assert!(notes.stderr.is_empty(), "{}", stderr_of(&notes));
}

#[test]
fn clean_judges_an_identified_document_against_the_registered_schema() {
    let _ = include_str!("../../../lib/tests/host_fixtures/mod.rs");
    let fixture = registered("host-clean", false);

    let output = run(&fixture, &["clean", "widget.md", "--output", "json"]);

    let value = data_value(&output, include_str!("../../schemas/output/clean.yaml"));
    assert!(value.to_string().contains("size"), "the host's `widget.size` is reported: {value:#}");
}

#[test]
fn schema_triggers_reports_the_registered_origin() {
    let _ = include_str!("../../../lib/tests/host_fixtures/mod.rs");
    let fixture = registered("host-triggers", false);
    if !fixture.initialize_repository_at(fixture.cwd()) {
        return;
    }

    let data = run(&fixture, &["schema", "triggers", "widget.md", "--output", "json"]);
    let formatted = run(&fixture, &["schema", "triggers", "widget.md"]);

    let value = data_value(&data, include_str!("../../schemas/output/schema-triggers.yaml"));
    let registered = &value["registered"];
    assert_eq!(registered["host"], "acme", "{value:#}");
    assert_eq!(registered["version"], "1.2.0");
    assert!(registered["manifest"].as_str().is_some_and(|path| path.ends_with("darkmatter-host.yaml")), "{value:#}");
    assert!(registered["revision"].as_str().is_some_and(|revision| !revision.is_empty()));
    // Bundle-path order: `schemas/gadget.yaml` before `schemas/widget.yaml`.
    let matched: Vec<bool> =
        registered["triggers"].as_array().unwrap().iter().map(|trigger| trigger["matched"].as_bool().unwrap()).collect();
    assert_eq!(matched, [false, true], "widget matched, gadget did not: {value:#}");
    let stdout = String::from_utf8_lossy(&formatted.stdout);
    assert!(formatted.status.success(), "{}", stderr_of(&formatted));
    assert!(stdout.contains("Registered host") && stdout.contains("acme"), "{stdout}");
}

#[test]
fn a_registration_that_does_not_load_warns_once_in_a_formatted_run() {
    let _ = include_str!("../../../lib/tests/host_fixtures/mod.rs");
    let fixture = registered("host-warning-formatted", true);

    let output = run(&fixture, &["schema", "validate", "notes.md", "widget.md"]);

    let stderr = stderr_of(&output);
    assert_eq!(stderr.matches("■ Warning: ").count(), 1, "one warning: {stderr}");
    assert!(stderr.contains(".missing/darkmatter-host.yaml"), "{stderr}");
    let text = format!("{}{stderr}", String::from_utf8_lossy(&output.stdout));
    assert!(text.contains("size"), "the loaded host still applies: {text}");
}

#[test]
fn a_registration_that_does_not_load_is_one_record_in_a_compose_data_output() {
    let _ = include_str!("../../../lib/tests/host_fixtures/mod.rs");
    let fixture = registered("host-warning-compose-json", true);

    let output = run(&fixture, &["compose", "notes.md", "--output", "json"]);

    assert!(output.status.success());
    let value = data_value(&output, include_str!("../../schemas/output/compose.yaml"));
    assert_eq!(registration_records(&value["diagnostics"]), 1, "{value:#}");
}

#[test]
fn a_registration_that_does_not_load_is_one_record_in_a_validate_data_output() {
    let _ = include_str!("../../../lib/tests/host_fixtures/mod.rs");
    let fixture = registered("host-warning-validate-json", true);

    let output = run(&fixture, &["schema", "validate", "notes.md", "--output", "json"]);

    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stdout));
    let value = data_value(&output, include_str!("../../schemas/output/schema-validate.yaml"));
    assert_eq!(registration_records(&value["diagnostics"]), 1, "{value:#}");
}

#[test]
fn a_lifecycle_binding_no_namespace_declares_refuses_the_host_at_the_binding_in_validate() {
    let _ = include_str!("../../../lib/tests/host_fixtures/mod.rs");
    let mut bundle = acme();
    let artifact = &bundle.members[&bundle.lifecycle];
    let mut parsed: Value = serde_json::from_str(artifact).expect("the artifact is JSON");
    let initialize = parsed["events"].as_array_mut().expect("events").iter_mut().find(|entry| entry["name"] == "initialize").expect("initialize");
    let timing = initialize["globals"]["declarations"].as_array_mut().expect("declarations").iter_mut().find(|declaration| declaration["root"] == "timing").expect("timing");
    timing["root"] = Value::from("typo_root");
    let mut edited = serde_json::to_string_pretty(&parsed).expect("JSON serializes");
    edited.push('\n');
    let (line, column) = edited
        .lines()
        .enumerate()
        .find_map(|(index, text)| text.find("\"typo_root\"").map(|at| (index as u64 + 1, at as u64 + 1)))
        .expect("the edit is in the artifact");
    let lifecycle = bundle.lifecycle.clone();
    bundle.members.insert(lifecycle, edited);
    let fixture = registered_bundle("host-undeclared-binding", &bundle, false);

    let output = run(&fixture, &["schema", "validate", "widget.md", "--output", "json"]);

    let value = data_value(&output, include_str!("../../schemas/output/schema-validate.yaml"));
    assert!(output.status.success(), "no host judges the widget: {value:#}");
    assert!(records(&value, "parameters/invalid-type").is_empty(), "no host schema applies: {value:#}");
    let refusals = records(&value, REGISTRATION);
    assert_eq!(refusals.len(), 1, "{value:#}");
    let source = &refusals[0]["location"];
    let file = source["file"].as_str().expect("the refusal names a file");
    assert!(std::path::Path::new(file).ends_with(".acme/schemas/globals.lifecycle.json"), "in the artifact: {value:#}");
    assert_eq!((source["line"].as_u64(), source["column"].as_u64()), (Some(line), Some(column)), "{value:#}");
    assert_eq!(refusals[0]["detail"]["reason"], "lifecycle_root_undeclared", "{value:#}");
    assert_eq!(refusals[0]["detail"]["root"], "typo_root", "{value:#}");
}

/// A malformed member the widget trigger imports (an unknown type in the
/// library) is reported at the failed declaration in the library, with the
/// same position in a data output's record and before a formatted
/// warning's message.
#[test]
fn a_malformed_imported_member_is_located_in_both_output_families() {
    let _ = include_str!("../../../lib/tests/host_fixtures/mod.rs");
    let library = crate::host_fixtures::LIBRARY.replace("number ->", "numbr ->");
    let (line, column) = library
        .lines()
        .enumerate()
        .find_map(|(index, text)| text.find("\"numbr").map(|at| (index as u64 + 1, at as u64 + 1)))
        .expect("the edit is in the library");
    let bundle = acme().with_member("schemas/library.yaml", &library);
    let fixture = registered_bundle("host-located-member", &bundle, false);

    let data = run(&fixture, &["schema", "validate", "notes.md", "--output", "json"]);
    let formatted = run(&fixture, &["schema", "validate", "notes.md"]);

    let value = data_value(&data, include_str!("../../schemas/output/schema-validate.yaml"));
    // The library is refused for itself and for its importer, both at the
    // failed declaration.
    let refusals = records(&value, "schema/unknown");
    assert_eq!(refusals.len(), 2, "{value:#}");
    for refusal in &refusals {
        let source = &refusal["location"];
        let file = source["file"].as_str().expect("the refusal names a file");
        assert!(std::path::Path::new(file).ends_with(".acme/schemas/library.yaml"), "in the library: {value:#}");
        assert_eq!((source["line"].as_u64(), source["column"].as_u64()), (Some(line), Some(column)), "{value:#}");
    }
    let stderr = stderr_of(&formatted);
    assert!(formatted.status.success(), "{stderr}");
    assert_eq!(stderr.matches("■ Warning: ").count(), 2, "one warning per refusal: {stderr}");
    let located = format!(".acme/schemas/library.yaml:{line}:{column}");
    assert!(stderr.contains(&located), "led by `{located}`: {stderr}");
}

/// A registered trigger whose condition in a nested `group` fails its type
/// grammar is reported at that condition's value, not at the payload's
/// property of the same name.
#[test]
fn a_failing_grouped_match_condition_is_located_at_its_value() {
    let _ = include_str!("../../../lib/tests/host_fixtures/mod.rs");
    let trigger = crate::host_fixtures::GROUPED_GADGET_TRIGGER.replacen("gadget: string(required)", "gadget: string(requird)", 1);
    let (line, column) = trigger
        .lines()
        .enumerate()
        .find_map(|(index, text)| text.find("string(requird)").map(|at| (index as u64 + 1, at as u64 + 1)))
        .expect("the edit is in the trigger");
    let bundle = acme().with_member("schemas/gadget.yaml", &trigger);
    let fixture = registered_bundle("host-located-condition", &bundle, false);

    let data = run(&fixture, &["schema", "validate", "notes.md", "--output", "json"]);

    let value = data_value(&data, include_str!("../../schemas/output/schema-validate.yaml"));
    let refusals = records(&value, "schema/malformed");
    assert_eq!(refusals.len(), 1, "{value:#}");
    let source = &refusals[0]["location"];
    let file = source["file"].as_str().expect("the refusal names a file");
    assert!(std::path::Path::new(file).ends_with(".acme/schemas/gadget.yaml"), "in the trigger: {value:#}");
    assert_eq!((source["line"].as_u64(), source["column"].as_u64()), (Some(line), Some(column)), "{value:#}");
}

/// A refused trigger that declares a valid `name` is shown by its label
/// beside its manifest field in a data record and in a formatted warning.
#[test]
fn a_named_refused_trigger_shows_its_label_in_both_output_families() {
    let _ = include_str!("../../../lib/tests/host_fixtures/mod.rs");
    let trigger = format!("name: gadget-schema\n{}", crate::host_fixtures::GADGET_TRIGGER.replacen("string(required)", "string(requird)", 1));
    let fixture = registered_bundle("host-labeled-refusal", &acme().with_member("schemas/gadget.yaml", &trigger), false);
    let label = "gadget-schema (schemas/gadget.yaml)";

    let data = run(&fixture, &["schema", "validate", "notes.md", "--output", "json"]);
    let value = data_value(&data, include_str!("../../schemas/output/schema-validate.yaml"));
    let refusals = records(&value, "schema/malformed");
    assert_eq!(refusals.len(), 1, "{value:#}");
    assert_eq!(refusals[0]["detail"]["name"], label, "{value:#}");
    assert_eq!(refusals[0]["detail"]["property"], "files[1]", "{value:#}");

    let formatted = run(&fixture, &["schema", "validate", "notes.md"]);
    let stderr = stderr_of(&formatted);
    assert!(stderr.contains(label), "{stderr}");
}

/// A registered trigger whose payload is a bare unlisted file reference,
/// with the same path repeated in its description, is reported at the
/// `$schema` carrier in a data output's record and before a formatted
/// warning's message, never at the description.
#[test]
fn an_unlisted_payload_reference_repeated_in_prose_is_located_at_its_carrier() {
    let _ = include_str!("../../../lib/tests/host_fixtures/mod.rs");
    let trigger = crate::host_fixtures::GADGET_TRIGGER
        .replacen("kind: schema-trigger\n", "kind: schema-trigger\ndescription: Settings may come from ./options.yaml.\n", 1)
        .replacen("$schema:\n    gadget: gadget@./library.yaml\n", "$schema: ./options.yaml\n", 1);
    let (line, column) = trigger
        .lines()
        .enumerate()
        .find_map(|(index, text)| text.strip_prefix("$schema: ").map(|_| (index as u64 + 1, "$schema: ".len() as u64 + 1)))
        .expect("the edit is in the trigger");
    let bundle = acme().with_member("schemas/gadget.yaml", &trigger);
    let fixture = registered_bundle("host-located-carrier", &bundle, false);
    fixture.write_file("home/.acme/schemas/options.yaml", "kind: schema\ntypes:\n    Options: string\n");

    let data = run(&fixture, &["schema", "validate", "notes.md", "--output", "json"]);
    let formatted = run(&fixture, &["schema", "validate", "notes.md"]);

    let value = data_value(&data, include_str!("../../schemas/output/schema-validate.yaml"));
    let refusals = records(&value, "schema/not-allowed");
    assert_eq!(refusals.len(), 1, "{value:#}");
    let source = &refusals[0]["location"];
    assert_eq!((source["line"].as_u64(), source["column"].as_u64()), (Some(line), Some(column)), "{value:#}");
    let stderr = stderr_of(&formatted);
    let located = format!(".acme/schemas/gadget.yaml:{line}:{column}");
    assert!(stderr.contains(&located), "led by `{located}`: {stderr}");
}

/// A registered trigger whose unused `types` import follows a sibling
/// declaration whose description names the same file is reported at the
/// declaration that writes the import, in a data output's record and before
/// a formatted warning's message, never at the sibling's description.
#[test]
fn an_unlisted_import_after_a_sibling_description_is_located_at_the_import() {
    let _ = include_str!("../../../lib/tests/host_fixtures/mod.rs");
    let trigger = format!(
        "{}types:\n    review-setting: 'string -> Read options from ./options.yaml.'\n    review-entry: Options@./options.yaml\n",
        crate::host_fixtures::GADGET_TRIGGER
    );
    let (line, column) = trigger
        .lines()
        .enumerate()
        .find_map(|(index, text)| text.find("Options@./options.yaml").map(|at| (index as u64 + 1, at as u64 + 1)))
        .expect("the import is in the trigger");
    let bundle = acme().with_member("schemas/gadget.yaml", &trigger);
    let fixture = registered_bundle("host-located-sibling", &bundle, false);
    fixture.write_file("home/.acme/schemas/options.yaml", "kind: schema\ntypes:\n    Options: string\n");

    let data = run(&fixture, &["schema", "validate", "notes.md", "--output", "json"]);
    let formatted = run(&fixture, &["schema", "validate", "notes.md"]);

    let value = data_value(&data, include_str!("../../schemas/output/schema-validate.yaml"));
    let refusals = records(&value, "schema/not-allowed");
    assert_eq!(refusals.len(), 1, "{value:#}");
    let source = &refusals[0]["location"];
    assert_eq!((source["line"].as_u64(), source["column"].as_u64()), (Some(line), Some(column)), "{value:#}");
    let stderr = stderr_of(&formatted);
    let located = format!(".acme/schemas/gadget.yaml:{line}:{column}");
    assert!(stderr.contains(&located), "led by `{located}`: {stderr}");
}

/// A registered trigger that omits `match` is refused in a formatted
/// warning led by the mapping that lacks it, never by the file alone.
#[test]
fn a_trigger_without_match_is_rendered_at_its_mapping() {
    let _ = include_str!("../../../lib/tests/host_fixtures/mod.rs");
    let trigger = "# The gadget trigger.\n\nkind: schema-trigger\n$schema:\n    gadget: gadget@./library.yaml\n";
    let bundle = acme().with_member("schemas/gadget.yaml", trigger);
    let fixture = registered_bundle("host-missing-match", &bundle, false);

    let formatted = run(&fixture, &["schema", "validate", "notes.md"]);

    let stderr = stderr_of(&formatted);
    assert!(formatted.status.success(), "{stderr}");
    assert_eq!(stderr.matches("■ Warning: ").count(), 1, "one warning: {stderr}");
    let located = ".acme/schemas/gadget.yaml:3:1";
    assert!(stderr.contains(located), "led by `{located}`: {stderr}");
    assert!(stderr.contains("`match`"), "names the missing field: {stderr}");
}

#[test]
fn selecting_a_host_never_migrates_a_repository_legacy_policy_file() {
    let _ = include_str!("../../../lib/tests/host_fixtures/mod.rs");
    let fixture = registered("host-passive-repository", false);
    let legacy = fixture.write_file("cwd/.darkmatter-shell-whitelist", "prefix ls\n");
    if !fixture.initialize_repository_at(fixture.cwd()) || !fixture.commit_all(fixture.cwd()) {
        return;
    }

    let validate = run(&fixture, &["schema", "validate", "widget.md"]);
    let triggers = run(&fixture, &["schema", "triggers", "widget.md"]);

    assert_eq!(validate.status.code(), Some(1), "the host still applies: {}", stderr_of(&validate));
    assert!(triggers.status.success(), "{}", stderr_of(&triggers));
    assert!(legacy.exists(), "the legacy file is left in place");
    assert!(!fixture.cwd().join(".darkmatter.yaml").exists(), "no repository configuration is written");
}

// ── loader wiring: one valid format 3 bundle, two located refusals ──────────

/// A format 1 manifest over the same members: `identify`, `triggers`, and
/// `globals` instead of `files` and `digests`.
const FORMAT_1_MANIFEST: &str = "\
kind: darkmatter-host
format_version: 1
host: acme
version: 1.0.0
identify: ./schemas/widget.yaml
triggers:
    - ./schemas/widget.yaml
globals: ./schemas/run.yaml
";

/// `md compose --output json` of `widget.md`: one spawn.
fn compose_widget(fixture: &CliProcessFixture) -> (Option<i32>, Value) {
    let output = run(fixture, &["compose", "widget.md", "--output", "json"]);
    (output.status.code(), data_value(&output, include_str!("../../schemas/output/compose.yaml")))
}

fn records<'v>(value: &'v Value, code: &str) -> Vec<&'v Value> {
    value["diagnostics"].as_array().expect("diagnostics").iter().filter(|record| record["code"] == code).collect()
}

/// The refused registration's one warning, located in the acme manifest at
/// `line`:`column`, and no host applied: the widget composes as an `md`
/// document (its `size: big` is untyped), with no foreign-document notice
/// and nothing run.
fn assert_refused_at(code: Option<i32>, value: &Value, line: u64, column: u64) -> String {
    assert_eq!(code, Some(0), "no host types the widget: {value:#}");
    assert_eq!(value["document"], "# Widget\n\nBody.", "{value:#}");
    assert!(records(value, "dm.host.foreign_document").is_empty(), "no host applies: {value:#}");
    assert!(records(value, "parameters/invalid-type").is_empty(), "no host schema judges it: {value:#}");
    assert_eq!(value["lifecycle_output"], serde_json::json!([]), "nothing ran: {value:#}");
    let refusals = records(value, REGISTRATION);
    assert_eq!(refusals.len(), 1, "{value:#}");
    let source = &refusals[0]["location"];
    let file = source["file"].as_str().expect("the refusal names a file");
    assert!(std::path::Path::new(file).ends_with(format!(".acme/{MANIFEST_NAME}")), "located at the manifest: {value:#}");
    assert_eq!((source["line"].as_u64(), source["column"].as_u64()), (Some(line), Some(column)), "{value:#}");
    refusals[0]["detail"]["reason"].as_str().expect("a reason token").to_string()
}

#[test]
fn a_format_3_bundle_types_the_document_its_trigger_matches() {
    let _ = include_str!("../../../lib/tests/host_fixtures/mod.rs");
    let fixture = registered("host-wiring-format-3", false);

    let (code, value) = compose_widget(&fixture);

    assert_eq!(code, Some(1), "the host's `size: number` rejects `big`: {value:#}");
    assert!(value["document"].is_null(), "nothing is written: {value:#}");
    assert!(records(&value, REGISTRATION).is_empty(), "the bundle loads: {value:#}");
    assert_eq!(records(&value, "dm.host.foreign_document").len(), 1, "the acme host applies: {value:#}");
    let mismatches: Vec<(u64, u64)> = records(&value, "parameters/invalid-type")
        .iter()
        .map(|record| (record["location"]["line"].as_u64().unwrap(), record["location"]["column"].as_u64().unwrap()))
        .collect();
    assert_eq!(mismatches, [(3, 9)], "located at `size: big`: {value:#}");
    assert_eq!(value["lifecycle_output"], serde_json::json!([]), "nothing ran: {value:#}");
}

#[test]
fn a_format_1_manifest_is_refused_with_an_upgrade_warning_at_its_format_version() {
    let _ = include_str!("../../../lib/tests/host_fixtures/mod.rs");
    let fixture = registered("host-wiring-format-1", false);
    fixture.write_file(format!("home/.acme/{MANIFEST_NAME}"), FORMAT_1_MANIFEST);

    let (code, value) = compose_widget(&fixture);

    // `format_version: 1` is line 2; its value starts at column 17.
    let reason = assert_refused_at(code, &value, 2, 17);
    assert_eq!(reason, "unsupported_format", "the upgrade warning: {value:#}");
    assert_eq!(records(&value, REGISTRATION)[0]["detail"]["version"], 1, "{value:#}");
}

#[test]
fn a_member_that_fails_its_digest_is_refused_at_its_files_entry() {
    let _ = include_str!("../../../lib/tests/host_fixtures/mod.rs");
    let fixture = registered("host-wiring-digest", false);
    // Still a valid trigger matching the widget, but not the bytes the
    // manifest addresses.
    fixture.write_file("home/.acme/schemas/widget.yaml", "kind: schema-trigger\nmatch:\n    widget: object(required)\n");

    let (code, value) = compose_widget(&fixture);

    // `files[0]` (`- ./schemas/widget.yaml`) is line 6; its value starts at
    // column 7.
    let reason = assert_refused_at(code, &value, 6, 7);
    let detail = &records(&value, REGISTRATION)[0]["detail"];
    assert_eq!(reason, "digest_mismatch", "{value:#}");
    assert!(detail["property"] == "files[0]" && detail["value"] == "./schemas/widget.yaml", "names the member field and file: {detail:#}");
}

// ── registered YAML kinds ────────────────────────────────────────────────────

/// A registered definition of `kind: roster`.
const ROSTER: &str = "kind: yaml-schema\n$schema:\n    kind: literal(roster; required)\n    platforms: string[](required)\n";

#[test]
fn schema_validate_judges_a_yaml_document_by_a_registered_hosts_kind() {
    let _ = include_str!("../../../lib/tests/host_fixtures/mod.rs");
    let fixture = registered_bundle("host-yaml-kind", &acme().with_file("schemas/roster.yaml", ROSTER), false);
    fixture.write_file("cwd/team.yaml", "kind: roster\nplatforms: 3\n");
    fixture.write_file("cwd/crew.yaml", "kind: roster\nplatforms: [linux]\n");

    let output = run(&fixture, &["schema", "validate", "--output", "json", "team.yaml", "crew.yaml"]);

    assert_eq!(output.status.code(), Some(1), "{}", String::from_utf8_lossy(&output.stdout));
    let value = data_value(&output, include_str!("../../schemas/output/schema-validate.yaml"));
    let files = value["files"].as_array().expect("one record per file");
    let problems: Vec<&str> = files[0]["problems"].as_array().unwrap().iter().filter_map(|problem| problem["path"].as_str()).collect();
    assert_eq!(problems, ["/platforms"], "{value:#}");
    assert_eq!(files[1]["valid"], true, "{value:#}");
}

/// A blank `types:` on the registered definition is no named types: `md`
/// loads the host, so its trigger judges the widget and its kind judges the
/// crew, with no registration warning; the same text validates standalone.
#[test]
fn a_blank_types_table_on_a_registered_kind_keeps_the_host() {
    let _ = include_str!("../../../lib/tests/host_fixtures/mod.rs");
    let definition = format!("{ROSTER}types:\n");
    let fixture = registered_bundle("host-yaml-blank-types", &acme().with_file("schemas/roster.yaml", &definition), false);
    fixture.write_file("cwd/crew.yaml", "kind: roster\nplatforms: [linux]\n");
    fixture.write_file("cwd/roster-definition.yaml", &definition);

    let output = run(&fixture, &["schema", "validate", "--output", "json", "widget.md", "crew.yaml", "roster-definition.yaml"]);

    assert_eq!(output.status.code(), Some(1), "the widget is invalid: {}", String::from_utf8_lossy(&output.stdout));
    let value = data_value(&output, include_str!("../../schemas/output/schema-validate.yaml"));
    assert_eq!(value.get("diagnostics").map_or(0, registration_records), 0, "the host loads: {value:#}");
    let files = value["files"].as_array().expect("one record per file");
    let problems: Vec<&str> = files[0]["problems"].as_array().unwrap().iter().filter_map(|problem| problem["path"].as_str()).collect();
    assert_eq!(problems, ["/widget/size"], "the host's trigger applies: {value:#}");
    assert_eq!(files[1]["valid"], true, "the host's kind applies: {value:#}");
    assert_eq!(files[2]["valid"], true, "the definition validates standalone: {value:#}");
}

#[test]
fn schema_validate_refuses_a_kind_two_registered_hosts_define_differently() {
    let _ = include_str!("../../../lib/tests/host_fixtures/mod.rs");
    let fixture = registered_bundle("host-yaml-duplicate", &acme().with_file("schemas/roster.yaml", ROSTER), false);
    let mut beta = acme().with_file("schemas/roster.yaml", &ROSTER.replace("string[]", "number[]"));
    beta.host = "beta".into();
    beta.members.insert("schemas/globals.lifecycle.json".into(), crate::host_fixtures::lifecycle_artifact_for("beta", &[("schemas/run.yaml", crate::host_fixtures::RUN_NAMESPACE)]));
    for (file, text) in beta.files_with_manifest() {
        fixture.write_file(format!("home/.beta/{file}"), &text);
    }
    fixture.write_file("home/.darkmatter.yaml", &format!("register:\n  - ./.acme/{MANIFEST_NAME}\n  - ./.beta/{MANIFEST_NAME}\n"));
    fixture.write_file("cwd/team.yaml", "kind: roster\nplatforms: []\n");

    let output = run(&fixture, &["schema", "validate", "--output", "json", "team.yaml"]);

    assert_eq!(output.status.code(), Some(1), "{}", String::from_utf8_lossy(&output.stdout));
    let value = data_value(&output, include_str!("../../schemas/output/schema-validate.yaml"));
    // Separator-neutral: a Windows path is serialized with `\\`.
    let text = value["files"][0].to_string().replace("\\\\", "/");
    assert!(text.contains("roster"), "{value:#}");
    assert!(text.contains(".acme/schemas/roster.yaml") && text.contains(".beta/schemas/roster.yaml"), "both definitions are named: {value:#}");
}

/// A trigger matching every document with a `team` string, declaring `agent`
/// as `type`.
fn team_trigger(agent: &str) -> String {
    format!("kind: schema-trigger\nmatch:\n    team: string(required)\n$schema:\n    agent: {agent}\n")
}

#[test]
fn two_matched_triggers_that_disagree_are_one_coded_conflict_naming_both() {
    let _ = include_str!("../../../lib/tests/host_fixtures/mod.rs");
    let bundle = acme().with_file("schemas/a.yaml", &team_trigger("number")).with_file("schemas/b.yaml", &team_trigger("boolean"));
    let fixture = registered_bundle("host-trigger-conflict", &bundle, false);
    fixture.write_file("cwd/team.md", "---\nteam: core\n---\n# Team\n");

    let validate = run(&fixture, &["schema", "validate", "--output", "json", "team.md"]);
    let value = data_value(&validate, include_str!("../../schemas/output/schema-validate.yaml"));
    let record = &value["files"][0];
    assert_eq!(record["code"], "dm.host.trigger_conflict", "{value:#}");
    let related: Vec<&str> = record["related"].as_array().expect("related triggers").iter().filter_map(Value::as_str).collect();
    let ends = |index: usize, tail: &str| related.get(index).is_some_and(|path| std::path::Path::new(path).ends_with(tail));
    assert!(related.len() == 2 && ends(0, "schemas/a.yaml") && ends(1, "schemas/b.yaml"), "{value:#}");
    assert_ne!(validate.status.code(), Some(0), "{value:#}");

    let compose = run(&fixture, &["compose", "team.md", "--output", "json"]);
    let value: Value = serde_json::from_slice(&compose.stdout).expect("one JSON value");
    let codes: Vec<&str> = value["diagnostics"].as_array().into_iter().flatten().filter_map(|record| record["code"].as_str()).collect();
    assert!(codes.contains(&"schema/conflict"), "{value:#}");
    assert!(!compose.status.success(), "{value:#}");
}

/// `md schema triggers` over `team.md` with `a` and `b` declaring `agent`,
/// as data and formatted.
fn team_triggers(name: &str, a: &str, b: &str) -> Option<(Output, Output)> {
    let bundle = acme().with_file("schemas/a.yaml", &team_trigger(a)).with_file("schemas/b.yaml", &team_trigger(b));
    let fixture = registered_bundle(name, &bundle, false);
    fixture.write_file("cwd/team.md", "---\nteam: core\n---\n# Team\n");
    if !fixture.initialize_repository_at(fixture.cwd()) {
        return None;
    }
    Some((
        run(&fixture, &["schema", "triggers", "team.md", "--output", "json"]),
        run(&fixture, &["schema", "triggers", "team.md"]),
    ))
}

/// The registered triggers `matched` in the data value, by file name.
fn matched_registered(value: &Value) -> Vec<String> {
    value["registered"]["triggers"]
        .as_array()
        .expect("registered triggers")
        .iter()
        .filter(|trigger| trigger["matched"] == true)
        .filter_map(|trigger| trigger["source"].as_str())
        .filter_map(|source| std::path::Path::new(source).file_name()?.to_str().map(str::to_owned))
        .collect()
}

#[test]
fn schema_triggers_reports_conflicting_registered_matches_as_a_failed_preparation() {
    let _ = include_str!("../../../lib/tests/host_fixtures/mod.rs");
    let Some((data, formatted)) = team_triggers("host-triggers-conflict", "number", "boolean") else { return };

    let value = data_value(&data, include_str!("../../schemas/output/schema-triggers.yaml"));
    assert_eq!(data.status.code(), Some(1), "{value:#}");
    assert_eq!(value["outcome"], "failure", "{value:#}");
    assert_eq!(matched_registered(&value), ["a.yaml", "b.yaml"], "both matches are still listed: {value:#}");
    let conflict = &value["registered"]["conflict"];
    let ends = |key: &str, tail: &str| conflict[key].as_str().is_some_and(|path| std::path::Path::new(path).ends_with(tail));
    assert!(ends("first", "schemas/a.yaml") && ends("second", "schemas/b.yaml"), "{value:#}");
    assert_eq!(conflict["subject"], "agent", "{value:#}");
    let records: Vec<&Value> =
        value["diagnostics"].as_array().expect("diagnostics").iter().filter(|record| record["code"] == "schema/conflict").collect();
    assert_eq!(records.len(), 1, "{value:#}");
    assert_eq!(records[0]["severity"], "error", "{value:#}");

    let stdout = String::from_utf8_lossy(&formatted.stdout).replace('\\', "/");
    assert_eq!(formatted.status.code(), Some(1), "{stdout}{}", stderr_of(&formatted));
    assert!(stdout.contains("schema/conflict"), "{stdout}");
    assert!(stdout.contains("schemas/a.yaml") && stdout.contains("schemas/b.yaml"), "both files are named: {stdout}");
}

/// Two named triggers' conflict shows each label beside its file: in the
/// data conflict, its record, and the formatted trace.
#[test]
fn schema_triggers_names_conflicting_named_triggers_by_their_labels() {
    let _ = include_str!("../../../lib/tests/host_fixtures/mod.rs");
    let named = |name: &str, agent: &str| format!("name: {name}\n{}", team_trigger(agent));
    let bundle = acme().with_file("schemas/a.yaml", &named("alpha-schema", "number")).with_file("schemas/b.yaml", &named("beta-schema", "boolean"));
    let fixture = registered_bundle("host-triggers-labeled-conflict", &bundle, false);
    fixture.write_file("cwd/team.md", "---\nteam: core\n---\n# Team\n");
    if !fixture.initialize_repository_at(fixture.cwd()) {
        return;
    }

    let data = run(&fixture, &["schema", "triggers", "team.md", "--output", "json"]);
    let value = data_value(&data, include_str!("../../schemas/output/schema-triggers.yaml"));
    let conflict = &value["registered"]["conflict"];
    assert_eq!((conflict["first_name"].as_str(), conflict["second_name"].as_str()), (Some("alpha-schema"), Some("beta-schema")), "{value:#}");
    let first = conflict["first"].as_str().expect("the first file");
    let record = value["diagnostics"].as_array().expect("diagnostics").iter().find(|record| record["code"] == "schema/conflict");
    let triggers = record.map(|record| &record["detail"]["triggers"]).cloned().unwrap_or_default();
    assert_eq!(triggers[0]["name"], "alpha-schema", "{value:#}");
    assert_eq!(triggers[0]["file"], first.replace('\\', "/"), "{value:#}");
    assert_eq!(triggers[1]["name"], "beta-schema", "{value:#}");

    let formatted = run(&fixture, &["schema", "triggers", "team.md"]);
    let stdout = String::from_utf8_lossy(&formatted.stdout).replace('\\', "/");
    let line = stdout.lines().find(|line| line.contains("conflict on")).unwrap_or_default();
    assert!(line.contains("alpha-schema (") && line.contains("beta-schema ("), "{stdout}");
}

/// A narrowing that moves a description or rule to another alternative of
/// a key every arm of a root union shares is the same coded conflict on
/// every route: validation, composition, and the trigger trace.
#[test]
fn a_narrowing_that_moves_rules_between_alternatives_conflicts_on_every_route() {
    let _ = include_str!("../../../lib/tests/host_fixtures/mod.rs");
    let wide = |scalar: &str| {
        format!("kind: schema-trigger\nmatch:\n    team: string(required)\n$schema:\n    review-model:\n        - \"{scalar} -> single model\"\n        - \"string[] -> model choices\"\n")
    };
    let union = |first: &str, second: &str| {
        let key = format!("      review-model:\n          - \"{first}\"\n          - \"{second}\"\n");
        format!(
            "kind: schema-trigger\nmatch:\n    team: string(required)\n$schema:\n    - prompt: string(required)\n      sections: null\n{key}    - sections: object(required)\n      prompt: null\n{key}"
        )
    };
    for (name, scalar, narrowed) in [
        ("host-arm-swap-descriptions", "string", union("enum(claude, codex) -> model choices", "string[] -> single model")),
        ("host-arm-move-rule", "string(no-coerce)", union("enum(claude, codex) -> single model", "string(no-coerce)[] -> model choices")),
    ] {
        let bundle = acme().with_file("schemas/a.yaml", &wide(scalar)).with_file("schemas/b.yaml", &narrowed);
        let fixture = registered_bundle(name, &bundle, false);
        fixture.write_file("cwd/team.md", "---\nteam: core\nprompt: Say hello\n---\n# Team\n");
        if !fixture.initialize_repository_at(fixture.cwd()) {
            return;
        }

        let validate = run(&fixture, &["schema", "validate", "--output", "json", "team.md"]);
        let value = data_value(&validate, include_str!("../../schemas/output/schema-validate.yaml"));
        assert_eq!(value["files"][0]["code"], "dm.host.trigger_conflict", "{name}: {value:#}");
        assert!(value["files"][0]["message"].as_str().is_some_and(|message| message.contains("`review-model`")), "{name}: {value:#}");
        assert_ne!(validate.status.code(), Some(0), "{name}: {value:#}");

        let compose = run(&fixture, &["compose", "team.md", "--output", "json"]);
        let value: Value = serde_json::from_slice(&compose.stdout).expect("one JSON value");
        let codes: Vec<&str> = value["diagnostics"].as_array().into_iter().flatten().filter_map(|record| record["code"].as_str()).collect();
        assert!(codes.contains(&"schema/conflict"), "{name}: {value:#}");
        assert!(!compose.status.success(), "{name}: {value:#}");

        let triggers = run(&fixture, &["schema", "triggers", "team.md", "--output", "json"]);
        let value = data_value(&triggers, include_str!("../../schemas/output/schema-triggers.yaml"));
        assert_eq!(triggers.status.code(), Some(1), "{name}: {value:#}");
        assert_eq!(value["registered"]["conflict"]["subject"], "review-model", "{name}: {value:#}");
    }
}

/// A list narrowed by a key every arm of a root union shares (a string
/// list under a list of strings or numbers) prepares on every route, and
/// the narrowed layer still judges the document.
#[test]
fn a_list_narrowing_shared_by_a_root_union_prepares_on_every_route() {
    let _ = include_str!("../../../lib/tests/host_fixtures/mod.rs");
    let wide = "kind: schema-trigger\nmatch:\n    team: string(required)\n$schema:\n    review-model: \"(string | number)[]\"\n";
    let key = "      review-model: \"string[]\"\n";
    let union = format!(
        "kind: schema-trigger\nmatch:\n    team: string(required)\n$schema:\n    - prompt: string(required)\n      sections: null\n{key}    - sections: object(required)\n      prompt: null\n{key}"
    );
    let bundle = acme().with_file("schemas/a.yaml", wide).with_file("schemas/b.yaml", &union);
    let fixture = registered_bundle("host-list-narrowing", &bundle, false);
    fixture.write_file("cwd/team.md", "---\nteam: core\nprompt: Say hello\nreview-model: [claude]\n---\n# Team\n");
    fixture.write_file("cwd/bad.md", "---\nteam: core\nprompt: Say hello\nreview-model: [{ name: claude }]\n---\n# Team\n");
    if !fixture.initialize_repository_at(fixture.cwd()) {
        return;
    }
    let codes = |value: &Value, key: &str| -> Vec<String> {
        value[key].as_array().into_iter().flatten().filter_map(|record| record["code"].as_str().map(str::to_owned)).collect()
    };

    let validate = run(&fixture, &["schema", "validate", "--output", "json", "team.md"]);
    let value = data_value(&validate, include_str!("../../schemas/output/schema-validate.yaml"));
    assert_eq!(validate.status.code(), Some(0), "{value:#}");
    let bad = run(&fixture, &["schema", "validate", "--output", "json", "bad.md"]);
    let value = data_value(&bad, include_str!("../../schemas/output/schema-validate.yaml"));
    assert_eq!(bad.status.code(), Some(1), "the narrowed list judges the item: {value:#}");
    assert!(!codes(&value, "files").iter().any(|code| code == "integration/conflict"), "{value:#}");

    let compose = run(&fixture, &["compose", "team.md", "--output", "json"]);
    let value: Value = serde_json::from_slice(&compose.stdout).expect("one JSON value");
    assert!(compose.status.success(), "{value:#}");
    assert!(!codes(&value, "diagnostics").iter().any(|code| code == "integration/conflict"), "{value:#}");

    let triggers = run(&fixture, &["schema", "triggers", "team.md", "--output", "json"]);
    let value = data_value(&triggers, include_str!("../../schemas/output/schema-triggers.yaml"));
    assert_eq!(triggers.status.code(), Some(0), "{value:#}");
    assert_eq!(matched_registered(&value), ["a.yaml", "b.yaml"], "{value:#}");
    assert!(value["registered"]["conflict"].is_null(), "{value:#}");
}

/// A described stored list narrowed by the same list written inline, and a
/// stored list beside its exact inline body (in the reverse file order),
/// prepare on every route, and the layer still judges the document.
#[test]
fn a_stored_list_compared_with_its_inline_spelling_prepares_on_every_route() {
    let _ = include_str!("../../../lib/tests/host_fixtures/mod.rs");
    let head = "kind: schema-trigger\nmatch:\n    team: string(required)\n";
    let stored = |use_site: &str| {
        format!("{head}types:\n    Models: \"(string | {{ id: string }})[]\"\n$schema:\n    review-model: \"{use_site}\"\n    spare: Models\n")
    };
    let inline = |ty: &str| format!("{head}$schema:\n    review-model: \"{ty}\"\n");
    let probes = [
        ("host-described-alias", stored("Models -> Models reviewed"), inline("{ id: string }[] -> Models reviewed"), "[{ id: claude }]", "[claude]"),
        ("host-equivalent-list", inline("(string | { id: string })[]"), stored("Models"), "[claude, { id: codex }]", "[{ id: [1] }]"),
    ];
    let codes = |value: &Value, key: &str| -> Vec<String> {
        value[key].as_array().into_iter().flatten().filter_map(|record| record["code"].as_str().map(str::to_owned)).collect()
    };
    for (name, a, b, good, bad) in probes {
        let bundle = acme().with_file("schemas/a.yaml", &a).with_file("schemas/b.yaml", &b);
        let fixture = registered_bundle(name, &bundle, false);
        fixture.write_file("cwd/team.md", &format!("---\nteam: core\nprompt: Say hello\nreview-model: {good}\n---\n# Team\n"));
        fixture.write_file("cwd/bad.md", &format!("---\nteam: core\nprompt: Say hello\nreview-model: {bad}\n---\n# Team\n"));
        if !fixture.initialize_repository_at(fixture.cwd()) {
            return;
        }

        let validate = run(&fixture, &["schema", "validate", "--output", "json", "team.md"]);
        let value = data_value(&validate, include_str!("../../schemas/output/schema-validate.yaml"));
        assert_eq!(validate.status.code(), Some(0), "{name}: {value:#}");
        let refused = run(&fixture, &["schema", "validate", "--output", "json", "bad.md"]);
        let value = data_value(&refused, include_str!("../../schemas/output/schema-validate.yaml"));
        assert_eq!(refused.status.code(), Some(1), "{name}: the layer judges the item: {value:#}");
        assert!(!codes(&value, "files").iter().any(|code| code == "integration/conflict"), "{name}: {value:#}");

        let compose = run(&fixture, &["compose", "team.md", "--output", "json"]);
        let value: Value = serde_json::from_slice(&compose.stdout).expect("one JSON value");
        assert!(compose.status.success(), "{name}: {value:#}");
        assert!(!codes(&value, "diagnostics").iter().any(|code| code == "integration/conflict"), "{name}: {value:#}");

        let triggers = run(&fixture, &["schema", "triggers", "team.md", "--output", "json"]);
        let value = data_value(&triggers, include_str!("../../schemas/output/schema-triggers.yaml"));
        assert_eq!(triggers.status.code(), Some(0), "{name}: {value:#}");
        assert_eq!(matched_registered(&value), ["a.yaml", "b.yaml"], "{name}: {value:#}");
        assert!(value["registered"]["conflict"].is_null(), "{name}: {value:#}");

        let clean = run(&fixture, &["clean", "team.md", "--output", "json"]);
        let value = data_value(&clean, include_str!("../../schemas/output/clean.yaml"));
        assert_eq!(clean.status.code(), Some(0), "{name}: {value:#}");
        assert!(!value.to_string().contains("integration/conflict"), "{name}: {value:#}");
    }
}

/// A recursive named tree and the same tree written as one inline
/// unfolding prepare on every route, and the layer still judges a child.
#[test]
fn a_recursive_reference_and_its_inline_unfolding_prepare_on_every_route() {
    let _ = include_str!("../../../lib/tests/host_fixtures/mod.rs");
    let trigger = |ty: &str| {
        format!(
            "kind: schema-trigger\nmatch:\n    team: string(required)\ntypes:\n    Node: \"{{ name: string, children: Node[] }}\"\n$schema:\n    review-model: \"{ty}\"\n"
        )
    };
    let bundle = acme().with_file("schemas/a.yaml", &trigger("Node")).with_file("schemas/b.yaml", &trigger("{ name: string, children: Node[] }"));
    let fixture = registered_bundle("host-recursive-unfolding", &bundle, false);
    let tree = |leaf: &str| format!("---\nteam: core\nprompt: Say hello\nreview-model: {{ name: root, children: [{{ name: {leaf} }}] }}\n---\n# Team\n");
    fixture.write_file("cwd/team.md", &tree("leaf"));
    fixture.write_file("cwd/bad.md", &tree("[1]"));
    if !fixture.initialize_repository_at(fixture.cwd()) {
        return;
    }
    let codes = |value: &Value, key: &str| -> Vec<String> {
        value[key].as_array().into_iter().flatten().filter_map(|record| record["code"].as_str().map(str::to_owned)).collect()
    };

    let validate = run(&fixture, &["schema", "validate", "--output", "json", "team.md"]);
    let value = data_value(&validate, include_str!("../../schemas/output/schema-validate.yaml"));
    assert_eq!(validate.status.code(), Some(0), "{value:#}");
    let refused = run(&fixture, &["schema", "validate", "--output", "json", "bad.md"]);
    let value = data_value(&refused, include_str!("../../schemas/output/schema-validate.yaml"));
    assert_eq!(refused.status.code(), Some(1), "the layer judges the child: {value:#}");
    assert!(!codes(&value, "files").iter().any(|code| code == "integration/conflict"), "{value:#}");

    let compose = run(&fixture, &["compose", "team.md", "--output", "json"]);
    let value: Value = serde_json::from_slice(&compose.stdout).expect("one JSON value");
    assert!(compose.status.success(), "{value:#}");
    assert!(!codes(&value, "diagnostics").iter().any(|code| code == "integration/conflict"), "{value:#}");

    let triggers = run(&fixture, &["schema", "triggers", "team.md", "--output", "json"]);
    let value = data_value(&triggers, include_str!("../../schemas/output/schema-triggers.yaml"));
    assert_eq!(triggers.status.code(), Some(0), "{value:#}");
    assert_eq!(matched_registered(&value), ["a.yaml", "b.yaml"], "{value:#}");
    assert!(value["registered"]["conflict"].is_null(), "{value:#}");

    let clean = run(&fixture, &["clean", "team.md", "--output", "json"]);
    let value = data_value(&clean, include_str!("../../schemas/output/clean.yaml"));
    assert_eq!(clean.status.code(), Some(0), "{value:#}");
    assert!(!value.to_string().contains("integration/conflict"), "{value:#}");
}

#[test]
fn a_narrower_registered_list_item_type_prepares_on_every_route() {
    let _ = include_str!("../../../lib/tests/host_fixtures/mod.rs");
    let trigger = |ty: &str| format!("kind: schema-trigger\nmatch:\n    team: string(required)\n$schema:\n    review-model: \"{ty}\"\n");
    let bundle = acme()
        .with_file("schemas/a.yaml", &trigger("(string | number)[]"))
        .with_file("schemas/b.yaml", &trigger("enum(claude, codex)[]"));
    let fixture = registered_bundle("host-list-item-narrowing", &bundle, false);
    fixture.write_file("cwd/team.md", "---\nteam: core\nreview-model: [claude]\n---\n# Team\n");
    fixture.write_file("cwd/bad.md", "---\nteam: core\nreview-model: [gemini]\n---\n# Team\n");
    if !fixture.initialize_repository_at(fixture.cwd()) {
        return;
    }
    for args in [
        &["schema", "validate", "team.md", "--output", "json"][..],
        &["compose", "team.md", "--output", "json"],
        &["schema", "triggers", "team.md", "--output", "json"],
        &["clean", "team.md", "--output", "json"],
    ] {
        let output = run(&fixture, args);
        let value: Value = serde_json::from_slice(&output.stdout).expect("one JSON value");
        assert!(output.status.success(), "{args:?}: {value:#}");
        assert!(!value.to_string().contains("integration/conflict"), "{args:?}: {value:#}");
    }
    let refused = run(&fixture, &["schema", "validate", "bad.md", "--output", "json"]);
    let value = data_value(&refused, include_str!("../../schemas/output/schema-validate.yaml"));
    assert_eq!(refused.status.code(), Some(1), "{value:#}");
    assert!(value.to_string().contains("/review-model/0"), "{value:#}");
    assert!(!value.to_string().contains("integration/conflict"), "{value:#}");
}

#[test]
fn schema_triggers_reports_compatible_registered_matches_as_success() {
    let _ = include_str!("../../../lib/tests/host_fixtures/mod.rs");
    let Some((data, formatted)) = team_triggers("host-triggers-compatible", "number", "number") else { return };

    let value = data_value(&data, include_str!("../../schemas/output/schema-triggers.yaml"));
    assert_eq!(data.status.code(), Some(0), "{value:#}");
    assert_eq!(matched_registered(&value), ["a.yaml", "b.yaml"], "{value:#}");
    assert!(value["registered"]["conflict"].is_null(), "{value:#}");
    let stdout = String::from_utf8_lossy(&formatted.stdout);
    assert!(formatted.status.success(), "{stdout}{}", stderr_of(&formatted));
    assert!(!stdout.contains("schema/conflict"), "{stdout}");
}

#[test]
fn schema_validate_keeps_document_root_rules_over_a_registered_root_union() {
    let _ = include_str!("../../../lib/tests/host_fixtures/mod.rs");
    let union = "kind: schema-trigger\nmatch:\n    team: string(required)\n$schema:\n    - prompt: string(required)\n      sections: null\n    - sections: object(required)\n      prompt: null\n";
    let fixture = registered_bundle("host-union-higher-rules", &acme().with_file("schemas/inline.yaml", union), false);
    let closed = "$schema:\n  $constraints: { closed: true }\n  team: string\n  prompt: string\n";
    let either = "$schema:\n  - x: string(required)\n  - y: number(required)\n";
    let documents = [
        ("closed-extra.md", format!("{closed}team: core\nprompt: hi\nextra: hi\n"), false),
        ("closed.md", format!("{closed}team: core\nprompt: hi\n"), true),
        ("union.md", format!("{either}team: core\nprompt: hi\nx: a\n"), true),
        ("union-no-arm.md", format!("{either}team: core\nprompt: hi\n"), false),
    ];
    for (name, frontmatter, _) in &documents {
        fixture.write_file(format!("cwd/{name}"), &format!("---\n{frontmatter}---\n# Doc\n"));
    }

    let mut args = vec!["schema", "validate", "--output", "json"];
    args.extend(documents.iter().map(|(name, _, _)| *name));
    let output = run(&fixture, &args);

    let value = data_value(&output, include_str!("../../schemas/output/schema-validate.yaml"));
    for (record, (name, _, valid)) in value["files"].as_array().expect("one record per file").iter().zip(&documents) {
        assert_eq!(record["valid"], *valid, "{name}: {value:#}");
        assert!(record.get("code").is_none_or(Value::is_null), "{name} prepares: {value:#}");
    }
}

/// A registered trigger's example naming the file its payload also imports
/// is reported at the example's declaration, not the working import; an
/// example a shared library declaration writes is reported in the library,
/// naming each importing trigger. Both output families carry the position.
#[test]
fn an_example_refusal_is_located_at_the_declaration_that_writes_it_in_both_output_families() {
    let _ = include_str!("../../../lib/tests/host_fixtures/mod.rs");
    let example = "\"string(example(./library.yaml))\"";
    let trigger = format!("{}    review-entry: {example}\n", crate::host_fixtures::GADGET_TRIGGER);
    let library = crate::host_fixtures::LIBRARY.replacen(
        "        size: \"number -> The widget's size.\"\n",
        "        size: \"number -> The widget's size.\"\n        settings: Options@./options.yaml\n        last_updated: \"string(example(./options.yaml))\"\n",
        1,
    );
    let shared = acme()
        .with_file("schemas/options.yaml", "kind: schema\ntypes:\n    Options:\n        verbose: boolean\n")
        .with_member("schemas/library.yaml", &library)
        .with_member("schemas/gadget.yaml", &format!("{}    widget: widget@./library.yaml\n", crate::host_fixtures::GADGET_TRIGGER));
    let position = |text: &str, needle: &str| {
        text.lines()
            .enumerate()
            .find_map(|(index, line)| line.find(needle).map(|at| (index as u64 + 1, at as u64 + 1)))
            .expect("the needle is in the text")
    };
    let cases = [
        ("host-example-beside-import", acme().with_member("schemas/gadget.yaml", &trigger), "gadget.yaml", position(&trigger, example)),
        ("host-example-inherited", shared, "library.yaml", position(&library, "\"string(example(./options.yaml))\"")),
    ];
    for (name, bundle, file, (line, column)) in cases {
        let fixture = registered_bundle(name, &bundle, false);

        let data = run(&fixture, &["schema", "validate", "notes.md", "--output", "json"]);
        let formatted = run(&fixture, &["schema", "validate", "notes.md"]);

        let value = data_value(&data, include_str!("../../schemas/output/schema-validate.yaml"));
        let refusals = records(&value, "schema/malformed");
        assert!(!refusals.is_empty(), "{name}: {value:#}");
        for refusal in &refusals {
            let source = &refusal["location"];
            assert!(source["file"].as_str().is_some_and(|path| path.ends_with(file)), "{name}: {value:#}");
            assert_eq!((source["line"].as_u64(), source["column"].as_u64()), (Some(line), Some(column)), "{name}: {value:#}");
        }
        let stderr = stderr_of(&formatted);
        let located = format!(".acme/schemas/{file}:{line}:{column}");
        assert!(stderr.contains(&located), "{name}: led by `{located}`: {stderr}");
        if file == "library.yaml" {
            let stderr = stderr.replace('`', "");
            assert!(stderr.contains("bundle member files[0] imports") && stderr.contains("bundle member files[1] imports"), "{name}: {stderr}");
            assert_registration_schema_claimed(&refusals);
        }
    }
}

/// Each library refusal names its importer, and every fact it carries is
/// claimed by the schema producer or the registration that augments it.
fn assert_registration_schema_claimed(refusals: &[&Value]) {
    use darkmatter::user_events::producer_contracts::{PRODUCER_CONTRACTS, observed_paths};
    let claimed = |id: &str| PRODUCER_CONTRACTS.iter().find(|contract| contract.id == id).unwrap();
    let (schema, registration) = (claimed("darkmatter.schema_error"), claimed("darkmatter.registration_schema"));
    for refusal in refusals {
        assert!(refusal["detail"]["importer"].as_str().is_some_and(|importer| importer.starts_with("files[")), "{refusal:#}");
        for leaf in observed_paths(&refusal["detail"]) {
            assert!(schema.supplies.contains(&leaf.as_str()) || registration.supplies.contains(&leaf.as_str()), "unclaimed `{leaf}`: {refusal:#}");
        }
        assert!(!refusal["message"].as_str().unwrap().contains("could not be prepared"), "{refusal:#}");
    }
}

/// A registered trigger whose payload names another trigger, directly or as
/// a root union's second arm, is refused as a payload cycle at the scalar or
/// arm that names it, and a payload naming a types-only library at that
/// declaration too. Both output families carry the position.
#[test]
fn a_target_refused_for_its_role_is_located_at_the_declaration_that_names_it_in_both_output_families() {
    let _ = include_str!("../../../lib/tests/host_fixtures/mod.rs");
    let head = "kind: schema-trigger\nmatch:\n    gadget: string(required)\n";
    let scalar = format!("{head}$schema: ./widget.yaml\n");
    let arm = format!("{head}$schema:\n    - gadget: string\n    - ./widget.yaml\n");
    let library = format!("{head}$schema: ./library.yaml\n");
    let cases = [
        ("host-role-scalar", &scalar, (4, 10), "schema/cycle", "trigger_payload_cycle"),
        ("host-role-arm", &arm, (6, 7), "schema/cycle", "trigger_payload_cycle"),
        ("host-role-library", &library, (4, 10), "schema/malformed", "not_a_schema_document"),
    ];
    for (name, trigger, (line, column), code, reason) in cases {
        let fixture = registered_bundle(name, &acme().with_member("schemas/gadget.yaml", trigger), false);

        let data = run(&fixture, &["schema", "validate", "notes.md", "--output", "json"]);
        let formatted = run(&fixture, &["schema", "validate", "notes.md"]);

        let value = data_value(&data, include_str!("../../schemas/output/schema-validate.yaml"));
        let refusals = records(&value, code);
        let [refusal] = refusals.as_slice() else { panic!("{name}: {value:#}") };
        let source = &refusal["location"];
        assert!(source["file"].as_str().is_some_and(|path| path.ends_with("gadget.yaml")), "{name}: {value:#}");
        assert_eq!((source["line"].as_u64(), source["column"].as_u64()), (Some(line), Some(column)), "{name}: {value:#}");
        assert_eq!(refusal["detail"]["reason"], reason, "{name}: {value:#}");
        let stderr = stderr_of(&formatted);
        let located = format!(".acme/schemas/gadget.yaml:{line}:{column}");
        assert!(stderr.contains(&located), "{name}: led by `{located}`: {stderr}");
    }
}

// ── a registered extension of `current` ─────────────────────────────────────

/// The registered host's addition to `current`.
const CURRENT_EXTENSION: &str = "\
kind: namespace-schema
namespace: current
extend: true
$schema:
    acme_pid: \"number(integer; min(1); required) -> The acme process.\"
";

/// [`acme`] with `current` extended by [`CURRENT_EXTENSION`], its artifact
/// bound to the catalog both namespace files form.
fn acme_extending_current() -> Bundle {
    use crate::host_fixtures::{RUN_NAMESPACE, catalog_hash_of, lifecycle_artifact_declaring};
    let hash = catalog_hash_of(&[("schemas/current.yaml", CURRENT_EXTENSION), ("schemas/run.yaml", RUN_NAMESPACE)]);
    acme()
        .with_file("schemas/current.yaml", CURRENT_EXTENSION)
        .with_member("schemas/globals.lifecycle.json", &lifecycle_artifact_declaring("acme", &["run"], &hash))
}

/// `md compose` of a document the host identifies admits the member the
/// host's extension adds: the check accepts a numeric use and refuses a
/// misuse before any read, and the read itself has no runtime evidence in
/// `md`, so it is `null` with the partial-capture warning. A document no
/// host identifies has no such member.
#[test]
fn compose_admits_a_registered_current_member_only_for_an_identified_document() {
    let _ = include_str!("../../../lib/tests/host_fixtures/mod.rs");
    let fixture = registered_bundle("host-current-extension", &acme_extending_current(), false);
    fixture.write_file("cwd/pid.md", "---\nwidget:\n  size: 3\n---\npid=[{{ current.acme_pid }}] min={{ min(current.acme_pid || 7, 5) }}\n");
    fixture.write_file("cwd/misuse.md", "---\nwidget:\n  size: 3\n---\n{{ keys(current.acme_pid) }}\n");
    fixture.write_file("cwd/unselected.md", "---\ntitle: Notes\n---\npid=[{{ current.acme_pid }}]\n");

    let read = run(&fixture, &["compose", "pid.md"]);
    let stdout = String::from_utf8_lossy(&read.stdout);
    assert!(read.status.success(), "{}", stderr_of(&read));
    assert!(stdout.contains("pid=[]") && stdout.contains("min=5"), "{stdout}");
    assert!(stderr_of(&read).contains("current.acme_pid"), "the unsupplied member is reported: {}", stderr_of(&read));

    let misuse = run(&fixture, &["compose", "misuse.md"]);
    assert_eq!(misuse.status.code(), Some(1), "{}", stderr_of(&misuse));
    assert!(stderr_of(&misuse).contains("keys") && !stderr_of(&misuse).contains("Partial runtime capture"), "refused before any read: {}", stderr_of(&misuse));

    let unselected = run(&fixture, &["compose", "unselected.md"]);
    assert_eq!(unselected.status.code(), Some(1), "{}", stderr_of(&unselected));
    assert!(stderr_of(&unselected).contains("current.acme_pid"), "{}", stderr_of(&unselected));
}
