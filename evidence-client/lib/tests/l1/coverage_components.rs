//! Component coverage at the certification boundary: a maintenance-bearing
//! cell's required entry carries `components`, and a certification covers it
//! only when every component is proven by this run's cell or inherited from
//! the anchor (`certification_document_for`), with the input matrix of the
//! shared digest-map reader, the certification generations, and protected
//! comparison against a stored anchor (`coverage_delta`, `resolve_anchors`).

use std::collections::{BTreeMap, BTreeSet};

use evidence_client::anchors::{CellRef, RunFacts, certification_document_for, coverage_delta};
use evidence_client::canonical::{Json, canonical, load_strict};
use evidence_client::contracts::{AnchorEnvelope, CERTIFICATION_SCHEMA_VERSION, Certification, ContractCell, Document};
use evidence_client::plan_contract::coverage::{ComponentDigests, component_contract, proven_components};
use serde_json::{Value, json};

use crate::anchors::{ANCHOR_KEY, ENV, certified_run, commit, id, lossless, policy, tree, world};
use crate::common::ready;

const ORDINARY: &str = "1111111111111111111111111111111111111111111111111111111111111111";
const MAINTENANCE: &str = "2222222222222222222222222222222222222222222222222222222222222222";
const CHANGED: &str = "3333333333333333333333333333333333333333333333333333333333333333";

fn digests(parts: &[(&str, &str)]) -> ComponentDigests {
    parts.iter().map(|(name, digest)| ((*name).to_owned(), (*digest).to_owned())).collect()
}

fn map(parts: &[(&str, &str)]) -> Value {
    Value::Object(parts.iter().map(|(name, digest)| ((*name).to_owned(), json!(digest))).collect())
}

fn required(parts: &[(&str, &str)]) -> Value {
    json!({"package": "repo-deps", "gate": "L1", "contract": component_contract(&digests(parts)), "components": map(parts)})
}

fn coverage(selected: &[(&str, &str)], inherited: &[(&str, &str)]) -> Value {
    json!([{"package": "repo-deps", "gate": "L1", "selected": map(selected), "inherited": map(inherited)}])
}

fn sweep() -> Value {
    json!({"name": "sweep", "recipe": "bash scripts/sweep-tests.sh", "environment": ENV, "counts": null,
           "counts_reason": "a maintenance suite reports one result per listed case",
           "maintenance": {"cases": ["space_empty"], "inputs": ["scripts/sweep.sh"]}})
}

/// The owner's L1 cell as this run plans it.
fn focused() -> Value {
    json!({"package": "repo-deps", "environment": ENV, "gate": "L1", "execution": "execute", "state": "pending",
           "reusable": false, "companions_only": true, "target_kinds": [], "companions": [sweep()]})
}

fn whole() -> Value {
    json!({"package": "repo-deps", "environment": ENV, "gate": "L1", "execution": "execute", "state": "pending",
           "reusable": false, "target_kinds": ["lib"], "companions": [sweep()]})
}

/// A plan whose anchor row requires `entry` of `repo-deps` L1, records
/// `component_coverage`, and plans `cells`, from an incremental anchor that
/// inherits `inherited`.
fn plan(entry: Value, component_coverage: Option<Value>, cells: Vec<Value>, inherited: bool) -> Json {
    let mut row = json!({
        "environment": ENV, "mode": "incremental", "anchor": commit(1), "reason": "certified-ancestor",
        "source": {"kind": "nightly-certified", "run_id": 7, "head": commit(1)},
        "policy_delta": [], "reopened_cells": [], "required_cells": [entry],
        "inherited_cells": if inherited { json!([{"package": "repo-deps", "gate": "L1"}]) } else { json!([]) },
    });
    if let Some(component_coverage) = component_coverage {
        row["component_coverage"] = component_coverage;
    }
    lossless(&json!({"schema_version": 12, "head": commit(2), "cells": cells, "coverage_anchors": [row]}))
}

fn certify(plan: &Json) -> Result<Value, String> {
    let run = RunFacts { run_id: 22, attempt: 1, head: commit(2), tree: tree(2) };
    certification_document_for(plan, ENV, &run, "push", &[policy()], (1, 1), true)
        .map(|document| serde_json::from_str(&canonical(&document)).expect("JSON"))
        .map_err(|error| error.to_string())
}

/// The certification's `covered_cells`.
fn covered(plan: &Json) -> Value {
    certify(plan).expect("certifiable")["covered_cells"].clone()
}

