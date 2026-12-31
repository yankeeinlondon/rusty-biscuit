//! `md schema validate` over whole YAML documents (`.yaml`, `.yml`).
//!
//! Wiring only: the loader's document shapes and the selection matrix are
//! judged in-process by the library suites (`yaml_document_loading.rs`,
//! `yaml_document_selection.rs`, `yaml_kind_registry.rs`). Each test here
//! proves one route or exit status reaches the rendered output, with the
//! location of the problem where there is one.

use crate::common;

use common::CliProcessFixture;
use predicates::prelude::*;
use std::path::PathBuf;

/// A user `yaml-schema` claiming `roster`; its document is [`ROSTER_DOCUMENT`].
const ROSTER_DEFINITION: &str = "\
kind: yaml-schema
$schema:
    kind: literal(roster; required)
    roster_version: literal(1; required)
    platforms: string[](required)
";

const ROSTER_DOCUMENT: &str = "kind: roster\nroster_version: 1\nplatforms: [slack]\n";

fn write(process: &CliProcessFixture, name: &str, content: &str) -> PathBuf {
    let path = process.cwd().join(name);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).unwrap();
    }
    std::fs::write(&path, content).unwrap();
    path
}

fn stdout_of(output: &std::process::Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

/// The one file record `md schema validate --output json` printed.
fn json_record(output: &std::process::Output) -> serde_json::Value {
    common::schema_validate_record(&output.stdout)
}

// ── Kind route ─────────────────────────────────────────────────────────────

#[test]
fn a_claimed_shipped_kind_validates_against_its_definition() {
    let process = CliProcessFixture::new();
    let doc = write(&process, "types.yaml", "kind: schema\ntypes:\n    title: string\n");

    process
        .command()
        .args(["schema", "validate"])
        .arg(&doc)
        .assert()
        .success()
        .stdout(predicate::str::contains("has a schema definition and is valid based on its definition"));
}

#[test]
fn the_ci_evidence_schema_validates_and_locates_a_malformed_type() {
    let schema = include_str!("../../../../schemas/ci-evidence.yaml");
    let process = CliProcessFixture::new();
    let doc = write(&process, "ci-evidence.yaml", schema);
    let output = process.command().args(["schema", "validate", "--output", "json"]).arg(&doc).output().unwrap();
    assert_eq!(output.status.code(), Some(0), "{}", stdout_of(&output));
    assert_eq!(json_record(&output)["valid"], true);

    let malformed = schema.replacen("revision: revision_attempt_key(required)", "revision: 42", 1);
    assert_ne!(malformed, schema);
    let doc = write(&process, "ci-evidence.yaml", &malformed);
    let output = process.command().args(["schema", "validate", "--output", "json"]).arg(&doc).output().unwrap();
    assert_eq!(output.status.code(), Some(1), "{}", stdout_of(&output));
    let record = json_record(&output);
    assert_eq!(record["valid"], false);
    let problem = &record["problems"][0];
    assert_eq!(problem["path"], "/types/cell_index_v2/revision");
    assert!(problem["line"].is_u64() && problem["column"].is_u64(), "{record}");
    let message = problem["message"].as_str().unwrap();
    assert!(message.contains("property `revision`") && message.contains("got number"), "{record}");
}

#[test]
fn a_kind_definition_failure_exits_1_located_on_the_value() {
    let process = CliProcessFixture::new();
    let doc = write(&process, "types.yaml", "kind: schema\ntypes: 42\n");

    let assert = process
        .command()
        .args(["schema", "validate"])
        .arg(&doc)
        .assert()
        .code(1)
        .stdout(predicate::str::contains("failed schema validation"));
    common::assert_report_marks(&stdout_of(assert.get_output()), "kind: schema\ntypes: 42\n", 2, 8);
}

#[test]
fn a_kind_semantic_check_failure_exits_1_as_a_kind_check_record() {
    let process = CliProcessFixture::new();
    let doc = write(
        &process,
        "types.yaml",
        "kind: schema\ncategories: [text]\ntypes:\n    title: string(category(media))\n",
    );

    let output = process.command().args(["schema", "validate", "--output", "json"]).arg(&doc).output().unwrap();
    assert_eq!(output.status.code(), Some(1), "{}", stdout_of(&output));
    let record = json_record(&output);
    assert_eq!(record["valid"], false);
    let problems = record["problems"].as_array().unwrap();
    assert_eq!(problems.len(), 1, "{record}");
    assert_eq!(problems[0]["kind"], "kind_check");
    assert_eq!(problems[0]["path"], "/types/title");
    assert_eq!((problems[0]["line"].as_u64(), problems[0]["column"].as_u64()), (Some(4), Some(12)));
}

// ── List documents: structural findings beside the definition ────────────

#[test]
fn control_a_valid_list_document_validates() {
    let process = CliProcessFixture::new();
    let doc = write(&process, "roster.yaml", "kind: list\ntemplate:\n    url: null\nlist:\n    - WezTerm\n    - name: Kitty\n");

    process
        .command()
        .args(["schema", "validate"])
        .arg(&doc)
        .assert()
        .success()
        .stdout(predicate::str::contains("is valid based on its definition built-in darkmatter/registration/list.yaml"));
}

#[test]
fn a_bad_list_row_exits_1_as_a_coded_located_record() {
    let process = CliProcessFixture::new();
    let doc = write(&process, "roster.yaml", "kind: list\nlist:\n    - ada\n    - 5\n");

    let output = process.command().args(["schema", "validate", "--output", "json"]).arg(&doc).output().unwrap();
    assert_eq!(output.status.code(), Some(1), "{}", stdout_of(&output));
    let record = json_record(&output);
    assert_eq!(record["valid"], false);
    let problems = record["problems"].as_array().unwrap();
    assert_eq!(problems.len(), 1, "{record}");
    assert_eq!(problems[0]["code"], "dm.list.invalid_row");
    assert_eq!(problems[0]["path"], "/list/1");
    assert_eq!(problems[0]["kind"], "type");
    assert_eq!((problems[0]["line"].as_u64(), problems[0]["column"].as_u64()), (Some(4), Some(7)));
    assert_eq!(problems[0]["detail"]["row"], 2);
    assert_eq!(problems[0]["detail"]["reason"], "wrong_type");
}

/// A malformed inline declaration field, and a bad `$state` union arm, are
/// each one coded record at the authored place, with no generic problem on
/// the carrier beside them.
#[test]
fn a_malformed_list_declaration_is_one_coded_record_at_the_authored_field() {
    let process = CliProcessFixture::new();
    for (text, path, line, column) in [
        ("kind: list\n$state:\n    name: \"number(min(\"\nlist: []\n", "/$state/name", 3, 11),
        ("kind: list\n$state: [{name: string}, 12]\nlist: [ada]\n", "/$state/1", 2, 26),
    ] {
        let doc = write(&process, "roster.yaml", text);
        let output = process.command().args(["schema", "validate", "--output", "json"]).arg(&doc).output().unwrap();
        assert_eq!(output.status.code(), Some(1), "{}", stdout_of(&output));
        let record = json_record(&output);
        let problems = record["problems"].as_array().unwrap();
        assert_eq!(problems.len(), 1, "{text}: {record}");
        assert_eq!(problems[0]["code"], "dm.list.invalid_declaration");
        assert_eq!(problems[0]["path"], path);
        assert_eq!((problems[0]["line"].as_u64(), problems[0]["column"].as_u64()), (Some(line), Some(column)), "{record}");
        assert_eq!(problems[0]["detail"]["key"], "$state");
    }
}

#[test]
fn an_unknown_list_root_key_is_reported_once_at_its_key() {
    let process = CliProcessFixture::new();
    let doc = write(&process, "roster.yaml", "kind: list\ncolour: red\nlist: []\n");

    let output = process.command().args(["schema", "validate"]).arg(&doc).output().unwrap();
    assert_eq!(output.status.code(), Some(1));
    let stdout = stdout_of(&output);
    assert!(stdout.contains("[dm.list.invalid_root]"), "{stdout}");
    common::assert_report_marks(&stdout, "kind: list\ncolour: red\nlist: []\n", 2, 1);
    // The closed definition's own unknown-key problem is the finding's.
    assert_eq!(stdout.matches("colour").count(), 3, "the bullet's pointer, message, and marked line name it once each: {stdout}");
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

/// A registered list written with the built-in `list:` rows key: one record
/// at that key with both edits, and no generic missing-`members` problem.
#[test]
fn rows_under_list_in_a_registered_list_kind_are_one_record_at_the_key() {
    let process = CliProcessFixture::new();
    register_crew_list(&process);
    let doc = write(&process, "team.yaml", "kind: crew\nlist: [ada]\n");

    let output = process.command().args(["schema", "validate", "--output", "json"]).arg(&doc).output().unwrap();
    assert_eq!(output.status.code(), Some(1), "{}", stdout_of(&output));
    let record = json_record(&output);
    let problems = record["problems"].as_array().unwrap();
    assert_eq!(problems.len(), 1, "{record}");
    assert_eq!(problems[0]["code"], "dm.list.invalid_root");
    assert_eq!(problems[0]["path"], "/list");
    assert_eq!(problems[0]["detail"]["reason"], "wrong_rows_key");
    assert_eq!((problems[0]["line"].as_u64(), problems[0]["column"].as_u64()), (Some(2), Some(1)), "{record}");
    let message = problems[0]["message"].as_str().unwrap_or_default();
    assert!(message.contains("Rename `list:` to `members:`") && message.contains("set `kind: list`"), "{record}");
}

// ── Namespace files: checked as a host's registration prepares them ────────

/// Claudine's published `loop` namespace, unedited.
const PUBLISHED_NAMESPACE: &str = include_str!("../../../../claudine/registration/loop.yaml");

#[test]
fn control_an_unedited_published_namespace_validates_as_itself() {
    let process = CliProcessFixture::new();
    let doc = write(&process, "loop.yaml", PUBLISHED_NAMESPACE);

    process
        .command()
        .args(["schema", "validate"])
        .arg(&doc)
        .assert()
        .success()
        .stdout(predicate::str::contains("is valid based on its definition built-in simplified-schema/schemas/namespace-schema.yaml"));
}

#[test]
fn a_namespace_with_a_null_description_or_an_undeclared_type_exits_1_at_the_field() {
    for (text, path, line, needle) in [
        ("kind: namespace-schema\nnamespace: thing\ndescription:\n$schema: {}\n", "/description", 3, "must not be null"),
        ("kind: namespace-schema\nnamespace: thing\n$schema:\n    item: Missing\n", "/$schema/item", 4, "unknown named type `Missing`"),
    ] {
        let process = CliProcessFixture::new();
        let doc = write(&process, "thing.yaml", text);
        let output = process.command().args(["schema", "validate", "--output", "json"]).arg(&doc).output().unwrap();
        assert_eq!(output.status.code(), Some(1), "{}", stdout_of(&output));
        let record = json_record(&output);
        let problems = record["problems"].as_array().unwrap();
        assert_eq!(problems.len(), 1, "{record}");
        assert_eq!(problems[0]["kind"], "kind_check", "{record}");
        assert_eq!(problems[0]["path"], path, "{record}");
        assert_eq!(problems[0]["line"].as_u64(), Some(line), "{record}");
        assert!(problems[0]["message"].as_str().unwrap().contains(needle), "{record}");
    }
}

/// A private type `$schema` never uses is checked too, at its declaration.
#[test]
fn a_namespace_with_an_unused_type_that_does_not_resolve_exits_1_at_its_declaration() {
    let text = |declaration: &str| {
        format!("kind: namespace-schema\nnamespace: thing\n$schema:\n    item: string\ntypes:\n    unused: {declaration}\n")
    };
    let process = CliProcessFixture::new();
    write(&process, "library.yaml", "kind: schema\ntypes:\n    x: string\n");
    let validate = |declaration: &str| {
        let doc = write(&process, "thing.yaml", &text(declaration));
        process.command().args(["schema", "validate", "--output", "json"]).arg(&doc).output().unwrap()
    };
    for declaration in ["strng", "x@./absent.yaml"] {
        let output = validate(declaration);
        assert_eq!(output.status.code(), Some(1), "{declaration}: {}", stdout_of(&output));
        let record = json_record(&output);
        let problems = record["problems"].as_array().unwrap();
        assert_eq!(problems.len(), 1, "{record}");
        assert_eq!(problems[0]["kind"], "kind_check", "{record}");
        assert_eq!(problems[0]["path"], "/types/unused", "{record}");
        assert_eq!(problems[0]["line"], 6, "{record}");
        assert_eq!(problems[0]["column"], 13, "{record}");
    }
    for declaration in ["string", "x@./library.yaml"] {
        let output = validate(declaration);
        assert_eq!(output.status.code(), Some(0), "{declaration}: {}", stdout_of(&output));
    }
}

/// A declaration that fails inside a union arm is reported at that arm,
/// not at the carrier or a valid sibling: an unresolved type in a
/// namespace's second property arm (kind check), and a constraint typo in a
/// trigger payload's second root-union arm (the definition's parse), at the
/// parser's rejected token.
#[test]
fn a_failure_inside_a_union_arm_exits_1_at_that_arm() {
    for (name, text, path, needle) in [
        (
            "thing.yaml",
            "kind: namespace-schema\nnamespace: thing\n$schema:\n    count:\n        - number\n        - Missing\n    label: string\n",
            "/$schema/count/1",
            "Missing\n",
        ),
        (
            "gadget.yaml",
            "kind: schema-trigger\nmatch:\n    gadget: string(required)\n$schema:\n    - gadget: string(required)\n    - gadget: string(requird)\n",
            "/$schema/1/gadget",
            "requird)",
        ),
    ] {
        let process = CliProcessFixture::new();
        let doc = write(&process, name, text);
        let output = process.command().args(["schema", "validate", "--output", "json"]).arg(&doc).output().unwrap();
        assert_eq!(output.status.code(), Some(1), "{}", stdout_of(&output));
        let record = json_record(&output);
        let problems = record["problems"].as_array().unwrap();
        assert_eq!(problems.len(), 1, "{record}");
        assert_eq!(problems[0]["path"], path, "{record}");
        let offset = text.find(needle).unwrap();
        let line = text[..offset].matches('\n').count() + 1;
        let column = offset - text[..offset].rfind('\n').map_or(0, |at| at + 1) + 1;
        assert_eq!(
            (problems[0]["line"].as_u64(), problems[0]["column"].as_u64()),
            (Some(line as u64), Some(column as u64)),
            "{record}"
        );
    }
}

/// R1-F1.1: a raw root-union arm whose Boolean property is reached through
/// an anchor keeps the root's reference scope when it is compiled alone.
#[test]
fn a_raw_root_union_arm_reaching_its_target_by_anchor_validates_a_yaml_document() {
    let process = CliProcessFixture::new();
    write(
        &process,
        "raw.schema.json",
        r##"{
            "$schema": "https://json-schema.org/draft/2020-12/schema",
            "$defs": {"flagged": {"$anchor": "flag", "type": "boolean"}, "other": {"type": "string"}},
            "anyOf": [
                {"type": "object", "properties": {"variant": {"const": "a"}, "anchored": {"$ref": "#flag"}}, "required": ["variant"]},
                {"type": "object", "properties": {"variant": {"const": "b"}}, "required": ["variant"]}
            ]
        }"##,
    );
    let valid = write(&process, "valid.yaml", "$schema: ./raw.schema.json\nvariant: a\nanchored: true\n");
    let output = process.command().args(["schema", "validate", "--output", "json"]).arg(&valid).output().unwrap();
    assert_eq!(output.status.code(), Some(0), "{}", stdout_of(&output));

    let invalid = write(&process, "invalid.yaml", "$schema: ./raw.schema.json\nvariant: a\nanchored: [1]\n");
    let output = process.command().args(["schema", "validate", "--output", "json"]).arg(&invalid).output().unwrap();
    assert_eq!(output.status.code(), Some(1), "{}", stdout_of(&output));
    let record = json_record(&output);
    let problems = record["problems"].as_array().unwrap();
    assert!(
        problems.iter().any(|problem| problem["path"] == "/anchored" && problem["kind"] == "type"),
        "{record}"
    );
}

#[test]
fn a_document_naming_a_namespace_as_its_schema_is_still_refused() {
    let process = CliProcessFixture::new();
    write(&process, "loop.yaml", PUBLISHED_NAMESPACE);
    let doc = write(&process, "service.yaml", "$schema: ./loop.yaml\ncount: 1\n");

    process
        .command()
        .args(["schema", "validate"])
        .arg(&doc)
        .assert()
        .code(1)
        .stdout(predicate::str::contains("has a schema definition error"))
        .stdout(predicate::str::contains("namespace-schema"));
}

/// A namespace with a `categories:` list its own annotation uses.
const CATEGORIZED_NAMESPACE: &str =
    "kind: namespace-schema\nnamespace: run\ncategories:\n    - Pass\n$schema:\n    total: number(category(Pass))\n";

#[test]
fn control_a_namespace_whose_annotations_use_its_categories_validates() {
    let process = CliProcessFixture::new();
    let doc = write(&process, "run.yaml", CATEGORIZED_NAMESPACE);
    let report = catalog_json(&process, &[doc.to_str().unwrap()], 0);
    assert_eq!(report["files"][0]["problems"], serde_json::json!([]), "{report:#}");
}

/// A non-string entry fails the namespace definition's own type check, at
/// the entry.
#[test]
fn a_namespace_category_entry_that_is_not_a_string_exits_1_at_the_entry() {
    let process = CliProcessFixture::new();
    let doc = write(&process, "run.yaml", &CATEGORIZED_NAMESPACE.replace("    - Pass\n", "    - Pass\n    - 5\n"));
    let report = catalog_json(&process, &[doc.to_str().unwrap()], 1);
    let record = &report["files"][0];
    assert_eq!(record["file"], doc.to_string_lossy().as_ref(), "{report:#}");
    let [problem] = record["problems"].as_array().unwrap().as_slice() else { panic!("one problem: {report:#}") };
    assert_eq!((problem["line"].as_u64(), problem["column"].as_u64()), (Some(5), Some(7)), "{report:#}");
}

/// A category an imported library annotates but the namespace's list does
/// not name is reported in the namespace at its list, with the event host
/// registration sends for it and both sites: the annotation in the library
/// where the author fixes it, and the list it was checked against.
#[test]
fn an_inherited_undeclared_category_exits_1_with_its_event_and_both_sites() {
    let process = CliProcessFixture::new();
    let library_text = "kind: schema\ntypes:\n    run:\n        count: number(category(pass))\n";
    let run_text = "kind: namespace-schema\nnamespace: run\ncategories:\n    - Pass\n$schema:\n    $extends: run@./library.yaml\n";
    let library = write(&process, "library.yaml", library_text);
    let doc = write(&process, "run.yaml", run_text);

    let report = catalog_json(&process, &[doc.to_str().unwrap()], 1);
    let record = &report["files"][0];
    assert_eq!(record["file"], doc.to_string_lossy().as_ref(), "{report:#}");
    let [problem] = record["problems"].as_array().unwrap().as_slice() else { panic!("one problem: {report:#}") };
    assert_eq!(
        (problem["kind"].as_str(), problem["path"].as_str(), problem["line"].as_u64(), problem["column"].as_u64()),
        (Some("kind_check"), Some("/categories"), Some(4), Some(5)),
        "the row stays in the validated document, at its list: {problem:#}"
    );
    // The values host registration reports for the same failure
    // (`host_namespaces::an_inherited_undeclared_category_is_refused_in_the_library_that_wrote_it`).
    assert_eq!(problem["code"], "schema/unknown", "{problem:#}");
    let detail = &problem["detail"];
    assert_eq!(
        (detail["reason"].as_str(), detail["category"].as_str(), detail["property"].as_str()),
        (Some("undeclared_category"), Some("pass"), Some("types.run.count")),
        "{detail:#}"
    );
    assert!(detail["namespace_file"].as_str().is_some_and(|file| file.ends_with("run.yaml")), "{detail:#}");
    let site = |value: &serde_json::Value| {
        let file = value["file"].as_str().unwrap_or_else(|| panic!("a file: {value:#}"));
        (std::path::Path::new(file).file_name().map(|name| name.to_string_lossy().into_owned()), value["line"].as_u64(), value["column"].as_u64())
    };
    assert_eq!(site(&problem["location"]), (Some("library.yaml".to_string()), Some(4), Some(23)), "at the annotation: {problem:#}");
    let [related] = problem["related"].as_array().unwrap().as_slice() else { panic!("the namespace's list: {problem:#}") };
    assert_eq!(site(related), (Some("run.yaml".to_string()), Some(4), Some(5)), "{related:#}");
    assert_eq!(related["message"], "the namespace's `categories:` list", "{related:#}");

    let plain = catalog_plain(&process, &[doc.to_str().unwrap()], 1);
    common::assert_report_marks(&plain, library_text, 4, 23);
    common::assert_report_marks(&plain, run_text, 4, 5);

    assert_eq!(std::fs::read_to_string(&library).unwrap(), library_text);
    assert_eq!(std::fs::read_to_string(&doc).unwrap(), run_text);
}

/// An annotation Darkmatter's shipped partial wrote is reported at that
/// partial's repository-relative path with its line and character column,
/// counted here from the partial's own text; the namespace's list is the
/// related site.
#[test]
fn an_undeclared_category_inherited_from_a_shipped_type_is_located_in_the_shipped_partial() {
    let partial = include_str!("../../../registration/partials/context-variables.yaml");
    let declaration = partial.find("    cwd: \"string(generated; category(Invocation))").expect("the `cwd` declaration");
    let start = declaration + partial[declaration..].find("category(Invocation)").expect("its annotation");
    let line_start = partial[..start].rfind('\n').map_or(0, |index| index + 1);
    let (line, column) = (partial[..start].matches('\n').count() + 1, partial[line_start..start].chars().count() + 1);

    let process = CliProcessFixture::new();
    let run_text = "kind: namespace-schema\nnamespace: run\ncategories: [Pass]\n$schema:\n    $extends: context@darkmatter:context-variables\n";
    let doc = write(&process, "run.yaml", run_text);
    let report = catalog_json(&process, &[doc.to_str().unwrap()], 1);
    let record = &report["files"][0];
    let [problem] = record["problems"].as_array().unwrap().as_slice() else { panic!("one problem: {report:#}") };
    assert_eq!(
        (problem["code"].as_str(), problem["detail"]["reason"].as_str(), problem["detail"]["property"].as_str()),
        (Some("schema/unknown"), Some("undeclared_category"), Some("types.context.cwd")),
        "{problem:#}"
    );
    let site = |value: &serde_json::Value| {
        let file = value["file"].as_str().unwrap_or_else(|| panic!("a file: {value:#}")).replace('\\', "/");
        (file, value["line"].as_u64(), value["column"].as_u64())
    };
    let shipped = "darkmatter/registration/partials/context-variables.yaml".to_string();
    assert_eq!(site(&problem["location"]), (shipped, Some(line as u64), Some(column as u64)), "{problem:#}");
    let [related] = problem["related"].as_array().unwrap().as_slice() else { panic!("the namespace's list: {problem:#}") };
    let (file, line, column) = site(related);
    assert!(file.ends_with("/run.yaml"), "{related:#}");
    assert_eq!((line, column), (Some(3), Some(13)), "{related:#}");
}

/// A checkout copy of the shipped definition `shipped` at its
/// repository-relative path `relative`, with its root closure removed, is
/// the selected definition: `document` passes it (exit `0`), and so does
/// `document` with an added `note`, which only the compiled closed
/// definition would refuse.
fn assert_an_opened_checkout_copy_admits_an_added_property(relative: &str, shipped: &str, document: &str) {
    let process = CliProcessFixture::new();
    if !process.initialize_repository() {
        eprintln!("skipping: git is unavailable");
        return;
    }
    let opened: String =
        shipped.lines().filter(|line| line.trim() != "$constraints: { closed: true }").map(|line| format!("{line}\n")).collect();
    assert_ne!(opened, shipped, "the definition had a root closure to remove");
    let copy = write(&process, relative, &opened);
    let roots = copy.parent().unwrap().to_path_buf();
    for (name, text) in [("data/control.yaml", document.to_string()), ("data/added.yaml", format!("{document}note: hi\n"))] {
        let doc = write(&process, name, &text);
        let output = process
            .command_builder()
            .application_input("SCHEMAS_DIR", &roots)
            .build()
            .args(["schema", "validate"])
            .arg(&doc)
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(0), "{name}: {}", stdout_of(&output));
    }
}

