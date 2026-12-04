//! F2/L1: the public report and lifecycle boundaries consume typed execution events.

use std::sync::Arc;

use darkmatter::findings::{FindingSink, Severity, Subject};
use darkmatter::markdown::MarkdownError;
use serde_json::json;
use simplified_schema::{ValidationProblem, ValidationProblemCode};
use simplified_schema::yaml_documents::locating_problem;

use super::*;
use crate::composition::lifecycle::context::{LifecycleErrorInfo, LifecycleErrorInfoExt};
use crate::composition::report_diagnostics::{ReportContext, dropped_optional_diagnostic, failure_diagnostics};

fn assert_code(error: &CompositionError, expected: &str) {
    let record = failure_diagnostics(error, &ReportContext::default()).remove(0);
    let event = record.user_event().expect("a typed event accompanies the legacy record");
    assert_eq!(event.facts().classification.as_str(), expected, "{error:?}");
    for legacy in [error.code(), record.code.as_str()] {
        let replacement = darkmatter::user_events::migration::replacement(legacy).unwrap_or_else(|| panic!("missing crosswalk: {legacy}"));
        assert!(replacement.classifications.contains(&expected), "{legacy} does not list observed {expected}");
    }
    assert_ne!(event.message(), "The message for this event could not be prepared.");
    let info = LifecycleErrorInfo::from_composition_error(error);
    assert_eq!(info.user_event().unwrap().facts().classification.as_str(), expected);
    assert!(info.to_value()["code"].as_str().unwrap().contains('.'), "legacy handler code stays live");
    assert!(serde_json::to_value(&record).unwrap()["code"].as_str().unwrap().contains('.'));
}

#[test]
fn typed_lifecycle_and_approval_splits_keep_legacy_fields() {
    let directory = tempfile::tempdir().unwrap();
    let file = directory.path().join("prompt.md");
    for (error, expected) in [
        (CompositionError::LifecycleMultipleLifecycleActions { source_path: file.clone(), property: "start[0]".into() }, "lifecycle/conflict"),
        (CompositionError::LifecycleActionPlacement { source_path: file.clone(), property: "start[0].retry".into(), action: "retry".into(), event: "start".into() }, "lifecycle/not-allowed"),
        (CompositionError::LifecycleUnknownVerb { source_path: file.clone(), property: "start[0].seet".into(), verb: "seet".into(), rewrite: "set".into() }, "lifecycle/unknown"),
        (CompositionError::LifecycleSetNotMapping { source_path: file.clone(), property: "start[0].set".into(), path: "start[0].set".into(), actual: "number".into() }, "lifecycle/invalid-type"),
        (CompositionError::ShellApprovalUnavailable { command: "echo hello".into(), source_file: file.clone(), line: 4, property: None, failure: ShellApprovalFailure::NoHandler }, "shell/not-approved/non-interactive"),
        (CompositionError::ShellApprovalUnavailable { command: "rm -rf /".into(), source_file: file.clone(), line: 4, property: None, failure: ShellApprovalFailure::Blacklisted("destructive".into()) }, "shell/not-approved/rejected"),
        (CompositionError::ShellCommandDenied { command: "echo hello".into(), source_file: file.clone(), line: 0, property: Some("prompt".into()) }, "shell/not-approved/rejected"),
    ] { assert_code(&error, expected); }
}

#[test]
fn sequence_inputs_keep_typed_classifications() {
    let directory = tempfile::tempdir().unwrap();
    let file = directory.path().join("sequence.md");
    let site = || Box::new(SequenceSite::at(&file, "sequence[0]"));
    let error = CompositionError::SequenceStepNameMissing { index: 0, site: site() };
    assert_code(&error, "sequence/missing");
    assert_eq!(error.user_event_occurrence().unwrap().facts().detail()["key"], "name");
    assert_code(&CompositionError::SequenceStepNameWrongType { index: 0, found: "null".into(), site: site() }, "sequence/invalid-type");
    let error = CompositionError::SequenceStepNotExecutable { step: 1, name: "check".into(), path: file.clone(), site: site() };
    assert_code(&error, "sequence/missing");
    assert_eq!(error.user_event_occurrence().unwrap().facts().detail()["key"], "executable");
    assert_code(&CompositionError::SequenceDefaultValuesInvalid { key: None, problem: "expected mapping".into(), site: site() }, "sequence/invalid-type");
    assert_code(&CompositionError::SequenceDefaultValuesInvalid { key: Some("seq".into()), problem: "reserved key".into(), site: site() }, "sequence/not-allowed");
    assert_code(&CompositionError::SequenceReferenceResolution {
        field: crate::composition::ExecutableField::Sequence, reference: "".into(), resolution: None, site: site(),
        source: SequenceLoadCause::Reference(biscuit_file::FileReference::new("").unwrap_err()),
    }, "parameters/malformed-path");
}

