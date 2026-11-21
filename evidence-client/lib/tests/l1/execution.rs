//! L1: execution qualification of attempt proofs, through `decide_with`.
//!
//! Each case is one edit to a proof that qualifies under the plan's
//! environment table (the four `environments.json` version-3 records), so a
//! refusal names exactly the part of the contract the edit broke.

use std::collections::BTreeMap;

use evidence_client::canonical::{Json, canonical, load_strict};
use evidence_client::contracts::{
    ArchiveProof, ArchiveVerdict, AttemptProof, CellRecord, CompanionActivity, ExecutionMode, Isolation,
    Observation, Selection, SupplementalRef, ToolVersion,
};
use evidence_client::git_inputs::ObjectId;
use evidence_client::qualification::{
    Availability, Candidate, CandidateDocument, CommandCandidates, Plan, ProofFile, Retained,
    Source, decide_with,
};
use evidence_client::{CellKey, CellState, RepositoryContext, Scope, VerificationRequest, VerificationResult};
use serde_json::{Value, json};

use crate::attempt_proofs::{LISTING, LISTING_NAME, proof_of};
use crate::common::{Commits, ready};

pub(crate) const HEAD: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
pub(crate) const TREE: &str = "cccccccccccccccccccccccccccccccccccccccc";
const REPORT: &str = "<testsuites tests=\"10\"/>";

/// The four `environments.json` version-3 records, as a plan carries them.
pub(crate) fn environments() -> Value {
    let native = |name: &str, target: &str, linker: &str, arch: &str| {
        json!({
            "name": name, "runner": name, "native_key": name, "events": ["push"],
            "capabilities": {"archive_only": false},
            "build": {
                "host": target, "target": target, "profile": "test", "rustflags": "", "cargo_config": [],
                "linker": linker, "archive_format": "tar.zst", "nextest": "latest", "executes": [name],
                "runtime": {"arch": arch},
            },
        })
    };
    json!([
        native("ubuntu-latest", "x86_64-unknown-linux-gnu", "cc", "x86_64"),
        native("windows-latest", "x86_64-pc-windows-msvc", "link.exe", "x86_64"),
        native("macos-latest", "aarch64-apple-darwin", "cc", "aarch64"),
        {
            "name": "wsl2-ubuntu", "runner": "wsl2-ubuntu", "native_key": "ubuntu-latest", "events": ["push"],
            "capabilities": {"archive_only": true},
            "build": {"nextest": "latest", "runtime": {"arch": "x86_64"}},
        },
    ])
}

/// `(os, wsl2, architecture, target, linker)` an attempt on `environment`
/// must report.
fn platform_of(environment: &str) -> (&'static str, bool, &'static str, &'static str, &'static str) {
    match environment {
        "macos-latest" => ("macos", false, "aarch64", "aarch64-apple-darwin", "cc"),
        "windows-latest" => ("windows", false, "x86_64", "x86_64-pc-windows-msvc", "link.exe"),
        "wsl2-ubuntu" => ("linux", true, "x86_64", "x86_64-unknown-linux-gnu", "cc"),
        _ => ("linux", false, "x86_64", "x86_64-unknown-linux-gnu", "cc"),
    }
}

/// A proof for `id` that qualifies under [`environments`] with default
/// features, no backends, and no companions: native, except on WSL2, where
/// it consumed a verified archive.
pub(crate) fn qualifying(record: &CellRecord, id: &str) -> AttemptProof {
    let mut proof = proof_of(record, id);
    let (os, wsl2, architecture, target, linker) = platform_of(&proof.binding.cell.environment);
    let platform = &mut proof.execution.platform;
    platform.os = os.to_owned();
    platform.wsl2 = wsl2;
    platform.architecture = architecture.to_owned();
    platform.target = target.to_owned();
    let build = &mut proof.execution.build;
    build.profile = "test".to_owned();
    build.features = Vec::new();
    build.flags = Vec::new();
    build.config_sha256 = biscuit_hash::sha256_hash_bytes(b"[]");
    build.linker = linker.to_owned();
    proof.coverage.backends = Vec::new();
    proof.coverage.companions = Vec::new();
    if wsl2 {
        proof.execution.mode = ExecutionMode::Archive;
        proof.execution.archive = Some(ArchiveProof {
            verdict: ArchiveVerdict::Verified,
            build_key: "a1a1a1a1a1a1a1a1".to_owned(),
            archive_sha256: "e".repeat(64),
        });
    }
    proof
}

