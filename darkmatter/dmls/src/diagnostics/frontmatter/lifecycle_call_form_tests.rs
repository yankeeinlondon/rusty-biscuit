//! Lifecycle actions written as calls, in the frontmatter diagnostics of an
//! `md` document: each scalar the lifecycle parser refuses is one finding
//! with its registered code and typed detail, ranged through the scalar's
//! projection, and an admitted call's operands are checked as ordinary
//! expressions while its outer verb is not an expression function.

use std::collections::BTreeMap;
use std::sync::Arc;

use lsp_types::{Diagnostic, InitializeParams};
use serde_json::{Value, json};

use super::tests::diagnostics_with;
use crate::capabilities::ClientProfile;
use crate::config::DmlsConfig;
use crate::diagnostics::codes::source;
use crate::graph::WorkspaceGraph;
use crate::overlay::OverlayState;
use crate::providers::DocumentContext;
use crate::source_map::{PositionEncoding, SourceMap};

/// One published finding: its registered event code (or LSP code when it
/// carries no event), the authored bytes its range covers, and its event
/// detail.
#[derive(Debug)]
struct Found {
    code: String,
    source: String,
    range: std::ops::Range<usize>,
    covered: String,
    detail: Value,
    cause: Option<String>,
}

fn found_in(text: &str, encoding: PositionEncoding) -> Vec<Found> {
    diagnostics_with(text, encoding, &DmlsConfig::default(), |diagnostics, map| {
        diagnostics.iter().map(|diagnostic| summarize(text, diagnostic, map)).collect()
    })
}

fn found(text: &str) -> Vec<Found> {
    found_in(text, PositionEncoding::Utf16)
}

fn summarize(text: &str, diagnostic: &Diagnostic, map: &SourceMap) -> Found {
    let start = map.lsp_to_byte(diagnostic.range.start).expect("start maps");
    let end = map.lsp_to_byte(diagnostic.range.end).expect("end maps");
    let event = diagnostic.data.as_ref().and_then(|data| data.get("user_event"));
    let code = event
        .and_then(|event| event["code"].as_str())
        .map(str::to_string)
        .unwrap_or_else(|| format!("{:?}", diagnostic.code));
    Found {
        code,
        source: diagnostic.source.clone().unwrap_or_default(),
        range: start..end,
        covered: text[start..end].to_string(),
        detail: event.map(|event| event["detail"].clone()).unwrap_or(Value::Null),
        cause: event.and_then(|event| event["cause"]["code"].as_str()).map(str::to_string),
    }
}

/// The one finding of `text`, asserting there is exactly one.
fn only(text: &str) -> Found {
    let mut all = found(text);
    assert_eq!(all.len(), 1, "one finding for {text:?}: {all:#?}");
    all.remove(0)
}

/// Asserts every `(key, value)` of `expected` is in `detail`.
fn has_detail(detail: &Value, expected: Value) {
    for (key, value) in expected.as_object().expect("an object") {
        assert_eq!(&detail[key], value, "detail `{key}` of {detail:#}");
    }
}

fn document(stack: &str) -> String {
    format!("---\nspec: ./review.md\n$schema:\n  count: number\n{stack}---\n\nbody\n")
}

#[test]
fn lifecycle_call_form_each_refusal_is_one_classified_finding_at_its_span() {
    // (stack, registered code, covered text, detail subset)
    let cases: &[(&str, &str, &str, Value)] = &[
        (
            "composed:\n  - info('a' +)\n",
            "expression/malformed",
            ")",
            json!({"reason": "parse", "property": "composed[0]", "event": "composed", "found": ")"}),
        ),
        (
            "composed:\n  - info('a') + 1\n",
            "lifecycle/invalid-value/call-shape",
            "info('a') + 1",
            json!({"reason": "call_shape", "property": "composed[0]", "event": "composed"}),
        ),
        (
            "initialize:\n  - set_frontmatter(spec, 'x')\n",
            "expression/arguments/missing",
            "",
            json!({"reason": "arity", "name": "set_frontmatter", "argument_count": 2, "minimum": 3, "property": "initialize[0]"}),
        ),
        (
            "composed:\n  - info('a', 'b', 'c')\n",
            "expression/arguments/too-many",
            "'b'",
            json!({"name": "info", "argument_count": 3, "maximum": 1, "signatures": ["info(text)"]}),
        ),
        (
            "composed:\n  - edit('./a.md', true)\n",
            "expression/arguments/too-many",
            "true",
            json!({"name": "edit", "mapping_options": ["create_new", "gui"]}),
        ),
        (
            "composed:\n  - shell(1)\n",
            "expression/arguments/invalid-type",
            "1",
            json!({"reason": "type", "name": "shell", "property": "composed[0]"}),
        ),
        (
            "composed:\n  - set(key, true)\n",
            "lifecycle/invalid-value/set-destination",
            "key",
            json!({"reason": "set_destination", "property": "composed[0]", "event": "composed", "action": "set"}),
        ),
        (
            "composed:\n  - when: \"false\"\n    then:\n      - shell('echo ' + err.message)\n",
            "lifecycle/not-allowed/shell-call",
            "err.message",
            json!({"reason": "late_bound_shell_call", "property": "composed[0].then[0]", "action": "shell", "name": "err.message"}),
        ),
        (
            "finalize: stop\n",
            "lifecycle/invalid-value/call-shape",
            "stop",
            json!({"property": "finalize", "event": "finalize"}),
        ),
        (
            "finalize: info('a' +)\n",
            "expression/malformed",
            ")",
            json!({"property": "finalize", "event": "finalize"}),
        ),
    ];
    for (stack, code, covered, detail) in cases {
        let text = document(stack);
        let finding = only(&text);
        assert_eq!(finding.code, *code, "{stack}: {finding:#?}");
        assert_eq!(finding.source, source::FRONTMATTER, "the schema's generic problem is withdrawn: {finding:#?}");
        assert_eq!(finding.covered, *covered, "{stack}: {finding:#?}");
        has_detail(&finding.detail, detail.clone());
    }
}

