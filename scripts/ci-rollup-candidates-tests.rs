//! `summarize`'s comparison of a candidate selection with the run's results.
//!
//! The document is the one `ci-planner`'s own test compares its writer's
//! output with, so the two cannot drift apart unnoticed.

use super::*;

const DOCUMENT: &str = include_str!("ci/fixtures/candidate-selection/candidate-selection.json");
const SHIPPED_LEDGER: &str = include_str!("../.github/ci/candidate-misses.toml");
const DIGEST: &str = "0000000000000000000000000000000000000000000000000000000000000000";
const RUN: &str = "19000000001";

const ENTRY: &str = r#"run = "19000000001"
package = "alpha"
environment = "ubuntu-latest"
gate = "L1"
binary = "alpha::l1"
test = "other::fails"
cause = "a trait object call the search cannot follow"
attributed = true
"#;

fn ledger(entry: &str) -> String {
    format!("schema_version = 1\n\n[[miss]]\n{entry}")
}

fn edited(edit: impl FnOnce(&mut serde_json::Value)) -> String {
    let mut value: serde_json::Value = serde_json::from_str(DOCUMENT).unwrap();
    edit(&mut value);
    value.to_string()
}

/// The reporting plan with one changed shipped package, `alpha`, planned on
/// Linux and macOS at L1, in the document's revision.
fn plan() -> serde_json::Value {
    let mut plan: serde_json::Value = serde_json::from_str(REPORTING_FIXTURE).unwrap();
    plan["head"] = serde_json::from_str::<serde_json::Value>(DOCUMENT).unwrap()["head"].clone();
    plan["source_packages"] = json!(["alpha"]);
    // The document also describes the tiers the reporting plan leaves out.
    let cell = |environment: &str, gate: &str| {
        let mut cell = plan["cells"].as_array().unwrap()[0].clone();
        cell["environment"] = json!(environment);
        cell["gate"] = json!(gate);
        cell["execution"] = json!("omit");
        cell["state"] = json!("accepted-gap");
        cell
    };
    let extra: Vec<_> = ["L2", "browser"]
        .iter()
        .flat_map(|gate| [cell("macos-latest", gate), cell("ubuntu-latest", gate)])
        .collect();
    plan["cells"].as_array_mut().unwrap().extend(extra);
    plan
}

fn result(environment: &str, state: CellState, failed: &[&str]) -> Cell {
    Cell {
        state,
        scheduled: true,
        failed_tests: failed.iter().map(|test| (*test).to_owned()).collect(),
        ..blank_cell(cell_key("alpha", environment, Tier::L1))
    }
}

fn slice(cells: Vec<Cell>) -> Rollup {
    Rollup { run_id: Some(RUN.to_owned()), ..rollup_of(cells, &["alpha"]) }
}

fn failing(failed: &[&str]) -> Vec<Rollup> {
    vec![slice(vec![result("macos-latest", CellState::Pass, &[]), result("ubuntu-latest", CellState::Fail, failed)])]
}

fn section(document: &str, plan: serde_json::Value, slices: &[Rollup], ledger: &str) -> String {
    let plan: ResolvedPlan = serde_json::from_value(plan).unwrap();
    let document = candidates::read_document(document.as_bytes(), &plan, DIGEST).unwrap();
    let ledger = candidates::parse_ledger(ledger.as_bytes());
    candidates::CandidateReport(Ok(candidates::compare(&plan, &document, slices, ledger))).render()
}

fn assert_has(report: &str, row: &str) {
    assert!(report.contains(row), "missing {row:?}:\n{report}");
}

// ---------------------------------------------------------------------------
// Each state
// ---------------------------------------------------------------------------

/// A shipped edit whose failures fall inside the candidates, only inside what
/// widening adds, and outside both.
#[test]
fn a_failed_test_is_placed_by_the_proposal_that_would_have_run_it() {
    let failed = ["alpha::l1::cases::halves", "alpha::tests::unit", "alpha::l1::other::fails"];
    let report = section(DOCUMENT, plan(), &failing(&failed), SHIPPED_LEDGER);
    for row in [
        "| inside candidates | alpha/ubuntu-latest/L1 | alpha::l1::cases::halves |  |",
        "| caught by widening | alpha/ubuntu-latest/L1 | alpha::tests::unit |  |",
        "| possible miss | alpha/ubuntu-latest/L1 | alpha::l1::other::fails | not reviewed |",
        "| confirmed miss | 0 | — |",
        "| possible miss | 1 | — |",
        "| caught by widening | 1 | — |",
        "| inside candidates | 1 | — |",
        "2 cell(s) were compared in full.",
    ] {
        assert_has(&report, row);
    }
}