#[test]
fn an_opened_checkout_schema_definition_admits_an_added_property() {
    assert_an_opened_checkout_copy_admits_an_added_property(
        "simplified-schema/schemas/schema.yaml",
        include_str!("../../../../simplified-schema/schemas/schema.yaml"),
        "kind: schema\n$schema:\n    title: string\n",
    );
}

#[test]
fn an_opened_checkout_yaml_schema_definition_admits_an_added_property() {
    assert_an_opened_checkout_copy_admits_an_added_property(
        "simplified-schema/schemas/yaml-schema.yaml",
        include_str!("../../../../simplified-schema/schemas/yaml-schema.yaml"),
        "kind: yaml-schema\n$schema:\n    kind: literal(inventory; required)\n",
    );
}

#[test]
fn an_opened_checkout_trigger_definition_admits_an_added_property() {
    assert_an_opened_checkout_copy_admits_an_added_property(
        "simplified-schema/schemas/schema-trigger.yaml",
        include_str!("../../../../simplified-schema/schemas/schema-trigger.yaml"),
        "kind: schema-trigger\nmatch:\n    all:\n        - $path: \"docs/**\"\n        - title: string(required)\n",
    );
}

#[test]
fn a_repository_kind_claim_selects_its_definition_and_a_duplicate_claim_exits_1() {
    let process = CliProcessFixture::new();
    if !process.initialize_repository() {
        eprintln!("skipping: git is unavailable");
        return;
    }
    let first = write(&process, "schemas/roster.yaml", ROSTER_DEFINITION);
    let doc = write(&process, "data/platforms.yaml", ROSTER_DOCUMENT);

    // Control: one claim, the document passes it, and a roster break fails it.
    process.command().args(["schema", "validate"]).arg(&doc).assert().success();
    let broken = write(&process, "data/broken.yaml", "kind: roster\nroster_version: 2\nplatforms: [slack]\n");
    let assert = process
        .command()
        .args(["schema", "validate"])
        .arg(&broken)
        .assert()
        .code(1);
    common::assert_report_marks(&stdout_of(assert.get_output()), "kind: roster\nroster_version: 2\nplatforms: [slack]\n", 2, 17);

    // A second definition claiming the same kind: neither applies.
    let second = write(&process, "schemas/roster-copy.yaml", ROSTER_DEFINITION);
    let output = process.command().args(["schema", "validate", "--output", "json"]).arg(&doc).output().unwrap();
    assert_eq!(output.status.code(), Some(1), "{}", stdout_of(&output));
    let record = json_record(&output);
    assert_eq!(record["error"], "schema");
    let message = record["message"].as_str().unwrap();
    for file in [&first, &second] {
        let name = file.file_name().unwrap().to_string_lossy();
        assert!(message.contains(name.as_ref()), "{message}");
    }
}