/// A missing operand has no authored range: its finding is the insertion
/// point before the closing parenthesis.
#[test]
fn lifecycle_call_form_a_missing_operand_is_an_insertion_point() {
    let text = document("initialize:\n  - set_frontmatter(spec, 'x')\n");
    let finding = only(&text);
    let close = text.find("'x')").unwrap() + "'x'".len();
    assert_eq!(finding.range, close..close, "{finding:#?}");
}

/// The late read keeps the unavailable-read event as its cause, and the
/// branch it sits in is never selected: preflight refuses it anyway.
#[test]
fn lifecycle_call_form_a_late_shell_read_keeps_its_cause_in_an_unselected_branch() {
    let text = document("composed:\n  - when: \"false\"\n    then:\n      - shell('echo ' + err.message)\n");
    let finding = only(&text);
    assert_eq!(finding.code, "lifecycle/not-allowed/shell-call");
    assert_eq!(finding.cause.as_deref(), Some("expression/not-allowed"), "{finding:#?}");
    // A command built from values approval sees is clean.
    assert!(found(&document("composed:\n  - shell('echo ' + spec)\n")).is_empty());
}

#[test]
fn lifecycle_call_form_operands_are_checked_and_the_outer_verb_is_no_function() {
    assert!(found(&document("initialize:\n  - set_frontmatter(spec, 'open-rulings', [])\n")).is_empty());
    assert!(found(&document("finalize: info('done')\n")).is_empty());

    let text = document("composed:\n  - info(unknownfn(1))\n");
    let finding = only(&text);
    assert_eq!((finding.code.as_str(), finding.covered.as_str()), ("expression/unknown", "unknownfn"), "{finding:#?}");

    let text = document("composed:\n  - info(missing_prop)\n");
    let finding = only(&text);
    assert_eq!(finding.covered, "missing_prop", "{finding:#?}");

    // An unavailable global in an operand is the event's, as in a mapping.
    let text = document("composed:\n  - info(err.message)\n");
    let finding = only(&text);
    assert_eq!((finding.code.as_str(), finding.covered.as_str()), ("expression/not-allowed", "err.message"), "{finding:#?}");
}

/// A call's outer verb is bound against its lifecycle signature at the
/// action's typed site; its rejection carries the action's facts and
/// replaces the schema's uncertain problem for the same value.
#[test]
fn lifecycle_call_form_an_outer_verb_rejection_carries_the_action_facts() {
    let text = document("composed:\n  - shell(keys(spec))\n");
    let finding = only(&text);
    assert_eq!(finding.code, "expression/arguments/invalid-type", "{finding:#?}");
    assert_eq!(finding.source, source::FRONTMATTER, "{finding:#?}");
    assert_eq!(finding.covered, "keys(spec)", "{finding:#?}");
    has_detail(&finding.detail, json!({"name": "shell", "property": "composed[0]", "event": "composed"}));
}

/// `md` ignores a verb it does not know or provide, once the call shape is
/// recognized: nothing in its operands is checked.
#[test]
fn lifecycle_call_form_md_ignores_an_unknown_or_unprovided_verb() {
    for stack in ["composed:\n  - bogus(unknownfn(1))\n", "composed:\n  - say(missing_prop)\n"] {
        assert!(found(&document(stack)).is_empty(), "{stack}");
    }
    // A malformed scalar is refused before its name is read.
    assert_eq!(only(&document("composed:\n  - bogus('a' +)\n")).code, "expression/malformed");
}

/// A bare verb, a whole `then:` value, and a mapping action are not calls.
#[test]
fn lifecycle_call_form_only_action_slots_hold_calls() {
    assert!(found(&document("composed:\n  - stop\n")).is_empty());
    let text = document("composed:\n  - when: \"true\"\n    then: info('x')\n");
    let finding = only(&text);
    assert_eq!(finding.source, source::SCHEMA, "a whole branch value keeps the schema's verdict: {finding:#?}");
    let text = document("composed:\n  - info: \"info('a' +)\"\n");
    assert!(found(&text).is_empty(), "a mapping operand is text");
}