#[test]
fn a_whole_tier_proposal_misses_nothing() {
    let document = edited(|value| {
        value["packages"][0]["tiers"][0]["whole_tier"] = json!(true);
        value["packages"][0]["tiers"][0]["selection"] = json!([]);
    });
    let report = section(&document, plan(), &failing(&["alpha::l1::other::fails"]), &ledger(ENTRY));
    assert_has(&report, "| caught by widening | alpha/ubuntu-latest/L1 | alpha::l1::other::fails |");
    assert_has(&report, "| confirmed miss | 0 |");
}

#[rstest]
#[case::the_function_itself("cases::halves", "inside candidates")]
#[case::one_of_its_cases("cases::halves::case_1", "inside candidates")]
#[case::a_name_it_begins("cases::halves_twice", "possible miss")]
fn a_family_covers_its_cases_and_nothing_that_merely_shares_its_spelling(#[case] test: &str, #[case] state: &str) {
    let document = edited(|value| value["packages"][0]["tiers"][0]["candidates"][0]["match"] = json!("family"));
    let identity = format!("alpha::l1::{test}");
    let report = section(&document, plan(), &failing(&[&identity]), SHIPPED_LEDGER);
    assert_has(&report, &format!("| {state} | alpha/ubuntu-latest/L1 | {} |", markdown_cell(&identity)));
}

/// A review speaks for exactly the failure it names.
#[rstest]
#[case::attributed("", "", "confirmed miss", "a trait object call the search cannot follow")]
#[case::not_the_change("attributed = true", "attributed = false", "possible miss", "reviewed, not caused by the change: a trait object call the search cannot follow")]
#[case::another_run(RUN, "19000000002", "possible miss", "not reviewed")]
#[case::another_environment("ubuntu-latest", "macos-latest", "possible miss", "not reviewed")]
#[case::another_tier("\"L1\"", "\"L2\"", "possible miss", "not reviewed")]
#[case::another_package("\"alpha\"", "\"gamma\"", "possible miss", "not reviewed")]
#[case::another_binary("alpha::l1", "alpha", "possible miss", "not reviewed")]
#[case::another_test("other::fails", "other::fail", "possible miss", "not reviewed")]
fn only_a_matching_review_confirms_a_miss(#[case] from: &str, #[case] to: &str, #[case] state: &str, #[case] note: &str) {
    let text = ledger(&ENTRY.replace(from, to));
    let report = section(DOCUMENT, plan(), &failing(&["alpha::l1::other::fails"]), &text);
    assert_has(&report, &format!("| {state} | alpha/ubuntu-latest/L1 | alpha::l1::other::fails | {note} |"));
}

/// Reviews confirm; without them every other answer stands.
#[test]
fn a_malformed_ledger_is_reported_and_withholds_only_the_confirmation() {
    let failed = ["alpha::l1::cases::halves", "alpha::l1::other::fails"];
    let report = section(DOCUMENT, plan(), &failing(&failed), &ledger(&ENTRY.replace("attributed", "atributed")));
    assert_has(&report, "The reviewed misses could not be read, so none is marked confirmed: ");
    assert_has(&report, "atributed");
    assert_has(&report, "| inside candidates | alpha/ubuntu-latest/L1 | alpha::l1::cases::halves |");
    assert_has(&report, "| possible miss | alpha/ubuntu-latest/L1 | alpha::l1::other::fails | not reviewed |");
}

#[test]
fn a_test_in_a_binary_the_search_does_not_know_is_not_a_miss() {
    let report = section(DOCUMENT, plan(), &failing(&["omega::l1::fails"]), SHIPPED_LEDGER);
    assert_has(&report, "| not comparable | alpha/ubuntu-latest/L1 | omega::l1::fails | it is in no test binary the search knows |");
    assert_has(&report, "| possible miss | 0 |");
}

