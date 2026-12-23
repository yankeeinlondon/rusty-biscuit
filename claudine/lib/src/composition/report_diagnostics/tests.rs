use std::path::{Path, PathBuf};

use darkmatter::findings::{DiagnosticExcerpt, DiagnosticSource, Severity, Trail};
use darkmatter::markdown::MarkdownError;
use darkmatter::markdown::compose::expression::ExpressionError;
use simplified_schema::{ValidationProblem, ValidationProblemCode};
use simplified_schema::yaml_documents::locating_problem;

use super::*;
use crate::composition::{
    CompositionError, DroppedOptional, DroppedOptionalSource, DroppedOptionalStage, FrontmatterExcerpt,
    MissingProperty, SequenceMissingPropertiesEntry, SequenceMissingSubject, SequenceSite,
};

fn document() -> PathBuf {
    PathBuf::from("/work/doc.md")
}

fn parse_failure() -> MarkdownError {
    MarkdownError::Interpolation {
        key: None,
        expression: "upper(name".to_string(),
        source: Box::new(darkmatter::markdown::SourceRef::Effective {
            rendered: "upper(name".to_string(),
            origin_key: None,
        }),
        cause: Box::new(ExpressionError::Parse("Expected ')'".into())),
    }
}

fn missing(name: &str, label: Option<&str>) -> MissingProperty {
    MissingProperty {
        name: name.to_string(),
        type_label: label.map(str::to_string),
        description: None,
        interactive_shape: None,
    }
}

#[test]
fn a_transparent_wrapper_reports_the_failure_it_presents() {
    let inner = CompositionError::PromptPropertyWrongType("number".into());
    let wrapped = CompositionError::WithFrontmatter {
        inner: Box::new(CompositionError::PromptPropertyWrongType("number".into())),
        excerpt: FrontmatterExcerpt::capture_line("---\nprompt: 3\n---\n", 2, false).expect("an excerpt of line 2"),
    };
    let path = document();
    let context = ReportContext::for_document(Some(&path));
    let direct = failure_diagnostics(&inner, &context);
    let presented = failure_diagnostics(&wrapped, &context);

    assert_eq!(presented[0].code, direct[0].code);
    assert_eq!(presented[0].message, direct[0].message);
    assert_eq!(presented[0].hint, direct[0].hint);
    let [record] = presented.as_slice() else { panic!("one record: {presented:?}") };
    assert_eq!(record.code, ValidationProblemCode::TypeMismatch.diagnostic_code());
    assert_eq!(record.actual_type.as_deref(), Some("number"));
    assert_eq!(record.source, Some(DiagnosticSource { line: Some(2), ..DiagnosticSource::file_only(Some(path.clone())) }));
    assert_eq!(record.excerpt().map(DiagnosticExcerpt::text), Some("prompt: 3"));
    assert_eq!(record.hint.as_deref(), Some("write a string such as `prompt: Review this draft.`"));
}

#[test]
fn a_typed_wrapper_of_a_darkmatter_failure_reports_darkmatters_record() {
    let error = CompositionError::ComposeFailed(parse_failure());
    let path = document();
    let trail = Trail::host("task", "write", "sequence[0]");
    let records = failure_diagnostics(&error, &ReportContext::for_document(Some(&path)).with_trail(trail.clone()));

    let [record] = records.as_slice() else { panic!("one record: {records:?}") };
    assert_eq!(record.code, "dm.expression.parse_failure", "Darkmatter's specific code, not Claudine's");
    assert_eq!(record.severity, Severity::Error);
    assert!(record.message.contains("upper(name"), "{}", record.message);
    assert_eq!(record.trail, trail, "the caller's task context is kept");
    assert_eq!(record.source.as_ref().and_then(|source| source.file.as_deref()), Some(path.as_path()));
}

#[test]
fn a_multi_problem_schema_failure_is_one_record_per_problem_in_order() {
    let problem = |path: &str, code: ValidationProblemCode, message: &str| ValidationProblem {
        code,
        hint: Some(format!("fix {path}")),
        message: message.to_string(),
        ..locating_problem(&[path.trim_start_matches('/').to_string()])
    };
    let error = CompositionError::SchemaValidation {
        source_path: document(),
        message: "frontmatter did not satisfy the schema".into(),
        problems: vec!["/count".into(), "/topic".into()],
        violations: vec![
            problem("/count", ValidationProblemCode::TypeMismatch, "\"abc\" is not of type \"number\""),
            problem("/topic", ValidationProblemCode::MissingRequired, "`topic` is required"),
        ],
        failures: Vec::new(),
    };
    let records = failure_diagnostics(&error, &ReportContext::default());

    let summary: Vec<_> = records.iter().map(|record| (record.code.as_str(), record.message.as_str(), record.hint.as_deref())).collect();
    assert_eq!(
        summary,
        [
            ("dm.schema.type_mismatch", "\"abc\" is not of type \"number\"", Some("fix /count")),
            ("dm.schema.missing_required", "`topic` is required", Some("fix /topic")),
        ]
    );
    assert_eq!(records[0].display.notes, ["property: /count"]);
    assert_eq!(records[1].display.notes, ["property: /topic"]);
    for record in &records {
        assert_eq!(record.source, Some(DiagnosticSource::file_only(Some(document()))), "the validator's positions count the frontmatter, not the document");
    }
}

#[test]
fn a_raw_schema_missing_input_is_named_by_its_pointer_without_type() {
    let error = CompositionError::MissingProperties {
        source_path: document(),
        missing: Vec::new(),
        frontmatter_description: None,
        pointer_paths: vec!["/topic".into(), "/owner/name".into()],
    };
    let records = failure_diagnostics(&error, &ReportContext::default());

    let messages: Vec<_> = records.iter().map(|record| record.message.as_str()).collect();
    assert_eq!(
        messages,
        [
            "`topic` is required and has no value; a non-interactive run fails here",
            "`owner.name` is required and has no value; a non-interactive run fails here",
        ]
    );
    assert!(records.iter().all(|record| record.code == MISSING_INPUT && record.severity == Severity::Error));
    assert_eq!(records[0].hint.as_deref(), Some("pass `topic=<value>` after the file, or give it a default"));
}

