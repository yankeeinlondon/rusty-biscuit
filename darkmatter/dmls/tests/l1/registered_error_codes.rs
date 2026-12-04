//! A lifecycle handler that matches an error by its code, under a host whose
//! lifecycle artifact publishes its registered codes (`errors`): the editor
//! completes the codes inside a string compared with `err.code`, warns on a
//! compared string that is no registered code
//! (`dm.expression.unknown_error_code`), and, under a guard that proves the
//! code, completes `err.detail.<field>` from that code's declared detail and
//! warns on a field it does not declare (`dm.expression.undeclared_member`).
//! Outside such a guard `err.detail` is an open object, as before. The
//! shared `dm.list.*` codes are known beside the host's own; their `md`-host
//! side is [`crate::lifecycle_list_errors`].
//!
//! Documents live in the [`Fixture`] repository of
//! [`crate::claudine_schema_discovery`], which installs Claudine's
//! registration, its generated lifecycle artifact included, byte for byte.

use serde_json::Value;

use crate::claudine_schema_discovery::{Fixture, initialize_params, open, uri_of};
use crate::common::{LspFixture, LspWorkspace};
use crate::union_item_editor::{Document, position, request};

const UNKNOWN_CODE: &str = "dm.expression.unknown_error_code";
const UNDECLARED: &str = "dm.expression.undeclared_member";

/// A `failure` handler guarded by `{GUARD}` whose action reads `{READ}`.
const HANDLER: &str = "---\nagent: claude\nfailure:\n  - when: \"{GUARD}\"\n    then:\n      - append_line: [events.log, \"{{ {READ} }}\"]\n---\n\nBody\n";

/// One session over Claudine's installed registration.
struct Session<'w> {
    fixture: Fixture,
    lsp: LspFixture<'w>,
}

impl<'w> Session<'w> {
    fn start(workspace: &'w LspWorkspace) -> Self {
        let fixture = Fixture::new(workspace.path());
        let mut lsp = LspFixture::start_with_snapshot(workspace, fixture.snapshot());
        lsp.initialize(initialize_params(&fixture.repo()));
        Self { fixture, lsp }
    }

