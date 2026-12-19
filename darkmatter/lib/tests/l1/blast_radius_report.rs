//! The version 1 repository blast-radius report contract: every field
//! serialized, absent values as `null` and empty lists as `[]`, one order
//! whatever order a provider produced, and the provider boundary.
//! The report is the data `claudine blast-radius --json` prints and
//! `blast_radius()` returns.

use std::cell::Cell;
use std::num::NonZeroUsize;
use std::path::PathBuf;

use darkmatter::blast_radius::{
    BlastRadiusError, BlastRadiusOptions, BlastRadiusProvider, BlastRadiusReport, BlastRadiusRequest, Bracket,
    BracketEntry, ChangeClass, ChangeRow, ChangeSide, CoverageReason, CoverageRecord, CoverageScope, CoverageStatus,
    DEFAULT_DEPTH, DeclarationChange, DeclarationChangeKind, DocumentReason, DocumentReasonKind, DocumentRootReason,
    DocumentRow, EntryReason, FileAnalysis, FileChangeStatus, GitObservationReason, InvalidBaseReason, NameMatch,
    NextestSelector, PackageRef, Proof, REPORT_VERSION, ReportBase, RunKind, RunStatus, SeamDecision, SeamState,
    SeamTrigger, SeamTriggerKind, Selector, SourceLocation, SourceRange, Stage, TestCandidate, UnplacedReason,
    Witness, WitnessKind, WitnessStep, blast_radius_with,
};
use darkmatter::markdown::compose::expression::{Diagnostic, ExpressionDiagnostic, Severity};
use serde_json::{Value, json};
use sniff::filesystem::git::ChangedBase;

/// A provider that returns a fixed outcome and counts its calls; it touches
/// no repository, so a caller's passive path can be shown to make no Git
/// comparison by asserting `calls() == 0`.
pub(crate) struct RecordingProvider {
    outcome: Result<BlastRadiusReport, BlastRadiusError>,
    calls: Cell<usize>,
    last_request: std::cell::RefCell<Option<BlastRadiusRequest>>,
}

impl RecordingProvider {
    pub(crate) fn returning(outcome: Result<BlastRadiusReport, BlastRadiusError>) -> Self {
        Self { outcome, calls: Cell::new(0), last_request: std::cell::RefCell::new(None) }
    }

    pub(crate) fn calls(&self) -> usize {
        self.calls.get()
    }
}

impl BlastRadiusProvider for RecordingProvider {
    fn report(&self, request: &BlastRadiusRequest) -> Result<BlastRadiusReport, BlastRadiusError> {
        self.calls.set(self.calls.get() + 1);
        *self.last_request.borrow_mut() = Some(request.clone());
        self.outcome.clone()
    }
}

fn request() -> BlastRadiusRequest {
    BlastRadiusRequest {
        checkout: PathBuf::from("checkout"),
        relative_roots_from: PathBuf::from("checkout/darkmatter"),
        options: BlastRadiusOptions::default(),
    }
}

fn range(line: usize, column: usize, end_line: usize, end_column: usize) -> SourceRange {
    SourceRange { line, column, end_line, end_column }
}

fn package(manifest: &str, name: &str, area: Option<&str>) -> PackageRef {
    PackageRef { manifest: manifest.into(), name: name.into(), area: area.map(Into::into) }
}

fn nextest(package: &str, kind: &str, target: &str, test: &str, name_match: NameMatch) -> NextestSelector {
    NextestSelector {
        package: Some(package.into()),
        target_kind: Some(kind.into()),
        target_name: Some(target.into()),
        test_name: Some(test.into()),
        name_match: Some(name_match),
        filter: Some(format!("package(={package}) & binary(={target}) & test(={test})")),
    }
}

