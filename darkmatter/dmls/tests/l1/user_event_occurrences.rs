//! F2/L1: the real LSP publication path retains passive typed evidence and
//! prepares the same shipped message as the runtime catalog. No editor or
//! terminal process is involved.

use std::num::NonZeroUsize;

use crate::common::{LspFixture, LspWorkspace};
use darkmatter::user_events::catalog::embedded_catalog;
use darkmatter::user_events::{EventApp, EventDisposition, EventFacts, EventLocation, EventOrigin, EventSeverity};
use darkmatter::work_counters::{Work, snapshot};
use serde_json::{Value, json};

fn diagnostics(text: &str) -> (std::path::PathBuf, Vec<Value>) {
    let workspace = LspWorkspace::new();
    let path = workspace.path().join("doc.md");
    std::fs::write(&path, text).unwrap();
    let uri = url::Url::from_file_path(&path).unwrap().to_string();
    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(json!({
        "processId": null,
        "capabilities": {"general": {"positionEncodings": ["utf-8"]}},
        "workspaceFolders": [{"uri": url::Url::from_directory_path(workspace.path()).unwrap().as_str(), "name": "events"}]
    }));
    fixture.notify("textDocument/didOpen", json!({"textDocument": {
        "uri": uri, "languageId": "markdown", "version": 1, "text": text
    }}));
    fixture.flush_server();
    let params = fixture.wait_for_diagnostics_params(&uri);
    let found = params["diagnostics"].as_array().unwrap().clone();
    fixture.shutdown();
    (path, found)
}

fn assert_record(path: &std::path::Path, diagnostic: &Value, code: &str, detail: Value, line: usize, column: usize) {
    assert_eq!(diagnostic["severity"], 2, "{diagnostic:#?}");
    let event = &diagnostic["data"]["user_event"];
    assert_eq!(event["code"], code, "{diagnostic:#?}");
    assert_eq!(diagnostic["code"], event["code"]);
    assert_eq!(event["severity"], "warn");
    assert_eq!(event["app"], "dmls", "the language server reports its own events: {diagnostic:#?}");
    assert_eq!(event["detail"], detail);
    let mut facts = EventFacts::new(
        code.parse().unwrap(), detail, EventSeverity::Warn,
        event["at"].as_str().unwrap().parse().unwrap(),
    ).unwrap();
    facts.origin = Some(EventOrigin::Author);
    facts.disposition = Some(EventDisposition::Correctable);
    facts.app = EventApp::Dmls;
    facts.location = Some(EventLocation {
        file: biscuit_file::to_forward_slash_string(path),
        line: NonZeroUsize::new(line), column: NonZeroUsize::new(column), section: None,
    });
    let expected = embedded_catalog().unwrap().finish(&facts, None).unwrap();
    assert_eq!(*event, serde_json::to_value(expected).unwrap());
}

#[test]
fn authored_typo_keeps_legacy_range_and_prepares_passive_shipped_message() {
    let start = snapshot();
    let text = "---\nname: Ada\n---\nHello {{ nmae }}\n";
    let (path, found) = diagnostics(text);
    // Counted before `assert_record`, which prepares the whole catalog.
    let prepared = snapshot().since(&start).get(Work::UserEventFullPreparation);
    assert_eq!(prepared, 1, "the published code's template alone, which has no ancestor or cause");
    let [diagnostic] = found.as_slice() else { panic!("{found:#?}") };
    assert_eq!(diagnostic["code"], "interpolate/undefined-untyped");
    assert_eq!(diagnostic["range"]["start"], json!({"line":3,"character":9}));
    assert_record(&path, diagnostic, "interpolate/undefined-untyped", json!({
        "name":"nmae", "site":"interpolation", "certain":false
    }), 4, 10);
    assert!(diagnostic["data"]["user_event"]["detail"].get("suggestion").is_none());
    assert!(diagnostic["data"]["user_event"]["detail"].get("consequence").is_none());
}

#[test]
fn source_column_counts_characters_instead_of_protocol_utf8_bytes() {
    let (path, found) = diagnostics("---\nname: Ada\n---\n😀 {{ nmae }}\n");
    let diagnostic = found.iter().find(|d| d["data"]["user_event"]["type"] == "interpolate" || d["data"]["user_event"]["type"] == "condition").unwrap_or_else(|| panic!("{found:#?}"));
    assert_eq!(diagnostic["range"]["start"]["character"], 8);
    assert_record(&path, diagnostic, "interpolate/undefined-untyped", json!({
        "name":"nmae", "site":"interpolation", "certain":false
    }), 4, 6);
}

