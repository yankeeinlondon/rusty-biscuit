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
        assert!(plain.contains("┃ doc.md\n") && !plain.contains("doc.md:"), "{plain}");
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
    let rich = format!("{}\n{{{{ err.detail.name }}}}\n\n::block when=\"err.detail.member\"\n{{{{ err.detail.member }}}} {{{{ err.detail.declared_type }}}} {{{{ err.detail.suggestion }}}} {{{{ err.detail.consequence }}}}\n::end-block\n\n- first\n- [help](https://example.com/help)\n\n```text\n{{{{ not_evaluated }}}}\n```\n\n::code {{{{ err.location }}}}\n", &source[..body_at]);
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
        assert!(plain.contains("doc.md\n┃\n┃ ▶ Hello {{ nmae }}\n┃         ^"), "{plain}");
        assert!(!plain.contains("4 │"), "{plain}");
        assert!(!plain.contains('\u{1b}'));
        assert!(plain.contains("not_evaluated"));
    });
}

/// A message that cannot be prepared (a template that fails, or facts the
/// shipped template refuses) leaves the occurrence as its producer observed
/// it, and reports nothing about the preparation itself.
#[test]
fn failed_template_keeps_literal_fallback_and_original_severity() {
    const FALLBACK: &str = "The message for this event could not be prepared.";
    let source = include_str!("../../../user-events/interpolate/undefined-untyped/event.md");
    let title = source.lines().find(|line| line.starts_with("title:")).unwrap();
    let broken = source.replacen(title, "title: \"{{ err.detail.suggestion }}\"", 1);
    let assert_fallback = |detail: serde_json::Value| {
        let at = DateTime::parse_from_rfc3339("2026-11-30T09:34:00Z").unwrap().with_timezone(&Utc);
        let mut facts = EventFacts::new("interpolate/undefined-untyped".parse().unwrap(), detail.clone(), EventSeverity::Warn, at).unwrap();
        facts.origin = Some(EventOrigin::Author);
        facts.disposition = Some(EventDisposition::Correctable);
        let cause = EventOccurrence::new(self::facts("cause")).unwrap();
        let occurrence = EventOccurrence::new(facts).unwrap().with_cause(cause.clone());
        let entry = LogEntry::new(&occurrence, None);
        let event = entry.event();
        assert_eq!(event.severity(), EventSeverity::Warn);
        assert_eq!(event.facts().classification.as_str(), "interpolate/undefined-untyped");
        assert_eq!(event.facts().at, at);
        assert_eq!(event.title(), "interpolate/undefined-untyped");
        assert_eq!(event.message(), FALLBACK);
        assert_eq!(serde_json::to_value(&event.cause).unwrap()["code"], "interpolate/undefined-untyped");
        assert_eq!(serde_json::to_value(&event.cause).unwrap()["detail"]["name"], "cause");
        assert!(Arc::ptr_eq(event, &occurrence.finished()));
        let plain = entry.plain();
        assert!(plain.contains(FALLBACK), "{plain}");
        assert!(plain.starts_with("■ Warning: interpolate/undefined-untyped (interpolate/undefined-untyped)"), "{plain}");
        assert_eq!(plain.matches('■').count(), 1, "one entry, none about the template: {plain}");
        assert!(entry.render_html_fragment().render().contains(FALLBACK));
        let record = serde_json::to_value(&entry).unwrap();
        assert_eq!(record["code"], "interpolate/undefined-untyped");
        assert_eq!(record["severity"], "warn");
        assert_eq!(record["message"], FALLBACK);
        assert_eq!(record["detail"], detail);
        for text in [plain, record.to_string()] {
            assert!(!text.contains("schema/") && !text.contains("internal/"), "{text}");
        }
        assert!(occurrence.claim_terminal_delivery(), "rendering claims no delivery");
        assert!(!occurrence.claim_terminal_delivery());
    };
    let catalog = PreparedCatalog::parse([("interpolate/undefined-untyped", broken.as_str())]).unwrap();
    darkmatter::user_events::catalog::test_hooks::with_catalog(catalog, || assert_fallback(json!({"name": "missing"})));
    // The shipped template requires `name` and closes its detail.
    assert_fallback(json!({"name": "missing", "undeclared": true}));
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
    assert!(
        text.contains("(unnamed input)\n┃\n┃   phases: 5\n┃   findings:\n┃ ▶   - id: '@' magic lookup emits results\n┃               ^\n┃   ---"),
        "{text}"
    );
    assert!(!text.contains("4 │"), "{text}");
}

