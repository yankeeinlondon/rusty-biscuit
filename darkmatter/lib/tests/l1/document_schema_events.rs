//! F2/L1: typed schema and list verdicts reach the public diagnostic projection.

use darkmatter::markdown::Markdown;
use darkmatter::markdown::compose::{ComposeContext, ComposeOptions};
use darkmatter::markdown::compose::report_diagnostics::error_diagnostics;
use darkmatter::markdown::normalize::{HeadingLevel, NormalizationError, StructureIssue, StructureIssueKind};
use serde_json::json;

fn compose_error(text: &str) -> darkmatter::markdown::MarkdownError {
    let directory = tempfile::tempdir().unwrap();
    let file = directory.path().join("doc.md");
    std::fs::write(&file, text).unwrap();
    let options = ComposeOptions::new_with_context(ComposeContext::capture_for_content(directory.path(), ""))
        .with_source_file(&file);
    let request = crate::request_support::request_at(directory.path(), options);
    Markdown::try_from(file.as_path()).unwrap().compose_with_warnings(&request).unwrap_err().error
}

macro_rules! schema_case {
    ($name:ident, $text:literal, $code:literal, $property:literal) => {
        #[test]
        fn $name() {
            let error = compose_error($text);
            let records = error_diagnostics(&error);
            let event = records[0].user_event().expect("typed validation problem has an occurrence");
            assert_eq!(event.facts().classification.as_str(), $code);
            assert!(darkmatter::user_events::migration::replacement(&records[0].code).unwrap().classifications.contains(&$code),
                "{} must cover {}", records[0].code, $code);
            assert_eq!(event.facts().detail()["property"], $property);
            assert_eq!(event.facts().detail()["certain"], true);
            assert_eq!(event.facts().detail()["via"], "frontmatter");
            assert!(event.facts().location.as_ref().unwrap().file.ends_with("doc.md"));
            assert_ne!(event.message(), "The message for this event could not be prepared.");
            assert!(records[0].code.starts_with("dm.schema."), "legacy wire code remains");
        }
    };
}

schema_case!(missing_parameter, "---\n$schema:\n  count: number(required)\n---\nbody\n", "parameters/missing", "/count");
schema_case!(native_parameter_type, "---\n$schema:\n  count: number\ncount: []\n---\nbody\n", "parameters/invalid-type", "/count");
schema_case!(quoted_parameter_type, "---\n$schema:\n  count: 'number'\ncount: []\n---\nbody\n", "parameters/invalid-type", "/count");
schema_case!(parameter_constraint, "---\n$schema:\n  count: number(min(3))\ncount: 2\n---\nbody\n", "parameters/invalid-value", "/count");
schema_case!(unknown_parameter, "---\n$schema:\n  $constraints: {closed: true}\n  count: number\nextra: 2\n---\nbody\n", "parameters/unknown", "/extra");
schema_case!(removed_parameter, "---\n$schema:\n  old: removed(use new)\nold: value\n---\nbody\n", "parameters/removed", "/old");

#[test]
fn independent_problems_preserve_report_order_and_their_own_location() {
    let error = compose_error("---\n$schema:\n  first: number\n  second: number\nfirst: []\nsecond: {}\n---\nbody\n");
    let records = error_diagnostics(&error);
    assert_eq!(records.len(), 2);
    let events: Vec<_> = records.iter().map(|record| record.user_event().unwrap()).collect();
    assert_eq!(events.iter().map(|event| event.facts().detail()["property"].clone()).collect::<Vec<_>>(), vec![json!("/first"), json!("/second")]);
    for (record, event) in records.iter().zip(events) {
        let location = event.facts().location.as_ref().unwrap();
        assert_eq!(location.line.unwrap().get(), record.source.as_ref().unwrap().line.unwrap());
        assert_ne!(event.message(), "The message for this event could not be prepared.");
    }
}

#[test]
fn each_heading_issue_keeps_its_classification_order_and_line() {
    let error = NormalizationError::ValidationFailed(vec![
        StructureIssue::new(StructureIssueKind::MultipleH1, "Second title".into(), 4, "multiple H1".into()),
        StructureIssue::new(StructureIssueKind::SkippedLevel, "Deep".into(), 6, "skipped level".into()),
        StructureIssue::new(StructureIssueKind::HierarchyViolation, "Shallow".into(), 8, "wrong hierarchy".into()),
        StructureIssue::new(StructureIssueKind::LevelOverflow, "Overflow".into(), 10, "past H6".into()),
    ]);
    let records = error_diagnostics(&error);
    assert_eq!(records.len(), 4);
    for (index, record) in records.iter().enumerate() {
        let event = record.user_event().unwrap();
        assert_eq!(event.facts().classification.as_str(), if index == 0 { "heading/conflict" } else { "heading/invalid-value" });
        assert_eq!(event.facts().detail()["position"], json!(4 + index * 2));
    }
}

