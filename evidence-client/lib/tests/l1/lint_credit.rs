//! L1: crediting a recorded local lint to a planned Linux lint cell
//! (`qualification::decide_lint`). Every refusal is one edit of a record that
//! is credited, so its reason names exactly what the edit broke.

use std::collections::BTreeMap;

use evidence_client::contracts::{
    ArtifactRef, AttemptProof, CommandObservation, CommandObservationBody, CommandRecord, CommandRun, Companion,
    CompanionActivity, Invocation, OriginalContext, SupplementalRef,
};
use evidence_client::git_inputs::ObjectId;
use evidence_client::qualification::{COMMAND_PASS, CellDecision, CommandArtifacts, CommandPolicy, Plan, decide_lint, resolve_command_proofs};
use evidence_client::recording::staged::LOCAL_COMMAND_WORKFLOW;
use evidence_client::{CellKey, CellState, RepositoryContext};
use serde_json::{Value, json};

use crate::common::{Commits, ready};
use crate::execution::{HEAD, TREE, command_proof, environments, lossless};

const LINUX: &str = "ubuntu-latest";
const MACOS: &str = "macos-latest";
const WINDOWS: &str = "windows-latest";
/// A commit on top of [`HEAD`] with another tree.
const LATER: &str = "eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee";
const COMPANION_RECORD: &str = "companions.json";

fn lint(environment: &str) -> CellKey {
    CellKey { package: "alpha".into(), environment: environment.into(), gate: "lint".into() }
}

fn commits() -> Commits {
    Commits(BTreeMap::from([
        (HEAD.to_owned(), (TREE.to_owned(), Vec::new())),
        (LATER.to_owned(), ("f".repeat(40), vec![HEAD.to_owned()])),
    ]))
}

fn suite(name: &str) -> Value {
    json!({"name": name, "environment": LINUX, "recipe": format!("just {name}"), "counts": null, "counts_reason": "a lint gate reports no test counts"})
}

/// A pull request's plan of `alpha`'s Linux lint, eligible from macOS and
/// refused from Windows, with `edit` applied last.
fn plan(edit: impl FnOnce(&mut Value)) -> Plan {
    let mut plan = plan_document();
    edit(&mut plan);
    Plan::from_value(&lossless(&plan), "plan.json").expect("a valid plan")
}

fn plan_document() -> Value {
    json!({
        "schema_version": 14, "head": HEAD, "rust_toolchain": crate::execution::TOOLCHAIN,
        "packages": [{"package": "alpha", "check_args": "-p alpha"}],
        "environments": environments(),
        "cells": [{
            "package": "alpha", "environment": LINUX, "gate": "lint", "reusable": true, "execution": "execute",
            "target_kinds": ["lib", "test"],
            "native_lint": {MACOS: {"state": "eligible"}, WINDOWS: {"state": "refused", "reason": "alpha compiles build.rs"}},
        }],
    })
}

fn with_companions(names: &[&str]) -> Plan {
    plan(|plan| plan["cells"][0]["companions"] = names.iter().map(|name| suite(name)).collect())
}

/// One local lint of `alpha`, before it is identified.
struct Run {
    environment: &'static str,
    session: char,
    outcome: &'static str,
    head: &'static str,
    /// The planned suites it ran, and whether each passed.
    companions: Vec<(Companion, bool)>,
}

impl Run {
    fn on(environment: &'static str) -> Self {
        Self { environment, session: '1', outcome: "pass", head: HEAD, companions: Vec::new() }
    }

    /// This run with `plan`'s suites `names`, all passing.
    fn ran(mut self, plan: &Plan, names: &[&str]) -> Self {
        let planned = &plan.cells()[0].companions;
        self.companions = names
            .iter()
            .map(|name| {
                let planned = planned.iter().find(|companion| companion.name == *name).expect("planned");
                (Companion { name: planned.name.clone(), identity: planned.identity.clone() }, true)
            })
            .collect();
        self
    }

    fn record(self) -> CommandRecord {
        self.record_with(|_, _| {})
    }