fn color_terminal(width: u32) -> biscuit_terminal::terminal::Terminal {
    let mut term = biscuit_terminal::terminal::Terminal::new_optimistic(width);
    term.color_depth = biscuit_terminal::discovery::detection::ColorDepth::TrueColor;
    term.osc_link_support = true;
    term
}

#[test]
fn each_severity_has_a_bold_title_an_italic_code_and_its_own_rail() {
    let mut rails = Vec::new();
    for (severity, label) in [
        (EventSeverity::Error, "Error"), (EventSeverity::Warn, "Warning"), (EventSeverity::Info, "Info"), (EventSeverity::Debug, "Debug"),
    ] {
        let occurrence = EventOccurrence::new(facts("nmae")).unwrap().with_severity(severity);
        let entry = LogEntry::new(&occurrence, None);
        assert!(entry.plain().starts_with(&format!("■ {label}: Undefined Variable: nmae (interpolate/undefined-untyped)\n┃\n")), "{}", entry.plain());
        let rendered = entry.render(&color_terminal(200));
        let header = rendered.lines().next().unwrap();
        let title = header.find(label).unwrap();
        let code = header.find("(interpolate/").unwrap();
        assert!(header[..title].contains("\u{1b}[1m"), "{header:?}");
        assert!(header[title..code].contains("\u{1b}[3m"), "{header:?}");
        let bar = rendered.lines().nth(1).unwrap();
        rails.push(bar[..bar.find('┃').expect("a rail")].to_string());
    }
    rails.sort();
    rails.dedup();
    assert_eq!(rails.len(), 4, "one color each, gray for debug: {rails:?}");
}

#[test]
fn a_wrapped_header_keeps_its_styles_and_an_unstyled_timestamp() {
    let occurrence = EventOccurrence::new(facts("a_rather_long_property_name")).unwrap();
    let entry = LogEntry::new(&occurrence, None).with_timestamps(true).with_time_offset(FixedOffset::west_opt(7 * 3600).unwrap());
    let rendered = entry.render(&color_terminal(44));
    let plain = biscuit_terminal::utils::escape_codes::strip_escape_codes(&rendered);
    let header: Vec<&str> = rendered.lines().zip(plain.lines()).take_while(|(_, text)| text.trim_end() != "┃").map(|(styled, _)| styled).collect();
    assert!(header.len() > 1, "the header wraps: {plain}");
    assert!(plain.lines().all(|line| line.chars().count() <= 44), "{plain}");
    let code = header.iter().find(|line| line.contains("(interpolate/undefined-untyped)")).expect("the code is never broken at its hyphen");
    assert!(code[..code.find("(interpolate").unwrap()].contains("\u{1b}[3m"), "{code:?}");
    for row in plain.lines().skip(1).take(header.len() - 1) {
        assert!(row.starts_with("  ") && !row.starts_with("   "), "a wrapped row starts under the title: {plain}");
    }
    let timed = header.iter().find(|line| line.contains("02:34:00")).expect("the timestamp's row");
    let before = &timed[..timed.find("02:34:00").unwrap()];
    let after_reset = before.rsplit("\u{1b}[0m").next().unwrap();
    assert!(!after_reset.contains("\u{1b}[1m"), "the timestamp is not bold: {timed:?}");
    assert!(before.rfind("\u{1b}[23m").or(before.rfind("\u{1b}[0m")) > before.rfind("\u{1b}[3m") || !before.contains("\u{1b}[3m"), "nor italic: {timed:?}");
}