#[test]
fn a_kind_reserved_by_a_failed_definition_exits_1_naming_the_definition() {
    let process = CliProcessFixture::new();
    if !process.initialize_repository() {
        eprintln!("skipping: git is unavailable");
        return;
    }
    let definition = ROSTER_DEFINITION.replace("platforms: string[](required)", "platforms: platform@./absent.yaml");
    write(&process, "schemas/roster.yaml", &definition);
    let doc = write(&process, "data/platforms.yaml", ROSTER_DOCUMENT);

    process
        .command()
        .args(["schema", "validate"])
        .arg(&doc)
        .assert()
        .code(1)
        .stdout(predicate::str::contains("has a schema definition error"))
        .stdout(predicate::str::contains("roster.yaml"));
}

// ── Root `$schema` route and no schema ─────────────────────────────────────

#[test]
fn a_root_schema_validates_softly_and_a_failure_exits_1_located_on_the_value() {
    let process = CliProcessFixture::new();
    let schema = "$schema:\n    port: number(integer)\n";
    let passing = write(&process, "service.yaml", &format!("{schema}port: \"8080\"\n"));
    let failing = write(&process, "broken.yml", &format!("{schema}port: \"2.5\"\n"));

    process.command().args(["schema", "validate"]).arg(&passing).assert().success();
    // Validation is soft and passive: the file is not rewritten.
    assert_eq!(std::fs::read_to_string(&passing).unwrap(), format!("{schema}port: \"8080\"\n"));
    let assert = process
        .command()
        .args(["schema", "validate"])
        .arg(&failing)
        .assert()
        .code(1)
        .stdout(predicate::str::contains("port"));
    common::assert_report_marks(&stdout_of(assert.get_output()), &std::fs::read_to_string(&failing).unwrap(), 3, 7);
}

