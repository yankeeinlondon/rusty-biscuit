//! F2/L1: the real Darkmatter producers of `schema/*`, `list/*`, and
//! `frontmatter/malformed` send a typed `reason` token and only the facts
//! their producer index claims, and the shipped templates render them without
//! the fallback message or a quoted native `Display`.

use std::sync::Arc;

use darkmatter::markdown::Markdown;
use darkmatter::markdown::compose::expression::read_gate::{GateRefusal, ReadLocation, ReadTarget};
use darkmatter::markdown::compose::expression::{ExpressionError, ListLoadError};
use darkmatter::markdown::compose::report_diagnostics::error_diagnostics;
use darkmatter::markdown::compose::{ComposeContext, ComposeOptions};
use darkmatter::markdown::lists::{ListError, ListErrorCode, ListReason};
use darkmatter::user_events::UserEvent;
use darkmatter::user_events::catalog::EventOccurrence;
use darkmatter::user_events::producer_contracts::check_occurrence;
use simplified_schema::SchemaError;

const FALLBACK: &str = "The message for this event could not be prepared.";

/// The finished event, proven to come from the selected template.
fn rendered(occurrence: &EventOccurrence) -> Arc<UserEvent> {
    let event = occurrence.finished();
    assert_ne!(event.title(), event.facts().classification.as_str(), "the title fell back to the bare code");
    assert_ne!(event.message(), FALLBACK, "{:#?}", event.facts());
    event
}

