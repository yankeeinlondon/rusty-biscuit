//! F2/L1: the real compose producer, embedded templates, and shared target folds.

use std::sync::Arc;
use biscuit_terminal::components::renderable::TerminalRenderable;
use chrono::{DateTime, FixedOffset, Utc};
use darkmatter::findings::{DiagnosticDisplay, DiagnosticExcerpt};
use darkmatter::markdown::Markdown;
use darkmatter::markdown::compose::{ComposeContext, ComposeOptions};
use darkmatter::markdown::compose::policy::BlockingPolicy;
use darkmatter::user_events::catalog::{EventOccurrence, PreparedCatalog};
use darkmatter::user_events::presentation::LogEntry;
use darkmatter::user_events::{EventDisposition, EventFacts, EventLocation, EventOrigin, EventRelated, EventSeverity};
use renderable::browser::BrowserRenderable;
use renderable::{OutputOptions, TerminalProfile, Width};
use serde_json::json;

fn plain_terminal() -> biscuit_terminal::terminal::Terminal {
    biscuit_terminal::terminal::Terminal::from_output_options(&OutputOptions::new(Width::Unlimited, TerminalProfile::plain()))
}

fn facts(name: &str) -> EventFacts {
    let mut facts = EventFacts::new("interpolate/undefined-untyped".parse().unwrap(), json!({"name":name}), EventSeverity::Warn,
        DateTime::parse_from_rfc3339("2026-11-30T09:34:00Z").unwrap().with_timezone(&Utc)).unwrap();
    facts.origin = Some(EventOrigin::Author);
    facts.disposition = Some(EventDisposition::Correctable);
    facts
}

#[test]
fn compose_and_denied_warning_keep_the_same_record_and_authored_evidence() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("doc.md");
    let original = "Hello {{ nmae }}";
    std::fs::write(&file, original).unwrap();
    for denied in [false, true] {
        let options = ComposeOptions::new_with_context(ComposeContext::capture_for_content(dir.path(), ""))
            .with_source_file(file.clone())
            .with_blocking_policy(if denied { BlockingPolicy::default().deny_all() } else { BlockingPolicy::default() });
        let result = Markdown::try_from(file.as_path()).unwrap().compose_with_warnings(&crate::request_support::request_at(dir.path(), options));
        let warnings = match &result {
            Ok((_, report)) => &report.warnings,
            Err(failure) => failure.error.blocked_diagnostics().unwrap(),
        };
        assert_eq!(result.is_err(), denied);
        let occurrence = warnings.iter().find_map(|warning| warning.event.occurrence()).unwrap();
        let event = occurrence.finished();
        let entry = LogEntry::new(occurrence, Some(dir.path()));
        assert!(Arc::ptr_eq(&event, entry.event()));
        assert_eq!(serde_json::to_value(&entry).unwrap(), serde_json::to_value(&*event).unwrap());
        assert_eq!(entry.event().severity(), EventSeverity::Warn);
        let plain = entry.render(&plain_terminal());
        assert!(plain.starts_with("■ Warning: Undefined Variable: nmae (interpolate/undefined-untyped)"), "{plain}");
        assert!(plain.contains("doc.md:1"), "{plain}");
        assert!(plain.contains(original), "{plain}");
        assert!(!plain.contains('\u{1b}'));
        let html = entry.render_html_fragment().render();
        assert!(html.contains("status-block__header"), "{html}");
        assert!(html.contains("status-block__body"), "{html}");
        assert!(html.contains("<ul"), "{html}");
        assert!(html.contains("Hello {{ nmae }}"), "{html}");
    }
}

#[test]
fn supplied_file_without_authored_position_never_invents_an_excerpt() {
    let mut facts = facts("supplied");
    facts.location = Some(EventLocation { file: "input.md".into(), line: None, column: None, section: None });
    facts.related.push(EventRelated {
        location: EventLocation { file: "other.md".into(), line: Some(3.try_into().unwrap()), column: Some(2.try_into().unwrap()), section: None },
        note: "related declaration".into(),
    });
    let occurrence = EventOccurrence::new(facts).unwrap();
    let entry = LogEntry::new(&occurrence, None);
    let plain = entry.plain();
    assert!(plain.contains("input.md"));
    assert!(!plain.contains("input.md:"));
    assert!(!plain.contains("│"));
    assert!(!plain.contains('^'));
    assert!(!entry.markdown().contains("\u{1b}"));
    assert!(entry.markdown().contains("Undefined Variable"));
}

