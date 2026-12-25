//! The registered `blast-radius/*` events: each producer's code, typed
//! detail, finished message, and (for an authored finding) the YAML item it
//! is located at.

use std::path::{Path, PathBuf};

use darkmatter::blast_radius::{
    BlastRadiusError, DocumentRootReason, EntryFinding, EntrySide, EntrySite, GitObservationReason, IndexUnavailableReason,
    InvalidBaseReason, InvalidQueryReason, MalformedReason, SourceRange, SymbolCandidate, SymbolQueryError,
    UncheckableReason, entry_diagnostic, error_diagnostic, listing_invalid_diagnostic, symbol_error_diagnostic,
};
use darkmatter::findings::{Diagnostic, Severity};
use darkmatter::user_events::catalog::EventOccurrence;
use darkmatter::user_events::producer_contracts::check_occurrence;
use serde_json::{Value, json};

use crate::user_event_sentences::{assert_no_generated_sentence, assert_no_inner_sentence};

const FALLBACK: &str = "The message for this event could not be prepared.";

/// A document whose `blast-radius` list holds one item per line, from line 3.
const DOCUMENT: &str = "---\ntitle: Guide\nblast-radius:\n  - UserEvnt\n  - Event\n  - ./src/old.rs\n  - LegacyEvent\n  - src/**/*.rs#Event\n---\n\n# Guide\n";

fn document() -> PathBuf {
    std::env::temp_dir().join("blast-radius-events").join("guide.md")
}

/// The site of the list item whose text is `item`.
fn item<'a>(document: &'a Path, item: &str) -> EntrySite<'a> {
    let start = DOCUMENT.find(&format!("- {item}\n")).expect("the item is in the document");
    EntrySite { document, text: DOCUMENT, span: start..start + 2 + item.len() }
}

fn occurrence(diagnostic: &Diagnostic) -> &EventOccurrence {
    diagnostic.event.occurrence().unwrap_or_else(|| panic!("{} is classified", diagnostic.code))
}

/// The record's code, detail, and message agree with its occurrence, the
/// producer's claim holds, and the template prepared the message.
fn checked(producer: &str, diagnostic: &Diagnostic, code: &str, detail: Value) -> String {
    let occurrence = occurrence(diagnostic);
    assert_eq!(diagnostic.code, code);
    assert_eq!(occurrence.facts().classification.as_str(), code);
    assert_eq!(occurrence.facts().detail(), &detail);
    check_occurrence(producer, occurrence).unwrap_or_else(|mismatch| panic!("{code}: {mismatch}"));
    let event = occurrence.finished();
    assert_ne!(event.message(), FALLBACK, "{code}: the template did not prepare");
    assert_eq!(diagnostic.message, event.message());
    // Backticks a template builds with `+` are Markdown-escaped.
    event.message().replace('\\', "")
}

/// The record is located at `item`'s list marker, with the site captured.
fn assert_at(diagnostic: &Diagnostic, line: usize) {
    let source = diagnostic.source.as_ref().expect("located");
    assert_eq!((source.line, source.column), (Some(line), Some(3)), "{}", diagnostic.code);
    let location = occurrence(diagnostic).facts().location.as_ref().expect("event location");
    assert_eq!((location.line.map(usize::from), location.column.map(usize::from)), (Some(line), Some(3)));
    assert!(diagnostic.captured().is_some(), "{}: the authored item is captured", diagnostic.code);
}

#[test]
fn a_malformed_entry_names_its_reason() {
    let document = document();
    let diagnostic = entry_diagnostic(
        &item(&document, "src/**/*.rs#Event"),
        "src/**/*.rs#Event",
        None,
        EntryFinding::Malformed { reason: MalformedReason::FragmentOnGlob },
    );
    let message = checked(
        "darkmatter.blast_radius_entries",
        &diagnostic,
        "blast-radius/malformed-entry",
        json!({ "entry": "src/**/*.rs#Event", "reason": "fragment_on_glob" }),
    );
    assert!(message.contains("`path#Name` needs one literal file"), "{message}");
    assert_eq!(diagnostic.severity, Severity::Error);
    assert_at(&diagnostic, 8);
    assert_no_generated_sentence(occurrence(&diagnostic), &["fragment on glob"]);
}