#[test]
fn a_typed_missing_input_matches_the_dry_runs_record_for_the_same_facts() {
    let property = missing("topic", Some("string"));
    let live = failure_diagnostics(
        &CompositionError::MissingProperties {
            source_path: document(),
            missing: vec![property.clone()],
            frontmatter_description: None,
            pointer_paths: Vec::new(),
        },
        &ReportContext::default(),
    );
    let dry = missing_property_diagnostic(&property, Severity::Error, &document(), missing_input_hint("topic"));
    assert_eq!(live, [dry]);
    assert_eq!(live[0].message, "`topic` (string) is required and has no value; a non-interactive run fails here");
    let event = serde_json::to_value(&live[0]).unwrap();
    assert_eq!(event["code"], "parameters/missing");
    assert_eq!(event["detail"]["expected_type"], "string");
    assert!(event["message"].as_str().unwrap().contains("topic"));
    assert!(event["message"].as_str().unwrap().contains("(string)"));
}

#[test]
fn a_sequence_missing_input_keeps_owner_order() {
    let error = CompositionError::SequenceMissingProperties {
        failures: vec![
            SequenceMissingPropertiesEntry {
                subject: SequenceMissingSubject::Step { number: 1, name: "write".into() },
                source_path: PathBuf::from("/work/write.md"),
                missing: vec![missing("topic", Some("string"))],
                frontmatter_description: None,
                pointer_paths: Vec::new(),
            },
            SequenceMissingPropertiesEntry {
                subject: SequenceMissingSubject::Document { property: String::new() },
                source_path: PathBuf::from("/work/seq.yaml"),
                missing: vec![missing("owner", None)],
                frontmatter_description: None,
                pointer_paths: Vec::new(),
            },
        ],
        failure_count: 2,
        site: Box::new(SequenceSite::unlocated()),
    };
    let records = failure_diagnostics(&error, &ReportContext::default());
    let files: Vec<_> = records.iter().filter_map(|record| record.source.as_ref()?.file.clone()).collect();
    assert_eq!(files, [PathBuf::from("/work/write.md"), PathBuf::from("/work/seq.yaml")]);
}

#[test]
fn a_supplied_prompt_value_names_its_supplier_and_shows_no_excerpt_of_the_document() {
    let path = document();
    let supplier = DiagnosticSource::file_only(Some(PathBuf::from("/work/seq.yaml")));
    let authored = DiagnosticSource::at(Some(path.clone()), 2, 9);
    let context = ReportContext {
        supplied: Some(supplier.clone()),
        ..ReportContext::for_document(Some(&path)).with_source(
            Some(authored.clone()),
            Some(DiagnosticExcerpt::of_line(Some(path.clone()), "prompt: 3", 2, Some(9), Some(8))),
        )
    };
    let records = failure_diagnostics(&CompositionError::PromptPropertyWrongType("number".into()), &context);
    let [record] = records.as_slice() else { panic!("one record: {records:?}") };
    assert_eq!(record.source, Some(supplier));
    assert!(record.excerpt().is_none(), "the document's line holds the displaced value");

    // The document's own value is located at its token, with its line.
    let context = ReportContext { supplied: None, ..context };
    let records = failure_diagnostics(&CompositionError::PromptPropertyWrongType("number".into()), &context);
    assert_eq!(records[0].source, Some(authored));
    assert_eq!(records[0].excerpt().map(DiagnosticExcerpt::text), Some("prompt: 3"));
}

#[test]
fn an_untyped_failure_is_a_defect_and_a_typed_one_keeps_its_claudine_code() {
    #[derive(Debug)]
    struct Untyped;
    impl std::fmt::Display for Untyped {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("boom")
        }
    }
    impl std::error::Error for Untyped {}
    let untyped = Untyped;
    let records = failure_diagnostics(&untyped, &ReportContext::default());
    assert_eq!(records[0].code, INTERNAL_BUG);
    assert_eq!(records[0].hint.as_deref(), Some(BUG_HINT));

    let typed = CompositionError::FileNotFound("missing.md".into());
    let records = failure_diagnostics(&typed, &ReportContext::default());
    assert_eq!(records[0].code, "composition.invalid_file_reference");
}

#[test]
fn a_dropped_value_is_located_only_when_the_document_wrote_it() {
    let path = document();
    let mut drop = DroppedOptional {
        property: "count".into(),
        source: DroppedOptionalSource::Frontmatter,
        stage: DroppedOptionalStage::PreValidation,
        reason: "\"abc\" is not of type \"number\"".into(),
        code: simplified_schema::ValidationProblemCode::TypeMismatch,
        pointer: None, offending_properties: Vec::new(), suggestion: None, replacement: None, keyword: None, file_reference: None,
    };
    let authored = DiagnosticSource::at(Some(path.clone()), 5, 8);
    let excerpt = DiagnosticExcerpt::of_line(Some(path.clone()), "count: abc", 5, Some(8), Some(7));
    let record = dropped_optional_diagnostic(&path, &drop, Some((authored.clone(), Some(excerpt.clone()))));
    assert_eq!(record.code, OPTIONAL_DROPPED);
    assert_eq!(record.severity, Severity::Warning);
    assert_eq!(record.source, Some(authored.clone()));
    assert_eq!(record.excerpt().map(DiagnosticExcerpt::text), Some("count: abc"));
    assert_eq!(record.hint.as_deref(), Some("give `count` a value its schema accepts, or remove it"));
    assert!(record.display.notes.is_empty(), "the template words the drop: {:?}", record.display.notes);
    let occurrence = record.event.occurrence().expect("classified");
    assert_eq!(occurrence.facts().detail()["stage"], "pre_validation");
    let message = occurrence.finished().message().replace('\\', "");
    assert!(message.contains("The run discarded this optional value and goes on without it."), "{message}");
    assert!(message.contains("It was discarded when the launch checked the document against its schema."), "{message}");

    drop.source = DroppedOptionalSource::Override;
    let record = dropped_optional_diagnostic(&path, &drop, Some((authored, Some(excerpt))));
    assert_eq!(record.source, Some(DiagnosticSource::file_only(Some(path.clone()))));
    assert!(record.excerpt().is_none());
    assert_eq!(Path::new("/work/doc.md"), path);
}