fn lossless(value: &Value) -> Json {
    load_strict(value.to_string().as_bytes(), usize::MAX).expect("loads")
}

fn plan(cells: Value, extra: impl FnOnce(&mut Value)) -> Plan {
    let mut plan = json!({"schema_version": 8, "cells": cells, "environments": environments()});
    extra(&mut plan);
    Plan::from_value(&lossless(&plan), "plan.json").expect("a valid plan")
}

fn l1(environment: &str) -> Value {
    json!({"package": "alpha", "environment": environment, "gate": "L1", "reusable": true})
}

fn cell(environment: &str, gate: &str) -> CellKey {
    CellKey { package: "alpha".into(), environment: environment.into(), gate: gate.into() }
}

/// One passing (or failing) `alpha` L1 observation on `environment`, in
/// the pre-push hook's version-3 collection shape.
pub(crate) fn collection(environment: &str, outcome: &str, filter: Option<&str>) -> Value {
    collection_with(environment, outcome, filter, &[])
}

/// [`collection`] whose observation records exercising `backends`.
fn collection_with(environment: &str, outcome: &str, filter: Option<&str>, backends: &[&str]) -> Value {
    let passed = outcome == "pass";
    let mut cell = json!({
        "backends": backends, "completion": "complete",
        "counts": {"errored": 0, "failed": if passed { 0 } else { 1 }, "passed": if passed { 9 } else { 8 }, "skipped": 1, "total": 10},
        "duration_s": 35, "exit_code": if passed { 0 } else { 100 }, "gate": "L1",
        "gate_input_identity": "deadbeefcafe", "outcome": outcome, "package": "alpha", "report": "alpha-L1.xml",
    });
    if !passed {
        cell["failed_tests"] = json!(["alpha::tests::broken"]);
    }
    if let Some(filter) = filter {
        cell["test_filter"] = json!(filter);
    }
    let mut observation = json!({
        "base": "a".repeat(40),
        "cell": cell,
        "completion": "complete",
        "producer": {"host": {"kernel": "fixture", "os": "fixture", "report_dir": "/evidence/run"}, "kind": "hook"},
        "reports": [{"bytes": REPORT.len(), "path": "alpha-L1.xml", "sha256": biscuit_hash::sha256_hash_bytes(REPORT.as_bytes()), "store": "host-dir"}],
        "scope_identity": "0123456789abcdef",
    });
    let body = lossless(&observation).as_object().expect("object").clone();
    observation["observation_id"] = json!(evidence_client::canonical::observation_identity(&body));
    json!({"schema_version": 3, "environment": environment, "head": HEAD, "tree": TREE, "observations": [observation]})
}

pub(crate) struct Bytes;

impl Availability for Bytes {
    fn report(&self, _: &Observation, _: &evidence_client::contracts::ReportReference) -> Retained {
        Retained::Bytes(REPORT.as_bytes().to_vec())
    }
    fn proof(&self, _: &Observation, _: ProofFile) -> Retained {
        Retained::Unchecked
    }
    fn supplemental(&self, _: &Observation, reference: &SupplementalRef) -> Retained {
        if reference.name == LISTING_NAME { Retained::Bytes(LISTING.as_bytes().to_vec()) } else { Retained::Unretained { holder: "nobody".into() } }
    }
}

struct NoMembers;