    fn record_with(self, edit: impl FnOnce(&mut CommandObservationBody, &mut AttemptProof)) -> CommandRecord {
        let session = self.session.to_string().repeat(64);
        let result = if self.outcome == "pass" { "success" } else { "failure" };
        let status = json!({"package": "alpha", "job": "lint", "environment": self.environment, "result": result}).to_string();
        let completion = json!({
            "schema_version": 1, "package": "alpha", "environment": self.environment, "gate": "lint", "complete": true,
            "head": self.head, "run": session, "attempt": 1, "reports": [],
        })
        .to_string();
        let artifact = |reference: &str, content: &str| ArtifactRef {
            reference: reference.to_owned(),
            sha256: evidence_client::canonical::identity(content),
            bytes: content.len() as u64,
        };
        let tree = if self.head == HEAD { TREE.to_owned() } else { "f".repeat(40) };
        let mut companions: Vec<Companion> = self.companions.iter().map(|(companion, _)| companion.clone()).collect();
        companions.sort();
        let mut body = CommandObservationBody {
            repository_id: RepositoryContext::rusty_biscuit().repository_id,
            environment: self.environment.to_owned(),
            head: self.head.to_owned(),
            tree: tree.clone(),
            run: CommandRun { workflow: LOCAL_COMMAND_WORKFLOW.to_owned(), run_id: session, attempt: 1 },
            package: "alpha".to_owned(),
            gate: "lint".to_owned(),
            gate_input_identity: "deadbeefcafe".to_owned(),
            invocation: Invocation {
                command: "lint".to_owned(),
                target_kinds: vec!["lib".to_owned(), "test".to_owned()],
                dependents: Vec::new(),
                companions,
            },
            outcome: self.outcome.to_owned(),
            status: artifact("status.json", &status),
            completion: (self.outcome == "pass").then(|| artifact("completion.json", &completion)),
            retry_of: None,
        };
        let mut members = BTreeMap::from([("status.json".to_owned(), status)]);
        if self.outcome == "pass" {
            members.insert("completion.json".to_owned(), completion);
        }
        let mut proof = command_proof(&lint(self.environment), &["lib", "test"]);
        proof.binding.original = OriginalContext::Run(body.run.clone());
        proof.binding.head = self.head.to_owned();
        proof.binding.tree = tree;
        if !self.companions.is_empty() {
            let text = "{}".to_owned();
            proof.coverage.references = vec![SupplementalRef {
                name: COMPANION_RECORD.to_owned(),
                sha256: evidence_client::canonical::identity(&text),
                bytes: text.len() as u64,
            }];
            members.insert(COMPANION_RECORD.to_owned(), text);
            proof.coverage.companions = self
                .companions
                .iter()
                .map(|(companion, passed)| CompanionActivity {
                    name: companion.name.clone(),
                    outcome: if *passed { "pass" } else { "fail" }.to_owned(),
                    references: vec![COMPANION_RECORD.to_owned()],
                })
                .collect();
        }
        edit(&mut body, &mut proof);
        CommandRecord { observation: CommandObservation::new(body).expect("a valid observation"), proof, members }
    }
}

fn decide_at(head: &str, plan: &Plan, records: impl IntoIterator<Item = CommandRecord>) -> CellDecision {
    let records: Vec<(CommandRecord, String)> =
        records.into_iter().map(|record| (record, "refs/notes/ci-local/fixture".to_owned())).collect();
    let (decision, blocking) =
        ready(decide_lint(plan, &ObjectId(head.to_owned()), &lint(LINUX), &records, &commits())).expect("decides");
    assert_eq!(decision.blocker.as_ref(), blocking.as_ref().map(|blocking| &blocking.reason));
    decision
}

fn decide(plan: &Plan, record: CommandRecord) -> CellDecision {
    decide_at(HEAD, plan, [record])
}

fn member<'a>(decided: &'a CellDecision, name: &str) -> Option<&'a str> {
    decided.evidence.as_ref()?.get(name)?.as_str()
}

fn remaining(decided: &CellDecision) -> Vec<&str> {
    let names = decided.evidence.as_ref().and_then(|evidence| evidence.get("remaining_companions")).and_then(|names| names.as_array());
    names.unwrap_or_default().iter().filter_map(|name| name.as_str()).collect()
}