fn occurrence(error: &(dyn std::error::Error + 'static)) -> EventOccurrence {
    let records = error_diagnostics(error);
    records.iter().find_map(|record| record.event.occurrence().cloned())
        .unwrap_or_else(|| panic!("{error} has no occurrence: {records:#?}"))
}

/// The occurrence `producer` raised for `error`, checked against its claim.
fn proven(producer: &str, error: &(dyn std::error::Error + 'static), code: &str, reason: &str) -> (EventOccurrence, Arc<UserEvent>) {
    let occurrence = occurrence(error);
    assert_eq!(occurrence.facts().classification.as_str(), code, "{error}");
    assert_eq!(occurrence.facts().detail()["reason"], reason, "{error}");
    check_occurrence(producer, &occurrence).unwrap_or_else(|mismatch| panic!("{error}: {mismatch}"));
    let event = rendered(&occurrence);
    assert!(!event.message().contains(&error.to_string()), "the native message is not quoted: {}", event.message());
    (occurrence, event)
}

fn compose_error(files: &[(&str, &str)]) -> darkmatter::markdown::MarkdownError {
    let directory = tempfile::tempdir().unwrap();
    for (name, text) in files { std::fs::write(directory.path().join(name), text).unwrap(); }
    let file = directory.path().join("doc.md");
    let options = ComposeOptions::new_with_context(ComposeContext::capture_for_content(directory.path(), ""))
        .with_source_file(&file);
    let request = crate::request_support::request_at(directory.path(), options);
    match Markdown::try_from(file.as_path()) {
        Ok(markdown) => markdown.compose_with_warnings(&request).unwrap_err().error,
        Err(error) => error,
    }
}

#[test]
fn schema_definition_failures_send_a_token_and_their_operands() {
    let io = |kind| SchemaError::Io { path: "schemas/task.yaml".into(), source: std::io::Error::new(kind, "access denied") };
    let cases: Vec<(SchemaError, &str, &str)> = vec![
        (SchemaError::Grammar { property: "count".into(), message: "unknown type `integr`".into(), span: 0..6, related: vec![] }, "schema/malformed", "grammar"),
        (SchemaError::Convert { property: "count".into(), message: "integer on a string".into(), cause: None }, "schema/malformed", "convert"),
        (SchemaError::NoMatch { reference: "./missing.yaml".into(), bare_name: false, site: None }, "schema/missing-file", "no_match"),
        (io(std::io::ErrorKind::NotFound), "schema/missing-file", "io"),
        (io(std::io::ErrorKind::PermissionDenied), "schema/not-readable", "io"),
        (SchemaError::BareNameSiblingExists { reference: "task.yaml".into(), suggestion: "./task.yaml".into(), site: None }, "schema/malformed-path", "bare_name_sibling_exists"),
        (SchemaError::RemoteUnsupported { reference: "https://example.com/s.yaml".into(), site: None }, "schema/not-allowed", "remote_unsupported"),
        (SchemaError::TriggerSchemaReferenced { reference: "trigger.yaml".into(), suggestion: "./payload.yaml".into(), site: None }, "schema/not-allowed", "trigger_schema_referenced"),
        (SchemaError::TriggerForbiddenConstraint { property: "path".into(), constraint: "file".into(), field: "match.all[0].path".into() }, "schema/not-allowed", "trigger_forbidden_constraint"),
        (SchemaError::UnresolvedReference { schema: "the baseline".into(), reference: "#/$defs/missing".into(), location: "/properties/count".into() }, "schema/unknown", "unresolved_reference"),
        (SchemaError::ConflictingDefaults { pointer: "/properties".into(), property: "count".into(), declarations: vec!["/anyOf/0/default".into()] }, "schema/conflict", "conflicting_defaults"),
        (SchemaError::TriggerMixedMapping { structural: vec!["all".into()], properties: vec!["title".into()], field: "match".into() }, "schema/conflict", "trigger_mixed_mapping"),
        (SchemaError::ReferenceCycle { chain: "a.yaml -> b.yaml -> a.yaml".into(), site: None }, "schema/cycle", "reference_cycle"),
        (SchemaError::ReferenceDepthExceeded { limit: 32, chain: "a.yaml -> b.yaml".into(), site: None }, "schema/cycle", "reference_depth_exceeded"),
        (SchemaError::ImportCycle { chain: "A -> B -> A".into() }, "schema/cycle", "import_cycle"),
        (SchemaError::RecursiveDefault { path: None, reference: "#/$defs/node".into() }, "schema/cycle", "recursive_default"),
        (SchemaError::NotASchemaDocument { path: "notes.yaml".into(), reason: simplified_schema::NotSchemaReason::NoSchemaProperty, site: None }, "schema/malformed", "not_a_schema_document"),
        (SchemaError::UnsupportedJsonDialect { path: "s.json".into(), declared: "draft-07".into(), site: None }, "schema/malformed", "unsupported_json_dialect"),
        (SchemaError::InvalidJsonSchema { path: "s.json".into(), message: "\"x\" is not of type \"object\"".into() }, "schema/malformed", "invalid_json_schema"),
        (SchemaError::BuildValidator { message: "invalid regex".into() }, "schema/malformed", "build_validator"),
        (SchemaError::FrontmatterShape { message: "a number".into() }, "schema/malformed", "frontmatter_shape"),
        (SchemaError::InvalidExample { reference: "./example.yaml".into(), message: "missing".into(), site: None }, "schema/malformed", "invalid_example"),
        (SchemaError::TriggerMatch { message: "`match`: unknown key".into(), span: None }, "schema/malformed", "trigger_match"),
        (SchemaError::TriggerRenamed { field: "kind".into(), found: "trigger-schema".into(), replacement: "schema-trigger".into() }, "schema/malformed", "trigger_renamed"),
        (SchemaError::TriggerEnvelopeYaml { message: "did not find expected key".into(), line: Some(2), column: Some(3) }, "schema/malformed", "trigger_envelope_yaml"),
        (SchemaError::TriggerVacuousMatch, "schema/malformed", "trigger_vacuous_match"),
        (SchemaError::TriggerPayloadCompile { path: "t.yaml".into(), payload: "<inline>".into(), payload_path: None, message: "bad pattern".into() }, "schema/malformed", "trigger_payload_compile"),
        (SchemaError::Baseline { message: "not an object".into(), source: None }, "schema/malformed", "baseline"),
    ];
    for (error, code, reason) in cases {
        proven("darkmatter.schema_error", &error, code, reason);
    }
}

#[test]
fn quoted_parser_and_os_words_are_named_quotations() {
    let error = SchemaError::Grammar { property: "count".into(), message: "unknown type `integr`".into(), span: 0..6, related: vec![] };
    let (occurrence, event) = proven("darkmatter.schema_error", &error, "schema/malformed", "grammar");
    assert_eq!(occurrence.facts().detail()["parser_message"], "unknown type `integr`");
    assert!(event.message().contains("The SimplifiedSchema parser reported:") && event.message().contains("integr"), "{}", event.message());
    let error = SchemaError::Io { path: "schemas/task.yaml".into(), source: std::io::Error::new(std::io::ErrorKind::PermissionDenied, "access denied") };
    let (occurrence, event) = proven("darkmatter.schema_error", &error, "schema/not-readable", "io");
    assert_eq!(occurrence.facts().detail()["file"], "schemas/task.yaml");
    assert!(event.message().contains("The operating system reported: `access denied`"), "{}", event.message());
}

#[test]
fn authored_definition_failures_reach_the_schema_templates() {
    for (text, code, reason) in [
        ("---\n$schema:\n  count: number(min(\n---\nbody\n", "schema/malformed", "grammar"),
        ("---\n$schema:\n  priority: Priorty\n---\nbody\n", "schema/unknown", "unknown_named_type"),
    ] {
        let error = compose_error(&[("doc.md", text)]);
        let occurrence = occurrence(&error);
        assert_eq!(occurrence.facts().classification.as_str(), code, "{:#?}", occurrence.facts());
        assert_eq!(occurrence.facts().detail()["reason"], reason);
        check_occurrence("darkmatter.schema_error", &occurrence).unwrap();
        rendered(&occurrence);
    }
}

#[test]
fn a_slot_refusal_sends_its_admission_token() {
    use simplified_schema::slots::{SlotAdmissionError, SlotResolutionError};
    let slot = simplified_schema::simplified::Slot { expression: "load_data('states.yaml')".into(), span: 0..28, expression_span: 3..25, origin: None };
    let refusal = |code| SchemaError::SlotResolution(Box::new(simplified_schema::SlotResolutionFailure::new(
        Arc::new(SlotResolutionError::Refused(vec![(slot.clone(), SlotAdmissionError { code: Some(code), message: "refused".into(), span: None })])),
        Arc::from([]),
    )));
    use darkmatter::markdown::schemas::slots::codes;
    for (code, classification, reason) in [
        (codes::SLOT_APPROVAL_REQUIRED_CODE, "schema/not-approved/non-interactive", "slot_approval_required"),
        (codes::SLOT_DENIED_CODE, "schema/not-approved/rejected", "slot_denied"),
        (codes::SLOT_CYCLE_CODE, "schema/cycle", "slot_cycle"),
        (codes::SLOT_NOT_ALLOWED_IN_BASELINE_CODE, "schema/not-allowed", "slot_not_allowed_in_baseline"),
    ] {
        let (occurrence, _) = proven("darkmatter.schema_error", &refusal(code), classification, reason);
        assert_eq!(occurrence.facts().detail()["expression"], "load_data('states.yaml')");
    }
}

#[test]
fn list_failures_keep_their_reason_tokens_without_explanation_prose() {
    let cases = [
        (ListError::new(ListErrorCode::InvalidName, "row 3 has no `name`").with_reason(ListReason::Missing).at("/list/2/name").with_row(3).with_key("name"), "list/missing", "missing"),
        (ListError::new(ListErrorCode::InvalidName, "row 1 has a blank name").with_reason(ListReason::Blank).at("/list/0/name").with_row(1).with_key("name"), "list/empty", "blank"),
        (ListError::new(ListErrorCode::InvalidRoot, "unknown key").with_reason(ListReason::UnknownKey).at("/task").with_key("task"), "list/unknown", "unknown_key"),
        (ListError::new(ListErrorCode::InvalidRow, "row 2 must be a name or a mapping").with_reason(ListReason::WrongType).at("/list/1").with_row(2), "list/invalid-type", "wrong_type"),
        (ListError::new(ListErrorCode::ReservedField, "row 1 may not author `index`").with_reason(ListReason::Generated).at("/list/0/index").with_row(1).with_key("index"), "list/not-allowed", "generated"),
        (ListError::new(ListErrorCode::TemplateShell, "shell in template").at("/template/name").with_key("name"), "list/not-allowed", "template_shell"),
        (ListError::new(ListErrorCode::State, "row 1 fails `$state`").with_reason(ListReason::Invalid).at("/list/0/priority").with_row(1).with_key("priority"), "list/invalid-value", "invalid"),
        (ListError::new(ListErrorCode::Requirement, "input fails").with_reason(ListReason::Missing).at("/count").with_document("doc.md").with_key("count"), "list/invalid-value", "missing"),
        (ListError::new(ListErrorCode::InvalidDeclaration, "template does not parse").with_reason(ListReason::Invalid).at("/template/name").with_key("name"), "list/malformed", "invalid"),
        (ListError::new(ListErrorCode::Cycle, "the list reads itself").with_source("lists/a.yaml").with_trail(vec!["lists/a.yaml".into(), "lists/a.yaml".into()]), "list/cycle", "cycle"),
        (ListError::new(ListErrorCode::Depth, "too deep").with_source("lists/l9.yaml").with_limit(8).with_trail(vec!["lists/l1.yaml".into()]), "list/runaway", "depth"),
    ];
    for (error, code, reason) in cases {
        let (occurrence, event) = proven("darkmatter.list_error", &error, code, reason);
        assert!(occurrence.facts().detail().get("explanation").is_none());
        assert!(!event.message().contains(error.message()), "{}", event.message());
    }
}

#[test]
fn a_list_read_through_load_data_keeps_its_list_position() {
    let error = compose_error(&[("doc.md", "{{ as_json(load_data('./roster.yaml')) }}\n"), ("roster.yaml", "kind: list\nlist: null\n")]);
    let records = error_diagnostics(&error);
    let occurrence = records[0].event.occurrence().unwrap();
    assert_eq!(occurrence.facts().classification.as_str(), "list/invalid-type");
    assert_eq!(occurrence.facts().detail()["reason"], "null");
    check_occurrence("darkmatter.list_error", occurrence).unwrap();
    // The list position is a fact for a JSON consumer and evidence for the report.
    let position = &occurrence.facts().detail()["data_location"];
    assert!(position["file"].as_str().unwrap().ends_with("roster.yaml"), "{position}");
    assert_eq!(position["pointer"], "/list");
    assert!(occurrence.evidence().data_location.as_ref().unwrap().file.ends_with("roster.yaml"));
    rendered(occurrence);
}

#[test]
fn a_list_schema_cause_sends_the_schema_token_beneath_the_list_pointer() {
    let error = ExpressionError::List(Box::new(ListLoadError {
        error: ListError::new(ListErrorCode::InvalidDeclaration, "state is malformed")
            .with_reason(ListReason::Invalid).with_source("state.yaml").at("/$schema/count").with_key("$state")
            .with_cause(SchemaError::Grammar { property: "count".into(), message: "number(min(".into(), span: 0..11, related: vec![] }),
        text: None,
    }));
    let (occurrence, event) = proven("darkmatter.list_error", &error, "schema/malformed", "grammar");
    let detail = occurrence.facts().detail();
    assert_eq!((detail["property"].as_str(), detail["key"].as_str()), (Some("/$schema/count"), Some("$state")));
    assert!(event.message().contains("under its `$state` key"), "{}", event.message());
}

#[test]
fn a_missing_list_state_schema_names_its_reference() {
    let error = compose_error(&[("doc.md", "{{ as_json(load_data('./roster.yaml')) }}\n"), ("roster.yaml", "kind: list\n$state: ./missing.yaml\nlist: [Ada]\n")]);
    let occurrence = occurrence(&error);
    assert_eq!(occurrence.facts().classification.as_str(), "schema/missing-file");
    check_occurrence("darkmatter.list_error", &occurrence).unwrap();
    assert!(rendered(&occurrence).message().contains("./missing.yaml"));
}

#[test]
fn frontmatter_failures_quote_only_the_yaml_parser() {
    let error = compose_error(&[("doc.md", "---\ntitle: a: b\n---\nbody\n")]);
    let (occurrence, event) = proven("darkmatter.document_events", &error, "frontmatter/malformed", "yaml_syntax");
    let parser = occurrence.facts().detail()["parser_message"].as_str().unwrap().to_string();
    assert!(event.message().contains("The YAML parser reported:") && event.message().contains(&parser), "{}", event.message());
    let error = compose_error(&[("doc.md", "----\ntitle: x\n----\nbody\n")]);
    let (occurrence, _) = proven("darkmatter.document_events", &error, "frontmatter/malformed", "fence_mismatch");
    assert_eq!(occurrence.facts().detail()["value"], "----");
}

#[test]
fn an_indented_frontmatter_root_names_its_indent_and_the_clean_command() {
    use darkmatter::markdown::MdHashOptions;
    let text = "---\n  title: Notes\n---\nBody.\n";
    let options = MdHashOptions::default();
    let decision = Markdown::from(text).plan_hash_save(None, &options).unwrap();
    let error = darkmatter::markdown::hash::apply_hash_save_text(text, &decision, &options, "2026-12-05").unwrap_err();

    let (occurrence, event) = proven("darkmatter.document_events", &error, "frontmatter/malformed", "unsafe_text_edit");

    assert_eq!(occurrence.facts().detail()["indent"], 2);
    assert!(event.message().contains("indented by 2 spaces") && event.message().contains("md clean --save"), "{}", event.message());
}

#[test]
fn a_refused_hash_edit_names_the_key_it_could_not_place() {
    use darkmatter::markdown::MdHashOptions;
    let options = MdHashOptions::default();
    for (text, cause, key) in [
        (
            "---\nearlier: &h before\nhash: &h aaaa111111111111-bbbb222222222222\nmirror: *h\nlast_updated: 2026-01-01\n---\nChanged body.\n",
            "unmanaged_value_changed",
            "mirror",
        ),
        (
            "---\nhash: aaaa111111111111-bbbb222222222222\nlast_updated: &lu 2026-01-01\nreviewed: *lu\n---\nChanged body.\n",
            "unsupported_value_form",
            "last_updated",
        ),
    ] {
        // The stale stored hash makes the save rewrite it and bump `last_updated`.
        let markdown = Markdown::from(text);
        let stored = markdown.stored_hash(&options).unwrap();
        let decision = markdown.plan_hash_save(stored.as_ref(), &options).unwrap();
        let error = darkmatter::markdown::hash::apply_hash_save_text(text, &decision, &options, "2026-12-05").unwrap_err();

        let (occurrence, event) = proven("darkmatter.document_events", &error, "frontmatter/malformed", "unsafe_text_edit");

        assert_eq!(occurrence.facts().detail()["cause"], cause, "{text}");
        assert_eq!(occurrence.facts().detail()["key"], key, "{text}");
        assert!(event.title().contains(key) && event.message().contains(&format!("`{key}`")), "{}", event.message());
    }
}

#[test]
fn a_json_schema_that_does_not_parse_quotes_the_json_parser() {
    let error = compose_error(&[
        ("schema.json", r#"{"$schema":"https://json-schema.org/draft/2020-12/schema","type":"object","type":"array"}"#),
        ("doc.md", "---\n$schema: ./schema.json\n---\nbody\n"),
    ]);

    let (occurrence, event) = proven("darkmatter.schema_error", &error, "schema/malformed", "schema_document");

    let parser = occurrence.facts().detail()["parser_message"].as_str().unwrap().to_string();
    assert!(parser.contains("duplicate key \"type\""), "{parser}");
    assert!(event.message().contains("The parser reported:") && event.message().contains(&parser), "{}", event.message());
}

#[test]
fn a_function_type_in_a_value_position_names_its_cause() {
    let error = compose_error(&[(
        "doc.md",
        "---\n$schema:\n  run: function(parameters(void); returns(string))\n---\nbody\n",
    )]);

    let (occurrence, event) = proven("darkmatter.schema_error", &error, "schema/malformed", "convert");

    assert_eq!(occurrence.facts().detail()["cause"], "function_type");
    assert!(event.message().contains("cannot type a value in a document schema"), "{}", event.message());
}

#[test]
fn a_schema_reference_that_looks_like_a_glob_says_it_is_read_literally() {
    let error = SchemaError::NoMatch { reference: "./docs/*.yaml".into(), bare_name: false, site: None };

    let (occurrence, event) = proven("darkmatter.schema_error", &error, "schema/missing-file", "no_match");

    assert_eq!(occurrence.facts().detail()["literal_glob"], true);
    assert!(event.message().contains("::file-links"), "{}", event.message());
    let plain = SchemaError::NoMatch { reference: "./docs/missing.yaml".into(), bare_name: false, site: None };
    let (occurrence, _) = proven("darkmatter.schema_error", &plain, "schema/missing-file", "no_match");
    assert!(occurrence.facts().detail().get("literal_glob").is_none());
}

#[test]
fn a_refused_schema_slot_read_names_its_gate_token() {
    let target = |location: &str| Box::new(ReadTarget {
        function: "load_data".into(),
        kind: darkmatter::markdown::compose::expression::functions::ReadKind::Content,
        location: ReadLocation::Local(location.into()),
        observed_hash: None,
    });
    for (refusal, code, reason) in [
        (GateRefusal::Denied, "schema/not-approved/rejected", "denied"),
        (GateRefusal::NetworkDenied, "schema/not-approved/rejected", "network_denied"),
        (GateRefusal::ApprovalRequired { needed: Vec::new() }, "schema/not-approved/non-interactive", "approval_required"),
    ] {
        let error = ExpressionError::SlotReadRefused { target: target("data/states.yaml"), refusal };
        let (occurrence, event) = proven("darkmatter.document_events", &error, code, reason);
        assert_eq!(occurrence.facts().detail()["reference"], "data/states.yaml");
        assert!(event.message().contains("data/states.yaml"), "{}", event.message());
        // `md`'s remedy: no host installed another.
        if reason == "network_denied" {
            assert_eq!(occurrence.facts().detail()["remedy"], "per_run_host");
            assert!(event.message().contains("--allow host=HOST"), "{}", event.message());
        } else {
            assert!(occurrence.facts().detail().get("remedy").is_none());
        }
    }
}

#[test]
fn a_schema_default_that_cannot_be_prepared_leads_its_validation_summaries() {
    use darkmatter::findings::{Diagnostic, DiagnosticSource, Severity};
    use darkmatter::user_events::document_schema::{ValidationProblemSite, validation_problems};
    use simplified_schema::yaml_documents::locating_problem;
    use simplified_schema::{JsonPointer, ValidationEvidence, ValidationProblem, ValidationProblemCode};
    let file = std::path::PathBuf::from("prompt.md");
    let default = ValidationProblem {
        code: ValidationProblemCode::ConstraintViolation,
        message: "the default could not be prepared".into(),
        schema_path: Some(JsonPointer::parse("/properties/count/default")),
        evidence: Some(ValidationEvidence::DefaultPreparationFailed),
        ..locating_problem(&["count".into()])
    };
    let missing = ValidationProblem {
        code: ValidationProblemCode::MissingRequired,
        message: "limit is required".into(),
        ..locating_problem(&["limit".into()])
    };
    let site = || ValidationProblemSite { source: Some(DiagnosticSource::file_only(Some(file.clone()))), ..Default::default() };
    let mut record = Diagnostic::projected("test.schema", Severity::Error, "invalid", None);
    validation_problems(&mut record, [(&default, site()), (&missing, site())], true);
    let occurrence = record.event.occurrence().expect("a typed event").clone();
    assert_eq!(occurrence.facts().classification.as_str(), "schema/malformed");
    assert_eq!(occurrence.facts().detail()["reason"], "default_preparation_failed");
    check_occurrence("darkmatter.validation_detail.schema", &occurrence).unwrap();
    let event = rendered(&occurrence);
    assert!(event.message().contains("The schema check found these problems, in order:"), "{}", event.message());
    assert!(event.message().contains("/limit"), "{}", event.message());
}

#[test]
fn an_unmet_list_requirement_quotes_only_the_validator() {
    let error = compose_error(&[
        ("doc.md", "Rows: {{ load_data('./needs.yaml') }}\n"),
        ("needs.yaml", "kind: list\n$schema:\n    topic: string(required)\nlist: [a]\n"),
    ]);
    let (occurrence, event) = proven("darkmatter.list_error", &error, "list/invalid-value", "missing");
    let detail = occurrence.facts().detail();
    assert_eq!((detail["position"].as_str(), detail["key"].as_str()), (Some("requirements"), Some("topic")), "{detail:#}");
    let quoted = detail["validator_message"].as_str().expect("the validator's words");
    assert!(event.message().contains("The validator reported:") && event.message().contains(quoted), "{}", event.message());
}