#[test]
fn heading_overflow_retains_target_count_and_prospective_level() {
    let records = error_diagnostics(&NormalizationError::LevelOverflow {
        target: HeadingLevel::H4, affected_count: 3, deepest_title: "Deep Section".into(), would_become: 8,
    });
    assert_eq!(records.len(), 1);
    let event = records[0].user_event().unwrap();
    assert_eq!(event.facts().classification.as_str(), "heading/invalid-value");
    assert_eq!(event.facts().detail()["name"], "Deep Section");
    assert_eq!(event.facts().detail()["target"], 4);
    assert_eq!(event.facts().detail()["count"], 3);
    assert_eq!(event.facts().detail()["would_become"], 8);
}

macro_rules! list_case {
    ($name:ident, $kind:ident, $reason:ident, $code:literal) => {
        list_case!($name, $kind, Some(darkmatter::markdown::lists::ListReason::$reason),
            darkmatter::markdown::lists::ListReason::$reason.as_str(), $code);
    };
    // A failure no reason refines sends its code's own token.
    ($name:ident, $kind:ident, $reason:expr, $token:expr, $code:literal) => {
        #[test]
        fn $name() {
            use darkmatter::markdown::compose::expression::{ExpressionError, ListLoadError};
            use darkmatter::markdown::lists::{ListError, ListErrorCode};
            let directory = tempfile::tempdir().unwrap();
            let file = directory.path().join("list.yaml");
            let mut error = ListError::new(ListErrorCode::$kind, "typed list refusal")
                .with_source(&file).at("/list/0/name")
                .with_row(1).with_id("first").with_key("name");
            if let Some(reason) = $reason { error = error.with_reason(reason); }
            let error = ExpressionError::List(Box::new(ListLoadError { error, text: None }));
            let records = error_diagnostics(&error);
            assert_eq!(records.len(), 1);
            let event = records[0].user_event().unwrap();
            assert_eq!(event.facts().classification.as_str(), $code);
            assert!(darkmatter::user_events::migration::replacement(&records[0].code).unwrap().classifications.contains(&$code),
                "{} must cover {}", records[0].code, $code);
            assert_eq!(event.facts().detail()["property"], "/list/0/name");
            // Row facts reach only a code that declares them.
            let rows = ListErrorCode::$kind.detail().iter().any(|(field, _)| *field == "row");
            assert_eq!(event.facts().detail().get("row").cloned(), rows.then(|| json!(1)));
            assert_eq!(event.facts().detail().get("id").cloned(), rows.then(|| json!("first")));
            assert_eq!(event.facts().detail()["key"], "name");
            assert_eq!(event.facts().detail()["reason"], $token);
            assert_ne!(event.message(), "The message for this event could not be prepared.");
            assert_eq!(records[0].data_location.as_ref().unwrap().pointer.as_deref(), Some("/list/0/name"));
            assert_eq!(records[0].code, ListErrorCode::$kind.as_str());
            match ListErrorCode::$kind {
                ListErrorCode::Requirement => assert_eq!(event.facts().detail()["position"], "requirements"),
                ListErrorCode::State => assert_eq!(event.facts().detail()["position"], "state"),
                _ => {}
            }
        }
    };
}

list_case!(list_root_missing, InvalidRoot, Missing, "list/missing");
list_case!(list_root_unknown_key, InvalidRoot, UnknownKey, "list/unknown");
list_case!(list_root_wrong_rows_key, InvalidRoot, WrongRowsKey, "list/unknown");
list_case!(list_root_null, InvalidRoot, Null, "list/invalid-type");
list_case!(list_root_wrong_type, InvalidRoot, WrongType, "list/invalid-type");
list_case!(list_name_missing, InvalidName, Missing, "list/missing");
list_case!(list_name_blank, InvalidName, Blank, "list/empty");
list_case!(list_name_null, InvalidName, Null, "list/invalid-type");
list_case!(list_name_wrong_type, InvalidName, WrongType, "list/invalid-type");
list_case!(list_row_wrong_type, InvalidRow, WrongType, "list/invalid-type");
list_case!(list_reserved_field, ReservedField, Reserved, "list/not-allowed");
list_case!(list_template_shell, TemplateShell, None, "template_shell", "list/not-allowed");
list_case!(list_requirements, Requirement, Invalid, "list/invalid-value");
list_case!(list_state, State, Invalid, "list/invalid-value");
list_case!(list_malformed, InvalidDeclaration, Invalid, "list/malformed");
list_case!(list_cycle, Cycle, None, "cycle", "list/cycle");
list_case!(list_depth, Depth, None, "depth", "list/runaway");