#[rstest]
#[case::build_failure(CellState::Missing, None, "it produced no usable report, for example because its build failed")]
#[case::unsupported(CellState::PolicyGap, None, "its environment cannot run it (POLICY GAP)")]
#[case::nothing_ran(CellState::NothingToRun, None, "it ran no test")]
#[case::no_test_detail(CellState::Fail, None, "it failed without naming a failed test")]
#[case::unexecuted_test(CellState::Pass, Some("alpha::l1::late left no result"), "not every expected test left a result: alpha::l1::late left no result")]
fn a_cell_without_every_result_is_not_comparable(
    #[case] state: CellState,
    #[case] problem: Option<&str>,
    #[case] note: &str,
) {
    let mut linux = result("ubuntu-latest", state, &[]);
    linux.completion = problem.map(|problem| Completion { problems: vec![problem.to_owned()], ..Completion::default() });
    let slices = [slice(vec![result("macos-latest", CellState::Pass, &[]), linux])];
    let report = section(DOCUMENT, plan(), &slices, SHIPPED_LEDGER);
    assert_has(&report, &format!("| not comparable | alpha/ubuntu-latest/L1 | — | {note} |"));
    assert_has(&report, "1 cell(s) were compared in full.");
}

/// A test that failed is still evidence when another left no result.
#[test]
fn an_incomplete_cell_still_places_the_failures_it_has() {
    let mut linux = result("ubuntu-latest", CellState::Fail, &["alpha::l1::other::fails"]);
    linux.completion = Some(Completion { problems: vec!["one test is missing".to_owned()], ..Completion::default() });
    let report = section(DOCUMENT, plan(), &[slice(vec![linux])], SHIPPED_LEDGER);
    assert_has(&report, "| possible miss | alpha/ubuntu-latest/L1 | alpha::l1::other::fails | not reviewed |");
    assert_has(&report, "not every expected test left a result: one test is missing");
    assert_has(&report, "| not comparable | alpha/macos-latest/L1 | — | no result of it reached the report |");
    assert_has(&report, "0 cell(s) were compared in full.");
}

#[test]
fn a_cell_this_run_did_not_execute_is_not_comparable() {
    let mut plan = plan();
    plan["cells"][0]["execution"] = json!("reuse");
    plan["cells"][0]["state"] = json!("reused");
    let report = section(DOCUMENT, plan, &failing(&[]), SHIPPED_LEDGER);
    assert_has(&report, "| not comparable | alpha/macos-latest/L1 | — | this run did not execute it (reused) |");
}

#[test]
fn an_unavailable_package_is_named_with_its_reason_and_never_counts_as_a_miss() {
    let document = edited(|value| {
        value["packages"] = json!([{ "package": "alpha", "unavailable": "the search passed its 120 s budget" }]);
    });
    for (document, why) in [
        (document, "the search passed its 120 s budget"),
        (edited(|value| value["packages"] = json!([])), "the candidate selection does not describe it"),
    ] {
        let report = section(&document, plan(), &failing(&["alpha::l1::other::fails"]), SHIPPED_LEDGER);
        assert_has(&report, &format!("- unavailable for alpha: {why}"));
        assert_has(&report, "| possible miss | 0 |");
        assert_has(&report, "| not comparable | alpha/ubuntu-latest/L1 | alpha::l1::other::fails | its package could not be searched |");
        assert_has(&report, "0 cell(s) were compared in full.");
    }
}

#[test]
fn a_cell_the_document_leaves_out_is_not_comparable() {
    let document = edited(|value| value["packages"][0]["tiers"][0]["environments"] = json!(["macos-latest"]));
    let report = section(&document, plan(), &failing(&["alpha::l1::other::fails"]), SHIPPED_LEDGER);
    assert_has(&report, "| alpha::l1::other::fails | the candidate selection does not describe the cell |");
    assert_has(&report, "1 cell(s) were compared in full.");
}