#[test]
fn provider_selection_uses_the_typed_resolution_state() {
    let directory = tempfile::tempdir().unwrap();
    let source_path = directory.path().join("prompt.md");
    for (state, code) in [
        (crate::composition::AgentResolutionState::NoAgent, "agent/missing"),
        (crate::composition::AgentResolutionState::SingleInvalid { hint: "unknown".into() }, "agent/unknown"),
        (crate::composition::AgentResolutionState::SingleNotInstalled { provider: crate::provider::Provider::Claude }, "agent/not-installed"),
        (crate::composition::AgentResolutionState::ListMultipleInstalled { installed: vec![crate::provider::Provider::Claude, crate::provider::Provider::Codex], not_installed: vec![], invalid: vec![] }, "parameters/ambiguous"),
    ] {
        let error = CompositionError::AgentResolutionFailed { source_path: source_path.clone(), state, installed: vec![] };
        assert_code(&error, code);
        assert_eq!(error.user_event_occurrence().unwrap().facts().origin, Some(darkmatter::user_events::EventOrigin::Author));
    }
}

#[test]
fn schema_validation_and_wrappers_use_darkmatter_events() {
    let directory = tempfile::tempdir().unwrap();
    let file = directory.path().join("prompt.md");
    let error = CompositionError::SchemaValidation {
        source_path: file.clone(), message: "invalid inputs".into(), problems: vec!["/count".into(), "/name".into()], failures: vec![],
        violations: vec![
            ValidationProblem { code: ValidationProblemCode::TypeMismatch, message: "count is not numeric".into(), ..locating_problem(&["count".into()]) },
            ValidationProblem { code: ValidationProblemCode::ConstraintViolation, message: "name is too short".into(), ..locating_problem(&["name".into()]) },
        ],
    };
    let records = failure_diagnostics(&error, &ReportContext::default());
    assert_eq!(records.len(), 2);
    for (record, code, property) in [(&records[0], "parameters/invalid-type", "/count"), (&records[1], "parameters/invalid-value", "/name")] {
        let event = record.user_event().unwrap();
        assert_eq!(event.facts().classification.as_str(), code);
        assert_eq!(event.facts().detail()["property"], property);
    }
    let cause = simplified_schema::SchemaError::Convert { property: "count".into(), message: "bad declaration".into() };
    let wrapper = crate::composition::schema::schema_error_to_composition_error(&file, cause.to_string(), Some(&cause));
    assert_code(&wrapper, "schema/malformed");
    let original = match &wrapper { CompositionError::SchemaParse { diagnostics, .. } => diagnostics[0].user_event().unwrap(), _ => panic!("expected schema parse wrapper") };
    let projected = wrapper.user_event_occurrence().unwrap().finished();
    assert_eq!(original.facts().at, projected.facts().at);
    assert_eq!(original.facts().classification, projected.facts().classification);
}

#[test]
fn dropped_optional_preserves_typed_verdict_and_warning() {
    let directory = tempfile::tempdir().unwrap();
    let file = directory.path().join("prompt.md");
    for (code, reference, expected) in [
        (ValidationProblemCode::TypeMismatch, None, "parameters/invalid-type"),
        (ValidationProblemCode::ConstraintViolation, None, "parameters/invalid-value"),
        (ValidationProblemCode::InvalidFileReference, Some(simplified_schema::FileReferenceDiagnostic::NoMatch { raw: "missing.md".into(), resolved_from: Some(directory.path().into()) }), "parameters/missing-file"),
    ] {
        let dropped = DroppedOptional { property: "count".into(), source: DroppedOptionalSource::Override, stage: DroppedOptionalStage::PreValidation, reason: "validator verdict".into(), code, file_reference: reference };
        let record = dropped_optional_diagnostic(&file, &dropped, None);
        assert_eq!(record.severity, Severity::Warning);
        assert_eq!(record.code, "composition.optional_dropped");
        let event = record.user_event().unwrap();
        assert_eq!(event.facts().classification.as_str(), expected);
        assert_eq!(event.facts().detail()["consequence"], "dropped");
        assert_eq!(event.facts().detail()["via"], "caller");
        assert_eq!(serde_json::to_value(event.as_ref()).unwrap()["severity"], "warn");
    }
}