#[test]
fn list_file_input_uses_the_same_typed_root_verdict() {
    let directory = tempfile::tempdir().unwrap();
    std::fs::write(directory.path().join("roster.yaml"), "kind: list\nlist: null\n").unwrap();
    let file = directory.path().join("doc.md");
    std::fs::write(&file, "{{ as_json(load_data('./roster.yaml')) }}\n").unwrap();
    let options = ComposeOptions::new_with_context(ComposeContext::capture_for_content(directory.path(), ""))
        .with_source_file(&file);
    let error = Markdown::try_from(file.as_path()).unwrap()
        .compose_with_warnings(&crate::request_support::request_at(directory.path(), options)).unwrap_err();
    let records = error_diagnostics(&error.error);
    assert_eq!(records.len(), 1);
    let event = records[0].user_event().unwrap();
    assert_eq!(event.facts().classification.as_str(), "list/invalid-type");
    assert_eq!(event.facts().detail()["reason"], "null");
    assert_eq!(event.facts().detail()["property"], "/list");
    assert!(event.facts().detail()["data_location"]["file"].as_str().unwrap().ends_with("roster.yaml"));
    assert!(records[0].event.occurrence().unwrap().evidence().data_location.as_ref().unwrap().file.ends_with("roster.yaml"));
    assert!(event.facts().location.as_ref().unwrap().file.ends_with("doc.md"));
}

macro_rules! definition_case {
    ($name:ident, $error:expr, $code:literal) => {
        #[test]
        fn $name() {
            let records = error_diagnostics(&$error);
            assert_eq!(records.len(), 1, "{records:#?}");
            let event = records[0].user_event().expect("typed definition failure has an occurrence");
            assert_eq!(event.facts().classification.as_str(), $code);
            assert!(darkmatter::user_events::migration::replacement(&records[0].code).unwrap().classifications.contains(&$code),
                "{} must cover {}", records[0].code, $code);
            assert_ne!(event.message(), "The message for this event could not be prepared.");
        }
    };
}

definition_case!(schema_grammar, simplified_schema::SchemaError::Grammar {
    property: "count".into(), message: "number(min(".into(), span: 0..11, related: vec![],
    fault: simplified_schema::GrammarRule::Unclosed.at(simplified_schema::GrammarConstruct::ConstraintList).expects(&[")"]),
}, "schema/malformed");
definition_case!(schema_missing_file, simplified_schema::SchemaError::NoMatch {
    reference: "./missing.yaml".into(), bare_name: false, site: None,
}, "schema/missing-file");
definition_case!(schema_unreadable, simplified_schema::SchemaError::Io {
    path: "schema.yaml".into(), source: std::io::Error::new(std::io::ErrorKind::PermissionDenied, "access denied"),
}, "schema/not-readable");
definition_case!(schema_conflicting_defaults, simplified_schema::SchemaError::ConflictingDefaults {
    pointer: "/properties".into(), property: "count".into(), declarations: vec!["/anyOf/0/default".into(), "/anyOf/1/default".into()],
}, "schema/conflict");
definition_case!(schema_unknown_reference, simplified_schema::SchemaError::UnresolvedReference {
    schema: "inline".into(), reference: "#/$defs/missing".into(), location: "/properties/count".into(),
}, "schema/unknown");
definition_case!(schema_reference_cycle, simplified_schema::SchemaError::ReferenceCycle {
    chain: "first.yaml -> second.yaml -> first.yaml".into(), site: None,
}, "schema/cycle");
definition_case!(schema_remote_forbidden, simplified_schema::SchemaError::RemoteUnsupported {
    reference: "https://example.com/schema.yaml".into(), site: None,
}, "schema/not-allowed");
definition_case!(schema_relative_spelling_required, simplified_schema::SchemaError::BareNameSiblingExists {
    reference: "schema.yaml".into(), suggestion: "./schema.yaml".into(), site: None,
}, "schema/malformed-path");

#[test]
fn schema_definition_aggregates_keep_each_typed_verdict_in_order() {
    let error = simplified_schema::SchemaError::Aggregate { errors: vec![
        simplified_schema::SchemaError::Grammar { property: "count".into(), message: "number(min(".into(), span: 0..11, related: vec![], fault: simplified_schema::GrammarRule::Unclosed.at(simplified_schema::GrammarConstruct::ConstraintList).expects(&[")"]) },
        simplified_schema::SchemaError::NoMatch { reference: "./missing.yaml".into(), bare_name: false, site: None },
    ] };
    let records = error_diagnostics(&error);
    assert_eq!(records.len(), 2);
    let codes: Vec<_> = records.iter().map(|record| record.user_event().unwrap().facts().classification.as_str()).collect();
    assert_eq!(codes, ["schema/malformed", "schema/missing-file"]);
    assert_eq!(records[0].user_event().unwrap().facts().detail()["property"], "count");
    assert_eq!(records[1].user_event().unwrap().facts().detail()["reference"], "./missing.yaml");
}