fn candidate(distance: Option<usize>, proof: Proof, test: &str, line: usize) -> TestCandidate {
    TestCandidate {
        distance,
        proof,
        selector: Selector::Nextest(nextest("darkmatter", "test", "l1", test, NameMatch::Exact)),
        source: SourceLocation { path: "darkmatter/lib/tests/l1/events.rs".into(), range: Some(range(line, 1, line + 4, 2)) },
        evidence: vec![Witness {
            kind: if proof == Proof::FileRead { WitnessKind::FileRead } else { WitnessKind::Reference },
            steps: vec![WitnessStep {
                location: SourceLocation { path: "darkmatter/lib/src/user_events/record.rs".into(), range: None },
                owner: Some("UserEvent::title".into()),
                dangling: false,
            }],
        }],
    }
}

/// A use of a changed interface in `claudine`'s shipped code.
fn use_at(line: usize, dangling: bool) -> Witness {
    Witness {
        kind: WitnessKind::Reference,
        steps: vec![WitnessStep {
            location: SourceLocation { path: "claudine/lib/src/events.rs".into(), range: Some(range(line, 5, line, 16)) },
            owner: Some("report_title".into()),
            dangling,
        }],
    }
}

fn diagnostic(code: &'static str, file: &str, line: usize, column: usize) -> Diagnostic {
    ExpressionDiagnostic {
        code,
        severity: Severity::Warning,
        message: format!("{code} finding"),
        span: 0..1,
        expected_type: None,
        actual_type: None,
        argument: None,
    }
    .at(Some(PathBuf::from(file)), Some((line, column)))
}

