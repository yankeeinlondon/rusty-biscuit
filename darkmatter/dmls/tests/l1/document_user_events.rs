//! F2/L1: normal LSP publications carry typed document events while the
//! existing range, related locations, code actions, and legacy codes survive.

use crate::common::{LspFixture, LspWorkspace};
use serde_json::{Value, json};

fn published(name: &str, text: &str, setup: impl FnOnce(&std::path::Path)) -> (std::path::PathBuf, Vec<Value>) {
    let workspace = LspWorkspace::new();
    setup(workspace.path());
    let path = workspace.path().join(name);
    std::fs::write(&path, text).unwrap();
    let uri = url::Url::from_file_path(&path).unwrap().to_string();
    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(json!({
        "processId": null,
        "capabilities": {"general": {"positionEncodings": ["utf-8"]}},
        "workspaceFolders": [{"uri": url::Url::from_directory_path(workspace.path()).unwrap().as_str(), "name": "documents"}]
    }));
    fixture.notify("textDocument/didOpen", json!({"textDocument": {
        "uri": uri, "languageId": if name.ends_with(".yaml") { "yaml" } else { "markdown" }, "version": 1, "text": text
    }}));
    if text.contains("{{ load_data(") { assert!(fixture.wait_for_slot_prepared(), "the slot outcome is installed"); }
    fixture.flush_server();
    let params = fixture.wait_for_diagnostics_params(&uri);
    while fixture.take_buffered_diagnostics(&uri).is_some() {}
    let found = params["diagnostics"].as_array().unwrap().clone();
    fixture.shutdown();
    (path, found)
}

fn event<'a>(found: &'a [Value], legacy: &str, classification: &str) -> &'a Value {
    let diagnostic = found.iter().find(|row| crate::common::matches_event_code(row, classification)).unwrap_or_else(|| panic!("missing {legacy}: {found:#?}"));
    let event = &diagnostic["data"]["user_event"];
    assert_eq!(diagnostic["code"], event["code"]);
    assert_eq!(event["code"], classification, "{diagnostic:#?}");
    assert_eq!(event["app"], "dmls", "the language server reports its own events: {diagnostic:#?}");
    assert_eq!(event["detail"]["certain"], false, "passive outcomes never claim execution: {diagnostic:#?}");
    assert!(event["title"].as_str().is_some_and(|title| !title.is_empty()));
    assert!(!event["message"].as_str().unwrap().contains("could not be prepared"), "{diagnostic:#?}");
    diagnostic
}

#[test]
fn malformed_yaml_keeps_its_parse_location_and_adds_a_passive_event() {
    let (path, found) = published("doc.md", "---\nname: [\n---\nbody\n", |_| {});
    let row = event(&found, "frontmatter/malformed", "frontmatter/malformed");
    assert_eq!(row["severity"], 1);
    crate::common::assert_claimed("dmls.schema_documents", row);
    assert_eq!(row["data"]["user_event"]["detail"]["reason"], "yaml_syntax");
    assert!(row["data"]["user_event"]["detail"]["parser_message"].as_str().is_some_and(|quoted| !quoted.is_empty()));
    assert_eq!(row["data"]["user_event"]["location"]["file"], biscuit_file::to_forward_slash_string(&path));
    assert_eq!(row["data"]["user_event"]["location"]["line"], row["range"]["start"]["line"].as_u64().unwrap() + 1);
}

macro_rules! expression_case {
    ($test:ident, $value:literal) => {
        #[test]
        fn $test() {
            let text = concat!("---\n$schema:\n  check: expression\ncheck: ", $value, "\n---\nbody\n");
            let (_, found) = published("doc.md", text, |_| {});
            let row = event(&found, "expression/malformed", "expression/malformed");
            assert_eq!(row["range"]["start"]["line"], 3);
            assert_eq!(row["data"]["user_event"]["detail"]["expression"], "name +");
            assert_eq!(row["data"]["user_event"]["detail"]["property"], "/check");
        }
    };
}
expression_case!(native_malformed_expression_keeps_its_typed_parse_failure, "name +");
expression_case!(quoted_malformed_expression_keeps_its_typed_parse_failure, "'name +'");

