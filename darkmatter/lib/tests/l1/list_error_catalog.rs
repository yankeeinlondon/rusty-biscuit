//! The `dm.list.*` catalog through its public surfaces: each code's declared
//! detail names and types, the classified lifecycle `err.*` projection,
//! internal persistence snapshots, and the composition registry. Public
//! events omit facts the typed failure did not establish.

use std::path::PathBuf;

use darkmatter::lifecycle::LifecycleErrorInfo;
use darkmatter::lifecycle::envelope::DiagnosticCatalog;
use darkmatter::lifecycle::md_host::MdDiagnostics;
use darkmatter::markdown::compose::policy::COMPOSE_DIAGNOSTIC_CODES;
use darkmatter::markdown::lists::{ListDetailType, ListError, ListErrorCode, ListReason};
use serde_json::json;

/// A failure that wraps a list error, as composition wraps an expression
/// failure: the catalog must find the list error below it.
#[derive(Debug)]
struct Wrapped(ListError);

impl std::fmt::Display for Wrapped {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "composition failed: {}", self.0)
    }
}

impl std::error::Error for Wrapped {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.0)
    }
}

#[test]
fn every_code_declares_its_detail_names_and_types() {
    use ListDetailType::{File, FileList, Number, String};
    let row = [("source", File), ("property", String), ("row", Number), ("id", String), ("key", String), ("reason", String)];
    let shape = [("source", File), ("property", String), ("key", String), ("reason", String)];
    let expected: [(&str, Vec<(&str, ListDetailType)>); 11] = [
        ("dm.list.invalid_root", shape.to_vec()),
        ("dm.list.invalid_declaration", shape.to_vec()),
        ("dm.list.invalid_row", row.to_vec()),
        ("dm.list.invalid_name", row.to_vec()),
        ("dm.list.reserved_field", row.to_vec()),
        (
            "dm.list.requirement",
            vec![("source", File), ("property", String), ("document", File), ("key", String), ("reason", String)],
        ),
        ("dm.list.state", row.to_vec()),
        ("dm.list.template_shell", shape.to_vec()),
        ("dm.list.template_expression", row.to_vec()),
        ("dm.list.cycle", vec![("source", File), ("property", String), ("key", String), ("trail", FileList)]),
        (
            "dm.list.depth",
            vec![("source", File), ("property", String), ("key", String), ("trail", FileList), ("limit", Number)],
        ),
    ];
    let actual: Vec<(&str, Vec<(&str, ListDetailType)>)> =
        ListErrorCode::ALL.iter().map(|code| (code.as_str(), code.detail().to_vec())).collect();
    assert_eq!(actual, expected.to_vec());
    let spelled: Vec<&str> = [File, String, Number, FileList].map(ListDetailType::as_str).to_vec();
    assert_eq!(spelled, ["file", "string", "number", "file[]"]);
}

#[test]
fn a_wrapped_list_error_projects_its_code_and_complete_detail_into_err() {
    let error = ListError::new(ListErrorCode::State, "row 2 does not satisfy `$state`: `os` is required")
        .with_source("/work/roster.yaml")
        .at("/list/1")
        .with_row(2)
        .with_id("ghostty")
        .with_key("os")
        .with_reason(ListReason::Missing)
        .with_validator_message("\"os\" is a required property");
    let info = LifecycleErrorInfo::from_error_or_action_with(&MdDiagnostics, "compose", &Wrapped(error));
    let err = info.to_value();
    assert_eq!(err["code"], "list/invalid-value");
    assert_eq!(err["type"], "list");
    assert_eq!(err["severity"], "error");
    assert_eq!(err["disposition"], "correctable");
    for (field, value) in [
        ("file", json!("/work/roster.yaml")), ("property", json!("/list/1")),
        ("row", json!(2)), ("id", json!("ghostty")), ("key", json!("os")),
        ("reason", json!("missing")), ("position", json!("state")), ("certain", json!(true)),
    ] { assert_eq!(err["detail"][field], value, "{err:#}"); }
    assert_eq!(err["detail"]["validator_message"], "\"os\" is a required property");
    assert!(err.get("explanation").is_none() && err["detail"].get("explanation").is_none(), "{err:#}");
    assert!(err["message"].as_str().unwrap().contains("is required"), "{err:#}");
    for field in ["msg", "category", "is_correctable"] { assert!(err.get(field).is_none(), "{err:#}"); }
}

