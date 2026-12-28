//! Protected exact-attempt certification (`anchors::evaluate`) through the
//! public API: `validate_attempt` then `certify_attempt` over a scripted
//! GitHub ([`StubForge`]), a synthetic history ([`Commits`]), and the
//! conditional in-memory store. Durable evidence is published with the real
//! append protocol.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;
use std::time::SystemTime;

use async_trait::async_trait;
use bytes::Bytes;
use evidence_client::anchors::{
    AnchorResolution, AttemptRefusal, AttemptReport, BuildStatus, EnvironmentPolicy, OutcomeKind, SliceProof,
    ValidatedAttempt,
};
use evidence_client::canonical::{Json, canonical, identity, load_strict, observation_identity};
use evidence_client::contracts::{
    AnchorEnvelope, Attachment, Availability, BlobRef, CellRecord, CellRecordHeader, Certification, CollectionGroup,
    Document, ReferenceKind, parse_collection,
};
use evidence_client::git_inputs::ObjectId;
use evidence_client::hosted::WORKFLOW_PATH;
use evidence_client::keys::{InputDescriptor, Keys};
use evidence_client::promotion::{PullRequestFacts, PullRequestPage, ReleaseFacts};
use evidence_client::storage::append::{BlobSource, append_record};
use evidence_client::{CellKey, Clock, EvidenceClient, EvidenceError, Forge, LocalBytes, RepositoryContext, Scope, Services};
use serde_json::{Value, json};

use crate::common::memory::{Fault, MemoryStore, Op};
use crate::common::stub_forge::{StubForge, job};
use crate::common::{Commits, ready};

const RUN: u64 = 900;
const ROOT: &str = "1111111111111111111111111111111111111111";
const PREV: &str = "3333333333333333333333333333333333333333";
const HEAD: &str = "4444444444444444444444444444444444444444";
const OTHER: &str = "5555555555555555555555555555555555555555";
const LINUX: &str = "ubuntu-latest";
const WINDOWS: &str = "windows-latest";
const WSL2: &str = "wsl2-ubuntu";

const ADMIT_JOB: u64 = 1;
const PLAN_JOB: u64 = 2;
/// The area audit job of attempt 1.
const AUDIT_JOB: u64 = 10;
const BUILD_JOB: u64 = 30;

fn tree_of(commit: &str) -> String {
    let letter = match &commit[..1] {
        "1" => "a",
        "3" => "b",
        "4" => "c",
        _ => "d",
    };
    letter.repeat(40)
}

fn context() -> RepositoryContext {
    RepositoryContext::rusty_biscuit()
}

fn sha256(bytes: &[u8]) -> String {
    biscuit_hash::sha256_hash_bytes(bytes)
}

fn lossless(value: &Value) -> Json {
    load_strict(value.to_string().as_bytes(), usize::MAX).expect("loads")
}

fn contract(package: &str, gate: &str) -> String {
    identity(&format!("{package}/{gate}"))
}

fn table(environments: &[&str]) -> Vec<EnvironmentPolicy> {
    environments.iter().map(|name| EnvironmentPolicy::new(name, &["push"])).collect()
}

// --- the world -----------------------------------------------------------------

pub(crate) struct FixedClock;

impl Clock for FixedClock {
    fn now(&self) -> SystemTime {
        SystemTime::UNIX_EPOCH
    }
}

pub(crate) struct NoForge;

#[async_trait]
impl Forge for NoForge {
    async fn pull_request(&self, _: u64) -> Result<Option<PullRequestFacts>, EvidenceError> {
        Err(EvidenceError::Unavailable("certification never asks the forge".to_owned()))
    }
    async fn merged_pull_requests(&self, _: Option<&str>) -> Result<PullRequestPage, EvidenceError> {
        Err(EvidenceError::Unavailable("certification never asks the forge".to_owned()))
    }
    async fn branch_head(&self, _: &str) -> Result<Option<ObjectId>, EvidenceError> {
        Err(EvidenceError::Unavailable("certification never asks the forge".to_owned()))
    }
    async fn tag_target(&self, _: &str) -> Result<Option<ObjectId>, EvidenceError> {
        Err(EvidenceError::Unavailable("certification never asks the forge".to_owned()))
    }
    async fn release(&self, _: &str) -> Result<Option<ReleaseFacts>, EvidenceError> {
        Err(EvidenceError::Unavailable("certification never asks the forge".to_owned()))
    }
}

#[async_trait]
impl LocalBytes for NoForge {
    async fn read(&self, path: &Path, _: u64) -> Result<Option<Vec<u8>>, EvidenceError> {
        panic!("certification read the local file {}", path.display())
    }
}

fn history() -> Commits {
    let commit = |sha: &str, parents: &[&str]| {
        (sha.to_owned(), (tree_of(sha), parents.iter().map(|parent| (*parent).to_owned()).collect::<Vec<_>>()))
    };
    Commits(BTreeMap::from([commit(ROOT, &[]), commit(PREV, &[ROOT]), commit(HEAD, &[PREV]), commit(OTHER, &[ROOT])]))
}

struct World {
    store: Arc<MemoryStore>,
    client: EvidenceClient,
}

fn world() -> World {
    let store = Arc::new(MemoryStore::new());
    let services = Services {
        store: store.clone(),
        git: Arc::new(history()),
        forge: Arc::new(NoForge),
        clock: Arc::new(FixedClock),
        local: Arc::new(NoForge),
    };
    World { store, client: EvidenceClient::new(context(), services) }
}

fn anchor_key(environment: &str) -> String {
    format!("rb/anchors/{environment}.json")
}

// --- durable evidence ------------------------------------------------------------

fn report(run: &str) -> String {
    format!("<testsuites tests=\"10\" name=\"{run}\"/>")
}