impl Availability for NoMembers {
    fn report(&self, _: &Observation, _: &evidence_client::contracts::ReportReference) -> Retained {
        Retained::Bytes(REPORT.as_bytes().to_vec())
    }
    fn proof(&self, _: &Observation, _: ProofFile) -> Retained {
        Retained::Unchecked
    }
}

fn git() -> Commits {
    Commits(BTreeMap::from([(HEAD.to_owned(), (TREE.to_owned(), Vec::new()))]))
}

/// A proof bound to `document`'s single observation, whose collection ID the
/// binding names (any 64-digit value; the resolver reads the binding through
/// the record, which these direct candidates bypass).
fn candidate_with(document: &Value, environment: &str, proof: Option<AttemptProof>) -> Candidate {
    let id = document["observations"][0]["observation_id"].as_str().expect("id").to_owned();
    Candidate {
        environment: environment.to_owned(),
        commit: ObjectId(HEAD.to_owned()),
        rank: 0,
        source: Source::Record { index_key: format!("rb/main/alpha/{environment}/L1/tree-{TREE}.json"), revision: "rev".into() },
        document: CandidateDocument::Value(lossless(document)),
        found_for: Vec::new(),
        proofs: proof.map(|proof| BTreeMap::from([(id, proof)])).unwrap_or_default(),
    }
}

/// A proof for the single observation of `document` on `environment`, with
/// `edit` applied.
fn proof_for(document: &Value, environment: &str, edit: impl FnOnce(&mut AttemptProof)) -> AttemptProof {
    let record = record_of(document, environment);
    let id = document["observations"][0]["observation_id"].as_str().expect("id");
    let mut proof = qualifying(&record, id);
    edit(&mut proof);
    proof
}

/// `document` as the single group of a version-1 record, so the shared proof
/// builder can bind to it.
fn record_of(document: &Value, environment: &str) -> CellRecord {
    use evidence_client::contracts::{CellRecordHeader, CollectionGroup};
    let bytes = canonical(&lossless(document)).into_bytes();
    let id = document["observations"][0]["observation_id"].as_str().expect("id");
    let group = CollectionGroup::from_original(&bytes, &[id]).expect("a group");
    let header = CellRecordHeader {
        repository_id: RepositoryContext::rusty_biscuit().repository_id,
        scope: "main".to_owned(),
        cell: cell(environment, "L1"),
        inputs: match document["observations"][0]["cell"]["test_filter"].as_str() {
            Some(filter) => evidence_client::keys::InputDescriptor::narrowed(filter, ObjectId(TREE.to_owned()))
                .segments()
                .expect("segments")
                .join("/"),
            None => format!("tree-{TREE}"),
        },
    };
    let report = evidence_client::contracts::Attachment {
        observation_id: id.to_owned(),
        reference_kind: evidence_client::contracts::ReferenceKind::Report,
        original_reference: "alpha-L1.xml".to_owned(),
        original_digest: biscuit_hash::sha256_hash_bytes(REPORT.as_bytes()),
        availability: evidence_client::contracts::Availability::Available(evidence_client::contracts::BlobRef::of(REPORT.as_bytes())),
    };
    CellRecord::new(header, vec![group], Vec::new(), vec![report]).expect("a record")
}

fn decide(plan: Plan, candidates: Vec<Candidate>, availability: &dyn Availability) -> VerificationResult {
    let request = VerificationRequest::every_cell(RepositoryContext::rusty_biscuit(), Scope::Main, ObjectId(HEAD.to_owned()), plan)
        .expect("request");
    ready(decide_with(&request, &candidates, &CommandCandidates::default(), &git(), availability)).expect("decides")
}

fn reasons(result: &VerificationResult, wanted: &CellKey) -> Vec<String> {
    result.decisions.iter().find(|decision| &decision.cell == wanted).expect("decided").reasons.clone()
}

fn state(result: &VerificationResult, wanted: &CellKey) -> CellState {
    result.decisions.iter().find(|decision| &decision.cell == wanted).expect("decided").state
}

