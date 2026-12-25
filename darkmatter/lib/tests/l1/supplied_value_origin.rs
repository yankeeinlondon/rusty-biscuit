//! A finding about any frontmatter value a supplier won (`--set`, a data
//! override, a setter, `--state` filling an absent key) has no position in
//! the document: the key's line there holds the value the supplier displaced.
//! The document's own value keeps its position, so each case has an authored
//! control that differs only in who wrote the value.
//!
//! Section values (`prologue:`/`epilogue:`) are covered per construct and
//! route in [`section_value_origin`](super::section_value_origin).

use biscuit_file::FileResolutionContext;
use darkmatter::findings::Diagnostic;
use darkmatter::markdown::Markdown;
use darkmatter::markdown::compose::report_diagnostics::{
    error_diagnostics, reference_issue_row, warning_diagnostics,
};
use darkmatter::markdown::compose::setters::{SetterPlan, TokenClass, classify_token};
use darkmatter::markdown::compose::{ComposeContext, ComposeOptions, ComposeRequest, Supplier};
use darkmatter::markdown::reference::types::ReferenceGraphOptions;
use darkmatter::markdown::reference::validate::ReferenceValidationOptions;
use serde_json::{Value, json};
use std::path::Path;
use tempfile::TempDir;

/// The supplier of a run's value, and the phrase a finding names it by.
#[derive(Debug, Clone, Copy)]
enum Winner {
    Authored,
    SetOverride,
    DataOverride,
    Setter,
    State,
}

const SUPPLIERS: [Winner; 4] = [Winner::SetOverride, Winner::DataOverride, Winner::Setter, Winner::State];

impl Winner {
    fn noun(self) -> &'static str {
        match self {
            Self::Authored => "",
            Self::SetOverride => "a command-line override (`--set`)",
            Self::DataOverride => "the task's `with.KEY`",
            Self::Setter => "the command-line setter `KEY=",
            Self::State => "the composition state (`--state`)",
        }
    }
}

fn repository() -> TempDir {
    let repo = TempDir::new().unwrap();
    std::fs::create_dir_all(repo.path().join(".git")).unwrap();
    repo
}

fn base_request(root: &Path) -> ComposeRequest {
    let home = root.join(".home");
    std::fs::create_dir_all(&home).unwrap();
    let context = FileResolutionContext::from_snapshot(root, None, std::collections::HashMap::new())
        .with_repository_root(root);
    let options = ComposeOptions::new_with_context(ComposeContext::capture_for_content(root, ""))
        .with_config_snapshot(crate::request_support::shell_config(&home, &[]));
    crate::request_support::request_in(options, context)
}

/// A document declaring `schema`, whose line 5 writes `key: authored` (or
/// `key: null` for `--state`, which fills only that), and the request in
/// which `winner` makes `value` the effective one.
fn case(root: &Path, winner: Winner, schema: &str, key: &str, authored: &str, value: &str) -> (Markdown, ComposeRequest) {
    let line = match winner {
        Winner::Authored => value.to_string(),
        Winner::State => "null".to_string(),
        _ => authored.to_string(),
    };
    let text = format!("---\n$schema:\n  {key}: {schema}\nother: x\n{key}: {}\n---\n\nBody.\n", quoted(&line));
    let path = root.join("doc.md");
    std::fs::write(&path, text).unwrap();
    let supplied = json!({ key: value });
    let request = base_request(root).map_options(|options| match winner {
        Winner::Authored => options,
        Winner::SetOverride => options.with_set_overrides(supplied),
        Winner::DataOverride => options
            .with_data_overrides(supplied)
            .with_value_suppliers([(key.to_string(), Supplier::new(format!("the task's `with.{key}`")))]),
        Winner::Setter => {
            let token = format!("{key}={value}");
            let TokenClass::Setter(setter) = classify_token(&token) else { panic!("`{token}` is not a setter") };
            options.with_setters(SetterPlan::new([setter]).expect("the plan settles"))
        }
        Winner::State => options.with_external_state(supplied),
    });
    (Markdown::try_from(path.as_path()).unwrap(), request)
}

/// `value` as a YAML scalar, `null` excepted.
fn quoted(value: &str) -> String {
    if value == "null" { value.to_string() } else { format!("{value:?}") }
}

/// The records of composing `case`: the failure's, else the warnings'.
fn records(md: &Markdown, request: &ComposeRequest) -> Vec<Diagnostic> {
    match md.compose_with(request) {
        Ok((_, report)) => warning_diagnostics(report.warnings.iter()),
        Err(error) => error_diagnostics(&error),
    }
}