#[track_caller]
fn refused(decided: &CellDecision, code: &str) {
    assert_ne!(decided.state, CellState::Accepted, "{decided:?}");
    assert!(decided.evidence.is_none(), "{decided:?}");
    assert!(decided.reasons.iter().any(|reason| reason.starts_with(&format!("{code}: "))), "wanted {code}: {:?}", decided.reasons);
}

#[test]
fn a_passing_linux_lint_with_the_planned_command_satisfies_the_cell() {
    let decided = decide(&plan(|_| {}), Run::on(LINUX).record());
    assert_eq!(decided.state, CellState::Accepted, "{decided:?}");
    assert_eq!((member(&decided, "outcome"), member(&decided, "covered_by")), (Some("pass"), Some("command")));
    assert_eq!(member(&decided, "supplied_by"), None);
}

#[test]
fn a_lint_that_differs_from_the_planned_command_in_one_setting_is_refused() {
    type Edit = fn(&mut CommandObservationBody, &mut AttemptProof);
    fn argv(proof: &mut AttemptProof, argv: &[&str]) {
        let evidence_client::contracts::Selection::Command { argv: ran, .. } = &mut proof.coverage.selection else { panic!("a command") };
        *ran = argv.iter().map(|argument| (*argument).to_owned()).collect();
    }
    let cases: [(&str, Edit); 13] = [
        ("execution-arguments", |_, proof| argv(proof, &["just", "_lint", "alpha", "--all-features"])),
        ("execution-arguments", |_, proof| argv(proof, &["just", "_lint", "beta"])),
        ("execution-arguments", |_, proof| argv(proof, &["cargo", "clippy", "-p", "alpha"])),
        ("execution-features", |_, proof| proof.execution.build.as_mut().unwrap().features = vec!["extra".to_owned()]),
        ("command-invocation-mismatch", |body, _| body.invocation.target_kinds = vec!["lib".to_owned()]),
        ("execution-build", |_, proof| proof.execution.build.as_mut().unwrap().profile = "release".to_owned()),
        // Without `-D warnings` a lint that printed warnings still passed.
        ("execution-build", |_, proof| proof.execution.build.as_mut().unwrap().flags.clear()),
        // Configuration carries a compiler wrapper as well as the profile.
        ("execution-build", |_, proof| proof.execution.build.as_mut().unwrap().config_sha256 = "f".repeat(64)),
        ("execution-build", |_, proof| proof.execution.build.as_mut().unwrap().linker = "mold".to_owned()),
        ("execution-toolchain", |_, proof| proof.execution.tools.rust = Some("1.90.0".to_owned())),
        ("execution-platform", |_, proof| proof.execution.platform.target = Some("x86_64-unknown-linux-musl".to_owned())),
        ("execution-platform", |_, proof| proof.execution.platform.wsl2 = true),
        ("execution-checkout", |_, proof| proof.checkout.after.tracked = evidence_client::contracts::CheckOutcome::Fail),
    ];
    let plan = plan(|_| {});
    for (code, edit) in cases {
        let decided = decide(&plan, Run::on(LINUX).record_with(edit));
        refused(&decided, code);
        assert_eq!(decided.reasons.len(), 2, "one refusal and the missing-evidence line: {:?}", decided.reasons);
    }
}

#[test]
fn an_incomplete_lint_is_refused() {
    let plan = plan(|_| {});
    for name in ["status.json", "completion.json"] {
        let mut record = Run::on(LINUX).record();
        record.members.remove(name);
        refused(&decide(&plan, record), "command-proof-missing");
    }
    let mut unfinished = Run::on(LINUX).record();
    unfinished.members.insert("completion.json".to_owned(), "{\"complete\": false}".to_owned());
    refused(&decide(&plan, unfinished), "command-proof-missing");
}

#[test]
fn a_plan_that_states_no_toolchain_credits_no_lint() {
    let unstated = plan(|plan| drop(plan.as_object_mut().unwrap().remove("rust_toolchain")));
    refused(&decide(&unstated, Run::on(LINUX).record()), "execution-toolchain");
}

#[test]
fn a_lint_job_step_the_local_command_does_not_run_is_not_credited() {
    let packaged = plan(|plan| plan["packages"][0]["runner_tools"] = json!(["zed-extension"]));
    refused(&decide(&packaged, Run::on(LINUX).record()), "execution-tools");
}