#[test]
fn a_dropped_unreadable_file_reference_sends_typed_facts_its_template_words() {
    let drop = DroppedOptional {
        property: "notes".into(),
        source: DroppedOptionalSource::Frontmatter,
        stage: DroppedOptionalStage::PreValidation,
        reason: "could not read ./notes.md".into(),
        code: simplified_schema::ValidationProblemCode::InvalidFileReference,
        pointer: None, offending_properties: Vec::new(), suggestion: None, replacement: None, keyword: None, file_reference: Some(simplified_schema::FileReferenceDiagnostic::ResolutionFailed {
            raw: "./notes.md".into(), failure: biscuit_file::ResolutionFailure::Io,
        }),
    };
    let record = dropped_optional_diagnostic(&document(), &drop, None);
    let occurrence = record.event.occurrence().expect("classified");
    assert_eq!(occurrence.facts().classification.as_str(), "system/file/not-readable");
    darkmatter::user_events::producer_contracts::check_occurrence("claudine.report_diagnostics.runtime", occurrence)
        .unwrap_or_else(|mismatch| panic!("{mismatch}"));
    let detail = occurrence.facts().detail();
    assert_eq!((&detail["reason"], &detail["consequence"], &detail["reference"]), (&"invalid_file_reference".into(), &"dropped".into(), &"./notes.md".into()));
    let message = occurrence.finished().message().replace('\\', "");
    assert!(message.contains("`notes` names `./notes.md`, which could not be read."), "{message}");
    assert!(message.contains("The property is optional, so it was left unset and the run continued."), "{message}");
    assert!(!message.contains("dropped optional schema property"), "{message}");
    assert!(message.contains("It was discarded when the launch checked the document against its schema."), "{message}");
}

/// A drop caused by a member of the value: `property` is the value the run
/// discarded, and the member that failed travels beside it with the
/// validator's operands, so the message accuses the member, never the value.
#[test]
fn a_dropped_value_names_the_member_that_failed_and_the_value_discarded() {
    use darkmatter::user_events::producer_contracts::check_occurrence;
    use simplified_schema::{FileReferenceDiagnostic, ValidationProblemCode};
    let drop = |code, pointer: &str| DroppedOptional {
        property: "settings".into(),
        source: DroppedOptionalSource::Override,
        stage: DroppedOptionalStage::Composition,
        reason: "native words".into(),
        code,
        pointer: Some(pointer.into()), offending_properties: Vec::new(), suggestion: None, replacement: None,
        keyword: None, file_reference: None,
    };
    let reference = |code, reference| DroppedOptional { file_reference: Some(reference), ..drop(code, "/settings/source") };
    let file = ValidationProblemCode::InvalidFileReference;
    /// A drop, its code and title, the facts and sentences it must carry,
    /// and the sentence that wrongly blames the whole value.
    type Case = (DroppedOptional, &'static str, &'static str, serde_json::Value, &'static [&'static str], &'static str);
    let cases: [Case; 6] = [
        (
            DroppedOptional { offending_properties: vec!["keeep".into()], suggestion: Some("keep".into()), ..drop(ValidationProblemCode::UnknownKey, "/settings/keeep") },
            "parameters/unknown", "Unknown Parameter: /settings/keeep",
            serde_json::json!({"reason": "unknown_key", "pointer": "/settings/keeep", "offending_properties": ["keeep"], "suggestions": ["keep"]}),
            &["`/settings/keeep` is not a key the schema declares inside `settings`.", "Did you mean:\n\n- `keep`",
                "The run discarded the optional `settings` value that holds it and goes on without it."],
            "`settings` is not a key its schema declares",
        ),
        (
            DroppedOptional { offending_properties: vec!["legacy".into()], replacement: Some("use keep instead".into()), ..drop(ValidationProblemCode::RemovedKey, "/settings/legacy") },
            "parameters/removed", "Removed Parameter: /settings/legacy",
            serde_json::json!({"reason": "removed_key", "pointer": "/settings/legacy", "replacement": "use keep instead"}),
            &["`/settings/legacy` has been removed from this schema.", "The schema says to use instead: use keep instead",
                "The run discarded the optional `settings` value that holds it and goes on without it."],
            "`settings` has been removed",
        ),
        (
            drop(ValidationProblemCode::MissingRequired, "/settings/keep"),
            "parameters/missing", "Missing Parameter: /settings/keep",
            serde_json::json!({"reason": "missing_required", "pointer": "/settings/keep"}),
            &["The schema requires `/settings/keep`, but no value was given for it.",
                "The run discarded the optional `settings` value that lacks it and goes on without it."],
            "The schema requires `settings`",
        ),
        (
            reference(file, FileReferenceDiagnostic::InvalidSyntax { raw: "https://x y".into() }),
            "parameters/malformed-path", "Malformed Path for Parameter: /settings/source",
            serde_json::json!({"reason": "invalid_file_reference", "pointer": "/settings/source", "reference": "https://x y"}),
            &["`/settings/source` names `https://x y`, which cannot be used as a file",
                "The run discarded the optional `settings` value that holds it and goes on without it."],
            "`settings` names",
        ),
        (
            reference(file, FileReferenceDiagnostic::NoMatch { raw: "./nope.md".into(), resolved_from: None }),
            "parameters/missing-file", "Missing File for Parameter: /settings/source",
            serde_json::json!({"reason": "invalid_file_reference", "pointer": "/settings/source", "reference": "./nope.md", "failure": "no-match"}),
            &["`/settings/source` names `./nope.md`, and no file exists there",
                "The run discarded the optional `settings` value that holds it and goes on without it."],
            "`settings` names",
        ),
        (
            reference(file, FileReferenceDiagnostic::ResolutionFailed { raw: "./notes.md".into(), failure: biscuit_file::ResolutionFailure::Io }),
            "system/file/not-readable", "File Could Not Be Read: ./notes.md",
            serde_json::json!({"reason": "invalid_file_reference", "pointer": "/settings/source", "reference": "./notes.md"}),
            &["`/settings/source` names `./notes.md`, which could not be read.",
                "`settings`, the property that holds it, is optional, so it was left unset and the run continued."],
            "`settings` names",
        ),
    ];
    for (drop, code, title, facts, sentences, accusation) in cases {
        let record = dropped_optional_diagnostic(&document(), &drop, None);
        let occurrence = record.event.occurrence().expect("classified");
        assert_eq!(occurrence.facts().classification.as_str(), code);
        let contract = if code.starts_with("system/") { "claudine.report_diagnostics.runtime" } else { "claudine.report_diagnostics" };
        check_occurrence(contract, occurrence).unwrap_or_else(|mismatch| panic!("{code}: {mismatch}"));
        let detail = occurrence.facts().detail();
        assert_eq!((&detail["property"], &detail["consequence"], &detail["stage"], &detail["via"]),
            (&"settings".into(), &"dropped".into(), &"composition".into(), &"caller".into()), "{code}: {detail:#}");
        for (name, expected) in facts.as_object().unwrap() {
            assert_eq!(&detail[name], expected, "{code}: `{name}` in {detail:#}");
        }
        let event = occurrence.finished();
        assert_eq!(event.title(), title);
        let message = event.message().replace('\\', "");
        for sentence in sentences {
            assert!(message.contains(sentence), "{code}: `{sentence}` in {message}");
        }
        assert!(!message.contains(accusation) && !message.contains("native words"), "{code}: {message}");
        assert!(message.contains("It was discarded while the document was composed.") && message.contains(" the caller."), "{code}: {message}");
    }
}

