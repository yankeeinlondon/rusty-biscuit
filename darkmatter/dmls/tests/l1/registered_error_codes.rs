//! F2/L1: active registered-host classifications, template-derived detail,
//! exact and partial guards, brackets, true branches, and independent cause proofs.

use darkmatter::work_counters::{Work, WorkSnapshot, snapshot};
use serde_json::{Value, json};

use crate::claudine_schema_discovery::{Fixture, initialize_params, open, uri_of};
use crate::common::{LspFixture, LspWorkspace};
use crate::union_item_editor::{Document, position, request};

const UNKNOWN_CODE: &str = "unknown_error_code";
const UNDECLARED: &str = "undeclared_event_member";

/// A `failure` handler guarded by `{GUARD}` whose action reads `{READ}`.
const HANDLER: &str = "---\nagent: claude\nfailure:\n  - when: \"{GUARD}\"\n    then:\n      - append_line: [events.log, \"{{ {READ} }}\"]\n---\n\nBody\n";

/// One session over Claudine's installed registration.
struct Session<'w> {
    fixture: Fixture,
    lsp: LspFixture<'w>,
}

impl<'w> Session<'w> {
    fn start(workspace: &'w LspWorkspace) -> Self {
        Self::over(workspace, LspFixture::start_unpresented)
    }

    /// A session whose host's presentation is prepared too.
    fn presented(workspace: &'w LspWorkspace) -> Self {
        Self::over(workspace, LspFixture::start_with_snapshot)
    }