fn one<'r>(records: &'r [Diagnostic], code: &str, shape: &str) -> &'r Diagnostic {
    let found: Vec<_> = records.iter().filter(|record| record.code == code).collect();
    let [record] = found.as_slice() else { panic!("{shape}: one `{code}` record: {records:#?}") };
    record
}

fn assert_file_only(record: &Diagnostic, shape: &str) {
    let source = record.source.as_ref().unwrap_or_else(|| panic!("{shape}: {record:#?}"));
    assert!(source.file.as_ref().is_some_and(|file| file.ends_with("doc.md")), "{shape}: {record:#?}");
    assert_eq!((source.line, source.column), (None, None), "{shape}: no place in the document: {record:#?}");
    assert!(record.span.is_none(), "{shape}: {record:#?}");
}

#[test]
fn a_schema_problem_with_a_supplied_value_has_no_position_and_names_its_supplier() {
    let repo = repository();
    let (md, request) = case(repo.path(), Winner::Authored, "number", "count", "3", "abc");
    let authored = records(&md, &request);
    let record = one(&authored, "dm.schema.type_mismatch", "authored");
    assert_eq!(record.source.as_ref().unwrap().line, Some(5), "{record:#?}");
    for winner in SUPPLIERS {
        let shape = format!("{winner:?}");
        let (md, request) = case(repo.path(), winner, "number", "count", "3", "abc");
        let found = records(&md, &request);
        let record = one(&found, "dm.schema.type_mismatch", &shape);
        assert_file_only(record, &shape);
        // A setter's problem names the setter in the setter's own wording.
        let noun = match winner {
            Winner::Setter => "from the setter `count=abc`".to_string(),
            winner => winner.noun().replace("KEY", "count"),
        };
        assert!(record.message.contains(&noun), "{shape}: names `{noun}`: {record:#?}");
        // Fixing only the supplied value clears the finding.
        let (md, request) = case(repo.path(), winner, "number", "count", "3", "4");
        assert!(records(&md, &request).is_empty(), "{shape}");
    }
    // `--state` loses to a written value, whose problem stays at its line.
    let (md, request) = case(repo.path(), Winner::Authored, "number", "count", "3", "abc");
    let request = request.map_options(|options| options.with_external_state(json!({ "count": 4 })));
    let losing = records(&md, &request);
    assert_eq!(one(&losing, "dm.schema.type_mismatch", "state loses").source.as_ref().unwrap().line, Some(5));
}

/// Who supplied a refused value is a typed fact of the event (`via`), and the
/// template writes the sentence: the validator's quoted words never carry the
/// clause the native message appends.
#[test]
fn a_supplied_values_event_names_its_supplier_as_a_token() {
    let repo = repository();
    let occurrence = |record: &Diagnostic| record.event.occurrence().cloned().unwrap_or_else(|| panic!("{record:#?}"));
    let mut seen = std::collections::BTreeMap::new();
    for (winner, via) in [
        (Winner::Authored, "frontmatter"), (Winner::Setter, "setter"), (Winner::DataOverride, "caller"), (Winner::State, "state"),
    ] {
        let shape = format!("{winner:?}");
        let (md, request) = case(repo.path(), winner, "number", "count", "3", "abc");
        let found = records(&md, &request);
        let record = one(&found, "dm.schema.type_mismatch", &shape);
        let occurrence = occurrence(record);
        let detail = occurrence.facts().detail();
        assert_eq!((detail["via"].as_str(), detail["property"].as_str()), (Some(via), Some("/count")), "{shape}: {detail:#}");
        assert_eq!(detail.get("setter_argument").and_then(Value::as_str), matches!(winner, Winner::Setter).then_some("count=abc"), "{shape}");
        let quoted = detail["validator_message"].as_str().unwrap_or_else(|| panic!("{shape}: {detail:#}"));
        assert!(!quoted.contains("came from") && !quoted.contains("from the setter"), "{shape}: {quoted}");
        assert!(!occurrence.evidence().notes.iter().any(|note| note.contains("came from")), "{shape}: {:?}", occurrence.evidence().notes);
        seen.insert(via, (quoted.to_string(), occurrence.finished().message().to_string()));
    }
    let words: std::collections::BTreeSet<_> = seen.values().map(|(quoted, _)| quoted).collect();
    assert_eq!(words.len(), 1, "the validator said the same of every supplier: {seen:#?}");
    let messages: std::collections::BTreeSet<_> = seen.values().map(|(_, message)| message).collect();
    assert_eq!(messages.len(), seen.len(), "each supplier has its own sentence: {seen:#?}");
    assert!(seen["setter"].1.contains("The value comes from a setter"), "{}", seen["setter"].1);

    // A child takes the value from the document that includes it.
    std::fs::write(repo.path().join("child.md"), "---\n$schema:\n  count: number\n---\n\nChild.\n").unwrap();
    std::fs::write(repo.path().join("doc.md"), "---\ncount: abc\n---\n\n::file ./child.md\n").unwrap();
    let md = Markdown::try_from(repo.path().join("doc.md").as_path()).unwrap();
    let request = base_request(repo.path()).map_options(|options| options.with_fail_fast(true));
    let found = error_diagnostics(&md.compose_with(&request).expect_err("the child is refused"));
    let parent = occurrence(one(&found, "dm.schema.type_mismatch", "parent"));
    let detail = parent.facts().detail();
    assert_eq!(detail["via"], "parent", "{detail:#}");
    assert_eq!(detail["validator_message"].as_str(), Some(seen["setter"].0.as_str()), "{detail:#}");
    assert!(parent.finished().message().contains("The value comes from the parent document"), "{}", parent.finished().message());
    assert!(!messages.contains(&parent.finished().message().to_string()));
}

