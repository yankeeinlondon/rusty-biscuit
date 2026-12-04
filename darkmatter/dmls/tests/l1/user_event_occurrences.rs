//! F2/L1: the real LSP publication path retains passive typed evidence and
//! prepares the same shipped message as the runtime catalog. No editor or
//! terminal process is involved.

use std::num::NonZeroUsize;

use crate::common::{LspFixture, LspWorkspace};
use darkmatter::user_events::catalog::embedded_catalog;
use darkmatter::user_events::{EventDisposition, EventFacts, EventLocation, EventOrigin, EventSeverity};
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
    let mut params = fixture.wait_for_diagnostics_params(&uri);
    while let Some(next) = fixture.take_buffered_diagnostics(&uri) { params = next; }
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
    assert_eq!(event["detail"], detail);
    let mut facts = EventFacts::new(
        code.parse().unwrap(), detail, EventSeverity::Warn,
        event["at"].as_str().unwrap().parse().unwrap(),
    ).unwrap();
    facts.origin = Some(EventOrigin::Author);
    facts.disposition = Some(EventDisposition::Correctable);
    facts.location = Some(EventLocation {
        file: biscuit_file::to_forward_slash_string(path),
        line: NonZeroUsize::new(line), column: NonZeroUsize::new(column), section: None,
    });
    let expected = embedded_catalog().unwrap().finish(&facts, None).unwrap();
    assert_eq!(*event, serde_json::to_value(expected).unwrap());
}

#[test]
fn authored_typo_keeps_legacy_range_and_prepares_passive_shipped_message() {
    let text = "---\nname: Ada\n---\nHello {{ nmae }}\n";
    let (path, found) = diagnostics(text);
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