/// An unknown key's operands are sent for that code alone, and a removed
/// key's replacement only when the schema author wrote one.
#[test]
fn a_dropped_value_sends_only_the_operands_its_problem_has() {
    let drop = DroppedOptional {
        property: "config".into(),
        source: DroppedOptionalSource::Frontmatter,
        stage: DroppedOptionalStage::PreValidation,
        reason: "\"big\" is not of type \"number\"".into(),
        code: simplified_schema::ValidationProblemCode::TypeMismatch,
        pointer: Some("/config/size".into()), offending_properties: Vec::new(), suggestion: None, replacement: None,
        keyword: None, file_reference: None,
    };
    let record = dropped_optional_diagnostic(&document(), &drop, None);
    let event = record.user_event().unwrap();
    let detail = event.facts().detail();
    assert_eq!((&detail["property"], &detail["pointer"], &detail["validator_message"]),
        (&"config".into(), &"/config/size".into(), &"\"big\" is not of type \"number\"".into()));
    for absent in ["offending_properties", "suggestions", "replacement"] {
        assert!(detail.get(absent).is_none(), "{absent}: {detail:#}");
    }
    let message = event.message().replace('\\', "");
    assert!(message.contains("The refused part of the value is at `/config/size`."), "{message}");
    assert!(message.contains("The run discarded this optional value and goes on without it."), "{message}");
}

#[test]
fn a_retained_schema_parse_line_is_shown_without_inventing_a_column() {
    let path = document();
    let source = "---\n$schema:\n    spec: file(required, match(**/*spec*.md))\nspec: x\n---\nPlan.\n";
    let error = CompositionError::SchemaParse {
        diagnostics: Vec::new(),
        source_path: path.clone(),
        property: Some("spec".into()),
        message: "expected a semicolon".into(),
        span: Some(13..14),
    }.enrich_frontmatter_text(source, false);
    let records = failure_diagnostics(&error, &ReportContext::default());
    assert_eq!(records[0].source, Some(DiagnosticSource { line: Some(3), ..DiagnosticSource::file_only(Some(path.clone())) }));
    assert_eq!(records[0].excerpt().map(DiagnosticExcerpt::text), Some("    spec: file(required, match(**/*spec*.md))"));
    assert_eq!(shown(&records[0], &path), [
        "  ---",
        "  $schema:",
        ">     spec: file(required, match(**/*spec*.md))",
        "  spec: x",
        "  ---",
    ]);
}

#[test]
fn the_shared_warning_projection_keeps_the_message_hint_and_empty_control() {
    use darkmatter::findings::Diagnostic;
    use darkmatter::markdown::compose::ComposeWarning;
    use simplified_schema::triggers::TriggerSource;
    let trigger_path = PathBuf::from("/work/trigger.yaml");
    let trigger = crate::composition::TriggerWarning {
        source: TriggerSource::File(trigger_path.clone()),
        message: "trigger schema is malformed".into(),
        event: Default::default(),
    };
    let finding = trigger_warning_diagnostic(&trigger);
    assert_eq!(finding.code, darkmatter::markdown::schemas::SCHEMA_INVALID_TRIGGER_CODE);
    assert_eq!(finding.severity, Severity::Warning);
    assert_eq!(finding.source, Some(DiagnosticSource::file_only(Some(trigger_path))));
    assert_eq!(finding.hint.as_deref(), Some(TRIGGER_WARNING_HINT));

    let warning = Diagnostic::actionable("dm.expression.undeclared_property", Severity::Warning, "`nmae` is undeclared", "use `name`");
    let warnings = [ComposeWarning::from_finding("expression", warning.clone())];
    let records = composition_warning_diagnostics(&warnings);
    assert_eq!(records, [warning]);
    assert!(composition_warning_diagnostics(&[]).is_empty());
}

#[test]
fn a_provider_advisory_keeps_its_code_and_authored_task_address() {
    use crate::composition::sequence::preflight::providers::AgentAdvisory;
    let path = document();
    for advisory in [AgentAdvisory::ConditionalSet, AgentAdvisory::UnverifiableTarget] {
        let record = agent_advisory_diagnostic(advisory, &path, "sequence[0]");
        assert_eq!(record.code, advisory.code());
        assert_eq!(record.severity, Severity::Warning);
        assert_eq!(record.message, advisory.message());
        assert_eq!(record.hint.as_deref(), Some("Supply an agent in the caller or target document."));
        assert_eq!(record.detail.as_ref().unwrap()["property"], "sequence[0]");
        darkmatter::user_events::producer_contracts::check_occurrence("claudine.agent_advisory", record.event.occurrence().unwrap())
            .unwrap_or_else(|mismatch| panic!("{mismatch}"));
        assert!(record.source.is_none(), "the preflight task address does not prove a source position");
        let event = record.user_event().unwrap();
        assert_eq!(event.facts().classification.as_str(), "agent/missing");
        assert_eq!(event.facts().detail()["certain"], false);
    }
}

#[test]
fn report_mapping_uses_the_retained_authored_line_after_the_file_is_removed() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("doc.md");
    let source = "---\nprompt: 3\n---\nBody.\n";
    std::fs::write(&path, source).unwrap();
    let error = CompositionError::PromptPropertyWrongType("number".into())
        .enrich_frontmatter_text(source, false);
    std::fs::remove_file(&path).unwrap();
    let records = failure_diagnostics(&error, &ReportContext::for_document(Some(&path)));
    assert_eq!(records[0].source.as_ref().and_then(|source| source.line), Some(2));
    assert_eq!(records[0].excerpt().map(DiagnosticExcerpt::text), Some("prompt: 3"));
}

#[test]
fn a_drop_locates_native_and_quoted_authored_values_without_opening_a_file() {
    for (name, source, line, column, text) in [
        ("doc.md", "---\ncount: abc\n---\nBody.\n", 2, 8, "count: abc"),
        ("doc.md", "---\ncount: \"abc\"\n---\nBody.\n", 2, 8, "count: \"abc\""),
        ("doc.yaml", "count: abc\n", 1, 8, "count: abc"),
        ("doc.yaml", "count: \"abc\"\n", 1, 8, "count: \"abc\""),
    ] {
        let path = PathBuf::from("/unopened").join(name);
        let document = crate::composition::ResolvedCompositionSource {
            original_ref: name.into(), resolved_path: path.clone(),
            original_text: source.into(), markdown: source.to_string().into(),
        };
        let (location, excerpt) = authored_value_site(&document, "count").unwrap();
        assert_eq!(location, DiagnosticSource::at(Some(path), line, column));
        assert_eq!(excerpt.as_ref().map(DiagnosticExcerpt::text), Some(text));
        assert!(authored_value_site(&document, "missing").is_none());
    }
}

