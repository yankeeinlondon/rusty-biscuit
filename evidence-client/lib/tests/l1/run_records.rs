//! The attempt-bound CI records (`evidence_client::run_records`): admission
//! and binding loaders, exact-attempt job facts, admission verification
//! against GitHub and `main`, and the current-versus-retained artifact
//! selection. GitHub is a [`StubForge`]; ancestry is a synthetic
//! [`Commits`] graph.

use std::collections::BTreeMap;

use evidence_client::RepositoryContext;
use evidence_client::contracts::Document;
use evidence_client::hosted::{ArtifactFacts, IngestFailure, RunFacts, WORKFLOW_PATH, list_artifacts};
use evidence_client::run_records::{
    Admission, ArtifactBinding, BindingExpectation, JobFacts, Producer, ScopedMode, Selection, VerifiedAdmission,
    bound_members, list_attempt_jobs, read_admission, select_artifact, verify_admission,
};
use serde_json::{Value, json};

use crate::common::stub_forge::{StubForge, job, lossless};
use crate::common::{Commits, ready};

const RUN: u64 = 900;
const ROOT: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const TRIGGER: &str = "1111111111111111111111111111111111111111";
const ADMITTED: &str = "2222222222222222222222222222222222222222";
const TIP: &str = "4444444444444444444444444444444444444444";
/// Descends from [`ROOT`] but not from [`TRIGGER`].
const SIDE: &str = "5555555555555555555555555555555555555555";
/// Descends from [`ADMITTED`] but is not `main`'s history.
const OFF_MAIN: &str = "6666666666666666666666666666666666666666";
const TREE: &str = "cccccccccccccccccccccccccccccccccccccccc";
const PLAN: &[u8] = br#"{"schema_version":11,"head":"2222222222222222222222222222222222222222"}"#;
const RESULTS: &[u8] = br#"{"schema_version":5}"#;

type Edit = Box<dyn Fn(&mut Value)>;

fn admission_fixture() -> Vec<u8> {
    std::fs::read(biscuit_test_harness::manifest_dir!().join("../../scripts/ci/fixtures/run-records/admission-v1.json"))
        .expect("admission fixture")
}

fn binding_fixture() -> Vec<u8> {
    std::fs::read(biscuit_test_harness::manifest_dir!().join("../tests/fixtures/run-records/binding-v1.json"))
        .expect("binding fixture")
}

fn jobs_fixture() -> Value {
    let path = biscuit_test_harness::manifest_dir!().join("../tests/fixtures/run-records/attempt-jobs-page.json");
    serde_json::from_slice(&std::fs::read(path).expect("jobs fixture")).expect("JSON")
}

fn graph() -> Commits {
    let commit = |parents: &[&str]| (TREE.to_owned(), parents.iter().map(|parent| (*parent).to_owned()).collect());
    Commits(BTreeMap::from([
        (ROOT.to_owned(), commit(&[])),
        (TRIGGER.to_owned(), commit(&[ROOT])),
        (ADMITTED.to_owned(), commit(&[TRIGGER])),
        (TIP.to_owned(), commit(&[ADMITTED])),
        (SIDE.to_owned(), commit(&[ROOT])),
        (OFF_MAIN.to_owned(), commit(&[ADMITTED])),
    ]))
}

/// GitHub's facts of `attempt` of the fixture's push request.
fn run_value(attempt: u64) -> Value {
    let id = RepositoryContext::rusty_biscuit().repository_id;
    json!({
        "id": RUN, "run_attempt": attempt, "path": WORKFLOW_PATH, "event": "push", "status": "in_progress",
        "head_sha": TRIGGER, "head_branch": "main",
        "repository": {"id": id, "full_name": "yankeeinlondon/rusty-biscuit"},
        "head_repository": {"id": id}, "pull_requests": [],
    })
}

fn run_facts(value: &Value) -> RunFacts {
    RunFacts::parse(&lossless(value), "run").expect("run facts")
}

fn forge(admission: &[u8]) -> StubForge {
    let mut forge = StubForge::new(run_value(1)).jobs(1, vec![job(7000, "Admit CI request", 1)]).tip(TIP);
    for commit in [TRIGGER, ADMITTED, TIP, SIDE, OFF_MAIN] {
        forge = forge.tree(commit, TREE);
    }
    forge.artifact("ci-admission-1", &[("admission.json", admission)])
}