/// Quoted, escaped, literal block, and folded block action values are
/// refused alike. A quoted value's caret is projected through its escapes;
/// a block value, which has no exact map, is ranged whole.
#[test]
fn lifecycle_call_form_quoted_and_block_values_share_the_path() {
    let double = document("composed:\n  - \"info('caf\\u00e9' +)\"\n");
    let finding = only(&double);
    assert_eq!((finding.code.as_str(), finding.covered.as_str()), ("expression/malformed", ")"), "{finding:#?}");

    let single = document("composed:\n  - 'info(''a'' +)'\n");
    let finding = only(&single);
    assert_eq!((finding.code.as_str(), finding.covered.as_str()), ("expression/malformed", ")"), "{finding:#?}");

    let literal = document("composed:\n  - |-\n    info('a' +)\n");
    let finding = only(&literal);
    assert_eq!(finding.code, "expression/malformed", "{finding:#?}");
    assert!(finding.covered.starts_with("|-\n    info('a' +)"), "the whole block: {finding:#?}");

    let folded = document("composed:\n  - >-\n    info('a',\n    'b')\n");
    let finding = only(&folded);
    assert_eq!(finding.code, "expression/arguments/too-many", "{finding:#?}");
    assert!(finding.covered.starts_with(">-"), "{finding:#?}");
}

/// An alias's finding is on the alias, the use site the stack reads.
#[test]
fn lifecycle_call_form_an_alias_keeps_its_use_site() {
    let text = document("broken: &call \"info('a' +)\"\ncomposed:\n  - *call\n");
    let finding = only(&text);
    assert_eq!((finding.code.as_str(), finding.covered.as_str()), ("expression/malformed", "*call"), "{finding:#?}");
}

/// Multibyte text before the failure and CRLF line ends convert to the
/// negotiated encoding's columns and back to the same bytes.
#[test]
fn lifecycle_call_form_ranges_convert_through_crlf_and_utf16() {
    let lf = document("composed:\n  - info('héllo 🎉', 'x')\n");
    for text in [lf.clone(), lf.replace('\n', "\r\n")] {
        let expected = text.find("'x'").unwrap();
        for encoding in [PositionEncoding::Utf16, PositionEncoding::Utf8] {
            let all = found_in(&text, encoding);
            let [finding] = all.as_slice() else { panic!("one finding: {all:#?}") };
            assert_eq!(finding.range, expected..expected + 3, "{encoding:?}: {finding:#?}");
        }
        let utf16 = diagnostics_with(&text, PositionEncoding::Utf16, &DmlsConfig::default(), |found, _| found[0].range);
        let utf8 = diagnostics_with(&text, PositionEncoding::Utf8, &DmlsConfig::default(), |found, _| found[0].range);
        let line = &text[text.find("  - info").unwrap()..expected];
        assert_eq!(utf16.start.character as usize, line.encode_utf16().count());
        assert_eq!(utf8.start.character as usize, line.len());
    }
}

/// Diagnostics of a document on disk whose actions would write a marker
/// file and run a command if anything ran them.
#[test]
fn lifecycle_call_form_checking_runs_no_action() {
    let dir = tempfile::tempdir().expect("temp dir");
    let root = biscuit_file::canonicalize_simplified(dir.path()).expect("canonical temp dir");
    let marker = root.join("marker.md");
    let touched = root.join("touched");
    let text = format!(
        "---\ninitialize:\n  - ensure_file('./marker.md')\n  - set_frontmatter('./marker.md', 'x', [])\ncomposed:\n  - shell('touch {}')\n  - edit('./marker.md')\n  - info(ensure_file('./marker.md'))\n---\n\nbody\n",
        biscuit_file::to_forward_slash_string(&touched),
    );
    let path = root.join("doc.md");
    std::fs::write(&path, &text).expect("write document");
    let uri = crate::workspace::file_path_to_uri(&path).expect("document uri");
    let config = DmlsConfig::default();
    let resolution = crate::context::test_support::resolution_in(&root, &path);
    let state = OverlayState::default();
    let overlay = state.for_document(&uri, &text, &path, &config, std::slice::from_ref(&root), &resolution);
    let source_map = SourceMap::new(uri.clone(), 1, PositionEncoding::Utf16, Arc::from(text.as_str()));
    let graph = WorkspaceGraph::build(&BTreeMap::new(), 1, &crate::context::test_support::workspace_contexts());
    let profile = ClientProfile::from_initialize(&InitializeParams::default(), PositionEncoding::Utf16);
    let ctx = DocumentContext {
        events: None,
        uri: &uri,
        path: &path,
        text: &text,
        source_map: &source_map,
        graph: &graph,
        doc_id: None,
        config: &config,
        profile: &profile,
        overlay: overlay.as_ref(),
        resolution: &resolution,
        host: None,
    };
    let _ = super::diagnostics(&ctx);
    for needle in ["ensure_f", "touch", "edit(", "'./marker"] {
        let offset = text.find(needle).unwrap() + 2;
        let _ = crate::providers::frontmatter::completion(&ctx, offset);
        let _ = crate::providers::frontmatter::hover(&ctx, offset);
    }
    assert!(!marker.exists() && !touched.exists(), "no action ran");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), text, "the document is unchanged");
}

