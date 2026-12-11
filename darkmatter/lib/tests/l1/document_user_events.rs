//! F2/L1: typed producer failures share the finished report and lifecycle event.

use darkmatter::markdown::compose::expression::{ExpressionError, Severity};
use darkmatter::markdown::compose::report_diagnostics::error_diagnostics;
use darkmatter::markdown::compose::{ComposeContext, ComposeOptions};
use darkmatter::markdown::{Markdown, MarkdownError};
use serde_json::json;
use tempfile::TempDir;

fn classified(error: &(dyn std::error::Error + 'static), code: &str) -> Vec<darkmatter::findings::Diagnostic> {
    let records = error_diagnostics(error);
    assert!(!records.is_empty());
    for record in &records {
        let event = record.user_event().unwrap_or_else(|| panic!("missing event: {record:#?}"));
        assert_eq!(event.facts().classification.as_str(), code);
        assert!(!event.message().contains("could not be prepared"), "{event:#?}");
        assert_eq!(event.severity(), darkmatter::user_events::EventSeverity::Error);
        let published = serde_json::to_value(record).unwrap();
        assert_eq!(published, serde_json::to_value(event.as_ref()).unwrap());
        for retired in ["source", "span", "iteration_path", "expected_type", "actual_type"] {
            assert!(published.get(retired).is_none(), "{code}: {retired}");
        }
    }
    records
}

#[test]
fn finite_expression_failures_keep_their_typed_split() {
    for (error, code) in [
        (ExpressionError::Parse("unexpected closing delimiter".into()), "expression/malformed"),
        (ExpressionError::UnknownFunction { name: "minn".into() }, "expression/unknown"),
        (ExpressionError::Arithmetic { op: "Addition" }, "expression/invalid-type"),
        (ExpressionError::ContractViolation { function: "one".into(), message: "outside the accepted range".into(), fault: None }, "expression/arguments/invalid-value"),
        (ExpressionError::ReservedRootPathUnknown { root: "current", path: "current.not_declared".into() }, "expression/unknown"),
    ] {
        let records = classified(&error, code);
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].source, None);
        assert_eq!(records[0].severity, Severity::Error);
    }
}

#[test]
fn a_function_glob_refusal_selects_a_typed_reason_for_every_native_variant() {
    use biscuit_file::GlobReferenceError as Glob;
    let cases: Vec<(Glob, &str, &str, serde_json::Value)> = vec![
        (Glob::InvalidGlob { pattern: "docs/[a.md".into(), message: "unclosed character class".into() },
            "expression/arguments/invalid-value", "invalid_glob", json!({"reference": "docs/[a.md", "parser_message": "unclosed character class"})),
        (Glob::NoPositivePattern, "expression/arguments/invalid-value", "no_positive_pattern", json!({})),
        (Glob::RejectedPrefix { pattern: "%docs/*.md".into(), prefix: "the `%` modifier", reason: "a glob is already recursive" },
            "expression/not-allowed", "rejected_prefix", json!({"reference": "%docs/*.md"})),
        (Glob::RelativeTreeEscape { pattern: "../../**/*.md".into(), base_dir: "docs".into(), candidate: "..".into() },
            "expression/not-allowed", "relative_tree_escape", json!({"reference": "../../**/*.md", "base_dir": "docs"})),
        (Glob::OutsideRepository { pattern: "&docs/*.md".into(), sigil: '&', reference_cwd: "work".into() },
            "expression/not-allowed", "outside_repository", json!({"reference": "&docs/*.md", "value": "&"})),
    ];
    for (source, code, reason, facts) in cases {
        let error = ExpressionError::GlobReference { function: "find_files", source: std::sync::Arc::new(source) };
        let records = classified(&error, code);
        assert_eq!(records.len(), 1, "{reason}");
        darkmatter::user_events::producer_contracts::check_occurrence("darkmatter.expression_glob", records[0].event.occurrence().unwrap())
            .unwrap_or_else(|mismatch| panic!("{reason}: {mismatch}"));
        let event = records[0].user_event().unwrap();
        let detail = event.facts().detail();
        assert_eq!(detail["reason"], reason);
        assert_eq!(detail["name"], "find_files", "{reason}");
        for (name, value) in facts.as_object().unwrap() { assert_eq!(&detail[name], value, "{reason}: {name}"); }
        assert!(event.message().contains("`find_files`"), "{reason}: {}", event.message());
        if let Some(reference) = facts.get("reference").and_then(|value| value.as_str()) {
            assert!(event.message().contains(reference), "{reason}: {}", event.message());
        }
    }
}