/// A lifecycle supplier is told apart by its operation and the names it
/// proves, in the schema event (`via`), the expression event, and the
/// reference event (`supplier`); no event carries the native noun.
#[test]
fn a_lifecycle_supplier_is_named_by_its_action_key_and_event() {
    let repo = repository();
    let occurrence = |record: &Diagnostic| record.event.occurrence().cloned().unwrap_or_else(|| panic!("{record:#?}"));
    let suppliers = [
        (Supplier::lifecycle_action("retry", "count"), json!({"via": "lifecycle_action", "supplier_action": "retry", "supplier_key": "count"}),
            "The value comes from the `retry` action's `with.count`."),
        (Supplier::lifecycle_set(None), json!({"via": "lifecycle_set"}), "The value comes from a lifecycle `set` earlier in the run."),
        (Supplier::lifecycle_set(Some("initialize")), json!({"via": "lifecycle_set", "supplier_event": "initialize"}),
            "The value comes from a `set` action in the `initialize` event."),
        (Supplier::task_with("count"), json!({"via": "with", "supplier_key": "count"}), "The value comes from the task's `with.count`."),
    ];
    let mut messages = std::collections::BTreeSet::new();
    for (supplier, facts, sentence) in suppliers {
        let noun = supplier.noun().to_string();
        let (md, request) = case(repo.path(), Winner::DataOverride, "number", "count", "3", "abc");
        let request = request.map_options(|options| options.with_value_suppliers([("count".to_string(), supplier.clone())]));
        let found = records(&md, &request);
        let schema = occurrence(one(&found, "dm.schema.type_mismatch", &noun));
        let detail = schema.facts().detail();
        for (field, value) in facts.as_object().unwrap() {
            assert_eq!(&detail[field], value, "{noun}: {detail:#}");
        }
        for field in ["supplier_action", "supplier_key", "supplier_event", "setter_argument"] {
            assert_eq!(detail.get(field).is_some(), facts.get(field).is_some(), "{noun}: `{field}` is sent only when known: {detail:#}");
        }
        let message = schema.finished().message().replace('\\', "");
        assert!(message.contains(sentence), "{noun}: {message}");
        crate::user_event_sentences::assert_no_generated_sentence(&schema, &[noun.as_str()]);
        assert!(messages.insert(message), "{noun}: each supplier has its own message");

        // The same supplier of a failing expression and of a missing section file.
        let (md, request) = case(repo.path(), Winner::SetOverride, "string", "title", "plain", "{{ 1 + }}");
        let request = request.map_options(|options| options.with_value_suppliers([("title".to_string(), supplier.clone())]));
        let found = error_diagnostics(&md.compose_with(&request).expect_err("refused"));
        let [record] = found.as_slice() else { panic!("{noun}: {found:#?}") };
        let expression = occurrence(record);
        let detail = expression.facts().detail();
        assert_eq!((expression.facts().classification.as_str(), &detail["supplier"]), ("expression/malformed", &facts["via"]), "{noun}: {detail:#}");
        assert_eq!(detail.get("supplier_key"), facts.get("supplier_key"), "{noun}: {detail:#}");
        assert!(record.display.notes.is_empty(), "{noun}: {:?}", record.display.notes);
        let said = expression.finished().message().replace('\\', "");
        let came_from = sentence.trim_start_matches("The value comes from ").trim_end_matches('.');
        assert!(said.contains(&format!("The value of `title` came from {came_from}, not from the document.")), "{noun}: {said}");
        crate::user_event_sentences::assert_no_generated_sentence(&expression, &[noun.as_str()]);

        std::fs::write(repo.path().join("doc.md"), "---\nprologue: ./old.md\n---\n\nBody.\n").unwrap();
        let md = Markdown::try_from(repo.path().join("doc.md").as_path()).unwrap();
        let request = base_request(repo.path()).map_options(|options| {
            options.with_data_overrides(json!({ "prologue": "./absent.md" })).with_value_suppliers([("prologue".to_string(), supplier.clone())])
        });
        let found = error_diagnostics(&md.compose_with(&request).expect_err("the section file is absent"));
        let section = occurrence(one(&found, "dm.reference.missing_transclusion", &noun));
        let detail = section.facts().detail();
        assert_eq!((section.facts().classification.as_str(), &detail["supplier"]), ("transclude/missing-file", &facts["via"]), "{noun}: {detail:#}");
        assert_eq!(detail.get("supplier_action"), facts.get("supplier_action"), "{noun}: {detail:#}");
        let said = section.finished().message().replace('\\', "");
        assert!(said.contains(&format!("The reference came from {came_from}, not from the document.")), "{noun}: {said}");
        crate::user_event_sentences::assert_no_generated_sentence(&section, &[noun.as_str()]);
    }
}