#[test]
fn search_limits_are_listed_and_a_long_list_is_counted() {
    let document = edited(|value| value["packages"][0]["search_limits"] = json!(["a macro | hides calls"]));
    let failed: Vec<String> = (0..50).map(|n| format!("alpha::l1::other::t{n}")).collect();
    let failed: Vec<&str> = failed.iter().map(String::as_str).collect();
    let report = section(&document, plan(), &failing(&failed), SHIPPED_LEDGER);
    assert_has(&report, "- the search of alpha was limited: a macro \\| hides calls");
    assert_has(&report, "| possible miss | 50 |");
    assert_has(&report, " more.\n");
    assert_eq!(report.matches("\n| possible miss | alpha/").count(), 40, "{report}");
}

// ---------------------------------------------------------------------------
// The proposals
// ---------------------------------------------------------------------------

const PROPOSED: &str = "| alpha | L1 | macos-latest, ubuntu-latest | `alpha::l1` `cases::halves` | \
                        every test in `alpha`<br>`alpha::l1` `cases::halves` | \
                        every L1 test of alpha: no test of it was found that uses \\`half\\` (alpha/lib/src/lib.rs:8)<br>\
                        tests of alpha::l1 use \\`half\\` (alpha/lib/src/lib.rs:8) |";

fn passing() -> Vec<Rollup> {
    vec![slice(vec![result("macos-latest", CellState::Pass, &[]), result("ubuntu-latest", CellState::Pass, &[])])]
}

/// The proposal is the search's answer, so nothing the run did may hide it.
#[rstest]
#[case::every_test_passed(passing())]
#[case::a_candidate_failed(failing(&["alpha::l1::cases::halves"]))]
#[case::the_build_failed(vec![slice(vec![result("ubuntu-latest", CellState::Missing, &[])])])]
#[case::no_result_arrived(Vec::new())]
fn the_proposals_are_shown_whatever_the_run_did(#[case] slices: Vec<Rollup>) {
    let report = section(DOCUMENT, plan(), &slices, SHIPPED_LEDGER);
    assert_has(&report, PROPOSED);
    for tier in ["L2", "browser"] {
        let row = format!("| alpha | {tier} | macos-latest, ubuntu-latest | no test | no test | no change was found to reach this tier |");
        assert_has(&report, &row);
    }
}

#[test]
fn a_whole_tier_proposal_is_stated_with_its_reason() {
    let document = edited(|value| {
        let tier = &mut value["packages"][0]["tiers"][1];
        tier["whole_tier"] = json!(true);
        tier["reasons"] = json!(["the whole L2 tier: Cargo.toml changed, and only Rust code is searched"]);
    });
    let report = section(&document, plan(), &passing(), SHIPPED_LEDGER);
    assert_has(
        &report,
        "| no test | every L2 test (whole tier) | the whole L2 tier: Cargo.toml changed, and only Rust code is searched |",
    );
    assert_has(&report, "| possible miss | 0 |");
}

#[test]
fn the_proposals_name_their_plan_revision_and_artifact_before_the_comparison() {
    let report = section(DOCUMENT, plan(), &passing(), SHIPPED_LEDGER);
    let bound = format!(
        "### Proposed selections\n\nFor revision `f999a4cdcc962d8c153730b636afddc56d422017` and the plan with SHA-256 `{DIGEST}`. \
         The complete proposals are in `candidate-selection.json`, in this run's `ci-candidate-selection` artifact, which is kept for 3 days."
    );
    let at = |text: &str| report.find(text).unwrap_or_else(|| panic!("missing {text:?}:\n{report}"));
    assert!(at("reference(s) deep") < at(&bound), "{report}");
    assert!(at(&bound) < at(PROPOSED) && at(PROPOSED) < at("### Compared with this run's failures"), "{report}");
    assert!(at("### Compared with this run's failures") < at("| state | failed tests |"), "{report}");
}

/// The workflow uploads the document under these values, which
/// `test-toolkit`'s workflow contracts hold `ci.yml` to. Reading `ci.yml` here
/// would build this package for every edit of the workflow.
#[test]
fn the_named_artifact_is_the_one_the_workflow_uploads() {
    assert_eq!(
        (candidates::CANDIDATE_ARTIFACT, candidates::CANDIDATE_FILE, candidates::CANDIDATE_RETENTION_DAYS),
        ("ci-candidate-selection", "candidate-selection.json", 3)
    );
}

