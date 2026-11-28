//! L1 tests for component coverage contracts on post-merge anchors: a
//! maintenance-bearing cell's `required_cells` entry carries `ordinary` and
//! `maintenance` digests, the anchor proves components rather than the whole
//! cell, and each row's `component_coverage` records what the plan's cell
//! runs and what it inherits.
//!
//! The checkout is the in-memory fixture with a `repo-deps` member that
//! claims the `sweep` registration and every ordinary companion registered
//! to it, over
//! the shipped environment table. Every plan passed the shared validator,
//! because `select` refuses an invalid plan.

use std::collections::BTreeMap;

use ci_planner::doc::{Json, Object, ObjectExt};
use ci_planner::maintenance::sweep;
use ci_planner::obj;
use ci_planner::request::SelectRequest;
use ci_planner::selection::anchors::{coverage_components, coverage_contract, ordinary_cell};
use evidence_client::plan_contract::coverage::component_contract;

use crate::selection::scope::{
    DISTRIBUTION_RECIPE, Fixture, HEAD, Member, cell, list, member, name_status, output, read, record, registered_companions,
    request, suite_list,
};

const ANCHOR: &str = "27900815b17bb6e14c912a875a51a044df891863";
const CLIENT: &str = "/opt/evidence-client";
const ENVIRONMENTS: [&str; 4] = ["macos-latest", "ubuntu-latest", "windows-latest", "wsl2-ubuntu"];
const OWNER: &str = "repo-deps";

type Digests = BTreeMap<String, String>;

fn table() -> String {
    read(biscuit_test_harness::manifest_dir!().join("../../.github/ci/environments.json"))
}

fn repo_deps() -> Member {
    let mut claims = vec!["sweep".to_owned()];
    claims.extend(registered_companions(OWNER));
    member(OWNER, "scripts", &["lib", "bin", "test"]).ci(&format!(
        r#"{{"tests": {{"tiers": ["L1"], "requires-toolchain": true, "companion-suites": {}}}}}"#,
        suite_list(&claims)
    ))
}

/// The checkout, with `ANCHOR..HEAD` changing `changed` and the evidence
/// client answering `verify` with `blocked`. `script` is the content of every
/// input the `sweep` registration binds.
fn checkout(changed: &[&str], blocked: &str, script: &str) -> Fixture {
    let (path, recipe) = DISTRIBUTION_RECIPE;
    let mut fixture = Fixture::new(&table(), &[repo_deps()]).file(path, recipe);
    for path in sweep::SWEEP.inputs() {
        fixture = fixture.file(path, script);
    }
    let records: Vec<(&str, &str)> = changed.iter().map(|path| ("M", *path)).collect();
    let decision = format!(r#"{{"kind": "decision", "accepted": [], "rejections": [], "blocked": {blocked}}}"#);
    let mut fixture = fixture
        .authority("r2")
        .diff(ANCHOR, HEAD, name_status(&records))
        .answer_run(&[CLIENT, "verify"], output(0, &decision));
    fixture.env.insert("BISCUIT_EVIDENCE_CLIENT".to_owned(), CLIENT.to_owned());
    fixture
}

fn full(environment: &str) -> Json {
    Json::Object(obj! {
        "environment" => environment,
        "mode" => "full",
        "anchor" => Json::Null,
        "reason" => "bootstrap-no-run",
        "source" => obj! { "kind" => "none", "run_id" => Json::Null, "head" => Json::Null },
        "covered_cells" => Json::Null,
    })
}

fn certified(environment: &str, covered: Vec<Json>) -> Json {
    Json::Object(obj! {
        "environment" => environment,
        "mode" => "incremental",
        "anchor" => ANCHOR,
        "reason" => "certified-ancestor",
        "source" => obj! { "kind" => "nightly-certified", "run_id" => 7u64, "head" => ANCHOR },
        "covered_cells" => covered,
    })
}

/// Every environment certified with the covered cells `covered` gives it.
fn anchors(covered: &dyn Fn(&str) -> Vec<Json>) -> Vec<u8> {
    let entries: Vec<Json> = ENVIRONMENTS.iter().map(|name| certified(name, covered(name))).collect();
    ci_planner::doc::compact(&Json::Object(obj! { "schema_version" => 1u64, "anchors" => entries })).into_bytes()
}

fn plan_of(fixture: &Fixture, anchors: Vec<u8>) -> Object {
    let request = SelectRequest { anchors: Some(anchors), resolved_plan: true, ..request(&[], Some("push")) };
    let outcome = fixture.select(&request).expect("a plan");
    outcome.plan.as_object().cloned().expect("an object")
}

/// What current policy requires, by environment, as full anchors record it.
fn required(fixture: &Fixture) -> BTreeMap<String, Vec<Json>> {
    let entries: Vec<Json> = ENVIRONMENTS.iter().map(|name| full(name)).collect();
    let document = ci_planner::doc::compact(&Json::Object(obj! { "schema_version" => 1u64, "anchors" => entries }));
    let plan = plan_of(fixture, document.into_bytes());
    ENVIRONMENTS
        .iter()
        .map(|name| ((*name).to_owned(), row(&plan, name).array_of("required_cells").expect("required").to_vec()))
        .collect()
}

fn row<'a>(plan: &'a Object, environment: &str) -> &'a Object {
    list(plan, "coverage_anchors")
        .into_iter()
        .find(|row| row.str_of("environment") == Some(environment))
        .unwrap_or_else(|| panic!("no anchor row for {environment}"))
}