#[test]
fn every_malformed_and_uncheckable_reason_has_its_own_wording() {
    let document = document();
    let site = item(&document, "UserEvnt");
    let mut messages = Vec::new();
    for reason in MalformedReason::ALL {
        let diagnostic = entry_diagnostic(&site, "UserEvnt", None, EntryFinding::Malformed { reason: *reason });
        messages.push(checked(
            "darkmatter.blast_radius_entries",
            &diagnostic,
            "blast-radius/malformed-entry",
            json!({ "entry": "UserEvnt", "reason": reason.as_str() }),
        ));
    }
    for reason in UncheckableReason::ALL {
        let diagnostic =
            entry_diagnostic(&site, "UserEvnt", Some("src/a.rs"), EntryFinding::Uncheckable { reason: *reason });
        messages.push(checked(
            "darkmatter.blast_radius_entries",
            &diagnostic,
            "blast-radius/uncheckable-entry",
            json!({ "entry": "UserEvnt", "path": "src/a.rs", "reason": reason.as_str() }),
        ));
        assert_eq!(diagnostic.severity, Severity::Warning);
    }
    let distinct: std::collections::BTreeSet<_> = messages.iter().collect();
    assert_eq!(distinct.len(), messages.len(), "each reason words its own message: {messages:#?}");
}

#[test]
fn a_missing_symbol_names_where_it_was_looked_up() {
    let document = document();
    let site = item(&document, "UserEvnt");
    let in_area = entry_diagnostic(&site, "UserEvnt", None, EntryFinding::MissingSymbol);
    let message =
        checked("darkmatter.blast_radius_entries", &in_area, "blast-radius/missing-symbol", json!({ "entry": "UserEvnt" }));
    assert!(message.contains("in the document's package area"), "{message}");
    assert_at(&in_area, 4);

    let in_file = entry_diagnostic(&site, "src/a.rs#UserEvnt", Some("src/a.rs"), EntryFinding::MissingSymbol);
    let message = checked(
        "darkmatter.blast_radius_entries",
        &in_file,
        "blast-radius/missing-symbol",
        json!({ "entry": "src/a.rs#UserEvnt", "path": "src/a.rs" }),
    );
    assert!(message.contains("in `src/a.rs`"), "{message}");
}

#[test]
fn an_ambiguous_symbol_lists_its_candidates_in_order() {
    let document = document();
    let candidates = vec![
        SymbolCandidate {
            qualified_name: "record::Event".into(),
            kind: "struct".into(),
            path: "lib/src/record.rs".into(),
            span: SourceRange { line: 12, column: 1, end_line: 20, end_column: 2 },
        },
        SymbolCandidate {
            qualified_name: "lifecycle::Event".into(),
            kind: "enum".into(),
            path: "lib/src/lifecycle.rs".into(),
            span: SourceRange { line: 40, column: 1, end_line: 52, end_column: 2 },
        },
    ];
    let diagnostic = entry_diagnostic(
        &item(&document, "Event"),
        "Event",
        None,
        EntryFinding::AmbiguousSymbol { side: EntrySide::Base, candidates },
    );
    let message = checked(
        "darkmatter.blast_radius_entries",
        &diagnostic,
        "blast-radius/ambiguous-symbol",
        json!({
            "entry": "Event",
            "side": "base",
            "candidates": [
                { "qualified_name": "record::Event", "kind": "struct", "path": "lib/src/record.rs",
                  "span": { "line": 12, "column": 1, "end_line": 20, "end_column": 2 } },
                { "qualified_name": "lifecycle::Event", "kind": "enum", "path": "lib/src/lifecycle.rs",
                  "span": { "line": 40, "column": 1, "end_line": 52, "end_column": 2 } },
            ],
        }),
    );
    assert!(message.contains("at the base"), "{message}");
    let first = message.find("`record::Event` (struct) in `lib/src/record.rs`").expect(&message);
    let second = message.find("`lifecycle::Event` (enum) in `lib/src/lifecycle.rs`").expect(&message);
    assert!(first < second, "{message}");
    assert_at(&diagnostic, 5);
}

