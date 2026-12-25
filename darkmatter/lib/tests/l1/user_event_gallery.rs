//! F2/L1: the compiled gallery consumes the shipped catalog and real renderers.

#[path = "../../examples/user_event_gallery.rs"]
mod example;

use biscuit_terminal::components::renderable::TerminalRenderable;
use biscuit_terminal::terminal::Terminal;
use darkmatter::user_events::presentation::LogEntry;
use renderable::browser::BrowserRenderable;
use renderable::{OutputOptions, TerminalProfile, Width};

#[test]
fn gallery_matches_the_compiled_example() {
    let committed = include_str!("../fixtures/user_event_gallery.md");
    assert_eq!(example::gallery(), committed, "regenerate with just user-event-catalog --write");
}

#[test]
fn gallery_entries_share_the_frame_and_keep_source_and_policy_evidence() {
    let terminal = Terminal::from_output_options(&OutputOptions::new(Width::Unlimited, TerminalProfile::plain()));
    let entries = example::entries();
    for (label, occurrence) in &entries {
        let entry = LogEntry::new(occurrence, None);
        let text = entry.render(&terminal);
        let html = entry.render_html_fragment().render();
        assert!(text.starts_with('■'), "{label}: {text}");
        assert_eq!(text.matches('■').count(), 1, "{label}: {text}");
        assert!(html.contains("status-block__header"), "{label}: {html}");
        assert!(html.contains("status-block__body"), "{label}: {html}");
        assert_eq!(serde_json::to_value(&entry).unwrap(), serde_json::to_value(occurrence.finished().as_ref()).unwrap());
        if label.starts_with("Supplied source") {
            assert!(text.contains("{{ untouched }}"));
            assert!(text.contains("<b>literal</b>"));
            assert!(!text.contains("│"));
            assert!(!html.contains("href=\"https://invalid.example"));
            assert!(!html.contains("<b>literal</b>"));
        }
    }
    let warning = entries.iter().find(|(label, _)| label.starts_with("Authored warning")).unwrap().1.finished();
    let denied = entries.iter().find(|(label, _)| label.starts_with("Same warning denied")).unwrap().1.finished();
    assert!(std::sync::Arc::ptr_eq(&warning, &denied));
    assert_eq!(serde_json::to_value(warning.as_ref()).unwrap()["severity"], "warn");
    let parent = entries.iter().find(|(label, _)| label == "Catalog: agent/plan-capped").unwrap().1.finished();
    let child = entries.iter().find(|(label, _)| label.starts_with("Capability child")).unwrap().1.finished();
    assert_eq!(parent.title(), child.title());
    let fallback = entries.iter().find(|(label, _)| label.starts_with("Template refusal")).unwrap().1.finished();
    assert_eq!(fallback.title(), "interpolate/not-allowed");
    assert_eq!(fallback.message(), "The message for this event could not be prepared.");
}

#[test]
fn gallery_catalog_examples_preserve_their_facts_with_a_fixed_clock() {
    let entries = example::entries();
    for template in darkmatter::user_events::catalog::embedded_catalog().unwrap().templates() {
        let occurrence = &entries.iter().find(|(label, _)| label == &format!("Catalog: {}", template.prefix())).unwrap().1;
        let data = serde_json::to_value(occurrence.finished().as_ref()).unwrap();
        for (key, expected) in template.example().as_object().unwrap() {
            if key == "at" { assert_eq!(data[key], "2026-11-30T09:34:00Z"); }
            else { assert_eq!(&data[key], expected, "{}: {key}", template.prefix()); }
        }
    }
}

#[test]
fn execution_gallery_preserves_retry_uncertainty_recovery_and_cause() {
    let entries = example::entries();
    let find = |prefix: &str| entries.iter().find(|(label, _)| label.starts_with(prefix)).unwrap().1.finished();
    let cap = find("Capability child");
    assert_eq!(cap.facts().classification.as_str(), "agent/plan-capped/5-hour");
    assert_eq!(serde_json::to_value(cap.as_ref()).unwrap()["retry_at"], "2026-12-01T09:34:00Z");
    let uncertain = find("Execution group: uncertain");
    assert_eq!(uncertain.facts().detail()["certain"], false);
    assert_eq!(uncertain.severity(), darkmatter::user_events::EventSeverity::Warn);
    let dropped = find("Execution group: dropped");
    assert_eq!(dropped.facts().detail()["consequence"], "dropped");
    assert_eq!(dropped.severity(), darkmatter::user_events::EventSeverity::Warn);
    // The producer names the discarded value without a leading slash.
    assert_eq!(dropped.facts().detail()["property"], "retries");
    let failure = serde_json::to_value(find("Execution group: selected").as_ref()).unwrap();
    assert_eq!(failure["code"], "lifecycle/failed");
    assert_eq!(failure["cause"]["code"], "shell/failed");
    assert_eq!(failure["cause"]["detail"]["exit_code"], 2);
    assert!(failure["cause"].get("cause").is_none());
}

#[test]
fn runtime_preparation_matches_the_verified_catalog_for_every_gallery_occurrence() {
    let catalog = darkmatter::user_events::catalog::embedded_catalog().unwrap();
    for (label, occurrence) in example::entries() {
        let event = occurrence.finished();
        match catalog.finish(occurrence.facts(), event.cause.as_ref()) {
            Ok(expected) => assert_eq!(serde_json::to_value(event.as_ref()).unwrap(), serde_json::to_value(expected).unwrap(), "{label}"),
            Err(_) => assert_eq!(event.message(), "The message for this event could not be prepared.", "{label}"),
        }
    }
}

/// A value discarded for one of its keys: the title and message name the key
/// and the schema's advice, and say which optional value was discarded.
#[test]
fn a_discarded_value_names_the_nested_key_that_failed() {
    let entries = example::entries();
    let find = |label: &str| entries.iter().find(|(entry, _)| entry == label).unwrap().1.finished();
    for (label, title, sentences, accusation) in [
        ("Execution group: optional value discarded for an undeclared nested key", "Unknown Parameter: /settings/keeep",
            ["`/settings/keeep` is not a key the schema declares inside `settings`.", "Did you mean:\n\n- `keep`"],
            "`settings` is not a key"),
        ("Execution group: optional value discarded for a removed nested key", "Removed Parameter: /settings/legacy",
            ["`/settings/legacy` has been removed from this schema.", "The schema says to use instead: use keep instead"],
            "`settings` has been removed"),
    ] {
        let event = find(label);
        assert_eq!(event.title(), title);
        assert_eq!(event.facts().detail()["property"], "settings");
        let message = event.message();
        for sentence in sentences {
            assert!(message.contains(sentence), "`{sentence}` in {message}");
        }
        assert!(message.contains("The run discarded the optional `settings` value that holds it and goes on without it."), "{message}");
        assert!(!message.contains(accusation), "{message}");
    }
}