#[test]
fn a_frontmatter_command_a_supplier_wrote_has_no_line_in_compose_or_preflight() {
    let repo = repository();
    // `--set` and a setter are templates a person wrote; a data override is
    // never run, and `--state` fills only a null key.
    for winner in [Winner::Authored, Winner::SetOverride, Winner::Setter, Winner::State] {
        // A command with no executable fails to parse; `echo` needs approval.
        for (value, code) in
            [("$(false)", "dm.directive.parse_failure"), ("$(echo hi)", "dm.shell.failure")]
        {
            let (md, request) = case(repo.path(), winner, "string", "title", "plain", value);
            let mut checked = vec![("compose", records(&md, &request))];
            if let Err(error) = md.compose_preflight(&request) {
                checked.push(("preflight", error_diagnostics(&error)));
            }
            for (route, records) in checked {
                let shape = format!("{winner:?} {value} {route}");
                let record = one(&records, code, &shape);
                match winner {
                    Winner::Authored => assert_eq!(record.source.as_ref().unwrap().line, Some(5), "{shape}: {record:#?}"),
                    _ => assert_file_only(record, &shape),
                }
            }
        }
    }
}

#[test]
fn an_expression_failure_names_the_supplier_that_wrote_the_value() {
    let repo = repository();
    for winner in [Winner::SetOverride, Winner::Setter, Winner::State] {
        for value in ["{{ 1 + }}", "{{ length(1, 2, 3) }}"] {
            let shape = format!("{winner:?} {value}");
            let (md, request) = case(repo.path(), winner, "string", "title", "plain", value);
            let Err(error) = md.compose_with(&request) else { panic!("{shape}: refused") };
            let records = error_diagnostics(&error);
            let [record] = records.as_slice() else { panic!("{shape}: {records:#?}") };
            // A supplied expression names no document position; a host adds the
            // composed file alone.
            let line = record.source.as_ref().and_then(|source| source.line);
            assert!(line.is_none() && record.span.is_none(), "{shape}: {record:#?}");
        }
    }
    // A host's own supplier is named, never the `--set` default.
    let (md, request) = case(repo.path(), Winner::SetOverride, "string", "title", "plain", "{{ 1 + }}");
    let request = request.map_options(|options| {
        options.with_value_suppliers([("title".to_string(), Supplier::new("the host's own flag"))])
    });
    let error = md.compose_with(&request).expect_err("refused");
    let block = biscuit_terminal::errors::BlockError::report_block_error(
        &error,
        &biscuit_terminal::terminal::Terminal::default(),
    );
    let block = biscuit_terminal::utils::escape_codes::strip_escape_codes(&block);
    assert!(block.contains("the host's own flag") && !block.contains("--set"), "{block}");
}