#[test]
fn prose_links_and_code_are_drawn_while_quoted_data_stays_literal() {
    let source = include_str!("../../../user-events/interpolate/undefined-untyped/event.md");
    let body_at = source.find("\n---\n").unwrap() + 5;
    let body = format!(
        "{}\nRead [the guide](https://example.com/help) for `{{{{ err.detail.name }}}}`.\n\n::block when=\"err.detail.member\"\n{{{{ err.detail.member }}}} {{{{ err.detail.declared_type }}}} {{{{ err.detail.suggestion }}}} {{{{ err.detail.consequence }}}}\n::end-block\n",
        &source[..body_at],
    );
    let catalog = PreparedCatalog::parse([("interpolate/undefined-untyped", body.as_str())]).unwrap();
    darkmatter::user_events::catalog::test_hooks::with_catalog(catalog, || {
        let occurrence = EventOccurrence::new(facts("nmae")).unwrap().with_evidence(DiagnosticDisplay {
            notes: vec!["quoted **text** `x` [y](https://evil.example)".into()],
            ..Default::default()
        });
        let rendered = LogEntry::new(&occurrence, None).render(&color_terminal(200));
        assert!(rendered.contains("\u{1b}]8;;https://example.com/help\u{1b}\\"), "{rendered:?}");
        assert_eq!(rendered.matches("\u{1b}]8;").count(), 2, "only the prose link: {rendered:?}");
        let prose = rendered.lines().find(|line| line.contains("the guide")).unwrap();
        let code = prose.find("nmae").expect("the code span");
        assert!(prose[prose.find(" for ").unwrap()..code].contains("48;2;"), "a background behind the code: {prose:?}");
        assert!(!rendered.contains("\u{1b}[7m"), "no reverse video: {rendered:?}");
        assert!(rendered.contains("quoted **text** `x` [y](https://evil.example)"), "{rendered:?}");
    });
}