#[test]
fn a_composed_find_files_with_a_malformed_reference_reports_its_template_message() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("doc.md");
    let text = "# Doc\n\n{{ find_files(\"@\") }}\n";
    std::fs::write(&path, text).unwrap();
    let options = ComposeOptions::new_with_context(ComposeContext::capture_for_content(dir.path(), text)).with_source_file(path.clone());
    let failure = Markdown::try_from(path.as_path()).unwrap()
        .compose_with_warnings(&crate::request_support::request_at(dir.path(), options)).unwrap_err();
    let records = classified(&failure.error, "expression/arguments/invalid-value");
    let event = records[0].user_event().unwrap();
    assert_eq!(event.facts().detail()["reason"], "malformed_prefix");
    assert_eq!(event.facts().detail()["reference"], "@");
    assert_eq!(event.title(), "Invalid Argument Value: find_files");
    assert!(event.message().contains("whose prefix is malformed"), "{}", event.message());
    assert_eq!(event.facts().location.as_ref().unwrap().line.unwrap().get(), 3);
}

#[test]
fn supplied_parameters_keep_the_argument_without_an_authored_location() {
    let error = MarkdownError::ParameterBinding { property: "prompt".into(), provided: "./absent.md".into(), reason: "the candidate cannot be read".into() };
    let records = classified(&error, "parameters/invalid-value");
    let event = records[0].user_event().unwrap();
    assert_eq!(event.facts().detail()["property"], "prompt");
    assert_eq!(event.facts().detail()["value"], "./absent.md");
    assert!(event.facts().location.is_none());
    assert_eq!(records[0].code, "dm.compose.parameter_binding");
}

#[test]
fn authored_expression_failure_keeps_span_excerpt_and_observed_input() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("doc.md");
    let text = "# Doc\n\n{{ 1 / 0 }}\n";
    std::fs::write(&path, text).unwrap();
    let options = ComposeOptions::new_with_context(ComposeContext::capture_for_content(dir.path(), text)).with_source_file(path.clone());
    let failure = Markdown::try_from(path.as_path()).unwrap()
        .compose_with_warnings(&crate::request_support::request_at(dir.path(), options)).unwrap_err();
    let records = classified(&failure.error, "expression/arguments/invalid-value");
    let record = &records[0];
    let event = record.user_event().unwrap();
    assert_eq!(record.code, "dm.expression.evaluation_failure");
    assert_eq!(event.facts().detail()["expression"], "1 / 0");
    assert_eq!(event.facts().location.as_ref().unwrap().line.unwrap().get(), 3);
    assert_eq!(record.source.as_ref().unwrap().file.as_ref(), Some(&path));
    assert!(record.span.is_some());
    assert_eq!(record.event.occurrence().unwrap().evidence().excerpt.as_ref().unwrap().text(), "{{ 1 / 0 }}");
}

#[test]
fn malformed_frontmatter_is_one_located_event_with_legacy_code() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("doc.md");
    std::fs::write(&path, "---\ntitle: [unclosed\n---\nbody\n").unwrap();
    let error = Markdown::try_from(path.as_path()).unwrap_err();
    let records = classified(&error, "frontmatter/malformed");
    assert_eq!(records.len(), 1);
    assert_eq!(records[0].code, "dm.frontmatter.yaml_parse");
    assert!(records[0].user_event().unwrap().facts().location.as_ref().unwrap().line.is_some());
}

#[test]
fn data_parser_failure_preserves_both_call_site_and_data_position() {
    let dir = TempDir::new().unwrap();
    std::fs::write(dir.path().join("data.json"), "{\"value\": }").unwrap();
    let path = dir.path().join("doc.md");
    let text = "{{ load_data('./data.json', '{ value: number }') }}\n";
    std::fs::write(&path, text).unwrap();
    let options = ComposeOptions::new_with_context(ComposeContext::capture_for_content(dir.path(), text)).with_source_file(path.clone());
    let failure = Markdown::try_from(path.as_path()).unwrap()
        .compose_with_warnings(&crate::request_support::request_at(dir.path(), options)).unwrap_err();
    let records = classified(&failure.error, "data/malformed");
    let record = &records[0];
    assert_eq!(record.source.as_ref().unwrap().file.as_ref(), Some(&path));
    assert!(record.data_location.as_ref().unwrap().file.ends_with("data.json"));
    assert!(record.data_location.as_ref().unwrap().line.is_some());
    assert_eq!(record.user_event().unwrap().facts().detail()["data_location"], serde_json::to_value(record.data_location.as_ref().unwrap()).unwrap());
    assert!(!failure.read_set.is_empty());
}