/// A document holding only its root `$schema` is judged as data against
/// that schema, so a required property it lacks fails it.
/// A field named like schema metadata is data of the selected contract:
/// an optional `string` description accepts a value and null alike.
#[test]
fn a_metadata_named_field_is_data_of_the_root_schema() {
    let process = CliProcessFixture::new();
    for (name, value) in [("control.yaml", "ops"), ("null.yaml", "null")] {
        let doc = write(&process, name, &format!("$schema:\n    description: string\ndescription: {value}\n"));
        process.command().args(["schema", "validate"]).arg(&doc).assert().success();
    }
}

#[test]
fn a_root_schema_without_data_fails_its_required_property() {
    let process = CliProcessFixture::new();
    let doc = write(&process, "team.yaml", "$schema:\n    owner: string(required)\n");

    let output = process.command().args(["schema", "validate", "--output", "json"]).arg(&doc).output().unwrap();
    assert_eq!(output.status.code(), Some(1), "{}", stdout_of(&output));
    let record = json_record(&output);
    let problems = record["problems"].as_array().unwrap();
    assert_eq!(problems.len(), 1, "{record}");
    assert!(problems[0]["message"].as_str().is_some_and(|message| message.contains("owner")), "{record}");
}

#[test]
fn a_document_without_kind_or_schema_is_valid_and_its_json_record_says_no_schema() {
    let process = CliProcessFixture::new();
    let doc = write(&process, "plain.yaml", "name: x\n");

    process
        .command()
        .args(["schema", "validate"])
        .arg(&doc)
        .assert()
        .success()
        .stdout(predicate::str::contains("doesn't have a schema definition so is valid by default."));

    let output = process.command().args(["schema", "validate", "--output", "json"]).arg(&doc).output().unwrap();
    assert!(output.status.success());
    let record = json_record(&output);
    assert_eq!(record["valid"], true);
    assert_eq!(record["schema"], serde_json::Value::Null);
    assert_eq!(record["problems"], serde_json::json!([]));
    assert!(record.get("error").is_none(), "{record}");
}

/// A null `kind` claims nothing, in a schema root as anywhere: with no
/// `$schema` the file is not validated, and with an unresolvable one that
/// reference is its one error.
#[test]
fn a_null_kind_in_a_schema_root_claims_nothing() {
    let process = CliProcessFixture::new();
    if !process.initialize_repository() {
        eprintln!("skipping: git is unavailable");
        return;
    }
    let doc = write(&process, "schemas/data.yaml", "kind:\nowner: ops\n");
    let output = process.command().args(["schema", "validate", "--output", "json"]).arg(&doc).output().unwrap();
    assert_eq!(output.status.code(), Some(0), "{}", stdout_of(&output));
    let record = json_record(&output);
    assert_eq!(record["schema"], serde_json::Value::Null, "{record}");
    assert_eq!(record["problems"], serde_json::json!([]), "{record}");

    write(&process, "schemas/data.yaml", "kind:\n$schema: ./missing.yaml\nowner: ops\n");
    let output = process.command().args(["schema", "validate", "--output", "json"]).arg(&doc).output().unwrap();
    assert_eq!(output.status.code(), Some(1), "{}", stdout_of(&output));
    let record = json_record(&output);
    assert_eq!(record["error"], "schema", "{record}");
    let message = record["message"].as_str().unwrap();
    assert!(message.contains("missing.yaml") && !message.contains("kind"), "{message}");
}

#[test]
fn an_unresolvable_root_schema_reference_exits_1() {
    let process = CliProcessFixture::new();
    let doc = write(&process, "service.yaml", "$schema: ./missing.yaml\nname: x\n");

    process
        .command()
        .args(["schema", "validate"])
        .arg(&doc)
        .assert()
        .code(1)
        .stdout(predicate::str::contains("has a schema definition error"))
        .stdout(predicate::str::contains("missing.yaml"));
}

/// Outside a repository a bare root `$schema` is not looked up in
/// `SCHEMAS_DIR`, for a YAML document exactly as for Markdown frontmatter;
/// the schema's path still names it.
#[test]
fn outside_a_repository_a_bare_root_schema_resolves_as_frontmatter_does() {
    let process = CliProcessFixture::new();
    let defs = process.workspace_path().join("dm-defs");
    std::fs::create_dir_all(&defs).unwrap();
    let contract = defs.join("contract.yaml");
    std::fs::write(&contract, "kind: schema\n$schema:\n    owner: string(required)\n").unwrap();
    let yaml = write(&process, "service.yaml", "$schema: contract.yaml\nowner: ops\n");
    let markdown = write(&process, "service.md", "---\n$schema: contract.yaml\nowner: ops\n---\n");
    let explicit = write(&process, "explicit.yaml", &format!("$schema: {}\nowner: ops\n", contract.display()));
    let exit_code = |document: &PathBuf| {
        let output = process
            .command_builder()
            .application_input("SCHEMAS_DIR", &defs)
            .build()
            .args(["schema", "validate"])
            .arg(document)
            .output()
            .unwrap();
        (output.status.code(), stdout_of(&output))
    };

    let (markdown_code, markdown_stdout) = exit_code(&markdown);
    assert_eq!(markdown_code, Some(1), "{markdown_stdout}");
    let (yaml_code, yaml_stdout) = exit_code(&yaml);
    assert_eq!(yaml_code, markdown_code, "{yaml_stdout}");
    let (explicit_code, explicit_stdout) = exit_code(&explicit);
    assert_eq!(explicit_code, Some(0), "{explicit_stdout}");
}