#[test]
fn a_failed_linux_lint_blocks_the_cell_until_a_descendant_passes() {
    let plan = plan(|_| {});
    let failed = || Run { outcome: "fail", ..Run::on(LINUX) }.record();
    let decided = decide(&plan, failed());
    refused(&decided, "failed-cell");
    assert_eq!(decided.state, CellState::Rejected);
    assert!(decided.blocker.is_some(), "{decided:?}");

    let unordered = decide_at(HEAD, &plan, [failed(), Run { session: '2', ..Run::on(LINUX) }.record()]);
    refused(&unordered, "conflicting-evidence");
}

#[test]
fn a_companion_is_credited_only_with_its_own_passing_result() {
    let plan = with_companions(&["frontend", "docs"]);
    let both = decide(&plan, Run::on(LINUX).ran(&plan, &["frontend", "docs"]).record());
    assert_eq!(both.state, CellState::Accepted, "{both:?}");

    let mut failed = Run::on(LINUX).ran(&plan, &["frontend", "docs"]);
    failed.companions[1].1 = false;
    for run in [Run::on(LINUX).ran(&plan, &["frontend"]), failed] {
        let decided = decide(&plan, run.record());
        assert_eq!(decided.state, CellState::Missing, "the cell still executes: {decided:?}");
        assert_eq!(member(&decided, "outcome"), Some(COMMAND_PASS));
        assert_eq!(remaining(&decided), ["docs"]);
        assert!(decided.reasons.iter().any(|reason| reason.starts_with("partial-lint: ")), "{:?}", decided.reasons);
    }
}

#[test]
fn a_companion_result_of_another_suite_definition_is_not_credited() {
    let plan = with_companions(&["frontend"]);
    let mut run = Run::on(LINUX).ran(&plan, &["frontend"]);
    run.companions[0].0.identity = "0".repeat(64);
    assert_eq!(remaining(&decide(&plan, run.record())), ["frontend"]);
}

#[test]
fn the_archive_guard_always_executes() {
    let plan = with_companions(&["archive-path-guard", "frontend"]);
    let decided = decide(&plan, Run::on(LINUX).ran(&plan, &["archive-path-guard", "frontend"]).record());
    assert_eq!(decided.state, CellState::Missing, "{decided:?}");
    assert_eq!(remaining(&decided), ["archive-path-guard"]);
}

#[test]
fn a_maintenance_suite_always_executes() {
    let plan = plan(|plan| {
        let mut sweep = suite("sweep");
        sweep["maintenance"] = json!({"cases": [], "inputs": ["scripts/sweep.sh"]});
        plan["cells"][0]["companions"] = json!([sweep]);
    });
    let decided = decide(&plan, Run::on(LINUX).ran(&plan, &["sweep"]).record());
    assert_eq!(remaining(&decided), ["sweep"], "{decided:?}");
}

#[test]
fn a_cell_that_runs_only_its_companions_is_never_credited() {
    let plan = plan(|plan| {
        plan["cells"][0]["companions"] = json!([suite("frontend")]);
        plan["cells"][0]["companions_only"] = json!(true);
    });
    for environment in [LINUX, MACOS] {
        let decided = decide(&plan, Run::on(environment).record());
        refused(&decided, "not-reusable");
    }
}

#[test]
fn an_eligible_macos_lint_supplies_the_linux_cell_and_says_so() {
    let decided = decide(&plan(|_| {}), Run::on(MACOS).record());
    assert_eq!(decided.state, CellState::Accepted, "{decided:?}");
    assert_eq!((member(&decided, "environment"), member(&decided, "supplied_by")), (Some(LINUX), Some(MACOS)));
    assert_eq!(member(&decided, "measurements"), Some("lint command passed on macos-latest; no test counts"));
}

#[test]
fn a_macos_lint_leaves_every_companion_to_execute() {
    let plan = with_companions(&["frontend"]);
    let decided = decide(&plan, Run::on(MACOS).ran(&plan, &["frontend"]).record());
    assert_eq!(member(&decided, "supplied_by"), Some(MACOS));
    assert_eq!(remaining(&decided), ["frontend"]);
}

