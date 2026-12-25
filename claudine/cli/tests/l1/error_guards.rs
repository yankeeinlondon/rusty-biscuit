//! Regression enforcement for Claudine's diagnostic contract — the three
//! guards of error-propagation Phase 6 (D2, D7, D8).
//!
//! Each guard exists because a property the feature relies on is *not*
//! enforceable by the type system:
//!
//! - **D2 — registry parity.** Stable Rust cannot upcast `&dyn Error` to
//!   `&dyn Diagnostic`, so `as_diagnostic` is a hand-authored downcast list.
//!   Nothing makes it exhaustive except [`registry_lists_every_diagnostic_impl`],
//!   which re-derives the truth from the sources. A fourth `impl Diagnostic`
//!   landing unregistered is exactly the motivating incident.
//! - **D7 — catalog parity.** A registered code promises a catalog-shaped
//!   `detail` object. `serde_json` will happily insert an undeclared key or
//!   return a top-level `null`, and every downstream `err.detail.*` lookup then
//!   silently reads wrong.
//! - **D8 — lossy boundaries.** A typed error collapsed to prose still compiles
//!   and still prints something plausible. Only a scan can see it. The same
//!   applies one step later: a `DiagnosticSnapshot` exists so an identity can
//!   cross a boundary no error value survives, and lifting `snapshot.message`
//!   back into an `eyre!` string erases it a second time at the last place that
//!   still had the facets (`snapshot_re_erasure`).
//!
//! `just lint-transport` runs the D8 guard; `just test` runs all three.
//!
//! Exceptions live in [`ALLOWLIST_FILE`], keyed to an enclosing symbol and
//! carrying a written reason. See
//! `claudine/features/2026-07-13-error-propogation/spec.md` §D2, §D7, §D8.
//!
//! ## Why the source-backed guards share one test
//!
//! Twelve of these guards read the same `syn` parse of `lib/src`, `cli/src` and
//! `contract/src`. `scan_production_sources`'s `OnceLock` is process-local and
//! nextest runs every test in its own process, so under nextest each of the
//! twelve paid the whole ~1.7 s parse: 20.2 s of summed duration for one scan's
//! worth of work. They are therefore evaluated as named arms of the single
//! passive corpus test [`production_sources_pass_every_scan_backed_guard`],
//! which scans once and reports *every* failing arm by the name it used to
//! carry. New source-backed regressions extend [`SCAN_GUARDS`] rather than
//! adding a thirteenth rescanning process.
//!
//! The six guards that need no production scan stay independently selectable —
//! four of them are the arms that prove the scanner is not blind, and merging
//! those into the corpus test would make the corpus test its own witness.

mod sequence_scope;
mod source_scan;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs;

use claudine::diagnostics::{CODES, DiagnosticSnapshot, DiagnosticSnapshotExt, code_spec};
use serde::Deserialize;
use serde_json::Value;

use source_scan::{
    BoxedError, Finding, ScanResult, Shape, area_root, discovery_registry, scan_production_sources,
};

/// Area-relative path of the D8 exception list.
const ALLOWLIST_FILE: &str = "cli/tests/l1/error_guards/transport-allow.toml";

// ---------------------------------------------------------------------------
// The allowlist
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
struct Allowlist {
    #[serde(default)]
    allow: Vec<AllowEntry>,
}

/// One exception, tied to the symbol that owns it.
///
/// The predecessor grep guard matched on a *trimmed source line*, so an entry
/// added for one file silently suppressed an identical line in every other file.
/// Keying on `(shape, file, symbol)` is what makes an exception mean "this
/// boundary, for this reason".
#[derive(Debug, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
struct AllowEntry {
    shape: String,
    file: String,
    symbol: String,
    /// The workstream that owns this exception, mirroring the
    /// grandfather-with-burn-down convention of `dispatch_inventory.rs`.
    /// `retained` marks a permanent exception; anything else is a burn-down
    /// bucket some future feature closes.
    tag: String,
    /// Why the typed cause does not survive here. Required, and required to be
    /// substantive — an exception without a rationale is a silent regression.
    reason: String,
}

impl AllowEntry {
    fn covers(&self, finding: &Finding) -> bool {
        self.shape == finding.shape.as_str()
            && self.file == finding.file
            && self.symbol == finding.symbol
    }
}

fn load_allowlist() -> Vec<AllowEntry> {
    let path = area_root().join(ALLOWLIST_FILE);
    let text = fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("failed to read {ALLOWLIST_FILE}: {error}"));
    let parsed: Allowlist = toml::from_str(&text)
        .unwrap_or_else(|error| panic!("failed to parse {ALLOWLIST_FILE}: {error}"));
    parsed.allow
}

fn describe(findings: &[&Finding]) -> String {
    let mut out = String::new();
    for finding in findings {
        let _ = writeln!(
            out,
            "  [{}] {}:{} in `{}`\n      {}",
            finding.shape, finding.file, finding.line, finding.symbol, finding.evidence
        );
    }
    out
}

// ---------------------------------------------------------------------------
// The shared production-source scan
// ---------------------------------------------------------------------------

