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
    assert_eq!(info.to_value()["code"], expected);
    assert_eq!(serde_json::to_value(&record).unwrap()["code"], expected);
}

#[test]
fn inline_agent_frontmatter_reports_known_line_without_requiring_property() {
    let directory = tempfile::tempdir().unwrap();
    let file = directory.path().join("prompt.md");
    for property in [None, Some("meta.title")] {
        let error = CompositionError::InlineAgentFrontmatterRejected {
            path: file.clone(),
            rejection: Box::new(crate::composition::closure::AgentFrontmatterRejection {
                line: Some(4),
                property: property.map(str::to_owned),
                reason: "duplicate key".into(),
                fault: crate::composition::AgentFrontmatterFault::DuplicateKey("title".into()),
                agent_edit: true,
            }),
        };
        let record = failure_diagnostics(&error, &ReportContext::default()).remove(0);
        let event = record.user_event().unwrap();
        let report = serde_json::to_value(&record).unwrap();
        assert_eq!(report["code"], "output/invalid-value");
        assert_eq!(report["location"], json!({"file": biscuit_file::to_forward_slash_string(&file), "line": 4}));
        assert_eq!(report["origin"], "provider");
        assert_eq!((report["detail"]["reason"].as_str(), report["detail"]["cause"].as_str()), (Some("agent_frontmatter_rejected"), Some("duplicate_key")));
        assert_eq!(report["detail"].get("property").and_then(serde_json::Value::as_str), property);
        assert_eq!(report["detail"].get("property").is_some(), property.is_some());
        assert!(event.message().contains("The key `title` appears more than once"), "{}", event.message());
        assert!(event.message().contains("The agent wrote the line at fault during this run."), "{}", event.message());
        assert!(!event.message().contains("duplicate key"), "the native reason is not quoted: {}", event.message());
        let lifecycle = LifecycleErrorInfo::from_composition_error(&error).to_value();
        assert_eq!(lifecycle["detail"], report["detail"]);
        assert_eq!(lifecycle["location"], report["location"]);
    }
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
        (CompositionError::ShellApprovalUnavailable { command: "echo hello".into(), source_file: file.clone(), line: 4, property: None, failure: ShellApprovalFailure::NoHandler, authored: None }, "shell/not-approved/non-interactive"),
        (CompositionError::ShellApprovalUnavailable { command: "rm -rf /".into(), source_file: file.clone(), line: 4, property: None, failure: ShellApprovalFailure::Blacklisted("destructive".into()), authored: None }, "shell/not-approved/rejected"),
        (CompositionError::ShellCommandDenied { command: "echo hello".into(), source_file: file.clone(), line: 0, property: Some("prompt".into()), authored: None }, "shell/not-approved/rejected"),
    ] { assert_code(&error, expected); }
}

#[test]
fn sequence_inputs_keep_typed_classifications() {
    let directory = tempfile::tempdir().unwrap();
    let file = directory.path().join("sequence.md");
    let site = || Box::new(SequenceSite::at(&file, "sequence[0]"));
    let error = CompositionError::SequenceStepNameMissing { index: 0, site: site() };
    assert_code(&error, "sequence/missing");
    assert_eq!(error.user_event_occurrence().unwrap().facts().detail()["reason"], "step_name_missing");
    assert_code(&CompositionError::SequenceStepNameWrongType { index: 0, found: "null".into(), site: site() }, "sequence/invalid-type");
    let error = CompositionError::SequenceStepNotExecutable { step: 1, name: "check".into(), path: file.clone(), site: site() };
    assert_code(&error, "sequence/missing");
    assert_eq!(error.user_event_occurrence().unwrap().facts().detail()["reason"], "step_not_executable");
    assert_code(&CompositionError::SequenceDefaultValuesInvalid { key: None, problem: "expected mapping".into(), site: site() }, "sequence/invalid-type");
    assert_code(&CompositionError::SequenceDefaultValuesInvalid { key: Some("seq".into()), problem: "reserved key".into(), site: site() }, "sequence/not-allowed");
    assert_code(&CompositionError::SequenceReferenceResolution {
        field: crate::composition::ExecutableField::Sequence, reference: "".into(), resolution: None, site: site(),
        source: SequenceLoadCause::Reference(biscuit_file::FileReference::new("").unwrap_err()),
    }, "parameters/malformed-path");
}

#[test]
fn reference_refusal_keeps_the_ordered_probe_in_reports_and_handlers() {
    let directory = tempfile::tempdir().unwrap();
    let context = biscuit_file::FileResolutionContext::new(directory.path());
    let reference = biscuit_file::FileReference::new("./missing.md").unwrap();
    let resolved = reference.resolve_detailed(&context);
    let error = CompositionError::from_detailed_no_match(&resolved, &context).capture_user_event();
    let record = failure_diagnostics(&error, &ReportContext::default()).remove(0);
    let public = serde_json::to_value(record.user_event().unwrap()).unwrap();
    let path = biscuit_file::to_forward_slash_string(&directory.path().join("./missing.md"));
    assert_eq!(public["code"], "parameters/missing-file");
    assert_eq!(public["detail"]["reference"], "./missing.md");
    assert_eq!(public["detail"]["resolution"]["kind"], "explicit_relative");
    assert_eq!(public["detail"]["resolution"]["candidates"], json!([
        {"path": path, "provenance":"source", "disposition":"missing"},
    ]));
    assert_eq!(public, LifecycleErrorInfo::from_composition_error(&error).to_value());
    assert!(public["detail"].get("context").is_none());
    assert_ne!(public["message"], "The message for this event could not be prepared.");
}

#[test]
fn a_wrapped_harness_reference_preserves_the_failure_and_authoring_site() {
    use crate::composition::error::FileReferenceContext;
    let directory = tempfile::tempdir().unwrap();
    let document = directory.path().join("doc.md");
    let resolution_context = biscuit_file::FileResolutionContext::new(directory.path());
    let authored = "./missing.md";
    let source = crate::harness::resolve::resolve_harness_path(authored, &document, &resolution_context).unwrap_err();
    let error = CompositionError::InvalidFileReference {
        context: Box::new(FileReferenceContext {
            source_path: document.clone(), event: Some("initialize".into()),
            property: "initialize[0].proxy".into(), reference: authored.into(), hint: "Create the target first".into(),
        }),
        source,
    }.capture_user_event();
    let record = failure_diagnostics(&error, &ReportContext::default()).remove(0);
    let public = serde_json::to_value(record.user_event().unwrap()).unwrap();
    assert_eq!(public["code"], "sequence/missing-file");
    assert_eq!(public["detail"]["failure"], "no_match");
    assert_eq!(public["detail"]["reference"], authored);
    assert_eq!(public["detail"]["event"], "initialize");
    assert_eq!(public["detail"]["property"], "initialize[0].proxy");
    assert_eq!(public["location"]["file"], biscuit_file::to_forward_slash_string(&document));
    let target = biscuit_file::to_forward_slash_string(&directory.path().join(authored));
    assert_eq!(public["detail"]["resolution"]["resolved"], target);
    assert_eq!(public["detail"]["resolution"]["candidates"], json!([
        {"path": target, "provenance": "source", "disposition": "missing"},
    ]));
    assert_eq!(public, LifecycleErrorInfo::from_composition_error(&error).to_value());
    assert!(public["detail"].get("context").is_none());
    assert_ne!(public["message"], "The message for this event could not be prepared.");
}