#[test]
fn list_occurrence_is_shared_across_repeated_report_readers() {
    use darkmatter::markdown::compose::expression::{ExpressionError, ListLoadError};
    use darkmatter::markdown::lists::{ListError, ListErrorCode, ListReason};
    let error = ExpressionError::List(Box::new(ListLoadError {
        error: ListError::new(ListErrorCode::InvalidName, "name is missing")
            .with_reason(ListReason::Missing).at("/list/0/name"),
        text: None,
    }));
    let first = error_diagnostics(&error)[0].user_event().unwrap();
    let second = error_diagnostics(&error)[0].user_event().unwrap();
    assert!(std::sync::Arc::ptr_eq(&first, &second));
}

fn slot() -> simplified_schema::simplified::Slot {
    simplified_schema::simplified::Slot { expression: "unknown()".into(), span: 0..15, expression_span: 3..12, origin: None }
}

macro_rules! slot_result_case {
    ($name:ident, $kind:expr, $code:literal) => {
        #[test]
        fn $name() {
            use simplified_schema::{SchemaError, SlotResolutionFailure};
            use simplified_schema::slots::SlotResolutionError;
            let error = SchemaError::SlotResolution(Box::new(SlotResolutionFailure::new(
                std::sync::Arc::new(SlotResolutionError::Schema(Box::new(SchemaError::SlotResult {
                    slot: Box::new(slot()), kind: $kind, property: Some("count".into()), related: vec![],
                }))), std::sync::Arc::from([]),
            )));
            let records = error_diagnostics(&error);
            assert_eq!(records.len(), 1);
            let event = records[0].user_event().unwrap();
            assert_eq!(event.facts().classification.as_str(), $code);
            assert!(darkmatter::user_events::migration::replacement(&records[0].code).unwrap().classifications.contains(&$code),
                "{} must cover {}", records[0].code, $code);
            assert_eq!(event.facts().detail()["expression"], "unknown()");
            assert_eq!(event.facts().detail()["property"], "count");
            assert_ne!(event.message(), "The message for this event could not be prepared.");
        }
    };
}

slot_result_case!(slot_empty, simplified_schema::SlotResultKind::Empty, "schema/empty");
slot_result_case!(slot_wrong_shape, simplified_schema::SlotResultKind::WrongShape { expected: "array", found: "number".into() }, "schema/invalid-type");
slot_result_case!(slot_suffix_conflict, simplified_schema::SlotResultKind::SuffixConflict("different defaults".into()), "schema/conflict");
slot_result_case!(slot_pattern, simplified_schema::SlotResultKind::PatternRejected("lookaround".into()), "schema/malformed");
slot_result_case!(slot_inadmissible, simplified_schema::SlotResultKind::Inadmissible("negative count".into()), "schema/malformed");
slot_result_case!(slot_not_a_type, simplified_schema::SlotResultKind::NotATypeDefinition(std::sync::Arc::new(simplified_schema::SchemaError::FrontmatterShape { message: "expected a type definition".into() })), "schema/malformed");
slot_result_case!(slot_nested, simplified_schema::SlotResultKind::NestedSlot, "schema/malformed");
slot_result_case!(slot_reachable, simplified_schema::SlotResultKind::ReachableSlot, "schema/malformed");
slot_result_case!(slot_local_reference, simplified_schema::SlotResultKind::LocalReference("Name@this".into()), "schema/malformed");
slot_result_case!(slot_invalid_expansion, simplified_schema::SlotResultKind::InvalidExpansion("invalid non-null".into()), "schema/malformed");

#[test]
fn slot_evaluation_keeps_the_typed_expression_failure() {
    use darkmatter::markdown::compose::expression::ExpressionError;
    use simplified_schema::{SchemaError, SlotResolutionFailure};
    use simplified_schema::slots::{SlotResolutionError, SlotFailure};
    let error = SchemaError::SlotResolution(Box::new(SlotResolutionFailure::new(
        std::sync::Arc::new(SlotResolutionError::Failed(vec![(slot(), SlotFailure::new(
            ExpressionError::UnknownFunction { name: "unknown".into() }, Some("dm.expression.unknown_function"),
        ))])), std::sync::Arc::from([]),
    )));
    let records = error_diagnostics(&error);
    assert_eq!(records.len(), 1);
    let event = records[0].user_event().unwrap();
    assert_eq!(event.facts().classification.as_str(), "expression/unknown");
    assert_eq!(event.facts().detail()["name"], "unknown");
    assert_eq!(event.facts().detail()["reason"], "unknown_function");
}