/// A dropped container has no value token on its key's line, and a block
/// scalar's value is the lines under it: each is the whole property.
#[test]
fn a_drop_captures_the_whole_authored_property_of_every_value_shape() {
    use darkmatter::user_events::source::excerpt;
    let yaml = "scalar: abc\nmapping:\n  keeep: x\nlist:\n  - a\n  - b\nmultiline: |\n  one\n  two\nlast: 1\n";
    for (name, source, first) in [("doc.md", format!("---\n{yaml}---\nBody.\n"), 2), ("doc.yaml", yaml.to_string(), 1)] {
        let path = PathBuf::from("/unopened").join(name);
        let document = crate::composition::ResolvedCompositionSource {
            original_ref: name.into(), resolved_path: path.clone(),
            original_text: source.clone(), markdown: source.into(),
        };
        let sites = authored_value_sites(&document, ["scalar", "mapping", "list", "multiline", "absent"]);
        assert!(!sites.contains_key("absent"), "{name}");
        let mut shared = Vec::new();
        for (property, line, column, marked) in [
            ("scalar", first, 9, &["scalar: abc"][..]),
            ("mapping", first + 1, 1, &["mapping:", "  keeep: x"]),
            ("list", first + 3, 1, &["list:", "  - a", "  - b"]),
            ("multiline", first + 6, 12, &["multiline: |", "  one", "  two"]),
        ] {
            let (location, line_excerpt) = sites.get(property).unwrap_or_else(|| panic!("{name}: `{property}` has a site"));
            assert_eq!(location, &DiagnosticSource::at(Some(path.clone()), line, column), "{name}: {property}");
            let site = line_excerpt.as_ref().and_then(DiagnosticExcerpt::site).unwrap_or_else(|| panic!("{name}: `{property}` keeps its site"));
            let shown = excerpt(site, 0);
            assert_eq!(shown.lines.iter().map(|line| (line.text.as_str(), line.marked)).collect::<Vec<_>>(),
                marked.iter().map(|text| (*text, true)).collect::<Vec<_>>(), "{name}: {property}");
            assert_eq!(shown.link_line, line, "{name}: {property}");
            shared.push(std::sync::Arc::clone(site.source()));
        }
        assert!(shared.windows(2).all(|pair| std::sync::Arc::ptr_eq(&pair[0], &pair[1])), "{name}: one retained copy");
    }
}

#[test]
fn document_classification_keeps_provider_and_execution_controls_on_their_own_output() {
    use crate::composition::SessionInteractivitySource;
    let path = document();
    for error in [
        CompositionError::ModelRequired { provider: "Codex".into(), env_vars: Vec::new(), provider_origin: None },
        CompositionError::InteractiveTimeoutConflict {
            source_kind: SessionInteractivitySource::InteractiveFlag, flag: "--timeout",
            interactive_origin: None, timeout_origin: None,
        },
        CompositionError::InlineInteractiveUnsupported {
            provider: "Codex".into(), source_kind: SessionInteractivitySource::InteractiveFlag, origin: None,
        },
        CompositionError::InlineGuardMissing { source_path: path },
    ] {
        assert!(!is_document_failure(&error), "{error:?}");
    }
    assert!(is_document_failure(&CompositionError::PromptPropertyWrongType("number".into())));
    assert!(is_document_failure(&CompositionError::SequenceStepNameMissing {
        index: 0, site: Box::new(SequenceSite::unlocated()),
    }));
}

#[test]
fn a_live_reference_failure_keeps_its_typed_document_remedy_and_resolution_evidence() {
    use crate::composition::FileReferenceContext;
    use crate::harness::{HarnessError, PathResolutionFailure};
    let path = document();
    let error = CompositionError::InvalidFileReference {
        context: Box::new(FileReferenceContext {
            source_path: path.clone(), event: Some("initialize".into()),
            property: "initialize[0].proxy".into(), reference: "./nope.md".into(),
            hint: "A `proxy` target must name an existing Markdown document.".into(),
        }),
        source: HarnessError::PathResolutionFailed {
            raw: "./nope.md".into(), failure: PathResolutionFailure::TargetMissing,
            source_path: Some(path.clone()), resolved: Some(path.with_file_name("nope.md")), resolution: None,
        },
    }.enrich_frontmatter_text("---\ninitialize:\n  - proxy: ./nope.md\n---\nBody.\n", false);
    let records = failure_diagnostics(&error, &ReportContext::default());
    let [record] = records.as_slice() else { panic!("one reference failure: {records:?}") };
    assert_eq!(record.code, "composition.invalid_file_reference");
    assert_eq!(record.source.as_ref().and_then(|source| source.file.as_deref()), Some(path.as_path()));
    assert_eq!(record.source.as_ref().and_then(|source| source.line), Some(3));
    assert_eq!(record.excerpt().map(DiagnosticExcerpt::text), Some("  - proxy: ./nope.md"));
    assert_eq!(record.hint.as_deref(), Some("A `proxy` target must name an existing Markdown document."));
    let event = record.event.occurrence().expect("a classified reference failure");
    assert_eq!(event.facts().detail()["property"], "initialize[0].proxy");
    assert_eq!(event.facts().detail()["event"], "initialize");
    assert!(record.display.notes.iter().all(|note| !note.contains("referenced by")), "{:?}", record.display.notes);
    assert!(record.display.notes.iter().any(|note| note == "failure: no-match"));
    let tried: Vec<_> = record.display.notes.iter().filter(|note| note.starts_with("tried: ")).collect();
    assert_eq!(tried, [&format!("tried: {}", biscuit_file::to_forward_slash_string(&path.with_file_name("nope.md")))],
        "an explicit reference's one source-relative candidate is shown");

    let dry = typed_failure_diagnostic(&error, &ReportContext::default());
    assert!(dry.source.is_none(), "the passive caller still supplies its own located source");
    assert!(dry.hint.is_none(), "a terminal fallback must not change the published passive record");
}

#[test]
fn an_unreadable_prompt_keeps_its_file_location_without_an_excerpt() {
    let path = document();
    let records = failure_diagnostics(&CompositionError::FileNotFound(path.display().to_string()), &ReportContext::default());
    assert_eq!(records[0].code, "composition.invalid_file_reference");
    assert_eq!(records[0].source, Some(DiagnosticSource::file_only(Some(path))));
    assert!(records[0].excerpt().is_none());
}