/// A report holding one of every kind of row, in report order.
fn sample_report() -> BlastRadiusReport {
    let darkmatter = package("darkmatter/lib/Cargo.toml", "darkmatter", Some("darkmatter"));
    let claudine = package("claudine/lib/Cargo.toml", "claudine", Some("claudine"));
    let mut report = BlastRadiusReport::new(ReportBase {
        requested: "default".into(),
        commit: Some("0123456789abcdef0123456789abcdef01234567".into()),
    });
    report.changes = vec![
        ChangeRow {
            status: FileChangeStatus::Added,
            current: Some(ChangeSide { path: "darkmatter/docs/guide.md".into(), owner: None }),
            base: None,
            language: None,
            analysis: FileAnalysis::NotSource,
            declarations: vec![],
        },
        ChangeRow {
            status: FileChangeStatus::Moved,
            current: Some(ChangeSide {
                path: "darkmatter/lib/src/user_events/event.rs".into(),
                owner: Some(darkmatter.clone()),
            }),
            base: Some(ChangeSide {
                path: "darkmatter/lib/src/user_events/record.rs".into(),
                owner: Some(darkmatter.clone()),
            }),
            language: Some("rust".into()),
            analysis: FileAnalysis::Compared,
            declarations: vec![DeclarationChange {
                qualified_name: "UserEvent::title".into(),
                kind: "method".into(),
                change: DeclarationChangeKind::Modified,
                classes: vec![ChangeClass::Signature, ChangeClass::Docs],
                exported: true,
                test: false,
                interface_changed: true,
                current: Some(range(10, 5, 12, 6)),
                base: Some(range(8, 5, 10, 6)),
            }],
        },
        ChangeRow {
            status: FileChangeStatus::Deleted,
            current: None,
            base: Some(ChangeSide { path: "sniff/lib/src/old.rs".into(), owner: Some(package("sniff/lib/Cargo.toml", "sniff", Some("sniff"))) }),
            language: Some("rust".into()),
            analysis: FileAnalysis::Compared,
            declarations: vec![],
        },
    ];
    report.brackets = vec![
        BracketEntry {
            bracket: Bracket::ChangedSymbols,
            run: RunKind::Narrowed,
            status: RunStatus::Proposed,
            package: darkmatter.clone(),
            launch_directory: Some("darkmatter".into()),
            seam: None,
            candidates: vec![
                candidate(Some(1), Proof::Established, "events::title", 3),
                candidate(None, Proof::FileRead, "events::fixture", 40),
            ],
            uses: vec![],
            reason: None,
        },
        BracketEntry {
            bracket: Bracket::ChangedPackages,
            run: RunKind::FullPackage,
            status: RunStatus::Proposed,
            package: darkmatter.clone(),
            launch_directory: Some("darkmatter".into()),
            seam: Some(SeamDecision {
                state: SeamState::Changed,
                triggers: vec![SeamTrigger {
                    kind: SeamTriggerKind::ExportedDeclaration,
                    path: "darkmatter/lib/src/user_events/event.rs".into(),
                    declaration: Some("UserEvent::title".into()),
                }],
            }),
            candidates: vec![],
            uses: vec![],
            reason: None,
        },
        BracketEntry {
            bracket: Bracket::Dependents,
            run: RunKind::Narrowed,
            status: RunStatus::NeedsReview,
            package: claudine,
            launch_directory: Some("claudine".into()),
            seam: None,
            candidates: vec![TestCandidate {
                distance: Some(2),
                proof: Proof::NameOnly,
                selector: Selector::Unplaced {
                    reason: UnplacedReason::UnprovenTarget,
                    nextest: Some(NextestSelector {
                        package: Some("claudine".into()),
                        target_kind: None,
                        target_name: None,
                        test_name: None,
                        name_match: None,
                        filter: None,
                    }),
                },
                source: SourceLocation { path: "claudine/lib/tests/l1/run.rs".into(), range: None },
                evidence: vec![],
            }],
            uses: vec![use_at(12, false), use_at(30, true)],
            reason: Some(EntryReason::NoTrustedSelector),
        },
    ];
    report.documents = vec![DocumentRow {
        path: "darkmatter/docs/errors/user-events.md".into(),
        reasons: vec![
            DocumentReason {
                kind: DocumentReasonKind::DeclaredSymbol,
                target: "UserEvent::title".into(),
                matched_path: Some("darkmatter/lib/src/user_events/event.rs".into()),
                matched_declaration: Some("UserEvent::title".into()),
                location: Some(range(3, 7, 3, 23)),
            },
            DocumentReason {
                kind: DocumentReasonKind::Link,
                target: "../../lib/src/user_events/record.rs".into(),
                matched_path: Some("darkmatter/lib/src/user_events/record.rs".into()),
                matched_declaration: None,
                location: Some(range(20, 1, 20, 40)),
            },
        ],
    }];
    report.coverage = vec![
        CoverageRecord { stage: Stage::Changes, scope: CoverageScope::Repository, status: CoverageStatus::Searched, reason: None },
        CoverageRecord {
            stage: Stage::References,
            scope: CoverageScope::Package { manifest: "darkmatter/lib/Cargo.toml".into() },
            status: CoverageStatus::Limited,
            reason: Some(CoverageReason::DepthTruncated),
        },
        CoverageRecord {
            stage: Stage::Dependents,
            scope: CoverageScope::Repository,
            status: CoverageStatus::Limited,
            reason: Some(CoverageReason::OutsideRepository),
        },
        CoverageRecord {
            stage: Stage::Documents,
            scope: CoverageScope::DocumentRoot { path: "darkmatter/docs".into() },
            status: CoverageStatus::Searched,
            reason: None,
        },
    ];
    report
}

/// Every collection reversed, recursively where order is defined.
fn reversed(mut report: BlastRadiusReport) -> BlastRadiusReport {
    report.changes.reverse();
    for change in &mut report.changes {
        change.declarations.reverse();
        for declaration in &mut change.declarations {
            declaration.classes.reverse();
        }
    }
    report.brackets.reverse();
    for entry in &mut report.brackets {
        entry.candidates.reverse();
        entry.uses.reverse();
    }
    report.documents.reverse();
    for document in &mut report.documents {
        document.reasons.reverse();
    }
    report.coverage.reverse();
    report.diagnostics.reverse();
    report
}

fn to_value(report: &BlastRadiusReport) -> Value {
    serde_json::to_value(report).expect("report serializes")
}

#[test]
fn default_options_match_the_command_defaults() {
    let options = BlastRadiusOptions::default();
    assert_eq!(options.base, ChangedBase::DefaultBranch);
    assert_eq!(options.depth, NonZeroUsize::new(2).unwrap());
    assert_eq!(DEFAULT_DEPTH.get(), 2);
    // Omitted roots scan the defaults; an explicit empty list scans nothing.
    assert_eq!(options.document_roots, None);
    let disabled = BlastRadiusOptions { document_roots: Some(vec![]), ..BlastRadiusOptions::default() };
    assert_ne!(disabled, options);
}