#[test]
fn routine_and_foreign_failures_do_not_acquire_a_document_classification() {
    let records = error_diagnostics(&std::fmt::Error);
    assert_eq!(records.len(), 1);
    assert!(records[0].user_event().is_none());
}

#[test]
fn call_binding_type_arity_and_ambiguous_verdicts_have_distinct_events() {
    use darkmatter::markdown::compose::expression::call_binding::{CallBindingError, CandidateFailure, SignatureProblem};
    for (binding, code) in [
        (CallBindingError::Type { function: "min".into(), candidates: vec![] }, "expression/arguments/invalid-type"),
        (CallBindingError::Arity { function: "min".into(), supplied: 0, candidates: vec![CandidateFailure { signature: "min(a: number, b: number): number".into(), problem: SignatureProblem::Arity { min: 2, max: Some(2), supplied: 0 } }] }, "expression/arguments/missing"),
        (CallBindingError::Arity { function: "one".into(), supplied: 2, candidates: vec![CandidateFailure { signature: "one(a: number): number".into(), problem: SignatureProblem::Arity { min: 1, max: Some(1), supplied: 2 } }] }, "expression/arguments/too-many"),
        (CallBindingError::AmbiguousOverload { function: "one".into(), exact: true, signatures: vec!["one(a: number): number".into(), "one(a: number): string".into()] }, "expression/arguments/ambiguous"),
    ] {
        let records = classified(&ExpressionError::Call(Box::new(binding)), code);
        assert!(records[0].user_event().unwrap().facts().detail()["name"].is_string());
    }
}

#[test]
fn transclusion_failure_discriminators_preserve_approval_cycle_and_target_facts() {
    use darkmatter::markdown::compose::TransclusionError;
    for (error, code) in [
        (TransclusionError::UnsupportedReferenceType { reference: "odd://value".into() }, "transclude/malformed-path"),
        (TransclusionError::MissingSourceContext { reference: "./input.md".into(), line: 3 }, "transclude/not-ready"),
        (TransclusionError::CycleDetected { chain: vec![] }, "transclude/cycle"),
        (TransclusionError::MaxDepthExceeded { max_depth: 10 }, "expression/runaway"),
        (TransclusionError::UrlExecutionDisabled { url: "https://example.com/doc.md".into() }, "transclude/not-approved/non-interactive"),
        (TransclusionError::RemoteNeedsApproval { url: "https://example.com/doc.md".into(), host: "example.com".into() }, "transclude/not-approved/non-interactive"),
        (TransclusionError::RemoteFetchFailed { url: "https://example.com/doc.md".into(), reason: "connection refused".into(), cause: darkmatter::markdown::compose::expression::RemoteCause::Provider, config: None }, "transclude/not-readable"),
        (TransclusionError::Relevel("would exceed H6".into()), "heading/invalid-value"),
    ] {
        let error = MarkdownError::from(error);
        classified(&error, code);
    }
}

#[test]
fn collection_failures_keep_source_kind_and_callback_cause() {
    use darkmatter::markdown::compose::collection_blocks::{CollectionError, CollectionKind, CollectionSite};
    use darkmatter::markdown::compose::expression::iteration::IterationPath;
    use darkmatter::markdown::SourceRef;
    let site = || CollectionSite { source: Box::new(SourceRef::Effective { rendered: "::map data".into(), origin_key: None }), iteration_path: IterationPath::empty() };
    for kind in [CollectionKind::Map, CollectionKind::Filter] {
        let error = MarkdownError::from(CollectionError::UntypedSource { site: site(), kind, reference: "data".into() });
        let records = classified(&error, "collection/untyped-source");
        assert_eq!(records[0].user_event().unwrap().facts().detail()["directive"], kind.opener());
    }
    for (error, code) in [
        (CollectionError::InvalidSource { site: site(), kind: CollectionKind::Map, reference: "data".into(), message: "not iterable".into(), actual_type: "number".into(), declared: false }, "collection/not-iterable"),
        (CollectionError::InvalidCallback { site: site(), message: "protected local name".into(), rule: darkmatter::markdown::compose::expression::CallbackRule::NotAccepted }, "expression/malformed"),
        (CollectionError::PatternMismatch { site: site(), message: "cannot destructure a number".into(),
            mismatch: darkmatter::markdown::compose::collection_blocks::PatternFailure { rule: darkmatter::markdown::compose::collection_blocks::PatternRule::NotAnObject, role: "callback", field: None, entry_type: Some("number".into()) } }, "collection/invalid-type"),
        (CollectionError::InvalidSortKey { site: site(), message: "sort key is boolean".into(), found: "boolean".into(), earlier: None }, "directive/invalid-option"),
        (CollectionError::CallbackFailed { site: site(), cause: Box::new(ExpressionError::UnknownFunction { name: "unknown_fn".into() }) }, "expression/unknown"),
    ] {
        classified(&MarkdownError::from(error), code);
    }
}