/// A referenced schema that is not valid YAML is the schema's failure, not
/// the document's, though both are YAML load errors.
#[test]
fn a_root_schema_naming_malformed_yaml_is_a_schema_definition_error() {
    let process = CliProcessFixture::new();
    write(&process, "contract.yaml", "a: [1\n");
    let doc = write(&process, "service.yaml", "$schema: ./contract.yaml\nname: x\n");

    process
        .command()
        .args(["schema", "validate"])
        .arg(&doc)
        .assert()
        .code(1)
        .stdout(predicate::str::contains("has a schema definition error"));
}

// ── Loading ────────────────────────────────────────────────────────────────

#[test]
fn malformed_yaml_exits_1_located_and_reported_as_yaml_parse() {
    let process = CliProcessFixture::new();
    let doc = write(&process, "broken.yaml", "a: [1\n");

    let assert = process
        .command()
        .args(["schema", "validate"])
        .arg(&doc)
        .assert()
        .code(1)
        .stdout(predicate::str::contains("is not a valid YAML document"));
    common::assert_report_marks(&stdout_of(assert.get_output()), "a: [1\n", 2, 1);

    let output = process.command().args(["schema", "validate", "--output", "json"]).arg(&doc).output().unwrap();
    assert_eq!(output.status.code(), Some(1));
    let record = json_record(&output);
    assert_eq!(record["error"], "yaml_parse");
    assert_eq!((record["line"].as_u64(), record["column"].as_u64()), (Some(2), Some(1)));
}

/// R4-F2.7: the load error's column counts characters, so `é` and `🧪`
/// before the problem each move it by one, not by their UTF-8 width.
#[test]
fn malformed_yaml_column_counts_characters() {
    let process = CliProcessFixture::new();
    let doc = write(&process, "broken.yaml", "ok: 1\ncafé🧪: x: y\n");

    let output = process.command().args(["schema", "validate", "--output", "json"]).arg(&doc).output().unwrap();
    assert_eq!(output.status.code(), Some(1));
    let record = json_record(&output);
    assert_eq!(record["error"], "yaml_parse", "{record:#}");
    assert_eq!((record["line"].as_u64(), record["column"].as_u64()), (Some(2), Some(9)), "{record:#}");
}

#[test]
fn leading_and_trailing_document_markers_are_yaml_not_frontmatter() {
    let process = CliProcessFixture::new();
    let doc = write(&process, "marked.yaml", "---\n$schema:\n    name: string(required)\nother: 1\n...\n");

    process
        .command()
        .args(["schema", "validate"])
        .arg(&doc)
        .assert()
        .code(1)
        .stdout(predicate::str::contains("name"));
}

// ── Routing by the resolved path ───────────────────────────────────────────

/// A Markdown reading of these files would find no frontmatter and pass;
/// only the YAML route fails them.
#[test]
fn upper_and_mixed_case_extensions_route_as_yaml() {
    let process = CliProcessFixture::new();
    let content = "$schema:\n    name: string(required)\nother: 1\n";
    for name in ["upper.YAML", "mixed.Yml"] {
        let doc = write(&process, name, content);
        process.command().args(["schema", "validate"]).arg(&doc).assert().code(1);
    }
}

#[test]
fn a_magic_reference_resolving_to_a_yaml_file_routes_as_yaml() {
    let process = CliProcessFixture::new();
    write(&process, "service.yaml", "$schema:\n    name: string(required)\nother: 1\n");

    process
        .command()
        .args(["schema", "validate", "@service.yaml"])
        .assert()
        .code(1)
        .stdout(predicate::str::contains("@service.yaml"))
        .stdout(predicate::str::contains("name"));
}

// ── Preflight usage errors ─────────────────────────────────────────────────

#[test]
fn an_assignment_with_a_yaml_input_exits_2_before_any_file_is_validated() {
    let process = CliProcessFixture::new();
    let markdown = "---\ntitle: before\n---\nBody\n";
    let earlier = write(&process, "post.md", markdown);
    let yaml = write(&process, "plain.yaml", "name: x\n");

    process
        .command()
        .args(["schema", "validate"])
        .arg(&earlier)
        .arg("title=after")
        .arg(&yaml)
        .assert()
        .code(2)
        .stdout(predicate::str::is_empty())
        .stderr(predicate::str::contains("assignments"));
    assert_eq!(std::fs::read_to_string(&earlier).unwrap(), markdown);
}

#[test]
fn a_custom_baseline_with_a_yaml_input_exits_2() {
    let process = CliProcessFixture::new();
    let baseline = write(&process, "baseline.yaml", "$schema:\n    title: string\n");
    let doc = write(&process, "post.md", "---\ntitle: hi\n---\nBody\n");
    let yaml = write(&process, "plain.yaml", "name: x\n");

    process
        .command()
        .args(["schema", "validate", "--schema"])
        .arg(&baseline)
        .arg(&doc)
        .arg(&yaml)
        .assert()
        .code(2)
        .stdout(predicate::str::is_empty())
        .stderr(predicate::str::contains("--schema"));
}

// ── Baseline independence ──────────────────────────────────────────────────

#[test]
fn a_yaml_only_batch_never_loads_the_baseline() {
    let process = CliProcessFixture::new();
    let broken = write(&process, "broken-baseline.yaml", "not: a-schema\n");
    let doc = write(&process, "plain.yaml", "name: x\n");

    process
        .command_builder()
        .application_input("BASELINE_SCHEMA", &broken)
        .build()
        .args(["schema", "validate"])
        .arg(&doc)
        .assert()
        .success();

    // A Markdown input in the batch loads it, and fails on it.
    let markdown = write(&process, "post.md", "---\ntitle: hi\n---\nBody\n");
    process
        .command_builder()
        .application_input("BASELINE_SCHEMA", &broken)
        .build()
        .args(["schema", "validate"])
        .arg(&doc)
        .arg(&markdown)
        .assert()
        .code(1);
}

#[test]
fn disabling_the_baseline_is_accepted_with_a_yaml_input() {
    let process = CliProcessFixture::new();
    let doc = write(&process, "types.yaml", "kind: schema\ntypes:\n    title: string\n");

    process
        .command()
        .args(["schema", "validate", "--disable", "baseline-schema"])
        .arg(&doc)
        .assert()
        .success();
}

// ── Batch exit precedence ──────────────────────────────────────────────────

#[test]
fn a_mixed_batch_exits_1_and_keeps_each_failure_kind_in_its_record() {
    let process = CliProcessFixture::new();
    let invalid = write(&process, "invalid.yaml", "$schema:\n    name: string(required)\nother: 1\n");
    let bad_reference = write(&process, "reference.yaml", "$schema: ./missing.yaml\n");
    let malformed = write(&process, "malformed.yaml", "a: [1\n");
    let markdown = write(&process, "post.md", "---\n$schema:\n  title: 'string(required)'\n---\nBody\n");

    let run = |files: &[&PathBuf]| {
        let mut command = process.command();
        command.args(["schema", "validate", "--disable", "baseline-schema"]);
        for file in files {
            command.arg(file);
        }
        command.output().unwrap().status.code()
    };
    assert_eq!(run(&[&invalid, &markdown]), Some(1));
    assert_eq!(run(&[&invalid, &bad_reference, &markdown]), Some(1));
    assert_eq!(run(&[&invalid, &bad_reference, &malformed, &markdown]), Some(1));

    let output = process
        .command()
        .args(["schema", "validate", "--disable", "baseline-schema", "--output", "json"])
        .args([&invalid, &bad_reference, &malformed, &markdown])
        .output()
        .unwrap();
    let errors: Vec<Option<String>> = common::schema_validate_records(&output.stdout)
        .iter()
        .map(|record| record["error"].as_str().map(str::to_string))
        .collect();
    assert_eq!(errors, [None, Some("schema".to_string()), Some("yaml_parse".to_string()), None]);
}

// ── Callable catalogs ──────────────────────────────────────────────────────
//
// A `kind: expression-schema` or `kind: mutation-schema` file is judged by
// its kind contract and then the catalog reader, never resolved as a schema
// file. Every edited control below starts from the shared host catalog
// fixture with one authored change, and carries a slot and a shell sentinel
// in a category description: a run that resolved or composed the catalog
// would fail on the missing `sentinel.yaml` or create `created.txt`.

