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
            assert_eq!(row["data"]["user_event"]["detail"]["reason"], "parse");
            let detail = &row["data"]["user_event"]["detail"];
            assert_eq!(detail["syntax"], "unexpected_end", "{row:#?}");
            assert!(detail.get("parser_message").is_none(), "the parser's sentence is not a fact: {row:#?}");
            crate::common::assert_claimed("dmls.expression_events", row);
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
fn unknown_function_retains_its_name_and_reason_token() {
    let (_, found) = published("doc.md", "---\n$schema:\n  check: expression\ncheck: never_registered(1)\n---\nbody\n", |_| {});
    let row = event(&found, "expression/unknown", "expression/unknown");
    assert_eq!(row["data"]["user_event"]["detail"]["name"], "never_registered");
    assert_eq!(row["data"]["user_event"]["detail"]["reason"], "unknown_function");
    assert!(row["data"]["user_event"]["message"].as_str().unwrap().contains("Completion inside the expression"), "{row:#?}");
    crate::common::assert_claimed("dmls.expression_events", row);
}

#[test]
fn an_undeclared_read_is_an_undefined_value_with_its_name_and_site() {
    let (_, found) = published("doc.md", "---\nname: Ada\n---\nHello {{ nmae }}\n", |_| {});
    let row = event(&found, "interpolate/undefined-untyped", "interpolate/undefined-untyped");
    assert_eq!(row["data"]["user_event"]["detail"]["name"], "nmae");
    assert_eq!(row["data"]["user_event"]["detail"]["site"], "interpolation");
    assert!(row["data"]["user_event"]["detail"].get("consequence").is_none(), "the editor never observes the read: {row:#?}");
    crate::common::assert_claimed("dmls.undefined_value", row);
}

/// A refusal the YAML parser did not word is a rule token and its operand:
/// the server's own sentence is never sent as the parser's quotation.
#[test]
fn a_refusal_the_yaml_parser_did_not_word_sends_a_rule() {
    let (_, found) = published("data.yaml", "n: 9007199254740993\n", |_| {});
    let row = event(&found, "frontmatter/malformed", "frontmatter/malformed");
    crate::common::assert_claimed("dmls.schema_documents", row);
    let number = &row["data"]["user_event"];
    assert_eq!((number["detail"]["rule"].as_str(), number["detail"]["number"].as_str()), (Some("number_inexact"), Some("9007199254740993")), "{row:#?}");
    assert!(number["detail"].get("parser_message").is_none(), "{row:#?}");
    assert!(number["message"].as_str().unwrap().contains("cannot be held exactly"), "{row:#?}");

    let (_, found) = published("more.yaml", "n: .inf\n", |_| {});
    let infinite = &event(&found, "frontmatter/malformed", "frontmatter/malformed")["data"]["user_event"];
    assert_eq!(infinite["detail"]["rule"], "number_not_finite", "{infinite:#?}");
    assert_ne!(infinite["message"], number["message"]);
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
    assert_eq!(row["data"]["user_event"]["detail"]["reason"], "parse");
    crate::common::assert_claimed("dmls.expression_events", row);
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
    assert_eq!(row["data"]["user_event"]["detail"]["reason"], "broken_path");
    crate::common::assert_claimed("dmls.link_diagnostics", row);
}

#[test]
fn a_missing_anchor_sends_its_token() {
    let (_, found) = published("doc.md", "# Intro\n\n[Jump](#nowhere)\n", |_| {});
    let row = event(&found, "link/missing-anchor", "link/missing-anchor");
    assert_eq!(row["data"]["user_event"]["detail"]["reason"], "missing_anchor");
    crate::common::assert_claimed("dmls.link_diagnostics", row);
}

#[test]
fn a_missing_transclusion_target_sends_its_token_and_directive() {
    let (_, found) = published("doc.md", "::file ./absent.md\n", |_| {});
    let row = event(&found, "transclude/missing-file", "transclude/missing-file");
    let detail = &row["data"]["user_event"]["detail"];
    assert_eq!((detail["reason"].as_str(), detail["directive"].as_str()), (Some("unresolved_target"), Some("file")), "{row:#?}");
    assert_eq!(detail["failure"], "no-match");
    crate::common::assert_claimed("dmls.dsl_transclusions", row);
}