#[test]
fn typed_directive_structure_distinguishes_unopened_unclosed_and_malformed() {
    use biscuit_terminal::errors::SourceContext;
    use darkmatter::markdown::compose::page_blocks::PageBlockError;
    let dir = TempDir::new().unwrap();
    let ctx = || Box::new(SourceContext::new(dir.path().join("doc.md"), "doc.md".into(), "::block\nbody\n"));
    for (error, code) in [
        (PageBlockError::UnmatchedEnd { ctx: ctx(), line: 1, authored: None }, "directive/unopened"),
        (PageBlockError::UnterminatedBlock { ctx: ctx(), opening_line: 1, opening_text: "::block".into(), authored: None }, "directive/unclosed"),
        (PageBlockError::ParseDirective { failure: darkmatter::markdown::compose::directive_failure::DirectiveFailure::of(darkmatter::markdown::compose::directive_failure::DirectiveRule::Expected), ctx: ctx(), line: 1, message: "invalid option".into(), note: None, authored: None }, "directive/malformed"),
    ] {
        classified(&MarkdownError::from(error), code);
    }
}

#[test]
fn data_contract_and_option_splits_keep_the_invalid_authored_value() {
    use darkmatter::markdown::compose::expression::data::DataError;
    use std::sync::Arc;
    for (error, code) in [
        (DataError::NotAContainer { written: "string".into() }, "data/invalid-type"),
        (DataError::ThisImportRejected { written: "Local@this[]".into(), name: "Local".into() }, "data/not-allowed"),
        (DataError::InvalidOptions { key: "delimiter", reason: darkmatter::markdown::compose::expression::data::InvalidOption::InvalidDelimiter }, "data/invalid-option"),
    ] {
        classified(&ExpressionError::Data(Arc::new(error)), code);
    }
}

#[test]
fn style_warning_projector_preserves_typo_suggestion_and_skips_debug_notice() {
    use darkmatter::markdown::compose::report_diagnostics::document_events::style_warning;
    use darkmatter::style::{StyleDiagnostic, StyleOrigin, StyleSourceKind, StyleWarning, StyleWarningKind};
    let dir = TempDir::new().unwrap();
    let origin = StyleOrigin { kind: StyleSourceKind::Document, source: "doc.md".into(), path: "page.lft-margin".into(), written: "page.lft-margin".into(), span: None, context: biscuit_file::FileResolutionContext::new(dir.path().to_path_buf()) };
    for (kind, expected) in [
        (StyleWarningKind::UnknownKey, Some("style/unknown")),
        (StyleWarningKind::Deprecated { replacement: "page.margin-left".into() }, Some("style/deprecated")),
        (StyleWarningKind::KnownButInactive { sub_spec: 5 }, None),
    ] {
        let diagnostic = StyleDiagnostic { code: Some("dm.style.unknown_key"), warning: StyleWarning::new("style.page.lft-margin", kind).with_suggestion("page.margin-left"), origin: origin.clone() };
        let mut record = darkmatter::findings::Diagnostic::actionable("dm.style.unknown_key", Severity::Warning, "unknown style key", "correct the property");
        style_warning(&mut record, &diagnostic, true);
        match expected {
            Some(code) => {
                let event = record.user_event().unwrap();
                assert_eq!(event.facts().classification.as_str(), code);
                assert_eq!(event.facts().detail()["suggestions"], json!(["page.margin-left"]));
                assert_eq!(event.severity(), darkmatter::user_events::EventSeverity::Warn);
                assert!(!event.message().contains("could not be prepared"));
            }
            None => assert!(record.user_event().is_none()),
        }
    }
}