#[test]
fn a_missing_path_and_an_outdated_entry_are_located_at_their_items() {
    let document = document();
    let missing = entry_diagnostic(
        &item(&document, "./src/old.rs"),
        "./src/old.rs",
        Some("docs/src/old.rs"),
        EntryFinding::MissingPath,
    );
    let message = checked(
        "darkmatter.blast_radius_entries",
        &missing,
        "blast-radius/missing-path",
        json!({ "entry": "./src/old.rs", "path": "docs/src/old.rs" }),
    );
    assert!(message.contains("matches no file"), "{message}");
    assert_at(&missing, 6);

    let outdated = entry_diagnostic(
        &item(&document, "LegacyEvent"),
        "LegacyEvent",
        Some("lib/src/legacy.rs"),
        EntryFinding::Outdated,
    );
    let message = checked(
        "darkmatter.blast_radius_entries",
        &outdated,
        "blast-radius/outdated-entry",
        json!({ "entry": "LegacyEvent", "path": "lib/src/legacy.rs", "side": "base" }),
    );
    assert!(message.contains("only at the base"), "{message}");
    assert_eq!(outdated.severity, Severity::Warning);
    assert_at(&outdated, 7);
}

#[test]
fn a_whole_field_finding_is_located_at_the_container() {
    let document = document();
    let start = DOCUMENT.find("blast-radius:").expect("the field");
    let site = EntrySite { document: &document, text: DOCUMENT, span: start..start + "blast-radius:".len() };
    let diagnostic = entry_diagnostic(&site, "Event", None, EntryFinding::Malformed { reason: MalformedReason::NotAList });
    let source = diagnostic.source.as_ref().expect("located");
    assert_eq!((source.line, source.column), (Some(3), Some(1)));
    assert!(diagnostic.captured().is_some());
}

#[test]
fn fatal_errors_send_their_typed_fields() {
    let cases = [
        (
            BlastRadiusError::NoCheckout { path: PathBuf::from("/tmp/notes") },
            json!({ "path": "/tmp/notes" }),
            "Run the report from inside a Git working tree",
        ),
        (
            BlastRadiusError::InvalidBase {
                requested: "release-2026".into(),
                reason: InvalidBaseReason::UnresolvedReference,
            },
            json!({ "requested": "release-2026", "reason": "unresolved_reference" }),
            "Supply an existing local ref",
        ),
        (
            BlastRadiusError::GitObservationFailed { reason: GitObservationReason::MergeConflicts },
            json!({ "reason": "merge_conflicts" }),
            "Resolve the conflicts",
        ),
        (
            BlastRadiusError::InvalidDocumentRoot { root: "./handbook".into(), reason: DocumentRootReason::NotFound },
            json!({ "root": "./handbook", "reason": "not_found" }),
            "it does not exist",
        ),
    ];
    for (error, detail, words) in cases {
        let diagnostic = error_diagnostic(&error);
        let message = checked("darkmatter.blast_radius_errors", &diagnostic, error.code(), detail);
        assert!(message.contains(words), "{}: {message}", error.code());
        assert_eq!(diagnostic.severity, Severity::Error);
        assert!(diagnostic.source.is_none(), "a call error has no authored site");
        assert_no_inner_sentence(&error, occurrence(&diagnostic), &[]);
    }
}