#[test]
fn one_unavailable_package_does_not_hide_anothers_proposals() {
    let mut plan = plan();
    plan["source_packages"] = json!(["alpha", "beta"]);
    let document = edited(|value| {
        value["packages"].as_array_mut().unwrap().push(json!({ "package": "beta", "unavailable": "the search ran out of time" }));
    });
    let report = section(&document, plan, &passing(), SHIPPED_LEDGER);
    assert_has(&report, "- unavailable for beta: the search ran out of time");
    assert_has(&report, PROPOSED);
    assert!(!report.contains("| beta |"), "{report}");
}

#[test]
fn a_search_that_answered_for_no_package_proposes_nothing() {
    let document = edited(|value| value["packages"] = json!([{ "package": "alpha", "unavailable": "no time" }]));
    let report = section(&document, plan(), &passing(), SHIPPED_LEDGER);
    assert_has(&report, "Nothing is proposed: no changed package could be searched.");
    assert!(!report.contains("tests the search named"), "{report}");
}

#[test]
fn a_change_to_no_shipped_package_is_one_sentence() {
    let mut plan = plan();
    plan["source_packages"] = json!([]);
    let report = section(&edited(|value| value["packages"] = json!([])), plan, &passing(), SHIPPED_LEDGER);
    assert_eq!(
        report,
        "## Candidate selections (advisory)\n\nNo package's shipped code changed, so no selection is proposed.\n\n"
    );
}

#[test]
fn long_proposals_are_listed_in_part_and_counted() {
    let tests: Vec<_> =
        (0..LISTED_SELECTORS + 3).map(|n| json!({ "binary_id": "alpha::l1", "match": "exact", "test": format!("t{n:02}") })).collect();
    let document = edited(|value| {
        value["packages"][0]["tiers"][0]["candidates"] = json!(tests);
        value["packages"][0]["tiers"][0]["selection"] = json!(tests);
    });
    let report = section(&document, plan(), &passing(), SHIPPED_LEDGER);
    assert_eq!(report.matches("`t09`<br>and 3 more in `candidate-selection.json` |").count(), 2, "{report}");
    assert!(!report.contains("`t10`"), "{report}");
}

#[test]
fn many_proposals_are_listed_in_part_and_counted() {
    let mut plan = plan();
    let cell = plan["cells"][0].clone();
    let names: Vec<String> = (0..45).map(|n| format!("pkg-{n:02}")).collect();
    plan["source_packages"] = json!(names);
    for name in &names {
        let mut cell = cell.clone();
        cell["package"] = json!(name);
        cell["environment"] = json!("ubuntu-latest");
        cell["gate"] = json!("L1");
        plan["cells"].as_array_mut().unwrap().push(cell);
    }
    let document = edited(|value| {
        let mut entry = value["packages"][0].clone();
        entry["tiers"] = json!([entry["tiers"][0]]);
        entry["tiers"][0]["environments"] = json!(["ubuntu-latest"]);
        let entries = names.iter().map(|name| {
            entry["package"] = json!(name);
            entry.clone()
        });
        value["packages"] = entries.collect();
    });
    let report = section(&document, plan, &[], SHIPPED_LEDGER);
    assert_eq!(report.matches("\n| pkg-").count(), 40, "{report}");
    assert_has(&report, "\nand 5 more in `candidate-selection.json`.\n");
}

#[test]
fn names_and_reasons_cannot_break_the_table() {
    let document = edited(|value| {
        let tier = &mut value["packages"][0]["tiers"][0];
        tier["candidates"][0]["test"] = json!("a`b|c");
        tier["selection"] = json!([{ "binary_id": "alpha|<x>", "match": "binary" }]);
        tier["reasons"] = json!(["uses `<T as Draw>` | in\ntwo lines"]);
    });
    let report = section(&document, plan(), &passing(), SHIPPED_LEDGER);
    assert_has(
        &report,
        "| `alpha::l1` `` a`b\\|c `` | every test in `alpha\\|<x>` | uses \\`&lt;T as Draw&gt;\\` \\| in two lines |",
    );
}

// ---------------------------------------------------------------------------
// The document's own refusals
// ---------------------------------------------------------------------------

