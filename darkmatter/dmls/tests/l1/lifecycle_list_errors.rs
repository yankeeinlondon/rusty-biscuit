//! F2/L1: active built-in code inventories and passive guarded detail completion.

use serde_json::Value;

use crate::common::{LspFixture, LspWorkspace};
use crate::union_item_editor::{Document, completion, initialize_params, open_text, position};

const UNKNOWN_CODE: &str = "unknown_error_code";
const UNDECLARED: &str = "undeclared_event_member";

/// An `md` repository with no registered host.
fn session(workspace: &LspWorkspace) -> LspFixture<'_> {
    let root = workspace.path();
    for dir in [".git/objects", ".git/refs/heads"] {
        std::fs::create_dir_all(root.join(dir)).unwrap();
    }
    std::fs::write(root.join(".git/HEAD"), "ref: refs/heads/main\n").unwrap();
    let mut fixture = LspFixture::start(workspace);
    fixture.initialize(initialize_params(root));
    fixture
}

/// A `failed` handler guarded by `guard` whose action reads `read`.
fn handler(guard: &str, read: &str) -> String {
    format!("---\nfailed:\n  - when: \"{guard}\"\n    then:\n      - info: \"{{{{ {read} }}}}\"\n---\n\nBody\n")
}

/// The ranges of every diagnostic with `code`.
fn ranges(diagnostics: &[Value], code: &str) -> Vec<(Value, Value)> {
    diagnostics
        .iter()
        .filter(|diagnostic| diagnostic["data"]["user_event"]["detail"]["reason"].as_str() == Some(code))
        .map(|diagnostic| (diagnostic["range"]["start"].clone(), diagnostic["range"]["end"].clone()))
        .collect()
}

fn range_of(text: &str, needle: &str) -> (Value, Value) {
    let at = text.find(needle).unwrap_or_else(|| panic!("`{needle}` in {text:?}"));
    (position(text, at), position(text, at + needle.len()))
}

fn open(fixture: &mut LspFixture<'_>, workspace: &LspWorkspace, name: &str, text: &str) -> (Document, Vec<Value>) {
    open_text(fixture, workspace, name, text)
}

/// The detail of the item labeled `label`, when one is offered.
fn detail_of<'i>(items: &'i [(String, u64, Option<String>)], label: &str) -> Option<&'i str> {
    items.iter().find(|(item, _, _)| item == label).map(|(_, _, detail)| detail.as_deref().unwrap_or_default())
}

/// The built-in md surface is closed and publishes active codes only.
#[test]
fn md_completes_list_codes_inside_a_compared_string() {
    let workspace = LspWorkspace::new();
    let mut fixture = session(&workspace);
    let text = handler("err.code == 'list/mis'", "err.message");
    let (document, _) = open(&mut fixture, &workspace, "codes.md", &text);
    let items = completion(&mut fixture, &document, "'list/mis");
    fixture.shutdown();
    let detail = detail_of(&items, "list/missing").unwrap_or_else(|| panic!("{items:?}"));
    assert!(detail.contains("property (string)"), "{detail}");
    assert!(items.iter().all(|(label, _, _)| label.starts_with("list/mis")), "{items:?}");
}

#[test]
fn a_list_code_guard_narrows_detail_to_its_typed_fields() {
    let workspace = LspWorkspace::new();
    let mut fixture = session(&workspace);
    let text = handler("err.code == 'list/invalid-value'", "err.detail.row");
    let (document, diagnostics) = open(&mut fixture, &workspace, "state.md", &text);
    let items = completion(&mut fixture, &document, "{{ err.detail.");
    fixture.shutdown();
    assert!(ranges(&diagnostics, UNDECLARED).is_empty(), "{diagnostics:#?}");
    assert_eq!(detail_of(&items, "err.detail.row"), Some("number(integer) | null · detail of `list/invalid-value`"));
    assert_eq!(detail_of(&items, "err.detail.undeclared_field"), None);
}

#[test]
fn an_unproven_detail_read_offers_no_class_specific_fields_and_is_not_flagged() {
    let workspace = LspWorkspace::new();
    let mut fixture = session(&workspace);
    let text = handler("err.message != ''", "err.detail.whatever");
    let (document, diagnostics) = open(&mut fixture, &workspace, "unproven.md", &text);
    let items = completion(&mut fixture, &document, "{{ err.detail.");
    fixture.shutdown();
    assert!(ranges(&diagnostics, UNDECLARED).is_empty() && ranges(&diagnostics, UNKNOWN_CODE).is_empty(), "{diagnostics:#?}");
    assert!(items.is_empty(), "class-specific facts require a proof: {items:?}");
}

#[test]
fn md_warns_on_retired_unknown_and_out_of_surface_codes() {
    let workspace = LspWorkspace::new();
    let mut fixture = session(&workspace);
    for (index, code) in ["dm.list.requirement", "list/missin", "my.custom.code", "agent/plan-capped"].into_iter().enumerate() {
        let text = handler(&format!("err.code == '{code}'"), "err.message");
        let (_, diagnostics) = open(&mut fixture, &workspace, &format!("invalid-{index}.md"), &text);
        assert_eq!(ranges(&diagnostics, UNKNOWN_CODE), [range_of(&text, code)], "{diagnostics:#?}");
    }
    let (_, diagnostics) = open(&mut fixture, &workspace, "known.md", &handler("err.code == 'list/missing'", "err.message"));
    fixture.shutdown();
    assert!(ranges(&diagnostics, UNKNOWN_CODE).is_empty(), "{diagnostics:#?}");
}

#[test]
fn md_flags_a_field_the_proven_list_code_does_not_declare() {
    let workspace = LspWorkspace::new();
    let mut fixture = session(&workspace);
    let guard = "err.code == 'list/missing'";
    let control = handler(guard, "err.detail.property");
    let (_, control_diagnostics) = open(&mut fixture, &workspace, "declared.md", &control);
    let text = handler(guard, "err.detail.undeclared_field");
    let (_, diagnostics) = open(&mut fixture, &workspace, "undeclared.md", &text);
    fixture.shutdown();
    assert!(ranges(&control_diagnostics, UNDECLARED).is_empty(), "{control_diagnostics:#?}");
    assert_eq!(ranges(&diagnostics, UNDECLARED), [range_of(&text, "undeclared_field")], "{diagnostics:#?}");
}