fn covered_entry(parts: &[(&str, &str)]) -> Value {
    json!([required(parts)])
}

#[test]
fn an_old_anchor_supplies_the_ordinary_component_of_a_focused_run() {
    let both = [("maintenance", MAINTENANCE), ("ordinary", ORDINARY)];
    let plan = plan(required(&both), Some(coverage(&[("maintenance", MAINTENANCE)], &[("ordinary", ORDINARY)])), vec![focused()], false);
    assert_eq!(covered(&plan), covered_entry(&both), "the full contract, both components");
    // The legacy whole-cell digest proves the ordinary component alone.
    let required = digests(&both);
    assert_eq!(proven_components(ORDINARY, None, &required), BTreeSet::from(["ordinary".to_owned()]));
    assert_eq!(proven_components(MAINTENANCE, None, &required), BTreeSet::new());
}

#[test]
fn an_unchanged_current_anchor_certifies_every_component_by_inheritance() {
    let both = [("maintenance", MAINTENANCE), ("ordinary", ORDINARY)];
    let plan = plan(required(&both), Some(coverage(&[], &both)), Vec::new(), true);
    let document = certify(&plan).expect("certifiable");
    assert_eq!(document["covered_cells"], covered_entry(&both));
    assert_eq!(document["cells"]["inherited"], 1);
    assert_eq!(document["schema_version"], CERTIFICATION_SCHEMA_VERSION);
}

#[test]
fn a_changed_check_contract_is_certified_from_the_runs_own_checks() {
    let now = [("maintenance", CHANGED), ("ordinary", ORDINARY)];
    let plan = plan(required(&now), Some(coverage(&[("maintenance", CHANGED)], &[("ordinary", ORDINARY)])), vec![focused()], false);
    assert_eq!(covered(&plan), covered_entry(&now));
    // A run that still claimed the old checks proves nothing new.
    let stale = plan_with_selected(&now, &[("maintenance", MAINTENANCE)], &[("ordinary", ORDINARY)], focused());
    assert!(certify(&stale).unwrap_err().contains("no proof of its maintenance component"));
}

fn plan_with_selected(parts: &[(&str, &str)], selected: &[(&str, &str)], inherited: &[(&str, &str)], cell: Value) -> Json {
    plan(required(parts), Some(coverage(selected, inherited)), vec![cell], false)
}

#[test]
fn a_pure_focused_run_never_proves_the_ordinary_component() {
    let both = [("maintenance", MAINTENANCE), ("ordinary", ORDINARY)];
    // Nothing inherits the ordinary component: full certification refuses.
    let alone = plan_with_selected(&both, &[("maintenance", MAINTENANCE)], &[], focused());
    let error = certify(&alone).unwrap_err();
    assert!(error.contains("repo-deps/L1 on wsl2-ubuntu has no proof of its ordinary component"), "{error}");
    // A companion-only cell claiming the ordinary digest is still a helper result.
    let claimed = plan_with_selected(&both, &both, &[], focused());
    assert!(certify(&claimed).unwrap_err().contains("no proof of its ordinary component"));
    // So is a narrowed Cargo filter beside the checks.
    let mut narrowed = whole();
    narrowed["test_filter"] = json!("test(=one)");
    let filtered = plan_with_selected(&both, &both, &[], narrowed.clone());
    assert!(certify(&filtered).unwrap_err().contains("no proof of its ordinary component"));
    // A narrowed cell is fine when the anchor carries the ordinary part.
    let anchored = plan_with_selected(&both, &[("maintenance", MAINTENANCE)], &[("ordinary", ORDINARY)], narrowed);
    assert_eq!(covered(&anchored), covered_entry(&both));
}

#[test]
fn a_mixed_run_proves_both_components_itself() {
    let both = [("maintenance", MAINTENANCE), ("ordinary", ORDINARY)];
    let plan = plan_with_selected(&both, &both, &[], whole());
    assert_eq!(covered(&plan), covered_entry(&both));
}

#[test]
fn the_wsl2_cargo_gap_certifies_the_maintenance_component_alone() {
    let maintenance = [("maintenance", MAINTENANCE)];
    let mut gapped = focused();
    gapped["cargo_gap"] = json!({"capability": "cargo_toolchain", "governed": true});
    let plan = plan_with_selected(&maintenance, &maintenance, &[], gapped);
    assert_eq!(covered(&plan), covered_entry(&maintenance), "no ordinary component is owed");
}

