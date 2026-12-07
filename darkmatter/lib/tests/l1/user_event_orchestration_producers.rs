//! F2/L1: the real Darkmatter producers of `lifecycle/*` (other than `lifecycle/not-allowed*`) and `loop/*` send a typed
//! `reason` token and only the facts their producer index claims, and the
//! shipped templates render them without the fallback message.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use darkmatter::findings::{Diagnostic, Severity};
use darkmatter::lifecycle::error::{LifecycleError, LifecycleExprError};
use darkmatter::lifecycle::executor::LifecycleRunFailure;
use darkmatter::lifecycle::{LifecycleErrorInfo, LifecycleEvaluationReason, md_host};
use darkmatter::markdown::compose::report_diagnostics::error_diagnostics;
use darkmatter::user_events::catalog::EventOccurrence;
use darkmatter::user_events::producer_contracts::check_occurrence;
use darkmatter::user_events::{UserEvent, execution};
use serde_json::{Value, json};

const FALLBACK: &str = "The message for this event could not be prepared.";

/// The finished event, proven to come from the selected template.
fn rendered(occurrence: &EventOccurrence) -> Arc<UserEvent> {
    let event = occurrence.finished();
    assert_ne!(event.title(), event.facts().classification.as_str(), "the title fell back to the bare code");
    assert_ne!(event.message(), FALLBACK, "{:#?}", event.facts());
    event
}

/// `occurrence`, checked against `producer`'s claim, with its code and
/// token; the rendered message never quotes `native`.
fn proven(producer: &str, occurrence: &EventOccurrence, code: &str, reason: &str, native: &str) -> (Vec<String>, Arc<UserEvent>) {
    assert_eq!(occurrence.facts().classification.as_str(), code, "{native}");
    let detail = occurrence.facts().detail();
    assert_eq!(detail["reason"], reason, "{native}: {detail:#?}");
    let paths = check_occurrence(producer, occurrence).unwrap_or_else(|mismatch| panic!("{native}: {mismatch}"));
    let event = rendered(occurrence);
    assert!(native.is_empty() || !event.message().contains(native), "the native message is quoted: {}", event.message());
    (paths, event)
}

/// Project `error` through the lifecycle grammar producer.
fn grammar(error: &LifecycleError) -> EventOccurrence {
    let mut record = Diagnostic::projected("dm.lifecycle.failure", Severity::Error, error.to_string(), None);
    execution::lifecycle_error(&mut record, error);
    record.event.occurrence().cloned().unwrap_or_else(|| panic!("{error} has no occurrence"))
}

fn parse_failure(input: Value) -> (EventOccurrence, String) {
    let error = md_host::parse_lifecycle(&input, Path::new("doc.md"), None).unwrap_err();
    let records = error_diagnostics(&error);
    let occurrence = records[0].event.occurrence().cloned().unwrap_or_else(|| panic!("{input}: {error} has no occurrence"));
    (occurrence, error.to_string())
}

#[test]
fn the_lifecycle_parser_sends_a_token_for_each_grammar_verdict() {
    let cases = [
        (json!({"composed": [{"stop": true, "error": "no"}]}), "lifecycle/conflict", "multiple_flow_controls"),
        (json!({"composed": {"stack": []}}), "lifecycle/removed", "removed_grammar"),
        (json!({"composed": ["info(\"hi\")"]}), "lifecycle/removed", "short_form_removed"),
        (json!({"composed": [{"set": 3}]}), "lifecycle/invalid-type", "set_not_mapping"),
    ];
    for (input, code, reason) in cases {
        let (occurrence, native) = parse_failure(input.clone());
        let (paths, _) = proven("darkmatter.lifecycle_grammar", &occurrence, code, reason, &native);
        assert!(paths.iter().any(|path| path == "property"), "{input}: {paths:?}");
        assert_eq!(occurrence.facts().location.as_ref().unwrap().file, "doc.md", "{input}");
    }
}