#[test]
fn file_read_failures_preserve_written_reference_function_and_discriminator() {
    use darkmatter::markdown::compose::expression::{FileReferenceDiagnostic, FileRefFailure};
    let dir = TempDir::new().unwrap();
    for (kind, code) in [
        (FileRefFailure::Malformed, "transclude/malformed-path"),
        (FileRefFailure::NotFound, "transclude/missing-file"),
        (FileRefFailure::FoundElsewhere, "transclude/missing-file"),
        (FileRefFailure::RemoteNotEnabled, "transclude/not-approved/non-interactive"),
        (FileRefFailure::RemoteDenied, "transclude/not-approved/rejected"),
        (FileRefFailure::RemoteNeedsApproval, "transclude/not-approved/non-interactive"),
    ] {
        let error = ExpressionError::FileReference(FileReferenceDiagnostic { function: "load_markdown", reference: "./input.md".into(), kind, cwd: dir.path().to_path_buf(), fallback_dir: None, source: None, caller: None });
        let records = classified(&error, code);
        let event = records[0].user_event().unwrap();
        assert_eq!(event.facts().detail()["reference"], "./input.md");
        assert_eq!(event.facts().detail()["reason"], kind.as_str());
        assert_eq!(records[0].reference_details.as_ref().unwrap().reference.as_deref(), Some("./input.md"));
    }
}

#[test]
fn condition_parse_and_evaluation_use_expression_categories_with_condition_site() {
    use biscuit_terminal::errors::SourceContext;
    use darkmatter::markdown::compose::conditions::ConditionError;
    use darkmatter::markdown::compose::page_blocks::PageBlockError;
    let dir = TempDir::new().unwrap();
    let ctx = || Box::new(SourceContext::new(dir.path().join("doc.md"), "doc.md".into(), "::block when=\"true )\"\nbody\n::end-block\n"));
    for (condition, code) in [
        (ConditionError::Parse { failure: darkmatter::markdown::compose::expression::SyntaxFailure::of(darkmatter::markdown::compose::expression::SyntaxRule::UnexpectedToken), ctx: ctx(), expr: "true )".into(), line: 1, message: "unexpected closing parenthesis".into(), span: 5..6, authored: None }, "expression/malformed"),
        (ConditionError::Eval { ctx: ctx(), expr: "minn(1)".into(), line: 1, cause: Box::new(ExpressionError::UnknownFunction { name: "minn".into() }), authored: None }, "expression/unknown"),
    ] {
        let error = MarkdownError::from(PageBlockError::from(condition));
        let records = classified(&error, code);
        assert_eq!(records[0].user_event().unwrap().facts().detail()["via"], "condition");
    }
}

#[test]
fn toc_and_file_listing_options_retain_the_bad_option_and_value() {
    use darkmatter::markdown::compose::{TocLinkingError, FileLinksError};
    let toc = [
        TocLinkingError::InvalidCleanupService { service: "unknown".into(), line: 1, document: None, authored: None },
        TocLinkingError::InvalidLevel { level: "h9".into(), line: 1, document: None, authored: None },
        TocLinkingError::InvalidGlob { pattern: "[".into(), line: 1, message: "unclosed class".into(), document: None, authored: None },
    ];
    for error in toc {
        let records = classified(&MarkdownError::from(error), "directive/invalid-option");
        let event = records[0].user_event().unwrap();
        assert_eq!(event.facts().detail()["directive"], "toc-linking");
        assert!(event.facts().detail()["option"].is_string());
        assert!(event.facts().detail()["value"].is_string());
    }
    let error = FileLinksError::InvalidDepth { value: "-1".into(), line: 1, document: None, authored: None };
    let records = classified(&MarkdownError::from(error), "directive/invalid-option");
    assert_eq!(records[0].user_event().unwrap().facts().detail()["option"], "depth");
    assert_eq!(records[0].user_event().unwrap().facts().detail()["value"], "-1");
}

#[test]
fn data_row_shape_and_unsupported_format_have_independent_classifications() {
    use darkmatter::markdown::compose::expression::data::{DataError, DataSourceIdentity, RowShapeConflict};
    use std::sync::Arc;
    let dir = TempDir::new().unwrap();
    for error in [
        DataError::RowShapeConflict { written: "number[]".into(), conflict: RowShapeConflict::NotARow { element: "number".into() } },
        DataError::RowShapeConflict { written: "null".into(), conflict: RowShapeConflict::NoRowMode },
    ] {
        classified(&ExpressionError::Data(Arc::new(error)), "data/ambiguous");
    }
    for extension in [None, Some("abc".to_string())] {
        let error = DataError::UnsupportedFormat { identity: DataSourceIdentity::Local(dir.path().join("data.abc")), extension };
        classified(&ExpressionError::Data(Arc::new(error)), "data/unsupported");
    }
}

