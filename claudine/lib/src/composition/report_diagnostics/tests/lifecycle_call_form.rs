//! F2/L1: a lifecycle call failure reaches Claudine's report as its
//! registered code and typed facts, located at the action's property in the
//! file that wrote it, with a caret inside the call scalar only where the
//! authored text proves it.

use std::path::Path;

use darkmatter::findings::Diagnostic;
use darkmatter::lifecycle::error::LifecycleCallFailure;

use crate::composition::CompositionError;
use crate::composition::lifecycle::parse_lifecycle_config;
use crate::composition::report_diagnostics::{ReportContext, failure_diagnostics};

const DOCUMENT: &str = "prompts/plan.md";

/// The call failure Claudine's parser reports for the frontmatter of
/// `text`, and the report of it once the document's text is attached.
fn report(text: &str) -> (LifecycleCallFailure, Diagnostic) {
    let yaml = text.strip_prefix("---\n").and_then(|rest| rest.split_once("\n---\n")).map(|(yaml, _)| yaml).unwrap();
    let frontmatter: serde_json::Value = serde_yaml_ng::from_str(yaml).unwrap();
    let path = Path::new(DOCUMENT);
    let error = match parse_lifecycle_config(&frontmatter, path) {
        Err(error @ CompositionError::LifecycleCall(_)) => error,
        other => panic!("{text}: expected a call failure, got {other:?}"),
    };
    let CompositionError::LifecycleCall(failure) = &error else { unreachable!() };
    let failure = failure.as_ref().clone();
    let enriched = error.enrich_frontmatter_text(text, false);
    let records = failure_diagnostics(&enriched, &ReportContext { document: Some(path), ..Default::default() });
    (failure, records.into_iter().next().expect("one record"))
}

/// The record's 1-based line and column, and the byte its caret marks.
fn located(record: &Diagnostic) -> (Option<usize>, Option<usize>, Option<usize>) {
    let source = record.source.as_ref().expect("the record names its file");
    assert_eq!(source.file.as_deref(), Some(Path::new(DOCUMENT)));
    (source.line, source.column, record.display.captured.as_ref().and_then(|site| site.caret()))
}

/// The 1-based line and column of byte `offset` of `text`.
fn position(text: &str, offset: usize) -> (usize, usize) {
    let before = &text[..offset];
    (before.matches('\n').count() + 1, before.rsplit('\n').next().unwrap().chars().count() + 1)
}

/// A surplus operand is located at the operand itself, through plain,
/// double-quoted, single-quoted (with escaped quotes), and literal block
/// scalars; the record keeps the registered code and typed facts.
#[test]
fn a_surplus_operand_is_located_at_the_operand_in_every_scalar_style() {
    for text in [
        "---\nstart:\n  - proxy('./a.md', 1)\n---\nBody\n",
        // Characters, not bytes, count toward the column.
        "---\nstart:\n  - proxy('./é\u{1F600}.md', 1)\n---\nBody\n",
        "---\nstart:\n  - \"proxy('./a.md', 1)\"\n---\nBody\n",
        "---\nstart:\n  - 'proxy(''./a.md'', 1)'\n---\nBody\n",
        "---\nstart:\n  - |-\n    proxy(\n      './a.md',\n      1)\n---\nBody\n",
    ] {
        let (failure, record) = report(text);
        let occurrence = record.event.occurrence().unwrap_or_else(|| panic!("{text}: no occurrence"));
        assert_eq!(occurrence.facts().classification.as_str(), "expression/arguments/too-many", "{text}");
        let detail = occurrence.facts().detail();
        assert_eq!((detail["property"].as_str(), detail["event"].as_str()), (Some("start[0]"), Some("start")), "{text}");
        assert_eq!(detail["mapping_options"], serde_json::json!(["with"]), "{text}");
        assert_eq!(failure.span.as_ref().map(|span| &failure.authored[span.clone()]), Some("1"), "{text}");
        let operand = text.rfind("1)").unwrap();
        let (line, column) = position(text, operand);
        assert_eq!(located(&record), (Some(line), Some(column), Some(operand)), "{text}");
        let location = occurrence.facts().location.as_ref().expect("located");
        assert_eq!((location.line.map(usize::from), location.column.map(usize::from)), (Some(line), Some(column)), "{text}");
        let message = occurrence.finished().message().to_string();
        assert!(message.contains("- `with`"), "{text}: {message}");
    }
}

