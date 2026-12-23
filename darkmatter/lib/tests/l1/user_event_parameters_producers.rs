//! F2/L1: every Darkmatter producer of a `parameters/*` occurrence sends a
//! reason token and typed operands its template renders without falling back.

use std::path::Path;
use std::sync::Arc;

use biscuit_file::{FileReference, FileResolutionContext};
use biscuit_terminal::errors::SourceContext;
use darkmatter::findings::reference::{DocumentConstruct, ListingMemo, missing_document};
use darkmatter::markdown::compose::report_diagnostics::error_diagnostics;
use darkmatter::markdown::compose::setters::SetterFailure;
use darkmatter::markdown::compose::shell_expansion::template::RejectReason;
use darkmatter::markdown::compose::{ComposeContext, ComposeOptions, ShellCommandOrigin, ShellExpansionError};
use darkmatter::markdown::{Markdown, MarkdownError};
use darkmatter::user_events::UserEvent;
use darkmatter::user_events::catalog::EventOccurrence;
use darkmatter::user_events::producer_contracts::check_occurrence;
use serde_json::json;
use simplified_schema::PathEditError;

const FALLBACK: &str = "The message for this event could not be prepared.";

/// The finished event, proven to come from the selected template.
fn rendered(occurrence: &EventOccurrence) -> Arc<UserEvent> {
    let event = occurrence.finished();
    assert_ne!(event.title(), event.facts().classification.as_str(), "the title fell back to the bare code");
    assert_ne!(event.message(), FALLBACK, "{:#?}", event.facts());
    event
}

