//! Positive controls for the work counters that bound user-event template
//! preparation and HTML reference extraction. A counter that a refactor
//! disconnects would make every later zero-work assertion pass vacuously, so
//! each kind is shown to move for the work it names, through public APIs.
//!
//! Nextest runs each test in its own process, so the first call of a
//! process-wide cache inside a test is a real miss.

use darkmatter::markdown::reference::extract_document_references;
use darkmatter::user_events::Classification;
use darkmatter::user_events::catalog::{embedded_catalog, embedded_detail, embedded_sources};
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
    let detail = DetailDeclaration::parse("agent/exited", source).unwrap();
    assert_eq!(template_work(&snapshot().since(&before)), (0, 1, 0));
    assert!(detail.declaration().get("reason").is_some());
}

#[test]
fn an_embedded_detail_lookup_prepares_once_and_then_reuses_its_entry() {
    let code: Classification = "agent/exited".parse().unwrap();
    let before = snapshot();
    let first = embedded_detail(code).unwrap().expect("agent/exited declares its detail");
    let after_first = snapshot();
    let second = embedded_detail(code).unwrap().expect("agent/exited declares its detail");
    assert_eq!(template_work(&after_first.since(&before)), (0, 1, 0));
    assert_eq!(template_work(&snapshot().since(&after_first)), (0, 0, 0));
    assert!(std::ptr::eq(first, second));
}

#[test]
fn concurrent_first_lookups_prepare_one_complete_entry() {
    let code: Classification = "agent/exited".parse().unwrap();
    let before = snapshot();
    let barrier = std::sync::Barrier::new(8);
    let entries: Vec<_> = std::thread::scope(|scope| {
        let readers: Vec<_> = (0..8).map(|_| scope.spawn(|| {
            barrier.wait();
            embedded_detail(code).unwrap().expect("agent/exited declares its detail")
        })).collect();
        readers.into_iter().map(|reader| reader.join().unwrap()).collect()
    });
    assert_eq!(template_work(&snapshot().since(&before)), (0, 1, 0));
    for entry in &entries {
        assert!(std::ptr::eq(*entry, entries[0]));
        assert_eq!(entry.field_names().first().map(String::as_str), Some("reason"));
        assert!(entry.schema().query("reason").unwrap().is_some());
    }
}

#[test]
fn preparing_the_full_catalog_compiles_each_detail_and_facts_schema_once() {
    let templates = embedded_sources().len() as u64;
    let before = snapshot();
    for (prefix, _) in embedded_sources() {
        embedded_detail(prefix.parse().unwrap()).unwrap().unwrap();
    }
    let after_details = snapshot();
    assert_eq!(template_work(&after_details.since(&before)), (0, templates, 0));
    embedded_catalog().unwrap();
    // Example causes and `err.cause.detail` reads borrow the same entries.
    assert_eq!(template_work(&snapshot().since(&after_details)), (templates, 0, templates));
}

#[test]
fn a_supplied_source_never_fills_the_embedded_entry() {
    let source = shipped_source("agent/exited");
    PreparedTemplate::parse("agent/exited", source).unwrap();
    let before = snapshot();
    embedded_detail("agent/exited".parse().unwrap()).unwrap().unwrap();
    assert_eq!(template_work(&snapshot().since(&before)), (0, 1, 0));
}

#[test]
fn extracting_references_scans_html_once_and_text_without_html_never() {
    let before = snapshot();
    let set = extract_document_references("[Guide](./b.md) ![p](./p.png)\n\n<img src=\"./a.png\">\n\n<style>@import \"./s.css\";</style>\n");
    assert_eq!(snapshot().since(&before).get(Work::HtmlReferenceParse), 1);
    let targets: Vec<_> = set.records.iter().filter_map(|record| record.target.raw()).collect();
    assert_eq!(targets, ["./b.md", "./p.png", "./a.png", "./s.css"]);

    let before = snapshot();
    let set = extract_document_references("[Guide](./b.md) ![p](./p.png)\n");
    assert_eq!(snapshot().since(&before).get(Work::HtmlReferenceParse), 0);
    assert_eq!(set.records.len(), 2);
}

#[test]
fn text_with_no_tag_is_scanned_once_when_it_holds_an_angle_bracket() {
    let before = snapshot();
    // The scan finds no element, and its empty ranges must not be mistaken
    // for ranges not yet known.
    let set = extract_document_references("a < b [Guide](./b.md) ![p](./p.png)\n");
    assert_eq!(snapshot().since(&before).get(Work::HtmlReferenceParse), 1);
    assert_eq!(set.records.len(), 2);
}
