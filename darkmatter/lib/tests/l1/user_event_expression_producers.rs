//! F2/L1: every Darkmatter producer of an `expression/*`, `interpolate/*`,
//! `condition/*`, or `collection/*` occurrence sends a reason token and typed
//! operands its template renders without falling back, and never the native
//! error's own wording.

use std::path::Path;
use std::sync::Arc;

use darkmatter::markdown::compose::expression::ExpressionError;
use darkmatter::markdown::compose::report_diagnostics::{error_diagnostics, warning_diagnostic};
use darkmatter::markdown::compose::{ComposeContext, ComposeFailure, ComposeOptions, ComposeReport, ComposeWarning};
use darkmatter::markdown::{Markdown, MarkdownError};
use darkmatter::user_events::catalog::EventOccurrence;
use darkmatter::user_events::producer_contracts::check_occurrence;
use darkmatter::user_events::{EventApp, UserEvent};
use tempfile::TempDir;

const FALLBACK: &str = "The message for this event could not be prepared.";

fn rendered(occurrence: &EventOccurrence) -> Arc<UserEvent> {
    let event = occurrence.finished();
    assert_ne!(event.title(), event.facts().classification.as_str(), "the title fell back to the bare code: {:#?}", event.facts());
    assert_ne!(event.message(), FALLBACK, "{:#?}", event.facts());
    event
}

fn proven(producer: &str, occurrence: &EventOccurrence, code: &str, reason: &str) -> Arc<UserEvent> {
    let detail = occurrence.facts().detail();
    assert_eq!(occurrence.facts().classification.as_str(), code, "{detail:#}");
    assert_eq!(detail["reason"], reason, "{detail:#}");
    check_occurrence(producer, occurrence).unwrap_or_else(|mismatch| panic!("{code}/{reason}: {mismatch}"));
    rendered(occurrence)
}