    fn over(
        workspace: &'w LspWorkspace,
        start: fn(&'w LspWorkspace, darkmatter::markdown::compose::RequestSnapshot) -> LspFixture<'w>,
    ) -> Self {
        let fixture = Fixture::new(workspace.path());
        let mut lsp = start(workspace, fixture.snapshot());
        lsp.initialize(initialize_params(&fixture.repo()));
        Self { fixture, lsp }
    }

    /// Opens `text` as `name` (a YAML sequence when it ends in `.yaml`) in
    /// the registering repository and returns it with its published
    /// diagnostics.
    fn open(&mut self, name: &str, text: &str) -> (Document, Vec<Value>) {
        let uri = uri_of(&self.fixture.document(name, text));
        if name.ends_with(".yaml") {
            self.lsp.notify(
                "textDocument/didOpen",
                serde_json::json!({ "textDocument": { "uri": uri, "languageId": "yaml", "version": 1, "text": text } }),
            );
        } else {
            open(&self.lsp, &uri, text);
        }
        let diagnostics = self.lsp.wait_for_diagnostics(&uri);
        (Document { uri, text: text.to_string() }, diagnostics)
    }

    /// The completion labels at the end of the first `after` in `text`.
    fn labels(&mut self, name: &str, text: &str, after: &str) -> Vec<String> {
        let (document, _) = self.open(name, text);
        let at = text.find(after).unwrap_or_else(|| panic!("`{after}` in {text:?}")) + after.len();
        let completion = request(&mut self.lsp, "textDocument/completion", &document, at);
        let items = completion.get("items").unwrap_or(&completion).as_array().cloned().unwrap_or_default();
        items.iter().filter_map(|item| item["label"].as_str().map(str::to_string)).collect()
    }
}

/// [`HANDLER`] with its guard and read filled in.
fn handler(guard: &str, read: &str) -> String {
    HANDLER.replace("{GUARD}", guard).replace("{READ}", read)
}

/// The `(start, end)` positions of every diagnostic with `code`.
fn ranges(diagnostics: &[Value], code: &str) -> Vec<(Value, Value)> {
    diagnostics
        .iter()
        .filter(|diagnostic| diagnostic["data"]["user_event"]["detail"]["reason"].as_str() == Some(code))
        .map(|diagnostic| (diagnostic["range"]["start"].clone(), diagnostic["range"]["end"].clone()))
        .collect()
}

/// The range of the first `needle` in `text`.
fn range_of(text: &str, needle: &str) -> (Value, Value) {
    let at = text.find(needle).unwrap_or_else(|| panic!("`{needle}` in {text:?}"));
    (position(text, at), position(text, at + needle.len()))
}

/// The exact guard for an unattended shell refusal.
const NON_INTERACTIVE: &str = "err.code == 'shell/not-approved/non-interactive'";

/// Under the exact non-interactive refusal guard, the provider bypass fact
/// completes as an optional boolean, compares with a boolean cleanly, and a
/// misspelled member is flagged.
#[test]
fn a_non_interactive_refusal_types_the_provider_bypass_fact() {
    let workspace = LspWorkspace::new();
    let mut session = Session::start(&workspace);
    let field = "err.detail.provider_bypass_requested";
    let text = handler(NON_INTERACTIVE, &format!("{field} == true"));
    let (document, clean) = session.open("bypass-clean.md", &text);
    let at = text.find("{{ err.detail.").unwrap() + "{{ err.detail.".len();
    let completion = request(&mut session.lsp, "textDocument/completion", &document, at);
    let items = completion.get("items").unwrap_or(&completion).as_array().cloned().unwrap_or_default();
    let typo = handler(NON_INTERACTIVE, "err.detail.provider_bypass_request == true");
    let (_, flagged) = session.open("bypass-typo.md", &typo);
    session.lsp.shutdown();
    assert!(ranges(&clean, UNKNOWN_CODE).is_empty() && ranges(&clean, UNDECLARED).is_empty(), "{clean:#?}");
    assert!(
        !clean.iter().any(|row| row["data"]["user_event"]["code"].as_str().is_some_and(|code| code.starts_with("expression/"))),
        "{clean:#?}"
    );
    assert!(items.iter().any(|item| {
        item["label"] == field && item["detail"].as_str().is_some_and(|detail| detail.contains("boolean") && detail.contains("null"))
    }), "{items:#?}");
    assert_eq!(ranges(&flagged, UNDECLARED), [range_of(&typo, "provider_bypass_request")], "{flagged:#?}");
}

/// The handler's guard string completes the registered code.
#[test]
fn a_string_compared_with_err_code_completes_registered_codes() {
    let workspace = LspWorkspace::new();
    let mut session = Session::start(&workspace);
    let text = handler("err.code == 'expression/unknown'", "err.message");
    let labels = session.labels("code-completion.md", &text, "'expression/unk");
    session.lsp.shutdown();
    assert!(labels.iter().any(|label| label == "expression/unknown"), "{labels:?}");
    assert!(labels.iter().all(|label| label.starts_with("expression/unk")), "{labels:?}");
}

/// Under a guard proving the code, `err.detail.` completes its declared
/// detail field.
#[test]
fn a_guarded_detail_read_completes_the_codes_declared_fields() {
    let workspace = LspWorkspace::new();
    let mut session = Session::start(&workspace);
    let text = handler("err.code == 'expression/unknown'", "err.detail.name");
    let labels = session.labels("detail-completion.md", &text, "err.detail.");
    session.lsp.shutdown();
    assert!(labels.iter().any(|label| label == "err.detail.name"), "{labels:?}");
}

#[test]
fn a_guarded_native_failure_completes_the_declared_provider_message() {
    let workspace = LspWorkspace::new();
    let mut session = Session::start(&workspace);
    let text = handler("err.code == 'agent/exited'", "err.detail.provider_message + err.detail.context");
    let (document, diagnostics) = session.open("native-line.md", &text);
    let expected = range_of(&text, "context");
    assert_eq!(ranges(&diagnostics, UNDECLARED), [expected], "{diagnostics:#?}");
    let at = text.find("err.detail.").unwrap() + "err.detail.".len();
    let completion = request(&mut session.lsp, "textDocument/completion", &document, at);
    let items = completion.get("items").unwrap_or(&completion).as_array().unwrap();
    assert!(items.iter().any(|item| item["label"] == "err.detail.provider_message"), "{items:?}");
    assert!(!items.iter().any(|item| item["label"] == "err.detail.context"), "{items:?}");
    session.lsp.shutdown();
}

/// Another registered code completes its own fields, not `path`.
#[test]
fn another_codes_guard_completes_its_own_fields() {
    let workspace = LspWorkspace::new();
    let mut session = Session::start(&workspace);
    let text = handler("err.code == 'agent/plan-capped'", "err.detail.reset_at");
    let labels = session.labels("other-completion.md", &text, "err.detail.");
    session.lsp.shutdown();
    for field in ["provider", "reset_at", "retry_after_ms", "limit_ms", "scope"] {
        assert!(labels.iter().any(|label| *label == format!("err.detail.{field}")), "{field}: {labels:?}");
    }
    assert!(!labels.iter().any(|label| label == "err.detail.undeclared_field"), "{labels:?}");
}

#[test]
fn reserved_task_input_code_and_key_are_available_to_lifecycle_handlers() {
    let workspace = LspWorkspace::new();
    let mut session = Session::start(&workspace);
    let guard = "err.code == 'sequence/not-allowed'";
    let text = handler(guard, "err.detail.key");
    let code = session.labels("reserved-code.md", &text, "'sequence/not-");
    assert!(code.iter().any(|label| label == "sequence/not-allowed"), "{code:?}");
    let detail = session.labels("reserved-detail.md", &text, "err.detail.");
    assert!(detail.iter().any(|label| label == "err.detail.key"), "{detail:?}");
    let (_, clean) = session.open("reserved-handler.md", &text);
    let malformed = handler(guard, "err.detail.ky");
    let (_, invalid) = session.open("reserved-detail-typo.md", &malformed);
    session.lsp.shutdown();
    assert!(ranges(&clean, UNKNOWN_CODE).is_empty() && ranges(&clean, UNDECLARED).is_empty(), "{clean:#?}");
    assert_eq!(ranges(&invalid, UNDECLARED), [range_of(&malformed, "ky")], "{invalid:#?}");
}

/// A property holding a record completes only what a producer reports:
/// validation rejects the others.
#[test]
fn a_record_property_completes_no_planned_classification() {
    use crate::union_item_editor;
    let workspace = LspWorkspace::new();
    let mut lsp = LspFixture::start(&workspace);
    lsp.initialize(union_item_editor::initialize_params(workspace.path()));
    let mut failures = Vec::new();
    for (index, (ty, active)) in [
        ("user_event@darkmatter:user-event", "agent/missing"), ("user_event_cause@darkmatter:user-event", "agent/missing"),
        ("err@darkmatter:error", "agent/missing"),
    ].into_iter().enumerate() {
        for (member, active, planned) in [("code", active, "condition/always-true"), ("subtype", "missing", "never-runs"), ("kind", "weekly", "critical")] {
            let text = format!("---\n$schema:\n  event: {ty}\nevent:\n  {member}: \n---\nBody\n");
            let (document, _) = union_item_editor::open_text(&mut lsp, &workspace, &format!("record-{index}-{member}.md"), &text);
            let labels: Vec<String> = union_item_editor::completion(&mut lsp, &document, &format!("\n  {member}: ")).into_iter().map(|(label, _, _)| label).collect();
            let offers = |value: &str| labels.iter().any(|label| label == value);
            if !offers(active) || offers(planned) { failures.push(format!("{ty} {member}: {labels:?}")); }
        }
    }
    lsp.shutdown();
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// A compared string that is no registered code is flagged on its text.
#[test]
fn a_misspelled_code_is_flagged() {
    let workspace = LspWorkspace::new();
    let mut session = Session::start(&workspace);
    let text = handler("err.code == 'expression/unknow'", "err.message");
    let (_, diagnostics) = session.open("misspelled-code.md", &text);
    session.lsp.shutdown();
    assert_eq!(
        ranges(&diagnostics, UNKNOWN_CODE),
        [range_of(&text, "expression/unknow")],
        "{diagnostics:#?}"
    );
}

/// Under the guard, a detail field the code does not declare is flagged on
/// the field name, in the guarded action and after `&&` in the guard.
#[test]
fn a_misspelled_detail_field_is_flagged_under_the_guard() {
    let workspace = LspWorkspace::new();
    let mut session = Session::start(&workspace);
    let text = handler("err.code == 'expression/unknown' && err.detail.name_other_typo != null", "err.detail.name_typo");
    let (_, diagnostics) = session.open("misspelled-detail.md", &text);
    session.lsp.shutdown();
    assert_eq!(
        ranges(&diagnostics, UNDECLARED),
        [range_of(&text, "name_other_typo"), range_of(&text, "name_typo")],
        "{diagnostics:#?}"
    );
}

/// A valid handler, for this code and for another registered code with its
/// own detail, produces neither diagnostic.
#[test]
fn valid_handlers_are_clean() {
    let workspace = LspWorkspace::new();
    let mut session = Session::start(&workspace);
    let mut failures = Vec::new();
    for (index, (guard, read)) in [
        ("err.code == 'expression/unknown'", "err.detail.name"),
        ("err.code == 'agent/plan-capped' && err.detail.limit_ms != null", "err.detail.reset_at"),
        ("err.code != 'agent/plan-capped'", "err.message"),
    ]
    .into_iter()
    .enumerate()
    {
        let text = handler(guard, read);
        let (_, diagnostics) = session.open(&format!("valid-{index}.md"), &text);
        for code in [UNKNOWN_CODE, UNDECLARED] {
            if !ranges(&diagnostics, code).is_empty() {
                failures.push(format!("`{guard}` / `{read}`: {code} in {diagnostics:#?}"));
            }
        }
    }
    session.lsp.shutdown();
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// A namespace's undeclared category is a `schema/unknown` event: its guard
/// completes the category, property, and namespace file, a handler matching
/// its reason is clean, and a misspelled field is flagged.
#[test]
fn an_undeclared_category_guard_completes_and_checks_its_detail_fields() {
    let workspace = LspWorkspace::new();
    let mut session = Session::start(&workspace);
    let labels = session.labels("category-completion.md", &handler("err.code == 'schema/unknown'", "err.detail.category"), "err.detail.");
    let guard = "err.code == 'schema/unknown' && err.detail.reason == 'undeclared_category'";
    let valid = handler(guard, "err.detail.category + err.detail.property + err.detail.namespace_file");
    let (_, clean) = session.open("category-valid.md", &valid);
    let misspelled = handler(guard, "err.detail.namespace_fiel");
    let (_, flagged) = session.open("category-typo.md", &misspelled);
    session.lsp.shutdown();
    for field in ["category", "property", "namespace_file"] {
        assert!(labels.iter().any(|label| *label == format!("err.detail.{field}")), "{field}: {labels:?}");
    }
    assert!(ranges(&clean, UNKNOWN_CODE).is_empty() && ranges(&clean, UNDECLARED).is_empty(), "{clean:#?}");
    assert!(ranges(&clean, "unknown_event_value").is_empty(), "{clean:#?}");
    assert_eq!(ranges(&flagged, UNDECLARED), [range_of(&misspelled, "namespace_fiel")], "{flagged:#?}");
}

/// Without a guard proving a code, any `err.detail` field reads as before:
/// unflagged.
#[test]
fn a_detail_read_outside_a_code_guard_is_not_flagged() {
    let workspace = LspWorkspace::new();
    let mut session = Session::start(&workspace);
    let mut failures = Vec::new();
    for (index, guard) in ["err.message != ''", "err.code != 'agent/plan-capped'"].into_iter().enumerate() {
        let text = handler(guard, "err.detail.x");
        let (_, diagnostics) = session.open(&format!("unguarded-{index}.md"), &text);
        if !ranges(&diagnostics, UNDECLARED).is_empty() {
            failures.push(format!("`{guard}`: {diagnostics:#?}"));
        }
    }
    session.lsp.shutdown();
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// A `failure` stack holding `items`, each written as one YAML list item.
fn stack(items: &[&str]) -> String {
    let items: String = items.iter().map(|item| format!("  - {item}\n")).collect();
    format!("---\nagent: claude\nfailure:\n{items}---\n\nBody\n")
}

/// An LSP `(start, end)` range.
type Range = (Value, Value);

/// The ranges of the unknown-code and undeclared-member diagnostics for a
/// document `name` with `text`, with every diagnostic it published.
fn flagged(session: &mut Session<'_>, name: &str, text: &str) -> (Vec<Range>, Vec<Range>, Vec<Value>) {
    let (_, diagnostics) = session.open(name, text);
    (ranges(&diagnostics, UNKNOWN_CODE), ranges(&diagnostics, UNDECLARED), diagnostics)
}

/// A `{{ … }}` span in an action operand is checked like a `when` guard: a
/// compared code is validated, and a ternary whose condition proves the code
/// narrows `err.detail` in its `then` branch.
#[test]
fn an_interpolated_operand_is_checked_like_a_guard() {
    let workspace = LspWorkspace::new();
    let mut session = Session::start(&workspace);
    let text = stack(&[
        "say: \"{{ err.code == 'expression/unknow' ? 'x' : 'y' }}\"",
        "say: \"{{ err.code == 'expression/unknown' ? err.detail.name_typo : err.detail.other }}\"",
        "say: \"{{ err.code == 'expression/unknown' ? err.detail.name : '' }}\"",
    ]);
    let (unknown, undeclared, diagnostics) = flagged(&mut session, "operand.md", &text);
    session.lsp.shutdown();
    assert_eq!(unknown, [range_of(&text, "expression/unknow")], "{diagnostics:#?}");
    assert_eq!(undeclared, [range_of(&text, "name_typo")], "{diagnostics:#?}");
}

/// An operand span completes the registered codes inside a compared string
/// and, in a ternary's `then` branch, the proven code's detail fields.
#[test]
fn an_interpolated_operand_completes_codes_and_fields() {
    let workspace = LspWorkspace::new();
    let mut session = Session::start(&workspace);
    let codes = stack(&["say: \"{{ err.code == 'expression/unknown' ? 'x' : 'y' }}\""]);
    let code_labels = session.labels("operand-codes.md", &codes, "'expression/unk");
    let fields = stack(&["say: \"{{ err.code == 'expression/unknown' ? err.detail.name : '' }}\""]);
    let field_labels = session.labels("operand-fields.md", &fields, "? err.detail.");
    session.lsp.shutdown();
    assert!(code_labels.iter().any(|label| label == "expression/unknown"), "{code_labels:?}");
    assert!(field_labels.iter().any(|label| label == "err.detail.name"), "{field_labels:?}");
}

/// An operand span inside a `then:` body is narrowed by the item's `when`
/// guard; the same span under `else:` is not.
#[test]
fn a_then_body_operand_span_is_narrowed_by_its_guard() {
    let workspace = LspWorkspace::new();
    let mut session = Session::start(&workspace);
    let text = "---\nagent: claude\nfailure:\n  - when: \"err.code == 'expression/unknown'\"\n    then:\n      - say: \"missing {{ err.detail.name_typo }}\"\n    else:\n      - say: \"other {{ err.detail.elsewhere }}\"\n---\n\nBody\n";
    let (unknown, undeclared, diagnostics) = flagged(&mut session, "then-body.md", text);
    session.lsp.shutdown();
    assert!(unknown.is_empty(), "{diagnostics:#?}");
    assert_eq!(undeclared, [range_of(text, "name_typo")], "{diagnostics:#?}");
}

/// `err.cause` is the next registered diagnostic, so `err.cause.code` is
/// compared with registered codes and a guard proving it narrows
/// `err.cause.detail`, independently of `err.code` and `err.detail`.
#[test]
fn the_cause_code_and_detail_are_checked_like_the_errors_own() {
    let workspace = LspWorkspace::new();
    let mut session = Session::start(&workspace);
    let text = stack(&[
        "when: \"err.cause.code == 'expression/unknow'\"\n    then: [{say: x}]",
        "when: \"err.cause.code == 'expression/unknown' && err.cause.detail.name_typo != null\"\n    then: [{say: \"{{ err.cause.detail.name }} {{ err.detail.anything }}\"}]",
        "when: \"err.code == 'expression/unknown'\"\n    then: [{say: \"{{ err.cause.detail.anything }}\"}]",
    ]);
    let (unknown, undeclared, diagnostics) = flagged(&mut session, "cause.md", &text);
    session.lsp.shutdown();
    assert_eq!(unknown, [range_of(&text, "expression/unknow")], "{diagnostics:#?}");
    assert_eq!(undeclared, [range_of(&text, "name_typo")], "{diagnostics:#?}");
}

/// A cause comparison completes the registered codes, and under it
/// `err.cause.detail.` completes that code's fields.
#[test]
fn the_cause_code_and_detail_complete() {
    let workspace = LspWorkspace::new();
    let mut session = Session::start(&workspace);
    let code_text = handler("err.cause.code == 'expression/unknown'", "err.message");
    let codes = session.labels("cause-codes.md", &code_text, "'expression/unk");
    let field_text = handler("err.cause.code == 'agent/plan-capped'", "err.cause.detail.reset_at");
    let fields = session.labels("cause-fields.md", &field_text, "err.cause.detail.");
    session.lsp.shutdown();
    assert!(codes.iter().any(|label| label == "expression/unknown"), "{codes:?}");
    assert!(fields.iter().any(|label| label == "err.cause.detail.reset_at"), "{fields:?}");
    assert!(!fields.iter().any(|label| label == "err.cause.detail.undeclared_field"), "{fields:?}");
}

/// A literal bracket key selects the same member as the dotted name, so
/// `err['code']` is compared and proves like `err.code`, and
/// `err.detail['name_typo']` is flagged on its quoted key like `err.detail.name_typo`.
#[test]
fn a_literal_bracket_key_reads_like_the_dotted_name() {
    let workspace = LspWorkspace::new();
    let mut session = Session::start(&workspace);
    let text = stack(&[
        "when: \"err['code'] == 'expression/unknow'\"\n    then: [{say: x}]",
        "when: \"err['code'] == 'expression/unknown'\"\n    then: [{say: \"{{ err.detail['name_typo'] }} {{ err['detail'].name }} {{ (err).detail.name }}\"}]",
        "when: \"err.code == 'agent/plan-capped'\"\n    then: [{say: \"{{ err.detail['reset_at'] }} {{ err.detail['a.b'] }}\"}]",
    ]);
    let (unknown, undeclared, diagnostics) = flagged(&mut session, "bracket.md", &text);
    session.lsp.shutdown();
    assert_eq!(unknown, [range_of(&text, "expression/unknow")], "{diagnostics:#?}");
    assert_eq!(undeclared, [range_of(&text, "'name_typo'"), range_of(&text, "'a.b'")], "{diagnostics:#?}");
}

/// A bracket-keyed comparison completes the registered codes.
#[test]
fn a_bracket_keyed_comparison_completes_codes() {
    let workspace = LspWorkspace::new();
    let mut session = Session::start(&workspace);
    let text = handler("err['code'] == 'expression/unknown'", "err.message");
    let labels = session.labels("bracket-codes.md", &text, "'expression/unk");
    session.lsp.shutdown();
    assert!(labels.iter().any(|label| label == "expression/unknown"), "{labels:?}");
}

/// Darkmatter's shared `dm.list.*` codes are known beside the host's own: a
/// compared string completes them, a list code compares cleanly, and a
/// misspelled one is flagged like any unregistered code.
#[test]
fn the_shared_list_codes_are_known_beside_the_hosts_own() {
    let workspace = LspWorkspace::new();
    let mut session = Session::start(&workspace);
    let labels = session.labels("list-codes.md", &handler("err.code == 'list/missing'", "err.message"), "'list/mis");
    let (_, clean) = session.open("list-code.md", &handler("err.code == 'list/missing'", "err.message"));
    let text = handler("err.code == 'list/missin'", "err.message");
    let (_, diagnostics) = session.open("list-misspelled.md", &text);
    session.lsp.shutdown();
    assert!(labels.iter().any(|label| label == "list/missing"), "{labels:?}");
    assert!(ranges(&clean, UNKNOWN_CODE).is_empty(), "{clean:#?}");
    assert_eq!(ranges(&diagnostics, UNKNOWN_CODE), [range_of(&text, "list/missin")], "{diagnostics:#?}");
    let unknown = diagnostics.iter().find(|diagnostic| diagnostic["data"]["user_event"]["detail"]["reason"] == UNKNOWN_CODE).unwrap();
    assert_eq!(unknown["data"]["user_event"]["code"], "expression/unknown");
    assert!(unknown["data"]["user_event"]["detail"]["host_registered"].is_boolean());
    assert_eq!(unknown["data"]["user_event"]["detail"]["name"], "list/missin");
    assert_eq!(unknown["data"]["user_event"]["detail"]["certain"], false);
    crate::common::assert_claimed("dmls.expression_events", unknown);
}

#[test]
fn classification_members_complete_and_partial_guards_narrow_detail() {
    let workspace = LspWorkspace::new();
    let mut session = Session::start(&workspace);
    let text = handler("err.type == 'agent' && err.subtype == 'plan-capped'", "err.detail.provider");
    let types = session.labels("types.md", &text, "'ag");
    assert!(types.iter().any(|value| value == "agent"), "{types:?}");
    let fields = session.labels("partial.md", &text, "err.detail.");
    assert!(fields.iter().any(|value| value == "err.detail.provider"), "{fields:?}");
    let invalid = handler("err.type == 'agent' && err.subtype == 'plan-capped'", "err.detail.undeclared_field");
    let (_, diagnostics) = session.open("partial-invalid.md", &invalid);
    assert_eq!(ranges(&diagnostics, UNDECLARED), [range_of(&invalid, "undeclared_field")], "{diagnostics:#?}");
    let out_of_surface = handler("err.code == 'agent/not-a-real-code'", "err.message");
    let (_, diagnostics) = session.open("unknown.md", &out_of_surface);
    session.lsp.shutdown();
    assert_eq!(ranges(&diagnostics, UNKNOWN_CODE), [range_of(&out_of_surface, "agent/not-a-real-code")]);
}

#[test]
fn routine_cancellation_completes_and_narrows_without_inventing_classification_fields() {
    let workspace = LspWorkspace::new();
    let mut session = Session::start(&workspace);
    let text = handler("err.code == 'composition.cancelled'", "err.detail.group");
    let labels = session.labels("cancel-code.md", &text, "'composition.can");
    assert!(labels.iter().any(|label| label == "composition.cancelled"), "{labels:?}");
    let fields = session.labels("cancel-detail.md", &text, "err.detail.");
    for name in ["group", "leg", "cause"] {
        assert!(fields.iter().any(|field| field == &format!("err.detail.{name}")), "{fields:?}");
    }
    let (_, diagnostics) = session.open("cancel-clean.md", &text);
    assert!(ranges(&diagnostics, UNKNOWN_CODE).is_empty() && ranges(&diagnostics, UNDECLARED).is_empty(), "{diagnostics:#?}");
    let types = session.labels("cancel-types.md", &handler("err.type == 'composition'", "err.message"), "'composition");
    session.lsp.shutdown();
    assert!(!types.iter().any(|value| value == "composition.cancelled"), "{types:?}");
}

mod nested_event_fields {
    use super::*;

    pub(super) fn check_fields(
        session: &mut Session<'_>, name: &str, guard: &str, parent: &str, members: &[&str],
    ) {
        let parent = format!("{parent}.");
        let valid = members.iter().map(|member| format!("{parent}{member} == null")).collect::<Vec<_>>();
        let read = format!("{} && {parent}nested_typo == null", valid.join(" && "));
        let text = handler(guard, &read);
        let (document, diagnostics) = session.open(name, &text);
        assert_eq!(ranges(&diagnostics, UNDECLARED), [range_of(&text, "nested_typo")], "{diagnostics:#?}");

        let at = text.find(&parent).unwrap() + parent.len();
        let result = request(&mut session.lsp, "textDocument/completion", &document, at);
        let items = result.get("items").unwrap_or(&result).as_array().unwrap();
        let mut labels: Vec<_> = items.iter().filter_map(|item| item["label"].as_str())
            .filter_map(|label| label.strip_prefix(&parent)).collect();
        labels.sort_unstable();
        let mut expected = members.to_vec();
        expected.sort_unstable();
        assert_eq!(labels, expected, "completion at {parent}: {items:#?}");
    }

    #[test]
    fn nested_object_fields_follow_independent_event_and_cause_guards() {
        let workspace = LspWorkspace::new();
        let mut session = Session::start(&workspace);
        let guard = "err.code == 'shell/not-approved' && err.cause.code == 'data/malformed'";
        check_fields(&mut session, "nested-event-object.md", guard, "err.detail.exclusion", &["file", "revision", "entry"]);
        check_fields(&mut session, "nested-cause-object.md", guard, "err.cause.detail.data_location",
            &["file", "pointer", "line", "column", "byte_offset"]);
        // Each proof types its own side only: the other code's object is undeclared there.
        let crossed = handler(guard, "err.detail.data_location == null && err.cause.detail.exclusion == null");
        let (_, diagnostics) = session.open("nested-crossed-objects.md", &crossed);
        assert_eq!(ranges(&diagnostics, UNDECLARED), [range_of(&crossed, "data_location"), range_of(&crossed, "exclusion")], "{diagnostics:#?}");
        session.lsp.shutdown();
    }

    #[test]
    fn nested_document_evidence_and_slot_grant_members_are_declared() {
        let workspace = LspWorkspace::new();
        let mut session = Session::start(&workspace);
        // Each nested object is declared only on the codes whose producers send it.
        check_fields(&mut session, "data-location.md", "err.code == 'data/malformed'", "err.detail.data_location",
            &["file", "pointer", "line", "column", "byte_offset"]);
        check_fields(&mut session, "default-location.md", "err.code == 'parameters/invalid-type'", "err.detail.schema_default",
            &["path", "schema_location", "schema_file"]);
        check_fields(&mut session, "read-grant.md", "err.code == 'schema/not-approved'", "err.detail.grants_needed[0]",
            &["kind", "target", "scope"]);
        session.lsp.shutdown();
    }

    #[test]
    fn shell_rule_alternatives_and_exclusions_have_nested_members() {
        let workspace = LspWorkspace::new();
        let mut session = Session::start(&workspace);
        let guard = "err.code == 'shell/not-approved/rejected'";
        check_fields(&mut session, "shell-exclusion.md", guard, "err.detail.exclusion",
            &["file", "revision", "entry"]);
        check_fields(&mut session, "shell-alternative.md", guard, "err.detail.suggested_rules[0]",
            &["rules"]);
        session.lsp.shutdown();
    }

    #[test]
    fn partial_classification_guards_retain_required_members_of_parent_templates() {
        let workspace = LspWorkspace::new();
        let mut session = Session::start(&workspace);
        check_fields(&mut session, "partial-exclusion.md", "err.type == 'shell' && err.subtype == 'not-approved'",
            "err.detail.exclusion", &["file", "revision", "entry"]);
        check_fields(&mut session, "partial-cause-rules.md", "err.cause.type == 'shell' && err.cause.subtype == 'not-approved'",
            "err.cause.detail.suggested_rules[0]", &["rules"]);
        session.lsp.shutdown();
    }

    #[test]
    fn event_and_cause_locations_follow_the_shared_schema_without_guards() {
        let workspace = LspWorkspace::new();
        let mut session = Session::start(&workspace);
        let members = ["file", "line", "column", "section"];
        check_fields(&mut session, "event-location.md", "true", "err.location", &members);
        check_fields(&mut session, "cause-location.md", "true", "err.cause.location", &members);
        session.lsp.shutdown();
    }

    #[test]
    fn shared_lists_keep_their_item_fields_and_cause_stops_after_one_level() {
        let workspace = LspWorkspace::new();
        let mut session = Session::start(&workspace);
        let related = ["file", "line", "column", "section", "note"];
        check_fields(&mut session, "event-related.md", "true", "err.related[0]", &related);
        check_fields(&mut session, "cause-related.md", "true", "err.cause.related[-1]", &related);
        let trail = ["frame", "file", "line", "column", "section", "collection", "label", "property"];
        check_fields(&mut session, "event-trail.md", "true", "err.trail[0]", &trail);
        check_fields(&mut session, "cause-trail.md", "true", "err.cause.trail[0]", &trail);
        let text = handler("true", "err.cause.cause");
        let (_, diagnostics) = session.open("second-cause.md", &text);
        let offset = text.find(".cause.cause").unwrap() + ".cause.".len();
        assert_eq!(ranges(&diagnostics, UNDECLARED), [(position(&text, offset), position(&text, offset + "cause".len()))]);
        let fields = session.labels("cause-members.md", &handler("true", "err.cause.code"), "err.cause.");
        assert!(fields.iter().any(|field| field == "err.cause.code"), "{fields:?}");
        assert!(!fields.iter().any(|field| field == "err.cause.cause"), "{fields:?}");
        session.lsp.shutdown();
    }

    #[test]
    fn literal_bracket_members_are_typed_and_computed_object_keys_stay_open() {
        let workspace = LspWorkspace::new();
        let mut session = Session::start(&workspace);
        let guard = "err.code == 'shell/not-approved'";
        let text = handler(guard, "err['detail']['exclusion']['entry'] == null && err.detail.exclusion['quoted_typo'] == null && err.detail[env.KEY].permitted_anywhere == null");
        let (document, diagnostics) = session.open("bracket-members.md", &text);
        assert_eq!(ranges(&diagnostics, UNDECLARED), [range_of(&text, "'quoted_typo'")], "{diagnostics:#?}");
        let end = text.find("['entry']").unwrap() + "['ent".len();
        let result = request(&mut session.lsp, "textDocument/completion", &document, end);
        let items = result.get("items").unwrap_or(&result).as_array().unwrap();
        assert!(items.iter().any(|item| {
            item["label"].as_str().is_some_and(|label| label.ends_with("['entry']"))
                && item["textEdit"]["newText"] == "entry"
        }), "{items:#?}");
        let computed = handler(guard, "err.detail[env.KEY].permitted_anywhere");
        let labels = session.labels("computed-bracket-member.md", &computed, "err.detail[env.KEY].");
        assert!(!labels.iter().any(|label| label.starts_with("err.detail[env.KEY].")), "{labels:?}");
        let invalid = handler("true", "err.unknown_parent.second_typo");
        let (_, diagnostics) = session.open("missing-parent.md", &invalid);
        assert_eq!(ranges(&diagnostics, UNDECLARED), [range_of(&invalid, "unknown_parent")], "{diagnostics:#?}");
        session.lsp.shutdown();
    }

    #[test]
    fn wrapper_and_aggregate_facts_reach_nested_lifecycle_fields() {
        let workspace = LspWorkspace::new();
        let mut session = Session::start(&workspace);
        check_fields(&mut session, "aggregate-facts.md", "err.code == 'parameters/invalid-type'",
            "err.detail.validation_problems[0]",
            &["code", "property", "reason", "schema_path", "via", "origin", "location", "description", "validator_message", "keyword", "replacement", "arm_index",
                "offending_properties", "suggestions", "reference", "failure", "minimum_items", "minimum", "pattern",
                "missing_key", "union_type_mismatch", "union_rules", "schema_default"]);
        check_fields(&mut session, "keyword-facts.md", "err.code == 'parameters/invalid-value'", "err.detail.keyword",
            &["rule", "allowed", "expected", "found", "name", "arm", "actual_type", "grammar", "construct", "inner", "type_name", "option",
                "other", "count", "limit", "position"]);
        check_fields(&mut session, "aggregate-location.md", "err.code == 'parameters/invalid-type'",
            "err.detail.validation_problems[0].location", &["file", "line", "column", "section"]);
        check_fields(&mut session, "setting-origin.md", "err.code == 'session/conflict'",
            "err.detail.timeout_origin", &["file", "key", "line", "column", "supplier"]);
        check_fields(&mut session, "resolution-candidate.md", "err.code == 'parameters/missing-file'",
            "err.detail.resolution.candidates[0]", &["path", "provenance", "disposition"]);
        session.lsp.shutdown();
    }

    #[test]
    fn a_discarded_optional_value_declares_the_member_that_failed() {
        let workspace = LspWorkspace::new();
        let mut session = Session::start(&workspace);
        // A discarded optional value names the member that failed on every
        // code that words a drop, beside the advice an unknown or removed key has.
        for (index, (code, advice)) in [
            ("parameters/unknown", "err.detail.suggestions == null && err.detail.offending_properties"), ("parameters/removed", "err.detail.replacement"),
            ("parameters/missing", "err.detail.stage"), ("parameters/missing-file", "err.detail.reference"),
            ("parameters/malformed-path", "err.detail.reference"), ("system/file/not-readable", "err.detail.reference"),
        ].into_iter().enumerate() {
            let text = handler(&format!("err.code == '{code}'"),
                &format!("err.detail.consequence == 'dropped' && err.detail.pointer == null && {advice} == null && err.detail.pointer_typo == null"));
            let (_, diagnostics) = session.open(&format!("dropped-member-{index}.md"), &text);
            assert_eq!(ranges(&diagnostics, UNDECLARED), [range_of(&text, "pointer_typo")], "{code}: {diagnostics:#?}");
        }
        session.lsp.shutdown();
    }

    #[test]
    fn a_guarded_nested_number_uses_the_shared_passive_call_check() {
        let workspace = LspWorkspace::new();
        let mut session = Session::start(&workspace);
        let expression = "keys(err.detail.data_location.column) + keys(err.detail.data_location) + lower(err.detail.data_location.file) + keys(err.cause.detail.data_location.column)";
        let guarded = handler("err.code == 'data/malformed' && err.detail.data_location.column != null", expression);
        let (_, diagnostics) = session.open("nested-checked-call.md", &guarded);
        let found: Vec<_> = diagnostics.iter().filter(|row| row["data"]["user_event"]["code"] == "expression/arguments/invalid-type").collect();
        assert_eq!(found.len(), 1, "{diagnostics:#?}");
        let start = guarded.find("keys(err.detail.data_location.column)").unwrap() + "keys(".len();
        let end = position(&guarded, start + "err.detail.data_location.column".len());
        let start = position(&guarded, start);
        assert_eq!(found[0]["range"]["start"], start, "{found:#?}");
        assert_eq!(found[0]["range"]["end"], end, "{found:#?}");
        assert_eq!(found[0]["data"]["user_event"]["detail"]["arguments"][0]["actual_type"], "number(integer)", "{found:#?}");
        session.lsp.shutdown();
    }

    #[test]
    fn a_guarded_provider_bypass_fact_uses_the_shared_passive_call_check() {
        let workspace = LspWorkspace::new();
        let mut session = Session::start(&workspace);
        let field = "err.detail.provider_bypass_requested";
        let guarded = handler(&format!("{NON_INTERACTIVE} && {field} != null"), &format!("keys({field})"));
        let (_, diagnostics) = session.open("bypass-checked-call.md", &guarded);
        let found: Vec<_> = diagnostics.iter().filter(|row| row["data"]["user_event"]["code"] == "expression/arguments/invalid-type").collect();
        assert_eq!(found.len(), 1, "{diagnostics:#?}");
        let start = guarded.find(&format!("keys({field})")).unwrap() + "keys(".len();
        assert_eq!(found[0]["range"]["start"], position(&guarded, start), "{found:#?}");
        assert_eq!(found[0]["range"]["end"], position(&guarded, start + field.len()), "{found:#?}");
        assert_eq!(found[0]["data"]["user_event"]["detail"]["arguments"][0]["actual_type"], "boolean", "{found:#?}");
        session.lsp.shutdown();
    }

    #[test]
    fn hover_and_completion_describe_the_same_optional_nested_type() {
        let workspace = LspWorkspace::new();
        let mut session = Session::start(&workspace);
        let field = "err.detail.exclusion.entry";
        let text = handler("err.code == 'shell/not-approved'", field);
        let (document, diagnostics) = session.open("nested-hover.md", &text);
        assert!(ranges(&diagnostics, UNDECLARED).is_empty(), "{diagnostics:#?}");
        let offset = text.find("entry").unwrap();
        let hover = request(&mut session.lsp, "textDocument/hover", &document, offset + 1);
        let value = hover["contents"]["value"].as_str().unwrap_or_default();
        assert!(value.contains(field) && value.contains("string") && value.contains("null"), "{hover:#?}");
        let result = request(&mut session.lsp, "textDocument/completion", &document, offset);
        let items = result.get("items").unwrap_or(&result).as_array().unwrap();
        assert!(items.iter().any(|item| {
            item["label"] == field && item["detail"].as_str().is_some_and(|detail| detail.contains("string") && detail.contains("null"))
        }), "{items:#?}");
        session.lsp.shutdown();
    }
}

/// The two recovery codes: a delay the duration grammar refuses and a
/// `resume` refused for a launch setting the provider cannot keep.
mod recovery_codes {
    use super::*;

    const DURATION: &str = "lifecycle/invalid-value/duration";
    const RESUME_SETTING: &str = "lifecycle/not-allowed/resume-setting";

    /// [`HANDLER`]'s `failure` stack in a YAML sequence.
    const SEQUENCE_HANDLER: &str = "kind: sequence\nsequence:\n  - name: one\n    prompt: ./task.md\nfailure:\n  - when: \"{GUARD}\"\n    then:\n      - append_line: [events.log, \"{{ {READ} }}\"]\n";

    /// Every detail field `template` declares under `$schema.detail`.
    pub(super) fn declared_fields(template: &str) -> Vec<String> {
        let frontmatter = template.strip_prefix("---\n").and_then(|rest| rest.split_once("\n---\n")).unwrap().0;
        let parsed: serde_yaml_ng::Value = serde_yaml_ng::from_str(frontmatter).unwrap();
        let detail = parsed["$schema"]["detail"].as_mapping().unwrap();
        detail.keys().filter_map(|key| key.as_str()).filter(|key| !key.starts_with('$')).map(str::to_string).collect()
    }

    /// The range of the last segment of the first `read` in `text`.
    fn member(text: &str, read: &str) -> Range {
        let end = text.find(read).unwrap_or_else(|| panic!("`{read}` in {text:?}")) + read.len();
        let start = end - read.rsplit('.').next().unwrap().len();
        (position(text, start), position(text, end))
    }

    #[test]
    fn both_codes_complete_wherever_codes_are_completed() {
        let workspace = LspWorkspace::new();
        let mut session = Session::start(&workspace);
        let mut failures = Vec::new();
        for (code, typed) in [(DURATION, "'lifecycle/invalid-value/du"), (RESUME_SETTING, "'lifecycle/not-allowed/resume-s")] {
            let sites = [
                ("guard", handler(&format!("err.code == '{code}'"), "err.message")),
                ("cause guard", handler(&format!("err.cause.code == '{code}'"), "err.message")),
                ("operand", stack(&[&format!("say: \"{{{{ err.code == '{code}' ? 'x' : 'y' }}}}\"")])),
            ];
            for (index, (site, text)) in sites.into_iter().enumerate() {
                let labels = session.labels(&format!("recovery-code-{index}.md"), &text, typed);
                if !labels.iter().any(|label| label == code) {
                    failures.push(format!("{site}: `{code}` not offered: {labels:?}"));
                }
                let (_, diagnostics) = session.open(&format!("recovery-code-clean-{index}.md"), &text);
                if !ranges(&diagnostics, UNKNOWN_CODE).is_empty() {
                    failures.push(format!("{site}: `{code}` flagged as unknown: {diagnostics:#?}"));
                }
            }
        }
        session.lsp.shutdown();
        assert!(failures.is_empty(), "{}", failures.join("\n"));
    }

    /// Every field each template declares completes under its guard, and a
    /// field it does not declare is flagged.
    #[test]
    fn both_codes_complete_every_declared_detail_field_and_flag_an_undeclared_one() {
        let workspace = LspWorkspace::new();
        let mut session = Session::start(&workspace);
        for (code, template) in [
            (DURATION, include_str!("../../../user-events/lifecycle/invalid-value/duration/event.md")),
            (RESUME_SETTING, include_str!("../../../user-events/lifecycle/not-allowed/resume-setting/event.md")),
        ] {
            let fields = declared_fields(template);
            assert!(fields.len() > 3, "{code}: {fields:?}");
            let members: Vec<&str> = fields.iter().map(String::as_str).collect();
            let name = format!("{}-fields.md", code.replace('/', "-"));
            super::nested_event_fields::check_fields(&mut session, &name, &format!("err.code == '{code}'"), "err.detail", &members);
        }
        session.lsp.shutdown();
    }

    /// `err.detail` narrowed to `agent/exited` and `err.cause.detail` to
    /// `session/timed-out/wall-clock` each type only their own side: `task`
    /// belongs to the first and `limit_ms` to the second (both declare
    /// `exit_code`), in a Markdown document and a YAML sequence.
    #[test]
    fn the_outer_detail_and_the_cause_detail_narrow_independently() {
        let workspace = LspWorkspace::new();
        let mut session = Session::start(&workspace);
        let guard = "err.code == 'agent/exited' && err.cause.code == 'session/timed-out/wall-clock'";
        let mut failures = Vec::new();
        for (extension, template) in [("md", HANDLER), ("yaml", SEQUENCE_HANDLER)] {
            let fill = |read: &str| template.replace("{GUARD}", guard).replace("{READ}", read);
            let valid = fill("err.detail.task == null && err.cause.detail.limit_ms == null");
            let outer = session.labels(&format!("narrow-outer.{extension}"), &valid, "{{ err.detail.");
            let cause = session.labels(&format!("narrow-cause.{extension}"), &valid, "&& err.cause.detail.");
            if !outer.iter().any(|label| label == "err.detail.task") || outer.iter().any(|label| label == "err.detail.limit_ms") {
                failures.push(format!("{extension}: err.detail. offers {outer:?}"));
            }
            if !cause.iter().any(|label| label == "err.cause.detail.limit_ms") || cause.iter().any(|label| label == "err.cause.detail.task") {
                failures.push(format!("{extension}: err.cause.detail. offers {cause:?}"));
            }
            let (_, clean) = session.open(&format!("narrow-valid.{extension}"), &valid);
            if !ranges(&clean, UNKNOWN_CODE).is_empty() || !ranges(&clean, UNDECLARED).is_empty() {
                failures.push(format!("{extension}: the valid reads are flagged: {clean:#?}"));
            }
            let crossed = fill("err.detail.limit_ms == null && err.cause.detail.task == null");
            let (_, diagnostics) = session.open(&format!("narrow-crossed.{extension}"), &crossed);
            let expected = [member(&crossed, "err.detail.limit_ms"), member(&crossed, "err.cause.detail.task")];
            if ranges(&diagnostics, UNDECLARED) != expected {
                failures.push(format!("{extension}: the crossed reads: {diagnostics:#?}"));
            }
        }
        session.lsp.shutdown();
        assert!(failures.is_empty(), "{}", failures.join("\n"));
    }
}

/// A fresh process's opens, edits, and completions of documents that publish
/// no event prepare no user-event template. Each test takes its first work
/// count before any fixture exists, so nothing warms a catalog unseen.
mod cold_sessions {
    use dmls::work_counters::host_presentations;

    use super::*;

    /// The diagnostics published for `version` of `uri`, once the server has
    /// handled every message sent so far.
    fn published(lsp: &mut LspFixture<'_>, uri: &str, version: i64) -> Vec<Value> {
        lsp.flush_server();
        let latest = lsp.wait_for_diagnostics_params(uri);
        // The newest comes first; an older one left buffered would answer
        // the next call.
        while lsp.take_buffered_diagnostics(uri).is_some() {}
        assert_eq!(latest["version"], json!(version), "{latest:#?}");
        latest["diagnostics"].as_array().unwrap().clone()
    }

    /// Opens `first` at version 1 and edits it to `second`, then closes it and
    /// opens `second` again, completing after `after` at each step. Returns
    /// the labels of each completion and the work done up to the end of the
    /// first one; every step must publish no diagnostic.
    fn drive(lsp: &mut LspFixture<'_>, uri: &str, first: &str, second: &str, after: &str) -> (Vec<Vec<String>>, WorkSnapshot) {
        let mut labels = Vec::new();
        let mut opened = None;
        for (version, text) in [(1, first), (2, second), (7, second)] {
            if version == 2 {
                lsp.notify("textDocument/didChange", json!({
                    "textDocument": { "uri": uri, "version": version }, "contentChanges": [{ "text": text }]
                }));
            } else {
                if version == 7 {
                    lsp.notify("textDocument/didClose", json!({ "textDocument": { "uri": uri } }));
                }
                lsp.notify("textDocument/didOpen", json!({
                    "textDocument": { "uri": uri, "languageId": "markdown", "version": version, "text": text }
                }));
            }
            assert_eq!(published(lsp, uri, version), Vec::<Value>::new(), "version {version} of {text:?}");
            let at = text.find(after).unwrap_or_else(|| panic!("`{after}` in {text:?}")) + after.len();
            let document = Document { uri: uri.to_string(), text: text.to_string() };
            let result = request(lsp, "textDocument/completion", &document, at);
            let items = result.get("items").unwrap_or(&result).as_array().cloned().unwrap_or_default();
            labels.push(items.iter().filter_map(|item| item["label"].as_str().map(str::to_string)).collect());
            opened.get_or_insert_with(snapshot);
        }
        (labels, opened.unwrap())
    }

    /// Nothing since `start` prepared a template or its facts.
    fn assert_no_template_prepared(start: &WorkSnapshot) {
        let done = snapshot().since(start);
        for work in [Work::UserEventFullPreparation, Work::UserEventFactsPreparation] {
            assert_eq!(done.get(work), 0, "{work:?} in {:?}", done.nonzero());
        }
    }

    #[test]
    fn a_clean_markdown_document_prepares_no_event_template() {
        let start = snapshot();
        let workspace = LspWorkspace::new();
        std::fs::write(workspace.path().join("guide.md"), "# Guide\n\n## Setup\n").unwrap();
        let path = workspace.path().join("clean.md");
        let first = "---\ntitle: Clean\n---\n\n# Clean\n\n[Guide](guide.md#setup)\n";
        std::fs::write(&path, first).unwrap();
        let second = format!("{first}\nAnother paragraph.\n");
        let mut lsp = LspFixture::start(&workspace);
        lsp.initialize(initialize_params(workspace.path()));
        let (labels, _) = drive(&mut lsp, &uri_of(&path), first, &second, "guide.md#");
        lsp.wait_for_registry_jobs();
        lsp.shutdown();
        assert_no_template_prepared(&start);
        assert_eq!(host_presentations(), 0, "no host is registered");
        for offered in labels {
            assert!(offered.iter().any(|label| label == "setup"), "{offered:?}");
        }
    }

    /// `err.detail.reason` is typed by the `agent/exited` template, so this
    /// reads declarations: each one on the first open, and none again.
    #[test]
    fn a_typed_failure_handler_prepares_no_event_template() {
        let start = snapshot();
        let workspace = LspWorkspace::new();
        let Session { fixture, mut lsp } = Session::presented(&workspace);
        let first = handler("err.code == 'agent/exited'", "err.detail.reason");
        let second = handler("err.code == 'agent/exited'", "err.detail.reason + err.detail.provider").replace("Body", "Edited body");
        let uri = uri_of(&fixture.document("cold.md", &first));
        let (labels, opened) = drive(&mut lsp, &uri, &first, &second, "{{ err.detail.");
        // The host's presentation is work of this session too.
        lsp.wait_for_registry_jobs();
        lsp.shutdown();
        assert_no_template_prepared(&start);
        assert!(host_presentations() > 0, "the registered host's presentation was prepared");
        for offered in labels {
            assert!(offered.iter().any(|label| label == "err.detail.reason"), "{offered:?}");
            assert!(!offered.iter().any(|label| label == "err.detail.limit_ms"), "{offered:?}");
        }
        assert!(opened.since(&start).get(Work::UserEventDetailPreparation) > 0, "the fields were read from declarations");
        assert_eq!(snapshot().since(&opened).get(Work::UserEventDetailPreparation), 0, "a later edit or open reads them again");
    }
}

/// Completion, hover, and diagnostics read one index: an integer is an
/// integer, a listed value is offered and checked, and a name published
/// without a type is never judged.
mod record_types {
    use super::*;

    const EXIT_CODE: &str = "err.cause.detail.exit_code";
    const CAUSED: &str = "err.code == 'lifecycle/failed' && err.cause.code == 'shell/failed'";
    const UNKNOWN_VALUE: &str = "unknown_event_value";

    fn hover(session: &mut Session<'_>, name: &str, text: &str, read: &str) -> (String, Vec<Value>) {
        let (document, diagnostics) = session.open(name, text);
        let at = text.rfind(read).unwrap() + read.len() - 1;
        let hover = request(&mut session.lsp, "textDocument/hover", &document, at);
        (hover["contents"]["value"].as_str().unwrap_or_default().to_string(), diagnostics)
    }

    fn calls(diagnostics: &[Value]) -> Vec<&Value> {
        diagnostics.iter().filter(|row| row["data"]["user_event"]["code"] == "expression/arguments/invalid-type").collect()
    }

    #[test]
    fn a_guarded_cause_number_is_an_integer_in_hover_completion_and_calls() {
        let workspace = LspWorkspace::new();
        let mut session = Session::start(&workspace);
        let text = handler(CAUSED, EXIT_CODE);
        let (shown, clean) = hover(&mut session, "hover.md", &text, EXIT_CODE);
        assert!(shown.contains("number(integer) | null"), "{shown}");
        assert!(calls(&clean).is_empty() && ranges(&clean, UNDECLARED).is_empty(), "{clean:#?}");
        let labels = session.labels("complete.md", &text, "{{ err.cause.detail.");
        assert!(labels.iter().any(|label| label == EXIT_CODE), "{labels:?}");

        let present = format!("{CAUSED} && {EXIT_CODE} != null");
        let wrong = handler(&present, &format!("keys({EXIT_CODE})"));
        let (_, flagged) = session.open("object-only.md", &wrong);
        let found = calls(&flagged);
        assert_eq!(found.len(), 1, "{flagged:#?}");
        assert_eq!(found[0]["data"]["user_event"]["detail"]["arguments"][0]["actual_type"], "number(integer)");
        let (_, right) = session.open("number.md", &handler(&present, &format!("{EXIT_CODE} + 1")));
        assert!(calls(&right).is_empty(), "{right:#?}");

        // An error may have no cause, and the outer code alone types none.
        let (unguarded, diagnostics) = hover(&mut session, "uncaused.md", &handler("err.code == 'lifecycle/failed'", EXIT_CODE), EXIT_CODE);
        session.lsp.shutdown();
        assert!(!unguarded.contains("number"), "{unguarded}");
        assert!(ranges(&diagnostics, UNDECLARED).is_empty(), "{diagnostics:#?}");
    }

    /// The two handlers preflight rejects, at the same argument.
    #[test]
    fn the_calls_preflight_rejects_are_flagged() {
        let workspace = LspWorkspace::new();
        let mut session = Session::start(&workspace);
        for (index, (prefix, read)) in [
            ("err.code == 'data/malformed'", "err.detail.data_location.column"),
            ("err.code == 'lifecycle/failed' && err.cause.code == 'data/malformed'", "err.cause.detail.data_location.column"),
        ].into_iter().enumerate() {
            let text = handler(&format!("{prefix} && {read} != null"), &format!("keys({read})"));
            let (_, diagnostics) = session.open(&format!("rejected-{index}.md"), &text);
            let found = calls(&diagnostics);
            assert_eq!(found.len(), 1, "{diagnostics:#?}");
            assert_eq!(found[0]["severity"], 1, "{found:#?}");
            let start = text.find("keys(").unwrap() + "keys(".len();
            assert_eq!(found[0]["range"], json!({"start": position(&text, start), "end": position(&text, start + read.len())}));
            let control = handler(&format!("{prefix} && {read} != null"), &format!("{read} + 1"));
            let (_, clean) = session.open(&format!("accepted-{index}.md"), &control);
            assert!(calls(&clean).is_empty(), "{clean:#?}");
        }
        session.lsp.shutdown();
    }

    #[test]
    fn listed_values_complete_and_a_value_outside_the_list_is_flagged() {
        let workspace = LspWorkspace::new();
        let mut session = Session::start(&workspace);
        for (index, (guard, member, good, bad)) in [
            ("err.message != ''", "err.severity", "error", "fatal"),
            ("err.message != ''", "err.type", "shell", "shel"),
            ("err.message != ''", "err.subtype", "not-approved", "not-aproved"),
            ("err.cause != null", "err.cause.disposition", "correctable", "correctible"),
            ("err.code == 'shell/failed'", "err.detail.reason", "spawn_failed", "spawn_faild"),
            ("err.code == 'schema/unknown'", "err.detail.reason", "undeclared_category", "undeclared_categry"),
        ].into_iter().enumerate() {
            let written = |value: &str| handler(guard, &format!("{member} == '{value}' ? 'x' : 'y'"));
            let (_, clean) = session.open(&format!("value-{index}.md"), &written(good));
            assert!(ranges(&clean, UNKNOWN_VALUE).is_empty() && ranges(&clean, UNKNOWN_CODE).is_empty(), "{member}: {clean:#?}");
            let text = written(bad);
            let (_, flagged) = session.open(&format!("bad-value-{index}.md"), &text);
            assert_eq!(ranges(&flagged, UNKNOWN_VALUE), [range_of(&text, bad)], "{member}: {flagged:#?}");
            let row = flagged.iter().find(|row| row["data"]["user_event"]["detail"]["reason"] == UNKNOWN_VALUE).unwrap();
            assert_eq!(row["data"]["user_event"]["detail"]["member"], member, "{row:#?}");
            crate::common::assert_claimed("dmls.expression_events", row);
            let labels = session.labels(&format!("complete-value-{index}.md"), &written(""), &format!("{member} == '"));
            assert!(labels.iter().any(|label| label == good), "{member}: {labels:?}");
        }
        // Nothing lists the values of a free-form member.
        let (_, open) = session.open("free.md", &handler("err.code == 'shell/failed'", "err.detail.command == 'anything'"));
        session.lsp.shutdown();
        assert!(ranges(&open, UNKNOWN_VALUE).is_empty(), "{open:#?}");
    }

    #[test]
    fn a_cancellation_types_the_failure_that_began_it() {
        let workspace = LspWorkspace::new();
        let mut session = Session::start(&workspace);
        let cancelled = "err.code == 'composition.cancelled'";
        let began = format!("{cancelled} && err.detail.cause.code == 'shell/failed'");
        let inner = "err.detail.cause.detail.exit_code";
        let (group, _) = hover(&mut session, "group.md", &handler(cancelled, "err.detail.group"), "err.detail.group");
        assert!(group.contains("string"), "{group}");
        let (shown, clean) = hover(&mut session, "inner.md", &handler(&began, inner), inner);
        assert!(shown.contains("number(integer)"), "{shown}");
        assert!(ranges(&clean, UNDECLARED).is_empty(), "{clean:#?}");
        let wrong = handler(&format!("{began} && {inner} != null"), &format!("keys({inner})"));
        let (_, flagged) = session.open("inner-call.md", &wrong);
        assert_eq!(calls(&flagged).len(), 1, "{flagged:#?}");
        // A cancellation has no `type`, so a `type` guard is never one.
        let typed = session.labels("typed.md", &handler("err.type == 'shell'", "err.detail.group"), "{{ err.detail.");
        assert!(!typed.iter().any(|label| label == "err.detail.leg"), "{typed:?}");
        let (unproven, _) = hover(&mut session, "unproven.md", &handler("err.detail.cause.code == 'shell/failed'", inner), inner);
        session.lsp.shutdown();
        assert!(!unproven.contains("number"), "{unproven}");
    }

    #[test]
    fn a_host_reports_only_its_own_codes() {
        let workspace = LspWorkspace::new();
        let mut session = Session::start(&workspace);
        let text = handler("err.code == 'agent/exited'", "err.message");
        let (_, claudine) = session.open("agent.md", &text);
        session.lsp.shutdown();
        assert!(ranges(&claudine, UNKNOWN_CODE).is_empty(), "{claudine:#?}");

        let plain = LspWorkspace::new();
        crate::registered_host_views::repository(plain.path(), &[]);
        let mut lsp = LspFixture::start(&plain);
        lsp.initialize(initialize_params(plain.path()));
        let text = text.replace("failure:", "failed:").replace("append_line: [events.log, \"{{ err.message }}\"]", "info: \"{{ err.message }}\"");
        let uri = uri_of(&plain.path().join("agent.md"));
        open(&lsp, &uri, &text);
        let md = lsp.wait_for_diagnostics(&uri);
        lsp.shutdown();
        assert_eq!(ranges(&md, UNKNOWN_CODE), [range_of(&text, "agent/exited")], "{md:#?}");
    }

    /// A host that is neither built-in publishes its codes with the names of
    /// their detail fields alone.
    #[test]
    fn a_member_an_external_host_only_names_is_listed_and_never_judged() {
        use crate::claudine_host::{self, ARTIFACT, artifact_for, namespace, namespaces};

        let mut root: Value = serde_json::from_str(ARTIFACT).unwrap();
        root["host"] = json!("acme");
        root["errors"] = json!([{"code": "quota.spent", "detail": ["limit"]}]);
        let mut bundle = claudine_host::bundle()
            .with_member("schemas/globals.lifecycle.json", &artifact_for(&root.to_string(), &namespaces(&namespace("seq"))));
        bundle.host = "acme".to_string();
        let workspace = LspWorkspace::new();
        claudine_host::install(workspace.path(), &bundle);
        let mut lsp = LspFixture::start(&workspace);
        lsp.initialize(initialize_params(workspace.path()));
        let mut show = |name: &str, guard: &str, read: &str| {
            let text = claudine_host::marked(&handler(guard, read));
            let uri = uri_of(&workspace.path().join(name));
            open(&lsp, &uri, &text);
            let diagnostics = lsp.wait_for_diagnostics(&uri);
            let document = Document { uri, text: text.clone() };
            let at = text.rfind("limit").map_or(0, |at| at + 1);
            let hover = request(&mut lsp, "textDocument/hover", &document, at)["contents"]["value"].as_str().unwrap_or_default().to_string();
            let result = request(&mut lsp, "textDocument/completion", &document, at - 1);
            let labels: Vec<String> = result.get("items").unwrap_or(&result).as_array().cloned().unwrap_or_default().iter()
                .filter_map(|item| item["label"].as_str().map(str::to_string)).collect();
            (text, diagnostics, hover, labels)
        };
        let guard = "err.code == 'quota.spent' && err.detail.limit != null";
        let (_, named, hover, labels) = show("named.md", guard, "err.detail.limit");
        assert!(labels.iter().any(|label| label == "err.detail.limit"), "{labels:?}");
        assert!(hover.contains("published by name only"), "{hover}");
        assert!(ranges(&named, UNKNOWN_CODE).is_empty() && ranges(&named, UNDECLARED).is_empty(), "{named:#?}");
        let (_, call, _, _) = show("call.md", guard, "keys(err.detail.limit) + err.detail.limit.any.limit");
        assert!(calls(&call).is_empty() && ranges(&call, UNDECLARED).is_empty(), "{call:#?}");
        let (text, unknown, _, _) = show("unknown.md", "err.code == 'quota.spen'", "err.detail.limit");
        lsp.shutdown();
        assert_eq!(ranges(&unknown, UNKNOWN_CODE), [range_of(&text, "quota.spen")], "{unknown:#?}");
    }
}

/// A container inside a sequence has events of its own, and a handler in one
/// is read like the document's: completion, hover, member and call verdicts.
mod container_events {
    use super::*;

    const GUARD: &str = "err.code == 'shell/failed' && err.detail.exit_code != null";
    const READ: &str = "err.detail.exit_code";

    /// `text` with `{STACK}` replaced by a `failure` stack at that column.
    fn written(text: &str, guard: &str, read: &str) -> String {
        let column = text.find("{STACK}").map(|at| at - text[..at].rfind('\n').unwrap() - 1).unwrap();
        let pad = " ".repeat(column);
        let stack = format!("failure:\n{pad}  - when: \"{guard}\"\n{pad}    then:\n{pad}      - warn: \"{{{{ {read} }}}}\"");
        text.replace("{STACK}", &stack)
    }

    fn calls(diagnostics: &[Value]) -> Vec<Value> {
        let call = |row: &&Value| row["data"]["user_event"]["code"] == "expression/arguments/invalid-type";
        diagnostics.iter().filter(call).map(|row| row["range"].clone()).collect()
    }

    fn undeclared_roots(diagnostics: &[Value]) -> Vec<&Value> {
        diagnostics.iter().filter(|row| row["message"].as_str().is_some_and(|text| text.contains("`err`"))).collect()
    }

    fn reads_the_error_like_a_root_one(name: &str, place: &str) {
        let workspace = LspWorkspace::new();
        let mut session = Session::presented(&workspace);
        let valid = written(place, GUARD, READ);
        let (document, clean) = session.open(name, &valid);
        assert!(undeclared_roots(&clean).is_empty() && calls(&clean).is_empty(), "{clean:#?}");
        assert!(ranges(&clean, UNKNOWN_CODE).is_empty() && ranges(&clean, UNDECLARED).is_empty(), "{clean:#?}");
        let at = valid.rfind(READ).unwrap() + READ.len() - 1;
        let hover = request(&mut session.lsp, "textDocument/hover", &document, at);
        assert!(hover["contents"]["value"].as_str().unwrap_or_default().contains("number(integer)"), "{hover:#?}");
        let labels = session.labels(&format!("complete-{name}"), &valid, "{{ err.detail.");
        assert!(labels.iter().any(|label| label == READ), "{labels:?}");
        let labels = session.labels(&format!("code-{name}"), &valid, "err.code == 'shell/f");
        assert!(labels.iter().any(|label| label == "shell/failed"), "{labels:?}");
        session.lsp.shutdown();
    }

    fn is_judged_like_a_root_one(name: &str, place: &str) {
        let workspace = LspWorkspace::new();
        let mut session = Session::start(&workspace);
        let wrong = written(place, GUARD, &format!("keys({READ})"));
        let (_, flagged) = session.open(name, &wrong);
        let start = wrong.find("keys(").unwrap() + "keys(".len();
        assert_eq!(calls(&flagged), [json!({"start": position(&wrong, start), "end": position(&wrong, start + READ.len())})], "{flagged:#?}");
        let typo = written(place, "err.code == 'shell/faild'", "err.message");
        let (_, flagged) = session.open(&format!("typo-{name}"), &typo);
        assert_eq!(ranges(&flagged, UNKNOWN_CODE), [range_of(&typo, "shell/faild")], "{flagged:#?}");
        session.lsp.shutdown();
    }

    /// One test of each kind per place the grammar lets a container write an
    /// event.
    macro_rules! container_places {
        ($($place:ident: $name:literal, $text:literal;)*) => {
            mod reads {
                $(#[test] fn $place() { super::reads_the_error_like_a_root_one($name, $text); })*
            }
            mod judged {
                $(#[test] fn $place() { super::is_judged_like_a_root_one($name, $text); })*
            }
        };
    }

    container_places! {
        inline_group: "group.yaml", "kind: sequence\nsequence:\n  - name: one\n    group:\n      tasks: [{ name: leg, prompt: ./a.md }]\n      {STACK}\n";
        inline_sequence: "inline.yaml", "kind: sequence\nsequence:\n  - name: one\n    sequence: [{ prompt: ./a.md }]\n    {STACK}\n";
        group_file: "leg.yaml", "kind: group\nname: one\ntasks:\n  - name: leg\n    sequence: [{ prompt: ./a.md }]\n    {STACK}\n";
        task_file: "task.yaml", "kind: task\nname: one\ngroup:\n  tasks: [{ name: leg, prompt: ./a.md }]\n  {STACK}\n";
        catalog_file: "catalog.yaml", "kind: group-catalog\ngroups:\n  - name: one\n    tasks: [{ name: leg, prompt: ./a.md }]\n    {STACK}\n";
        catalog_document: "catalog.md", "---\nkind: group-catalog\ngroups:\n  - name: one\n    tasks: [{ name: leg, prompt: ./a.md }]\n    {STACK}\n---\n\nBody\n";
    }

    /// A key that only shares an event's name is the author's own data.
    #[test]
    fn a_key_named_like_an_event_is_no_stack() {
        let workspace = LspWorkspace::new();
        let mut session = Session::start(&workspace);
        for (name, text) in [
            ("with.yaml", "kind: sequence\nsequence:\n  - name: one\n    prompt: ./a.md\n    with:\n      failure:\n        - when: \"err.code == 'shell/faild'\"\n"),
            ("variables.yaml", "kind: sequence\nsequence:\n  - name: one\n    group:\n      tasks: [{ name: leg, prompt: ./a.md }]\n      variables:\n        failure:\n          - when: \"err.code == 'shell/faild'\"\n"),
            // A Markdown sequence's rows are data, not tasks.
            ("rows.md", "---\nagent: claude\nsequence:\n  - name: one\n    group:\n      failure:\n        - when: \"err.code == 'shell/faild'\"\n---\n\nBody\n"),
            ("data.md", "---\nagent: claude\nmine:\n  failure:\n    - when: \"err.code == 'shell/faild'\"\n---\n\nBody\n"),
        ] {
            let (_, diagnostics) = session.open(name, text);
            assert!(ranges(&diagnostics, UNKNOWN_CODE).is_empty(), "{name}: {diagnostics:#?}");
        }
        session.lsp.shutdown();
    }
}

/// A shell text's bytes are fixed before any event fires, so `err` cannot be
/// read in one: the editor refuses it as preflight does, and says no more.
#[test]
fn an_error_read_in_a_preflight_shell_text_is_refused() {
    let workspace = LspWorkspace::new();
    let mut session = Session::start(&workspace);
    let guard = "err.code == 'shell/failed' && err.detail.exit_code != null";
    let read = "keys(err.detail.exit_code)";
    let expressions = |diagnostics: &[Value]| -> Vec<(String, Value)> {
        diagnostics.iter()
            .filter_map(|row| Some((row["data"]["user_event"]["code"].as_str()?.to_string(), row["severity"].clone())))
            .filter(|(code, _)| code.starts_with("expression/"))
            .collect()
    };
    let handler = |action: &str| {
        format!("---\nagent: claude\nfailure:\n  - when: \"{guard}\"\n    then:\n      - {action}\n---\n\nBody\n")
    };
    let set = handler(&format!("set: {{ k: \"$(echo {{{{ {read} }}}})\" }}"));
    let (_, found) = session.open("set.md", &set);
    assert_eq!(expressions(&found), [("expression/not-allowed".to_string(), json!(1))], "{found:#?}");
    let shell = handler("shell: \"echo {{ err.message }}\"");
    let (_, found) = session.open("shell.md", &shell);
    assert_eq!(expressions(&found), [("expression/not-allowed".to_string(), json!(1))], "{found:#?}");
    // An event's other values, and a shell's early ones, stay readable.
    for (name, action) in [
        ("message.md", "warn: \"{{ err.message }}\""),
        ("data.md", "set: { k: \"{{ err.message }}\" }"),
        ("early.md", "set: { k: \"$(echo {{ ctx.today }})\" }"),
    ] {
        let (_, found) = session.open(name, &handler(action));
        assert!(expressions(&found).is_empty(), "{name}: {found:#?}");
    }
    session.lsp.shutdown();
}

/// A registered host that publishes no error inventory leaves every code and
/// detail member open.
#[test]
fn a_host_without_an_inventory_judges_no_code_or_member() {
    use crate::claudine_host::{self, ARTIFACT, artifact_for, namespace, namespaces};

    let mut root: Value = serde_json::from_str(ARTIFACT).unwrap();
    root["host"] = json!("acme");
    root.as_object_mut().unwrap().remove("errors");
    let mut bundle = claudine_host::bundle()
        .with_member("schemas/globals.lifecycle.json", &artifact_for(&root.to_string(), &namespaces(&namespace("seq"))));
    bundle.host = "acme".to_string();
    let workspace = LspWorkspace::new();
    claudine_host::install(workspace.path(), &bundle);
    let mut lsp = LspFixture::start(&workspace);
    lsp.initialize(initialize_params(workspace.path()));
    let mut show = |name: &str, guard: &str, read: &str| {
        let text = claudine_host::marked(&handler(guard, read));
        let uri = uri_of(&workspace.path().join(name));
        open(&lsp, &uri, &text);
        let diagnostics = lsp.wait_for_diagnostics(&uri);
        let at = text.rfind(read).unwrap() + "err.".len();
        let result = request(&mut lsp, "textDocument/completion", &Document { uri, text: text.clone() }, at);
        (text, diagnostics, result)
    };
    let (_, open_code, labels) = show("open.md", "err.code == 'acme.anything'", "err.detail.anything.below");
    assert!(labels.to_string().contains("err.code"), "{labels:#?}");
    let (_, called, _) = show("called.md", "err.code == 'shell/failed' && err.detail.exit_code != null", "keys(err.detail.exit_code)");
    for found in [&open_code, &called] {
        let judged = found.iter().any(|row| row["data"]["user_event"]["code"] == "expression/arguments/invalid-type");
        assert!(ranges(found, UNKNOWN_CODE).is_empty() && ranges(found, UNDECLARED).is_empty() && !judged, "{found:#?}");
    }
    // Darkmatter's own list codes are known under every host.
    let (text, list, _) = show("list.md", "err.code == 'dm.list.requirment'", "err.message");
    lsp.shutdown();
    assert_eq!(ranges(&list, UNKNOWN_CODE), [range_of(&text, "dm.list.requirment")], "{list:#?}");
}

/// `condition/always-false`, the warning for an inclusion whose `when=` guard
/// is always false, read from a lifecycle handler under both built-in hosts:
/// Claudine's `failure` stack and `md compose`'s `failed` stack.
mod constant_false_guard {
    use std::path::PathBuf;

    use super::*;

    const CODE: &str = "condition/always-false";
    const VALID: &str = "err.code == 'condition/always-false' && err.detail.directive == 'file'";
    const DIRECTIVES: [&str; 6] = ["file", "code", "url", "block", "map", "filter"];
    const UNKNOWN_VALUE: &str = "unknown_event_value";
    const TEMPLATE: &str = include_str!("../../../user-events/condition/always-false/event.md");

    /// A body whose inclusion is guarded by a constant-false `when=` and names
    /// a file that does not exist. DMLS evaluates no guard, so its passive
    /// target analysis still reports the missing file.
    const BODY: &str = "\n::file ./absent.md when=\"false\"\n";

    /// One editor session over a built-in host, with that host's handler
    /// stack: Claudine's `failure` with [`HANDLER`]'s action, or a plain
    /// repository's `failed` with a passive `info` action.
    struct Editor<'w> {
        host: &'static str,
        lsp: LspFixture<'w>,
        dir: PathBuf,
        template: String,
    }

    impl<'w> Editor<'w> {
        fn claudine(workspace: &'w LspWorkspace) -> Self {
            let Session { fixture, lsp } = Session::start(workspace);
            let template = HANDLER.replace("\nBody\n", BODY);
            Self { host: "claudine", lsp, dir: fixture.repo().join("claudine/lib/tasks"), template }
        }

        fn md(workspace: &'w LspWorkspace) -> Self {
            crate::registered_host_views::repository(workspace.path(), &[]);
            let mut lsp = LspFixture::start(workspace);
            lsp.initialize(initialize_params(workspace.path()));
            let template = format!("---\nfailed:\n  - when: \"{{GUARD}}\"\n    then:\n      - info: \"{{{{ {{READ}} }}}}\"\n---\n{BODY}");
            Self { host: "md", lsp, dir: workspace.path().join("notes"), template }
        }

        fn handler(&self, guard: &str, read: &str) -> String {
            self.template.replace("{GUARD}", guard).replace("{READ}", read)
        }

        fn open(&mut self, name: &str, text: &str) -> (Document, Vec<Value>) {
            let path = self.dir.join(name);
            std::fs::create_dir_all(&self.dir).unwrap();
            std::fs::write(&path, text).unwrap();
            let uri = uri_of(&path);
            open(&self.lsp, &uri, text);
            let diagnostics = self.lsp.wait_for_diagnostics(&uri);
            (Document { uri, text: text.to_string() }, diagnostics)
        }

        /// The completion items at the end of the first `after` in `text`.
        fn items(&mut self, name: &str, text: &str, after: &str) -> Vec<Value> {
            let (document, _) = self.open(name, text);
            let at = text.find(after).unwrap_or_else(|| panic!("`{after}` in {text:?}")) + after.len();
            let result = request(&mut self.lsp, "textDocument/completion", &document, at);
            result.get("items").unwrap_or(&result).as_array().cloned().unwrap_or_default()
        }

        fn labels(&mut self, name: &str, text: &str, after: &str) -> Vec<String> {
            let items = self.items(name, text, after);
            items.iter().filter_map(|item| item["label"].as_str().map(str::to_string)).collect()
        }

        fn hover(&mut self, name: &str, text: &str, read: &str) -> String {
            let (document, _) = self.open(name, text);
            let at = text.rfind(read).unwrap() + read.len() - 1;
            let hover = request(&mut self.lsp, "textDocument/hover", &document, at);
            hover["contents"]["value"].as_str().unwrap_or_default().to_string()
        }
    }

    /// Runs `check` against each built-in host's editor and fails with every
    /// host's failures at once.
    fn in_both_hosts(check: impl Fn(&mut Editor<'_>, &mut Vec<String>)) {
        let claudine = LspWorkspace::new();
        let plain = LspWorkspace::new();
        let mut failures = Vec::new();
        for mut editor in [Editor::claudine(&claudine), Editor::md(&plain)] {
            let mut found = Vec::new();
            check(&mut editor, &mut found);
            failures.extend(found.into_iter().map(|failure| format!("{}: {failure}", editor.host)));
            editor.lsp.shutdown();
        }
        assert!(failures.is_empty(), "{}", failures.join("\n"));
    }

    /// The completion item labelled `label`, if offered.
    fn item<'a>(items: &'a [Value], label: &str) -> Option<&'a Value> {
        items.iter().find(|item| item["label"] == label)
    }

    /// The code completes in an `err.code == '…'` position, its guard
    /// completes both declared detail fields with their types, and a
    /// comparison with `err.detail.directive` completes every listed value.
    #[test]
    fn constant_false_guard_code_detail_and_directive_values_complete_in_both_hosts() {
        in_both_hosts(|editor, failures| {
            let text = editor.handler(VALID, "err.detail.directive");
            let codes = editor.labels("code.md", &text, "'condition/always-f");
            if !codes.iter().any(|label| label == CODE) {
                failures.push(format!("`{CODE}` not offered: {codes:?}"));
            }
            let fields = editor.items("fields.md", &text, "{{ err.detail.");
            for (field, shape) in [("err.detail.directive", "enum(file, code, url, block, map, filter)"), ("err.detail.certain", "boolean")] {
                let detail = item(&fields, field).and_then(|item| item["detail"].as_str());
                if !detail.is_some_and(|detail| detail.contains(shape) && detail.contains(CODE)) {
                    failures.push(format!("{field} is not typed `{shape}`: {fields:#?}"));
                }
            }
            let values = editor.labels("values.md", &text, "directive == '");
            if values != DIRECTIVES {
                failures.push(format!("directive values: {values:?}"));
            }
        });
    }

    /// A handler proving the code and reading its directive is clean, and
    /// the guarded body keeps its passive missing-target report without any
    /// editor verdict on the guard. A misspelled code, an undeclared detail
    /// member, and an unlisted directive are each flagged on their text.
    #[test]
    fn constant_false_guard_handler_is_accepted_and_misspellings_are_flagged_in_both_hosts() {
        in_both_hosts(|editor, failures| {
            let valid = editor.handler(VALID, "err.detail.directive + err.detail.certain");
            let (_, clean) = editor.open("valid.md", &valid);
            for reason in [UNKNOWN_CODE, UNDECLARED, UNKNOWN_VALUE] {
                if !ranges(&clean, reason).is_empty() {
                    failures.push(format!("valid handler: {reason} in {clean:#?}"));
                }
            }
            let codes: Vec<&str> = clean.iter().filter_map(|row| row["data"]["user_event"]["code"].as_str()).collect();
            if codes != ["transclude/missing-file"] {
                failures.push(format!("passive target analysis changed: {codes:?}"));
            }

            for (name, guard, read, reason, needle) in [
                ("code-typo.md", "err.code == 'condition/always-flase'", "err.message", UNKNOWN_CODE, "condition/always-flase"),
                ("detail-typo.md", "err.code == 'condition/always-false'", "err.detail.directiv", UNDECLARED, "directiv"),
                ("value-typo.md", "err.code == 'condition/always-false' && err.detail.directive == 'fil'", "err.message", UNKNOWN_VALUE, "fil"),
            ] {
                let text = editor.handler(guard, read);
                let (_, flagged) = editor.open(name, &text);
                if ranges(&flagged, reason) != [range_of(&text, needle)] {
                    failures.push(format!("{name}: expected one {reason} on `{needle}`: {flagged:#?}"));
                }
            }
        });
    }

    /// The template declares `directive` a required enum and `certain` an
    /// optional boolean, and the host projection carries that shape: the
    /// required enum is typed without `null`, the optional field with it.
    #[test]
    fn constant_false_guard_directive_is_the_templates_required_enum_in_both_hosts() {
        let frontmatter = TEMPLATE.strip_prefix("---\n").and_then(|rest| rest.split_once("\n---\n")).unwrap().0;
        let parsed: serde_yaml_ng::Value = serde_yaml_ng::from_str(frontmatter).unwrap();
        let declared = parsed["$schema"]["detail"]["directive"].as_str().unwrap();
        assert!(declared.starts_with("enum(file, code, url, block, map, filter; required)"), "{declared}");
        in_both_hosts(|editor, failures| {
            let text = editor.handler(VALID, "err.detail.directive + err.detail.certain");
            let directive = editor.hover("directive.md", &text, "err.detail.directive");
            if !directive.contains("enum(file, code, url, block, map, filter)") || directive.contains("null") {
                failures.push(format!("directive hover: {directive}"));
            }
            let certain = editor.hover("certain.md", &text, "err.detail.certain");
            if !certain.contains("boolean") || !certain.contains("null") {
                failures.push(format!("certain hover: {certain}"));
            }
        });
    }
}

/// Lifecycle actions written as calls under Claudine's registration: every
/// refusal its parser makes before anything runs is one finding with its
/// registered code, in a Markdown stack and a YAML sequence's alike; the
/// handler guards know those codes; and a sequence's `side_effect:` task,
/// which is no stack, offers no verb.
mod lifecycle_call_form {
    use super::*;

    /// The `(code, covered text)` of every published finding.
    fn findings(text: &str, diagnostics: &[Value]) -> Vec<(String, String)> {
        let offset = |position: &Value| {
            let line = position["line"].as_u64().unwrap() as usize;
            let character = position["character"].as_u64().unwrap() as usize;
            let start: usize = text.split_inclusive('\n').take(line).map(str::len).sum();
            // The fixtures are ASCII, so a UTF-16 column is a byte column.
            start + character
        };
        diagnostics
            .iter()
            .map(|row| {
                let range = offset(&row["range"]["start"])..offset(&row["range"]["end"]);
                (row["data"]["user_event"]["code"].as_str().unwrap_or_default().to_string(), text[range].to_string())
            })
            .collect()
    }

    fn pairs(expected: &[(&str, &str)]) -> Vec<(String, String)> {
        expected.iter().map(|(code, covered)| (code.to_string(), covered.to_string())).collect()
    }

    /// A malformed call, a late `shell(…)` read, and an outer verb Claudine
    /// does not know, in a Markdown `failure` stack and in a YAML sequence
    /// step's: the caret on the token, the unknown verb on its name.
    #[test]
    fn lifecycle_call_form_refusals_are_classified_in_markdown_and_yaml_stacks() {
        let workspace = LspWorkspace::new();
        let mut session = Session::start(&workspace);
        let items = "- say('a' +)\n{PAD}- shell('echo ' + err.message)\n{PAD}- bogus(err.message)\n{PAD}- say(err.message)\n";
        let markdown = format!("---\nagent: claude\nfailure:\n  {}---\n\nBody\n", items.replace("{PAD}", "  "));
        let yaml = format!(
            "kind: sequence\nsequence:\n  - name: one\n    sequence: [{{ prompt: ./a.md }}]\n    failure:\n      {}",
            items.replace("{PAD}", "      ")
        );
        let expected = pairs(&[
            ("expression/malformed", ")"),
            ("lifecycle/not-allowed/shell-call", "err.message"),
            ("lifecycle/unknown", "bogus"),
        ]);
        for (name, text) in [("calls.md", markdown), ("calls.yaml", yaml)] {
            let (_, diagnostics) = session.open(name, &text);
            assert_eq!(findings(&text, &diagnostics), expected, "{name}: {diagnostics:#?}");
            let late = diagnostics.iter().find(|row| row["data"]["user_event"]["code"] == "lifecycle/not-allowed/shell-call").unwrap();
            assert_eq!(late["data"]["user_event"]["detail"]["name"], "err.message", "{late:#?}");
        }
        session.lsp.shutdown();
    }

    /// A `loop:` block's `gate:` is a stack root: a call there is bound to
    /// its verb's signature, the surplus operand ranged.
    #[test]
    fn lifecycle_call_form_a_gate_root_call_is_checked() {
        let workspace = LspWorkspace::new();
        let mut session = Session::start(&workspace);
        let text = "---\nagent: claude\nloop:\n  max: 3\n  until: \"loop.count >= 2\"\n  gate: say('a', 'b')\n---\n\nBody\n";
        let (_, diagnostics) = session.open("gate.md", text);
        session.lsp.shutdown();
        assert_eq!(findings(text, &diagnostics), pairs(&[("expression/arguments/too-many", "'b'")]), "{diagnostics:#?}");
        assert_eq!(diagnostics[0]["data"]["user_event"]["detail"]["property"], "loop.gate", "{diagnostics:#?}");
    }

    /// A handler guard completes and validates the call refusals' codes and
    /// their detail; verbs complete at an outer name, the event's values in
    /// the operands, and nothing at a `side_effect:` task.
    #[test]
    fn lifecycle_call_form_codes_detail_and_verbs_complete_and_validate() {
        let workspace = LspWorkspace::new();
        let mut session = Session::start(&workspace);
        let typo = stack(&["when: \"err.code == 'lifecycle/invalid-value/call-shap'\"\n    then: [stop]"]);
        let (unknown, _, diagnostics) = flagged(&mut session, "typo.md", &typo);
        assert_eq!(unknown, [range_of(&typo, "lifecycle/invalid-value/call-shap")], "{diagnostics:#?}");
        let clean = stack(&[
            "when: \"err.code == 'expression/arguments/too-many' && err.detail.mapping_options != null\"\n    then: [stop]",
            "when: \"err.code == 'lifecycle/not-allowed/shell-call' && err.detail.name != null\"\n    then: [stop]",
        ]);
        let (unknown, undeclared, diagnostics) = flagged(&mut session, "clean.md", &clean);
        assert!(unknown.is_empty() && undeclared.is_empty(), "{diagnostics:#?}");

        let code = stack(&["when: \"err.code == 'lifecycle/invalid-value/c'\"\n    then: [stop]"]);
        let codes = session.labels("code.md", &code, "lifecycle/invalid-value/c");
        let verbs = session.labels("verb.md", &stack(&["sa"]), "  - sa");
        let operands = session.labels("operand.md", &stack(&["say(er"]), "say(er");
        let yaml_verbs = session.labels(
            "verb.yaml",
            "kind: sequence\nsequence:\n  - name: one\n    sequence: [{ prompt: ./a.md }]\n    failure:\n      - sa\n",
            "      - sa",
        );
        let side_effect = session.labels("side.yaml", "kind: sequence\nsequence:\n  - name: one\n    side_effect: se\n", "side_effect: se");
        session.lsp.shutdown();
        assert_eq!(codes, ["lifecycle/invalid-value/call-shape"]);
        assert_eq!(verbs, ["say"]);
        assert_eq!(operands, ["err"]);
        assert_eq!(yaml_verbs, ["say"]);
        assert!(side_effect.is_empty(), "{side_effect:?}");
    }
}

/// `output/required-property` in the `failure` and `blocked` handlers: the
/// code completes and is known, and under its guard the template's three
/// detail fields complete while any other member is flagged on its name.
mod required_property {
    use super::*;

    const CODE: &str = "output/required-property";
    const FIELDS: [&str; 3] = ["certainty", "problem", "property"];

    /// [`handler`] in `event`'s stack.
    fn handler_in(event: &str, guard: &str, read: &str) -> String {
        handler(guard, read).replace("\nfailure:\n", &format!("\n{event}:\n"))
    }

    #[test]
    fn required_property_code_completes_and_is_known_in_failure_and_blocked() {
        let workspace = LspWorkspace::new();
        let mut session = Session::start(&workspace);
        let mut failures = Vec::new();
        for event in ["failure", "blocked"] {
            let text = handler_in(event, &format!("err.code == '{CODE}'"), "err.detail.property");
            let labels = session.labels(&format!("required-property-code-{event}.md"), &text, "'output/required-p");
            if !labels.iter().any(|label| label == CODE) {
                failures.push(format!("{event}: `{CODE}` not offered: {labels:?}"));
            }
            let (_, diagnostics) = session.open(&format!("required-property-clean-{event}.md"), &text);
            if !ranges(&diagnostics, UNKNOWN_CODE).is_empty() || !ranges(&diagnostics, UNDECLARED).is_empty() {
                failures.push(format!("{event}: the valid handler is flagged: {diagnostics:#?}"));
            }
        }
        session.lsp.shutdown();
        assert!(failures.is_empty(), "{}", failures.join("\n"));
    }

    #[test]
    fn required_property_detail_fields_complete_and_an_unknown_member_is_flagged() {
        let workspace = LspWorkspace::new();
        let mut session = Session::start(&workspace);
        let guard = format!("err.code == '{CODE}'");
        nested_event_fields::check_fields(&mut session, "required-property-fields.md", &guard, "err.detail", &FIELDS);

        let text = handler_in("blocked", &guard, "err.detail.property + err.detail.bogus");
        let (document, diagnostics) = session.open("required-property-blocked.md", &text);
        let at = text.find("{{ err.detail.").unwrap() + "{{ err.detail.".len();
        let completion = request(&mut session.lsp, "textDocument/completion", &document, at);
        session.lsp.shutdown();
        assert_eq!(ranges(&diagnostics, UNDECLARED), [range_of(&text, "bogus")], "{diagnostics:#?}");
        let items = completion.get("items").unwrap_or(&completion).as_array().cloned().unwrap_or_default();
        for field in FIELDS {
            assert!(items.iter().any(|item| item["label"] == format!("err.detail.{field}")), "{field}: {items:#?}");
        }
    }
}

/// The write refusal for a bound file that no reference read from the
/// destination would select, under the same guarded `err` view a handler
/// reads.
mod unrepresentable_file_reference {
    use super::*;

    const CODE: &str = "system/file/unrepresentable-reference";

    #[test]
    fn the_code_completes_in_a_guard_and_is_not_flagged() {
        let workspace = LspWorkspace::new();
        let mut session = Session::start(&workspace);
        let text = handler(&format!("err.code == '{CODE}'"), "err.detail.reference");
        let labels = session.labels("unrepresentable-code.md", &text, "'system/file/unrepr");
        let (_, diagnostics) = session.open("unrepresentable-clean.md", &text);
        session.lsp.shutdown();
        assert!(labels.iter().any(|label| label == CODE), "{labels:?}");
        assert!(ranges(&diagnostics, UNKNOWN_CODE).is_empty(), "{diagnostics:#?}");
        assert!(ranges(&diagnostics, UNDECLARED).is_empty(), "{diagnostics:#?}");
    }

    /// The template declares exactly the three facts the producer sends;
    /// each completes under the guard and an undeclared one is flagged.
    #[test]
    fn every_declared_detail_field_completes_and_an_undeclared_one_is_flagged() {
        let template = include_str!("../../../user-events/system/file/unrepresentable-reference/event.md");
        let mut fields = super::recovery_codes::declared_fields(template);
        fields.sort_unstable();
        assert_eq!(fields, ["destination", "property", "reference"]);
        let workspace = LspWorkspace::new();
        let mut session = Session::start(&workspace);
        let members: Vec<&str> = fields.iter().map(String::as_str).collect();
        super::nested_event_fields::check_fields(
            &mut session, "unrepresentable-fields.md", &format!("err.code == '{CODE}'"), "err.detail", &members,
        );
        session.lsp.shutdown();
    }

    #[test]
    fn a_misspelled_code_is_flagged_on_its_text() {
        let workspace = LspWorkspace::new();
        let mut session = Session::start(&workspace);
        let text = handler("err.code == 'system/file/unrepresentable-referense'", "err.message");
        let (_, diagnostics) = session.open("unrepresentable-misspelled.md", &text);
        session.lsp.shutdown();
        assert_eq!(
            ranges(&diagnostics, UNKNOWN_CODE),
            [range_of(&text, "system/file/unrepresentable-referense")],
            "{diagnostics:#?}"
        );
    }
}