#[test]
fn an_empty_report_writes_every_field() {
    let report = BlastRadiusReport::new(ReportBase { requested: "head".into(), commit: None });
    assert_eq!(REPORT_VERSION, 1);
    assert_eq!(
        serde_json::to_string(&report).expect("serializes"),
        r#"{"version":1,"base":{"requested":"head","commit":null},"changes":[],"brackets":[],"documents":[],"coverage":[],"diagnostics":[]}"#
    );
}

#[test]
fn version_1_serializes_every_row_kind() {
    let expected = json!({
        "version": 1,
        "base": { "requested": "default", "commit": "0123456789abcdef0123456789abcdef01234567" },
        "changes": [
            {
                "status": "added",
                "current": { "path": "darkmatter/docs/guide.md", "owner": null },
                "base": null,
                "language": null,
                "analysis": "not_source",
                "declarations": []
            },
            {
                "status": "moved",
                "current": {
                    "path": "darkmatter/lib/src/user_events/event.rs",
                    "owner": { "manifest": "darkmatter/lib/Cargo.toml", "name": "darkmatter", "area": "darkmatter" }
                },
                "base": {
                    "path": "darkmatter/lib/src/user_events/record.rs",
                    "owner": { "manifest": "darkmatter/lib/Cargo.toml", "name": "darkmatter", "area": "darkmatter" }
                },
                "language": "rust",
                "analysis": "compared",
                "declarations": [{
                    "qualified_name": "UserEvent::title",
                    "kind": "method",
                    "change": "modified",
                    "classes": ["signature", "docs"],
                    "exported": true,
                    "test": false,
                    "interface_changed": true,
                    "current": { "line": 10, "column": 5, "end_line": 12, "end_column": 6 },
                    "base": { "line": 8, "column": 5, "end_line": 10, "end_column": 6 }
                }]
            },
            {
                "status": "deleted",
                "current": null,
                "base": {
                    "path": "sniff/lib/src/old.rs",
                    "owner": { "manifest": "sniff/lib/Cargo.toml", "name": "sniff", "area": "sniff" }
                },
                "language": "rust",
                "analysis": "compared",
                "declarations": []
            }
        ],
        "brackets": [
            {
                "bracket": 1,
                "run": "narrowed",
                "status": "proposed",
                "package": { "manifest": "darkmatter/lib/Cargo.toml", "name": "darkmatter", "area": "darkmatter" },
                "launch_directory": "darkmatter",
                "seam": null,
                "candidates": [
                    {
                        "distance": 1,
                        "proof": "established",
                        "selector": {
                            "runner": "nextest",
                            "package": "darkmatter",
                            "target_kind": "test",
                            "target_name": "l1",
                            "test_name": "events::title",
                            "name_match": "exact",
                            "filter": "package(=darkmatter) & binary(=l1) & test(=events::title)"
                        },
                        "source": {
                            "path": "darkmatter/lib/tests/l1/events.rs",
                            "range": { "line": 3, "column": 1, "end_line": 7, "end_column": 2 }
                        },
                        "evidence": [{
                            "kind": "reference",
                            "steps": [{
                                "location": { "path": "darkmatter/lib/src/user_events/record.rs", "range": null },
                                "owner": "UserEvent::title",
                                "dangling": false
                            }]
                        }]
                    },
                    {
                        "distance": null,
                        "proof": "file_read",
                        "selector": {
                            "runner": "nextest",
                            "package": "darkmatter",
                            "target_kind": "test",
                            "target_name": "l1",
                            "test_name": "events::fixture",
                            "name_match": "exact",
                            "filter": "package(=darkmatter) & binary(=l1) & test(=events::fixture)"
                        },
                        "source": {
                            "path": "darkmatter/lib/tests/l1/events.rs",
                            "range": { "line": 40, "column": 1, "end_line": 44, "end_column": 2 }
                        },
                        "evidence": [{
                            "kind": "file_read",
                            "steps": [{
                                "location": { "path": "darkmatter/lib/src/user_events/record.rs", "range": null },
                                "owner": "UserEvent::title",
                                "dangling": false
                            }]
                        }]
                    }
                ],
                "uses": [],
                "reason": null
            },
            {
                "bracket": 2,
                "run": "full_package",
                "status": "proposed",
                "package": { "manifest": "darkmatter/lib/Cargo.toml", "name": "darkmatter", "area": "darkmatter" },
                "launch_directory": "darkmatter",
                "seam": {
                    "state": "changed",
                    "triggers": [{
                        "kind": "exported_declaration",
                        "path": "darkmatter/lib/src/user_events/event.rs",
                        "declaration": "UserEvent::title"
                    }]
                },
                "candidates": [],
                "uses": [],
                "reason": null
            },
            {
                "bracket": 3,
                "run": "narrowed",
                "status": "needs_review",
                "package": { "manifest": "claudine/lib/Cargo.toml", "name": "claudine", "area": "claudine" },
                "launch_directory": "claudine",
                "seam": null,
                "candidates": [{
                    "distance": 2,
                    "proof": "name_only",
                    "selector": {
                        "runner": "unplaced",
                        "reason": "unproven_target",
                        "nextest": {
                            "package": "claudine",
                            "target_kind": null,
                            "target_name": null,
                            "test_name": null,
                            "name_match": null,
                            "filter": null
                        }
                    },
                    "source": { "path": "claudine/lib/tests/l1/run.rs", "range": null },
                    "evidence": []
                }],
                "uses": [
                    {
                        "kind": "reference",
                        "steps": [{
                            "location": {
                                "path": "claudine/lib/src/events.rs",
                                "range": { "line": 12, "column": 5, "end_line": 12, "end_column": 16 }
                            },
                            "owner": "report_title",
                            "dangling": false
                        }]
                    },
                    {
                        "kind": "reference",
                        "steps": [{
                            "location": {
                                "path": "claudine/lib/src/events.rs",
                                "range": { "line": 30, "column": 5, "end_line": 30, "end_column": 16 }
                            },
                            "owner": "report_title",
                            "dangling": true
                        }]
                    }
                ],
                "reason": "no_trusted_selector"
            }
        ],
        "documents": [{
            "path": "darkmatter/docs/errors/user-events.md",
            "reasons": [
                {
                    "kind": "declared_symbol",
                    "target": "UserEvent::title",
                    "matched_path": "darkmatter/lib/src/user_events/event.rs",
                    "matched_declaration": "UserEvent::title",
                    "location": { "line": 3, "column": 7, "end_line": 3, "end_column": 23 }
                },
                {
                    "kind": "link",
                    "target": "../../lib/src/user_events/record.rs",
                    "matched_path": "darkmatter/lib/src/user_events/record.rs",
                    "matched_declaration": null,
                    "location": { "line": 20, "column": 1, "end_line": 20, "end_column": 40 }
                }
            ]
        }],
        "coverage": [
            { "stage": "changes", "scope": { "kind": "repository" }, "status": "searched", "reason": null },
            {
                "stage": "references",
                "scope": { "kind": "package", "manifest": "darkmatter/lib/Cargo.toml" },
                "status": "limited",
                "reason": "depth_truncated"
            },
            { "stage": "dependents", "scope": { "kind": "repository" }, "status": "limited", "reason": "outside_repository" },
            {
                "stage": "documents",
                "scope": { "kind": "document_root", "path": "darkmatter/docs" },
                "status": "searched",
                "reason": null
            }
        ],
        "diagnostics": []
    });
    // The sample is written in report order, so normalizing changes nothing.
    assert_eq!(to_value(&sample_report()), expected);
    assert_eq!(to_value(&sample_report().normalized()), expected);
}

