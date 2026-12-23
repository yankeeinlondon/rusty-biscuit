//! Every place in the `claudine` binary that gives a diagnostic an authored line either
//! retains its captured site or is listed here with the reason it does not.
//! The engine, its rules, and its limits are documented in
//! `darkmatter/cli/tests/common/located_diagnostic_guard.rs`.

#[allow(clippy::duplicate_mod)]
#[path = "../../../../darkmatter/cli/tests/common/located_diagnostic_guard.rs"]
mod engine;

use engine::{By, Entry};

const CHECK: &str = "commands/document_check/mod.rs";
const POSITIONS: &str = "commands/document_check/positions.rs";
const PREVIEW: &str = "commands/document_check/preview.rs";

const ENTRIES: &[Entry] = &[
    Entry::CapturedBy {
        path: "commands/document_check/keys.rs",
        item: "verdicts",
        count: 1,
        by: By::Local { path: POSITIONS, item: "Check::retain_schema_keys" },
        how: "the key's property is registered by file, line, and column and filled into the row when the report is finished",
    },
    no_site(
        "commands/document_check/keys.rs",
        "verdicts",
        1,
        "a key problem with no column is published at its line or file alone; the check's excerpt registry is keyed by file, line, and column and cannot hold one",
    ),
    captures(CHECK, "Check::push_error_context", 1, "a blacklisted command whose opener discovery proved takes the excerpt of that authored span"),
    no_site(
        CHECK,
        "Check::push_error_context",
        1,
        "a blacklisted command whose opener was not proved carries its file and a line number and no column or authored span",
    ),
    no_site(
        CHECK,
        "Check::push_error_context",
        1,
        "a sequence error's related site is published as the position of a related row, which carries no text",
    ),
    captures(CHECK, "Check::authored_read_source", 1, "the read's property is located in held text, which registers its excerpt for the report"),
    no_site(
        CHECK,
        "config_source",
        2,
        "a `ConfigProblem` holds its file, line, and column; the configuration text is not kept with it",
    ),
    captures(POSITIONS, "Check::locate_path", 1, "the located position registers its excerpt for the report"),
    captures(POSITIONS, "Check::locate_schema_pointer", 1, "the located position registers its excerpt for the report"),
    captures(
        POSITIONS,
        "Check::carried_position",
        1,
        "the line the raising layer cut, else the line of text the check already holds, is registered at the carried position",
    ),
    captures(PREVIEW, "Check::push_empty_body", 1, "an empty body's cause supplies its authored excerpt with its position"),
    no_site(
        PREVIEW,
        "Check::push_empty_body",
        1,
        "an inline prompt written in frontmatter carries its line and column and no text",
    ),
    // The refusals that carry their origins as related rows, in a dry run.
    no_site(
        "commands/document_check/selection.rs",
        "Check::push_launch_refusal",
        1,
        "the document key that supplied a refused launch setting is a `SettingOrigin::Document` (file, key, line, column, no text); the `session/conflict`, `agent/unsupported`, and `agent/missing` templates place no source",
    ),
    captures(
        "commands/wrap/harness_orch/loop_control.rs",
        "prepare_harness_plan_phase",
        1,
        "each audited command's record takes its line anchored in the retained prompt text",
    ),
    // The initialized reread.
    link_only(
        "commands/compose/prep.rs",
        "run_staged_single",
        "&bootstrap.resolved_path, None)",
        "a dropped optional found on the reread after `initialize` is reported with no source text, because `initialize` may have rewritten the document; the warning names the file alone",
    ),
];

const fn captures(path: &'static str, item: &'static str, count: usize, how: &'static str) -> Entry {
    Entry::Captures { path, item, count, how }
}

const fn no_site(path: &'static str, item: &'static str, count: usize, reason: &'static str) -> Entry {
    Entry::NoSite { path, item, count, reason }
}

const fn link_only(path: &'static str, item: &'static str, anchor: &'static str, reason: &'static str) -> Entry {
    Entry::LinkOnly { path, item, anchor, reason }
}

#[test]
fn every_located_diagnostic_retains_its_site_or_is_a_named_exception() {
    // Spelled for CI's test-input index, which does not count the `#[path]`
    // include above (`source-inputs` in Cargo.toml).
    let _ = include_str!("../../../../darkmatter/cli/tests/common/located_diagnostic_guard.rs");
    let _ = include_str!("../../../../darkmatter/cli/tests/common/source_scan.rs");
    engine::assert_accounted(&biscuit_test_harness::manifest_dir!().join("src"), ENTRIES);
}