/// Decides one proof-bearing pass on `environment` for its full-tier L1.
fn judged(environment: &str, edit: impl FnOnce(&mut AttemptProof)) -> VerificationResult {
    let document = collection(environment, "pass", None);
    let proof = proof_for(&document, environment, edit);
    decide(plan(json!([l1(environment)]), |_| {}), vec![candidate_with(&document, environment, Some(proof))], &Bytes)
}

#[test]
fn a_qualifying_proof_credits_native_windows_and_archive_wsl2() {
    for environment in ["ubuntu-latest", "windows-latest", "macos-latest", "wsl2-ubuntu"] {
        let result = judged(environment, |_| {});
        assert_eq!(state(&result, &cell(environment, "L1")), CellState::Accepted, "{environment}: {result:?}");
        let mode = result.accepted_evidence[0].execution;
        let expected = if environment == "wsl2-ubuntu" { ExecutionMode::Archive } else { ExecutionMode::Native };
        assert_eq!(mode, Some(expected), "{environment}");
    }
}

#[test]
fn each_execution_mismatch_is_refused_with_its_own_reason() {
    type Edit = Box<dyn FnOnce(&mut AttemptProof)>;
    let cases: Vec<(&str, &str, Edit)> = vec![
        ("ubuntu-latest", "execution-platform", Box::new(|proof| proof.execution.platform.os = "macos".into())),
        ("ubuntu-latest", "execution-platform", Box::new(|proof| proof.execution.platform.wsl2 = true)),
        ("macos-latest", "execution-platform", Box::new(|proof| proof.execution.platform.architecture = "x86_64".into())),
        ("ubuntu-latest", "execution-platform", Box::new(|proof| proof.execution.platform.target = "aarch64-unknown-linux-gnu".into())),
        ("ubuntu-latest", "execution-tools", Box::new(|proof| proof.execution.tools.nextest = None)),
        ("ubuntu-latest", "execution-build", Box::new(|proof| proof.execution.build.profile = "release".into())),
        ("ubuntu-latest", "execution-build", Box::new(|proof| proof.execution.build.flags = vec!["-Copt-level=3".into()])),
        ("ubuntu-latest", "execution-build", Box::new(|proof| proof.execution.build.config_sha256 = "f".repeat(64))),
        ("windows-latest", "execution-build", Box::new(|proof| proof.execution.build.linker = "lld-link".into())),
        ("ubuntu-latest", "execution-features", Box::new(|proof| proof.execution.build.features = vec!["serde".into()])),
        (
            "ubuntu-latest",
            "execution-filter",
            Box::new(|proof| proof.coverage.selection = Selection::Tests { filter: Some("test(=one)".into()), listing: LISTING_NAME.into() }),
        ),
        (
            "ubuntu-latest",
            "execution-filter",
            Box::new(|proof| proof.coverage.selection = Selection::Command { argv: vec!["just".into()], target_kinds: Vec::new() }),
        ),
        ("ubuntu-latest", "execution-checkout", Box::new(|proof| proof.checkout.isolation = Isolation::Shared)),
        (
            "ubuntu-latest",
            "execution-checkout",
            Box::new(|proof| proof.checkout.after.untracked = evidence_client::contracts::CheckOutcome::Fail),
        ),
        ("wsl2-ubuntu", "execution-mode", Box::new(|proof| {
            proof.execution.mode = ExecutionMode::Native;
            proof.execution.archive = None;
        })),
        ("wsl2-ubuntu", "execution-archive", Box::new(|proof| {
            proof.execution.archive.as_mut().expect("archive").verdict = ArchiveVerdict::Rejected;
        })),
        ("ubuntu-latest", "execution-proof-unavailable", Box::new(|proof| {
            proof.coverage.references[0].name = "absent.txt".into();
        })),
    ];
    for (environment, code, edit) in cases {
        let result = judged(environment, edit);
        let target = cell(environment, "L1");
        assert_ne!(state(&result, &target), CellState::Accepted, "{code} on {environment}: {result:?}");
        let reasons = reasons(&result, &target);
        assert!(reasons.iter().any(|reason| reason.starts_with(&format!("{code}: "))), "{code}: {reasons:?}");
        let outcome = &result.outcomes[0];
        assert_eq!((outcome.outcome.as_str(), outcome.reason.as_deref()), ("unproved", Some(code)), "{code}");
    }
}