#[test]
fn an_unrelated_cell_keeps_its_whole_cell_entry() {
    let entry = json!({"package": "alpha", "gate": "L1", "contract": ORDINARY});
    let cell = json!({"package": "alpha", "environment": ENV, "gate": "L1", "execution": "execute", "state": "pending", "reusable": true});
    let plan = plan(entry.clone(), None, vec![cell], false);
    assert_eq!(covered(&plan), json!([entry]), "omission preserves the legacy entry");
}

#[test]
fn the_component_map_input_matrix_is_refused_at_the_certification_boundary() {
    let both = [("maintenance", MAINTENANCE), ("ordinary", ORDINARY)];
    let control = required(&both);
    let edits: Vec<(&str, Value, &str)> = vec![
        ("null", json!(null), "must be an object"),
        ("a list", json!([ORDINARY]), "must be an object"),
        ("a string", json!(ORDINARY), "must be an object"),
        ("empty", json!({}), "must name at least one component"),
        ("unknown member", json!({"cargo": ORDINARY}), "names unknown component 'cargo'"),
        ("a non-string digest", json!({"ordinary": 7}), "ordinary must be 64 lowercase hex digits"),
        ("an uppercase digest", json!({"ordinary": "A".repeat(64)}), "ordinary must be 64 lowercase hex digits"),
    ];
    for (name, components, expected) in edits {
        let mut entry = control.clone();
        entry["components"] = components;
        let error = certify(&plan(entry, Some(coverage(&both, &[])), vec![whole()], false)).unwrap_err();
        assert!(error.contains(expected), "{name}: {error}");
    }
    // A tampered digest no longer matches the aggregate contract.
    let mut tampered = control.clone();
    tampered["components"]["ordinary"] = json!(CHANGED);
    let error = certify(&plan(tampered, Some(coverage(&both, &[])), vec![whole()], false)).unwrap_err();
    assert!(error.contains("contract is not the digest of its components"), "{error}");
    // Missing coverage: a component-bearing cell with no entry.
    let error = certify(&plan(control.clone(), None, vec![whole()], false)).unwrap_err();
    assert!(error.contains("has no entry for repo-deps/L1"), "{error}");
    // A tampered selected digest proves nothing; a tampered inherited one is refused.
    let error = certify(&plan_with_selected(&both, &[("maintenance", MAINTENANCE), ("ordinary", CHANGED)], &[], whole())).unwrap_err();
    assert!(error.contains("no proof of its ordinary component"), "{error}");
    let error = certify(&plan_with_selected(&both, &[("maintenance", MAINTENANCE)], &[("ordinary", CHANGED)], focused())).unwrap_err();
    assert!(error.contains("inherits a component under another digest"), "{error}");
    for (name, value, expected) in [
        ("a non-list", json!({}), "must be a list"),
        ("an unknown member", json!([{"package": "repo-deps", "gate": "L1", "selected": {}, "inherited": {}, "x": 1}]), "entries are exactly"),
        ("a null map", json!([{"package": "repo-deps", "gate": "L1", "selected": null, "inherited": {}}]), "selected must be an object"),
        ("a foreign cell", json!([{"package": "beta", "gate": "L1", "selected": {}, "inherited": {}}]), "is not a required cell with components"),
        ("both", json!([{"package": "repo-deps", "gate": "L1", "selected": map(&both), "inherited": map(&both)}]), "both selects and inherits"),
    ] {
        let error = certify(&plan(control.clone(), Some(value), vec![whole()], false)).unwrap_err();
        assert!(error.contains(expected), "{name}: {error}");
    }
}

/// A certification document, as the current writer would produce it, with
/// one covered entry.
fn certification(version: u64, entry: Value) -> Vec<u8> {
    let anchor = json!({"environment": ENV, "mode": "full", "anchor": null, "reason": "bootstrap-no-run",
        "source": {"kind": "none", "run_id": null, "head": null}, "policy_delta": [], "inherited_cells": [], "reopened_cells": []});
    let document = json!({
        "schema_version": version, "run_id": 21, "attempt": 1, "workflow_path": ".github/workflows/ci.yml",
        "event": "push", "head": commit(1), "tree": tree(1), "environment": ENV, "coverage_policy_version": 1,
        "environments_digest": policy().digest(), "plan_identity": "a".repeat(64), "anchors_used": [anchor],
        "certified": true, "cells": {"executing": 1, "reused": 0, "accepted_gap": 0, "inherited": 0},
        "covered_cells": [entry], "audits": {"required": 1, "passed": 1},
    });
    canonical(&lossless(&document)).into_bytes()
}