/// A missing operand has no authored range; its caret is the zero-width
/// insertion point at the closing parenthesis.
#[test]
fn a_missing_operand_is_located_at_the_insertion_point() {
    let text = "---\nstart:\n  - \"proxy( )\"\n---\nBody\n";
    let (failure, record) = report(text);
    assert_eq!(failure.code(), "expression/arguments/missing");
    assert!(failure.span.as_ref().is_some_and(|span| span.is_empty()), "{failure:?}");
    let close = text.find(')').unwrap();
    assert_eq!(located(&record), (Some(3), Some(position(text, close).1), Some(close)));
}

/// A call-shape failure anchors the whole action: the property, with no
/// caret, and its template quotes the call as written.
#[test]
fn a_call_shape_failure_anchors_the_action_and_quotes_it() {
    let text = "---\nstart:\n  - \"info('a') + 1\"\n---\nBody\n";
    let (failure, record) = report(text);
    assert_eq!(failure.code(), "lifecycle/invalid-value/call-shape");
    let (line, column, caret) = located(&record);
    assert_eq!((line, column, caret), (Some(3), None, None));
    let occurrence = record.event.occurrence().unwrap();
    assert_eq!(occurrence.facts().detail()["reason"], "call_shape");
    let sources = darkmatter::user_events::source::CapturedSources {
        primary: record.display.captured.clone(),
        ..Default::default()
    };
    let catalog = darkmatter::user_events::catalog::embedded_catalog().unwrap();
    let event = catalog.finish_with_sources(occurrence.facts(), None, &sources).unwrap();
    assert!(event.message().contains("`\"info('a') + 1\"`"), "{}", event.message());
}

/// A projection the text does not prove keeps the property anchor: here the
/// document's scalar no longer decodes to the parsed call, as when the
/// failure was judged on another text.
#[test]
fn an_unproven_projection_falls_back_to_the_property_anchor() {
    let text = "---\nstart:\n  - \"proxy('./a.md', 1)\"\n---\nBody\n";
    let (mut failure, _) = report(text);
    failure.authored = "proxy('./b.md', 1)".into();
    let error = CompositionError::LifecycleCall(Box::new(failure)).enrich_frontmatter_text(text, false);
    let record = failure_diagnostics(&error, &ReportContext { document: Some(Path::new(DOCUMENT)), ..Default::default() }).remove(0);
    assert_eq!(located(&record), (Some(3), None, None));
}

/// An alias use site is never projected into: the record is not given a
/// caret inside the anchored scalar.
#[test]
fn an_aliased_call_gets_no_caret() {
    let text = "---\nx-call: &call \"proxy('./a.md', 1)\"\nstart:\n  - *call\n---\nBody\n";
    let (_, record) = report(text);
    let (_, column, caret) = located(&record);
    assert_eq!((column, caret), (None, None));
}

/// A handler reading the failure as `err` sees the registered code and the
/// typed detail, `event` and `mapping_options` included.
#[test]
fn a_handler_reads_the_call_failure_code_and_detail() {
    use crate::composition::lifecycle::context::{LifecycleErrorInfo, LifecycleErrorInfoExt};
    let path = Path::new(DOCUMENT);
    for (frontmatter, code, facts) in [
        (serde_json::json!({"start": ["proxy('./a.md', 1)"]}), "expression/arguments/too-many",
            serde_json::json!({"event": "start", "mapping_options": ["with"]})),
        (serde_json::json!({"start": ["set(key, 1)"]}), "lifecycle/invalid-value/set-destination",
            serde_json::json!({"event": "start", "action": "set", "reason": "set_destination"})),
        (serde_json::json!({"start": ["info('a') + 1"]}), "lifecycle/invalid-value/call-shape",
            serde_json::json!({"event": "start", "reason": "call_shape"})),
    ] {
        let error = parse_lifecycle_config(&frontmatter, path).expect_err("a call failure");
        let err = LifecycleErrorInfo::from_composition_error(&error).to_value();
        assert_eq!(err["code"], code, "{frontmatter}: {err:#}");
        assert_eq!(err["detail"]["property"], "start[0]", "{frontmatter}");
        for (name, fact) in facts.as_object().unwrap() {
            assert_eq!(&err["detail"][name], fact, "{frontmatter}: {name}");
        }
    }
}