#[test]
fn schema_problems_keep_validation_order_pointer_and_related_declaration() {
    let text = "---\n$schema: ./shape.yaml\nage: old\nactive: old\n---\nbody\n";
    let (_, found) = published("doc.md", text, |root| {
        std::fs::write(root.join("shape.yaml"), "kind: schema\n$schema:\n  age: number\n  active: boolean\n").unwrap();
    });
    let rows: Vec<_> = found.iter().filter(|row| crate::common::matches_event_code(row, "parameters/invalid-type")).collect();
    assert_eq!(rows.len(), 2, "{found:#?}");
    for (row, pointer, line) in [(rows[0], "/age", 2), (rows[1], "/active", 3)] {
        let one = vec![row.clone()];
        event(&one, "parameters/invalid-type", "parameters/invalid-type");
        assert_eq!(row["data"]["instance_path"], pointer);
        assert_eq!(row["range"]["start"]["line"], line);
        assert!(row["relatedInformation"].as_array().is_some_and(|related| !related.is_empty()), "{row:#?}");
        assert!(!row["data"]["user_event"]["related"].as_array().unwrap().is_empty(), "{row:#?}");
    }
}

#[test]
fn unknown_function_retains_its_name_and_function_discriminator() {
    let (_, found) = published("doc.md", "---\n$schema:\n  check: expression\ncheck: never_registered(1)\n---\nbody\n", |_| {});
    let row = event(&found, "expression/unknown", "expression/unknown");
    assert_eq!(row["data"]["user_event"]["detail"]["name"], "never_registered");
    assert_eq!(row["data"]["user_event"]["detail"]["what"], "function");
}

#[test]
fn duplicate_yaml_key_preserves_the_first_location_as_event_evidence() {
    let (_, found) = published("data.yaml", "name: Ada\nname: Grace\n", |_| {});
    let row = event(&found, "frontmatter/malformed", "frontmatter/malformed");
    assert_eq!(row["range"]["start"]["line"], 1);
    crate::common::assert_claimed("dmls.schema_documents", row);
    assert_eq!(row["data"]["user_event"]["detail"]["reason"], "yaml_syntax");
    assert_eq!(row["relatedInformation"][0]["location"]["range"]["start"]["line"], 0);
    assert_eq!(row["data"]["user_event"]["related"][0]["line"], 1);
}

#[test]
fn typed_list_name_failure_keeps_the_row_and_property() {
    let (_, found) = published("rows.yaml", "kind: list\nlist:\n  - name: ''\n", |_| {});
    let row = event(&found, "dm.list.invalid_name", "list/empty");
    assert_eq!(row["data"]["user_event"]["detail"]["property"], "/list/0/name");
    assert_eq!(row["data"]["user_event"]["detail"]["row"], 1);
}

#[test]
fn accepted_values_have_no_document_events() {
    let (_, found) = published("doc.md", "---\n$schema:\n  age: number\nage: 36\n---\nbody\n", |_| {});
    assert!(!found.iter().any(|row| row["data"].get("user_event").is_some()), "{found:#?}");
}

#[test]
fn body_parse_failure_keeps_warning_grade_and_does_not_become_an_undefined_read() {
    let (_, found) = published("doc.md", "---\nname: Ada\n---\n{{ name + }}\n", |_| {});
    let row = event(&found, "expression/malformed", "expression/malformed");
    assert_eq!(row["severity"], 2);
    assert_eq!(row["data"]["user_event"]["severity"], "warn");
    assert!(!found.iter().any(|row| row["data"]["user_event"]["code"] == "interpolate/undefined-untyped"));
}

#[test]
fn unknown_fence_language_preserves_its_token_range() {
    let (_, found) = published("doc.md", "```rustttt\nlet x = 1;\n```\n", |_| {});
    let row = event(&found, "code-block/unknown", "code-block/unknown");
    assert_eq!(row["range"]["start"], json!({"line":0,"character":3}));
    assert_eq!(row["data"]["user_event"]["detail"]["name"], "rustttt");
}