fn admission() -> Admission {
    Admission::parse(&admission_fixture(), "admission.json").expect("the fixture loads")
}

fn edited(edit: impl FnOnce(&mut Value)) -> Vec<u8> {
    let mut document: Value = serde_json::from_slice(&admission_fixture()).expect("JSON");
    edit(&mut document);
    serde_json::to_vec(&document).expect("bytes")
}

fn admission_error(bytes: &[u8]) -> String {
    Admission::parse(bytes, "ci-admission-1/admission.json").expect_err("refused")
}

fn verify(admission: &Admission, run: &Value, plan_head: Option<&str>) -> Result<VerifiedAdmission, IngestFailure> {
    let forge = forge(&admission_fixture());
    ready(verify_admission(&forge, &graph(), &RepositoryContext::rusty_biscuit(), admission, &run_facts(run), plan_head))
}

fn refusal(result: Result<VerifiedAdmission, IngestFailure>) -> String {
    match result {
        Err(IngestFailure::Refused(reason)) => reason,
        other => panic!("expected a refusal, got {other:?}"),
    }
}

// --- admission loader --------------------------------------------------------

#[test]
fn the_python_writers_admission_loads_and_rewrites_to_the_same_bytes() {
    let bytes = admission_fixture();
    let admission = Admission::parse(&bytes, "admission.json").expect("loads");
    assert_eq!(admission.mode, ScopedMode::Push);
    assert_eq!(admission.event(), "push");
    assert_eq!((admission.run_id, admission.attempt), (RUN, 1));
    assert_eq!((admission.triggering_head.as_str(), admission.admitted_head.as_str()), (TRIGGER, ADMITTED));
    let text = String::from_utf8(bytes).expect("UTF-8");
    assert_eq!(admission.to_canonical().expect("writes"), text.trim_end());
}

#[test]
fn every_admission_field_refuses_absent_null_wrong_type_and_empty_at_its_pointer() {
    for name in [
        "repository", "repository_id", "workflow_path", "run_id", "attempt", "event", "mode", "triggering_head",
        "admitted_head", "admitted_at",
    ] {
        for (shape, value) in [("absent", None), ("null", Some(Value::Null)), ("wrong type", Some(json!([]))), ("empty", Some(json!("")))] {
            let bytes = edited(|document| match &value {
                None => {
                    document.as_object_mut().expect("object").remove(name);
                }
                Some(value) => document[name] = value.clone(),
            });
            let error = admission_error(&bytes);
            assert!(error.starts_with("ci-admission-1/admission.json: "), "{error}");
            assert!(error.contains(&format!("/{name}")), "{name} {shape}: {error}");
        }
    }
}

#[test]
fn each_admission_validator_refuses_one_bad_value() {
    for (name, value) in [
        ("repository", json!("rusty-biscuit")),
        ("repository", json!("owner/na me")),
        ("repository_id", json!(0)),
        ("workflow_path", json!("workflows/other.yml")),
        ("run_id", json!(true)),
        ("attempt", json!(1.5)),
        ("event", json!("pull_request")),
        ("mode", json!("full")),
        ("triggering_head", json!("A".repeat(40))),
        ("admitted_head", json!("2".repeat(39))),
        ("admitted_at", json!("2026-11-20T10:00:00+00:00")),
        ("admitted_at", json!("2026-13-01T10:00:00Z")),
    ] {
        let error = admission_error(&edited(|document| document[name] = value.clone()));
        assert!(error.contains(&format!("/{name}")), "{name}={value}: {error}");
    }
    let fraction = edited(|document| document["admitted_at"] = json!("2026-11-20T10:00:00.25Z"));
    Admission::parse(&fraction, "admission.json").expect("fractional seconds are UTC RFC 3339");
}

