//! F2/L1: the real Darkmatter producers of `data/*`, `directive/*`,
//! `heading/*`, and `style/*` send a typed `reason` token and only the facts
//! their producer index claims, and the shipped templates render them without
//! the fallback message or a quoted native `Display`.

use std::sync::Arc;

use darkmatter::findings::{Diagnostic, Severity};
use darkmatter::markdown::compose::report_diagnostics::error_diagnostics;
use darkmatter::markdown::compose::{ComposeContext, ComposeOptions};
use darkmatter::markdown::{Markdown, MarkdownError};
use darkmatter::user_events::UserEvent;
use darkmatter::user_events::catalog::EventOccurrence;
use darkmatter::user_events::producer_contracts::check_occurrence;

const FALLBACK: &str = "The message for this event could not be prepared.";

/// The finished event, proven to come from the selected template.
fn rendered(occurrence: &EventOccurrence) -> Arc<UserEvent> {
    let event = occurrence.finished();
    let code = event.facts().classification.as_str();
    let why = || {
        let (path, source) = darkmatter::user_events::catalog::embedded_sources().iter()
            .find(|(path, _)| *path == code).expect("an embedded template");
        match darkmatter::user_events::template::PreparedTemplate::parse(code, source) {
            Err(error) => format!("{path} does not prepare: {error:?}"),
            Ok(template) => format!("{path}: {:?}", template.render_value(&serde_json::to_value(event.facts()).unwrap()).err()),
        }
    };
    assert_ne!(event.title(), code, "the title fell back to the bare code: {}", why());
    assert_ne!(event.message(), FALLBACK, "{}", why());
    event
}

/// `occurrence`, checked against `producer`'s claim, with its code and token.
fn proven_occurrence(producer: &str, occurrence: &EventOccurrence, code: &str, reason: &str, native: &str) -> (Vec<String>, Arc<UserEvent>) {
    assert_eq!(occurrence.facts().classification.as_str(), code, "{native}");
    assert_eq!(occurrence.facts().detail()["reason"], reason, "{native}: {:#?}", occurrence.facts().detail());
    let paths = check_occurrence(producer, occurrence).unwrap_or_else(|mismatch| panic!("{native}: {mismatch}"));
    let event = rendered(occurrence);
    assert!(native.is_empty() || !event.message().contains(native), "the native message is quoted: {}", event.message());
    (paths, event)
}