/// The single occurrence a native failure projects, proven against `producer`
/// and checked not to carry the native wording.
fn native(producer: &str, error: &(dyn std::error::Error + 'static), code: &str, reason: &str) -> EventOccurrence {
    let records = error_diagnostics(error);
    let occurrence = records.iter().find_map(|record| record.event.occurrence().cloned())
        .unwrap_or_else(|| panic!("{error} has no occurrence"));
    let event = proven(producer, &occurrence, code, reason);
    let native = error.to_string();
    for value in occurrence.facts().detail().as_object().unwrap().values() {
        assert_ne!(value.as_str(), Some(native.as_str()), "{code}: the native Display was sent as a fact");
    }
    assert!(!event.message().contains(&native), "{code}: the message quotes the native Display: {}", event.message());
    occurrence
}

fn compose(dir: &Path, text: &str) -> Result<(Markdown, ComposeReport), Box<ComposeFailure>> {
    compose_with(dir, text, |options| options)
}

fn compose_with(dir: &Path, text: &str, adjust: impl FnOnce(ComposeOptions) -> ComposeOptions) -> Result<(Markdown, ComposeReport), Box<ComposeFailure>> {
    let path = dir.join("doc.md");
    std::fs::write(&path, text).unwrap();
    let options = adjust(ComposeOptions::new_with_context(ComposeContext::capture_for_content(dir, "")).with_source_file(path.clone()));
    Markdown::try_from(path.as_path()).unwrap().compose_with_warnings(&crate::request_support::request_at(dir, options))
}

fn warning_occurrence(warnings: &[ComposeWarning], code: &str) -> EventOccurrence {
    let found = warnings.iter().filter_map(|warning| {
        let occurrence = warning_diagnostic(warning).event.occurrence().cloned()?;
        (occurrence.facts().classification.as_str() == code).then_some(occurrence)
    }).next();
    found.unwrap_or_else(|| panic!("no {code} warning in {warnings:#?}"))
}

#[test]
fn direct_expression_failures_send_their_variant_token_and_operands() {
    use darkmatter::markdown::compose::ContextGroup;
    let cases: Vec<(ExpressionError, &str, &str, &[&str])> = vec![
        (ExpressionError::Parse("unexpected closing delimiter".into()), "expression/malformed", "parse", &["parser_message"]),
        (ExpressionError::Arithmetic { op: "Addition" }, "expression/invalid-type", "arithmetic", &["name", "expected_type"]),
        (ExpressionError::ContractViolation { function: "one".into(), message: "outside the accepted range".into() },
            "expression/arguments/invalid-value", "contract_violation", &["name", "description"]),
        (ExpressionError::ReservedRootPathUnknown { root: "current", path: "current.not_declared".into() },
            "expression/unknown", "reserved_root_path_unknown", &["name", "root"]),
        (ExpressionError::ContextNotCaptured { key: "branch".into(), group: ContextGroup::Git },
            "expression/not-allowed", "context_not_captured", &["name", "group"]),
    ];
    for (error, code, reason, operands) in cases {
        let occurrence = native("darkmatter.expression_events", &error, code, reason);
        let detail = occurrence.facts().detail();
        for operand in operands {
            assert!(!detail[*operand].is_null(), "{code}/{reason}: {operand} missing from {detail:#}");
        }
    }
}

#[test]
fn context_not_captured_names_the_variable_and_its_group() {
    use darkmatter::markdown::compose::ContextGroup;
    let error = ExpressionError::ContextNotCaptured { key: "branch".into(), group: ContextGroup::Git };
    let occurrence = native("darkmatter.expression_events", &error, "expression/not-allowed", "context_not_captured");
    assert_eq!(occurrence.facts().detail()["name"], "ctx.branch");
    assert_eq!(occurrence.facts().detail()["group"], "git");
    assert!(occurrence.finished().message().contains("`git` context group"));
}

#[test]
fn an_iteration_limit_sends_its_counters_and_kind() {
    use darkmatter::markdown::compose::expression::iteration::{IterationError, IterationLimitKind, IterationPath};
    let error = ExpressionError::IterationLimit(Box::new(IterationError {
        kind: IterationLimitKind::ExpansionBytes, limit: 64, used: 60, requested: 10, path: IterationPath::empty(),
    }));
    let occurrence = native("darkmatter.expression_events", &error, "expression/runaway", "iteration_limit");
    let detail = occurrence.facts().detail();
    assert_eq!((detail["limit"].as_u64(), detail["used"].as_u64(), detail["requested"].as_u64()), (Some(64), Some(60), Some(10)));
    assert_eq!(detail["limit_kind"], "expansion_bytes");
    assert!(occurrence.finished().message().contains("bytes of expanded output"));
}

#[test]
fn binder_verdicts_project_signatures_bounds_and_argument_operands() {
    use darkmatter::markdown::compose::expression::call_binding::{CallBindingError, CandidateFailure, SignatureProblem};
    let missing = CallBindingError::Arity { function: "min".into(), supplied: 0, candidates: vec![CandidateFailure {
        signature: "min(a: number, b: number): number".into(), problem: SignatureProblem::Arity { min: 2, max: Some(2), supplied: 0 } }] };
    let occurrence = native("darkmatter.expression_events", &ExpressionError::Call(Box::new(missing)), "expression/arguments/missing", "arity");
    let detail = occurrence.facts().detail();
    assert_eq!(detail["name"], "min");
    assert_eq!(detail["argument_count"], 0);
    assert_eq!(detail["minimum"], 2);
    assert_eq!(detail["maximum"], 2);
    assert_eq!(detail["signatures"][0], "min(a: number, b: number): number");

    let too_many = CallBindingError::Arity { function: "one".into(), supplied: 2, candidates: vec![CandidateFailure {
        signature: "one(a: number): number".into(), problem: SignatureProblem::Arity { min: 1, max: Some(1), supplied: 2 } }] };
    native("darkmatter.expression_events", &ExpressionError::Call(Box::new(too_many)), "expression/arguments/too-many", "arity");

    let ambiguous = CallBindingError::AmbiguousOverload { function: "one".into(), exact: true,
        signatures: vec!["one(a: number): number".into(), "one(a: number): string".into()] };
    let occurrence = native("darkmatter.expression_events", &ExpressionError::Call(Box::new(ambiguous)), "expression/arguments/ambiguous", "ambiguous_overload");
    assert_eq!(occurrence.facts().detail()["exact"], true);
    assert_eq!(occurrence.facts().detail()["signatures"].as_array().unwrap().len(), 2);

    let mistyped = CallBindingError::Type { function: "min".into(), candidates: vec![] };
    native("darkmatter.expression_events", &ExpressionError::Call(Box::new(mistyped)), "expression/arguments/invalid-type", "type");
}

#[test]
fn an_unknown_function_suggests_a_near_name_and_guides_each_app_differently() {
    let error = ExpressionError::UnknownFunction { name: "minn".into() };
    let occurrence = native("darkmatter.expression_events", &error, "expression/unknown", "unknown_function");
    assert_eq!(occurrence.facts().detail()["name"], "minn");
    assert_eq!(occurrence.facts().detail()["suggestion"], "min");
    let md = occurrence.with_app(EventApp::Md).finished();
    let claudine = occurrence.with_app(EventApp::Claudine).finished();
    assert!(md.message().contains("Did you mean") && md.message().contains("min"), "{}", md.message());
    assert!(md.message().contains("claudine compose"), "{}", md.message());
    assert!(claudine.message().contains("claudine doctor --fix"), "{}", claudine.message());
    assert_ne!(md.message(), claudine.message());
}

#[test]
fn a_composed_unknown_function_reaches_the_report_with_its_suggestion() {
    let dir = TempDir::new().unwrap();
    let failure = compose(dir.path(), "{{ minn(1, 2) }}\n").expect_err("an unknown function fails composition");
    let occurrence = native("darkmatter.expression_events", &failure.error, "expression/unknown", "unknown_function");
    assert_eq!(occurrence.facts().detail()["suggestion"], "min");
}

#[test]
fn condition_failures_carry_the_condition_site_and_the_parser_wording() {
    use biscuit_terminal::errors::SourceContext;
    use darkmatter::markdown::compose::conditions::ConditionError;
    use darkmatter::markdown::compose::page_blocks::PageBlockError;
    let dir = TempDir::new().unwrap();
    let ctx = Box::new(SourceContext::new(dir.path().join("doc.md"), "doc.md".into(), "::block when=\"true )\"\nbody\n::end-block\n"));
    let error = MarkdownError::from(PageBlockError::from(ConditionError::Parse {
        ctx, expr: "true )".into(), line: 1, message: "unexpected closing parenthesis".into(), span: 5..6, authored: None }));
    let occurrence = native("darkmatter.expression_events", &error, "expression/malformed", "parse");
    let detail = occurrence.facts().detail();
    assert_eq!(detail["via"], "condition");
    assert_eq!(detail["expression"], "true )");
    assert_eq!(detail["parser_message"], "unexpected closing parenthesis");
}

#[test]
fn collection_failures_send_tokens_and_quote_only_named_descriptions() {
    use darkmatter::markdown::SourceRef;
    use darkmatter::markdown::compose::collection_blocks::{CollectionError, CollectionKind, CollectionSite};
    use darkmatter::markdown::compose::expression::iteration::IterationPath;
    let site = || CollectionSite { source: Box::new(SourceRef::Effective { rendered: "::map data".into(), origin_key: None }), iteration_path: IterationPath::empty() };
    let untyped = MarkdownError::from(CollectionError::UntypedSource { site: site(), kind: CollectionKind::Filter, reference: "data".into() });
    let occurrence = native("darkmatter.expression_events", &untyped, "collection/untyped-source", "untyped_source");
    assert_eq!(occurrence.facts().detail()["directive"], "filter");
    assert_eq!(occurrence.facts().detail()["reference"], "data");
    for (error, code, reason) in [
        (CollectionError::InvalidSource { site: site(), kind: CollectionKind::Map, reference: "data".into(), message: "not iterable".into() },
            "collection/not-iterable", "invalid_source"),
        (CollectionError::InvalidCallback { site: site(), message: "protected local name".into() }, "expression/malformed", "invalid_callback"),
        (CollectionError::PatternMismatch { site: site(), message: "cannot destructure a number".into() }, "collection/invalid-type", "pattern_mismatch"),
    ] {
        let occurrence = native("darkmatter.expression_events", &MarkdownError::from(error), code, reason);
        assert!(occurrence.facts().detail()["description"].is_string(), "{code}");
    }
}

#[test]
fn an_unknown_context_variable_warning_names_the_read_and_its_suggestion() {
    let dir = TempDir::new().unwrap();
    let (_, report) = compose(dir.path(), "{{ ctx.brnch }}\n").unwrap();
    let occurrence = warning_occurrence(&report.warnings, "expression/unknown");
    proven("darkmatter.expression_events", &occurrence, "expression/unknown", "unknown_context_variable");
    assert_eq!(occurrence.facts().detail()["name"], "ctx.brnch");
    assert_eq!(occurrence.facts().detail()["suggestion"], "branch");
}

#[test]
fn an_uncertain_call_warning_names_the_argument_and_its_types() {
    let dir = TempDir::new().unwrap();
    let (_, report) = compose(dir.path(), "---\n$schema:\n  label: string\nlabel: \"7\"\n---\n{{ min(label, 5) }}\n").unwrap();
    let occurrence = warning_occurrence(&report.warnings, "expression/arguments/invalid-type");
    let detail = occurrence.facts().detail();
    check_occurrence("darkmatter.expression_events", &occurrence).unwrap_or_else(|mismatch| panic!("{mismatch}"));
    rendered(&occurrence);
    assert_eq!(detail["name"], "min");
    assert_eq!(detail["reason"], "uncertain", "{detail:#}");
    assert_eq!(detail["arguments"][0]["position"], 1, "{detail:#}");
}

#[test]
fn an_undefined_value_reports_its_name_site_and_consequence() {
    let dir = TempDir::new().unwrap();
    let (_, report) = compose(dir.path(), "Hello {{ nmae }}\n").unwrap();
    let occurrence = warning_occurrence(&report.warnings, "interpolate/undefined-untyped");
    check_occurrence("darkmatter.undefined_value", &occurrence).unwrap_or_else(|mismatch| panic!("{mismatch}"));
    let event = rendered(&occurrence);
    assert_eq!(occurrence.facts().detail()["consequence"], "null");
    assert!(event.message().contains("rendered as empty text"), "{}", event.message());
}

#[test]
fn a_recovered_untyped_collection_source_names_the_reference_and_directive() {
    let dir = TempDir::new().unwrap();
    let (_, report) = compose_with(dir.path(), "::map nope \"x => x\"\nbody\n::end-map\n",
        |options| options.with_allow_untyped_map_variables(true)).unwrap();
    let occurrence = warning_occurrence(&report.warnings, "collection/untyped-source");
    proven("darkmatter.collection_recovered", &occurrence, "collection/untyped-source", "untyped_source");
    assert_eq!(occurrence.facts().detail()["reference"], "nope");
    assert_eq!(occurrence.facts().detail()["directive"], "map");
}

#[test]
fn lifecycle_parse_refusals_send_their_action_and_parser_wording() {
    use darkmatter::lifecycle::md_host;
    use serde_json::json;
    for (input, reason) in [
        (json!({"composed": [{"info": {"text": "{{ ( }}"}}]}), "action_expression"),
        (json!({"composed": [{"when": "(", "then": [{"info": "hello"}]}]}), "when_expression"),
    ] {
        let error = md_host::parse_lifecycle(&input, Path::new("doc.md"), None).unwrap_err();
        let occurrence = native("darkmatter.expression_lifecycle", &error, "expression/malformed", reason);
        assert!(occurrence.facts().detail()["parser_message"].is_string(), "{reason}");
    }
}

#[test]
fn a_deferred_key_read_names_the_reading_and_the_deferred_key() {
    use darkmatter::markdown::compose::ComposeOperation;
    let dir = TempDir::new().unwrap();
    let input = "---\nsummary: \"{{ failure.message }}\"\nfailure:\n  message: \"{{err.msg}}\"\n---\nbody\n";
    let options = ComposeOptions::new_with_context(ComposeContext::capture_for_content(dir.path(), input))
        .only(&[ComposeOperation::FrontmatterInterpolation]).with_exclude_keys(["failure"]);
    let markdown: Markdown = input.into();
    let error = markdown.compose_with(&crate::request_support::request_at(dir.path(), options)).unwrap_err();
    let occurrence = native("darkmatter.expression_events", &error, "expression/not-allowed", "deferred_key_read");
    assert_eq!(occurrence.facts().detail()["property"], "summary");
    assert_eq!(occurrence.facts().detail()["name"], "failure");
}

#[test]
fn a_list_template_expression_nests_its_place_under_list() {
    use darkmatter::markdown::lists::{ListError, ListErrorCode};
    let error = ListError::new(ListErrorCode::TemplateExpression, "unknown label function")
        .at("/template/label").with_row(2).with_key("label")
        .with_cause(ExpressionError::UnknownFunction { name: "label".into() });
    let occurrence = native("darkmatter.list_template_expression", &error, "expression/unknown", "unknown_function");
    let detail = occurrence.facts().detail();
    assert_eq!(detail["property"], "/template/label");
    assert_eq!(detail["list"]["row"], 2);
    assert_eq!(detail["list"]["key"], "label");
}

#[test]
fn slot_refusals_send_their_admission_token_and_expression() {
    use darkmatter::markdown::schemas::slots::codes;
    use simplified_schema::slots::{SlotAdmissionError, SlotResolutionError};
    use simplified_schema::{SchemaError, SlotResolutionFailure};
    for (legacy, code, reason) in [
        (codes::SLOT_SYNTAX_CODE, "expression/malformed", "slot_syntax"),
        (codes::SLOT_FORBIDDEN_BINDING_CODE, "expression/not-allowed", "slot_forbidden_binding"),
        (codes::SLOT_FORBIDDEN_FUNCTION_CODE, "expression/not-allowed", "slot_forbidden_function"),
    ] {
        let slot = simplified_schema::simplified::Slot { expression: "unknown()".into(), span: 0..15, expression_span: 3..12, origin: None };
        let error = SchemaError::SlotResolution(Box::new(SlotResolutionFailure::new(
            Arc::new(SlotResolutionError::Refused(vec![(slot, SlotAdmissionError { code: Some(legacy), message: "slot refused".into(), span: None })])),
            Arc::from([]),
        )));
        let occurrence = native("darkmatter.slot_admission", &error, code, reason);
        assert_eq!(occurrence.facts().detail()["expression"], "unknown()");
    }
}