#[rstest]
#[case::another_kind("/kind", json!("ci-evidence-advisory"), "/kind")]
#[case::another_version("/schema_version", json!(2), "/schema_version")]
#[case::another_plan("/plan_sha256", json!("1"), "/plan_sha256: names another plan")]
#[case::another_head("/head", json!("1"), "/head: names another revision")]
#[case::unknown_package("/packages/0/package", json!("gamma"), "/packages/0/package")]
#[case::package_type("/packages/0/package", json!(7), "invalid type")]
#[case::null_unavailable("/packages/0/unavailable", json!(null), "invalid type: null")]
#[case::both_shapes("/packages/0/unavailable", json!("why"), "must hold either")]
#[case::unknown_gate("/packages/0/tiers/0/gate", json!("lint"), "/packages/0/tiers/0/gate")]
#[case::unknown_cell("/packages/0/tiers/0/environments/1", json!("windows-latest"), "/packages/0/tiers/0/environments/1")]
#[case::repeated_cell("/packages/0/tiers/0/environments/1", json!("macos-latest"), "repeats an earlier cell")]
#[case::whole_and_selected("/packages/0/tiers/0/whole_tier", json!(true), "/packages/0/tiers/0/selection")]
#[case::binary_with_a_test("/packages/0/tiers/0/selection/0/test", json!("x"), "/packages/0/tiers/0/selection/0")]
#[case::unknown_match("/packages/0/tiers/0/candidates/0/match", json!("prefix"), "unknown variant")]
#[case::unknown_member("/extra", json!(1), "unknown field")]
fn a_document_that_does_not_describe_this_plan_is_refused(
    #[case] at: &str,
    #[case] value: serde_json::Value,
    #[case] expected: &str,
) {
    let document = edited(|document| {
        let (parent, key) = at.rsplit_once('/').unwrap();
        match document.pointer_mut(parent).unwrap() {
            serde_json::Value::Array(items) => items[key.parse::<usize>().unwrap()] = value,
            parent => parent[key] = value,
        }
    });
    let plan: ResolvedPlan = serde_json::from_value(plan()).unwrap();
    let problem = candidates::read_document(document.as_bytes(), &plan, DIGEST).unwrap_err();
    assert!(problem.contains(expected), "{problem}");
}

#[test]
fn a_package_described_twice_is_refused() {
    let document = edited(|value| {
        let again = value["packages"][0].clone();
        value["packages"].as_array_mut().unwrap().push(again);
    });
    let plan: ResolvedPlan = serde_json::from_value(plan()).unwrap();
    let problem = candidates::read_document(document.as_bytes(), &plan, DIGEST).unwrap_err();
    assert_eq!(problem, "/packages/1/package: repeats an earlier entry");
}

#[rstest]
#[case::duplicate_member("{\"kind\":\"candidate-selection\",\"kind\":\"candidate-selection\"}")]
#[case::trailing_content("{} {}")]
#[case::truncated("{")]
fn a_document_that_is_not_strict_json_is_refused(#[case] text: &str) {
    let plan: ResolvedPlan = serde_json::from_value(plan()).unwrap();
    candidates::read_document(text.as_bytes(), &plan, DIGEST).unwrap_err();
}

// ---------------------------------------------------------------------------
// The ledger's input matrix: one edit of the accepted control each
// ---------------------------------------------------------------------------

#[test]
fn the_control_ledger_and_the_shipped_ledger_are_accepted() {
    let entries = candidates::parse_ledger(ledger(ENTRY).as_bytes()).unwrap();
    assert_eq!((entries.len(), entries[0].test.as_str(), entries[0].attributed), (1, "other::fails", true));
    candidates::parse_ledger(SHIPPED_LEDGER.as_bytes()).expect("the shipped ledger reads");
}