macro_rules! expression_value {
    ($name:ident, $value:literal, $column:literal) => {
        #[test]
        fn $name() {
            let text = concat!("---\n$schema:\n  note: expression\nnote: ", $value, "\n---\nbody\n");
            let (path, found) = diagnostics(text);
            let diagnostic = found.iter().find(|d| d["data"]["user_event"]["type"] == "interpolate" || d["data"]["user_event"]["type"] == "condition").unwrap_or_else(|| panic!("{found:#?}"));
            assert_record(&path, diagnostic, "interpolate/undefined-untyped", json!({
                "name":"nmae", "site":"interpolation", "certain":false
            }), 4, $column);
        }
    };
}
expression_value!(native_expression_value_keeps_passive_facts, "nmae", 7);
expression_value!(quoted_expression_value_keeps_passive_facts, "'nmae'", 8);

#[test]
fn directive_predicate_uses_condition_classification_without_claiming_recovery() {
    let text = "---\nname: Ada\n---\n::block when=\"nmae\"\ninside\n::end-block\n";
    let (path, found) = diagnostics(text);
    let diagnostic = found.iter().find(|d| d["data"]["user_event"]["type"] == "interpolate" || d["data"]["user_event"]["type"] == "condition").unwrap_or_else(|| panic!("{found:#?}"));
    assert_record(&path, diagnostic, "condition/undefined-untyped", json!({
        "name":"nmae", "site":"condition", "certain":false
    }), 4, 15);
}

#[test]
fn lifecycle_predicate_uses_condition_classification() {
    let text = "---\nname: Ada\ninitialize:\n  - when: nmae\n    then:\n      - info: hello\n---\nbody\n";
    let (path, found) = diagnostics(text);
    let diagnostic = found.iter().find(|d| d["data"]["user_event"]["type"] == "interpolate" || d["data"]["user_event"]["type"] == "condition").unwrap_or_else(|| panic!("{found:#?}"));
    assert_record(&path, diagnostic, "condition/undefined-untyped", json!({
        "name":"nmae", "site":"condition", "certain":false
    }), 4, 11);
}

#[test]
fn member_finding_keeps_typed_subject_and_member() {
    let text = "---\n$schema:\n  server:\n    name: string\nserver: {name: Ada}\n---\nHello {{ server.nmae }}\n";
    let (path, found) = diagnostics(text);
    let diagnostic = found.iter().find(|d| crate::common::matches_event_code(d, "dm.expression.undeclared_member")).unwrap_or_else(|| panic!("{found:#?}"));
    assert_eq!(diagnostic["data"]["expected_type"], Value::Null);
    assert_eq!(diagnostic["data"]["actual_type"], Value::Null);
    let declared_type = diagnostic["data"]["user_event"]["detail"]["declared_type"].as_str().unwrap();
    assert!(declared_type.contains("name"), "{diagnostic:#?}");
    assert_record(&path, diagnostic, "interpolate/undefined-untyped", json!({
        "name":"server", "member":"nmae", "declared_type":declared_type, "site":"interpolation", "certain":false
    }), 7, 17);
}

#[test]
fn declarations_and_absence_handling_produce_no_classified_warning() {
    let text = "---\n$schema:\n  later: string\nname: Ada\n---\n{{ name }} {{ later }} {{ nmae || 'fallback' }}\n";
    let (_, found) = diagnostics(text);
    assert!(!found.iter().any(|d| d["data"].get("user_event").is_some()), "{found:#?}");
}

#[test]
fn malformed_expression_is_not_misreported_as_an_undefined_value() {
    let (_, found) = diagnostics("---\nname: Ada\n---\n{{ nmae + }}\n");
    assert!(found.iter().any(|d| crate::common::matches_event_code(d, "expression/malformed")), "{found:#?}");
    assert!(!found.iter().any(|d| d["data"]["user_event"]["code"] == "interpolate/undefined-untyped"), "{found:#?}");
    assert!(found.iter().any(|d| d["data"]["user_event"]["code"] == "expression/malformed"), "{found:#?}");
}