#[test]
fn a_prompt_failure_uses_its_retained_source_identity_without_a_caller_context() {
    let source = crate::composition::ResolvedCompositionSource {
        original_ref: "doc.md".into(), resolved_path: document(),
        original_text: "---\nprompt: [1, 2]\n---\nBody\n".into(),
        markdown: "---\nprompt: [1, 2]\n---\nBody\n".to_string().into(),
    };
    let error = CompositionError::PromptPropertyWrongType("array".into()).enrich_frontmatter(&source, false);
    let records = failure_diagnostics(&error, &ReportContext::default());
    assert_eq!(records[0].source.as_ref().and_then(|source| source.file.as_ref()), Some(&document()));
    assert_eq!(records[0].excerpt().map(DiagnosticExcerpt::text), Some("prompt: [1, 2]"));
    let mut parent = source.clone();
    parent.resolved_path = PathBuf::from("/work/parent.md");
    let error = error.enrich_frontmatter(&parent, false);
    let records = failure_diagnostics(&error, &ReportContext::default());
    assert_eq!(records[0].source.as_ref().and_then(|source| source.file.as_ref()), Some(&document()), "parent enrichment cannot claim a child's retained line");
}

#[test]
fn an_inline_sequence_mismatch_explains_itself_from_typed_facts_without_notes() {
    let path = document();
    let context = ReportContext::for_document(Some(&path));
    let error = CompositionError::InlineComposeSequenceMismatch { source_path: path.clone() };
    let records = failure_diagnostics(&error, &context);
    assert_eq!(records.len(), 1);
    assert_eq!(records[0].code, "composition.inline_sequence_mismatch");
    assert!(records[0].display.notes.is_empty(), "{:?}", records[0].display.notes);
    let published = darkmatter::findings::Diagnostic::actionable(
        "composition.inline_sequence_mismatch", Severity::Error,
        "`inline-compose` cannot run a document configured as a sequence",
        "run the document with `claudine sequence <file>`",
    ).with_source(DiagnosticSource::file_only(Some(path)));
    assert_eq!(records[0].message, published.message);
    assert_eq!(records[0].source, published.source);
    assert_eq!(records[0].hint, published.hint);
    let event = records[0].user_event().expect("the typed command refusal is classified");
    assert_eq!(event.facts().classification.as_str(), "command/invalid-value");
    assert_eq!(event.facts().detail(), &serde_json::json!({"reason": "inline_compose_sequence", "command": "inline-compose",
        "kind": "inline_sequence", "key": "sequence", "certain": true}));
    assert!(event.message().contains("Run it with `claudine sequence` instead."), "{}", event.message());
    assert!(!event.message().contains("sections"), "{}", event.message());
    let notes = &records[0].event.occurrence().unwrap().evidence().notes;
    assert!(notes.is_empty(), "the template owns the remedy: {notes:?}");
    assert_eq!(serde_json::to_value(&records[0]).unwrap(), serde_json::to_value(event.as_ref()).unwrap());
}

#[test]
fn a_childs_schema_failure_never_borrows_a_parent_documents_retained_line() {
    let child = document();
    let parent = crate::composition::ResolvedCompositionSource {
        original_ref: "parent.md".into(), resolved_path: child.with_file_name("parent.md"),
        original_text: "---\ntopic: parent\n---\nParent body\n".into(),
        markdown: "---\ntopic: parent\n---\nParent body\n".to_string().into(),
    };
    let error = CompositionError::SchemaValidation {
        source_path: child.clone(), message: "child is invalid".into(),
        problems: vec!["/topic".into()],
        violations: vec![ValidationProblem {
            code: ValidationProblemCode::TypeMismatch, message: "topic must be a number".into(),
            ..locating_problem(&["topic".to_string()])
        }], failures: Vec::new(),
    }.enrich_frontmatter(&parent, false);
    let records = failure_diagnostics(&error, &ReportContext::default());
    assert_eq!(records.len(), 1);
    assert_eq!(records[0].source, Some(DiagnosticSource::file_only(Some(child))));
    assert!(records[0].excerpt().is_none(), "the parent authored different text: {:?}", records[0]);
}


#[test]
fn completion_entries_keep_authored_types_and_each_untabled_problem() {
    use crate::composition::completion::{CompletionProblem, CompletionProblemKind};
    use crate::composition::schema::{PropertyState, PropertyStatus, SchemaStatusReport};
    use biscuit_terminal::components::renderable::TerminalRenderable;
    let workspace = tempfile::tempdir().unwrap();
    let source_path = workspace.path().join("doc.md");
    let error = CompositionError::CompletionSchemaFailed {
        source_path: source_path.clone(),
        problems: vec![CompletionProblem { property: "model".into(), message: "must be a string".into(), kind: CompletionProblemKind::Invalid,
            code: simplified_schema::ValidationProblemCode::TypeMismatch, evidence: None, replacement: None }],
        status: SchemaStatusReport {
            source_path, required: Vec::new(),
            optional: vec![PropertyStatus { name: "notes".into(), type_label: "string".into(), description: Some("the review notes".into()), state: PropertyState::Valid }],
            has_invalid_optional: false, raw_json_schema: false,
        },
    };
    let records = failure_diagnostics(&error, &ReportContext::default());
    assert_eq!(records.len(), 1);
    let occurrence = records[0].event.occurrence().unwrap();
    let text = darkmatter::user_events::presentation::LogEntry::new(occurrence, Some(workspace.path()))
        .render(&biscuit_terminal::terminal::Terminal::new_optimistic(160));
    let plain = biscuit_terminal::utils::escape_codes::strip_escape_codes(text);
    assert!(plain.contains("notes: string"), "{plain}");
    assert!(!plain.contains("Problems:"), "the template lists the problems: {plain}");
    let event = occurrence.finished();
    assert_eq!(event.facts().classification.as_str(), "output/invalid-value");
    assert_eq!(event.facts().detail()["problems"], serde_json::json!([
        {"property": "model", "kind": "invalid", "reason": "type_mismatch", "validator_message": "must be a string"},
    ]));
    assert!(event.facts().detail().get("context").is_none());
    assert!(event.message().contains("`model` has the wrong type; the validator reported: must be a string"), "{}", event.message());
}

fn placement(path: &Path) -> CompositionError {
    CompositionError::LifecycleActionPlacement {
        source_path: path.to_path_buf(),
        property: "initialize[0].shell".into(),
        action: "shell".into(),
        event: "initialize".into(),
    }
}