#[rstest]
#[case::run("run")]
#[case::package("package")]
#[case::environment("environment")]
#[case::gate("gate")]
#[case::binary("binary")]
#[case::test("test")]
#[case::cause("cause")]
#[case::attributed("attributed")]
fn every_ledger_field_is_required_and_typed(#[case] field: &str) {
    let line = ENTRY.lines().find(|line| line.starts_with(&format!("{field} ="))).unwrap();
    let with = |text: &str| candidates::parse_ledger(ledger(&ENTRY.replace(line, text)).as_bytes()).unwrap_err();
    let absent = with("");
    assert!(absent.contains(&format!("missing field `{field}`")), "{absent}");
    let wrong = with(&format!("{field} = 7"));
    assert!(wrong.contains("invalid type") && wrong.contains(&format!("{field} = 7")), "{wrong}");
    if field != "attributed" {
        for empty in ["\"\"", "\"  \""] {
            let problem = with(&format!("{field} = {empty}"));
            assert!(problem.starts_with(&format!("miss[0].{field}: ")), "{problem}");
        }
    }
}

#[rstest]
#[case::miss_is_a_string("schema_version = 1\nmiss = \"x\"\n", "invalid type")]
#[case::miss_is_a_table("schema_version = 1\n[miss]\nrun = \"1\"\n", "invalid type")]
#[case::every_element_is_a_string("schema_version = 1\nmiss = [\"x\", \"y\"]\n", "invalid type")]
#[case::no_version("miss = []\n", "missing field `schema_version`")]
#[case::version_is_a_string("schema_version = \"1\"\n", "invalid type")]
#[case::newer_version("schema_version = 2\n", "schema_version: is 2; this tool reads 1")]
#[case::unknown_top_level("schema_version = 1\nmisses = []\n", "unknown field `misses`")]
#[case::duplicate_key("schema_version = 1\nschema_version = 1\n", "duplicate key")]
#[case::trailing_content("schema_version = 1 }\n", "line 1")]
#[case::empty("", "missing field `schema_version`")]
fn a_ledger_of_another_shape_is_refused(#[case] text: &str, #[case] expected: &str) {
    let problem = candidates::parse_ledger(text.as_bytes()).unwrap_err();
    assert!(problem.contains(expected), "{problem}");
}

#[test]
fn a_ledger_entry_is_refused_where_it_is_wrong() {
    let inline = |environment: &str| {
        format!("{{ run = \"1\", package = \"a\", environment = \"{environment}\", gate = \"L1\", binary = \"a\", test = \"t\", cause = \"c\", attributed = true }}")
    };
    for (text, expected) in [
        (ledger(&format!("{ENTRY}note = \"x\"\n")), "unknown field `note`"),
        (ledger(&ENTRY.replace("ubuntu-latest", "ubuntu")), "miss[0].environment: must be one of"),
        (ledger(&ENTRY.replace("\"L1\"", "\"lint\"")), "miss[0].gate: must be one of L1, L2, browser"),
        (format!("{}\n[[miss]]\n{ENTRY}", ledger(ENTRY)), "miss[1]: repeats an earlier entry"),
        (format!("schema_version = 1\nmiss = [{}, 7]\n", inline("ubuntu-latest")), "invalid type"),
        (format!("schema_version = 1\nmiss = [{}, {}]\n", inline("ubuntu-latest"), inline("linux")), "miss[1].environment"),
    ] {
        let problem = candidates::parse_ledger(text.as_bytes()).unwrap_err();
        assert!(problem.contains(expected), "{expected}: {problem}");
    }
}

/// The same entry in TOML's other spellings is the same entry.
#[test]
fn an_inline_or_quoted_entry_equals_the_ordinary_form() {
    let ordinary = candidates::parse_ledger(ledger(ENTRY).as_bytes()).unwrap();
    let members = ENTRY.trim_end().replace('\n', ", ");
    for text in [
        format!("schema_version = 1\nmiss = [{{ {members} }}]\n"),
        ledger(&ENTRY.replace("run =", "\"run\" =")).replace('\n', "\r\n"),
    ] {
        let read = candidates::parse_ledger(text.as_bytes()).unwrap();
        assert_eq!(format!("{read:?}"), format!("{ordinary:?}"));
    }
}

#[test]
fn a_ledger_that_is_not_utf8_or_is_too_large_is_refused() {
    let problem = candidates::parse_ledger(b"schema_version = 1\n# \xff\n").unwrap_err();
    assert!(problem.starts_with("is not UTF-8"), "{problem}");
    let mut large = b"schema_version = 1\n#".to_vec();
    large.resize(1024 * 1024 + 1, b' ');
    assert_eq!(candidates::parse_ledger(&large).unwrap_err(), "is larger than 1048576 bytes");
}