macro_rules! event_hover {
    ($name:ident, $format:literal) => {
        #[test]
        fn $name() {
            let workspace = LspWorkspace::new();
            let text = "---\nname: Ada\n---\nHello {{ nmae }}\n";
            let path = workspace.path().join("doc.md");
            std::fs::write(&path, text).unwrap();
            let uri = url::Url::from_file_path(&path).unwrap().to_string();
            let mut fixture = LspFixture::start(&workspace);
            fixture.initialize(json!({"processId":null,"capabilities":{
                "textDocument":{"hover":{"contentFormat":[$format]}}
            },"workspaceFolders":[{"uri":url::Url::from_directory_path(workspace.path()).unwrap().as_str(),"name":"hover"}]}));
            fixture.notify("textDocument/didOpen", json!({"textDocument":{
                "uri":uri,"languageId":"markdown","version":1,"text":text
            }}));
            let diagnostics = fixture.wait_for_diagnostics(&uri);
            let diagnostic = diagnostics.iter().find(|row| crate::common::matches_event_code(&row, "interpolate/undefined-untyped")).unwrap();
            let response = fixture.request("textDocument/hover", json!({"textDocument":{"uri":uri},"position":{"line":3,"character":10}}));
            fixture.shutdown();
            let hover = response.result.as_ref().unwrap();
            assert_eq!(hover["contents"]["kind"], $format, "{response:#?}");
            assert!(hover["contents"]["value"].as_str().unwrap().contains("Undefined Variable: nmae"));
            assert_eq!(hover["range"], diagnostic["range"]);
        }
    };
}
event_hover!(classified_hover_uses_markdown_client_preference, "markdown");
event_hover!(classified_hover_uses_plain_client_preference, "plaintext");

/// Hover renders the occurrence the snapshot captured: changing or removing
/// the file on disk gives the open buffer's event no new source text.
#[test]
fn classified_hover_keeps_the_snapshot_capture_after_the_file_changes() {
    let workspace = LspWorkspace::new();
    let text = "---\nname: Ada\n---\nHello {{ nmae }}\n";
    let path = workspace.path().join("doc.md");
    std::fs::write(&path, "---\nname: Ada\n---\nSaved {{ name }}\n").unwrap();
    let uri = url::Url::from_file_path(&path).unwrap().to_string();
    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(json!({"processId":null,"capabilities":{
        "textDocument":{"hover":{"contentFormat":["plaintext"]}}
    },"workspaceFolders":[{"uri":url::Url::from_directory_path(workspace.path()).unwrap().as_str(),"name":"hover"}]}));
    fixture.notify("textDocument/didOpen", json!({"textDocument":{
        "uri":uri,"languageId":"markdown","version":1,"text":text
    }}));
    let diagnostics = fixture.wait_for_diagnostics(&uri);
    let diagnostic = diagnostics.iter().find(|row| crate::common::matches_event_code(row, "interpolate/undefined-untyped")).unwrap();
    assert_eq!(diagnostic["data"]["user_event"]["app"], "dmls", "{diagnostic:#?}");
    let hover = |fixture: &mut LspFixture<'_>| fixture
        .request("textDocument/hover", json!({"textDocument":{"uri":uri},"position":{"line":3,"character":10}}))
        .result.unwrap();
    let before = hover(&mut fixture);
    let shown = before["contents"]["value"].as_str().unwrap();
    assert!(shown.contains("Hello {{ nmae }}"), "the captured buffer line, not the saved file: {shown}");
    assert!(!shown.contains("Saved"), "{shown}");

    std::fs::write(&path, "---\nname: Ada\n---\nChanged {{ other }}\n").unwrap();
    let changed = hover(&mut fixture);
    std::fs::remove_file(&path).unwrap();
    let removed = hover(&mut fixture);
    fixture.shutdown();
    assert_eq!(changed, before);
    assert_eq!(removed, before);
}

