//! Positive controls for the work counters that bound user-event template
//! preparation and HTML reference extraction. A counter that a refactor
//! disconnects would make every later zero-work assertion pass vacuously, so
//! each kind is shown to move for the work it names, through public APIs.
//!
//! Nextest runs each test in its own process, so the first call of a
//! process-wide cache inside a test is a real miss.

use darkmatter::markdown::reference::extract_document_references;
use darkmatter::user_events::Classification;
use darkmatter::user_events::catalog::{embedded_detail, embedded_sources};
use darkmatter::user_events::template::{DetailDeclaration, PreparedTemplate};
use darkmatter::work_counters::{Work, WorkSnapshot, snapshot};

fn template_work(delta: &WorkSnapshot) -> (u64, u64, u64) {
    (
        delta.get(Work::UserEventFullPreparation),
        delta.get(Work::UserEventDetailPreparation),
        delta.get(Work::UserEventFactsPreparation),
    )
}

fn shipped_source(prefix: &str) -> &'static str {
    embedded_sources().iter().find(|(candidate, _)| *candidate == prefix).map(|(_, source)| *source)
        .unwrap_or_else(|| panic!("{prefix} is a shipped template"))
}

#[test]
fn a_full_template_parse_prepares_its_declaration_detail_and_facts_once() {
    // `agent/exited` declares no example cause, so no cause declaration is read.
    let source = shipped_source("agent/exited");
    let before = snapshot();
    let template = PreparedTemplate::parse("agent/exited", source).unwrap();
    assert_eq!(template_work(&snapshot().since(&before)), (1, 1, 1));
    assert_eq!(template.prefix(), "agent/exited");
}

#[test]
fn a_detail_only_parse_prepares_no_declaration_or_facts() {
    let source = shipped_source("agent/exited");
    let before = snapshot();
    let detail = DetailDeclaration::parse(source).unwrap();
    assert_eq!(template_work(&snapshot().since(&before)), (0, 1, 0));
    assert!(detail.declaration().get("reason").is_some());
}

#[test]
fn an_embedded_detail_lookup_prepares_once_and_then_reuses_its_entry() {
    let code: Classification = "agent/exited".parse().unwrap();
    let before = snapshot();
    let first = embedded_detail(code).expect("agent/exited declares its detail");
    let after_first = snapshot();
    let second = embedded_detail(code).expect("agent/exited declares its detail");
    assert_eq!(template_work(&after_first.since(&before)), (0, 1, 0));
    assert_eq!(template_work(&snapshot().since(&after_first)), (0, 0, 0));
    assert!(std::ptr::eq(first, second));
}

#[test]
fn extracting_references_from_html_parses_the_document_for_html_nodes() {
    let before = snapshot();
    let set = extract_document_references("[Guide](./b.md)\n\n<img src=\"./a.png\">\n");
    assert!(snapshot().since(&before).get(Work::HtmlReferenceParse) >= 1);
    assert!(set.records.iter().any(|record| record.target.raw() == Some("./a.png")));
}