#[test]
fn every_lifecycle_grammar_variant_supplies_only_its_claimed_facts() {
    let doc = PathBuf::from("doc.md");
    let cases = [
        (LifecycleError::LifecycleInvalid { property: "success".into(), message: "unknown field `speek`".into(), source_file: doc.clone(),
            unknown_field: Some("speek".into()), expected_fields: vec!["say".into(), "info".into()] }, "lifecycle/unknown", "unknown_field"),
        (LifecycleError::LifecycleInvalid { property: "loop".into(), message: "`loop` must be an object, got string".into(),
            source_file: doc.clone(), unknown_field: None, expected_fields: Vec::new() }, "lifecycle/invalid-value", "invalid_property"),
        (LifecycleError::LifecycleSayConflict("success[0]".into()), "lifecycle/conflict", "say_conflict"),
        (LifecycleError::LifecycleUnknownEffect("success[0].effect".into(), "boing".into()), "lifecycle/unknown", "unknown_effect"),
        (LifecycleError::LifecycleUnknownVerb { source_path: doc.clone(), property: "start[0].seet".into(), verb: "seet".into(),
            rewrite: "; did you mean `set`?".into() }, "lifecycle/unknown", "unknown_verb"),
        (LifecycleError::RemovedGrammar { source_path: doc.clone(), path: "start.stack".into(), removed: "stack".into(),
            replacement: "write the event as an ordered list of actions".into() }, "lifecycle/removed", "removed_grammar"),
        (LifecycleError::LifecycleStackInvalidShape { source_path: doc.clone(), property: "start[0].then".into(),
            message: "an empty explicit branch".into() }, "lifecycle/invalid-type", "stack_invalid_shape"),
        (LifecycleError::LifecycleActionInvalidShortForm { source_path: doc.clone(), property: "start[0]".into(), raw: String::new(),
            message: "action cannot be empty".into() }, "lifecycle/invalid-value", "empty_action"),
        (LifecycleError::LifecycleActionInvalidLongForm { source_path: doc.clone(), property: "start[0].shell".into(),
            action: "shell".into(), message: "unknown parameter `cmd`".into(), source: None }, "lifecycle/invalid-type", "action_invalid_long_form"),
        (LifecycleError::LifecycleObjectDataThroughInterpolationPositional { source_path: doc.clone(), property: "start[0].info".into(),
            verb: "info".into() }, "lifecycle/invalid-type", "object_data_positional"),
        (LifecycleError::LifecycleObjectDataThroughInterpolationParameter { source_path: doc.clone(), property: "start[0].notify".into(),
            verb: "notify".into(), param: "text".into() }, "lifecycle/invalid-type", "object_data_parameter"),
        (LifecycleError::LifecycleSetPositionalRemoved { source_path: doc.clone(), property: "start[0]".into(), path: "set".into() },
            "lifecycle/removed", "set_positional_removed"),
        (LifecycleError::LifecycleSetNotMapping { source_path: doc.clone(), property: "start[0]".into(), path: "set".into(),
            actual: "number".into() }, "lifecycle/invalid-type", "set_not_mapping"),
        (LifecycleError::LifecycleSetInvalidKey { source_path: doc.clone(), property: "start[0]".into(), path: "set".into(),
            key: String::new(), message: "destination keys must not be empty".into() }, "lifecycle/invalid-value", "set_empty_key"),
        (LifecycleError::LifecycleSetInvalidKey { source_path: doc.clone(), property: "start[0]".into(), path: "set".into(),
            key: "{{ name }}".into(), message: "destination keys must be literal".into() }, "lifecycle/invalid-value", "set_dynamic_key"),
        (LifecycleError::LifecycleWithNotMapping { source_path: doc.clone(), property: "failure[0].retry".into(), path: "with".into(),
            actual: "string".into() }, "lifecycle/invalid-type", "with_not_mapping"),
        (LifecycleError::LifecycleWithWholeMapping { source_path: doc.clone(), property: "failure[0].retry".into(), path: "with".into(),
            raw: "{{ payload }}".into() }, "lifecycle/invalid-value", "with_whole_mapping"),
        (LifecycleError::LifecycleWithDynamicKey { source_path: doc.clone(), property: "failure[0].retry".into(), path: "with".into(),
            key: "{{ name }}".into() }, "lifecycle/invalid-value", "with_dynamic_key"),
        (LifecycleError::LifecycleShortFormRemoved { source_path: doc.clone(), property: "start[0]".into(), raw: "info(\"hi\")".into(),
            rewrite: "- info: \"hi\"".into() }, "lifecycle/removed", "short_form_removed"),
        (LifecycleError::LifecycleRenamedEvent { source_path: doc.clone(), authored: "composed".into(), replacement: "start".into() },
            "lifecycle/removed", "renamed_event"),
        (LifecycleError::LifecycleMultipleLifecycleActions { source_path: doc.clone(), property: "start[0]".into() },
            "lifecycle/conflict", "multiple_flow_controls"),
    ];
    for (error, code, reason) in cases {
        let occurrence = grammar(&error);
        proven("darkmatter.lifecycle_grammar", &occurrence, code, reason, &error.to_string());
    }
}