#[test]
fn list_schema_cause_and_referenced_declaration_remain_observable() {
    use darkmatter::markdown::compose::expression::{ExpressionError, ListLoadError};
    use darkmatter::markdown::lists::{ListError, ListErrorCode, ListReason};
    let directory = tempfile::tempdir().unwrap();
    let schema = directory.path().join("state.yaml");
    let list = directory.path().join("list.yaml");
    let error = ExpressionError::List(Box::new(ListLoadError {
        error: ListError::new(ListErrorCode::InvalidDeclaration, "state is malformed")
            .with_reason(ListReason::Invalid).with_source(&schema).at("/$schema/count")
            .with_reference(&list, "/$state")
            .with_cause(simplified_schema::SchemaError::Grammar {
                property: "count".into(), message: "number(min(".into(), span: 0..11, related: vec![],
    fault: simplified_schema::GrammarRule::Unclosed.at(simplified_schema::GrammarConstruct::ConstraintList).expects(&[")"]),
            }),
        text: Some("kind: list\n$state: ./state.yaml\nlist: [Ada]\n".into()),
    }));
    let records = error_diagnostics(&error);
    assert_eq!(records.len(), 1);
    let record = &records[0];
    let event = record.user_event().unwrap();
    assert_eq!(event.facts().classification.as_str(), "schema/malformed");
    assert_eq!(event.facts().detail()["property"], "/$schema/count");
    assert!(record.event.occurrence().unwrap().evidence().data_location.as_ref().unwrap().file.ends_with("state.yaml"));
    assert_eq!(record.related.len(), 1);
    assert_eq!(event.facts().related.len(), 1);
    assert!(event.facts().related[0].location.file.ends_with("list.yaml"));
    assert_eq!(record.related[0].source.file.as_ref(), Some(&list));
}

#[test]
fn bare_list_error_keeps_the_typed_verdict_for_an_alternate_host() {
    use darkmatter::markdown::lists::{ListError, ListErrorCode};
    let error = ListError::new(ListErrorCode::Depth, "too many nested lists")
        .with_limit(32).at("/list");
    let record = error_diagnostics(&error).remove(0);
    let event = record.user_event().unwrap();
    assert_eq!(event.facts().classification.as_str(), "list/runaway");
    assert_eq!(event.facts().detail()["limit"], 32);
    assert_eq!(event.facts().detail()["property"], "/list");
    assert_eq!(record.code, "dm.list.depth");
}

fn supplied_problem(adjust: impl FnOnce(ComposeOptions) -> ComposeOptions) -> darkmatter::findings::Diagnostic {
    let directory = tempfile::tempdir().unwrap();
    let file = directory.path().join("doc.md");
    std::fs::write(&file, "---\n$schema:\n  count: number\ncount: 1\n---\nbody\n").unwrap();
    let options = adjust(ComposeOptions::new_with_context(ComposeContext::capture_for_content(directory.path(), "")).with_source_file(&file));
    let error = Markdown::try_from(file.as_path()).unwrap()
        .compose_with_warnings(&crate::request_support::request_at(directory.path(), options)).unwrap_err();
    error_diagnostics(&error.error).remove(0)
}

#[test]
fn set_override_keeps_setter_provenance_without_the_displaced_value_line() {
    let record = supplied_problem(|options| options.with_set_overrides(json!({"count": []})));
    let event = record.user_event().unwrap();
    assert_eq!(event.facts().classification.as_str(), "parameters/invalid-type");
    assert_eq!(event.facts().detail()["via"], "setter");
    assert!(record.source.as_ref().unwrap().line.is_none());
    assert!(event.facts().location.as_ref().unwrap().line.is_none());
    assert!(record.event.occurrence().unwrap().evidence().excerpt.is_none());
}

#[test]
fn command_line_setter_keeps_typed_provenance() {
    use darkmatter::markdown::compose::setters::{RawSetter, SetterPlan};
    let record = supplied_problem(|options| options.with_setters(SetterPlan::new([
        RawSetter { argument: "count=bad".into(), path: simplified_schema::PropertyPath::parse("count").unwrap(), raw: "bad".into() },
    ]).unwrap()));
    let event = record.user_event().unwrap();
    assert_eq!(event.facts().classification.as_str(), "parameters/invalid-type");
    assert_eq!(event.facts().detail()["via"], "setter");
    assert_eq!(event.facts().origin, Some(darkmatter::user_events::EventOrigin::Caller));
    assert!(event.facts().location.as_ref().unwrap().line.is_none());
}

#[test]
fn with_input_keeps_its_typed_site_and_the_suppliers_authored_location() {
    use darkmatter::markdown::compose::{CallerInputRecord, CallerInputRecords, Supplier, SupplySite};
    let directory = tempfile::tempdir().unwrap();
    let parent = directory.path().join("parent.md");
    let parent_text = "with:\n  count: []\n";
    std::fs::write(&parent, parent_text).unwrap();
    let start = parent_text.find("[]").unwrap();
    let span = darkmatter::markdown::AuthoredSpan::locate(parent_text, start..start + 2).unwrap();
    let supplier = Supplier::new("the task's `with.count`").with_site(SupplySite::With).with_origin(darkmatter::user_events::EventOrigin::Author).written_at(&parent, span);
    let record = supplied_problem(|options| options
        .with_data_overrides(json!({"count": []}))
        .with_caller_input_records(CallerInputRecords::from([("count".into(), CallerInputRecord::new(
            json!([]), biscuit_file::FileResolutionContext::new(directory.path()),
        ))]))
        .with_value_suppliers([("count".into(), supplier)]));
    let event = record.user_event().unwrap();
    assert_eq!(event.facts().classification.as_str(), "parameters/invalid-type");
    assert_eq!(event.facts().detail()["via"], "with");
    let location = event.facts().location.as_ref().unwrap();
    assert_eq!(event.facts().origin, Some(darkmatter::user_events::EventOrigin::Author));
    assert!(location.file.ends_with("parent.md"));
    assert_eq!(location.line.unwrap().get(), 2);
    assert_eq!(location.column.unwrap().get(), 10);
    assert!(record.source.as_ref().unwrap().line.is_none(), "legacy location remains file-only");
}