#[test]
fn a_current_certification_reads_components_and_the_predecessor_reads_whole_cells() {
    let both = [("maintenance", MAINTENANCE), ("ordinary", ORDINARY)];
    let parsed = Certification::parse(&certification(CERTIFICATION_SCHEMA_VERSION, required(&both))).expect("current");
    assert_eq!(parsed.covered_cells[0].components, Some(digests(&both)));
    let legacy = json!({"package": "repo-deps", "gate": "L1", "contract": ORDINARY});
    let historical = Certification::parse(&certification(1, legacy)).expect("the predecessor is still read");
    assert_eq!((historical.schema_version, historical.covered_cells[0].components.clone()), (1, None));
    let problems = Certification::parse(&certification(1, required(&both))).expect_err("no components in version 1");
    assert!(problems[0].contains("covered_cells entries are exactly"), "{problems:?}");
    let problems = Certification::parse(&certification(CERTIFICATION_SCHEMA_VERSION + 1, required(&both))).expect_err("unknown");
    assert!(problems[0].starts_with("unknown-schema-version:"), "{problems:?}");
    let mut tampered = required(&both);
    tampered["components"]["maintenance"] = json!(CHANGED);
    let problems = Certification::parse(&certification(CERTIFICATION_SCHEMA_VERSION, tampered)).expect_err("tampered");
    assert!(problems[0].contains("contract is not the digest of its components"), "{problems:?}");
}

#[test]
fn a_stored_version_1_anchor_is_still_resolved_and_compared_by_its_ordinary_digest() {
    let world = world();
    ready(world.client.advance_anchor(&certified_run(&world, 1))).expect("advances");
    let stored = AnchorEnvelope::load(&world.store.bytes(ANCHOR_KEY).expect("stored")).expect("valid");
    let mut certification: Value = serde_json::from_str(&stored.certification).expect("JSON");
    assert_eq!(certification["schema_version"], CERTIFICATION_SCHEMA_VERSION);
    certification["schema_version"] = json!(1);
    let text = canonical(&lossless(&certification));
    let envelope = AnchorEnvelope {
        certification_sha256: biscuit_hash::sha256_hash_bytes(text.as_bytes()),
        certification: text,
        ..stored
    };
    world.store.insert(ANCHOR_KEY, envelope.to_canonical().expect("canonical").into_bytes());
    let resolved = ready(world.client.resolve_anchors(&id(2), &[policy()])).expect("resolves");
    let entry = resolved[0].anchor_input();
    let covered = entry.as_object().and_then(|entry| entry.get("covered_cells")).and_then(Json::as_array).expect("covered");
    assert_eq!(canonical(&covered[0]), canonical(&lossless(&json!({"contract": covered_contract(&covered[0]), "gate": "L1", "package": "alpha"}))));

    // Its whole-cell digest proves today's ordinary component and no other.
    let legacy = ContractCell { package: "alpha".to_owned(), gate: "L1".to_owned(), contract: covered_contract(&covered[0]), components: None };
    let both = digests(&[("maintenance", MAINTENANCE), ("ordinary", &legacy.contract)]);
    let now = ContractCell { contract: component_contract(&both), components: Some(both), ..legacy.clone() };
    let delta = coverage_delta(std::slice::from_ref(&now), Some(std::slice::from_ref(&legacy)), &BTreeSet::new(), &BTreeMap::new());
    assert_eq!(delta.policy_delta, [CellRef::new("alpha", "L1")], "the maintenance component is still owed");
    let delta = coverage_delta(std::slice::from_ref(&now), Some(std::slice::from_ref(&now)), &BTreeSet::new(), &BTreeMap::new());
    assert_eq!(delta.inherited, [CellRef::new("alpha", "L1")]);
}

fn covered_contract(cell: &Json) -> String {
    cell.as_object().and_then(|cell| cell.get("contract")).and_then(Json::as_str).expect("contract").to_owned()
}

#[test]
fn a_planned_cells_component_contract_is_loaded_strictly() {
    // The shared reader is what the plan validator uses too.
    let both = [("maintenance", MAINTENANCE), ("ordinary", ORDINARY)];
    let mut entry = required(&both);
    entry["components"] = json!({"ordinary": ORDINARY, "maintenance": MAINTENANCE});
    let value = load_strict(entry.to_string().as_bytes(), 1 << 16).expect("strict");
    let object = value.as_object().expect("an object");
    let read = evidence_client::plan_contract::coverage::entry_components("entry", object).expect("valid");
    assert_eq!(read, Some(digests(&both)), "member order does not change the aggregate");
}