/// The shared valid host catalog (also DMLS's control).
const HOST_CATALOG: &str = include_str!("../../../lib/tests/fixtures/host_functions/project.yaml");
const FUNCTIONS_CATALOG: &str = include_str!("../../../registration/partials/functions.yaml");
const MUTATIONS_CATALOG: &str = include_str!("../../../registration/partials/mutations.yaml");
const FUNCTIONS_PATH: &str = "darkmatter/registration/partials/functions.yaml";
const MUTATIONS_PATH: &str = "darkmatter/registration/partials/mutations.yaml";
const CATALOG_CODE: &str = "dm.schema.callable_catalog";
/// The fixture's one category line, which the sentinel edit extends.
const CATEGORY_LINE: &str = "    - Project -> Ask about the files and names of the test host's project.";
/// A slot naming a file that does not exist and a shell step that creates
/// one, behind multi-byte text that makes every later byte offset differ
/// from its character offset.
const SENTINEL_TAIL: &str = " Ünïcödé 🧪🧪🧪🧪🧪🧪🧪🧪🧪🧪 {{ load_data(\"./sentinel.yaml\") }} $(touch created.txt)";

/// The host catalog with the sentinel tail on its category line, then
/// `edit` applied (`from` replaced by `to`, which must occur).
fn sentinel_catalog(from: &str, to: &str) -> String {
    assert!(HOST_CATALOG.contains(CATEGORY_LINE), "the fixture's category line");
    let text = HOST_CATALOG.replacen(CATEGORY_LINE, &format!("{CATEGORY_LINE}{SENTINEL_TAIL}"), 1);
    if from.is_empty() {
        return text;
    }
    assert!(text.contains(from), "the edit's anchor `{from}`");
    text.replacen(from, to, 1)
}

/// Neither sentinel fired: nothing was created, and the slot's file was
/// never needed (it does not exist).
fn assert_sentinels_untouched(process: &CliProcessFixture) {
    assert!(!process.cwd().join("created.txt").exists(), "the shell sentinel ran");
    assert!(!process.cwd().join("sentinel.yaml").exists(), "the slot sentinel was created");
}

/// Runs `md schema validate <args> --output json`, checking the exit status
/// and that the report satisfies the command's output contract.
fn catalog_json(process: &CliProcessFixture, args: &[&str], status: i32) -> serde_json::Value {
    let output = process.command().args(["schema", "validate", "--output", "json"]).args(args).output().unwrap();
    let stdout = stdout_of(&output);
    assert_eq!(output.status.code(), Some(status), "{stdout}{}", String::from_utf8_lossy(&output.stderr));
    let report: serde_json::Value = serde_json::from_str(&stdout).unwrap_or_else(|error| panic!("{error}: {stdout}"));
    let contract = crate::common::output_schema(include_str!("../../schemas/output/schema-validate.yaml"))
        .expect("the output contract parses");
    if let Err(failure) = contract.validate_strict(&report) {
        panic!("{failure:?}\n{report:#}");
    }
    report
}

/// Runs `md schema validate <args> --output plain`, checking the exit status.
fn catalog_plain(process: &CliProcessFixture, args: &[&str], status: i32) -> String {
    let output = process.command().args(["schema", "validate", "--output", "plain"]).args(args).output().unwrap();
    let stdout = stdout_of(&output);
    assert_eq!(output.status.code(), Some(status), "{stdout}{}", String::from_utf8_lossy(&output.stderr));
    stdout
}

/// The 1-based line of byte `offset` in `text`.
fn line_of(text: &str, offset: usize) -> u64 {
    text[..offset].matches('\n').count() as u64 + 1
}

/// The byte span `{start, end}` of the first `needle` in `text`.
fn span_of(text: &str, needle: &str) -> serde_json::Value {
    let start = text.find(needle).unwrap_or_else(|| panic!("`{needle}` in the text"));
    serde_json::json!({ "start": start, "end": start + needle.len() })
}

#[test]
fn catalog_shipped_functions_and_mutations_validate_from_the_checkout_root() {
    let process = CliProcessFixture::new();
    if !process.initialize_repository() {
        eprintln!("skipping: git is unavailable");
        return;
    }
    write(&process, FUNCTIONS_PATH, FUNCTIONS_CATALOG);
    write(&process, MUTATIONS_PATH, MUTATIONS_CATALOG);

    let report = catalog_json(&process, &[FUNCTIONS_PATH, MUTATIONS_PATH], 0);
    let records = report["files"].as_array().expect("files");
    assert_eq!(records.len(), 2, "{report:#}");
    for record in records {
        assert_eq!(record["valid"], true, "{report:#}");
        assert!(record.get("error").is_none(), "{report:#}");
    }
}

#[test]
fn catalog_the_shared_host_fixture_is_valid_and_its_sentinels_stay_passive() {
    let process = CliProcessFixture::new();
    write(&process, "project.yaml", HOST_CATALOG);
    write(&process, "sentinel-project.yaml", &sentinel_catalog("", ""));

    for file in ["project.yaml", "sentinel-project.yaml"] {
        let stdout = catalog_plain(&process, &[file], 0);
        assert!(stdout.contains("is valid based on its definition built-in simplified-schema/schemas/expression-schema.yaml"), "{stdout}");
        let record = &catalog_json(&process, &[file], 0)["files"][0];
        assert_eq!(record["valid"], true, "{record:#}");
    }
    assert_sentinels_untouched(&process);
}

#[test]
fn schema_validate_accepts_inline_comments_in_callable_and_tagged_schemas() {
    let process = CliProcessFixture::new();
    let expression = format!(
        "\u{feff}{HOST_CATALOG}    Label: string # A project label.\n    default_label: function(parameters(void); returns(Label@this); category(Project)) # Read a label.\n",
    );
    write(&process, "project.yaml", &expression.replace('\n', "\r\n"));
    write(
        &process,
        "actions.yaml",
        "kind: mutation-schema\ncategories: [Labels]\ntypes:\n    change_label: function(parameters(void); returns(string); category(Labels); fallible)\n    Label: string # A label for an action.\n",
    );
    write(
        &process,
        "label.yaml",
        "kind: schema\ntypes:\n    Label: string # The displayed label.\n$schema:\n    label: Label@this\n",
    );

    let report = catalog_json(&process, &["project.yaml", "actions.yaml", "label.yaml"], 0);
    let files = report["files"].as_array().expect("files");
    assert_eq!(files.len(), 3, "{report:#}");
    assert!(files.iter().all(|record| record["valid"] == true), "{report:#}");
}

/// `Is_Project_File` folds onto the earlier `is_project_file`: the failure
/// is at the later key and the related location at the first, both in this
/// file. The multi-byte sentinel text above them proves the lines come
/// from byte offsets.
#[test]
fn type_reference_diagnostics_report_the_failing_signature_in_both_catalog_kinds() {
    let process = CliProcessFixture::new();
    let earlier = "function(parameters(Missing: string); returns(string); category(Project))";
    let cases = [
        ("missing", "Missing@this", "Missing", "which this catalog does not declare"),
        ("external", "Label@./helpers.yaml", "./helpers.yaml", "resolves only its own helper types"),
        ("callable", "show_label@this", "show_label", "uses the callable"),
    ];
    let mut source_by_case = Vec::new();
    let mut controls = Vec::new();
    for kind in ["expression-schema", "mutation-schema"] {
        for (case, reference, decoy, message) in cases {
            let signature = format!("function(parameters(name: number); returns({reference}); category(Project))");
            let source = format!("kind: {kind}\ncategories: [Project]\ntypes:\n    Label: string\n    show_label:\n        - |-\n            {earlier} -> Mentions {decoy}.\n        - |- # {decoy}\n            {signature}\n");
            let file = format!("{kind}-{case}.yaml");
            write(&process, &file, &source);
            let control = format!("{kind}-{case}-control.yaml");
            write(&process, &control, &source.replace(reference, "Label@this"));
            source_by_case.push((file, source, signature, case, message));
            controls.push(control);
        }
    }
    let controls: Vec<_> = controls.iter().map(String::as_str).collect();
    let report = catalog_json(&process, &controls, 0);
    assert!(report["files"].as_array().unwrap().iter().all(|row| row["valid"] == true), "{report:#}");

    let files: Vec<_> = source_by_case.iter().map(|(file, ..)| file.as_str()).collect();
    let report = catalog_json(&process, &files, 1);
    let rows = report["files"].as_array().unwrap();
    assert_eq!(rows.len(), source_by_case.len(), "{report:#}");
    for ((_, source, signature, case, message), row) in source_by_case.iter().zip(rows) {
        let start = source.find(signature).unwrap();
        assert_eq!(row["code"], CATALOG_CODE, "{row:#}");
        assert!(row["message"].as_str().unwrap().contains(message), "{row:#}");
        assert_eq!(row["span"], span_of(source, signature), "{row:#}");
        assert_eq!(row["line"], line_of(source, start), "{row:#}");
        assert_eq!(row["column"], 13, "{row:#}");
        let related = row["related"].as_array().unwrap();
        if *case == "callable" {
            assert_eq!(related.len(), 1, "{row:#}");
            assert_eq!(related[0]["span"], span_of(source, "show_label"), "{row:#}");
        } else {
            assert!(related.is_empty(), "{row:#}");
        }
    }
}