#[test]
fn backends_companions_and_proof_bytes_are_required_where_the_plan_names_them() {
    let document = collection_with("ubuntu-latest", "pass", None, &["tmux"]);
    let mut cell_row = l1("ubuntu-latest");
    cell_row["backends"] = json!(["tmux"]);
    let proof = proof_for(&document, "ubuntu-latest", |_| {});
    let result = decide(plan(json!([cell_row.clone()]), |_| {}), vec![candidate_with(&document, "ubuntu-latest", Some(proof))], &Bytes);
    assert!(reasons(&result, &cell("ubuntu-latest", "L1")).iter().any(|reason| reason.starts_with("execution-backends: ")), "{result:?}");

    let proof = proof_for(&document, "ubuntu-latest", |proof| proof.coverage.backends = vec!["tmux".into()]);
    let result = decide(plan(json!([cell_row]), |_| {}), vec![candidate_with(&document, "ubuntu-latest", Some(proof.clone()))], &Bytes);
    assert_eq!(state(&result, &cell("ubuntu-latest", "L1")), CellState::Accepted, "{result:?}");
    let result = decide(
        plan(json!([{"package": "alpha", "environment": "ubuntu-latest", "gate": "L1", "reusable": true, "backends": ["tmux"]}]), |_| {}),
        vec![candidate_with(&document, "ubuntu-latest", Some(proof))],
        &NoMembers,
    );
    assert!(
        reasons(&result, &cell("ubuntu-latest", "L1")).iter().any(|reason| reason.starts_with("execution-proof-unavailable: ")),
        "the same proof without its member bytes proves nothing: {result:?}"
    );

    let mut with_companion = l1("ubuntu-latest");
    with_companion["companions"] = json!([{"name": "schema-check"}]);
    let proof = proof_for(&document, "ubuntu-latest", |_| {});
    let result = decide(plan(json!([with_companion.clone()]), |_| {}), vec![candidate_with(&document, "ubuntu-latest", Some(proof))], &Bytes);
    assert!(reasons(&result, &cell("ubuntu-latest", "L1")).iter().any(|reason| reason.starts_with("execution-companions: ")), "{result:?}");
    let proof = proof_for(&document, "ubuntu-latest", |proof| {
        proof.coverage.companions = vec![CompanionActivity { name: "schema-check".into(), outcome: "pass".into(), references: vec![LISTING_NAME.into()] }];
    });
    let result = decide(plan(json!([with_companion]), |_| {}), vec![candidate_with(&document, "ubuntu-latest", Some(proof))], &Bytes);
    assert_eq!(state(&result, &cell("ubuntu-latest", "L1")), CellState::Accepted, "{result:?}");
}

#[test]
fn a_plan_without_the_environment_record_credits_no_proof_bearing_pass() {
    let document = collection("ubuntu-latest", "pass", None);
    let proof = proof_for(&document, "ubuntu-latest", |_| {});
    let plan = plan(json!([l1("ubuntu-latest")]), |plan| {
        plan.as_object_mut().expect("object").remove("environments");
    });
    let result = decide(plan, vec![candidate_with(&document, "ubuntu-latest", Some(proof))], &Bytes);
    assert!(
        reasons(&result, &cell("ubuntu-latest", "L1")).iter().any(|reason| reason.starts_with("execution-contract-unknown: ")),
        "{result:?}"
    );
}