#[test]
fn grammar_facts_name_the_authored_operands() {
    let doc = PathBuf::from("doc.md");
    let detail = |error: LifecycleError| grammar(&error).facts().detail().clone();

    let unknown = detail(LifecycleError::LifecycleUnknownVerb { source_path: doc.clone(), property: "start[0].seet".into(),
        verb: "seet".into(), rewrite: String::new() });
    assert_eq!((unknown["action"].as_str(), unknown["suggestion"].as_str()), (Some("seet"), Some("set")));

    let field = detail(LifecycleError::LifecycleInvalid { property: "success".into(), message: String::new(), source_file: doc.clone(),
        unknown_field: Some("speek".into()), expected_fields: vec!["say".into()] });
    assert_eq!((field["name"].clone(), field["expected"].clone()), (json!("speek"), json!(["say"])));

    let set = detail(LifecycleError::LifecycleSetNotMapping { source_path: doc.clone(), property: "start[0]".into(), path: "set".into(),
        actual: "number".into() });
    assert_eq!((set["property"].as_str(), set["actual_type"].as_str()), (Some("start[0].set"), Some("number")));

    let renamed = grammar(&LifecycleError::LifecycleRenamedEvent { source_path: doc.clone(), authored: "composed".into(),
        replacement: "start".into() });
    let event = rendered(&renamed);
    assert_eq!(event.title(), "Removed Lifecycle Syntax: composed");
    assert!(event.message().contains("`start:`"), "{}", event.message());

    let object = rendered(&grammar(&LifecycleError::LifecycleObjectDataThroughInterpolationPositional { source_path: doc,
        property: "start[0].info".into(), verb: "info".into() }));
    assert!(object.message().contains("`{{ … }}`"), "the escape stays literal: {}", object.message());
}

#[test]
fn a_prose_expression_failure_quotes_only_its_own_words() {
    let error = LifecycleExprError::prose("`retry` count must be a whole number");
    let mut records = [Diagnostic::projected("dm.lifecycle.failure", Severity::Error, error.to_string(), None)];
    execution::attach_error(&error, &mut records);
    let occurrence = records[0].event.occurrence().cloned().expect("a prose failure is classified");
    let (paths, event) = proven("darkmatter.lifecycle_expression", &occurrence, "lifecycle/invalid-value", "lifecycle_expression", "");
    assert!(paths.iter().any(|path| path == "description"), "{paths:?}");
    assert!(event.message().contains("count must be a whole number"), "{}", event.message());
}

fn run_failure(failure: &LifecycleRunFailure) -> EventOccurrence {
    let mut info = LifecycleErrorInfo::from_action_failure_with(&md_host::MdDiagnostics, "action", "native text");
    execution::attach_run_failure(failure, &mut info);
    info.event.occurrence().cloned().expect("a run failure is classified")
}