#[test]
fn data_contract_multi_problem_entries_keep_validation_order_and_locations() {
    let dir = TempDir::new().unwrap();
    std::fs::write(dir.path().join("data.json"), "[{\"value\":\"wrong\"},{\"value\":false}]").unwrap();
    let path = dir.path().join("doc.md");
    let text = "{{ load_data('./data.json', '{ value: number }[]') }}\n";
    std::fs::write(&path, text).unwrap();
    let options = ComposeOptions::new_with_context(ComposeContext::capture_for_content(dir.path(), text)).with_source_file(path);
    let failure = Markdown::try_from(dir.path().join("doc.md").as_path()).unwrap()
        .compose_with_warnings(&crate::request_support::request_at(dir.path(), options)).unwrap_err();
    let records = classified(&failure.error, "data/invalid-type");
    assert_eq!(records.len(), 2);
    assert_eq!(records.iter().map(|record| record.data_location.as_ref().unwrap().pointer.as_deref().unwrap()).collect::<Vec<_>>(), ["/0/value", "/1/value"]);
    assert!(records[0].data_location.as_ref().unwrap().column < records[1].data_location.as_ref().unwrap().column);
}

#[test]
fn static_arity_uses_the_binders_bounds_before_any_argument_is_evaluated() {
    use darkmatter::markdown::compose::expression::call_check::check_call;
    use darkmatter::markdown::compose::report_diagnostics::document_events::call;
    let check = check_call("min", &[], 0..5, vec![]).unwrap();
    assert_eq!(check.rejection_message(), check.findings()[0].message, "capturing bounds preserves the existing arity message");
    let mut record = check.rejection_diagnostic().unwrap().at(None, None);
    call(&mut record, &check, None, false);
    let event = record.user_event().unwrap();
    assert_eq!(event.facts().classification.as_str(), "expression/arguments/missing");
    assert_eq!(event.facts().detail()["argument_count"], 0);
    assert_eq!(event.facts().detail()["certain"], false);
}

#[test]
fn raw_reference_failures_and_preserved_directive_causes_keep_their_categories() {
    use darkmatter::markdown::reference::ReferenceError;
    use darkmatter::markdown::compose::TransclusionError;
    for (error, code) in [
        (ReferenceError::MissingSourceContext { reference: "./input.md".into(), line: 2 }, "transclude/not-ready"),
        (ReferenceError::FileReference(biscuit_file::FileReferenceError::RemoteNotLocal("https://example.com/doc.md".into())), "transclude/not-approved/non-interactive"),
        (ReferenceError::FileReference(biscuit_file::FileReferenceError::InvalidUrl("https://".into())), "transclude/malformed-url"),
        (ReferenceError::Io(std::io::Error::new(std::io::ErrorKind::PermissionDenied, "access denied")), "transclude/not-readable"),
        (ReferenceError::DirectiveFailure(Box::new(TransclusionError::CycleDetected { chain: vec![] })), "transclude/cycle"),
    ] {
        let records = classified(&error, code);
        assert_eq!(records[0].message, error.to_string());
    }
}

#[test]
fn raw_data_failure_has_the_same_event_as_its_expression_wrapper() {
    use darkmatter::markdown::compose::expression::data::DataError;
    let error = DataError::InvalidOptions { key: "format", reason: darkmatter::markdown::compose::expression::data::InvalidOption::UnknownFormat { name: "xlsx".into() } };
    let records = classified(&error, "data/invalid-option");
    assert_eq!(records[0].code, "dm.data.invalid_options");
    assert_eq!(records[0].user_event().unwrap().facts().detail()["option"], "format");
}