#[test]
fn order_does_not_depend_on_the_provider() {
    let mut forward = sample_report();
    forward.diagnostics = vec![
        diagnostic("blast-radius/missing-symbol", "darkmatter/docs/a.md", 4, 3),
        diagnostic("blast-radius/ambiguous-symbol", "darkmatter/docs/a.md", 4, 3),
        diagnostic("blast-radius/missing-path", "darkmatter/docs/a.md", 2, 9),
    ];
    let backward = reversed(forward.clone());
    assert_ne!(to_value(&forward), to_value(&backward), "the reversal must change the input order");

    let request = request();
    let from_forward = blast_radius_with(&RecordingProvider::returning(Ok(forward)), &request).expect("report");
    let from_backward = blast_radius_with(&RecordingProvider::returning(Ok(backward)), &request).expect("report");
    assert_eq!(
        serde_json::to_string(&from_forward).expect("serializes"),
        serde_json::to_string(&from_backward).expect("serializes")
    );

    // Changes order by current path, or base path for a deletion.
    let paths: Vec<_> = from_backward
        .changes
        .iter()
        .map(|change| change.current.as_ref().or(change.base.as_ref()).map(|side| side.path.as_str()))
        .collect();
    assert_eq!(
        paths,
        [Some("darkmatter/docs/guide.md"), Some("darkmatter/lib/src/user_events/event.rs"), Some("sniff/lib/src/old.rs")]
    );
    // Brackets in workflow order; a file-read-only candidate after numbered distances.
    let brackets: Vec<_> = from_backward.brackets.iter().map(|entry| entry.bracket).collect();
    assert_eq!(brackets, [Bracket::ChangedSymbols, Bracket::ChangedPackages, Bracket::Dependents]);
    let distances: Vec<_> = from_backward.brackets[0].candidates.iter().map(|candidate| candidate.distance).collect();
    assert_eq!(distances, [Some(1), None]);
    // Diagnostics by location, then code.
    let codes: Vec<_> = from_backward.diagnostics.iter().map(|diagnostic| diagnostic.code.as_str()).collect();
    assert_eq!(
        codes,
        ["blast-radius/missing-path", "blast-radius/ambiguous-symbol", "blast-radius/missing-symbol"]
    );
}

