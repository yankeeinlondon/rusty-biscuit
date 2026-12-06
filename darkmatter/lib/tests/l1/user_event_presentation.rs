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
        assert!(html.contains("<code>nmae</code>"), "{html}");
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
    // The guarded block reads the facts the shipped body reads, so the cut-down body declares nothing unread.
    let rich = format!("{}\n{{{{ err.detail.name }}}}\n\n::block when=\"err.detail.member\"\n{{{{ err.detail.member }}}} {{{{ err.detail.declared_type }}}} {{{{ err.detail.suggestion }}}} {{{{ err.detail.consequence }}}}\n::end-block\n\n- first\n- [help](https://example.com/help)\n\n```text\n{{{{ not_evaluated }}}}\n```\n", &source[..body_at]);
    let catalog = PreparedCatalog::parse([("interpolate/undefined-untyped", rich.as_str())]).unwrap();
    let name = "[click](https://evil.example) <b>bad</b> {{ read_file('secret') }}\u{1b}[31m";
    darkmatter::user_events::catalog::test_hooks::with_catalog(catalog, || {
        let mut rich_facts = facts(name);
        rich_facts.location = Some(EventLocation { file: "doc.md".into(), line: Some(4.try_into().unwrap()), column: Some(7.try_into().unwrap()), section: None });
        let occurrence = EventOccurrence::new(rich_facts).unwrap().with_evidence(DiagnosticDisplay {
            excerpt: Some(DiagnosticExcerpt::of_line(Some("doc.md".into()), "Hello {{ nmae }}", 4, Some(7), Some(6))), notes: vec!["proved note".into()],
            ..Default::default()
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
    let broken = source.replacen(title, "title: \"{{ err.detail.suggestion }}\"", 1);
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

#[test]
fn grouped_finding_reports_use_classified_frames_for_html_and_markdown() {
    use biscuit_terminal::output::{OutputTarget, render_output};
    use darkmatter::findings::{Diagnostic, FindingSink, Severity, Subject};
    let occurrence = EventOccurrence::new(facts("nmae")).unwrap();
    let mut record = Diagnostic::projected("test.adapter", Severity::Warning, "adapter summary", None);
    record.event = occurrence.into();
    let mut sink = FindingSink::new();
    let subject = sink.register_subject(Subject::document("doc.md", None));
    sink.push(subject, record);
    let report = sink.finish();
    let view = report.presentation();
    let options = OutputOptions::new(Width::Unlimited, TerminalProfile::plain());
    let html = render_output(&view, OutputTarget::Html, &options).unwrap().text;
    let markdown = render_output(&view, OutputTarget::Markdown, &options).unwrap().text;
    assert!(html.contains("status-block__header") && html.contains("status-block__body"), "{html}");
    assert!(html.contains("interpolate/undefined-untyped"), "{html}");
    assert!(markdown.contains("Undefined Variable: nmae"), "{markdown}");
    assert!(markdown.contains("A substitution reads"), "{markdown}");
}

#[test]
fn narrow_classified_headers_wrap_without_changing_the_record() {
    let occurrence = EventOccurrence::new(facts("missing value with Unicode 文 text")).unwrap();
    let entry = LogEntry::new(&occurrence, None).with_timestamps(true)
        .with_time_offset(FixedOffset::east_opt(0).unwrap());
    let term = biscuit_terminal::terminal::Terminal::from_output_options(&OutputOptions::new(Width::columns(60).unwrap(), TerminalProfile::plain()));
    let text = entry.render(&term);
    for line in text.lines() {
        assert!(biscuit_terminal::utils::block_constraint::visible_width(line) <= 60, "{line:?}");
    }
    assert!(text.contains("09:34:00 +00:00"), "{text}");
    assert!(text.contains("interpolate/undefined-untyped"), "{text}");
    assert_eq!(serde_json::to_value(&entry).unwrap(), serde_json::to_value(occurrence.finished().as_ref()).unwrap());
}

#[test]
fn anonymous_parse_evidence_keeps_its_line_without_a_serialized_file() {
    let original = "---\nphases: 5\nfindings:\n  - id: '@' magic lookup emits results\n---\n# Doc\n";
    let error = Markdown::try_from_content(original).unwrap_err();
    let records = darkmatter::markdown::compose::report_diagnostics::error_diagnostics(&error);
    let [record] = records.as_slice() else { panic!("{records:#?}") };
    let occurrence = record.event.occurrence().unwrap();
    let value = serde_json::to_value(record).unwrap();
    assert_eq!(value["code"], "frontmatter/malformed");
    assert!(value.get("location").is_none(), "anonymous input has no file: {value:#}");
    let text = LogEntry::new(occurrence, None).plain();
    assert!(text.contains("4 │   - id: '@' magic lookup emits results"), "{text}");
    assert!(text.contains('^'), "{text}");
}

/// A template's placed excerpts (`::code {{ err.location }}`) rendered from
/// the occurrence's captured source in every human view.
mod placed_excerpts {
    use super::*;
    use std::path::PathBuf;
    use darkmatter::findings::{Diagnostic, DiagnosticSource, Severity};
    use darkmatter::user_events::source::{CapturedSite, CapturedSources};
    use darkmatter::user_events::catalog::test_hooks::with_catalog;
    use simplified_schema::PropertyPath;

    const SHELL: &str = include_str!("../../../user-events/lifecycle/not-allowed/shell/event.md");
    /// Authored source holding fences, an expression, HTML, and a directive,
    /// all of which must stay literal wherever they are shown.
    const DOC: &str = "---\ntitle: demo\ninitialize:\n  - shell: \"echo {{ x }} <b>hi</b>\"\n    with: ::file secret.md\n---\nBody\n";
    const MARKED: &str = "  - shell: \"echo {{ x }} <b>hi</b>\"";

    fn shell_facts(file: &str, line: usize) -> EventFacts {
        let mut facts = EventFacts::new(
            "lifecycle/not-allowed/shell".parse().unwrap(),
            json!({"reason": "initialize_shell", "property": "initialize[0].shell", "action": "shell", "event": "initialize", "certain": true}),
            EventSeverity::Error,
            DateTime::parse_from_rfc3339("2026-11-30T09:34:00Z").unwrap().with_timezone(&Utc),
        ).unwrap();
        facts.origin = Some(EventOrigin::Author);
        facts.disposition = Some(EventDisposition::Correctable);
        facts.location = Some(EventLocation { file: file.into(), line: Some(line.try_into().unwrap()), column: None, section: None });
        facts
    }

    fn property(file: &str, source: &str, path: &str) -> Arc<CapturedSite> {
        Arc::new(CapturedSite::frontmatter_property(Some(PathBuf::from(file)), Arc::from(source), &PropertyPath::parse(path).unwrap()).unwrap())
    }

    fn primary(site: Arc<CapturedSite>) -> CapturedSources {
        CapturedSources { primary: Some(site), related: Vec::new() }
    }

    fn shell_occurrence() -> EventOccurrence {
        EventOccurrence::new_with_source(shell_facts("doc.md", 4), primary(property("doc.md", DOC, "initialize.0.shell"))).unwrap()
    }

    /// The shipped shell template with its placement line replaced.
    fn catalog_with(code_line: &str, extra: &str) -> PreparedCatalog {
        let body = SHELL.replace("::code {{ err.location }}", &format!("{extra}\n\n{code_line}\n\nAfter the excerpt."));
        PreparedCatalog::parse([("lifecycle/not-allowed/shell", body.as_str())]).unwrap()
    }

    /// The plain (a plain terminal's), Markdown, and HTML views, with each
    /// target's escapes undone so their text compares directly.
    fn views(entry: &LogEntry) -> [String; 3] {
        let html = entry.render_html_fragment().render()
            .replace("&quot;", "\"").replace("&#34;", "\"").replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&");
        [entry.plain(), unescape_markdown(&entry.markdown()), html]
    }

    fn unescape_markdown(markdown: &str) -> String {
        markdown.replace("&#32;", " ").replace("\\<", "<").replace("\\>", ">").replace("\\[", "[").replace("\\]", "]")
    }

    fn position(view: &str, needle: &str) -> usize {
        view.find(needle).unwrap_or_else(|| panic!("{needle:?} missing from:\n{view}"))
    }

    #[test]
    fn every_view_shows_the_same_prose_and_gutterless_excerpt_in_order() {
        let entry = LogEntry::new(&shell_occurrence(), None);
        for view in views(&entry) {
            let order = [
                "Initialization is shell-free",
                "Move the command to",
                "names that document",
                "doc.md:4",
                "title: demo",
                "initialize:",
                MARKED,
                "with: ::file secret.md",
            ];
            let positions: Vec<usize> = order.iter().map(|needle| position(&view, needle)).collect();
            assert!(positions.windows(2).all(|pair| pair[0] < pair[1]), "{order:?} out of order in:\n{view}");
            assert_eq!(view.matches("doc.md:4").count(), 1, "{view}");
            assert!(view.contains(&format!("▶ {MARKED}")), "{view}");
            assert!(view.contains(&format!("  {}", "  with: ::file secret.md")), "{view}");
            assert!(!view.contains("│"), "no line-number gutter: {view}");
            assert!(!view.contains("::code"), "{view}");
        }
        let plain = entry.plain();
        let excerpt: Vec<&str> = plain.lines().skip_while(|line| !line.contains("doc.md:4")).skip(1).take(5).collect();
        assert_eq!(excerpt, vec![
            "┃   title: demo",
            "┃   initialize:",
            &format!("┃ ▶ {MARKED}"),
            "┃       with: ::file secret.md",
            "┃   ---",
        ], "{plain}");
    }

    #[test]
    fn quoted_source_stays_literal_in_html() {
        let html = LogEntry::new(&shell_occurrence(), None).render_html_fragment().render();
        assert!(!html.contains("<b>hi</b>"), "{html}");
        assert!(html.contains("&lt;b&gt;hi&lt;/b&gt;"), "{html}");
        assert!(html.contains("{{ x }}"), "{html}");
    }

    #[test]
    fn the_record_and_message_carry_no_excerpt() {
        let occurrence = shell_occurrence();
        let event = occurrence.finished();
        assert!(event.plan().is_some_and(|plan| plan.places_excerpt()));
        let record = serde_json::to_string(&*event).unwrap();
        for text in ["::code", "title: demo", "<b>hi</b>", "\\u003cb\\u003e", "secret.md", "▶"] {
            assert!(!record.contains(text), "{text} in {record}");
            assert!(!event.message().contains(text), "{text} in {}", event.message());
        }
        assert_eq!(serde_json::to_value(LogEntry::new(&occurrence, None)).unwrap(), serde_json::to_value(&*event).unwrap());
    }

    #[test]
    fn a_placed_excerpt_replaces_the_legacy_one_line_excerpt() {
        let occurrence = shell_occurrence().with_evidence(DiagnosticDisplay {
            excerpt: Some(DiagnosticExcerpt::of_line(Some("doc.md".into()), MARKED, 4, Some(5), Some(4))),
            ..Default::default()
        });
        for view in views(&LogEntry::new(&occurrence, None)) {
            assert!(!view.contains("4 │"), "{view}");
            assert_eq!(view.matches(MARKED).count(), 1, "{view}");
            assert_eq!(view.matches("doc.md:4").count(), 1, "{view}");
        }
    }

    #[test]
    fn a_missing_site_places_nothing_and_keeps_the_location_link() {
        let occurrence = EventOccurrence::new(shell_facts("doc.md", 4)).unwrap().with_evidence(DiagnosticDisplay {
            excerpt: Some(DiagnosticExcerpt::of_line(Some("doc.md".into()), MARKED, 4, None, None)),
            ..Default::default()
        });
        let entry = LogEntry::new(&occurrence, None);
        for view in views(&entry) {
            assert_eq!(view.matches("doc.md:4").count(), 1, "{view}");
            assert!(!view.contains("▶"), "{view}");
            assert!(view.contains("Move the command"), "{view}");
        }
        // With no placement the legacy excerpt is still the entry's evidence.
        assert!(entry.plain().contains("4 │"), "{}", entry.plain());
    }

    #[test]
    fn a_moved_location_shows_no_excerpt_of_the_old_site() {
        let occurrence = EventOccurrence::new_with_source(shell_facts("doc.md", 9), primary(property("doc.md", DOC, "initialize.0.shell"))).unwrap();
        assert!(occurrence.source_for(darkmatter::user_events::source::ExcerptTarget::Primary).is_none());
        let plain = LogEntry::new(&occurrence, None).plain();
        assert!(!plain.contains(MARKED), "{plain}");
        assert!(plain.contains("doc.md:9"), "{plain}");
    }

    #[test]
    fn a_diagnostic_moved_after_capture_drops_its_frozen_quote() {
        with_catalog(catalog_with("::code {{ err.location }}", "You wrote `{{ template_value(err.location) }}`."), || {
            let mut record = Diagnostic::projected("lifecycle/not-allowed/shell", Severity::Error, "refused", None);
            record.source = Some(DiagnosticSource { file: Some("doc.md".into()), line: Some(4), column: None, section: None, inserted: false });
            record.event = shell_occurrence().into();
            assert!(record.event.finished().unwrap().message().contains("echo {{ x }}"));
            record.set_location(Some(DiagnosticSource { file: Some("doc.md".into()), line: Some(7), column: None, section: None, inserted: false }));
            let occurrence = record.event.occurrence().unwrap();
            assert_eq!(occurrence.facts().location.as_ref().unwrap().line, Some(7.try_into().unwrap()));
            assert!(occurrence.source_for(darkmatter::user_events::source::ExcerptTarget::Primary).is_none());
            let event = occurrence.finished();
            assert!(!event.message().contains("echo"), "{}", event.message());
            assert!(!LogEntry::new(occurrence, None).plain().contains(MARKED));
        });
    }

    #[test]
    fn a_related_placement_links_its_own_site_once_and_a_missing_one_places_nothing() {
        const OTHER: &str = "---\nshared:\n  value: 1\n---\n";
        with_catalog(catalog_with("::code {{ err.related[0] }}\n\n::code {{ err.related[1] }}\n\n::code {{ err.cause.location }}", ""), || {
            let mut facts = shell_facts("doc.md", 4);
            for (file, line) in [("other.md", 3), ("third.md", 5)] {
                facts.related.push(EventRelated {
                    location: EventLocation { file: file.into(), line: Some(line.try_into().unwrap()), column: None, section: None },
                    note: format!("declared in {file}"),
                });
            }
            let sources = CapturedSources {
                primary: Some(property("doc.md", DOC, "initialize.0.shell")),
                related: vec![Some(property("other.md", OTHER, "shared.value")), None],
            };
            let occurrence = EventOccurrence::new_with_source(facts, sources).unwrap();
            for view in views(&LogEntry::new(&occurrence, None)) {
                assert_eq!(view.matches("other.md:3").count(), 1, "{view}");
                assert!(view.contains("▶   value: 1"), "{view}");
                assert!(view.contains("declared in other.md"), "{view}");
                assert!(view.contains("third.md:5: declared in third.md"), "{view}");
                assert!(view.contains("doc.md:4"), "{view}");
                assert!(!view.contains(MARKED), "the primary site is not placed: {view}");
                assert!(position(&view, "▶   value: 1") < position(&view, "After the excerpt."), "{view}");
            }
        });
    }

    #[test]
    fn evidence_added_before_or_after_finishing_keeps_the_finished_record() {
        let cause = EventOccurrence::new(super::facts("cause")).unwrap();
        let occurrence = shell_occurrence().with_cause(cause);
        let later = property("doc.md", "---\ntitle: other\ninitialize:\n  - shell: later\n---\n", "initialize.0.shell");
        let display = DiagnosticDisplay { captured: Some(Arc::clone(&later)), ..Default::default() };
        let before = occurrence.clone().with_evidence(display.clone());
        let first = occurrence.finished();
        let after = occurrence.clone().with_evidence(display);
        for refined in [&before, &after] {
            let event = refined.finished();
            assert!(Arc::ptr_eq(&event, &first));
            assert_eq!(event.facts().at, first.facts().at);
            assert_eq!(refined.facts(), occurrence.facts());
            assert_eq!(event.cause, first.cause);
        }
        assert!(before.claim_terminal_delivery());
        assert!(!after.claim_terminal_delivery());
        assert!(!occurrence.claim_terminal_delivery());
        // The later capture is display evidence: the excerpt shows it, the
        // frozen quote does not change.
        assert!(LogEntry::new(&after, None).plain().contains("- shell: later"));
    }

    #[test]
    fn template_value_quotes_only_the_source_frozen_at_observation() {
        with_catalog(catalog_with("::code {{ err.location }}", "You wrote `{{ template_value(err.location) }}`."), || {
            let later = property("doc.md", "---\ntitle: other\ninitialize:\n  - shell: later\n---\n", "initialize.0.shell");
            let refined = shell_occurrence().with_evidence(DiagnosticDisplay { captured: Some(later), ..Default::default() });
            let message = refined.finished().message().to_string();
            assert!(message.contains("You wrote `\"echo {{ x }} <b>hi</b>\"`."), "{message}");
            assert!(!message.contains("`later`"), "{message}");
        });
    }

    #[test]
    fn a_retained_occurrence_renders_the_same_after_its_file_changes() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("doc.md");
        std::fs::write(&file, DOC).unwrap();
        let text: Arc<str> = Arc::from(std::fs::read_to_string(&file).unwrap());
        let occurrence = || {
            let site = CapturedSite::frontmatter_property(Some(file.clone()), Arc::clone(&text), &PropertyPath::parse("initialize.0.shell").unwrap()).unwrap();
            let name = biscuit_file::to_forward_slash_string(&file);
            EventOccurrence::new_with_source(shell_facts(&name, 4), primary(Arc::new(site))).unwrap()
        };
        let early = LogEntry::new(&occurrence(), Some(dir.path()));
        let before = views(&early);
        let retained = occurrence();
        std::fs::write(&file, "---\nchanged: true\n---\n").unwrap();
        let changed = views(&LogEntry::new(&retained, Some(dir.path())));
        std::fs::remove_file(&file).unwrap();
        let engines = darkmatter::effects::engine_build_count();
        let network = darkmatter::effects::network_attempt_count();
        let removed = occurrence();
        let after = views(&LogEntry::new(&removed, Some(dir.path())));
        assert_eq!(darkmatter::effects::engine_build_count(), engines);
        assert_eq!(darkmatter::effects::network_attempt_count(), network);
        assert_eq!(before, changed);
        assert_eq!(before, after);
        assert!(after[0].contains(MARKED), "{}", after[0]);
    }

    /// Template preparation and presentation hold no file or network reader:
    /// an excerpt is cut only from source the producer already captured.
    #[test]
    fn template_and_presentation_sources_never_read_files() {
        let sources: [(&str, &str); 9] = [
            ("template/completion.rs", include_str!("../../src/user_events/template/completion.rs")),
            ("template/directives.rs", include_str!("../../src/user_events/template/directives.rs")),
            ("template/expressions.rs", include_str!("../../src/user_events/template/expressions.rs")),
            ("template/mod.rs", include_str!("../../src/user_events/template/mod.rs")),
            ("template/schema.rs", include_str!("../../src/user_events/template/schema.rs")),
            ("template/usage.rs", include_str!("../../src/user_events/template/usage.rs")),
            ("source.rs", include_str!("../../src/user_events/source.rs")),
            ("presentation.rs", include_str!("../../src/user_events/presentation.rs")),
            ("../findings/presentation/entry.rs", include_str!("../../src/findings/presentation/entry.rs")),
        ];
        let listed: std::collections::BTreeSet<String> = std::fs::read_dir(biscuit_test_harness::manifest_dir!().join("src/user_events/template"))
            .unwrap().map(|entry| format!("template/{}", entry.unwrap().file_name().to_string_lossy())).collect();
        let guarded: std::collections::BTreeSet<String> = sources.iter().map(|(name, _)| name.to_string()).filter(|name| name.starts_with("template/")).collect();
        assert_eq!(listed, guarded, "a new template module must join this guard");
        for (name, text) in sources {
            for forbidden in ["std::fs", "File::open", "read_to_string", "fetch"] {
                assert!(!text.contains(forbidden), "{name} mentions {forbidden}");
            }
        }
    }
}
