//! Tests for `ci-rollup`.
//!
//! Included from `ci-rollup.rs` via `#[path]` so they can exercise private
//! items; a `tests/` integration crate cannot reach into a `[[bin]]`.

use super::*;
use rstest::rstest;
use serde_json::json;
use std::env;

// ---------------------------------------------------------------------------
// Fixtures
// ---------------------------------------------------------------------------

fn junit(suite: &str, cases: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<testsuites name="nextest-run" tests="0" failures="0" errors="0">
    <testsuite name="{suite}" tests="0" disabled="0" errors="0" failures="0">
{cases}
    </testsuite>
</testsuites>
"#
    )
}

fn passing_case(name: &str) -> String {
    format!(r#"        <testcase name="{name}" classname="pkg" time="0.1"></testcase>"#)
}

fn failing_case(name: &str) -> String {
    format!(
        r#"        <testcase name="{name}" classname="pkg" time="0.1"><failure type="test failure">boom</failure></testcase>"#
    )
}

fn skipped_case(name: &str) -> String {
    format!(r#"        <testcase name="{name}" classname="pkg" time="0.0"><skipped/></testcase>"#)
}

fn record(package: &str, environment: &str, tier: Tier) -> RunRecord {
    RunRecord {
        package: package.to_owned(),
        environment: environment.to_owned(),
        tier,
        artifact: "junit-test".to_owned(),
        degraded: false,
        report_present: true,
        exit_code: 0,
        duration_s: 1,
        counts: Counts::default(),
        failed_tests: Vec::new(),
        skipped_tests: Vec::new(),
        parse_error: None,
        passed_identities: Vec::new(),
        report: None,
    }
}

fn passing_record(package: &str, environment: &str, tier: Tier) -> RunRecord {
    let mut rec = record(package, environment, tier);
    rec.counts = Counts {
        total: 3,
        passed: 3,
        ..Counts::default()
    };
    rec.passed_identities = vec!["pkg::a".into(), "pkg::b".into(), "pkg::c".into()];
    rec
}

/// The repository root. `scripts/` is a workspace of its own, so the manifest
/// directory is one level down.
/// The repository checkout these fixtures read.
///
/// `CARGO_MANIFEST_DIR` is baked in at compile time, so a nextest archive built
/// on one host and run on another — which is exactly how the `wsl2-ubuntu` cell
/// runs — resolves it to a path the guest does not have. Falling back to the
/// run-time working directory finds the remapped checkout there; `.github/ci`
/// is the marker because every fixture below reads something under it.
fn repo_root() -> PathBuf {
    let baked = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("scripts/ has a parent")
        .to_path_buf();
    if is_checkout(&baked) {
        return baked;
    }
    env::current_dir()
        .ok()
        .and_then(|cwd| cwd.ancestors().find(|a| is_checkout(a)).map(Path::to_path_buf))
        .unwrap_or(baked)
}

fn is_checkout(path: &Path) -> bool {
    path.join(".github/ci").is_dir()
}

/// [`repo_root`], but `None` when no checkout is reachable at all.
///
/// A fixture that reads the real tree must distinguish "the archive is running
/// somewhere without the sources" from a genuine contract failure.
fn checkout_root() -> Option<PathBuf> {
    let root = repo_root();
    is_checkout(&root).then_some(root)
}

fn expectation(package: &str, environment: &str, tier: Tier) -> ExpectedCell {
    ExpectedCell::new(
        CellKey {
            package: package.to_owned(),
            environment: environment.to_owned(),
            tier,
        },
        String::new(),
    )
}

/// A well-formed, owned, unexpired governed capability gap. Tests that
/// exercise a *malformed* one mutate this rather than restating every field.
fn gap() -> DeclaredGap {
    DeclaredGap {
        owner: "@yankeeinlondon".to_owned(),
        reason: "tmux has no Windows port".to_owned(),
        expiry: "2027-01-31".to_owned(),
        capability: "tmux".to_owned(),
        policy: POLICY_LINK.to_owned(),
        closes: "features/_unscheduled/windows-l2-ci-leg".to_owned(),
    }
}

fn exclusion() -> Exclusion {
    Exclusion {
        exclusion_class: "promotion-pending".to_owned(),
        owner: "@yankeeinlondon".to_owned(),
        reason: "blocked on the canonical recipe set".to_owned(),
        expiry: None,
    }
}

#[test]
fn an_exclusion_renders_its_expiry_only_when_it_has_one() {
    let time_bounded = Exclusion {
        exclusion_class: "time-bounded".to_owned(),
        expiry: Some("2026-10-31".to_owned()),
        ..exclusion()
    };
    assert!(time_bounded.describe().contains("expires 2026-10-31"));
    assert!(!exclusion().describe().contains("expires"));
}

/// The four standard environments, shaped like the checked-in
/// `environments.json`: tmux on Linux/macOS, headless browser and Node on
/// Linux, and an archive-only WSL2 environment hosted by Windows. Every
/// absence the table governs (tmux and headless_browser off ubuntu) is a
/// GOVERNED absence here too.
fn test_environments() -> Vec<Environment> {
    let governed_gap = |reason: &str| Capability::Governed {
        available: false,
        reason: reason.to_owned(),
        owner: "@yankeeinlondon".to_owned(),
        expiry: "2027-01-31".to_owned(),
        closes: String::new(),
    };
    let plain = |tmux: bool, browser: bool, node: bool, archive: bool| {
        BTreeMap::from([
            ("tmux".to_owned(), Capability::Available(tmux)),
            (
                "headless_browser".to_owned(),
                Capability::Available(browser),
            ),
            ("node_pnpm".to_owned(), Capability::Available(node)),
            ("archive_only".to_owned(), Capability::Available(archive)),
        ])
    };
    let with_governed_absences = |mut caps: BTreeMap<String, Capability>| {
        caps.insert("tmux".to_owned(), governed_gap("tmux has no Windows port"));
        caps.insert(
            "headless_browser".to_owned(),
            governed_gap("the browser tier is Linux-hosted in CI"),
        );
        caps
    };
    vec![
        Environment {
            name: "ubuntu-latest".to_owned(),
            capabilities: plain(true, true, true, false),
        },
        Environment {
            name: "windows-latest".to_owned(),
            capabilities: with_governed_absences(plain(false, false, false, false)),
        },
        Environment {
            name: "macos-latest".to_owned(),
            capabilities: {
                let mut caps = plain(true, false, false, false);
                caps.insert(
                    "headless_browser".to_owned(),
                    governed_gap("the browser tier is Linux-hosted in CI"),
                );
                caps
            },
        },
        Environment {
            name: "wsl2-ubuntu".to_owned(),
            capabilities: with_governed_absences(plain(false, false, false, true)),
        },
    ]
}

/// A gating package's policy. Its area follows the repo's commonest layout — a
/// library and its `-cli` companion share one area — so an area-scoped fixture
/// exercises the grouping rather than a one-package-per-area degenerate case.
/// The real derivation is the planner's, from the manifest directory.
fn policy(package: &str) -> PackagePolicy {
    PackagePolicy {
        package: package.to_owned(),
        area: package.trim_end_matches("-cli").to_owned(),
        gates: true,
        tiers: vec![Tier::L1],
        l2_backends: Vec::new(),
        companion_suites: Vec::new(),
        lint_companion_suites: Vec::new(),
        exclusion: None,
    }
}

/// Classify with the given expectations and records and nothing else.
fn classify_simple(expected: &[ExpectedCell], records: &[RunRecord]) -> Vec<Cell> {
    let expected_tests = BTreeMap::new();
    classify(&ClassifyInputs {
        expected,
        records,
        statuses: &[],
        builds: &BTreeMap::new(),
        expected_tests: &expected_tests,
    })
}

/// A cell's counts where the test's subject is the tally rather than its
/// availability. Absence fails here, so a regression that erases a measurement
/// cannot pass as a zero.
fn measured_counts(cell: &Cell) -> Counts {
    cell.counts.expect("the cell measured its tests")
}

fn only_cell(cells: Vec<Cell>) -> Cell {
    assert_eq!(cells.len(), 1, "expected exactly one cell, got {cells:#?}");
    cells.into_iter().next().unwrap()
}

/// A rollup that does not know what was scheduled — the shape of a document
/// written before the schedule field existed, which the verdict must treat as
/// "cannot say" and fail closed.
fn rollup_of(cells: Vec<Cell>, scope: &[&str]) -> Rollup {
    Rollup {
        schema_version: RESULT_SCHEMA_VERSION,
        run_id: None,
        scope: scope.iter().map(|s| (*s).to_owned()).collect(),
        areas: derived_areas(&cells),
        area_scope: Vec::new(),
        accepted_evidence: accepted_evidence(&cells),
        scope_degraded: false,
        scheduled: None,
        builds: Vec::new(),
        unplanned_completions: Vec::new(),
        records: Vec::new(),
        cells,
    }
}

fn cell_key(package: &str, environment: &str, tier: Tier) -> CellKey {
    CellKey {
        package: package.to_owned(),
        environment: environment.to_owned(),
        tier,
    }
}

fn blocks_with_rule(findings: &[Finding], rule: &str) -> bool {
    findings
        .iter()
        .any(|f| f.severity == Severity::Block && f.rule == rule)
}

fn any_block(findings: &[Finding]) -> bool {
    findings.iter().any(|f| f.severity == Severity::Block)
}

// ---------------------------------------------------------------------------
// JUnit parsing
// ---------------------------------------------------------------------------

#[test]
fn parses_pass_fail_and_skip_into_exact_identities() {
    let xml = junit(
        "biscuit-file",
        &[passing_case("mod::ok"), failing_case("mod::bad"), skipped_case("mod::gone")].join("\n"),
    );

    let report = parse_junit(&xml).expect("well-formed document");

    assert_eq!(
        report.counts,
        Counts {
            total: 3,
            passed: 1,
            failed: 1,
            skipped: 1,
            errored: 0,
        }
    );
    assert_eq!(report.failed_tests, vec!["biscuit-file::mod::bad"]);
    assert_eq!(report.skipped_tests, vec!["biscuit-file::mod::gone"]);
    assert_eq!(report.passed_tests, vec!["biscuit-file::mod::ok"]);
}

#[test]
fn parses_self_closing_testcase_as_a_pass() {
    let xml = junit(
        "pkg",
        r#"        <testcase name="a" classname="pkg" time="0.1"/>"#,
    );
    let report = parse_junit(&xml).unwrap();
    assert_eq!(report.counts.passed, 1);
    assert_eq!(report.counts.total, 1);
}

#[test]
fn counts_an_error_element_as_not_passing() {
    let xml = junit(
        "pkg",
        r#"        <testcase name="a" classname="pkg"><error type="panic">x</error></testcase>"#,
    );
    let report = parse_junit(&xml).unwrap();
    assert_eq!(report.counts.errored, 1);
    assert_eq!(report.counts.passed, 0);
    assert_eq!(report.counts.bad(), 1);
}

#[test]
fn rejects_truncated_xml_rather_than_reporting_a_partial_pass() {
    let full = junit("pkg", &passing_case("a"));
    let truncated = &full[..full.len() / 2];

    let err = parse_junit(truncated).expect_err("truncated document must not parse");
    let message = format!("{err:#}");
    assert!(
        message.contains("truncated") || message.contains("malformed"),
        "unhelpful error: {message}"
    );
}

#[test]
fn rejects_malformed_xml() {
    let err = parse_junit("<testsuites><testsuite></testsuites>").expect_err("mismatched tags");
    assert!(format!("{err:#}").contains("malformed"));
}

#[test]
fn rejects_a_document_that_is_not_junit() {
    let err = parse_junit(r#"<?xml version="1.0"?><coverage lines="4"/>"#)
        .expect_err("not a JUnit document");
    assert!(format!("{err:#}").contains("no <testsuites>"));
}

#[test]
fn parses_an_empty_but_valid_report_as_zero_tests() {
    let report = parse_junit(r#"<testsuites name="nextest-run" tests="0"></testsuites>"#).unwrap();
    assert_eq!(report.counts.total, 0);
}

// ---------------------------------------------------------------------------
// Cell states — all seven
// ---------------------------------------------------------------------------

#[test]
fn state_pass_requires_an_executed_test() {
    let cells = classify_simple(
        &[expectation("a", "ubuntu-latest", Tier::L1)],
        &[passing_record("a", "ubuntu-latest", Tier::L1)],
    );
    assert_eq!(only_cell(cells).state, CellState::Pass);
}

#[test]
fn state_fail_when_any_test_failed() {
    let mut rec = passing_record("a", "ubuntu-latest", Tier::L1);
    rec.counts.failed = 1;
    rec.counts.total += 1;
    rec.failed_tests = vec!["pkg::bad".into()];

    let cells = classify_simple(&[expectation("a", "ubuntu-latest", Tier::L1)], &[rec]);
    assert_eq!(only_cell(cells).state, CellState::Fail);
}

#[test]
fn state_skip_when_evidence_exists_but_nothing_executed() {
    let mut rec = record("a", "ubuntu-latest", Tier::L2);
    rec.counts = Counts {
        total: 2,
        skipped: 2,
        ..Counts::default()
    };
    rec.skipped_tests = vec!["pkg::x".into(), "pkg::y".into()];

    let cell = only_cell(classify_simple(
        &[expectation("a", "ubuntu-latest", Tier::L2)],
        &[rec],
    ));
    assert_eq!(cell.state, CellState::Skip);
    assert_ne!(cell.state, CellState::Pass, "an all-skipped tier is never PASS");
}

/// R10: a scheduled package whose invocation selects zero tests records
/// NOTHING TO RUN — neither a pass implying coverage nor a blocking missing
/// result, and never conflated with NOT SCHEDULED.
#[test]
fn state_nothing_to_run_when_the_invocation_selects_zero_tests() {
    let rec = record("tabby", "ubuntu-latest", Tier::L1);
    let cell = only_cell(classify_simple(
        &[expectation("tabby", "ubuntu-latest", Tier::L1)],
        &[rec],
    ));
    assert_eq!(cell.state, CellState::NothingToRun);
    assert_ne!(cell.state, CellState::Pass, "a zero-test package is not a pass");
    assert!(!cell.state.blocks(), "NOTHING TO RUN never blocks");
    assert!(cell.reasons.iter().any(|r| r.contains("zero tests")));
}

#[test]
fn state_missing_when_scheduled_but_no_artifact_exists() {
    let cell = only_cell(classify_simple(
        &[expectation("claudine", "ubuntu-latest", Tier::L1)],
        &[],
    ));
    assert_eq!(cell.state, CellState::Missing);
    assert!(cell.state.blocks());
}

#[test]
fn state_missing_when_nextest_produced_no_report() {
    let mut rec = record("a", "ubuntu-latest", Tier::L1);
    rec.report_present = false;
    rec.exit_code = 0;

    let cell = only_cell(classify_simple(
        &[expectation("a", "ubuntu-latest", Tier::L1)],
        &[rec],
    ));
    assert_eq!(cell.state, CellState::Missing);
    assert!(cell.reasons.iter().any(|r| r.contains("staged no report")));
}

#[test]
fn state_missing_when_the_report_is_unreadable() {
    let mut rec = record("a", "ubuntu-latest", Tier::L1);
    rec.parse_error = Some("truncated JUnit XML".to_owned());

    let cell = only_cell(classify_simple(
        &[expectation("a", "ubuntu-latest", Tier::L1)],
        &[rec],
    ));
    assert_eq!(cell.state, CellState::Missing);
}

/// AC13 at the seam that decides it, rather than at the renderer that shows
/// it. Both MISSING shapes carry `Counts::default()` internally, and only the
/// absence of the measurement keeps them distinguishable from an invocation
/// that ran and selected zero tests.
#[test]
fn a_cell_with_no_readable_report_measures_no_counts() {
    let nothing_reported = only_cell(classify_simple(
        &[expectation("a", "ubuntu-latest", Tier::L1)],
        &[],
    ));
    assert_eq!(nothing_reported.state, CellState::Missing);
    assert_eq!(nothing_reported.counts, None, "nothing measured this cell's tests");

    let mut rec = record("a", "ubuntu-latest", Tier::L1);
    rec.parse_error = Some("truncated JUnit XML".to_owned());
    let unreadable = only_cell(classify_simple(
        &[expectation("a", "ubuntu-latest", Tier::L1)],
        &[rec],
    ));
    assert_eq!(unreadable.state, CellState::Missing);
    assert_eq!(unreadable.counts, None, "an unreadable report is not a measurement");
}

#[test]
fn state_not_scheduled_for_a_package_outside_the_run_scope() {
    let policies = vec![policy("homelab")];
    let scope = BTreeSet::new();

    let expected = expected_cells(&policies, &scope, &test_environments());
    assert!(expected.is_empty(), "an out-of-scope package schedules nothing");

    // With no expectation and no evidence there is no cell at all, which the
    // grid renders as NOT SCHEDULED.
    let cells = classify_simple(&expected, &[]);
    assert!(cells.is_empty());
}

/// R10: a `gates = false` package records NOT SCHEDULED *with its governance
/// metadata* — visible, owned, and never conflated with NOTHING TO RUN.
#[test]
fn state_not_scheduled_for_an_excluded_package_carries_governance() {
    let mut excluded_policy = policy("test-toolkit");
    excluded_policy.gates = false;
    excluded_policy.exclusion = Some(exclusion());
    let scope: BTreeSet<String> = ["test-toolkit".to_owned()].into_iter().collect();

    let expected = expected_cells(&[excluded_policy], &scope, &test_environments());
    assert_eq!(
        expected.len(),
        4,
        "an excluded package renders one governed cell per environment"
    );

    let cells = classify_simple(&expected, &[]);
    for cell in &cells {
        assert_eq!(cell.state, CellState::NotScheduled);
        assert!(!cell.state.blocks(), "NOT SCHEDULED never blocks");
        assert!(!cell.scheduled);
        assert!(
            cell.reasons.iter().any(|r| r.contains("promotion-pending")
                && r.contains("@yankeeinlondon")),
            "the exclusion's governance must reach the rendered cell: {:?}",
            cell.reasons
        );
    }
}

/// Evidence for a `gates = false` package means CI ran something policy
/// excludes: reported honestly, and the verdict blocks on the disagreement.
#[test]
fn evidence_for_an_excluded_package_blocks_as_unscheduled_evidence() {
    let mut excluded_policy = policy("test-toolkit");
    excluded_policy.gates = false;
    excluded_policy.exclusion = Some(exclusion());
    let scope: BTreeSet<String> = ["test-toolkit".to_owned()].into_iter().collect();
    let expected = expected_cells(&[excluded_policy], &scope, &test_environments());

    let cells = classify_simple(
        &expected,
        &[passing_record("test-toolkit", "ubuntu-latest", Tier::L1)],
    );
    let cell = cells
        .iter()
        .find(|cell| cell.key.environment == "ubuntu-latest")
        .expect("the cell with evidence exists");
    assert_eq!(
        cell.state,
        CellState::Pass,
        "a leg that ran and passed is not NOT SCHEDULED"
    );

    let findings = verdict(
        &rollup_of(cells, &["test-toolkit"]),
        &Baseline::default(),
        None,
    );
    assert!(blocks_with_rule(&findings, "cell-unscheduled-evidence"));
}

#[test]
fn state_policy_gap_when_the_capability_is_governed_and_absent() {
    let mut expectation = expectation("biscuit-terminal-cli", "windows-latest", Tier::L2);
    expectation.backends = vec!["tmux".to_owned(), "wezterm".to_owned()];
    expectation.gap = Some(GapStatus::Governed(gap()));

    // The tier "passes" only because every test early-returned; without a
    // provisioned backend that is a policy gap, not a green cell.
    let record = passing_record("biscuit-terminal-cli", "windows-latest", Tier::L2);

    let cell = only_cell(classify_simple(&[expectation], &[record]));
    assert_eq!(cell.state, CellState::PolicyGap);
    assert!(cell.state.blocks());
}

#[test]
fn no_policy_gap_on_an_environment_that_can_host_the_tier() {
    let expectation = expectation("biscuit-terminal-cli", "ubuntu-latest", Tier::L2);

    let cell = only_cell(classify_simple(
        &[expectation],
        &[passing_record("biscuit-terminal-cli", "ubuntu-latest", Tier::L2)],
    ));
    assert_eq!(cell.state, CellState::Pass);
}

/// A plain `false` in the capability table — no owner, no reason, no expiry —
/// is an UNGOVERNED gap: rendered POLICY GAP and never excused.
#[test]
fn an_ungoverned_policy_gap_is_named_as_ungoverned() {
    let mut expectation = expectation("biscuit-tui-cli", "windows-latest", Tier::L2);
    expectation.backends = vec!["tmux".to_owned()];
    expectation.gap = Some(GapStatus::Ungoverned);

    let cell = only_cell(classify_simple(
        &[expectation],
        &[passing_record("biscuit-tui-cli", "windows-latest", Tier::L2)],
    ));

    assert_eq!(cell.state, CellState::PolicyGap);
    assert!(cell.declared_gap.is_none());
    assert!(cell.reasons.iter().any(|r| r.contains("UNGOVERNED")));
}

/// The measured case: `needs:` skips the whole matrix, GitHub never evaluates
/// the matrix context, and no artifact exists for any leg.
#[test]
fn a_failing_lint_is_never_blamed_for_a_missing_l1_cell() {
    // `needs: lint` was removed from the test job, so lint gates nothing.
    // Blaming any failing job for the package sent claudine's triage at lint in
    // run 30427703024 for MISSING L1 cells lint could not have caused.
    let statuses = vec![ProducerStatus {
        package: "claudine-cli".to_owned(),
        job: "lint".to_owned(),
        result: "failure".to_owned(),
        environment: "ubuntu-latest".to_owned(),
        detail: None,
        companion: None,
        companions: BTreeMap::new(),
        duration_s: None,
        dependents: Vec::new(),
        build: None,
        timings: None,
    }];
    let expected_tests = BTreeMap::new();

    let cell = only_cell(classify(&ClassifyInputs {
        expected: &[expectation("claudine-cli", "windows-latest", Tier::L1)],
        records: &[],
        statuses: &statuses,
        builds: &BTreeMap::new(),
        expected_tests: &expected_tests,
    }));

    // Still MISSING and still blocking — only the attribution changes.
    assert_eq!(cell.state, CellState::Missing);
    assert!(cell.state.blocks());
    assert!(
        !cell.reasons.iter().any(|r| r.contains("upstream job")),
        "lint gates no tier, so it must not be named as an upstream cause: {:?}",
        cell.reasons
    );
    assert!(
        cell.reasons.iter().any(|r| r.contains("no report")),
        "the cell must still explain what IT observed: {:?}",
        cell.reasons
    );
}

/// A producer that knows WHY it has no evidence must be able to say so.
///
/// "Scheduled but produced no report at all" is equally true of a WSL2 guest
/// that died mid-suite and of a tier that ran no tests, and only the producer
/// can tell them apart.
#[test]
fn a_producer_detail_explains_why_a_cell_has_no_evidence() {
    let statuses = vec![ProducerStatus {
        package: "claudine-cli".to_owned(),
        job: "L1".to_owned(),
        result: "failure".to_owned(),
        environment: "wsl2-ubuntu".to_owned(),
        detail: Some("the WSL2 guest became unreachable after the test step".to_owned()),
        companion: None,
        companions: BTreeMap::new(),
        duration_s: None,
        dependents: Vec::new(),
        build: None,
        timings: None,
    }];
    let expected_tests = BTreeMap::new();

    let cell = only_cell(classify(&ClassifyInputs {
        expected: &[expectation("claudine-cli", "wsl2-ubuntu", Tier::L1)],
        records: &[],
        statuses: &statuses,
        builds: &BTreeMap::new(),
        expected_tests: &expected_tests,
    }));

    assert_eq!(cell.state, CellState::Missing);
    assert!(
        cell.reasons.iter().any(|r| r.contains("guest became unreachable")),
        "the producer's own explanation must reach the rendered cell: {:?}",
        cell.reasons
    );
}

/// L2 *does* declare `needs: test`, so a failing L1 is a real gating edge and
/// must still be named — the fix narrows attribution, it does not remove it.
#[test]
fn a_failing_l1_is_still_blamed_for_a_missing_l2_cell() {
    let statuses = vec![ProducerStatus {
        package: "darkmatter-cli".to_owned(),
        job: "L1".to_owned(),
        result: "failure".to_owned(),
        environment: "ubuntu-latest".to_owned(),
        detail: None,
        companion: None,
        companions: BTreeMap::new(),
        duration_s: None,
        dependents: Vec::new(),
        build: None,
        timings: None,
    }];
    let expected_tests = BTreeMap::new();

    let cell = only_cell(classify(&ClassifyInputs {
        expected: &[expectation("darkmatter-cli", "ubuntu-latest", Tier::L2)],
        records: &[],
        statuses: &statuses,
        builds: &BTreeMap::new(),
        expected_tests: &expected_tests,
    }));

    assert_eq!(cell.state, CellState::Missing);
    assert!(
        cell.reasons
            .iter()
            .any(|r| r.contains("upstream job") && r.contains("L1")),
        "a real `needs:` edge must still be attributed: {:?}",
        cell.reasons
    );
    // The cell's own observation leads; the upstream edge is context.
    assert!(
        cell.reasons[0].contains("no report"),
        "the leading reason must be what this cell observed: {:?}",
        cell.reasons
    );
}

#[test]
fn evidence_for_an_unscheduled_cell_is_reported_not_dropped() {
    let cells = classify_simple(&[], &[passing_record("ghost", "ubuntu-latest", Tier::L1)]);
    let cell = only_cell(cells);
    assert!(!cell.scheduled);
    assert!(cell.reasons.iter().any(|r| r.contains("did not schedule")));
}

/// The capability table carries the governance, so no further declaration is
/// needed to render POLICY GAP.
#[test]
fn a_governed_policy_gap_renders_policy_gap() {
    let mut expectation = expectation("biscuit-terminal-cli", "windows-latest", Tier::L2);
    expectation.backends = vec!["tmux".to_owned()];
    expectation.gap = Some(GapStatus::Governed(gap()));

    let cell = only_cell(classify_simple(
        &[expectation],
        &[passing_record("biscuit-terminal-cli", "windows-latest", Tier::L2)],
    ));

    assert_eq!(cell.state, CellState::PolicyGap);
    assert!(cell.reasons.iter().any(|r| r.contains("governed policy gap")));
}

/// A governed gap explains the absence of evidence, so the cell must not read
/// MISSING — nobody failed to upload anything.
#[test]
fn a_governed_gap_with_no_evidence_is_policy_gap_not_missing() {
    let mut expectation = expectation("biscuit-tui-cli", "windows-latest", Tier::L2);
    expectation.backends = vec!["tmux".to_owned()];
    expectation.gap = Some(GapStatus::Governed(gap()));

    let cell = only_cell(classify_simple(&[expectation], &[]));
    assert_eq!(cell.state, CellState::PolicyGap);
    assert!(cell.state.blocks());
}

/// A real failure is more actionable than a config classification, so it wins
/// even inside a governed gap.
#[test]
fn a_real_failure_outranks_a_governed_gap() {
    let mut expectation = expectation("biscuit-tui-cli", "windows-latest", Tier::L2);
    expectation.gap = Some(GapStatus::Governed(gap()));

    let mut rec = passing_record("biscuit-tui-cli", "windows-latest", Tier::L2);
    rec.counts.failed = 1;
    rec.failed_tests = vec!["t::x".into()];

    let cell = only_cell(classify_simple(&[expectation], &[rec]));
    assert_eq!(cell.state, CellState::Fail);
    assert!(
        cell.reasons.iter().any(|r| r.contains("governed policy gap")),
        "the gap must still be recorded in reasons"
    );
}

/// Backstop: `gates = false` with no parseable exclusion is a shape the scope
/// job's validation is supposed to reject — but the rollup must still render
/// the package as NOT SCHEDULED rather than vanish it from the grid.
#[test]
fn a_gates_false_package_without_exclusion_metadata_still_renders_not_scheduled() {
    let mut excluded = policy("mystery");
    excluded.gates = false;
    excluded.exclusion = None;
    let scope: BTreeSet<String> = ["mystery".to_owned()].into_iter().collect();

    let expected = expected_cells(&[excluded], &scope, &test_environments());
    assert_eq!(expected.len(), 4, "one NOT SCHEDULED cell per environment");

    let cells = classify_simple(&expected, &[]);
    for cell in &cells {
        assert_eq!(cell.state, CellState::NotScheduled);
        assert!(
            cell.reasons.iter().any(|r| r.contains("ungoverned")),
            "the missing governance must be named: {:?}",
            cell.reasons
        );
    }
}

/// R12's guard: a green Rust JUnit report must never hide a failed companion
/// suite (or fixture, or backend proof). The producer job's own `failure`
/// status downgrades the cell; status evidence can worsen a cell, never
/// improve it.
#[test]
fn a_producer_failure_downgrades_a_green_report() {
    let statuses = vec![ProducerStatus {
        package: "homelab-server".to_owned(),
        job: "L1".to_owned(),
        result: "failure".to_owned(),
        environment: "ubuntu-latest".to_owned(),
        detail: Some(
            "companion suite homelab-frontend FAILED; the Rust JUnit report does not cover it"
                .to_owned(),
        ),
        companion: None,
        companions: BTreeMap::new(),
        duration_s: None,
        dependents: Vec::new(),
        build: None,
        timings: None,
    }];
    let expected_tests = BTreeMap::new();

    let cell = only_cell(classify(&ClassifyInputs {
        expected: &[expectation("homelab-server", "ubuntu-latest", Tier::L1)],
        records: &[passing_record("homelab-server", "ubuntu-latest", Tier::L1)],
        statuses: &statuses,
        builds: &BTreeMap::new(),
        expected_tests: &expected_tests,
    }));

    assert_eq!(cell.state, CellState::Fail);
    assert!(
        cell.reasons.iter().any(|r| r.contains("homelab-frontend")),
        "the companion suite's failure must be named: {:?}",
        cell.reasons
    );

    let findings = verdict(
        &rollup_of(vec![cell], &["homelab-server"]),
        &Baseline::default(),
        None,
    );
    assert!(blocks_with_rule(&findings, "cell-failed"));
}

/// The symmetric case: a `success` producer status can never upgrade a red
/// cell.
#[test]
fn a_producer_success_never_upgrades_a_failing_cell() {
    let statuses = vec![ProducerStatus {
        package: "sniff-detection-cli".to_owned(),
        job: "L1".to_owned(),
        result: "success".to_owned(),
        environment: "ubuntu-latest".to_owned(),
        detail: None,
        companion: None,
        companions: BTreeMap::new(),
        duration_s: None,
        dependents: Vec::new(),
        build: None,
        timings: None,
    }];
    let expected_tests = BTreeMap::new();
    let mut rec = passing_record("sniff-detection-cli", "ubuntu-latest", Tier::L1);
    rec.counts.failed = 1;
    rec.failed_tests = vec!["sniff-detection-cli::x".into()];

    let cell = only_cell(classify(&ClassifyInputs {
        expected: &[expectation("sniff-detection-cli", "ubuntu-latest", Tier::L1)],
        records: &[rec],
        statuses: &statuses,
        builds: &BTreeMap::new(),
        expected_tests: &expected_tests,
    }));
    assert_eq!(cell.state, CellState::Fail);
}

// ---------------------------------------------------------------------------
// Declared companion suites must leave evidence (R12)
// ---------------------------------------------------------------------------

fn companion_expectation(package: &str, environment: &str) -> ExpectedCell {
    let mut expectation = expectation(package, environment, Tier::L1);
    expectation.companion_suites = vec!["homelab-frontend".to_owned()];
    expectation
}

fn companion_status(result: &str, companion: Option<&str>) -> ProducerStatus {
    ProducerStatus {
        package: "homelab-server".to_owned(),
        job: "L1".to_owned(),
        result: result.to_owned(),
        environment: "ubuntu-latest".to_owned(),
        detail: None,
        companion: companion.map(str::to_owned),
        companions: BTreeMap::new(),
        duration_s: None,
        dependents: Vec::new(),
        build: None,
        timings: None,
    }
}

/// The companion expectation is capability-derived: the suite only runs where
/// Node/pnpm can be provisioned.
#[test]
fn companion_suites_are_expected_only_on_node_capable_environments() {
    let mut homelab = policy("homelab-server");
    homelab.companion_suites = vec!["homelab-frontend".to_owned()];
    let scope: BTreeSet<String> = ["homelab-server".to_owned()].into_iter().collect();

    let expected = expected_cells(&[homelab], &scope, &test_environments());
    let with_companion: BTreeSet<&str> = expected
        .iter()
        .filter(|cell| !cell.companion_suites.is_empty())
        .map(|cell| cell.key.environment.as_str())
        .collect();
    assert_eq!(with_companion, ["ubuntu-latest"].into_iter().collect());
}

#[test]
fn a_successful_companion_keeps_the_cell_green() {
    let statuses = vec![companion_status("success", Some("success"))];
    let expected_tests = BTreeMap::new();

    let cell = only_cell(classify(&ClassifyInputs {
        expected: &[companion_expectation("homelab-server", "ubuntu-latest")],
        records: &[passing_record("homelab-server", "ubuntu-latest", Tier::L1)],
        statuses: &statuses,
        builds: &BTreeMap::new(),
        expected_tests: &expected_tests,
    }));
    assert_eq!(cell.state, CellState::Pass);
}

/// The hole R12 names: a SKIPPED companion step leaves no evidence anywhere
/// else, so a scope-derivation bug or a capability flip rendered PASS. The
/// recorded outcome downgrades the cell exactly as a failure does.
#[test]
fn a_skipped_companion_downgrades_a_green_report() {
    let statuses = vec![companion_status("success", Some("skipped"))];
    let expected_tests = BTreeMap::new();

    let cell = only_cell(classify(&ClassifyInputs {
        expected: &[companion_expectation("homelab-server", "ubuntu-latest")],
        records: &[passing_record("homelab-server", "ubuntu-latest", Tier::L1)],
        statuses: &statuses,
        builds: &BTreeMap::new(),
        expected_tests: &expected_tests,
    }));

    assert_eq!(cell.state, CellState::Fail);
    assert!(
        cell.reasons
            .iter()
            .any(|r| r.contains("homelab-frontend") && r.contains("never ran")),
        "the skipped companion must be named: {:?}",
        cell.reasons
    );

    let findings = verdict(
        &rollup_of(vec![cell], &["homelab-server"]),
        &Baseline::default(),
        None,
    );
    assert!(blocks_with_rule(&findings, "cell-failed"));
}

/// An old or broken producer that reports no companion outcome at all is no
/// better than a skipped one.
#[test]
fn a_companion_with_no_reported_outcome_downgrades_a_green_report() {
    let statuses = vec![companion_status("success", None)];
    let expected_tests = BTreeMap::new();

    let cell = only_cell(classify(&ClassifyInputs {
        expected: &[companion_expectation("homelab-server", "ubuntu-latest")],
        records: &[passing_record("homelab-server", "ubuntu-latest", Tier::L1)],
        statuses: &statuses,
        builds: &BTreeMap::new(),
        expected_tests: &expected_tests,
    }));
    assert_eq!(cell.state, CellState::Fail);
}

/// The same rule on the lint cell: a declared companion suite lints too, so a
/// green clippy result must not hide a companion lint that never ran.
#[test]
fn a_skipped_companion_downgrades_a_green_lint() {
    let mut homelab = policy("homelab-server");
    homelab.companion_suites = vec!["homelab-frontend".to_owned()];
    homelab.lint_companion_suites = vec!["homelab-frontend".to_owned()];
    let statuses = vec![ProducerStatus {
        package: "homelab-server".to_owned(),
        job: "lint".to_owned(),
        result: "success".to_owned(),
        environment: "ubuntu-latest".to_owned(),
        detail: None,
        companion: Some("skipped".to_owned()),
        companions: BTreeMap::new(),
        duration_s: None,
        dependents: Vec::new(),
        build: None,
        timings: None,
    }];

    let cells = status_cells(
        &statuses,
        &scope_of(&["homelab-server"]),
        &[],
        &[homelab],
        &[],
    );
    let cell = only_cell(cells);
    assert_eq!(cell.key.tier, Tier::parse("lint"));
    assert_eq!(cell.state, CellState::Fail);
}

/// The other half of that rule: a companion with no lint recipe is not the
/// lint cell's to evidence. `repo-deps` owns ten Python contract suites and no
/// lint companion at all, so a lint cell that demanded companion evidence from
/// its declaration alone would fail every one of its runs.
#[test]
fn a_test_only_companion_does_not_downgrade_a_green_lint() {
    let mut owner = policy("repo-deps");
    owner.companion_suites = vec!["test_schema.py".to_owned()];
    owner.lint_companion_suites = Vec::new();
    let statuses = vec![ProducerStatus {
        package: "repo-deps".to_owned(),
        job: "lint".to_owned(),
        result: "success".to_owned(),
        environment: "ubuntu-latest".to_owned(),
        detail: None,
        companion: None,
        companions: BTreeMap::new(),
        duration_s: Some(42.0),
        dependents: Vec::new(),
        build: None,
        timings: None,
    }];

    let cell = only_cell(status_cells(
        &statuses,
        &scope_of(&["repo-deps"]),
        &[],
        &[owner],
        &[],
    ));
    assert_eq!(cell.state, CellState::Pass, "{:?}", cell.reasons);
    assert!(cell.companions.is_empty());
    assert_eq!(
        cell.duration_s, Some(42.0),
        "R14: the lint COMMAND's duration reaches the cell, because no JUnit \
         report carries it"
    );
}

/// AC13: an unmeasured lint command is absent, never a `0` a reader would take
/// for an instantaneous clippy run.
#[test]
fn a_lint_status_with_no_duration_records_none() {
    let statuses = vec![ProducerStatus {
        package: "queue".to_owned(),
        job: "lint".to_owned(),
        result: "failure".to_owned(),
        environment: "ubuntu-latest".to_owned(),
        detail: None,
        companion: None,
        companions: BTreeMap::new(),
        duration_s: None,
        dependents: Vec::new(),
        build: None,
        timings: None,
    }];
    let cell = only_cell(status_cells(
        &statuses,
        &scope_of(&["queue"]),
        &[],
        &[policy("queue")],
        &[],
    ));
    assert_eq!(cell.duration_s, None);
    let rendered = serde_json::to_string(&rollup_of(vec![cell], &["queue"]))
        .expect("the rollup serializes");
    assert!(
        !rendered.contains("\"companions\""),
        "a cell with no companions declares none rather than an empty list: {rendered}"
    );
}

// ---------------------------------------------------------------------------
// status_cells: job results -> cell states
// ---------------------------------------------------------------------------

#[test]
fn status_cells_map_each_job_result_to_a_cell_state() {
    let status = |package: &str, result: &str| ProducerStatus {
        package: package.to_owned(),
        job: "lint".to_owned(),
        result: result.to_owned(),
        environment: "ubuntu-latest".to_owned(),
        detail: None,
        companion: None,
        companions: BTreeMap::new(),
        duration_s: None,
        dependents: Vec::new(),
        build: None,
        timings: None,
    };
    let statuses = vec![
        status("pkg-success", "success"),
        status("pkg-failure", "failure"),
        status("pkg-cancelled", "cancelled"),
        status("pkg-skipped", "skipped"),
        status("pkg-mystery", "mystery"),
    ];
    let scope = scope_of(&[
        "pkg-success",
        "pkg-failure",
        "pkg-cancelled",
        "pkg-skipped",
        "pkg-mystery",
    ]);

    let cells = status_cells(&statuses, &scope, &[], &[policy("x")], &[]);
    let state_of = |package: &str| {
        cells
            .iter()
            .find(|cell| cell.key.package == package)
            .unwrap_or_else(|| panic!("no cell for {package}"))
            .state
    };
    assert_eq!(state_of("pkg-success"), CellState::Pass);
    assert_eq!(state_of("pkg-failure"), CellState::Fail);
    assert_eq!(state_of("pkg-cancelled"), CellState::Missing);
    assert_eq!(state_of("pkg-skipped"), CellState::NotScheduled);
    assert_eq!(state_of("pkg-mystery"), CellState::Missing);
}

/// A test-tier status (L1/L2/browser) never manufactures a second cell beside
/// the JUnit-backed one, and a status outside the scope is dropped.
#[test]
fn status_cells_skip_test_tiers_and_out_of_scope_packages() {
    let statuses = vec![
        ProducerStatus {
            package: "sniff-detection-cli".to_owned(),
            job: "L1".to_owned(),
            result: "failure".to_owned(),
            environment: "ubuntu-latest".to_owned(),
            detail: None,
            companion: None,
            companions: BTreeMap::new(),
            duration_s: None,
            dependents: Vec::new(),
        build: None,
        timings: None,
        },
        ProducerStatus {
            package: "outsider".to_owned(),
            job: "lint".to_owned(),
            result: "failure".to_owned(),
            environment: "ubuntu-latest".to_owned(),
            detail: None,
            companion: None,
            companions: BTreeMap::new(),
            duration_s: None,
            dependents: Vec::new(),
        build: None,
        timings: None,
        },
    ];
    let cells = status_cells(&statuses, &scope_of(&["sniff-detection-cli"]), &[], &[policy("x")], &[]);
    assert!(cells.is_empty(), "no status cell may appear: {cells:#?}");
}

// ---------------------------------------------------------------------------
// nextest exit codes are RAW, not normalized
// ---------------------------------------------------------------------------

/// 101 means the crate never built. That tells us nothing about whether the
/// tier has tests, so it can never be NOTHING TO RUN — and because it emits no
/// test result, it can never be accepted as a known test failure either.
#[test]
fn a_build_failure_is_missing_and_says_so_not_an_empty_tier() {
    let mut rec = record("biscuit-file", "windows-latest", Tier::L1);
    rec.report_present = false;
    rec.exit_code = 101;

    let cell = only_cell(classify_simple(
        &[expectation("biscuit-file", "windows-latest", Tier::L1)],
        &[rec],
    ));

    assert_eq!(cell.state, CellState::Missing);
    assert_ne!(cell.state, CellState::NothingToRun);
    assert!(
        cell.reasons.iter().any(|r| r.contains("failed to BUILD")),
        "a build failure must say so: {:?}",
        cell.reasons
    );
}

/// 100 means tests ran and failed, so a report *should* exist. Its absence is
/// a different defect from a build failure and must read differently.
#[test]
fn a_test_failure_with_no_staged_report_reads_differently_from_a_build_failure() {
    let mut rec = record("queue", "windows-latest", Tier::L1);
    rec.report_present = false;
    rec.exit_code = 100;

    let cell = only_cell(classify_simple(
        &[expectation("queue", "windows-latest", Tier::L1)],
        &[rec],
    ));

    assert_eq!(cell.state, CellState::Missing);
    assert!(cell.reasons.iter().any(|r| r.contains("exit 100")));
    assert!(!cell.reasons.iter().any(|r| r.contains("failed to BUILD")));
}

#[test]
fn a_clean_report_under_exit_100_is_treated_as_incomplete() {
    let mut rec = passing_record("sniff", "ubuntu-latest", Tier::L1);
    rec.exit_code = 100;

    let cell = only_cell(classify_simple(
        &[expectation("sniff", "ubuntu-latest", Tier::L1)],
        &[rec],
    ));

    assert_eq!(
        cell.state,
        CellState::Missing,
        "the exit code and the report disagree; believing the report would show PASS"
    );
    assert!(cell.reasons.iter().any(|r| r.contains("incomplete")));
}

#[rstest]
#[case(101, "failed to BUILD")]
#[case(100, "exit 100")]
#[case(0, "exited 0 but staged no report")]
#[case(42, "exited 42")]
fn every_exit_code_gets_its_own_explanation(#[case] code: i64, #[case] expected: &str) {
    assert!(
        missing_report_reason(code).contains(expected),
        "exit {code} -> {}",
        missing_report_reason(code)
    );
}

// ---------------------------------------------------------------------------
// Local-dev values and unrecognized tiers surface rather than crash
// ---------------------------------------------------------------------------

#[test]
fn a_local_dev_environment_surfaces_as_unscheduled_evidence() {
    let cells = classify_simple(
        &[expectation("biscuit-file", "ubuntu-latest", Tier::L1)],
        &[passing_record("biscuit-file", "darwin-local", Tier::L1)],
    );

    let stray = cells
        .iter()
        .find(|cell| cell.key.environment == "darwin-local")
        .expect("a local-dev environment must surface, not be dropped or crash");
    assert!(!stray.scheduled);
    assert!(stray.reasons.iter().any(|r| r.contains("did not schedule")));
}

/// `sanity` is a fast local-dev subset of L1 and CI never runs it, so it is
/// never a scheduled cell. Evidence for it in a CI artifact means a recipe is
/// mis-wired, which must be visible rather than counted as L1 coverage.
#[test]
fn sanity_tier_evidence_surfaces_as_unscheduled() {
    let cells = classify_simple(&[], &[passing_record("playa", "ubuntu-latest", Tier::Sanity)]);
    let cell = only_cell(cells);

    assert_eq!(cell.key.tier, Tier::Sanity);
    assert!(!cell.scheduled);
    assert!(cell.reasons.iter().any(|r| r.contains("did not schedule")));
}

#[rstest]
#[case("L1", Tier::L1)]
#[case("L2", Tier::L2)]
#[case("L3", Tier::L3)]
#[case("browser", Tier::Browser)]
#[case("real", Tier::Real)]
#[case("sanity", Tier::Sanity)]
fn every_tier_the_producer_emits_round_trips(#[case] raw: &str, #[case] expected: Tier) {
    assert_eq!(Tier::parse(raw), expected);
    assert_eq!(Tier::parse(&expected.to_string()), expected);
}

// ---------------------------------------------------------------------------
// Policy and capability inputs
// ---------------------------------------------------------------------------

#[test]
fn unknown_scope_policy_fields_are_ignored() {
    let json = r#"{
      "packages": ["sniff"],
      "policy": [
        {
          "package": "sniff",
          "gates": true,
          "tiers": ["L1", "L2"],
          "l2_backends": ["tmux"],
          "some_field_added_next_week": {"nested": [1, 2, 3]}
        }
      ],
      "matrix": []
    }"#;

    let doc: PolicyDoc = serde_json::from_str(json).expect("unknown fields are ignored");
    assert_eq!(doc.policy[0].package, "sniff");
    assert_eq!(doc.policy[0].tiers, vec![Tier::L1, Tier::L2]);
}

#[test]
fn capability_values_parse_as_booleans_or_governed_objects() {
    let json = r#"{
      "schema_version": 1,
      "environments": [
        {
          "name": "ubuntu-latest",
          "runner": "ubuntu-latest",
          "native_key": "ubuntu-latest",
          "capabilities": {
            "tmux": true,
            "headless_browser": true,
            "node_pnpm": true,
            "archive_only": false
          }
        },
        {
          "name": "windows-latest",
          "runner": "windows-latest",
          "native_key": "windows-latest",
          "capabilities": {
            "tmux": {"available": false, "reason": "no port", "owner": "@o", "expiry": "2027-01-31"},
            "headless_browser": false,
            "node_pnpm": false,
            "archive_only": false
          }
        }
      ]
    }"#;

    let doc: EnvironmentsDoc = serde_json::from_str(json).unwrap();
    let ubuntu = &doc.environments[0];
    assert!(ubuntu.capable("tmux"));
    assert!(ubuntu.gap_for("tmux").is_none());

    let windows = &doc.environments[1];
    assert!(!windows.capable("tmux"));
    let gap = windows.gap_for("tmux").expect("a governed absence");
    assert_eq!(gap.owner, "@o");
    assert_eq!(gap.expiry, "2027-01-31");
    // A plain false is an UNGOVERNED absence.
    assert!(windows.gap_for("headless_browser").is_none());
}

#[test]
fn the_checked_in_environments_table_parses_and_is_well_governed() {
    let Some(root) = checkout_root() else {
        eprintln!("the checkout is not present; skipping the checked-in environments fixture");
        return;
    };
    let path = root.join(".github").join("ci").join("environments.json");
    let text = fs::read_to_string(&path).expect("environments.json is readable");
    let doc: EnvironmentsDoc = serde_json::from_str(&text).expect("environments.json parses");

    // The version the audit refuses is the one thing `verdict` checks before
    // it reads a single cell; run 35405580517 failed fourteen area audits on
    // a table the planner had already moved to 3.
    assert_eq!(
        doc.schema_version, ENVIRONMENTS_SCHEMA_VERSION,
        "the shipped environments table and this tool must agree on the schema version"
    );

    assert_eq!(doc.environments.len(), 4);
    let names: BTreeSet<&str> = doc
        .environments
        .iter()
        .map(|environment| environment.name.as_str())
        .collect();
    assert_eq!(
        names,
        ["ubuntu-latest", "windows-latest", "macos-latest", "wsl2-ubuntu"]
            .into_iter()
            .collect()
    );

    // Every governed absence must satisfy the acceptance rule, or an area's
    // verdict can never exit 0 on a run touching an L2-owning package.
    for environment in &doc.environments {
        for (name, capability) in &environment.capabilities {
            if let Some(gap) = capability.governed_gap(name) {
                assert!(!gap.owner.trim().is_empty(), "{} gap has no owner", environment.name);
                assert!(!gap.reason.trim().is_empty(), "{} gap has no reason", environment.name);
                assert!(
                    is_iso_date(gap.expiry.trim()),
                    "{} gap expiry `{}` is not YYYY-MM-DD",
                    environment.name,
                    gap.expiry
                );
            }
        }
    }

    // The two facts the eight per-area policy_gaps records used to restate:
    // Windows has no tmux, and the WSL2 leg is archive-only.
    let windows = doc
        .environments
        .iter()
        .find(|environment| environment.name == "windows-latest")
        .unwrap();
    assert!(!windows.capable("tmux"));
    assert!(windows.gap_for("tmux").is_some());
    let wsl = doc
        .environments
        .iter()
        .find(|environment| environment.name == "wsl2-ubuntu")
        .unwrap();
    assert!(wsl.capable("archive_only"));
    assert!(wsl.gap_for("tmux").is_some());

    // The browser tier is Linux-hosted; its absence everywhere else must be
    // governed, or the POLICY GAP cells it now renders would hard-block.
    for name in ["windows-latest", "macos-latest", "wsl2-ubuntu"] {
        let environment = doc
            .environments
            .iter()
            .find(|environment| environment.name == name)
            .unwrap();
        assert!(
            environment.gap_for("headless_browser").is_some(),
            "{name} must govern its headless_browser absence"
        );
    }
}

#[test]
fn a_wsl2_environment_gets_its_own_cell_not_the_windows_one() {
    let scope: BTreeSet<String> = ["sniff".to_owned()].into_iter().collect();
    let expected = expected_cells(&[policy("sniff")], &scope, &test_environments());
    let environments: BTreeSet<&str> = expected
        .iter()
        .map(|cell| cell.key.environment.as_str())
        .collect();
    assert_eq!(
        environments,
        ["ubuntu-latest", "windows-latest", "macos-latest", "wsl2-ubuntu"]
            .into_iter()
            .collect()
    );
}

#[test]
fn expected_cells_cover_l1_l2_and_browser_by_capability() {
    let mut darkmatter = policy("darkmatter");
    darkmatter.tiers = vec![Tier::L1, Tier::L2, Tier::Browser];
    darkmatter.l2_backends = vec!["tmux".to_owned()];
    let scope: BTreeSet<String> = ["darkmatter".to_owned()].into_iter().collect();

    let expected = expected_cells(&[darkmatter], &scope, &test_environments());

    // L1 on all four environments; L2 and browser on all four as well — the
    // environments that cannot host a tier must still appear, so they render
    // POLICY GAP rather than disappearing from the grid.
    let l1 = expected.iter().filter(|cell| cell.key.tier == Tier::L1).count();
    let l2: Vec<&ExpectedCell> = expected
        .iter()
        .filter(|cell| cell.key.tier == Tier::L2)
        .collect();
    let browser: Vec<&ExpectedCell> = expected
        .iter()
        .filter(|cell| cell.key.tier == Tier::Browser)
        .collect();
    assert_eq!(l1, 4);
    assert_eq!(l2.len(), 4);
    assert_eq!(browser.len(), 4);

    // L2 gaps land exactly where the capability table says tmux is absent.
    let gap_envs: BTreeSet<&str> = l2
        .iter()
        .filter(|cell| cell.gap.is_some())
        .map(|cell| cell.key.environment.as_str())
        .collect();
    assert_eq!(gap_envs, ["windows-latest", "wsl2-ubuntu"].into_iter().collect());
    for cell in &l2 {
        if cell.gap.is_some() {
            assert!(
                matches!(cell.gap, Some(GapStatus::Governed(_))),
                "the checked-in governance must reach the expectation"
            );
        }
    }

    // Browser gaps land everywhere a headless browser cannot be hosted —
    // governed, like the tmux gaps, never a vanished cell.
    let browser_gap_envs: BTreeSet<&str> = browser
        .iter()
        .filter(|cell| cell.gap.is_some())
        .map(|cell| cell.key.environment.as_str())
        .collect();
    assert_eq!(
        browser_gap_envs,
        ["windows-latest", "macos-latest", "wsl2-ubuntu"]
            .into_iter()
            .collect()
    );
    for cell in &browser {
        if cell.gap.is_some() {
            assert!(
                matches!(cell.gap, Some(GapStatus::Governed(_))),
                "a browser absence must be governed, like tmux's"
            );
        }
    }
}

// ---------------------------------------------------------------------------
// Expected-test manifest
// ---------------------------------------------------------------------------

#[test]
fn an_expected_test_with_no_result_counts_as_a_skip() {
    let expected_tests: ExpectedTests = [(
        ("windows-latest".to_owned(), Tier::L1),
        [(
            "a".to_owned(),
            vec!["a::present".to_owned(), "a::vanished".to_owned()],
        )]
        .into_iter()
        .collect(),
    )]
    .into_iter()
    .collect();

    let mut rec = record("a", "windows-latest", Tier::L1);
    rec.counts = Counts {
        total: 1,
        passed: 1,
        ..Counts::default()
    };
    rec.passed_identities = vec!["a::present".to_owned()];

    let cell = only_cell(classify(&ClassifyInputs {
        expected: &[expectation("a", "windows-latest", Tier::L1)],
        records: &[rec],
        statuses: &[],
        builds: &BTreeMap::new(),
        expected_tests: &expected_tests,
    }));

    assert_eq!(cell.skipped_tests, vec!["a::vanished"]);
    assert!(!cell.skip_evidence_degraded);
}

#[test]
fn without_a_manifest_absence_is_not_inferred_to_be_a_skip() {
    let mut rec = record("a", "windows-latest", Tier::L1);
    rec.counts = Counts {
        total: 1,
        passed: 1,
        ..Counts::default()
    };
    rec.passed_identities = vec!["a::present".to_owned()];

    let cell = only_cell(classify_simple(
        &[expectation("a", "windows-latest", Tier::L1)],
        &[rec],
    ));

    assert!(cell.skipped_tests.is_empty());
    assert!(
        cell.skip_evidence_degraded,
        "no manifest means `#[cfg]`-absent cannot be told from skipped"
    );
}

#[test]
fn a_package_with_no_evidence_does_not_manufacture_skips_from_the_manifest() {
    let expected_tests: ExpectedTests = [(
        ("windows-latest".to_owned(), Tier::L1),
        [("a".to_owned(), vec!["a::gone".to_owned()])]
            .into_iter()
            .collect(),
    )]
    .into_iter()
    .collect();

    let mut rec = record("a", "windows-latest", Tier::L1);
    rec.report_present = false;

    let cell = only_cell(classify(&ClassifyInputs {
        expected: &[expectation("a", "windows-latest", Tier::L1)],
        records: &[rec],
        statuses: &[],
        builds: &BTreeMap::new(),
        expected_tests: &expected_tests,
    }));

    assert_eq!(cell.state, CellState::Missing);
    assert!(
        cell.skipped_tests.is_empty(),
        "a MISSING report must not be reported as N test skips"
    );
}

// ---------------------------------------------------------------------------
// Verdict rules
// ---------------------------------------------------------------------------

#[test]
fn an_unlisted_failure_blocks() {
    let cells = classify_simple(
        &[expectation("sniff", "macos-latest", Tier::L1)],
        &[{
            let mut rec = passing_record("sniff", "macos-latest", Tier::L1);
            rec.counts.failed = 1;
            rec.failed_tests = vec!["sniff::x".into()];
            rec
        }],
    );
    let findings = verdict(&rollup_of(cells, &["sniff"]), &Baseline::default(), None);
    assert!(blocks_with_rule(&findings, "cell-failed"));
}

#[test]
fn a_failure_always_blocks() {
    let cells = classify_simple(
        &[expectation("sniff", "macos-latest", Tier::L1)],
        &[{
            let mut rec = passing_record("sniff", "macos-latest", Tier::L1);
            rec.counts.failed = 1;
            rec.failed_tests = vec!["sniff::x".into()];
            rec
        }],
    );
    let findings = verdict(&rollup_of(cells, &["sniff"]), &Baseline::default(), None);
    assert!(blocks_with_rule(&findings, "cell-failed"));
}

#[test]
fn missing_and_policy_gap_cells_block_on_their_own() {
    let missing = only_cell(classify_simple(
        &[expectation("worktree", "ubuntu-latest", Tier::L1)],
        &[],
    ));
    let findings = verdict(
        &rollup_of(vec![missing], &["worktree"]),
        &Baseline::default(),
        None,
    );
    assert!(blocks_with_rule(&findings, "cell-missing"));
}

// ---------------------------------------------------------------------------
// Policy gaps: acknowledged ≠ acceptable ≠ invisible
//
// Every case here starts from the shape the capability table produces for an
// L2-owning package on Windows: a governed unavailability, and a tier whose
// tests all early-return for want of a backend.
// ---------------------------------------------------------------------------

/// Build the `sniff-detection-cli`-shaped Windows L2 cell: L2 tier, tmux-only backend,
/// and whatever gap governance and evidence the caller supplies.
fn windows_l2_gap_cell(governed: Option<DeclaredGap>, records: &[RunRecord]) -> Cell {
    let mut expectation = expectation("sniff-detection-cli", "windows-latest", Tier::L2);
    expectation.backends = vec!["tmux".to_owned()];
    expectation.gap = match governed {
        Some(gap) => Some(GapStatus::Governed(gap)),
        None => Some(GapStatus::Ungoverned),
    };

    only_cell(classify_simple(&[expectation], records))
}

fn gap_verdict(cell: Cell, today: Option<&str>) -> Vec<Finding> {
    verdict(&rollup_of(vec![cell], &["sniff-detection-cli"]), &Baseline::default(), today)
}

/// The defect this file's policy-gap rules exist to fix: every L2-owning
/// package has a governed Windows-L2 gap, so before this rule the verdict
/// could never exit 0 on any run touching one of them.
#[test]
fn an_owned_unexpired_policy_gap_does_not_block() {
    let findings = gap_verdict(windows_l2_gap_cell(Some(gap()), &[]), Some("2026-07-28"));

    assert!(!any_block(&findings), "must not block: {findings:#?}");
    assert!(
        findings.iter().any(|f| f.rule == "policy-gap-accepted"
            && f.severity == Severity::Note
            && f.detail.contains("@yankeeinlondon")
            && f.detail.contains("2027-01-31")),
        "an accepted gap must stay visible, naming its owner and expiry: {findings:#?}"
    );
}

/// Acceptance changes the verdict, never the grid: never a green
/// `0 run / N skipped` cell.
#[test]
fn an_accepted_policy_gap_still_renders_policy_gap_never_pass() {
    let cell = windows_l2_gap_cell(Some(gap()), &[]);
    assert_eq!(cell.state, CellState::PolicyGap);
    assert_ne!(cell.state, CellState::Pass);

    let rollup = rollup_of(vec![cell], &["sniff-detection-cli"]);
    let grid = render_grid(&rollup);
    assert!(grid.contains("POLICY GAP"), "{grid}");
    assert!(!grid.contains("PASS"), "{grid}");

    // Accepted by the verdict, yet still listed by the rollup's own gate as a
    // cell that is not green.
    assert!(grid.contains("Cells failing the summary gate"), "{grid}");
    assert!(!any_block(&gap_verdict(
        rollup.cells[0].clone(),
        Some("2026-07-28")
    )));
}

/// A lapsed bound is a permanent exclusion wearing a temporary label.
#[test]
fn an_expired_policy_gap_blocks() {
    let mut expired = gap();
    expired.expiry = "2026-01-31".to_owned();

    let findings = gap_verdict(windows_l2_gap_cell(Some(expired), &[]), Some("2026-07-28"));
    assert!(blocks_with_rule(&findings, "policy-gap-expired"));
}

/// The case that catches someone quietly turning a tier off: a plain `false`
/// in the capability table, so there is nobody to hold accountable and nothing
/// to expire.
#[test]
fn an_ungoverned_policy_gap_still_blocks() {
    let cell = windows_l2_gap_cell(
        None,
        &[passing_record("sniff-detection-cli", "windows-latest", Tier::L2)],
    );
    assert_eq!(cell.state, CellState::PolicyGap);
    assert!(cell.declared_gap.is_none());

    let findings = gap_verdict(cell, Some("2026-07-28"));
    assert!(blocks_with_rule(&findings, "cell-policy-gap"));
    assert!(
        !findings.iter().any(|f| f.rule == "policy-gap-accepted"),
        "an ungoverned gap is never acceptable: {findings:#?}"
    );
}

/// A gap declaration must never suppress genuine evidence. `classify` ranks
/// `Fail` above `PolicyGap`, so the cell never reaches the acceptance path.
#[test]
fn a_governed_gap_with_real_failures_still_surfaces_them() {
    let mut expectation = expectation("sniff-detection-cli", "windows-latest", Tier::L2);
    expectation.gap = Some(GapStatus::Governed(gap()));

    let mut rec = passing_record("sniff-detection-cli", "windows-latest", Tier::L2);
    rec.counts.failed = 1;
    rec.failed_tests = vec!["sniff-detection-cli::level2_probe".into()];

    let cell = only_cell(classify_simple(&[expectation], &[rec]));
    assert_eq!(cell.state, CellState::Fail);

    let findings = gap_verdict(cell, Some("2026-07-28"));
    assert!(blocks_with_rule(&findings, "cell-failed"));
    assert!(
        findings
            .iter()
            .any(|f| f.detail.contains("sniff-detection-cli::level2_probe")),
        "the failing identity must reach the verdict: {findings:#?}"
    );
    assert!(!findings.iter().any(|f| f.rule == "policy-gap-accepted"));
}

/// The shape a *correctly* governed gap actually produces when its job runs: a
/// `require_level!` gate that skips for want of a backend early-returns, and
/// nextest records that as a JUnit pass. The cell must still read POLICY GAP,
/// and must still be accepted — a "the tests passed, so the gap is stale" rule
/// would block precisely the case the gap exists to describe.
#[test]
fn a_governed_gap_whose_tests_all_early_returned_is_still_accepted() {
    let mut expectation = expectation("sniff-detection-cli", "windows-latest", Tier::L2);
    expectation.gap = Some(GapStatus::Governed(gap()));

    let cell = only_cell(classify_simple(
        &[expectation],
        &[passing_record("sniff-detection-cli", "windows-latest", Tier::L2)],
    ));
    assert_eq!(cell.state, CellState::PolicyGap, "never PASS, even so");

    let findings = gap_verdict(cell, Some("2026-07-28"));
    assert!(!any_block(&findings), "{findings:#?}");
}

#[rstest]
#[case("owner", "")]
#[case("expiry", "")]
#[case("expiry", "31-01-2027")]
fn an_unattributable_or_undated_policy_gap_blocks(#[case] field: &str, #[case] value: &str) {
    let mut broken = gap();
    match field {
        "owner" => broken.owner = value.to_owned(),
        "expiry" => broken.expiry = value.to_owned(),
        other => panic!("unhandled field {other}"),
    }

    let findings = gap_verdict(windows_l2_gap_cell(Some(broken), &[]), Some("2026-07-28"));
    assert!(blocks_with_rule(&findings, "policy-gap-incomplete"));
}

/// `verdict` reads only `results.json`, never `environments.json`, so the
/// gap's accountability fields have to survive the round trip or the decision
/// is made on absent data.
#[test]
fn a_governed_gap_round_trips_through_the_result_document() {
    let rollup = rollup_of(vec![windows_l2_gap_cell(Some(gap()), &[])], &["sniff-detection-cli"]);
    let json = serde_json::to_string(&rollup).unwrap();
    let parsed: Rollup = serde_json::from_str(&json).unwrap();

    assert_eq!(parsed.cells[0].declared_gap, Some(gap()));
    assert!(!any_block(&gap_verdict(
        parsed.cells[0].clone(),
        Some("2026-07-28")
    )));
}

// ---------------------------------------------------------------------------
// Exact-test-identity skip diff
// ---------------------------------------------------------------------------

fn skip_cell(skips: &[&str]) -> Cell {
    Cell {
        state: CellState::Pass,
        origin: Origin::Ci,
        counts: Some(Counts {
            total: 5,
            passed: 5 - skips.len() as u32,
            skipped: skips.len() as u32,
            ..Counts::default()
        }),
        scheduled: true,
        skipped_tests: skips.iter().map(|s| (*s).to_owned()).collect(),
        ..blank_cell(cell_key("biscuit-terminal", "ubuntu-latest", Tier::L2))
    }
}

fn skip_budget(tests: &[&str]) -> Baseline {
    Baseline {
        schema_version: BASELINE_SCHEMA_VERSION,
        skip: vec![SkipEntry {
            package: "biscuit-terminal".to_owned(),
            environment: "ubuntu-latest".to_owned(),
            tier: Tier::L2,
            backend: "wezterm".to_owned(),
            tests: tests.iter().map(|s| (*s).to_owned()).collect(),
            owner: "@owner".to_owned(),
            reason: "no GUI backend on a headless runner".to_owned(),
            source_run: "1".to_owned(),
            expiry: None,
        }],
    }
}

#[test]
fn an_exactly_matching_skip_set_is_clear() {
    let findings = verdict(
        &rollup_of(vec![skip_cell(&["t::a", "t::b"])], &["biscuit-terminal"]),
        &skip_budget(&["t::a", "t::b"]),
        None,
    );
    assert!(!any_block(&findings), "{findings:#?}");
}

/// Counts are identical (2 approved, 2 observed) — only an identity-set
/// comparison sees that one skip was resolved and a different one appeared.
#[test]
fn a_one_for_one_skip_swap_blocks_on_both_halves() {
    let findings = verdict(
        &rollup_of(vec![skip_cell(&["t::a", "t::NEW"])], &["biscuit-terminal"]),
        &skip_budget(&["t::a", "t::b"]),
        None,
    );

    assert!(
        blocks_with_rule(&findings, "skip-new"),
        "the newly-added skip must block: {findings:#?}"
    );
    assert!(
        blocks_with_rule(&findings, "skip-resolved"),
        "the removed skip must force cleanup: {findings:#?}"
    );

    let approved_count = 2;
    let observed_count = 2;
    assert_eq!(
        approved_count, observed_count,
        "the counts match, which is exactly why counting is insufficient"
    );
}

#[test]
fn a_new_skip_blocks() {
    let findings = verdict(
        &rollup_of(vec![skip_cell(&["t::a", "t::b", "t::c"])], &["biscuit-terminal"]),
        &skip_budget(&["t::a", "t::b"]),
        None,
    );
    assert!(blocks_with_rule(&findings, "skip-new"));
    assert!(!blocks_with_rule(&findings, "skip-resolved"));
}

#[test]
fn a_resolved_skip_forces_baseline_cleanup() {
    let findings = verdict(
        &rollup_of(vec![skip_cell(&["t::a"])], &["biscuit-terminal"]),
        &skip_budget(&["t::a", "t::b"]),
        None,
    );
    assert!(blocks_with_rule(&findings, "skip-resolved"));
    assert!(!blocks_with_rule(&findings, "skip-new"));
}

#[test]
fn a_missing_cell_cannot_report_a_skip_as_resolved() {
    let mut cell = skip_cell(&[]);
    cell.state = CellState::Missing;

    let findings = verdict(
        &rollup_of(vec![cell], &["biscuit-terminal"]),
        &skip_budget(&["t::a"]),
        None,
    );
    assert!(
        !blocks_with_rule(&findings, "skip-resolved"),
        "absent evidence is not evidence of a resolved skip: {findings:#?}"
    );
}

#[test]
fn an_out_of_scope_skip_entry_is_ignored() {
    let findings = verdict(&rollup_of(Vec::new(), &["sniff"]), &skip_budget(&["t::a"]), None);
    assert!(!any_block(&findings));
    assert!(findings.iter().any(|f| f.rule == "skip-out-of-scope"));
}

// ---------------------------------------------------------------------------
// Baseline document
// ---------------------------------------------------------------------------

#[test]
fn the_checked_in_baseline_parses_and_every_entry_is_well_formed() {
    let Some(root) = checkout_root() else {
        eprintln!("the checkout is not present; skipping the checked-in baseline fixture");
        return;
    };
    let path = root.join(".github").join("ci").join("ci-baseline.toml");
    let baseline = load_baseline(&path).expect("the checked-in baseline is valid");

    for entry in &baseline.skip {
        assert!(!entry.owner.is_empty(), "{} has no owner", entry.package);
        assert!(!entry.reason.is_empty(), "{} has no reason", entry.package);
        assert!(!entry.source_run.is_empty(), "{} has no source run", entry.package);
    }
}

#[test]
fn a_baseline_from_the_future_is_refused() {
    let dir = std::env::temp_dir().join(format!("ci-rollup-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let path = dir.join("future.toml");
    fs::write(&path, "schema_version = 99\n").unwrap();

    let err = load_baseline(&path).expect_err("a newer schema must be refused");
    assert!(format!("{err:#}").contains("newer than this tool understands"));
    fs::remove_dir_all(&dir).ok();
}

/// The v1 baseline was keyed by `{area, environment, tier, shard}`. Reading it
/// as package-keyed would silently mis-key every entry, so the error names the
/// migration.
#[test]
fn an_area_keyed_baseline_is_refused_with_a_migration_error() {
    let dir = std::env::temp_dir().join(format!("ci-rollup-v1-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let path = dir.join("v1.toml");
    fs::write(&path, "schema_version = 1\n").unwrap();

    let err = load_baseline(&path).expect_err("the area-keyed baseline must be refused");
    let message = format!("{err:#}");
    assert!(message.contains("area-keyed"), "unhelpful error: {message}");
    fs::remove_dir_all(&dir).ok();
}

#[test]
fn a_known_failure_baseline_is_refused() {
    let dir = std::env::temp_dir().join(format!("ci-rollup-v2-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let path = dir.join("v2.toml");
    fs::write(
        &path,
        "schema_version = 2\n[[failure]]\npackage = \"a\"\nenvironment = \"ubuntu-latest\"\ntier = \"L1\"\n",
    )
    .unwrap();

    let err = load_baseline(&path).expect_err("known-failure baselines are no longer supported");
    let message = format!("{err:#}");
    assert!(message.contains("known-failure entries are unsupported"), "{message}");
    fs::remove_dir_all(&dir).ok();
}

/// Same migration guard on result documents, in both readers.
#[test]
fn an_area_keyed_result_document_is_refused_with_a_migration_error() {
    let dir = std::env::temp_dir().join(format!("ci-rollup-r1-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let path = dir.join("v1-results.json");
    fs::write(
        &path,
        r#"{"schema_version":1,"scope":[],"scope_degraded":false,"records":[],"cells":[]}"#,
    )
    .unwrap();

    let err = load_rollup(&path).expect_err("the area-keyed document must be refused");
    let message = format!("{err:#}");
    assert!(message.contains("area-keyed"), "unhelpful error: {message}");
    fs::remove_dir_all(&dir).ok();
}

#[test]
fn an_invalid_expiry_is_refused() {
    let dir = std::env::temp_dir().join(format!("ci-rollup-expiry-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let path = dir.join("bad.toml");
    fs::write(
        &path,
        "schema_version = 3\n[[skip]]\npackage = \"a\"\nenvironment = \"ubuntu-latest\"\ntier = \"L1\"\n\
         backend = \"tmux\"\ntests = [\"a::test\"]\nowner = \"@o\"\nreason = \"r\"\nsource_run = \"1\"\nexpiry = \"soon\"\n",
    )
    .unwrap();

    let err = load_baseline(&path).expect_err("a non-date expiry must be refused");
    assert!(format!("{err:#}").contains("invalid expiry"));
    fs::remove_dir_all(&dir).ok();
}

/// A version-less baseline must die as a missing field, not silently assume
/// the current schema generation and skip the migration-error path.
#[test]
fn a_version_less_baseline_is_refused() {
    let dir = std::env::temp_dir().join(format!("ci-rollup-vless-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let path = dir.join("versionless.toml");
    fs::write(
        &path,
        "[[skip]]\npackage = \"a\"\nenvironment = \"ubuntu-latest\"\ntier = \"L1\"\n\
         backend = \"tmux\"\ntests = [\"a::test\"]\nowner = \"@o\"\nreason = \"r\"\nsource_run = \"1\"\n",
    )
    .unwrap();

    let err = load_baseline(&path).expect_err("a missing schema_version must be refused");
    assert!(
        format!("{err:#}").contains("schema_version"),
        "the error must name the missing field: {err:#}"
    );
    fs::remove_dir_all(&dir).ok();
}

/// AC11: an entry carrying a stale area/shard key (`shard = "1/4"`,
/// `area = …`) must be rejected, not silently parsed away.
#[test]
fn a_baseline_entry_with_a_stale_shard_key_is_refused() {
    let dir = std::env::temp_dir().join(format!("ci-rollup-stray-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let path = dir.join("stray.toml");
    fs::write(
        &path,
        "schema_version = 3\n[[skip]]\npackage = \"a\"\nenvironment = \"ubuntu-latest\"\n\
         tier = \"L1\"\nbackend = \"tmux\"\ntests = [\"a::test\"]\nowner = \"@o\"\nreason = \"r\"\nsource_run = \"1\"\nshard = \"1/4\"\n",
    )
    .unwrap();

    let err = load_baseline(&path).expect_err("a stale shard key must be refused");
    assert!(
        format!("{err:#}").contains("unknown field"),
        "the error must name the stray key: {err:#}"
    );
    fs::remove_dir_all(&dir).ok();
}

#[rstest]
#[case(CellState::Pass, false)]
#[case(CellState::Fail, true)]
#[case(CellState::Skip, false)]
#[case(CellState::NothingToRun, false)]
#[case(CellState::Missing, true)]
#[case(CellState::NotScheduled, false)]
#[case(CellState::PolicyGap, true)]
fn only_fail_missing_and_policy_gap_block_the_summary_gate(
    #[case] state: CellState,
    #[case] blocks: bool,
) {
    assert_eq!(state.blocks(), blocks);
}

// ---------------------------------------------------------------------------
// Walker (manifest present, manifest absent, cross-platform paths)
// ---------------------------------------------------------------------------

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "ci-rollup-{tag}-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        fs::remove_dir_all(&path).ok();
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).ok();
    }
}

#[test]
fn the_manifest_is_the_identity_source() {
    let temp = TempDir::new("manifest");
    let artifact = temp.path().join("junit-biscuit-file-cli-L1-windows-latest");
    fs::create_dir_all(artifact.join("L1")).unwrap();
    fs::write(
        artifact.join("L1").join("biscuit-file-cli.xml"),
        junit("biscuit-file-cli", &passing_case("cli::a")),
    )
    .unwrap();
    fs::write(
        artifact.join("manifest.jsonl"),
        r#"{"tier":"L1","package":"biscuit-file-cli","xml":"L1/biscuit-file-cli.xml","exit_code":0,"environment":"windows-latest","duration_s":12,"report_present":true}
"#,
    )
    .unwrap();

    let records = records_from_artifact(&ArtifactDir {
        name: "junit-biscuit-file-cli-L1-windows-latest".to_owned(),
        path: artifact,
    })
    .unwrap();

    assert_eq!(records.len(), 1);
    assert_eq!(records[0].package, "biscuit-file-cli");
    assert_eq!(records[0].environment, "windows-latest");
    assert!(!records[0].degraded);
    assert_eq!(records[0].counts.passed, 1);
}

/// Artifact-name parsing was retired with the area model: a staged report with
/// no covering manifest record has no trustworthy identity and is dropped.
#[test]
fn a_report_with_no_manifest_record_is_dropped_not_guessed() {
    let temp = TempDir::new("nomanifest");
    let artifact = temp.path().join("junit-sniff-L1-macos-latest");
    fs::create_dir_all(artifact.join("L1")).unwrap();
    fs::write(
        artifact.join("L1").join("sniff.xml"),
        junit("sniff", &failing_case("net::a")),
    )
    .unwrap();

    let records = records_from_artifact(&ArtifactDir {
        name: "junit-sniff-L1-macos-latest".to_owned(),
        path: artifact,
    })
    .unwrap();

    assert_eq!(
        records.len(),
        0,
        "identity is never recovered from a directory name"
    );
}

#[test]
fn report_present_false_yields_a_record_with_no_counts() {
    let temp = TempDir::new("noreport");
    let artifact = temp.path().join("junit-queue-L1-windows-latest");
    fs::create_dir_all(&artifact).unwrap();
    fs::write(
        artifact.join("manifest.jsonl"),
        r#"{"tier":"L1","package":"queue","xml":"L1/queue.xml","exit_code":101,"environment":"windows-latest","duration_s":3,"report_present":false}
"#,
    )
    .unwrap();

    let records = records_from_artifact(&ArtifactDir {
        name: "junit-queue-L1-windows-latest".to_owned(),
        path: artifact,
    })
    .unwrap();

    assert_eq!(records.len(), 1);
    assert!(!records[0].report_present);
    assert_eq!(records[0].exit_code, 101);
}

#[test]
fn a_truncated_staged_report_becomes_a_parse_error_not_a_pass() {
    let temp = TempDir::new("truncated");
    let artifact = temp.path().join("junit-playa-L1-ubuntu-latest");
    fs::create_dir_all(artifact.join("L1")).unwrap();
    let full = junit("playa", &passing_case("a"));
    fs::write(
        artifact.join("L1").join("playa.xml"),
        &full[..full.len() / 2],
    )
    .unwrap();
    fs::write(
        artifact.join("manifest.jsonl"),
        r#"{"tier":"L1","package":"playa","xml":"L1/playa.xml","exit_code":0,"environment":"ubuntu-latest","duration_s":1,"report_present":true}
"#,
    )
    .unwrap();

    let records = records_from_artifact(&ArtifactDir {
        name: "junit-playa-L1-ubuntu-latest".to_owned(),
        path: artifact,
    })
    .unwrap();

    assert!(records[0].parse_error.is_some());
    assert!(!records[0].report_present);
    assert_eq!(records[0].counts.passed, 0);
}

#[test]
fn a_manifest_record_for_a_missing_xml_file_is_a_parse_error() {
    let temp = TempDir::new("absentxml");
    let artifact = temp.path().join("junit-research-L1-ubuntu-latest");
    fs::create_dir_all(&artifact).unwrap();
    fs::write(
        artifact.join("manifest.jsonl"),
        r#"{"tier":"L1","package":"research","xml":"L1/research.xml","exit_code":0,"environment":"ubuntu-latest","duration_s":1,"report_present":true}
"#,
    )
    .unwrap();

    let records = records_from_artifact(&ArtifactDir {
        name: "junit-research-L1-ubuntu-latest".to_owned(),
        path: artifact,
    })
    .unwrap();

    assert!(records[0].parse_error.is_some());
    assert!(!records[0].report_present);
}

#[test]
fn a_malformed_manifest_line_is_a_hard_error() {
    let temp = TempDir::new("badmanifest");
    let artifact = temp.path().join("junit-a-L1-ubuntu-latest");
    fs::create_dir_all(&artifact).unwrap();
    fs::write(artifact.join("manifest.jsonl"), "{not json}\n").unwrap();

    let err = records_from_artifact(&ArtifactDir {
        name: "junit-a-L1-ubuntu-latest".to_owned(),
        path: artifact,
    })
    .expect_err("a corrupt manifest must not be silently ignored");
    assert!(format!("{err:#}").contains("malformed manifest record"));
}

#[test]
fn relative_paths_join_without_posix_assumptions() {
    let base = Path::new("root");
    assert_eq!(
        join_relative(base, "L1/biscuit-file.xml"),
        base.join("L1").join("biscuit-file.xml")
    );
    assert_eq!(
        join_relative(base, "L1\\biscuit-file.xml"),
        base.join("L1").join("biscuit-file.xml")
    );
    assert_eq!(
        join_relative(base, "./L1//x.xml"),
        base.join("L1").join("x.xml")
    );
}

// ---------------------------------------------------------------------------
// Rendering and dates
// ---------------------------------------------------------------------------

#[test]
fn the_grid_never_renders_a_missing_cell_as_pass() {
    let cells = classify_simple(
        &[
            expectation("claudine", "ubuntu-latest", Tier::L1),
            expectation("sniff", "ubuntu-latest", Tier::L1),
        ],
        &[passing_record("sniff", "ubuntu-latest", Tier::L1)],
    );
    let markdown = render_grid(&rollup_of(cells, &["claudine", "sniff"]));

    assert!(markdown.contains("MISSING"));
    assert!(markdown.contains("| `claudine` |"));
    let claudine_row = markdown
        .lines()
        .find(|line| line.starts_with("| `claudine` |"))
        .expect("claudine has a row");
    assert!(
        !claudine_row.contains("PASS"),
        "a MISSING leg must never render as PASS: {claudine_row}"
    );
}

#[test]
fn the_grid_renders_nothing_to_run_and_not_scheduled_as_themselves() {
    let cells = classify_simple(
        &[expectation("tabby", "ubuntu-latest", Tier::L1)],
        &[record("tabby", "ubuntu-latest", Tier::L1)],
    );
    let markdown = render_grid(&rollup_of(cells, &["tabby"]));
    assert!(markdown.contains("NOTHING TO RUN"), "{markdown}");
    assert!(!markdown.contains("PASS 0/0/0"), "{markdown}");
}

#[test]
fn table_cells_escape_pipes_so_the_grid_cannot_be_corrupted() {
    assert_eq!(cell_text("a|b"), "a\\|b");
    assert_eq!(cell_text("a\nb"), "a b");
}

#[rstest]
#[case(0, 1970, 1, 1)]
#[case(19_723, 2024, 1, 1)]
#[case(20_664, 2026, 7, 30)]
#[case(20_147, 2025, 2, 28)]
#[case(19_782, 2024, 2, 29)]
fn civil_from_days_matches_known_dates(
    #[case] days: i64,
    #[case] year: i64,
    #[case] month: u32,
    #[case] day: u32,
) {
    assert_eq!(civil_from_days(days), (year, month, day));
}

#[test]
fn today_is_a_sortable_iso_date() {
    let today = today_utc().expect("system clock is readable");
    assert_eq!(today.len(), 10);
    assert!(today.as_str() > "2020-01-01");
}

// ---------------------------------------------------------------------------
// Argument parsing
// ---------------------------------------------------------------------------

#[test]
fn repeated_and_comma_joined_flags_flatten_to_one_list() {
    let args = Args::parse(
        ["--scope", "a,b", "--scope=c", "--scope", " d "]
            .into_iter()
            .map(str::to_owned),
    )
    .unwrap();
    assert_eq!(args.list("scope"), vec!["a", "b", "c", "d"]);
}

#[test]
fn a_positional_argument_is_rejected() {
    assert!(Args::parse(["oops".to_owned()].into_iter()).is_err());
}

// ---------------------------------------------------------------------------
// `wsl2-ubuntu` cells
// ---------------------------------------------------------------------------

fn scope_of(packages: &[&str]) -> BTreeSet<String> {
    packages.iter().map(|p| (*p).to_owned()).collect()
}

/// The reported bug that motivated environment-keyed cells: green legs filed
/// `NOT SCHEDULED`.
#[test]
fn a_passing_wsl2_leg_renders_pass_not_not_scheduled() {
    let expected = expected_cells(&[policy("biscuit-hash")], &scope_of(&["biscuit-hash"]), &test_environments());

    assert!(
        expected
            .iter()
            .any(|cell| cell.key.environment == "wsl2-ubuntu"),
        "a gating package must schedule a wsl2-ubuntu cell"
    );

    let cells = classify_simple(
        &expected,
        &[passing_record("biscuit-hash", "wsl2-ubuntu", Tier::L1)],
    );
    let cell = cells
        .iter()
        .find(|cell| cell.key.environment == "wsl2-ubuntu")
        .expect("the wsl2-ubuntu cell must exist");

    assert_eq!(cell.state, CellState::Pass);
    assert!(cell.scheduled);
    assert_eq!(measured_counts(cell).passed, 3);
}

/// The dangerous inverse. A leg policy scheduled that uploads nothing must not
/// quietly become a non-blocking `NOT SCHEDULED`.
#[test]
fn a_scheduled_wsl2_leg_with_no_report_is_missing_and_blocks() {
    let expected = expected_cells(&[policy("biscuit-hash")], &scope_of(&["biscuit-hash"]), &test_environments());

    // Every native leg reported; only wsl2-ubuntu is silent.
    let records: Vec<RunRecord> = ["ubuntu-latest", "windows-latest", "macos-latest"]
        .into_iter()
        .map(|environment| passing_record("biscuit-hash", environment, Tier::L1))
        .collect();

    let cells = classify_simple(&expected, &records);
    let cell = cells
        .iter()
        .find(|cell| cell.key.environment == "wsl2-ubuntu")
        .expect("a scheduled leg must render a cell even with no evidence");

    assert_eq!(cell.state, CellState::Missing);
    assert!(cell.state.blocks(), "MISSING must fail the summary gate");
    assert!(cell
        .reasons
        .iter()
        .any(|reason| reason.contains("produced no report")));

    let findings = verdict(
        &rollup_of(cells, &["biscuit-hash"]),
        &Baseline::default(),
        None,
    );
    assert!(blocks_with_rule(&findings, "cell-missing"));
}

/// Evidence proves a leg ran, so the cell must report what the tests did. The
/// policy disagreement is separately blocking rather than a state that hides
/// the counts.
#[test]
fn passing_evidence_for_an_unscheduled_cell_renders_pass_and_blocks() {
    let cells = classify_simple(&[], &[passing_record("ghost", "wsl2-ubuntu", Tier::L1)]);
    let cell = only_cell(cells.clone());

    assert!(!cell.scheduled);
    assert_eq!(
        cell.state,
        CellState::Pass,
        "a leg that ran and passed is not `NOT SCHEDULED`"
    );
    assert_eq!(measured_counts(&cell).passed, 3);

    let findings = verdict(&rollup_of(cells, &["ghost"]), &Baseline::default(), None);
    assert!(blocks_with_rule(&findings, "cell-unscheduled-evidence"));
}

// ---------------------------------------------------------------------------
// compare
// ---------------------------------------------------------------------------

fn compare_cell(package: &str, state: CellState, failed: &[&str]) -> Cell {
    Cell {
        state,
        scheduled: state != CellState::NotScheduled,
        failed_tests: failed.iter().map(|t| (*t).to_owned()).collect(),
        ..blank_cell(cell_key(package, "ubuntu-latest", Tier::L1))
    }
}

fn compare_rollup(cells: Vec<Cell>) -> Rollup {
    Rollup {
        schema_version: RESULT_SCHEMA_VERSION,
        run_id: None,
        scope: Vec::new(),
        areas: derived_areas(&cells),
        area_scope: Vec::new(),
        accepted_evidence: Vec::new(),
        scope_degraded: false,
        scheduled: None,
        builds: Vec::new(),
        unplanned_completions: Vec::new(),
        records: Vec::new(),
        cells,
    }
}

#[test]
fn a_failure_absent_from_the_base_is_a_regression() {
    let base = compare_rollup(vec![compare_cell("sniff", CellState::Fail, &["a"])]);
    let head = compare_rollup(vec![compare_cell("sniff", CellState::Fail, &["a", "b"])]);

    let result = compare(&base, &head);

    assert!(result.regressed());
    assert_eq!(result.changed.len(), 1);
    assert_eq!(result.changed[0].new_failures, vec!["b".to_owned()]);
    assert_eq!(result.changed[0].shared_failures, 1);
}

#[test]
fn an_identical_failure_set_is_not_a_regression() {
    let base = compare_rollup(vec![compare_cell("sniff", CellState::Fail, &["a", "b"])]);
    let head = compare_rollup(vec![compare_cell("sniff", CellState::Fail, &["b", "a"])]);

    let result = compare(&base, &head);

    assert!(!result.regressed());
    assert_eq!(result.unchanged, 1);
    assert!(result.changed.is_empty());
}

#[test]
fn dropping_a_failure_is_reported_without_blocking() {
    let base = compare_rollup(vec![compare_cell("sniff", CellState::Fail, &["a", "b"])]);
    let head = compare_rollup(vec![compare_cell("sniff", CellState::Pass, &[])]);

    let result = compare(&base, &head);

    assert!(!result.regressed());
    assert_eq!(result.changed.len(), 1);
    assert_eq!(result.changed[0].fixed_failures.len(), 2);
}

/// `MISSING` and `POLICY GAP` carry no `failed_tests`, so a cell that stops
/// reporting names no test. Identity comparison alone would score it unchanged.
#[rstest]
#[case(CellState::Missing)]
#[case(CellState::PolicyGap)]
fn a_cell_that_starts_blocking_regresses_without_naming_a_test(#[case] head_state: CellState) {
    let base = compare_rollup(vec![compare_cell("sniff", CellState::Pass, &[])]);
    let head = compare_rollup(vec![compare_cell("sniff", head_state, &[])]);

    let result = compare(&base, &head);

    assert!(result.regressed());
    assert!(result.changed[0].new_failures.is_empty());
}

/// A branch routinely schedules a narrower scope than `main`. Counting a cell
/// only one side ran would credit or blame it for work that was never measured.
#[rstest]
#[case(CellState::NotScheduled, CellState::Fail, "not scheduled on base")]
#[case(CellState::Fail, CellState::NotScheduled, "not scheduled on head")]
#[case(CellState::NotScheduled, CellState::NotScheduled, "not scheduled on either side")]
fn a_cell_missing_from_one_side_is_not_comparable(
    #[case] base_state: CellState,
    #[case] head_state: CellState,
    #[case] expected: &str,
) {
    let base = compare_rollup(vec![compare_cell("sniff", base_state, &["a"])]);
    let head = compare_rollup(vec![compare_cell("sniff", head_state, &["a"])]);

    let result = compare(&base, &head);

    assert!(!result.regressed());
    assert_eq!(result.incomparable.len(), 1, "exactly one entry per cell");
    assert_eq!(result.incomparable[0].reason, expected);
    assert!(result.changed.is_empty());
    assert_eq!(result.unchanged, 0);
}

#[test]
fn a_cell_present_in_only_one_document_is_not_comparable() {
    let base = compare_rollup(vec![compare_cell("sniff", CellState::Fail, &["a"])]);
    let head = compare_rollup(vec![compare_cell("queue", CellState::Fail, &["b"])]);

    let result = compare(&base, &head);

    assert!(!result.regressed());
    assert_eq!(result.incomparable.len(), 2);
}

/// Write one result document per slice and return the `--<flag>` argument
/// pairs that name them.
fn slice_args(temp: &TempDir, flag: &str, slices: &[(&str, Rollup)]) -> Vec<String> {
    let mut args = Vec::new();
    for (name, slice) in slices {
        let path = temp.path().join(format!("{name}.json"));
        fs::write(&path, serde_json::to_string(slice).unwrap()).unwrap();
        args.push(format!("--{flag}"));
        args.push(path.to_str().unwrap().to_owned());
    }
    args
}

fn areaed(mut rollup: Rollup, area: &str, run_id: Option<&str>) -> Rollup {
    for cell in &mut rollup.cells {
        cell.area = area.to_owned();
    }
    rollup.areas = derived_areas(&rollup.cells);
    rollup.run_id = run_id.map(str::to_owned);
    rollup
}

/// `just ci-diff` downloads one run's `ci-results-<slug>` slices, since no
/// whole-run document exists any more; `compare` folds them by concatenation.
#[test]
fn compare_folds_repeated_base_and_head_slices_without_judging_them() {
    let temp = TempDir::new("compare-fold");
    let base_sniff = areaed(
        compare_rollup(vec![compare_cell("sniff", CellState::Fail, &["a"])]),
        "sniff",
        Some("100"),
    );
    let base_queue = areaed(
        compare_rollup(vec![compare_cell("queue", CellState::Pass, &[])]),
        "queue",
        Some("100"),
    );
    // The regression hides in the SECOND head slice: a single-file compare
    // would report `queue` as not comparable and clear the branch.
    let head_sniff = areaed(
        compare_rollup(vec![compare_cell("sniff", CellState::Fail, &["a"])]),
        "sniff",
        Some("200"),
    );
    let head_queue = areaed(
        compare_rollup(vec![compare_cell("queue", CellState::Fail, &["b"])]),
        "queue",
        Some("200"),
    );
    let summary = temp.path().join("summary.md");
    let mut raw = slice_args(&temp, "base", &[("base-sniff", base_sniff), ("base-queue", base_queue)]);
    raw.extend(slice_args(&temp, "head", &[("head-sniff", head_sniff), ("head-queue", head_queue)]));
    raw.extend(["--summary".to_owned(), summary.to_str().unwrap().to_owned()]);
    let args = Args::parse(raw.into_iter()).unwrap();

    assert_eq!(cmd_compare(&args).unwrap(), EXIT_BLOCKED, "queue regressed in the second slice");

    let rendered = fs::read_to_string(&summary).unwrap();
    assert!(rendered.contains("base: run 100 · head: run 200"), "{rendered}");
    assert!(rendered.contains("queue/ubuntu-latest/L1"), "{rendered}");
    assert!(!rendered.contains("not comparable"), "both sides carry both cells: {rendered}");
}

#[test]
fn compare_refuses_a_cell_that_two_slices_both_carry() {
    let temp = TempDir::new("compare-overlap");
    let twice = areaed(
        compare_rollup(vec![compare_cell("sniff", CellState::Pass, &[])]),
        "sniff",
        None,
    );
    let mut raw = slice_args(&temp, "base", &[("one", twice.clone()), ("two", twice.clone())]);
    raw.extend(slice_args(&temp, "head", &[("head", twice)]));
    let args = Args::parse(raw.into_iter()).unwrap();

    let error = cmd_compare(&args).unwrap_err().to_string();

    assert!(
        error.contains("sniff/ubuntu-latest/L1") && error.contains("earlier `--base` slice"),
        "{error}"
    );
}

#[test]
fn compare_still_requires_at_least_one_document_per_side() {
    let temp = TempDir::new("compare-missing");
    let only = areaed(
        compare_rollup(vec![compare_cell("sniff", CellState::Pass, &[])]),
        "sniff",
        None,
    );
    let raw = slice_args(&temp, "base", &[("base", only)]);
    let args = Args::parse(raw.into_iter()).unwrap();

    let error = cmd_compare(&args).unwrap_err().to_string();

    assert!(error.contains("`--head` is required"), "{error}");
}
// ---------------------------------------------------------------------------
// The area-owned result model
//
// Phase 2 of `fixes/2026-09-11-cicd-cleanup/plan.md` froze these contracts as
// `pending_contract` fixtures; Phase 5 implements them, so the wrappers are
// gone and a regression fails this suite directly. The fixtures that pin the
// *defect* (`the_pr_76_fixture_reproduces_the_regression_exactly`) are
// deliberately kept: they are what stops a contract from being satisfied by
// changing what the fixture builds.
// ---------------------------------------------------------------------------

/// The six packages and seven cells PR #76 filed as `MISSING`, from
/// `fixes/2026-09-11-cicd-cleanup/baseline-2026-09-11.md` section 4.
const PR76_L1_PACKAGES: [&str; 6] = [
    "biscuit-speaks",
    "biscuit-speaks-cli",
    "claudine",
    "claudine-cli",
    "playa",
    "playa-cli",
];

fn pr76_policies() -> Vec<PackagePolicy> {
    let mut policies: Vec<PackagePolicy> = PR76_L1_PACKAGES.iter().map(|p| policy(p)).collect();
    // `claudine-cli` is the one package with an L2 tier, giving the seventh cell.
    let cli = policies
        .iter_mut()
        .find(|p| p.package == "claudine-cli")
        .expect("claudine-cli is in the fixture");
    cli.tiers = vec![Tier::L1, Tier::L2];
    cli.l2_backends = vec!["tmux".to_owned()];
    policies
}

/// The run as it actually happened: every hosted environment reported, macOS
/// reported nothing because a local receipt suppressed its execution, and
/// nothing told the rollup the receipt existed.
fn pr76_cells() -> Vec<Cell> {
    let policies = pr76_policies();
    let scope = scope_of(&PR76_L1_PACKAGES);
    let expected = expected_cells(&policies, &scope, &test_environments());
    classify_simple(&expected, &pr76_records())
}

/// Every hosted record the run produced. macOS is absent by construction.
fn pr76_records() -> Vec<RunRecord> {
    let mut records = Vec::new();
    for package in PR76_L1_PACKAGES {
        for environment in ["ubuntu-latest", "windows-latest", "wsl2-ubuntu"] {
            records.push(passing_record(package, environment, Tier::L1));
        }
    }
    records.push(passing_record("claudine-cli", "ubuntu-latest", Tier::L2));
    records
}

/// The same run, rolled up against the plan that scheduled it: the seven macOS
/// cells are reused from the receipt that suppressed their execution.
fn pr76_cells_from_the_plan() -> Vec<Cell> {
    let mut cells = Vec::new();
    for package in PR76_L1_PACKAGES {
        for environment in ENVIRONMENTS {
            cells.push(plan_cell_json(package, environment, "L1", environment == "macos-latest"));
        }
    }
    for environment in ENVIRONMENTS {
        // Windows and the WSL2 guest host no L2 backend, and both absences are
        // governed: the plan accepts them rather than scheduling a job.
        if matches!(environment, "windows-latest" | "wsl2-ubuntu") {
            let mut gap = accepted_gap_cell_json(true, "2027-01-31");
            gap["environment"] = serde_json::json!(environment);
            cells.push(gap);
            continue;
        }
        cells.push(plan_cell_json(
            "claudine-cli",
            environment,
            "L2",
            environment == "macos-latest",
        ));
    }
    let plan = plan_of(cells);
    let expected = plan_expected_cells(&plan).expect("the plan is the current generation");
    classify_simple(&expected, &pr76_records())
}

const ENVIRONMENTS: [&str; 4] = [
    "ubuntu-latest",
    "windows-latest",
    "macos-latest",
    "wsl2-ubuntu",
];

/// One plan cell, in the JSON the planner writes. Built as text rather than as
/// a struct so the fixtures exercise the deserializer the artifact is read
/// through, not a hand-built value that cannot drift with it.
fn plan_cell_json(
    package: &str,
    environment: &str,
    gate: &str,
    reused: bool,
) -> serde_json::Value {
    let area = package.trim_end_matches("-cli");
    let mut cell = serde_json::json!({
        "package": package,
        "area": area,
        "environment": environment,
        "gate": gate,
        "execution": "execute",
        "origin": "ci",
        "state": "pending",
        "target_kinds": if gate == "L1" { vec!["lib", "test"] } else { Vec::new() },
        "compile_coverage_from": if gate == "L1" { "L1" } else { "" },
        "selection_reason": format!("{package} declares the {gate} tier"),
    });
    if reused {
        cell["execution"] = serde_json::json!("reuse");
        cell["origin"] = serde_json::json!("local");
        cell["state"] = serde_json::json!("reused");
        cell["evidence"] = receipt_evidence(package, gate, "pass", 3, 0);
    }
    cell
}

/// The accepted-cell record `local_evidence.py verify --cells` publishes.
fn receipt_evidence(package: &str, gate: &str, outcome: &str, passed: u32, failed: u32) -> serde_json::Value {
    serde_json::json!({
        "package": package,
        "gate": gate,
        "environment": "macos-latest",
        "origin": "local",
        "outcome": outcome,
        "completion": "complete",
        "exit_code": if outcome == "pass" { 0 } else { 100 },
        "counts": {
            "total": passed + failed,
            "passed": passed,
            "failed": failed,
            "skipped": 0,
            "errored": 0,
        },
        "duration_s": 12,
        "gate_input_identity": "abcdef0123456789",
        "backends": Vec::<String>::new(),
        "report": "junit/L1.xml",
        "failed_tests": if failed > 0 { vec![format!("{package}::boom")] } else { Vec::new() },
        "measurements": format!("{} test(s), {failed} failed, 12s", passed + failed),
        "evidence": {
            "ref": "refs/notes/ci-local/macos-latest",
            "commit": "f".repeat(40),
            "host": {"os": "macos", "kernel": "27.0.0", "report_dir": "~/.rusty-biscuit/ci-evidence/0156096ff"},
        },
    })
}

/// A resolved plan carrying `cells`, parsed exactly as the artifact is.
fn plan_of(cells: Vec<serde_json::Value>) -> ResolvedPlan {
    let packages: BTreeSet<String> = cells
        .iter()
        .map(|cell| cell["package"].as_str().unwrap_or_default().to_owned())
        .collect();
    let document = serde_json::json!({
        "schema_version": PLAN_SCHEMA_VERSION,
        "packages": packages
            .iter()
            .map(|package| serde_json::json!({"package": package}))
            .collect::<Vec<_>>(),
        "cells": cells,
    });
    serde_json::from_str(&document.to_string()).expect("the plan document parses")
}

fn find_cell<'a>(cells: &'a [Cell], package: &str, environment: &str, tier: Tier) -> &'a Cell {
    cells
        .iter()
        .find(|cell| cell.key == cell_key(package, environment, tier.clone()))
        .unwrap_or_else(|| panic!("no {package}/{environment}/{tier} cell in {cells:#?}"))
}

// --- AC6: the PR #76 regression ------------------------------------------

#[test]
fn the_pr_76_macos_cells_must_not_resolve_to_missing() {
    let cells = pr76_cells_from_the_plan();
    let macos: Vec<&Cell> = cells
        .iter()
        .filter(|cell| cell.key.environment == "macos-latest")
        .collect();

    assert_eq!(
        7,
        macos.len(),
        "the regression is exactly seven macOS cells: six L1 and one L2"
    );
    for cell in macos {
        assert_ne!(
            cell.state,
            CellState::Missing,
            "{} resolved to MISSING although local evidence proved it passed",
            cell.key
        );
        assert_eq!(cell.state, CellState::Pass);
        assert_eq!(cell.origin, Origin::Local);
    }
}

#[test]
fn the_pr_76_fixture_reproduces_the_regression_exactly() {
    // Non-pending: pins the defect itself, so a Phase 5 change that makes the
    // contract above pass by changing what the fixture *builds* is caught here.
    // This is the run WITHOUT its plan — nothing tells the rollup a receipt
    // satisfied those cells, and failing safe means MISSING.
    let cells = pr76_cells();
    let missing: Vec<String> = cells
        .iter()
        .filter(|cell| cell.key.environment == "macos-latest" && cell.state == CellState::Missing)
        .map(|cell| cell.key.to_string())
        .collect();

    assert_eq!(
        vec![
            "biscuit-speaks-cli/macos-latest/L1",
            "biscuit-speaks/macos-latest/L1",
            "claudine-cli/macos-latest/L1",
            "claudine-cli/macos-latest/L2",
            "claudine/macos-latest/L1",
            "playa-cli/macos-latest/L1",
            "playa/macos-latest/L1",
        ],
        {
            let mut sorted = missing;
            sorted.sort();
            sorted
        }
    );
}

#[test]
fn the_pr_76_hosted_cells_still_pass() {
    // The other half of the regression: everything that ran was green, so a
    // Phase 5 fix must not make the macOS cells pass by degrading these. The two
    // exceptions are the governed L2 gaps the baseline records as POLICY GAP,
    // which did not block that run and must not start to.
    let cells = pr76_cells();
    let not_passing: Vec<String> = cells
        .iter()
        .filter(|cell| cell.key.environment != "macos-latest" && cell.state != CellState::Pass)
        .map(|cell| format!("{} = {}", cell.key, cell.state))
        .collect();
    assert_eq!(
        vec![
            "claudine-cli/windows-latest/L2 = POLICY GAP",
            "claudine-cli/wsl2-ubuntu/L2 = POLICY GAP",
        ],
        not_passing
    );
}

#[test]
fn the_pr_76_hosted_cells_stay_ci_origin_when_the_plan_is_read() {
    // Reusing macOS must not quietly relabel the environments that did run.
    let cells = pr76_cells_from_the_plan();
    for cell in cells
        .iter()
        .filter(|cell| cell.key.environment != "macos-latest")
    {
        let expected = if cell.state == CellState::AcceptedGap {
            // Nothing ran and nothing was reused: the cell has no result to
            // attribute to anyone.
            Origin::Unproduced
        } else {
            Origin::Ci
        };
        assert_eq!(cell.origin, expected, "{} changed origin", cell.key);
        assert!(cell.evidence.is_none(), "{} invented evidence", cell.key);
    }

    // The two governed gaps of that run stay visible and stay non-blocking.
    let gaps: Vec<String> = cells
        .iter()
        .filter(|cell| cell.state == CellState::AcceptedGap)
        .map(|cell| cell.key.to_string())
        .collect();
    assert_eq!(
        gaps,
        vec![
            "claudine-cli/windows-latest/L2".to_owned(),
            "claudine-cli/wsl2-ubuntu/L2".to_owned(),
        ]
    );
}

#[test]
fn a_reused_cell_carries_the_measurements_its_receipt_recorded() {
    let cells = pr76_cells_from_the_plan();
    let cell = find_cell(&cells, "claudine", "macos-latest", Tier::L1);

    assert_eq!(measured_counts(cell).passed, 3);
    assert_eq!(measured_counts(cell).total, 3);
    assert_eq!(cell.duration_s, Some(12.0));
    let evidence = cell.evidence.clone().expect("a reused cell names its receipt");
    assert_eq!(evidence.reference, "refs/notes/ci-local/macos-latest");
    assert_eq!(evidence.measurements, "3 test(s), 0 failed, 12s");
    assert_eq!(evidence.host, "macos 27.0.0");
    assert_eq!(evidence.report, "~/.rusty-biscuit/ci-evidence/0156096ff");
    assert!(
        cell.records.is_empty(),
        "no CI job ran for a reused cell, so it owns no run record"
    );
}

#[test]
fn the_result_document_records_the_evidence_it_was_scheduled_against() {
    let cells = pr76_cells_from_the_plan();
    let rollup = rollup_of(cells, &PR76_L1_PACKAGES);
    let json = serde_json::to_value(&rollup).expect("a rollup serializes");

    assert!(
        json.get("accepted_evidence").is_some(),
        "the rollup document records no accepted evidence; evidence accepted \
         for scheduling cannot satisfy its result cell"
    );
    assert_eq!(
        rollup.accepted_evidence.len(),
        7,
        "one entry per reused cell: {:#?}",
        rollup.accepted_evidence
    );
    for entry in &rollup.accepted_evidence {
        assert_eq!(entry.origin, Origin::Local);
        assert_eq!(entry.evidence.reference, "refs/notes/ci-local/macos-latest");
        assert!(!entry.area.is_empty(), "{} carries no area", entry.key);
    }
}

// --- AC4: one result model, with origin and evidence ---------------------

#[test]
fn a_result_cell_reports_where_its_result_came_from() {
    let cell = &pr76_cells_from_the_plan()[0];
    let json = serde_json::to_value(cell).expect("a cell serializes");
    assert!(
        json.get("origin").is_some(),
        "the result cell carries no `origin`; local, prior-local, and CI \
         results are indistinguishable in {json}"
    );
}

#[test]
fn a_result_cell_carries_its_area_alongside_its_package() {
    let cell = &pr76_cells_from_the_plan()[0];
    let json = serde_json::to_value(cell).expect("a cell serializes");
    assert!(
        json.get("area").is_some(),
        "the result cell carries no `area`; there is nothing to group \
         a top-level identity by in {json}"
    );
}

#[test]
fn package_stays_the_stored_identity_of_every_cell() {
    // Deliberately the inverse of the fixture above: Design Decision 1 forbids
    // re-keying results by area. Adding `area` is required; replacing
    // `package` with it is not.
    let cell = &pr76_cells_from_the_plan()[0];
    let json = serde_json::to_value(cell).expect("a cell serializes");
    assert!(json.get("package").is_some(), "package is the stored identity");
    assert!(json.get("environment").is_some());
    assert!(json.get("tier").is_some());
}

#[test]
fn a_prior_local_receipt_is_distinguishable_from_the_outgoing_head() {
    // Gate-input equivalence accepts a receipt from an OLDER head. That is a
    // weaker claim than an exact-tree match and the result must say so.
    let mut cell = plan_cell_json("claudine", "macos-latest", "L1", true);
    cell["origin"] = serde_json::json!("prior-local");
    cell["evidence"]["origin"] = serde_json::json!("prior-local");
    let plan = plan_of(vec![cell]);
    let expected = plan_expected_cells(&plan).expect("the current plan generation");
    let cell = only_cell(classify_simple(&expected, &[]));

    assert_eq!(cell.state, CellState::Pass);
    assert_eq!(cell.origin, Origin::PriorLocal);
    assert!(
        cell.reasons.iter().any(|reason| reason.contains("prior-local")),
        "the reason must name the weaker claim: {:#?}",
        cell.reasons
    );
}

#[test]
fn a_version_one_receipt_renders_its_measurements_as_unrecorded() {
    // Spec section 3.6: a v1 note carries no per-cell outcome. It is pass-only
    // by contract, and the text is part of the contract.
    let mut cell = plan_cell_json("claudine", "macos-latest", "L1", true);
    cell["evidence"] = serde_json::json!({
        "origin": "local",
        "evidence": "refs/notes/ci-local/macos-latest",
    });
    let plan = plan_of(vec![cell]);
    let expected = plan_expected_cells(&plan).expect("the current plan generation");
    let cell = only_cell(classify_simple(&expected, &[]));

    assert_eq!(cell.state, CellState::Pass);
    assert_eq!(cell.counts, None, "a v1 receipt measured no tests");
    let evidence = cell.evidence.clone().expect("the note is still named");
    assert_eq!(evidence.measurements, "not recorded (v1 receipt)");
    assert_eq!(evidence.reference, "refs/notes/ci-local/macos-latest");
}

#[test]
fn a_check_reused_through_its_l1_receipt_reports_no_test_counts() {
    // The planner's `check_evidence`: a check cell has no receipt of its own,
    // so it links the package's L1 receipt without carrying its counts.
    let mut cell = plan_cell_json("claudine", "macos-latest", "check", true);
    cell["evidence"] = serde_json::json!({
        "package": "claudine",
        "environment": "macos-latest",
        "gate": "check",
        "origin": "local",
        "outcome": "pass",
        "covered_by": "L1",
        "measurements": "compile-only; covered by the passing L1 on macos-latest",
        "evidence": receipt_evidence("claudine", "L1", "pass", 3, 0)["evidence"],
    });
    let plan = plan_of(vec![cell]);
    let expected = plan_expected_cells(&plan).expect("the current plan generation");
    let cell = only_cell(classify_simple(&expected, &[]));

    assert_eq!(cell.state, CellState::Pass);
    assert_eq!(cell.counts, None, "an L1 test count is not a check measurement");
    let evidence = cell.evidence.clone().expect("the L1 receipt is still named");
    assert_eq!(
        evidence.measurements,
        "compile-only; covered by the passing L1 on macos-latest"
    );
    assert_eq!(evidence.reference, "refs/notes/ci-local/macos-latest");
}

#[test]
fn a_reused_cell_that_also_produced_ci_evidence_reports_the_executed_result() {
    // The plan and the run disagree: something executed work the plan reused.
    // The executed result is the one with a report behind it, and the
    // disagreement is stated rather than hidden.
    let plan = plan_of(vec![plan_cell_json("claudine", "macos-latest", "L1", true)]);
    let expected = plan_expected_cells(&plan).expect("the current plan generation");
    let mut record = record("claudine", "macos-latest", Tier::L1);
    record.counts = Counts {
        total: 2,
        passed: 1,
        failed: 1,
        ..Counts::default()
    };
    record.failed_tests = vec!["claudine::real_failure".to_owned()];
    let cell = only_cell(classify_simple(&expected, &[record]));

    assert_eq!(cell.state, CellState::Fail);
    assert_eq!(cell.origin, Origin::Ci);
    assert_eq!(cell.failed_tests, vec!["claudine::real_failure".to_owned()]);
    assert!(
        cell.reasons
            .iter()
            .any(|reason| reason.contains("also produced CI evidence")),
        "the disagreement must be visible: {:#?}",
        cell.reasons
    );
}

// --- AC8: a failure blocks its own area, and only its own area -----------

#[test]
fn a_complete_failed_local_result_stays_a_failure() {
    let mut cell = plan_cell_json("claudine", "macos-latest", "L1", true);
    cell["evidence"] = receipt_evidence("claudine", "L1", "fail", 2, 1);
    let plan = plan_of(vec![cell]);
    let expected = plan_expected_cells(&plan).expect("the current plan generation");
    let cell = only_cell(classify_simple(&expected, &[]));

    assert_eq!(cell.state, CellState::Fail);
    assert_eq!(cell.origin, Origin::Local);
    assert_eq!(cell.failed_tests, vec!["claudine::boom".to_owned()]);

    let findings = verdict(
        &rollup_of(vec![cell], &["claudine"]),
        &Baseline::default(),
        None,
    );
    assert!(
        blocks_with_rule(&findings, "cell-failed"),
        "reuse must not turn a failure into a success: {findings:#?}"
    );
}

/// Two areas, one red. Narrowing is what makes the outcome area-owned.
fn two_area_rollup() -> Rollup {
    let cells = vec![
        Cell {
            area: "claudine".to_owned(),
            state: CellState::Fail,
            origin: Origin::Ci,
            failed_tests: vec!["claudine::boom".to_owned()],
            scheduled: true,
            ..blank_cell(cell_key("claudine", "ubuntu-latest", Tier::L1))
        },
        Cell {
            area: "playa".to_owned(),
            state: CellState::Pass,
            origin: Origin::Ci,
            counts: Some(Counts {
                total: 4,
                passed: 4,
                ..Counts::default()
            }),
            scheduled: true,
            ..blank_cell(cell_key("playa", "ubuntu-latest", Tier::L1))
        },
    ];
    rollup_of(cells, &["claudine", "playa"])
}

#[test]
fn a_failed_area_blocks_only_its_own_slice() {
    let rollup = two_area_rollup();

    let claudine = rollup.narrowed(&["claudine".to_owned()].into_iter().collect());
    let findings = verdict(&claudine, &Baseline::default(), None);
    assert!(
        blocks_with_rule(&findings, "cell-failed"),
        "the owning area must block: {findings:#?}"
    );

    let playa = rollup.narrowed(&["playa".to_owned()].into_iter().collect());
    let findings = verdict(&playa, &Baseline::default(), None);
    assert!(
        !any_block(&findings),
        "an independent area must still complete and stay green: {findings:#?}"
    );
}

#[test]
fn narrowing_keeps_only_the_areas_own_cells_scope_and_evidence() {
    let mut rollup = two_area_rollup();
    rollup.accepted_evidence = vec![AcceptedEvidence {
        key: cell_key("playa", "macos-latest", Tier::L1),
        area: "playa".to_owned(),
        origin: Origin::Local,
        measurements: "4 test(s), 0 failed, 3s".to_owned(),
        evidence: Evidence {
            reference: "refs/notes/ci-local/macos-latest".to_owned(),
            ..Evidence::default()
        },
    }];
    rollup.scheduled = Some(vec![
        cell_key("claudine", "ubuntu-latest", Tier::L1),
        cell_key("playa", "ubuntu-latest", Tier::L1),
    ]);

    let playa = rollup.narrowed(&["playa".to_owned()].into_iter().collect());

    assert_eq!(playa.scope, vec!["playa".to_owned()]);
    assert_eq!(playa.areas, vec!["playa".to_owned()]);
    assert_eq!(playa.area_scope, vec!["playa".to_owned()]);
    assert_eq!(playa.cells.len(), 1);
    assert_eq!(playa.accepted_evidence.len(), 1);
    assert_eq!(
        playa.scheduled.as_deref(),
        Some([cell_key("playa", "ubuntu-latest", Tier::L1)].as_slice())
    );
}

#[test]
fn a_missing_cell_blocks_its_own_area() {
    let cells = vec![Cell {
        area: "claudine".to_owned(),
        state: CellState::Missing,
        scheduled: true,
        ..blank_cell(cell_key("claudine", "macos-latest", Tier::L1))
    }];
    let findings = verdict(
        &rollup_of(cells, &["claudine"]).narrowed(&["claudine".to_owned()].into_iter().collect()),
        &Baseline::default(),
        None,
    );
    assert!(blocks_with_rule(&findings, "cell-missing"), "{findings:#?}");
}

#[test]
fn a_prohibited_cell_is_missing_and_names_the_constraint() {
    // A recorded execution constraint stops the push, never CI's expectation.
    // If a prohibited cell reaches a run unsatisfied, its coverage is genuinely
    // absent and the area must block.
    let mut cell = plan_cell_json("claudine", "wsl2-ubuntu", "L1", false);
    cell["execution"] = serde_json::json!("omit");
    cell["origin"] = serde_json::json!("none");
    cell["state"] = serde_json::json!("prohibited");
    cell["prohibition"] = serde_json::json!({
        "owner": "@yankeeinlondon",
        "reason": "WSL was already run; do not run it again",
        "expiry": "2026-10-01",
    });
    let plan = plan_of(vec![cell]);
    let expected = plan_expected_cells(&plan).expect("the current plan generation");
    let cell = only_cell(classify_simple(&expected, &[]));

    assert_eq!(cell.state, CellState::Missing);
    assert_eq!(cell.origin, Origin::Unproduced);
    assert!(
        cell.reasons
            .iter()
            .any(|reason| reason.contains("do not run it again")),
        "the constraint must be named: {:#?}",
        cell.reasons
    );
}

// --- AC9: the accepted-gap state ----------------------------------------

fn accepted_gap_cell_json(governed: bool, expiry: &str) -> serde_json::Value {
    let mut cell = plan_cell_json("claudine-cli", "windows-latest", "L2", false);
    cell["execution"] = serde_json::json!("omit");
    cell["origin"] = serde_json::json!("none");
    cell["state"] = serde_json::json!("accepted-gap");
    cell["gap"] = serde_json::json!({
        "capability": "tmux",
        "governed": governed,
        "policy": ".github/ci/environments.json",
        "owner": "@yankeeinlondon",
        "reason": "tmux has no Windows port",
        "expiry": expiry,
        "closes": "features/_unscheduled/windows-l2-ci-leg",
    });
    if !governed {
        cell["gap"] = serde_json::json!({
            "capability": "tmux",
            "governed": false,
            "policy": ".github/ci/environments.json",
        });
    }
    cell
}

fn accepted_gap_cell(governed: bool, expiry: &str) -> Cell {
    let plan = plan_of(vec![accepted_gap_cell_json(governed, expiry)]);
    let expected = plan_expected_cells(&plan).expect("the current plan generation");
    only_cell(classify_simple(&expected, &[]))
}

#[test]
fn accepted_gap_is_a_distinct_machine_readable_state() {
    let parsed = serde_json::from_str::<CellState>("\"ACCEPTED GAP\"")
        .expect("CellState parses the ACCEPTED GAP state");
    assert_eq!(parsed, CellState::AcceptedGap);
    assert_eq!(
        serde_json::to_string(&CellState::AcceptedGap).unwrap(),
        "\"ACCEPTED GAP\"",
        "the machine-readable name is part of the contract"
    );
    assert_ne!(
        CellState::AcceptedGap,
        CellState::PolicyGap,
        "an accepted gap must not collapse into an unowned one"
    );
}

#[test]
fn an_accepted_gap_carries_its_owner_expiry_policy_and_closure() {
    let cell = accepted_gap_cell(true, "2027-01-31");

    assert_eq!(cell.state, CellState::AcceptedGap);
    let gap = cell.declared_gap.clone().expect("a governed gap");
    assert_eq!(gap.owner, "@yankeeinlondon");
    assert_eq!(gap.expiry, "2027-01-31");
    assert_eq!(gap.capability, "tmux");
    assert_eq!(gap.policy, ".github/ci/environments.json");
    assert_eq!(gap.closes, "features/_unscheduled/windows-l2-ci-leg");

    let reason = cell.reasons.join(" ");
    for required in [
        "@yankeeinlondon",
        "2027-01-31",
        ".github/ci/environments.json",
        "features/_unscheduled/windows-l2-ci-leg",
        "to revoke",
    ] {
        assert!(
            reason.contains(required),
            "the visible description must carry {required:?}: {reason}"
        );
    }
}

#[test]
fn an_accepted_gap_is_neither_a_pass_nor_a_failure_and_does_not_block() {
    let cell = accepted_gap_cell(true, "2027-01-31");
    assert!(
        !cell.state.blocks(),
        "an owned, unexpired gap is not a failing observation"
    );

    let findings = verdict(
        &rollup_of(vec![cell], &["claudine-cli"]),
        &Baseline::default(),
        Some("2026-09-11"),
    );
    assert!(!any_block(&findings), "{findings:#?}");
    assert!(
        findings.iter().any(|finding| finding.rule == "policy-gap-accepted"
            && finding.severity == Severity::Note
            && finding.detail.contains("features/_unscheduled/windows-l2-ci-leg")),
        "acceptance must stay visible, with what closes it: {findings:#?}"
    );
}

#[test]
fn an_expired_accepted_gap_blocks_its_area() {
    let cell = accepted_gap_cell(true, "2026-01-01");
    let findings = verdict(
        &rollup_of(vec![cell], &["claudine-cli"]),
        &Baseline::default(),
        Some("2026-09-11"),
    );
    assert!(blocks_with_rule(&findings, "policy-gap-expired"), "{findings:#?}");
}

#[test]
fn an_ungoverned_gap_is_never_accepted_however_the_plan_labels_it() {
    // The plan says `accepted-gap`; the policy entry names no owner, reason, or
    // expiry. Acceptance that cannot be traced excuses nothing.
    let cell = accepted_gap_cell(false, "");
    assert_ne!(cell.state, CellState::AcceptedGap);
    assert!(cell.state.blocks());
    assert!(cell.declared_gap.is_none());
    assert!(
        cell.reasons
            .iter()
            .any(|reason| reason.contains("UNGOVERNED policy gap")),
        "the unowned absence must be named: {:#?}",
        cell.reasons
    );

    let findings = verdict(
        &rollup_of(vec![cell], &["claudine-cli"]),
        &Baseline::default(),
        Some("2026-09-11"),
    );
    assert!(any_block(&findings), "{findings:#?}");
    assert!(
        !findings
            .iter()
            .any(|finding| finding.rule == "policy-gap-accepted"),
        "an ungoverned gap is never acceptable: {findings:#?}"
    );
}

#[test]
fn an_accepted_gap_state_with_no_policy_entry_blocks() {
    // A hand-edited or corrupted document, not something the planner writes.
    // The verdict must still refuse it rather than read the state as consent.
    let cells = vec![Cell {
        area: "claudine-cli".to_owned(),
        state: CellState::AcceptedGap,
        scheduled: true,
        ..blank_cell(cell_key("claudine-cli", "windows-latest", Tier::L2))
    }];
    let findings = verdict(
        &rollup_of(cells, &["claudine-cli"]),
        &Baseline::default(),
        Some("2026-09-11"),
    );
    assert!(
        blocks_with_rule(&findings, "policy-gap-incomplete"),
        "{findings:#?}"
    );
}

#[test]
fn a_real_failure_outranks_an_accepted_gap() {
    // A gap declaration can never suppress evidence: something ran and failed.
    let plan = plan_of(vec![accepted_gap_cell_json(true, "2027-01-31")]);
    let expected = plan_expected_cells(&plan).expect("the current plan generation");
    let mut record = record("claudine-cli", "windows-latest", Tier::L2);
    record.counts = Counts {
        total: 1,
        failed: 1,
        ..Counts::default()
    };
    record.failed_tests = vec!["claudine_cli::l2".to_owned()];
    let cell = only_cell(classify_simple(&expected, &[record]));

    assert_eq!(cell.state, CellState::Fail);
}

#[test]
fn a_cancelled_job_is_not_an_accepted_gap() {
    // Spec section 6: an ordinary cancellation, a runner cancellation, and an
    // interrupted test are not accepted gaps. The state is never inferred from
    // a GitHub conclusion.
    let statuses = vec![ProducerStatus {
        package: "claudine".to_owned(),
        job: "check".to_owned(),
        result: "cancelled".to_owned(),
        environment: "windows-latest".to_owned(),
        detail: None,
        companion: None,
        companions: BTreeMap::new(),
        duration_s: None,
        dependents: Vec::new(),
        build: None,
        timings: None,
    }];
    let cells = status_cells(
        &statuses,
        &scope_of(&["claudine"]),
        &[],
        &[policy("claudine")],
        &[],
    );

    assert_eq!(cells.len(), 1);
    assert_eq!(cells[0].state, CellState::Missing);
    assert_ne!(cells[0].state, CellState::AcceptedGap);
}

// --- AC3: target coverage travels with the cell --------------------------

#[test]
fn a_cell_reports_the_target_kinds_and_compile_coverage_the_plan_gave_it() {
    let cells = pr76_cells_from_the_plan();
    let cell = find_cell(&cells, "claudine", "ubuntu-latest", Tier::L1);
    assert_eq!(cell.target_kinds, vec!["lib".to_owned(), "test".to_owned()]);
    assert_eq!(cell.compile_coverage_from, "L1");
}

#[test]
fn a_status_gate_reports_the_target_coverage_the_plan_scheduled_it_for() {
    // The check gate is where the `--all-targets` replacement is visible: it
    // exists only for target kinds no test gate compiles.
    let mut check = plan_cell_json("claudine", "windows-latest", "check", false);
    check["gate"] = serde_json::json!("check");
    check["target_kinds"] = serde_json::json!(["bench"]);
    check["compile_coverage_from"] = serde_json::json!("check");
    let plan = plan_of(vec![check]);
    let expected = plan_expected_cells(&plan).expect("the current plan generation");
    let statuses = vec![ProducerStatus {
        package: "claudine".to_owned(),
        job: "check".to_owned(),
        result: "success".to_owned(),
        environment: "windows-latest".to_owned(),
        detail: None,
        companion: None,
        companions: BTreeMap::new(),
        duration_s: None,
        dependents: Vec::new(),
        build: None,
        timings: None,
    }];

    let cells = status_cells(
        &statuses,
        &scope_of(&["claudine"]),
        &[],
        &[policy("claudine")],
        &expected,
    );

    assert_eq!(cells.len(), 1);
    assert_eq!(cells[0].state, CellState::Pass);
    assert_eq!(cells[0].target_kinds, vec!["bench".to_owned()]);
    assert_eq!(cells[0].compile_coverage_from, "check");
    assert_eq!(cells[0].area, "claudine");
}

#[test]
fn a_scheduled_gate_that_uploaded_no_status_is_missing_not_absent() {
    let plan = plan_of(vec![plan_cell_json("claudine", "ubuntu-latest", "lint", false)]);
    let expected = plan_expected_cells(&plan).expect("the current plan generation");

    let cells = status_cells(
        &[],
        &scope_of(&["claudine"]),
        &[],
        &[policy("claudine")],
        &expected,
    );

    assert_eq!(cells.len(), 1);
    assert_eq!(cells[0].state, CellState::Missing);
    assert_eq!(cells[0].origin, Origin::Unproduced);
}

/// The archive-path guard's cell as the planner's `archive_guard_only_selection`
/// emits it: one Linux lint cell whose required work is the guard companion and
/// whose producer skips clippy entirely.
fn companions_only_lint_cell_json() -> serde_json::Value {
    let mut cell = plan_cell_json("test-toolkit", "ubuntu-latest", "lint", false);
    cell["area"] = serde_json::json!("tools");
    cell["companions_only"] = serde_json::json!(true);
    cell["companions"] = serde_json::json!([{"name": "archive-path-guard"}]);
    cell
}

/// `2026-09-19-less-brittle`: the owning area's coverage audit is what detects a
/// planned guard that did not run. The guard adds no top-level job, so a run
/// that never started its lint cell has nothing else to notice — MISSING here is
/// the whole enforcement.
#[test]
fn a_planned_guard_only_lint_cell_that_never_ran_is_missing_and_blocks() {
    let plan = plan_of(vec![companions_only_lint_cell_json()]);
    let expected = plan_expected_cells(&plan).expect("the current plan generation");

    let cell = only_cell(status_cells(
        &[],
        &scope_of(&["test-toolkit"]),
        &[],
        &[policy("test-toolkit")],
        &expected,
    ));

    assert_eq!(cell.key.tier, Tier::parse("lint"));
    assert_eq!(cell.state, CellState::Missing);
    assert_eq!(cell.origin, Origin::Unproduced);

    let findings = verdict(
        &rollup_of(vec![cell], &["test-toolkit"]),
        &Baseline::default(),
        None,
    );
    assert!(blocks_with_rule(&findings, "cell-missing"));
}

/// R12 on the cell that has nothing else: the producer skips clippy, so a
/// companions-only cell whose sole companion went unreported evidenced NOTHING.
/// Reading its green job status as a pass is exactly the "partial scan labelled
/// a complete full-tree pass" the specification forbids.
#[test]
fn a_guard_only_lint_cell_with_no_companion_result_fails_rather_than_passes() {
    let plan = plan_of(vec![companions_only_lint_cell_json()]);
    let expected = plan_expected_cells(&plan).expect("the current plan generation");
    // Exactly what the producer writes when clippy is `if`-gated off and the
    // companion step did not succeed: a green JOB, no per-suite record.
    let statuses = vec![ProducerStatus {
        package: "test-toolkit".to_owned(),
        job: "lint".to_owned(),
        result: "success".to_owned(),
        environment: "ubuntu-latest".to_owned(),
        detail: None,
        companion: Some("skipped".to_owned()),
        companions: BTreeMap::new(),
        duration_s: None,
        dependents: Vec::new(),
        build: None,
        timings: None,
    }];

    let cell = only_cell(status_cells(
        &statuses,
        &scope_of(&["test-toolkit"]),
        &[],
        &[policy("test-toolkit")],
        &expected,
    ));

    assert_eq!(cell.state, CellState::Fail);
    assert!(
        cell.reasons.iter().any(|reason| reason.contains("archive-path-guard")
            && reason.contains("evidenced nothing at all")),
        "the reason must say the cell proved nothing, not merely that a \
         companion was uncovered: {:?}",
        cell.reasons
    );

    let findings = verdict(
        &rollup_of(vec![cell], &["test-toolkit"]),
        &Baseline::default(),
        None,
    );
    assert!(blocks_with_rule(&findings, "cell-failed"));
}

/// The same cell with its companion evidenced is a pass, and its clippy
/// duration stays ABSENT: the step never ran, and inventing `0` for it would
/// read as a measurement.
#[test]
fn a_guard_only_lint_cell_passes_on_its_companion_alone() {
    let plan = plan_of(vec![companions_only_lint_cell_json()]);
    let expected = plan_expected_cells(&plan).expect("the current plan generation");
    let statuses = vec![ProducerStatus {
        package: "test-toolkit".to_owned(),
        job: "lint".to_owned(),
        result: "success".to_owned(),
        environment: "ubuntu-latest".to_owned(),
        detail: None,
        companion: Some("success".to_owned()),
        companions: BTreeMap::from([(
            "archive-path-guard".to_owned(),
            CompanionOutcome {
                outcome: "success".to_owned(),
                counts: None,
                reason: Some("a lint gate reports no test counts".to_owned()),
                duration_s: Some(31.5),
            },
        )]),
        duration_s: None,
        dependents: Vec::new(),
        build: None,
        timings: None,
    }];

    let cell = only_cell(status_cells(
        &statuses,
        &scope_of(&["test-toolkit"]),
        &[],
        &[policy("test-toolkit")],
        &expected,
    ));

    assert_eq!(cell.state, CellState::Pass, "{:?}", cell.reasons);
    assert_eq!(cell.duration_s, None);
    assert_eq!(
        cell.companions.iter().map(|c| c.suite.as_str()).collect::<Vec<_>>(),
        vec!["archive-path-guard"]
    );
}

#[test]
fn a_check_the_plan_reused_through_its_l1_receipt_expects_no_producer_status() {
    // PR #84: the pushing host's L1 satisfied both areas' macOS check cells
    // (the planner's `check_evidence`), so CI scheduled no macOS job and no
    // status was uploaded. `status_cells` read that silence as MISSING and
    // blocked the area, while the same reuse on a JUnit-backed tier passed.
    let mut cell = plan_cell_json("claudine", "macos-latest", "check", true);
    cell["target_kinds"] = serde_json::json!(["example", "bench"]);
    cell["compile_coverage_from"] = serde_json::json!("check");
    cell["evidence"] = serde_json::json!({
        "package": "claudine",
        "environment": "macos-latest",
        "gate": "check",
        "origin": "local",
        "outcome": "pass",
        "covered_by": "L1",
        "measurements": "compile-only; covered by the passing L1 on macos-latest",
        "evidence": receipt_evidence("claudine", "L1", "pass", 3, 0)["evidence"],
    });
    let plan = plan_of(vec![cell]);
    let expected = plan_expected_cells(&plan).expect("the current plan generation");

    let cells = status_cells(
        &[],
        &scope_of(&["claudine"]),
        &[],
        &[policy("claudine")],
        &expected,
    );

    assert_eq!(cells.len(), 1);
    let cell = &cells[0];
    assert_eq!(cell.state, CellState::Pass);
    assert_eq!(cell.origin, Origin::Local);
    assert!(cell.scheduled);
    assert_eq!(cell.counts, None, "an L1 test count is not a check measurement");
    assert_eq!(cell.target_kinds, vec!["example".to_owned(), "bench".to_owned()]);
    let evidence = cell.evidence.clone().expect("the L1 receipt is still named");
    assert_eq!(evidence.reference, "refs/notes/ci-local/macos-latest");
    assert_eq!(
        evidence.measurements,
        "compile-only; covered by the passing L1 on macos-latest"
    );
    assert!(
        cell.reasons
            .iter()
            .any(|reason| reason.starts_with("reused local evidence from")),
        "{:?}",
        cell.reasons
    );
}

#[test]
fn a_status_uploaded_for_a_reused_check_is_the_result_reported() {
    // Mirrors the JUnit-tier rule: work the plan reused but a job executed
    // anyway is reported from the executed result, not the receipt.
    let mut cell = plan_cell_json("claudine", "macos-latest", "check", true);
    cell["evidence"] = serde_json::json!({
        "package": "claudine",
        "environment": "macos-latest",
        "gate": "check",
        "origin": "local",
        "outcome": "pass",
        "covered_by": "L1",
        "measurements": "compile-only; covered by the passing L1 on macos-latest",
        "evidence": receipt_evidence("claudine", "L1", "pass", 3, 0)["evidence"],
    });
    let plan = plan_of(vec![cell]);
    let expected = plan_expected_cells(&plan).expect("the current plan generation");
    let statuses = vec![ProducerStatus {
        package: "claudine".to_owned(),
        job: "check".to_owned(),
        result: "failure".to_owned(),
        environment: "macos-latest".to_owned(),
        detail: Some("bench target failed to compile".to_owned()),
        companion: None,
        companions: BTreeMap::new(),
        duration_s: Some(4.0),
        dependents: Vec::new(),
        build: None,
        timings: None,
    }];

    let cell = only_cell(status_cells(
        &statuses,
        &scope_of(&["claudine"]),
        &[],
        &[policy("claudine")],
        &expected,
    ));

    assert_eq!(cell.state, CellState::Fail);
    assert_eq!(cell.origin, Origin::Ci);
    assert_eq!(cell.evidence, None);
    assert_eq!(cell.duration_s, Some(4.0));
}

// --- AC11: area scope, and a summary that applies no policy --------------

#[test]
fn the_rollup_and_verdict_commands_accept_an_area_scope() {
    assert!(
        USAGE.contains("--area"),
        "the usage text does not document `--area`, so no area can apply \
         its own baseline, gaps, and missing-cell rule"
    );
}

#[test]
fn the_grid_groups_cells_under_their_area() {
    let markdown = render_grid(&two_area_rollup());
    assert!(markdown.contains("### area `claudine`"), "{markdown}");
    assert!(markdown.contains("### area `playa`"), "{markdown}");
    assert!(
        markdown.find("### area `claudine`") < markdown.find("`playa`"),
        "areas are the top-level grouping, in a stable order: {markdown}"
    );
}

#[test]
fn the_grid_shows_a_reused_cell_with_its_origin_and_evidence() {
    let rollup = rollup_of(pr76_cells_from_the_plan(), &PR76_L1_PACKAGES);
    let markdown = render_grid(&rollup);

    assert!(markdown.contains("PASS 3/0/0 (local)"), "{markdown}");
    assert!(markdown.contains("### Reused results"), "{markdown}");
    assert!(
        markdown.contains("refs/notes/ci-local/macos-latest"),
        "a local-origin cell's evidence link is its notes ref: {markdown}"
    );
}

#[test]
fn the_grid_explains_an_accepted_gap_where_a_reader_sees_it() {
    let rollup = rollup_of(vec![accepted_gap_cell(true, "2027-01-31")], &["claudine-cli"]);
    let markdown = render_grid(&rollup);

    assert!(markdown.contains("### Accepted policy gaps"), "{markdown}");
    assert!(markdown.contains("@yankeeinlondon"), "{markdown}");
    assert!(markdown.contains("2027-01-31"), "{markdown}");
    assert!(markdown.contains("features/_unscheduled/windows-l2-ci-leg"), "{markdown}");
    assert!(
        !markdown.contains("### Cells failing the summary gate"),
        "an owned, unexpired gap is not a failing cell: {markdown}"
    );
}

#[test]
fn the_combined_summary_aggregates_area_slices_and_applies_no_policy() {
    let rollup = two_area_rollup();
    let claudine = rollup.narrowed(&["claudine".to_owned()].into_iter().collect());
    let playa = rollup.narrowed(&["playa".to_owned()].into_iter().collect());

    let markdown = render_combined_summary(&[claudine, playa]);

    assert!(markdown.contains("| claudine |"), "{markdown}");
    assert!(markdown.contains("| playa |"), "{markdown}");
    // The words a policy evaluation would have to produce. The prose above may
    // say what this view does NOT do; a decision is what it must not make.
    for policy_word in [
        "BLOCKED",
        "CLEAR —",
        "must not merge",
        "baseline-",
        "policy-gap-",
        "## CI verdict",
    ] {
        assert!(
            !markdown.contains(policy_word),
            "the combined summary applied policy ({policy_word:?}): {markdown}"
        );
    }
}

// ---------------------------------------------------------------------------
// The advisory report (spec section 6)
// ---------------------------------------------------------------------------

/// A plan carrying the shared inventory payload plus the two dependency sets.
fn reported_plan(inventory: &str, cells: &str) -> ResolvedPlan {
    let text = format!(
        r#"{{"schema_version":{PLAN_SCHEMA_VERSION},"change_inventory":{inventory},
        "source_packages":["claudine"],"reverse_dependencies":["claudine-cli"],
        "packages":[],"cells":[{cells}]}}"#
    );
    serde_json::from_str(&text).expect("the fixture plan parses")
}

/// One cell per environment, with a companion suite on the Linux L1 cell and a
/// lint cell beside it — the shape a normal scoped run produces.
fn reported_slice() -> Rollup {
    let cells = vec![
        Cell {
            area: "claudine".to_owned(),
            state: CellState::Pass,
            origin: Origin::Ci,
            counts: Some(Counts { total: 12, passed: 12, ..Counts::default() }),
            duration_s: Some(61.0),
            companions: vec![
                CompanionResult::new(
                    "test_schema.py",
                    Some(&CompanionOutcome {
                        outcome: "success".to_owned(),
                        counts: Some(Counts { total: 31, passed: 31, ..Counts::default() }),
                        duration_s: Some(2.0),
                        reason: None,
                    }),
                ),
                CompanionResult::new(
                    "test-audit typecheck",
                    Some(&CompanionOutcome {
                        outcome: "success".to_owned(),
                        counts: None,
                        duration_s: Some(9.0),
                        reason: Some("tsc --noEmit reports no test cardinality".to_owned()),
                    }),
                ),
            ],
            scheduled: true,
            ..blank_cell(cell_key("claudine", "ubuntu-latest", Tier::L1))
        },
        Cell {
            area: "claudine".to_owned(),
            state: CellState::Pass,
            origin: Origin::PriorLocal,
            counts: Some(Counts { total: 12, passed: 12, ..Counts::default() }),
            duration_s: Some(7.0),
            scheduled: true,
            ..blank_cell(cell_key("claudine", "macos-latest", Tier::L1))
        },
        Cell {
            area: "claudine".to_owned(),
            state: CellState::Pass,
            origin: Origin::Ci,
            duration_s: Some(43.0),
            scheduled: true,
            ..blank_cell(cell_key("claudine", "ubuntu-latest", Tier::parse("lint")))
        },
    ];
    rollup_of(cells, &["claudine"])
}

#[test]
fn the_report_names_every_changed_path_the_plan_recorded() {
    let markdown = render_report(
        Some(&reported_plan(change_inventory::FIXTURE_INVENTORY, "")),
        &[],
    );
    assert!(markdown.contains("**Change inventory** — 5 changed path(s)."), "{markdown}");
    for entry in change_inventory::FIXTURE_MARKDOWN_ENTRIES {
        assert!(markdown.contains(entry), "the report omits {entry:?}:\n{markdown}");
    }
    // Every path the plan recorded, spelled as the plan spells it — the same
    // set `ci-plan-tests.rs` asserts against its own renderer.
    for path in change_inventory::FIXTURE_PATHS {
        assert!(markdown.contains(path), "the report omits {path}:\n{markdown}");
    }
}

/// Validation step 4: the terminal and Markdown reports consume one payload.
/// `ci-plan-tests.rs` asserts the same constant against the same projection.
#[test]
fn the_markdown_report_projects_the_shared_inventory_payload_unchanged() {
    let plan = reported_plan(change_inventory::FIXTURE_INVENTORY, "");
    assert_eq!(
        change_inventory::FIXTURE_MARKDOWN_ENTRIES.map(str::to_owned).to_vec(),
        plan.change_inventory.markdown_entries()
    );
}

#[test]
fn the_report_names_the_direct_and_reverse_dependency_sets() {
    let markdown = render_report(
        Some(&reported_plan(change_inventory::FIXTURE_INVENTORY, "")),
        &[],
    );
    assert!(
        markdown.contains("| direct (own source changed) | `claudine` |"),
        "{markdown}"
    );
    assert!(
        markdown.contains("| reverse (reported, not selected) | `claudine-cli` |"),
        "{markdown}"
    );
}

#[test]
fn a_run_that_scheduled_no_package_says_so_rather_than_rendering_nothing() {
    let markdown = render_report(
        Some(&reported_plan(change_inventory::FIXTURE_INVENTORY, "")),
        &[],
    );
    assert!(markdown.contains(NO_PACKAGE_TESTS), "{markdown}");
}

#[test]
fn the_report_makes_no_merge_or_policy_claim() {
    let markdown = render_report(
        Some(&reported_plan(change_inventory::FIXTURE_INVENTORY, "")),
        &[reported_slice()],
    );
    assert!(markdown.contains("The merge decision belongs to `ci-gate`"), "{markdown}");
    for policy_word in [
        "BLOCKED",
        "CLEAR —",
        "must not merge",
        "may merge",
        "baseline-",
        "policy-gap-",
        "## CI verdict",
        "cicd",
    ] {
        assert!(
            !markdown.contains(policy_word),
            "the advisory report applied policy ({policy_word:?}): {markdown}"
        );
    }
}

#[test]
fn per_environment_rows_carry_counts_duration_and_the_plan_origin_vocabulary() {
    let markdown = render_report(None, &[reported_slice()]);
    assert!(markdown.contains("## Tests by environment"), "{markdown}");
    assert!(
        markdown.contains("| ubuntu-latest | 1 | 12 | 31 (+not recorded: test-audit typecheck) | 61s | ci |"),
        "{markdown}"
    );
    // The plan's own origin literals, unchanged; `prior-local` is a receipt
    // from an older head and must not be flattened into `local`.
    assert!(
        markdown.contains("| macos-latest | 1 | 12 | none declared | 7s | prior-local |"),
        "{markdown}"
    );
}

#[test]
fn a_lint_cell_is_reported_as_the_command_duration() {
    let markdown = render_report(None, &[reported_slice()]);
    assert!(markdown.contains("## Lint command duration"), "{markdown}");
    assert!(markdown.contains("The lint result on each environment"), "{markdown}");
    assert!(markdown.contains("| claudine | ubuntu-latest | ci | 43s |"), "{markdown}");
    // Lint is not a test tier: its duration must not be folded into the
    // environment's test duration.
    assert!(
        !markdown.contains("| ubuntu-latest | 2 |"),
        "the lint cell leaked into the test table: {markdown}"
    );
}

/// A lint whose Clippy alone was satisfied still executes, and says what it
/// ran. Each environment's lint of a package is a row of its own.
#[test]
fn each_environments_lint_is_its_own_row_and_a_partly_credited_one_says_so() {
    let evidence = serde_json::json!({
        "origin": "local", "outcome": "pass", "duration_s": 9,
        "measurements": "not recorded", "evidence": {"ref": "refs/notes/ci-local/macos-latest", "commit": "f".repeat(40)},
    });
    let mut reused = plan_cell_json("alpha", "macos-latest", "lint", true);
    reused["evidence"] = evidence.clone();
    let mut partial = plan_cell_json("alpha", "ubuntu-latest", "lint", false);
    partial["companions_only"] = true.into();
    partial["companions"] = serde_json::json!([{"name": "archive-paths"}]);
    partial["clippy_evidence"] = evidence;
    let expected = plan_expected_cells(&plan_of(vec![reused, partial, plan_cell_json("alpha", "windows-latest", "lint", false)]))
        .expect("the plan is well formed");
    let linux = status_json(
        r#"{"package":"alpha","job":"lint","environment":"ubuntu-latest","result":"success",
            "companions":{"archive-paths":{"outcome":"success"}}}"#,
    );
    let cells = status_cells(&[linux], &scope_of(&["alpha"]), &[], &[], &expected);
    assert_eq!(cells.len(), 3);

    let lint = |environment: &str| find_cell(&cells, "alpha", environment, Tier::parse("lint"));
    let credited = "lint satisfied by ubuntu-latest (local); only the cell's checks ran in CI";
    assert_eq!(lint("ubuntu-latest").lint_credit.as_deref(), Some(credited));
    assert_eq!((&lint("macos-latest").lint_credit, &lint("windows-latest").lint_credit), (&None, &None));
    assert_eq!((lint("ubuntu-latest").state, lint("macos-latest").state), (CellState::Pass, CellState::Pass));
    assert_eq!(lint("windows-latest").state, CellState::Missing, "no other environment's lint stands for it");

    let rollup = rollup_of(cells, &["alpha"]);
    let report = render_lint_report(std::slice::from_ref(&rollup));
    for row in [
        format!("| alpha | ubuntu-latest | {credited} |"),
        "| alpha | macos-latest | local | 9s |".to_owned(),
        "| alpha | windows-latest |".to_owned(),
    ] {
        assert_eq!(report.matches(&row).count(), 1, "{row}: {report}");
    }
    // The slice is a stored document: the credit survives it.
    let stored: Rollup = serde_json::from_str(&serde_json::to_string(&rollup).unwrap()).unwrap();
    assert_eq!(render_lint_report(&[stored]), report);
}

/// Three environments' lints of one package upload side by side, and each
/// status decides its own cell alone.
#[test]
fn lint_statuses_of_one_package_are_kept_apart_by_environment() {
    let temp = TempDir::new("lint-statuses");
    let results = [("macos-latest", "success"), ("ubuntu-latest", "failure"), ("windows-latest", "success")];
    for (environment, result) in results {
        let dir = temp.path().join(format!("status-alpha-lint-{environment}"));
        fs::create_dir_all(&dir).unwrap();
        let status = serde_json::json!({"package": "alpha", "job": "lint", "environment": environment, "result": result});
        fs::write(dir.join("status.json"), status.to_string()).unwrap();
    }
    let statuses = read_producer_statuses(temp.path()).unwrap();
    let expected = plan_expected_cells(&plan_of(results.map(|(environment, _)| plan_cell_json("alpha", environment, "lint", false)).to_vec()))
        .expect("the plan is well formed");
    for planned in [&expected[..], &[]] {
        let cells = status_cells(&statuses, &scope_of(&["alpha"]), &[], &[], planned);
        assert_eq!(cells.len(), 3);
        for (environment, result) in results {
            let state = if result == "success" { CellState::Pass } else { CellState::Fail };
            assert_eq!(find_cell(&cells, "alpha", environment, Tier::parse("lint")).state, state, "{environment}");
        }
    }
}

#[test]
fn a_status_that_names_no_environment_is_refused() {
    assert!(serde_json::from_str::<ProducerStatus>(r#"{"package":"alpha","job":"lint","result":"success"}"#).is_err());
}

#[test]
fn a_null_lint_credit_is_refused() {
    let mut cell = plan_cell_json("alpha", "ubuntu-latest", "lint", false);
    assert!(serde_json::from_value::<PlanCell>(cell.clone()).is_ok());
    cell["clippy_evidence"] = serde_json::Value::Null;
    assert!(serde_json::from_value::<PlanCell>(cell).is_err());
}

/// The genuinely absent case: the producer staged no command duration at all,
/// which is `None` and not a `0` a reader would take for an instantaneous run.
#[test]
fn an_unmeasured_lint_command_renders_not_recorded_rather_than_zero() {
    let mut slice = reported_slice();
    for cell in &mut slice.cells {
        if cell.key.tier == Tier::parse("lint") {
            cell.duration_s = None;
        }
    }
    let markdown = render_report(None, &[slice]);
    assert!(
        markdown.contains(
            "| claudine | ubuntu-latest | ci | not recorded (the producer recorded no \
             command duration) |"
        ),
        "{markdown}"
    );
    assert!(
        !markdown.contains("| claudine | ubuntu-latest | ci | 0s |"),
        "a `0s` duration reads as a measurement: {markdown}"
    );
}

/// The lint table inferred "measured" from `duration_s > 0`, so a clippy run
/// that finished in under a second was reported as never measured at all.
#[test]
fn a_sub_second_lint_command_renders_its_measurement_rather_than_not_recorded() {
    let mut slice = reported_slice();
    for cell in &mut slice.cells {
        if cell.key.tier == Tier::parse("lint") {
            cell.duration_s = Some(0.42);
        }
    }
    let markdown = render_report(None, &[slice]);
    assert!(
        markdown.contains("| claudine | ubuntu-latest | ci | 0.42s |"),
        "a measured sub-second lint command must render its measurement: {markdown}"
    );
    assert!(
        !markdown.contains("the producer recorded no command duration"),
        "a measured command must never be reported as unavailable: {markdown}"
    );
}

/// The other end of the same rule: a recorded zero is a command that finished
/// faster than the producer's resolution, and presence is independent of the
/// number.
#[test]
fn a_zero_lint_duration_is_a_measurement_not_an_absence() {
    let mut slice = reported_slice();
    for cell in &mut slice.cells {
        if cell.key.tier == Tier::parse("lint") {
            cell.duration_s = Some(0.0);
        }
    }
    let markdown = render_report(None, &[slice]);
    assert!(
        markdown.contains("| claudine | ubuntu-latest | ci | 0.00s |"),
        "a recorded `0` is a measurement, not an absent one: {markdown}"
    );
    assert!(
        !markdown.contains("the producer recorded no command duration"),
        "a recorded `0` must not be reported as unavailable: {markdown}"
    );
}

/// Presence has to survive the producer's own JSON: a status that recorded
/// `0.42` is a measurement and one that recorded nothing is an absence, and
/// neither may be inferred from the number.
#[test]
fn a_lint_producer_status_carries_presence_independently_of_the_number() {
    let status = |duration: &str| {
        status_json(&format!(
            r#"{{"package": "queue", "job": "lint", "environment": "ubuntu-latest", "result": "success"{duration}}}"#
        ))
    };
    let measured = only_cell(status_cells(
        &[status(r#", "duration_s": 0.42"#)],
        &scope_of(&["queue"]),
        &[],
        &[policy("queue")],
        &[],
    ));
    assert_eq!(measured.duration_s, Some(0.42));
    let absent = only_cell(status_cells(
        &[status("")],
        &scope_of(&["queue"]),
        &[],
        &[policy("queue")],
        &[],
    ));
    assert_eq!(absent.duration_s, None);

    let markdown = render_report(None, &[rollup_of(vec![measured], &["queue"])]);
    assert!(
        markdown.contains("| queue | ubuntu-latest | ci | 0.42s |"),
        "{markdown}"
    );
    let markdown = render_report(None, &[rollup_of(vec![absent], &["queue"])]);
    assert!(
        markdown.contains("not recorded (the producer recorded no command duration)"),
        "{markdown}"
    );
}

#[test]
fn an_environment_no_producer_reported_renders_not_recorded_rather_than_zero() {
    let cells = vec![Cell {
        area: "claudine".to_owned(),
        state: CellState::Missing,
        origin: Origin::Unproduced,
        scheduled: true,
        ..blank_cell(cell_key("claudine", "windows-latest", Tier::L1))
    }];
    let markdown = render_report(None, &[rollup_of(cells, &["claudine"])]);
    assert!(
        markdown.contains(
            "| windows-latest | 1 | not recorded (no producer recorded a test count for \
             this environment) | none declared | not recorded (no producer recorded \
             a test duration for this environment) | none |"
        ),
        "{markdown}"
    );
    assert!(
        !markdown.contains("| windows-latest | 1 | 0 |"),
        "a `0` count reads as a suite that ran and selected nothing: {markdown}"
    );
}

/// The environment table had the same defect as the lint table: it inferred
/// "this was measured" from `duration_s > 0` (falling back to the cell's
/// origin), so an environment whose tests ran in under a second was reported
/// as having no measurement at all.
#[test]
fn a_sub_second_environment_duration_is_reported_as_a_measurement() {
    let cells = vec![Cell {
        area: "claudine".to_owned(),
        state: CellState::Pass,
        origin: Origin::Ci,
        counts: Some(Counts { total: 2, passed: 2, ..Counts::default() }),
        duration_s: Some(0.4),
        scheduled: true,
        ..blank_cell(cell_key("claudine", "ubuntu-latest", Tier::L1))
    }];
    let markdown = render_report(None, &[rollup_of(cells, &["claudine"])]);
    assert!(
        markdown.contains("| ubuntu-latest | 1 | 2 | none declared | 0.40s | ci |"),
        "a measured sub-second environment must render its measurement: {markdown}"
    );
    assert!(
        !markdown.contains("no producer recorded a test duration"),
        "a measured environment must never be reported as unavailable: {markdown}"
    );
}

/// One `ubuntu-latest` environment row's cells, as `(package, tier,
/// duration_s)`. Distinct keys, so every entry survives into its own cell.
fn environment_cells(spec: &[(&str, Tier, Option<f64>)]) -> Vec<Cell> {
    spec.iter()
        .map(|(package, tier, duration_s)| Cell {
            area: "claudine".to_owned(),
            state: CellState::Pass,
            origin: Origin::Ci,
            counts: Some(Counts { total: 2, passed: 2, ..Counts::default() }),
            duration_s: *duration_s,
            scheduled: true,
            ..blank_cell(cell_key(package, "ubuntu-latest", tier.clone()))
        })
        .collect()
}

fn environment_report(spec: &[(&str, Tier, Option<f64>)]) -> String {
    render_report(None, &[rollup_of(environment_cells(spec), &["claudine"])])
}

/// AC13, review-3: an environment measured only in PART summed the durations
/// it had and printed the total as the environment's own, so an unmeasured
/// producer — a missing cell, or a legacy receipt carrying no duration —
/// vanished behind a complete-looking number. The sum stays (discarding a real
/// measurement loses what the reader came for), but it has to say what it
/// leaves out, and name the cell that did not record.
#[test]
fn a_mixed_measured_and_unmeasured_environment_reports_a_partial_duration() {
    let markdown = environment_report(&[
        ("claudine", Tier::L1, Some(61.0)),
        ("claudine", Tier::L2, None),
    ]);
    assert!(
        markdown.contains(
            "| ubuntu-latest | 2 | 4 | none declared | 61s (partial; not recorded: \
             claudine/L2) | ci |"
        ),
        "a partly measured environment must label its sum and name the unmeasured cell: \
         {markdown}"
    );
    assert!(
        !markdown.contains("| none declared | 61s |"),
        "the sum of a subset was reported as the environment's whole duration: {markdown}"
    );
}

/// The guard on the normal path: nothing is missing, so nothing is said to be.
#[test]
fn an_environment_whose_cells_all_measured_reports_one_complete_duration() {
    let markdown = environment_report(&[
        ("claudine", Tier::L1, Some(61.0)),
        ("claudine", Tier::L2, Some(7.0)),
    ]);
    assert!(
        markdown.contains("| ubuntu-latest | 2 | 4 | none declared | 68s | ci |"),
        "{markdown}"
    );
    assert!(
        !markdown.contains("partial"),
        "a fully measured environment must not be labeled partial: {markdown}"
    );
    assert!(!markdown.contains(UNRECORDED), "{markdown}");
}

/// The other end: no cell measured anything, so there is no sum to label and
/// the row stays an absence with its reason.
#[test]
fn an_environment_whose_cells_are_all_unmeasured_stays_not_recorded() {
    let markdown = environment_report(&[
        ("claudine", Tier::L1, None),
        ("claudine", Tier::L2, None),
    ]);
    assert!(
        markdown.contains(
            "| ubuntu-latest | 2 | 4 | none declared | not recorded (no producer recorded \
             a test duration for this environment) | ci |"
        ),
        "{markdown}"
    );
    assert!(
        !markdown.contains("| none declared | 0s |"),
        "an unmeasured environment must never render a number: {markdown}"
    );
}

/// An environment row is one table cell, and a whole-workspace run can leave
/// dozens of cells unmeasured. Name the first few and count the rest, as `why`
/// does for failing tests.
#[test]
fn a_partial_environment_duration_bounds_the_cells_it_names() {
    let mut spec: Vec<(&str, Tier, Option<f64>)> = vec![("claudine", Tier::L1, Some(5.0))];
    for package in ["a", "b", "c", "d", "e", "f"] {
        spec.push((package, Tier::L1, None));
    }
    let markdown = environment_report(&spec);
    assert!(
        markdown.contains("5s (partial; not recorded: a/L1, b/L1, c/L1, d/L1, e/L1 (+1 more))"),
        "{markdown}"
    );
}

// --- AC13, review-4: the same treatment for test COUNTS ------------------

/// One `ubuntu-latest` environment row's cells, as `(package, tier, total)`,
/// where `None` is a cell that carries no count measurement at all. Every cell
/// measures a duration, so the count column is the only variable.
fn counted_environment_report(spec: &[(&str, Tier, Option<u32>)]) -> String {
    let cells = spec
        .iter()
        .map(|(package, tier, total)| Cell {
            area: "claudine".to_owned(),
            state: CellState::Pass,
            origin: Origin::Ci,
            counts: total.map(|total| Counts { total, passed: total, ..Counts::default() }),
            duration_s: Some(1.0),
            scheduled: true,
            ..blank_cell(cell_key(package, "ubuntu-latest", tier.clone()))
        })
        .collect();
    render_report(None, &[rollup_of(cells, &["claudine"])])
}

/// The counts column had the defect review 3 closed for durations: it summed
/// what it had and printed the total as the environment's own, so a cell that
/// measured no cardinality vanished behind a complete-looking number.
#[test]
fn a_mixed_measured_and_unmeasured_environment_reports_a_partial_test_count() {
    let markdown = counted_environment_report(&[
        ("claudine", Tier::L1, Some(12)),
        ("claudine", Tier::L2, None),
    ]);
    assert!(
        markdown.contains(
            "| ubuntu-latest | 2 | 12 (partial; not recorded: claudine/L2) | none declared \
             | 2s | ci |"
        ),
        "a partly measured environment must label its sum and name the unmeasured cell: \
         {markdown}"
    );
    assert!(
        !markdown.contains("| ubuntu-latest | 2 | 12 |"),
        "the sum of a subset was reported as the environment's whole count: {markdown}"
    );
}

/// The guard on the normal path, and on the bound: nothing is missing, so
/// nothing is said to be.
#[test]
fn an_environment_whose_cells_all_measured_reports_one_complete_test_count() {
    let markdown = counted_environment_report(&[
        ("claudine", Tier::L1, Some(12)),
        ("claudine", Tier::L2, Some(3)),
    ]);
    assert!(
        markdown.contains("| ubuntu-latest | 2 | 15 | none declared | 2s | ci |"),
        "{markdown}"
    );
    assert!(
        !markdown.contains("no producer recorded a test count"),
        "a fully measured environment must never be reported as unavailable: {markdown}"
    );
}

/// A version-1 receipt carries no counts by contract, so the cell it satisfies
/// has no cardinality to report — and a `0` there would read as a suite that
/// ran and found nothing.
#[test]
fn a_version_one_receipt_cell_reports_no_test_count() {
    let mut cell = plan_cell_json("claudine", "macos-latest", "L1", true);
    cell["evidence"] = serde_json::json!({
        "origin": "local",
        "evidence": "refs/notes/ci-local/macos-latest",
    });
    let plan = plan_of(vec![cell]);
    let expected = plan_expected_cells(&plan).expect("the current plan generation");
    let cell = only_cell(classify_simple(&expected, &[]));
    assert_eq!(cell.counts, None, "a v1 receipt carries no counts to report");

    let markdown = render_report(None, &[rollup_of(vec![cell], &["claudine"])]);
    assert!(
        markdown.contains(
            "| macos-latest | 1 | not recorded (no producer recorded a test count for \
             this environment) |"
        ),
        "{markdown}"
    );
    assert!(
        !markdown.contains("| macos-latest | 1 | 0 |"),
        "a reused v1 cell must never report a measured zero: {markdown}"
    );
}

/// The anti-regression that keeps the fix honest. An invocation that ran and
/// selected zero tests DID measure its cardinality, and `0` is the answer; only
/// an absent measurement may render as `not recorded`.
#[test]
fn an_executed_suite_that_selected_zero_tests_still_reports_zero() {
    let cells = classify_simple(
        &[expectation("tabby", "ubuntu-latest", Tier::L1)],
        &[record("tabby", "ubuntu-latest", Tier::L1)],
    );
    assert_eq!(cells[0].state, CellState::NothingToRun);
    assert_eq!(
        cells[0].counts,
        Some(Counts::default()),
        "the invocation succeeded and reported zero tests, which is a measurement"
    );

    let markdown = render_report(None, &[rollup_of(cells, &["tabby"])]);
    assert!(
        markdown.contains("| ubuntu-latest | 1 | 0 | none declared |"),
        "a measured zero must stay a number: {markdown}"
    );
    assert!(
        !markdown.contains("no producer recorded a test count"),
        "a measured zero must never be reported as unavailable: {markdown}"
    );
}

/// The per-area aggregate repeated the environment table's unconditional sum.
#[test]
fn an_area_with_no_measured_counts_reports_not_recorded_rather_than_zero() {
    let cells = vec![Cell {
        area: "claudine".to_owned(),
        state: CellState::Missing,
        origin: Origin::Unproduced,
        scheduled: true,
        ..blank_cell(cell_key("claudine", "windows-latest", Tier::L1))
    }];
    let markdown = render_combined_summary(&[rollup_of(cells, &["claudine"])]);
    assert!(
        markdown.contains(
            "| claudine | 1 | 0 | 0 | 1 | 0 | 0 | not recorded (no producer recorded a \
             test count for this area) |"
        ),
        "{markdown}"
    );
}

/// An area spans environments, so an unmeasured cell names its whole key: a
/// bare `claudine/L1` would not say which leg failed to record.
#[test]
fn a_mixed_measured_and_unmeasured_area_reports_a_partial_test_count() {
    let cells = vec![
        Cell {
            area: "claudine".to_owned(),
            state: CellState::Pass,
            origin: Origin::Ci,
            counts: Some(Counts { total: 12, passed: 12, ..Counts::default() }),
            scheduled: true,
            ..blank_cell(cell_key("claudine", "ubuntu-latest", Tier::L1))
        },
        Cell {
            area: "claudine".to_owned(),
            state: CellState::Missing,
            origin: Origin::Unproduced,
            scheduled: true,
            ..blank_cell(cell_key("claudine", "windows-latest", Tier::L1))
        },
    ];
    let markdown = render_combined_summary(&[rollup_of(cells, &["claudine"])]);
    assert!(
        markdown.contains(
            "| claudine | 2 | 1 | 0 | 1 | 0 | 0 | 12 (partial; not recorded: \
             claudine/windows-latest/L1) |"
        ),
        "{markdown}"
    );
}

/// A compile gate has no cardinality to report and never will, so it is
/// excluded from the area's count rather than named as an absence.
#[test]
fn an_areas_lint_and_check_cells_do_not_make_its_test_count_partial() {
    let cells = vec![
        Cell {
            area: "claudine".to_owned(),
            state: CellState::Pass,
            origin: Origin::Ci,
            counts: Some(Counts { total: 12, passed: 12, ..Counts::default() }),
            scheduled: true,
            ..blank_cell(cell_key("claudine", "ubuntu-latest", Tier::L1))
        },
        Cell {
            area: "claudine".to_owned(),
            state: CellState::Pass,
            origin: Origin::Ci,
            duration_s: Some(43.0),
            scheduled: true,
            ..blank_cell(cell_key("claudine", "ubuntu-latest", Tier::parse("lint")))
        },
    ];
    let markdown = render_combined_summary(&[rollup_of(cells, &["claudine"])]);
    assert!(
        markdown.contains("| claudine | 2 | 2 | 0 | 0 | 0 | 0 | 12 |"),
        "a lint cell is not an unmeasured test cell: {markdown}"
    );
}

#[test]
fn a_companion_with_no_recorded_counts_is_never_reported_as_zero() {
    let cells = vec![Cell {
        area: "root".to_owned(),
        state: CellState::Pass,
        origin: Origin::Ci,
        counts: Some(Counts { total: 5, passed: 5, ..Counts::default() }),
        duration_s: Some(3.0),
        companions: vec![CompanionResult::new("test-audit typecheck", None)],
        scheduled: true,
        ..blank_cell(cell_key("repo-deps", "ubuntu-latest", Tier::L1))
    }];
    let markdown = render_report(None, &[rollup_of(cells, &["repo-deps"])]);
    assert!(
        markdown.contains("not recorded (test-audit typecheck)"),
        "an unmeasurable companion must name itself: {markdown}"
    );
    assert!(
        !markdown.contains("| ubuntu-latest | 1 | 5 | 0 |"),
        "a `0` companion count reads as a suite that found nothing: {markdown}"
    );
}

/// `--plan` alone is the documentation-only shape; `--results` alone is a
/// rollup fold with no plan artifact. Neither may be required of the other.
#[test]
fn either_input_alone_produces_a_report() {
    assert!(!render_report(Some(&reported_plan(change_inventory::FIXTURE_INVENTORY, "")), &[])
        .is_empty());
    assert!(!render_report(None, &[reported_slice()]).is_empty());
}

// --- The versioned result-schema migration -------------------------------

/// Each superseded generation keeps its own diagnostic: a message that names
/// the wrong migration sends the reader after a difference that is not there.
#[test]
fn a_result_document_from_the_previous_generation_is_refused() {
    let dir = std::env::temp_dir().join(format!("ci-rollup-r2-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();

    let v3 = dir.join("v3-results.json");
    fs::write(
        &v3,
        r#"{"schema_version":3,"scope":[],"scope_degraded":false,"records":[],"cells":[]}"#,
    )
    .unwrap();
    let message = format!(
        "{:#}",
        load_rollup(&v3).expect_err("the previous generation must be refused")
    );
    assert!(
        message.contains("optional measurement"),
        "the error must name the version-4 migration: {message}"
    );

    let v2 = dir.join("v2-results.json");
    fs::write(
        &v2,
        r#"{"schema_version":2,"scope":[],"scope_degraded":false,"records":[],"cells":[]}"#,
    )
    .unwrap();
    let message = format!(
        "{:#}",
        load_rollup(&v2).expect_err("the version-2 generation must be refused")
    );
    assert!(
        message.contains("area, origin, and evidence"),
        "the error must name the version-3 migration: {message}"
    );
    assert!(
        !message.contains("optional measurement"),
        "a version-2 document must not be told the version-4 migration: {message}"
    );

    fs::remove_dir_all(&dir).ok();
}

/// The version has to be decided before the cells are, because each generation
/// redefined the cell: this fixture's cell is one no reader of the current
/// contract can deserialize, so a reader that parsed first would answer with a
/// serde type error instead of the migration.
#[test]
fn a_superseded_result_document_is_refused_by_version_before_its_cells_are_read() {
    let text =
        r#"{"schema_version":3,"scope":[],"scope_degraded":false,"records":[],"cells":[{"counts":"three"}]}"#;
    let parse_error = format!(
        "{}",
        serde_json::from_str::<Rollup>(text).expect_err("the fixture's cell must be unreadable")
    );
    assert!(
        parse_error.contains("invalid type"),
        "the fixture proves nothing unless deserializing it fails on the cell: {parse_error}"
    );

    let dir = std::env::temp_dir().join(format!("ci-rollup-order-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let path = dir.join("v3-unreadable-cells.json");
    fs::write(&path, text).unwrap();

    let message = format!(
        "{:#}",
        load_rollup(&path).expect_err("the superseded generation must be refused")
    );
    assert!(
        message.contains("schema_version 3") && message.contains("optional measurement"),
        "the version must be refused by its migration: {message}"
    );
    assert!(
        !message.contains("invalid type"),
        "the cells were interpreted before the version was: {message}"
    );
    fs::remove_dir_all(&dir).ok();
}

/// `Rollup::schema_version` has no serde default, and the probe must not give
/// it one: a document that never declared a generation is unversioned, not
/// generation zero.
#[test]
fn a_result_document_without_a_schema_version_is_refused_by_name() {
    let dir = std::env::temp_dir().join(format!("ci-rollup-unversioned-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let path = dir.join("unversioned-results.json");
    fs::write(
        &path,
        r#"{"scope":[],"scope_degraded":false,"records":[],"cells":[]}"#,
    )
    .unwrap();

    let message = format!(
        "{:#}",
        load_rollup(&path).expect_err("an unversioned document must be refused")
    );
    assert!(
        message.contains("no readable `schema_version`") && message.contains("missing field"),
        "the error must report the field as missing rather than as generation zero: {message}"
    );
    fs::remove_dir_all(&dir).ok();
}

#[test]
fn the_result_and_baseline_schemas_version_independently() {
    // The baseline is hand-edited policy and versions its own semantic changes.
    assert_eq!(RESULT_SCHEMA_VERSION, 5);
    assert_eq!(BASELINE_SCHEMA_VERSION, 3);
    let Some(root) = checkout_root() else {
        eprintln!("the checkout is not present; skipping the shipped-baseline fixture");
        return;
    };
    let baseline = load_baseline(&root.join(".github/ci/ci-baseline.toml"))
        .expect("the shipped baseline loads");
    assert!(baseline.skip.is_empty());
}

#[test]
fn a_plan_from_another_generation_is_refused_rather_than_partly_read() {
    let document = serde_json::json!({
        "schema_version": 99,
        "packages": [],
        "cells": [],
    });
    let plan: ResolvedPlan = serde_json::from_str(&document.to_string()).unwrap();
    let err = plan_expected_cells(&plan).expect_err("a future plan must be refused");
    assert!(format!("{err:#}").contains("schema_version 99"), "{err:#}");
}

// --- The shipped artifacts -----------------------------------------------

/// Every field this tool reads out of the resolved plan, against the frozen
/// cross-language contract the planner is validated with.
///
/// A passive corpus test over the shipped artifact: renaming a plan field
/// breaks the rollup silently otherwise, because serde ignores what it does not
/// recognize.
#[test]
fn plan_fields_match_the_frozen_contract() {
    let Some(root) = checkout_root() else {
        eprintln!("the checkout is not present; skipping the shipped-contract fixture");
        return;
    };
    let text = fs::read_to_string(root.join(".github/ci/schemas/contract.json"))
        .expect("the frozen contract is shipped");
    let contract: serde_json::Value =
        serde_json::from_str(&text).expect("the frozen contract parses");
    let plan = &contract["resolved_plan"];

    assert_eq!(
        plan["schema_version"].as_u64(),
        Some(u64::from(PLAN_SCHEMA_VERSION)),
        "this tool reads a plan generation the contract no longer describes"
    );
    assert_eq!(plan["reporting_schema_version"].as_u64(), Some(u64::from(REPORTING_PLAN_SCHEMA_VERSION)));
    assert_eq!(
        plan["readable_schema_versions"],
        json!(READABLE_PLAN_SCHEMA_VERSIONS),
        "this tool reads exactly the generations the contract calls readable"
    );
    for field in ["packages", "cells"] {
        assert!(
            plan["document"].get(field).is_some(),
            "the plan document contract has no `{field}`"
        );
    }
    for field in [
        "package", "area", "environment", "gate", "execution", "origin", "state",
        "target_kinds", "compile_coverage_from", "evidence", "failure_reason", "blocking_evidence",
        "gap", "test_filter", "filter_kind", "selectors",
    ] {
        assert!(
            plan["cell"].get(field).is_some(),
            "the plan cell contract has no `{field}`"
        );
    }
    for field in ["package", "area"] {
        assert!(plan["package"].get(field).is_some(), "the plan package contract has no `{field}`");
    }
    assert_eq!(plan["selector_matches"], json!(["exact", "family", "binary"]));
    for field in ["binary_id", "match", "test"] {
        assert!(plan["selector"].get(field).is_some(), "the selector contract has no `{field}`");
    }
    assert_eq!(plan["reduction_states"], json!(["filtered", "omitted"]));
    for field in ["package", "environment", "gate", "state", "reasons"] {
        assert!(plan["reduction"].get(field).is_some(), "the reduction contract has no `{field}`");
    }
    assert_eq!(
        plan["document"]["coverage_anchors"].as_bool(),
        Some(false),
        "`coverage_anchors` is optional in the plan contract"
    );
    for field in [
        "environment", "mode", "reason", "anchor", "policy_delta", "inherited_cells",
        "reopened_cells",
    ] {
        assert!(
            plan["coverage_anchor"].get(field).is_some(),
            "the coverage anchor contract has no `{field}`"
        );
    }

    let origins: BTreeSet<&str> = contract["vocabulary"]["origins"]
        .as_array()
        .expect("origins is a list")
        .iter()
        .map(|value| value.as_str().unwrap())
        .collect();
    assert_eq!(
        origins,
        ["ci", "local", "prior-local", "none"].into_iter().collect(),
        "the origin vocabulary drifted from `Origin`"
    );
    assert_eq!(
        contract["vocabulary"]["accepted_gap_state"].as_str(),
        Some(CellState::AcceptedGap.label()),
        "the accepted-gap state name drifted from `CellState`"
    );
}

/// `.github/ci/schemas/README.md` as one line, with blockquote markers and
/// line wrapping removed, so a claim spanning three wrapped lines of a
/// blockquote reads as the single sentence it is.
fn schema_readme_prose(root: &Path) -> String {
    let text = fs::read_to_string(root.join(".github/ci/schemas/README.md"))
        .expect("the schema README is shipped");
    text.lines()
        .map(|line| line.trim_start().trim_start_matches('>'))
        .collect::<Vec<_>>()
        .join(" ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// The number stated immediately after `literal`, searched for from `from`,
/// with the offset just past it.
///
/// `None` when the literal is absent: a reworded claim must fail the caller
/// rather than match nothing and leave it asserting over an empty set.
fn version_stated_after(prose: &str, literal: &str, from: usize) -> Option<(u32, usize)> {
    let start = from + prose[from..].find(literal)? + literal.len();
    let digits: String = prose[start..]
        .chars()
        .take_while(char::is_ascii_digit)
        .collect();
    let end = start + digits.len();
    digits.parse().ok().map(|version| (version, end))
}

/// The schema README's version inventory, against the constants it describes.
///
/// Prose notices nothing when a counter moves underneath it: the README named
/// baseline generation 2 for as long as this tool read 3. The plan, receipt,
/// and scope-receipt numbers it also states belong to `scripts/ci/schema.py`
/// and are asserted there, by `scripts/ci/test_schema.py`.
#[test]
fn the_schema_readme_states_this_tools_versions() {
    let Some(root) = checkout_root() else {
        eprintln!("the checkout is not present; skipping the schema-README fixture");
        return;
    };
    let prose = schema_readme_prose(&root);

    let (result, cursor) = version_stated_after(
        &prose,
        "`scripts/ci-rollup.rs` and is at `schema_version: ",
        0,
    )
    .expect("the schema README must still state the result document's version");
    assert_eq!(
        result, RESULT_SCHEMA_VERSION,
        "the schema README states result schema_version {result}, \
         but `RESULT_SCHEMA_VERSION` is {RESULT_SCHEMA_VERSION}"
    );

    let (stated_baseline, _) = version_stated_after(&prose, ", and the baseline's ", cursor)
        .expect("the schema README must still state the baseline's version");
    assert_eq!(
        stated_baseline, BASELINE_SCHEMA_VERSION,
        "the schema README states baseline version {stated_baseline}, \
         but `BASELINE_SCHEMA_VERSION` is {BASELINE_SCHEMA_VERSION}"
    );

    let shipped = load_baseline(&root.join(".github/ci/ci-baseline.toml"))
        .expect("the shipped baseline loads");
    assert_eq!(
        stated_baseline, shipped.schema_version,
        "the schema README states baseline version {stated_baseline}, \
         but the shipped `.github/ci/ci-baseline.toml` carries {}",
        shipped.schema_version
    );
}

/// The two current L2 gaps must name the work that closes them, and that work
/// must exist. Spec section 6 requires the closure link in the visible
/// description; a link to a deleted feature is worse than none.
#[test]
fn the_shipped_capability_table_names_what_closes_its_l2_gaps() {
    let Some(root) = checkout_root() else {
        eprintln!("the checkout is not present; skipping the shipped-capability fixture");
        return;
    };
    let text = fs::read_to_string(root.join(".github/ci/environments.json"))
        .expect("environments.json is readable");
    let doc: EnvironmentsDoc = serde_json::from_str(&text).expect("environments.json parses");

    for environment in ["windows-latest", "wsl2-ubuntu"] {
        let gap = doc
            .environments
            .iter()
            .find(|candidate| candidate.name == environment)
            .expect("the environment is declared")
            .gap_for("tmux")
            .expect("the L2 backend gap is governed");
        assert!(
            !gap.closes.is_empty(),
            "{environment}'s tmux gap names no closing work"
        );
        let feature = Path::new(&gap.closes);
        let name = feature.file_name().expect("the closing feature has a name");
        assert!(
            root.join("features").join(name).is_dir()
                || root.join("features/_completed").join(name).is_dir(),
            "{environment}'s tmux gap points at {}, which does not exist",
            gap.closes
        );
    }
}

/// Removes the variables Cargo sets for the crate under test (`CARGO`,
/// `CARGO_MANIFEST_DIR`, `CARGO_PKG_*`, …) from a child that runs Cargo.
///
/// The planner runs `cargo metadata`, which should see what a shell would.
/// `ring`'s build script reruns when `CARGO_MANIFEST_DIR` changes, so a
/// planner build with them set would recompile its TLS stack, and again on
/// the next build from a shell; the `build-ci-planner` setup script removes
/// the same variables before it builds.
fn without_crate_variables(command: &mut std::process::Command) -> &mut std::process::Command {
    for (name, _) in std::env::vars_os() {
        let Some(text) = name.to_str() else { continue };
        let set_by_cargo = text == "CARGO"
            || text == "OUT_DIR"
            || ["CARGO_MANIFEST_", "CARGO_PKG_", "CARGO_BIN_", "CARGO_CRATE_", "CARGO_PRIMARY_PACKAGE", "CARGO_TARGET_TMPDIR", "CARGO_RUSTC_CURRENT_DIR"]
                .iter()
                .any(|prefix| text.starts_with(prefix));
        if set_by_cargo {
            command.env_remove(&name);
        }
    }
    command
}

/// The Bash `scripts/ci/ci-planner.sh` runs under, when this host has one.
///
/// On Windows that is Git for Windows' `bin\bash.exe` above the `git` on
/// `PATH`, never `System32\bash.exe`: that one is WSL's, and would run the
/// launcher under Linux.
fn launcher_bash() -> Option<PathBuf> {
    if !cfg!(windows) {
        return Some(PathBuf::from("bash"));
    }
    let git = env::split_paths(&env::var_os("PATH")?)
        .map(|directory| directory.join("git.exe"))
        .find(|candidate| candidate.is_file())?;
    git.ancestors()
        .skip(1)
        .flat_map(|top| [top.join("bin").join("bash.exe"), top.join("usr").join("bin").join("bash.exe")])
        .find(|bash| bash.is_file())
}

/// End to end over the real planner: `ci-planner`, run through the launcher
/// every local caller uses, writes a plan and this tool reads it, through the
/// normal invocation path.
///
/// The unit fixtures build plan JSON by hand, which cannot catch the planner
/// emitting a shape the reader rejects. The launcher runs the planner
/// `BISCUIT_CI_PLANNER` names, which the `build-ci-planner` Nextest setup
/// script builds from this checkout before any test starts; without it the
/// launcher would compile the planner inside this test's budget, so the test
/// refuses instead. Skipped on a Windows host without Git for Windows rather
/// than failing.
#[test]
fn the_real_planners_plan_rolls_up() {
    let Some(bash) = launcher_bash() else {
        eprintln!("no Bash is available to run the planner's launcher; skipping the end-to-end plan fixture");
        return;
    };
    let Some(root) = checkout_root() else {
        eprintln!("the checkout is not present; skipping the end-to-end plan fixture");
        return;
    };
    assert!(
        env::var_os("BISCUIT_CI_PLANNER").is_some_and(|path| !path.is_empty()),
        "BISCUIT_CI_PLANNER is unset: run this test through `cargo nextest`, whose \
         `build-ci-planner` setup script (.config/nextest.toml) builds the planner and \
         sets it, or set it to a built ci-planner yourself"
    );
    let output = without_crate_variables(&mut std::process::Command::new(bash))
        .current_dir(&root)
        .args([
            "scripts/ci/ci-planner.sh",
            "calc",
            "select",
            "--resolved-plan",
            "--",
            "claudine/lib/src/lib.rs",
        ])
        .output()
        .expect("the planner's launcher must be runnable");
    assert!(
        output.status.success(),
        "the planner failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let plan: ResolvedPlan = serde_json::from_slice(&output.stdout)
        .expect("the planner's own output parses as a resolved plan");
    let expected = plan_expected_cells(&plan).expect("the planner writes the current generation");
    assert!(
        !expected.is_empty(),
        "a source change in claudine must schedule cells"
    );
    // `tools` is the archive-path guard's lint-only owner, selected by the
    // Rust file this change touches rather than by anything under `tools/`.
    // It owns no test tier here, so it drops out of the classification below.
    assert!(
        expected
            .iter()
            .all(|cell| cell.area == "claudine" || cell.area == "tools"),
        "every cell of this plan belongs to the claudine area or to the guard's owner"
    );

    let cells = classify_simple(
        &expected
            .iter()
            .filter(|cell| is_test_tier(&cell.key.tier))
            .cloned()
            .collect::<Vec<_>>(),
        &[],
    );
    assert!(
        cells.iter().all(|cell| cell.area == "claudine"),
        "the area must survive into the result document"
    );
    assert!(
        cells.iter().any(|cell| cell.state == CellState::Missing),
        "nothing ran, so every scheduled test cell is missing: {cells:#?}"
    );
}

// --- The command surface, end to end -------------------------------------

/// `rollup --plan … --area … --out`, then `verdict --results … --area`, then
/// `summarize`, through the same argument parsing the CLI uses.
///
/// The unit fixtures above call the classifier directly. This one goes through
/// the files: a result document is written, read back, judged, and folded into
/// a summary, so a field that serializes but does not deserialize — or an
/// `--area` that narrows one command and not the other — cannot pass.
#[test]
fn the_command_surface_writes_reads_and_judges_one_areas_slice() {
    let temp = TempDir::new("cli");
    let artifacts = temp.path().join("ci-artifacts");
    let artifact = artifacts.join("junit-claudine-L1-ubuntu-latest");
    fs::create_dir_all(artifact.join("L1")).unwrap();
    fs::write(
        artifact.join("L1").join("claudine.xml"),
        junit("claudine", &passing_case("claudine::a")),
    )
    .unwrap();
    fs::write(
        artifact.join("manifest.jsonl"),
        serde_json::json!({
            "tier": "L1",
            "package": "claudine",
            "xml": "L1/claudine.xml",
            "exit_code": 0,
            "environment": "ubuntu-latest",
            "duration_s": 7,
            "report_present": true,
        })
        .to_string()
            + "\n",
    )
    .unwrap();

    // The executed cell certified itself, as every producer now must.
    let completion = artifacts.join("completion-claudine-L1-ubuntu-latest");
    fs::create_dir_all(&completion).unwrap();
    fs::write(
        completion.join("completion.json"),
        completion_record(json!({})).to_string(),
    )
    .unwrap();

    // Two areas: claudine executed on Linux and reused macOS; playa executed.
    let plan = temp.path().join("resolved-plan.json");
    let cells = vec![
        plan_cell_json("claudine", "ubuntu-latest", "L1", false),
        plan_cell_json("claudine", "macos-latest", "L1", true),
        plan_cell_json("playa", "ubuntu-latest", "L1", false),
    ];
    fs::write(
        &plan,
        serde_json::json!({
            "schema_version": PLAN_SCHEMA_VERSION,
            "head": FIXTURE_HEAD,
            "packages": [{"package": "claudine"}, {"package": "playa"}],
            "cells": cells,
            "change_inventory": serde_json::from_str::<serde_json::Value>(
                change_inventory::FIXTURE_INVENTORY
            )
            .unwrap(),
            "source_packages": ["claudine"],
            "reverse_dependencies": ["claudine-cli"],
        })
        .to_string(),
    )
    .unwrap();

    let environments = temp.path().join("environments.json");
    fs::write(
        &environments,
        serde_json::json!({"schema_version": ENVIRONMENTS_SCHEMA_VERSION, "environments": []}).to_string(),
    )
    .unwrap();

    let results = temp.path().join("claudine-results.json");
    let summary = temp.path().join("summary.md");
    let args = Args::parse(
        [
            "--artifacts",
            artifacts.to_str().unwrap(),
            "--plan",
            plan.to_str().unwrap(),
            "--environments",
            environments.to_str().unwrap(),
            "--area",
            "claudine",
            "--out",
            results.to_str().unwrap(),
            "--summary",
            summary.to_str().unwrap(),
        ]
        .into_iter()
        .map(str::to_owned),
    )
    .unwrap();

    assert_eq!(cmd_rollup(&args).unwrap(), 0, "nothing in this slice blocks");

    let document: Rollup =
        serde_json::from_str(&fs::read_to_string(&results).unwrap()).expect("the slice reloads");
    assert_eq!(document.schema_version, RESULT_SCHEMA_VERSION);
    assert_eq!(document.area_scope, vec!["claudine".to_owned()]);
    assert_eq!(document.scope, vec!["claudine".to_owned()]);
    assert_eq!(
        document
            .cells
            .iter()
            .map(|cell| format!("{} {} {}", cell.key, cell.state, cell.origin))
            .collect::<Vec<_>>(),
        vec![
            "claudine/macos-latest/L1 PASS local".to_owned(),
            "claudine/ubuntu-latest/L1 PASS ci".to_owned(),
        ],
        "playa belongs to another area's slice"
    );
    assert_eq!(document.accepted_evidence.len(), 1);
    assert_eq!(
        document.cells[1].duration_s, Some(7.0),
        "the executed cell reports the duration its manifest recorded"
    );

    // Read/write/read: rolling the same run up twice produces identical bytes.
    let again = temp.path().join("claudine-results-2.json");
    let repeat = Args::parse(
        [
            "--artifacts",
            artifacts.to_str().unwrap(),
            "--plan",
            plan.to_str().unwrap(),
            "--environments",
            environments.to_str().unwrap(),
            "--area",
            "claudine",
            "--out",
            again.to_str().unwrap(),
            "--summary",
            summary.to_str().unwrap(),
        ]
        .into_iter()
        .map(str::to_owned),
    )
    .unwrap();
    assert_eq!(cmd_rollup(&repeat).unwrap(), 0);
    assert_eq!(
        fs::read_to_string(&results).unwrap(),
        fs::read_to_string(&again).unwrap(),
    );

    let baseline = temp.path().join("ci-baseline.toml");
    fs::write(&baseline, "schema_version = 3\n").unwrap();
    let verdict_args = Args::parse(
        [
            "--results",
            results.to_str().unwrap(),
            "--baseline",
            baseline.to_str().unwrap(),
            "--area",
            "claudine",
            "--summary",
            summary.to_str().unwrap(),
        ]
        .into_iter()
        .map(str::to_owned),
    )
    .unwrap();
    assert_eq!(cmd_verdict(&verdict_args).unwrap(), 0, "the slice is clear");

    // The advisory report's own invocation: the plan beside the slices, which
    // is what `ci-reporting` runs.
    let summarize_args = Args::parse(
        [
            "--plan",
            plan.to_str().unwrap(),
            "--results",
            results.to_str().unwrap(),
            "--summary",
            summary.to_str().unwrap(),
        ]
        .into_iter()
        .map(str::to_owned),
    )
    .unwrap();
    assert_eq!(cmd_summarize(&summarize_args).unwrap(), 0);

    let rendered = fs::read_to_string(&summary).unwrap();
    assert!(rendered.contains("### area `claudine`"), "{rendered}");
    assert!(rendered.contains("## CI results by area"), "{rendered}");
    assert!(
        rendered.contains("refs/notes/ci-local/macos-latest"),
        "the reused cell's evidence must reach the step summary: {rendered}"
    );
    for entry in change_inventory::FIXTURE_MARKDOWN_ENTRIES {
        assert!(rendered.contains(entry), "the report omits {entry:?}:\n{rendered}");
    }
    assert!(
        rendered.contains("| direct (own source changed) | `claudine` |"),
        "{rendered}"
    );
    assert!(
        rendered.contains("| reverse (reported, not selected) | `claudine-cli` |"),
        "{rendered}"
    );
    assert!(rendered.contains("## Tests by environment"), "{rendered}");
    // The plan's own origin vocabulary, unchanged, and never `cicd`.
    assert!(rendered.contains("| local |"), "{rendered}");
    assert!(rendered.contains("| ci |"), "{rendered}");
    assert!(!rendered.contains("cicd"), "{rendered}");
    assert!(
        rendered.contains("The merge decision belongs to `ci-gate`"),
        "{rendered}"
    );
}

/// `--plan` with no slice at all: the documentation-only shape `ci-reporting`
/// runs when the scope selected nothing. It must render the inventory and say
/// that no package test was required, not print an empty document.
#[test]
fn the_summarize_command_reports_a_run_that_scheduled_no_package() {
    let temp = TempDir::new("docs-only");
    let plan = temp.path().join("resolved-plan.json");
    fs::write(
        &plan,
        serde_json::json!({
            "schema_version": PLAN_SCHEMA_VERSION,
            "packages": [],
            "cells": [],
            "change_inventory": serde_json::from_str::<serde_json::Value>(
                change_inventory::FIXTURE_INVENTORY
            )
            .unwrap(),
            "source_packages": [],
            "reverse_dependencies": [],
        })
        .to_string(),
    )
    .unwrap();

    let summary = temp.path().join("summary.md");
    let args = Args::parse(
        ["--plan", plan.to_str().unwrap(), "--summary", summary.to_str().unwrap()]
            .into_iter()
            .map(str::to_owned),
    )
    .unwrap();
    assert_eq!(cmd_summarize(&args).unwrap(), 0);

    let rendered = fs::read_to_string(&summary).unwrap();
    for entry in change_inventory::FIXTURE_MARKDOWN_ENTRIES {
        assert!(rendered.contains(entry), "{rendered}");
    }
    assert!(rendered.contains(NO_PACKAGE_TESTS), "{rendered}");
    assert!(
        rendered.contains("| direct (own source changed) | none |"),
        "{rendered}"
    );
}

#[test]
fn a_scheduled_run_whose_slices_never_arrived_says_so_rather_than_reading_as_docs_only() {
    let plan = reported_plan(
        change_inventory::FIXTURE_INVENTORY,
        r#"{"package":"claudine","area":"claudine","environment":"ubuntu-latest",
        "gate":"L1","execution":"execute","origin":"ci","state":"pending"}"#,
    );
    let markdown = render_report(Some(&plan), &[]);
    assert!(markdown.contains("The plan scheduled 1 cell(s)"), "{markdown}");
    assert!(
        !markdown.contains(NO_PACKAGE_TESTS),
        "a vanished area must not read as a change that required no test: {markdown}"
    );
}

/// Neither input is optional in both directions: with no plan AND no slice
/// there is nothing to report, and an empty report would read as a run that
/// measured nothing rather than one that was asked the wrong question.
#[test]
fn the_summarize_command_refuses_to_run_with_neither_a_plan_nor_a_slice() {
    let args = Args::parse(["--summary", "/dev/null"].into_iter().map(str::to_owned)).unwrap();
    let error = format!("{:#}", cmd_summarize(&args).expect_err("must refuse"));
    assert!(error.contains("--results"), "{error}");
    assert!(error.contains("--plan"), "{error}");
}

/// R10 under the plan: a `gates = false` package owns no plan cells, so its
/// governed NOT SCHEDULED entries can only come from the policy document. They
/// must not vanish when the rollup reads the plan.
#[test]
fn a_non_gating_packages_governed_cells_survive_the_plan_path() {
    let temp = TempDir::new("nongating");
    let artifacts = temp.path().join("ci-artifacts");
    fs::create_dir_all(&artifacts).unwrap();

    let plan = temp.path().join("resolved-plan.json");
    fs::write(
        &plan,
        serde_json::json!({
            "schema_version": PLAN_SCHEMA_VERSION,
            "packages": [{"package": "claudine"}, {"package": "tabby"}],
            "cells": [plan_cell_json("claudine", "ubuntu-latest", "L1", false)],
        })
        .to_string(),
    )
    .unwrap();

    let mut excluded = policy("tabby");
    excluded.gates = false;
    excluded.exclusion = Some(exclusion());
    let policy_doc = temp.path().join("scope.json");
    fs::write(
        &policy_doc,
        serde_json::json!({
            "policy": [{
                "package": "tabby",
                "area": "tabby",
                "gates": false,
                "tiers": ["L1"],
                "l2_backends": [],
                "companion_suites": [],
                "exclusion": {
                    "exclusion_class": "promotion-pending",
                    "owner": "@yankeeinlondon",
                    "reason": "blocked on the canonical recipe set",
                },
            }],
        })
        .to_string(),
    )
    .unwrap();

    let environments = temp.path().join("environments.json");
    fs::write(
        &environments,
        serde_json::json!({
            "schema_version": ENVIRONMENTS_SCHEMA_VERSION,
            "environments": [{"name": "ubuntu-latest", "capabilities": {}}],
        })
        .to_string(),
    )
    .unwrap();

    let results = temp.path().join("results.json");
    let args = Args::parse(
        [
            "--artifacts",
            artifacts.to_str().unwrap(),
            "--plan",
            plan.to_str().unwrap(),
            "--policy",
            policy_doc.to_str().unwrap(),
            "--environments",
            environments.to_str().unwrap(),
            "--out",
            results.to_str().unwrap(),
            "--summary",
            temp.path().join("summary.md").to_str().unwrap(),
        ]
        .into_iter()
        .map(str::to_owned),
    )
    .unwrap();
    assert_eq!(cmd_rollup(&args).unwrap(), EXIT_BLOCKED, "claudine produced nothing");

    let document: Rollup =
        serde_json::from_str(&fs::read_to_string(&results).unwrap()).expect("the document reloads");
    let tabby = document
        .cells
        .iter()
        .find(|cell| cell.key.package == "tabby")
        .expect("a non-gating package stays visible");
    assert_eq!(tabby.state, CellState::NotScheduled);
    assert_eq!(tabby.area, "tabby");
    assert!(
        tabby.reasons.iter().any(|reason| reason.contains("promotion-pending")),
        "its governance must travel with it: {:#?}",
        tabby.reasons
    );
}

#[test]
fn the_rollup_refuses_to_run_with_neither_a_plan_nor_a_policy() {
    let temp = TempDir::new("noinput");
    let args = Args::parse(
        ["--artifacts", temp.path().to_str().unwrap()]
            .into_iter()
            .map(str::to_owned),
    )
    .unwrap();
    let err = cmd_rollup(&args).expect_err("an expectation source is required");
    assert!(format!("{err:#}").contains("`--plan` or `--policy` is required"));
}

#[test]
fn a_failing_slice_makes_its_own_verdict_block() {
    // The other half of `the_command_surface…`: an area whose cell failed must
    // exit 2 from its own verdict, not from a global one.
    let temp = TempDir::new("cli-fail");
    let results = temp.path().join("results.json");
    let rollup = rollup_of(
        vec![Cell {
            area: "claudine".to_owned(),
            state: CellState::Fail,
            origin: Origin::Local,
            failed_tests: vec!["claudine::boom".to_owned()],
            scheduled: true,
            ..blank_cell(cell_key("claudine", "macos-latest", Tier::L1))
        }],
        &["claudine"],
    );
    fs::write(&results, serde_json::to_string(&rollup).unwrap()).unwrap();
    let baseline = temp.path().join("ci-baseline.toml");
    fs::write(&baseline, "schema_version = 3\n").unwrap();

    let args = Args::parse(
        [
            "--results",
            results.to_str().unwrap(),
            "--baseline",
            baseline.to_str().unwrap(),
            "--area",
            "claudine",
            "--summary",
            temp.path().join("summary.md").to_str().unwrap(),
        ]
        .into_iter()
        .map(str::to_owned),
    )
    .unwrap();
    assert_eq!(cmd_verdict(&args).unwrap(), EXIT_BLOCKED);
}

#[test]
fn an_area_that_selects_no_cell_is_a_tool_error_not_a_vacuous_pass() {
    let rollup = two_area_rollup();
    let err = narrow(rollup, &["messenger".to_owned()])
        .expect_err("a narrowing that selects nothing must not produce a verdict");
    let message = format!("{err:#}");
    assert!(message.contains("selects no cell"), "{message}");
    assert!(
        message.contains("claudine, playa"),
        "the error must name what the document does cover: {message}"
    );
}

#[test]
fn no_area_flag_leaves_the_document_whole() {
    let rollup = narrow(two_area_rollup(), &[]).expect("no narrowing requested");
    assert_eq!(rollup.cells.len(), 2);
    assert!(rollup.area_scope.is_empty());
}

// ---------------------------------------------------------------------------
// Review 6, finding 1: a failed gate command on a healthy producer job
// ---------------------------------------------------------------------------

/// The producer status records a gate failure independently of the job's
/// visible conclusion. Read it from disk exactly as the rollup does so the
/// shipped JSON shape is what is judged.
fn normalized_failure_status(root: &Path, package: &str, job: &str, environment: &str) {
    let dir = root.join(format!("status-{package}-{job}-{environment}"));
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("status.json"),
        format!(
            r#"{{"package":"{package}","job":"{job}","environment":"{environment}","result":"failure"}}"#
        ),
    )
    .unwrap();
}

/// A status-only gate (`check`) whose command failed is a FAIL cell and always
/// blocks. The producer job independently reaches `ci-gate` red; the rollup
/// keeps the package/environment/tier diagnosis authoritative.
#[test]
fn a_failed_check_command_is_always_blocking() {
    let temp = TempDir::new("normalized-check");
    normalized_failure_status(temp.path(), "sniff", "check", "windows-latest");
    let statuses = read_producer_statuses(temp.path()).unwrap();
    assert_eq!(statuses.len(), 1);

    let cells = status_cells(&statuses, &scope_of(&["sniff"]), &[], &[policy("sniff")], &[]);
    assert_eq!(cells.len(), 1);
    assert_eq!(cells[0].state, CellState::Fail);

    let rollup = rollup_of(cells, &["sniff"]);
    let findings = verdict(&rollup, &Baseline::default(), None);
    assert!(blocks_with_rule(&findings, "cell-failed"));

}

/// Open Question 1, Option B: a check producer that also compiled the changed
/// package's unchanged dependents says so in its status, and the cell renders
/// it — in its reasons and in the step summary's "Compiled dependents" table —
/// while the dependents themselves hold no cell.
#[test]
fn a_check_cell_reports_the_dependents_it_also_compiled() {
    let temp = TempDir::new("dependents-pass");
    write_status(
        temp.path(),
        "darkmatter",
        "check",
        "ubuntu-latest",
        r#"{"package":"darkmatter","job":"check","environment":"ubuntu-latest","result":"success","dependents":["darkmatter-cli","dmls"]}"#,
    );
    let statuses = read_producer_statuses(temp.path()).unwrap();
    assert_eq!(statuses[0].dependents, vec!["darkmatter-cli", "dmls"]);

    let cells = status_cells(
        &statuses,
        &scope_of(&["darkmatter"]),
        &[],
        &[policy("darkmatter")],
        &[],
    );
    let cell = only_cell(cells);
    assert_eq!(cell.state, CellState::Pass);
    assert_eq!(cell.key.package, "darkmatter");
    assert_eq!(cell.area, "darkmatter");
    assert_eq!(cell.dependents, vec!["darkmatter-cli", "dmls"]);
    assert!(
        cell.reasons
            .iter()
            .any(|reason| reason == "also compiled 2 dependent(s): darkmatter-cli, dmls"),
        "the cell must say what else it compiled: {:?}",
        cell.reasons
    );

    let rollup = rollup_of(vec![cell], &["darkmatter"]);
    let summary = render_grid(&rollup);
    assert!(summary.contains("### Compiled dependents"), "{summary}");
    assert!(
        summary.contains("| `darkmatter/ubuntu-latest/check` | PASS | 2 dependent(s): darkmatter-cli, dmls |"),
        "{summary}"
    );
    assert!(!any_block(&verdict(&rollup, &Baseline::default(), None)));
}

/// The dependents half failing is the CHANGED package's failure: a FAIL cell
/// keyed on the changed package, attributed to its area, that blocks — with
/// the producer's detail naming the half that broke and the names of what was
/// compiled. No consumer cell exists to blame.
#[test]
fn a_failed_dependents_half_is_a_fail_cell_on_the_changed_packages_area() {
    let temp = TempDir::new("dependents-fail");
    write_status(
        temp.path(),
        "darkmatter",
        "check",
        "ubuntu-latest",
        r#"{"package":"darkmatter","job":"check","environment":"ubuntu-latest","result":"failure","dependents":["dmls"],"detail":"an unchanged dependent failed to compile against this package's public API (the package's own targets compiled)"}"#,
    );
    let statuses = read_producer_statuses(temp.path()).unwrap();

    let cells = status_cells(
        &statuses,
        &scope_of(&["darkmatter"]),
        &[],
        &[policy("darkmatter")],
        &[],
    );
    assert!(
        cells.iter().all(|cell| cell.key.package == "darkmatter"),
        "no consumer may receive a cell: {cells:#?}"
    );
    let cell = only_cell(cells);
    assert_eq!(cell.state, CellState::Fail);
    assert_eq!(cell.area, "darkmatter");
    assert_eq!(cell.dependents, vec!["dmls"]);
    assert!(
        cell.reasons.iter().any(|reason| reason.contains("unchanged dependent failed to compile"))
            && cell.reasons.iter().any(|reason| reason == "also compiled 1 dependent(s): dmls"),
        "the failure must name the half that broke and what was compiled: {:?}",
        cell.reasons
    );

    let rollup = rollup_of(vec![cell], &["darkmatter"]);
    let findings = verdict(&rollup, &Baseline::default(), None);
    assert!(blocks_with_rule(&findings, "cell-failed"));
    let finding = findings
        .iter()
        .find(|finding| finding.rule == "cell-failed")
        .unwrap();
    assert_eq!(finding.subject, "darkmatter/ubuntu-latest/check");
    assert!(finding.detail.contains("dmls"), "{}", finding.detail);
    let summary = render_grid(&rollup);
    assert!(
        summary.contains("| `darkmatter/ubuntu-latest/check` | FAIL | 1 dependent(s): dmls |"),
        "{summary}"
    );
}

fn write_status(root: &Path, package: &str, job: &str, environment: &str, json: &str) {
    let dir = root.join(format!("status-{package}-{job}-{environment}"));
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("status.json"), json).unwrap();
}

/// The L1 shape of the same rule: the suite ran, the JUnit names the failing
/// test, and the producer status confirms the failure.
#[test]
fn a_failed_l1_command_is_always_blocking() {
    let temp = TempDir::new("normalized-l1");
    normalized_failure_status(temp.path(), "messenger", "L1", "windows-latest");
    let statuses = read_producer_statuses(temp.path()).unwrap();

    let mut record = passing_record("messenger", "windows-latest", Tier::L1);
    record.counts.failed = 1;
    record.counts.total += 1;
    record.failed_tests = vec!["messenger::desktop::notification".into()];
    let cell = only_cell(classify(&ClassifyInputs {
        expected: &[expectation("messenger", "windows-latest", Tier::L1)],
        records: &[record],
        statuses: &statuses,
        builds: &BTreeMap::new(),
        expected_tests: &BTreeMap::new(),
    }));
    assert_eq!(cell.state, CellState::Fail);

    let rollup = rollup_of(vec![cell], &["messenger"]);
    assert!(blocks_with_rule(&verdict(&rollup, &Baseline::default(), None), "cell-failed"));
}

/// A green JUnit under a folded `failure` status (the backend-proof bracket or
/// a fixture failed after every test passed) is still a FAIL cell: the status
/// can only worsen a reading, and nothing in it can be misread as a pass.
#[test]
fn a_folded_failure_status_downgrades_a_green_report_without_a_detail() {
    let temp = TempDir::new("normalized-green-junit");
    normalized_failure_status(temp.path(), "sniff-detection-cli", "L1", "ubuntu-latest");
    let statuses = read_producer_statuses(temp.path()).unwrap();

    let cell = only_cell(classify(&ClassifyInputs {
        expected: &[expectation("sniff-detection-cli", "ubuntu-latest", Tier::L1)],
        records: &[passing_record("sniff-detection-cli", "ubuntu-latest", Tier::L1)],
        statuses: &statuses,
        builds: &BTreeMap::new(),
        expected_tests: &BTreeMap::new(),
    }));
    assert_eq!(cell.state, CellState::Fail);
    assert!(
        cell.reasons.iter().any(|r| r.contains("producer status reports `failure`")),
        "the downgrade must say the status, not the job, reported it: {:?}",
        cell.reasons
    );
}

/// A gate command that failed to build (exit 101, no report) is MISSING under
/// a `failure` status, and a cell with neither report nor status is MISSING too.
#[test]
fn a_failed_producer_with_no_report_is_missing() {
    let temp = TempDir::new("normalized-missing");
    normalized_failure_status(temp.path(), "queue", "L1", "windows-latest");
    let statuses = read_producer_statuses(temp.path()).unwrap();

    let mut built_nothing = record("queue", "windows-latest", Tier::L1);
    built_nothing.report_present = false;
    built_nothing.exit_code = 101;
    let cell = only_cell(classify(&ClassifyInputs {
        expected: &[expectation("queue", "windows-latest", Tier::L1)],
        records: &[built_nothing],
        statuses: &statuses,
        builds: &BTreeMap::new(),
        expected_tests: &BTreeMap::new(),
    }));
    assert_eq!(cell.state, CellState::Missing);
    let findings = verdict(&rollup_of(vec![cell], &["queue"]), &Baseline::default(), None);
    assert!(blocks_with_rule(&findings, "cell-missing"), "{findings:#?}");

    // Neither a status nor a report: the producer never got as far as the
    // status step (or its upload failed), and the job itself is red for it.
    let cell = only_cell(classify(&ClassifyInputs {
        expected: &[expectation("queue", "macos-latest", Tier::L1)],
        records: &[],
        statuses: &[],
        builds: &BTreeMap::new(),
        expected_tests: &BTreeMap::new(),
    }));
    assert_eq!(cell.state, CellState::Missing);
    let findings = verdict(&rollup_of(vec![cell], &["queue"]), &Baseline::default(), None);
    assert!(blocks_with_rule(&findings, "cell-missing"), "{findings:#?}");
}

// ---------------------------------------------------------------------------
// Build-record attribution (fixes/2026-09-12-single-os-compile Task 4.2)
// ---------------------------------------------------------------------------
//
// A build record is plumbing, never a result cell: nothing below keys, creates,
// or baselines a cell on one. What it does is let a cell that could not run say
// WHICH named build stopped it, instead of rendering the same blank MISSING a
// never-scheduled leg gets.

/// An executing cell that consumes `key`.
fn consuming(package: &str, environment: &str, tier: Tier, key: &str) -> ExpectedCell {
    let mut cell = expectation(package, environment, tier);
    cell.build = Some(key.to_owned());
    cell
}

/// One build-status document, as `ci.yml`'s owner leg uploads it.
fn build_status(key: &str, package: &str, result: &str, stage: &str) -> BuildStatus {
    BuildStatus {
        key: key.to_owned(),
        package: package.to_owned(),
        producer: "ubuntu-latest".to_owned(),
        result: result.to_owned(),
        stage: stage.to_owned(),
        digest: None,
        detail: None,
        stage_seconds: None,
        timings: None,
    }
}

fn classify_with_builds(
    expected: &[ExpectedCell],
    records: &[RunRecord],
    builds: &[BuildStatus],
) -> Vec<Cell> {
    let by_key: BTreeMap<String, BuildStatus> = builds
        .iter()
        .map(|status| (status.key.clone(), status.clone()))
        .collect();
    classify(&ClassifyInputs {
        expected,
        records,
        statuses: &[],
        builds: &by_key,
        expected_tests: &BTreeMap::new(),
    })
}

#[test]
fn a_cell_whose_build_failed_is_missing_and_names_the_build() {
    let cell = only_cell(classify_with_builds(
        &[consuming("sniff-detection-cli", "ubuntu-latest", Tier::L1, "abc0123456789def")],
        &[],
        &[build_status("abc0123456789def", "sniff-detection-cli", "failure", "compile")],
    ));
    assert_eq!(cell.state, CellState::Missing);
    assert!(
        cell.reasons
            .iter()
            .any(|reason| reason.starts_with("not run: producer failed")
                && reason.contains("build abc0123456789def")
                && reason.contains("ubuntu-latest")
                && reason.contains("compile")),
        "the cell must name the build, its producer, and where it stopped: {:?}",
        cell.reasons
    );
    // MISSING blocks, and the skip baseline judges skipped test identities
    // only — so a failed build can never be excused into a merge.
    let findings = verdict(
        &rollup_of(vec![cell], &["sniff-detection-cli"]),
        &Baseline::default(),
        None,
    );
    assert!(blocks_with_rule(&findings, "cell-missing"), "{findings:#?}");
}

#[test]
fn a_cancelled_or_unuploaded_build_blocks_its_cells_just_as_a_failed_one_does() {
    for (result, stage) in [("cancelled", "produce"), ("failure", "upload")] {
        let cell = only_cell(classify_with_builds(
            &[consuming("queue", "ubuntu-latest", Tier::L1, "0000111122223333")],
            &[],
            &[build_status("0000111122223333", "queue", result, stage)],
        ));
        assert_eq!(
            cell.state,
            CellState::Missing,
            "a `{result}` build at the {stage} stage leaves no archive to run"
        );
        assert!(
            cell.reasons
                .iter()
                .any(|reason| reason.starts_with("not run: producer failed")
                    && reason.contains(stage)),
            "the stage must reach the reader: {:?}",
            cell.reasons
        );
    }
}

#[test]
fn a_successful_build_leaves_its_consumers_exactly_as_they_were() {
    let cells = classify_with_builds(
        &[
            consuming("sniff-detection-cli", "ubuntu-latest", Tier::L1, "abc0123456789def"),
            consuming("sniff-detection-cli", "wsl2-ubuntu", Tier::L1, "abc0123456789def"),
        ],
        &[
            passing_record("sniff-detection-cli", "ubuntu-latest", Tier::L1),
            passing_record("sniff-detection-cli", "wsl2-ubuntu", Tier::L1),
        ],
        &[build_status("abc0123456789def", "sniff-detection-cli", "success", "produce")],
    );
    assert_eq!(cells.len(), 2, "one build, two result cells");
    for cell in &cells {
        assert_eq!(cell.state, CellState::Pass);
        assert!(
            !cell.reasons.iter().any(|reason| reason.contains("producer failed")),
            "a delivered build adds nothing to its consumers: {:?}",
            cell.reasons
        );
    }
}

#[test]
fn a_failed_build_leaves_an_unrelated_cell_untouched() {
    let cells = classify_with_builds(
        &[
            consuming("sniff-detection-cli", "ubuntu-latest", Tier::L1, "abc0123456789def"),
            consuming("queue", "ubuntu-latest", Tier::L1, "4444555566667777"),
        ],
        &[passing_record("queue", "ubuntu-latest", Tier::L1)],
        &[
            build_status("abc0123456789def", "sniff-detection-cli", "failure", "compile"),
            build_status("4444555566667777", "queue", "success", "produce"),
        ],
    );
    let blocked = cells.iter().find(|cell| cell.key.package == "sniff-detection-cli").unwrap();
    let healthy = cells.iter().find(|cell| cell.key.package == "queue").unwrap();
    assert_eq!(blocked.state, CellState::Missing);
    assert_eq!(healthy.state, CellState::Pass);
}

#[test]
fn a_real_test_result_outranks_the_build_diagnostic() {
    // The archive was delivered late, or its upload failed after the consumer
    // already had it: whatever the plumbing says, the cell ran tests and the
    // tests are the result. The note is still recorded.
    let mut failing = record("darkmatter", "ubuntu-latest", Tier::L1);
    failing.counts = Counts { total: 2, passed: 1, failed: 1, ..Counts::default() };
    failing.failed_tests = vec!["darkmatter::render".to_owned()];
    let cell = only_cell(classify_with_builds(
        &[consuming("darkmatter", "ubuntu-latest", Tier::L1, "8888999900001111")],
        &[failing],
        &[build_status("8888999900001111", "darkmatter", "failure", "upload")],
    ));
    assert_eq!(cell.state, CellState::Fail);
    assert!(
        cell.reasons
            .iter()
            .any(|reason| reason.starts_with("producer failed; build 8888999900001111")),
        "the plumbing diagnostic is still reported, without claiming the cell did not run: {:?}",
        cell.reasons
    );
}

#[test]
fn a_cell_whose_build_published_no_status_is_not_inferred_to_be_blocked() {
    // An absent status does not prove the record failed to compile or that its
    // archive is missing, so it never overrides the cell's own evidence.
    let cell = only_cell(classify_with_builds(
        &[consuming("messenger", "macos-latest", Tier::L1, "aaaabbbbccccdddd")],
        &[passing_record("messenger", "macos-latest", Tier::L1)],
        &[],
    ));
    assert_eq!(cell.state, CellState::Pass);
    assert!(!cell.reasons.iter().any(|reason| reason.contains("producer failed")));
}

#[test]
fn a_reused_cell_consumes_no_build_and_cannot_be_blocked_by_one() {
    // The overlay prunes a reused cell's build reference, so `plan_expected_cells`
    // never carries one — proven here through the plan reader rather than by
    // constructing the expectation by hand.
    let plan: ResolvedPlan = serde_json::from_value(json!({
        "schema_version": PLAN_SCHEMA_VERSION,
        "packages": [{"package": "sniff-detection-cli"}],
        "cells": [
            {
                "package": "sniff-detection-cli", "area": "sniff", "environment": "ubuntu-latest",
                "gate": "L1", "execution": "reuse", "origin": "local", "state": "reused",
                "build": "abc0123456789def",
                "evidence": {"outcome": "pass", "ref": "refs/notes/ci-local/ubuntu-latest"},
            },
            {
                "package": "sniff-detection-cli", "area": "sniff", "environment": "wsl2-ubuntu",
                "gate": "L1", "execution": "execute", "origin": "ci", "state": "pending",
                "build": "abc0123456789def",
            },
        ],
    }))
    .expect("the plan fixture parses");
    let expected = plan_expected_cells(&plan).expect("the plan is readable");
    let reused = expected
        .iter()
        .find(|cell| cell.key.environment == "ubuntu-latest")
        .unwrap();
    let executing = expected
        .iter()
        .find(|cell| cell.key.environment == "wsl2-ubuntu")
        .unwrap();
    assert_eq!(reused.build, None, "a reused cell demands no compile");
    assert_eq!(executing.build.as_deref(), Some("abc0123456789def"));

    let cells = classify_with_builds(
        &expected,
        &[],
        &[build_status("abc0123456789def", "sniff-detection-cli", "failure", "compile")],
    );
    let reused_cell = cells
        .iter()
        .find(|cell| cell.key.environment == "ubuntu-latest")
        .unwrap();
    assert_eq!(
        reused_cell.state,
        CellState::Pass,
        "a receipt-satisfied cell is not blocked by a build nothing asked it to run"
    );
    assert!(
        cells
            .iter()
            .find(|cell| cell.key.environment == "wsl2-ubuntu")
            .is_some_and(|cell| cell.state == CellState::Missing)
    );
}

#[test]
fn a_rerun_that_publishes_both_attempts_keeps_the_failure() {
    let temp = TempDir::new("build-status-rerun");
    for (dir, result) in [("attempt-1", "failure"), ("attempt-2", "success")] {
        let directory = temp
            .path()
            .join(format!("build-status-sniff-detection-cli-ubuntu-latest-abc0123456789def-{dir}"));
        fs::create_dir_all(&directory).unwrap();
        fs::write(
            directory.join("build-status.json"),
            serde_json::to_string(&json!({
                "schema_version": 1,
                "key": "abc0123456789def",
                "package": "sniff-detection-cli",
                "producer": "ubuntu-latest",
                "artifact": "build-sniff-detection-cli-ubuntu-latest-abc0123456789def",
                "result": result,
                "stage": "produce",
                "consumers": [],
            }))
            .unwrap(),
        )
        .unwrap();
    }
    let statuses = read_build_statuses(temp.path()).unwrap();
    assert_eq!(statuses.len(), 1);
    assert_eq!(
        statuses["abc0123456789def"].result, "failure",
        "an owner leg that failed on either attempt did not deliver the archive \
         this attempt's consumers were told to download"
    );
}

#[test]
fn a_consumer_reports_the_planned_key_and_realized_digest_it_ran() {
    let statuses = vec![ProducerStatus {
        package: "sniff-detection-cli".to_owned(),
        job: "L1".to_owned(),
        result: "success".to_owned(),
        environment: "ubuntu-latest".to_owned(),
        detail: None,
        companion: None,
        companions: BTreeMap::new(),
        duration_s: None,
        dependents: Vec::new(),
        build: Some(ExecutedBuild {
            key: "abc0123456789def".to_owned(),
            producer: "ubuntu-latest".to_owned(),
            digest: "fedcba9876543210".to_owned(),
        }),
        timings: None,
    }];
    let cell = only_cell(classify(&ClassifyInputs {
        expected: &[consuming("sniff-detection-cli", "ubuntu-latest", Tier::L1, "abc0123456789def")],
        records: &[passing_record("sniff-detection-cli", "ubuntu-latest", Tier::L1)],
        statuses: &statuses,
        builds: &BTreeMap::new(),
        expected_tests: &BTreeMap::new(),
    }));
    assert_eq!(cell.state, CellState::Pass);
    assert!(
        cell.reasons.iter().any(|reason| reason
            == "ran build abc0123456789def produced on ubuntu-latest (realized fedcba9876543210)"),
        "a consumer must report the one key and digest it executed: {:?}",
        cell.reasons
    );
}

/// A consumer that refused its inputs — a corrupt transfer, a missing sidecar,
/// a wrong ABI — reports the refusal, not a test result. Nothing compiled a
/// replacement, so there is no report to read and the cell is MISSING with the
/// verifier's own account attached.
#[test]
fn a_consumer_that_refused_its_build_reports_the_refusal() {
    let statuses = vec![ProducerStatus {
        package: "sniff-detection-cli".to_owned(),
        job: "L1".to_owned(),
        result: "failure".to_owned(),
        environment: "wsl2-ubuntu".to_owned(),
        detail: Some(
            "build abc0123456789def produced on ubuntu-latest was refused by the \
             guest's verification (failure); no test was started and nothing was \
             compiled to replace it"
                .to_owned(),
        ),
        companion: None,
        companions: BTreeMap::new(),
        duration_s: None,
        dependents: Vec::new(),
        build: None,
        timings: None,
    }];
    let cell = only_cell(classify(&ClassifyInputs {
        expected: &[consuming("sniff-detection-cli", "wsl2-ubuntu", Tier::L1, "abc0123456789def")],
        records: &[],
        statuses: &statuses,
        // The owner delivered: the refusal is the consumer's, and the cell must
        // still name the build rather than read as an unexplained absence.
        builds: &BTreeMap::from([(
            "abc0123456789def".to_owned(),
            build_status("abc0123456789def", "sniff-detection-cli", "success", "produce"),
        )]),
        expected_tests: &BTreeMap::new(),
    }));
    assert_eq!(cell.state, CellState::Missing);
    assert!(
        cell.reasons
            .iter()
            .any(|reason| reason.contains("refused") && reason.contains("abc0123456789def")),
        "the refusal and the build it refused must both reach the reader: {:?}",
        cell.reasons
    );
    assert!(
        cell.reasons
            .iter()
            .any(|reason| reason.contains("nothing was compiled to replace it")),
        "a refusal must never be repaired by compiling: {:?}",
        cell.reasons
    );
    let findings = verdict(
        &rollup_of(vec![cell], &["sniff-detection-cli"]),
        &Baseline::default(),
        None,
    );
    assert!(blocks_with_rule(&findings, "cell-missing"), "{findings:#?}");
}

// ---------------------------------------------------------------------------
// Reporting surfaces: provenance and per-stage timings
// ---------------------------------------------------------------------------
//
// The reporting contract asks for two things a reader cannot get from the grid:
// which build each executing cell ran, and what each stage of reaching it cost.
// Neither may become an identity — the cells below stay keyed on
// `{package, environment, tier}` and no build produces a gate outcome.

/// A consumer status carrying both the build it ran and what its stages cost.
fn measured_consumer(environment: &str, timings: ConsumerTimings) -> ProducerStatus {
    ProducerStatus {
        package: "sniff-detection-cli".to_owned(),
        job: "L1".to_owned(),
        result: "success".to_owned(),
        environment: environment.to_owned(),
        detail: None,
        companion: None,
        companions: BTreeMap::new(),
        duration_s: None,
        dependents: Vec::new(),
        build: Some(ExecutedBuild {
            key: "abc0123456789def".to_owned(),
            producer: "ubuntu-latest".to_owned(),
            digest: "fedcba9876543210".to_owned(),
        }),
        timings: Some(timings),
    }
}

fn measured_cell(environment: &str, timings: ConsumerTimings) -> Cell {
    only_cell(classify(&ClassifyInputs {
        expected: &[consuming("sniff-detection-cli", environment, Tier::L1, "abc0123456789def")],
        records: &[passing_record("sniff-detection-cli", environment, Tier::L1)],
        statuses: &[measured_consumer(environment, timings)],
        builds: &BTreeMap::new(),
        expected_tests: &BTreeMap::new(),
    }))
}

#[test]
fn an_executing_cell_displays_its_key_digest_producer_and_every_stage_apart() {
    let cell = measured_cell(
        "ubuntu-latest",
        ConsumerTimings {
            download_seconds: Some(7),
            verify_seconds: Some(3),
            extract_ms: Some(800),
            execute_seconds: Some(41),
        },
    );
    assert_eq!(
        cell.build,
        Some(CellBuild {
            key: "abc0123456789def".to_owned(),
            producer: "ubuntu-latest".to_owned(),
            digest: "fedcba9876543210".to_owned(),
            timings: Some(ConsumerTimings {
                download_seconds: Some(7),
                verify_seconds: Some(3),
                extract_ms: Some(800),
                execute_seconds: Some(41),
            }),
        })
    );

    let summary = render_grid(&rollup_of(vec![cell], &["sniff-detection-cli"]));
    assert!(summary.contains("### Build provenance"), "{summary}");
    assert!(
        summary.contains(
            "| `sniff-detection-cli/ubuntu-latest/L1` | `abc0123456789def` | `fedcba9876543210` | \
             ubuntu-latest | 7s | 3s | 0.8s | 41s |"
        ),
        "every stage is its own column, and none of them is test time: {summary}"
    );
}

#[test]
fn a_stage_nothing_measured_renders_absent_rather_than_zero() {
    // A guest that died before its measurements crossed back has no timings.
    // Reporting `0s` would claim its transfer was instant.
    let cell = measured_cell(
        "wsl2-ubuntu",
        ConsumerTimings {
            download_seconds: Some(0),
            verify_seconds: Some(0),
            extract_ms: Some(0),
            execute_seconds: Some(0),
        },
    );
    let mut blank = cell.clone();
    blank.build = blank.build.map(|build| CellBuild {
        timings: None,
        ..build
    });
    let summary = render_grid(&rollup_of(vec![blank], &["sniff-detection-cli"]));
    assert!(
        summary.contains("| — | — | — | — |"),
        "an unmeasured stage is blank: {summary}"
    );

    let measured = render_grid(&rollup_of(vec![cell], &["sniff-detection-cli"]));
    assert!(
        measured.contains("| 0s | 0s | 0.0s | 0s |"),
        "a stage that finished inside one tick measured zero: {measured}"
    );
}

/// The whole-second clock measures a fast stage as `0`, so a stage missing
/// from an otherwise measured consumer must stay distinguishable from it: the
/// status step omits the stage, and the rollup renders it blank beside the
/// measured zero.
#[test]
fn one_unmeasured_stage_renders_absent_beside_a_measured_zero() {
    let status: ConsumerTimings =
        serde_json::from_str(r#"{"download_seconds": 0, "extract_ms": 0}"#).unwrap();
    assert_eq!(
        status,
        ConsumerTimings {
            download_seconds: Some(0),
            verify_seconds: None,
            extract_ms: Some(0),
            execute_seconds: None,
        }
    );
    let summary =
        render_grid(&rollup_of(vec![measured_cell("wsl2-ubuntu", status)], &["sniff-detection-cli"]));
    assert!(
        summary.contains("| 0s | — | 0.0s | — |"),
        "a measured zero and an unmeasured stage must render differently: {summary}"
    );
}

/// One Linux archive, two environments, one digest. The provenance table is
/// where a reader confirms that the L1 cell and the WSL2 cell ran the same
/// program while publishing separate results.
#[test]
fn two_environments_consuming_one_build_each_report_the_same_key_and_digest() {
    let linux = measured_cell(
        "ubuntu-latest",
        ConsumerTimings {
            download_seconds: Some(4),
            verify_seconds: Some(2),
            extract_ms: Some(500),
            execute_seconds: Some(30),
        },
    );
    let guest = measured_cell(
        "wsl2-ubuntu",
        ConsumerTimings {
            download_seconds: Some(11),
            verify_seconds: Some(9),
            extract_ms: Some(4200),
            execute_seconds: Some(95),
        },
    );
    let summary = render_grid(&rollup_of(vec![linux, guest], &["sniff-detection-cli"]));
    assert_eq!(
        summary.matches("`abc0123456789def` | `fedcba9876543210`").count(),
        2,
        "both cells ran one build: {summary}"
    );
    assert!(summary.contains("| `sniff-detection-cli/ubuntu-latest/L1` |"), "{summary}");
    assert!(summary.contains("| `sniff-detection-cli/wsl2-ubuntu/L1` |"), "{summary}");
    // Separate result cells, unchanged: the shared build is reporting only.
    assert!(summary.contains("### L1"), "{summary}");
}

#[test]
fn an_owner_legs_queue_compile_and_upload_are_reported_apart() {
    let mut rollup = rollup_of(
        vec![measured_cell("ubuntu-latest", ConsumerTimings::default())],
        &["sniff-detection-cli"],
    );
    rollup.builds = build_reports(&BTreeMap::from([(
        "abc0123456789def".to_owned(),
        BuildStatus {
            stage_seconds: Some(ProducerStageSeconds {
                queue_seconds: Some(18),
                upload_seconds: Some(26),
            }),
            timings: Some(ProducerTimings {
                setup_ms: 120,
                compile_archive_ms: 184_000,
                sidecars_ms: 900,
                inventory_ms: 300,
                checksum_ms: 450,
                total_ms: 185_770,
            }),
            digest: Some("fedcba9876543210".to_owned()),
            ..build_status("abc0123456789def", "sniff-detection-cli", "success", "produce")
        },
    )]));

    let summary = render_grid(&rollup);
    assert!(summary.contains("### Build records"), "{summary}");
    assert!(
        summary.contains(
            "| `abc0123456789def` | `sniff-detection-cli` | ubuntu-latest | success (produce) | 18s | \
             184.0s | 26s |"
        ),
        "queue, compile+archive, and upload are each their own column: {summary}"
    );
}

/// `publish.cjs` omits `queue_seconds` when it has no plan time to measure
/// from, while a fast upload is a measured `0`: the two must render apart.
#[test]
fn an_owner_stage_it_could_not_measure_is_blank_beside_a_measured_zero() {
    let mut rollup = rollup_of(
        vec![measured_cell("ubuntu-latest", ConsumerTimings::default())],
        &["sniff-detection-cli"],
    );
    let stage_seconds: ProducerStageSeconds =
        serde_json::from_str(r#"{"upload_seconds": 0}"#).unwrap();
    rollup.builds = build_reports(&BTreeMap::from([(
        "abc0123456789def".to_owned(),
        BuildStatus {
            stage_seconds: Some(stage_seconds),
            ..build_status("abc0123456789def", "sniff-detection-cli", "success", "produce")
        },
    )]));

    let summary = render_grid(&rollup);
    assert!(
        summary.contains(
            "| `abc0123456789def` | `sniff-detection-cli` | ubuntu-latest | success (produce) | — | — | 0s |"
        ),
        "an unmeasured queue is blank and a measured zero upload is `0s`: {summary}"
    );
}

#[test]
fn an_unreported_owner_stage_is_blank_and_a_build_is_never_a_result_cell() {
    let cell = measured_cell("ubuntu-latest", ConsumerTimings::default());
    let mut rollup = rollup_of(vec![cell], &["sniff-detection-cli"]);
    rollup.builds = build_reports(&BTreeMap::from([(
        "abc0123456789def".to_owned(),
        build_status("abc0123456789def", "sniff-detection-cli", "failure", "compile"),
    )]));

    let summary = render_grid(&rollup);
    assert!(
        summary.contains("| `abc0123456789def` | `sniff-detection-cli` | ubuntu-latest | failure (compile) | — | — | — |"),
        "{summary}"
    );
    // A failed owner in the reporting table creates no cell and no finding of
    // its own: the cell it blocks is the one that reports it, and this rollup
    // has none such.
    assert_eq!(rollup.cells.len(), 1);
    assert!(rollup.cells.iter().all(|cell| cell.build.is_some()));
    assert!(!any_block(&verdict(&rollup, &Baseline::default(), None)));
}

#[test]
fn an_area_slice_carries_only_its_own_build_records() {
    let mut rollup = two_area_rollup();
    rollup.builds = build_reports(&BTreeMap::from([
        (
            "1111111111111111".to_owned(),
            build_status("1111111111111111", "claudine", "success", "produce"),
        ),
        (
            "2222222222222222".to_owned(),
            build_status("2222222222222222", "sniff", "success", "produce"),
        ),
    ]));
    let areas: BTreeSet<String> = ["claudine".to_owned()].into_iter().collect();
    let narrowed = rollup.narrowed(&areas);
    assert_eq!(
        narrowed
            .builds
            .iter()
            .map(|build| build.package.as_str())
            .collect::<Vec<_>>(),
        vec!["claudine"],
        "an area's slice explains its own plumbing and nobody else's"
    );
}

/// The whole reporting path, through real artifact directories.
///
/// A timing is only useful if it survives the artifacts, the document, and a
/// second read of that document. This writes what the workflows actually
/// upload — a consumer `status.json` with its stage windows and an owner's
/// `build-status.json` with its queue and upload windows — rolls them up, and
/// reads the result back twice.
#[test]
fn stage_timings_survive_the_artifacts_the_document_and_a_second_read() {
    let temp = TempDir::new("timing-e2e");
    let artifacts = temp.path().join("ci-artifacts");

    let junit = artifacts.join("junit-claudine-L1-ubuntu-latest");
    fs::create_dir_all(junit.join("L1")).unwrap();
    fs::write(
        junit.join("L1").join("claudine.xml"),
        crate::tests::junit("claudine", &passing_case("claudine::a")),
    )
    .unwrap();
    fs::write(
        junit.join("manifest.jsonl"),
        serde_json::json!({
            "tier": "L1", "package": "claudine", "xml": "L1/claudine.xml",
            "exit_code": 0, "environment": "ubuntu-latest",
            "duration_s": 41, "report_present": true,
        })
        .to_string()
            + "\n",
    )
    .unwrap();

    // Exactly the document `_package-ci.yml`'s status step writes.
    let status = artifacts.join("status-claudine-L1-ubuntu-latest");
    fs::create_dir_all(&status).unwrap();
    fs::write(
        status.join("status.json"),
        serde_json::json!({
            "package": "claudine", "job": "L1", "environment": "ubuntu-latest",
            "result": "success",
            "build": {
                "key": "abc0123456789def",
                "producer": "ubuntu-latest",
                "digest": "fedcba9876543210",
            },
            "timings": {
                "download_seconds": 7, "verify_seconds": 3,
                "extract_ms": 800, "execute_seconds": 41,
            },
        })
        .to_string(),
    )
    .unwrap();

    // Exactly the document `ci.yml`'s owner job writes, jq-augmented.
    let build = artifacts.join("build-status-claudine-ubuntu-latest-abc0123456789def");
    fs::create_dir_all(&build).unwrap();
    fs::write(
        build.join("build-status.json"),
        serde_json::json!({
            "schema_version": 1, "key": "abc0123456789def", "package": "claudine",
            "producer": "ubuntu-latest",
            "artifact": "build-claudine-ubuntu-latest-abc0123456789def",
            "result": "success", "stage": "produce",
            "digest": "fedcba9876543210", "consumers": [],
            "timings": {
                "setup_ms": 120, "compile_archive_ms": 184000, "sidecars_ms": 900,
                "inventory_ms": 300, "checksum_ms": 450, "total_ms": 185770,
            },
            "stage_seconds": {"queue_seconds": 18, "upload_seconds": 26},
        })
        .to_string(),
    )
    .unwrap();

    let plan = temp.path().join("resolved-plan.json");
    let mut cell = plan_cell_json("claudine", "ubuntu-latest", "L1", false);
    cell["build"] = serde_json::json!("abc0123456789def");
    fs::write(
        &plan,
        serde_json::json!({
            "schema_version": PLAN_SCHEMA_VERSION,
            "packages": [{"package": "claudine"}],
            "cells": [cell],
        })
        .to_string(),
    )
    .unwrap();

    let environments = temp.path().join("environments.json");
    fs::write(
        &environments,
        serde_json::json!({"schema_version": ENVIRONMENTS_SCHEMA_VERSION, "environments": []})
            .to_string(),
    )
    .unwrap();

    let results = temp.path().join("results.json");
    let summary = temp.path().join("summary.md");
    let arguments = |out: &str| {
        Args::parse(
            [
                "--artifacts",
                artifacts.to_str().unwrap(),
                "--plan",
                plan.to_str().unwrap(),
                "--environments",
                environments.to_str().unwrap(),
                "--out",
                out,
                "--summary",
                summary.to_str().unwrap(),
            ]
            .into_iter()
            .map(str::to_owned),
        )
        .unwrap()
    };
    assert_eq!(cmd_rollup(&arguments(results.to_str().unwrap())).unwrap(), 0);

    let document: Rollup =
        serde_json::from_str(&fs::read_to_string(&results).unwrap()).expect("the document reloads");
    let cell = document
        .cells
        .iter()
        .find(|cell| cell.key.tier == Tier::L1)
        .expect("the L1 cell");
    assert_eq!(cell.state, CellState::Pass);
    let executed = cell.build.as_ref().expect("the cell names what it ran");
    assert_eq!(executed.key, "abc0123456789def");
    assert_eq!(executed.digest, "fedcba9876543210");
    assert_eq!(
        executed.timings,
        Some(ConsumerTimings {
            download_seconds: Some(7),
            verify_seconds: Some(3),
            extract_ms: Some(800),
            execute_seconds: Some(41),
        })
    );
    assert_eq!(
        document.builds[0].stage_seconds,
        Some(ProducerStageSeconds {
            queue_seconds: Some(18),
            upload_seconds: Some(26),
        })
    );
    assert_eq!(
        document.builds[0].timings.map(|entry| entry.compile_archive_ms),
        Some(184_000)
    );

    // The summary a reader sees, from the same run.
    let rendered = fs::read_to_string(&summary).unwrap();
    assert!(rendered.contains("### Build provenance"), "{rendered}");
    assert!(
        rendered.contains("| 7s | 3s | 0.8s | 41s |"),
        "the consumer's stages stay apart: {rendered}"
    );
    assert!(
        rendered.contains("| 18s | 184.0s | 26s |"),
        "the owner's stages stay apart: {rendered}"
    );

    // Read/write/read: the same artifacts roll up to the same bytes.
    let again = temp.path().join("results-2.json");
    assert_eq!(cmd_rollup(&arguments(again.to_str().unwrap())).unwrap(), 0);
    assert_eq!(
        fs::read_to_string(&results).unwrap(),
        fs::read_to_string(&again).unwrap(),
    );

    // Identity is untouched: nothing is keyed on a build.
    assert!(
        document
            .cells
            .iter()
            .all(|cell| !cell.key.to_string().contains("abc0123456789def")),
        "a build key must never enter a cell's identity"
    );
}

// ---------------------------------------------------------------------------
// Per-suite companion outcomes — fixes/2026-09-13-cicd-redundancies, Phase 5
//
// A producer records ONE outcome, count, and command duration PER declared
// suite. The shape these replaced carried a single `companion` string for the
// whole cell, so one suite's success satisfied every suite the package
// declared, and no outcome carried a suite name, counts, or a duration.
//
// The fixtures are written against the producer status's JSON — the real
// artifact `_package-ci.yml` uploads — rather than against the `ProducerStatus`
// literal, so they assert what a producer actually has to write.
//
// The family that pins the single-outcome fallback
// (`a_successful_companion_keeps_the_cell_green`,
// `a_skipped_companion_downgrades_a_green_report`, ...) stays above: an
// artifact from a producer that predates per-suite records must still
// downgrade its cell.
// ---------------------------------------------------------------------------

/// A second declared suite, so one producer status has to carry more than one
/// outcome. Named from `test-toolkit`'s half of the ownership table rather
/// than invented, so the fixture and the registry cannot drift apart.
const SECOND_SUITE: &str = "test-audit-vitest";

/// A producer status parsed from the JSON `_package-ci.yml` uploads.
///
/// Deserializing rather than constructing keeps these fixtures honest about
/// the artifact: a field the workflow does not actually write cannot satisfy
/// them.
fn status_json(json: &str) -> ProducerStatus {
    serde_json::from_str(json).expect("the producer status fixture must parse")
}

fn two_suite_expectation() -> ExpectedCell {
    let mut expectation = expectation("homelab-server", "ubuntu-latest", Tier::L1);
    expectation.companion_suites =
        vec!["homelab-frontend".to_owned(), SECOND_SUITE.to_owned()];
    expectation
}

fn classify_one(expected: &[ExpectedCell], statuses: &[ProducerStatus]) -> Cell {
    let expected_tests = BTreeMap::new();
    only_cell(classify(&ClassifyInputs {
        expected,
        records: &[passing_record("homelab-server", "ubuntu-latest", Tier::L1)],
        statuses,
        builds: &BTreeMap::new(),
        expected_tests: &expected_tests,
    }))
}

/// AC4: one suite's success must not cover another suite that never ran.
#[test]
fn one_declared_suites_success_cannot_cover_anothers_skip() {
    let status = status_json(
        r#"{
            "package": "homelab-server",
            "job": "L1",
            "result": "success",
            "environment": "ubuntu-latest",
            "companion": "success",
            "companions": {
                "homelab-frontend": {"outcome": "success", "tests": 218, "duration_s": 1},
                "test-audit-vitest": {"outcome": "skipped"}
            }
        }"#,
    );
    let cell = classify_one(&[two_suite_expectation()], &[status]);
    assert_eq!(
        cell.state,
        CellState::Fail,
        "a successful companion must not cover a second declared suite \
         that was skipped"
    );
    assert!(
        cell.reasons.iter().any(|reason| reason.contains(SECOND_SUITE)),
        "the downgrade must name the suite that never ran, not the one \
         that passed: {:?}",
        cell.reasons
    );
}

/// AC4: an outcome for a suite the package never declared is a mis-wired
/// producer, not evidence.
#[test]
fn a_status_naming_an_unregistered_suite_fails_validation() {
    let status = status_json(
        r#"{
            "package": "homelab-server",
            "job": "L1",
            "result": "success",
            "environment": "ubuntu-latest",
            "companion": "success",
            "companions": {"not-a-registered-suite": {"outcome": "success"}}
        }"#,
    );
    let mut expectation = expectation("homelab-server", "ubuntu-latest", Tier::L1);
    expectation.companion_suites = vec!["homelab-frontend".to_owned()];
    let cell = classify_one(&[expectation], &[status]);

    assert_eq!(
        cell.state,
        CellState::Fail,
        "an unregistered companion suite in a producer status is a \
         mis-wired producer, not evidence"
    );
    assert!(
        cell.reasons
            .iter()
            .any(|reason| reason.contains("not-a-registered-suite")),
        "an unregistered companion suite must be rejected by name: {:?}",
        cell.reasons
    );
}

/// AC13: an unmeasured suite renders `not recorded` with a reason, never `0`.
///
/// S3 measured the concrete case: `pnpm --dir tools/test-audit typecheck` is
/// `tsc --noEmit`, a pass/fail gate with no test cardinality at all. No flag
/// can invent counts for it.
#[test]
fn a_companion_with_no_counts_renders_not_recorded_never_zero() {
    let status = status_json(
        r#"{
            "package": "homelab-server",
            "job": "L1",
            "result": "success",
            "environment": "ubuntu-latest",
            "companion": "success",
            "companions": {
                "homelab-frontend": {
                    "outcome": "success",
                    "reason": "typecheck gate reports no test counts"
                }
            }
        }"#,
    );
    let mut expectation = expectation("homelab-server", "ubuntu-latest", Tier::L1);
    expectation.companion_suites = vec!["homelab-frontend".to_owned()];
    let cell = classify_one(&[expectation], &[status]);
    assert_eq!(cell.state, CellState::Pass, "an unmeasured suite still passed");

    let rendered = serde_json::to_string(&rollup_of(vec![cell], &["homelab-server"]))
        .expect("the rollup serializes");
    assert!(
        rendered.contains("not recorded"),
        "an unmeasured companion must reach the report as `not \
         recorded`, got: {rendered}"
    );
    assert!(
        rendered.contains("typecheck gate reports no test counts"),
        "`not recorded` must carry the producer's reason: {rendered}"
    );
}

/// A cell that declared no companion at all is still not a place to run one.
#[test]
fn a_companion_outcome_on_a_cell_that_declared_none_is_rejected() {
    let status = status_json(
        r#"{
            "package": "queue",
            "job": "L1",
            "result": "success",
            "environment": "ubuntu-latest",
            "companions": {"homelab-frontend": {"outcome": "success"}}
        }"#,
    );
    let cell = only_cell(classify(&ClassifyInputs {
        expected: &[expectation("queue", "ubuntu-latest", Tier::L1)],
        records: &[passing_record("queue", "ubuntu-latest", Tier::L1)],
        statuses: &[status],
        builds: &BTreeMap::new(),
        expected_tests: &BTreeMap::new(),
    }));
    assert_eq!(cell.state, CellState::Fail);
    assert!(
        cell.reasons
            .iter()
            .any(|reason| reason.contains("unregistered companion suite")),
        "{:?}",
        cell.reasons
    );
}

/// The measured case, so `not recorded` stays a statement about a measurement
/// that does not exist rather than the only thing this path can render.
#[test]
fn a_measured_companion_reports_its_counts_and_duration() {
    let status = status_json(
        r#"{
            "package": "homelab-server",
            "job": "L1",
            "result": "success",
            "environment": "ubuntu-latest",
            "companions": {
                "homelab-frontend": {
                    "outcome": "success",
                    "counts": {"total": 218, "passed": 189, "failed": 0, "skipped": 29, "errored": 0},
                    "duration_s": 0.96
                }
            }
        }"#,
    );
    let mut expectation = expectation("homelab-server", "ubuntu-latest", Tier::L1);
    expectation.companion_suites = vec!["homelab-frontend".to_owned()];
    let cell = classify_one(&[expectation], &[status]);
    assert_eq!(cell.state, CellState::Pass, "{:?}", cell.reasons);

    let companion = cell
        .companions
        .iter()
        .find(|companion| companion.suite == "homelab-frontend")
        .expect("the measured suite reaches the report");
    assert_eq!(companion.outcome, "success");
    assert_eq!(companion.counts.expect("counts were recorded").total, 218);
    assert_eq!(companion.duration_s, Some(0.96));
    assert_eq!(companion.measurements, "218 test(s), 0 failed, 1s");

    let rendered = serde_json::to_string(&rollup_of(vec![cell], &["homelab-server"]))
        .expect("the rollup serializes");
    assert!(
        !rendered.contains("not recorded"),
        "a measured suite must not be rendered as unrecorded: {rendered}"
    );
}

/// R7: the plan decides which cell runs a companion, and the rollup reads that
/// decision rather than re-deriving it from a runner capability.
#[test]
fn the_rollup_takes_its_companion_expectation_from_the_plan_cell() {
    let mut hosting = plan_cell_json("homelab-server", "ubuntu-latest", "L1", false);
    hosting["companions"] = serde_json::json!([{
        "name": "homelab-frontend",
        "recipe": "cd homelab && just test-frontend",
        "environment": "ubuntu-latest",
        "counts": "vitest",
    }]);
    let elsewhere = plan_cell_json("homelab-server", "windows-latest", "L1", false);
    let plan = plan_of(vec![hosting, elsewhere]);
    let expected = plan_expected_cells(&plan).expect("the current plan generation");

    let hosting = expected
        .iter()
        .find(|cell| cell.key.environment == "ubuntu-latest")
        .expect("the ubuntu cell survives");
    assert_eq!(hosting.companion_suites, vec!["homelab-frontend".to_owned()]);
    let elsewhere = expected
        .iter()
        .find(|cell| cell.key.environment == "windows-latest")
        .expect("the windows cell survives");
    assert!(
        elsewhere.companion_suites.is_empty(),
        "a cell the plan attached no companion to expects none"
    );

    // And the expectation is load-bearing: the hosting cell's green Rust
    // report does not answer for the suite, while the other cell's does.
    let records = [
        passing_record("homelab-server", "ubuntu-latest", Tier::L1),
        passing_record("homelab-server", "windows-latest", Tier::L1),
    ];
    let cells = classify(&ClassifyInputs {
        expected: &expected,
        records: &records,
        statuses: &[],
        builds: &BTreeMap::new(),
        expected_tests: &BTreeMap::new(),
    });
    assert_eq!(
        find_cell(&cells, "homelab-server", "ubuntu-latest", Tier::L1).state,
        CellState::Fail
    );
    assert_eq!(
        find_cell(&cells, "homelab-server", "windows-latest", Tier::L1).state,
        CellState::Pass
    );
}

/// NOT pending: the single-outcome shape these contracts replace.
///
/// Kept so Phase 5 cannot satisfy the fixtures above by changing what the
/// fixture builds rather than what the rollup reads — a status carrying only
/// the legacy field must still downgrade a green cell when it is not
/// `success`.
#[test]
fn the_legacy_single_companion_outcome_still_downgrades() {
    let status = status_json(
        r#"{
            "package": "homelab-server",
            "job": "L1",
            "result": "success",
            "environment": "ubuntu-latest",
            "companion": "skipped"
        }"#,
    );
    let mut expectation = expectation("homelab-server", "ubuntu-latest", Tier::L1);
    expectation.companion_suites = vec!["homelab-frontend".to_owned()];
    let cell = classify_one(&[expectation], &[status]);
    assert_eq!(cell.state, CellState::Fail);
}

// ---------------------------------------------------------------------------
// Direct cell execution (`features/2026-09-19-direct-cell-execution`)
//
// The completion-record audit (AC6): a cell the plan executes must carry a
// valid, complete, correctly bound completion record with its declared report
// inventory, or the area verdict blocks. Written as pending oracles in Phase 2
// and promoted in Phase 6, when the audit began reading the records.
//
// The legacy path — cells whose evidence carries no completion contract keep
// the expected-manifest and skip-budget checks — is pinned by the ordinary
// fixtures in this file (`an_owned_unexpired_policy_gap_does_not_block`, the
// reused-cell rollups) and by the Phase 6 fixtures below.
// ---------------------------------------------------------------------------

/// The one-area fixture the completion oracles judge: a plan with a single
/// executing L1 cell, a green JUnit report, and (optionally) the cell's
/// completion record.
struct CompletionFixture {
    artifacts: PathBuf,
    plan: PathBuf,
    environments: PathBuf,
    baseline: PathBuf,
}

const FIXTURE_HEAD: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

fn completion_fixture(
    temp: &TempDir,
    completion: Option<serde_json::Value>,
    cell_build: Option<&str>,
) -> CompletionFixture {
    let artifacts = temp.path().join("ci-artifacts");
    let junit_dir = artifacts.join("junit-claudine-L1-ubuntu-latest");
    fs::create_dir_all(junit_dir.join("L1")).unwrap();
    fs::write(
        junit_dir.join("L1").join("claudine.xml"),
        junit(
            "claudine",
            &format!(
                "{}{}",
                passing_case("claudine::a"),
                passing_case("claudine::b")
            ),
        ),
    )
    .unwrap();
    fs::write(
        junit_dir.join("manifest.jsonl"),
        serde_json::json!({
            "tier": "L1", "package": "claudine", "xml": "L1/claudine.xml",
            "exit_code": 0, "environment": "ubuntu-latest",
            "duration_s": 7, "report_present": true,
        })
        .to_string()
            + "\n",
    )
    .unwrap();

    let mut cell = plan_cell_json("claudine", "ubuntu-latest", "L1", false);
    if let Some(key) = cell_build {
        cell["build"] = serde_json::json!(key);
    }
    let plan = temp.path().join("resolved-plan.json");
    fs::write(
        &plan,
        serde_json::json!({
            "schema_version": PLAN_SCHEMA_VERSION,
            "head": FIXTURE_HEAD,
            "packages": [{"package": "claudine"}],
            "cells": vec![cell],
        })
        .to_string(),
    )
    .unwrap();

    if let Some(record) = completion {
        let directory = artifacts.join("completion-claudine-L1-ubuntu-latest");
        fs::create_dir_all(&directory).unwrap();
        fs::write(
            directory.join("completion.json"),
            serde_json::to_string_pretty(&record).unwrap() + "\n",
        )
        .unwrap();
    }

    let environments = temp.path().join("environments.json");
    fs::write(
        &environments,
        serde_json::json!({"schema_version": ENVIRONMENTS_SCHEMA_VERSION, "environments": []}).to_string(),
    )
    .unwrap();
    let baseline = temp.path().join("ci-baseline.toml");
    fs::write(&baseline, "schema_version = 3\n").unwrap();

    CompletionFixture { artifacts, plan, environments, baseline }
}

/// The record shape R10 pins: keyed by cell, binding revision, build, run,
/// attempt, nextest version, and the report inventory.
fn completion_record(overrides: serde_json::Value) -> serde_json::Value {
    let mut record = serde_json::json!({
        "schema_version": 1,
        "package": "claudine",
        "environment": "ubuntu-latest",
        "gate": "L1",
        "complete": true,
        "head": FIXTURE_HEAD,
        "run": 123456,
        "attempt": 1,
        "nextest_version": "cargo-nextest 0.9.136",
        "reports": ["L1/claudine.xml"],
    });
    if let serde_json::Value::Object(fields) = overrides {
        for (name, value) in fields {
            record[name] = value;
        }
    }
    record
}

/// The completion record's field names, against the frozen cross-language
/// contract the producer writes it from.
///
/// A passive corpus test over the shipped artifact, and the reason it is
/// ordinary rather than pending: the contract exists now
/// (`scripts/ci/schema.py::COMPLETION_RECORD_FIELDS`), and the fixture above is
/// what Phase 6's reader will be built against. Renaming a field on either side
/// without the other is exactly the silent failure `serde`'s "ignore what you
/// do not recognize" would otherwise hand us.
#[test]
fn completion_record_fields_match_the_frozen_contract() {
    let Some(root) = checkout_root() else {
        eprintln!("the checkout is not present; skipping the shipped-contract fixture");
        return;
    };
    let text = fs::read_to_string(root.join(".github/ci/schemas/contract.json"))
        .expect("the frozen contract is shipped");
    let contract: serde_json::Value =
        serde_json::from_str(&text).expect("the frozen contract parses");
    let described = &contract["completion_record"];
    let fixture = completion_record(serde_json::json!({}));

    assert_eq!(
        described["schema_version"], fixture["schema_version"],
        "this fixture builds a completion record generation the contract no \
         longer describes"
    );

    let fields = described["document"]
        .as_object()
        .expect("the completion record contract lists its fields");
    for (name, required) in fields {
        if required.as_bool() == Some(true) {
            assert!(
                fixture.get(name).is_some(),
                "the completion record contract requires `{name}`, which this \
                 fixture does not build"
            );
        }
    }
    for name in fixture.as_object().expect("the fixture is an object").keys() {
        assert!(
            fields.contains_key(name),
            "this fixture builds `{name}`, which the completion record contract \
             does not describe"
        );
    }

    let rejections = described["rejections"]
        .as_array()
        .expect("the completion record contract lists its rejection codes");
    assert!(
        rejections
            .iter()
            .all(|code| code.as_str().is_some_and(|code| code.starts_with("completion-"))),
        "every producer refusal is prefixed so an audit reading a job log can \
         tell it from a test failure"
    );
}

/// Roll the fixture area up and judge it; returns the verdict exit code.
fn verdict_of(fixture: &CompletionFixture, temp: &TempDir) -> i32 {
    let (rollup, verdict, _) = audit_of(fixture, temp, &[], &[]);
    assert_eq!(
        rollup, 0,
        "the area's cells rolled up green before the verdict is judged"
    );
    verdict
}

/// Roll the fixture area up and judge it through the command surface, with
/// extra flags for either half. Returns both exit codes and the Markdown both
/// commands appended, so a fixture can say WHICH rule decided.
fn audit_of(
    fixture: &CompletionFixture,
    temp: &TempDir,
    rollup_extra: &[&str],
    verdict_extra: &[&str],
) -> (i32, i32, String) {
    let results = temp.path().join("claudine-results.json");
    let summary = temp.path().join("summary.md");
    fs::remove_file(&summary).ok();
    let rollup_args = Args::parse(
        [
            "--artifacts",
            fixture.artifacts.to_str().unwrap(),
            "--plan",
            fixture.plan.to_str().unwrap(),
            "--environments",
            fixture.environments.to_str().unwrap(),
            "--area",
            "claudine",
            "--out",
            results.to_str().unwrap(),
            "--summary",
            summary.to_str().unwrap(),
        ]
        .into_iter()
        .chain(rollup_extra.iter().copied())
        .map(str::to_owned),
    )
    .unwrap();
    let rollup = cmd_rollup(&rollup_args).unwrap();

    let verdict_args = Args::parse(
        [
            "--results",
            results.to_str().unwrap(),
            "--baseline",
            fixture.baseline.to_str().unwrap(),
            "--area",
            "claudine",
            "--summary",
            summary.to_str().unwrap(),
        ]
        .into_iter()
        .chain(verdict_extra.iter().copied())
        .map(str::to_owned),
    )
    .unwrap();
    let verdict = cmd_verdict(&verdict_args).unwrap();
    (rollup, verdict, fs::read_to_string(&summary).unwrap_or_default())
}

/// AC6: an executing cell with no completion record blocks the verdict, and
/// a valid, correctly bound record clears it.
#[test]
fn an_executing_cell_without_a_completion_record_blocks_the_verdict() {
    let temp = TempDir::new("completion-missing");
    let without = completion_fixture(&temp, None, None);
    assert_eq!(
        EXIT_BLOCKED,
        verdict_of(&without, &temp),
        "an executing cell with no completion record blocks: a green \
         status without its completion record is unproven coverage"
    );

    let with = completion_fixture(&temp, Some(completion_record(json!({}))), None);
    assert_eq!(
        0,
        verdict_of(&with, &temp),
        "a valid, correctly bound completion record clears the same area"
    );
}

/// AC6: the record must bind the run's tested revision.
#[test]
fn a_completion_record_bound_to_another_revision_blocks() {
    let temp = TempDir::new("completion-revision");
    let other_head = "c".repeat(40);
    let fixture = completion_fixture(
        &temp,
        Some(completion_record(json!({ "head": other_head }))),
        None,
    );
    assert_eq!(
        EXIT_BLOCKED,
        verdict_of(&fixture, &temp),
        "a completion record naming a revision other than the run's \
         tested one is evidence about a different tree"
    );
}

/// AC6: the record must bind the build key its cell executed.
#[test]
fn a_completion_record_bound_to_another_build_key_blocks() {
    let temp = TempDir::new("completion-build");
    let fixture = completion_fixture(
        &temp,
        Some(completion_record(json!({ "build": "fedcba9876543210" }))),
        Some("0123456789abcdef"),
    );
    assert_eq!(
        EXIT_BLOCKED,
        verdict_of(&fixture, &temp),
        "a completion record naming a build other than the one the \
         cell's plan resolved is evidence from a different compile"
    );
}

/// AC6: a green status whose declared report inventory is absent blocks.
#[test]
fn a_green_status_with_an_absent_report_inventory_blocks() {
    let temp = TempDir::new("completion-inventory");
    let fixture = completion_fixture(
        &temp,
        Some(completion_record(
            json!({ "reports": ["L1/claudine.xml", "L1/vanished.xml"] }),
        )),
        None,
    );
    assert_eq!(
        EXIT_BLOCKED,
        verdict_of(&fixture, &temp),
        "a completion record declaring a report nothing uploaded is \
         not supported by its artifacts"
    );
}

/// The record is authoritative: `complete: false` blocks even though the JUnit
/// and status artifacts are green. This is the strongest form of the
/// legacy-path contract — an old-shape green area (no record at all) is judged
/// by the legacy path, but a record that EXISTS and denies completeness wins.
#[test]
fn an_incomplete_completion_record_blocks_green_junit() {
    let temp = TempDir::new("completion-incomplete");
    let fixture = completion_fixture(
        &temp,
        Some(completion_record(json!({ "complete": false }))),
        None,
    );
    assert_eq!(
        EXIT_BLOCKED,
        verdict_of(&fixture, &temp),
        "a completion record that did not validate cannot be outranked \
         by the green reports it was supposed to certify"
    );
}

// ---------------------------------------------------------------------------
// Direct cell execution, Phase 6: the version-aware audit
//
// The fixtures above pin the four binding rules the Phase 2 oracles named.
// These pin the rest of what "correctly bound" means, the legacy path the
// completion contract must not bypass, and the producer-call rule. The whole
// chain — the real row adapter, `cell_contract.py`, and `completion.py` feeding
// this binary — runs in `scripts/ci/test_completion.py::AuditEndToEndTests`.
// ---------------------------------------------------------------------------

/// Write `document` as a completion artifact under `name`.
fn write_completion(artifacts: &Path, name: &str, document: &str) {
    let directory = artifacts.join(name);
    fs::create_dir_all(&directory).unwrap();
    fs::write(directory.join("completion.json"), document).unwrap();
}

/// Every rule id the verdict table rendered as blocking.
fn blocking_rules(summary: &str) -> Vec<String> {
    summary
        .lines()
        .filter(|line| line.starts_with("| BLOCK |"))
        .filter_map(|line| line.split('`').nth(1).map(str::to_owned))
        .collect()
}

/// AC6: the record must name the run that is being judged, while any attempt
/// of it is accepted — a rerun of other jobs keeps a passing cell's proof.
#[test]
fn a_completion_record_from_another_run_blocks_and_an_earlier_attempt_does_not() {
    let temp = TempDir::new("completion-run");
    let fixture = completion_fixture(&temp, Some(completion_record(json!({}))), None);
    let (_, verdict, summary) = audit_of(&fixture, &temp, &["--run-id", "999"], &[]);
    assert_eq!(EXIT_BLOCKED, verdict, "{summary}");
    assert!(summary.contains("not this run (999)"), "{summary}");

    let (_, verdict, summary) = audit_of(&fixture, &temp, &["--run-id", "123456"], &[]);
    assert_eq!(0, verdict, "the record names this run: {summary}");

    let retried = completion_fixture(
        &temp,
        Some(completion_record(json!({ "run": "123456", "attempt": 1 }))),
        None,
    );
    let (_, verdict, summary) = audit_of(&retried, &temp, &["--run-id", "123456"], &[]);
    assert_eq!(
        0, verdict,
        "a string run id and an attempt-1 record survive a rerun: {summary}"
    );

    let unattempted = completion_fixture(&temp, Some(completion_record(json!({ "attempt": 0 }))), None);
    assert_eq!(EXIT_BLOCKED, verdict_of(&unattempted, &temp));
}

/// AC6: a record is found by its cell's artifact name and must also NAME that
/// cell; a record of another generation is reported, never interpreted.
#[rstest::rstest]
#[case::another_package(json!({ "package": "playa" }), "names playa/ubuntu-latest/L1")]
#[case::another_gate(json!({ "gate": "L2" }), "names claudine/ubuntu-latest/L2")]
#[case::another_generation(json!({ "schema_version": 2 }), "is schema_version 2")]
#[case::no_generation(json!({ "schema_version": null }), "is schema_version null")]
#[case::missing_inventory(json!({ "reports": null }), "not a list of report paths")]
#[case::string_complete(json!({ "complete": "true" }), "does not claim completeness")]
fn a_completion_record_that_does_not_describe_its_cell_blocks(
    #[case] overrides: serde_json::Value,
    #[case] reason: &str,
) {
    let temp = TempDir::new("completion-identity");
    let fixture = completion_fixture(&temp, Some(completion_record(overrides)), None);
    let (rollup, verdict, summary) = audit_of(&fixture, &temp, &[], &[]);
    assert_eq!(0, rollup, "the cell's state is what its evidence showed");
    assert_eq!(EXIT_BLOCKED, verdict, "{summary}");
    assert_eq!(vec!["completion-unproven".to_owned()], blocking_rules(&summary));
    assert!(summary.contains(reason), "expected `{reason}` in:\n{summary}");
    assert!(
        summary.contains("### Unproven executions"),
        "the area grid must show why a green-reading cell is refused: {summary}"
    );
}

/// AC6: the inventory is compared both ways — a staged report the record does
/// not certify is as unsupported as a declared report nothing uploaded.
#[test]
fn a_staged_report_the_record_does_not_certify_blocks() {
    let temp = TempDir::new("completion-extra-report");
    let fixture = completion_fixture(&temp, Some(completion_record(json!({}))), None);
    let stage = fixture.artifacts.join("junit-claudine-L1-ubuntu-latest");
    fs::write(
        stage.join("L1").join("claudine-retry.xml"),
        junit("claudine-retry", &passing_case("claudine::c")),
    )
    .unwrap();
    let mut manifest = fs::read_to_string(stage.join("manifest.jsonl")).unwrap();
    manifest.push_str(
        &(json!({
            "tier": "L1", "package": "claudine", "xml": "L1/claudine-retry.xml",
            "exit_code": 0, "environment": "ubuntu-latest", "duration_s": 1,
            "report_present": true,
        })
        .to_string()
            + "\n"),
    );
    fs::write(stage.join("manifest.jsonl"), manifest).unwrap();

    let (_, verdict, summary) = audit_of(&fixture, &temp, &[], &[]);
    assert_eq!(EXIT_BLOCKED, verdict, "{summary}");
    assert!(summary.contains("`L1/claudine-retry.xml`"), "{summary}");

    // Declared with a Windows separator, the same inventory is satisfied. The
    // two-report manifest is kept: rebuilding the fixture rewrites it.
    let manifest = fs::read_to_string(stage.join("manifest.jsonl")).unwrap();
    let certified = completion_fixture(
        &temp,
        Some(completion_record(
            json!({ "reports": ["L1\\claudine.xml", "./L1/claudine-retry.xml"] }),
        )),
        None,
    );
    fs::write(
        certified.artifacts.join("junit-claudine-L1-ubuntu-latest").join("manifest.jsonl"),
        manifest,
    )
    .unwrap();
    assert_eq!(0, verdict_of(&certified, &temp));
}

/// AC6: the planned build and the recorded one must agree in both directions,
/// and agreement clears the same cell (the non-vacuity half of
/// `a_completion_record_bound_to_another_build_key_blocks`).
#[test]
fn a_completion_record_must_name_exactly_the_planned_build() {
    let temp = TempDir::new("completion-build-both-ways");
    let unnamed = completion_fixture(&temp, Some(completion_record(json!({}))), Some("0123456789abcdef"));
    assert_eq!(EXIT_BLOCKED, verdict_of(&unnamed, &temp), "the record names no build");

    let unplanned = completion_fixture(
        &temp,
        Some(completion_record(json!({ "build": "0123456789abcdef" }))),
        None,
    );
    assert_eq!(EXIT_BLOCKED, verdict_of(&unplanned, &temp), "the cell consumes no build");

    let matching = completion_fixture(
        &temp,
        Some(completion_record(json!({ "build": "0123456789abcdef" }))),
        Some("0123456789abcdef"),
    );
    assert_eq!(0, verdict_of(&matching, &temp));
}

/// A completion record for a cell the plan did not execute is unplanned
/// evidence: refused, never attached to a cell it does not describe.
#[test]
fn a_completion_record_for_an_unplanned_cell_blocks() {
    let temp = TempDir::new("completion-unplanned");
    let fixture = completion_fixture(&temp, Some(completion_record(json!({}))), None);
    write_completion(
        &fixture.artifacts,
        "completion-claudine-L1-macos-latest",
        &completion_record(json!({ "environment": "macos-latest" })).to_string(),
    );
    let (_, verdict, summary) = audit_of(&fixture, &temp, &[], &[]);
    assert_eq!(EXIT_BLOCKED, verdict, "{summary}");
    assert_eq!(vec!["completion-unplanned".to_owned()], blocking_rules(&summary));
    assert!(summary.contains("completion-claudine-L1-macos-latest"), "{summary}");
}

/// An unreadable completion record is an infrastructure failure — the audit
/// could not read its inputs — never an invented test failure.
#[test]
fn a_malformed_completion_record_is_a_tool_error_not_a_verdict() {
    let temp = TempDir::new("completion-malformed");
    let fixture = completion_fixture(&temp, None, None);
    write_completion(&fixture.artifacts, "completion-claudine-L1-ubuntu-latest", "{ not json");
    let args = Args::parse(
        [
            "--artifacts",
            fixture.artifacts.to_str().unwrap(),
            "--plan",
            fixture.plan.to_str().unwrap(),
            "--environments",
            fixture.environments.to_str().unwrap(),
        ]
        .into_iter()
        .map(str::to_owned),
    )
    .unwrap();
    let error = format!("{:#}", cmd_rollup(&args).expect_err("an unreadable input is refused"));
    assert!(error.contains("malformed completion record"), "{error}");
}

/// A check cell is certified too: its producer runs `completion.py` with no
/// listing, and a green status without that record is unsupported.
#[test]
fn a_green_check_status_needs_its_completion_record() {
    let temp = TempDir::new("completion-check");
    let fixture = completion_fixture(&temp, Some(completion_record(json!({}))), None);
    let mut plan: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&fixture.plan).unwrap()).unwrap();
    plan["cells"]
        .as_array_mut()
        .unwrap()
        .push(plan_cell_json("claudine", "ubuntu-latest", "check", false));
    fs::write(&fixture.plan, plan.to_string()).unwrap();
    let status = fixture.artifacts.join("status-claudine-check-ubuntu-latest");
    fs::create_dir_all(&status).unwrap();
    fs::write(
        status.join("status.json"),
        json!({"package": "claudine", "job": "check", "environment": "ubuntu-latest", "result": "success"})
            .to_string(),
    )
    .unwrap();

    let (_, verdict, summary) = audit_of(&fixture, &temp, &[], &[]);
    assert_eq!(EXIT_BLOCKED, verdict, "{summary}");
    assert!(summary.contains("claudine/ubuntu-latest/check"), "{summary}");

    let mut record = completion_record(json!({ "gate": "check", "reports": [] }));
    record.as_object_mut().unwrap().remove("nextest_version");
    write_completion(&fixture.artifacts, "completion-claudine-check-ubuntu-latest", &record.to_string());
    assert_eq!(0, verdict_of(&fixture, &temp));
}

/// Legacy evidence cannot bypass a check the new path removed. The expected
/// manifest diff still turns a legacy cell's absent test into a skip, while
/// the same manifest cannot reach an executing cell — whose absent test is its
/// producer's `completion-test-missing`, and so never a skip here at all.
#[test]
fn the_expected_manifest_diff_applies_to_legacy_cells_only() {
    let mut expected_tests: ExpectedTests = BTreeMap::new();
    expected_tests
        .entry(("ubuntu-latest".to_owned(), Tier::L1))
        .or_default()
        .insert(
            "pkg".to_owned(),
            vec!["pkg::a".into(), "pkg::b".into(), "pkg::c".into(), "pkg::gone".into()],
        );
    let records = [passing_record("pkg", "ubuntu-latest", Tier::L1)];
    let judge = |executes: bool| {
        let mut cell = expectation("pkg", "ubuntu-latest", Tier::L1);
        cell.executes = executes;
        only_cell(classify(&ClassifyInputs {
            expected: &[cell],
            records: &records,
            statuses: &[],
            builds: &BTreeMap::new(),
            expected_tests: &expected_tests,
        }))
    };

    let legacy = judge(false);
    assert_eq!(legacy.skipped_tests, vec!["pkg::gone".to_owned()]);
    assert!(!legacy.skip_evidence_degraded);
    let findings = skip_findings(&rollup_of(vec![legacy], &["pkg"]), &Baseline::default(), &BTreeSet::new());
    assert!(
        findings.iter().any(|finding| finding.rule == "skip-new" && finding.severity == Severity::Block),
        "a legacy cell's absent test is still judged by the skip budget: {findings:#?}"
    );

    let executing = judge(true);
    assert!(executing.skipped_tests.is_empty(), "{executing:#?}");
    assert!(
        !executing.skip_evidence_degraded,
        "a degraded skip set is a legacy-only notion"
    );
}

/// An executing cell's observed skip was approved by its producer against the
/// plan's skip snapshot, so the audit reports it rather than re-judging it —
/// but it still retires a stale approval, and a legacy cell's identical skip is
/// still judged by the budget.
#[test]
fn a_certified_cells_skips_are_reported_while_stale_approvals_still_block() {
    let cell = |completion: Option<Completion>| Cell {
        state: CellState::Pass,
        scheduled: true,
        skipped_tests: vec!["pkg::flaky".to_owned()],
        completion,
        ..blank_cell(cell_key("pkg", "ubuntu-latest", Tier::L1))
    };
    let judge = |cell: Cell, baseline: &Baseline| {
        let rollup = rollup_of(vec![cell], &["pkg"]);
        skip_findings(&rollup, baseline, &rollup.scope.iter().collect())
    };
    let rules = |findings: Vec<Finding>| -> Vec<(&'static str, Severity)> {
        findings.into_iter().map(|finding| (finding.rule, finding.severity)).collect()
    };

    let empty = Baseline { schema_version: BASELINE_SCHEMA_VERSION, skip: Vec::new() };
    assert_eq!(
        rules(judge(cell(Some(Completion::default())), &empty)),
        vec![("skip-certified", Severity::Note)]
    );
    assert_eq!(
        rules(judge(cell(None), &empty)),
        vec![("skip-new", Severity::Block)],
        "the legacy path keeps the budget"
    );
    assert!(
        judge(
            cell(Some(Completion { problems: vec!["absent".into()], ..Completion::default() })),
            &empty
        )
        .is_empty(),
        "an uncertified cell is blocked once, by `completion-unproven`"
    );

    let stale = Baseline {
        schema_version: BASELINE_SCHEMA_VERSION,
        skip: vec![SkipEntry {
            package: "pkg".into(),
            environment: "ubuntu-latest".into(),
            tier: Tier::L1,
            backend: String::new(),
            tests: vec!["pkg::fixed".into()],
            owner: "@ken".into(),
            reason: "was flaky".into(),
            source_run: "1".into(),
            expiry: None,
        }],
    };
    assert!(
        rules(judge(cell(Some(Completion::default())), &stale))
            .contains(&("skip-resolved", Severity::Block)),
        "a certified cell still retires an approval that no longer skips"
    );
}

/// The producer-call rule. A skipped call is correct for an area with no
/// executing cell and missing coverage for one with any; a failed or cancelled
/// call is never judged here, because it already blocks through its own result.
#[test]
fn a_skipped_producer_call_blocks_only_over_executing_cells() {
    let temp = TempDir::new("completion-producers");
    let fixture = completion_fixture(&temp, Some(completion_record(json!({}))), None);
    let (_, verdict, summary) = audit_of(&fixture, &temp, &[], &["--producers", "skipped"]);
    assert_eq!(EXIT_BLOCKED, verdict, "{summary}");
    assert!(blocking_rules(&summary).contains(&"producers-skipped".to_owned()), "{summary}");

    let (_, verdict, summary) = audit_of(&fixture, &temp, &[], &["--producers", "success"]);
    assert_eq!(0, verdict, "{summary}");

    let reused = TempDir::new("completion-producers-reused");
    let all_reused = completion_fixture(&reused, None, None);
    let plan = json!({
        "schema_version": PLAN_SCHEMA_VERSION,
        "head": FIXTURE_HEAD,
        "packages": [{"package": "claudine"}],
        "cells": [plan_cell_json("claudine", "macos-latest", "L1", true)],
    });
    fs::write(&all_reused.plan, plan.to_string()).unwrap();
    fs::remove_dir_all(&all_reused.artifacts).unwrap();
    fs::create_dir_all(&all_reused.artifacts).unwrap();
    let (_, verdict, summary) = audit_of(&all_reused, &reused, &[], &["--producers", "skipped"]);
    assert_eq!(0, verdict, "an all-reused area is judged and clear: {summary}");

    let results = reused.path().join("claudine-results.json");
    for refused in ["failure", "cancelled"] {
        let args = Args::parse(
            [
                "--results",
                results.to_str().unwrap(),
                "--baseline",
                all_reused.baseline.to_str().unwrap(),
                "--producers",
                refused,
            ]
            .into_iter()
            .map(str::to_owned),
        )
        .unwrap();
        assert!(cmd_verdict(&args).is_err(), "`--producers {refused}` is not judged");
    }
}

/// A version-2 expected manifest is the producer's; handing it to the audit is
/// refused with a pointer, rather than as a shape error or a silent read.
#[test]
fn a_version_two_expected_manifest_is_refused_with_its_owner_named() {
    let temp = TempDir::new("manifest-v2");
    let path = temp.path().join("expected-L1.json");
    fs::write(
        &path,
        json!({
            "schema_version": 2, "environment": "ubuntu-latest", "tier": "L1",
            "packages": {"claudine": {"tests": ["claudine::a"], "ignored": [], "excluded": []}},
        })
        .to_string(),
    )
    .unwrap();
    let args = Args::parse(
        ["--expected-manifest", path.to_str().unwrap()].into_iter().map(str::to_owned),
    )
    .unwrap();
    let error = format!("{:#}", load_expected_manifests(&args).expect_err("v2 is refused"));
    assert!(
        error.contains("schema_version 2") && error.contains("completion.py"),
        "{error}"
    );
}

/// A version-4 result document carries no `completion` at all, so reading it
/// would certify every executing cell without its proof.
#[test]
fn a_version_four_result_document_is_refused_rather_than_read_as_legacy() {
    let error = format!(
        "{:#}",
        parse_rollup(
            &json!({"schema_version": 4, "scope": [], "scope_degraded": false, "records": [], "cells": []})
                .to_string(),
            Path::new("ci-results.json"),
        )
        .expect_err("a version-4 slice is another generation")
    );
    assert!(error.contains("completion record"), "{error}");
}

/// Rollback safety for the Phase 7 path switch: the row path's rollback is a
/// revert of the planner, the workflows, and this audit together. A partial
/// one — any of them left a plan generation apart from the others — must
/// fail the area's audit rather than judge it, because an earlier plan
/// carries no rows or completion contract and a later one carries fields this
/// reader cannot interpret; either reading would weaken enforcement.
#[test]
fn a_plan_from_another_schema_generation_is_refused_rather_than_audited() {
    assert!(plan_expected_cells(&plan_of(vec![])).is_ok());
    for version in READABLE_PLAN_SCHEMA_VERSIONS {
        let mut readable = plan_of(vec![]);
        readable.schema_version = version;
        assert!(plan_expected_cells(&readable).is_ok(), "version {version} is still read");
    }
    for version in [8, EARLIER_PLAN_SCHEMA_VERSION - 1, REPORTING_PLAN_SCHEMA_VERSION + 1] {
        let mut plan = plan_of(vec![]);
        plan.schema_version = version;
        let error = format!(
            "{:#}",
            plan_expected_cells(&plan).expect_err("another plan generation is refused")
        );
        assert!(
            error.contains(&format!("schema_version {version}"))
                && error.contains("ci-planner select"),
            "{error}"
        );
    }
}

// ---------------------------------------------------------------------------
// Audit of reused proof
// ---------------------------------------------------------------------------

/// Roll a plan up, then judge it, through the command surface.
///
/// `artifacts` lists `(directory, completion.json text)` pairs to stage. The
/// rollup result stays a `Result` so a refusal is observable.
fn audit_plan(
    temp: &TempDir,
    plan: &serde_json::Value,
    artifacts: &[(&str, String)],
    rollup_extra: &[&str],
) -> (Result<i32>, Option<i32>, String) {
    let root = temp.path().join("ci-artifacts");
    fs::create_dir_all(&root).unwrap();
    for (name, document) in artifacts {
        write_completion(&root, name, document);
    }
    let plan_path = temp.path().join("resolved-plan.json");
    fs::write(&plan_path, plan.to_string()).unwrap();
    let environments = temp.path().join("environments.json");
    fs::write(
        &environments,
        json!({"schema_version": ENVIRONMENTS_SCHEMA_VERSION, "environments": []}).to_string(),
    )
    .unwrap();
    let baseline = temp.path().join("ci-baseline.toml");
    fs::write(&baseline, "schema_version = 3\n").unwrap();
    let results = temp.path().join("results.json");
    let summary = temp.path().join("summary.md");

    let rollup_args = Args::parse(
        [
            "--artifacts",
            root.to_str().unwrap(),
            "--plan",
            plan_path.to_str().unwrap(),
            "--environments",
            environments.to_str().unwrap(),
            "--out",
            results.to_str().unwrap(),
            "--summary",
            summary.to_str().unwrap(),
        ]
        .into_iter()
        .chain(rollup_extra.iter().copied())
        .map(str::to_owned),
    )
    .unwrap();
    let rolled = cmd_rollup(&rollup_args);
    if rolled.is_err() {
        return (rolled, None, String::new());
    }
    let verdict_args = Args::parse(
        [
            "--results",
            results.to_str().unwrap(),
            "--baseline",
            baseline.to_str().unwrap(),
            "--producers",
            "skipped",
            "--summary",
            summary.to_str().unwrap(),
        ]
        .into_iter()
        .map(str::to_owned),
    )
    .unwrap();
    let verdict = cmd_verdict(&verdict_args).unwrap();
    (rolled, Some(verdict), fs::read_to_string(&summary).unwrap_or_default())
}

fn nightly_plan(cells: Vec<serde_json::Value>) -> serde_json::Value {
    json!({
        "schema_version": PLAN_SCHEMA_VERSION,
        "head": FIXTURE_HEAD,
        "packages": [{"package": "claudine"}],
        "cells": cells,
    })
}

fn reused_windows_cell() -> serde_json::Value {
    plan_cell_json("claudine", "windows-latest", "L1", true)
}

fn refusal_of(plan: &serde_json::Value, temp: &TempDir) -> String {
    let (rolled, _, _) = audit_plan(temp, plan, &[], &[]);
    format!("{:#}", rolled.expect_err("the plan's reused proof is refused"))
}

#[test]
fn an_all_reused_plan_is_judged_and_accounts_for_every_reused_cell() {
    let temp = TempDir::new("all-reused");
    let plan = nightly_plan(vec![
        reused_windows_cell(),
        plan_cell_json("claudine", "wsl2", "L1", true),
    ]);
    let (rolled, verdict, summary) = audit_plan(&temp, &plan, &[], &[]);
    assert_eq!(0, rolled.unwrap(), "{summary}");
    assert_eq!(Some(0), verdict, "{summary}");
    let results = load_rollup(&temp.path().join("results.json")).unwrap();
    assert_eq!(2, results.cells.len());
    assert_eq!(2, results.accepted_evidence.len());
    assert!(results.cells.iter().all(|cell| cell.state == CellState::Pass
        && cell.origin.is_reused()
        && cell.completion.is_none()));
}

#[test]
fn a_gap_only_plan_is_judged_without_an_execution_row() {
    let temp = TempDir::new("gap-only");
    let plan = nightly_plan(vec![accepted_gap_cell_json(true, "2999-01-01")]);
    let (rolled, verdict, summary) = audit_plan(&temp, &plan, &[], &[]);
    assert_eq!(0, rolled.unwrap(), "{summary}");
    assert_eq!(Some(0), verdict, "{summary}");
    let results = load_rollup(&temp.path().join("results.json")).unwrap();
    assert_eq!(1, results.cells.len());
    assert_eq!(CellState::AcceptedGap, results.cells[0].state);
}

#[test]
fn a_plan_with_no_cells_rolls_up_cleanly() {
    let temp = TempDir::new("no-cells");
    let plan = json!({"schema_version": PLAN_SCHEMA_VERSION, "packages": [], "cells": []});
    let (rolled, verdict, summary) = audit_plan(&temp, &plan, &[], &[]);
    assert_eq!(0, rolled.unwrap(), "{summary}");
    assert_eq!(Some(0), verdict, "{summary}");
}

/// A reused cell runs no job, so nothing can report its companions. A
/// maintenance attachment's outcome is part of the accepted result; an
/// ordinary companion's is not, so it is still owed.
#[test]
fn a_reused_result_answers_for_its_maintenance_checks_and_no_other_companion() {
    let companion = |name: &str, maintenance: bool| {
        let mut companion = json!({"name": name, "recipe": "run it", "environment": "macos-latest", "counts": null});
        if maintenance {
            companion["maintenance"] = json!({"cases": ["one"], "inputs": ["scripts/sweep.sh"]});
        }
        companion
    };
    let rolled = |outcome: &str, companions: Vec<serde_json::Value>| {
        let mut cell = plan_cell_json("claudine", "macos-latest", "L1", true);
        cell["evidence"] = receipt_evidence("claudine", "L1", outcome, 3, u32::from(outcome == "fail"));
        cell["companions"] = json!(companions);
        let expected = plan_expected_cells(&plan_of(vec![cell])).expect("the current plan generation");
        only_cell(classify_simple(&expected, &[]))
    };

    let covered = rolled("pass", vec![companion("sweep", true)]);
    assert_eq!(covered.state, CellState::Pass, "{:#?}", covered.reasons);
    let reported: Vec<_> = covered.companions.iter().map(|one| (one.suite.as_str(), one.outcome.as_str())).collect();
    assert_eq!(reported, [("sweep", "reused")]);

    assert_eq!(rolled("fail", vec![companion("sweep", true)]).state, CellState::Fail);

    let owed = rolled("pass", vec![companion("sweep", true), companion("frontend", false)]);
    assert_eq!(owed.state, CellState::Fail);
    let reasons = owed.reasons.join("\n");
    assert!(reasons.contains("[frontend]") && !reasons.contains("sweep"), "{reasons}");
}

/// A completion record in the artifacts for a cell the plan reused is not this
/// run's proof of it: it neither satisfies the cell nor is counted as the cell's
/// execution, and it is refused as unplanned evidence.
#[test]
fn a_completion_record_from_another_run_never_counts_for_a_reused_cell() {
    let temp = TempDir::new("reused-stale-completion");
    let stale = completion_record(json!({"environment": "windows-latest", "run": 1})).to_string();
    let plan = nightly_plan(vec![reused_windows_cell()]);
    let (rolled, verdict, summary) = audit_plan(
        &temp,
        &plan,
        &[("completion-claudine-L1-windows-latest", stale)],
        &["--run-id", "999"],
    );
    assert_eq!(0, rolled.unwrap(), "{summary}");
    assert_eq!(Some(EXIT_BLOCKED), verdict, "{summary}");
    assert_eq!(vec!["completion-unplanned".to_owned()], blocking_rules(&summary));
    let results = load_rollup(&temp.path().join("results.json")).unwrap();
    let cell = &results.cells[0];
    assert!(cell.completion.is_none(), "a reused cell owes no completion of this run");
    assert!(cell.origin.is_reused(), "the cell must still read as reused");
    assert_eq!(1, results.accepted_evidence.len());
}

#[test]
fn a_reused_cell_without_evidence_is_refused_not_defaulted() {
    for evidence in [None, Some(json!(null))] {
        let temp = TempDir::new("reused-no-evidence");
        let mut cell = reused_windows_cell();
        match evidence {
            Some(value) => cell["evidence"] = value,
            None => {
                cell.as_object_mut().unwrap().remove("evidence");
            }
        }
        let error = refusal_of(&nightly_plan(vec![cell]), &temp);
        assert!(error.contains("claudine") && error.contains("evidence"), "{error}");
    }
}

#[rstest]
#[case::wrong_type_outcome(json!({"outcome": 7}))]
#[case::wrong_type_counts(json!({"counts": "3"}))]
#[case::wrong_type_failed_tests(json!({"failed_tests": "boom"}))]
#[case::wrong_type_duration(json!({"duration_s": "12"}))]
#[case::unknown_outcome(json!({"outcome": "maybe"}))]
#[case::pass_outcome_with_failing_counts(json!({"outcome": "pass", "counts": {"total": 3, "passed": 2, "failed": 1, "skipped": 0, "errored": 0}}))]
fn malformed_reused_evidence_is_refused_not_defaulted(#[case] damage: serde_json::Value) {
    let temp = TempDir::new("reused-malformed");
    let mut cell = reused_windows_cell();
    for (name, value) in damage.as_object().unwrap() {
        cell["evidence"][name] = value.clone();
    }
    refusal_of(&nightly_plan(vec![cell]), &temp);
}

/// A cell the plan reuses can only have been produced off this run.
#[rstest]
#[case::cell_origin_ci("origin", json!("ci"))]
#[case::cell_origin_none("origin", json!("none"))]
#[case::cell_state_pending("state", json!("pending"))]
fn a_reused_cell_cannot_claim_to_have_executed_in_this_run(
    #[case] field: &str,
    #[case] value: serde_json::Value,
) {
    let temp = TempDir::new("reused-claims-execution");
    let mut cell = reused_windows_cell();
    cell[field] = value;
    let error = refusal_of(&nightly_plan(vec![cell]), &temp);
    assert!(error.contains("reused") && error.contains("claudine"), "{error}");
}

#[test]
fn evidence_naming_a_ci_origin_cannot_back_a_reused_cell() {
    let temp = TempDir::new("reused-ci-evidence");
    let mut cell = reused_windows_cell();
    cell["evidence"]["origin"] = json!("ci");
    let error = refusal_of(&nightly_plan(vec![cell]), &temp);
    assert!(error.contains("reused") && error.contains("origin"), "{error}");
}

#[test]
fn a_version_one_whole_environment_acceptance_still_reads_as_reused() {
    let temp = TempDir::new("reused-v1");
    let mut cell = reused_windows_cell();
    cell["evidence"] = json!({"origin": "local", "evidence": "refs/notes/ci-local/windows-latest"});
    let (rolled, verdict, summary) = audit_plan(&temp, &nightly_plan(vec![cell]), &[], &[]);
    assert_eq!(0, rolled.unwrap(), "{summary}");
    assert_eq!(Some(0), verdict, "{summary}");
}

#[test]
fn an_evidence_store_locator_is_rendered_with_its_revision() {
    let temp = TempDir::new("reused-r2");
    let locator = "r2:rb/main/claudine/windows-latest/L1/0123abcd.json#obs-1";
    let mut cell = reused_windows_cell();
    cell["evidence"]["evidence"] = json!({
        "ref": locator,
        "commit": "f".repeat(40),
        "host": null,
        "observation": "obs-1",
        "revision": "rev-7",
    });
    let (rolled, verdict, summary) = audit_plan(&temp, &nightly_plan(vec![cell]), &[], &[]);
    assert_eq!(0, rolled.unwrap(), "{summary}");
    assert_eq!(Some(0), verdict, "{summary}");
    let results = load_rollup(&temp.path().join("results.json")).unwrap();
    let evidence = results.cells[0].evidence.clone().expect("the reused cell keeps its link");
    assert_eq!(locator, evidence.reference);
    assert_eq!("rev-7", evidence.revision);
    let markdown = render_grid(&results);
    assert!(markdown.contains(&format!("`{locator} (revision rev-7)`")), "{markdown}");
}

#[test]
fn an_evidence_store_locator_still_needs_off_run_proof() {
    let temp = TempDir::new("reused-r2-ci");
    let mut cell = reused_windows_cell();
    cell["evidence"]["origin"] = json!("ci");
    cell["evidence"]["evidence"]["ref"] = json!("r2:rb/main/claudine/windows-latest/L1/0123abcd.json#obs-1");
    let error = refusal_of(&nightly_plan(vec![cell]), &temp);
    assert!(error.contains("not produced off this run"), "{error}");
}

fn anchored_plan_text(anchors: Option<serde_json::Value>) -> ResolvedPlan {
    let mut document = json!({
        "schema_version": PLAN_SCHEMA_VERSION,
        "change_inventory": serde_json::from_str::<serde_json::Value>(
            change_inventory::FIXTURE_INVENTORY
        ).unwrap(),
        "source_packages": ["claudine"],
        "reverse_dependencies": [],
        "packages": [],
        "cells": [],
    });
    if let Some(anchors) = anchors {
        document["coverage_anchors"] = anchors;
    }
    serde_json::from_value(document).expect("the plan parses")
}

#[test]
fn the_summary_lists_coverage_anchors_only_when_the_plan_has_them() {
    let sha = "0123456789abcdef0123456789abcdef01234567";
    let anchors = json!([
        {
            "environment": "windows-latest", "mode": "incremental", "anchor": sha,
            "reason": "certified-ancestor",
            "source": {"kind": "nightly-certified", "run_id": 42, "head": sha},
            "policy_delta": [{"package": "claudine", "gate": "L1"}],
            "inherited_cells": [
                {"package": "a", "gate": "L1"}, {"package": "b", "gate": "L1"}
            ],
            "reopened_cells": [{"package": "c", "gate": "L1"}],
        },
        {
            "environment": "wsl2", "mode": "full", "anchor": null,
            "reason": "bootstrap-no-run",
            "source": {"kind": "none", "run_id": null, "head": null},
            "policy_delta": [], "inherited_cells": [], "reopened_cells": [],
        },
    ]);
    let with = render_report(Some(&anchored_plan_text(Some(anchors))), &[]);
    assert!(with.contains("## Coverage anchors"), "{with}");
    assert!(
        with.contains("| windows-latest | incremental | certified-ancestor | `0123456` | 1 | 2 | 1 |"),
        "{with}"
    );
    assert!(with.contains("| wsl2 | full | bootstrap-no-run | none | 0 | 0 | 0 |"), "{with}");

    let without = render_report(Some(&anchored_plan_text(None)), &[]);
    assert!(!without.contains("Coverage anchors"), "{without}");
}

#[test]
fn a_plan_with_coverage_anchors_still_rolls_up() {
    let temp = TempDir::new("anchored-rollup");
    let mut plan = nightly_plan(vec![reused_windows_cell()]);
    plan["coverage_anchors"] = json!([]);
    let (rolled, verdict, summary) = audit_plan(&temp, &plan, &[], &[]);
    assert_eq!(0, rolled.unwrap(), "{summary}");
    assert_eq!(Some(0), verdict, "{summary}");
}

#[test]
fn an_omitted_known_failure_keeps_the_area_audit_red() {
    let temp = TempDir::new("known-failure");
    let mut cell = reused_windows_cell();
    cell["execution"] = json!("omit");
    cell["state"] = json!("known-failure");
    cell["failure_reason"] = json!("an unsuperseded verified failure");
    cell["evidence"]["outcome"] = json!("fail");
    cell["evidence"]["evidence"] = json!({"ref": "r2:rb/main/cell#id","revision":"rb/revisions/cell/record.json"});
    let plan = nightly_plan(vec![cell]);
    let (rolled, verdict, summary) = audit_plan(&temp, &plan, &[], &[]);
    assert_eq!(EXIT_BLOCKED, rolled.unwrap(), "{summary}");
    assert_eq!(Some(EXIT_BLOCKED), verdict, "{summary}");
    assert!(summary.contains("an unsuperseded verified failure"), "{summary}");
}

// ---------------------------------------------------------------------------
// Plan generations: each readable version, through one strict loader
// ---------------------------------------------------------------------------

const REPORTING_FIXTURE: &str = include_str!("ci/fixtures/resolved-plan/plan-v11-reporting.json");
const PLAIN_FIXTURE: &str = include_str!("ci/fixtures/pre-push/plans/plan-wsl-executing.json");
/// The last writer's reporting plan, still carrying the retired
/// `archive_guard`: the old-generation refusal control.
const OLD_REPORTING_FIXTURE: &str = include_str!("ci/fixtures/resolved-plan/plan-v9-reporting.json");

/// `load_plan` over `text` written to a temporary file; the error names it.
fn load_plan_text(temp: &TempDir, text: &str) -> (PathBuf, Result<ResolvedPlan>) {
    let path = temp.path().join("resolved-plan.json");
    fs::write(&path, text).unwrap();
    let loaded = load_plan(&path);
    (path, loaded)
}

fn edited_plan(text: &str, edit: impl FnOnce(&mut serde_json::Map<String, serde_json::Value>)) -> String {
    let mut value: serde_json::Value = serde_json::from_str(text).unwrap();
    edit(value.as_object_mut().unwrap());
    value.to_string()
}

#[test]
fn both_readable_plan_generations_load_and_audit() {
    let temp = TempDir::new("plan-generations");
    // No field this audit reads differs between the generations, so the same
    // bodies relabeled are plans of each.
    for (text, version) in [
        (REPORTING_FIXTURE, PREDECESSOR_REPORTING_PLAN_SCHEMA_VERSION),
        (PLAIN_FIXTURE, PREDECESSOR_PLAN_SCHEMA_VERSION),
        (REPORTING_FIXTURE, REPORTING_PLAN_SCHEMA_VERSION),
        (PLAIN_FIXTURE, PLAN_SCHEMA_VERSION),
    ] {
        let text = edited_plan(text, |root| drop(root.insert("schema_version".to_owned(), json!(version))));
        let (_, loaded) = load_plan_text(&temp, &text);
        let plan = loaded.expect("a readable generation loads");
        assert_eq!(plan.schema_version, version);
        assert!(plan_expected_cells(&plan).is_ok());
    }
    assert_eq!((PLAN_SCHEMA_VERSION, REPORTING_PLAN_SCHEMA_VERSION), (14, 15));
    assert_eq!(READABLE_PLAN_SCHEMA_VERSIONS, [10, 11, 12, 13, 14, 15]);
}

#[test]
fn the_reporting_arrays_follow_the_plan_generation() {
    let temp = TempDir::new("plan-arrays");
    for name in REPORTING_PLAN_FIELDS {
        let missing = edited_plan(REPORTING_FIXTURE, |root| drop(root.remove(name)));
        let (path, loaded) = load_plan_text(&temp, &missing);
        let error = format!("{:#}", loaded.expect_err("a version 11 plan carries every array"));
        assert!(error.contains(&path.display().to_string()) && error.contains(name), "{error}");

        let null = edited_plan(REPORTING_FIXTURE, |root| drop(root.insert(name.to_owned(), serde_json::Value::Null)));
        assert!(load_plan_text(&temp, &null).1.is_err(), "{name}: null is not a list");

        let older = edited_plan(PLAIN_FIXTURE, |root| drop(root.insert(name.to_owned(), json!([]))));
        let (path, loaded) = load_plan_text(&temp, &older);
        let error = format!("{:#}", loaded.expect_err("an ordinary plan carries none"));
        assert!(error.contains(&path.display().to_string()) && error.contains("only in a version 15"), "{error}");
    }
}

/// Generations 8 and 9 carry the retired `archive_guard`. Each case below also
/// breaks a field [`ResolvedPlan`] deserializes, so a reader that interpreted
/// the shape first would report a serde error; the generation must win, in
/// `rollup` and `summarize` alike.
#[test]
fn an_old_plan_generation_is_refused_before_its_shape_is_read() {
    let temp = TempDir::new("plan-old-generation");
    assert!(OLD_REPORTING_FIXTURE.contains(r#""archive_guard""#));
    let reporting_v9 = edited_plan(OLD_REPORTING_FIXTURE, |root| drop(root.insert("cells".to_owned(), json!("cells"))));
    let plain_v8 = edited_plan(OLD_REPORTING_FIXTURE, |root| {
        root.insert("schema_version".to_owned(), json!(8));
        for name in REPORTING_PLAN_FIELDS {
            root.remove(name);
        }
        root.insert("packages".to_owned(), json!({"package": "a"}));
    });
    for (text, version) in [(reporting_v9, 9), (plain_v8, 8)] {
        let (path, loaded) = load_plan_text(&temp, &text);
        let error = format!("{:#}", loaded.expect_err("an old generation is refused"));
        assert!(
            error.contains(&format!("{}: schema_version is {version},", path.display()))
                && error.contains("ci-planner select")
                && !error.contains("invalid type"),
            "{error}"
        );

        let summary = temp.path().join("summary.md");
        let args = Args::parse(
            ["--plan", path.to_str().unwrap(), "--summary", summary.to_str().unwrap()].into_iter().map(str::to_owned),
        )
        .unwrap();
        let error = format!("{:#}", cmd_summarize(&args).expect_err("summarize refuses it too"));
        assert!(error.contains(&format!("schema_version is {version},")), "{error}");
    }
}

#[test]
fn a_plan_is_loaded_strictly_and_its_version_must_be_an_integer() {
    let temp = TempDir::new("plan-strict");
    let cases = [
        REPORTING_FIXTURE.replacen('{', r#"{"schema_version": 11,"#, 1),
        REPORTING_FIXTURE.replacen('{', r#"{"cells": [],"#, 1),
        REPORTING_FIXTURE.replacen('{', r#"{"packages": [],"#, 1),
        REPORTING_FIXTURE.replacen('{', r#"{"reporting_requirements": [],"#, 1),
        REPORTING_FIXTURE.replacen(r#""capabilities": {"#, r#""capabilities": {"tmux": true,"#, 1),
        format!("{REPORTING_FIXTURE}{{}}"),
        format!("{REPORTING_FIXTURE}garbage"),
        REPORTING_FIXTURE.replacen(r#""job_estimate": 8"#, r#""job_estimate": NaN"#, 1),
        format!("{},\n}}", REPORTING_FIXTURE.trim_end().strip_suffix('}').unwrap().trim_end()),
        format!("// plan\n{REPORTING_FIXTURE}"),
        REPORTING_FIXTURE.replacen(r#""schema_version": 11"#, r#""schema_version": "11""#, 1),
        REPORTING_FIXTURE.replacen(r#""schema_version": 11"#, r#""schema_version": 11.0"#, 1),
        REPORTING_FIXTURE.replacen(r#""schema_version": 11"#, r#""schema_version": true"#, 1),
        REPORTING_FIXTURE.replacen(r#""schema_version": 11"#, r#""schema_version": null"#, 1),
        REPORTING_FIXTURE.replacen(r#""schema_version": 11"#, r#""schema_version": 12"#, 1),
        edited_plan(REPORTING_FIXTURE, |root| drop(root.remove("schema_version"))),
    ];
    for text in cases {
        assert_ne!(text, REPORTING_FIXTURE);
        let (path, loaded) = load_plan_text(&temp, &text);
        let error = format!("{:#}", loaded.expect_err("refused"));
        assert!(error.contains(&path.display().to_string()), "{error}");
    }
    let (_, loaded) = load_plan_text(&temp, &format!(" \n{REPORTING_FIXTURE}\n "));
    loaded.expect("JSON whitespace is valid");
}

#[test]
fn summarize_reads_a_version_11_plan_and_refuses_a_mislabeled_one() {
    let temp = TempDir::new("plan-summarize");
    let summarize = |text: &str| {
        let plan = temp.path().join("resolved-plan.json");
        fs::write(&plan, text).unwrap();
        let summary = temp.path().join("summary.md");
        let args = Args::parse(
            ["--plan", plan.to_str().unwrap(), "--summary", summary.to_str().unwrap()].into_iter().map(str::to_owned),
        )
        .unwrap();
        (plan, cmd_summarize(&args))
    };
    assert_eq!(summarize(REPORTING_FIXTURE).1.expect("renders"), 0);
    let (path, result) = summarize(&edited_plan(REPORTING_FIXTURE, |root| drop(root.remove("fresh_output_guards"))));
    let error = format!("{:#}", result.expect_err("refused"));
    assert!(error.contains(&format!("{}: fresh_output_guards", path.display())), "{error}");
}

// ---------------------------------------------------------------------------
// Typed known failures (`blocking_evidence`) and the coverage proof
// ---------------------------------------------------------------------------

const BLOCKING_REASON: &str = "a later qualifying failure on 0123abcd that no passing retry supersedes";
const BLOCKING_SOURCE: &str = "r2:rb/main/claudine/0123abcd.json#obs-1";

fn blocking_json(kind: &str) -> serde_json::Value {
    json!({
        "kind": kind,
        "reason": BLOCKING_REASON,
        "references": [{"identifier": "obs-1", "source": BLOCKING_SOURCE}],
    })
}

/// An omitted cell the planner's `--blocking-evidence` overlay made a known failure.
fn typed_known_failure_json(environment: &str, gate: &str) -> serde_json::Value {
    let mut cell = plan_cell_json("claudine", environment, gate, false);
    cell["execution"] = json!("omit");
    cell["origin"] = json!("local");
    cell["state"] = json!("known-failure");
    cell["failure_reason"] = json!(BLOCKING_REASON);
    cell["blocking_evidence"] = blocking_json("failure");
    cell
}

/// `rollup --out` then `verdict`, both judged with `baseline`; returns the
/// two exits, the verdict summary, and the results path.
fn judge_with_baseline(temp: &TempDir, plan: &serde_json::Value, baseline: &str) -> (i32, i32, String, PathBuf) {
    let artifacts = temp.path().join("ci-artifacts");
    fs::create_dir_all(&artifacts).unwrap();
    let plan_path = temp.path().join("resolved-plan.json");
    fs::write(&plan_path, plan.to_string()).unwrap();
    let environments = temp.path().join("environments.json");
    fs::write(&environments, json!({"schema_version": ENVIRONMENTS_SCHEMA_VERSION, "environments": []}).to_string())
        .unwrap();
    let baseline_path = temp.path().join("ci-baseline.toml");
    fs::write(&baseline_path, baseline).unwrap();
    let results = temp.path().join("results.json");
    let summary = temp.path().join("summary.md");
    let arguments = |pairs: &[(&str, &Path)]| {
        Args::parse(pairs.iter().flat_map(|(flag, path)| [format!("--{flag}"), path.to_str().unwrap().to_owned()]))
            .unwrap()
    };
    let rolled = cmd_rollup(&arguments(&[
        ("artifacts", &artifacts),
        ("plan", &plan_path),
        ("environments", &environments),
        ("baseline", &baseline_path),
        ("out", &results),
        ("summary", &summary),
    ]))
    .unwrap();
    let verdict = cmd_verdict(&arguments(&[("results", &results), ("baseline", &baseline_path), ("summary", &summary)]))
        .unwrap();
    (rolled, verdict, fs::read_to_string(&summary).unwrap_or_default(), results)
}

/// The proof beside `results`, read strictly: one JSON value with no duplicate
/// key, then the closed shape.
fn proof_beside(results: &Path) -> (String, CoverageProof) {
    let text = fs::read_to_string(results.with_file_name(COVERAGE_PROOF_FILE)).expect("the proof is written");
    let value = strict_json::load(text.as_bytes()).expect("the proof is strict JSON");
    (text, serde_json::from_value(value).expect("the proof has the closed shape"))
}

fn proof_cell<'a>(proof: &'a CoverageProof, environment: &str, gate: &str) -> &'a ProofCell {
    proof
        .cells
        .iter()
        .find(|cell| cell.environment == environment && cell.gate == gate)
        .expect("the plan cell has a proof row")
}

#[rstest]
#[case::test_cell("windows-latest", "L1")]
#[case::command_cell("ubuntu-latest", "check")]
fn a_typed_known_failure_rolls_up_failed_and_owes_no_producer(#[case] environment: &str, #[case] gate: &str) {
    let temp = TempDir::new(&format!("typed-known-failure-{gate}"));
    let baseline = "schema_version = 3\n";
    let plan = nightly_plan(vec![typed_known_failure_json(environment, gate)]);
    let (rolled, verdict, summary, results) = judge_with_baseline(&temp, &plan, baseline);
    assert_eq!((EXIT_BLOCKED, EXIT_BLOCKED), (rolled, verdict), "{summary}");
    assert_eq!(vec!["cell-failed".to_owned()], blocking_rules(&summary), "{summary}");
    assert!(summary.contains(BLOCKING_REASON), "{summary}");

    let rollup = load_rollup(&results).unwrap();
    let cell = &rollup.cells[0];
    assert_eq!(CellState::Fail, cell.state);
    assert!(cell.completion.is_none(), "a known failure launched no producer and owes no record");
    let evidence = cell.evidence.as_ref().expect("the failure cites its reference");
    assert_eq!((BLOCKING_SOURCE, BLOCKING_REASON), (evidence.reference.as_str(), evidence.measurements.as_str()));
    assert_eq!(Disposition::Failed, proof_beside(&results).1.cells[0].disposition);
}

#[test]
fn a_skip_baseline_cannot_excuse_a_typed_known_failure() {
    let temp = TempDir::new("typed-known-failure-baseline");
    let baseline = "schema_version = 3\n[[skip]]\npackage = \"claudine\"\nenvironment = \"windows-latest\"\n\
                    tier = \"L1\"\ntests = [\"claudine::a\"]\nowner = \"@o\"\nreason = \"r\"\nsource_run = \"1\"\n";
    let plan = nightly_plan(vec![typed_known_failure_json("windows-latest", "L1")]);
    let (_, verdict, summary, _) = judge_with_baseline(&temp, &plan, baseline);
    assert_eq!(EXIT_BLOCKED, verdict, "{summary}");
    assert!(blocking_rules(&summary).contains(&"cell-failed".to_owned()), "{summary}");
}

#[rstest]
#[case::failure_on_an_executing_cell("execute", "failure", None, "omits an off-run known-failure")]
#[case::conflict_on_an_omitted_cell("omit", "conflict", None, "does not execute")]
#[case::no_reference("omit", "failure", Some(("references", json!([]))), "cites no reference")]
#[case::repeated_reference("omit", "failure", Some(("references", json!([
    {"identifier": "obs-1", "source": BLOCKING_SOURCE}, {"identifier": "obs-1", "source": BLOCKING_SOURCE}
]))), "repeats reference")]
#[case::empty_reason("omit", "failure", Some(("reason", json!(""))), "empty reason")]
#[case::unknown_member("omit", "failure", Some(("rank", json!(0))), "unknown field `rank`")]
fn blocking_evidence_its_cell_cannot_carry_is_refused(
    #[case] execution: &str,
    #[case] kind: &str,
    #[case] edit: Option<(&str, serde_json::Value)>,
    #[case] fragment: &str,
) {
    let temp = TempDir::new("typed-known-failure-refused");
    let mut cell = typed_known_failure_json("windows-latest", "L1");
    if execution == "execute" {
        cell = plan_cell_json("claudine", "windows-latest", "L1", false);
    }
    cell["blocking_evidence"] = blocking_json(kind);
    if let Some((field, value)) = edit {
        cell["blocking_evidence"][field] = value;
    }
    let error = refusal_of(&nightly_plan(vec![cell]), &temp);
    assert!(error.contains(fragment), "{error}");
}

#[test]
fn a_null_disposition_and_a_doubly_proven_known_failure_are_refused() {
    let temp = TempDir::new("typed-known-failure-shape");
    let mut null = typed_known_failure_json("windows-latest", "L1");
    null["blocking_evidence"] = serde_json::Value::Null;
    let mut both = typed_known_failure_json("windows-latest", "L1");
    both["evidence"] = receipt_evidence("claudine", "L1", "fail", 2, 1);
    let mut drifted = typed_known_failure_json("windows-latest", "L1");
    drifted["failure_reason"] = json!("another reason");
    for (cell, fragment) in [
        (null, "invalid type: null"),
        (both, "both evidence and blocking_evidence"),
        (drifted, "does not match its blocking_evidence reason"),
    ] {
        let error = refusal_of(&nightly_plan(vec![cell]), &temp);
        assert!(error.contains(fragment), "{error}");
    }
}

#[test]
fn a_conflict_cell_still_executes_and_shows_its_context() {
    let temp = TempDir::new("typed-conflict");
    let fixture = completion_fixture(&temp, Some(completion_record(json!({}))), None);
    let mut plan: serde_json::Value = serde_json::from_str(&fs::read_to_string(&fixture.plan).unwrap()).unwrap();
    plan["cells"][0]["blocking_evidence"] = blocking_json("conflict");
    fs::write(&fixture.plan, plan.to_string()).unwrap();
    let (rolled, verdict, summary) = audit_of(&fixture, &temp, &[], &[]);
    assert_eq!((0, 0), (rolled, verdict), "a fresh, proven pass is this run's result: {summary}");
    let rollup = load_rollup(&temp.path().join("claudine-results.json")).unwrap();
    assert_eq!(CellState::Pass, rollup.cells[0].state);
    assert!(rollup.cells[0].reasons.iter().any(|reason| reason.contains(BLOCKING_REASON)), "{:?}", rollup.cells[0]);
}

/// The proof for the completion fixture's one executing L1 cell, after `edit`
/// adjusts the fixture; returns the verdict exit too.
fn completion_proof(
    tag: &str,
    completion: Option<serde_json::Value>,
    edit: impl FnOnce(&CompletionFixture, &mut serde_json::Value),
) -> (i32, CoverageProof) {
    let temp = TempDir::new(tag);
    let fixture = completion_fixture(&temp, completion, None);
    let mut plan: serde_json::Value = serde_json::from_str(&fs::read_to_string(&fixture.plan).unwrap()).unwrap();
    edit(&fixture, &mut plan);
    fs::write(&fixture.plan, plan.to_string()).unwrap();
    let baseline = fixture.baseline.to_str().unwrap().to_owned();
    let (_, verdict, _) = audit_of(&fixture, &temp, &["--baseline", &baseline], &[]);
    (verdict, proof_beside(&temp.path().join("claudine-results.json")).1)
}

#[test]
fn the_proof_marks_a_proven_cell_and_is_a_strict_round_trip() {
    let temp = TempDir::new("proof-proven");
    let fixture = completion_fixture(&temp, Some(completion_record(json!({}))), None);
    let baseline = fixture.baseline.to_str().unwrap().to_owned();
    let (_, verdict, _) = audit_of(&fixture, &temp, &["--baseline", &baseline], &[]);
    assert_eq!(0, verdict);
    let (text, proof) = proof_beside(&temp.path().join("claudine-results.json"));
    assert_eq!(serde_json::to_string_pretty(&proof).unwrap(), text, "the file is exactly the typed document");
    assert_eq!((COVERAGE_PROOF_KIND, 1), (proof.kind.as_str(), proof.schema_version));
    assert_eq!(
        vec![ProofCell {
            package: "claudine".into(),
            environment: "ubuntu-latest".into(),
            gate: "L1".into(),
            disposition: Disposition::Proven,
            findings: Vec::new(),
        }],
        proof.cells
    );
    assert!(proof.global_findings.is_empty(), "{proof:?}");
}

#[test]
fn the_proof_is_written_when_the_verdict_fails_on_a_missing_completion() {
    let (verdict, proof) = completion_proof("proof-no-completion", None, |_, _| {});
    assert_eq!(EXIT_BLOCKED, verdict);
    let cell = proof_cell(&proof, "ubuntu-latest", "L1");
    assert_eq!((Disposition::Unproved, vec!["completion-unproven".to_owned()]), (cell.disposition, cell.findings.clone()));
}

#[test]
fn unexpected_evidence_invalidates_the_slice_globally() {
    let (verdict, proof) = completion_proof("proof-unplanned", Some(completion_record(json!({}))), |fixture, _| {
        write_completion(
            &fixture.artifacts,
            "completion-claudine-L1-macos-latest",
            &completion_record(json!({ "environment": "macos-latest" })).to_string(),
        );
    });
    assert_eq!(EXIT_BLOCKED, verdict);
    assert_eq!(vec!["completion-unplanned".to_owned()], proof.global_findings);
    assert_eq!(Disposition::Proven, proof_cell(&proof, "ubuntu-latest", "L1").disposition);
}

#[test]
fn a_genuine_failure_is_failed() {
    let (verdict, proof) = completion_proof("proof-failure", None, |fixture, _| {
        let report = fixture.artifacts.join("junit-claudine-L1-ubuntu-latest").join("L1").join("claudine.xml");
        fs::write(report, junit("claudine", &format!("{}{}", passing_case("claudine::a"), failing_case("claudine::b"))))
            .unwrap();
    });
    assert_eq!(EXIT_BLOCKED, verdict);
    let cell = proof_cell(&proof, "ubuntu-latest", "L1");
    assert_eq!((Disposition::Failed, vec!["cell-failed".to_owned()]), (cell.disposition, cell.findings.clone()));
}

#[test]
fn a_narrowed_l1_never_claims_the_whole_cell() {
    let (verdict, proof) = completion_proof("proof-narrowed", Some(completion_record(json!({}))), |_, plan| {
        plan["cells"][0]["test_filter"] = json!("test(=claudine::a)");
    });
    assert_eq!(0, verdict);
    assert_eq!(Disposition::ProvenNarrowed, proof_cell(&proof, "ubuntu-latest", "L1").disposition);
}

/// The proof reads the filter's presence alone, so neither the tier nor the
/// reason can turn a narrowed pass into a whole one.
#[rstest]
fn a_narrowed_pass_of_any_tier_and_kind_never_claims_the_whole_cell(
    #[values("L1", "L2", "browser")] gate: &str,
    #[values("test-input", "test-code")] kind: &str,
) {
    let key = cell_key("pkg", "ubuntu-latest", Tier::parse(gate));
    let cell = Cell { state: CellState::Pass, scheduled: true, ..blank_cell(key.clone()) };
    let empty = Baseline { schema_version: BASELINE_SCHEMA_VERSION, skip: Vec::new() };
    let plan = narrowed_plan(gate, json!({"test_filter": "test(=a)", "filter_kind": kind}), json!([]));
    let narrowed: BTreeSet<CellKey> =
        plan.cells.iter().filter(|cell| cell.test_filter.is_some()).map(|_| key.clone()).collect();
    let rollup = rollup_of(vec![cell], &["pkg"]);
    let disposition = |narrowed: &BTreeSet<CellKey>| {
        coverage_proof(&rollup, &empty, None, std::slice::from_ref(&key), narrowed, Vec::new()).cells[0].disposition
    };
    assert_eq!(Disposition::ProvenNarrowed, disposition(&narrowed));
    assert_eq!(Disposition::Proven, disposition(&BTreeSet::new()), "the control");
}

/// `pkg` on Linux in `gate`, with `members` merged into its cell, beside the
/// plan's `reductions`.
fn narrowed_plan(gate: &str, members: serde_json::Value, reductions: serde_json::Value) -> ResolvedPlan {
    let mut cell = json!({
        "package": "pkg", "area": "pkgs", "environment": "ubuntu-latest", "gate": gate,
        "execution": "execute", "origin": "ci", "state": "pending",
    });
    cell.as_object_mut().unwrap().extend(members.as_object().unwrap().clone());
    let plan = json!({
        "schema_version": PLAN_SCHEMA_VERSION,
        "packages": [{"package": "pkg", "area": "pkgs"}, {"package": "gone", "area": "others"}],
        "cells": [cell],
        "reductions": reductions,
    });
    serde_json::from_str(&plan.to_string()).expect("the plan parses")
}

#[test]
fn the_report_names_a_narrowed_cells_kind_tests_and_reason() {
    let selectors = json!([
        {"binary_id": "pkg::l2", "match": "binary"},
        {"binary_id": "pkg::other", "match": "exact", "test": "one"},
        {"binary_id": "pkg::other", "match": "family", "test": "many|cases"},
    ]);
    let reductions = json!([{
        "package": "pkg", "environment": "ubuntu-latest", "gate": "L2", "state": "filtered",
        "reasons": ["only test code changed", "tests/other.rs"],
    }]);
    let plan = narrowed_plan(
        "L2",
        json!({"test_filter": "test(=one)", "filter_kind": "test-code", "selectors": selectors}),
        reductions,
    );
    let markdown = render_report(Some(&plan), &[]);
    assert!(
        markdown.contains(
            "| `pkg/ubuntu-latest/L2` | `test-code`: only the tests that use changed test code | every test in `pkg::l2`<br>\
             `pkg::other` `one`<br>`pkg::other` `many\\|cases` and its cases | only test code changed; tests/other.rs |"
        ),
        "{markdown}"
    );
}

/// A plan from before the kind and the selectors existed says as much as it
/// can: its filter, and the one reason a filter could then have.
#[test]
fn the_report_reads_a_filter_without_kind_or_selectors_as_changed_input() {
    let plan = narrowed_plan("L1", json!({"test_filter": "test(=one)"}), json!([]));
    let markdown = render_report(Some(&plan), &[]);
    assert!(
        markdown.contains(
            "| `pkg/ubuntu-latest/L1` | `test-input`: only the tests that read a changed file | `test(=one)` | not recorded |"
        ),
        "{markdown}"
    );
}

#[test]
fn the_report_names_a_tier_the_plan_left_out_though_no_cell_remains() {
    let reductions = json!([{
        "package": "gone", "environment": "ubuntu-latest", "gate": "browser", "state": "omitted",
        "reasons": ["no browser test can reach the change"],
    }]);
    let plan = narrowed_plan("L1", json!({}), reductions);
    let row = "| `gone/ubuntu-latest/browser` | left out: no test, build, or lint work was scheduled | none | \
               no browser test can reach the change |";
    assert!(render_report(Some(&plan), &[]).contains(row));
    assert!(render_partial_coverage(&plan, &["others".to_owned()]).contains(row), "its own area's audit names it");
    assert_eq!("", render_partial_coverage(&plan, &["pkgs".to_owned()]), "another area's audit does not");
}

#[test]
fn a_plan_that_narrows_nothing_adds_no_section() {
    let plan = narrowed_plan("L1", json!({}), json!([]));
    assert!(!render_report(Some(&plan), &[]).contains("narrowed"));
}

#[test]
fn a_long_selection_is_listed_in_part_and_counted() {
    let selectors: Vec<_> =
        (0..LISTED_SELECTORS + 3).map(|index| json!({"binary_id": "pkg::l1", "match": "exact", "test": format!("t{index:02}")})).collect();
    let plan = narrowed_plan(
        "L1",
        json!({"test_filter": "all()", "filter_kind": "test-code", "selectors": selectors}),
        json!([]),
    );
    let markdown = render_report(Some(&plan), &[]);
    assert!(markdown.contains("`t09`<br>and 3 more in `resolved-plan.json` |"), "{markdown}");
    assert!(!markdown.contains("`t10`"), "{markdown}");
}

/// A cell planned for a changed file alone narrows no ordinary cell, so its
/// reason is its own; one with both kinds has both in its reduction.
#[rstest]
#[case::test_input(
    "test-input",
    json!([]),
    "test input docs/a.md changed; runs only the 1 test unit(s) of pkg that read it",
)]
#[case::mixed(
    "test-code",
    json!([{
        "package": "pkg", "environment": "ubuntu-latest", "gate": "L1", "state": "filtered",
        "reasons": ["test t of pkg::l1 changed (tests/l1.rs:4)", "test input docs/a.md changed"],
    }]),
    "test t of pkg::l1 changed (tests/l1.rs:4); test input docs/a.md changed",
)]
fn the_report_says_why_a_changed_file_narrowed_a_cell(
    #[case] kind: &str,
    #[case] reductions: serde_json::Value,
    #[case] why: &str,
) {
    let reason = "test input docs/a.md changed; runs only the 1 test unit(s) of pkg that read it";
    let plan = narrowed_plan("L1", json!({"test_filter": "test(=a)", "filter_kind": kind, "selection_reason": reason}), reductions);
    let markdown = render_report(Some(&plan), &[]);
    assert!(markdown.contains(&format!("| `test(=a)` | {why} |")), "{markdown}");
}

#[test]
fn a_narrowed_cells_reason_and_tests_cannot_break_the_table() {
    let selectors = json!([{"binary_id": "pkg::l1", "match": "exact", "test": "a`b|<c>"}]);
    let reductions = json!([{
        "package": "pkg", "environment": "ubuntu-latest", "gate": "L1", "state": "filtered",
        "reasons": ["tests use `<T as Draw>::draw` | here"],
    }]);
    let plan = narrowed_plan("L1", json!({"test_filter": "x", "filter_kind": "test-code", "selectors": selectors}), reductions);
    let markdown = render_report(Some(&plan), &[]);
    let row = "| `pkg::l1` `` a`b\\|<c> `` | tests use \\`&lt;T as Draw&gt;::draw\\` \\| here |";
    assert!(markdown.contains(row), "{markdown}");
}

/// The rollup prints the section under its own area's grid.
#[test]
fn an_areas_audit_prints_what_was_narrowed() {
    let temp = TempDir::new("audit-narrowed");
    let fixture = completion_fixture(&temp, Some(completion_record(json!({}))), None);
    let mut plan: serde_json::Value = serde_json::from_str(&fs::read_to_string(&fixture.plan).unwrap()).unwrap();
    plan["cells"][0]["test_filter"] = json!("test(=claudine::a)");
    plan["cells"][0]["filter_kind"] = json!("test-code");
    fs::write(&fixture.plan, plan.to_string()).unwrap();
    let baseline = fixture.baseline.to_str().unwrap().to_owned();
    let (_, verdict, summary) = audit_of(&fixture, &temp, &["--baseline", &baseline], &[]);
    assert_eq!(0, verdict, "{summary}");
    assert!(summary.contains("| `claudine/ubuntu-latest/L1` | `test-code`"), "{summary}");
}

#[rstest]
#[case::kind_null("filter_kind", json!(null))]
#[case::kind_unknown("filter_kind", json!("Test-Code"))]
#[case::kind_number("filter_kind", json!(1))]
#[case::selectors_null("selectors", json!(null))]
#[case::selectors_scalar("selectors", json!("pkg::l1"))]
#[case::selector_match_unknown("selectors", json!([{"binary_id": "pkg::l1", "match": "prefix"}]))]
fn a_malformed_narrowing_is_refused(#[case] member: &str, #[case] value: serde_json::Value) {
    let temp = TempDir::new("narrowing-malformed");
    let mut cell = json!({
        "package": "pkg", "area": "pkgs", "environment": "ubuntu-latest", "gate": "L1",
        "execution": "execute", "origin": "ci", "state": "pending", "test_filter": "test(=a)",
    });
    cell[member] = value;
    let plan = json!({"schema_version": PLAN_SCHEMA_VERSION, "packages": [], "cells": [cell]});
    let (_, loaded) = load_plan_text(&temp, &plan.to_string());
    assert!(loaded.is_err(), "{member}");
}

#[rstest]
#[case::unexpired("2999-01-01", Disposition::AcceptedGap, "policy-gap-accepted")]
#[case::expired("2000-01-01", Disposition::Unproved, "policy-gap-expired")]
fn a_gap_is_accepted_only_while_unexpired(#[case] expiry: &str, #[case] disposition: Disposition, #[case] code: &str) {
    let temp = TempDir::new(&format!("proof-gap-{expiry}"));
    let mut plan = nightly_plan(vec![accepted_gap_cell_json(true, expiry)]);
    plan["packages"] = json!([{"package": "claudine-cli"}]);
    let (_, _, summary, results) = judge_with_baseline(&temp, &plan, "schema_version = 3\n");
    let (_, proof) = proof_beside(&results);
    let cell = proof_cell(&proof, "windows-latest", "L2");
    assert_eq!((disposition, vec![code.to_owned()]), (cell.disposition, cell.findings.clone()), "{summary}");
}

#[test]
fn exact_skip_exceptions_are_projected_from_the_skip_rules() {
    let key = cell_key("pkg", "ubuntu-latest", Tier::L1);
    let skipped = |completion: Option<Completion>| Cell {
        state: CellState::Pass,
        scheduled: true,
        skipped_tests: vec!["pkg::flaky".to_owned()],
        completion,
        ..blank_cell(key.clone())
    };
    let empty = Baseline { schema_version: BASELINE_SCHEMA_VERSION, skip: Vec::new() };
    let project = |cell: Cell| {
        let proof = coverage_proof(&rollup_of(vec![cell], &["pkg"]), &empty, None, std::slice::from_ref(&key), &BTreeSet::new(), Vec::new());
        let cell = proof.cells.into_iter().next().unwrap();
        (cell.disposition, cell.findings)
    };
    assert_eq!(
        (Disposition::Proven, vec!["skip-certified".to_owned()]),
        project(skipped(Some(Completion::default()))),
        "a skip its producer approved is reported, and the cell is proven"
    );
    assert_eq!((Disposition::Unproved, vec!["skip-new".to_owned()]), project(skipped(None)));
}

#[test]
fn the_proof_cannot_vouch_without_its_baseline() {
    let temp = TempDir::new("proof-no-baseline");
    let (rolled, _, _) = audit_plan(&temp, &nightly_plan(vec![reused_windows_cell()]), &[], &["--baseline", "absent.toml"]);
    assert_eq!(0, rolled.unwrap(), "the rollup's own exit is unchanged");
    let (_, proof) = proof_beside(&temp.path().join("results.json"));
    assert_eq!(vec!["baseline-unreadable".to_owned()], proof.global_findings);
    assert_eq!(Disposition::Proven, proof.cells[0].disposition);
}

// ---------------------------------------------------------------------------
// Maintenance attachments: the staged case report
//
// A cell whose companion carries a `maintenance` attachment is proven only
// with the case results its runner staged at
// `companions/<gate>/<package>/companions.json`; a companion-only L1 runs no
// nextest, so it is judged by its own producer status and that report.
// ---------------------------------------------------------------------------

const CASE_REPORT: &str = "companions/L1/claudine/companions.json";

/// What one maintenance fixture stages.
struct MaintenanceSetup<'a> {
    /// A mixed cell (Cargo L1 plus the attachment) rather than a companion-only one.
    mixed: bool,
    /// The completion record's `reports`; `None` uploads no record.
    reports: Option<&'a [&'a str]>,
    /// Whether the stage artifact carries the case report.
    staged: bool,
    /// The sweep suite's outcome in the producer status.
    outcome: &'a str,
}

fn maintenance_fixture(temp: &TempDir, setup: &MaintenanceSetup<'_>) -> CompletionFixture {
    let fixture = completion_fixture(temp, None, None);
    let artifacts = &fixture.artifacts;
    let junit_dir = artifacts.join("junit-claudine-L1-ubuntu-latest");
    if !setup.mixed {
        // A companion-only L1 stages no nextest report and no manifest.
        fs::remove_dir_all(&junit_dir).unwrap();
        fs::create_dir_all(&junit_dir).unwrap();
    }
    let sweep = json!({
        "outcome": setup.outcome,
        "duration_s": 0.4,
        "cell": "claudine/ubuntu-latest/L1",
        "identity": "0".repeat(64),
        "counts": {"total": 2, "passed": if setup.outcome == "success" { 2 } else { 1 },
                   "failed": if setup.outcome == "success" { 0 } else { 1 }, "skipped": 0, "errored": 0},
        "cases": {"space_above_floor": {"outcome": "pass", "duration_s": 0.2},
                  "space_below_floor": {"outcome": if setup.outcome == "success" { "pass" } else { "fail" }, "duration_s": 0.2}},
    });
    if setup.staged {
        let report = join_relative(&junit_dir, CASE_REPORT);
        fs::create_dir_all(report.parent().unwrap()).unwrap();
        fs::write(&report, json!({ "sweep": sweep }).to_string()).unwrap();
    }
    write_status(
        artifacts,
        "claudine",
        "L1",
        "ubuntu-latest",
        &json!({
            "package": "claudine", "job": "L1", "result": "success",
            "environment": "ubuntu-latest", "companions": { "sweep": sweep },
        })
        .to_string(),
    );

    let mut cell = plan_cell_json("claudine", "ubuntu-latest", "L1", false);
    cell["companions"] = json!([{
        "name": "sweep", "recipe": "bash scripts/sweep-tests.sh", "environment": "ubuntu-latest",
        "counts": null, "counts_reason": "a maintenance suite reports one result per listed case",
        "maintenance": {"cases": ["space_above_floor", "space_below_floor"],
                        "inputs": ["scripts/sweep-tests.sh", "scripts/sweep.sh"]},
    }]);
    if !setup.mixed {
        cell["companions_only"] = json!(true);
        cell["target_kinds"] = json!([]);
        cell["compile_coverage_from"] = json!("");
    }
    fs::write(
        &fixture.plan,
        json!({
            "schema_version": PLAN_SCHEMA_VERSION,
            "head": FIXTURE_HEAD,
            "packages": [{"package": "claudine"}],
            "cells": [cell],
        })
        .to_string(),
    )
    .unwrap();

    if let Some(reports) = setup.reports {
        let mut record = completion_record(json!({ "reports": reports }));
        if !setup.mixed {
            record.as_object_mut().unwrap().remove("nextest_version");
        }
        write_completion(artifacts, "completion-claudine-L1-ubuntu-latest", &record.to_string());
    }
    fixture
}

/// The rolled-up `claudine/ubuntu-latest/L1` cell, read back from the results.
fn rolled_cell(temp: &TempDir) -> serde_json::Value {
    let results: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(temp.path().join("claudine-results.json")).unwrap(),
    )
    .unwrap();
    results["cells"]
        .as_array()
        .unwrap()
        .iter()
        .find(|cell| cell["tier"] == "L1")
        .cloned()
        .expect("the L1 cell is reported")
}

#[test]
fn a_companion_only_l1_is_proven_by_its_own_status_and_staged_case_report() {
    let temp = TempDir::new("maintenance-companion-only");
    let fixture = maintenance_fixture(
        &temp,
        &MaintenanceSetup { mixed: false, reports: Some(&[CASE_REPORT]), staged: true, outcome: "success" },
    );
    let (rollup, verdict, summary) = audit_of(&fixture, &temp, &[], &[]);
    let cell = rolled_cell(&temp);
    assert_eq!((0, 0), (rollup, verdict), "{cell:#}\n{summary}");
    assert_eq!(cell["state"], "PASS", "{cell:#}");
    assert!(
        cell["completion"]["problems"].as_array().is_none_or(Vec::is_empty),
        "no nextest report is demanded of a companion-only L1: {cell:#}"
    );
    assert_eq!(cell["companions"][0]["counts"]["total"], 2, "case counts reach the companion summary");
    let rolled: Rollup = serde_json::from_str(
        &fs::read_to_string(temp.path().join("claudine-results.json")).unwrap(),
    )
    .unwrap();
    let report = render_environment_report(&[rolled]);
    let row = report
        .lines()
        .find(|line| line.starts_with("| ubuntu-latest |"))
        .unwrap_or_else(|| panic!("{report}"));
    assert_eq!(row.split('|').nth(4).map(str::trim), Some("2"), "the companion tests column: {report}");
}

#[test]
fn a_maintenance_completion_must_certify_its_uploaded_case_report() {
    let cases: [(&str, MaintenanceSetup<'_>, &str); 3] = [
        (
            "the record omits the staged report",
            MaintenanceSetup { mixed: false, reports: Some(&[]), staged: true, outcome: "success" },
            "does not certify the staged case report",
        ),
        (
            "the record cites a report nothing uploaded",
            MaintenanceSetup { mixed: false, reports: Some(&[CASE_REPORT]), staged: false, outcome: "success" },
            "which no uploaded artifact carries",
        ),
        (
            "a mixed cell's record names only its nextest report",
            MaintenanceSetup { mixed: true, reports: Some(&["L1/claudine.xml"]), staged: true, outcome: "success" },
            "does not certify the staged case report",
        ),
    ];
    for (label, setup, fragment) in cases {
        let temp = TempDir::new("maintenance-inventory");
        let fixture = maintenance_fixture(&temp, &setup);
        let (_, verdict, summary) = audit_of(&fixture, &temp, &[], &[]);
        let cell = rolled_cell(&temp);
        assert_eq!(EXIT_BLOCKED, verdict, "{label}: {summary}");
        let problems = cell["completion"]["problems"].to_string();
        assert!(problems.contains(fragment), "{label}: {problems}");
    }
}

#[test]
fn a_mixed_cell_is_proven_by_both_its_nextest_report_and_its_case_report() {
    let temp = TempDir::new("maintenance-mixed");
    let fixture = maintenance_fixture(
        &temp,
        &MaintenanceSetup {
            mixed: true,
            reports: Some(&["L1/claudine.xml", CASE_REPORT]),
            staged: true,
            outcome: "success",
        },
    );
    let (rollup, verdict, summary) = audit_of(&fixture, &temp, &[], &[]);
    assert_eq!((0, 0), (rollup, verdict), "{summary}");
    let cell = rolled_cell(&temp);
    assert_eq!(cell["state"], "PASS", "{cell:#}");
    assert_eq!(cell["counts"]["total"], 2, "the nextest half still reports its own tests");
}

#[test]
fn a_companion_only_l1_whose_cases_failed_or_never_reported_fails() {
    let temp = TempDir::new("maintenance-failed");
    let fixture = maintenance_fixture(
        &temp,
        &MaintenanceSetup { mixed: false, reports: Some(&[CASE_REPORT]), staged: true, outcome: "failure" },
    );
    let (_, verdict, _) = audit_of(&fixture, &temp, &[], &[]);
    let cell = rolled_cell(&temp);
    assert_eq!(EXIT_BLOCKED, verdict);
    assert_eq!(cell["state"], "FAIL", "{cell:#}");
    assert!(cell["reasons"].to_string().contains("sweep"), "{cell:#}");

    // No status at all: the cell is missing, never an L1 that lost its JUnit.
    let temp = TempDir::new("maintenance-no-status");
    let fixture = maintenance_fixture(
        &temp,
        &MaintenanceSetup { mixed: false, reports: Some(&[CASE_REPORT]), staged: true, outcome: "success" },
    );
    fs::remove_dir_all(fixture.artifacts.join("status-claudine-L1-ubuntu-latest")).unwrap();
    let (_, verdict, _) = audit_of(&fixture, &temp, &[], &[]);
    let cell = rolled_cell(&temp);
    assert_eq!(EXIT_BLOCKED, verdict);
    assert_eq!(cell["state"], "MISSING", "{cell:#}");
    assert!(cell["reasons"].to_string().contains("uploaded no producer status"), "{cell:#}");
}

#[path = "ci-rollup-advisory-tests.rs"]
mod advisory;

#[path = "ci-rollup-candidates-tests.rs"]
mod candidate_selections;
