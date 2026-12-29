//! Every place in `the `darkmatter` library` that gives a diagnostic an authored line either
//! retains its captured site or is listed here with the reason it does not.
//! The engine, its rules, and its limits are documented in
//! `darkmatter/cli/tests/common/located_diagnostic_guard.rs`.

#[allow(clippy::duplicate_mod)]
#[path = "../../../cli/tests/common/located_diagnostic_guard.rs"]
mod engine;

use engine::{By, Entry};

const RD: &str = "markdown/compose/report_diagnostics.rs";
const REPORT: &str = "markdown/compose/context/report.rs";
const REGISTRATION: &str = "config/registration.rs";
const DOCUMENT_SCHEMA: &str = "user_events/document_schema.rs";
const CALL_PRECHECK: &str = "markdown/compose/call_precheck.rs";
const UNKNOWN_IDENTIFIERS: &str = "markdown/compose/unknown_identifiers.rs";
const EXPRESSION_DIAGNOSTICS: &str = "markdown/compose/expression/diagnostics.rs";

const ENTRIES: &[Entry] = &[
    no_site(
        REGISTRATION,
        "Refusal::classified",
        1,
        "a registration refusal holds its file and position only; the member text it was read from is not kept with it",
    ),
    no_site(
        REGISTRATION,
        "Refusal::with_error",
        2,
        "the refusal re-places a schema error, and each related site it carries, at its own file and position, and holds no text of those files",
    ),
    no_site(
        "user_events/presentation.rs",
        "source",
        1,
        "it converts a related row's published location into the row's link, and no template places a related site",
    ),
    no_site(
        "user_events/document.rs",
        "location",
        1,
        "it converts a position another listed construction built into the event's location and is given no source text",
    ),
    captured_by(
        DOCUMENT_SCHEMA,
        "ValidationProblemSite::from_supplier",
        1,
        (DOCUMENT_SCHEMA, "validation_problem_with_supplier"),
        "the caller sets the placed record's captured site from the same supplier when the supplier proves the text it wrote",
    ),
    no_site(
        DOCUMENT_SCHEMA,
        "normalization_records",
        1,
        "a heading structure issue carries a line number and a description, never the line it counted",
    ),
    captures("findings/presentation/entry.rs", "PlacedExcerpt::new", 1, "the place is the marked text of the excerpt cut from the captured site it is given"),
    captured_by(
        RD,
        "unidentified_warning_diagnostic",
        1,
        (REPORT, "ComposeWarning::at_authored"),
        "the record takes the warning's whole display, whose excerpt the warning set where it was placed (`at_authored`, or a producer's `with_excerpt`)",
    ),
    captures(RD, "reference_issue_unattached_diagnostic", 1, "attaches the reference's authored line as its locator read it"),
    no_site(
        RD,
        "registration_diagnostic",
        1,
        "a registration diagnostic carries a file, line, and column for itself and each related declaration, with no text",
    ),
    no_site(
        RD,
        "config_problem_source",
        1,
        "a configuration problem holds its file, line, and column, and the configuration text is not kept with it",
    ),
    captures(RD, "key_advice_diagnostic", 1, "captures the authored property from the loaded text the problem's position counts"),
    captures(RD, "failure_diagnostics", 3, "each located arm anchors its line in the loaded text or takes the authored property's captured site"),
    captures(RD, "located", 1, "returns the span's authored line beside its position"),
    captures(RD, "leaf_diagnostic", 2, "the frontmatter parse position and a fence found in the loaded text each set the excerpt from that text"),
    no_site(
        RD,
        "leaf_diagnostic",
        1,
        "a fence line the loaded text does not hold proves a line number only, so there is no line to retain",
    ),
    no_site(
        RD,
        "leaf_diagnostic",
        1,
        "a supplied section value is placed in its supplier's file, whose text this producer does not hold",
    ),
    captures(RD, "directive_source", 1, "takes the opener's line from the authored span that retained its loaded text"),
    captures(RD, "inclusion_site_source", 1, "copies the line the inclusion site retained when it was built"),
    captures(RD, "condition_source", 1, "sets the opener's line from the context's loaded text"),
    captured_by(
        RD,
        "shell_source",
        1,
        (RD, "shell_record"),
        "an expansion failure's record anchors the command's line in the context's loaded text",
    ),
    no_site(
        RD,
        "shell_source",
        1,
        "a shell-block command failure takes this position through `shell_block_source`, which is handed no line for it",
    ),
    captures(RD, "shell_block_source", 1, "takes the parse failure's line from the authored span that retained its loaded text"),
    no_site(
        RD,
        "list_record",
        1,
        "a related row naming where the list declares its schema file; a related site carries no text",
    ),
    no_site(
        RD,
        "slot_record",
        1,
        "the slot's proven span is published as a position and a range only; no line of the kept text is attached",
    ),
    captures(RD, "spread_operand_source", 1, "anchors the operand's line in the context's loaded text"),
    captures(RD, "parse_failure_source", 2, "the authored opener and a frontmatter key line each set the excerpt from the context's loaded text"),
    captures(RD, "WithAuthoredSource::capture_properties", 1, "the line is the captured frontmatter property's, set together with the capture"),
    no_site(
        REPORT,
        "ComposeWarning::from_invalid_trigger",
        1,
        "the position is in a trigger file, whose text the finding does not carry",
    ),
    captures(REPORT, "ComposeWarning::from_link_title", 1, "attaches the link's authored line from the location that retained its loaded text"),
    captured_by(
        REPORT,
        "ComposeWarning::undeclared_property",
        1,
        (UNKNOWN_IDENTIFIERS, "undeclared_warnings"),
        "its one caller attaches the line that proved the position",
    ),
    captured_by(
        REPORT,
        "ComposeWarning::schema_key_advice",
        1,
        (RD, "key_advice_diagnostic"),
        "the warning carries the record built in the same call, which captures the authored property",
    ),
    captures(REPORT, "ComposeWarning::at_authored", 1, "sets the excerpt from the authored span once the document is named"),
    captured_by(
        "markdown/compose/collection_blocks/analysis.rs",
        "recovered_source",
        1,
        (CALL_PRECHECK, "advisory_warnings"),
        "composition re-places the record in the loaded text and attaches that line; the editor reads only its code, message, and span",
    ),
    captured_by(
        EXPRESSION_DIAGNOSTICS,
        "ExpressionDiagnostic::at",
        1,
        (EXPRESSION_DIAGNOSTICS, "ExpressionDiagnostic::locate"),
        "`locate` and the call precheck attach the line beside it; `MarkdownError::call_diagnostic` uses the bare position only when the expression text is not found in its line, where no authored site is proven",
    ),
    captures(CALL_PRECHECK, "advisory_warnings", 1, "the line is re-proven in the loaded text and its excerpt attached in the same step"),
    captures(UNKNOWN_IDENTIFIERS, "undeclared_warnings", 1, "the occurrence takes the warning's display, which holds the line that proved the position"),
    captures("markdown/compose/member_sites.rs", "MemberCandidates::warnings", 1, "the occurrence takes the display of the warning the call precheck built with its excerpt"),
    captures("blast_radius/findings.rs", "entry_diagnostic", 1, "captures the YAML list item from the document text its caller holds, at the span the position counts"),
];

const fn captures(path: &'static str, item: &'static str, count: usize, how: &'static str) -> Entry {
    Entry::Captures { path, item, count, how }
}

const fn captured_by(
    path: &'static str,
    item: &'static str,
    count: usize,
    by: (&'static str, &'static str),
    how: &'static str,
) -> Entry {
    Entry::CapturedBy { path, item, count, by: By::Local { path: by.0, item: by.1 }, how }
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