#[test]
fn an_unavailable_detail_field_is_omitted_from_the_public_event() {
    // A refusal before row admission cannot prove a row, ID, or source file.
    let error = ListError::new(ListErrorCode::ReservedField, "`id` is generated for every row")
        .at("/template/id")
        .with_key("id")
        .with_reason(ListReason::Generated);
    let err = LifecycleErrorInfo::from_error_or_action_with(&MdDiagnostics, "compose", &error).to_value();
    assert_eq!(err["code"], "list/not-allowed", "{err:#}");
    assert_eq!(err["detail"]["property"], "/template/id");
    assert_eq!(err["detail"]["key"], "id");
    assert_eq!(err["detail"]["reason"], "generated");
    for field in ["file", "row", "id"] { assert!(err["detail"].get(field).is_none(), "{err:#}"); }
    // The recursion records: an empty trail is an empty list, a missing
    // limit `null`.
    let depth = ListError::new(ListErrorCode::Depth, "too deep")
        .with_source("/work/i.yaml")
        .with_trail(vec![PathBuf::from("/work/a.yaml"), PathBuf::from("/work/i.yaml")])
        .with_limit(8);
    assert_eq!(depth.detail()["trail"], json!(["/work/a.yaml", "/work/i.yaml"]));
    assert_eq!(depth.detail()["limit"], 8);
    assert_eq!(ListError::new(ListErrorCode::Cycle, "cycle").detail()["trail"], json!([]));
}

#[test]
fn a_bare_code_projects_every_declared_field_as_null() {
    let snapshot = MdDiagnostics.snapshot_for_code("dm.list.requirement", "missing input".to_string()).expect("a list code");
    assert_eq!(snapshot.code, "dm.list.requirement");
    assert_eq!(
        snapshot.detail,
        json!({ "source": null, "property": null, "document": null, "key": null, "reason": null })
    );
    assert!(MdDiagnostics.snapshot_for_code("dm.data.malformed", "x".to_string()).is_none());
}

#[test]
fn a_failure_without_a_list_error_stays_an_action_failure() {
    let plain = std::io::Error::other("disk full");
    let err = LifecycleErrorInfo::from_error_or_action_with(&MdDiagnostics, "write", &plain).to_value();
    assert_eq!(err["code"], "lifecycle/failed", "{err:#}");
    assert_eq!(err["detail"]["action"], "write");
    assert_eq!(err["detail"]["reason"], "action_failed");
    assert!(err["detail"].get("description").is_none(), "the native message is not a fact: {err:#}");
    assert!(err.get("variant").is_none());
}

#[test]
fn only_row_failures_are_recoverable() {
    let recoverable: Vec<&str> = ListErrorCode::ALL
        .into_iter()
        .filter(|code| ListError::new(*code, "x").with_row(1).is_recoverable())
        .map(ListErrorCode::as_str)
        .collect();
    assert_eq!(recoverable, ["dm.list.invalid_row", "dm.list.invalid_name", "dm.list.reserved_field", "dm.list.state"]);
    // A reserved template key has no row and propagates.
    assert!(!ListError::new(ListErrorCode::ReservedField, "x").at("/template/index").is_recoverable());
}

#[test]
fn composition_registers_every_list_code() {
    for code in ListErrorCode::ALL {
        assert!(
            COMPOSE_DIAGNOSTIC_CODES.iter().any(|(registered, _)| *registered == code.as_str()),
            "`{code}` is not in the composition catalog"
        );
    }
}