fn owner(entry: &Json, gate: &str) -> bool {
    entry.as_object().is_some_and(|entry| entry.str_of("package") == Some(OWNER) && entry.str_of("gate") == Some(gate))
}

fn digests(value: Option<&Json>) -> Digests {
    value
        .and_then(Json::as_object)
        .map(|map| map.iter().map(|(name, digest)| (name.to_string_lossy(), digest.as_str().unwrap_or_default().to_owned())).collect())
        .unwrap_or_default()
}

/// The required component map of the owner's `gate` on `environment`.
fn components_of(required: &BTreeMap<String, Vec<Json>>, environment: &str, gate: &str) -> Digests {
    let entry = required[environment].iter().find(|entry| owner(entry, gate)).expect("a required owner cell");
    digests(entry.as_object().and_then(|entry| entry.get("components")))
}

/// The row's `component_coverage` entry for the owner's `gate`: `(selected,
/// inherited)`.
fn coverage(plan: &Object, environment: &str, gate: &str) -> (Digests, Digests) {
    let entry = list(row(plan, environment), "component_coverage")
        .into_iter()
        .find(|entry| entry.str_of("package") == Some(OWNER) && entry.str_of("gate") == Some(gate))
        .unwrap_or_else(|| panic!("no component_coverage for {OWNER}/{gate} on {environment}"));
    (digests(entry.get("selected")), digests(entry.get("inherited")))
}

fn listed(plan: &Object, environment: &str, field: &str, gate: &str) -> bool {
    row(plan, environment).array_of(field).unwrap_or_default().iter().any(|entry| owner(entry, gate))
}

/// A legacy (certification version 1) entry: the old whole-cell digest.
fn legacy(package: &str, gate: &str, contract: &str) -> Json {
    Json::Object(obj! { "package" => package, "gate" => gate, "contract" => contract })
}

fn only(parts: &[(&str, &Digests)]) -> Digests {
    parts.iter().map(|(name, map)| ((*name).to_owned(), map[*name].clone())).collect()
}

/// What an anchor certified before the attachment existed: the old
/// whole-cell digest (today's ordinary one) for each maintenance-bearing
/// cell, no entry for the WSL2 cell that was a whole-cell gap then, and every
/// other cell as required now.
fn pre_attachment(required: &BTreeMap<String, Vec<Json>>) -> impl Fn(&str) -> Vec<Json> + '_ {
    move |environment: &str| {
        required[environment]
            .iter()
            .filter_map(|entry| {
                let object = entry.as_object()?;
                let Some(components) = object.get("components") else { return Some(entry.clone()) };
                let ordinary = digests(Some(components)).get("ordinary")?.clone();
                Some(legacy(object.str_of("package")?, object.str_of("gate")?, &ordinary))
            })
            .collect()
    }
}

#[test]
fn a_maintenance_bearing_cell_carries_component_digests_and_their_aggregate() {
    let fixture = checkout(&[], "[]", "# fixture\n");
    let required = required(&fixture);
    let entry = required["ubuntu-latest"].iter().find(|entry| owner(entry, "L1")).and_then(Json::as_object).expect("L1");
    let components = digests(entry.get("components"));
    assert_eq!(components.keys().collect::<Vec<_>>(), ["maintenance", "ordinary"]);
    assert_eq!(entry.str_of("contract"), Some(component_contract(&components).as_str()));
    // An unrelated key keeps its legacy entry shape.
    let windows = required["windows-latest"].iter().find(|entry| owner(entry, "L1")).and_then(Json::as_object).expect("Windows");
    assert!(!windows.contains("components"), "{windows:?}");
    // The ordinary digest is the legacy contract of the cell before the
    // attachment, and the maintenance digest is bound to the inputs' content.
    let mut full = crate::selection::scope::inputs(&[], Some("push"));
    full.force_all = true;
    let whole = fixture.plan(&full);
    let l1 = cell(&whole, OWNER, "ubuntu-latest", "L1").expect("the full L1");
    let package = record(&whole, OWNER).expect("the record");
    assert_eq!(components["ordinary"], coverage_contract(&ordinary_cell(l1), package).expect("ordinary"));
    let changed = checkout(&[], "[]", "# a changed fixture\n");
    let computed = coverage_components(l1, package, &changed).expect("components").expect("maintenance-bearing");
    assert_eq!(computed["ordinary"], components["ordinary"]);
    assert_ne!(computed["maintenance"], components["maintenance"], "the committed inputs are part of the digest");
}