#[test]
fn a_transclusion_cycle_names_the_files_on_it() {
    let (_, found) = published("doc.md", "::file ./a.md\n", |root| std::fs::write(root.join("a.md"), "::file ./doc.md\n").unwrap());
    let row = event(&found, "transclude/cycle", "transclude/cycle");
    let chain = row["data"]["user_event"]["detail"]["chain"].as_array().unwrap();
    assert!(chain.iter().any(|file| file.as_str().unwrap().ends_with("a.md")), "{row:#?}");
    assert_eq!(row["data"]["user_event"]["detail"]["reason"], "cycle_detected");
    crate::common::assert_claimed("dmls.dsl_transclusions", row);
}

#[test]
fn a_missing_wiki_target_sends_its_token_and_construct() {
    let (_, found) = published("doc.md", "[[absent#Intro]]\n", |_| {});
    let row = event(&found, "link/missing-file", "link/missing-file");
    let detail = &row["data"]["user_event"]["detail"];
    assert_eq!((detail["reason"].as_str(), detail["construct"].as_str()), (Some("unresolved"), Some("wiki link")), "{row:#?}");
    assert_eq!(detail["anchor"], "Intro");
    crate::common::assert_claimed("dmls.wiki_links", row);
}

#[test]
fn wrong_call_argument_keeps_its_declared_and_actual_types() {
    let (_, found) = published("doc.md", "{{ min(true, 5) }}\n", |_| {});
    let row = event(&found, "dm.expression.incompatible_call", "expression/arguments/invalid-type");
    assert_eq!(row["data"]["user_event"]["detail"]["name"], "min");
    let argument = &row["data"]["user_event"]["detail"]["arguments"][0];
    assert_eq!(row["data"]["user_event"]["detail"]["reason"], "type");
    assert_eq!(argument["position"], 1);
    assert_eq!(argument["expected_type"], row["data"]["expected_type"]);
    assert_eq!(argument["actual_type"], "boolean", "the binder names the received kind, not the editor literal");
    assert_eq!(row["data"]["actual_type"], "literal true");
    crate::common::assert_claimed("dmls.expression_events", row);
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
    assert_eq!(record["data"]["user_event"]["detail"]["reason"], "broken_path");
    crate::common::assert_claimed("dmls.link_diagnostics", record);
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
        assert!(!found.iter().any(|row| row["data"]["user_event"]["detail"]["reason"] == "unknown_error_code"), "{code}: {found:#?}");
    }
    fixture.shutdown();
}

#[test]
fn directive_code_block_and_heading_verdicts_send_tokens_and_operands() {
    let text = "# Doc\n\n::bogus-directive\n\n::file ./note.md bogus=1\n\n::file ./note.md interpolate=sometimes\n\n```rsut\nfn main() {}\n```\n\n## Setup\n\n## Setup\n";
    let (_, found) = published("doc.md", text, |root| std::fs::write(root.join("note.md"), "note\n").unwrap());

    let row = event(&found, "directive/unknown", "directive/unknown");
    crate::common::assert_claimed("dmls.directives", row);
    assert_eq!((&row["data"]["user_event"]["detail"]["reason"], &row["data"]["user_event"]["detail"]["name"]), (&json!("unknown_directive"), &json!("::bogus-directive")));
    let options: Vec<&Value> = found.iter().filter(|row| row["data"]["user_event"]["code"] == "directive/invalid-option").collect();
    for row in &options { crate::common::assert_claimed("dmls.directives", row); }
    let reasons: Vec<&Value> = options.iter().map(|row| &row["data"]["user_event"]["detail"]["reason"]).collect();
    assert!(reasons.contains(&&json!("unknown_option")) && reasons.contains(&&json!("invalid_value")), "{options:#?}");
    let row = event(&found, "code-block/unknown", "code-block/unknown");
    crate::common::assert_claimed("dmls.directives", row);
    assert_eq!(row["data"]["user_event"]["detail"]["name"], "rsut");
    let row = event(&found, "heading/conflict", "heading/conflict");
    crate::common::assert_claimed("dmls.heading_slugs", row);
    assert_eq!((&row["data"]["user_event"]["detail"]["reason"], &row["data"]["user_event"]["detail"]["slug"]), (&json!("duplicate_slug"), &json!("setup")));
}