/// At equal distance the stronger proof comes first; a smaller distance
/// beats any proof.
#[test]
fn candidates_order_by_distance_then_proof() {
    let mut report = BlastRadiusReport::new(ReportBase { requested: "head".into(), commit: None });
    report.brackets = vec![BracketEntry {
        bracket: Bracket::ChangedSymbols,
        run: RunKind::Narrowed,
        status: RunStatus::Proposed,
        package: package("darkmatter/lib/Cargo.toml", "darkmatter", Some("darkmatter")),
        launch_directory: Some("darkmatter".into()),
        seam: None,
        candidates: vec![
            candidate(None, Proof::FileRead, "a_reads_fixture", 1),
            candidate(Some(2), Proof::Established, "b_far", 2),
            candidate(Some(1), Proof::NameOnly, "c_lead", 3),
            candidate(Some(1), Proof::Resolved, "d_resolved", 4),
            candidate(Some(1), Proof::Established, "e_established", 5),
            candidate(Some(0), Proof::ChangedTest, "f_changed", 6),
        ],
        uses: vec![],
        reason: None,
    }];
    let ordered: Vec<_> = report
        .normalized()
        .brackets
        .remove(0)
        .candidates
        .into_iter()
        .map(|candidate| match candidate.selector {
            Selector::Nextest(selector) => selector.test_name.expect("test name"),
            Selector::Unplaced { .. } => unreachable!(),
        })
        .collect();
    assert_eq!(ordered, ["f_changed", "e_established", "d_resolved", "c_lead", "b_far", "a_reads_fixture"]);
}

#[test]
fn normalizing_removes_exact_duplicates_only() {
    let mut report = sample_report();
    let coverage = report.coverage[0].clone();
    report.coverage.push(coverage);
    let reason = report.documents[0].reasons[1].clone();
    report.documents[0].reasons.push(reason);
    let normalized = report.normalized();
    assert_eq!(normalized.coverage.len(), 4);
    assert_eq!(normalized.documents[0].reasons.len(), 2);
    assert_eq!(to_value(&normalized), to_value(&sample_report()));
}