#[test]
fn every_invalid_base_reason_says_to_supply_an_existing_local_ref() {
    let reasons = [
        InvalidBaseReason::UnresolvedReference,
        InvalidBaseReason::NonCommitReference,
        InvalidBaseReason::NoUpstream,
        InvalidBaseReason::DetachedHead,
        InvalidBaseReason::UnbornHead,
        InvalidBaseReason::MissingBaseRef,
        InvalidBaseReason::BaseRefNotSymbolic,
        InvalidBaseReason::NoMergeBase,
        InvalidBaseReason::IncompleteHistory,
        InvalidBaseReason::MultipleMergeBases,
    ];
    let mut messages = std::collections::BTreeSet::new();
    for reason in reasons {
        let error = BlastRadiusError::InvalidBase { requested: "upstream".into(), reason };
        let diagnostic = error_diagnostic(&error);
        let message = checked(
            "darkmatter.blast_radius_errors",
            &diagnostic,
            "blast-radius/invalid-base",
            json!({ "requested": "upstream", "reason": reason.as_str() }),
        );
        assert!(message.contains("Supply an existing local ref"), "{message}");
        messages.insert(message);
    }
    assert_eq!(messages.len(), reasons.len(), "each reason words its own message");
}

#[test]
fn an_invalid_listing_keeps_an_unknown_token() {
    let diagnostic = listing_invalid_diagnostic(Some("darkmatter"), "missing_field", Some("/rust-suites/x/testcases"));
    let message = checked(
        "darkmatter.blast_radius_listing",
        &diagnostic,
        "blast-radius/listing-invalid",
        json!({ "launch_directory": "darkmatter", "reason": "missing_field", "location": "/rust-suites/x/testcases" }),
    );
    assert!(message.contains("a required field is missing at `/rust-suites/x/testcases`"), "{message}");

    let unknown = listing_invalid_diagnostic(None, "future_rule", None);
    let message = checked(
        "darkmatter.blast_radius_listing",
        &unknown,
        "blast-radius/listing-invalid",
        json!({ "reason": "future_rule" }),
    );
    assert!(message.contains("`future_rule`"), "{message}");
}

/// The location an author's lifecycle handler matches on serializes as the
/// public record.
#[test]
fn the_record_serializes_as_its_event() {
    let document = document();
    let diagnostic = entry_diagnostic(&item(&document, "UserEvnt"), "UserEvnt", None, EntryFinding::MissingSymbol);
    let record = serde_json::to_value(&diagnostic).expect("serializes");
    assert_eq!(record["code"], "blast-radius/missing-symbol");
    assert_eq!(record["detail"]["entry"], "UserEvnt");
    assert_eq!(record["location"]["line"], 4);
    assert_eq!(record["location"]["column"], 3);
}

#[test]
fn a_symbol_call_failure_names_its_query_and_reason() {
    let mut cases: Vec<(SymbolQueryError, Value, &str)> = InvalidQueryReason::ALL
        .iter()
        .map(|&reason| {
            let error = SymbolQueryError::InvalidQuery { query: "src/**#".into(), reason };
            (error, json!({ "query": "src/**#", "reason": reason.as_str() }), "Write a name glob")
        })
        .collect();
    cases.push((
        SymbolQueryError::IndexUnavailable { reason: IndexUnavailableReason::NoDatabasePath },
        json!({ "reason": "no_database_path" }),
        "no database location is configured",
    ));
    cases.push((
        SymbolQueryError::IndexUnavailable { reason: IndexUnavailableReason::OpenFailed },
        json!({ "reason": "open_failed" }),
        "could not be opened",
    ));
    let mut messages = std::collections::BTreeSet::new();
    for (error, detail, words) in cases {
        let diagnostic = symbol_error_diagnostic(&error);
        let message = checked("darkmatter.blast_radius_symbol_errors", &diagnostic, error.code(), detail);
        assert!(message.contains(words), "{}: {message}", error.code());
        assert_eq!(diagnostic.severity, Severity::Error);
        assert!(diagnostic.source.is_none(), "a call error has no authored site");
        assert_no_inner_sentence(&error, occurrence(&diagnostic), &[]);
        messages.insert(message);
    }
    assert_eq!(messages.len(), InvalidQueryReason::ALL.len() + 2, "each reason has its own sentence");
}