#[test]
fn file_listing_glob_distinguishes_bad_syntax_forbidden_scope_and_io() {
    use std::sync::Arc;
    use biscuit_file::GlobReferenceError;
    use darkmatter::markdown::compose::FileLinksError;
    let dir = TempDir::new().unwrap();
    for (source, code) in [
        (GlobReferenceError::InvalidGlob { pattern: "[".into(), message: "unclosed class".into() }, "directive/invalid-option"),
        (GlobReferenceError::NoPositivePattern, "directive/invalid-option"),
        (GlobReferenceError::RelativeTreeEscape { pattern: "../*.md".into(), base_dir: dir.path().to_path_buf(), candidate: dir.path().join("..") }, "directive/not-allowed"),
        (GlobReferenceError::OutsideRepository { pattern: "&*.md".into(), sigil: '&', reference_cwd: dir.path().to_path_buf() }, "directive/not-allowed"),
        (GlobReferenceError::Io { path: dir.path().to_path_buf(), source: std::io::Error::new(std::io::ErrorKind::PermissionDenied, "access denied") }, "transclude/not-readable"),
    ] {
        let error = FileLinksError::GlobReference { line: 1, source: Arc::new(source), document: None, authored: None };
        let records = classified(&MarkdownError::from(error), code);
        assert_eq!(records[0].user_event().unwrap().facts().detail()["option"], "glob");
    }
}

#[test]
fn style_problem_codes_keep_each_admission_verdict_and_canonical_property() {
    use darkmatter::markdown::compose::report_diagnostics::document_events::style_problem;
    use darkmatter::style::layer;
    for (legacy, code) in [
        (layer::STYLE_INVALID_VALUE_CODE, "style/invalid-value"),
        (layer::STYLE_INVALID_SETTER_CODE, "style/invalid-value"),
        (layer::STYLE_CONFLICT_CODE, "style/conflict"),
        (layer::STYLE_EMPTY_FILE_CODE, "style/empty"),
        (layer::STYLE_INVALID_ROOT_CODE, "style/invalid-type"),
        ("dm.style.unknown_key", "style/unknown"),
        ("dm.style.deprecated", "style/deprecated"),
        (simplified_schema::SCHEMA_TYPE_MISMATCH_CODE, "parameters/invalid-type"),
        (simplified_schema::SCHEMA_MISSING_REQUIRED_CODE, "parameters/missing"),
        (simplified_schema::SCHEMA_UNKNOWN_KEY_CODE, "parameters/unknown"),
        (simplified_schema::SCHEMA_REMOVED_KEY_CODE, "parameters/removed"),
        (simplified_schema::SCHEMA_INVALID_FILE_REFERENCE_CODE, "parameters/malformed-path"),
        (simplified_schema::SCHEMA_CONSTRAINT_CODE, "parameters/invalid-value"),
    ] {
        let problem = darkmatter::style::StyleProblem { code: legacy, message: "the value was refused".into(), path: "page.margin-left".into(), origin: None, suggestion: None, kind: Default::default() };
        let mut record = darkmatter::findings::Diagnostic::actionable(legacy, Severity::Error, problem.message.clone(), "correct the property");
        style_problem(&mut record, &problem, true);
        let event = record.user_event().unwrap();
        assert_eq!(event.facts().classification.as_str(), code);
        assert_eq!(event.facts().detail()["property"], "style.page.margin-left");
        assert!(!event.message().contains("could not be prepared"));
    }
}

#[test]
fn invalid_data_contract_keeps_the_typed_schema_cause_in_raw_and_wrapped_paths() {
    use darkmatter::markdown::compose::expression::data::DataError;
    use std::sync::Arc;
    let source = Arc::new(simplified_schema::SchemaError::Convert { property: "contract".into(), message: "cannot be lowered".into(), cause: None });
    let data = DataError::ContractSchema { written: "bad".into(), source };
    classified(&data, "schema/malformed");
    classified(&ExpressionError::Data(Arc::new(data)), "schema/malformed");
}