fn observation(package: &str, gate: &str, outcome: &str, run: &str) -> Value {
    let passed = outcome == "pass";
    let mut cell = json!({
        "backends": [], "completion": "complete",
        "counts": {"errored": 0, "failed": if passed { 0 } else { 1 }, "passed": if passed { 9 } else { 8 }, "skipped": 1, "total": 10},
        "duration_s": 35, "exit_code": if passed { 0 } else { 100 }, "gate": gate,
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

/// One collection at [`HEAD`] in `scope` holding a `package`/`gate`
/// observation on `environment` per `(outcome, run)`.
fn publish(store: &MemoryStore, scope: &Scope, environment: &str, package: &str, gate: &str, results: &[(&str, &str)]) {
    publish_at(store, scope, (HEAD, &tree_of(HEAD)), environment, package, gate, results);
}

/// [`publish`] at `(head, tree)`: a hook's durable evidence, appended
/// through the real append protocol.
pub(crate) fn publish_at(
    store: &MemoryStore, scope: &Scope, (head, tree): (&str, &str), environment: &str, package: &str, gate: &str,
    results: &[(&str, &str)],
) {
    let mut pairs: Vec<(Value, &str)> = results.iter().map(|(outcome, run)| (observation(package, gate, outcome, run), *run)).collect();
    pairs.sort_by_key(|(member, _)| member["observation_id"].as_str().expect("id").to_owned());
    let (members, runs): (Vec<Value>, Vec<&str>) = pairs.into_iter().unzip();
    let bytes = json!({"schema_version": 3, "environment": environment, "head": head, "tree": tree, "observations": members})
        .to_string()
        .into_bytes();
    let ids: Vec<String> = parse_collection(&bytes, 1 << 20).expect("valid").observation_ids().map(str::to_owned).collect();
    let refs: Vec<&str> = ids.iter().map(String::as_str).collect();
    let mut attachments = Vec::new();
    let mut blobs = BTreeMap::new();
    for (member, run) in members.iter().zip(runs) {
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
    let cell = CellKey { package: package.to_owned(), environment: environment.to_owned(), gate: gate.to_owned() };
    let inputs = InputDescriptor::Tree(ObjectId(tree.to_owned()));
    let header = CellRecordHeader {
        repository_id: context().repository_id,
        scope: scope.label(),
        cell,
        inputs: inputs.segments().expect("segments").join("/"),
    };
    let group = CollectionGroup::from_original(&bytes, &refs).expect("a group");
    let record = CellRecord::new(header, vec![group], Vec::new(), attachments).expect("a record");
    ready(append_record(store, &Keys::new(&context()), scope, &inputs, &record, &Reports(blobs))).expect("appends");
}

// --- plans -------------------------------------------------------------------------

/// A plan cell of area `alpha` unless `area` says otherwise.
fn cell(package: &str, environment: &str, gate: &str, state: &str, execution: &str, reusable: bool) -> Value {
    json!({
        "package": package, "area": "alpha", "environment": environment, "gate": gate,
        "state": state, "execution": execution, "origin": "ci", "reusable": reusable,
    })
}

fn executed(package: &str, environment: &str, gate: &str) -> Value {
    cell(package, environment, gate, "pending", "execute", false)
}

/// A full-scope coverage-anchor row requiring `required`.
fn full_row(environment: &str, required: &[(&str, &str)]) -> Value {
    let required: Vec<Value> = required
        .iter()
        .map(|(package, gate)| json!({"package": package, "gate": gate, "contract": contract(package, gate)}))
        .collect();
    json!({
        "environment": environment, "mode": "full", "anchor": null, "reason": "bootstrap-no-run",
        "source": {"kind": "none", "run_id": null, "head": null, "certification_sha256": null, "plan_sha256": null},
        "policy_delta": [], "inherited_cells": [], "reopened_cells": [], "required_cells": required,
        "inherited_probe": {"packages": [], "cells": [], "builds": []},
    })
}

fn plan(head: &str, cells: Vec<Value>, builds: Vec<Value>, rows: Vec<Value>) -> Value {
    json!({"schema_version": 10, "head": head, "cells": cells, "builds": builds, "coverage_anchors": rows})
}

fn build(package: &str, producer: &str, key: &str) -> Value {
    json!({
        "key": key, "package": package, "producer": producer, "artifact": format!("build-{package}-{producer}-{key}"),
        "identity": {"features": ""},
    })
}

// --- the scenario ------------------------------------------------------------------

/// An artifact's name and its `(member, bytes)` pairs.
type Artifact = (String, Vec<(String, Vec<u8>)>);

/// A binding field and the edit that breaks it.
type BindingEdit = (&'static str, Box<dyn Fn(&mut Value)>);

/// One run of [`RUN`] at [`HEAD`]: its plan, the attempt certified, every
/// attempt's jobs, and its artifacts.
struct Scenario {
    attempt: u64,
    conclusion: &'static str,
    /// The plan member's bytes, as uploaded (pretty-printed on purpose: a
    /// binding names these bytes, not their canonical form).
    plan: Vec<u8>,
    jobs: BTreeMap<u64, Vec<Value>>,
    artifacts: Vec<Artifact>,
}

impl Scenario {
    fn new(plan: &Value) -> Self {
        let mut scenario = Self {
            attempt: 1,
            conclusion: "failure",
            plan: serde_json::to_vec_pretty(plan).expect("plan"),
            jobs: BTreeMap::new(),
            artifacts: Vec::new(),
        };
        scenario.job(1, ADMIT_JOB, "Admit CI request", 1);
        scenario.job(1, PLAN_JOB, "Choose required work", 1);
        scenario.job(1, AUDIT_JOB, "area-ci (alpha) / Check required results", 1);
        scenario.job(1, BUILD_JOB, "build (ubuntu-latest)", 1);
        let admission = json!({
            "kind": "ci_admission", "schema_version": 1, "repository": context().full_name,
            "repository_id": context().repository_id, "workflow_path": WORKFLOW_PATH, "run_id": RUN, "attempt": 1,
            "event": "push", "mode": "push", "triggering_head": HEAD, "admitted_head": HEAD,
            "admitted_at": "2026-11-20T10:00:00Z",
        });
        scenario.artifact("ci-admission-1", vec![("admission.json", admission.to_string().into_bytes())]);
        let plan = scenario.plan.clone();
        scenario.artifact("ci-resolved-plan-1", vec![("resolved-plan.json", plan)]);
        scenario
    }

    fn job(&mut self, attempt: u64, id: u64, name: &str, run_attempt: u64) {
        self.jobs.entry(attempt).or_default().push(job(id, name, run_attempt));
    }

    /// A second attempt that retained the admission, scope, and build jobs.
    fn rerun(&mut self) {
        self.attempt = 2;
        self.job(2, ADMIT_JOB, "Admit CI request", 1);
        self.job(2, PLAN_JOB, "Choose required work", 1);
        self.job(2, BUILD_JOB, "build (ubuntu-latest)", 1);
    }

    fn artifact(&mut self, name: &str, members: Vec<(&str, Vec<u8>)>) {
        self.artifacts.push((name.to_owned(), members.into_iter().map(|(name, bytes)| (name.to_owned(), bytes)).collect()));
    }

    fn binding(&self, artifact: &str, source_attempt: u64, area: Option<&str>, job: Option<u64>, members: &[(&str, &[u8])]) -> Value {
        let digests: serde_json::Map<String, Value> =
            members.iter().map(|(name, bytes)| ((*name).to_owned(), Value::from(sha256(bytes)))).collect();
        json!({
            "kind": "ci_artifact_binding", "schema_version": 1, "run_id": RUN, "source_attempt": source_attempt,
            "admitted_head": HEAD, "plan_sha256": sha256(&self.plan), "artifact": artifact, "area": area,
            "producer_job_id": job, "members": digests,
        })
    }

    /// `ci-results-alpha-<k>` proving `rows` `(package, environment, gate,
    /// disposition)`, its binding edited by `edit`.
    fn slice_with(&mut self, k: u64, job: u64, rows: &[(&str, &str, &str, &str)], global: &[&str], edit: impl FnOnce(&mut Value)) {
        let cells: Vec<Value> = rows
            .iter()
            .map(|(package, environment, gate, disposition)| {
                json!({"package": package, "environment": environment, "gate": gate, "disposition": disposition, "findings": []})
            })
            .collect();
        let proof = json!({"kind": "ci_slice_proof", "schema_version": 1, "cells": cells, "global_findings": global}).to_string().into_bytes();
        let results = br#"{"schema_version":5}"#.to_vec();
        let mut binding =
            self.binding("ci-results-alpha", k, Some("alpha"), Some(job), &[("ci-results-alpha.json", &results), ("coverage-proof.json", &proof)]);
        edit(&mut binding);
        self.artifact(
            &format!("ci-results-alpha-{k}"),
            vec![("ci-results-alpha.json", results), ("coverage-proof.json", proof), ("binding.json", binding.to_string().into_bytes())],
        );
    }

    fn slice(&mut self, rows: &[(&str, &str, &str, &str)]) {
        self.slice_with(1, AUDIT_JOB, rows, &[], |_| {});
    }

    /// A producer status for `package`/`gate` on `environment` from job
    /// `job` of attempt 1, optionally naming a consumed `(key, digest)`.
    fn status(&mut self, package: &str, gate: &str, environment: &str, result: &str, consumed: Option<(&str, &str)>, job: u64) {
        let mut status = json!({"package": package, "job": gate, "environment": environment, "result": result});
        if let Some((key, digest)) = consumed {
            status["build"] = json!({"key": key, "producer": LINUX, "digest": digest});
        }
        let bytes = status.to_string().into_bytes();
        let name = format!("status-{package}-{gate}-{environment}");
        let binding = self.binding(&name, 1, None, Some(job), &[("status.json", &bytes)]);
        self.job(1, job, &format!("producer {package} {gate} {environment}"), 1);
        self.artifact(&name, vec![("status.json", bytes), ("binding.json", binding.to_string().into_bytes())]);
    }

    fn build_status(&mut self, package: &str, key: &str, result: &str, digest: Option<&str>) {
        let status = json!({
            "schema_version": 1, "package": package, "key": key, "producer": LINUX,
            "artifact": format!("build-{package}-{LINUX}-{key}"), "result": result, "stage": "produce", "digest": digest,
        });
        let bytes = status.to_string().into_bytes();
        let name = format!("build-status-{package}-{LINUX}-{key}");
        let binding = self.binding(&name, 1, None, Some(BUILD_JOB), &[("build-status.json", &bytes)]);
        self.artifact(&name, vec![("build-status.json", bytes), ("binding.json", binding.to_string().into_bytes())]);
    }

    fn forge(&self) -> StubForge {
        let id = context().repository_id;
        let run = |attempt: u64| {
            json!({
                "id": RUN, "run_attempt": attempt, "path": WORKFLOW_PATH, "event": "push", "status": "completed",
                "conclusion": self.conclusion, "head_sha": HEAD, "head_branch": "main",
                "repository": {"id": id}, "head_repository": {"id": id}, "pull_requests": [],
            })
        };
        let mut forge = StubForge::new(run(1)).tip(HEAD);
        if self.attempt == 2 {
            forge = forge.attempt(run(2));
        }
        for (attempt, jobs) in &self.jobs {
            forge = forge.jobs(*attempt, jobs.clone());
        }
        for commit in [ROOT, PREV, HEAD, OTHER] {
            forge = forge.tree(commit, &tree_of(commit));
        }
        for (name, members) in &self.artifacts {
            let members: Vec<(&str, &[u8])> = members.iter().map(|(name, bytes)| (name.as_str(), bytes.as_slice())).collect();
            forge = forge.artifact(name, &members);
        }
        forge
    }

    fn validate(&self, world: &World) -> Result<(StubForge, ValidatedAttempt), AttemptRefusal> {
        let forge = self.forge();
        let validated = ready(world.client.validate_attempt(&forge, RUN, self.attempt))?;
        Ok((forge, validated))
    }

    fn certify(&self, world: &World, environments: &[&str]) -> AttemptReport {
        let (forge, validated) = self.validate(world).unwrap_or_else(|refusal| panic!("refused: {refusal:?}"));
        ready(world.client.certify_attempt(&forge, &validated, &table(environments)))
    }
}

fn outcome<'a>(report: &'a AttemptReport, environment: &str) -> &'a evidence_client::anchors::EnvironmentOutcome {
    report.environments.iter().find(|outcome| outcome.environment == environment).expect("an outcome")
}

fn kinds(report: &AttemptReport) -> Vec<(&str, OutcomeKind)> {
    report.environments.iter().map(|outcome| (outcome.environment.as_str(), outcome.outcome)).collect()
}

fn reasons(report: &AttemptReport, environment: &str) -> String {
    outcome(report, environment).reasons.join(" | ")
}

fn anchored(world: &World, environment: &str) -> Option<String> {
    world.store.bytes(&anchor_key(environment)).map(|bytes| AnchorEnvelope::load(&bytes).expect("valid").head)
}

/// Windows and WSL2 each executing `alpha` L1, both required.
fn two_environment_plan() -> Value {
    plan(
        HEAD,
        vec![executed("alpha", WINDOWS, "L1"), executed("alpha", WSL2, "L1")],
        Vec::new(),
        vec![full_row(WINDOWS, &[("alpha", "L1")]), full_row(WSL2, &[("alpha", "L1")])],
    )
}

// --- environments are independent ---------------------------------------------------------

#[test]
fn one_environment_advances_while_another_is_blocked() {
    let world = world();
    let mut scenario = Scenario::new(&two_environment_plan());
    scenario.slice(&[("alpha", WINDOWS, "L1", "proven"), ("alpha", WSL2, "L1", "failed")]);
    scenario.status("alpha", "L1", WINDOWS, "success", None, 20);
    scenario.status("alpha", "L1", WSL2, "failure", None, 21);

    let report = scenario.certify(&world, &[WINDOWS, WSL2]);
    assert!(report.scoped_request);
    assert_eq!(kinds(&report), [(WINDOWS, OutcomeKind::Created), (WSL2, OutcomeKind::Blocked)]);
    assert!(reasons(&report, WSL2).contains("the slice says failed"), "{}", reasons(&report, WSL2));
    assert!(reasons(&report, WSL2).contains("its producer concluded failure"), "{}", reasons(&report, WSL2));
    assert_eq!(outcome(&report, WINDOWS).covered_cells, [("alpha".to_owned(), "L1".to_owned())]);
    assert_eq!(outcome(&report, WSL2).blocked_cells, [("alpha".to_owned(), "L1".to_owned())]);
    assert_eq!(anchored(&world, WINDOWS).as_deref(), Some(HEAD));
    assert_eq!(anchored(&world, WSL2), None, "a blocked environment writes nothing");
    let wsl2 = outcome(&report, WSL2).certification.as_ref().expect("a blocked environment's certification is kept");
    assert!(!wsl2.certified);

    // The structured outcome every caller reads.
    let document = canonical(&report.to_json());
    for member in [
        r#""kind":"anchor_certification_outcome""#, r#""schema_version":1"#, r#""scoped_request":true"#,
        &format!(r#""admitted_head":"{HEAD}""#), r#""outcome":"created""#, r#""outcome":"blocked""#,
        r#""covered_cells":[{"gate":"L1","package":"alpha"}]"#,
    ] {
        assert!(document.contains(member), "{member} in {document}");
    }
}

#[test]
fn certifying_the_same_attempt_again_leaves_the_anchor_unchanged() {
    let world = world();
    let mut scenario = Scenario::new(&two_environment_plan());
    scenario.slice(&[("alpha", WINDOWS, "L1", "proven"), ("alpha", WSL2, "L1", "proven")]);
    scenario.status("alpha", "L1", WINDOWS, "success", None, 20);
    scenario.status("alpha", "L1", WSL2, "success", None, 21);
    assert_eq!(kinds(&scenario.certify(&world, &[WINDOWS, WSL2])), [(WINDOWS, OutcomeKind::Created), (WSL2, OutcomeKind::Created)]);
    let writes = world.store.count(Op::PutCreate) + world.store.count(Op::PutMatch);
    assert_eq!(kinds(&scenario.certify(&world, &[WINDOWS, WSL2])), [(WINDOWS, OutcomeKind::Unchanged), (WSL2, OutcomeKind::Unchanged)]);
    assert_eq!(world.store.count(Op::PutCreate) + world.store.count(Op::PutMatch), writes, "nothing was written again");
}

#[test]
fn one_environments_write_error_leaves_the_others_evaluated_and_reported() {
    let world = world();
    let plan = plan(
        HEAD,
        vec![executed("alpha", LINUX, "L1"), executed("alpha", WINDOWS, "L1"), executed("alpha", WSL2, "L1")],
        Vec::new(),
        vec![full_row(LINUX, &[("alpha", "L1")]), full_row(WINDOWS, &[("alpha", "L1")]), full_row(WSL2, &[("alpha", "L1")])],
    );
    let mut scenario = Scenario::new(&plan);
    scenario.slice(&[("alpha", LINUX, "L1", "proven"), ("alpha", WINDOWS, "L1", "proven"), ("alpha", WSL2, "L1", "proven")]);
    for (job, environment) in [(20, LINUX), (21, WINDOWS), (22, WSL2)] {
        scenario.status("alpha", "L1", environment, "success", None, job);
    }
    world.store.hook(Op::PutCreate, &anchor_key(WINDOWS), 1, |_| {
        Some(Fault::Fail(EvidenceError::Unavailable("the bucket refused the write".to_owned())))
    });

    let report = scenario.certify(&world, &[LINUX, WINDOWS, WSL2]);
    assert_eq!(
        kinds(&report),
        [(LINUX, OutcomeKind::Created), (WINDOWS, OutcomeKind::Error), (WSL2, OutcomeKind::Created)]
    );
    assert!(reasons(&report, WINDOWS).contains("the bucket refused the write"), "{}", reasons(&report, WINDOWS));
    assert!(report.errored());
    assert_eq!(anchored(&world, WINDOWS), None);
    assert_eq!(anchored(&world, WSL2).as_deref(), Some(HEAD), "the environment after the failed write still advanced");
}

#[test]
fn two_cells_of_one_area_are_judged_from_the_one_slice_each_on_its_own_row() {
    let plan = plan(
        HEAD,
        vec![executed("alpha", LINUX, "L1"), executed("beta", LINUX, "L1")],
        Vec::new(),
        vec![full_row(LINUX, &[("alpha", "L1"), ("beta", "L1")])],
    );
    let both = |beta: &str| {
        let world = world();
        let mut scenario = Scenario::new(&plan);
        scenario.slice(&[("alpha", LINUX, "L1", "proven"), ("beta", LINUX, "L1", beta)]);
        scenario.status("alpha", "L1", LINUX, "success", None, 20);
        scenario.status("beta", "L1", LINUX, "success", None, 21);
        scenario.certify(&world, &[LINUX])
    };

    let report = both("proven");
    assert_eq!(kinds(&report), [(LINUX, OutcomeKind::Created)]);
    let certification = Certification::parse(&outcome(&report, LINUX).certification.as_ref().expect("certified").bytes).expect("valid");
    assert_eq!(certification.audits, (1, 1), "one area slice is required and valid");
    assert_eq!(certification.counts, [2, 0, 0, 0]);

    let report = both("missing");
    assert_eq!(kinds(&report), [(LINUX, OutcomeKind::Blocked)]);
    assert_eq!(outcome(&report, LINUX).blocked_cells, [("beta".to_owned(), "L1".to_owned())]);
    let certification = Certification::parse(&outcome(&report, LINUX).certification.as_ref().expect("built").bytes).expect("valid");
    assert_eq!(certification.audits, (1, 0));
}

#[test]
fn a_failed_linux_shared_archive_blocks_only_its_consumers() {
    let world = world();
    let mut wsl2 = executed("alpha", WSL2, "L1");
    wsl2["build"] = json!("k1");
    let plan = plan(
        HEAD,
        vec![executed("alpha", LINUX, "L1"), executed("beta", LINUX, "L1"), wsl2],
        vec![build("alpha", LINUX, "k1")],
        vec![full_row(LINUX, &[("alpha", "L1"), ("beta", "L1")]), full_row(WSL2, &[("alpha", "L1")])],
    );
    let mut scenario = Scenario::new(&plan);
    scenario.slice(&[("alpha", LINUX, "L1", "proven"), ("beta", LINUX, "L1", "proven"), ("alpha", WSL2, "L1", "missing")]);
    scenario.status("alpha", "L1", LINUX, "success", None, 20);
    scenario.status("beta", "L1", LINUX, "success", None, 21);
    scenario.build_status("alpha", "k1", "failure", None);

    let report = scenario.certify(&world, &[LINUX, WSL2]);
    assert_eq!(kinds(&report), [(LINUX, OutcomeKind::Created), (WSL2, OutcomeKind::Blocked)]);
    assert!(reasons(&report, WSL2).contains("build k1 on ubuntu-latest concluded failure"), "{}", reasons(&report, WSL2));
}

// --- executed cells ---------------------------------------------------------------------------

/// WSL2 `alpha` L1 consuming build `k1`, proven by its slice.
fn consumer_scenario() -> Scenario {
    let mut wsl2 = executed("alpha", WSL2, "L1");
    wsl2["build"] = json!("k1");
    let plan = plan(HEAD, vec![wsl2], vec![build("alpha", LINUX, "k1")], vec![full_row(WSL2, &[("alpha", "L1")])]);
    let mut scenario = Scenario::new(&plan);
    scenario.slice(&[("alpha", WSL2, "L1", "proven")]);
    scenario
}

#[test]
fn a_consumer_needs_a_bound_successful_build_status_with_its_digest() {
    let digest = "0f1e2d3c4b5a69788796a5b4c3d2e1f0";
    let mut proven = consumer_scenario();
    proven.status("alpha", "L1", WSL2, "success", Some(("k1", digest)), 20);
    proven.build_status("alpha", "k1", "success", Some(digest));
    assert_eq!(kinds(&proven.certify(&world(), &[WSL2])), [(WSL2, OutcomeKind::Created)]);

    let mut missing = consumer_scenario();
    missing.status("alpha", "L1", WSL2, "success", Some(("k1", digest)), 20);
    let report = missing.certify(&world(), &[WSL2]);
    assert!(reasons(&report, WSL2).contains("build-status-alpha-ubuntu-latest-k1: the run lists no such artifact"), "{}", reasons(&report, WSL2));

    let mut failed = consumer_scenario();
    failed.status("alpha", "L1", WSL2, "success", Some(("k1", digest)), 20);
    failed.build_status("alpha", "k1", "cancelled", None);
    let report = failed.certify(&world(), &[WSL2]);
    assert!(reasons(&report, WSL2).contains("concluded cancelled"), "{}", reasons(&report, WSL2));

    let mut other = consumer_scenario();
    other.status("alpha", "L1", WSL2, "success", Some(("k1", "ffff")), 20);
    other.build_status("alpha", "k1", "success", Some(digest));
    let report = other.certify(&world(), &[WSL2]);
    assert!(reasons(&report, WSL2).contains("it consumed build digest ffff"), "{}", reasons(&report, WSL2));
}

#[test]
fn a_missing_slice_blocks_the_cells_it_would_prove() {
    let mut scenario = Scenario::new(&two_environment_plan());
    scenario.status("alpha", "L1", WINDOWS, "success", None, 20);
    scenario.status("alpha", "L1", WSL2, "success", None, 21);
    let report = scenario.certify(&world(), &[WINDOWS, WSL2]);
    assert_eq!(kinds(&report), [(WINDOWS, OutcomeKind::Blocked), (WSL2, OutcomeKind::Blocked)]);
    assert!(reasons(&report, WINDOWS).contains("ci-results-alpha: the run lists no such artifact"), "{}", reasons(&report, WINDOWS));
}

#[test]
fn a_slice_bound_to_another_attempt_plan_or_head_proves_nothing() {
    let cases: [BindingEdit; 4] = [
        ("source_attempt", Box::new(|binding: &mut Value| binding["source_attempt"] = json!(2))),
        ("plan_sha256", Box::new(|binding: &mut Value| binding["plan_sha256"] = json!("0".repeat(64)))),
        ("admitted_head", Box::new(|binding: &mut Value| binding["admitted_head"] = json!(OTHER))),
        ("area", Box::new(|binding: &mut Value| binding["area"] = json!("beta"))),
    ];
    for (field, edit) in cases {
        let world = world();
        let mut scenario = Scenario::new(&two_environment_plan());
        scenario.slice_with(1, AUDIT_JOB, &[("alpha", WINDOWS, "L1", "proven"), ("alpha", WSL2, "L1", "proven")], &[], edit);
        scenario.status("alpha", "L1", WINDOWS, "success", None, 20);
        scenario.status("alpha", "L1", WSL2, "success", None, 21);
        let report = scenario.certify(&world, &[WINDOWS, WSL2]);
        assert_eq!(kinds(&report), [(WINDOWS, OutcomeKind::Blocked), (WSL2, OutcomeKind::Blocked)], "{field}");
        assert!(reasons(&report, WINDOWS).contains(&format!("/{field} is")), "{field}: {}", reasons(&report, WINDOWS));
        assert!(world.store.keys().is_empty(), "{field}: nothing was written");
    }

    // A slice with a global finding vouches for none of its cells.
    let mut scenario = Scenario::new(&two_environment_plan());
    scenario.slice_with(1, AUDIT_JOB, &[("alpha", WINDOWS, "L1", "proven")], &["baseline-unreadable"], |_| {});
    scenario.status("alpha", "L1", WINDOWS, "success", None, 20);
    let report = scenario.certify(&world(), &[WINDOWS]);
    assert!(reasons(&report, WINDOWS).contains("global findings are baseline-unreadable"), "{}", reasons(&report, WINDOWS));
}

#[test]
fn a_retained_slice_counts_on_a_rerun_and_a_rerun_audit_never_falls_back() {
    let rows = [("alpha", WINDOWS, "L1", "proven")];
    let plan = plan(HEAD, vec![executed("alpha", WINDOWS, "L1")], Vec::new(), vec![full_row(WINDOWS, &[("alpha", "L1")])]);

    // Attempt 2 retained the audit and the producer from attempt 1.
    let mut retained = Scenario::new(&plan);
    retained.slice(&rows);
    retained.status("alpha", "L1", WINDOWS, "success", None, 20);
    retained.rerun();
    retained.job(2, AUDIT_JOB, "area-ci (alpha) / Check required results", 1);
    retained.job(2, 20, "producer alpha L1 windows-latest", 1);
    assert_eq!(kinds(&retained.certify(&world(), &[WINDOWS])), [(WINDOWS, OutcomeKind::Created)]);

    // The audit ran again in attempt 2 (a new job) and uploaded nothing: the
    // attempt-1 slice is stale and never stands in for it.
    let mut rerun = Scenario::new(&plan);
    rerun.slice(&rows);
    rerun.status("alpha", "L1", WINDOWS, "success", None, 20);
    rerun.rerun();
    rerun.job(2, 11, "area-ci (alpha) / Check required results", 2);
    rerun.job(2, 20, "producer alpha L1 windows-latest", 1);
    let report = rerun.certify(&world(), &[WINDOWS]);
    assert_eq!(kinds(&report), [(WINDOWS, OutcomeKind::Blocked)]);
    assert!(reasons(&report, WINDOWS).contains("lists no producer job 10"), "{}", reasons(&report, WINDOWS));
    assert!(reasons(&report, WINDOWS).contains("ci-results-alpha-2 is not listed"), "{}", reasons(&report, WINDOWS));

    // A retained slice whose binding claims the later attempt is refused.
    let mut forged = Scenario::new(&plan);
    forged.slice_with(1, AUDIT_JOB, &rows, &[], |binding| binding["source_attempt"] = json!(2));
    forged.status("alpha", "L1", WINDOWS, "success", None, 20);
    forged.rerun();
    forged.job(2, AUDIT_JOB, "area-ci (alpha) / Check required results", 1);
    forged.job(2, 20, "producer alpha L1 windows-latest", 1);
    assert_eq!(kinds(&forged.certify(&world(), &[WINDOWS])), [(WINDOWS, OutcomeKind::Blocked)]);
}

#[test]
fn a_narrowed_proof_never_satisfies_a_whole_cell() {
    for (gate, kind) in [("L1", None), ("L1", Some("test-code")), ("L2", Some("test-code")), ("browser", Some("test-code"))] {
        let mut narrowed = executed("alpha", LINUX, gate);
        narrowed["test_filter"] = json!("test(docs)");
        if let Some(kind) = kind {
            narrowed["filter_kind"] = json!(kind);
        }
        let plan = plan(HEAD, vec![narrowed], Vec::new(), vec![full_row(LINUX, &[("alpha", gate)])]);
        for disposition in ["proven-narrowed", "proven"] {
            let mut scenario = Scenario::new(&plan);
            scenario.slice(&[("alpha", LINUX, gate, disposition)]);
            scenario.status("alpha", gate, LINUX, "success", None, 20);
            let report = scenario.certify(&world(), &[LINUX]);
            let why = reasons(&report, LINUX);
            assert_eq!(kinds(&report), [(LINUX, OutcomeKind::Blocked)], "{gate} {kind:?} {disposition}");
            assert!(why.contains("cannot satisfy a whole-cell requirement"), "{gate} {kind:?} {disposition}: {why}");
        }
    }
}

#[test]
fn a_reusable_executed_cell_also_needs_a_durable_qualified_pass() {
    let plan = plan(
        HEAD,
        vec![cell("alpha", LINUX, "L1", "pending", "execute", true)],
        Vec::new(),
        vec![full_row(LINUX, &[("alpha", "L1")])],
    );
    let run = |publish_results: &[(&str, &str)]| {
        let world = world();
        if !publish_results.is_empty() {
            publish(&world.store, &Scope::Main, LINUX, "alpha", "L1", publish_results);
        }
        let mut scenario = Scenario::new(&plan);
        scenario.slice(&[("alpha", LINUX, "L1", "proven")]);
        scenario.status("alpha", "L1", LINUX, "success", None, 20);
        let report = scenario.certify(&world, &[LINUX]);
        (reasons(&report, LINUX), kinds(&report)[0].1)
    };
    assert_eq!(run(&[("pass", "run-1")]).1, OutcomeKind::Created);
    let (why, kind) = run(&[]);
    assert_eq!(kind, OutcomeKind::Blocked, "a clean slice does not supply an absent durable observation");
    assert!(why.contains("has no durable qualified pass"), "{why}");
    let (why, kind) = run(&[("pass", "run-1"), ("fail", "run-2")]);
    assert_eq!(kind, OutcomeKind::Blocked, "an unresolved conflict blocks: {why}");
}

// --- reused, gaps, and zero work ---------------------------------------------------------------

#[test]
fn a_reused_cell_counts_only_with_durable_main_evidence() {
    let plan = plan(
        HEAD,
        vec![cell("alpha", LINUX, "L1", "reused", "reuse", true)],
        Vec::new(),
        vec![full_row(LINUX, &[("alpha", "L1")])],
    );
    // Fully covered, nothing executed: no slice is required.
    let world_main = world();
    publish(&world_main.store, &Scope::Main, LINUX, "alpha", "L1", &[("pass", "run-1")]);
    let report = Scenario::new(&plan).certify(&world_main, &[LINUX]);
    assert_eq!(kinds(&report), [(LINUX, OutcomeKind::Created)]);
    let certification = Certification::parse(&outcome(&report, LINUX).certification.as_ref().expect("certified").bytes).expect("valid");
    assert_eq!((certification.audits, certification.counts), ((0, 0), [0, 1, 0, 0]));

    // A pass that has not reached main (an open pull request's submission)
    // is not durable evidence here.
    let pending = world();
    publish(&pending.store, &Scope::PullRequest(5), LINUX, "alpha", "L1", &[("pass", "run-1")]);
    let report = Scenario::new(&plan).certify(&pending, &[LINUX]);
    assert_eq!(kinds(&report), [(LINUX, OutcomeKind::Blocked)]);
    assert!(reasons(&report, LINUX).contains("has no durable qualified pass on main"), "{}", reasons(&report, LINUX));
}

#[test]
fn a_plan_requiring_nothing_certifies_with_no_audits() {
    let world = world();
    let report = Scenario::new(&plan(HEAD, Vec::new(), Vec::new(), vec![full_row(LINUX, &[])])).certify(&world, &[LINUX]);
    assert_eq!(kinds(&report), [(LINUX, OutcomeKind::Created)]);
    assert_eq!(anchored(&world, LINUX).as_deref(), Some(HEAD));
}

#[test]
fn an_accepted_gap_advances_and_covers_nothing() {
    let plan = plan(
        HEAD,
        vec![executed("alpha", LINUX, "L1"), cell("alpha", LINUX, "L2", "accepted-gap", "omit", false)],
        Vec::new(),
        vec![full_row(LINUX, &[("alpha", "L1"), ("alpha", "L2")])],
    );
    let run = |gap: &str| {
        let mut scenario = Scenario::new(&plan);
        scenario.slice(&[("alpha", LINUX, "L1", "proven"), ("alpha", LINUX, "L2", gap)]);
        scenario.status("alpha", "L1", LINUX, "success", None, 20);
        scenario.certify(&world(), &[LINUX])
    };
    let report = run("accepted-gap");
    assert_eq!(kinds(&report), [(LINUX, OutcomeKind::Created)]);
    assert_eq!(outcome(&report, LINUX).covered_cells, [("alpha".to_owned(), "L1".to_owned())]);
    assert_eq!(kinds(&run("unproved")), [(LINUX, OutcomeKind::Blocked)], "an expired gap is unproved in the slice");
}

#[test]
fn a_known_failure_or_an_unclassified_requirement_blocks() {
    let plan = plan(
        HEAD,
        vec![cell("alpha", LINUX, "L1", "known-failure", "omit", true)],
        Vec::new(),
        vec![full_row(LINUX, &[("alpha", "L1"), ("beta", "L1")])],
    );
    let report = Scenario::new(&plan).certify(&world(), &[LINUX]);
    let why = reasons(&report, LINUX);
    assert!(why.contains("alpha/L1: is a known failure"), "{why}");
    assert!(why.contains("beta/L1: is required but neither planned nor inherited"), "{why}");
}

#[test]
fn an_environment_without_exactly_one_anchor_row_has_no_authority() {
    let plan = plan(HEAD, Vec::new(), Vec::new(), vec![full_row(LINUX, &[]), full_row(LINUX, &[])]);
    let report = Scenario::new(&plan).certify(&world(), &[LINUX, WINDOWS]);
    assert_eq!(kinds(&report), [(LINUX, OutcomeKind::Blocked), (WINDOWS, OutcomeKind::Blocked)]);
    assert!(reasons(&report, LINUX).contains("carries 2 coverage anchor rows"), "{}", reasons(&report, LINUX));
    assert!(reasons(&report, WINDOWS).contains("carries 0 coverage anchor rows"), "{}", reasons(&report, WINDOWS));
}

/// Every cell passed, but the plan held only what main owed: an anchor over it
/// would claim packages no list named.
#[test]
fn a_plan_of_open_work_never_certifies_an_environment() {
    let world = world();
    let mut input = two_environment_plan();
    input["coverage_anchors"][0]["mode"] = json!("incremental");
    input["coverage_anchors"][0]["anchor"] = json!(PREV);
    input["coverage_anchors"][0]["reason"] = json!("open-work");
    let mut scenario = Scenario::new(&input);
    scenario.slice(&[("alpha", WINDOWS, "L1", "proven"), ("alpha", WSL2, "L1", "proven")]);
    scenario.status("alpha", "L1", WINDOWS, "success", None, 20);
    scenario.status("alpha", "L1", WSL2, "success", None, 21);
    let report = scenario.certify(&world, &[WINDOWS, WSL2]);
    assert_eq!(kinds(&report), [(WINDOWS, OutcomeKind::Blocked), (WSL2, OutcomeKind::Created)]);
    assert!(reasons(&report, WINDOWS).contains("only what main still owed"), "{}", reasons(&report, WINDOWS));
    assert_eq!(anchored(&world, WINDOWS), None);
}

// --- inherited cells ---------------------------------------------------------------------------

/// The anchor of `environment` certified at [`PREV`] by run 700, covering
/// `alpha` L1, and the planner input entry read back from it at [`HEAD`].
fn anchor_at_prev(world: &World, environment: &str) -> Value {
    let prev = plan(PREV, vec![executed("alpha", environment, "L1")], Vec::new(), vec![full_row(environment, &[("alpha", "L1")])]);
    let bytes = serde_json::to_vec(&prev).expect("plan");
    let value = load_strict(&bytes, usize::MAX).expect("plan");
    let run = evidence_client::anchors::RunFacts { run_id: 700, attempt: 1, head: PREV.to_owned(), tree: tree_of(PREV) };
    let policy = EnvironmentPolicy::new(environment, &["push"]);
    let document = evidence_client::anchors::certification_document_for(&value, environment, &run, "push", std::slice::from_ref(&policy), (1, 1), true)
        .expect("certifiable");
    let request = evidence_client::anchors::AnchorAdvance { environment: policy.clone(), certification: canonical(&document).into_bytes(), plan: bytes };
    ready(world.client.advance_anchor(&request)).expect("advances");
    let resolutions = ready(world.client.resolve_anchors(&ObjectId(HEAD.to_owned()), &[policy])).expect("resolves");
    let AnchorResolution::Anchored(_) = &resolutions[0] else { panic!("anchored: {resolutions:?}") };
    serde_json::from_str(&canonical(&resolutions[0].anchor_input())).expect("JSON")
}

/// An incremental row from `input` (an anchor input entry) inheriting
/// `alpha` L1, with its probe.
fn inheriting_row(input: &Value, environment: &str) -> Value {
    json!({
        "environment": environment, "mode": "incremental", "anchor": PREV, "reason": "certified-ancestor",
        "source": input["source"], "policy_delta": [], "inherited_cells": [{"package": "alpha", "gate": "L1"}],
        "reopened_cells": [], "required_cells": [{"package": "alpha", "gate": "L1", "contract": contract("alpha", "L1")}],
        "inherited_probe": {"packages": [], "cells": [cell("alpha", environment, "L1", "pending", "execute", true)], "builds": []},
    })
}

fn inherit(world: &World, row: Value) -> AttemptReport {
    Scenario::new(&plan(HEAD, Vec::new(), Vec::new(), vec![row])).certify(world, &[LINUX])
}

#[test]
fn an_anchor_input_names_the_certification_and_plan_it_was_read_from() {
    let world = world();
    let input = anchor_at_prev(&world, LINUX);
    let envelope = AnchorEnvelope::load(&world.store.bytes(&anchor_key(LINUX)).expect("anchor")).expect("valid");
    assert_eq!(input["source"]["certification_sha256"], json!(envelope.certification_sha256));
    assert_eq!(input["source"]["plan_sha256"], json!(envelope.plan_sha256));
    assert_eq!(input["source"]["kind"], json!("nightly-certified"));
}

#[test]
fn an_inherited_cell_counts_while_its_source_is_unmoved_and_unsuperseded() {
    let world = world();
    let input = anchor_at_prev(&world, LINUX);
    let report = inherit(&world, inheriting_row(&input, LINUX));
    assert_eq!(kinds(&report), [(LINUX, OutcomeKind::Advanced)], "{}", reasons(&report, LINUX));
    let certification = Certification::parse(&outcome(&report, LINUX).certification.as_ref().expect("certified").bytes).expect("valid");
    assert_eq!(certification.counts, [0, 0, 0, 1]);
    let used = canonical(&Json::Array(certification.anchors_used.clone()));
    for absent in ["inherited_probe", "certification_sha256", "plan_sha256", "required_cells"] {
        assert!(!used.contains(absent), "anchors_used is projected to version 1: {used}");
    }
}

#[test]
fn a_moved_missing_or_unrecorded_inherited_source_blocks_the_environment() {
    let moved = |edit: &dyn Fn(&mut Value)| {
        let world = world();
        let input = anchor_at_prev(&world, LINUX);
        let mut row = inheriting_row(&input, LINUX);
        edit(&mut row);
        let report = inherit(&world, row);
        assert_eq!(kinds(&report), [(LINUX, OutcomeKind::Blocked)]);
        assert_eq!(anchored(&world, LINUX).as_deref(), Some(PREV), "nothing moved");
        reasons(&report, LINUX)
    };
    assert!(moved(&|row| row["source"]["certification_sha256"] = json!("0".repeat(64))).contains("has moved"));
    assert!(moved(&|row| row["source"]["plan_sha256"] = json!("0".repeat(64))).contains("has moved"));
    assert!(moved(&|row| row["source"]["run_id"] = json!(701)).contains("has moved"));
    // Absent (a historical plan) and null both leave the source unknown.
    let absent = moved(&|row| {
        row["source"].as_object_mut().expect("source").remove("certification_sha256");
    });
    assert!(absent.contains("does not record which certification"), "{absent}");
    assert!(moved(&|row| row["source"]["plan_sha256"] = Value::Null).contains("does not record which certification"));
    let wrong = moved(&|row| row["source"]["plan_sha256"] = json!(7));
    assert!(wrong.contains("/source/plan_sha256 must be null or 64 lowercase hex digits"), "{wrong}");

    // No anchor at all.
    let world_without = world();
    let input = anchor_at_prev(&world(), LINUX);
    let report = inherit(&world_without, inheriting_row(&input, LINUX));
    assert!(reasons(&report, LINUX).contains("is missing or no longer verifies"), "{}", reasons(&report, LINUX));
}

#[test]
fn the_inherited_probe_must_be_present_and_name_exactly_the_inherited_cells() {
    let probe = |edit: &dyn Fn(&mut Value)| {
        let world = world();
        let input = anchor_at_prev(&world, LINUX);
        let mut row = inheriting_row(&input, LINUX);
        edit(&mut row);
        let report = inherit(&world, row);
        assert_eq!(kinds(&report), [(LINUX, OutcomeKind::Blocked)]);
        reasons(&report, LINUX)
    };
    let absent = probe(&|row| {
        row.as_object_mut().expect("row").remove("inherited_probe");
    });
    assert!(absent.contains("has no inherited_probe"), "{absent}");
    assert!(probe(&|row| row["inherited_probe"] = Value::Null).contains("/inherited_probe is null"));
    assert!(probe(&|row| row["inherited_probe"] = json!([])).contains("/inherited_probe must be an object"));
    let empty = probe(&|row| row["inherited_probe"]["cells"] = json!([]));
    assert!(empty.contains("are not exactly the inherited cells"), "{empty}");
    let extra = probe(&|row| {
        row["inherited_probe"]["cells"].as_array_mut().expect("cells").push(cell("beta", LINUX, "L1", "pending", "execute", true));
    });
    assert!(extra.contains("are not exactly the inherited cells"), "{extra}");
}

#[test]
fn a_durable_failure_since_the_anchor_supersedes_an_inherited_cell() {
    let world = world();
    let input = anchor_at_prev(&world, LINUX);
    publish(&world.store, &Scope::Main, LINUX, "alpha", "L1", &[("fail", "run-9")]);
    let report = inherit(&world, inheriting_row(&input, LINUX));
    assert_eq!(kinds(&report), [(LINUX, OutcomeKind::Blocked)]);
    assert!(reasons(&report, LINUX).contains("current evidence supersedes"), "{}", reasons(&report, LINUX));
}

// --- global validity --------------------------------------------------------------------------

fn refusal(scenario: &Scenario, world: &World) -> String {
    match scenario.validate(world) {
        Err(AttemptRefusal::Refused(reason)) => reason,
        Err(other) => panic!("expected a refusal, got {other:?}"),
        Ok(_) => panic!("expected a refusal"),
    }
}

#[test]
fn a_canceled_or_unadmitted_attempt_is_refused_before_anything_is_read_or_written() {
    let world = world();
    let mut canceled = Scenario::new(&two_environment_plan());
    canceled.conclusion = "cancelled";
    canceled.slice(&[("alpha", WINDOWS, "L1", "proven")]);
    canceled.status("alpha", "L1", WINDOWS, "success", None, 20);
    let reason = refusal(&canceled, &world);
    assert!(reason.contains("canceled attempt never advances"), "{reason}");
    let report = AttemptReport::refused(RUN, 1, &AttemptRefusal::Refused(reason));
    let document = canonical(&report.to_json());
    assert!(document.contains(r#""scoped_request":false"#) && document.contains(r#""environments":[]"#), "{document}");

    // A full dispatch or pull request uploads no admission.
    let mut unadmitted = Scenario::new(&two_environment_plan());
    unadmitted.artifacts.retain(|(name, _)| name != "ci-admission-1");
    assert!(refusal(&unadmitted, &world).contains("ci-admission"), "{}", refusal(&unadmitted, &world));

    // The plan tests another head than the admission admitted.
    let mut stale = Scenario::new(&plan(PREV, Vec::new(), Vec::new(), vec![full_row(LINUX, &[])]));
    stale.conclusion = "success";
    assert!(!refusal(&stale, &world).is_empty());
    assert!(world.store.keys().is_empty(), "no refused attempt wrote anything");
}

// --- loaders ---------------------------------------------------------------------------------

fn proof_error(text: &str) -> String {
    SliceProof::parse(text.as_bytes(), "coverage-proof.json").expect_err("refused")
}

#[test]
fn the_slice_proof_loader_is_strict() {
    let valid = r#"{"kind":"ci_slice_proof","schema_version":1,"cells":[{"package":"a","environment":"ubuntu-latest","gate":"L1","disposition":"proven","findings":[]}],"global_findings":[]}"#;
    assert_eq!(SliceProof::parse(valid.as_bytes(), "p").expect("loads").cells.len(), 1);

    let version = proof_error(r#"{"kind":"ci_slice_proof","schema_version":2,"cells":7}"#);
    assert!(version.starts_with("coverage-proof.json: /schema_version: ") && !version.contains("/cells"), "{version}");
    assert!(proof_error(&valid.replace(r#""global_findings":[]"#, r#""global_findings":[],"global_findings":[]"#)).contains("duplicate"));
    assert!(proof_error(&format!("{valid} {{}}")).contains("coverage-proof.json: "));
    for (shape, value) in [("null", "null"), ("wrong type", "{}"), ("one bad element", r#"[{"package":"a"}]"#)] {
        let error = proof_error(&valid.replace(r#""cells":[{"package":"a","environment":"ubuntu-latest","gate":"L1","disposition":"proven","findings":[]}]"#, &format!(r#""cells":{value}"#)));
        assert!(error.contains("/cells"), "{shape}: {error}");
    }
    let absent = proof_error(&valid.replace(r#","global_findings":[]"#, ""));
    assert!(absent.contains("/global_findings") && absent.contains("is required"), "{absent}");
    assert!(proof_error(&valid.replace(r#""disposition":"proven""#, r#""disposition":"green""#)).contains("/cells/0/disposition"));
    let repeated = valid.replace(r#""cells":[{"#, r#""cells":[{"package":"a","environment":"ubuntu-latest","gate":"L1","disposition":"failed","findings":[]},{"#);
    assert!(proof_error(&repeated).contains("/cells/1"), "{}", proof_error(&repeated));
}

fn build_error(text: &str) -> String {
    BuildStatus::parse(text.as_bytes(), "build-status.json").expect_err("refused")
}

#[test]
fn the_build_status_loader_is_strict() {
    let valid = r#"{"schema_version":1,"package":"a","key":"k","producer":"ubuntu-latest","artifact":"build-a","result":"success","stage":"produce","digest":"d"}"#;
    assert_eq!(BuildStatus::parse(valid.as_bytes(), "s").expect("loads").digest.as_deref(), Some("d"));
    assert_eq!(BuildStatus::parse(valid.replace(r#""d""#, "null").as_bytes(), "s").expect("null digest").digest, None);
    assert_eq!(BuildStatus::parse(valid.replace(r#","digest":"d""#, "").as_bytes(), "s").expect("absent digest").digest, None);

    let version = build_error(r#"{"schema_version":2,"result":7}"#);
    assert!(version.contains("/schema_version") && !version.contains("/result"), "{version}");
    assert!(build_error(&valid.replace(r#""key":"k""#, r#""key":"k","key":"k""#)).contains("duplicate"));
    assert!(build_error(&format!("{valid}x")).starts_with("build-status.json: "));
    for (shape, replacement) in [("absent", ""), ("null", r#""result":null,"#), ("wrong type", r#""result":1,"#), ("unknown", r#""result":"green","#)] {
        let error = build_error(&valid.replace(r#""result":"success","#, replacement));
        assert!(error.contains("/result"), "{shape}: {error}");
    }
    assert!(build_error(&valid.replace(r#""d""#, "5")).contains("/digest"));
}
