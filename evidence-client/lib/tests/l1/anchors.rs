//! L1: coverage anchors and whole-run reuse through the public API, over
//! the conditional in-memory store.
//!
//! Plans and certifications are built the way a nightly builds them
//! (`certification_document` over a plan with `coverage_anchors`), and
//! evidence is published with the real append protocol. Races are scripted
//! with `MemoryStore` hooks; the 90-minute wait runs on an injected clock.
//! The `frozen_*` tests replay `test_reuse_validation` cases of the
//! qualification corpus; "Frozen cases" in `evidence-client/docs/anchors.md`
//! lists which were ported and why the rest were not.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use async_trait::async_trait;
use bytes::Bytes;
use evidence_client::anchors::{
    AdvanceOutcome, AdvanceRefusal, AnchorAdvance, AnchorResolution, CellRef, CoverageRequest,
    EnvironmentPolicy, JOBS_MAX_PAGES, RecoveryReason, RunFacts, WORKFLOW_PATH, anchor_input_document,
    certification_document, certification_document_for, certification_name, certify_run, count_audits,
    coverage_delta, run_jobs,
};
use evidence_client::canonical::{Json, canonical, identity, load_strict, observation_identity};
use evidence_client::contracts::{
    AnchorEnvelope, Attachment, Availability, BlobRef, CellRecord, CellRecordHeader, CollectionGroup,
    ContractCell, Document, ReferenceKind, parse_collection,
};
use evidence_client::git_inputs::ObjectId;
use evidence_client::keys::{InputDescriptor, Keys};
use evidence_client::promotion::{PullRequestFacts, PullRequestPage, ReleaseFacts};
use evidence_client::qualification::Plan;
use evidence_client::reuse::{
    ActionsApi, BoundedWait, CheckoutRevisions, NoWait, REUSE_WAIT, ReuseReason, Waiter,
    check_validation, find_validation, receipt_name,
};
use evidence_client::storage::append::{BlobSource, append_record};
use evidence_client::storage::r2::Sleeper;
use evidence_client::{
    CellKey, CellState, Clock, EvidenceClient, EvidenceError, Forge, LocalBytes, RepositoryContext,
    Scope, Services,
};
use serde_json::{Value, json};

use crate::common::memory::{Fault, MemoryStore, Op};
use crate::common::{Commits, Corpus, ready};

const ENV: &str = "wsl2-ubuntu";
const ANCHOR_KEY: &str = "rb/anchors/wsl2-ubuntu.json";

/// Commit `n` of `c1 <- c2 <- c3`, with `c4` a side branch from `c1`.
fn commit(n: u8) -> String {
    format!("{n}").repeat(40)
}

fn tree(n: u8) -> String {
    ["a", "b", "c", "d"][usize::from(n - 1)].repeat(40)
}

fn id(n: u8) -> ObjectId {
    ObjectId(commit(n))
}

fn policy() -> EnvironmentPolicy {
    EnvironmentPolicy::new(ENV, &["schedule", "workflow_dispatch"])
}

fn context() -> RepositoryContext {
    RepositoryContext::rusty_biscuit()
}

// --- The world ------------------------------------------------------------

struct FixedClock;

impl Clock for FixedClock {
    fn now(&self) -> SystemTime {
        SystemTime::UNIX_EPOCH
    }
}

struct NoForge;

#[async_trait]
impl Forge for NoForge {
    async fn pull_request(&self, _: u64) -> Result<Option<PullRequestFacts>, EvidenceError> {
        Err(EvidenceError::Unavailable("anchors never ask the forge".to_owned()))
    }
    async fn merged_pull_requests(&self, _: Option<&str>) -> Result<PullRequestPage, EvidenceError> {
        Err(EvidenceError::Unavailable("anchors never ask the forge".to_owned()))
    }
    async fn branch_head(&self, _: &str) -> Result<Option<ObjectId>, EvidenceError> {
        Err(EvidenceError::Unavailable("anchors never ask the forge".to_owned()))
    }
    async fn tag_target(&self, _: &str) -> Result<Option<ObjectId>, EvidenceError> {
        Err(EvidenceError::Unavailable("anchors never ask the forge".to_owned()))
    }
    async fn release(&self, _: &str) -> Result<Option<ReleaseFacts>, EvidenceError> {
        Err(EvidenceError::Unavailable("anchors never ask the forge".to_owned()))
    }
}

#[async_trait]
impl LocalBytes for NoForge {
    async fn read(&self, path: &Path, _: u64) -> Result<Option<Vec<u8>>, EvidenceError> {
        panic!("anchors read the local file {}", path.display())
    }
}

struct World {
    store: Arc<MemoryStore>,
    client: EvidenceClient,
}

fn history() -> Commits {
    Commits(BTreeMap::from([
        (commit(1), (tree(1), Vec::new())),
        (commit(2), (tree(2), vec![commit(1)])),
        (commit(3), (tree(3), vec![commit(2)])),
        (commit(4), (tree(4), vec![commit(1)])),
    ]))
}

fn world_over(store: Arc<MemoryStore>, git: Commits) -> World {
    let services = Services {
        store: store.clone(),
        git: Arc::new(git),
        forge: Arc::new(NoForge),
        clock: Arc::new(FixedClock),
        local: Arc::new(NoForge),
    };
    World { store, client: EvidenceClient::new(context(), services) }
}

fn world() -> World {
    world_over(Arc::new(MemoryStore::new()), history())
}

// --- Plans and certifications ----------------------------------------------

fn contract(package: &str, gate: &str) -> String {
    identity(&format!("{package}/{gate}"))
}

fn lossless(value: &Value) -> Json {
    load_strict(value.to_string().as_bytes(), usize::MAX).expect("loads")
}

/// A coverage anchor entry: a full-scope fallback, or an incremental one
/// from `from` inheriting `inherited`.
fn anchor_entry(from: Option<u8>, inherited: &[&str], reopened: &[&str], required: &[(&str, &str)]) -> Value {
    let cells = |packages: &[&str]| -> Vec<Value> {
        packages.iter().map(|package| json!({"package": package, "gate": "L1"})).collect()
    };
    let required: Vec<Value> = required
        .iter()
        .map(|(package, gate)| json!({"package": package, "gate": gate, "contract": contract(package, gate)}))
        .collect();
    match from {
        None => json!({
            "environment": ENV, "mode": "full", "anchor": null, "reason": "bootstrap-no-run",
            "source": {"kind": "none", "run_id": null, "head": null},
            "policy_delta": [], "inherited_cells": [], "reopened_cells": [], "required_cells": required,
        }),
        Some(from) => json!({
            "environment": ENV, "mode": "incremental", "anchor": commit(from), "reason": "certified-ancestor",
            "source": {"kind": "nightly-certified", "run_id": 7, "head": commit(from)},
            "policy_delta": [], "inherited_cells": cells(inherited), "reopened_cells": cells(reopened),
            "required_cells": required,
        }),
    }
}

/// A plan cell: `(package, gate, execution, state, reusable)`.
type PlanCell<'a> = (&'a str, &'a str, &'a str, &'a str, bool);