#[test]
fn a_lifecycle_placement_refusal_captures_the_authored_property() {
    let path = document();
    let source = "---\nprompt: hi\ninitialize:\n  - shell: echo hi\n---\nbody\n";
    let error = placement(&path).enrich_frontmatter_text(source, false);
    let records = failure_diagnostics(&error, &ReportContext::for_document(Some(&path)));
    let record = records.iter().find(|record| record.captured().is_some()).unwrap_or_else(|| panic!("a captured record: {records:#?}"));
    let site = record.captured().expect("captured");
    assert_eq!(site.file(), Some(path.as_path()));
    assert_eq!(site.line(), 4);
    assert_eq!(site.value_text(), Some("echo hi"));
    let excerpt = darkmatter::user_events::source::excerpt(site, 2);
    let marked: Vec<_> = excerpt.lines.iter().filter(|line| line.marked).map(|line| line.text.as_str()).collect();
    assert_eq!(marked, ["  - shell: echo hi"]);
    let event = record.event.occurrence().expect("a classified event");
    assert!(event.source_for(darkmatter::user_events::source::ExcerptTarget::Primary).is_some());
}

#[test]
fn a_supplied_value_captures_no_authored_site() {
    let path = document();
    let source = "---\nprompt: hi\ninitialize:\n  - shell: echo hi\n---\nbody\n";
    let error = placement(&path).enrich_frontmatter_text(source, false);
    let context = ReportContext { supplied: Some(DiagnosticSource::file_only(Some(path.clone()))), ..ReportContext::for_document(Some(&path)) };
    let records = failure_diagnostics(&error, &context);
    assert!(records.iter().all(|record| record.display.captured.is_none()), "{records:#?}");
}

/// The lines the template's placed excerpt shows for `record`, the marked
/// ones led by `>`: the site the occurrence itself carries, which names
/// `file` and proves no column.
fn shown(record: &darkmatter::findings::Diagnostic, file: &Path) -> Vec<String> {
    use darkmatter::user_events::source::{ExcerptTarget, excerpt};
    let site = record.event.occurrence().expect("a classified event").source_for(ExcerptTarget::Primary)
        .unwrap_or_else(|| panic!("the occurrence carries its authored site: {record:#?}"));
    assert_eq!(site.file(), Some(file));
    assert_eq!(site.caret(), None, "no column is proven");
    assert_eq!(record.source.as_ref().and_then(|source| source.line), Some(site.line()), "the link names the anchor's line");
    excerpt(&site, 2).lines.iter().map(|line| format!("{} {}", if line.marked { ">" } else { " " }, line.text)).collect()
}

fn loaded(path: &Path, text: &str) -> crate::composition::ResolvedCompositionSource {
    crate::composition::ResolvedCompositionSource {
        original_ref: "doc.md".into(), resolved_path: path.to_path_buf(),
        original_text: text.into(), markdown: text.to_string().into(),
    }
}

fn violation(source_path: &Path, problems: Vec<ValidationProblem>) -> CompositionError {
    CompositionError::SchemaValidation {
        source_path: source_path.to_path_buf(), message: "invalid".into(),
        problems: problems.iter().map(|problem| problem.path.clone()).collect(),
        violations: problems, failures: Vec::new(),
    }
}

fn wrong_type(segments: &[&str]) -> ValidationProblem {
    let segments: Vec<String> = segments.iter().map(|segment| segment.to_string()).collect();
    ValidationProblem { code: ValidationProblemCode::TypeMismatch, message: "must be a number".into(), ..locating_problem(&segments) }
}

#[test]
fn an_authored_inline_sequence_mismatch_marks_the_sequence_key_with_its_context() {
    let path = document();
    let text = "---\n# note\nprompt: Do something\nsequence:\n  - name: Hello\n  - name: Bye\nother: x\n---\nbody\n";
    let source = loaded(&path, text);
    let mismatch = || CompositionError::InlineComposeSequenceMismatch { source_path: path.clone() };
    let records = failure_diagnostics(&mismatch().enrich_frontmatter(&source, false), &ReportContext::default());
    assert_eq!(records.len(), 1);
    assert_eq!(shown(&records[0], &path), [
        "  # note",
        "  prompt: Do something",
        "> sequence:",
        ">   - name: Hello",
        ">   - name: Bye",
        "  other: x",
        "  ---",
    ]);
    let message = records[0].user_event().unwrap().message().to_string();
    assert!(!message.contains("name: Hello") && !message.contains("::code"), "the message carries no source: {message}");

    // A supplied `sequence` displaced the document's line: no site, no line.
    let supplied = std::collections::BTreeSet::from(["sequence".to_string()]);
    let error = mismatch().enrich_supplied_frontmatter_from_source(&source, &supplied, false);
    assert!(error.frontmatter_excerpt().is_none());
    let records = failure_diagnostics(&error, &ReportContext::for_document(Some(&path)));
    assert_eq!(records[0].source, Some(DiagnosticSource::file_only(Some(path.clone()))));
    assert!(records[0].captured().is_none() && records[0].excerpt().is_none(), "{:#?}", records[0]);
    assert!(records[0].event.occurrence().unwrap().source_for(darkmatter::user_events::source::ExcerptTarget::Primary).is_none());
}

#[test]
fn a_missing_input_marks_its_declaration_with_the_neighboring_frontmatter() {
    let path = document();
    let text = "---\n$schema:\n    topic: string(required)\nother: neighbor\n---\nBody.\n";
    let error = CompositionError::MissingProperties {
        source_path: path.clone(), missing: vec![missing("topic", Some("string"))],
        frontmatter_description: None, pointer_paths: Vec::new(),
    }.enrich_frontmatter(&loaded(&path, text), false);
    let records = failure_diagnostics(&error, &ReportContext::default());
    assert_eq!(records.len(), 1);
    assert_eq!(shown(&records[0], &path), [
        "  ---",
        "  $schema:",
        ">     topic: string(required)",
        "  other: neighbor",
        "  ---",
    ]);
}

#[test]
fn each_missing_input_keeps_its_own_declaration_line_and_site() {
    let path = document();
    let text = "---\n$schema:\n    topic: string(required)\n    count: number(required)\nother: neighbor\n---\nBody.\n";
    let error = CompositionError::MissingProperties {
        source_path: path.clone(), missing: vec![missing("topic", Some("string")), missing("count", Some("number"))],
        frontmatter_description: None, pointer_paths: Vec::new(),
    }.enrich_frontmatter(&loaded(&path, text), false);
    let records = failure_diagnostics(&error, &ReportContext::default());
    let lines: Vec<_> = records.iter().map(|record| record.source.as_ref().and_then(|source| source.line)).collect();
    assert_eq!(lines, [Some(3), Some(4)]);
    assert_eq!(shown(&records[0], &path), [
        "  ---",
        "  $schema:",
        ">     topic: string(required)",
        "      count: number(required)",
        "  other: neighbor",
    ]);
    assert_eq!(shown(&records[1], &path), [
        "  $schema:",
        "      topic: string(required)",
        ">     count: number(required)",
        "  other: neighbor",
        "  ---",
    ]);
}