#[test]
fn fixed_offset_uses_the_occurrence_time_only_in_human_headers() {
    let occurrence = EventOccurrence::new(facts("nmae")).unwrap();
    let entry = LogEntry::new(&occurrence, None);
    let timed = entry.clone().with_timestamps(true).with_time_offset(FixedOffset::west_opt(7 * 3600).unwrap());
    assert!(!entry.plain().contains("02:34:00"));
    assert!(timed.plain().lines().next().unwrap().contains("02:34:00 -07:00"));
    assert!(timed.render_html_fragment().render().contains("02:34:00 -07:00"));
    assert_eq!(serde_json::to_value(&entry).unwrap(), serde_json::to_value(&timed).unwrap());
    assert_eq!(serde_json::to_value(&timed).unwrap()["at"], "2026-11-30T09:34:00Z");
}

#[test]
fn admitted_rich_body_keeps_literal_values_and_html_structure() {
    let source = include_str!("../../../user-events/interpolate/undefined-untyped/event.md");
    let body_at = source.find("\n---\n").unwrap() + 5;
    let rich = format!("{}\n{{{{ detail.name }}}}\n\n- first\n- [help](https://example.com/help)\n\n```text\n{{{{ not_evaluated }}}}\n```\n", &source[..body_at]);
    let catalog = PreparedCatalog::parse([("interpolate/undefined-untyped", rich.as_str())]).unwrap();
    let name = "[click](https://evil.example) <b>bad</b> {{ read_file('secret') }}\u{1b}[31m";
    darkmatter::user_events::catalog::test_hooks::with_catalog(catalog, || {
        let mut rich_facts = facts(name);
        rich_facts.location = Some(EventLocation { file: "doc.md".into(), line: Some(4.try_into().unwrap()), column: Some(7.try_into().unwrap()), section: None });
        let occurrence = EventOccurrence::new(rich_facts).unwrap().with_evidence(DiagnosticDisplay {
            excerpt: Some(DiagnosticExcerpt::of_line(Some("doc.md".into()), "Hello {{ nmae }}", 4, Some(7), Some(6))), notes: vec!["proved note".into()],
        });
        let entry = LogEntry::new(&occurrence, None);
        let html = entry.render_html_fragment().render();
        assert!(html.contains("<ul"), "{html}");
        assert!(html.contains("<li"), "{html}");
        assert!(html.contains("<pre"), "{html}");
        assert!(html.contains("<code"), "{html}");
        assert!(html.contains("href=\"https://example.com/help\""), "{html}");
        assert!(!html.contains("href=\"https://evil.example"), "{html}");
        assert!(!html.contains("<b>bad</b>"), "{html}");
        assert!(html.contains("read_file"), "{html}");
        let plain = entry.plain();
        assert!(plain.contains("proved note"));
        assert!(plain.contains("4 │ Hello {{ nmae }}"), "{plain}");
        assert!(!plain.contains('\u{1b}'));
        assert!(plain.contains("not_evaluated"));
    });
}

#[test]
fn failed_template_keeps_literal_fallback_and_original_severity() {
    let source = include_str!("../../../user-events/interpolate/undefined-untyped/event.md");
    let title = source.lines().find(|line| line.starts_with("title:")).unwrap();
    let broken = source.replacen(title, "title: \"{{ detail.suggestion }}\"", 1);
    let catalog = PreparedCatalog::parse([("interpolate/undefined-untyped", broken.as_str())]).unwrap();
    darkmatter::user_events::catalog::test_hooks::with_catalog(catalog, || {
        let occurrence = EventOccurrence::new(facts("missing")).unwrap();
        let entry = LogEntry::new(&occurrence, None);
        assert_eq!(entry.event().severity(), EventSeverity::Warn);
        assert_eq!(entry.event().title(), "interpolate/undefined-untyped");
        assert!(entry.plain().contains("The message for this event could not be prepared."));
        assert!(entry.render_html_fragment().render().contains("The message for this event could not be prepared."));
        assert_eq!(serde_json::to_value(&entry).unwrap()["detail"]["name"], "missing");
    });
}

#[test]
fn every_event_level_has_an_explicit_plain_label() {
    for (severity, label) in [(EventSeverity::Error, "Error"), (EventSeverity::Warn, "Warning"),
        (EventSeverity::Info, "Info"), (EventSeverity::Debug, "Debug")] {
        let mut facts = facts("nmae");
        facts.severity_override = Some(severity);
        let occurrence = EventOccurrence::new(facts).unwrap();
        let entry = LogEntry::new(&occurrence, None);
        assert!(entry.plain().starts_with(&format!("■ {label}:")));
        assert_eq!(entry.event().severity(), severity);
        if severity == EventSeverity::Debug {
            let color = entry.render(&biscuit_terminal::terminal::Terminal::new_optimistic(100));
            let (r, g, b) = renderable::color::Color::Tailwind(renderable::color::Tailwind::Gray500).to_rgb().unwrap();
            assert!(color.contains(&format!("38;2;{r};{g};{b}")), "{color:?}");
        }
    }
}