#[test]
fn a_wrapped_nonlocal_reference_preserves_the_pre_probe_failure() {
    use crate::composition::error::FileReferenceContext;
    let directory = tempfile::tempdir().unwrap();
    let document = directory.path().join("doc.md");
    let resolution_context = biscuit_file::FileResolutionContext::new(directory.path());
    let authored = "https://example.invalid/target.md";
    let source = crate::harness::resolve::resolve_harness_path(authored, &document, &resolution_context).unwrap_err();
    let error = CompositionError::InvalidFileReference {
        context: Box::new(FileReferenceContext {
            source_path: document, event: None, property: "$schema".into(),
            reference: authored.into(), hint: "Use a local path".into(),
        }),
        source,
    }.capture_user_event();
    let public = LifecycleErrorInfo::from_composition_error(&error).to_value();
    assert_eq!(public["code"], "schema/malformed-path");
    assert_eq!(public["detail"]["reason"], "unsupported_remote");
    assert_eq!(public["detail"]["reference"], authored);
    assert_eq!(public["detail"]["property"], "$schema");
    assert!(public["detail"].get("event").is_none());
    assert_eq!(public["detail"]["resolution"]["kind"], "url");
    assert_eq!(public["detail"]["resolution"]["effective_kind"], "url");
    assert_eq!(public["detail"]["resolution"]["candidates"], json!([]));
    assert!(public["detail"]["resolution"].get("resolved").is_none());
    assert_ne!(public["message"], "The message for this event could not be prepared.");
}

#[test]
fn a_forwarded_argument_reports_its_redacted_spelling_and_mismatch_kind() {
    use crate::composition::ownership::{ArgumentsAfterFile, CallerArgument, OwnershipCandidate, SchemaParameters, check_launch_tail, own_arguments};
    use crate::provider::Provider;
    let secret = "sk-proj-ownershipsecret0123456789";
    let arguments = ArgumentsAfterFile::new(vec![CallerArgument::Token("-c".into()), CallerArgument::Token(format!("token={secret}"))], None);
    let owned = own_arguments(&arguments, &SchemaParameters::NoSchema, &[
        OwnershipCandidate { provider: Provider::Claude, command_path: vec![] },
        OwnershipCandidate { provider: Provider::Codex, command_path: vec!["exec".into()] },
    ]).unwrap();
    let mismatch = check_launch_tail(&owned.tail, Provider::Claude, &[]).unwrap_err();
    let error = CompositionError::ProviderTailMismatch(mismatch).capture_user_event();
    let record = failure_diagnostics(&error, &ReportContext::default()).remove(0);
    let public = serde_json::to_value(record.user_event().unwrap()).unwrap();
    assert_eq!(public["code"], "agent/unsupported");
    assert_eq!(public["detail"]["argument"], "-c token=****");
    assert_eq!(public["detail"]["failure"], "extra_value");
    assert_eq!(public["detail"]["option"], "-c");
    assert_eq!(public["detail"]["provider"], "claude");
    assert!(public["message"].as_str().unwrap().contains("`-c token=****`"), "{public:#}");
    assert!(!public.to_string().contains(secret));
    assert!(record.display.notes.iter().all(|note| !note.contains(secret)));
    assert_eq!(public, LifecycleErrorInfo::from_composition_error(&error).to_value());
    assert!(public["detail"].get("context").is_none());
    assert_ne!(public["message"], "The message for this event could not be prepared.");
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
    let cause = simplified_schema::SchemaError::Convert { property: "count".into(), message: "bad declaration".into(), cause: None };
    let wrapper = crate::composition::schema::schema_error_to_composition_error(&file, cause.to_string(), Some(&cause));
    assert_code(&wrapper, "schema/malformed");
    let original = match &wrapper { CompositionError::SchemaParse { diagnostics, .. } => diagnostics[0].user_event().unwrap(), _ => panic!("expected schema parse wrapper") };
    let projected = wrapper.user_event_occurrence().unwrap().finished();
    assert_eq!(original.facts().at, projected.facts().at);
    assert_eq!(original.facts().classification, projected.facts().classification);
}

#[test]
fn a_schema_grammar_failure_sends_its_fault_and_never_the_native_message() {
    let directory = tempfile::tempdir().unwrap();
    let file = directory.path().join("prompt.md");
    let declaration: serde_yaml_ng::Value = serde_yaml_ng::from_str("name: string(min(").unwrap();
    let cause = simplified_schema::parse_schema_declaration(&declaration).expect_err("an unclosed constraint");
    let fault = cause.grammar_fault().expect("a grammar verdict").rule.token();
    let wrapper = crate::composition::schema::schema_error_to_composition_error(&file, cause.to_string(), Some(&cause));
    let CompositionError::SchemaParse { message, .. } = &wrapper else { panic!("a schema parse wrapper: {wrapper:?}") };
    let occurrence = wrapper.user_event_occurrence().unwrap();
    assert_eq!(occurrence.facts().classification.as_str(), "schema/malformed");
    let detail = occurrence.facts().detail();
    assert_eq!((&detail["reason"], &detail["grammar"]), (&"grammar".into(), &fault.into()), "{detail}");
    assert!(detail.as_object().unwrap().values().all(|value| value.as_str() != Some(message.as_str())), "{detail}");
}

#[test]
fn schema_aggregate_events_share_the_selected_report_occurrence_with_lifecycle() {
    use crate::composition::ResolvedCompositionSource;
    use darkmatter::markdown::Markdown;
    use simplified_schema::{JsonPointer, ValidationEvidence};

    let directory = tempfile::tempdir().unwrap();
    let file = directory.path().join("prompt.md");
    let text = "---\ncount:\n  bad: 3\ncount.bad: abc\nlimit: 0\n---\nPrompt.\n";
    let source = ResolvedCompositionSource {
        original_ref: "prompt.md".into(),
        resolved_path: file.clone(),
        original_text: text.into(),
        markdown: Markdown::from(text),
    };
    let make_error = |minimum| {
        CompositionError::SchemaValidation {
            source_path: file.clone(),
            message: "invalid inputs".into(),
            problems: vec!["/count.bad".into(), "/limit".into()],
            violations: vec![
                ValidationProblem {
                    code: ValidationProblemCode::TypeMismatch,
                    message: "expected a number".into(),
                    schema_path: Some(JsonPointer::parse("/properties/count.bad/type")),
                    ..locating_problem(&["count.bad".into()])
                },
                ValidationProblem {
                    code: ValidationProblemCode::ConstraintViolation,
                    message: format!("minimum is {minimum}"),
                    schema_path: Some(JsonPointer::parse("/properties/limit/minimum")),
                    evidence: Some(ValidationEvidence::MinimumNumber(json!(minimum))),
                    ..locating_problem(&["limit".into()])
                },
            ],
            failures: Vec::new(),
        }.enrich_frontmatter(&source, false)
    };

    let error = make_error(1);
    let direct = LifecycleErrorInfo::from_composition_error(&error).user_event().unwrap();
    assert_eq!(direct.facts().detail()["validation_problems"][1]["location"]["line"], 5);
    let mut aggregate = darkmatter::findings::Diagnostic::projected(error.code(), Severity::Error, "invalid inputs", None);
    error.attach_user_event(&mut aggregate);
    let detail = aggregate.user_event().unwrap().facts().detail().clone();
    assert!(detail.get("context").is_none());
    assert_eq!(detail["validation_problems"][1]["minimum"], 1);
    assert_eq!(detail["validation_problems"][1]["location"]["line"], 5);

    let expected = error.capture_user_event();
    let records = failure_diagnostics(&expected, &ReportContext::default());
    assert_eq!(records.len(), 2);
    let first = records[0].user_event().unwrap();
    let problems = first.facts().detail()["validation_problems"].as_array().unwrap();
    assert_eq!(problems.len(), 2);
    assert_eq!(problems[0]["code"], "parameters/invalid-type");
    assert_eq!(problems[0]["property"], "/count.bad");
    assert_eq!(problems[0]["location"]["line"], 4);
    assert_eq!(problems[1]["code"], "parameters/invalid-value");
    assert_eq!(problems[1]["property"], "/limit");
    assert_eq!(problems[1]["schema_path"], "/properties/limit/minimum");
    assert_eq!(problems[1]["minimum"], 1);
    assert_eq!(problems[1]["location"]["line"], 5);
    let second = records[1].user_event().unwrap();
    assert_eq!(second.facts().classification.as_str(), "parameters/invalid-value");
    assert_eq!(second.facts().detail()["property"], "/limit");
    assert!(second.facts().detail().get("validation_problems").is_none());
    assert!(Arc::ptr_eq(&LifecycleErrorInfo::from_composition_error(&expected).user_event().unwrap(), &first));

    let mut sink = FindingSink::new();
    let different_subject = sink.register_subject(Subject::document("another prompt occurrence", None));
    let subject = sink.register_subject(Subject::document("prompt.md", None));
    let decoy = failure_diagnostics(&make_error(2), &ReportContext::default()).remove(0);
    sink.push(different_subject, decoy);
    let selected = failure_diagnostics(&make_error(1), &ReportContext::default()).remove(0);
    let selected_event = selected.user_event().unwrap();
    assert_eq!(selected_event.facts().detail()["validation_problems"][1]["minimum"], 1);
    sink.push(subject, selected);
    let checked = CompositionError::check_failed(expected, sink.finish());
    assert!(Arc::ptr_eq(&LifecycleErrorInfo::from_composition_error(&checked).user_event().unwrap(), &selected_event));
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
        let dropped = DroppedOptional { property: "count".into(), source: DroppedOptionalSource::Override, stage: DroppedOptionalStage::PreValidation, reason: "validator verdict".into(), pointer: None, offending_properties: Vec::new(), suggestion: None, replacement: None, code, keyword: None, file_reference: reference };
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
    assert_eq!(info.to_value()["code"], "sequence/missing");
}

