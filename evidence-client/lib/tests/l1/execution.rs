//! L1: execution qualification of attempt proofs, through `decide_with`.
//!
//! Each case is one edit to a proof that qualifies under the plan's
//! environment table (the four `environments.json` version-3 records), so a
//! refusal names exactly the part of the contract the edit broke.

use std::collections::BTreeMap;

use evidence_client::canonical::{Json, canonical, load_strict};
use evidence_client::contracts::{
    ArchiveProof, ArchiveVerdict, AttemptProof, CellRecord, CompanionActivity, ExecutionMode, Isolation,
    FilterKind, Observation, Selection, SupplementalRef, TestFilter, ToolVersion,
};
use evidence_client::git_inputs::ObjectId;
use evidence_client::keys::InputDescriptor;
use evidence_client::recording::observe;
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
/// The committed toolchain the fixture plans state (`rust_toolchain`).
pub(crate) const TOOLCHAIN: &str = "1.98.1";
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
pub(crate) fn platform_of(environment: &str) -> (&'static str, bool, &'static str, &'static str, &'static str) {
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
    proof.execution.tools.rust = Some(TOOLCHAIN.to_owned());
    let (os, wsl2, architecture, target, linker) = platform_of(&proof.binding.cell.environment);
    let platform = &mut proof.execution.platform;
    platform.os = os.to_owned();
    platform.wsl2 = wsl2;
    platform.architecture = architecture.to_owned();
    platform.target = Some(target.to_owned());
    let build = proof.execution.build.as_mut().expect("a Rust-bearing proof");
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

pub(crate) fn lossless(value: &Value) -> Json {
    load_strict(value.to_string().as_bytes(), usize::MAX).expect("loads")
}

fn plan(cells: Value, extra: impl FnOnce(&mut Value)) -> Plan {
    let mut plan = json!({"schema_version": 10, "cells": cells, "environments": environments(), "rust_toolchain": TOOLCHAIN});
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
    collection_of("alpha", "L1", environment, outcome, filter.map(crate::common::test_input).as_ref(), backends)
}

/// One `package` `gate` observation on `environment`, otherwise as
/// [`collection_with`].
fn collection_of(package: &str, gate: &str, environment: &str, outcome: &str, filter: Option<&TestFilter>, backends: &[&str]) -> Value {
    let passed = outcome == "pass";
    let mut cell = json!({
        "backends": backends, "completion": "complete",
        "counts": {"errored": 0, "failed": if passed { 0 } else { 1 }, "passed": if passed { 9 } else { 8 }, "skipped": 1, "total": 10},
        "duration_s": 35, "exit_code": if passed { 0 } else { 100 }, "gate": gate,
        "gate_input_identity": "deadbeefcafe", "outcome": outcome, "package": package, "report": "alpha-L1.xml",
    });
    if !passed {
        cell["failed_tests"] = json!(["alpha::tests::broken"]);
    }
    if let Some(filter) = filter {
        cell["test_filter"] = json!(filter.expression);
        if filter.kind == FilterKind::TestCode {
            cell["filter_kind"] = json!("test-code");
        }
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
        source: Source::Record {
            index_key: format!(
                "rb/main/{}/{environment}/{}/tree-{TREE}.json",
                document["observations"][0]["cell"]["package"].as_str().expect("package"),
                document["observations"][0]["cell"]["gate"].as_str().expect("gate"),
            ),
            revision: "rev".into(),
        },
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

fn filter_of(cell: &Value, expression: &str) -> TestFilter {
    if cell["filter_kind"] == "test-code" { crate::common::test_code(expression) } else { crate::common::test_input(expression) }
}

/// `document` as the single group of a version-1 record, so the shared proof
/// builder can bind to it.
fn record_of(document: &Value, environment: &str) -> CellRecord {
    use evidence_client::contracts::{CellRecordHeader, CollectionGroup};
    let bytes = canonical(&lossless(document)).into_bytes();
    let id = document["observations"][0]["observation_id"].as_str().expect("id");
    let group = CollectionGroup::from_original(&bytes, &[id]).expect("a group");
    let tree = document["tree"].as_str().expect("tree").to_owned();
    let header = CellRecordHeader {
        repository_id: RepositoryContext::rusty_biscuit().repository_id,
        scope: "main".to_owned(),
        cell: CellKey {
            package: document["observations"][0]["cell"]["package"].as_str().expect("package").to_owned(),
            environment: environment.to_owned(),
            gate: document["observations"][0]["cell"]["gate"].as_str().expect("gate").to_owned(),
        },
        inputs: match document["observations"][0]["cell"]["test_filter"].as_str() {
            Some(filter) => InputDescriptor::narrowed(&filter_of(&document["observations"][0]["cell"], filter), ObjectId(tree))
                .segments()
                .expect("segments")
                .join("/"),
            None => format!("tree-{tree}"),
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
        ("ubuntu-latest", "execution-platform", Box::new(|proof| proof.execution.platform.target = Some("aarch64-unknown-linux-gnu".into()))),
        ("ubuntu-latest", "execution-tools", Box::new(|proof| proof.execution.tools.nextest = None)),
        ("ubuntu-latest", "execution-build", Box::new(|proof| proof.execution.build.as_mut().unwrap().profile = "release".into())),
        ("ubuntu-latest", "execution-build", Box::new(|proof| proof.execution.build.as_mut().unwrap().flags = vec!["-Copt-level=3".into()])),
        ("ubuntu-latest", "execution-build", Box::new(|proof| proof.execution.build.as_mut().unwrap().config_sha256 = "f".repeat(64))),
        ("windows-latest", "execution-build", Box::new(|proof| proof.execution.build.as_mut().unwrap().linker = "lld-link".into())),
        ("ubuntu-latest", "execution-features", Box::new(|proof| proof.execution.build.as_mut().unwrap().features = vec!["serde".into()])),
        (
            "ubuntu-latest",
            "execution-filter",
            Box::new(|proof| proof.coverage.selection = Selection::Tests { filter: Some(crate::common::test_input("test(=one)")), listing: LISTING_NAME.into() }),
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
fn an_archive_of_another_build_is_refused_at_its_own_commit_and_counts_at_one_with_the_same_inputs() {
    let merge = "d".repeat(40);
    let git = Commits(BTreeMap::from([
        (HEAD.to_owned(), (TREE.to_owned(), Vec::new())),
        (merge.clone(), (TREE.to_owned(), vec![HEAD.to_owned()])),
    ]));
    let document = collection("ubuntu-latest", "pass", None);
    let proof = proof_for(&document, "ubuntu-latest", |proof| {
        proof.execution.mode = ExecutionMode::Archive;
        proof.execution.archive = Some(ArchiveProof {
            verdict: ArchiveVerdict::Verified,
            build_key: "a1a1a1a1a1a1a1a1".to_owned(),
            archive_sha256: "e".repeat(64),
        });
    });
    let target = cell("ubuntu-latest", "L1");
    let decide_at = |head: &str, planned_build: &str| {
        let mut row = l1("ubuntu-latest");
        row["build"] = json!(planned_build);
        let plan = plan(json!([row]), |plan| {
            plan["head"] = json!(head);
            plan["builds"] = json!([{"key": planned_build, "identity": {"features": ""}}]);
        });
        let request = VerificationRequest::every_cell(RepositoryContext::rusty_biscuit(), Scope::Main, ObjectId(head.to_owned()), plan)
            .expect("request");
        let candidates = [candidate_with(&document, "ubuntu-latest", Some(proof.clone()))];
        ready(decide_with(&request, &candidates, &CommandCandidates::default(), &git, &Bytes)).expect("decides")
    };

    let own = decide_at(HEAD, "a1a1a1a1a1a1a1a1");
    assert_eq!(state(&own, &target), CellState::Accepted, "{own:?}");
    let other_build = decide_at(HEAD, "b2b2b2b2b2b2b2b2");
    assert_ne!(state(&other_build, &target), CellState::Accepted, "{other_build:?}");
    assert!(reasons(&other_build, &target).iter().any(|reason| reason.starts_with("execution-archive: ")), "{other_build:?}");
    let merged = decide_at(&merge, "b2b2b2b2b2b2b2b2");
    assert_eq!(state(&merged, &target), CellState::Accepted, "{merged:?}");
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
fn a_pass_without_proof_keeps_its_standing_only_under_an_older_plan_and_a_failing_proof_never_hides_a_failure() {
    let pass = collection("ubuntu-latest", "pass", None);
    let result = decide(plan(json!([l1("ubuntu-latest")]), |_| {}), vec![candidate_with(&pass, "ubuntu-latest", None)], &Bytes);
    assert_eq!(state(&result, &cell("ubuntu-latest", "L1")), CellState::Accepted, "a version-10 plan is the earlier contract: {result:?}");
    assert_eq!(result.accepted_evidence[0].execution, None);

    let result = decide(v11_plan(), vec![candidate_with(&pass, "ubuntu-latest", None)], &Bytes);
    let target = cell("ubuntu-latest", "L1");
    assert_ne!(state(&result, &target), CellState::Accepted, "{result:?}");
    assert!(result.accepted_evidence.iter().all(|accepted| accepted.cell != target), "{result:?}");
    assert!(
        reasons(&result, &target).iter().any(|reason| reason.starts_with("execution-unproved: ")),
        "{:?}",
        reasons(&result, &target)
    );
    let outcome = result.outcomes.iter().find(|outcome| outcome.cell == target).expect("an outcome");
    assert_eq!((outcome.outcome.as_str(), outcome.reason.as_deref()), ("unproved", Some("execution-unproved")));
    let check = cell("ubuntu-latest", "check");
    assert_ne!(state(&result, &check), CellState::Accepted, "an unproved L1 stands in for no check: {result:?}");

    for plan in [plan(json!([l1("ubuntu-latest")]), |_| {}), v11_plan()] {
        let failure = collection("ubuntu-latest", "fail", None);
        let broken = proof_for(&failure, "ubuntu-latest", |proof| proof.checkout.isolation = Isolation::Shared);
        for proof in [Some(broken), None] {
            let result = decide(plan.clone(), vec![candidate_with(&failure, "ubuntu-latest", proof)], &NoMembers);
            assert!(result.failures.contains(&target), "a failure with unusable or absent proof still blocks: {result:?}");
            let outcome = result.outcomes.iter().find(|outcome| outcome.cell == target).expect("an outcome");
            assert_eq!(outcome.outcome.as_str(), "failed");
        }
    }
}

#[test]
fn a_receipt_without_proof_is_unproved_under_a_version_11_plan() {
    let receipt = |version: u64| {
        json!({
            "base": "a".repeat(40),
            "cells": [{"backends": [], "completion": "complete",
                       "counts": {"errored": 0, "failed": 0, "passed": 9, "skipped": 1, "total": 10},
                       "duration_s": 35, "exit_code": 0, "gate": "L1", "gate_input_identity": "deadbeefcafe",
                       "outcome": "pass", "package": "alpha", "report": "alpha-L1.xml"}],
            "completion": "complete", "environment": "ubuntu-latest", "head": HEAD,
            "host": {"kernel": "fixture", "os": "fixture", "report_dir": "/evidence/run"},
            "schema_version": version, "scope_identity": "0123456789abcdef", "tree": TREE,
        })
    };
    let target = cell("ubuntu-latest", "L1");
    for (version, source) in [
        (1, Source::Legacy { key: format!("legacy/ubuntu-latest/{TREE}.json") }),
        (2, Source::Note),
    ] {
        let candidate = || Candidate {
            environment: "ubuntu-latest".to_owned(),
            commit: ObjectId(HEAD.to_owned()),
            rank: 0,
            source: source.clone(),
            document: CandidateDocument::Value(lossless(&receipt(version))),
            found_for: Vec::new(),
            proofs: BTreeMap::new(),
        };
        let result = decide(plan(json!([l1("ubuntu-latest")]), |_| {}), vec![candidate()], &Bytes);
        assert_eq!(state(&result, &target), CellState::Accepted, "version {version} under a version-10 plan: {result:?}");
        let result = decide(v11_plan(), vec![candidate()], &Bytes);
        assert_ne!(state(&result, &target), CellState::Accepted, "version {version}: {result:?}");
        assert!(
            reasons(&result, &target).iter().any(|reason| reason.starts_with("execution-unproved: ")),
            "version {version}: {:?}",
            reasons(&result, &target)
        );
    }
}

#[test]
fn an_advisory_reports_a_proofless_pass_as_unproved_and_a_proven_one_as_passed() {
    use evidence_client::qualification::{Advisory, AdvisoryBinding, Outcome};
    let pass = collection("ubuntu-latest", "pass", None);
    let target = cell("ubuntu-latest", "L1");
    let binding = || AdvisoryBinding { plan_sha256: "a".repeat(64), head: ObjectId(HEAD.to_owned()) };
    for (proof, expected) in [
        (None, (Outcome::Unproved, Some("execution-unproved"))),
        (Some(proof_for(&pass, "ubuntu-latest", |_| {})), (Outcome::Passed, None)),
    ] {
        let result = decide_v11(vec![candidate_with(&pass, "ubuntu-latest", proof)], &Bytes);
        let advisory = Advisory::from_result(&result, &v11_plan(), binding()).expect("an advisory");
        let reported = advisory.outcomes.iter().find(|outcome| outcome.cell == target).expect("reported");
        assert_eq!((reported.outcome, reported.reason.as_deref()), expected, "{:?}", result.rejections);
    }
}

#[test]
fn an_exact_narrowed_pass_from_another_environment_must_satisfy_its_own_contract() {
    let filter = "test(=reads_the_fixture)";
    let narrowed = json!([{"package": "alpha", "environment": "macos-latest", "gate": "L1", "reusable": true, "test_filter": filter}]);
    let document = collection("windows-latest", "pass", Some(filter));
    let narrowed_selection = |proof: &mut AttemptProof| {
        proof.coverage.selection = Selection::Tests { filter: Some(crate::common::test_input(filter)), listing: LISTING_NAME.into() };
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

/// One attempt: what it ran, and where and on which tree it ran it.
#[derive(Clone)]
struct Attempt {
    package: &'static str,
    environment: &'static str,
    gate: &'static str,
    filter: Option<TestFilter>,
    commit: &'static str,
}

/// A commit whose tree is not [`TREE`], in the history of [`HEAD`].
const EARLIER: &str = "dddddddddddddddddddddddddddddddddddddddd";
const EARLIER_TREE: &str = "eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee";

impl Attempt {
    /// The attempt as the plan cell that asks for exactly it.
    fn planned(&self) -> Value {
        let mut row = json!({"package": self.package, "environment": self.environment, "gate": self.gate, "reusable": true});
        if let Some(filter) = &self.filter {
            row["test_filter"] = json!(filter.expression);
            row["filter_kind"] = json!(filter.kind.as_str());
        }
        row
    }

    /// A passing, otherwise qualifying record of the attempt.
    fn passed(&self) -> Candidate {
        let mut document = collection_of(self.package, self.gate, self.environment, "pass", self.filter.as_ref(), &[]);
        if self.commit == EARLIER {
            document["head"] = json!(EARLIER);
            document["tree"] = json!(EARLIER_TREE);
        }
        let proof = proof_for(&document, self.environment, |proof| {
            proof.coverage.selection = Selection::Tests { filter: self.filter.clone(), listing: LISTING_NAME.into() };
            if self.gate == "browser" {
                proof.execution.tools.others =
                    vec![ToolVersion { name: observe::BROWSER.into(), version: "Google Chrome 131.0.6778.85".into() }];
            }
        });
        Candidate { commit: ObjectId(self.commit.to_owned()), ..candidate_with(&document, self.environment, Some(proof)) }
    }

    /// Whether this attempt's pass satisfies the cell `wanted` asks for.
    fn satisfies(&self, wanted: &Attempt) -> bool {
        let git = Commits(BTreeMap::from([
            (HEAD.to_owned(), (TREE.to_owned(), vec![EARLIER.to_owned()])),
            (EARLIER.to_owned(), (EARLIER_TREE.to_owned(), Vec::new())),
        ]));
        let request = VerificationRequest::every_cell(
            RepositoryContext::rusty_biscuit(),
            Scope::Main,
            ObjectId(HEAD.to_owned()),
            plan(json!([wanted.planned()]), |_| {}),
        )
        .expect("request");
        let result = ready(decide_with(&request, &[self.passed()], &CommandCandidates::default(), &git, &Bytes)).expect("decides");
        let accepted = result.decisions[0].state == CellState::Accepted;
        assert_eq!(accepted, result.accepted_evidence.len() == 1, "{result:?}");
        accepted
    }
}

/// A narrowed cell takes only its own result. Each row changes one thing
/// about a pass that satisfies it.
#[test]
fn a_narrowed_pass_satisfies_only_the_same_tests_for_the_same_reason() {
    use crate::common::{test_code, test_input};
    const FILTER: &str = "(binary_id(=alpha::l1) & test(=one))";
    let asked = |filter: TestFilter| Attempt { package: "alpha", environment: "ubuntu-latest", gate: "L1", filter: Some(filter), commit: HEAD };
    for (kind, other, crosses) in [(test_code as fn(&str) -> TestFilter, test_input as fn(&str) -> TestFilter, false), (test_input, test_code, true)] {
        let wanted = asked(kind(FILTER));
        let name = kind(FILTER).kind.as_str();
        assert!(wanted.satisfies(&wanted), "{name}: the control");
        let refused = [
            ("another package", Attempt { package: "beta", ..wanted.clone() }),
            // Changed-input tests exist only in L1, so no such record can be
            // written for another tier; the test-code pass stands for both.
            ("another tier", Attempt { gate: "L2", filter: Some(test_code(FILTER)), ..wanted.clone() }),
            ("another tree", Attempt { commit: EARLIER, ..wanted.clone() }),
            ("other tests", asked(kind("(binary_id(=alpha::l1) & test(=two))"))),
            ("the same tests for the other reason", asked(other(FILTER))),
            // A whole tier is another selection: a planner reuses it before
            // it narrows, never in place of the narrowed result.
            ("the whole tier", Attempt { filter: None, ..wanted.clone() }),
        ];
        for (why, attempt) in refused {
            assert!(!attempt.satisfies(&wanted), "{name}: {why}");
        }
        for environment in ["macos-latest", "windows-latest", "wsl2-ubuntu"] {
            let attempt = Attempt { environment, ..wanted.clone() };
            assert_eq!(attempt.satisfies(&wanted), crosses, "{name} from {environment}");
        }
    }
}

#[test]
fn a_test_code_pass_proves_its_own_tier_on_each_environment() {
    for gate in ["L1", "L2", "browser"] {
        for environment in ["ubuntu-latest", "macos-latest", "windows-latest", "wsl2-ubuntu"] {
            let filter = Some(crate::common::test_code("(binary_id(=alpha::l1))"));
            let attempt = Attempt { package: "alpha", environment, gate, filter, commit: HEAD };
            assert!(attempt.satisfies(&attempt), "{gate} on {environment}");
        }
    }
}

#[test]
fn a_whole_cell_takes_a_whole_pass_and_no_narrowed_one() {
    let whole = Attempt { package: "alpha", environment: "ubuntu-latest", gate: "L1", filter: None, commit: HEAD };
    assert!(whole.satisfies(&whole));
    for filter in [crate::common::test_code("(binary_id(=alpha::l1))"), crate::common::test_input("(binary_id(=alpha::l1))")] {
        let narrowed = Attempt { filter: Some(filter.clone()), ..whole.clone() };
        assert!(!narrowed.satisfies(&whole), "{filter}");
    }
}

/// A check is satisfied by its environment's whole L1, which compiled every
/// target the check compiles; selected tests compiled some of them.
#[test]
fn a_narrowed_l1_stands_in_for_no_check() {
    let check = cell("ubuntu-latest", "check");
    for filter in [crate::common::test_code("(binary_id(=alpha::l1))"), crate::common::test_input("(binary_id(=alpha::l1))")] {
        let attempt = Attempt { package: "alpha", environment: "ubuntu-latest", gate: "L1", filter: Some(filter.clone()), commit: HEAD };
        for narrowed_plan in [false, true] {
            let result = decide_v11_with(
                |plan| {
                    for list in ["cells", "reporting_requirements"] {
                        for row in plan[list].as_array_mut().expect("rows") {
                            if narrowed_plan && row["package"] == "alpha" && row["environment"] == "ubuntu-latest" && row["gate"] == "L1" {
                                let owner = if list == "cells" { row } else { &mut row["coverage"] };
                                owner["test_filter"] = json!(filter.expression);
                            }
                        }
                    }
                },
                vec![attempt.passed()],
                &Bytes,
            );
            assert_ne!(state(&result, &check), CellState::Accepted, "{filter}, narrowed plan {narrowed_plan}: {result:?}");
        }
    }
}

/// WSL2 runs a relocated archive. A native build there answers another
/// question, whichever cell its result was meant for.
#[test]
fn a_native_wsl2_run_proves_no_narrowed_cell() {
    for (filter, planned) in [
        (crate::common::test_code("(binary_id(=alpha::l1))"), "wsl2-ubuntu"),
        (crate::common::test_input("(binary_id(=alpha::l1))"), "ubuntu-latest"),
    ] {
        let ran = Attempt { package: "alpha", environment: "wsl2-ubuntu", gate: "L1", filter: Some(filter.clone()), commit: HEAD };
        let wanted = Attempt { environment: planned, ..ran.clone() };
        assert!(ran.satisfies(&wanted), "{filter}: a verified archive");
        let mut candidate = ran.passed();
        for proof in candidate.proofs.values_mut() {
            proof.execution.mode = ExecutionMode::Native;
            proof.execution.archive = None;
        }
        let result = decide(plan(json!([wanted.planned()]), |_| {}), vec![candidate], &Bytes);
        assert_ne!(result.decisions[0].state, CellState::Accepted, "{filter}: {result:?}");
    }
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

/// The command a plan whose package records `check_args` `-p <package>` runs
/// for `target`.
pub(crate) fn planned_argv(target: &CellKey) -> Vec<String> {
    match target.gate.as_str() {
        "lint" => ["just", "_lint", &target.package].map(str::to_owned).to_vec(),
        _ => ["cargo", "check", "-p", &target.package].map(str::to_owned).to_vec(),
    }
}

/// A command proof that qualifies under [`environments`] for `target`'s
/// lint or check, natively, with default features and no companions.
pub(crate) fn command_proof(target: &CellKey, target_kinds: &[&str]) -> AttemptProof {
    let document = collection(&target.environment, "pass", None);
    let id = document["observations"][0]["observation_id"].as_str().expect("id").to_owned();
    let mut proof = qualifying(&record_of(&document, &target.environment), &id);
    proof.binding.cell = target.clone();
    proof.execution.tools.nextest = None;
    // `cargo check` and `cargo clippy` build `dev`; the planned lint adds its
    // warning flags.
    proof.execution.build.as_mut().unwrap().profile = observe::COMMAND_PROFILE.to_owned();
    if target.gate == "lint" {
        proof.execution.build.as_mut().unwrap().flags = observe::LINT_FLAGS.iter().map(|flag| (*flag).to_owned()).collect();
    }
    proof.coverage.selection = Selection::Command {
        argv: planned_argv(target),
        target_kinds: target_kinds.iter().map(|kind| (*kind).to_owned()).collect(),
    };
    proof.coverage.references = Vec::new();
    proof
}

/// The version-11 fixture plan with [`environments`]' build settings merged
/// into its environment records and `alpha`'s ubuntu L1 widened to the whole
/// tier, so a check there can be covered by it.
fn v11_plan() -> Plan {
    v11_plan_with(|_| {})
}

/// [`v11_plan`] with `edit` applied to its document last.
fn v11_plan_with(edit: impl FnOnce(&mut Value)) -> Plan {
    Plan::from_value(&lossless(&v11_plan_document(edit)), "plan.json").expect("a valid plan")
}

/// The document [`v11_plan_with`] reads, for a capture that binds it.
pub(crate) fn v11_plan_document(edit: impl FnOnce(&mut Value)) -> Value {
    let mut plan: Value = serde_json::from_str(include_str!(
        "../../../../scripts/ci/fixtures/resolved-plan/plan-v11-reporting.json"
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
    edit(&mut plan);
    plan
}

#[test]
fn only_a_native_full_tier_l1_pass_on_its_own_environment_stands_in_for_its_check() {
    let check = cell("ubuntu-latest", "check");
    let document = collection("ubuntu-latest", "pass", None);
    let native = proof_for(&document, "ubuntu-latest", |_| {});
    let result = decide(v11_plan(), vec![candidate_with(&document, "ubuntu-latest", Some(native))], &Bytes);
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
    let result = decide(v11_plan(), vec![candidate_with(&document, "ubuntu-latest", Some(archived))], &Bytes);
    assert_eq!(state(&result, &cell("ubuntu-latest", "L1")), CellState::Accepted, "a verified archive proves the L1");
    assert_ne!(state(&result, &check), CellState::Accepted, "{result:?}");
    assert!(reasons(&result, &check).iter().any(|reason| reason.starts_with("check-not-covered: ")), "{result:?}");
}

/// `record`'s groups as the durable lookup projects them: one candidate per
/// group, carrying the record's proof of each observation it holds one for.
pub(crate) fn record_candidates(record: &CellRecord) -> Vec<Candidate> {
    record
        .groups()
        .iter()
        .map(|group| {
            let observations: Vec<Value> = group
                .observations()
                .iter()
                .map(|observation| serde_json::from_str(&canonical(&Json::Object(observation.value().clone()))).expect("JSON"))
                .collect();
            let document = json!({
                "schema_version": 3, "environment": group.environment(), "head": group.head(), "tree": group.tree(),
                "observations": observations,
            });
            let proofs = group
                .observations()
                .iter()
                .filter_map(|observation| record.attempt_proof(observation.id()).map(|proof| (observation.id().to_owned(), proof.clone())))
                .collect();
            Candidate {
                commit: ObjectId(group.head().to_owned()),
                proofs,
                ..candidate_with(&document, group.environment(), None)
            }
        })
        .collect()
}

/// Decides `candidates` against the version-11 [`v11_plan`].
pub(crate) fn decide_v11(candidates: Vec<Candidate>, availability: &dyn Availability) -> VerificationResult {
    decide(v11_plan(), candidates, availability)
}

/// [`decide_v11`] under [`v11_plan_with`]`(edit)`.
pub(crate) fn decide_v11_with(
    edit: impl FnOnce(&mut Value),
    candidates: Vec<Candidate>,
    availability: &dyn Availability,
) -> VerificationResult {
    decide(v11_plan_with(edit), candidates, availability)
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

#[test]
fn the_compiler_is_compared_with_the_committed_toolchain() {
    for environment in ["ubuntu-latest", "windows-latest", "macos-latest", "wsl2-ubuntu"] {
        let target = cell(environment, "L1");
        let spelled = judged(environment, |proof| proof.execution.tools.rust = Some(format!("rustc {TOOLCHAIN} (0123abcd 2026-10-01)")));
        assert_eq!(state(&spelled, &target), CellState::Accepted, "`rustc --version` names the same release: {spelled:?}");
        let overridden = judged(environment, |proof| proof.execution.tools.rust = Some("1.90.0".into()));
        assert_ne!(state(&overridden, &target), CellState::Accepted, "{environment}");
        assert!(
            reasons(&overridden, &target).iter().any(|reason| reason.starts_with("execution-toolchain: ") && reason.contains("\"1.90.0\"")),
            "{environment}: {:?}",
            reasons(&overridden, &target)
        );
    }

    // A version-10 plan states no toolchain; its proofs keep their standing.
    let document = collection("ubuntu-latest", "pass", None);
    let older = proof_for(&document, "ubuntu-latest", |proof| proof.execution.tools.rust = Some("1.90.0".into()));
    let unstated = plan(json!([l1("ubuntu-latest")]), |plan| {
        plan.as_object_mut().expect("object").remove("rust_toolchain");
    });
    let result = decide(unstated, vec![candidate_with(&document, "ubuntu-latest", Some(older.clone()))], &Bytes);
    assert_eq!(state(&result, &cell("ubuntu-latest", "L1")), CellState::Accepted, "{result:?}");

    // A version-11 plan that states none proves no compiler at all.
    let control = proof_for(&document, "ubuntu-latest", |_| {});
    let unstated = v11_plan_with(|plan| {
        plan.as_object_mut().expect("object").remove("rust_toolchain");
    });
    let result = decide(unstated, vec![candidate_with(&document, "ubuntu-latest", Some(control))], &Bytes);
    assert!(
        reasons(&result, &cell("ubuntu-latest", "L1")).iter().any(|reason| reason.starts_with("execution-toolchain: ")),
        "{result:?}"
    );
}

/// The version-11 fixture with `alpha`'s ubuntu L1 requirement declaring
/// `tools` and the ubuntu environment provisioning Node and pnpm or not.
fn tooled_plan(tools: &[&str], node_pnpm: bool) -> Plan {
    v11_plan_with(|plan| {
        for row in plan["reporting_requirements"].as_array_mut().expect("rows") {
            if row["package"] == "alpha" && row["environment"] == "ubuntu-latest" && row["gate"] == "L1" {
                row["coverage"]["invocation"]["runner_tools"] = json!(tools);
            }
        }
        for list in ["environments", "reporting_environments"] {
            for record in plan[list].as_array_mut().expect("records") {
                if record["name"] == "ubuntu-latest" {
                    record["capabilities"]["node_pnpm"] = json!(node_pnpm);
                }
            }
        }
    })
}

#[test]
fn runner_tools_and_capabilities_are_proved_in_their_own_form_where_the_gate_uses_them() {
    let target = cell("ubuntu-latest", "L1");
    let document = collection("ubuntu-latest", "pass", None);
    let decided = |tools: &[&str], node_pnpm: bool, recorded: &[(&str, &str)]| {
        let proof = proof_for(&document, "ubuntu-latest", |proof| {
            proof.execution.tools.others =
                recorded.iter().map(|(name, version)| ToolVersion { name: (*name).into(), version: (*version).into() }).collect();
        });
        decide(tooled_plan(tools, node_pnpm), vec![candidate_with(&document, "ubuntu-latest", Some(proof))], &Bytes)
    };
    let accepted = |result: &VerificationResult| state(result, &target) == CellState::Accepted;
    let refused = |result: &VerificationResult, needle: &str| {
        reasons(result, &target).iter().any(|reason| reason.starts_with("execution-tools: ") && reason.contains(needle))
    };

    // Control: nothing declared, nothing recorded.
    assert!(accepted(&decided(&[], true, &[])));
    // An L2-only capability and the L2-only Neovim are not asked of an L1.
    assert!(accepted(&decided(&["l2-serial", "neovim"], true, &[])));

    // A capability is present or absent; it has no version.
    let missing = decided(&["ai-provider-stubs"], true, &[]);
    assert!(refused(&missing, "ai-provider-stubs"), "{missing:?}");
    assert!(accepted(&decided(&["ai-provider-stubs"], true, &[("ai-provider-stubs", observe::CAPABILITY)])));
    let versioned = decided(&["ai-provider-stubs"], true, &[("ai-provider-stubs", "1.0.0")]);
    assert!(refused(&versioned, "capability"), "{versioned:?}");

    // An executable needs a version of the planned major, and only where the
    // environment provisions it.
    assert!(accepted(&decided(&["node-22"], false, &[])), "no Node is provisioned there, so none is required");
    assert!(refused(&decided(&["node-22"], true, &[]), "node-22"));
    assert!(accepted(&decided(&["node-22", "pnpm-10"], true, &[("node-22", "v22.11.0"), ("pnpm-10", "10.4.1")])));
    assert!(refused(&decided(&["node-22"], true, &[("node-22", "v20.18.0")]), "major version 22"));
    assert!(refused(&decided(&["node-22"], true, &[("node-22", observe::CAPABILITY)]), "without its version"));

    // A declared tool this client cannot compare proves nothing.
    assert!(refused(&decided(&["mystery-tool"], true, &[("mystery-tool", "1.0")]), "cannot compare"));
}

#[test]
fn a_browser_cell_proves_the_browser_family_its_recipe_drives() {
    let target = CellKey { package: "gamma".into(), environment: "ubuntu-latest".into(), gate: "browser".into() };
    let document = collection_of("gamma", "browser", "ubuntu-latest", "pass", None, &[]);
    let decided = |browser: Option<&str>| {
        let proof = proof_for(&document, "ubuntu-latest", |proof| {
            proof.execution.tools.others = browser
                .map(|version| vec![ToolVersion { name: observe::BROWSER.into(), version: version.into() }])
                .unwrap_or_default();
        });
        decide(v11_plan(), vec![candidate_with(&document, "ubuntu-latest", Some(proof))], &Bytes)
    };
    let code = |result: &VerificationResult| {
        reasons(result, &target).iter().any(|reason| reason.starts_with("execution-browser: "))
    };

    for version in ["Google Chrome 131.0.6778.85", "Chromium 131.0.6778.85"] {
        let result = decided(Some(version));
        assert_eq!(state(&result, &target), CellState::Accepted, "{version}: {result:?}");
    }
    let unobserved = decided(None);
    assert!(code(&unobserved), "an unobserved browser leaves the cell unproved: {unobserved:?}");
    let other = decided(Some("Mozilla Firefox 133.0"));
    assert!(code(&other), "{other:?}");
}

#[test]
fn a_hook_observation_of_its_own_environment_qualifies_and_an_override_does_not() {
    // `observe_build` is what the hook, `capture observe`, and a rig leg
    // record; its result for an unconfigured host is the contract's spelling.
    use evidence_client::recording::observe::{Probe, observe_build};
    struct Host(Vec<(String, String)>);
    impl Probe for Host {
        fn vars(&self) -> Vec<(String, String)> {
            self.0.clone()
        }
        fn output(&self, _: &str, _: &[&str], _: &std::path::Path) -> Option<String> {
            None
        }
        fn read(&self, _: &std::path::Path) -> Option<Vec<u8>> {
            None
        }
        fn list(&self, _: &std::path::Path) -> Vec<std::path::PathBuf> {
            Vec::new()
        }
    }
    let checkout = std::path::Path::new("/nonexistent/checkout");
    for environment in ["ubuntu-latest", "windows-latest", "macos-latest"] {
        let (_, _, _, target, _) = platform_of(environment);
        let observed = observe_build(checkout, target, "test", &Host(Vec::new())).expect("observed");
        let result = judged(environment, |proof| {
            let build = proof.execution.build.as_mut().expect("a Rust-bearing proof");
            build.profile = observed.build.profile.clone();
            build.flags = observed.build.flags.clone();
            build.config_sha256 = observed.build.config_sha256.clone();
            build.linker = observed.build.linker.clone();
        });
        assert_eq!(state(&result, &cell(environment, "L1")), CellState::Accepted, "{environment}: {result:?}");

        let linker = format!("CARGO_TARGET_{}_LINKER", target.to_ascii_uppercase().replace('-', "_"));
        let overridden = observe_build(checkout, target, "test", &Host(vec![(linker, "clang".into())])).expect("observed");
        let result = judged(environment, |proof| proof.execution.build.as_mut().unwrap().linker = overridden.build.linker.clone());
        assert!(
            reasons(&result, &cell(environment, "L1")).iter().any(|reason| reason.starts_with("execution-build: ")),
            "{environment}: {result:?}"
        );
    }
}