#[test]
fn a_wrong_typed_authored_value_is_marked_with_its_context_and_a_supplied_one_is_not() {
    let path = document();
    let text = "---\n$schema:\n    count: number(required)\ncount: nope\nother: neighbor\n---\nBody.\n";
    let source = loaded(&path, text);
    let error = violation(&path, vec![wrong_type(&["count"])]).enrich_frontmatter(&source, false);
    let records = failure_diagnostics(&error, &ReportContext::default());
    assert_eq!(records.len(), 1);
    assert_eq!(shown(&records[0], &path), [
        "  $schema:",
        "      count: number(required)",
        "> count: nope",
        "  other: neighbor",
        "  ---",
    ]);

    let supplied = std::collections::BTreeSet::from(["count".to_string()]);
    let error = violation(&path, vec![wrong_type(&["count"])]).enrich_supplied_frontmatter_from_source(&source, &supplied, false);
    let records = failure_diagnostics(&error, &ReportContext::default());
    assert!(records[0].captured().is_none() && records[0].excerpt().is_none(), "{:#?}", records[0]);
    assert_eq!(records[0].source.as_ref().and_then(|source| source.line), None);
}

#[test]
fn a_key_holding_a_dot_is_anchored_as_one_key_with_its_context() {
    let path = document();
    let text = "---\n$schema:\n    \"a.b\": number(required)\na:\n    b: 7\nfirst: 1\na.b: nope\nother: neighbor\n---\nBody.\n";
    let error = violation(&path, vec![wrong_type(&["a.b"])]).enrich_frontmatter(&loaded(&path, text), false);
    let records = failure_diagnostics(&error, &ReportContext::default());
    assert_eq!(records.len(), 1);
    assert_eq!(shown(&records[0], &path), [
        "      b: 7",
        "  first: 1",
        "> a.b: nope",
        "  other: neighbor",
        "  ---",
    ]);
}

#[test]
fn an_unresolved_file_value_and_an_uncollectable_declaration_are_marked_with_context() {
    let path = document();
    let text = "---\n$schema:\n    spec: file(required, match(**/*spec*.md))\nfirst: 1\nspec: nope\nother: neighbor\n---\nBody.\n";
    let error = CompositionError::UnresolvedFileReference {
        source_path: path.clone(), property: "spec".into(), provided: "nope".into(),
        alternatives: vec![vec![vec!["**/*spec*.md".into()]]], is_array: false,
        reason: "no existing file matched reference `nope`".into(),
        problem: Box::new(ValidationProblem { code: ValidationProblemCode::InvalidFileReference, ..locating_problem(&["spec".to_string()]) }),
    }.enrich_frontmatter(&loaded(&path, text), false);
    let records = failure_diagnostics(&error, &ReportContext::default());
    assert_eq!(records.len(), 1, "{records:#?}");
    assert_eq!(shown(&records[0], &path), [
        "      spec: file(required, match(**/*spec*.md))",
        "  first: 1",
        "> spec: nope",
        "  other: neighbor",
        "  ---",
    ]);

    let text = "---\n$schema:\n    shape: object\nother: neighbor\n---\nBody.\n";
    let error = CompositionError::UnsupportedInteractiveSchema {
        source_path: path.clone(), property: "shape".into(), shape: "object".into(),
    }.enrich_frontmatter(&loaded(&path, text), false);
    let records = failure_diagnostics(&error, &ReportContext::default());
    assert_eq!(records.len(), 1, "{records:#?}");
    assert_eq!(shown(&records[0], &path), [
        "  ---",
        "  $schema:",
        ">     shape: object",
        "  other: neighbor",
        "  ---",
    ]);
}

#[test]
fn a_path_rooted_under_its_task_keeps_the_located_line_with_context() {
    let path = document();
    let text = "---\nsequence:\n  - name: first\n    initialize:\n      - shell: echo hi\n    prompt: go\n---\nbody\n";
    let error = CompositionError::LifecycleActionPlacement {
        source_path: path.clone(), property: "tasks[0].initialize[0].shell".into(),
        action: "shell".into(), event: "initialize".into(),
    }.enrich_frontmatter(&loaded(&path, text), false);
    let records = failure_diagnostics(&error, &ReportContext::for_document(Some(&path)));
    let record = records.iter().find(|record| record.captured().is_some()).unwrap_or_else(|| panic!("a captured record: {records:#?}"));
    assert_eq!(shown(record, &path), [
        "    - name: first",
        "      initialize:",
        ">       - shell: echo hi",
        "      prompt: go",
        "  ---",
    ]);
}

#[test]
fn a_line_located_frontmatter_failure_keeps_darkmatters_site_and_context() {
    use darkmatter::user_events::source::{ExcerptTarget, excerpt};
    // Darkmatter names the file only for an absolute path, and a rootless path is not absolute on Windows.
    let path = if cfg!(windows) { PathBuf::from(r"C:\work\doc.md") } else { document() };
    let text = "----\nname: cross-platform\ndescription: near-miss fence\n----\n# Body\n";
    let ctx = biscuit_terminal::errors::SourceContext::new(path.clone(), path.clone(), text.to_string());
    let error = CompositionError::FrontmatterParse(MarkdownError::FrontmatterFenceMismatch { ctx: Box::new(ctx), found: "----".into(), line: 1 })
        .enrich_frontmatter_text(text, false);
    let records = failure_diagnostics(&error, &ReportContext::for_document(Some(&path)));
    let [record] = records.as_slice() else { panic!("one record: {records:#?}") };
    let site = record.event.occurrence().expect("a classified event").source_for(ExcerptTarget::Primary)
        .unwrap_or_else(|| panic!("the occurrence carries its authored site: {record:#?}"));
    // Column 1 is the fence's own, proven by Darkmatter's record.
    assert_eq!((site.file(), site.line(), site.caret()), (Some(path.as_path()), 1, Some(0)));
    assert_eq!(record.source.as_ref().and_then(|source| source.line), Some(1));
    let lines: Vec<_> = excerpt(&site, 2).lines.iter().map(|line| (line.marked, line.text.clone())).collect();
    assert_eq!(lines, [(true, "----".to_string()), (false, "name: cross-platform".to_string()), (false, "description: near-miss fence".to_string())]);
}

mod lifecycle_call_form;