fn occurrences(error: &(dyn std::error::Error + 'static)) -> Vec<EventOccurrence> {
    let records = error_diagnostics(error);
    let found: Vec<_> = records.iter().filter_map(|record| record.event.occurrence().cloned()).collect();
    assert!(!found.is_empty(), "{error} has no occurrence: {records:#?}");
    found
}

/// The first occurrence `producer` raised for `error`, checked against its claim.
fn proven(producer: &str, error: &(dyn std::error::Error + 'static), code: &str, reason: &str) -> (EventOccurrence, Arc<UserEvent>) {
    let occurrence = occurrences(error).remove(0);
    assert_eq!(occurrence.facts().classification.as_str(), code, "{error}");
    assert_eq!(occurrence.facts().detail()["reason"], reason, "{error}: {:#}", occurrence.facts().detail());
    check_occurrence(producer, &occurrence).unwrap_or_else(|mismatch| panic!("{error}: {mismatch}"));
    let event = rendered(&occurrence);
    (occurrence, event)
}

fn compose_error(files: &[(&str, &str)]) -> MarkdownError {
    let directory = tempfile::tempdir().unwrap();
    for (name, text) in files { std::fs::write(directory.path().join(name), text).unwrap(); }
    let file = directory.path().join("doc.md");
    let options = ComposeOptions::new_with_context(ComposeContext::capture_for_content(directory.path(), ""))
        .with_source_file(&file);
    let request = crate::request_support::request_at(directory.path(), options);
    Markdown::try_from(file.as_path()).unwrap().compose_with_warnings(&request).unwrap_err().error
}

#[test]
fn schema_validation_sends_the_problem_token_and_its_typed_operand() {
    let cases = [
        ("---\n$schema:\n  count: number(required)\n---\nbody\n", "parameters/missing", "missing_required", "property"),
        ("---\n$schema:\n  count: number\ncount: []\n---\nbody\n", "parameters/invalid-type", "type_mismatch", "validator_message"),
        ("---\n$schema:\n  count: number(min(3))\ncount: 2\n---\nbody\n", "parameters/invalid-value", "constraint_violation", "minimum"),
        ("---\n$schema:\n  $constraints: {closed: true}\n  count: number\nextra: 2\n---\nbody\n", "parameters/unknown", "unknown_key", "offending_properties"),
        ("---\n$schema:\n  old: removed(use new)\nold: value\n---\nbody\n", "parameters/removed", "removed_key", "replacement"),
        ("---\n$schema:\n  brief: file(eager)\nbrief: ./absent.md\n---\nbody\n", "parameters/missing-file", "invalid_file_reference", "reference"),
        ("---\n$schema:\n  brief: file(eager)\nbrief: 'ftp://host/brief.md'\n---\nbody\n", "parameters/malformed-path", "invalid_file_reference", "reference"),
    ];
    for (text, code, reason, operand) in cases {
        let error = compose_error(&[("doc.md", text)]);
        let (occurrence, event) = proven("darkmatter.validation_detail", &error, code, reason);
        let detail = occurrence.facts().detail();
        assert!(!detail[operand].is_null(), "{code}: {operand} missing from {detail:#}");
        assert_eq!(detail["via"], "frontmatter", "{code}");
        assert!(!event.message().contains(&error.to_string()), "{code}: the native message is not quoted: {}", event.message());
    }
}

#[test]
fn a_removed_key_quotes_the_schema_authors_replacement() {
    let error = compose_error(&[("doc.md", "---\n$schema:\n  old: removed(use new)\nold: value\n---\nbody\n")]);
    let (occurrence, event) = proven("darkmatter.validation_detail", &error, "parameters/removed", "removed_key");
    assert_eq!(occurrence.facts().detail()["replacement"], "use new");
    assert!(event.message().contains("use new"), "{}", event.message());
}

#[test]
fn independent_problems_each_carry_their_own_reason() {
    let error = compose_error(&[("doc.md", "---\n$schema:\n  first: number\n  second: number(min(3))\nfirst: []\nsecond: 1\n---\nbody\n")]);
    for occurrence in occurrences(&error) {
        check_occurrence("darkmatter.validation_detail", &occurrence).unwrap();
        rendered(&occurrence);
        let reason = occurrence.facts().detail()["reason"].as_str().unwrap().to_owned();
        assert!(["type_mismatch", "constraint_violation"].contains(&reason.as_str()), "{reason}");
    }
}

#[test]
fn an_aggregated_validation_event_lists_one_token_per_problem() {
    use darkmatter::findings::{Diagnostic, DiagnosticSource, Severity};
    use darkmatter::user_events::document_schema::{ValidationProblemSite, validation_problems};
    use simplified_schema::yaml_documents::locating_problem;
    use simplified_schema::{ValidationEvidence, ValidationProblem, ValidationProblemCode};
    let count = ValidationProblem { code: ValidationProblemCode::TypeMismatch, message: "expected a number".into(), ..locating_problem(&["count".into()]) };
    let limit = ValidationProblem {
        code: ValidationProblemCode::ConstraintViolation, message: "minimum is 1".into(),
        evidence: Some(ValidationEvidence::MinimumNumber(json!(1))), ..locating_problem(&["limit".into()])
    };
    let site = || ValidationProblemSite { source: Some(DiagnosticSource::at(Some("doc.md".into()), 2, 1)), ..Default::default() };
    let mut record = Diagnostic::projected("test.schema", Severity::Error, "invalid", None);
    validation_problems(&mut record, [(&count, site()), (&limit, site())], true);
    let occurrence = record.event.occurrence().unwrap().clone();
    check_occurrence("darkmatter.validation_detail", &occurrence).unwrap();
    let event = rendered(&occurrence);
    let items = occurrence.facts().detail()["validation_problems"].as_array().unwrap();
    assert_eq!(items.iter().map(|item| item["reason"].clone()).collect::<Vec<_>>(), [json!("type_mismatch"), json!("constraint_violation")]);
    assert_eq!(items[1]["minimum"], 1);
    assert!(items[1].get("validator_message").is_none(), "a typed operand replaces the validator's sentence: {:#}", items[1]);
    assert!(event.message().contains("/limit"), "{}", event.message());
}

#[test]
fn setter_and_caller_verdicts_send_tokens() {
    let setter = |failure| MarkdownError::Setter { argument: "a.0=1".into(), path: "a.0".into(), reason: "refused".into(), failure: Box::new(failure), document: Some("child.md".into()) };
    let cases = [
        (setter(SetterFailure::Value(simplified_schema::SetterValueError::Number { message: "1e999 is not finite".into() })), "parameters/invalid-value", "setter_number"),
        (setter(SetterFailure::Ancestor), "parameters/invalid-type", "ancestor_not_container"),
        (setter(SetterFailure::Path(PathEditError::ParentNotContainer { path: "a".into(), found: simplified_schema::coercion::ValueKind::Null })), "parameters/invalid-type", "parent_not_container"),
        (setter(SetterFailure::Path(PathEditError::NumberUnderMissingParent { path: "a.0".into() })), "parameters/ambiguous", "number_under_missing_parent"),
        (setter(SetterFailure::Path(PathEditError::IndexOutOfRange { path: "a.0".into(), len: 0 })), "parameters/invalid-value", "index_out_of_range"),
        (setter(SetterFailure::Path(PathEditError::Missing { path: "a.0".into() })), "parameters/invalid-value", "path_missing"),
        (setter(SetterFailure::Path(PathEditError::RemovalConflict { first: "a".into(), second: "a.0".into() })), "parameters/invalid-value", "removal_conflict"),
        (MarkdownError::ParameterBinding { property: "prompt".into(), provided: "./absent.md".into(), reason: "unreadable".into() }, "parameters/invalid-value", "parameter_binding"),
        (MarkdownError::CallerFileClassificationChanged { property: "prompt".into() }, "parameters/invalid-type", "caller_file_classification_changed"),
    ];
    for (error, code, reason) in cases {
        let (occurrence, _) = proven("darkmatter.document_events.parameters", &error, code, reason);
        let via = &occurrence.facts().detail()["via"];
        assert!(via == "setter" || via == "caller", "{code}: {via}");
        if reason == "index_out_of_range" {
            assert_eq!(occurrence.facts().detail()["length"], 0);
        }
        if reason == "parent_not_container" {
            assert_eq!((&occurrence.facts().detail()["parent"], &occurrence.facts().detail()["actual_type"]), (&json!("a"), &json!("null")));
            assert!(rendered(&occurrence).message().contains("parent `a` is null"), "{}", rendered(&occurrence).message());
        }
        if via == "setter" {
            assert_eq!(occurrence.facts().detail()["file"], "child.md", "{code}");
            assert!(rendered(&occurrence).message().contains("The setter was applied to `child.md`."), "{code}");
        }
    }
}

#[test]
fn a_reference_section_of_the_wrong_shape_sends_section_shape() {
    let error = compose_error(&[("doc.md", "---\nprologue: 123\n---\nbody\n")]);
    let (occurrence, _) = proven("darkmatter.document_events.parameters", &error, "parameters/invalid-type", "section_shape");
    assert_eq!(occurrence.facts().detail()["property"], "prologue");
}

#[test]
fn style_schema_problems_send_the_problem_token() {
    use darkmatter::findings::{Diagnostic, Severity};
    use darkmatter::markdown::compose::report_diagnostics::document_events::style_problem;
    for (legacy, code, reason) in [
        (simplified_schema::SCHEMA_TYPE_MISMATCH_CODE, "parameters/invalid-type", "type_mismatch"),
        (simplified_schema::SCHEMA_CONSTRAINT_CODE, "parameters/invalid-value", "constraint_violation"),
        (simplified_schema::SCHEMA_MISSING_REQUIRED_CODE, "parameters/missing", "missing_required"),
        (simplified_schema::SCHEMA_UNKNOWN_KEY_CODE, "parameters/unknown", "unknown_key"),
        (simplified_schema::SCHEMA_REMOVED_KEY_CODE, "parameters/removed", "removed_key"),
        (simplified_schema::SCHEMA_INVALID_FILE_REFERENCE_CODE, "parameters/malformed-path", "invalid_file_reference"),
    ] {
        let problem = darkmatter::style::StyleProblem { code: legacy, message: "the value was refused".into(), path: "page.margin-left".into(), origin: None, suggestion: None, kind: Default::default() };
        let mut record = Diagnostic::actionable(legacy, Severity::Error, problem.message.clone(), "correct the property");
        style_problem(&mut record, &problem, true);
        let occurrence = record.event.occurrence().unwrap().clone();
        assert_eq!(occurrence.facts().classification.as_str(), code);
        assert_eq!(occurrence.facts().detail()["reason"], reason, "{code}");
        check_occurrence("darkmatter.document_events.parameters", &occurrence).unwrap_or_else(|mismatch| panic!("{code}: {mismatch}"));
        rendered(&occurrence);
    }

    // A setter typo carries the key it most likely meant.
    let problem = darkmatter::style::StyleProblem {
        code: simplified_schema::SCHEMA_UNKNOWN_KEY_CODE, message: "`acent` is not a valid property under `style`".into(),
        path: "acent".into(), origin: None, suggestion: Some("style.accent".into()), kind: Default::default(),
    };
    let mut record = Diagnostic::actionable(problem.code, Severity::Error, problem.message.clone(), "correct the property");
    style_problem(&mut record, &problem, true);
    let occurrence = record.event.occurrence().unwrap().clone();
    assert_eq!(occurrence.facts().detail()["suggestions"], serde_json::json!(["style.accent"]));
    check_occurrence("darkmatter.document_events.parameters", &occurrence).unwrap();
    assert!(rendered(&occurrence).message().contains("`style.accent`"));
}

#[test]
fn a_ctx_override_warning_sends_its_token() {
    use darkmatter::findings::{Diagnostic, Severity};
    use darkmatter::markdown::compose::ComposeWarning;
    use darkmatter::markdown::compose::report_diagnostics::document_events::attach_warning;
    let mut warning = ComposeWarning::new("context", "ctx was replaced");
    warning.code = Some(darkmatter::markdown::compose::policy::CTX_OVERRIDE_CODE.into());
    let mut record = Diagnostic::projected(darkmatter::markdown::compose::policy::CTX_OVERRIDE_CODE, Severity::Warning, "ctx was replaced", None);
    attach_warning(&warning, &mut record);
    let occurrence = record.event.occurrence().unwrap().clone();
    assert_eq!(occurrence.facts().classification.as_str(), "parameters/invalid-type");
    assert_eq!(occurrence.facts().detail()["reason"], "ctx_override");
    check_occurrence("darkmatter.document_events.parameters", &occurrence).unwrap();
    rendered(&occurrence);
}

fn context() -> Box<SourceContext> {
    Box::new(SourceContext::new(Path::new("doc.md").to_path_buf(), Path::new("doc.md").to_path_buf(), "---\nrun: $(tool)\n---\n"))
}

fn origin() -> ShellCommandOrigin { ShellCommandOrigin::Frontmatter { key: "run".into(), line: Some(2) } }

#[test]
fn shell_value_refusals_send_tokens() {
    let rejected = |reason| ShellExpansionError::TemplateValueRejected {
        ctx: context(), command: "tool {{ token }}".into(), placeholder: "token".into(), declared_type: "string".into(), reason, origin: origin(),
    };
    let cases = [
        (ShellExpansionError::MissingValue { ctx: context(), command: "tool {{ token }}".into(), expression: "token".into(), origin: origin() }, "parameters/missing", "shell_value_missing"),
        (rejected(RejectReason::NotScalar), "parameters/invalid-type", "shell_value_not_scalar"),
        (rejected(RejectReason::DeclaredType), "parameters/invalid-type", "shell_value_declared_type"),
        (rejected(RejectReason::EmbeddedNul), "parameters/invalid-value", "shell_value_embedded_nul"),
        (rejected(RejectReason::GuardRefinement), "parameters/invalid-value", "shell_value_guard_refinement"),
    ];
    for (error, code, reason) in cases {
        let (_, event) = proven("darkmatter.execution", &error, code, reason);
        assert!(!event.message().contains(&error.to_string()), "{code}: {}", event.message());
    }
}

#[test]
fn effect_and_context_failures_send_tokens() {
    use darkmatter::effects::EffectError;
    use darkmatter::markdown::compose::context::merge::CtxMergeError;
    let cases: Vec<(Box<dyn std::error::Error>, &str, &str)> = vec![
        (Box::new(EffectError::InvalidFilePath("../outside".into())), "parameters/malformed-path", "effect_invalid_file_path"),
        (Box::new(EffectError::InvalidKey("a.b".into())), "parameters/invalid-value", "effect_invalid_key"),
        (Box::new(EffectError::PropertyType { op: "increment", prop: "count".into() }), "parameters/invalid-type", "effect_property_type"),
        (Box::new(MarkdownError::CtxMerge(CtxMergeError::InvalidUserCtx { kind: "number".into() })), "parameters/invalid-type", "invalid_user_ctx"),
        (Box::new(MarkdownError::MalformedStoredHash { property: "hash".into(), reason: "invalid digest".into(), fault: Box::new(darkmatter::markdown::hash::StoredHashFault { value: Some("zz".into()), ..darkmatter::markdown::hash::StoredHashFault::of(darkmatter::markdown::hash::StoredHashRule::NotAHash) }) }), "parameters/invalid-value", "malformed_stored_hash"),
    ];
    for (error, code, reason) in cases {
        let (occurrence, event) = proven("darkmatter.execution", error.as_ref(), code, reason);
        if reason == "malformed_stored_hash" {
            assert!(event.message().contains("`zz`, which is not a hash of 16 lowercase hexadecimal digits"), "{}", event.message());
            crate::user_event_sentences::assert_no_generated_sentence(&occurrence, &["invalid digest"]);
        }
    }
}

#[test]
fn a_missing_caller_document_sends_missing_document() {
    let dir = tempfile::tempdir().unwrap();
    let context = FileResolutionContext::new(dir.path());
    let resolution = FileReference::new("./absent.md").unwrap().resolve_detailed(&context);
    let construct = DocumentConstruct { host: darkmatter::findings::HostConstruct { property: "file", noun: "document" }, launch_dir: None };
    let finding = missing_document(construct, &resolution, &mut ListingMemo::new()).expect("a no-match builds the finding");
    let occurrence = finding.record().event.occurrence().unwrap().clone();
    assert_eq!(occurrence.facts().classification.as_str(), "parameters/missing-file");
    assert_eq!(occurrence.facts().detail()["reason"], "missing_document");
    assert_eq!(occurrence.facts().detail()["reference"], "./absent.md");
    check_occurrence("darkmatter.missing_document", &occurrence).unwrap();
    let event = rendered(&occurrence);
    assert!(event.message().contains("./absent.md"), "{}", event.message());
    assert!(occurrence.facts().detail().get("literal_glob").is_none());

    // A glob-looking name is read literally; the event says so.
    let resolution = FileReference::new("docs/*.md").unwrap().resolve_detailed(&context);
    let finding = missing_document(construct, &resolution, &mut ListingMemo::new()).expect("a no-match builds the finding");
    let occurrence = finding.record().event.occurrence().unwrap().clone();
    assert_eq!(occurrence.facts().detail()["literal_glob"], true);
    check_occurrence("darkmatter.missing_document", &occurrence).unwrap();
    let event = rendered(&occurrence);
    assert!(event.message().contains("such as `::file-links`"), "{}", event.message());
}

#[test]
fn a_loaded_value_the_schema_refuses_names_its_data_location() {
    let doc = "---\n$schema:\n    direct: \"{ name: string(required), age: number }[]\"\ndirect: \"{{ load_data('data.yaml') }}\"\n---\nBody\n";
    let data = "- name: Ada\n  age: 36\n- name: Grace\n  age: \"old\"\n";
    let error = compose_error(&[("doc.md", doc), ("data.yaml", data)]);
    let (occurrence, event) = proven("darkmatter.validation_detail", &error, "parameters/invalid-type", "type_mismatch");
    let location = &occurrence.facts().detail()["data_location"];
    assert_eq!((&location["pointer"], &location["line"]), (&"/1/age".into(), &4.into()), "{location:#}");
    assert!(event.message().contains("at /1/age.") && !event.message().contains("line 4"), "{}", event.message());
}

/// Each way a stored hash is malformed sends its own rule and operands, and
/// the reader's sentence appears nowhere in the event.
#[test]
fn a_malformed_stored_hash_sends_the_rule_it_breaks() {
    use darkmatter::markdown::hash::StoredHash;
    use serde_json::json;
    let cases = [
        (json!(42), json!({"hash_failure": "value_type", "actual_type": "number"}), "and a number is stored"),
        (json!({"value": "x"}), json!({"hash_failure": "missing_field", "hash_field": "kind"}), "It has no `kind` field"),
        (json!("abc"), json!({"hash_failure": "component_count", "hash_kind": "simple", "expected_count": 2, "count": 1}), "has 2 parts joined by `-`, and 1 are stored"),
        (json!("abc-def"), json!({"hash_failure": "not_a_hash", "hash_value": "abc"}), "`abc`, which is not a hash"),
        (json!({"kind": "nope", "value": "x"}), json!({"hash_failure": "unknown_kind", "hash_value": "nope"}), "`nope`, is not a hash kind"),
    ];
    for (stored, facts, wording) in cases {
        let error = StoredHash::parse(&stored, "hash").expect_err("a malformed stored hash");
        let (occurrence, event) = proven("darkmatter.execution", &error, "parameters/invalid-value", "malformed_stored_hash");
        for (name, fact) in facts.as_object().unwrap() {
            assert_eq!(&occurrence.facts().detail()[name], fact, "{stored}: {:#}", occurrence.facts().detail());
        }
        assert!(event.message().contains(wording), "{stored}: {}", event.message());
        let MarkdownError::MalformedStoredHash { reason, .. } = &error else { panic!("{error}") };
        crate::user_event_sentences::assert_no_inner_sentence(&error, &occurrence, &[reason]);
    }
}