#[test]
fn block_pairing_failures_name_the_directive_as_written() {
    let (_, found) = published("doc.md", "# Doc\n\n::shell-block\necho hi\n", |_| {});
    let row = event(&found, "directive/unclosed", "directive/unclosed");
    crate::common::assert_claimed("dmls.directives", row);
    assert_eq!(row["data"]["user_event"]["detail"]["directive"], "shell-block");
    assert_eq!(row["data"]["user_event"]["detail"]["opening"], "::shell-block");
    let (_, found) = published("doc.md", "# Doc\n\ntext\n::end-block\n", |_| {});
    let row = event(&found, "directive/unopened", "directive/unopened");
    crate::common::assert_claimed("dmls.directives", row);
    assert_eq!(row["data"]["user_event"]["detail"]["reason"], "unmatched_end");
}

#[test]
fn style_key_warnings_send_the_key_and_its_replacement() {
    let (_, found) = published("doc.md", "---\nstyle:\n  page:\n    max_width: 80\n  bogus: true\n---\nbody\n", |_| {});
    let row = event(&found, "style/deprecated", "style/deprecated");
    crate::common::assert_claimed("dmls.style_keys", row);
    assert_eq!(row["data"]["user_event"]["detail"]["reason"], "deprecated_key");
    assert_eq!(row["data"]["user_event"]["detail"]["suggestions"], json!(["page.max-width"]));
    let row = event(&found, "style/unknown", "style/unknown");
    crate::common::assert_claimed("dmls.style_keys", row);
    assert_eq!(row["data"]["user_event"]["detail"]["via"], "frontmatter");
}

/// A refused or malformed shell command is published with a token and its
/// operands; the editor's own sentence is not a fact.
#[test]
fn shell_verdicts_send_tokens_and_the_command() {
    let (_, found) = published("doc.md", "---\nbuild: \"$(git status)::bogus\"\n---\n\n::shell rm -rf /tmp/danger\n", |_| {});

    let suffix = event(&found, "dm.shell.invalid_suffix", "shell/malformed");
    let detail = &suffix["data"]["user_event"]["detail"];
    assert_eq!(detail["reason"], "invalid_suffix", "{suffix:#?}");
    assert_eq!((detail["suffix_failure"].as_str(), detail["suffix"].as_str()), (Some("unknown"), Some("::bogus")), "{suffix:#?}");
    assert!(detail.get("parser_message").is_none(), "the suffix parser's sentence is not a fact: {suffix:#?}");
    let message = suffix["data"]["user_event"]["message"].as_str().unwrap();
    assert!(message.contains("`::bogus` is not a suffix Darkmatter knows") && message.contains("`::exit-code`"), "{message}");
    assert_eq!(suffix["data"]["user_event"]["title"], "Invalid Shell Suffix");
    crate::common::assert_claimed("dmls.shell_directives", suffix);

    let blocked = event(&found, "dm.security.disallowed_command", "shell/not-approved/rejected");
    let detail = &blocked["data"]["user_event"]["detail"];
    assert_eq!((detail["reason"].as_str(), detail["command"].as_str()), (Some("blacklisted"), Some("rm -rf /tmp/danger")), "{blocked:#?}");
    let message = blocked["data"]["user_event"]["message"].as_str().unwrap();
    assert!(message.contains("built-in list of dangerous commands"), "{message}");
    assert!(!message.contains("disallowed command:"), "the editor's sentence is not quoted: {message}");
    crate::common::assert_claimed("dmls.shell_directives", blocked);
}

/// A link whose target the file system refuses to resolve is a read failure,
/// not a missing file.
#[cfg(unix)]
#[test]
fn a_link_target_that_cannot_be_probed_is_an_unreadable_file() {
    let (_, found) = published("doc.md", "[Loop](./loop.md)\n", |root| {
        std::os::unix::fs::symlink("loop.md", root.join("loop.md")).unwrap();
    });
    let record = event(&found, "dm.links.broken_path", "system/file/not-readable");
    let detail = &record["data"]["user_event"]["detail"];
    assert_eq!((detail["reason"].as_str(), detail["reference"].as_str(), detail["failure"].as_str()), (Some("broken_path"), Some("./loop.md"), Some("io")), "{record:#?}");
    assert_eq!(record["data"]["user_event"]["title"], "File Could Not Be Read: ./loop.md");
    crate::common::assert_claimed("dmls.system_links", record);
}