#[test]
fn an_old_anchor_that_proved_full_rust_l1_inherits_the_ordinary_component_and_schedules_the_checks() {
    let fixture = checkout(&[], "[]", "# fixture\n");
    let required = required(&fixture);
    let plan = plan_of(&fixture, anchors(&pre_attachment(&required)));
    for (environment, gate) in [("ubuntu-latest", "L1"), ("ubuntu-latest", "lint"), ("macos-latest", "L1")] {
        let components = components_of(&required, environment, gate);
        let focused = cell(&plan, OWNER, environment, gate).expect("a focused cell");
        assert_eq!(focused.bool_of("companions_only"), Some(true), "{environment}/{gate}: {focused:?}");
        assert_eq!(focused.strings_of("target_kinds"), Some(Vec::new()));
        assert!(!focused.contains("build") && !focused.contains("profile"));
        let names: Vec<&str> = focused.array_of("companions").unwrap_or_default().iter().filter_map(|c| c.as_object()?.str_of("name")).collect();
        assert_eq!(names, ["sweep"], "only the maintenance attachment runs");
        assert!(focused.str_of("selection_reason").is_some_and(|reason| reason.contains("its ordinary component is inherited")));
        assert_eq!(coverage(&plan, environment, gate), (only(&[("maintenance", &components)]), only(&[("ordinary", &components)])));
        assert!(listed(&plan, environment, "policy_delta", gate) && !listed(&plan, environment, "inherited_cells", gate));
    }
    // WSL2 had no owner L1 to prove: its whole (maintenance-only) cell runs.
    let wsl = cell(&plan, OWNER, "wsl2-ubuntu", "L1").expect("the WSL2 cell");
    assert!(wsl.contains("cargo_gap"));
    let components = components_of(&required, "wsl2-ubuntu", "L1");
    assert_eq!(coverage(&plan, "wsl2-ubuntu", "L1"), (components, Digests::new()));
}

#[test]
fn an_unchanged_current_anchor_schedules_nothing_and_inherits_every_component() {
    let fixture = checkout(&[], "[]", "# fixture\n");
    let required = required(&fixture);
    let plan = plan_of(&fixture, anchors(&|name| required[name].clone()));
    assert!(list(&plan, "cells").iter().all(|cell| cell.str_of("package") != Some(OWNER)), "nothing runs");
    for (environment, gate) in [("ubuntu-latest", "L1"), ("ubuntu-latest", "lint"), ("macos-latest", "L1"), ("wsl2-ubuntu", "L1")] {
        assert!(listed(&plan, environment, "inherited_cells", gate), "{environment}/{gate}");
        assert!(!listed(&plan, environment, "policy_delta", gate));
        assert_eq!(coverage(&plan, environment, gate), (Digests::new(), components_of(&required, environment, gate)));
    }
}

#[test]
fn a_changed_check_contract_reschedules_only_the_maintenance_component() {
    // The anchor certified the checks before their fixture changed; the
    // ordinary component is untouched.
    let before = required(&checkout(&[], "[]", "# fixture\n"));
    let fixture = checkout(&[], "[]", "# a changed fixture\n");
    let now = required(&fixture);
    let plan = plan_of(&fixture, anchors(&|name| before[name].clone()));
    for (environment, gate) in [("ubuntu-latest", "L1"), ("macos-latest", "L1"), ("ubuntu-latest", "lint")] {
        let components = components_of(&now, environment, gate);
        assert_eq!(components["ordinary"], components_of(&before, environment, gate)["ordinary"]);
        assert_ne!(components["maintenance"], components_of(&before, environment, gate)["maintenance"]);
        assert_eq!(cell(&plan, OWNER, environment, gate).and_then(|cell| cell.bool_of("companions_only")), Some(true));
        assert_eq!(coverage(&plan, environment, gate), (only(&[("maintenance", &components)]), only(&[("ordinary", &components)])));
    }
    // WSL2's required cell is the maintenance component alone.
    assert!(listed(&plan, "wsl2-ubuntu", "policy_delta", "L1"));
}