#[test]
fn callable_names_are_checked_by_schema_validate_at_the_authored_key() {
    let process = CliProcessFixture::new();
    let cases = [
        ("space.yaml", "\"project label\"", false),
        ("digit.yaml", "\"2fa_label\"", false),
        ("boolean.yaml", "\"true\"", false),
        ("quoted.yaml", "\"Project-Label\"", true),
    ];
    let files: Vec<_> = cases.iter().map(|(file, _, _)| *file).collect();
    let sources: Vec<_> = cases.iter().map(|(file, key, _)| {
        let source = sentinel_catalog("project_label:", &format!("{key}:"));
        write(&process, file, &source);
        source
    }).collect();
    let report = catalog_json(&process, &files, 1);
    let records = report["files"].as_array().unwrap();
    assert_eq!(records.len(), cases.len(), "{report:#}");
    for (((_, key, valid), source), record) in cases.into_iter().zip(sources).zip(records) {
        assert_eq!(record["valid"], valid, "{record:#}");
        if !valid {
            assert_eq!(record["code"], CATALOG_CODE, "{record:#}");
            assert_eq!(record["span"], span_of(&source, key), "{record:#}");
            assert_eq!(record["column"], 5, "{record:#}");
            assert!(record["message"].as_str().unwrap().contains("cannot be used as an expression call name"), "{record:#}");
        }
    }
    assert_sentinels_untouched(&process);
}

#[test]
fn catalog_a_folded_name_collision_exits_1_at_the_key_with_the_earlier_declaration_related() {
    let process = CliProcessFixture::new();
    let text = sentinel_catalog("    project_label:", "    Is_Project_File:");
    write(&process, "fold.yaml", &text);
    let (line, related_line) = (line_of(&text, text.find("Is_Project_File").unwrap()), line_of(&text, text.find("is_project_file").unwrap()));

    let stdout = catalog_plain(&process, &["fold.yaml"], 1);
    assert!(stdout.contains("is not a valid callable catalog"), "{stdout}");
    assert!(stdout.contains(&format!("[{CATALOG_CODE}]")), "{stdout}");
    assert!(stdout.contains("related: `is_project_file` is declared here"), "{stdout}");
    common::assert_report_marks(&stdout, &text, line as usize, 5);
    common::assert_report_marks(&stdout, &text, related_line as usize, 5);

    let report = catalog_json(&process, &["fold.yaml"], 1);
    let record = &report["files"][0];
    assert_eq!(record["error"], "schema", "{record:#}");
    assert_eq!(record["code"], CATALOG_CODE, "{record:#}");
    assert!(record["message"].as_str().unwrap().contains("name the same callable"), "{record:#}");
    assert_eq!((record["line"].as_u64(), record["column"].as_u64()), (Some(line), Some(5)), "{record:#}");
    assert_eq!(record["span"], span_of(&text, "Is_Project_File"), "{record:#}");
    let related = record["related"].as_array().expect("related locations");
    assert_eq!(related.len(), 1, "{record:#}");
    assert_eq!(related[0]["file"], "fold.yaml", "{record:#}");
    assert_eq!((related[0]["line"].as_u64(), related[0]["column"].as_u64()), (Some(related_line), Some(5)), "{record:#}");
    assert_eq!(related[0]["span"], span_of(&text, "is_project_file"), "{record:#}");
    assert_sentinels_untouched(&process);
}

#[test]
fn catalog_cli_reports_both_overloads_and_locates_category_failures() {
    let process = CliProcessFixture::new();
    let first = "function(parameters(x: string); returns(string); category(Project))";
    let source = |kind: &str, ty: &str, sequence: bool| {
        let second = format!("function(parameters(other: {ty}); returns(string); category(Project))");
        let body = if sequence {
            format!("\n        - '{first}'\n        - '{second}'")
        } else {
            format!(" >-\n        {first} |\n        {second}")
        };
        format!("kind: {kind}\ncategories: [Project]\ntypes:\n    Label: string\n    project_label:{body}\n")
    };
    let mut cases: Vec<(String, String, String, Option<&str>)> = Vec::new();
    for kind in ["expression-schema", "mutation-schema"] {
        for (sequence, ty) in [(true, "string"), (false, "string"), (true, "Label@this"), (false, "Label@this")] {
            cases.push((
                format!("case-{}.yaml", cases.len()),
                source(kind, ty, sequence),
                format!("function(parameters(other: {ty})"),
                Some(first),
            ));
        }
    }
    for (index, (entry, needle, earlier)) in [
        ("    - Project -> Once more.\n", "Project -> Once more.", Some("Project -> Ask about")),
        ("    - ' -> Blank.'\n", "' -> Blank.'", None),
        ("    - 'Other ->'\n", "'Other ->'", None),
        ("", "function(", None),
    ].into_iter().enumerate() {
        let text = if entry.is_empty() {
            HOST_CATALOG.replacen("category(Project);", "category(Missing);", 1)
        } else {
            HOST_CATALOG.replace("types:\n", &format!("{entry}types:\n"))
        };
        cases.push((format!("category-{index}.yaml"), text, needle.to_string(), earlier));
    }
    for (file, text, _, _) in &cases {
        write(&process, file, text);
    }
    let files: Vec<_> = cases.iter().map(|(file, ..)| file.as_str()).collect();
    let report = catalog_json(&process, &files, 1);
    let records = report["files"].as_array().unwrap();
    assert_eq!(records.len(), cases.len(), "{report:#}");
    let position = |text: &str, needle: &str| {
        let offset = text.find(needle).unwrap();
        let line_start = text[..offset].rfind('\n').map_or(0, |index| index + 1);
        (Some(line_of(text, offset)), Some(text[line_start..offset].chars().count() as u64 + 1))
    };
    for (file, text, needle, earlier) in &cases {
        let record = records.iter().find(|record| record["file"] == *file).unwrap();
        assert_eq!(record["code"], CATALOG_CODE, "{record:#}");
        assert_eq!((record["line"].as_u64(), record["column"].as_u64()), position(text, needle), "{record:#}");
        if let Some(earlier) = earlier {
            let related = record["related"].as_array().unwrap();
            assert_eq!(related.len(), 1, "{record:#}");
            assert_eq!(related[0]["file"], *file);
            assert_eq!((related[0]["line"].as_u64(), related[0]["column"].as_u64()), position(text, earlier), "{record:#}");
        } else {
            assert!(record["related"].as_array().is_none_or(Vec::is_empty), "{record:#}");
        }
    }
    write(&process, "valid.yaml", &source("expression-schema", "number", false));
    assert_eq!(catalog_json(&process, &["valid.yaml"], 0)["files"][0]["valid"], true);
}

/// The related position comes from the embedded catalog, with a local file
/// path when its bytes match the embedded source.
#[test]
fn catalog_a_built_in_name_reuse_exits_1_with_the_built_in_declaration_related() {
    let text = sentinel_catalog("    project_label:", "    min:");
    let line = line_of(&text, text.find("    min:").unwrap() + 4);

    // Outside a repository.
    let process = CliProcessFixture::new();
    write(&process, "reuse.yaml", &text);
    let stdout = catalog_plain(&process, &["reuse.yaml"], 1);
    assert!(stdout.contains(&format!("[{CATALOG_CODE}] `types.min` reuses the name of the built-in function `min`")), "{stdout}");
    common::assert_report_marks(&stdout, &text, line as usize, 5);
    let built_in = FUNCTIONS_CATALOG.find("\n    min:").unwrap() + "\n    ".len();
    let related_line = line_of(FUNCTIONS_CATALOG, built_in);
    assert!(stdout.contains(FUNCTIONS_PATH), "{stdout}");
    let record = catalog_json(&process, &["reuse.yaml"], 1)["files"][0].clone();
    assert_eq!(record["code"], CATALOG_CODE, "{record:#}");
    assert_eq!((record["line"].as_u64(), record["column"].as_u64()), (Some(line), Some(5)), "{record:#}");
    assert_eq!(record["related"][0]["file"], FUNCTIONS_PATH, "{record:#}");
    assert_eq!(record["related"][0]["line"], related_line, "{record:#}");
    assert_eq!(record["related"][0]["column"], 5, "{record:#}");
    assert!(record["related"][0]["span"].is_object(), "{record:#}");
    assert_sentinels_untouched(&process);

    // In a checkout holding the built-in catalog.
    let process = CliProcessFixture::new();
    if !process.initialize_repository() {
        eprintln!("skipping the checkout half: git is unavailable");
        return;
    }
    write(&process, FUNCTIONS_PATH, FUNCTIONS_CATALOG);
    write(&process, "reuse.yaml", &text);
    let record = catalog_json(&process, &["reuse.yaml"], 1)["files"][0].clone();
    let related = &record["related"][0];
    let file = PathBuf::from(related["file"].as_str().expect("a related file"));
    assert!(file.ends_with(FUNCTIONS_PATH), "{record:#}");
    let related_line = related["line"].as_u64().expect("a located built-in declaration") as usize;
    let declared = FUNCTIONS_CATALOG.lines().nth(related_line - 1).expect("the line exists");
    assert!(declared.trim_start().starts_with("min:"), "line {related_line} is `{declared}`: {record:#}");
    assert_eq!(related["column"].as_u64(), Some((declared.len() - declared.trim_start().len() + 1) as u64), "{record:#}");
    let stdout = catalog_plain(&process, &["reuse.yaml"], 1);
    assert!(stdout.contains("functions.yaml"), "{stdout}");
    common::assert_no_written_position(&stdout);
    assert_sentinels_untouched(&process);
}