#[test]
fn placement_refresh_preserves_observation_time_cause_and_unchanged_finished_identity() {
    use std::sync::Arc;
    use darkmatter::findings::{Diagnostic, DiagnosticSource};
    use darkmatter::user_events::{EventFacts, EventOrigin, EventDisposition, EventSeverity};
    use darkmatter::user_events::catalog::EventOccurrence;
    use darkmatter::user_events::document::{attach, refresh};

    let dir = TempDir::new().unwrap();
    let mut record = Diagnostic::actionable("dm.schema.prepare", Severity::Error, "invalid schema", "correct the schema");
    attach(&mut record, "schema/malformed", json!({"reason": "invalid declaration"}), true);
    let mut cause = EventFacts::new("expression/malformed".parse().unwrap(), json!({"reason": "unexpected token"}), EventSeverity::Error, chrono::Utc::now()).unwrap();
    cause.origin = Some(EventOrigin::Author);
    cause.disposition = Some(EventDisposition::Correctable);
    record.event = record.event.occurrence().unwrap().clone().with_cause(EventOccurrence::new(cause).unwrap()).into();
    let original = record.user_event().unwrap();
    refresh(&mut record);
    assert!(Arc::ptr_eq(&original, &record.user_event().unwrap()));

    record.source = Some(DiagnosticSource::at(Some(dir.path().join("doc.md")), 4, 3));
    record.notes.push("the enclosing expression supplies the primary location".into());
    record.display.notes.push("failure: no-match".into());
    refresh(&mut record);
    let placed = record.user_event().unwrap();
    assert_eq!(placed.facts().at, original.facts().at);
    assert_eq!(placed.facts().classification, original.facts().classification);
    assert_eq!(serde_json::to_value(&placed.cause).unwrap(), serde_json::to_value(&original.cause).unwrap());
    assert_eq!(placed.facts().location.as_ref().unwrap().line.unwrap().get(), 4);
    // Display evidence added with the placement is kept; the record's own hint and notes never are.
    assert_eq!(record.event.occurrence().unwrap().evidence().notes, ["failure: no-match"]);
    let entry = darkmatter::user_events::presentation::LogEntry::new(record.event.occurrence().unwrap(), Some(dir.path())).plain();
    assert!(entry.contains("failure: no-match"), "{entry}");
    assert!(!entry.contains("enclosing expression") && !entry.contains("correct the schema"), "{entry}");
    refresh(&mut record);
    assert!(Arc::ptr_eq(&placed, &record.user_event().unwrap()));
}

#[test]
fn reference_section_shape_keeps_the_typed_value_verdict_and_legacy_parse_family() {
    let dir = TempDir::new().unwrap();
    for value in ["null", "123", "[valid, 123]"] {
        let path = dir.path().join("doc.md");
        let text = format!("---\nprologue: {value}\n---\nbody\n");
        std::fs::write(&path, &text).unwrap();
        let markdown = Markdown::try_from(path.as_path()).unwrap();
        let options = ComposeOptions::new_with_context(ComposeContext::capture_for_content(dir.path(), &text)).with_source_file(path.clone());
        let error = markdown.transclusions_with_options(&crate::request_support::request_at(dir.path(), options)).unwrap_err();
        let records = classified(&error, "parameters/invalid-type");
        assert_eq!(records[0].code, "dm.directive.parse_failure");
        assert_eq!(records[0].user_event().unwrap().facts().detail()["property"], "prologue");
        assert!(records[0].message.contains("Failed to parse directive in"));
        assert!(records[0].message.ends_with("Frontmatter 'prologue' must be a string or array of strings"));
    }
}

#[test]
fn supporting_notes_added_after_capture_retain_public_context_and_delivery_identity() {
    use darkmatter::findings::{Diagnostic, Severity};
    let mut record = Diagnostic::actionable("dm.schema.missing_required", Severity::Error, "missing", "supply topic");
    darkmatter::user_events::document::attach(&mut record, "parameters/missing", serde_json::json!({"reason":"missing", "property":"topic"}), true);
    let original = record.event.occurrence().unwrap().clone();
    let before = serde_json::to_value(original.finished()).unwrap();
    let record = record.with_note("a real run stops here: autocomplete requires an interactive terminal")
        .with_display_note("property: topic");
    let after = serde_json::to_value(&record).unwrap();
    assert_eq!(after, before, "supporting context changes nothing published");
    assert_eq!(after["at"], before["at"]);
    assert_eq!(after["code"], before["code"]);
    assert!(std::sync::Arc::ptr_eq(&original.finished(), &record.user_event().unwrap()));
    for retired in ["notes", "hint"] {
        assert!(after["detail"].get(retired).is_none(), "{after:#}");
    }
    // Only the display note is evidence: the record's hint and late note are not.
    let occurrence = record.event.occurrence().unwrap();
    assert_eq!(occurrence.evidence().notes, ["property: topic"]);
    let entry = darkmatter::user_events::presentation::LogEntry::new(occurrence, None).plain();
    assert!(entry.contains("property: topic"), "{entry}");
    assert!(!entry.contains("interactive terminal") && !entry.contains("supply topic"), "{entry}");
    assert!(original.claim_terminal_delivery());
    assert!(!record.event.occurrence().unwrap().claim_terminal_delivery());
}
