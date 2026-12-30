//! Highlighted code is readable where the reader's page gives it no help: the
//! browser-computed colors of report HTML and of an entry's fragment on a
//! white page, and of line numbers on a normal page.

use std::path::PathBuf;

use biscuit_browser_harness::{BrowserHarness, ChromeHarness, require_browser, wrap_fragment};
use biscuit_terminal::terminal::Terminal;
use darkmatter::findings::{
    Diagnostic, DiagnosticEntry, DiagnosticExcerpt, DiagnosticSource, ReferencePresentation, Severity,
};
use darkmatter::layout::DarkmatterPage;
use darkmatter::markdown::Markdown;
use darkmatter::markdown::compose::{ComposeOptions, ComposeRequest, RequestSnapshot};
use darkmatter::markdown::reference::ReferenceGraphOptions;
use darkmatter::markdown::reference::validate::ReferenceValidationOptions;
use renderable::browser::BrowserRenderable;
use renderable::output::{OutputOptions, TerminalProfile, Width};
use serial_test::serial;

const SOURCE: &str = "# Notes\n\nSee [guide](./missing.md) before running this tool.\n\nThe document ends here.\n";
const CONTEXT: &str = ".code-block--excerpt code > span";
const MARKED: &str = "mark.excerpt-highlight > span";

/// The channels of a computed color, which must be fully opaque: `rgba(…, 0)`
/// would otherwise read as black.
fn opaque(name: &str, value: &str) -> [f64; 3] {
    let channels = value
        .strip_prefix("rgb(")
        .and_then(|rest| rest.strip_suffix(')'))
        .unwrap_or_else(|| panic!("{name} must be an opaque color, not {value:?}"));
    let channels: Vec<f64> = channels.split(',').map(|channel| channel.trim().parse().expect("a channel")).collect();
    channels.try_into().expect("three channels")
}

/// The WCAG contrast ratio of two opaque colors.
fn contrast(a: [f64; 3], b: [f64; 3]) -> f64 {
    let luminance = |color: [f64; 3]| {
        let [r, g, b] = color.map(|channel| {
            let channel = channel / 255.0;
            if channel <= 0.040_45 { channel / 12.92 } else { ((channel + 0.055) / 1.055).powf(2.4) }
        });
        0.2126 * r + 0.7152 * g + 0.0722 * b
    };
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

async fn computed(harness: &mut ChromeHarness, selector: &str, property: &str) -> [f64; 3] {
    let value = harness.computed_style(selector, property).await.expect("computed style query");
    opaque(&format!("{selector} {property}"), &value)
}

/// `html` shows its excerpt's context on a panel, and its span on another.
async fn assert_readable_excerpt(html: &str) {
    let mut harness = ChromeHarness::new();
    harness.spawn().await.expect("spawn chrome");
    harness.render_html(html).await.expect("render html");

    let panel = computed(&mut harness, ".code-block--excerpt", "background-color").await;
    let context = computed(&mut harness, CONTEXT, "color").await;
    let ratio = contrast(context, panel);
    assert!(ratio >= 4.5, "context {context:?} on {panel:?}: {ratio:.2}");

    let highlight = computed(&mut harness, MARKED, "background-color").await;
    let marked = computed(&mut harness, MARKED, "color").await;
    let ratio = contrast(marked, highlight);
    assert_ne!(highlight, panel, "the span keeps its own background");
    assert!(ratio >= 3.5, "marked {marked:?} on {highlight:?}: {ratio:.2}");
    harness.shutdown().await;
}

#[tokio::test]
#[serial(browser)]
async fn browser_entry_fragment_is_readable_on_a_white_page() {
    if !require_browser() {
        return;
    }
    let file = PathBuf::from("doc.md");
    let record = Diagnostic::projected("dm.test.code", Severity::Error, "failed", None)
        .with_source(DiagnosticSource::at(Some(file.clone()), 3, 5))
        .with_excerpt(DiagnosticExcerpt::at_offset(Some(file), SOURCE, SOURCE.find("[guide]").unwrap(), 3, 5));
    let fragment = DiagnosticEntry::new(&record, None).render_html_fragment().render();
    assert_readable_excerpt(&wrap_fragment(&fragment, "#ffffff")).await;
}

#[tokio::test]
#[serial(browser)]
async fn browser_reference_report_excerpt_is_readable() {
    if !require_browser() {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("doc.md");
    std::fs::write(&path, SOURCE).unwrap();
    let request = ComposeRequest::prepare(ComposeOptions::new(), &RequestSnapshot::new(dir.path())).unwrap();
    let options = ReferenceValidationOptions::with_graph(ReferenceGraphOptions::with_compose(&request));
    let report = Markdown::try_from(path.as_path()).unwrap().validate_references(options).unwrap();
    let options = OutputOptions::new(Width::Unlimited, TerminalProfile::plain());
    let html = ReferencePresentation::new(report).render_html(&options).unwrap();
    assert_readable_excerpt(&html).await;
}

#[tokio::test]
#[serial(browser)]
async fn browser_line_numbers_are_readable_on_a_page_panel() {
    if !require_browser() {
        return;
    }
    let md: Markdown = "```rust line-numbering=true\nfn main() {}\n```\n".into();
    let html = DarkmatterPage::new(&Terminal::new_optimistic(80)).render_to_browser_document(&md).unwrap();
    let mut harness = ChromeHarness::new();
    harness.spawn().await.expect("spawn chrome");
    harness.render_html(&html).await.expect("render html");
    let panel = computed(&mut harness, ".code-block", "background-color").await;
    let number = computed(&mut harness, ".code-block .ln", "color").await;
    let ratio = contrast(number, panel);
    assert!(ratio >= 4.5, "line number {number:?} on {panel:?}: {ratio:.2}");
    harness.shutdown().await;
}