#[test]
fn runtime_failures_supply_only_their_claimed_facts() {
    let doc = PathBuf::from("doc.md");
    let cases = [
        (LifecycleRunFailure::UnknownEffect { event: "success".into(), name: "boing".into() }, "lifecycle/unknown", "unknown_effect"),
        (LifecycleRunFailure::EvaluationFailed { source_path: doc.clone(), event: "start".into(), surface: "when".into(),
            message: "the guard could not be read".into(), property: Some("start[0].when".into()),
            reason: LifecycleEvaluationReason::Expression, cause: None }, "lifecycle/invalid-value", "evaluation_failed"),
        (LifecycleRunFailure::WithEvaluationFailed { source_path: doc.clone(), property: "failure[0].retry".into(), path: "with.a".into(),
            target: "next.md".into(), message: "the value could not be read".into(), cause: None }, "lifecycle/invalid-value", "with_evaluation_failed"),
        (LifecycleRunFailure::PrepFailed { source_path: doc.clone(), property: "start[0].prep".into(), target: "setup.md".into(),
            message: "the target reported a failure".into(), snapshot: None, event: Default::default() }, "lifecycle/failed", "prep_failed"),
    ];
    for (failure, code, reason) in cases {
        let occurrence = run_failure(&failure);
        proven("darkmatter.lifecycle_run_failure", &occurrence, code, reason, "native text");
    }
}

#[test]
fn a_failed_edit_names_its_target_and_keeps_the_typed_cause() {
    let failure = LifecycleRunFailure::EditFailed {
        source_path: PathBuf::from("doc.md"), property: "start[0].edit".into(), target: PathBuf::from("notes/target.md"),
        error: Box::new(darkmatter::editor::EditError::Io {
            operation: "create", path: PathBuf::from("notes/target.md"),
            source: std::io::Error::new(std::io::ErrorKind::PermissionDenied, "denied"),
        }),
    };
    let occurrence = run_failure(&failure);
    let (_, event) = proven("darkmatter.lifecycle_run_failure", &occurrence, "lifecycle/failed", "edit_failed", "native text");
    let detail = occurrence.facts().detail();
    assert_eq!((detail["target"].as_str(), detail["property"].as_str()), (Some("notes/target.md"), Some("start[0].edit")));
    assert!(detail.get("description").is_none(), "the cause carries the failure: {detail:#?}");
    let cause = event.cause.as_ref().expect("the edit's typed failure is the immediate cause");
    assert_eq!(cause.facts().classification.as_str(), "system/file/not-writable");
    assert_eq!(cause.facts().detail()["reason"], "edit_io");
    assert!(event.message().contains("The file could not be written. The operating system reported: "), "{}", event.message());
    assert_eq!(event.message().matches("denied").count(), 1, "the cause is quoted once: {}", event.message());
}

#[test]
fn action_failures_and_authored_errors_keep_their_own_words_apart() {
    let failure = LifecycleErrorInfo::from_action_failure_with(&md_host::MdDiagnostics, "write", "the report could not be written");
    let occurrence = failure.event.occurrence().cloned().unwrap();
    proven("darkmatter.lifecycle_action_failure", &occurrence, "lifecycle/failed", "action_failed", "");
    assert_eq!(occurrence.facts().detail()["action"], "write");

    let authored = LifecycleErrorInfo::from_explicit_error_with(&md_host::MdDiagnostics, Some("composed"), Some("the release notes are missing"), || "unused".into());
    assert_eq!(authored.msg, "the release notes are missing");
    let occurrence = authored.event.occurrence().cloned().unwrap();
    let (_, event) = proven("darkmatter.lifecycle_action_failure", &occurrence, "lifecycle/failed", "authored_error", "");
    assert_eq!(occurrence.facts().detail()["authored_message"], "the release notes are missing");
    assert_eq!(occurrence.facts().detail()["event"], "composed");
    assert!(event.message().contains("the release notes are missing"), "{}", event.message());
    assert!(event.message().contains("The document's composed event raised an `error`"), "{}", event.message());

    let reasonless = LifecycleErrorInfo::from_explicit_error_with(&md_host::MdDiagnostics, None, None, || "lifecycle initialize error".into());
    assert_eq!(reasonless.msg, "lifecycle initialize error", "the host's wording stays the legacy message");
    let occurrence = reasonless.event.occurrence().cloned().unwrap();
    let (_, event) = proven("darkmatter.lifecycle_action_failure", &occurrence, "lifecycle/failed", "authored_error", "lifecycle initialize error");
    assert!(occurrence.facts().detail().get("authored_message").is_none(), "a reasonless error authored no text");
    assert!(occurrence.facts().detail().get("event").is_none(), "no single event owns the stack");
    assert_eq!(event.title(), "Lifecycle Error Raised");
}