#[test]
fn a_legacy_pass_without_proof_keeps_its_standing_and_a_failing_proof_never_hides_a_failure() {
    let pass = collection("ubuntu-latest", "pass", None);
    let result = decide(plan(json!([l1("ubuntu-latest")]), |_| {}), vec![candidate_with(&pass, "ubuntu-latest", None)], &Bytes);
    assert_eq!(state(&result, &cell("ubuntu-latest", "L1")), CellState::Accepted, "no proof is the earlier contract: {result:?}");
    assert_eq!(result.accepted_evidence[0].execution, None);

    let failure = collection("ubuntu-latest", "fail", None);
    let broken = proof_for(&failure, "ubuntu-latest", |proof| proof.checkout.isolation = Isolation::Shared);
    let result = decide(
        plan(json!([l1("ubuntu-latest")]), |_| {}),
        vec![candidate_with(&failure, "ubuntu-latest", Some(broken))],
        &NoMembers,
    );
    assert!(result.failures.contains(&cell("ubuntu-latest", "L1")), "a failure with unusable proof still blocks: {result:?}");
    assert_eq!(result.outcomes[0].outcome.as_str(), "failed");
}

#[test]
fn an_exact_narrowed_pass_from_another_environment_must_satisfy_its_own_contract() {
    let filter = "test(=reads_the_fixture)";
    let narrowed = json!([{"package": "alpha", "environment": "macos-latest", "gate": "L1", "reusable": true, "test_filter": filter}]);
    let document = collection("windows-latest", "pass", Some(filter));
    let narrowed_selection = |proof: &mut AttemptProof| {
        proof.coverage.selection = Selection::Tests { filter: Some(filter.into()), listing: LISTING_NAME.into() };
    };
    let proof = proof_for(&document, "windows-latest", narrowed_selection);
    let result = decide(plan(narrowed.clone(), |_| {}), vec![candidate_with(&document, "windows-latest", Some(proof))], &Bytes);
    assert_eq!(state(&result, &cell("macos-latest", "L1")), CellState::Accepted, "a Windows host proves the exact filter: {result:?}");

    let proof = proof_for(&document, "windows-latest", |proof| {
        narrowed_selection(proof);
        proof.execution.platform.os = "macos".into();
    });
    let result = decide(plan(narrowed, |_| {}), vec![candidate_with(&document, "windows-latest", Some(proof))], &Bytes);
    let reasons = reasons(&result, &cell("macos-latest", "L1"));
    assert!(reasons.iter().any(|reason| reason.starts_with("execution-platform: ")), "checked against windows-latest: {reasons:?}");
}

#[test]
fn a_pinned_nextest_and_runner_tools_are_compared_exactly() {
    let document = collection("ubuntu-latest", "pass", None);
    let pinned = |plan: &mut Value| {
        plan["environments"][0]["build"]["nextest"] = json!("0.9.99");
    };
    let proof = proof_for(&document, "ubuntu-latest", |_| {});
    let result = decide(plan(json!([l1("ubuntu-latest")]), pinned), vec![candidate_with(&document, "ubuntu-latest", Some(proof))], &Bytes);
    assert!(reasons(&result, &cell("ubuntu-latest", "L1")).iter().any(|reason| reason.starts_with("execution-tools: ")), "{result:?}");
    let proof = proof_for(&document, "ubuntu-latest", |proof| {
        proof.execution.tools.nextest = Some("0.9.99".into());
        proof.execution.tools.others = vec![ToolVersion { name: "just".into(), version: "1.40.0".into() }];
    });
    let result = decide(plan(json!([l1("ubuntu-latest")]), pinned), vec![candidate_with(&document, "ubuntu-latest", Some(proof))], &Bytes);
    assert_eq!(state(&result, &cell("ubuntu-latest", "L1")), CellState::Accepted, "{result:?}");
}