#[test]
fn check_failure_reuses_the_report_occurrence() {
    let directory = tempfile::tempdir().unwrap();
    let file = directory.path().join("sequence.md");
    let cause = CompositionError::SequenceStepNameMissing { index: 0, site: Box::new(SequenceSite::at(&file, "sequence[0]")) };
    let record = failure_diagnostics(&cause, &ReportContext::default()).remove(0);
    let original = record.user_event().unwrap();
    let mut sink = FindingSink::new();
    let subject = sink.register_subject(Subject::document("sequence.md", Some(file)));
    sink.push(subject, record);
    let error = CompositionError::CheckFailed { report: Box::new(sink.finish()), cause: Box::new(cause) };
    let info = LifecycleErrorInfo::from_composition_error(&error);
    assert!(Arc::ptr_eq(&original, &info.user_event().unwrap()));
    assert_eq!(info.to_value()["code"], "composition.failed");
}

#[test]
fn baseline_stamp_uses_typed_cause() {
    let directory = tempfile::tempdir().unwrap();
    let file = directory.path().join("prompt.md");
    assert_code(&CompositionError::InlineBaselineUnstampable { path: file.clone(), source: Box::new(MarkdownError::FileLoad(std::io::Error::new(std::io::ErrorKind::PermissionDenied, "write refused"))) }, "system/file/not-writable");
    assert_code(&CompositionError::InlineBaselineUnstampable { path: file, source: Box::new(MarkdownError::FrontmatterTextEdit { reason: "missing proven span".into() }) }, "internal/bug");
}

#[test]
fn composition_failed_wrappers_keep_their_typed_directive_and_document_causes() {
    let directory = tempfile::tempdir().unwrap();
    let file = directory.path().join("prompt.md");
    let directive = CompositionError::InlinePromptDirectiveFailed {
        source_path: file.clone(), property: "prompt".into(), message: "invalid authored directive".into(),
        remedy: "correct the directive".into(), command: None, cause: None,
    };
    assert_code(&directive, "directive/malformed");
    assert_eq!(failure_diagnostics(&directive, &ReportContext::default())[0].code, "composition.failed");
    let error = CompositionError::ComposeFailed(MarkdownError::Interpolation {
        key: None, expression: "upper(name".into(),
        source: Box::new(darkmatter::markdown::SourceRef::Effective { rendered: "upper(name".into(), origin_key: None }),
        cause: Box::new(ExpressionError::Parse("Expected ')'".into())),
    });
    assert_code(&error, "expression/malformed");
    assert_eq!(failure_diagnostics(&error, &ReportContext::default())[0].code, "dm.expression.parse_failure");
    let malformed = darkmatter::markdown::Markdown::try_from_content("---\nvalue: [\n---\nbody\n").unwrap_err();
    assert_code(&CompositionError::InlineBaselineUnstampable { path: file, source: Box::new(malformed) }, "frontmatter/malformed");
}

#[test]
fn authored_native_and_quoted_invalid_lifecycle_values_reach_the_report() {
    let directory = tempfile::tempdir().unwrap();
    let file = directory.path().join("prompt.md");
    for input in ["---\nstart:\n  - set: 42\n---\nbody\n", "---\nstart:\n  - set: '42'\n---\nbody\n"] {
        let markdown = darkmatter::markdown::Markdown::try_from_content(input).unwrap();
        let frontmatter = serde_json::Value::Object(markdown.frontmatter().as_map().iter().map(|(key, value)| (key.clone(), value.clone())).collect());
        let error = crate::composition::parse_lifecycle_config(&frontmatter, &file).unwrap_err();
        assert_code(&error, "lifecycle/invalid-type");
        let event = error.user_event_occurrence().unwrap().finished();
        assert_eq!(event.facts().detail()["context"]["property"], "start[0].set");
        assert_eq!(serde_json::to_value(event.as_ref()).unwrap()["severity"], "error");
    }
    let config = crate::composition::parse_lifecycle_config(&json!({"start": [{"set": {"count": 42}}]}), &file).unwrap();
    assert_eq!(config.stack(crate::composition::LifecycleSignal::Start).len(), 1);
    for (input, code) in [
        (json!({"start": [{"info": {"text": null}}]}), "lifecycle/invalid-type"),
        (json!({"start": [{"info": {"text": "{{ ( }}"}}]}), "expression/malformed"),
    ] {
        let error = crate::composition::parse_lifecycle_config(&input, &file).unwrap_err();
        assert_code(&error, code);
    }
}

