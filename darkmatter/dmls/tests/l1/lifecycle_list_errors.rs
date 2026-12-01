//! Darkmatter's shared `dm.list.*` error codes in a lifecycle handler on the
//! `md` host, whose own `err.code` is otherwise open text: a string compared
//! with `err.code` completes the list codes, an unknown `dm.list.*` literal
//! warns (`dm.expression.unknown_error_code`) while any other code does not,
//! a guard proving a list code narrows `err.detail` to that code's typed
//! fields and warns on one it does not declare
//! (`dm.expression.undeclared_member`), and without a proof `err.detail.`
//! completes every shared list field and is never flagged.
//!
//! The registered-host side lives beside its own fixtures in
//! [`crate::registered_error_codes`].

use darkmatter::markdown::lists::ListErrorCode;
use serde_json::Value;

use crate::common::{LspFixture, LspWorkspace};
use crate::union_item_editor::{Document, completion, initialize_params, open_text, position};

const UNKNOWN_CODE: &str = "dm.expression.unknown_error_code";
const UNDECLARED: &str = "dm.expression.undeclared_member";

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
        .filter(|diagnostic| diagnostic["code"].as_str() == Some(code))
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

/// Typing inside a string compared with `err.code` offers the list codes
/// with their typed detail; the same text compared with `err.msg` does not.
#[test]
fn md_completes_list_codes_inside_a_compared_string() {
    let workspace = LspWorkspace::new();
    let mut fixture = session(&workspace);
    let control = handler("err.msg == 'dm.list.req'", "err.msg");
    let (document, _) = open(&mut fixture, &workspace, "control.md", &control);
    let control_items = completion(&mut fixture, &document, "'dm.list.req");
    let text = handler("err.code == 'dm.list.req'", "err.msg");
    let (document, _) = open(&mut fixture, &workspace, "codes.md", &text);
    let items = completion(&mut fixture, &document, "'dm.list.req");
    fixture.shutdown();

    assert_eq!(detail_of(&control_items, "dm.list.requirement"), None, "{control_items:?}");
    let detail = detail_of(&items, "dm.list.requirement").unwrap_or_else(|| panic!("{items:?}"));
    assert!(detail.contains("source (file)") && detail.contains("document (file)"), "{detail}");
    assert!(items.iter().all(|(label, _, _)| label.starts_with("dm.list.req")), "{items:?}");
}

/// Under a guard proving `dm.list.state`, `err.detail.` offers exactly that
/// code's fields with their types, and a declared read is clean.
#[test]
fn a_list_code_guard_narrows_detail_to_its_typed_fields() {
    let workspace = LspWorkspace::new();
    let mut fixture = session(&workspace);
    let text = handler("err.code == 'dm.list.state'", "err.detail.row");
    let (document, diagnostics) = open(&mut fixture, &workspace, "state.md", &text);
    let items = completion(&mut fixture, &document, "{{ err.detail.");
    fixture.shutdown();

    assert!(ranges(&diagnostics, UNDECLARED).is_empty(), "{diagnostics:#?}");
    let state = ListErrorCode::State.detail();
    for (name, kind) in state {
        let label = format!("err.detail.{name}");
        let detail = detail_of(&items, &label).unwrap_or_else(|| panic!("{label}: {items:?}"));
        assert_eq!(detail, format!("{} · detail of `dm.list.state`", kind.as_str()));
    }
    for absent in ["limit", "document", "trail"] {
        assert!(!state.iter().any(|(name, _)| *name == absent), "`dm.list.state` declares `{absent}`");
        assert_eq!(detail_of(&items, &format!("err.detail.{absent}")), None, "{items:?}");
    }
}

/// Without a proof, `err.detail.` offers every shared list field, once, and
/// an arbitrary field read is not flagged.
#[test]
fn an_unproven_detail_read_offers_shared_fields_and_is_not_flagged() {
    let workspace = LspWorkspace::new();
    let mut fixture = session(&workspace);
    let text = handler("err.msg != ''", "err.detail.whatever");
    let (document, diagnostics) = open(&mut fixture, &workspace, "unproven.md", &text);
    let items = completion(&mut fixture, &document, "{{ err.detail.");
    fixture.shutdown();

    assert!(ranges(&diagnostics, UNDECLARED).is_empty() && ranges(&diagnostics, UNKNOWN_CODE).is_empty(), "{diagnostics:#?}");
    for field in ["source", "row", "document", "trail", "limit"] {
        let label = format!("err.detail.{field}");
        let offered = items.iter().filter(|(item, _, _)| *item == label).count();
        assert_eq!(offered, 1, "{label}: {items:?}");
    }
    assert_eq!(detail_of(&items, "err.detail.row"), Some("number · detail of a `dm.list` error"));
}

/// On the open `md` host only a `dm.list.*` literal is checked: a known list
/// code and a custom code are clean, a misspelled list code warns with the
/// nearest list code.
#[test]
fn md_warns_only_on_an_unknown_list_code() {
    let workspace = LspWorkspace::new();
    let mut fixture = session(&workspace);
    let mut clean = Vec::new();
    for (index, guard) in ["err.code == 'dm.list.requirement'", "err.code == 'my.custom.code'"].into_iter().enumerate() {
        let (_, diagnostics) = open(&mut fixture, &workspace, &format!("clean-{index}.md"), &handler(guard, "err.msg"));
        clean.extend(diagnostics.into_iter().filter(|diagnostic| diagnostic["code"].as_str() == Some(UNKNOWN_CODE)));
    }
    let text = handler("err.code == 'dm.list.requirment'", "err.msg");
    let (_, diagnostics) = open(&mut fixture, &workspace, "misspelled.md", &text);
    fixture.shutdown();

    assert!(clean.is_empty(), "{clean:#?}");
    assert_eq!(ranges(&diagnostics, UNKNOWN_CODE), [range_of(&text, "dm.list.requirment")], "{diagnostics:#?}");
    let message = diagnostics.iter().find(|diagnostic| diagnostic["code"].as_str() == Some(UNKNOWN_CODE)).unwrap()["message"]
        .as_str()
        .unwrap_or_default()
        .to_string();
    assert!(message.contains("did you mean `dm.list.requirement`"), "{message}");
}

/// Under a guard proving `dm.list.requirement`, a declared field is clean and
/// `limit`, which that code does not declare, warns on the field.
#[test]
fn md_flags_a_field_the_proven_list_code_does_not_declare() {
    assert!(!ListErrorCode::Requirement.detail().iter().any(|(name, _)| *name == "limit"));
    let workspace = LspWorkspace::new();
    let mut fixture = session(&workspace);
    let guard = "err.code == 'dm.list.requirement'";
    let control = handler(guard, "err.detail.document");
    let (_, control_diagnostics) = open(&mut fixture, &workspace, "declared.md", &control);
    let text = handler(guard, "err.detail.limit");
    let (_, diagnostics) = open(&mut fixture, &workspace, "undeclared.md", &text);
    fixture.shutdown();

    assert!(ranges(&control_diagnostics, UNDECLARED).is_empty(), "{control_diagnostics:#?}");
    assert_eq!(ranges(&diagnostics, UNDECLARED), [range_of(&text, "limit")], "{diagnostics:#?}");
}