#[test]
fn baseline_stamp_uses_typed_cause() {
    let directory = tempfile::tempdir().unwrap();
    let file = directory.path().join("prompt.md");
    assert_code(&CompositionError::InlineBaselineUnstampable { path: file.clone(), source: Box::new(MarkdownError::FileLoad(std::io::Error::new(std::io::ErrorKind::PermissionDenied, "write refused"))) }, "system/file/not-writable");
    let error = CompositionError::InlineBaselineUnstampable { path: file.clone(), source: Box::new(MarkdownError::FrontmatterTextEdit { reason: "missing proven span".into(), refusal: None }) };
    assert_code(&error, "frontmatter/malformed");
    assert_eq!(error.code(), "composition.failed");
    let entry = serde_json::to_value(error.user_event_occurrence().unwrap().finished().as_ref()).unwrap();
    assert_eq!(entry["location"]["file"], biscuit_file::to_forward_slash_string(&file));
    assert!(entry["location"].get("line").is_none(), "{entry}");
    assert_eq!(entry["origin"], "author");
}

#[test]
fn composition_failed_wrappers_keep_their_typed_directive_and_document_causes() {
    let directory = tempfile::tempdir().unwrap();
    let file = directory.path().join("prompt.md");
    let directive = CompositionError::InlinePromptDirectiveFailed {
        source_path: file.clone(), property: "prompt".into(), message: "invalid authored directive".into(),
        remedy: "correct the directive".into(), command: None, cause: None, facts: None,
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
        assert_eq!(event.facts().detail()["property"], "start[0].set");
        assert!(event.facts().detail().get("context").is_none());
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
        cause: None,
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
    assert_eq!(unavailable.snapshot, declined.snapshot, "the persisted snapshot contract stays unchanged");
    assert_eq!(unavailable.to_value()["code"], "shell/not-approved/non-interactive");
    assert_eq!(declined.to_value()["code"], "shell/not-approved/rejected");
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

#[test]
fn captured_failure_reuses_one_occurrence_in_reports_and_lifecycle() {
    let error = CompositionError::SchemaLoad {
        diagnostics: Vec::new(), source_path: "prompt.md".into(), message: "missing schema".into(),
    }.capture_user_event();
    let first = failure_diagnostics(&error, &ReportContext::default());
    let info = LifecycleErrorInfo::from_composition_error(&error);
    let second = failure_diagnostics(&error, &ReportContext::default());
    let occurrence = first[0].user_event().unwrap();
    assert!(std::sync::Arc::ptr_eq(&occurrence, &info.user_event().unwrap()));
    assert!(std::sync::Arc::ptr_eq(&occurrence, &second[0].user_event().unwrap()));
    let erased = LifecycleErrorInfo::from_error_or_action("prepare", &error);
    assert!(std::sync::Arc::ptr_eq(&occurrence, &erased.user_event().unwrap()));
    assert_eq!(serde_json::to_value(&first[0]).unwrap(), info.to_value());
    assert_eq!(serde_json::to_value(&second[0]).unwrap(), info.to_value());
    assert_eq!(info.snapshot.as_ref().unwrap().code, "composition.schema_load");
    assert!(matches!(error.presented(), CompositionError::SchemaLoad { .. }));
}

#[test]
fn a_collected_report_does_not_replace_its_stopping_cause_with_the_first_error() {
    let earlier = CompositionError::PromptPropertyWrongType("number".into());
    let mut sink = FindingSink::new();
    let subject = sink.register_subject(Subject::document("prompt.md", None));
    for record in failure_diagnostics(&earlier, &ReportContext::default()) { sink.push(subject, record); }
    let cause = CompositionError::SchemaLoad { diagnostics: Vec::new(), source_path: "prompt.md".into(), message: "missing schema".into() };
    let error = CompositionError::check_failed(cause, sink.finish());
    let value = LifecycleErrorInfo::from_composition_error(&error).to_value();
    assert_eq!(value["code"], "schema/missing-file");
    assert_eq!(error.check_report().unwrap().diagnostics()[0].user_event().unwrap().facts().classification.as_str(), "parameters/invalid-type");
}

/// F2/L1: authored action failure returns retain the event already seen by handlers.
#[test]
fn an_authored_action_failure_keeps_the_handler_event_in_its_returned_error() {
    let mut original = LifecycleErrorInfo::from_action_failure("error", "deterministic gate did not reach a clean outcome");
    let original_cause = LifecycleErrorInfo::from_action_failure("error", "underlying typed action failed");
    let occurrence = original.event.occurrence().unwrap().clone();
    let mut evidence = occurrence.evidence().clone();
    evidence.notes.push("captured action evidence".to_string());
    original.event = occurrence.with_evidence(evidence).with_cause(original_cause.event.occurrence().unwrap().clone()).into();
    let error = CompositionError::from_lifecycle_error(crate::composition::LifecycleSignal::Start, &original);
    let reported = failure_diagnostics(&error, &ReportContext::default()).remove(0);
    let returned = LifecycleErrorInfo::from_composition_error(&error);
    let first = original.user_event().unwrap();
    assert!(Arc::ptr_eq(&first, &returned.user_event().unwrap()));
    assert!(Arc::ptr_eq(&first, &reported.user_event().unwrap()));
    assert_eq!(first.facts().classification.as_str(), "lifecycle/failed");
    assert_eq!(serde_json::to_value(&reported).unwrap(), original.to_value());
    assert_eq!(returned.to_value(), original.to_value());
    assert_eq!(error.to_string(), original.msg);
    let occurrence = reported.event.occurrence().unwrap();
    assert!(occurrence.evidence().notes.iter().any(|note| note == "lifecycle start failed"));
    assert!(occurrence.evidence().notes.iter().any(|note| note == "captured action evidence"));
    assert!(returned.event.occurrence().unwrap().evidence().notes.iter().any(|note| note == "lifecycle start failed"));
    assert!(!original.event.occurrence().unwrap().evidence().notes.iter().any(|note| note == "lifecycle start failed"));
    assert_eq!(returned.to_value()["cause"]["message"], original_cause.to_value()["message"]);
    assert!(original.event.occurrence().unwrap().claim_terminal_delivery());
    assert!(!occurrence.claim_terminal_delivery());
}

#[test]
fn prep_keeps_the_childs_proven_setting_origin_in_report_and_lifecycle() {
    let dir = tempfile::tempdir().unwrap();
    let child_path = dir.path().join("child.md");
    let parent_path = dir.path().join("parent.md");
    std::fs::write(&child_path, "---\nagent: opencode\n---\nChild.\n").unwrap();
    std::fs::write(&parent_path, "---\ninitialize:\n  - prep: ./child.md\n---\nParent.\n").unwrap();
    let child = CompositionError::ModelRequired {
        provider: "OpenCode".into(), env_vars: vec!["OPENCODE_MODEL".into()],
        provider_origin: crate::composition::SettingOrigin::document_key(&child_path, "agent").map(Box::new),
    };
    let original = child.user_event_occurrence().unwrap();
    let original_value = serde_json::to_value(original.finished().as_ref()).unwrap();
    assert_eq!(original_value["related"].as_array().unwrap().len(), 1);
    let parent = CompositionError::LifecyclePrepFailed {
        source_path: parent_path, property: "initialize[0].prep".into(), target: "./child.md".into(),
        message: child.to_string(), exit_code: None, snapshot: None, event: original.into(),
    };
    let record = failure_diagnostics(&parent, &ReportContext::default()).remove(0);
    let report = serde_json::to_value(&record).unwrap();
    let lifecycle = LifecycleErrorInfo::from_composition_error(&parent).to_value();
    for value in [report, lifecycle] {
        assert_eq!(value["code"], "agent/missing");
        assert_eq!(value["at"], original_value["at"]);
        assert_eq!(value["related"], original_value["related"], "{value:#}");
        assert_eq!(value["related"][0]["file"], biscuit_file::to_forward_slash_string(&child_path));
        assert_eq!(value["related"][0]["line"], 2);
        assert!(value["trail"].as_array().unwrap().iter().any(|frame| frame["property"] == "initialize[0].prep"));
    }
}

#[test]
fn task_prep_and_loop_wrappers_keep_live_verdict_time_and_cause() {
    use crate::diagnostics::{DiagnosticSnapshot, DiagnosticSnapshotExt, user_events::from_runtime_kind};

    let at = chrono::DateTime::parse_from_rfc3339("2026-01-01T12:34:56Z").unwrap().to_utc();
    let from_kind = |kind| from_runtime_kind(kind, json!({"reason":"observed failure"}), at).unwrap();
    let original = from_kind("step_timeout").with_cause(from_kind("agent_failure"));
    let original = serde_json::to_value(original.finished().as_ref()).unwrap();
    let snapshot = || DiagnosticSnapshot::from_code("cap.billing", "saved account verdict".into()).map(Box::new);
    let event = || from_kind("step_timeout").with_cause(from_kind("agent_failure")).into();
    let path = std::path::PathBuf::from("child.md");
    let wrappers = [
        CompositionError::SequenceTaskPromptLaunch {
            event: event(), snapshot: snapshot(), task: "review".into(), path: path.clone(), message: "launch failed".into(),
            site: Box::new(crate::composition::SequenceSite::unlocated()),
        },
        CompositionError::LifecyclePrepFailed {
            event: event(), snapshot: snapshot(), source_path: path.clone(), property: "initialize[0].prep".into(),
            target: "./child.md".into(), message: "prep failed".into(), exit_code: None,
        },
        CompositionError::LoopIterationFailed {
            event: event(), snapshot: snapshot(), iteration: 1, prompt_path: path, exit_code: 1,
            exit_reason: Some("timeout".into()), reason: "loop failed".into(),
        },
    ];
    for wrapper in wrappers {
        let reported = failure_diagnostics(&wrapper, &ReportContext::default());
        let values = [serde_json::to_value(&reported[0]).unwrap(), LifecycleErrorInfo::from_composition_error(&wrapper).to_value()];
        for value in values {
            assert_eq!(value["code"], "session/timed-out/silence", "{wrapper:?}");
            assert_eq!(value["at"], original["at"], "{wrapper:?}");
            assert_eq!(value["cause"], original["cause"], "{wrapper:?}");
        }
    }
}

#[test]
fn a_loop_without_an_occurrence_uses_its_runtime_verdict_before_a_saved_snapshot() {
    use crate::diagnostics::{DiagnosticSnapshot, DiagnosticSnapshotExt};

    let wrapper = CompositionError::LoopIterationFailed {
        event: Default::default(),
        snapshot: DiagnosticSnapshot::from_code("cap.billing", "saved account verdict".into()).map(Box::new),
        iteration: 1, prompt_path: "child.md".into(), exit_code: 1,
        exit_reason: Some("step_silence".into()), reason: "the child was silent".into(),
    };
    let first = wrapper.user_event_occurrence().unwrap();
    let subsequent = wrapper.user_event_occurrence().unwrap();
    assert_eq!(first.facts().classification.as_str(), "session/timed-out/silence");
    assert_eq!(first.facts().at, subsequent.facts().at);
    assert!(first.claim_terminal_delivery());
    assert!(!subsequent.claim_terminal_delivery());
}

mod lifecycle_refusals {
    use std::path::Path;

    use darkmatter::user_events::catalog::EventOccurrence;
    use darkmatter::user_events::producer_contracts::check_occurrence;
    use serde_json::{Value, json};

    use super::*;
    use crate::composition::runtime_state::RuntimeMutationError;
    use crate::composition::{SessionCompatibilityKey, parse_lifecycle_config};

    const FALLBACK: &str = "The message for this event could not be prepared.";

    /// The occurrence both the report and a lifecycle handler receive, proven
    /// to satisfy the producer index and to render from its template.
    fn delivered(error: &CompositionError, code: &str) -> EventOccurrence {
        let record = failure_diagnostics(error, &ReportContext::default()).remove(0);
        let occurrence = record.event.occurrence().cloned().expect("a classified refusal");
        assert_eq!(occurrence.facts().classification.as_str(), code, "{error:?}");
        check_occurrence("claudine.composition_error", &occurrence).unwrap_or_else(|mismatch| panic!("{error:?}: {mismatch}"));
        let event = occurrence.finished();
        assert_ne!(event.title(), code, "the title fell back to the bare code");
        assert_ne!(event.message(), FALLBACK, "{:#?}", event.facts());
        assert!(!event.message().contains(&error.to_string()), "the native message is not quoted: {}", event.message());
        let report = serde_json::to_value(&record).unwrap();
        assert_eq!(report["app"], "claudine");
        let handler = LifecycleErrorInfo::from_composition_error(error).to_value();
        assert_eq!(handler["app"], "claudine");
        assert_eq!(handler["code"], code);
        assert_eq!(handler["detail"], report["detail"]);
        occurrence
    }

    fn parsed(frontmatter: Value) -> CompositionError {
        parse_lifecycle_config(&frontmatter, Path::new("prompt.md")).expect_err("the lifecycle refuses the action")
    }

    #[test]
    fn an_initialize_shell_selects_the_shell_child() {
        let error = parsed(json!({"initialize": [{"shell": "echo hi"}]}));
        let occurrence = delivered(&error, "lifecycle/not-allowed/shell");
        assert_eq!(occurrence.facts().detail(), &json!({
            "reason": "initialize_shell", "property": "initialize[0].shell", "action": "shell",
            "event": "initialize", "certain": true,
        }));
        assert_eq!(occurrence.facts().location.as_ref().unwrap().file, "prompt.md");
        assert!(occurrence.finished().message().contains("Initialization is shell-free"));
    }

    #[test]
    fn other_placements_stay_on_the_raisable_parent() {
        let error = parsed(json!({"start": [{"when": "fm.x", "then": [{"info": "a"}], "else": ["skip"]}]}));
        let occurrence = delivered(&error, "lifecycle/not-allowed");
        let detail = occurrence.facts().detail();
        assert_eq!((detail["reason"].as_str(), detail["action"].as_str(), detail["event"].as_str()),
            (Some("action_placement"), Some("skip"), Some("start")));
        for absent in ["file", "target", "command", "hint", "notes"] {
            assert!(detail.get(absent).is_none(), "{absent}: {detail:?}");
        }
    }

    #[test]
    fn every_parent_refusal_carries_its_typed_token() {
        let file = std::path::PathBuf::from("prompt.md");
        let cases = [
            (CompositionError::LifecycleActionOrder { source_path: file.clone(), property: "success[0].stop".into() }, "action_order"),
            (CompositionError::LifecycleWithUnsupported { source_path: file.clone(), property: "failure[0].resume".into(), verb: "resume".into() }, "with_unsupported"),
            (CompositionError::LifecycleExpressionFunctionKeyValueUnsupported { source_path: file.clone(), property: "start[0].and".into(), verb: "and".into() }, "function_key_values_unsupported"),
            (CompositionError::LifecycleResumeWithoutSession { source_path: file.clone() }, "no_live_session"),
            (CompositionError::LifecycleSetupPhaseRecoveryUnsupported { source_path: file.clone(), event: "blocked".into(), action: "retry".into() }, "setup_recovery_unsupported"),
            (CompositionError::LifecycleDeferNotImplemented { source_path: file.clone() }, "defer_unsupported"),
            (CompositionError::LifecycleBreakWithoutLoop { source_path: file.clone(), property: "start[0].break".into() }, "break_outside_loop"),
            (CompositionError::LifecyclePrepUnavailable { source_path: file.clone(), property: "start[0].prep".into() }, "prep_unavailable"),
            (CompositionError::LifecycleProxyWithoutOwningCoordinator { source_path: file.clone(), property: "failure[0].proxy".into(), target: "next.md".into(), command: "claudine claude".into() }, "proxy_without_coordinator"),
            (CompositionError::WhenMisplaced { source_path: file.clone(), property: "when".into(), hint: "guard a task instead".into() }, "misplaced_when"),
            (CompositionError::LoopActionWriteRefused { source_path: file.clone(), property: "loop.action".into(), iteration: 2, source: Box::new(RuntimeMutationError::ReservedKey { key: "seq".into() }) }, "loop_write_refused"),
        ];
        for (error, reason) in cases {
            let occurrence = delivered(&error, "lifecycle/not-allowed");
            assert_eq!(occurrence.facts().detail()["reason"], reason);
            assert_eq!(occurrence.facts().location.as_ref().map(|location| location.file.as_str()), Some("prompt.md"), "{reason}");
            let message = occurrence.finished().message().to_string();
            assert!(!message.contains("``"), "{reason} renders every fact it reads: {message}");
        }
    }

    #[test]
    fn a_resume_refusal_lists_the_compared_changes_and_withholds_unsafe_values() {
        let opened = SessionCompatibilityKey {
            provider: "claude".into(), model: Some("claude-sonnet".into()), binary: "/usr/bin/claude".into(),
            system_prompt: "append:SENTINEL-PROMPT-CONTENT".into(), overlay: "env=API_KEY=sk-SENTINEL".into(),
            ..Default::default()
        };
        let refreshed = SessionCompatibilityKey {
            model: Some("claude-opus".into()), system_prompt: "append:OTHER".into(), overlay: "none".into(),
            ..opened.clone()
        };
        let error = CompositionError::LifecycleResumeIncompatible {
            source_path: "prompt.md".into(),
            changed: opened.incompatibilities(&refreshed),
        };
        let occurrence = delivered(&error, "lifecycle/not-allowed/resume");
        assert_eq!(occurrence.facts().detail()["reason"], "resume_incompatible");
        assert_eq!(occurrence.facts().detail()["changed"], json!([
            {"property": "model", "before": "claude-sonnet", "after": "claude-opus"},
            {"property": "system_prompt"},
            {"property": "overlay"},
        ]));
        let published = serde_json::to_string(&LifecycleErrorInfo::from_composition_error(&error).to_value()).unwrap();
        for secret in ["SENTINEL-PROMPT-CONTENT", "sk-SENTINEL", "API_KEY"] {
            assert!(!published.contains(secret), "{secret} leaked: {published}");
        }
        let message = occurrence.finished().message().to_string();
        assert!(message.contains("`claude-sonnet` became `claude-opus`"), "{message}");
        assert!(message.contains("the system prompt") && message.contains("the provider overlay"), "{message}");
        assert!(message.contains("`retry`"), "{message}");
    }

    #[test]
    fn an_unsupported_resume_setting_names_the_provider_and_settings_and_no_value() {
        let error = CompositionError::LifecycleResumeSettingUnsupported {
            source_path: "prompt.md".into(),
            provider: "opencode".into(),
            settings: vec!["system_prompt".into()],
        };
        let occurrence = delivered(&error, "lifecycle/not-allowed/resume-setting");
        assert_eq!(occurrence.facts().detail(), &json!({
            "reason": "resume_setting_unsupported", "action": "resume", "provider": "opencode", "settings": ["system_prompt"],
            "certain": true,
        }));
        assert_eq!(occurrence.facts().location.as_ref().map(|location| location.file.as_str()), Some("prompt.md"));
        let event = occurrence.finished();
        assert_eq!(event.title(), "Resume Refused for an Unsupported Launch Setting");
        let message = event.message().to_string();
        assert!(message.contains("opencode cannot keep these launch settings") && message.contains("- the system prompt"), "{message}");
        assert!(message.contains("Use `retry` instead of `resume`"), "{message}");
        // The refusal is its own leaf: a handler for the compatibility refusal
        // does not match it, while a subtype guard for the family does.
        use darkmatter::user_events::inspection::matches_selection;
        let value = LifecycleErrorInfo::from_composition_error(&error).to_value();
        assert_eq!(value["code"], "lifecycle/not-allowed/resume-setting");
        assert!(!matches_selection("lifecycle/not-allowed/resume-setting", "code", "lifecycle/not-allowed/resume"));
        assert!(matches_selection("lifecycle/not-allowed/resume-setting", "subtype", "not-allowed"));
        assert!(matches_selection("lifecycle/not-allowed/resume-setting", "kind", "resume-setting"));
    }

    #[test]
    fn a_prepared_delay_refusal_is_the_duration_child_of_invalid_value() {
        let error = parse_lifecycle_config(
            &json!({"failure": [{"resume": {"message": "continue", "delay": "2 mins"}}]}),
            std::path::Path::new("prompt.md"),
        )
        .unwrap_err();
        let occurrence = delivered(&error, "lifecycle/invalid-value/duration");
        assert_eq!(occurrence.facts().detail(), &json!({
            "reason": "malformed", "property": "failure[0].resume.delay", "event": "failure",
            "duration_fault": "unknown_unit", "unit": "mins", "certain": true,
        }));
        assert_eq!(occurrence.facts().location.as_ref().map(|location| location.file.as_str()), Some("prompt.md"));
        let message = occurrence.finished().message().to_string();
        assert!(message.contains("Its unit (mins) is not seconds, minutes, or hours."), "{message}");
        assert!(message.contains("`failure` event"), "{message}");
        assert!(darkmatter::user_events::inspection::matches_selection("lifecycle/invalid-value/duration", "subtype", "invalid-value"));
        assert!(darkmatter::user_events::inspection::matches_selection("lifecycle/invalid-value/duration", "kind", "duration"));
    }
}

mod parameter_facts_proofs {
    use std::path::PathBuf;

    use darkmatter::user_events::catalog::EventOccurrence;
    use darkmatter::user_events::producer_contracts::check_occurrence;

    use super::*;
    use crate::composition::MissingProperty;
    use crate::provider::Provider;

    const FALLBACK: &str = "The message for this event could not be prepared.";

    /// The occurrence the report and a lifecycle handler both receive, proven
    /// against the producer index and rendered from its template.
    fn delivered(error: &CompositionError, reason: &str) -> EventOccurrence {
        let record = failure_diagnostics(error, &ReportContext::default()).remove(0);
        let occurrence = record.event.occurrence().cloned().expect("a classified parameter failure");
        let code = occurrence.facts().classification.as_str();
        assert!(code.starts_with("parameters/"), "{error:?}: {code}");
        assert_eq!(occurrence.facts().detail()["reason"], reason, "{error:?}: {:#}", occurrence.facts().detail());
        check_occurrence("claudine.parameter_facts", &occurrence).unwrap_or_else(|mismatch| panic!("{error:?}: {mismatch}"));
        let event = occurrence.finished();
        assert_ne!(event.title(), code, "the title fell back to the bare code");
        assert_ne!(event.message(), FALLBACK, "{:#?}", event.facts());
        assert!(!event.message().contains(&error.to_string()), "the native message is not quoted: {}", event.message());
        assert_eq!(LifecycleErrorInfo::from_composition_error(error).to_value()["detail"], serde_json::to_value(&record).unwrap()["detail"]);
        occurrence
    }

    #[test]
    fn frontmatter_hints_of_the_wrong_type_name_the_hint_and_its_type() {
        let cases = [
            (CompositionError::PromptPropertyWrongType("number".into()), "prompt_wrong_type", "prompt"),
            (CompositionError::AgentHintWrongType("number".into()), "agent_hint_wrong_type", "agent"),
            (CompositionError::ModelHintWrongType("boolean".into()), "model_hint_wrong_type", "model"),
            (CompositionError::InteractiveHintWrongType("string".into()), "interactive_hint_wrong_type", "interactive"),
            (CompositionError::YoloHintWrongType("string".into()), "yolo_hint_wrong_type", "yolo"),
        ];
        for (error, reason, property) in cases {
            let occurrence = delivered(&error, reason);
            assert_eq!(occurrence.facts().classification.as_str(), "parameters/invalid-type");
            assert_eq!(occurrence.facts().detail()["property"], property);
            assert!(occurrence.finished().message().contains(property), "{}", occurrence.finished().message());
        }
    }

    #[test]
    fn value_and_reference_failures_send_their_operands() {
        let cases = [
            (CompositionError::InvalidIncrementType { iteration: 1, action_index: 1, total_actions: 1, property: "count".into(), found: "string".into(), value_excerpt: "\"three\"".into() }, "increment_type"),
            (CompositionError::UnsupportedInteractiveSchema { source_path: PathBuf::from("prompt.md"), property: "shape".into(), shape: "object".into() }, "unsupported_interactive_schema"),
            (CompositionError::AutocompleteOverCap { query: "src".into(), cap: 50 }, "autocomplete_over_cap"),
            (CompositionError::AutocompleteNoMatches { query: "nothing".into() }, "autocomplete_no_matches"),
            (CompositionError::FileNotFound("./absent.md".into()), "file_not_found"),
            (CompositionError::PromptPropertyMissing, "prompt_missing"),
            (CompositionError::PreFlightStateBuildFailed { source: darkmatter::markdown::compose::context::merge::CtxMergeError::InvalidUserCtx { kind: "number".into() } }, "invalid_user_ctx"),
        ];
        for (error, reason) in cases { delivered(&error, reason); }
    }

    /// The resolver class is typed detail: the entry-point parity matrix
    /// reads it from `detail.failure`, never from the message.
    #[test]
    fn an_unresolvable_prompt_argument_sends_its_resolver_class() {
        let error = CompositionError::InvalidReference {
            reference: "../outside.md".into(),
            source: biscuit_file::FileReferenceError::RelativeTreeEscape {
                base_dir: PathBuf::from("/repo"), candidate: PathBuf::from("/outside.md"), reference: "../outside.md".into(),
            },
        };
        let occurrence = delivered(&error, "invalid_reference");
        assert_eq!(occurrence.facts().detail()["failure"], "invalid-reference");
        assert!(occurrence.finished().message().contains("it is not a valid file reference"), "{}", occurrence.finished().message());
    }

    #[test]
    fn a_missing_input_names_the_first_property_its_type_and_description() {
        let error = CompositionError::MissingProperties {
            source_path: PathBuf::from("prompt.md"),
            missing: vec![MissingProperty { name: "topic".into(), type_label: Some("string".into()), description: Some("what to write about".into()), interactive_shape: None }],
            frontmatter_description: None,
            pointer_paths: Vec::new(),
        };
        let occurrence = delivered(&error, "missing_input");
        assert_eq!(occurrence.facts().classification.as_str(), "parameters/missing");
        assert_eq!(occurrence.facts().detail()["description"], "what to write about");
        assert!(occurrence.finished().message().contains("topic"));
    }

    #[test]
    fn an_ambiguous_agent_hint_lists_the_matching_providers() {
        let error = CompositionError::AgentHintAmbiguous { hint: "c".into(), matches: "claude, codex".into(), providers: vec![Provider::Claude, Provider::Codex] };
        let occurrence = delivered(&error, "agent_hint_ambiguous");
        assert_eq!(occurrence.facts().classification.as_str(), "parameters/ambiguous");
        assert_eq!(occurrence.facts().detail()["suggestions"], json!(["claude", "codex"]));
    }

    /// Wave 6: the removed `pre_checks` key is told apart by its property,
    /// and the template, not the producer, words the replacement.
    #[test]
    fn a_removed_pre_checks_key_is_named_by_its_property() {
        let error = CompositionError::RemovedValidationKey {
            source_path: PathBuf::from("prompt.md"), key: "pre_checks".into(), replacement: "use a `start` lifecycle event".into(),
        };
        let occurrence = delivered(&error, "removed_validation_key");
        assert_eq!(occurrence.facts().classification.as_str(), "parameters/removed");
        assert_eq!(occurrence.facts().detail(), &json!({"reason": "removed_validation_key", "property": "pre_checks", "certain": true}));
        let message = occurrence.finished().message().to_string();
        assert!(message.contains("pre_checks") && message.contains("start"), "{message}");
    }
}

mod document_facts_proofs {
    use std::path::Path;

    use darkmatter::user_events::catalog::EventOccurrence;
    use darkmatter::user_events::producer_contracts::check_occurrence;

    use super::*;
    use crate::composition::sequence::data::load_document_from_text;

    const FALLBACK: &str = "The message for this event could not be prepared.";

    /// The occurrence the report and a lifecycle handler both receive, proven
    /// against the producer index and rendered from its template.
    fn delivered(error: &CompositionError, code: &str, reason: &str) -> EventOccurrence {
        let record = failure_diagnostics(error, &ReportContext::default()).remove(0);
        let occurrence = record.event.occurrence().cloned().expect("a classified document failure");
        assert_eq!(occurrence.facts().classification.as_str(), code, "{error:?}");
        assert_eq!(occurrence.facts().detail()["reason"], reason, "{error:?}: {:#}", occurrence.facts().detail());
        check_occurrence("claudine.document_facts", &occurrence).unwrap_or_else(|mismatch| panic!("{error:?}: {mismatch}"));
        let event = occurrence.finished();
        assert_ne!(event.title(), code, "the title fell back to the bare code");
        assert_ne!(event.message(), FALLBACK, "{:#?}", event.facts());
        assert!(!event.message().contains(&error.to_string()), "the native message is not quoted: {}", event.message());
        assert_eq!(LifecycleErrorInfo::from_composition_error(error).to_value()["detail"], serde_json::to_value(&record).unwrap()["detail"]);
        occurrence
    }

    #[test]
    fn a_sequence_source_parse_failure_names_its_syntax_and_quotes_the_parser() {
        let error = load_document_from_text(Path::new("steps.yaml"), "steps: [\n").expect_err("unterminated flow sequence");
        let occurrence = delivered(&error, "frontmatter/malformed", "source_yaml_syntax");
        let quoted = occurrence.facts().detail()["parser_message"].as_str().unwrap().to_string();
        assert!(!quoted.is_empty() && !quoted.contains("steps.yaml"), "the parser's own words: {quoted}");
        assert!(occurrence.finished().message().contains(&quoted), "{}", occurrence.finished().message());
    }

    #[test]
    fn a_repeated_json_key_names_the_key_and_its_object() {
        let error = load_document_from_text(Path::new("steps.json"), r#"{"name": "a", "name": "b"}"#).expect_err("repeated key");
        let occurrence = delivered(&error, "frontmatter/malformed", "duplicate_key");
        assert_eq!(occurrence.facts().detail()["key"], "name");
        assert!(occurrence.facts().detail().get("property").is_none(), "the top-level object has no path");
        assert!(occurrence.finished().message().contains("`name`"), "{}", occurrence.finished().message());
    }

    #[test]
    fn a_nonlocal_schema_reference_sends_its_typed_failure_and_probe() {
        use crate::composition::error::FileReferenceContext;
        let directory = tempfile::tempdir().unwrap();
        let document = directory.path().join("doc.md");
        let context = biscuit_file::FileResolutionContext::new(directory.path());
        let authored = "https://example.invalid/shape.yaml";
        let source = crate::harness::resolve::resolve_harness_path(authored, &document, &context).unwrap_err();
        let error = CompositionError::InvalidFileReference {
            context: Box::new(FileReferenceContext {
                source_path: document, event: None, property: "$schema".into(),
                reference: authored.into(), hint: "Use a local path".into(),
            }),
            source,
        };
        let occurrence = delivered(&error, "schema/malformed-path", "unsupported_remote");
        assert_eq!(occurrence.facts().detail()["reference"], authored);
        assert!(occurrence.facts().detail().get("hint").is_none(), "advice is the template's: {:#}", occurrence.facts().detail());
    }

    #[test]
    fn schema_wrappers_without_an_inner_event_name_their_variant() {
        let file = std::path::PathBuf::from("prompt.md");
        let load = CompositionError::SchemaLoad { source_path: file.clone(), message: "missing schema".into(), diagnostics: Vec::new() };
        delivered(&load, "schema/missing-file", "schema_load");
        let parse = CompositionError::SchemaParse {
            source_path: file, property: Some("count".into()), message: "bad declaration".into(), span: None, diagnostics: Vec::new(),
        };
        let occurrence = delivered(&parse, "schema/malformed", "schema_parse");
        assert_eq!(occurrence.facts().detail()["property"], "count");
    }
}

mod report_diagnostics_proofs {
    use darkmatter::user_events::producer_contracts::check_occurrence;

    use super::*;
    use crate::composition::report_diagnostics::{missing_input_hint, missing_property_diagnostic};
    use crate::composition::{DroppedOptional, DroppedOptionalSource, DroppedOptionalStage, MissingProperty};

    const FALLBACK: &str = "The message for this event could not be prepared.";

    fn proven(record: &darkmatter::findings::Diagnostic, code: &str, reason: &str) -> serde_json::Value {
        let occurrence = record.event.occurrence().cloned().expect("a classified report record");
        assert_eq!(occurrence.facts().classification.as_str(), code);
        assert_eq!(occurrence.facts().detail()["reason"], reason, "{:#}", occurrence.facts().detail());
        check_occurrence("claudine.report_diagnostics", &occurrence).unwrap_or_else(|mismatch| panic!("{code}: {mismatch}"));
        let event = occurrence.finished();
        assert_ne!(event.title(), code, "the title fell back to the bare code");
        assert_ne!(event.message(), FALLBACK, "{:#?}", event.facts());
        occurrence.facts().detail().clone()
    }

    #[test]
    fn a_missing_input_sends_its_token_type_and_description() {
        let property = MissingProperty { name: "topic".into(), type_label: Some("string".into()), description: Some("what to write about".into()), interactive_shape: None };
        let record = missing_property_diagnostic(&property, Severity::Error, std::path::Path::new("prompt.md"), missing_input_hint("topic"));
        let detail = proven(&record, "parameters/missing", "missing_input");
        assert_eq!((detail["property"].as_str(), detail["description"].as_str()), (Some("topic"), Some("what to write about")));
    }

    /// Wave 6: the inline-compose mismatch keeps the validator's own sentence
    /// as a named quotation, and the template, not the producer, words the drop.
    /// Every code sends where the refusal lies inside the discarded value.
    #[test]
    fn a_dropped_optional_sends_the_problem_token_and_quotes_only_the_validator() {
        for (code, expected, reason, quoted) in [
            (ValidationProblemCode::TypeMismatch, "parameters/invalid-type", "type_mismatch", true),
            (ValidationProblemCode::ConstraintViolation, "parameters/invalid-value", "constraint_violation", true),
            (ValidationProblemCode::UnknownKey, "parameters/unknown", "unknown_key", false),
        ] {
            let dropped = DroppedOptional {
                property: "count".into(), source: DroppedOptionalSource::Override, stage: DroppedOptionalStage::PreValidation,
                reason: "expected number, found string".into(), pointer: Some("/count/0".into()), offending_properties: Vec::new(), suggestion: None, replacement: None, code, keyword: None, file_reference: None,
            };
            let record = dropped_optional_diagnostic(std::path::Path::new("prompt.md"), &dropped, None);
            let detail = proven(&record, expected, reason);
            assert_eq!(detail["consequence"], "dropped");
            assert_eq!(detail.get("validator_message").is_some(), quoted, "{expected}: {detail:#}");
            // The path inside the value is its own fact, never a prefix of the quotation.
            assert_eq!(detail["pointer"], "/count/0", "{expected}: {detail:#}");
            assert_eq!(detail["property"], "count", "{expected}: {detail:#}");
            if quoted {
                assert_eq!(detail["validator_message"], "expected number, found string");
                let message = record.user_event().unwrap().message().replace('\\', "");
                assert!(message.contains("The refused part of the value is at `/count/0`."), "{message}");
            }
        }
    }
}

#[test]
fn an_invalid_iteration_cap_names_the_variable_and_its_value() {
    use darkmatter::user_events::producer_contracts::check_occurrence;
    for (value, reason) in [("0", "loop_max_iterations_zero"), ("ten", "loop_max_iterations_not_integer")] {
        let error = CompositionError::LoopMaxIterationsEnvInvalid {
            source_path: "loop.md".into(), value: value.into(), reason: "native prose".into(),
        };
        let record = failure_diagnostics(&error, &ReportContext::default()).remove(0);
        let occurrence = record.event.occurrence().cloned().expect("a classified refusal");
        assert_eq!(occurrence.facts().classification.as_str(), "config/invalid-value");
        let detail = occurrence.facts().detail();
        assert_eq!(detail["reason"], reason);
        assert_eq!(detail["name"], "CLAUDINE_MAX_ITERATIONS");
        assert_eq!(detail["value"], value);
        let location = occurrence.facts().location.as_ref().map(|location| location.file.as_str());
        assert_eq!(location, Some("loop.md"), "the looping document is the location");
        check_occurrence("claudine.composition_error_config", &occurrence).unwrap_or_else(|mismatch| panic!("{mismatch}"));
        let event = occurrence.finished();
        assert_ne!(event.title(), "config/invalid-value");
        assert_ne!(event.message(), "The message for this event could not be prepared.", "{:#?}", event.facts());
        assert!(!event.message().contains("native prose"), "{}", event.message());
        assert!(event.message().contains("CLAUDINE_MAX_ITERATIONS"), "{}", event.message());
    }
}

mod expression_facts_proofs {
    use std::path::Path;

    use darkmatter::user_events::producer_contracts::check_occurrence;
    use serde_json::json;

    use super::*;
    use crate::composition::parse_lifecycle_config;

    /// The refusal a lifecycle declaration raises, proven against the
    /// expression producer index and rendered from its template.
    fn proven(frontmatter: serde_json::Value, code: &str, reason: &str) -> darkmatter::user_events::catalog::EventOccurrence {
        let error = parse_lifecycle_config(&frontmatter, Path::new("prompt.md")).expect_err("the lifecycle refuses the expression");
        proven_error(&error, code, reason)
    }

    fn proven_error(error: &CompositionError, code: &str, reason: &str) -> darkmatter::user_events::catalog::EventOccurrence {
        let record = failure_diagnostics(error, &ReportContext::default()).remove(0);
        let occurrence = record.event.occurrence().cloned().expect("a classified refusal");
        let detail = occurrence.facts().detail();
        assert_eq!(occurrence.facts().classification.as_str(), code, "{error:?}: {detail:#}");
        assert_eq!(detail["reason"], reason, "{detail:#}");
        check_occurrence("claudine.expression_facts", &occurrence).unwrap_or_else(|mismatch| panic!("{error:?}: {mismatch}"));
        let event = occurrence.finished();
        assert_ne!(event.title(), code, "the title fell back to the bare code");
        assert_ne!(event.message(), "The message for this event could not be prepared.", "{:#?}", event.facts());
        assert!(!event.message().contains(&error.to_string()), "the native message is not quoted: {}", event.message());
        occurrence
    }

    #[test]
    fn a_malformed_when_condition_sends_the_syntax_rule_under_its_token() {
        let occurrence = proven(json!({"start": [{"when": "(", "then": [{"info": "a"}]}]}), "expression/malformed", "when_expression");
        assert_eq!(occurrence.facts().detail()["syntax"], "unexpected_end");
        assert!(occurrence.facts().detail()["property"].is_string());
    }

    #[test]
    fn a_malformed_action_expression_names_the_action() {
        let occurrence = proven(json!({"start": [{"info": {"text": "{{ ( }}"}}]}), "expression/malformed", "action_expression");
        assert_eq!(occurrence.facts().detail()["action"], "info");
    }

    #[test]
    fn reading_err_outside_a_failure_names_the_event() {
        let error = CompositionError::LifecycleErrNotAvailable {
            source_path: "prompt.md".into(), property: "start[0].info".into(), event: "start".into(), source: None,
        };
        let occurrence = proven_error(&error, "expression/not-allowed", "err_not_available");
        assert_eq!(occurrence.facts().detail()["property"], "start[0].info");
        assert_eq!(occurrence.facts().detail()["event"], "start");
    }

    #[test]
    fn a_wrong_arity_action_sends_its_rule_and_never_the_native_text() {
        let error = CompositionError::LifecycleWrongArity { fault: darkmatter::lifecycle::error::ShapeFault::of(darkmatter::lifecycle::error::ShapeRule::Arity),
            source_path: "prompt.md".into(), property: "start[0].retry".into(), verb: "retry".into(),
            message: "takes at most one argument".into(),
        };
        let occurrence = proven_error(&error, "expression/arguments/invalid-value", "wrong_arity");
        assert_eq!(occurrence.facts().detail()["action"], "retry");
        assert_eq!(occurrence.facts().detail()["rule"], "arity");
        assert!(!occurrence.facts().detail().to_string().contains("takes at most one argument"));
        assert!(!occurrence.finished().message().contains("takes at most one argument"), "{}", occurrence.finished().message());
    }
}

mod document_facts {
    use darkmatter::user_events::catalog::EventOccurrence;
    use darkmatter::user_events::producer_contracts::check_occurrence;

    use super::*;

    /// The occurrence of `error`, proven against the
    /// `claudine.composition_error_documents` claim and its template.
    fn proven(error: &CompositionError, code: &str, reason: &str) -> EventOccurrence {
        let record = failure_diagnostics(error, &ReportContext::default()).remove(0);
        let occurrence = record.event.occurrence().cloned().expect("a classified failure");
        assert_eq!(occurrence.facts().classification.as_str(), code, "{error:?}");
        assert_eq!(occurrence.facts().detail()["reason"], reason, "{error:?}");
        check_occurrence("claudine.composition_error_documents", &occurrence).unwrap_or_else(|mismatch| panic!("{error:?}: {mismatch}"));
        let event = occurrence.finished();
        assert_ne!(event.title(), code, "the title fell back to the bare code: {:#?}", event.facts());
        assert!(!event.message().contains(&error.to_string()), "the native message is not quoted: {}", event.message());
        occurrence
    }

    #[test]
    fn an_empty_inline_body_names_its_input_cause_and_overrides() {
        let error = CompositionError::ComposedBodyEmpty {
            source_path: "prompt.md".into(),
            mode: crate::composition::types::CompositionMode::InlineFrontmatterPrompt,
            inline_input: Some(InlinePromptInput::Frontmatter { position: None }),
            provided_overrides: vec!["draft".into()],
            cause: darkmatter::findings::EmptyBodyCause::ExcludedBlocks {
                blocks: vec![darkmatter::findings::ExcludedBlock { line: 4, authored_column: Some(1), condition: "draft".into(), excerpt: None }],
            },
        };
        let occurrence = proven(&error, "body/empty", "excluded_blocks");
        assert_eq!(occurrence.facts().detail()["input"], "frontmatter");
        assert_eq!(occurrence.facts().detail()["overrides"], json!(["draft"]));
        assert_eq!(occurrence.facts().detail()["blocks"][0]["condition"], "draft");
        assert!(occurrence.finished().message().contains("Write prompt text in the frontmatter `prompt:` value"), "{}", occurrence.finished().message());
    }

    #[test]
    fn a_failed_inline_directive_sends_the_rule_it_broke_and_no_sentence() {
        use darkmatter::markdown::compose::directive_failure::{DirectiveFailure, DirectiveRule};
        let mut facts = serde_json::Map::new();
        DirectiveFailure::of(DirectiveRule::UnknownOption).option("--wat").write_facts(&mut facts);
        let error = CompositionError::InlinePromptDirectiveFailed {
            source_path: "prompt.md".into(),
            property: "prompt".into(),
            message: "unknown option `--wat` for `::toc`".into(),
            remedy: "remove the option".into(),
            command: None,
            cause: None,
            facts: Some(Box::new(facts)),
        };
        let occurrence = proven(&error, "directive/malformed", "inline_prompt_directive");
        let detail = occurrence.facts().detail();
        assert_eq!((&detail["property"], &detail["failure"], &detail["option"]), (&"prompt".into(), &"unknown_option".into(), &"--wat".into()));
        assert!(detail.get("parser_message").is_none(), "{detail}");
        let message = occurrence.finished().message().replace('\\', "");
        assert!(message.contains("`--wat` is not an option this directive defines."), "{message}");

        // A failure of another family sends the property alone.
        let error = CompositionError::InlinePromptDirectiveFailed {
            source_path: "prompt.md".into(), property: "prompt".into(), message: "condition `x` failed".into(),
            remedy: "correct the directive".into(), command: None, cause: None, facts: None,
        };
        let occurrence = proven(&error, "directive/malformed", "inline_prompt_directive");
        assert_eq!(occurrence.facts().detail().as_object().unwrap().keys().filter(|key| *key != "certain").count(), 2, "{}", occurrence.facts().detail());
    }
}

mod set_shell_value_proofs {
    use std::path::Path;

    use darkmatter::user_events::producer_contracts::check_occurrence;
    use serde_json::json;

    use super::*;
    use crate::composition::parse_lifecycle_config;

    /// The refusal of a `set` value written as `$( … )`, as the report and a
    /// lifecycle handler receive it.
    fn refused(value: &str) -> (serde_json::Value, String) {
        let error = parse_lifecycle_config(&json!({"start": [{"set": {"v": value}}]}), Path::new("prompt.md"))
            .expect_err("the shell value is refused");
        let record = failure_diagnostics(&error, &ReportContext::default()).remove(0);
        let occurrence = record.event.occurrence().cloned().expect("a classified refusal");
        assert_eq!(occurrence.facts().classification.as_str(), "shell/malformed", "{error:?}");
        check_occurrence("claudine.set_shell_value", &occurrence).unwrap_or_else(|mismatch| panic!("{error:?}: {mismatch}"));
        let handler = LifecycleErrorInfo::from_composition_error(&error).to_value();
        assert_eq!((&handler["code"], &handler["detail"]), (&json!("shell/malformed"), occurrence.facts().detail()));
        let message = occurrence.finished().message().replace('\\', "");
        assert!(!message.contains("an action cannot take") && !message.contains("could not be prepared"), "{message}");
        (occurrence.facts().detail().clone(), message)
    }

    #[test]
    fn each_broken_shell_rule_sends_its_own_facts_and_sentence() {
        let (second, message) = refused("$(git status)::ok::result");
        assert_eq!(second, json!({
            "reason": "parse_directive", "property": "start[0].set.v", "command": "$(git status)::ok::result",
            "syntax": "invalid_suffix", "suffix_failure": "second_result", "suffix": "::result", "other_suffix": "::ok", "certain": true,
        }));
        assert!(message.contains("`::ok` and `::result` both choose what the value becomes."), "{message}");

        let (unknown, message) = refused("$(git status)::bogus");
        assert_eq!((unknown["suffix_failure"].as_str(), unknown["suffix"].as_str()), (Some("unknown"), Some("::bogus")));
        assert!(unknown.get("other_suffix").is_none(), "an absent operand is never sent as null: {unknown:#}");
        assert!(message.contains("`::bogus` is not a suffix Darkmatter knows."), "{message}");

        let (executable, message) = refused("$({{ tool }} probe)");
        assert_eq!(executable["syntax"], "executable_from_interpolation");
        assert!(message.contains("The executable to run comes from an inserted value."), "{message}");
    }
}