/// The first classified record of `error`.
fn occurrence_of(error: &(dyn std::error::Error + 'static)) -> EventOccurrence {
    let records = error_diagnostics(error);
    records.iter().find_map(|record| record.event.occurrence().cloned())
        .unwrap_or_else(|| panic!("{error} has no occurrence: {records:#?}"))
}

fn proven(producer: &str, error: &(dyn std::error::Error + 'static), code: &str, reason: &str) -> (EventOccurrence, Vec<String>, Arc<UserEvent>) {
    let occurrence = occurrence_of(error);
    let (paths, event) = proven_occurrence(producer, &occurrence, code, reason, &error.to_string());
    (occurrence, paths, event)
}

/// The failure of composing `doc.md` among `files` in a fresh directory.
fn compose_error(files: &[(&str, &[u8])]) -> MarkdownError {
    let directory = tempfile::tempdir().unwrap();
    for (name, bytes) in files { std::fs::write(directory.path().join(name), bytes).unwrap(); }
    let file = directory.path().join("doc.md");
    let options = ComposeOptions::new_with_context(ComposeContext::capture_for_content(directory.path(), ""))
        .with_source_file(&file);
    let request = crate::request_support::request_at(directory.path(), options);
    match Markdown::try_from(file.as_path()) {
        Ok(markdown) => markdown.compose_with_warnings(&request).unwrap_err().error,
        Err(error) => error,
    }
}

fn data_case(call: &str, data: (&str, &[u8]), code: &str, reason: &str) -> (EventOccurrence, Vec<String>, Arc<UserEvent>) {
    let document = format!("# Data\n\n{{{{ {call} }}}}\n");
    let error = compose_error(&[("doc.md", document.as_bytes()), data]);
    proven("darkmatter.document_events.data", &error, code, reason)
}

#[test]
fn a_malformed_data_file_quotes_only_its_parser_and_keeps_the_data_location() {
    let (occurrence, paths, event) = data_case(r#"load_data("./people.json")"#, ("people.json", b"{\"a\": }"), "data/malformed", "syntax");
    let detail = occurrence.facts().detail();
    assert_eq!(detail["format"], "json");
    assert!(detail["parser_error"].as_str().is_some_and(|text| !text.is_empty()));
    assert!(detail["file"].as_str().unwrap().ends_with("people.json"));
    assert!(paths.iter().any(|path| path == "data_location.line"), "{paths:?}");
    assert!(event.message().contains("is not valid json"), "{}", event.message());

    let (occurrence, _, _) = data_case(r#"load_data("./people.json")"#, ("people.json", b"[\"a\xff\"]"), "data/malformed", "not_utf8");
    assert!(occurrence.facts().detail().get("parser_error").is_none());
    assert_eq!(occurrence.facts().detail()["data_location"]["byte_offset"], 3);
}

#[test]
fn a_header_that_cannot_name_fields_lists_each_column() {
    let (occurrence, _, event) = data_case(r#"load_data("./people.csv")"#, ("people.csv", b"First Name,first-name,!!\n1,2,3\n"),
        "data/malformed", "header_names");
    let columns = &occurrence.facts().detail()["columns"];
    assert_eq!(columns[0]["column"], 2);
    assert_eq!(columns[0]["collides_with"], 1);
    assert_eq!(columns[0]["key"], "firstName");
    assert_eq!(columns[1]["column"], 3);
    assert!(columns[1].get("collides_with").is_none());
    assert!(event.message().contains("names the field `firstName`, as column 1 does"), "{}", event.message());

    let (occurrence, _, _) = data_case(r#"load_data("./people.csv", null, {header: ["a"]})"#, ("people.csv", b"1,2\n"),
        "data/malformed", "header_width");
    assert_eq!((occurrence.facts().detail()["names"].as_u64(), occurrence.facts().detail()["fields"].as_u64()), (Some(1), Some(2)));
}

#[test]
fn contract_and_option_verdicts_name_their_typed_operands() {
    let (occurrence, _, _) = data_case(r#"load_data("./people.json", "number[]")"#, ("people.json", b"[\"x\"]"), "data/invalid-type", "contract_mismatch");
    let detail = occurrence.facts().detail();
    assert_eq!((detail["contract"].as_str(), detail["expected_type"].as_str()), (Some("number[]"), Some("number")));
    assert_eq!(detail["data_location"]["pointer"], "/0");

    // Passive verdicts, decided before the call runs, name the checked function.
    // A literal non-container contract is refused earlier as an argument type,
    // so the data verdict is driven directly.
    let error = darkmatter::markdown::compose::expression::ExpressionError::Data(Arc::new(
        darkmatter::markdown::compose::expression::data::DataError::NotAContainer { written: "string".into() }));
    let (occurrence, _, _) = proven("darkmatter.document_events.data", &error, "data/invalid-type", "not_a_container");
    assert_eq!(occurrence.facts().detail()["contract"], "string");
    let (occurrence, _, event) = data_case(r#"load_data("./people.json", "Person[]")"#, ("people.json", b"[]"), "data/not-allowed", "this_import");
    assert_eq!(occurrence.facts().detail()["type_name"], "Person");
    assert!(event.message().contains("`Person@./types.yaml`"), "{}", event.message());
    let (occurrence, _, _) = data_case(r#"load_data("./people.csv", "string[]")"#, ("people.csv", b"a\n1\n"), "data/ambiguous", "not_a_row");
    assert_eq!(occurrence.facts().detail()["element"], "string");
    let (occurrence, _, _) = data_case(r#"load_data("./people.json", null, {delimiter: ";"})"#, ("people.json", b"[]"),
        "data/invalid-option", "not_tabular");
    assert_eq!((occurrence.facts().detail()["option"].as_str(), occurrence.facts().detail()["format"].as_str()), (Some("delimiter"), Some("json")));
    let (occurrence, _, _) = data_case(r#"load_data("./people.csv", null, {header: ["a", "a"]})"#, ("people.csv", b"1,2\n"),
        "data/invalid-option", "repeated_column");
    assert_eq!(occurrence.facts().detail()["value"], "a");
    data_case(r#"load_data("./people.xlsx")"#, ("people.xlsx", b"x"), "data/unsupported", "unsupported_format");
}

/// Every violation of a contract used to arrive as `contract_mismatch` with
/// only two type names, so an extra key, a missing value, and a broken
/// constraint read the same.
#[test]
fn contract_violations_keep_the_rule_that_was_broken() {
    let contract = "{ name: string(required), age: number(min(0); required) }[]";
    let cases: [(&[u8], &str, Option<&str>, &str); 4] = [
        (b"[{\"name\": \"a\", \"age\": true}]", "wrong_type", None, "so they agree"),
        (b"[{\"age\": 1}]", "missing_required", None, "Add the value"),
        (b"[{\"name\": \"a\", \"age\": -1}]", "constraint", Some("min(0)"), "relax the constraint"),
        (b"[{\"name\": \"a\", \"age\": 1, \"nickname\": \"b\"}]", "unexpected_property", None, "Remove it from the data"),
    ];
    let mut messages = Vec::new();
    for (data, violation, constraint, remedy) in cases {
        let call = format!(r#"load_data("./people.json", "{contract}")"#);
        let (occurrence, _, event) = data_case(&call, ("people.json", data), "data/invalid-type", "contract_mismatch");
        let detail = occurrence.facts().detail();
        assert_eq!((detail["violation"].as_str(), detail["constraint"].as_str()), (Some(violation), constraint), "{detail:#}");
        assert!(detail["expected_type"].is_string() && detail["actual_type"].is_string() && detail["data_location"]["pointer"].is_string(), "{detail:#}");
        assert!(event.message().contains(remedy), "{violation}: {}", event.message());
        messages.push(event.message().to_string());
    }
    messages.dedup();
    assert_eq!(messages.len(), 4, "{messages:#?}");
}

#[test]
fn block_pairing_failures_name_the_directive_as_written() {
    let error = compose_error(&[("doc.md", b"# Doc\n\n::block when=\"true\"\nkept\n")]);
    let (occurrence, _, _) = proven("darkmatter.document_events.directives", &error, "directive/unclosed", "unterminated_block");
    assert_eq!(occurrence.facts().detail()["opening"], "::block when=\"true\"");
    let error = compose_error(&[("doc.md", b"# Doc\n\ntext\n::end-block\n")]);
    proven("darkmatter.document_events.directives", &error, "directive/unopened", "unmatched_end");
}

#[test]
fn an_unclosed_shell_block_names_its_opening_line() {
    let error = compose_error(&[("doc.md", b"# Doc\n\n::shell-block\necho hi\n")]);
    let (occurrence, _, _) = proven("darkmatter.execution.directives", &error, "directive/unclosed", "unterminated_block");
    assert_eq!(occurrence.facts().detail()["opening"], "::shell-block");
}

#[test]
fn directive_option_and_parse_failures_send_tokens_and_quote_only_parsers() {
    let error = compose_error(&[("doc.md", b"# Doc\n\n::file-links --dir ./ --depth deep\n")]);
    let (occurrence, _, _) = proven("darkmatter.document_events.directives", &error, "directive/invalid-option", "invalid_depth");
    assert_eq!((occurrence.facts().detail()["option"].as_str(), occurrence.facts().detail()["value"].as_str()), (Some("depth"), Some("deep")));
    // A file named by `--dir` is tolerated during composition; its typed verdict is the same.
    let error = MarkdownError::FileLinks(darkmatter::markdown::compose::FileLinksError::TargetNotDirectory {
        path: "./note.md".into(), line: 3, document: None, authored: None });
    let (occurrence, _, _) = proven("darkmatter.document_events.directives", &error, "directive/invalid-option", "not_a_directory");
    assert_eq!(occurrence.facts().detail()["directive"], "file-links");

    // A malformed disclosure is Darkmatter's own verdict: it sends the rule
    // token, and its sentence is not quoted as a parser's.
    let error = MarkdownError::MalformedDisclosure { failure: darkmatter::markdown::compose::directive_failure::DirectiveFailure::of(darkmatter::markdown::compose::directive_failure::DirectiveRule::Unclosed), reason: "disclosure block is missing `::end-disclosure`".into(), range: 0..4 };
    let (occurrence, _, _) = proven("darkmatter.document_events.directives", &error, "directive/malformed", "malformed_disclosure");
    assert_eq!(occurrence.facts().detail()["failure"], "unclosed", "{:#}", occurrence.facts().detail());
    crate::user_event_sentences::assert_no_inner_sentence(&error, &occurrence, &["disclosure block is missing `::end-disclosure`"]);
}

#[test]
fn a_directive_glob_refusal_names_its_variant_and_pattern() {
    use biscuit_file::GlobReferenceError;
    use darkmatter::markdown::compose::FileLinksError;
    let cases: Vec<(GlobReferenceError, &str, &str)> = vec![
        (GlobReferenceError::NoPositivePattern, "directive/invalid-option", "no_positive_pattern"),
        (GlobReferenceError::InvalidGlob { pattern: "[a".into(), message: "unclosed character class".into() }, "directive/invalid-option", "invalid_glob"),
        (GlobReferenceError::OutsideRepository { pattern: "&docs/*.md".into(), sigil: '&', reference_cwd: "/tmp".into() }, "directive/not-allowed", "outside_repository"),
        (GlobReferenceError::RelativeTreeEscape { pattern: "../*.md".into(), base_dir: "docs".into(), candidate: "/".into() }, "directive/not-allowed", "relative_tree_escape"),
    ];
    for (source, code, reason) in cases {
        let error = MarkdownError::FileLinks(FileLinksError::GlobReference { source: Arc::new(source), line: 3, document: None, authored: None });
        let (occurrence, _, _) = proven("darkmatter.document_events.directives", &error, code, reason);
        assert_eq!(occurrence.facts().detail()["option"], "glob");
    }
}

#[test]
fn heading_structure_issues_keep_their_order_and_typed_levels() {
    use darkmatter::markdown::normalize::{NormalizationError, validate_structure};
    let issues = validate_structure("## Root\n\n# Shallow\n\n## Back\n\n#### Deep\n\n# Second\n").issues;
    let error = MarkdownError::Normalization(NormalizationError::ValidationFailed(issues));
    let records = error_diagnostics(&error);
    let reasons: Vec<_> = records.iter().filter_map(|record| record.event.occurrence())
        .map(|occurrence| {
            check_occurrence("darkmatter.normalization_records", occurrence).unwrap_or_else(|mismatch| panic!("{mismatch}"));
            rendered(occurrence);
            occurrence.facts().detail()["reason"].as_str().unwrap().to_string()
        }).collect();
    assert_eq!(reasons, ["hierarchy_violation", "hierarchy_violation", "multiple_h1", "skipped_level"]);
    let skipped = records.iter().filter_map(|record| record.event.occurrence())
        .find(|occurrence| occurrence.facts().detail()["reason"] == "skipped_level").unwrap();
    assert_eq!((skipped.facts().detail()["level"].as_u64(), skipped.facts().detail()["previous_level"].as_u64()), (Some(4), Some(2)));
    assert!(skipped.finished().message().contains("Make it H3"), "{}", skipped.finished().message());

    let overflow = darkmatter::markdown::normalize::normalize("# A\n\n###### F\n", Some(darkmatter::markdown::normalize::HeadingLevel::H3))
        .unwrap_err();
    let (occurrence, _, _) = proven("darkmatter.normalization_records", &MarkdownError::Normalization(overflow), "heading/invalid-value", "level_overflow");
    let detail = occurrence.facts().detail();
    assert_eq!((detail["would_become"].as_u64(), detail["count"].as_u64(), detail["target"].as_u64()), (Some(8), Some(1), Some(3)), "{detail:#}");
}

#[test]
fn a_transcluded_heading_past_h6_defers_its_typed_facts_to_the_warning() {
    let directory = tempfile::tempdir().unwrap();
    std::fs::write(directory.path().join("child.md"), "# One\n\n## Two\n").unwrap();
    let file = directory.path().join("doc.md");
    std::fs::write(&file, "###### Six\n\n::file ./child.md\n").unwrap();
    let options = ComposeOptions::new_with_context(ComposeContext::capture_for_content(directory.path(), "")).with_source_file(&file);
    let request = crate::request_support::request_at(directory.path(), options);
    let composed = Markdown::try_from(file.as_path()).unwrap().compose_with_warnings(&request).unwrap();
    let occurrences: Vec<_> = composed.1.warnings.iter()
        .filter(|warning| warning.code.as_deref() == Some(darkmatter::markdown::compose::report_diagnostics::TRANSCLUSION_HEADING_OVERFLOW_CODE))
        .map(|warning| {
            let mut record = Diagnostic::actionable("dm.transclusion.heading_overflow", Severity::Warning, warning.message.clone(), "");
            darkmatter::markdown::compose::report_diagnostics::document_events::attach_warning(warning, &mut record);
            record.event.occurrence().cloned().expect("a classified overflow")
        }).collect();
    assert!(!occurrences.is_empty(), "{:#?}", composed.1.warnings);
    for occurrence in &occurrences {
        proven_occurrence("darkmatter.document_events.headings", occurrence, "heading/invalid-value", "transclusion_overflow", "Heading overflow at line");
        assert!(occurrence.facts().detail()["would_become"].as_u64().is_some_and(|level| level > 6));
    }
}

/// A number the loader refuses is a rule and the number as written, never
/// the loader's sentence in the field that quotes the YAML parser; only the
/// parser's own refusal is quoted.
#[test]
fn a_frontmatter_number_the_loader_refuses_sends_the_rule_not_a_quotation() {
    let mut messages = std::collections::BTreeSet::new();
    for (number, rule, wording) in [
        ("9007199254740993", "number_inexact", "cannot be held exactly"),
        (".inf", "number_not_finite", "is not finite"),
        ("1e-400", "number_underflow", "would become 0"),
    ] {
        let text = format!("---\nn: {number}\n---\nBody.\n");
        let error = compose_error(&[("doc.md", text.as_bytes())]);
        let (occurrence, _, event) = proven("darkmatter.document_events", &error, "frontmatter/malformed", "yaml_syntax");
        let detail = occurrence.facts().detail();
        assert_eq!((detail["rule"].as_str(), detail["number"].as_str()), (Some(rule), Some(number)), "{detail:#}");
        assert!(detail.get("parser_message").is_none(), "{detail:#}");
        crate::user_event_sentences::assert_no_inner_sentence(&error, &occurrence, &["quote it to keep it as text"]);
        let message = event.message().replace('\\', "");
        assert!(message.contains(wording) && message.contains(number), "{rule}: {message}");
        assert!(messages.insert(message), "{rule} repeats another rule's message");
    }
    let error = compose_error(&[("doc.md", b"---\nn: [1\n---\nBody.\n")]);
    let (occurrence, _, event) = proven("darkmatter.document_events", &error, "frontmatter/malformed", "yaml_syntax");
    let detail = occurrence.facts().detail();
    assert!(detail.get("rule").is_none() && detail["parser_message"].as_str().is_some_and(|quoted| !quoted.is_empty()), "{detail:#}");
    assert!(event.message().contains("The YAML parser reported"), "{}", event.message());
}

fn style_dir() -> tempfile::TempDir { tempfile::tempdir().unwrap() }

fn style_problems(layers: &[darkmatter::style::StyleLayer]) -> Vec<darkmatter::style::StyleProblem> {
    darkmatter::style::prepare_style_layers(layers, None, darkmatter::style::StylePreparationPolicy::render())
        .expect_err("the style is refused").problems
}

fn style_occurrence(problem: &darkmatter::style::StyleProblem) -> EventOccurrence {
    use darkmatter::markdown::compose::report_diagnostics::document_events::style_problem;
    let mut record = Diagnostic::actionable(problem.code, Severity::Error, problem.to_string(), "");
    style_problem(&mut record, problem, true);
    record.event.occurrence().cloned().expect("a classified style problem")
}

#[test]
fn style_rule_verdicts_send_their_typed_kind() {
    use darkmatter::style::{StyleLayer, StyleSetter};
    use serde_json::json;
    let dir = style_dir();
    let context = || biscuit_file::FileResolutionContext::new(dir.path().to_path_buf());
    let cases: Vec<(StyleLayer, &str, &str)> = vec![
        (StyleLayer::document(json!("wide"), "doc.md", context(), None), "style/invalid-value", "not_a_mapping"),
        (StyleLayer::file(json!(["a"]), "print.yaml", context(), None), "style/invalid-type", "root_not_a_mapping"),
        (StyleLayer::file(json!({"page": {"unknown-key": null}}), "print.yaml", context(), None), "style/empty", "empty_file"),
        (StyleLayer::document(json!({"ml": 2, "page": {"margin-left": 3}}), "doc.md", context(), None), "style/conflict", "spelling_conflict"),
        (StyleLayer::document(json!({"page": {"margin-left": "2px"}}), "doc.md", context(), None), "style/invalid-value", "invalid_length"),
        (StyleLayer::setters(vec![StyleSetter::new("page.margin-left=2", simplified_schema::PropertyPath::parse("page.margin-left").unwrap(), "2")], context()),
            "style/invalid-value", "setter_not_style"),
    ];
    for (layer, code, reason) in cases {
        let problems = style_problems(std::slice::from_ref(&layer));
        let problem = problems.iter().find(|problem| style_occurrence(problem).facts().classification.as_str() == code)
            .unwrap_or_else(|| panic!("{code}: {problems:#?}"));
        let occurrence = style_occurrence(problem);
        proven_occurrence("darkmatter.document_events.styles", &occurrence, code, reason, &problem.message);
    }
}

/// A style value's refusal names the rule it broke, and the template words
/// one remedy per rule: the validator's own sentence is never quoted.
#[test]
fn a_style_value_refusal_sends_the_rule_and_the_template_words_its_remedy() {
    use darkmatter::style::StyleLayer;
    use serde_json::json;
    let dir = style_dir();
    let context = || biscuit_file::FileResolutionContext::new(dir.path().to_path_buf());
    let cases = [
        (json!({"page": {"margin-left": "2px"}}), "invalid_length", "unsupported_unit", "Write the length in `ch` or `%`"),
        (json!({"page": {"margin-left": "-2ch"}}), "invalid_length", "negative", "a length cannot be negative"),
        (json!({"page": {"color": "#12"}}), "invalid_color", "hex_length", "3, 6, or 8 digits"),
        (json!({"page": {"color": "red-500/200"}}), "invalid_color", "opacity_range", "above 100"),
        (json!({"markdown": {"indentation": 3}}), "invalid_rule", "rule_value", "holds a value it does not accept"),
        (json!({"markdown": 5}), "invalid_rule", "rules_not_mapping", "must be a mapping of formatting rules"),
    ];
    let mut messages = std::collections::BTreeSet::new();
    for (style, reason, rule, wording) in cases {
        let layer = StyleLayer::document(style, "doc.md", context(), None);
        let problems = style_problems(std::slice::from_ref(&layer));
        let problem = problems.iter().find(|problem| style_occurrence(problem).facts().detail()["reason"] == reason)
            .unwrap_or_else(|| panic!("{reason}: {problems:#?}"));
        let occurrence = style_occurrence(problem);
        let (_, event) = proven_occurrence("darkmatter.document_events.styles", &occurrence, "style/invalid-value", reason, &problem.message);
        let detail = occurrence.facts().detail();
        assert_eq!(detail["rule"], rule, "{detail}");
        assert!(detail.get("validator_message").is_none(), "{detail}");
        let message = event.message().replace('\\', "");
        assert!(message.contains(wording), "{rule}: {message}");
        assert!(messages.insert(message), "{rule} repeats another rule's message");
    }
}

#[test]
fn style_key_warnings_and_highlighting_send_tokens() {
    use darkmatter::style::StyleLayer;
    use serde_json::json;
    let dir = style_dir();
    let layer = StyleLayer::document(json!({"page": {"max_width": 80, "lft-margin": 1}}), "doc.md",
        biscuit_file::FileResolutionContext::new(dir.path().to_path_buf()), None);
    let prepared = darkmatter::style::prepare_style_layers(&[layer], None, darkmatter::style::StylePreparationPolicy::render()).unwrap();
    let mut seen = Vec::new();
    for diagnostic in prepared.diagnostics() {
        let mut record = Diagnostic::actionable("dm.style.warning", Severity::Warning, diagnostic.message().unwrap_or_default(), "");
        darkmatter::markdown::compose::report_diagnostics::document_events::style_warning(&mut record, diagnostic, true);
        let Some(occurrence) = record.event.occurrence().cloned() else { continue };
        let reason = occurrence.facts().detail()["reason"].as_str().unwrap().to_string();
        let code = occurrence.facts().classification.as_str().to_string();
        proven_occurrence("darkmatter.document_events.styles", &occurrence, &code, &reason, &diagnostic.message().unwrap_or_default());
        seen.push(reason);
    }
    assert!(seen.contains(&"deprecated_key".to_string()) && seen.contains(&"unknown_key".to_string()), "{seen:?}");

    let error = MarkdownError::ThemeLoad("no such scope".into());
    let (occurrence, _, _) = proven("darkmatter.document_events.styles", &error, "style/invalid-value", "highlight_failed");
    assert_eq!(occurrence.facts().detail()["parser_message"], "no such scope");
}

#[test]
fn an_unclosed_shell_block_is_named_by_its_opening_line() {
    let error = compose_error(&[("doc.md", b"# Doc\n\n::shell-block\necho hi\n")]);
    let (occurrence, _, _) = proven("darkmatter.document_events.directives", &error, "directive/unclosed", "unterminated_block");
    assert_eq!((occurrence.facts().detail()["directive"].as_str(), occurrence.facts().detail()["opening"].as_str()),
        (Some("shell-block"), Some("::shell-block")));
}