#[test]
fn duplicate_heading_keeps_each_twin_and_its_related_location() {
    let (_, found) = published("doc.md", "# Repeat\n\n# Repeat\n", |_| {});
    let rows: Vec<_> = found.iter().filter(|row| crate::common::matches_event_code(row, "heading/conflict")).collect();
    assert_eq!(rows.len(), 2, "{found:#?}");
    for row in rows {
        let one = vec![row.clone()];
        event(&one, "heading/conflict", "heading/conflict");
        assert_eq!(row["data"]["user_event"]["detail"]["name"], "Repeat");
        assert_eq!(row["data"]["user_event"]["detail"]["slug"], "repeat");
        assert_eq!(row["relatedInformation"].as_array().unwrap().len(), 1);
        assert_eq!(row["data"]["user_event"]["related"].as_array().unwrap().len(), 1);
    }
}

#[test]
fn broken_link_preserves_exact_reference_and_typed_failure() {
    let (_, found) = published("doc.md", "[missing](./absent.md)\n", |_| {});
    let row = event(&found, "link/missing-file", "link/missing-file");
    assert_eq!(row["data"]["user_event"]["detail"]["reference"], "./absent.md");
    assert_eq!(row["data"]["user_event"]["detail"]["failure"], "no-match");
    assert_eq!(row["data"]["resolution_failure"], "NoMatch");
}

#[test]
fn wrong_call_argument_keeps_its_declared_and_actual_types() {
    let (_, found) = published("doc.md", "{{ min(true, 5) }}\n", |_| {});
    let row = event(&found, "dm.expression.incompatible_call", "expression/arguments/invalid-type");
    assert_eq!(row["data"]["user_event"]["detail"]["name"], "min");
    assert_eq!(row["data"]["user_event"]["detail"]["expected_type"], row["data"]["expected_type"]);
    assert_eq!(row["data"]["user_event"]["detail"]["actual_type"], row["data"]["actual_type"]);
    assert_eq!(row["data"]["user_event"]["detail"]["value"], true);
    assert_eq!(row["data"]["actual_type"], "literal true");
}

#[test]
fn collection_keeps_its_typed_not_iterable_verdict() {
    let text = "---\n$schema:\n  rows: number\nrows: 5\n---\n::map rows \"row => row\"\n{{ row }}\n::end-map\n";
    let (_, found) = published("doc.md", text, |_| {});
    event(&found, "collection/not-iterable", "collection/not-iterable");
}

#[test]
fn unknown_style_property_remains_a_warning_with_the_authored_path() {
    let (_, found) = published("doc.md", "---\nstyle:\n  bogus: true\n---\nbody\n", |_| {});
    let row = event(&found, "style/unknown", "style/unknown");
    assert_eq!(row["severity"], 2);
    assert_eq!(row["data"]["user_event"]["detail"]["property"], "style.bogus");
}

#[test]
fn slot_approval_event_preserves_grants_choices_and_the_unresolved_schema_boundary() {
    let text = "---\n$schema:\n  os: enum({{ load_data(\"./os.yaml\", \"string[]\") }})\nos: BeOS\n---\nbody\n";
    let (_, found) = published("doc.md", text, |root| {
        std::fs::write(root.join("os.yaml"), "- Linux\n").unwrap();
        std::fs::create_dir_all(root.join("home")).unwrap();
        std::fs::write(root.join("home/.darkmatter.yaml"), "permissions:\n    file-read: []\n").unwrap();
    });
    let row = event(&found, "schema/not-approved/non-interactive", "schema/not-approved/non-interactive");
    assert_eq!(row["severity"], 2);
    assert!(row["data"]["choices"].as_array().unwrap().iter().any(|choice| choice["decision"] == "allow"));
    assert!(!row["data"]["user_event"]["detail"]["grants_needed"].as_array().unwrap().is_empty());
    assert!(!found.iter().any(|row| row["data"]["instance_path"] == "/os"), "an unresolved schema judges no value: {found:#?}");
}