// ---------------------------------------------------------------------------
// The whole report
// ---------------------------------------------------------------------------

struct Inputs<'a> {
    document: Option<&'a str>,
    digest: Option<&'a str>,
    ledger: Option<&'a str>,
}

/// `summarize` over real files. It must succeed whatever the inputs hold.
fn summarized(tag: &str, inputs: &Inputs<'_>) -> String {
    let temp = TempDir::new(tag);
    let write = |name: &str, text: &str| {
        let path = temp.path().join(name);
        fs::write(&path, text).unwrap();
        path.display().to_string()
    };
    let mut raw = vec!["--plan".to_owned(), write("plan.json", &plan().to_string())];
    let result = serde_json::to_string(&failing(&["alpha::l1::other::fails"])[0]).unwrap();
    raw.extend(["--results".to_owned(), write("results.json", &result)]);
    if let Some(document) = inputs.document {
        write("candidates.json", document);
    }
    raw.extend(["--candidate-selection".to_owned(), temp.path().join("candidates.json").display().to_string()]);
    if let Some(digest) = inputs.digest {
        raw.extend(["--plan-sha256".to_owned(), digest.to_owned()]);
    }
    if let Some(ledger) = inputs.ledger {
        write("misses.toml", ledger);
    }
    raw.extend(["--candidate-misses".to_owned(), temp.path().join("misses.toml").display().to_string()]);
    let summary = temp.path().join("summary.md");
    raw.extend(["--summary".to_owned(), summary.display().to_string()]);
    assert_eq!(cmd_summarize(&Args::parse(raw.into_iter()).unwrap()).unwrap(), 0, "the comparison never fails the report");
    fs::read_to_string(summary).unwrap()
}

#[test]
fn the_comparison_follows_the_evidence_coverage_and_makes_no_merge_claim() {
    let report = summarized(
        "candidates-report",
        &Inputs { document: Some(DOCUMENT), digest: Some(DIGEST), ledger: Some(&ledger(ENTRY)) },
    );
    assert_has(&report, "| confirmed miss | alpha/ubuntu-latest/L1 | alpha::l1::other::fails |");
    let coverage = report.find("## Evidence coverage (advisory)").expect("the coverage section renders");
    let candidates = report.find("## Candidate selections (advisory)").expect("the comparison renders");
    let closing = report.find("The merge decision belongs to `ci-gate`").expect("the closing sentence renders");
    assert!(coverage < candidates && candidates < closing, "{report}");
    let section = &report[candidates..closing];
    assert_has(section, PROPOSED);
    for word in ["BLOCKED", "CLEAR", "must not merge", "may merge", "baseline-", "policy-gap-"] {
        assert!(!section.contains(word), "{word}: {section}");
    }
}

#[rstest]
#[case::no_document(None, Some(DIGEST), "the scope job published no candidate selection")]
#[case::no_digest(Some(DOCUMENT), None, "the plan's digest was not given (--plan-sha256)")]
#[case::another_plan(Some(DOCUMENT), Some("1"), "the candidate selection is invalid: /plan_sha256: names another plan than this run's")]
fn a_comparison_that_cannot_be_made_says_why(
    #[case] document: Option<&str>,
    #[case] digest: Option<&str>,
    #[case] why: &str,
) {
    let report = summarized("candidates-refused", &Inputs { document, digest, ledger: None });
    assert_has(&report, &format!("Not compared: {}.", markdown_cell(why)));
    assert!(!report.contains("Proposed selections") && !report.contains("cases::halves"), "{report}");
    assert_has(&report, "this report makes none.\n");
}

#[test]
fn an_absent_ledger_is_reported_with_its_path() {
    let report = summarized("candidates-no-ledger", &Inputs { document: Some(DOCUMENT), digest: Some(DIGEST), ledger: None });
    assert_has(&report, "none is marked confirmed: ");
    assert_has(&report, "misses.toml");
    assert_has(&report, "| possible miss | alpha/ubuntu-latest/L1 | alpha::l1::other::fails | not reviewed |");
}