#[test]
fn catalog_a_builtin_alias_can_be_located_without_checkout_source() {
    let process = CliProcessFixture::new();
    write(&process, FUNCTIONS_PATH, "# A different source.\n");
    write(&process, "reuse.yaml", &HOST_CATALOG.replace("project_label:", "KEBABCASE:"));
    let report = catalog_json(&process, &["reuse.yaml"], 1);
    let related = &report["files"][0]["related"][0];
    let offset = FUNCTIONS_CATALOG.find("\n    kebab_case:").unwrap() + "\n    ".len();
    assert_eq!(related["file"], FUNCTIONS_PATH);
    assert_eq!(related["line"], line_of(FUNCTIONS_CATALOG, offset));
    assert_eq!(related["column"], 5);
}

/// Shape failures stay what they were: an unknown top-level `$schema` is a
/// located kind-contract problem, a duplicate key a located load error.
/// Neither reaches the catalog reader's code, nor any sentinel.
#[test]
fn catalog_a_malformed_catalog_exits_1_located_as_a_contract_or_load_failure() {
    let process = CliProcessFixture::new();
    write(&process, "unknown.yaml", &sentinel_catalog("categories:", "$schema: {}\ncategories:"));
    let duplicate = sentinel_catalog("", "") + "    project_label: x\n";
    write(&process, "duplicate.yaml", &duplicate);

    let stdout = catalog_plain(&process, &["unknown.yaml"], 1);
    assert!(stdout.contains("failed schema validation"), "{stdout}");
    common::assert_report_marks(&stdout, &sentinel_catalog("categories:", "$schema: {}\ncategories:"), 2, 1);
    let record = catalog_json(&process, &["unknown.yaml"], 1)["files"][0].clone();
    assert!(record.get("error").is_none() && record.get("code").is_none(), "{record:#}");
    let problems = record["problems"].as_array().expect("problems");
    assert_eq!(problems.len(), 1, "{record:#}");
    assert!(problems[0]["message"].as_str().unwrap().contains("'$schema' was unexpected"), "{record:#}");
    assert_eq!((problems[0]["line"].as_u64(), problems[0]["column"].as_u64()), (Some(2), Some(1)), "{record:#}");

    let line = duplicate.lines().count() as u64;
    let first = line_of(&duplicate, duplicate.find("project_label:").unwrap());
    let stdout = catalog_plain(&process, &["duplicate.yaml"], 1);
    assert!(stdout.contains("is not a valid YAML document") && stdout.contains("related: the key is first written here"), "{stdout}");
    common::assert_report_marks(&stdout, &duplicate, line as usize, 5);
    common::assert_report_marks(&stdout, &duplicate, first as usize, 5);
    let record = catalog_json(&process, &["duplicate.yaml"], 1)["files"][0].clone();
    assert_eq!(record["error"], "yaml_parse", "{record:#}");
    assert_eq!((record["line"].as_u64(), record["column"].as_u64()), (Some(line), Some(5)), "{record:#}");
    let earlier = format!("the key is first written at line {first} column 5");
    assert!(record["message"].as_str().unwrap().contains(&earlier), "{record:#}");
    assert_sentinels_untouched(&process);
}

/// Control for the catalog route: an ordinary schema file holding a
/// template still resolves its slot, so a slot whose data file is missing
/// leaves the check unavailable (`error: slots`), never valid as written.
#[test]
fn catalog_route_leaves_an_ordinary_template_schema_resolved() {
    let process = CliProcessFixture::new();
    write(&process, "schema.yaml", "kind: schema\n$schema:\n    status: \"{{ load_data('./status.yaml', '{ type: string }').type }}(required)\"\n");

    let record = catalog_json(&process, &["schema.yaml"], 1)["files"][0].clone();
    assert_eq!(record["error"], "slots", "{record:#}");
    assert!(record.get("code").is_none(), "{record:#}");
}

#[test]
fn schema_validate_keeps_aliased_arms_and_locates_catalog_conflicts() {
    let process = CliProcessFixture::new();
    let string = "function(parameters(x: string); returns(string); category(Project))";
    let number = "function(parameters(x: number); returns(string); category(Project))";
    let missing = number.replace("returns(string)", "returns(Missing@this)");
    let mut valid = vec!["ordinary.yaml".to_string()];
    write(&process, &valid[0], "kind: schema\ntypes:\n    Label: &label string\n    Result: [*label, &num number]\n$schema:\n    label: Result@this\n");
    let mut invalid = Vec::new();
    for kind in ["expression-schema", "mutation-schema"] {
        let document = |signature: &str, arms: &str| {
            format!("kind: {kind}\ndescription: &other '{signature}'\ncategories: [Project, Extra]\ntypes:\n    Label: &label string\n    Result: [*label, number]\n    project_label:{arms}\n")
        };
        let control = format!("{kind}-control.yaml");
        write(&process, &control, &document(number, &format!("\n        - '{number}'\n        - '{string}'")));
        valid.push(control);
        let accepted = format!("{kind}-alias.yaml");
        write(&process, &accepted, &document(number, &format!("\n        - *other\n        - !!str &arm '{string}'")));
        valid.push(accepted);

        let resolved = string.replace("x: string", "x: Label@this");
        let category = string.replace("category(Project)", "category(Extra)");
        for (name, signature, arms, primary, related, message) in [
            ("direct", number, format!(" [&arm '{string}', *arm]"), "*arm", Some(string), "same binding contract"),
            ("resolved", string, format!(" [*other, '{resolved}']"), resolved.as_str(), Some("*other"), "same binding contract"),
            ("category", number, format!(" [*other, '{category}']"), &format!("'{category}'"), Some("*other"), "different categories"),
            ("reference", missing.as_str(), format!(" ['{string}', *other]"), "*other", None, "which this catalog does not declare"),
        ] {
            let file = format!("{kind}-{name}.yaml");
            let source = document(signature, &arms);
            write(&process, &file, &source);
            let primary = span_of(&source, primary);
            let related = related.map(|needle| span_of(&source, needle));
            invalid.push((file, primary, related, message));
        }
    }
    let valid: Vec<_> = valid.iter().map(String::as_str).collect();
    let report = catalog_json(&process, &valid, 0);
    let rows = report["files"].as_array().unwrap();
    assert_eq!(rows.len(), valid.len(), "{report:#}");
    assert!(rows.iter().all(|row| row["valid"] == true && row.get("error").is_none()), "{report:#}");

    let files: Vec<_> = invalid.iter().map(|(file, ..)| file.as_str()).collect();
    let report = catalog_json(&process, &files, 1);
    let rows = report["files"].as_array().unwrap();
    assert_eq!(rows.len(), invalid.len(), "{report:#}");
    for ((file, primary, related, message), row) in invalid.iter().zip(rows) {
        assert_eq!(row["code"], CATALOG_CODE, "{file}: {row:#}");
        assert_eq!(&row["span"], primary, "{file}: {row:#}");
        assert!(row["message"].as_str().unwrap().contains(message), "{file}: {row:#}");
        let notes = row["related"].as_array().unwrap();
        assert_eq!(notes.len(), usize::from(related.is_some()), "{file}: {row:#}");
        if let Some(earlier) = related {
            assert_eq!(&notes[0]["span"], earlier, "{file}: {row:#}");
        }
    }
}