macro_rules! directive_case {
    ($test:ident, $text:literal, $legacy:literal, $classification:literal) => {
        #[test]
        fn $test() {
            let (_, found) = published("doc.md", $text, |_| {});
            event(&found, $legacy, $classification);
        }
    };
}
directive_case!(unknown_directive_uses_the_registered_keyword_verdict, "::imaginary\n", "directive/unknown", "directive/unknown");
directive_case!(unclosed_block_uses_the_pairing_verdict, "::block when=\"true\"\nbody\n", "directive/unclosed", "directive/unclosed");
directive_case!(unopened_closer_uses_the_pairing_verdict, "::end-block\n", "directive/unopened", "directive/unopened");
directive_case!(invalid_interpolate_option_keeps_its_authored_value_verdict, "::file ./absent.md interpolate=3\n", "directive/invalid-option", "directive/invalid-option");
directive_case!(missing_transclusion_preserves_its_typed_resolution, "::file ./absent.md\n", "transclude/missing-file", "transclude/missing-file");
directive_case!(deprecated_style_property_keeps_its_alias_verdict, "---\nstyle:\n  page:\n    max_width: 80\n---\nbody\n", "style/deprecated", "style/deprecated");

#[test]
fn a_repository_link_without_context_is_not_a_missing_file() {
    let (_, found) = published("doc.md", "[Guide](&gone.md)\n", |_| {});
    let record = event(&found, "link/missing-file", "link/malformed");
    assert_eq!(record["data"]["resolution_failure"], "MissingContext");
    assert_eq!(record["data"]["user_event"]["detail"]["failure"], "missing-context");
    assert_eq!(record["data"]["user_event"]["detail"]["reference"], "&gone.md");
}

/// Both lifecycle refusal children complete where an `md` handler compares
/// `err.code`, beside their raisable parent.
#[test]
fn a_handler_guard_completes_and_accepts_both_lifecycle_refusal_children() {
    let text = "---\nfailed:\n  - when: \"err.code == 'lifecycle/not-allowed/'\"\n    then:\n      - info: refused\n---\nbody\n";
    let workspace = LspWorkspace::new();
    for dir in [".git/objects", ".git/refs/heads"] {
        std::fs::create_dir_all(workspace.path().join(dir)).unwrap();
    }
    std::fs::write(workspace.path().join(".git/HEAD"), "ref: refs/heads/main\n").unwrap();
    let path = workspace.path().join("handler.md");
    std::fs::write(&path, text).unwrap();
    let uri = url::Url::from_file_path(&path).unwrap().to_string();
    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(json!({
        "processId": null,
        "capabilities": {"general": {"positionEncodings": ["utf-8"]}},
        "workspaceFolders": [{"uri": url::Url::from_directory_path(workspace.path()).unwrap().as_str(), "name": "documents"}]
    }));
    fixture.notify("textDocument/didOpen", json!({"textDocument": {
        "uri": uri, "languageId": "markdown", "version": 1, "text": text
    }}));
    fixture.wait_for_diagnostics(&uri);
    let at = text.find("lifecycle/not-allowed/").unwrap() + "lifecycle/not-allowed/".len();
    let response = fixture.request("textDocument/completion", json!({
        "textDocument": {"uri": uri}, "position": {"line": 2, "character": at - text[..at].rfind('\n').unwrap() - 1}
    }));
    let result = response.result.unwrap_or(Value::Null);
    let labels: Vec<&str> = result.get("items").unwrap_or(&result).as_array().into_iter().flatten()
        .filter_map(|item| item["label"].as_str()).collect();
    for code in ["lifecycle/not-allowed/resume", "lifecycle/not-allowed/shell"] {
        assert!(labels.contains(&code), "{code}: {labels:?}");
    }
    for (version, code) in [(2, "lifecycle/not-allowed/resume"), (3, "lifecycle/not-allowed/shell"), (4, "lifecycle/not-allowed")] {
        let guarded = text.replace("lifecycle/not-allowed/", code);
        fixture.notify("textDocument/didChange", json!({
            "textDocument": {"uri": uri, "version": version}, "contentChanges": [{"text": guarded}]
        }));
        fixture.flush_server();
        let mut params = fixture.wait_for_diagnostics_params(&uri);
        while let Some(next) = fixture.take_buffered_diagnostics(&uri) { params = next; }
        let found = params["diagnostics"].as_array().unwrap();
        assert!(!found.iter().any(|row| row["data"]["user_event"]["detail"]["what"] == "error-code"), "{code}: {found:#?}");
    }
    fixture.shutdown();
}