    /// Opens `text` as `name` in the registering repository and returns it
    /// with its published diagnostics.
    fn open(&mut self, name: &str, text: &str) -> (Document, Vec<Value>) {
        let uri = uri_of(&self.fixture.document(name, text));
        open(&self.lsp, &uri, text);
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
        .filter(|diagnostic| diagnostic["code"].as_str() == Some(code))
        .map(|diagnostic| (diagnostic["range"]["start"].clone(), diagnostic["range"]["end"].clone()))
        .collect()
}

/// The range of the first `needle` in `text`.
fn range_of(text: &str, needle: &str) -> (Value, Value) {
    let at = text.find(needle).unwrap_or_else(|| panic!("`{needle}` in {text:?}"));
    (position(text, at), position(text, at + needle.len()))
}

/// The handler's guard string completes the registered code.
#[test]
fn a_string_compared_with_err_code_completes_registered_codes() {
    let workspace = LspWorkspace::new();
    let mut session = Session::start(&workspace);
    let text = handler("err.code == 'composition.unknown_current_member'", "err.msg");
    let labels = session.labels("code-completion.md", &text, "'composition.unknown_cur");
    session.lsp.shutdown();
    assert!(labels.iter().any(|label| label == "composition.unknown_current_member"), "{labels:?}");
    assert!(labels.iter().all(|label| label.starts_with("composition.unknown_cur")), "{labels:?}");
}

/// Under a guard proving the code, `err.detail.` completes its declared
/// detail field.
#[test]
fn a_guarded_detail_read_completes_the_codes_declared_fields() {
    let workspace = LspWorkspace::new();
    let mut session = Session::start(&workspace);
    let text = handler("err.code == 'composition.unknown_current_member'", "err.detail.path");
    let labels = session.labels("detail-completion.md", &text, "err.detail.");
    session.lsp.shutdown();
    assert!(labels.iter().any(|label| label == "err.detail.path"), "{labels:?}");
}

/// Another registered code completes its own fields, not `path`.
#[test]
fn another_codes_guard_completes_its_own_fields() {
    let workspace = LspWorkspace::new();
    let mut session = Session::start(&workspace);
    let text = handler("err.code == 'cap.plan_limit'", "err.detail.reset_at");
    let labels = session.labels("other-completion.md", &text, "err.detail.");
    session.lsp.shutdown();
    for field in ["provider", "reset_at", "retry_after_ms", "limit_kind", "scope"] {
        assert!(labels.iter().any(|label| *label == format!("err.detail.{field}")), "{field}: {labels:?}");
    }
    assert!(!labels.iter().any(|label| label == "err.detail.path"), "{labels:?}");
}

#[test]
fn reserved_task_input_code_and_key_are_available_to_lifecycle_handlers() {
    let workspace = LspWorkspace::new();
    let mut session = Session::start(&workspace);
    let guard = "err.code == 'composition.task_with_reserved'";
    let text = handler(guard, "err.detail.key");
    let code = session.labels("reserved-code.md", &text, "'composition.task_with_");
    assert!(code.iter().any(|label| label == "composition.task_with_reserved"), "{code:?}");
    let detail = session.labels("reserved-detail.md", &text, "err.detail.");
    assert!(detail.iter().any(|label| label == "err.detail.key"), "{detail:?}");
    let (_, clean) = session.open("reserved-handler.md", &text);
    let malformed = handler(guard, "err.detail.ky");
    let (_, invalid) = session.open("reserved-detail-typo.md", &malformed);
    session.lsp.shutdown();
    assert!(ranges(&clean, UNKNOWN_CODE).is_empty() && ranges(&clean, UNDECLARED).is_empty(), "{clean:#?}");
    assert_eq!(ranges(&invalid, UNDECLARED), [range_of(&malformed, "ky")], "{invalid:#?}");
}

/// A compared string that is no registered code is flagged on its text.
#[test]
fn a_misspelled_code_is_flagged() {
    let workspace = LspWorkspace::new();
    let mut session = Session::start(&workspace);
    let text = handler("err.code == 'composition.unknown_current_membr'", "err.msg");
    let (_, diagnostics) = session.open("misspelled-code.md", &text);
    session.lsp.shutdown();
    assert_eq!(
        ranges(&diagnostics, UNKNOWN_CODE),
        [range_of(&text, "composition.unknown_current_membr")],
        "{diagnostics:#?}"
    );
}

/// Under the guard, a detail field the code does not declare is flagged on
/// the field name, in the guarded action and after `&&` in the guard.
#[test]
fn a_misspelled_detail_field_is_flagged_under_the_guard() {
    let workspace = LspWorkspace::new();
    let mut session = Session::start(&workspace);
    let text = handler("err.code == 'composition.unknown_current_member' && err.detail.pathx != null", "err.detail.pathh");
    let (_, diagnostics) = session.open("misspelled-detail.md", &text);
    session.lsp.shutdown();
    assert_eq!(
        ranges(&diagnostics, UNDECLARED),
        [range_of(&text, "pathx"), range_of(&text, "pathh")],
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
        ("err.code == 'composition.unknown_current_member'", "err.detail.path"),
        ("err.code == 'cap.plan_limit' && err.detail.limit_kind != null", "err.detail.reset_at"),
        ("err.code != 'cap.plan_limit'", "err.msg"),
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

/// Without a guard proving a code, any `err.detail` field reads as before:
/// unflagged.
#[test]
fn a_detail_read_outside_a_code_guard_is_not_flagged() {
    let workspace = LspWorkspace::new();
    let mut session = Session::start(&workspace);
    let mut failures = Vec::new();
    for (index, guard) in ["err.msg != ''", "err.code != 'cap.plan_limit'"].into_iter().enumerate() {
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
        "say: \"{{ err.code == 'composition.unknown_current_membr' ? 'x' : 'y' }}\"",
        "say: \"{{ err.code == 'composition.unknown_current_member' ? err.detail.pathh : err.detail.other }}\"",
        "say: \"{{ err.code == 'composition.unknown_current_member' ? err.detail.path : '' }}\"",
    ]);
    let (unknown, undeclared, diagnostics) = flagged(&mut session, "operand.md", &text);
    session.lsp.shutdown();
    assert_eq!(unknown, [range_of(&text, "composition.unknown_current_membr")], "{diagnostics:#?}");
    assert_eq!(undeclared, [range_of(&text, "pathh")], "{diagnostics:#?}");
}

/// An operand span completes the registered codes inside a compared string
/// and, in a ternary's `then` branch, the proven code's detail fields.
#[test]
fn an_interpolated_operand_completes_codes_and_fields() {
    let workspace = LspWorkspace::new();
    let mut session = Session::start(&workspace);
    let codes = stack(&["say: \"{{ err.code == 'composition.unknown_current_member' ? 'x' : 'y' }}\""]);
    let code_labels = session.labels("operand-codes.md", &codes, "'composition.unknown_cur");
    let fields = stack(&["say: \"{{ err.code == 'composition.unknown_current_member' ? err.detail.path : '' }}\""]);
    let field_labels = session.labels("operand-fields.md", &fields, "? err.detail.");
    session.lsp.shutdown();
    assert!(code_labels.iter().any(|label| label == "composition.unknown_current_member"), "{code_labels:?}");
    assert!(field_labels.iter().any(|label| label == "err.detail.path"), "{field_labels:?}");
}

/// An operand span inside a `then:` body is narrowed by the item's `when`
/// guard; the same span under `else:` is not.
#[test]
fn a_then_body_operand_span_is_narrowed_by_its_guard() {
    let workspace = LspWorkspace::new();
    let mut session = Session::start(&workspace);
    let text = "---\nagent: claude\nfailure:\n  - when: \"err.code == 'composition.unknown_current_member'\"\n    then:\n      - say: \"missing {{ err.detail.pathh }}\"\n    else:\n      - say: \"other {{ err.detail.elsewhere }}\"\n---\n\nBody\n";
    let (unknown, undeclared, diagnostics) = flagged(&mut session, "then-body.md", text);
    session.lsp.shutdown();
    assert!(unknown.is_empty(), "{diagnostics:#?}");
    assert_eq!(undeclared, [range_of(text, "pathh")], "{diagnostics:#?}");
}

/// `err.cause` is the next registered diagnostic, so `err.cause.code` is
/// compared with registered codes and a guard proving it narrows
/// `err.cause.detail`, independently of `err.code` and `err.detail`.
#[test]
fn the_cause_code_and_detail_are_checked_like_the_errors_own() {
    let workspace = LspWorkspace::new();
    let mut session = Session::start(&workspace);
    let text = stack(&[
        "when: \"err.cause.code == 'composition.unknown_current_membr'\"\n    then: [{say: x}]",
        "when: \"err.cause.code == 'composition.unknown_current_member' && err.cause.detail.pathh != null\"\n    then: [{say: \"{{ err.cause.detail.path }} {{ err.detail.anything }}\"}]",
        "when: \"err.code == 'composition.unknown_current_member'\"\n    then: [{say: \"{{ err.cause.detail.anything }}\"}]",
    ]);
    let (unknown, undeclared, diagnostics) = flagged(&mut session, "cause.md", &text);
    session.lsp.shutdown();
    assert_eq!(unknown, [range_of(&text, "composition.unknown_current_membr")], "{diagnostics:#?}");
    assert_eq!(undeclared, [range_of(&text, "pathh")], "{diagnostics:#?}");
}

/// A cause comparison completes the registered codes, and under it
/// `err.cause.detail.` completes that code's fields.
#[test]
fn the_cause_code_and_detail_complete() {
    let workspace = LspWorkspace::new();
    let mut session = Session::start(&workspace);
    let code_text = handler("err.cause.code == 'composition.unknown_current_member'", "err.msg");
    let codes = session.labels("cause-codes.md", &code_text, "'composition.unknown_cur");
    let field_text = handler("err.cause.code == 'cap.plan_limit'", "err.cause.detail.reset_at");
    let fields = session.labels("cause-fields.md", &field_text, "err.cause.detail.");
    session.lsp.shutdown();
    assert!(codes.iter().any(|label| label == "composition.unknown_current_member"), "{codes:?}");
    assert!(fields.iter().any(|label| label == "err.cause.detail.reset_at"), "{fields:?}");
    assert!(!fields.iter().any(|label| label == "err.cause.detail.path"), "{fields:?}");
}

/// A literal bracket key selects the same member as the dotted name, so
/// `err['code']` is compared and proves like `err.code`, and
/// `err.detail['pathh']` is flagged on its quoted key like `err.detail.pathh`.
#[test]
fn a_literal_bracket_key_reads_like_the_dotted_name() {
    let workspace = LspWorkspace::new();
    let mut session = Session::start(&workspace);
    let text = stack(&[
        "when: \"err['code'] == 'composition.unknown_current_membr'\"\n    then: [{say: x}]",
        "when: \"err['code'] == 'composition.unknown_current_member'\"\n    then: [{say: \"{{ err.detail['pathh'] }} {{ err['detail'].path }} {{ (err).detail.path }}\"}]",
        "when: \"err.code == 'cap.plan_limit'\"\n    then: [{say: \"{{ err.detail['reset_at'] }} {{ err.detail['a.b'] }}\"}]",
    ]);
    let (unknown, undeclared, diagnostics) = flagged(&mut session, "bracket.md", &text);
    session.lsp.shutdown();
    assert_eq!(unknown, [range_of(&text, "composition.unknown_current_membr")], "{diagnostics:#?}");
    assert_eq!(undeclared, [range_of(&text, "'pathh'"), range_of(&text, "'a.b'")], "{diagnostics:#?}");
}

/// A bracket-keyed comparison completes the registered codes.
#[test]
fn a_bracket_keyed_comparison_completes_codes() {
    let workspace = LspWorkspace::new();
    let mut session = Session::start(&workspace);
    let text = handler("err['code'] == 'composition.unknown_current_member'", "err.msg");
    let labels = session.labels("bracket-codes.md", &text, "'composition.unknown_cur");
    session.lsp.shutdown();
    assert!(labels.iter().any(|label| label == "composition.unknown_current_member"), "{labels:?}");
}

/// Darkmatter's shared `dm.list.*` codes are known beside the host's own: a
/// compared string completes them, a list code compares cleanly, and a
/// misspelled one is flagged like any unregistered code.
#[test]
fn the_shared_list_codes_are_known_beside_the_hosts_own() {
    let workspace = LspWorkspace::new();
    let mut session = Session::start(&workspace);
    let labels = session.labels("list-codes.md", &handler("err.code == 'dm.list.requirement'", "err.msg"), "'dm.list.req");
    let (_, clean) = session.open("list-code.md", &handler("err.code == 'dm.list.requirement'", "err.msg"));
    let text = handler("err.code == 'dm.list.requirment'", "err.msg");
    let (_, diagnostics) = session.open("list-misspelled.md", &text);
    session.lsp.shutdown();
    assert!(labels.iter().any(|label| label == "dm.list.requirement"), "{labels:?}");
    assert!(ranges(&clean, UNKNOWN_CODE).is_empty(), "{clean:#?}");
    assert_eq!(ranges(&diagnostics, UNKNOWN_CODE), [range_of(&text, "dm.list.requirment")], "{diagnostics:#?}");
    let unknown = diagnostics.iter().find(|diagnostic| diagnostic["code"] == UNKNOWN_CODE).unwrap();
    assert_eq!(unknown["data"]["user_event"]["code"], "expression/unknown");
    assert_eq!(unknown["data"]["user_event"]["detail"]["what"], "error-code");
    assert_eq!(unknown["data"]["user_event"]["detail"]["name"], "dm.list.requirment");
    assert_eq!(unknown["data"]["user_event"]["detail"]["certain"], false);
}