#[test]
fn an_undeclared_read_in_a_supplied_value_has_no_line() {
    let repo = repository();
    for winner in [Winner::Authored, Winner::SetOverride, Winner::Setter] {
        let shape = format!("{winner:?}");
        let (md, request) = case(repo.path(), winner, "string", "title", "plain", "{{ nosuch }}");
        let records = records(&md, &request);
        let record = one(&records, "dm.expression.undeclared_property", &shape);
        match winner {
            Winner::Authored => assert_eq!(record.source.as_ref().unwrap().line, Some(5), "{shape}: {record:#?}"),
            _ => assert_file_only(record, &shape),
        }
    }
}

/// A combined report's row and a fileless document's recovery both name the
/// supplier of a missing section target.
#[test]
fn a_reference_row_and_a_fileless_recovery_name_the_supplier() {
    let repo = repository();
    std::fs::write(repo.path().join("old.md"), "# Old\n").unwrap();
    let path = repo.path().join("doc.md");
    std::fs::write(&path, "---\nprologue: ./old.md\n---\n\nBody.\n").unwrap();
    let md = Markdown::try_from(path.as_path()).unwrap();
    let request = base_request(repo.path())
        .map_options(|options| options.with_set_overrides(json!({ "prologue": "./clip.md" })));
    let report = md
        .validate_references(ReferenceValidationOptions::with_graph(ReferenceGraphOptions::with_compose(&request)))
        .unwrap();
    let [issue] = report.issues.as_slice() else { panic!("{report:#?}") };
    let row = reference_issue_row(issue);
    assert_eq!(row.message, "file not found in prologue: (the value came from a command-line override (`--set`))");
    assert_file_only(&row, "reference row");

    let gone: Value = json!(biscuit_file::to_forward_slash_string(&repo.path().join("gone.md")));
    let fileless = Markdown::try_from_content("---\nprologue: ./old.md\n---\nBody.\n").unwrap();
    for recover in [true, false] {
        let request = base_request(repo.path()).map_options(|options| {
            options.with_set_overrides(json!({ "prologue": gone })).with_allow_missing_transclusions(recover)
        });
        let records = records(&fileless, &request);
        let record = one(&records, "dm.reference.missing_transclusion", &format!("recover {recover}"));
        assert!(record.message.contains("(the value came from a command-line override (`--set`))"), "{record:#?}");
        assert!(record.source.as_ref().is_none_or(|source| source.line.is_none()), "{record:#?}");
    }
}

/// A shell failure's status block excerpts the document's line only when the
/// document wrote the value.
#[test]
fn a_supplied_commands_error_block_shows_no_document_line() {
    let repo = repository();
    for (winner, excerpted) in [(Winner::Authored, true), (Winner::SetOverride, false), (Winner::Setter, false)] {
        let authored = if excerpted { "$(false)" } else { "plain" };
        let (md, request) = case(repo.path(), winner, "string", "title", authored, "$(false)");
        let error = md.compose_with(&request).expect_err("refused");
        let block = biscuit_terminal::errors::BlockError::report_block_error(
            &error,
            &biscuit_terminal::terminal::Terminal::default(),
        );
        let block = biscuit_terminal::utils::escape_codes::strip_escape_codes(&block);
        assert!(block.contains("frontmatter.title"), "{winner:?}: {block}");
        assert_eq!(block.contains("title: \"") , excerpted, "{winner:?}: {block}");
        assert!(excerpted || !block.contains("```"), "{winner:?}: {block}");
    }
}

/// Near-miss key advice on a supplied value has no position either.
#[test]
fn key_advice_on_a_supplied_value_has_no_position() {
    let repo = repository();
    let path = repo.path().join("doc.md");
    let text = "---\n$schema:\n  prompt: string\n  \"<string>\": unknown\n  $advise-unknown-keys: [agent]\npromt: y\n---\n\nBody.\n";
    std::fs::write(&path, text).unwrap();
    let md = Markdown::try_from(path.as_path()).unwrap();
    let authored = records(&md, &base_request(repo.path()));
    let record = one(&authored, "dm.schema.near_miss_key", "authored");
    assert_eq!(record.source.as_ref().unwrap().line, Some(6), "{record:#?}");
    let site = record.captured().unwrap_or_else(|| panic!("the authored key is captured: {record:#?}"));
    assert_eq!(&site.source()[site.marked()], "promt: y", "{record:#?}");
    assert_eq!(&**site.source(), text, "the site shares the loaded document");
    let supplied = base_request(repo.path()).map_options(|options| options.with_set_overrides(json!({ "promt": "z" })));
    let found = records(&md, &supplied);
    let record = one(&found, "dm.schema.near_miss_key", "supplied");
    assert_file_only(record, "supplied advice");
    assert!(record.captured().is_none(), "a supplied value has no authored site: {record:#?}");
}