/// A passive finding's hover shows the lines the snapshot holds around the
/// offending one, body text only. Replacing the buffer captures the new
/// snapshot's occurrence: no hover mixes text from two versions.
#[test]
fn classified_hover_shows_the_snapshot_neighbors_of_a_substitution_and_a_condition() {
    let workspace = LspWorkspace::new();
    let document = |before: &str, after: &str| {
        format!("---\nname: Ada\n---\n{before} one.\n{before} two.\nHello {{{{ nmae }}}}\n{after} one.\n{after} two.\n\nGate {before}.\n::block when=\"nmae\"\nGated {after}.\n::end-block\n")
    };
    let text = document("Before", "After");
    let path = workspace.path().join("doc.md");
    std::fs::write(&path, "---\nname: Ada\n---\nSaved {{ name }}\n").unwrap();
    let uri = url::Url::from_file_path(&path).unwrap().to_string();
    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(json!({"processId":null,"capabilities":{
        "textDocument":{"hover":{"contentFormat":["plaintext"]}}
    },"workspaceFolders":[{"uri":url::Url::from_directory_path(workspace.path()).unwrap().as_str(),"name":"hover"}]}));
    fixture.notify("textDocument/didOpen", json!({"textDocument":{
        "uri":uri,"languageId":"markdown","version":1,"text":text
    }}));
    fixture.wait_for_diagnostics(&uri);
    let hover = |fixture: &mut LspFixture<'_>, line: u32, character: u32| fixture
        .request("textDocument/hover", json!({"textDocument":{"uri":uri},"position":{"line":line,"character":character}}))
        .result.unwrap()["contents"]["value"].as_str().unwrap().to_string();

    let substitution = hover(&mut fixture, 5, 10);
    assert!(substitution.contains("Undefined Variable: nmae"), "{substitution}");
    let shown: Vec<usize> = ["Before one.", "Before two.", "Hello {{ nmae }}", "After one.", "After two."]
        .iter().map(|line| substitution.find(line).unwrap_or_else(|| panic!("{line:?} missing from:\n{substitution}"))).collect();
    assert!(shown.is_sorted(), "{substitution}");
    assert!(!substitution.contains("name: Ada") && !substitution.contains("Saved"), "{substitution}");

    let condition = hover(&mut fixture, 10, 15);
    assert!(condition.contains("Undefined Condition Variable: nmae"), "{condition}");
    let shown: Vec<usize> = ["Gate Before.", "::block when=\"nmae\"", "Gated After.", "::end-block"]
        .iter().map(|line| condition.find(line).unwrap_or_else(|| panic!("{line:?} missing from:\n{condition}"))).collect();
    assert!(shown.is_sorted(), "{condition}");
    assert!(!condition.contains("name: Ada"), "{condition}");

    fixture.notify("textDocument/didChange", json!({
        "textDocument": {"uri": uri, "version": 2},
        "contentChanges": [{"text": document("Fresh", "Later")}]
    }));
    fixture.flush_server();
    let replaced = hover(&mut fixture, 5, 10);
    fixture.shutdown();
    for line in ["Fresh one.", "Fresh two.", "Hello {{ nmae }}", "Later one.", "Later two."] {
        assert!(replaced.contains(line), "{line:?} missing from:\n{replaced}");
    }
    assert!(!replaced.contains("Before") && !replaced.contains("After"), "the replaced buffer shows only its own text:\n{replaced}");
}

/// A key-reference quick fix still matches the published classified
/// diagnostic exactly: severity, range, and `data` (the `dmls` event included)
/// come back unchanged on the action.
#[test]
fn quick_fix_matches_the_published_classified_diagnostic_identity() {
    let workspace = LspWorkspace::new();
    let text = "---\nfoo--bar: x\n---\n{{ foo--bar }}\n";
    let path = workspace.path().join("doc.md");
    std::fs::write(&path, text).unwrap();
    let uri = url::Url::from_file_path(&path).unwrap().to_string();
    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(json!({
        "processId": null,
        "capabilities": {"general": {"positionEncodings": ["utf-8"]}},
        "workspaceFolders": [{"uri": url::Url::from_directory_path(workspace.path()).unwrap().as_str(), "name": "events"}]
    }));
    fixture.notify("textDocument/didOpen", json!({"textDocument": {
        "uri": uri, "languageId": "markdown", "version": 1, "text": text
    }}));
    let diagnostics = fixture.wait_for_diagnostics(&uri);
    let published = diagnostics.iter()
        .find(|row| crate::common::matches_event_code(row, "dm.expression.undeclared_property"))
        .unwrap_or_else(|| panic!("{diagnostics:#?}")).clone();
    assert_eq!(published["severity"], 2, "{published:#?}");
    assert_eq!(published["range"], json!({"start":{"line":3,"character":3},"end":{"line":3,"character":11}}), "{published:#?}");
    assert_eq!(published["data"]["user_event"]["app"], "dmls", "{published:#?}");
    assert_eq!(published["code"], published["data"]["user_event"]["code"], "{published:#?}");
    let actions = fixture.request("textDocument/codeAction", json!({
        "textDocument": {"uri": uri}, "range": published["range"], "context": {"diagnostics": [published]}
    })).result.unwrap();
    fixture.shutdown();
    let [action] = actions.as_array().unwrap().as_slice() else { panic!("{actions:#?}") };
    assert_eq!(action["kind"], "quickfix", "{action:#?}");
    assert_eq!(action["diagnostics"], json!([published]), "{action:#?}");
}