#[test]
fn the_provider_receives_the_request_once() {
    let provider = RecordingProvider::returning(Ok(sample_report()));
    assert_eq!(provider.calls(), 0);
    let request = request();
    let report = blast_radius_with(&provider, &request).expect("report");
    assert_eq!(provider.calls(), 1);
    assert_eq!(provider.last_request.borrow().as_ref(), Some(&request));
    assert_eq!(to_value(&report), to_value(&sample_report()));
}

#[test]
fn a_provider_error_produces_no_report() {
    let error = BlastRadiusError::InvalidBase {
        requested: "release/next".into(),
        reason: InvalidBaseReason::UnresolvedReference,
    };
    let provider = RecordingProvider::returning(Err(error.clone()));
    assert_eq!(blast_radius_with(&provider, &request()), Err(error.clone()));
    assert_eq!(provider.calls(), 1);
    assert_eq!(error.code(), "blast-radius/invalid-base");
    assert_eq!(error.to_string(), "base `release/next` does not select a local commit (unresolved_reference)");
}

#[test]
fn fatal_errors_use_the_blast_radius_family() {
    let cases = [
        (BlastRadiusError::NoCheckout { path: PathBuf::from("/tmp/elsewhere") }, "blast-radius/no-checkout"),
        (
            BlastRadiusError::InvalidBase { requested: "upstream".into(), reason: InvalidBaseReason::NoUpstream },
            "blast-radius/invalid-base",
        ),
        (
            BlastRadiusError::GitObservationFailed { reason: GitObservationReason::MergeConflicts },
            "blast-radius/git-observation-failed",
        ),
        (
            BlastRadiusError::InvalidDocumentRoot { root: "../outside".into(), reason: DocumentRootReason::OutsideCheckout },
            "blast-radius/invalid-document-root",
        ),
    ];
    for (error, code) in cases {
        assert_eq!(error.code(), code);
    }
    // Reasons are snake_case tokens, the same in text and in serialized detail.
    for (reason, token) in [
        (InvalidBaseReason::BaseRefNotSymbolic, "base_ref_not_symbolic"),
        (InvalidBaseReason::UnbornHead, "unborn_head"),
    ] {
        assert_eq!(reason.to_string(), token);
        assert_eq!(serde_json::to_value(reason).expect("serializes"), json!(token));
    }
    assert_eq!(serde_json::to_value(GitObservationReason::BaseObjectUnreadable).expect("serializes"), json!("base_object_unreadable"));
    assert_eq!(DocumentRootReason::NotADirectory.as_str(), "not_a_directory");
}

/// Darkmatter links Tree Hugger with the Core grammar tier. In Darkmatter's
/// own build that is all it carries, so the Extended languages exercise the
/// missing-grammar path; a build unified with `hug` carries them, and the
/// outcomes must still agree with availability.
#[test]
fn darkmatter_links_the_core_grammar_tier() {
    use tree_hugger::{GrammarUnavailable, ProgrammingLanguage, SourceFile, TreeHuggerError};

    let core = [
        ProgrammingLanguage::Rust,
        ProgrammingLanguage::Python,
        ProgrammingLanguage::Bash,
        ProgrammingLanguage::JavaScript,
        ProgrammingLanguage::TypeScript,
        ProgrammingLanguage::Lua,
        ProgrammingLanguage::Go,
    ];
    for language in core {
        assert!(language.grammar_available(), "{language} is in the Core tier");
    }

    let dir = tempfile::TempDir::new().expect("temp dir");
    for language in ProgrammingLanguage::all() {
        let path = dir.path().join(format!("empty.{}", language.extensions()[0]));
        std::fs::write(&path, "\n").expect("write source");
        assert_eq!(ProgrammingLanguage::from_path(&path), Some(language), "recognition is never gated");
        match SourceFile::read(&path).expect("read source").parse() {
            Ok(_) => assert!(language.grammar_available(), "{language}"),
            Err(TreeHuggerError::GrammarUnavailable { source, .. }) => {
                assert!(!language.grammar_available(), "{language}");
                assert_eq!(source, GrammarUnavailable { language });
            }
            Err(other) => panic!("{language}: {other}"),
        }
    }
}