fn plan_bytes(head: u8, cells: &[PlanCell<'_>], anchor: Value) -> Vec<u8> {
    let cells: Vec<Value> = cells
        .iter()
        .map(|(package, gate, execution, state, reusable)| {
            json!({"package": package, "environment": ENV, "gate": gate, "execution": execution, "state": state, "reusable": reusable})
        })
        .collect();
    json!({"schema_version": 8, "head": commit(head), "cells": cells, "coverage_anchors": [anchor]}).to_string().into_bytes()
}

/// The certification `head`'s run earns over `plan`.
fn certify(plan: &[u8], head: u8, audits: (u64, u64), gate_passed: bool) -> Vec<u8> {
    let run = RunFacts { run_id: 20 + u64::from(head), attempt: 1, head: commit(head), tree: tree(head) };
    let value = load_strict(plan, usize::MAX).expect("plan");
    let document =
        certification_document(&value, ENV, &run, &[policy()], audits, gate_passed).expect("certifiable");
    canonical(&document).into_bytes()
}

/// A plan at `head` executing `alpha` L1 from a full-scope fallback, and its
/// passing certification.
fn simple_run(head: u8) -> AnchorAdvance {
    let plan = plan_bytes(head, &[("alpha", "L1", "execute", "pending", true)], anchor_entry(None, &[], &[], &[("alpha", "L1")]));
    AnchorAdvance { environment: policy(), certification: certify(&plan, head, (1, 1), true), plan }
}

fn advance(world: &World, request: &AnchorAdvance) -> Result<AdvanceOutcome, EvidenceError> {
    ready(world.client.advance_anchor(request))
}

fn resolve(world: &World, head: u8) -> AnchorResolution {
    let mut resolutions = ready(world.client.resolve_anchors(&id(head), &[policy()])).expect("resolves");
    assert_eq!(resolutions.len(), 1);
    resolutions.remove(0)
}

fn recovery(resolution: &AnchorResolution) -> &RecoveryReason {
    match resolution {
        AnchorResolution::FullRecovery { reason, .. } => reason,
        AnchorResolution::Anchored(anchored) => panic!("anchored at {}", anchored.head.0),
    }
}

fn anchored_head(resolution: &AnchorResolution) -> String {
    match resolution {
        AnchorResolution::Anchored(anchored) => anchored.head.0.clone(),
        AnchorResolution::FullRecovery { reason, .. } => panic!("full recovery: {reason:?}"),
    }
}

fn stored_head(world: &World) -> String {
    let bytes = world.store.bytes(ANCHOR_KEY).expect("an anchor");
    AnchorEnvelope::load(&bytes).expect("valid").head
}

// --- Evidence ---------------------------------------------------------------

fn sha256(bytes: &[u8]) -> String {
    biscuit_hash::sha256_hash_bytes(bytes)
}

fn report(run: &str) -> String {
    format!("<testsuites tests=\"10\" name=\"{run}\"/>")
}

fn observation(package: &str, outcome: &str, run: &str) -> Value {
    let passed = outcome == "pass";
    let mut cell = json!({
        "backends": [], "completion": "complete",
        "counts": {"errored": 0, "failed": if passed { 0 } else { 1 }, "passed": if passed { 9 } else { 8 }, "skipped": 1, "total": 10},
        "duration_s": 35, "exit_code": if passed { 0 } else { 100 }, "gate": "L1",
        "gate_input_identity": "deadbeefcafe", "outcome": outcome, "package": package, "report": "r.xml",
    });
    if !passed {
        cell["failed_tests"] = json!([format!("{package}::tests::broken")]);
    }
    let content = report(run);
    let mut observation = json!({
        "base": "a".repeat(40), "cell": cell, "completion": "complete",
        "producer": {"host": {"kernel": "Linux 6.6", "os": "Linux", "report_dir": format!("/evidence/{run}")}, "kind": "hook"},
        "reports": [{"bytes": content.len(), "path": "r.xml", "sha256": sha256(content.as_bytes()), "store": "host-dir"}],
        "scope_identity": "0123456789abcdef",
    });
    let body = lossless(&observation).as_object().expect("object").clone();
    observation["observation_id"] = observation_identity(&body).into();
    observation
}

struct Reports(BTreeMap<String, Bytes>);

#[async_trait]
impl BlobSource for Reports {
    async fn blob(&self, sha256: &str) -> Result<Option<Bytes>, EvidenceError> {
        Ok(self.0.get(sha256).cloned())
    }
}

/// Publishes one collection at commit `head` holding an `L1` observation of
/// `package` per `(outcome, run)`, on main, as a producer would.
fn publish(store: &MemoryStore, head: u8, package: &str, results: &[(&str, &str)]) {
    let mut members: Vec<Value> = results.iter().map(|(outcome, run)| observation(package, outcome, run)).collect();
    members.sort_by_key(|member| member["observation_id"].as_str().expect("id").to_owned());
    let bytes = json!({"schema_version": 3, "environment": ENV, "head": commit(head), "tree": tree(head), "observations": members})
        .to_string()
        .into_bytes();
    let ids: Vec<String> = parse_collection(&bytes, 1 << 20).expect("valid").observation_ids().map(str::to_owned).collect();
    let refs: Vec<&str> = ids.iter().map(String::as_str).collect();
    let mut attachments = Vec::new();
    let mut blobs = BTreeMap::new();
    for (member, (_, run)) in members.iter().zip(results) {
        let content = report(run);
        blobs.insert(sha256(content.as_bytes()), Bytes::from(content.clone()));
        attachments.push(Attachment {
            observation_id: member["observation_id"].as_str().expect("id").to_owned(),
            reference_kind: ReferenceKind::Report,
            original_reference: "r.xml".to_owned(),
            original_digest: sha256(content.as_bytes()),
            availability: Availability::Available(BlobRef::of(content.as_bytes())),
        });
    }
    attachments.sort_by(|left, right| left.observation_id.cmp(&right.observation_id));
    let cell = CellKey { package: package.to_owned(), environment: ENV.to_owned(), gate: "L1".to_owned() };
    let inputs = InputDescriptor::Tree(ObjectId(tree(head)));
    let header = CellRecordHeader {
        repository_id: context().repository_id,
        scope: Scope::Main.label(),
        cell,
        inputs: inputs.segments().expect("segments").join("/"),
    };
    let group = CollectionGroup::from_original(&bytes, &refs).expect("a group");
    let record = CellRecord::new(header, vec![group], Vec::new(), attachments).expect("a record");
    ready(append_record(store, &Keys::new(&context()), &Scope::Main, &inputs, &record, &Reports(blobs))).expect("appends");
}

/// [`simple_run`] at `head`, with its passing evidence published.
fn certified_run(world: &World, head: u8) -> AnchorAdvance {
    publish(&world.store, head, "alpha", &[("pass", &format!("run-{head}"))]);
    simple_run(head)
}

// --- Advance ------------------------------------------------------------------

#[test]
fn a_certified_run_creates_the_anchor_and_a_descendant_advances_it() {
    let world = world();
    let first = certified_run(&world, 1);
    let AdvanceOutcome::Created { envelope, .. } = advance(&world, &first).expect("advances") else {
        panic!("the first certification creates the anchor");
    };
    assert_eq!(envelope.head, commit(1));
    assert_eq!(envelope.certification.as_bytes(), first.certification.as_slice(), "the certification bytes are kept unchanged");
    assert_eq!(envelope.evidence.len(), 1, "the executed cell cites its qualifying observation");
    assert_eq!(world.store.bytes(&format!("rb/plans/sha256/{}", envelope.plan_sha256)).as_deref(), Some(first.plan.as_slice()));

    let second = certified_run(&world, 2);
    match advance(&world, &second).expect("advances") {
        AdvanceOutcome::Advanced { previous, .. } => assert_eq!(previous, Some(id(1))),
        other => panic!("a descendant head advances the anchor: {other:?}"),
    }
    assert_eq!(stored_head(&world), commit(2));
    assert_eq!(world.store.count(Op::PutMatch), 1, "the advance replaced the anchor by ETag");
}

#[test]
fn an_older_head_is_refused_and_the_anchor_does_not_move_backward() {
    let world = world();
    let older = certified_run(&world, 1);
    let newer = certified_run(&world, 2);
    advance(&world, &newer).expect("advances");
    let writes = world.store.count(Op::PutCreate) + world.store.count(Op::PutMatch);

    let outcome = advance(&world, &older).expect("decides");
    assert_eq!(outcome, AdvanceOutcome::Refused(AdvanceRefusal::OlderHead { current: id(2) }));
    assert_eq!(stored_head(&world), commit(2));
    // The plan is stored by content before the conditional write; the anchor itself is untouched.
    let anchor_writes = world
        .store
        .calls()
        .iter()
        .filter(|(op, key)| matches!(op, Op::PutCreate | Op::PutMatch) && key == ANCHOR_KEY)
        .count();
    assert_eq!(anchor_writes, 1, "{writes} writes before the refusal; only the first touched the anchor");
}

#[test]
fn a_head_on_another_branch_is_refused_as_diverged() {
    let world = world();
    advance(&world, &certified_run(&world, 2)).expect("advances");
    let side = certified_run(&world, 4);
    assert_eq!(
        advance(&world, &side).expect("decides"),
        AdvanceOutcome::Refused(AdvanceRefusal::Diverged { current: id(2) })
    );
}

#[test]
fn an_equal_head_is_idempotent() {
    let world = world();
    let run = certified_run(&world, 1);
    let AdvanceOutcome::Created { envelope, etag } = advance(&world, &run).expect("advances") else {
        panic!("created");
    };
    let before = world.store.bytes(ANCHOR_KEY);
    assert_eq!(advance(&world, &run).expect("decides"), AdvanceOutcome::Unchanged { envelope, etag });
    assert_eq!(world.store.bytes(ANCHOR_KEY), before);
    let anchor_writes =
        world.store.calls().iter().filter(|(op, key)| *op != Op::Get && *op != Op::Head && key == ANCHOR_KEY).count();
    assert_eq!(anchor_writes, 1, "the second advance wrote nothing");
}

#[test]
fn a_failing_canceled_or_partial_run_cannot_advance_the_anchor() {
    let world = world();
    publish(&world.store, 1, "alpha", &[("pass", "run-1")]);
    let plan = simple_run(1).plan;
    for (label, audits, gate_passed) in [
        ("failed or canceled gate", (1, 1), false),
        ("an audit that did not pass", (2, 1), true),
    ] {
        let request = AnchorAdvance { environment: policy(), certification: certify(&plan, 1, audits, gate_passed), plan: plan.clone() };
        let outcome = advance(&world, &request).expect("decides");
        assert!(matches!(outcome, AdvanceOutcome::Refused(AdvanceRefusal::NotCertified(_))), "{label}: {outcome:?}");
    }

    // Certified on paper, but the producer's evidence is failing (alpha) or
    // was never published (beta): the run was partial.
    publish(&world.store, 2, "alpha", &[("fail", "run-2")]);
    let plan = plan_bytes(
        2,
        &[("alpha", "L1", "execute", "pending", true), ("beta", "L1", "execute", "pending", true)],
        anchor_entry(None, &[], &[], &[("alpha", "L1"), ("beta", "L1")]),
    );
    let request = AnchorAdvance { environment: policy(), certification: certify(&plan, 2, (1, 1), true), plan };
    let AdvanceOutcome::Refused(AdvanceRefusal::EvidenceNotQualified(decisions)) = advance(&world, &request).expect("decides") else {
        panic!("unqualified evidence refuses the advance");
    };
    let states: Vec<(&str, CellState)> = decisions.iter().map(|decision| (decision.cell.package.as_str(), decision.state)).collect();
    assert_eq!(states, [("alpha", CellState::Rejected), ("beta", CellState::Missing)]);
    assert_eq!(world.store.bytes(ANCHOR_KEY), None, "nothing was written");
    assert!(world.store.keys().iter().all(|key| !key.starts_with("rb/plans/")), "no plan was stored either");
}

#[test]
fn an_accepted_gap_never_counts_as_coverage() {
    let world = world();
    publish(&world.store, 1, "alpha", &[("pass", "run-1")]);
    let plan = plan_bytes(
        1,
        &[("alpha", "L1", "execute", "pending", true), ("gap", "L2", "omit", "accepted-gap", false)],
        anchor_entry(None, &[], &[], &[("alpha", "L1"), ("gap", "L2")]),
    );
    let certification = certify(&plan, 1, (1, 1), true);
    let document = load_strict(&certification, usize::MAX).expect("json");
    let text = canonical(&document);
    assert!(text.contains(r#""accepted_gap":1"#) && !text.contains(r#""package":"gap""#), "{text}");

    // A certification that claims the gap as covered is not the one its plan yields.
    let claimed = text
        .replace(r#""executing":1"#, r#""executing":2"#)
        .replace(
            r#""covered_cells":["#,
            &format!(r#""covered_cells":[{{"contract":"{}","gate":"L2","package":"gap"}},"#, contract("gap", "L2")),
        );
    let request = AnchorAdvance { environment: policy(), certification: claimed.into_bytes(), plan };
    let error = advance(&world, &request).expect_err("refused");
    assert!(matches!(&error, EvidenceError::InvalidInput(message) if message.contains("not the certification its plan yields")), "{error}");
}

#[test]
fn the_cited_plan_must_exist_and_match() {
    let world = world();
    let run = certified_run(&world, 1);
    let mut other = run.clone();
    other.plan = plan_bytes(1, &[("alpha", "L1", "execute", "pending", false)], anchor_entry(None, &[], &[], &[("alpha", "L1")]));
    let error = advance(&world, &other).expect_err("refused");
    assert!(matches!(&error, EvidenceError::InvalidInput(message) if message.contains("plan_identity")), "{error}");

    let AdvanceOutcome::Created { envelope, .. } = advance(&world, &run).expect("advances") else { panic!("created") };
    assert_eq!(anchored_head(&resolve(&world, 2)), commit(1));
    let plan_key = format!("rb/plans/sha256/{}", envelope.plan_sha256);

    world.store.insert(&plan_key, b"{\"cells\":[]}".as_slice());
    assert!(matches!(recovery(&resolve(&world, 2)), RecoveryReason::Invalid(_)), "a plan that is not its digest");
    world.store.with(|objects| objects.remove(&plan_key));
    let reason = recovery(&resolve(&world, 2)).clone();
    assert!(matches!(&reason, RecoveryReason::Invalid(message) if message.contains("cited plan is missing")), "{reason:?}");
}

#[test]
fn a_lost_race_is_decided_again_by_ancestry() {
    // A concurrent writer creates the anchor at c2 just before this c1 create:
    // the loser re-reads, finds a descendant, and is refused.
    let world = world();
    let older = certified_run(&world, 1);
    let newer = certified_run(&world, 2);
    let fork = world_over(Arc::new(world.store.fork()), history());
    advance(&fork, &newer).expect("advances on the fork");
    let winner = fork.store.bytes(ANCHOR_KEY).expect("the winner's anchor");
    world.store.hook(Op::PutCreate, ANCHOR_KEY, 1, move |objects| {
        objects.insert(ANCHOR_KEY, winner.clone());
        None
    });
    assert_eq!(
        advance(&world, &older).expect("decides"),
        AdvanceOutcome::Refused(AdvanceRefusal::OlderHead { current: id(2) })
    );

    // The anchor is at c1 and a concurrent writer moves it to c2 just before
    // this c3 replace: the loser re-reads, finds an ancestor, and advances.
    let world = world_over(Arc::new(MemoryStore::new()), history());
    let first = certified_run(&world, 1);
    let second = certified_run(&world, 2);
    let third = certified_run(&world, 3);
    advance(&world, &first).expect("advances");
    let fork = world_over(Arc::new(world.store.fork()), history());
    advance(&fork, &second).expect("advances on the fork");
    let winner = fork.store.bytes(ANCHOR_KEY).expect("the winner's anchor");
    world.store.hook(Op::PutMatch, ANCHOR_KEY, 1, move |objects| {
        objects.insert(ANCHOR_KEY, winner.clone());
        None
    });
    match advance(&world, &third).expect("advances") {
        AdvanceOutcome::Advanced { previous, .. } => assert_eq!(previous, Some(id(2)), "re-decided over the winner"),
        other => panic!("{other:?}"),
    }
    assert_eq!(stored_head(&world), commit(3));
}

#[test]
fn a_lost_write_response_is_reconciled_by_rereading() {
    let world = world();
    let run = certified_run(&world, 1);
    world.store.hook(Op::PutCreate, ANCHOR_KEY, 1, |_| {
        Some(Fault::LoseResponse(EvidenceError::Unavailable("the response was lost".to_owned())))
    });
    assert!(matches!(advance(&world, &run).expect("reconciled"), AdvanceOutcome::Created { .. }));
}

#[test]
fn a_certification_for_another_policy_or_head_is_invalid_input() {
    let world = world();
    let run = certified_run(&world, 1);
    let renamed = AnchorAdvance { environment: EnvironmentPolicy::new(ENV, &["schedule"]), ..run.clone() };
    assert!(matches!(advance(&world, &renamed), Err(EvidenceError::InvalidInput(_))), "another schedule policy");
    let unknown_head = String::from_utf8(run.certification.clone()).expect("text").replace(&commit(1), &"f".repeat(40));
    let unknown = AnchorAdvance { certification: unknown_head.into_bytes(), ..run };
    assert!(matches!(advance(&world, &unknown), Err(EvidenceError::InvalidInput(_))), "a head Git does not hold");
    assert_eq!(world.store.bytes(ANCHOR_KEY), None);
}

// --- Resolution ---------------------------------------------------------------

#[test]
fn a_missing_invalid_or_unreadable_anchor_recovers_fully() {
    let world = world();
    assert_eq!(recovery(&resolve(&world, 2)), &RecoveryReason::Missing);

    world.store.insert(ANCHOR_KEY, b"{\"kind\":\"anchor_envelope\",\"schema_version\":2}".as_slice());
    assert!(matches!(recovery(&resolve(&world, 2)), RecoveryReason::Invalid(_)), "another version");
    world.store.insert(ANCHOR_KEY, b"not json".as_slice());
    assert!(matches!(recovery(&resolve(&world, 2)), RecoveryReason::Invalid(_)), "malformed");

    world.store.with(|objects| objects.remove(ANCHOR_KEY));
    advance(&world, &certified_run(&world, 1)).expect("advances");
    assert_eq!(anchored_head(&resolve(&world, 2)), commit(1));
    world.store.hook(Op::Get, ANCHOR_KEY, 1, |_| Some(Fault::Fail(EvidenceError::Unavailable("timeout".to_owned()))));
    assert!(matches!(recovery(&resolve(&world, 2)), RecoveryReason::Unavailable(_)), "unreadable");
    world.store.hook(Op::Get, ANCHOR_KEY, 1, |_| Some(Fault::Fail(EvidenceError::Unauthorized("rb/".to_owned()))));
    assert!(matches!(recovery(&resolve(&world, 2)), RecoveryReason::Unavailable(_)), "refused credentials");

    let other_policy = ready(world.client.resolve_anchors(&id(2), &[EnvironmentPolicy::new(ENV, &["schedule"])])).expect("resolves");
    assert!(matches!(recovery(&other_policy[0]), RecoveryReason::Invalid(_)), "another schedule policy");

    // Every fallback is a full-scope planner entry, never an empty range.
    let document = canonical(&anchor_input_document(&[resolve(&world, 2), other_policy[0].clone()]));
    assert!(document.contains(r#""reason":"policy-uncertified""#) && document.contains(r#""mode":"incremental""#), "{document}");
    let fallback = canonical(&other_policy[0].anchor_input());
    assert_eq!(
        fallback,
        r#"{"anchor":null,"covered_cells":null,"environment":"wsl2-ubuntu","mode":"full","reason":"policy-uncertified","source":{"head":null,"kind":"none","run_id":null}}"#
    );
}

#[test]
fn a_head_that_does_not_descend_from_the_anchor_recovers_fully() {
    let world = world();
    advance(&world, &certified_run(&world, 2)).expect("advances");
    assert_eq!(anchored_head(&resolve(&world, 3)), commit(2));
    assert_eq!(recovery(&resolve(&world, 4)), &RecoveryReason::NotAncestor { anchor: id(2) });
    assert_eq!(recovery(&resolve(&world, 1)), &RecoveryReason::NotAncestor { anchor: id(2) });

    // A history Git cannot walk (the anchor's commit is not held).
    let shallow = world_over(world.store.clone(), Commits(BTreeMap::from([(commit(3), (tree(3), Vec::new()))])));
    assert_eq!(recovery(&resolve(&shallow, 3)), &RecoveryReason::AncestryUnknown { anchor: id(2) });
    assert_eq!(recovery(&resolve(&shallow, 3)).code(), "no-qualifying-ancestor");
}

#[test]
fn resolution_reads_only_the_anchor_and_its_plan() {
    let world = world();
    advance(&world, &certified_run(&world, 1)).expect("advances");
    let before = world.store.calls().len();
    resolve(&world, 3);
    let calls: Vec<_> = world.store.calls()[before..].to_vec();
    assert_eq!(calls.len(), 2, "{calls:?}");
    assert_eq!(calls[0], (Op::Get, ANCHOR_KEY.to_owned()));
    assert!(calls[1].1.starts_with("rb/plans/sha256/"), "no promotion boundary or listing is read: {calls:?}");
}

// --- Coverage delta -----------------------------------------------------------

fn cells(packages: &[(&str, &str)]) -> Vec<ContractCell> {
    packages
        .iter()
        .map(|(package, gate)| ContractCell { package: (*package).to_owned(), gate: (*gate).to_owned(), contract: contract(package, gate) })
        .collect()
}

#[test]
fn policy_delta_selects_new_gates_changed_contracts_and_every_cell_of_a_contractless_anchor() {
    let required = cells(&[("alpha", "L1"), ("alpha", "L2"), ("beta", "L1"), ("gamma", "L1"), ("delta", "L1")]);
    let mut covered = cells(&[("alpha", "L1"), ("beta", "L1"), ("gamma", "L1")]);
    covered[1].contract = contract("beta", "a new backend");
    let selected = BTreeSet::from([CellRef::new("gamma", "L1")]);
    let delta = coverage_delta(&required, Some(&covered), &selected, &BTreeMap::new());
    assert_eq!(delta.policy_delta, [CellRef::new("alpha", "L2"), CellRef::new("beta", "L1"), CellRef::new("delta", "L1")]);
    assert_eq!(delta.inherited, [CellRef::new("alpha", "L1")]);
    assert!(delta.reopened.is_empty());

    let legacy = coverage_delta(&required, None, &selected, &BTreeMap::new());
    assert_eq!(legacy.policy_delta.len(), 4, "an anchor with no contracts proves nothing");
    assert!(legacy.inherited.is_empty());
}

#[test]
fn an_inherited_cell_with_a_later_failure_or_conflict_is_reopened() {
    let world = world();
    publish(&world.store, 2, "alpha", &[("pass", "run-a")]);
    publish(&world.store, 2, "beta", &[("fail", "run-b")]);
    publish(&world.store, 2, "gamma", &[("pass", "run-g1"), ("fail", "run-g2")]);
    let candidates: Vec<Value> = ["alpha", "beta", "gamma", "delta"]
        .iter()
        .map(|package| json!({"package": package, "environment": ENV, "gate": "L1", "reusable": true}))
        .collect();
    let candidates = Plan::from_value(&lossless(&json!({"schema_version": 8, "cells": candidates})), "candidates.json").expect("a plan");
    let all = cells(&[("alpha", "L1"), ("beta", "L1"), ("gamma", "L1"), ("delta", "L1")]);
    let request = CoverageRequest {
        environment: ENV.to_owned(),
        head: id(2),
        required: all.clone(),
        covered: Some(all),
        selected: BTreeSet::new(),
        candidates,
    };
    let delta = ready(world.client.plan_coverage(&request)).expect("decides");
    let reopened: Vec<&str> = delta.reopened.iter().map(|(cell, _)| cell.package.as_str()).collect();
    assert_eq!(reopened, ["beta", "gamma"], "a failure and an unordered conflict reopen: {delta:?}");
    assert_eq!(delta.inherited, [CellRef::new("alpha", "L1"), CellRef::new("delta", "L1")]);
    assert!(delta.policy_delta.is_empty());
}

#[test]
fn a_reopened_cell_is_covered_only_by_this_runs_result() {
    // The planner reopened beta; this run executed it and it passed, so the
    // new certification covers it as executed, not inherited.
    let world = world();
    advance(&world, &certified_run(&world, 1)).expect("advances");
    publish(&world.store, 2, "beta", &[("pass", "run-b")]);
    let plan = plan_bytes(
        2,
        &[("beta", "L1", "execute", "pending", true)],
        anchor_entry(Some(1), &["alpha"], &["beta"], &[("alpha", "L1"), ("beta", "L1")]),
    );
    let certification = certify(&plan, 2, (1, 1), true);
    let parsed = evidence_client::contracts::Certification::parse(&certification).expect("valid");
    assert_eq!(parsed.counts, [1, 0, 0, 1]);
    assert_eq!(parsed.covered_cells.len(), 2);
    let outcome = advance(&world, &AnchorAdvance { environment: policy(), certification, plan }).expect("advances");
    let AdvanceOutcome::Advanced { envelope, .. } = outcome else { panic!("{outcome:?}") };
    let cited: Vec<&str> = envelope.evidence.iter().map(|entry| entry.package.as_str()).collect();
    assert_eq!(cited, ["beta"], "only the executed cell cites evidence; the inherited one rests on the anchor");
}

// --- Whole-run reuse ------------------------------------------------------------

/// A clock that only the sleeper advances.
struct SteppedClock(Mutex<Duration>);

impl Clock for SteppedClock {
    fn now(&self) -> SystemTime {
        SystemTime::UNIX_EPOCH + *self.0.lock().expect("lock")
    }
}

/// Answers every endpoint from a fixed map; counts the calls.
struct FixedApi(BTreeMap<String, Value>, Mutex<usize>);

#[async_trait]
impl ActionsApi for FixedApi {
    async fn get(&self, endpoint: &str) -> Result<Json, EvidenceError> {
        *self.1.lock().expect("lock") += 1;
        let value = self.0.get(endpoint).unwrap_or_else(|| panic!("unexpected endpoint {endpoint}"));
        Ok(lossless(value))
    }
}

#[test]
fn the_reuse_wait_gives_up_after_ninety_minutes_on_the_injected_clock() {
    let (sha, before, tree, head) = ("c".repeat(40), "a".repeat(40), "d".repeat(40), "b".repeat(40));
    let repo = "owner/repo";
    let api = FixedApi(
        BTreeMap::from([
            (
                format!("repos/{repo}/commits/{sha}/pulls?per_page=100"),
                json!([{"merged_at": "2026-11-15T00:00:00Z", "merge_commit_sha": sha, "head": {"sha": head},
                        "base": {"ref": "main", "repo": {"full_name": repo}}}]),
            ),
            (
                format!("repos/{repo}/actions/workflows/ci.yml/runs?event=pull_request&head_sha={head}&per_page=20"),
                json!({"workflow_runs": [{"id": 295, "event": "pull_request", "path": WORKFLOW_PATH,
                       "head_sha": head, "repository": {"full_name": repo}, "status": "in_progress"}]}),
            ),
        ]),
        Mutex::new(0),
    );
    let clock = Arc::new(SteppedClock(Mutex::new(Duration::ZERO)));
    let slept = Arc::new(Mutex::new(Vec::new()));
    let sleeper: Sleeper = {
        let (clock, slept) = (clock.clone(), slept.clone());
        Arc::new(move |duration| {
            *clock.0.lock().expect("lock") += duration;
            slept.lock().expect("lock").push(duration);
            Box::pin(async {})
        })
    };
    let mut wait = BoundedWait::standard(clock.clone(), sleeper);
    let validation = ready(find_validation(repo, &sha, &before, &tree, &api, &mut wait)).expect("decides");
    assert_eq!((validation.run_id, validation.reason), (None, ReuseReason::Unfinished));
    let slept = slept.lock().expect("lock");
    assert_eq!(slept.len(), 90, "one poll a minute");
    assert_eq!(slept.iter().sum::<Duration>(), REUSE_WAIT);
    assert_eq!(*clock.0.lock().expect("lock"), REUSE_WAIT);
    assert_eq!(*api.1.lock().expect("lock"), 92, "the pull request list once, then the run list before each wait and after the last");
    assert!(!ready(wait.wait()), "the budget is spent");
}

#[test]
fn receipt_names_require_full_object_ids() {
    let (tree, base, head) = ("a".repeat(40), "b".repeat(40), "c".repeat(40));
    assert_eq!(receipt_name(&tree, &base, &head).expect("named"), format!("ci-validation-v1-{tree}-{base}-{head}"));
    assert!(receipt_name("abc", &base, &head).is_err());
    assert!(receipt_name(&tree.to_uppercase(), &base, &head).is_err());
}

// --- Frozen `test_reuse_validation` cases ---------------------------------------

fn corpus() -> Corpus {
    Corpus::new(biscuit_test_harness::manifest_dir!().join("../tests/fixtures/qualification"))
}

fn case_name(case: &Value) -> &str {
    case["id"].as_str().expect("id")
}

fn table(value: &Value) -> Vec<EnvironmentPolicy> {
    value
        .as_array()
        .expect("table")
        .iter()
        .map(|entry| EnvironmentPolicy {
            name: entry["name"].as_str().expect("name").to_owned(),
            events: entry
                .get("events")
                .and_then(Value::as_array)
                .map(|events| events.iter().map(|event| event.as_str().expect("event").to_owned()).collect())
                .unwrap_or_default(),
        })
        .collect()
}

fn pair(value: &Value) -> (u64, u64) {
    let items = value["$tuple"].as_array().expect("tuple");
    (items[0].as_u64().expect("int"), items[1].as_u64().expect("int"))
}

#[test]
fn frozen_certification_documents_match() {
    let corpus = corpus();
    let cases = corpus.cases("reuse_validation.certification_document");
    assert_eq!(cases.len(), 16, "the corpus's certification_document cases");
    for case in &cases {
        let arguments = &case["arguments"];
        let run = RunFacts {
            run_id: arguments["run_id"].as_u64().expect("run_id"),
            attempt: arguments["attempt"].as_u64().expect("attempt"),
            head: arguments["head"].as_str().expect("head").to_owned(),
            tree: arguments["tree"].as_str().expect("tree").to_owned(),
        };
        let plan = lossless(&corpus.value(&arguments["plan"]));
        let result = certification_document(
            &plan,
            arguments["environment"].as_str().expect("environment"),
            &run,
            &table(&corpus.value(&arguments["table"])),
            pair(&arguments["audits"]),
            arguments["gate_passed"].as_bool().expect("gate_passed"),
        );
        match (&case.get("result"), result) {
            (Some(expected), Ok(document)) => {
                assert_eq!(canonical(&document), canonical(&lossless(&corpus.value(expected))), "{}", case_name(case));
            }
            (None, Err(EvidenceError::InvalidInput(message))) => {
                assert_eq!(case["raised"]["type"], "builtins.ValueError", "{}", case_name(case));
                assert_eq!(message, case["raised"]["message"].as_str().expect("message"), "{}", case_name(case));
            }
            (expected, found) => panic!("{}: expected {expected:?}, found {found:?}", case_name(case)),
        }
    }
}

#[test]
fn frozen_audit_counts_match() {
    let corpus = corpus();
    let cases = corpus.cases("reuse_validation.count_audits");
    assert_eq!(cases.len(), 5);
    for case in &cases {
        let jobs: Vec<Json> = case["arguments"]["jobs"].as_array().expect("jobs").iter().map(lossless).collect();
        let found = count_audits(&jobs, case["arguments"]["required"].as_u64().expect("required"));
        assert_eq!(found, pair(&case["result"]), "{}", case_name(case));
    }
}

/// Replays a recorded callback tape in order.
struct Tape(Mutex<VecDeque<Value>>);

impl Tape {
    fn of(argument: &Value) -> Self {
        let entries = argument.get("tape").and_then(Value::as_array).cloned().unwrap_or_default();
        Self(Mutex::new(entries.into()))
    }

    fn next(&self, args: &[&str]) -> Result<Value, EvidenceError> {
        let entry = self.0.lock().expect("lock").pop_front().unwrap_or_else(|| panic!("an unrecorded call {args:?}"));
        let recorded: Vec<&str> = entry["args"].as_array().expect("args").iter().filter_map(Value::as_str).collect();
        assert_eq!(recorded, args, "calls replay in the recorded order");
        match entry.get("result") {
            Some(result) => Ok(result.clone()),
            None => Err(EvidenceError::Unavailable(format!("{}", entry["raised"]["type"]))),
        }
    }

    fn exhausted(&self) -> bool {
        self.0.lock().expect("lock").is_empty()
    }
}

#[async_trait]
impl ActionsApi for Tape {
    async fn get(&self, endpoint: &str) -> Result<Json, EvidenceError> {
        self.next(&[endpoint]).map(|value| lossless(&value))
    }
}

#[async_trait]
impl Waiter for Tape {
    async fn wait(&mut self) -> bool {
        self.next(&[]).expect("a recorded wait").as_bool().expect("a boolean")
    }
}

#[async_trait]
impl CheckoutRevisions for Tape {
    async fn revision(&self, spelling: &str) -> Result<ObjectId, EvidenceError> {
        self.next(&[spelling]).map(|value| ObjectId(value.as_str().expect("an object ID").to_owned()))
    }
}

fn expected_validation(case: &Value) -> (Option<u64>, &str) {
    let items = case["result"]["$tuple"].as_array().expect("a tuple");
    let run = items[0].as_str().expect("run id");
    (if run.is_empty() { None } else { Some(run.parse().expect("digits")) }, items[1].as_str().expect("reason"))
}

#[test]
fn frozen_find_and_check_validation_cases_match() {
    let corpus = corpus();
    let mut replayed = 0;
    for entry_point in ["reuse_validation.find_validation", "reuse_validation.check_validation"] {
        for case in corpus.cases(entry_point) {
            let arguments = &case["arguments"];
            let api = Tape::of(&arguments["api"]);
            let mut recorded_wait = Tape::of(&arguments["wait"]);
            let waits = arguments.get("wait").is_some();
            let mut no_wait = NoWait;
            let wait: &mut dyn Waiter = if waits { &mut recorded_wait } else { &mut no_wait };
            let text = |name: &str| arguments[name].as_str().expect(name).to_owned();
            let validation = if entry_point.ends_with("find_validation") {
                ready(find_validation(&text("repo"), &text("sha"), &text("before"), &text("tree"), &api, wait)).expect("decides")
            } else {
                let checkout = Tape::of(&case["patched"]["reuse_validation.git_revision"]);
                let before = arguments["event"].get("before").and_then(Value::as_str);
                let validation = ready(check_validation(
                    &text("event_name"),
                    &text("ref"),
                    before,
                    &text("repo"),
                    &text("sha"),
                    &checkout,
                    &api,
                    wait,
                ));
                assert!(checkout.exhausted(), "{}: every recorded Git read was made", case_name(&case));
                validation
            };
            assert_eq!((validation.run_id, validation.reason.message()), expected_validation(&case), "{}", case_name(&case));
            assert!(api.exhausted() && recorded_wait.exhausted(), "{}: every recorded call was made", case_name(&case));
            replayed += 1;
        }
    }
    assert_eq!(replayed, 38, "29 find_validation and 9 check_validation cases");
}

/// The certification input matrix: every edit of a certified control
/// document loses the anchor; the control is credited. Each edited document
/// is stored as the environment's anchor envelope and resolved.
#[test]
fn frozen_certification_matrix_edits_never_anchor() {
    let corpus = corpus();
    let cases: Vec<Value> = corpus
        .cases("reuse_validation.resolve_anchors")
        .into_iter()
        .filter(|case| case_name(case).starts_with("NightlyAnchorTests.test_certification_input_matrix_every_edit_loses_the_anchor"))
        .collect();
    assert_eq!(cases.len(), 84);
    let plan = br#"{"cells":[],"schema_version":8}"#;
    let plan_identity = identity(&canonical(&load_strict(plan, 1024).expect("plan")));
    let plan_sha256 = sha256(plan);
    let (anchor, current) = ("2".repeat(40), "3".repeat(40));
    let git = || {
        Commits(BTreeMap::from([
            (anchor.clone(), ("9".repeat(40), Vec::new())),
            (current.clone(), ("8".repeat(40), vec![anchor.clone()])),
        ]))
    };
    let mut not_ported = Vec::new();
    for case in &cases {
        let arguments = &case["arguments"];
        let policies = table(&arguments["table"]);
        let wsl2 = policies.iter().find(|entry| entry.name == ENV).expect("wsl2 in the table").clone();
        let api = arguments["api"]["tape"].as_array().expect("api tape");
        let artifact = api
            .iter()
            .filter(|entry| entry["args"][0].as_str().is_some_and(|endpoint| endpoint.contains("ci-coverage-v1-wsl2-ubuntu")))
            .find_map(|entry| entry["result"]["artifacts"].as_array().and_then(|artifacts| artifacts.first()).cloned())
            .expect("a wsl2 certification artifact");
        let download = arguments["download"]["tape"]
            .as_array()
            .expect("download tape")
            .iter()
            .find(|entry| entry["args"][1] == artifact["id"])
            .expect("its download")
            .clone();
        let control = |value: &Value| {
            let mut value = value.clone();
            if value["plan_identity"].as_str().is_some_and(|text| text.len() == 64) {
                value["plan_identity"] = json!(plan_identity);
            }
            canonical(&lossless(&value))
        };
        let text = match (download.get("result"), download["raised"]["message"].as_str()) {
            (Some(document), _) => {
                if document["run_id"].as_u64().is_some_and(|run| run != 11) {
                    // The run binding has no R2 equivalent: the envelope is
                    // found by environment, not through a workflow run.
                    not_ported.push(case_name(case).to_owned());
                    continue;
                }
                control(document)
            }
            (None, Some(message)) if message.contains("duplicate key") => {
                let first = cases[0]["arguments"]["download"]["tape"][0]["result"].clone();
                control(&first).replacen('{', &format!(r#"{{"head":"{anchor}","#), 1)
            }
            (None, Some(message)) if message.contains("Extra data") => {
                let first = cases[0]["arguments"]["download"]["tape"][0]["result"].clone();
                format!("{} {{}}", control(&first))
            }
            (None, _) => "a certification that cannot be read".to_owned(),
        };
        let store = Arc::new(MemoryStore::new());
        store.insert(&format!("rb/plans/sha256/{plan_sha256}"), plan.as_slice());
        let envelope = AnchorEnvelope {
            environment: ENV.to_owned(),
            head: anchor.clone(),
            certification_sha256: sha256(text.as_bytes()),
            certification: text,
            plan_sha256: plan_sha256.clone(),
            evidence: Vec::new(),
        };
        store.insert(ANCHOR_KEY, canonical(&envelope.to_json()).into_bytes());
        let world = world_over(store, git());
        let resolution = ready(world.client.resolve_anchors(&ObjectId(current.clone()), &[wsl2])).expect("resolves");
        let expected = case["result"]["anchors"]
            .as_array()
            .expect("anchors")
            .iter()
            .find(|entry| entry["environment"] == ENV)
            .expect("the wsl2 entry")["reason"]
            .clone();
        let found = canonical(&resolution[0].anchor_input());
        assert!(found.contains(&format!(r#""reason":{expected}"#)), "{}: {found}", case_name(case));
    }
    assert_eq!(not_ported, ["NightlyAnchorTests.test_certification_input_matrix_every_edit_loses_the_anchor-077"]);
}

// --- Merge-triggered certification and the CLI's run inputs ---------------------

/// [`simple_run`] certified by a run of `event`.
fn event_run(world: &World, head: u8, event: &str) -> Result<AnchorAdvance, EvidenceError> {
    publish(&world.store, head, "alpha", &[("pass", &format!("run-{head}"))]);
    let plan = simple_run(head).plan;
    let run = RunFacts { run_id: 20 + u64::from(head), attempt: 1, head: commit(head), tree: tree(head) };
    let value = load_strict(&plan, usize::MAX).expect("plan");
    let document = certification_document_for(&value, ENV, &run, event, &[policy()], (1, 1), true)?;
    Ok(AnchorAdvance { environment: policy(), certification: canonical(&document).into_bytes(), plan })
}

#[test]
fn a_merge_triggered_push_run_certifies_and_a_nightly_advances_past_it() {
    let world = world();
    let push = event_run(&world, 1, "push").expect("a push run certifies");
    assert!(String::from_utf8_lossy(&push.certification).contains(r#""event":"push""#));
    assert!(matches!(advance(&world, &push).expect("advances"), AdvanceOutcome::Created { .. }));
    assert_eq!(anchored_head(&resolve(&world, 2)), commit(1), "a push-certified anchor is read back");

    let nightly = event_run(&world, 2, "schedule").expect("a nightly certifies");
    assert!(matches!(advance(&world, &nightly).expect("advances"), AdvanceOutcome::Advanced { .. }));
    assert_eq!(stored_head(&world), commit(2));
}

#[test]
fn push_recheck_and_historical_schedule_can_certify_coverage() {
    let world = world();
    let refused = event_run(&world, 1, "pull_request").expect_err("refused");
    assert!(matches!(refused, EvidenceError::InvalidInput(_)), "{refused}");
    let recheck = event_run(&world, 1, "workflow_dispatch").expect("re-check certifies");
    assert!(matches!(advance(&world, &recheck).unwrap(), AdvanceOutcome::Created { .. }));

    // A stored anchor whose certification names another event does not verify.
    let stored = world.store.bytes(ANCHOR_KEY).expect("anchor");
    let mut envelope = AnchorEnvelope::load(&stored).expect("valid");
    envelope.certification = envelope.certification.replace(r#""event":"workflow_dispatch""#, r#""event":"pull_request""#);
    envelope.certification_sha256 = sha256(envelope.certification.as_bytes());
    world.store.insert(ANCHOR_KEY, envelope.to_canonical().expect("canonical").into_bytes());
    assert!(matches!(recovery(&resolve(&world, 2)), RecoveryReason::Invalid(_)));
}

#[test]
fn an_anchored_entry_lists_covered_cells_as_the_planner_read_them() {
    let world = world();
    advance(&world, &certified_run(&world, 1)).expect("advances");
    let entry = resolve(&world, 2).anchor_input();
    let members: Vec<String> =
        entry.as_object().expect("entry").iter().map(|(name, _)| name.to_string_lossy()).collect();
    assert_eq!(members, ["environment", "mode", "anchor", "reason", "source", "covered_cells"]);
    let cell = &entry.as_object().expect("entry").get("covered_cells").and_then(Json::as_array).expect("cells")[0];
    let order: Vec<String> = cell.as_object().expect("cell").iter().map(|(name, _)| name.to_string_lossy()).collect();
    assert_eq!(order, ["contract", "gate", "package"], "the key order of the canonical certification it came from");
}

/// Pages of jobs keyed by page number; any other endpoint panics.
fn job_pages(pages: &[usize]) -> FixedApi {
    let answers = pages
        .iter()
        .enumerate()
        .map(|(index, count)| {
            let jobs: Vec<Value> = (0..*count)
                .map(|job| json!({"name": if job == 0 { "core / Check required results" } else { "test" }, "conclusion": "success"}))
                .collect();
            (format!("repos/o/r/actions/runs/9/jobs?filter=latest&per_page=100&page={}", index + 1), json!({"jobs": jobs}))
        })
        .collect();
    FixedApi(answers, Mutex::new(0))
}

#[test]
fn run_jobs_reads_every_page_and_refuses_a_run_too_long_to_count() {
    let api = job_pages(&[100, 3]);
    let jobs = ready(run_jobs(&api, "o/r", 9)).expect("two pages");
    assert_eq!(jobs.len(), 103);
    assert_eq!(count_audits(&jobs, 2), (2, 2));

    let api = job_pages(&[100; JOBS_MAX_PAGES]);
    assert!(matches!(ready(run_jobs(&api, "o/r", 9)), Err(EvidenceError::Unavailable(_))));
    let api = FixedApi(
        BTreeMap::from([("repos/o/r/actions/runs/9/jobs?filter=latest&per_page=100&page=1".to_owned(), json!({"jobs": {}}))]),
        Mutex::new(0),
    );
    assert!(matches!(ready(run_jobs(&api, "o/r", 9)), Err(EvidenceError::Malformed { .. })));
}

#[test]
fn certify_run_builds_one_named_certification_per_coverage_anchor() {
    let mut plan: Value = serde_json::from_slice(&simple_run(1).plan).expect("plan");
    plan["packages"] = json!([
        {"package": "alpha", "area": "alpha", "gates": ["L1"]},
        {"package": "beta", "area": "beta", "gates": []},
    ]);
    let bytes = plan.to_string().into_bytes();
    let run = RunFacts { run_id: 21, attempt: 2, head: commit(1), tree: tree(1) };
    let jobs = [lossless(&json!({"name": "alpha / Check required results", "conclusion": "success"}))];

    let artifacts = certify_run(&bytes, "plan.json", &run, "push", &[policy()], &jobs, true).expect("certifies");
    assert_eq!(artifacts.len(), 1);
    let artifact = &artifacts[0];
    assert_eq!(artifact.environment, ENV);
    assert!(artifact.certified, "one area with gates needs one passed audit");
    assert_eq!(artifact.name, format!("ci-coverage-v1-{ENV}-{}-{}", commit(1), &policy().digest()[..16]));
    let document: Value = serde_json::from_slice(&artifact.bytes).expect("JSON");
    assert_eq!((document["event"].as_str(), document["attempt"].as_u64()), (Some("push"), Some(2)));
    assert_eq!(String::from_utf8(artifact.bytes.clone()).expect("UTF-8"), canonical(&lossless(&document)), "canonical bytes");

    let failed = certify_run(&bytes, "plan.json", &run, "push", &[policy()], &jobs, false).expect("certifies");
    assert!(!failed[0].certified, "a failed gate never certifies");
    let unaudited = certify_run(&bytes, "plan.json", &run, "push", &[policy()], &[], true).expect("certifies");
    assert!(!unaudited[0].certified, "a missing audit never certifies");

    plan["packages"] = json!([{"package": "alpha", "gates": ["L1"]}]);
    let error = certify_run(&plan.to_string().into_bytes(), "plan.json", &run, "push", &[policy()], &jobs, true)
        .expect_err("no area");
    assert!(error.to_string().contains("area"), "{error}");
}

#[test]
fn certification_names_carry_the_environment_head_and_policy_prefix() {
    let digest = "0123456789abcdef0123";
    assert_eq!(
        certification_name("windows-latest", &commit(3), digest).expect("named"),
        format!("ci-coverage-v1-windows-latest-{}-0123456789abcdef", commit(3))
    );
    for (environment, head, digest) in
        [("beos", commit(3), digest.to_owned()), ("windows-latest", "abc".to_owned(), digest.to_owned()), ("windows-latest", commit(3), "0123".to_owned())]
    {
        assert!(certification_name(environment, &head, &digest).is_err(), "{environment} {head} {digest}");
    }
}

#[test]
fn the_environment_table_reads_names_and_events_and_refuses_every_other_shape() {
    let table = EnvironmentPolicy::table(
        br#"{"schema_version":3,"environments":[{"name":"ubuntu-latest","events":["push"],"runner":"x"},{"name":"wsl2-ubuntu"}]}"#,
        "environments.json",
    )
    .expect("reads");
    assert_eq!(table, [EnvironmentPolicy::new("ubuntu-latest", &["push"]), EnvironmentPolicy::new("wsl2-ubuntu", &[])]);
    assert!(table[0].plans_for("push") && !table[0].plans_for("schedule"));
    assert!(table[1].plans_for("schedule") && table[1].is_scheduled(), "absent events mean every event");

    for (shape, document) in [
        ("not JSON", "{"),
        ("no environments", r#"{"rows":[]}"#),
        ("environments not a list", r#"{"environments":{}}"#),
        ("a row not an object", r#"{"environments":[1]}"#),
        ("an unknown name", r#"{"environments":[{"name":"beos"}]}"#),
        ("a repeated name", r#"{"environments":[{"name":"wsl2-ubuntu"},{"name":"wsl2-ubuntu"}]}"#),
        ("events not a list", r#"{"environments":[{"name":"wsl2-ubuntu","events":"push"}]}"#),
        ("an unknown event", r#"{"environments":[{"name":"wsl2-ubuntu","events":["merge_group"]}]}"#),
    ] {
        let error = EnvironmentPolicy::table(document.as_bytes(), "environments.json").expect_err(shape);
        assert!(matches!(error, EvidenceError::InvalidInput(_)) && error.to_string().contains("environments.json"), "{shape}: {error}");
    }
}

#[test]
fn historical_audits_require_a_nonempty_complete_successful_audit_set() {
    use evidence_client::anchors::legacy_audits_passed;

    for (jobs, passed) in [
        (json!([]), false),
        (json!([{"name":"area / coverage-audit","conclusion":"success"},
                {"name":"area / Check required results","conclusion":"success"}]), true),
        (json!([{"name":"area / coverage-audit","conclusion":"success"},
                {"name":"area / Check required results","conclusion":"skipped"}]), false),
    ] {
        let api = FixedApi(BTreeMap::from([(
            "repos/o/r/actions/runs/9/jobs?filter=latest&per_page=100&page=1".to_owned(),
            json!({"jobs": jobs}),
        )]), Mutex::new(0));
        assert_eq!(ready(legacy_audits_passed(&api, "o/r", 9)).unwrap(), passed);
    }
    let malformed = FixedApi(BTreeMap::from([(
        "repos/o/r/actions/runs/9/jobs?filter=latest&per_page=100&page=1".to_owned(),
        json!({"jobs":[{"name":"area / coverage-audit","conclusion":"success"}, {"name":null}]}),
    )]), Mutex::new(0));
    assert!(ready(legacy_audits_passed(&malformed, "o/r", 9)).is_err());
    assert!(ready(legacy_audits_passed(&job_pages(&[100; JOBS_MAX_PAGES]), "o/r", 9)).is_err());
}

#[test]
fn a_recheck_certifies_a_completed_environment_when_another_build_fails() {
    use evidence_client::anchors::certify_protected_run;

    let mut plan: Value = serde_json::from_slice(&simple_run(1).plan).unwrap();
    plan["packages"] = json!([{"package":"alpha", "area":"alpha", "gates":["L1"]}]);
    let mut windows_cell = plan["cells"][0].clone();
    windows_cell["environment"] = json!("windows-latest");
    plan["cells"].as_array_mut().unwrap().push(windows_cell);
    let mut windows_anchor = plan["coverage_anchors"][0].clone();
    windows_anchor["environment"] = json!("windows-latest");
    plan["coverage_anchors"].as_array_mut().unwrap().push(windows_anchor);
    let bytes = plan.to_string().into_bytes();
    let run = RunFacts { run_id: 18, attempt: 2, head: commit(1), tree: tree(1) };
    let policy = [policy(), EnvironmentPolicy::new("windows-latest", &["workflow_dispatch"])];
    let jobs = [
        lossless(&json!({"name":"ci-gate","conclusion":"failure"})),
        lossless(&json!({"name":"area-ci (alpha) / Check required results","conclusion":"failure"})),
        lossless(&json!({"name":format!("area-ci (alpha) / wsl2 (alpha, L1, {ENV}, windows-latest) / Run guest tests"), "conclusion":"success"})),
        lossless(&json!({"name":"build (windows-latest)","conclusion":"failure"})),
    ];
    let witnessed = BTreeSet::from([CellKey { package: "alpha".to_owned(), gate: "L1".to_owned(), environment: ENV.to_owned() }]);
    let missing_output = certify_protected_run(&bytes, "recheck.json", &run, "workflow_dispatch", &policy, &jobs, &BTreeSet::new()).unwrap();
    assert!(missing_output.iter().all(|item| !item.certified));
    let results = certify_protected_run(&bytes, "recheck.json", &run, "workflow_dispatch", &policy, &jobs, &witnessed).unwrap();
    assert_eq!(results.iter().map(|item| (item.environment.as_str(), item.certified)).collect::<Vec<_>>(),
               [(ENV, true), ("windows-latest", false)]);
    let cancelled = lossless(&json!({"name":"ci-gate","conclusion":"cancelled"}));
    let mut jobs = jobs;
    jobs[0] = cancelled;
    let results = certify_protected_run(&bytes, "recheck.json", &run, "workflow_dispatch", &policy, &jobs, &witnessed).unwrap();
    assert!(results.iter().all(|item| !item.certified));
}