/// A guard that answers a question about the production sources.
///
/// The name is the identity a failure is reported under; it is the test name
/// each arm carried before they were merged onto one scan, so a failure message
/// still points at a single contract.
type ScanGuard = (&'static str, fn(&ScanResult) -> Result<(), String>);

/// Every guard that reads the production-source scan, in the order the failure
/// report lists them.
const SCAN_GUARDS: &[ScanGuard] = &[
    // D8 — lossy boundaries
    (
        "no_unallowlisted_typed_error_collapses",
        no_unallowlisted_typed_error_collapses,
    ),
    (
        "every_allowlist_entry_still_matches_a_live_site",
        every_allowlist_entry_still_matches_a_live_site,
    ),
    // D2 — source parity with the discovery registry
    (
        "registry_lists_every_diagnostic_impl",
        registry_lists_every_diagnostic_impl,
    ),
    (
        "every_diagnostic_impl_also_implements_block_error",
        every_diagnostic_impl_also_implements_block_error,
    ),
    (
        "the_scan_finds_the_diagnostic_impls_known_to_exist",
        the_scan_finds_the_diagnostic_impls_known_to_exist,
    ),
    // D-13 — reachability through a `Box`
    (
        "no_registered_diagnostic_is_reachable_only_through_a_box",
        no_registered_diagnostic_is_reachable_only_through_a_box,
    ),
    (
        "every_boxed_allowlist_entry_still_matches_a_live_site",
        every_boxed_allowlist_entry_still_matches_a_live_site,
    ),
    (
        "the_boxed_scan_finds_the_sites_known_to_exist",
        the_boxed_scan_finds_the_sites_known_to_exist,
    ),
    // D7 — catalog parity
    (
        "every_code_a_diagnostic_claims_is_a_registered_code",
        every_code_a_diagnostic_claims_is_a_registered_code,
    ),
    (
        "detail_projections_write_only_declared_keys",
        detail_projections_write_only_declared_keys,
    ),
    (
        "a_diagnostic_claiming_a_registered_code_projects_a_detail",
        a_diagnostic_claiming_a_registered_code_projects_a_detail,
    ),
    (
        "the_corpus_covers_every_code_a_diagnostic_can_return",
        the_corpus_covers_every_code_a_diagnostic_can_return,
    ),
];

/// Run every arm of [`SCAN_GUARDS`] against `scan`, collecting all failures
/// rather than stopping at the first — a run that repairs one collapse should
/// see the other eleven answers in the same report.
fn evaluate_scan_guards(scan: &ScanResult) -> Vec<(&'static str, String)> {
    SCAN_GUARDS
        .iter()
        .filter_map(|(name, guard)| guard(scan).err().map(|failure| (*name, failure)))
        .collect()
}

#[test]
fn production_sources_pass_every_scan_backed_guard() {
    let failures = evaluate_scan_guards(scan_production_sources());

    let rendered: Vec<String> = failures
        .iter()
        .map(|(name, failure)| format!("── {name}\n{failure}"))
        .collect();

    assert!(
        failures.is_empty(),
        "{} of {} source-backed diagnostic guard(s) failed:\n\n{}",
        failures.len(),
        SCAN_GUARDS.len(),
        rendered.join("\n\n")
    );
}

/// The scan skips only code that no shipped build compiles; a gate that also
/// selects a platform or an ordinary feature keeps its item in scope.
#[test]
fn the_scan_skips_only_items_gated_to_a_test_build() {
    let collapse = r#"fn report_macro(snapshot: &DiagnosticSnapshot) -> Report {
        eyre!("launch detection failed: {}", snapshot.message)
    }"#;
    for (gate, skipped) in [
        ("#[cfg(test)]", true),
        (r#"#[cfg(feature = "test-fixtures")]"#, true),
        (r#"#[cfg(all(unix, feature = "terminal-tests"))]"#, true),
        ("#[cfg(any(test, unix))]", false),
        (r#"#[cfg(feature = "attestation")]"#, false),
        ("#[cfg(not(test))]", false),
        ("#[cfg_attr(test, allow(dead_code))]", false),
    ] {
        let scan = source_scan::scan_text("lib/src/fixture.rs", &format!("{gate}\n{collapse}"));
        assert_eq!(
            scan.findings.is_empty(),
            skipped,
            "`{gate}` must {} the planted collapse",
            if skipped { "skip" } else { "scan" }
        );
    }
}

#[test]
fn a_failing_scan_backed_guard_is_reported_under_its_own_name() {
    // Non-vacuity for the merge itself. `production_sources_pass_every_scan_backed_guard`
    // is one test standing in for twelve, so an aggregator that swallowed a
    // failure — or reported it without saying which contract broke — would make
    // all twelve pass by being silent.
    //
    // The fixture is a synthetic scan, so it is a plausible *wrong* answer: it
    // holds one unallowlisted collapse and no trait impls or boxed errors at
    // all. Every arm whose subject is absent from it must name itself, and the
    // arms that are vacuously satisfied by an empty scan must stay quiet.
    let planted = source_scan::scan_text(
        "lib/src/fixture.rs",
        r#"
        fn report_macro(snapshot: &DiagnosticSnapshot) -> Report {
            eyre!("launch detection failed: {}", snapshot.message)
        }
        "#,
    );
    assert_eq!(
        planted.findings.len(),
        1,
        "the fixture must plant exactly one collapse, or this test proves nothing about \
         which arm reported it; found {:?}",
        planted.findings
    );

    let failed: BTreeSet<&str> = evaluate_scan_guards(&planted)
        .into_iter()
        .map(|(name, _)| name)
        .collect();

    for expected in [
        // the planted collapse itself
        "no_unallowlisted_typed_error_collapses",
        // both allowlists describe real sites this scan does not contain
        "every_allowlist_entry_still_matches_a_live_site",
        "every_boxed_allowlist_entry_still_matches_a_live_site",
        // the registry downcasts to types this scan never saw implemented
        "registry_lists_every_diagnostic_impl",
        // the blindness anchors, which is exactly what a blind scan trips
        "the_scan_finds_the_diagnostic_impls_known_to_exist",
        "the_boxed_scan_finds_the_sites_known_to_exist",
    ] {
        assert!(
            failed.contains(expected),
            "`{expected}` did not report itself against a scan that violates it; \
             reported {failed:?}"
        );
    }

    for quiet in [
        // no trait impl in the fixture, so nothing claims a code, writes a
        // detail key, or inherits the default `detail()`
        "every_diagnostic_impl_also_implements_block_error",
        "every_code_a_diagnostic_claims_is_a_registered_code",
        "detail_projections_write_only_declared_keys",
        "a_diagnostic_claiming_a_registered_code_projects_a_detail",
        "the_corpus_covers_every_code_a_diagnostic_can_return",
    ] {
        assert!(
            !failed.contains(quiet),
            "`{quiet}` reported a failure against a scan it has no subject in, so a real \
             failure of another arm would be buried in noise"
        );
    }
}

// ---------------------------------------------------------------------------
// D8 — lossy-boundary guard
// ---------------------------------------------------------------------------

fn no_unallowlisted_typed_error_collapses(scan: &ScanResult) -> Result<(), String> {
    let allowlist = load_allowlist();

    let unexpected: Vec<&Finding> = scan
        .findings
        .iter()
        .filter(|finding| !allowlist.iter().any(|entry| entry.covers(finding)))
        .collect();

    if unexpected.is_empty() {
        return Ok(());
    }
    Err(format!(
        "{} typed-error collapse(s) with no allowlist entry:\n{}\n\
         Preserve the typed cause as a `#[source]` field or a `#[from]` variant. \
         If the value genuinely has no typed source, add an entry to {ALLOWLIST_FILE} \
         naming the shape, file, and enclosing symbol, with a reason.",
        unexpected.len(),
        describe(&unexpected)
    ))
}

fn every_allowlist_entry_still_matches_a_live_site(scan: &ScanResult) -> Result<(), String> {
    // A stale entry is worse than no entry: it is a standing exception for code
    // that no longer exists, ready to suppress an unrelated future defect that
    // happens to land in the same symbol.
    let allowlist = load_allowlist();

    let stale: Vec<&AllowEntry> = allowlist
        .iter()
        .filter(|entry| !scan.findings.iter().any(|finding| entry.covers(finding)))
        .collect();

    if stale.is_empty() {
        return Ok(());
    }
    let rendered: Vec<String> = stale
        .iter()
        .map(|entry| format!("  [{}] {} in `{}`", entry.shape, entry.file, entry.symbol))
        .collect();
    Err(format!(
        "{} allowlist entr(y/ies) match no live site — delete them:\n{}",
        stale.len(),
        rendered.join("\n")
    ))
}

/// Burn-down buckets an entry may claim. A tag outside this set is a typo, and
/// a typo'd tag is an exception nobody will ever find again.
const KNOWN_TAGS: &[&str] = &[
    // Permanent: no typed source exists, or the boundary is downstream of the
    // final render.
    "retained",
    // A ratified cross-spec deferral: a typed error is in hand, but typing it
    // would move an authored `err.*` matching surface, which §D10 and D-2/D-12
    // reserve for a separate versioned migration. Not a burn-down — the set
    // does not grow. (The `error-propagation-followup` burn-down is closed.)
    "d10-routing-change",
];

#[test]
fn every_allowlist_entry_names_a_known_shape_tag_and_reason() {
    for entry in load_allowlist() {
        assert!(
            Shape::parse(&entry.shape).is_some(),
            "allowlist entry for `{}` names unknown shape `{}`",
            entry.symbol,
            entry.shape
        );
        assert!(
            KNOWN_TAGS.contains(&entry.tag.as_str()),
            "allowlist entry [{}] {} in `{}` claims unknown tag `{}`; known tags: {KNOWN_TAGS:?}",
            entry.shape,
            entry.file,
            entry.symbol,
            entry.tag
        );
        assert!(
            entry.reason.split_whitespace().count() >= 5,
            "allowlist entry [{}] {} in `{}` has no substantive reason: {:?}",
            entry.shape,
            entry.file,
            entry.symbol,
            entry.reason
        );
    }
}

#[test]
fn the_scan_still_sees_a_snapshot_facet_re_erasure() {
    // Anchors the `snapshot_re_erasure` arm. The production instance it was
    // written for is fixed, so without a fixture the arm would silently match
    // nothing and the guard would pass by being blind — the same failure mode
    // `the_boxed_scan_still_sees_a_source_field_box` exists to prevent.
    //
    // Each of the four sinks appears once, and the fifth function is the
    // counter-case: a body that keeps the snapshot loses nothing.
    let fixture = r#"
        fn projection_closure(captured: Option<&DiagnosticSnapshot>) -> Option<&str> {
            captured.map(|snapshot| snapshot.message.as_str())
        }

        fn report_macro(snapshot: &DiagnosticSnapshot) -> Report {
            eyre!("launch detection failed: {}", snapshot.message)
        }

        fn format_context(snapshot: &DiagnosticSnapshot) -> CompositionError {
            CompositionError::PreFlightFailed(format!("failed: {}", snapshot.code))
        }

        fn prose_field(snapshot: &DiagnosticSnapshot) -> Failure {
            Failure { reason: snapshot.message.clone() }
        }

        fn retained_alongside(snapshot: DiagnosticSnapshot) -> Info {
            Info { msg: snapshot.message.clone(), snapshot: Some(Box::new(snapshot)) }
        }
    "#;

    let scan = source_scan::scan_text("lib/src/fixture.rs", fixture);
    let hits: BTreeSet<&str> = scan
        .findings
        .iter()
        .filter(|finding| finding.shape == Shape::SnapshotReErasure)
        .map(|finding| finding.symbol.as_str())
        .collect();

    let expected: BTreeSet<&str> = [
        "projection_closure",
        "report_macro",
        "format_context",
        "prose_field",
    ]
    .into_iter()
    .collect();
    assert_eq!(
        hits, expected,
        "the snapshot re-erasure arm must flag every sink and must not flag a body \
         that retains the snapshot"
    );
}

// ---------------------------------------------------------------------------
// D2 — source parity between the sources and the discovery registry
// ---------------------------------------------------------------------------

fn registry_lists_every_diagnostic_impl(scan: &ScanResult) -> Result<(), String> {
    let registered = discovery_registry();

    let implemented: BTreeSet<String> = scan
        .trait_impls
        .iter()
        .filter(|item| item.trait_name == "Diagnostic")
        .map(|item| item.type_name.clone())
        .collect();

    let missing: Vec<&String> = implemented.difference(&registered).collect();
    if !missing.is_empty() {
        return Err(format!(
            "{missing:?} implement `Diagnostic` but `as_diagnostic` cannot see them, so the CLI \
             walker renders them as a generic `Error:` line. Add a `downcast_ref::<T>()` arm in \
             lib/src/diagnostics/discovery.rs."
        ));
    }

    let phantom: Vec<&String> = registered.difference(&implemented).collect();
    if !phantom.is_empty() {
        return Err(format!(
            "`as_diagnostic` downcasts to {phantom:?}, which no production \
             `impl Diagnostic for …` defines. The registry has drifted from the sources."
        ));
    }
    Ok(())
}

fn every_diagnostic_impl_also_implements_block_error(scan: &ScanResult) -> Result<(), String> {
    // `Diagnostic: BlockError`, so this cannot fail while both impls are in
    // scope — but it can fail *the scan*, which is the point: a `Diagnostic`
    // impl the scan pairs with no `BlockError` impl means the scan lost a file,
    // and a blind guard is a guard that passes.
    let blocks: BTreeSet<&str> = scan
        .trait_impls
        .iter()
        .filter(|item| item.trait_name == "BlockError")
        .map(|item| item.type_name.as_str())
        .collect();

    for item in scan.trait_impls.iter().filter(|i| i.trait_name == "Diagnostic") {
        if !blocks.contains(item.type_name.as_str()) {
            return Err(format!(
                "`{}` implements Diagnostic but the scan found no `impl BlockError for {}` — \
                 the scan's file set is wrong",
                item.type_name, item.type_name
            ));
        }
    }
    Ok(())
}

fn the_scan_finds_the_diagnostic_impls_known_to_exist(scan: &ScanResult) -> Result<(), String> {
    // Anchors the parity arm against a scan that silently matches nothing.
    let implemented: BTreeSet<&str> = scan
        .trait_impls
        .iter()
        .filter(|item| item.trait_name == "Diagnostic")
        .map(|item| item.type_name.as_str())
        .collect();

    for expected in [
        "ClaudineError",
        "CompositionError",
        "HarnessError",
        "RestoredDiagnostic",
    ] {
        if !implemented.contains(expected) {
            return Err(format!(
                "scan did not find `impl Diagnostic for {expected}`; found {implemented:?}"
            ));
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// D-13 — reachability of a registered diagnostic through a `Box`
// ---------------------------------------------------------------------------

/// Area-relative path of the boxed-diagnostic exception list.
const BOXED_ALLOWLIST_FILE: &str = "cli/tests/l1/error_guards/boxed-diagnostic-allow.toml";

#[derive(Debug, Deserialize)]
struct BoxedAllowlist {
    #[serde(default)]
    allow: Vec<BoxedAllowEntry>,
}

#[derive(Debug, Deserialize)]
struct BoxedAllowEntry {
    site: String,
    file: String,
    symbol: String,
    /// The boxed type, so an entry cannot widen to cover a second `Box<T>` that
    /// later lands in the same symbol.
    boxed: String,
    tag: String,
    reason: String,
}

impl BoxedAllowEntry {
    fn covers(&self, boxed: &BoxedError) -> bool {
        self.site == boxed.site.as_str()
            && self.file == boxed.file
            && self.symbol == boxed.symbol
            && self.boxed == boxed.type_name
    }
}

fn load_boxed_allowlist() -> Vec<BoxedAllowEntry> {
    let path = area_root().join(BOXED_ALLOWLIST_FILE);
    let text = fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("failed to read {BOXED_ALLOWLIST_FILE}: {error}"));
    let parsed: BoxedAllowlist = toml::from_str(&text)
        .unwrap_or_else(|error| panic!("failed to parse {BOXED_ALLOWLIST_FILE}: {error}"));
    parsed.allow
}

/// Every `Box<T>` in `scan` where `T` is a registered diagnostic.
fn boxed_registered_diagnostics(scan: &ScanResult) -> Vec<&BoxedError> {
    let registered = discovery_registry();
    scan.boxed_errors
        .iter()
        .filter(|boxed| registered.contains(&boxed.type_name))
        .collect()
}

fn no_registered_diagnostic_is_reachable_only_through_a_box(
    scan: &ScanResult,
) -> Result<(), String> {
    // D-7 proved that a `Box<E>` publishes `Box<E>` to the cause chain, not `E`:
    // `downcast_ref::<E>()` returns `None`, and `Box`'s own `source()` delegates
    // to `E::source()`, so the walk skips `E` at every depth. `as_diagnostic` is
    // a downcast allowlist over concrete types, so a registered diagnostic
    // behind a `Box` is invisible however correctly it is registered.
    //
    // D-13 widened the shape D-7 asked for. Its live instance was not a
    // `#[source] Box<T>` field but a `Result<_, Box<CompositionError>>` whose
    // error went `.into()` a `Report` — making the *report's root* a `Box`. The
    // source-parity, transport, and headless-render guards all passed on it; a
    // real terminal found it. Hence both sites are scanned.
    let unexpected: Vec<&BoxedError> = boxed_registered_diagnostics(scan)
        .into_iter()
        .filter(|boxed| {
            !load_boxed_allowlist()
                .iter()
                .any(|entry| entry.covers(boxed))
        })
        .collect();

    if unexpected.is_empty() {
        return Ok(());
    }
    let rendered: Vec<String> = unexpected
        .iter()
        .map(|boxed| {
            format!(
                "  [{}] {}:{} in `{}` — Box<{}>",
                boxed.site.as_str(),
                boxed.file,
                boxed.line,
                boxed.symbol,
                boxed.type_name
            )
        })
        .collect();

    Err(format!(
        "{} boxed registered diagnostic(s) with no allowlist entry:\n{}\n\
         `as_diagnostic` cannot downcast through a `Box`, so these render as a generic \
         `Error:` line. Carry the diagnostic unboxed (box a context struct instead, as \
         `CompositionError::InvalidFileReference` does), or unbox at the boundary \
         (`Report::from(*error)`). If neither is possible, add an entry to \
         {BOXED_ALLOWLIST_FILE} naming the site, file, symbol, and boxed type, with a \
         reason and the test that proves the value still resolves.",
        unexpected.len(),
        rendered.join("\n")
    ))
}

fn every_boxed_allowlist_entry_still_matches_a_live_site(scan: &ScanResult) -> Result<(), String> {
    let live = boxed_registered_diagnostics(scan);
    let stale: Vec<String> = load_boxed_allowlist()
        .iter()
        .filter(|entry| !live.iter().any(|boxed| entry.covers(boxed)))
        .map(|entry| {
            format!(
                "  [{}] {} in `{}` — Box<{}>",
                entry.site, entry.file, entry.symbol, entry.boxed
            )
        })
        .collect();

    if stale.is_empty() {
        return Ok(());
    }
    Err(format!(
        "{} boxed-diagnostic allowlist entr(y/ies) match no live site — delete them:\n{}",
        stale.len(),
        stale.join("\n")
    ))
}

#[test]
fn every_boxed_allowlist_entry_names_a_known_site_tag_and_reason() {
    for entry in load_boxed_allowlist() {
        assert!(
            ["source_field", "result_error"].contains(&entry.site.as_str()),
            "boxed allowlist entry for `{}` names unknown site `{}`",
            entry.symbol,
            entry.site
        );
        assert!(
            KNOWN_TAGS.contains(&entry.tag.as_str()),
            "boxed allowlist entry [{}] {} in `{}` claims unknown tag `{}`; known tags: \
             {KNOWN_TAGS:?}",
            entry.site,
            entry.file,
            entry.symbol,
            entry.tag
        );
        assert!(
            entry.reason.split_whitespace().count() >= 5,
            "boxed allowlist entry [{}] {} in `{}` has no substantive reason: {:?}",
            entry.site,
            entry.file,
            entry.symbol,
            entry.reason
        );
    }
}

fn the_boxed_scan_finds_the_sites_known_to_exist(scan: &ScanResult) -> Result<(), String> {
    // Anchors the guard against a scan that silently matches nothing — the
    // failure mode that would make every assertion above vacuously true.
    let boxed = boxed_registered_diagnostics(scan);
    if boxed
        .iter()
        .any(|b| b.site == source_scan::BoxSite::ResultError)
    {
        return Ok(());
    }
    Err(format!(
        "scan found no `Result<_, Box<RegisteredDiagnostic>>`, but D-13's \
         `preflight_harness_document` is one; found {boxed:?}"
    ))
}

#[test]
fn the_boxed_scan_still_sees_a_source_field_box() {
    // The `SourceField` arm has no production site left: narrowing
    // `atomic_write` to `io::Result` retired `CompositionError::AtomicWriteFailed`'s
    // `#[source] Box<ClaudineError>`, which was D-7's only live instance and the
    // anchor this test used to assert against. Zero sites is the goal, but a
    // guard arm with nothing to match is a guard arm that can rot silently — so
    // the arm is anchored on a fixture instead of on a defect.
    let scanned = source_scan::scan_text(
        "lib/src/fixture.rs",
        r#"
        #[derive(Debug, thiserror::Error)]
        pub enum Fixture {
            #[error("boxed")]
            Boxed {
                #[source]
                source: Box<ClaudineError>,
            },
        }
        "#,
    );
    let registered = source_scan::discovery_registry();
    assert!(
        scanned.boxed_errors.iter().any(|b| {
            b.site == source_scan::BoxSite::SourceField
                && b.type_name == "ClaudineError"
                && registered.contains(&b.type_name)
        }),
        "the `source_field` arm no longer detects a `#[source] Box<RegisteredDiagnostic>`; \
         found {:?}",
        scanned.boxed_errors
    );
}

// ---------------------------------------------------------------------------
// D7 — catalog parity
// ---------------------------------------------------------------------------

fn every_code_a_diagnostic_claims_is_a_registered_code(scan: &ScanResult) -> Result<(), String> {
    let mut unregistered: Vec<String> = Vec::new();

    for item in scan.trait_impls.iter().filter(|i| i.trait_name == "Diagnostic") {
        for code in &item.codes {
            // `code()` bodies hold only the dotted codes they return; anything
            // else in the literal set would be a doc string or a message, and
            // those do not look like `category.slug`.
            if !code.contains('.') || code.contains(' ') {
                continue;
            }
            if code_spec(code).is_none() {
                unregistered.push(format!("{}::code() → `{code}`", item.type_name));
            }
        }
    }

    if !unregistered.is_empty() {
        return Err(format!(
            "diagnostics claim codes absent from the locked catalog: {unregistered:?}"
        ));
    }
    Ok(())
}

fn detail_projections_write_only_declared_keys(scan: &ScanResult) -> Result<(), String> {
    // The ad hoc key check. `base["retry_after"] = …` on a code that declares
    // `retry_after_ms` compiles, projects, and reads as `null` forever at
    // `err.detail.retry_after_ms`. Nothing but this catches the typo.
    let mut violations: Vec<String> = Vec::new();

    for item in scan.trait_impls.iter().filter(|i| i.trait_name == "Diagnostic") {
        let declared: BTreeSet<&str> = item
            .codes
            .iter()
            .filter_map(|code| code_spec(code))
            .flat_map(|spec| spec.detail.iter().copied())
            .collect();
        if declared.is_empty() {
            continue;
        }
        for key in &item.detail_keys {
            if !declared.contains(key.as_str()) {
                violations.push(format!(
                    "{}::detail() writes `{key}`, which none of its codes declare",
                    item.type_name
                ));
            }
        }
    }

    if !violations.is_empty() {
        return Err(format!(
            "undeclared `detail` keys:\n  {}",
            violations.join("\n  ")
        ));
    }
    Ok(())
}

fn a_diagnostic_claiming_a_registered_code_projects_a_detail(
    scan: &ScanResult,
) -> Result<(), String> {
    // The default `Diagnostic::detail` returns `Value::Null`. Inheriting it
    // while claiming a registered code is precisely the D7 top-level-null
    // defect, in its static form.
    for item in scan.trait_impls.iter().filter(|i| i.trait_name == "Diagnostic") {
        let claims_registered = item.codes.iter().any(|code| code_spec(code).is_some());
        if !claims_registered || item.overrides_detail {
            continue;
        }
        return Err(format!(
            "`{}` ({}) claims registered codes but inherits the default `detail()`, which \
             returns a top-level `Value::Null` — `err.detail.<field>` would fail against a scalar",
            item.type_name, item.file
        ));
    }
    Ok(())
}

#[test]
fn from_code_projects_a_catalog_shaped_detail_for_every_registered_code() {
    // The synthesized-label path (`from_action_failure` → `code_for_error_kind`
    // → `from_code`) is where the null detail used to come from: it knows the
    // code but none of the per-instance values. It must still project the
    // object, with every declared key present and `null`.
    for spec in CODES {
        let snapshot = DiagnosticSnapshot::from_code(spec.code, String::new())
            .unwrap_or_else(|| panic!("`{}` is in CODES but from_code missed it", spec.code));

        let Value::Object(detail) = &snapshot.detail else {
            panic!(
                "`{}` projects a top-level non-object detail: {:?}",
                spec.code, snapshot.detail
            );
        };

        let present: BTreeSet<&str> = detail.keys().map(String::as_str).collect();
        let declared: BTreeSet<&str> = spec.detail.iter().copied().collect();
        assert_eq!(
            present, declared,
            "`{}` projects detail keys {present:?} but declares {declared:?}",
            spec.code
        );
        for (key, value) in detail {
            assert!(
                value.is_null(),
                "`{}` projects `{value}` for `{key}`, which it cannot know from the label alone",
                spec.code
            );
        }
    }
}

#[test]
fn every_diagnostic_in_the_corpus_projects_its_catalog_key_set() {
    // The runtime half of the catalog-parity guard: a constructed diagnostic's
    // `detail()` must carry exactly the key set its `code()` declares — no
    // missing declared key, no ad hoc extra.
    for (label, error) in corpus::all() {
        let code = error.code();
        let spec = code_spec(code)
            .unwrap_or_else(|| panic!("{label} claims unregistered code `{code}`"));

        let detail = error.detail();
        let Value::Object(object) = &detail else {
            panic!("{label} (`{code}`) projects a top-level non-object detail: {detail:?}");
        };

        let present: BTreeSet<&str> = object.keys().map(String::as_str).collect();
        let declared: BTreeSet<&str> = spec.detail.iter().copied().collect();
        assert_eq!(
            present, declared,
            "{label} (`{code}`) projects {present:?} but the catalog declares {declared:?}"
        );
    }
}

fn the_corpus_covers_every_code_a_diagnostic_can_return(scan: &ScanResult) -> Result<(), String> {
    // Completeness. Without this the corpus is a spot-check that quietly stops
    // covering a code the moment a new variant maps to one.
    let mut claimed: BTreeSet<String> = BTreeSet::new();
    for item in scan.trait_impls.iter().filter(|i| i.trait_name == "Diagnostic") {
        for code in &item.codes {
            if code_spec(code).is_some() {
                claimed.insert(code.to_string());
            }
        }
    }

    let mut covered: BTreeMap<String, usize> = BTreeMap::new();
    for (_, error) in corpus::all() {
        *covered.entry(error.code().to_string()).or_default() += 1;
    }

    let uncovered: Vec<&String> = claimed
        .iter()
        .filter(|code| !covered.contains_key(*code))
        .collect();

    if !uncovered.is_empty() {
        return Err(format!(
            "a production diagnostic can return {uncovered:?}, but no corpus entry does — add one \
             to `corpus::all()` so its detail projection is checked against the catalog"
        ));
    }
    Ok(())
}

/// Constructed diagnostics covering every registered code a production
/// `Diagnostic` can return.
///
/// Held here rather than beside each error type because the property under test
/// is cross-type: it is the *catalog* that must agree with every projection, and
/// [`the_corpus_covers_every_code_a_diagnostic_can_return`] is what keeps this
/// list honest as variants land.
mod corpus {
    use std::path::PathBuf;

    use claudine::composition::{CompositionError, ShellApprovalFailure};
    use claudine::diagnostics::{Diagnostic, DiagnosticSnapshot, DiagnosticSnapshotExt, RestoredDiagnostic};
    use claudine::error::ClaudineError;
    use claudine::harness::error::{HarnessError, PathResolutionFailure};
    use claudine::hook_adapters::AdapterError;
    use claudine::provider_id::Provider;
    use claudine::provider_overlay::{OverlayReason, OverlayStage};
    use darkmatter::markdown::compose::expression::ExpressionError;
    use darkmatter::markdown::{MarkdownError, SourceRef};

    pub fn all() -> Vec<(&'static str, Box<dyn Diagnostic>)> {
        vec![
            // --- ClaudineError ---
            (
                "ClaudineError::ProviderNotAvailable",
                Box::new(ClaudineError::ProviderNotAvailable("codex".to_string())),
            ),
            (
                "ClaudineError::SystemPromptFileNotFound",
                Box::new(ClaudineError::SystemPromptFileNotFound("sp.md".to_string())),
            ),
            (
                "ClaudineError::SystemPromptFileUnresolvable",
                Box::new(ClaudineError::SystemPromptFileUnresolvable {
                    reference: "~user/sp.md".to_string(),
                    source: Box::new(biscuit_file::FileReferenceError::UnsupportedUserHome(
                        "~user/sp.md".to_string(),
                    )),
                }),
            ),
            (
                "ClaudineError::LockError",
                Box::new(ClaudineError::LockError {
                    path: PathBuf::from("/tmp/x.lock"),
                }),
            ),
            (
                "ClaudineError::Io(PermissionDenied)",
                Box::new(ClaudineError::Io(std::io::Error::new(
                    std::io::ErrorKind::PermissionDenied,
                    "denied",
                ))),
            ),
            (
                "ClaudineError::ConfigValidation",
                Box::new(ClaudineError::ConfigValidation(claudine::error::Refusal::of(claudine::error::Check::SessionNotFound).text("bad field"))),
            ),
            (
                "ClaudineError::McpCatalogNotFound",
                Box::new(ClaudineError::McpCatalogNotFound),
            ),
            (
                "ClaudineError::McpProviderNotSupported",
                Box::new(ClaudineError::McpProviderNotSupported {
                    provider: Provider::Goose,
                    reason: claudine::error::McpUnsupported::NoMcp,
                }),
            ),
            (
                "ClaudineError::ProviderOverlayUnsupported",
                Box::new(ClaudineError::ProviderOverlayUnsupported {
                    provider: Provider::Antigravity,
                    reason: OverlayReason::RepoResources,
                    selector: None,
                    next_action: "run antigravity without --repo".to_string(),
                }),
            ),
            (
                "ClaudineError::ProviderOverlayFailed",
                Box::new(ClaudineError::ProviderOverlayFailed {
                    provider: Provider::Codex,
                    reason: OverlayReason::Mcp,
                    stage: OverlayStage::Materialization,
                    source: std::io::Error::new(
                        std::io::ErrorKind::PermissionDenied,
                        "denied",
                    ),
                }),
            ),
            (
                "ClaudineError::TemplateError",
                Box::new(ClaudineError::TemplateError("boom".to_string())),
            ),
            (
                "ClaudineError::LinkingError",
                Box::new(ClaudineError::LinkingError(claudine::error::Refusal::of(claudine::error::Check::LinkDestinationWithoutParent).text("link failed"))),
            ),
            (
                "ClaudineError::UrlError",
                Box::new(ClaudineError::UrlError(
                    url::Url::parse("not a url").expect_err("`not a url` has no scheme"),
                )),
            ),
            (
                "ClaudineError::Adapter",
                Box::new(ClaudineError::Adapter(AdapterError::MissingField(
                    "session_id",
                ))),
            ),
            // --- HarnessError ---
            (
                "HarnessError::InvalidTimeout",
                Box::new(HarnessError::InvalidTimeout {
                    source_path: PathBuf::from("run.md"),
                    raw: "5x".to_string(),
                    detail: "unknown unit".to_string(),
                    site: None,
                }),
            ),
            (
                "HarnessError::ShellCommandDenied",
                Box::new(HarnessError::ShellCommandDenied {
                    command: "rm -rf /".to_string(),
                }),
            ),
            (
                "HarnessError::RepoRootRequired",
                Box::new(HarnessError::RepoRootRequired {
                    path: "@/x".to_string(),
                }),
            ),
            (
                "HarnessError::PathResolutionFailed",
                Box::new(HarnessError::PathResolutionFailed {
                    raw: "nope.md".to_string(),
                    failure: PathResolutionFailure::TargetMissing,
                    source_path: Some(PathBuf::from("/repo/run.md")),
                    resolved: Some(PathBuf::from("/repo/nope.md")),
                    resolution: None,
                }),
            ),
            // --- RestoredDiagnostic ---
            // Its facets come from the snapshot's code rather than from a
            // `match`, so the catalog-shape check is the only thing standing
            // between a restored snapshot and a `detail` the catalog does not
            // declare.
            (
                "RestoredDiagnostic(internal.bug)",
                Box::new(RestoredDiagnostic::new(DiagnosticSnapshot::from_diagnostic(
                    &ClaudineError::TemplateError("boom".to_string()),
                ))),
            ),
            // --- CompositionError ---
            (
                "CompositionError::FileNotFound",
                Box::new(CompositionError::FileNotFound("missing.md".to_string())),
            ),
            (
                "CompositionError::FrontmatterParse",
                Box::new(CompositionError::FrontmatterParse(MarkdownError::AstParse(
                    "bad yaml".to_string(),
                ))),
            ),
            (
                "CompositionError::ComposeFailed",
                Box::new(CompositionError::ComposeFailed(MarkdownError::AstParse(
                    "compose".to_string(),
                ))),
            ),
            (
                "CompositionError::InlinePromptDirectiveFailed",
                Box::new(CompositionError::InlinePromptDirectiveFailed {
                    source_path: PathBuf::from("run.md"),
                    property: "prompt".to_string(),
                    message: "`::shell-block` is never closed with `::end-block`".to_string(),
                    remedy: "close the block with `::end-block`".to_string(),
                    command: None,
                    cause: None,
                    facts: None,
                }),
            ),
            (
                "CompositionError::PreFlightFailed",
                Box::new(CompositionError::PreFlightFailed("preflight".to_string())),
            ),
            (
                "CompositionError::ShellApprovalUnavailable",
                Box::new(CompositionError::ShellApprovalUnavailable {
                    command: "rm -rf /".to_string(),
                    source_file: PathBuf::from("run.md"),
                    line: 4,
                    property: None,
                    failure: ShellApprovalFailure::Blacklisted("destructive".to_string()),
                    authored: None,
                }),
            ),
            (
                "CompositionError::SchemaLoad",
                Box::new(CompositionError::SchemaLoad {
                    diagnostics: Vec::new(),
                    source_path: PathBuf::from("run.md"),
                    message: "no such schema".to_string(),
                }),
            ),
            (
                "CompositionError::SchemaSlotFailed",
                Box::new(CompositionError::SchemaSlotFailed {
                    source_path: PathBuf::from("run.md"),
                    slot_code: "dm.schema.slot_network_denied".to_string(),
                    message: "remote read denied for host example.com".to_string(),
                    slots: Vec::new(),
                }),
            ),
            (
                "CompositionError::SchemaParse",
                Box::new(CompositionError::SchemaParse {
                    diagnostics: Vec::new(),
                    source_path: PathBuf::from("schema.yaml"),
                    property: Some("agent".to_string()),
                    message: "unknown type".to_string(),
                    span: None,
                }),
            ),
            (
                "CompositionError::SchemaValidation",
                Box::new(CompositionError::SchemaValidation {
                    source_path: PathBuf::from("run.md"),
                    message: "agent must be a string".to_string(),
                    problems: Vec::new(),
                    violations: Vec::new(),
                    failures: Vec::new(),
                }),
            ),
            (
                "CompositionError::MissingProperties",
                Box::new(CompositionError::MissingProperties {
                    source_path: PathBuf::from("run.md"),
                    missing: Vec::new(),
                    frontmatter_description: None,
                    pointer_paths: Vec::new(),
                }),
            ),
            // The inline closure refusing the agent's frontmatter edit.
            (
                "CompositionError::InlineAgentFrontmatterRejected",
                Box::new(CompositionError::InlineAgentFrontmatterRejected {
                    path: PathBuf::from("run.md"),
                    rejection: Box::new(claudine::composition::AgentFrontmatterRejection {
                        line: Some(4),
                        property: Some("title".to_string()),
                        reason: "the key `title` appears more than once".to_string(),
                        fault: claudine::composition::AgentFrontmatterFault::DuplicateKey("title".to_string()),
                        agent_edit: true,
                    }),
                }),
            ),
            // A lifecycle `edit` that could not open its file.
            (
                "CompositionError::LifecycleEditFailed",
                Box::new(CompositionError::LifecycleEditFailed {
                    source_path: PathBuf::from("run.md"),
                    property: "initialize[0].edit".to_string(),
                    target: PathBuf::from("specs/new.md"),
                    error: Box::new(darkmatter::editor::EditError::UrlRefused {
                        reference: "https://example.com/spec.md".to_string(),
                    }),
                }),
            ),
            // A sequence run of a file with no `sequence` list.
            (
                "CompositionError::SequenceUndefined",
                Box::new(CompositionError::sequence_undefined(std::path::Path::new("prompt.md"))),
            ),
            (
                "CompositionError::MarkdownRowAction",
                Box::new(CompositionError::MarkdownRowAction {
                    document: PathBuf::from("run.md"),
                    source_path: PathBuf::from("rows.yaml"),
                    property: "shell".into(),
                    row: Some(2),
                    name: Some("test".into()),
                    site: Box::new(claudine::composition::SequenceSite::at(std::path::Path::new("rows.yaml"), "list[1].shell")),
                    related: Some(Box::new(claudine::composition::SequenceSite::at(std::path::Path::new("run.md"), "sequence"))),
                }),
            ),
            (
                "CompositionError::MarkdownSequenceWithoutAction",
                Box::new(CompositionError::MarkdownSequenceWithoutAction {
                    site: Box::new(claudine::composition::SequenceSite::at(std::path::Path::new("run.md"), "sequence")),
                }),
            ),
            (
                "CompositionError::ListNotRunnable",
                Box::new(CompositionError::ListNotRunnable {
                    site: Box::new(claudine::composition::SequenceSite::at(std::path::Path::new("rows.yaml"), "kind")),
                    related: None,
                }),
            ),
            (
                "CompositionError::SequenceSourceShape",
                Box::new(CompositionError::SequenceSourceShape {
                    actual_type: "number",
                    list_only: false,
                    site: Box::new(claudine::composition::SequenceSite::at(std::path::Path::new("prompt.md"), "sequence")),
                }),
            ),
            // A task's grammar: an option its executable does not read, an
            // executable whose target is the wrong class, a malformed
            // `default-values`, and a target that is not a plain reference.
            (
                "CompositionError::SequenceTaskOptionInvalid",
                Box::new(CompositionError::SequenceTaskOptionInvalid { fault: claudine::composition::Fault::of(claudine::composition::SequenceRule::OptionNotRead),
                    option: "with".to_string(),
                    executable: Some(claudine::composition::ExecutableField::Shell),
                    inline: false,
                    hint: "a shell command reads no values".to_string(),
                    site: Box::new(claudine::composition::SequenceSite::at(std::path::Path::new("seq.yaml"), "sequence[0].with")),
                }),
            ),
            (
                "CompositionError::SequenceOperationMismatch",
                Box::new(CompositionError::SequenceOperationMismatch {
                    executable: claudine::composition::ExecutableField::Compose,
                    reference: "./ask.md".to_string(),
                    target: PathBuf::from("ask.md"),
                    class: Some(claudine::composition::DocumentClass::InlineCompose),
                    site: Box::new(claudine::composition::SequenceSite::at(std::path::Path::new("seq.yaml"), "sequence[0].compose")),
                }),
            ),
            (
                "CompositionError::SequenceDefaultValuesInvalid",
                Box::new(CompositionError::SequenceDefaultValuesInvalid {
                    problem: "`default-values` must be a mapping, got number".to_string(),
                    key: None,
                    site: Box::new(claudine::composition::SequenceSite::at(std::path::Path::new("seq.yaml"), "sequence[0].default-values")),
                }),
            ),
            (
                "CompositionError::SequenceTaskWithReserved",
                Box::new(CompositionError::SequenceTaskWithReserved {
                    task: "review".into(),
                    key: "seq.index".into(),
                    site: Box::new(claudine::composition::SequenceSite::at(std::path::Path::new("seq.yaml"), "sequence[0].with.seq.index")),
                }),
            ),
            (
                "CompositionError::SequenceTaskTargetInvalid",
                Box::new(CompositionError::SequenceTaskTargetInvalid {
                    executable: claudine::composition::ExecutableField::Prompt,
                    authored: "./ask.md -> rows".to_string(),
                    problem: "takes no suffix".to_string(),
                    site: Box::new(claudine::composition::SequenceSite::at(std::path::Path::new("seq.yaml"), "sequence[0].prompt")),
                }),
            ),
            // The refusals of an interactive session.
            (
                "CompositionError::InlineInteractiveUnsupported",
                Box::new(CompositionError::InlineInteractiveUnsupported {
                    provider: "OpenCode".to_string(),
                    source_kind: claudine::composition::SessionInteractivitySource::Frontmatter,
                    origin: None,
                }),
            ),
            (
                "CompositionError::InteractiveTimeoutConflict",
                Box::new(CompositionError::InteractiveTimeoutConflict {
                    source_kind: claudine::composition::SessionInteractivitySource::InteractiveFlag,
                    flag: "--step-timeout",
                    interactive_origin: None,
                    timeout_origin: None,
                }),
            ),
            // A launch the resolved provider cannot make.
            (
                "CompositionError::ProviderTailMismatch",
                Box::new(CompositionError::ProviderTailMismatch(claudine::composition::TailMismatch {
                    provider: claudine::provider::Provider::Claude,
                    command_path: Vec::new(),
                    switch: "-c".to_string(),
                    kind: claudine::composition::ownership::MismatchKind::ExtraValue,
                    value: Some("x=y".to_string()),
                    declared_setter: None,
                })),
            ),
            (
                "CompositionError::ModelRequired",
                Box::new(CompositionError::ModelRequired {
                    provider: "OpenCode".to_string(),
                    env_vars: vec!["OPENCODE_MODEL".to_string()],
                    provider_origin: None,
                }),
            ),
            // The completion verdict's two halves.
            (
                "CompositionError::CompletionBodyUnchanged",
                Box::new(CompositionError::CompletionBodyUnchanged {
                    source_path: PathBuf::from("run.md"),
                    reason: claudine::composition::BodyRejection::Unchanged,
                }),
            ),
            (
                "CompositionError::CompletionSchemaFailed",
                Box::new(CompositionError::CompletionSchemaFailed {
                    source_path: PathBuf::from("run.md"),
                    problems: vec![claudine::composition::CompletionProblem {
                        property: "products".to_string(),
                        message: "required property is missing".to_string(),
                        kind: claudine::composition::CompletionProblemKind::Missing,
                        code: simplified_schema::ValidationProblemCode::MissingRequired,
                        evidence: None,
                        replacement: None,
                    }],
                    status: claudine::composition::SchemaStatusReport {
                        source_path: PathBuf::from("run.md"),
                        required: Vec::new(),
                        optional: Vec::new(),
                        has_invalid_optional: false,
                        raw_json_schema: true,
                    },
                }),
            ),
            // The pre-launch completion refusal.
            (
                "CompositionError::RequiredProperty",
                Box::new(CompositionError::RequiredProperty {
                    source_path: PathBuf::from("run.md"),
                    finding: Box::new(darkmatter::lifecycle::prompt_completion::RequiredPropertyFinding::new(
                        darkmatter::lifecycle::prompt_completion::RequiredPropertyDetail {
                            property: "revision".to_string(),
                            problem: darkmatter::lifecycle::prompt_completion::RequiredPropertyProblem::Missing,
                            certainty: darkmatter::lifecycle::prompt_completion::RequiredPropertyCertainty::Certain,
                        },
                        darkmatter::findings::Severity::Error,
                        None,
                    )),
                }),
            ),
            (
                "CompositionError::InlineGuardMissing",
                Box::new(CompositionError::InlineGuardMissing {
                    source_path: PathBuf::from("run.md"),
                }),
            ),
            // `compose_failed_code` routes a Darkmatter interpolation failure to a
            // finer code than `ComposeFailed`'s own arm does, so these three are the
            // only way to reach `unknown_function` / `expression_invalid` and the
            // `ComposeFailed`-borne `invalid_file_reference`.
            (
                "CompositionError::ComposeFailed(UnknownFunction)",
                Box::new(CompositionError::ComposeFailed(interpolation_failure(
                    ExpressionError::UnknownFunction {
                        name: "upper_case".to_string(),
                    },
                ))),
            ),
            (
                "CompositionError::ComposeFailed(ExpressionInvalid)",
                Box::new(CompositionError::ComposeFailed(interpolation_failure(
                    ExpressionError::Parse("unbalanced parenthesis".into()),
                ))),
            ),
        ]
    }

    /// A Darkmatter interpolation failure carrying `cause`.
    fn interpolation_failure(cause: ExpressionError) -> MarkdownError {
        MarkdownError::Interpolation {
            key: Some("agent".to_string()),
            expression: "upper_case(x)".to_string(),
            source: Box::new(SourceRef::Effective {
                rendered: "upper_case(x)".to_string(),
                origin_key: Some("agent".to_string()),
            }),
            cause: Box::new(cause),
        }
    }
}
