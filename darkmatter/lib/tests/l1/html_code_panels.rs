//! Highlighted code in HTML always has the panel its syntax colors were chosen
//! for: from the page's `.code-block` rule in a full document, and from the
//! block's own `style` attribute wherever no such rule accompanies it.

// `YamlBlock` is deprecated for new code, but its HTML is still public output.
#![allow(deprecated)]

use std::path::{Path, PathBuf};

use biscuit_terminal::output::{OutputTarget, render_output};
use biscuit_terminal::terminal::Terminal;
use chrono::Utc;
use darkmatter::findings::{
    Diagnostic, DiagnosticEntry, DiagnosticExcerpt, DiagnosticSource, FindingSink, Severity, Subject,
};
use darkmatter::layout::DarkmatterPage;
use darkmatter::markdown::{CodeBlock, Markdown, YamlBlock};
use darkmatter::user_events::catalog::EventOccurrence;
use darkmatter::user_events::presentation::LogEntry;
use darkmatter::user_events::source::{CapturedSite, CapturedSources};
use darkmatter::user_events::{EventDisposition, EventFacts, EventLocation, EventOrigin, EventSeverity};
use renderable::browser::BrowserRenderable;
use renderable::output::{OutputOptions, TerminalProfile, Width};
use serde_json::json;

const PANEL: &str = "<div class=\"code-block";

/// The `style` attribute of every code panel in `html`, `None` where absent.
fn panel_styles(html: &str) -> Vec<Option<&str>> {
    html.split(PANEL)
        .skip(1)
        .filter(|rest| !rest.starts_with("-title"))
        .map(|rest| {
            let tag = &rest[..rest.find('>').expect("a closed tag")];
            tag.split_once("style=\"").map(|(_, style)| style.trim_end_matches('"'))
        })
        .collect()
}

fn is_hex_color(value: &str) -> bool {
    value.len() == 7 && value.starts_with('#') && value[1..].chars().all(|ch| ch.is_ascii_hexdigit())
}

/// Every panel in `html`, and at least one, carries both of its colors.
fn assert_inline_panels(name: &str, html: &str) {
    let styles = panel_styles(html);
    assert!(!styles.is_empty(), "{name} draws highlighted code: {html}");
    for style in styles {
        let style = style.unwrap_or_else(|| panic!("{name}: a panel with no colors: {html}"));
        let (background, foreground) = style
            .strip_prefix("background-color: ")
            .and_then(|rest| rest.strip_suffix(';'))
            .and_then(|rest| rest.split_once("; color: "))
            .unwrap_or_else(|| panic!("{name}: {style}"));
        assert!(is_hex_color(background) && is_hex_color(foreground), "{name}: {style}");
        assert_ne!(background, foreground, "{name}");
    }
}

/// A finding on the middle line of a document, so its excerpt has context.
fn finding() -> Diagnostic {
    let text = "# Notes\n\nHello {{ upper( }} there\n\nThe end.\n";
    let file = PathBuf::from("doc.md");
    Diagnostic::projected("dm.test.code", Severity::Error, "failed", None)
        .with_source(DiagnosticSource::at(Some(file.clone()), 3, 7))
        .with_excerpt(DiagnosticExcerpt::at_offset(Some(file), text, text.find("{{").unwrap(), 3, 7))
}

/// A classified event whose shipped template places an excerpt.
fn classified() -> EventOccurrence {
    let source = "---\ntitle: demo\ninitialize:\n  - shell: echo\n---\nBody\n";
    let mut facts = EventFacts::new(
        "lifecycle/not-allowed/shell".parse().unwrap(),
        json!({"reason": "initialize_shell", "property": "initialize[0].shell", "action": "shell", "event": "initialize", "certain": true}),
        EventSeverity::Error,
        Utc::now(),
    )
    .unwrap();
    facts.origin = Some(EventOrigin::Author);
    facts.disposition = Some(EventDisposition::Correctable);
    facts.location = Some(EventLocation { file: "doc.md".into(), line: Some(4.try_into().unwrap()), column: None, section: None });
    let property = simplified_schema::PropertyPath::parse("initialize.0.shell").unwrap();
    let site = CapturedSite::frontmatter_property(Some(PathBuf::from("doc.md")), source.into(), &property).unwrap();
    EventOccurrence::new_with_source(facts, CapturedSources { primary: Some(site.into()), related: Vec::new() }).unwrap()
}

#[test]
fn every_fragment_and_report_carries_its_panel_colors() {
    let mut sink = FindingSink::new();
    let subject = sink.register_subject(Subject::document("doc.md", None));
    sink.push(subject, finding());
    let options = OutputOptions::new(Width::Unlimited, TerminalProfile::plain());
    let report = render_output(&sink.finish().presentation(), OutputTarget::Html, &options).unwrap().text;

    let numbered = CodeBlock::new("fn a() {}\n")
        .with_meta(CodeBlock::meta_from_fence("rust", Some("line-numbering=true title=\"T\"")).unwrap());
    for (name, html) in [
        ("finding report", report),
        ("DiagnosticEntry", DiagnosticEntry::new(&finding(), Some(Path::new(""))).render_html_fragment().render()),
        ("LogEntry", LogEntry::new(&classified(), None).render_html_fragment().render()),
        ("CodeBlock", CodeBlock::rust("fn a() {}\n").render_html_fragment().render()),
        ("numbered CodeBlock", numbered.render_html_fragment().render()),
        ("YamlBlock", YamlBlock::new("a: 1\n").unwrap().render_html_fragment().render()),
    ] {
        assert_inline_panels(name, &html);
    }
}

/// A panel's colors come from exactly one place, and an inline style never
/// competes with a page's stylesheet.
#[test]
fn a_page_colors_its_panels_from_one_place() {
    let md: Markdown = "```rust line-numbering=true\nfn a() {}\n```\n".into();
    let page = DarkmatterPage::new(&Terminal::new_optimistic(80));

    let body = page.render_to_browser(&md).unwrap();
    assert_inline_panels("undecorated body", &body);
    assert!(!body.contains("<style"), "{body}");

    // A prompted link needs a style of its own, which forces a wrapper.
    let prompted: Markdown =
        "[a](https://example.com '{ prompt: \"hint\" }')\n\n```rust\nfn a() {}\n```\n".into();
    let decorated = DarkmatterPage::new(&Terminal::new_optimistic(80)).with_max_width(40);
    for (name, html) in [
        ("document", page.render_to_browser_document(&md).unwrap()),
        ("as_html", md.as_html(Default::default()).unwrap()),
        ("decorated body", decorated.render_to_browser(&md).unwrap()),
        ("decorated document", decorated.render_to_browser_document(&md).unwrap()),
        ("feature-bearing body", page.render_to_browser(&prompted).unwrap()),
    ] {
        assert_eq!(panel_styles(&html), [None], "{name}: {html}");
        assert_eq!(html.matches(".code-block{background-color: #").count(), 1, "{name}: {html}");
        let rule = html.split(".code-block{").nth(1).unwrap().split('}').next().unwrap();
        assert!(rule.lines().any(|line| line.starts_with("color: #")), "{name}: {rule}");
    }
}