#[test]
fn event_and_mode_must_pair_and_recheck_is_a_dispatch() {
    for (event, mode) in [("push", "recheck"), ("workflow_dispatch", "push")] {
        let error = admission_error(&edited(|document| {
            document["event"] = json!(event);
            document["mode"] = json!(mode);
        }));
        assert!(error.contains("/mode"), "{error}");
    }
    let recheck = edited(|document| {
        document["event"] = json!("workflow_dispatch");
        document["mode"] = json!("recheck");
    });
    assert_eq!(Admission::parse(&recheck, "admission.json").expect("loads").event(), "workflow_dispatch");
}

#[test]
fn a_wrong_admission_version_or_kind_is_reported_before_any_field() {
    let error = admission_error(&edited(|document| {
        document["schema_version"] = json!(2);
        document["run_id"] = Value::Null;
    }));
    assert!(error.contains("/schema_version") && error.contains("incompatible"), "{error}");
    assert!(!error.contains("/run_id"), "{error}");
    let error = admission_error(&edited(|document| {
        document["kind"] = json!("ci_artifact_binding");
        document["run_id"] = Value::Null;
    }));
    assert!(error.contains("/kind") && !error.contains("/run_id"), "{error}");
}

#[test]
fn admission_unknown_fields_duplicate_keys_and_trailing_content_are_refused() {
    let error = admission_error(&edited(|document| document["extra"] = json!(1)));
    assert!(error.contains("/extra"), "{error}");
    let text = String::from_utf8(admission_fixture()).expect("UTF-8");
    for bad in [text.replace(r#""attempt":1"#, r#""attempt":1,"attempt":1"#), format!("{text}{{}}")] {
        let error = admission_error(bad.as_bytes());
        assert!(error.starts_with("ci-admission-1/admission.json: "), "{error}");
    }
}

// --- binding loader ----------------------------------------------------------

fn binding() -> ArtifactBinding {
    ArtifactBinding {
        run_id: RUN,
        source_attempt: 1,
        admitted_head: ADMITTED.to_owned(),
        plan_sha256: biscuit_hash::sha256_hash_bytes(PLAN),
        artifact: "ci-results-alpha".to_owned(),
        area: Some("alpha".to_owned()),
        producer_job_id: Some(7001),
        members: BTreeMap::from([("ci-results.json".to_owned(), biscuit_hash::sha256_hash_bytes(RESULTS))]),
    }
}

fn edited_binding(edit: impl FnOnce(&mut Value)) -> Vec<u8> {
    let mut document: Value = serde_json::from_slice(&binding_fixture()).expect("JSON");
    edit(&mut document);
    serde_json::to_vec(&document).expect("bytes")
}

fn binding_error(bytes: &[u8]) -> String {
    ArtifactBinding::parse(bytes, "ci-results-alpha-1/binding.json").expect_err("refused")
}

#[test]
fn the_binding_fixture_is_the_writers_output_and_loads() {
    let text = String::from_utf8(binding_fixture()).expect("UTF-8");
    assert_eq!(binding().to_canonical().expect("writes"), text.trim_end());
    assert_eq!(ArtifactBinding::parse(text.as_bytes(), "binding.json").expect("loads"), binding());
}

#[test]
fn every_required_binding_field_refuses_absent_null_wrong_type_and_empty() {
    for name in ["run_id", "source_attempt", "admitted_head", "plan_sha256", "artifact", "members"] {
        for value in [None, Some(Value::Null), Some(json!([])), Some(json!(""))] {
            let error = binding_error(&edited_binding(|document| match &value {
                None => {
                    document.as_object_mut().expect("object").remove(name);
                }
                Some(value) => document[name] = value.clone(),
            }));
            assert!(error.contains(&format!("/{name}")), "{name}={value:?}: {error}");
        }
    }
}

#[test]
fn nullable_binding_fields_tell_absent_from_null() {
    for name in ["area", "producer_job_id"] {
        let error = binding_error(&edited_binding(|document| {
            document.as_object_mut().expect("object").remove(name);
        }));
        assert!(error.contains(&format!("/{name}")) && error.contains("missing-field"), "{error}");
        let explicit = edited_binding(|document| document[name] = Value::Null);
        ArtifactBinding::parse(&explicit, "binding.json").expect("an explicit null is a value");
    }
    for (name, value) in [("area", json!("")), ("area", json!(3)), ("producer_job_id", json!(0)), ("producer_job_id", json!("7001"))] {
        let error = binding_error(&edited_binding(|document| document[name] = value.clone()));
        assert!(error.contains(&format!("/{name}")), "{name}={value}: {error}");
    }
    let null = ArtifactBinding::parse(&edited_binding(|document| document["area"] = Value::Null), "binding.json").expect("loads");
    assert_eq!(null.area, None);
}

#[test]
fn binding_members_refuse_empty_one_bad_and_all_bad_entries() {
    let good = biscuit_hash::sha256_hash_bytes(RESULTS);
    let empty = binding_error(&edited_binding(|document| document["members"] = json!({})));
    assert!(empty.contains("/members"), "{empty}");
    let one = binding_error(&edited_binding(|document| document["members"] = json!({"a.json": good, "b.json": "nope"})));
    assert!(one.contains("/members/b.json") && !one.contains("/members/a.json"), "{one}");
    let all = binding_error(&edited_binding(|document| document["members"] = json!({"a.json": 1, "b.json": "nope"})));
    assert!(all.contains("/members/a.json") && all.contains("/members/b.json"), "{all}");
    let itself = binding_error(&edited_binding(|document| document["members"] = json!({"binding.json": good})));
    assert!(itself.contains("/members/binding.json"), "{itself}");
}

#[test]
fn a_wrong_binding_version_duplicate_key_or_trailing_content_is_refused() {
    let error = binding_error(&edited_binding(|document| {
        document["schema_version"] = json!(2);
        document["run_id"] = Value::Null;
    }));
    assert!(error.contains("/schema_version") && !error.contains("/run_id"), "{error}");
    let text = String::from_utf8(binding_fixture()).expect("UTF-8");
    for bad in [text.replace(r#""run_id":900"#, r#""run_id":900,"run_id":900"#), format!("{text}[]")] {
        assert!(binding_error(bad.as_bytes()).starts_with("ci-results-alpha-1/binding.json: "));
    }
}

fn expectation(plan_sha256: &str) -> BindingExpectation<'_> {
    BindingExpectation { run_id: RUN, source_attempt: 1, admitted_head: ADMITTED, plan_sha256, artifact: "ci-results-alpha" }
}

fn archive(extra: &[(&str, &[u8])]) -> BTreeMap<String, Vec<u8>> {
    let mut members = BTreeMap::from([
        ("binding.json".to_owned(), binding_fixture()),
        ("ci-results.json".to_owned(), RESULTS.to_vec()),
    ]);
    members.extend(extra.iter().map(|(name, bytes)| ((*name).to_owned(), bytes.to_vec())));
    members
}

#[test]
fn bound_members_accept_exactly_the_bound_request_and_members() {
    let plan = biscuit_hash::sha256_hash_bytes(PLAN);
    let expected = expectation(&plan);
    let accepted = bound_members(&archive(&[("report.xml", b"<x/>")]), "ci-results-alpha-1", &expected).expect("bound");
    assert_eq!(accepted, binding());

    let wrong = [
        ("/run_id", BindingExpectation { run_id: RUN + 1, ..expected }),
        ("/source_attempt", BindingExpectation { source_attempt: 2, ..expected }),
        ("/admitted_head", BindingExpectation { admitted_head: TIP, ..expected }),
        ("/plan_sha256", BindingExpectation { plan_sha256: "0000000000000000000000000000000000000000000000000000000000000000", ..expected }),
        ("/artifact", BindingExpectation { artifact: "ci-results-beta", ..expected }),
    ];
    for (pointer, other) in wrong {
        let error = bound_members(&archive(&[]), "ci-results-alpha-1", &other).expect_err("refused");
        assert!(error.contains(pointer), "{pointer}: {error}");
    }

    let mut altered = archive(&[]);
    altered.insert("ci-results.json".to_owned(), b"{}".to_vec());
    let mut missing = archive(&[]);
    missing.remove("ci-results.json");
    let mut unbound = archive(&[]);
    unbound.remove("binding.json");
    for (members, says) in [
        (altered, "does not have its listed SHA-256"),
        (missing, "is listed but absent"),
        (archive(&[("extra.json", b"{}")]), "extra.json is not listed"),
        (unbound, "holds no binding.json"),
    ] {
        let error = bound_members(&members, "ci-results-alpha-1", &expected).expect_err("refused");
        assert!(error.contains(says), "{error}");
    }
}

// --- exact-attempt jobs -----------------------------------------------------

fn jobs_of(page: Value) -> Result<Vec<JobFacts>, String> {
    ready(list_attempt_jobs(&RawJobs(lossless(&page)), RUN, 2))
}

/// Serves one jobs page verbatim, for shapes the stub forge never writes.
struct RawJobs(evidence_client::canonical::Json);

#[async_trait::async_trait]
impl evidence_client::hosted::RunArtifacts for RawJobs {
    async fn run(&self, _: u64, _: Option<u64>) -> Result<evidence_client::canonical::Json, evidence_client::EvidenceError> {
        unreachable!()
    }
    async fn artifact_page(&self, _: u64, _: usize) -> Result<evidence_client::canonical::Json, evidence_client::EvidenceError> {
        unreachable!()
    }
    async fn attempt_jobs_page(&self, _: u64, _: u64, _: usize) -> Result<evidence_client::canonical::Json, evidence_client::EvidenceError> {
        Ok(self.0.clone())
    }
    async fn pull_request(&self, _: u64) -> Result<evidence_client::canonical::Json, evidence_client::EvidenceError> {
        unreachable!()
    }
    async fn commit_pulls(&self, _: &str) -> Result<evidence_client::canonical::Json, evidence_client::EvidenceError> {
        unreachable!()
    }
    async fn commit(&self, _: &str) -> Result<evidence_client::canonical::Json, evidence_client::EvidenceError> {
        unreachable!()
    }
    async fn branch_head(&self, _: &str) -> Result<evidence_client::canonical::Json, evidence_client::EvidenceError> {
        unreachable!()
    }
    async fn recent_runs(&self, _: usize) -> Result<evidence_client::canonical::Json, evidence_client::EvidenceError> {
        unreachable!()
    }
    async fn download(&self, _: u64, _: u64) -> Result<Vec<u8>, evidence_client::EvidenceError> {
        unreachable!()
    }
}

#[test]
fn the_github_jobs_page_fixture_parses_with_explicit_nulls_and_optional_steps() {
    let jobs = jobs_of(jobs_fixture()).expect("parses");
    assert_eq!(jobs.len(), 3);
    assert_eq!((jobs[0].name.as_str(), jobs[0].run_attempt), ("Admit CI request", 1));
    assert_eq!(jobs[0].steps.as_ref().map(Vec::len), Some(2));
    assert_eq!((jobs[1].conclusion.as_deref(), jobs[1].completed_at.as_deref()), (None, None));
    assert_eq!(jobs[1].steps.as_ref().expect("steps")[0].conclusion, None);
    assert_eq!((jobs[2].started_at.as_deref(), jobs[2].html_url.as_deref(), jobs[2].steps.as_ref()), (None, None, None));
    assert_eq!(jobs_of(json!({"total_count": 0, "jobs": []})).expect("zero jobs is valid"), Vec::new());
}

#[test]
fn job_fields_refuse_absent_null_and_wrong_types_and_nullable_fields_refuse_absence() {
    let base = || jobs_fixture()["jobs"][0].clone();
    let page = |job: Value| json!({"total_count": 1, "jobs": [job]});
    for name in ["id", "name", "run_attempt", "status"] {
        for value in [None, Some(Value::Null), Some(json!([]))] {
            let mut job = base();
            match &value {
                None => {
                    job.as_object_mut().expect("object").remove(name);
                }
                Some(value) => job[name] = value.clone(),
            }
            let error = jobs_of(page(job)).expect_err("refused");
            assert!(error.contains(&format!("/jobs/0/{name}")), "{name}={value:?}: {error}");
        }
    }
    for name in ["conclusion", "started_at", "completed_at", "html_url"] {
        let mut job = base();
        job.as_object_mut().expect("object").remove(name);
        assert!(jobs_of(page(job)).expect_err("absent").contains(&format!("/jobs/0/{name} is absent")));
        let mut job = base();
        job[name] = json!(7);
        assert!(jobs_of(page(job)).expect_err("wrong type").contains(&format!("/jobs/0/{name}")));
    }
    let mut job = base();
    job["started_at"] = json!("2026-11-20 10:00:05");
    assert!(jobs_of(page(job)).expect_err("not UTC").contains("/jobs/0/started_at"));
    let mut job = base();
    job["steps"] = Value::Null;
    assert!(jobs_of(page(job)).expect_err("null steps").contains("/jobs/0/steps is null"));
    let mut job = base();
    job["steps"][1]["number"] = json!("2");
    let error = jobs_of(page(job)).expect_err("one bad step");
    assert!(error.contains("/jobs/0/steps/1/number"), "{error}");
}

#[test]
fn a_jobs_listing_must_be_complete_unique_and_no_later_than_its_attempt() {
    let fixture = jobs_fixture();
    let mut short = fixture.clone();
    short["total_count"] = json!(4);
    assert!(jobs_of(short).expect_err("incomplete").contains("/total_count"));
    let mut repeated = fixture.clone();
    repeated["jobs"][2]["id"] = json!(7000);
    assert!(jobs_of(repeated).expect_err("repeat").contains("/jobs/2/id"));
    let mut later = fixture.clone();
    later["jobs"][1]["run_attempt"] = json!(3);
    assert!(jobs_of(later).expect_err("later").contains("/jobs/1/run_attempt"));
    let error = jobs_of(json!({"total_count": 0, "jobs": {}})).expect_err("not a list");
    assert!(error.contains("/jobs must be a list"), "{error}");
    let error = jobs_of(json!({"jobs": []})).expect_err("no total");
    assert!(error.contains("/total_count is absent"), "{error}");
}

// --- admission verification --------------------------------------------------

#[test]
fn a_valid_admission_binds_to_its_attempt_and_main() {
    let verified = verify(&admission(), &run_value(1), Some(ADMITTED)).expect("verified");
    assert_eq!((verified.main_tip.0.as_str(), verified.tree.0.as_str()), (TIP, TREE));
    assert_eq!(verified.admission, admission());
}

#[test]
fn an_admission_that_github_does_not_describe_is_refused() {
    let context = RepositoryContext::rusty_biscuit();
    let edits: [(&str, Edit); 8] = [
        ("repository", Box::new(|run| run["repository"]["id"] = json!(7))),
        ("fork", Box::new(|run| run["head_repository"]["id"] = json!(7))),
        ("workflow", Box::new(|run| run["path"] = json!("workflows/release.yml"))),
        ("only main", Box::new(|run| run["head_branch"] = json!("feature"))),
        ("event", Box::new(|run| run["event"] = json!("workflow_dispatch"))),
        ("run", Box::new(|run| run["id"] = json!(RUN + 1))),
        ("attempt", Box::new(|run| run["run_attempt"] = json!(2))),
        ("triggering head", Box::new(|run| run["head_sha"] = json!(SIDE))),
    ];
    for (says, edit) in edits {
        let mut run = run_value(1);
        edit(&mut run);
        let error = admission().check_run(&run_facts(&run), &context).expect_err("refused");
        assert!(error.contains(says), "{says}: {error}");
        assert!(refusal(verify(&admission(), &run, None)).contains(says));
    }
    let mut renamed = admission();
    renamed.repository = "someone/else".to_owned();
    assert!(renamed.check_run(&run_facts(&run_value(1)), &context).expect_err("refused").contains("repository"));
    let mut other_id = admission();
    other_id.repository_id = 7;
    assert!(other_id.check_run(&run_facts(&run_value(1)), &context).is_err());
}

#[test]
fn the_admitted_head_must_descend_from_the_trigger_reach_main_and_match_the_plan() {
    let at = |head: &str| Admission { admitted_head: head.to_owned(), ..admission() };
    assert!(refusal(verify(&at(SIDE), &run_value(1), None)).contains("does not descend"));
    assert!(refusal(verify(&at(OFF_MAIN), &run_value(1), None)).contains("not reachable"));
    assert!(refusal(verify(&admission(), &run_value(1), Some(TIP))).contains("the plan tests"));
    verify(&at(TRIGGER), &run_value(1), None).expect("main had not moved");
}

#[test]
fn the_admission_artifact_is_read_from_the_current_or_a_retained_attempt() {
    let context = RepositoryContext::rusty_biscuit();
    let current = forge(&admission_fixture());
    ready(read_admission(&current, &graph(), &context, RUN, 1, Some(ADMITTED))).expect("current admission");

    // Attempt 2 reran only a failed producer: its admission job is retained
    // from attempt 1, so ci-admission-1 answers for attempt 2.
    let retained = forge(&admission_fixture())
        .attempt(run_value(2))
        .jobs(2, vec![job(7000, "Admit CI request", 1), job(7201, "area-ci (alpha)", 2)]);
    let verified = ready(read_admission(&retained, &graph(), &context, RUN, 2, Some(ADMITTED))).expect("retained");
    assert_eq!(verified.admission.attempt, 1);

    // Attempt 2 reran the admission job, which uploaded nothing.
    let rerun = forge(&admission_fixture()).attempt(run_value(2)).jobs(2, vec![job(7300, "Admit CI request", 2)]);
    let error = match ready(read_admission(&rerun, &graph(), &context, RUN, 2, None)) {
        Err(IngestFailure::Refused(reason)) => reason,
        other => panic!("expected a refusal, got {other:?}"),
    };
    assert!(error.contains("stale"), "{error}");
    assert!(rerun.downloads().is_empty(), "a stale admission is never downloaded");

    let malformed = forge(&edited(|document| document["attempt"] = json!(0)));
    match ready(read_admission(&malformed, &graph(), &context, RUN, 1, None)) {
        Err(IngestFailure::Refused(reason)) => assert!(reason.contains("ci-admission-1/admission.json: /attempt"), "{reason}"),
        other => panic!("expected a refusal, got {other:?}"),
    }
}

// --- artifact selection ------------------------------------------------------

const PRODUCER: &str = "area-ci (alpha) / audit";

fn listing(forge: &StubForge) -> Vec<ArtifactFacts> {
    ready(list_artifacts(forge, RUN)).expect("listing")
}

fn jobs(values: Vec<Value>) -> Vec<JobFacts> {
    values.iter().enumerate().map(|(index, job)| JobFacts::parse(&lossless(job), "jobs", &format!("/jobs/{index}")).expect("job")).collect()
}

fn select(names: &[&str], producer_attempt: u64, producer: Producer<'_>) -> Selection {
    let mut forge = StubForge::new(run_value(1));
    for name in names {
        forge = forge.artifact(name, &[("ci-results.json", RESULTS)]);
    }
    let attempt_two = run_facts(&run_value(2));
    select_artifact(&attempt_two, &jobs(vec![job(7001, PRODUCER, producer_attempt)]), &listing(&forge), "ci-results-alpha", producer)
}

fn reason(selection: Selection) -> String {
    match selection {
        Selection::Unavailable(reason) => reason,
        other => panic!("expected unavailable, got {other:?}"),
    }
}

#[test]
fn the_current_attempts_artifact_wins() {
    match select(&["ci-results-alpha-1", "ci-results-alpha-2"], 2, Producer::Name(PRODUCER)) {
        Selection::Current(artifact) => assert_eq!(artifact.name, "ci-results-alpha-2"),
        other => panic!("expected the current artifact, got {other:?}"),
    }
}

#[test]
fn a_retained_jobs_artifact_is_selected_and_must_still_bind() {
    let selection = select(&["ci-results-alpha-1", "ci-results-alpha-beta-2", "ci-results-alpha-01"], 1, Producer::Name(PRODUCER));
    let Selection::Retained { artifact, source_attempt } = selection else { panic!("expected retained, got {selection:?}") };
    assert_eq!((artifact.name.as_str(), source_attempt), ("ci-results-alpha-1", 1));
    let plan = biscuit_hash::sha256_hash_bytes(PLAN);
    let expected = expectation(&plan);
    bound_members(&archive(&[]), &artifact.name, &BindingExpectation { source_attempt, ..expected }).expect("same request");
    let other_plan = BindingExpectation { plan_sha256: "0000000000000000000000000000000000000000000000000000000000000000", ..expected };
    assert!(bound_members(&archive(&[]), &artifact.name, &other_plan).is_err());
}

#[test]
fn a_rerun_producer_without_its_current_artifact_is_never_filled_from_an_older_attempt() {
    let missing = reason(select(&["ci-results-alpha-1"], 2, Producer::Name(PRODUCER)));
    assert!(missing.contains("ran again in attempt 2") && missing.contains("stale"), "{missing}");
    // The binding of ci-results-alpha-1 names producer job 7001, which
    // attempt 2 reran under a new ID: the old upload's job is not retained.
    let mut forge = StubForge::new(run_value(1)).artifact("ci-results-alpha-1", &[("ci-results.json", RESULTS)]);
    forge = forge.attempt(run_value(2));
    let attempt_two = run_facts(&run_value(2));
    let rerun = jobs(vec![job(7101, PRODUCER, 2)]);
    let refused = reason(select_artifact(&attempt_two, &rerun, &listing(&forge), "ci-results-alpha", Producer::JobId(7001)));
    assert!(refused.contains("lists no job 7001"), "{refused}");
}

#[test]
fn ambiguous_artifacts_or_producers_are_unavailable() {
    assert!(reason(select(&["ci-results-alpha-2", "ci-results-alpha-2"], 2, Producer::Name(PRODUCER))).contains("more than once"));
    let forge = StubForge::new(run_value(1)).artifact("ci-results-alpha-2", &[("ci-results.json", RESULTS)]);
    let twice = jobs(vec![job(7001, PRODUCER, 2), job(7002, PRODUCER, 2)]);
    let error = reason(select_artifact(&run_facts(&run_value(2)), &twice, &listing(&forge), "ci-results-alpha", Producer::Name(PRODUCER)));
    assert!(error.contains("more than one"), "{error}");
    assert!(reason(select(&[], 2, Producer::Name("no such job"))).contains("lists no job named"));
}

/// `evidence-ingest.yml` may read attempt 1 after attempt 2 uploaded its own
/// copy: that later upload is not attempt 1's, so it neither fills nor
/// refuses attempt 1's selection.
#[test]
fn an_earlier_attempt_read_late_ignores_a_later_attempts_upload() {
    let forge = StubForge::new(run_value(1))
        .artifact("ci-results-alpha-1", &[("ci-results.json", RESULTS)])
        .artifact("ci-results-alpha-2", &[("ci-results.json", RESULTS)]);
    let attempt_one = run_facts(&run_value(1));
    let producer = jobs(vec![job(7001, PRODUCER, 1)]);
    match select_artifact(&attempt_one, &producer, &listing(&forge), "ci-results-alpha", Producer::Name(PRODUCER)) {
        Selection::Current(artifact) => assert_eq!(artifact.name, "ci-results-alpha-1"),
        other => panic!("expected attempt 1's own artifact, got {other:?}"),
    }
    let later_only = StubForge::new(run_value(1)).artifact("ci-results-alpha-2", &[("ci-results.json", RESULTS)]);
    let missing = reason(select_artifact(&attempt_one, &producer, &listing(&later_only), "ci-results-alpha", Producer::Name(PRODUCER)));
    assert!(missing.contains("ci-results-alpha-1 is missing"), "a later upload never stands in: {missing}");
}

#[test]
fn a_foreign_expired_or_newer_than_its_producer_artifact_is_unavailable() {
    let attempt_two = run_facts(&run_value(2));
    let producer = jobs(vec![job(7001, PRODUCER, 1)]);
    let cases: [(&str, Edit, &str); 3] = [
        ("ci-results-alpha-1", Box::new(|entry| entry["workflow_run"]["id"] = json!(RUN + 1)), "another run"),
        ("ci-results-alpha-1", Box::new(|entry| entry["expired"] = json!(true)), "expired"),
        ("ci-results-alpha-2", Box::new(|_| {}), "newer than its producer"),
    ];
    for (name, edit, says) in cases {
        let forge = StubForge::new(run_value(1)).artifact_with(name, &[("ci-results.json", RESULTS)], edit);
        let error = reason(select_artifact(&attempt_two, &producer, &listing(&forge), "ci-results-alpha", Producer::Name(PRODUCER)));
        assert!(error.contains(says), "{says}: {error}");
    }
}
