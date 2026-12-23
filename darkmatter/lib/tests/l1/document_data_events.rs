//! F2/L1: one real load_data contract failure produces independent ordered events.

use darkmatter::markdown::Markdown;
use darkmatter::markdown::compose::{ComposeContext, ComposeOptions};
use darkmatter::markdown::compose::report_diagnostics::error_diagnostics;

#[test]
fn independent_data_problems_keep_distinct_positions_and_type_evidence() {
    let dir = tempfile::tempdir().unwrap();
    let data = "{\n  \"age\": {},\n  \"enabled\": []\n}\n";
    std::fs::write(dir.path().join("record.json"), data).unwrap();
    let text = "{{ load_data('./record.json', '{ age: number, enabled: boolean }') }}\n";
    let file = dir.path().join("doc.md");
    std::fs::write(&file, text).unwrap();
    let options = ComposeOptions::new_with_context(ComposeContext::capture_for_content(dir.path(), text)).with_source_file(file.clone());
    let failure = Markdown::try_from(file.as_path()).unwrap()
        .compose_with_warnings(&crate::request_support::request_at(dir.path(), options)).unwrap_err();
    let records = error_diagnostics(&failure.error);
    assert_eq!(records.len(), 2, "{records:#?}");
    let events: Vec<_> = records.iter().map(|record| record.user_event().unwrap()).collect();
    assert!(!std::sync::Arc::ptr_eq(&events[0], &events[1]));
    for (index, (pointer, expected, actual)) in [("/age", "number", "object"), ("/enabled", "boolean", "array")].into_iter().enumerate() {
        let record = &records[index];
        let event = &events[index];
        let facts = event.facts();
        assert_eq!(facts.classification.as_str(), "data/invalid-type");
        assert_eq!(facts.detail()["data_location"]["pointer"], pointer);
        assert_eq!(facts.detail()["data_location"]["line"], index + 2);
        assert_eq!(facts.detail()["actual_type"], actual);
        assert_eq!(facts.detail()["expected_type"], expected);
        assert_eq!(facts.location.as_ref().unwrap().line.unwrap().get(), 1);
        assert_eq!(facts.detail()["data_location"], serde_json::to_value(record.data_location.as_ref().unwrap()).unwrap());
        assert!(!event.message().contains("could not be prepared"));
        assert!(std::sync::Arc::ptr_eq(event, &record.clone().user_event().unwrap()));
        assert_eq!(record.source.as_ref().unwrap().file.as_ref(), Some(&file));
    }
    assert!(!failure.read_set.is_empty());
}

#[test]
fn document_template_context_and_body_remain_literal_in_each_view() {
    use darkmatter::user_events::{EventDisposition, EventFacts, EventOrigin, EventSeverity};
    use darkmatter::user_events::catalog::EventOccurrence;
    use darkmatter::user_events::presentation::LogEntry;
    use renderable::browser::BrowserRenderable;
    let mut facts = EventFacts::new("schema/malformed".parse().unwrap(), serde_json::json!({
        "reason": "schema_document", "parser_message": "<b>literal</b> {{ untouched }}", "name": "[run](https://invalid.example)",
    }), EventSeverity::Error, "2026-11-30T09:34:00Z".parse().unwrap()).unwrap();
    facts.origin = Some(EventOrigin::Author);
    facts.disposition = Some(EventDisposition::Correctable);
    let occurrence = EventOccurrence::new(facts).unwrap();
    let entry = LogEntry::new(&occurrence, None);
    assert_eq!(entry.event().title(), "Malformed Schema: [run](https://invalid.example)");
    assert!(entry.plain().contains("<b>literal</b> {{ untouched }}"));
    let html = entry.render_html_fragment().render();
    assert!(!html.contains("<b>literal</b>"));
    assert!(!html.contains("href=\"https://invalid.example"));
    assert!(html.contains("&lt;b&gt;literal&lt;/b&gt;"));
    assert_eq!(serde_json::to_value(&entry).unwrap()["detail"]["name"], "[run](https://invalid.example)");
}