/// The schema document of the nested cases: line 7 writes `meta.label`, and
/// `qty` is written there as `qty` or left out.
fn nested_case(root: &Path, qty: Option<&str>) -> Markdown {
    let line = qty.map(|qty| format!("  qty: {qty}\n")).unwrap_or_default();
    let text = format!(
        "---\n$schema:\n  meta:\n    qty: number\n    label: string\nmeta:\n  label: x\n{line}---\n\nBody.\n"
    );
    let path = root.join("doc.md");
    std::fs::write(&path, text).unwrap();
    Markdown::try_from(path.as_path()).unwrap()
}

#[test]
fn a_state_value_filled_below_a_written_mapping_is_not_located_in_the_document() {
    let repo = repository();
    let state = |value: Value| base_request(repo.path()).map_options(|options| options.with_external_state(json!({ "meta": value })));
    // `--state` fills a nested key the document leaves out, or writes `null`.
    for qty in [None, Some("null")] {
        let found = records(&nested_case(repo.path(), qty), &state(json!({ "qty": "abc" })));
        let record = one(&found, "dm.schema.type_mismatch", &format!("{qty:?}"));
        assert_file_only(record, &format!("{qty:?}"));
        assert!(record.message.contains("the value came from the composition state (`--state`)"), "{record:#?}");
    }
    // An unknown key it fills is supplied too.
    let found = records(&nested_case(repo.path(), None), &state(json!({ "qtyy": 1 })));
    assert_file_only(one(&found, "dm.schema.unknown_key", "unknown nested key"), "unknown nested key");
    // The document's own value wins over the state and keeps its place.
    let found = records(&nested_case(repo.path(), Some("abc")), &state(json!({ "qty": 4 })));
    let record = one(&found, "dm.schema.type_mismatch", "authored");
    assert_eq!(record.source.as_ref().unwrap().line, Some(8), "{record:#?}");
    assert!(!record.message.contains("the value came from"), "{record:#?}");
}

#[test]
fn a_read_below_a_partly_supplied_mapping_has_no_line() {
    let repo = repository();
    let path = repo.path().join("doc.md");
    std::fs::write(&path, "---\nmeta:\n  label: x\n---\n\nBody.\n").unwrap();
    let md = Markdown::try_from(path.as_path()).unwrap();
    for (value, code) in [
        ("{{ nosuch }}", "dm.expression.undeclared_property"),
        ("{{ length(1, 2, 3) }}", "dm.expression.incompatible_call"),
        ("{{ 1 + }}", "dm.expression.parse_failure"),
    ] {
        let request = base_request(repo.path())
            .map_options(|options| options.with_external_state(json!({ "meta": { "filled": value } })));
        let found = records(&md, &request);
        let record = one(&found, code, value);
        assert!(record.source.as_ref().is_none_or(|source| source.line.is_none()), "{record:#?}");
        assert!(record.span.is_none(), "{record:#?}");
    }
}

/// A value a child inherits names the including document, never `--state`.
#[test]
fn an_inherited_value_names_the_including_document() {
    let repo = repository();
    let child = "---\n$schema:\n  count: number\n  meta:\n    qty: number\n    label: string\nmeta:\n  label: x\n---\n\nChild.\n";
    std::fs::write(repo.path().join("child.md"), child).unwrap();
    let path = repo.path().join("doc.md");
    // A whole key the child leaves out, then a value below its mapping.
    for inherited in ["count: abc", "meta:\n  qty: abc"] {
        std::fs::write(&path, format!("---\n{inherited}\n---\n\n::file child.md\n")).unwrap();
        let md = Markdown::try_from(path.as_path()).unwrap();
        let request = base_request(repo.path()).map_options(|options| options.with_fail_fast(true));
        let error = md.compose_with(&request).expect_err("the child is refused");
        let found = error_diagnostics(&error);
        let record = one(&found, "dm.schema.type_mismatch", inherited);
        assert!(record.message.contains("the value came from the including document"), "{record:#?}");
        let source = record.source.as_ref().unwrap();
        assert!(source.file.as_ref().is_some_and(|file| file.ends_with("child.md")) && source.line.is_none(), "{record:#?}");
    }
}