/// A command proof that qualifies under [`environments`] for `target`'s
/// lint or check, natively, with default features and no companions.
pub(crate) fn command_proof(target: &CellKey, target_kinds: &[&str]) -> AttemptProof {
    let document = collection(&target.environment, "pass", None);
    let id = document["observations"][0]["observation_id"].as_str().expect("id").to_owned();
    let mut proof = qualifying(&record_of(&document, &target.environment), &id);
    proof.binding.cell = target.clone();
    proof.execution.tools.nextest = None;
    proof.coverage.selection = Selection::Command {
        argv: vec!["just".to_owned(), target.gate.clone()],
        target_kinds: target_kinds.iter().map(|kind| (*kind).to_owned()).collect(),
    };
    proof.coverage.references = Vec::new();
    proof
}

/// The version-9 fixture plan with [`environments`]' build settings merged
/// into its environment records and `alpha`'s ubuntu L1 widened to the whole
/// tier, so a check there can be covered by it.
fn v9_plan() -> Plan {
    let mut plan: Value = serde_json::from_str(include_str!(
        "../../../../scripts/ci/fixtures/resolved-plan/plan-v9-reporting.json"
    ))
    .expect("JSON");
    let settings = environments();
    for list in ["environments", "reporting_environments"] {
        for record in plan[list].as_array_mut().expect("records") {
            let full = settings.as_array().unwrap().iter().find(|full| full["name"] == record["name"]).expect("known");
            record["build"] = full["build"].clone();
        }
    }
    for list in ["cells", "reporting_requirements"] {
        for row in plan[list].as_array_mut().expect("rows") {
            if row["package"] == "alpha" && row["environment"] == "ubuntu-latest" && row["gate"] == "L1" {
                let owner = if list == "cells" { row.as_object_mut() } else { row["coverage"].as_object_mut() };
                owner.expect("object").remove("test_filter");
            }
        }
    }
    Plan::from_value(&lossless(&plan), "plan.json").expect("a valid plan")
}

#[test]
fn only_a_native_full_tier_l1_pass_on_its_own_environment_stands_in_for_its_check() {
    let check = cell("ubuntu-latest", "check");
    let document = collection("ubuntu-latest", "pass", None);
    let native = proof_for(&document, "ubuntu-latest", |_| {});
    let result = decide(v9_plan(), vec![candidate_with(&document, "ubuntu-latest", Some(native))], &Bytes);
    assert_eq!(state(&result, &check), CellState::Accepted, "{result:?}");
    let decision = result.decisions.iter().find(|decision| decision.cell == check).expect("decided");
    let entry = decision.evidence.as_ref().expect("an accepted check names its evidence");
    assert_eq!(entry.get("covered_by").and_then(Json::as_str), Some("L1"));
    assert!(result.decided_acceptance);

    let archived = proof_for(&document, "ubuntu-latest", |proof| {
        proof.execution.mode = ExecutionMode::Archive;
        proof.execution.archive = Some(ArchiveProof {
            verdict: ArchiveVerdict::Verified,
            build_key: "a1a1a1a1a1a1a1a1".to_owned(),
            archive_sha256: "e".repeat(64),
        });
    });
    let result = decide(v9_plan(), vec![candidate_with(&document, "ubuntu-latest", Some(archived))], &Bytes);
    assert_eq!(state(&result, &cell("ubuntu-latest", "L1")), CellState::Accepted, "a verified archive proves the L1");
    assert_ne!(state(&result, &check), CellState::Accepted, "{result:?}");
    assert!(reasons(&result, &check).iter().any(|reason| reason.starts_with("check-not-covered: ")), "{result:?}");
}