#[test]
fn a_macos_lint_is_held_to_the_macos_contract() {
    type Edit = fn(&mut CommandObservationBody, &mut AttemptProof);
    let cases: [(&str, Edit); 2] = [
        ("execution-platform", |_, proof| proof.execution.platform.architecture = "x86_64".to_owned()),
        ("execution-build", |_, proof| proof.execution.build.as_mut().unwrap().linker = "zld".to_owned()),
    ];
    for (code, edit) in cases {
        refused(&decide(&plan(|_| {}), Run::on(MACOS).record_with(edit)), code);
    }
}

#[test]
fn a_native_lint_the_plan_does_not_admit_is_refused_with_its_reason() {
    let refusal = decide(&plan(|_| {}), Run::on(WINDOWS).record());
    refused(&refusal, "native-lint-refused");
    assert!(refusal.reasons[0].contains("alpha compiles build.rs"), "{:?}", refusal.reasons);

    // A push, a full run, and a release plan state no verdict at all.
    let push = plan(|plan| drop(plan["cells"][0].as_object_mut().unwrap().remove("native_lint")));
    let refusal = decide(&push, Run::on(MACOS).record());
    refused(&refusal, "native-lint-refused");
    assert!(refusal.reasons[0].contains("only a pull request's plan"), "{:?}", refusal.reasons);
}

#[test]
fn a_native_failure_denies_the_credit_without_blocking_linux() {
    let failed = || Run { outcome: "fail", ..Run::on(MACOS) }.record();
    let decided = decide(&plan(|_| {}), failed());
    refused(&decided, "native-lint-failed");
    assert!(decided.blocker.is_none(), "Linux lint runs: {decided:?}");

    let eligible = plan(|plan| plan["cells"][0]["native_lint"][WINDOWS] = json!({"state": "eligible"}));
    let mixed = decide_at(HEAD, &eligible, [failed(), Run::on(WINDOWS).record()]);
    refused(&mixed, "native-lint-failed");

    let linux = decide_at(HEAD, &eligible, [failed(), Run::on(LINUX).record()]);
    assert_eq!(linux.state, CellState::Accepted, "Linux's own pass decides: {linux:?}");
    assert_eq!(member(&linux, "supplied_by"), None);
}

#[test]
fn a_lint_of_another_tree_proves_nothing_without_equal_inputs() {
    let plan = plan(|_| {});
    refused(&decide_at(LATER, &plan, [Run::on(LINUX).record()]), "gate-inputs-changed");
}

#[test]
fn release_readiness_never_reads_a_native_lint() {
    let record = Run::on(MACOS).record();
    let artifacts = BTreeMap::from([(record.observation.id().to_owned(), CommandArtifacts {
        status: Some(record.members["status.json"].clone().into_bytes()),
        completion: Some(record.members["completion.json"].clone().into_bytes()),
        proof: Some(record.proof.clone()),
        ..CommandArtifacts::default()
    })]);
    let groups = [evidence_client::contracts::CommandGroup::new(vec![record.observation]).expect("a group")];
    let decided = ready(resolve_command_proofs(
        &plan(|_| {}),
        &ObjectId(HEAD.to_owned()),
        &lint(LINUX),
        &groups,
        &artifacts,
        &commits(),
        CommandPolicy::Release,
    ))
    .expect("resolves");
    assert_eq!(decided.state, CellState::Missing, "{decided:?}");
}

/// `ci-planner`'s `notes-helper` tests and the Python note verifier's build
/// their notes from this file, so it must stay a record this crate credits.
#[test]
fn the_shared_command_record_fixture_is_the_credited_macos_lint() {
    let shared: Value =
        serde_json::from_str(include_str!("../../../../scripts/ci/fixtures/command-record/macos-lint.json")).expect("JSON");
    let record: Value =
        serde_json::from_str(&evidence_client::canonical::canonical(&Run::on(MACOS).record().to_json())).expect("JSON");
    assert_eq!(shared["record"], record);
    assert_eq!(shared["plan"], plan_document());
    assert_eq!(decide(&plan(|_| {}), Run::on(MACOS).record()).state, CellState::Accepted);
}