#[test]
fn a_transcluded_child_keeps_parent_value_provenance() {
    let directory = tempfile::tempdir().unwrap();
    let parent = directory.path().join("parent.md");
    std::fs::write(directory.path().join("child.md"), "---\n$schema:\n  count: number\n---\nchild\n").unwrap();
    std::fs::write(&parent, "---\ncount: []\n---\n::file ./child.md\n").unwrap();
    let options = ComposeOptions::new_with_context(ComposeContext::capture_for_content(directory.path(), "")).with_source_file(&parent);
    let (composed, report) = Markdown::try_from(parent.as_path()).unwrap()
        .compose_with_warnings(&crate::request_support::request_at(directory.path(), options)).unwrap();
    assert_eq!(report.transclusions_skipped, 1);
    assert!(composed.content().contains("Could not transclude"));
    let record = darkmatter::markdown::compose::report_diagnostics::warning_diagnostic(&report.warnings[0]);
    let event = record.user_event().unwrap();
    assert_eq!(event.facts().classification.as_str(), "parameters/invalid-type");
    assert_eq!(event.facts().detail()["via"], "parent");
    assert!(event.facts().location.as_ref().unwrap().file.ends_with("parent.md"));
    assert_eq!(event.facts().location.as_ref().unwrap().line.unwrap().get(), 4);
    assert_eq!(record.code, "dm.transclusion.failure");
}

#[test]
fn a_list_template_without_its_typed_cause_is_an_internal_invariant_failure() {
    use darkmatter::markdown::lists::{ListError, ListErrorCode};
    let error = ListError::new(ListErrorCode::TemplateExpression, "template failed")
        .at("/template/label").with_row(2).with_key("label");
    let record = error_diagnostics(&error).remove(0);
    let event = record.user_event().unwrap();
    assert_eq!(event.facts().classification.as_str(), "internal/bug");
    assert_eq!(event.facts().detail()["property"], "/template/label");
    assert_eq!(event.facts().detail()["invariant"], "list_template_without_cause");
    assert_ne!(event.message(), "The message for this event could not be prepared.");
    assert_eq!(record.code, "dm.list.template_expression");
}

#[test]
fn a_list_template_keeps_its_typed_expression_category_and_row() {
    use darkmatter::markdown::compose::expression::ExpressionError;
    use darkmatter::markdown::lists::{ListError, ListErrorCode};
    let error = ListError::new(ListErrorCode::TemplateExpression, "unknown label function")
        .at("/template/label").with_row(2).with_key("label")
        .with_cause(ExpressionError::UnknownFunction { name: "label".into() });
    let record = error_diagnostics(&error).remove(0);
    let event = record.user_event().unwrap();
    assert_eq!(event.facts().classification.as_str(), "expression/unknown");
    assert_eq!(event.facts().detail()["name"], "label");
    assert_eq!(event.facts().detail()["property"], "/template/label");
    assert_eq!(event.facts().detail()["list"]["row"], 2);
    assert_eq!(event.facts().detail()["list"]["key"], "label");
    assert_ne!(event.message(), "The message for this event could not be prepared.");
    assert_eq!(record.code, "dm.list.template_expression");
}

macro_rules! slot_refusal_case {
    ($name:ident, $legacy:ident, $code:literal) => {
        #[test]
        fn $name() {
            use simplified_schema::{SchemaError, SlotResolutionFailure};
            use simplified_schema::slots::{SlotAdmissionError, SlotResolutionError};
            let error = SchemaError::SlotResolution(Box::new(SlotResolutionFailure::new(
                std::sync::Arc::new(SlotResolutionError::Refused(vec![(slot(), SlotAdmissionError {
                    code: Some(darkmatter::markdown::schemas::slots::codes::$legacy),
                    message: "slot refused".into(), span: None,
                })])), std::sync::Arc::from([]),
            )));
            let record = error_diagnostics(&error).remove(0);
            let event = record.user_event().unwrap();
            assert_eq!(event.facts().classification.as_str(), $code);
            assert!(darkmatter::user_events::migration::replacement(&record.code).unwrap().classifications.contains(&$code),
                "{} must cover {}", record.code, $code);
            assert_eq!(event.facts().detail()["expression"], "unknown()");
            assert_eq!(record.code, darkmatter::markdown::schemas::slots::codes::$legacy);
            assert_ne!(event.message(), "The message for this event could not be prepared.");
        }
    };
}