#[test]
fn a_location_names_its_file_and_the_portable_link_keeps_its_heading() {
    let file = std::env::temp_dir().join("log-entry-fixture").join("doc.md");
    let mut facts = facts("nmae");
    facts.location = Some(EventLocation {
        file: biscuit_file::to_forward_slash_string(&file), line: Some(12.try_into().unwrap()), column: Some(3.try_into().unwrap()), section: Some("set-up".into()),
    });
    let entry = LogEntry::new(&EventOccurrence::new(facts).unwrap(), file.parent());
    let terminal = entry.render(&color_terminal(200));
    let uri = url::Url::from_file_path(&file).unwrap();
    assert!(terminal.contains(&format!("\u{1b}]8;;{uri}\u{1b}\\")), "{terminal:?}");
    let (markdown, html) = (entry.markdown(), entry.render_html_fragment().render());
    assert!(markdown.contains("[doc.md](") && markdown.contains("doc.md#set-up"), "{markdown}");
    assert!(html.contains("doc.md#set-up\""), "{html}");
    for view in [terminal, markdown, html] {
        for position in ["line=", "column=", "heading=", "doc.md:12"] {
            assert!(!view.contains(position), "{position}: {view:?}");
        }
    }
    assert_eq!(serde_json::to_value(&entry).unwrap()["location"]["line"], 12, "the record keeps its position");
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
    /// target's escapes undone and the HTML's tags dropped, so their text
    /// compares directly.
    fn views(entry: &LogEntry) -> [String; 3] {
        let html = text_of(&entry.render_html_fragment().render())
            .replace("&quot;", "\"").replace("&#34;", "\"").replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&");
        [entry.plain(), unescape_markdown(&entry.markdown()), html]
    }

    fn text_of(html: &str) -> String {
        let mut inside = false;
        html.chars().filter(|&ch| {
            let shown = !inside && ch != '<';
            inside = if inside { ch != '>' } else { ch == '<' };
            shown
        }).collect()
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
                "doc.md",
                "title: demo",
                "initialize:",
                MARKED,
                "with: ::file secret.md",
            ];
            let positions: Vec<usize> = order.iter().map(|needle| position(&view, needle)).collect();
            assert!(positions.windows(2).all(|pair| pair[0] < pair[1]), "{order:?} out of order in:\n{view}");
            assert_eq!(view.matches("doc.md").count(), 1, "{view}");
            assert!(view.contains(&format!("  {}", "  with: ::file secret.md")), "{view}");
            assert!(!view.contains("│"), "no line-number gutter: {view}");
            assert!(!view.contains("::code"), "{view}");
        }
        let plain = entry.plain();
        let excerpt: Vec<&str> = plain.lines().skip_while(|line| !line.contains("doc.md")).skip(2).take(6).collect();
        assert_eq!(excerpt, vec![
            "┃   title: demo",
            "┃   initialize:",
            &format!("┃ ▶ {MARKED}"),
            &format!("┃       {}", "^".repeat("shell: \"echo {{ x }} <b>hi</b>\"".chars().count())),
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
            assert_eq!(view.matches("doc.md").count(), 1, "{view}");
        }
    }

    #[test]
    fn a_one_line_excerpt_fills_the_placement_when_no_site_was_captured() {
        let occurrence = EventOccurrence::new(shell_facts("doc.md", 4)).unwrap().with_evidence(DiagnosticDisplay {
            excerpt: Some(DiagnosticExcerpt::of_line(Some("doc.md".into()), MARKED, 4, None, None)),
            ..Default::default()
        });
        for view in views(&LogEntry::new(&occurrence, None)) {
            assert_eq!(view.matches("doc.md").count(), 1, "{view}");
            assert_eq!(view.matches(MARKED).count(), 1, "{view}");
            assert!(position(&view, "doc.md") < position(&view, MARKED), "{view}");
            assert!(!view.contains("4 │") && !view.contains("│"), "no line-number gutter: {view}");
            assert!(!view.contains("title: demo"), "a captured line has no context: {view}");
            assert!(view.contains("Move the command"), "{view}");
        }
    }

    #[test]
    fn no_excerpt_and_no_site_places_nothing_and_keeps_the_location_link() {
        let occurrence = EventOccurrence::new(shell_facts("doc.md", 4)).unwrap();
        for view in views(&LogEntry::new(&occurrence, None)) {
            assert_eq!(view.matches("doc.md").count(), 1, "{view}");
            assert!(!view.contains("▶") && !view.contains("│"), "{view}");
            assert!(!view.contains(MARKED), "{view}");
            assert!(view.contains("Initialization is shell-free"), "{view}");
            assert!(view.contains("Move the command"), "{view}");
        }
    }

    #[test]
    fn a_template_without_a_placement_shows_no_source_text() {
        let template = include_str!("../../../user-events/interpolate/not-allowed/event.md");
        assert!(!template.contains("::code"), "the template under test places no excerpt");
        let mut facts = EventFacts::new(
            "interpolate/not-allowed".parse().unwrap(),
            json!({"reason": "host_unavailable", "name": "agent.model", "host": "claudine", "certain": true}),
            EventSeverity::Warn,
            DateTime::parse_from_rfc3339("2026-11-30T09:35:00Z").unwrap().with_timezone(&Utc),
        ).unwrap();
        facts.origin = Some(EventOrigin::Caller);
        facts.disposition = Some(EventDisposition::Correctable);
        facts.location = Some(EventLocation { file: "doc.md".into(), line: Some(4.try_into().unwrap()), column: Some(5.try_into().unwrap()), section: None });
        let site = property("doc.md", DOC, "initialize.0.shell");
        let occurrence = EventOccurrence::new_with_source(facts, primary(Arc::clone(&site))).unwrap().with_evidence(DiagnosticDisplay {
            excerpt: Some(DiagnosticExcerpt::of_line(Some("doc.md".into()), MARKED, 4, Some(5), Some(4))),
            captured: Some(site),
            ..Default::default()
        });
        assert!(occurrence.source_for(darkmatter::user_events::source::ExcerptTarget::Primary).is_some(), "the source was available to place");
        assert!(!occurrence.finished().plan().is_some_and(|plan| plan.places_excerpt()));
        for view in views(&LogEntry::new(&occurrence, None)) {
            assert_eq!(view.matches("doc.md").count(), 1, "{view}");
            assert!(view.contains("which is not running this composition"), "{view}");
            assert!(!view.contains("echo") && !view.contains("title: demo"), "{view}");
            assert!(!view.contains("▶") && !view.contains("│"), "{view}");
        }
        let plain = LogEntry::new(&occurrence, None).plain();
        assert!(!plain.contains('^'), "{plain}");
    }

    #[test]
    fn a_record_hint_and_notes_never_reach_a_classified_entry() {
        const HINT: &str = "review the expression and the values it references";
        const NOTE: &str = "the enclosing directive was skipped";
        const LATE: &str = "a real run stops here";
        let mut record = Diagnostic::actionable("dm.expression.parse_failure", Severity::Error, "Expected an expression", HINT);
        record.notes.push(NOTE.into());
        record.source = Some(DiagnosticSource { file: Some("doc.md".into()), line: Some(3), column: Some(7), section: None, inserted: false });
        darkmatter::user_events::document::attach(&mut record, "expression/malformed",
            json!({"reason": "parse", "expression": "title +", "syntax": "unexpected_end", "expected": "expression"}), true);
        let record = record.with_note(LATE)
            .with_excerpt(Some(DiagnosticExcerpt::of_line(Some("doc.md".into()), "Hello {{ title + }}", 3, Some(7), Some(6))));
        let occurrence = record.event.occurrence().unwrap();
        assert!(occurrence.evidence().notes.is_empty(), "{:?}", occurrence.evidence().notes);
        let entry = LogEntry::new(occurrence, None);
        let published = serde_json::to_value(&entry).unwrap();
        assert_eq!(published, serde_json::to_value(&record).unwrap());
        assert_eq!(published["detail"], json!({"reason": "parse", "expression": "title +",
            "syntax": "unexpected_end", "expected": "expression", "certain": true}));
        for view in views(&entry) {
            assert!(view.contains("Complete it: an operator needs a value after it"), "{view}");
            assert!(view.contains("Hello {{ title + }}"), "{view}");
            for absent in [HINT, NOTE, LATE] {
                assert!(!view.contains(absent), "{absent} in:\n{view}");
            }
        }
        for absent in [HINT, NOTE, LATE] {
            assert!(!published.to_string().contains(absent), "{absent} in {published}");
        }
    }

    /// A body with two neighbors on each side of a malformed substitution,
    /// below frontmatter that must never be shown for it.
    const BODY_DOC: &str = "---\ntitle: demo\n---\nBefore one.\nBefore two.\nHello {{ title + }}\nAfter one.\nAfter two.\n";

    /// An `expression/malformed` record at the substitution of `source`,
    /// its excerpt anchored in that retained source.
    fn anchored_record(source: &Arc<str>) -> Diagnostic {
        let start = source.find("{{").unwrap();
        let mut record = Diagnostic::projected("dm.expression.parse_failure", Severity::Error, "Expected an expression", None);
        record.source = Some(DiagnosticSource { file: Some("doc.md".into()), line: Some(6), column: Some(7), section: None, inserted: false });
        darkmatter::user_events::document::attach(&mut record, "expression/malformed",
            json!({"reason": "parse", "expression": "title +", "syntax": "unexpected_end", "expected": "expression"}), true);
        record.with_excerpt(DiagnosticExcerpt::anchored(Some("doc.md".into()), source, start..start + "{{ title + }}".len(), 6, 7))
    }

    #[test]
    fn an_anchored_excerpt_shows_its_authored_neighbors_in_every_view_and_shares_its_source() {
        let source: Arc<str> = Arc::from(BODY_DOC);
        let record = anchored_record(&source);
        let occurrence = record.event.occurrence().unwrap();
        let site = occurrence.source_for(darkmatter::user_events::source::ExcerptTarget::Primary).expect("the retained site");
        assert!(Arc::ptr_eq(site.source(), &source), "the document is shared, not copied per finding");
        assert_eq!(site.region(), BODY_DOC.find("Before one.").unwrap()..BODY_DOC.len(), "a body site's region excludes the frontmatter");
        let entry = LogEntry::new(occurrence, None);
        for view in views(&entry) {
            let shown: Vec<usize> = ["Before one.", "Before two.", "Hello {{ title + }}", "After one.", "After two."]
                .iter().map(|line| position(&view, line)).collect();
            assert!(shown.is_sorted(), "{view}");
            assert!(!view.contains("title: demo"), "{view}");
            assert_eq!(view.matches("doc.md").count(), 1, "{view}");
        }
        assert!(entry.plain().contains("┃   Before two.\n┃ ▶ Hello {{ title + }}\n┃         ^^^^^^^^^^^^^\n┃   After one."), "{}", entry.plain());
        let message = occurrence.finished().message().to_string();
        assert!(!message.contains("Before two.") && !message.contains("After one."), "{message}");
        assert!(!serde_json::to_string(&entry).unwrap().contains("Before two."));
    }

    #[test]
    fn a_one_line_capture_still_shows_only_its_line() {
        let line = DiagnosticExcerpt::of_line(Some("doc.md".into()), "Hello {{ title + }}", 6, Some(7), Some(6));
        assert!(line.site().is_none(), "a producer holding one line retains no site");
        let source: Arc<str> = Arc::from(BODY_DOC);
        let record = anchored_record(&source).with_excerpt(Some(line));
        let plain = LogEntry::new(record.event.occurrence().unwrap(), None).plain();
        assert!(plain.contains("▶ Hello {{ title + }}"), "{plain}");
        assert!(!plain.contains("Before two.") && !plain.contains("After one."), "{plain}");
    }

    #[test]
    fn a_retained_site_is_dropped_when_its_record_moves_or_names_inserted_text() {
        let source: Arc<str> = Arc::from(BODY_DOC);
        let moved = |line, inserted| {
            let mut record = anchored_record(&source);
            let excerpt = record.display.excerpt.clone();
            record.set_location(Some(DiagnosticSource { file: Some("doc.md".into()), line: Some(line), column: Some(7), section: None, inserted }));
            // A holder that restores the old line cannot restore its claim.
            record.with_excerpt(excerpt)
        };
        for (line, inserted, why) in [(8, false, "moved to another line"), (6, true, "names inserted text")] {
            let record = moved(line, inserted);
            let occurrence = record.event.occurrence().unwrap();
            assert!(occurrence.source_for(darkmatter::user_events::source::ExcerptTarget::Primary).is_none(), "{why}");
            let plain = LogEntry::new(occurrence, None).plain();
            assert!(!plain.contains("Before two.") && !plain.contains("▶"), "{why}:\n{plain}");
        }
    }

    #[test]
    fn an_anchor_on_another_line_than_its_record_retains_nothing() {
        let source: Arc<str> = Arc::from(BODY_DOC);
        let start = source.find("{{").unwrap();
        assert!(DiagnosticExcerpt::anchored(Some("doc.md".into()), &source, start..start + 2, 6, 7).unwrap().site().is_some());
        let wrong = DiagnosticExcerpt::anchored(Some("doc.md".into()), &source, start..start + 2, 9, 7).unwrap();
        assert!(wrong.site().is_none(), "a site that does not start on the claimed line is not retained");
    }

    #[test]
    fn a_moved_location_shows_no_excerpt_of_the_old_site() {
        let occurrence = EventOccurrence::new_with_source(shell_facts("doc.md", 9), primary(property("doc.md", DOC, "initialize.0.shell"))).unwrap();
        assert!(occurrence.source_for(darkmatter::user_events::source::ExcerptTarget::Primary).is_none());
        let plain = LogEntry::new(&occurrence, None).plain();
        assert!(!plain.contains(MARKED), "{plain}");
        assert!(plain.contains("┃ doc.md"), "{plain}");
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
                assert_eq!(view.matches("other.md").count(), 2, "{view}");
                assert!(view.contains("  value: 1"), "{view}");
                assert!(view.contains("declared in other.md"), "{view}");
                assert!(view.contains("third.md: declared in third.md"), "{view}");
                assert!(view.contains("doc.md"), "{view}");
                assert!(!view.contains(MARKED), "the primary site is not placed: {view}");
                assert!(position(&view, "  value: 1") < position(&view, "After the excerpt."), "{view}");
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