#[test]
fn skipped_trigger_warning_keeps_its_first_typed_occurrence() {
    let directory = tempfile::tempdir().unwrap();
    let source = simplified_schema::triggers::TriggerSource::File(directory.path().join("trigger.yaml"));
    let findings = crate::composition::TriggerFindings::default();
    let finding = |message: &str| simplified_schema::triggers::InvalidTriggerFinding::new(source.clone(), simplified_schema::SchemaError::Convert {
        property: "count".into(), message: message.into(),
    });
    findings.record(&[finding("bad declaration")]);
    let first = findings.warnings();
    let record = crate::composition::report_diagnostics::trigger_warning_diagnostic(&first[0]);
    let event = record.user_event().unwrap();
    assert_eq!(event.facts().classification.as_str(), "schema/malformed");
    assert_eq!(serde_json::to_value(event.as_ref()).unwrap()["severity"], "warn");
    findings.record(&[finding("another later reason")]);
    let delivered = findings.take_undelivered();
    assert_eq!(delivered.len(), 1);
    assert_eq!(delivered[0].message, first[0].message);
    let repeated = crate::composition::report_diagnostics::trigger_warning_diagnostic(&delivered[0]).user_event().unwrap();
    assert!(Arc::ptr_eq(&event, &repeated));
    assert!(findings.take_undelivered().is_empty());
}

#[test]
fn harness_unavailable_approver_keeps_legacy_fields_and_exposes_typed_reason() {
    let unavailable = crate::harness::HarnessError::ShellApprovalUnavailable { command: "echo hello".into() };
    let declined = crate::harness::HarnessError::ShellCommandDenied { command: "echo hello".into() };
    let unavailable = LifecycleErrorInfo::from_harness_error(&unavailable);
    let declined = LifecycleErrorInfo::from_harness_error(&declined);
    assert_eq!(unavailable.variant, "ShellCommandDenied");
    assert_eq!(unavailable.to_value(), declined.to_value());
    assert_eq!(unavailable.user_event().unwrap().facts().classification.as_str(), "shell/not-approved/non-interactive");
    assert_eq!(declined.user_event().unwrap().facts().classification.as_str(), "shell/not-approved/rejected");
}

#[test]
fn skipped_duplicate_trigger_keeps_conflict_verdict_and_crosswalk_pair() {
    let directory = tempfile::tempdir().unwrap();
    let source = simplified_schema::triggers::TriggerSource::File(directory.path().join("Count.yaml"));
    let finding = simplified_schema::triggers::InvalidTriggerFinding::new(source, simplified_schema::SchemaError::TriggerCaseFoldCollision {
        root: directory.path().to_path_buf(), files: vec!["Count.yaml".into(), "count.yaml".into()],
    });
    let findings = crate::composition::TriggerFindings::default();
    findings.record(&[finding]);
    let warnings = findings.warnings();
    let record = crate::composition::report_diagnostics::trigger_warning_diagnostic(&warnings[0]);
    assert_eq!(record.code, "dm.schema.invalid_trigger");
    let event = record.user_event().unwrap();
    assert_eq!(event.facts().classification.as_str(), "schema/conflict");
    assert_eq!(serde_json::to_value(event.as_ref()).unwrap()["severity"], "warn");
    assert!(darkmatter::user_events::migration::replacement(&record.code).unwrap().classifications.contains(&"schema/conflict"));
    let delivered = findings.take_undelivered();
    let repeated = crate::composition::report_diagnostics::trigger_warning_diagnostic(&delivered[0]).user_event().unwrap();
    assert!(Arc::ptr_eq(&event, &repeated));
}