slot_refusal_case!(slot_syntax, SLOT_SYNTAX_CODE, "expression/malformed");
slot_refusal_case!(slot_binding, SLOT_FORBIDDEN_BINDING_CODE, "expression/not-allowed");
slot_refusal_case!(slot_function, SLOT_FORBIDDEN_FUNCTION_CODE, "expression/not-allowed");
slot_refusal_case!(slot_approval, SLOT_APPROVAL_REQUIRED_CODE, "schema/not-approved/non-interactive");
slot_refusal_case!(slot_denied, SLOT_DENIED_CODE, "schema/not-approved/rejected");
slot_refusal_case!(slot_network_denied, SLOT_NETWORK_DENIED_CODE, "schema/not-approved/rejected");
slot_refusal_case!(slot_cycle, SLOT_CYCLE_CODE, "schema/cycle");

#[test]
fn unresolved_and_canceled_slots_remain_bookkeeping() {
    let unresolved = simplified_schema::SchemaError::UnresolvedSlots(Box::new(simplified_schema::UnresolvedSlots::new(vec![slot()])));
    let records = error_diagnostics(&unresolved);
    assert_eq!(records.len(), 1);
    assert!(records[0].user_event().is_none());
    let canceled = simplified_schema::SchemaError::SlotResolution(Box::new(simplified_schema::SlotResolutionFailure::new(
        std::sync::Arc::new(simplified_schema::slots::SlotResolutionError::Canceled), std::sync::Arc::from([]),
    )));
    let records = error_diagnostics(&canceled);
    assert_eq!(records.len(), 1);
    assert!(records[0].user_event().is_none());
}

#[test]
fn an_invalid_schema_default_is_a_definition_failure_without_a_borrowed_value_line() {
    let error = compose_error("---\n$schema:\n  count: 'number(required; default(\"x\"))'\n---\nbody\n");
    let records = error_diagnostics(&error);
    assert_eq!(records.len(), 1);
    let event = records[0].user_event().unwrap();
    assert_eq!(event.facts().classification.as_str(), "schema/malformed");
    assert_eq!(event.facts().detail()["via"], "schema-default");
    assert!(event.facts().detail()["schema_path"].as_str().unwrap().contains("/default"));
    assert!(event.facts().location.as_ref().unwrap().line.is_none());
    assert!(records[0].event.occurrence().unwrap().evidence().excerpt.is_none());
    assert_ne!(event.message(), "The message for this event could not be prepared.");
}

#[test]
fn a_nested_setter_keeps_its_own_site_without_relabeling_authored_siblings() {
    use darkmatter::markdown::compose::setters::{RawSetter, SetterPlan};
    let directory = tempfile::tempdir().unwrap();
    let file = directory.path().join("doc.md");
    std::fs::write(&file, "---\n$schema:\n  server: '{ count: number, keep: number }'\nserver: { count: 1, keep: [] }\n---\nbody\n").unwrap();
    let options = ComposeOptions::new_with_context(ComposeContext::capture_for_content(directory.path(), ""))
        .with_source_file(&file)
        .with_setters(SetterPlan::new([RawSetter {
            argument: "server.count=bad".into(), path: simplified_schema::PropertyPath::parse("server.count").unwrap(), raw: "bad".into(),
        }]).unwrap());
    let error = Markdown::try_from(file.as_path()).unwrap()
        .compose_with_warnings(&crate::request_support::request_at(directory.path(), options)).unwrap_err();
    let records = error_diagnostics(&error.error);
    assert_eq!(records.len(), 2);
    let events: Vec<_> = records.iter().map(|record| record.user_event().unwrap()).collect();
    let setter = events.iter().find(|event| event.facts().detail()["property"] == "/server/count").unwrap();
    let authored = events.iter().find(|event| event.facts().detail()["property"] == "/server/keep").unwrap();
    assert_eq!(setter.facts().detail()["via"], "setter");
    assert!(setter.facts().location.as_ref().unwrap().line.is_none());
    assert_eq!(authored.facts().detail()["via"], "frontmatter");
    assert!(authored.facts().location.as_ref().unwrap().line.is_some());
}

