//! Every place in ``dmls`` that gives a diagnostic an authored line either
//! retains its captured site or is listed here with the reason it does not.
//! The engine, its rules, and its limits are documented in
//! `darkmatter/cli/tests/common/located_diagnostic_guard.rs`.

#[allow(clippy::duplicate_mod)]
#[path = "../../../cli/tests/common/located_diagnostic_guard.rs"]
mod engine;

use engine::Entry;


const ENTRIES: &[Entry] = &[
    no_site(
        "overlay/sequence_states.rs",
        "Finding::diagnostic",
        1,
        "the site's span is published as a position for the primary and the related row; no line of the site's text is attached",
    ),
    captures("diagnostics/user_events.rs", "attach", 2, "the event location and the record's source share the excerpt cut from the open document at the range"),
    captures("diagnostics/document_events.rs", "project", 1, "a range start the source map places sets the excerpt from the open document"),
    no_site(
        "diagnostics/document_events.rs",
        "project",
        1,
        "a range start the source map cannot place proves a line and no column, so no site is cut",
    ),
    no_site(
        "diagnostics/document_events.rs",
        "project",
        1,
        "a related row may name another file, whose text is not held here; a related site carries no text",
    ),
    no_site(
        "diagnostics/yaml_document.rs",
        "category_source",
        1,
        "a namespace category site may be in an imported file, whose text is not held here; the event keeps the open document's excerpt only when the site is the diagnostic's own range",
    ),
    no_site(
        "diagnostics/frontmatter.rs",
        "invalid_trigger_diagnostic",
        1,
        "the position is in a closed trigger file, whose text the finding does not carry",
    ),
];

const fn captures(path: &'static str, item: &'static str, count: usize, how: &'static str) -> Entry {
    Entry::Captures { path, item, count, how }
}

const fn no_site(path: &'static str, item: &'static str, count: usize, reason: &'static str) -> Entry {
    Entry::NoSite { path, item, count, reason }
}

#[test]
fn every_located_diagnostic_retains_its_site_or_is_a_named_exception() {
    // Spelled for CI's test-input index, which does not count the `#[path]`
    // include above (`source-inputs` in Cargo.toml).
    let _ = include_str!("../../../cli/tests/common/located_diagnostic_guard.rs");
    let _ = include_str!("../../../cli/tests/common/source_scan.rs");
    engine::assert_accounted(&biscuit_test_harness::manifest_dir!().join("src"), ENTRIES);
}
