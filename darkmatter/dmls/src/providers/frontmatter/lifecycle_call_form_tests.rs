//! Completion and hover inside a lifecycle action written as one call: the
//! outer name completes the verbs the host runs in that event, the operands
//! complete like any expression of the event, and a value that is no action
//! slot offers no verb.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use lsp_types::{CompletionItemKind, HoverContents, InitializeParams, Uri};

use super::*;
use crate::capabilities::ClientProfile;
use crate::config::DmlsConfig;
use crate::graph::WorkspaceGraph;
use crate::overlay::OverlayState;
use crate::source_map::{PositionEncoding, SourceMap};

fn with_ctx<R>(text: &str, f: impl FnOnce(&DocumentContext) -> R) -> R {
    let config = DmlsConfig::default();
    let path = Path::new("/w/doc.md");
    let uri: Uri = "file:///w/doc.md".parse().unwrap();
    let roots = [PathBuf::from("/w")];
    let state = OverlayState::default();
    let resolution = crate::context::test_support::resolution_for(path);
    let overlay = state.for_document(&uri, text, path, &config, &roots, &resolution);
    let source_map = SourceMap::new(uri.clone(), 1, PositionEncoding::Utf16, Arc::from(text));
    let graph = WorkspaceGraph::build(&BTreeMap::new(), 1, &crate::context::test_support::workspace_contexts());
    let profile = ClientProfile::from_initialize(&InitializeParams::default(), PositionEncoding::Utf16);
    let ctx = DocumentContext {
        events: None,
        uri: &uri,
        path,
        text,
        source_map: &source_map,
        graph: &graph,
        doc_id: None,
        config: &config,
        profile: &profile,
        overlay: overlay.as_ref(),
        resolution: &resolution,
        host: None,
    };
    f(&ctx)
}

fn document(stack: &str) -> String {
    format!("---\nspec: ./a.md\n{stack}---\n\nbody\n")
}

/// The completion labels at the end of the first `after` in `text`.
fn labels_after(text: &str, after: &str) -> Vec<String> {
    let offset = text.find(after).unwrap_or_else(|| panic!("{after:?} in {text:?}")) + after.len();
    with_ctx(text, |ctx| completion(ctx, offset).into_iter().map(|item| item.label).collect())
}

#[test]
fn lifecycle_call_form_outer_name_completes_event_verbs_with_signatures() {
    let text = document("initialize:\n  - set_fr\n");
    let offset = text.find("set_fr").unwrap() + "set_fr".len();
    let items = with_ctx(&text, |ctx| completion(ctx, offset));
    let item = items.iter().find(|item| item.label == "set_frontmatter").expect("set_frontmatter offered");
    assert_eq!(item.detail.as_deref(), Some("set_frontmatter(file, prop, value)"), "{item:#?}");
    assert!(items.iter().all(|item| item.label.starts_with("set_fr")), "{items:#?}");

    // A root scalar is an action slot too.
    assert_eq!(labels_after(&document("finalize: inf\n"), "finalize: inf"), ["info"]);
}

/// `md` offers only the verbs it runs: the agent verbs and flow control it
/// ignores are not offered, nor a pure expression function, which as an
/// action changes nothing.
#[test]
fn lifecycle_call_form_outer_name_offers_only_host_verbs() {
    let all = labels_after(&document("composed:\n  - s\n"), "  - s");
    for offered in ["set", "set_frontmatter", "shell", "stop", "stdout", "success"] {
        assert!(all.iter().any(|label| label == offered), "{offered} missing: {all:?}");
    }
    for absent in ["say", "speak", "snake_case", "starts_with"] {
        assert!(!all.iter().any(|label| label == absent), "{absent} offered: {all:?}");
    }
    let flow = labels_after(&document("composed:\n  - p\n"), "  - p");
    assert!(!flow.iter().any(|label| label == "proxy" || label == "prep"), "{flow:?}");
}

#[test]
fn lifecycle_call_form_operands_complete_as_event_expressions() {
    let operand = labels_after(&document("initialize:\n  - set_frontmatter(sp\n"), "(sp");
    assert!(operand.iter().any(|label| label == "spec"), "{operand:?}");
    assert!(!operand.iter().any(|label| label == "set_frontmatter"), "no verb inside the operands: {operand:?}");

    // A nested function after an operator.
    let nested = labels_after(&document("composed:\n  - info('a' + len\n"), "+ len");
    assert!(nested.iter().any(|label| label.starts_with("length")), "{nested:?}");

    // `err` is the `finalize` event's, and no `initialize` value.
    let finalize = labels_after(&document("finalize:\n  - info(er\n"), "info(er");
    assert!(finalize.iter().any(|label| label == "err"), "{finalize:?}");
    let initialize = labels_after(&document("initialize:\n  - info(er\n"), "info(er");
    assert!(!initialize.iter().any(|label| label == "err"), "{initialize:?}");
}

/// An unfinished double-quoted value and a literal block value read through
/// the same prefix decoder.
#[test]
fn lifecycle_call_form_unfinished_quoted_and_block_values_complete() {
    let quoted = labels_after(&document("composed:\n  - \"info('a' + len\n"), "+ len");
    assert!(quoted.iter().any(|label| label.starts_with("length")), "{quoted:?}");

    let block = labels_after(&document("composed:\n  - |-\n    info(sp\n"), "info(sp");
    assert!(block.iter().any(|label| label == "spec"), "{block:?}");
}

/// A whole `then:` value, a mapping operand beside `when:`, a mapping
/// item's key (which completes as a key), and a property outside every
/// stack are no action slot: no verb is offered as a call there.
#[test]
fn lifecycle_call_form_no_verb_outside_action_slots() {
    for (stack, after) in [
        ("composed:\n  - when: \"true\"\n    then: inf\n", "then: inf"),
        ("composed:\n  - when: \"true\"\n    info: inf\n", "info: inf"),
        ("composed:\n  - wa: x\n", "  - wa"),
        ("side_effect: inf\n", "side_effect: inf"),
        ("title: inf\n", "title: inf"),
    ] {
        let text = document(stack);
        let offset = text.find(after).unwrap() + after.len();
        let items = with_ctx(&text, |ctx| completion(ctx, offset));
        let verbs: Vec<_> = items.iter().filter(|item| item.kind == Some(CompletionItemKind::FUNCTION) && ["info", "warn"].contains(&item.label.as_str())).collect();
        assert!(verbs.is_empty(), "{stack}: {verbs:#?}");
    }
}

/// The outer name of a call hovers as the lifecycle verb, not as an
/// expression function; a bare verb keeps the schema's hover.
#[test]
fn lifecycle_call_form_hover_on_the_outer_name_describes_the_action() {
    let text = document("composed:\n  - info('done')\n");
    let offset = text.find("info(").unwrap() + 1;
    let found = with_ctx(&text, |ctx| hover(ctx, offset)).expect("a hover on the verb");
    let HoverContents::Markup(markup) = found.contents else { panic!("markup hover") };
    assert!(markup.value.contains("lifecycle action in `composed`"), "{}", markup.value);
    assert!(markup.value.contains("info(text)"), "{}", markup.value);

    let bare = document("composed:\n  - stop\n");
    let offset = bare.find("stop").unwrap() + 1;
    let found = with_ctx(&bare, |ctx| hover(ctx, offset));
    if let Some(found) = found {
        let HoverContents::Markup(markup) = found.contents else { panic!("markup hover") };
        assert!(!markup.value.contains("lifecycle action in"), "{}", markup.value);
    }
}