#[test]
fn a_sweep_only_change_keeps_the_focused_cell_and_inherits_a_covered_ordinary_component() {
    let fixture = checkout(&["scripts/sweep.sh"], "[]", "# fixture\n");
    let required = required(&fixture);
    let plan = plan_of(&fixture, anchors(&|name| required[name].clone()));
    for (environment, gate) in [("ubuntu-latest", "L1"), ("ubuntu-latest", "lint"), ("macos-latest", "L1")] {
        let components = components_of(&required, environment, gate);
        let focused = cell(&plan, OWNER, environment, gate).expect("the diff's focused cell");
        assert_eq!(focused.bool_of("companions_only"), Some(true));
        assert!(!listed(&plan, environment, "policy_delta", gate), "no anchor debt");
        // The diff-selected component runs even though the anchor has it.
        assert_eq!(coverage(&plan, environment, gate), (only(&[("maintenance", &components)]), only(&[("ordinary", &components)])));
    }
}

#[test]
fn a_sweep_only_change_runs_an_uncovered_ordinary_component_as_anchor_policy_debt() {
    let fixture = checkout(&["scripts/sweep.sh"], "[]", "# fixture\n");
    let required = required(&fixture);
    // The anchor covers nothing of the owner on Ubuntu.
    let plan = plan_of(&fixture, anchors(&|name| {
        required[name].iter().filter(|entry| !(name == "ubuntu-latest" && owner(entry, "L1"))).cloned().collect()
    }));
    let components = components_of(&required, "ubuntu-latest", "L1");
    let widened = cell(&plan, OWNER, "ubuntu-latest", "L1").expect("the widened cell");
    assert!(!widened.contains("companions_only"), "{widened:?}");
    assert_eq!(widened.strings_of("target_kinds"), Some(vec!["lib".to_owned(), "bin".to_owned(), "test".to_owned()]));
    assert!(widened.str_of("selection_reason").is_some_and(|reason| reason.contains("anchor policy debt")));
    assert!(listed(&plan, "ubuntu-latest", "policy_delta", "L1"));
    assert_eq!(coverage(&plan, "ubuntu-latest", "L1"), (components, Digests::new()));
    // macOS kept its focused cell beside a covered ordinary component.
    assert_eq!(cell(&plan, OWNER, "macos-latest", "L1").and_then(|cell| cell.bool_of("companions_only")), Some(true));
}

#[test]
fn a_mixed_change_runs_both_components_in_the_diffs_own_cell() {
    let fixture = checkout(&["scripts/src/lib.rs"], "[]", "# fixture\n");
    let required = required(&fixture);
    let plan = plan_of(&fixture, anchors(&|name| required[name].clone()));
    for (environment, gate) in [("ubuntu-latest", "L1"), ("macos-latest", "L1")] {
        let ran = cell(&plan, OWNER, environment, gate).expect("the owner's cell");
        assert!(!ran.contains("companions_only"));
        assert_eq!(coverage(&plan, environment, gate), (components_of(&required, environment, gate), Digests::new()));
    }
}

#[test]
fn the_wsl2_cargo_gap_omits_the_ordinary_component() {
    let fixture = checkout(&[], "[]", "# fixture\n");
    let required = required(&fixture);
    let components = components_of(&required, "wsl2-ubuntu", "L1");
    assert_eq!(components.keys().collect::<Vec<_>>(), ["maintenance"]);
    let plan = plan_of(&fixture, anchors(&pre_attachment(&required)));
    let wsl = cell(&plan, OWNER, "wsl2-ubuntu", "L1").expect("the WSL2 cell");
    assert_eq!(wsl.bool_of("companions_only"), Some(true));
    assert!(wsl.object_of("cargo_gap").is_some());
    assert_eq!(coverage(&plan, "wsl2-ubuntu", "L1"), (components, Digests::new()));
}

#[test]
fn evidence_blocking_an_inherited_component_reopens_the_whole_cell() {
    let blocked = format!(r#"[{{"package": "{OWNER}", "environment": "macos-latest", "gate": "L1", "reason": "failure: it failed"}}]"#);
    let fixture = checkout(&[], &blocked, "# fixture\n");
    let required = required(&fixture);
    let plan = plan_of(&fixture, anchors(&pre_attachment(&required)));
    let reopened = cell(&plan, OWNER, "macos-latest", "L1").expect("the reopened cell");
    assert!(!reopened.contains("companions_only"), "the whole cell runs: {reopened:?}");
    assert!(listed(&plan, "macos-latest", "reopened_cells", "L1"));
    assert!(!listed(&plan, "macos-latest", "policy_delta", "L1"));
    assert_eq!(coverage(&plan, "macos-latest", "L1"), (components_of(&required, "macos-latest", "L1"), Digests::new()));
}