/// One `alpha` L1 collection on ubuntu at `head` holding `outcomes` in
/// order; `links[i]` names the index observation `i` retries.
fn attempts(head: &str, outcomes: &[&str], links: &[Option<usize>]) -> Value {
    let mut ids: Vec<String> = Vec::new();
    let mut observations = Vec::new();
    for (index, outcome) in outcomes.iter().enumerate() {
        let mut observation = collection("ubuntu-latest", outcome, None)["observations"][0].clone();
        observation["scope_identity"] = json!(format!("{index:016x}"));
        let body = observation.as_object_mut().expect("object");
        body.remove("observation_id");
        if let Some(Some(link)) = links.get(index) {
            body.insert("retry_of".into(), json!(ids[*link]));
        }
        let id = evidence_client::canonical::observation_identity(lossless(&observation).as_object().expect("object"));
        observation["observation_id"] = json!(id);
        ids.push(id);
        observations.push(observation);
    }
    sort_observations(&mut observations);
    json!({"schema_version": 3, "environment": "ubuntu-latest", "head": head, "tree": TREE, "observations": observations})
}

/// A collection lists its observations sorted by ID.
fn sort_observations(observations: &mut [Value]) {
    observations.sort_by(|a, b| a["observation_id"].as_str().cmp(&b["observation_id"].as_str()));
}

fn decided_at(head: &str, documents: &[(&str, Value)], git: Commits) -> evidence_client::CellDecision {
    let candidates: Vec<Candidate> = documents
        .iter()
        .map(|(commit, document)| Candidate {
            commit: ObjectId((*commit).to_owned()),
            ..candidate_with(document, "ubuntu-latest", None)
        })
        .collect();
    let request = VerificationRequest::every_cell(
        RepositoryContext::rusty_biscuit(), Scope::Main, ObjectId(head.to_owned()), plan(json!([l1("ubuntu-latest")]), |_| {}),
    )
    .expect("request");
    let result = ready(decide_with(&request, &candidates, &CommandCandidates::default(), &git, &Bytes)).expect("decides");
    result.decisions.into_iter().next().expect("one decision")
}

#[test]
fn retries_order_attempts_only_through_valid_links_or_ancestry() {
    let (left, right) = ("1".repeat(40), "2".repeat(40));
    let git = || {
        Commits(BTreeMap::from([
            (HEAD.to_owned(), (TREE.to_owned(), Vec::new())),
            (left.clone(), (TREE.to_owned(), Vec::new())),
            (right.clone(), (TREE.to_owned(), Vec::new())),
        ]))
    };
    let retried = attempts(HEAD, &["fail", "pass"], &[None, Some(0)]);
    let decision = decided_at(HEAD, &[(HEAD, retried.clone())], git());
    assert_eq!(decision.state, CellState::Accepted, "a passing retry supersedes: {decision:?}");

    let unordered = attempts(HEAD, &["fail", "pass"], &[None, None]);
    let decision = decided_at(HEAD, &[(HEAD, unordered)], git());
    assert_ne!(decision.state, CellState::Accepted, "same commit, no link: {decision:?}");

    let decision = decided_at(HEAD, &[(&left, attempts(&left, &["pass"], &[])), (&right, attempts(&right, &["fail"], &[]))], git());
    assert_ne!(decision.state, CellState::Accepted, "divergent commits order nothing: {decision:?}");

    let mut cyclic = retried.clone();
    let observations = cyclic["observations"].as_array_mut().expect("observations");
    let linked = observations.iter().position(|observation| observation.get("retry_of").is_some()).expect("a retry");
    let retry = observations[linked]["observation_id"].clone();
    observations[1 - linked]["retry_of"] = retry;
    let decision = decided_at(HEAD, &[(HEAD, cyclic)], git());
    assert_eq!((decision.state, decision.candidates.len()), (CellState::Missing, 0), "a cycle refuses the collection: {decision:?}");

    let mut dangling = retried;
    for observation in dangling["observations"].as_array_mut().expect("observations") {
        if observation.get("retry_of").is_some() {
            observation["retry_of"] = json!("ab".repeat(32));
        }
    }
    let decision = decided_at(HEAD, &[(HEAD, dangling)], git());
    assert_eq!((decision.state, decision.candidates.len()), (CellState::Missing, 0), "a dangling link refuses the collection: {decision:?}");
}