#[test]
fn empty_failure_aggregates_keep_the_failure_visible_as_an_invariant() {
    use darkmatter::markdown::normalize::NormalizationError;
    let errors: Vec<Box<dyn std::error::Error>> = vec![
        Box::new(NormalizationError::ValidationFailed(Vec::new())),
        Box::new(simplified_schema::SchemaError::Aggregate { errors: Vec::new() }),
    ];
    for error in errors {
        let records = darkmatter::markdown::compose::report_diagnostics::error_diagnostics(error.as_ref());
        assert_eq!(records.len(), 1, "a reported failure must not vanish");
        let event = records[0].user_event().unwrap();
        assert_eq!(event.facts().classification.as_str(), "internal/bug");
        assert_eq!(event.facts().origin, Some(darkmatter::user_events::EventOrigin::Internal));
        assert!(event.facts().detail()["invariant"].as_str().unwrap().ends_with("_failure_without_problems"), "{:#?}", event.facts());
        assert!(event.message().contains("This is a defect in the tool"), "{}", event.message());
    }
}

#[test]
fn a_missing_list_state_schema_keeps_its_reference_in_the_finished_message() {
    let directory = tempfile::tempdir().unwrap();
    let file = directory.path().join("doc.md");
    std::fs::write(&file, "{{ as_json(load_data('./roster.yaml')) }}\n").unwrap();
    std::fs::write(directory.path().join("roster.yaml"), "kind: list\n$state: ./missing.yaml\nlist: [Ada]\n").unwrap();
    let options = ComposeOptions::new_with_context(ComposeContext::capture_for_content(directory.path(), "")).with_source_file(&file);
    let request = crate::request_support::request_at(directory.path(), options);
    let error = Markdown::try_from(file.as_path()).unwrap().compose_with_warnings(&request).unwrap_err();
    let records = error_diagnostics(&error.error);
    let event = records[0].user_event().unwrap();
    assert_eq!(event.facts().classification.as_str(), "schema/missing-file");
    assert_eq!(event.facts().detail()["reference"], "./missing.yaml");
    assert!(event.message().contains("./missing.yaml"), "{}", event.message());
    assert!(!directory.path().join("missing.yaml").exists());
    std::fs::write(directory.path().join("missing.yaml"), "kind: schema\n$schema:\n    name: string(required)\n").unwrap();
    let options = ComposeOptions::new_with_context(ComposeContext::capture_for_content(directory.path(), "")).with_source_file(&file);
    let request = crate::request_support::request_at(directory.path(), options);
    let composed = Markdown::try_from(file.as_path()).unwrap().compose_with_warnings(&request).unwrap();
    assert!(composed.0.content().contains("Ada"));
}

#[test]
fn aggregate_parameter_entries_keep_all_typed_problems_and_the_selected_primary() {
    use darkmatter::findings::{Diagnostic, Severity};
    use darkmatter::user_events::document_schema::{ValidationProblemSite, validation_problems};
    use simplified_schema::{ValidationProblem, ValidationProblemCode};
    let problems = [
        ValidationProblem { code: ValidationProblemCode::TypeMismatch, message: "\"bad\" is not a boolean".into(), ..simplified_schema::yaml_documents::locating_problem(&["mode".into()]) },
        ValidationProblem { code: ValidationProblemCode::ConstraintViolation, message: "[] has less than 2 items".into(), ..simplified_schema::yaml_documents::locating_problem(&["sequence".into(), "0".into(), "group".into(), "tasks".into()]) },
    ];
    let mut record = Diagnostic::projected("composition.schema_validation", Severity::Error, "outdated wrapper summary for displaced.md", None);
    record.detail = Some(json!({"problems":["/mode", "/sequence/0/group/tasks"]}));
    darkmatter::user_events::document_schema::validation_problem(&mut record, &problems[0], false);
    let original = record.event.occurrence().unwrap().clone();
    let observed = original.finished();
    validation_problems(&mut record, problems.iter().map(|problem| (problem, ValidationProblemSite::default())), false);
    let event = record.user_event().unwrap();
    assert_eq!(event.facts().classification.as_str(), "parameters/invalid-type");
    assert_eq!(event.facts().at, observed.facts().at);
    for expected in ["/mode", "/sequence/0/group/tasks", "less than 2 items"] { assert!(event.message().contains(expected), "{}", event.message()); }
    assert!(!event.message().contains("displaced.md"));
    assert!(event.facts().detail().get("context").is_none());
    let summaries = event.facts().detail()["validation_problems"].as_array().unwrap();
    assert_eq!(summaries.len(), 2);
    assert_eq!(summaries[0]["property"], "/mode");
    assert_eq!(summaries[1]["property"], "/sequence/0/group/tasks");
    assert!(original.claim_terminal_delivery());
    assert!(!record.event.occurrence().unwrap().claim_terminal_delivery());
    let mut narrowed = Diagnostic::projected("composition.schema_validation", Severity::Error, "old aggregate", None);
    validation_problems(&mut narrowed, [(&problems[1], ValidationProblemSite::default())], false);
    let event = narrowed.user_event().unwrap();
    assert_eq!(event.facts().classification.as_str(), "parameters/invalid-value");
    assert!(event.message().contains("/sequence/0/group/tasks"));
    assert!(!event.message().contains("/mode"));
    assert!(event.facts().detail().get("validation_problems").is_none());
}
