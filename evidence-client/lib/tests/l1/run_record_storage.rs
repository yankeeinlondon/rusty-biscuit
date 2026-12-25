//! Storing admitted attempts under `rb/runs/`
//! (`evidence_client::run_records::storage`): the write order, create-only
//! replays and conflicts, interruptions repaired by replay, incomplete and
//! unadmitted attempts, refusals, the admitted-commit index, reading a
//! stored attempt back after GitHub's artifacts are gone, and the ingestion
//! workflow's source receipt. The bucket is a
//! [`MemoryStore`]; GitHub is a [`StubForge`]; ancestry is a [`Commits`]
//! graph.

use std::collections::BTreeMap;

use evidence_client::EvidenceError;
use evidence_client::contracts::Document;
use evidence_client::git_inputs::ObjectId;
use evidence_client::hosted::{IngestFailure, WORKFLOW_PATH, collect_run};
use evidence_client::keys::{Keys, RepositoryContext};
use evidence_client::run_records::contracts::{
    INGESTION_WORKFLOW_PATH, IngestionRun, IngestionSource, PostMergeRecord, RunRecordReceipt,
};
use evidence_client::run_records::source::{SourceRequest, source_receipt};
use evidence_client::run_records::fixtures;
use evidence_client::run_records::storage::{
    AdmissionSource, AttemptSource, MemberSource, RECORD_JOB, StoreOutcome, StoredAttempt, ingest_attempt, list_head,
    read_attempt, store_attempt,
};
use evidence_client::run_records::{Admission, VerifiedAdmission};
use serde_json::{Value, json};

use crate::common::memory::{Fault, MemoryStore, Op};
use crate::common::stub_forge::{StubForge, job};
use crate::common::{Commits, ready};

const RUN: u64 = 900;
const ROOT: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const TRIGGER: &str = "1111111111111111111111111111111111111111";
/// The head the frozen mixed plan tests.
const ADMITTED: &str = "004f0dbd6a69a59f962693ea78e0bdc3095c2a70";
const TIP: &str = "4444444444444444444444444444444444444444";
const TREE: &str = "cccccccccccccccccccccccccccccccccccccccc";

fn context() -> RepositoryContext {
    RepositoryContext::rusty_biscuit()
}

fn keys() -> Keys {
    Keys::new(&context())
}

fn plan_sha() -> String {
    biscuit_hash::sha256_hash_bytes(fixtures::PLAN_MIXED)
}

/// Attempt `attempt`'s own admission of [`ADMITTED`], and its bytes.
fn admission(attempt: u64) -> (Admission, Vec<u8>) {
    fixtures::admission_of(RUN, attempt, ADMITTED)
}

fn verified(admission: &Admission, bytes: &[u8]) -> AdmissionSource {
    AdmissionSource::Verified {
        bytes: bytes.to_vec(),
        admission: VerifiedAdmission { admission: admission.clone(), main_tip: ObjectId(TIP.to_owned()), tree: ObjectId(TREE.to_owned()) },
    }
}

fn bytes_of(record: &PostMergeRecord) -> Vec<u8> {
    record.to_canonical().expect("a valid record").into_bytes()
}

/// Attempt `attempt`'s record over `admission`, citing the mixed plan.
fn record(admission: &Admission, attempt: u64) -> PostMergeRecord {
    let mut record = fixtures::record_for(admission, Some(&plan_sha()));
    record.github.attempt = attempt;
    record
}

/// A complete source of `attempt` reading attempt `admitted_by`'s admission.
fn source(attempt: u64, admitted_by: u64) -> AttemptSource {
    let (admission, bytes) = admission(admitted_by);
    AttemptSource {
        run_id: RUN,
        attempt,
        admission: verified(&admission, &bytes),
        record: MemberSource::Bytes(bytes_of(&record(&admission, attempt))),
        plan: MemberSource::Bytes(fixtures::PLAN_MIXED.to_vec()),
    }
}

fn store(store: &MemoryStore, source: &AttemptSource) -> StoreOutcome {
    let outcome = ready(store_attempt(store, &keys(), source));
    // Every receipt the store writes is a valid document.
    RunRecordReceipt::load(outcome.receipt.to_canonical().expect("a valid receipt").as_bytes()).expect("reloads");
    outcome
}

fn states(receipt: &RunRecordReceipt) -> BTreeMap<String, String> {
    receipt.members.iter().map(|member| (member.member.clone(), member.state.clone())).collect()
}

fn member_key(attempt: u64, member: &str) -> String {
    keys().run_member(RUN, attempt, member).expect("member key").0
}

fn index_key(attempt: u64, entry: &str) -> String {
    keys().run_index(&ObjectId(ADMITTED.to_owned()), RUN, attempt, entry).expect("index key").0
}

fn read(store: &MemoryStore, attempt: u64) -> StoredAttempt {
    ready(read_attempt(store, &keys(), &ObjectId(ADMITTED.to_owned()), RUN, attempt)).expect("readable")
}

fn finished(store: &MemoryStore, attempt: u64) -> evidence_client::run_records::storage::FinishedAttempt {
    match read(store, attempt) {
        StoredAttempt::Finished(attempt) => *attempt,
        other => panic!("expected a finished attempt, got {other:?}"),
    }
}

fn edited(bytes: &[u8], edit: impl FnOnce(&mut Value)) -> Vec<u8> {
    let mut value: Value = serde_json::from_slice(bytes).expect("JSON");
    edit(&mut value);
    serde_json::to_vec(&value).expect("bytes")
}

fn interrupted() -> Option<Fault> {
    Some(Fault::Fail(EvidenceError::Unavailable("the connection dropped".to_owned())))
}

// --- writing a set -------------------------------------------------------------

#[test]
fn a_complete_attempt_is_stored_start_marker_first_and_reference_last() {
    let bucket = MemoryStore::new();
    let outcome = store(&bucket, &source(1, 1));

    assert_eq!(outcome.receipt.state, "complete", "{:?}", outcome.receipt);
    assert!(outcome.store_failures.is_empty());
    assert!(outcome.receipt.members.iter().all(|member| member.state == "stored"));
    let written: Vec<String> = bucket.calls().into_iter().filter(|(op, _)| *op == Op::PutCreate).map(|(_, key)| key).collect();
    let plan = keys().plan(&plan_sha()).expect("plan key").0;
    assert_eq!(
        written,
        [
            index_key(1, "started.json"),
            member_key(1, "admission.json"),
            member_key(1, "post-merge-record.json"),
            plan,
            member_key(1, "manifest.json"),
            index_key(1, "ref.json"),
        ]
    );
    let stored = finished(&bucket, 1);
    assert_eq!(stored.plan.as_deref(), Some(fixtures::PLAN_MIXED), "the exact plan bytes the record cites");
    assert_eq!(stored.manifest.plan_sha256.as_deref(), Some(plan_sha().as_str()));
    assert_eq!((stored.record.generation, stored.record.github.attempt), (2, 1));
    assert_eq!(stored.manifest.binding.admission_sha256, biscuit_hash::sha256_hash_bytes(&admission(1).1));
}

#[test]
fn an_identical_replay_succeeds_and_conflicting_bytes_fail_visibly() {
    let bucket = MemoryStore::new();
    store(&bucket, &source(1, 1));
    let before: BTreeMap<String, _> = bucket.keys().into_iter().map(|key| (key.clone(), bucket.with(|objects| objects.etag(&key)))).collect();
    let replay = store(&bucket, &source(1, 1));
    assert_eq!(replay.receipt.state, "complete");
    let after: BTreeMap<String, _> = bucket.keys().into_iter().map(|key| (key.clone(), bucket.with(|objects| objects.etag(&key)))).collect();
    assert_eq!(before, after, "an identical replay rewrites nothing");

    // Another ingestion stored different record bytes for the same attempt.
    let conflicted = MemoryStore::new();
    let (first, _) = admission(1);
    let mut other = record(&first, 1);
    other.latency.request_observed_at = "2026-11-22T11:00:00Z".to_owned();
    conflicted.insert(&member_key(1, "post-merge-record.json"), bytes_of(&other));
    let outcome = store(&conflicted, &source(1, 1));
    assert_eq!(outcome.receipt.state, "incomplete");
    let record = outcome.receipt.members.iter().find(|member| member.member == "record").expect("record");
    assert_eq!(record.state, "invalid");
    assert!(record.reason.as_deref().is_some_and(|reason| reason.contains("different bytes")), "{record:?}");
    assert!(!outcome.store_failures.is_empty(), "a conflict is a visible store failure");
    assert!(conflicted.bytes(&index_key(1, "ref.json")).is_none(), "no reference over a conflicted set");
    assert!(conflicted.bytes(&member_key(1, "manifest.json")).is_none());
}

#[test]
fn a_replay_after_an_interruption_at_each_step_finishes_the_set_and_writes_the_reference_once() {
    let plan = keys().plan(&plan_sha()).expect("plan key").0;
    // The write that fails, so the interruption falls after the one before it.
    let steps = [
        ("after the start marker", member_key(1, "admission.json")),
        ("after the admission", member_key(1, "post-merge-record.json")),
        ("after the record", plan),
        ("after the plan", member_key(1, "manifest.json")),
        ("after the manifest", index_key(1, "ref.json")),
    ];
    for (when, failing) in steps {
        let bucket = MemoryStore::new();
        bucket.hook(Op::PutCreate, &failing, 1, |_| interrupted());
        let first = store(&bucket, &source(1, 1));
        assert_eq!(first.receipt.state, "incomplete", "{when}: {:?}", first.receipt);
        assert!(!first.store_failures.is_empty(), "{when}");
        assert!(bucket.bytes(&index_key(1, "started.json")).is_some(), "{when}: the start marker records the interruption");
        assert!(bucket.bytes(&index_key(1, "ref.json")).is_none(), "{when}: no reference yet");
        assert!(matches!(read(&bucket, 1), StoredAttempt::Unfinished(_)), "{when}");

        let replay = store(&bucket, &source(1, 1));
        assert_eq!(replay.receipt.state, "complete", "{when}: {:?}", replay.receipt);
        let reference = bucket.with(|objects| objects.etag(&index_key(1, "ref.json"))).expect("the reference");
        store(&bucket, &source(1, 1));
        assert_eq!(bucket.with(|objects| objects.etag(&index_key(1, "ref.json"))), Some(reference), "{when}: written exactly once");
        finished(&bucket, 1);
    }
}

#[test]
fn a_lost_write_response_is_reconciled_by_comparing_the_stored_bytes() {
    let bucket = MemoryStore::new();
    bucket.hook(Op::PutCreate, &member_key(1, "manifest.json"), 1, |_| {
        Some(Fault::LoseResponse(EvidenceError::Unavailable("the response was lost".to_owned())))
    });
    let outcome = store(&bucket, &source(1, 1));
    assert_eq!(outcome.receipt.state, "complete", "{:?}", outcome.receipt);
    finished(&bucket, 1);
}

#[test]
fn a_failed_run_with_a_plan_and_no_cell_evidence_stores_its_plan_and_record() {
    // A completed, failed main run whose only artifacts are its admission,
    // plan, and record: collection finds no observation, yet the plan it
    // validated is stored with the record.
    let forge = forge();
    let collected = ready(collect_run(&forge, &context(), &graph(), RUN, Some(1))).expect("collected");
    assert!(collected.groups.is_empty(), "no cell evidence");
    let plan = collected.plan_member.clone().expect("the validated plan member");
    let bucket = MemoryStore::new();
    let outcome = ready(ingest_attempt(&forge, &graph(), &context(), &bucket, RUN, 1, MemberSource::Bytes(plan)));
    assert_eq!(outcome.receipt.state, "complete", "{:?}", outcome.receipt);
    let stored = finished(&bucket, 1);
    assert_eq!(stored.plan.as_deref(), Some(fixtures::PLAN_MIXED));
    assert_eq!(stored.manifest.plan_sha256.as_deref(), Some(plan_sha().as_str()));
}

#[test]
fn a_pre_planning_failure_completes_with_an_absent_plan() {
    let (first, bytes) = admission(1);
    let mut source = source(1, 1);
    source.admission = verified(&first, &bytes);
    source.record = MemberSource::Bytes(bytes_of(&fixtures::record_for(&first, None)));
    source.plan = MemberSource::Missing("the scope job failed before planning".to_owned());
    let bucket = MemoryStore::new();
    let outcome = store(&bucket, &source);
    assert_eq!(outcome.receipt.state, "complete", "{:?}", outcome.receipt);
    let plan = outcome.receipt.members.iter().find(|member| member.member == "plan").expect("plan");
    assert_eq!((plan.state.as_str(), plan.reason.as_deref()), ("absent", Some("scope-failed")));
    let stored = finished(&bucket, 1);
    assert_eq!((stored.manifest.plan_sha256, stored.manifest.plan_unavailable_reason.as_deref()), (None, Some("scope-failed")));
    assert!(stored.plan.is_none());
}

#[test]
fn a_cited_plan_whose_bytes_are_unavailable_stays_incomplete() {
    let mut source = source(1, 1);
    source.plan = MemberSource::Missing("ci-resolved-plan-1 has expired".to_owned());
    let bucket = MemoryStore::new();
    let outcome = store(&bucket, &source);
    assert_eq!(outcome.receipt.state, "incomplete");
    assert!(outcome.store_failures.is_empty(), "the source, not the bucket, is short");
    let stored = states(&outcome.receipt);
    assert_eq!(stored["started"], "stored");
    assert_eq!(stored["admission"], "stored");
    assert_eq!(stored["record"], "stored");
    assert_eq!(stored["plan"], "missing");
    assert_eq!(stored["manifest"], "missing");
    assert_eq!(stored["reference"], "missing");
    match read(&bucket, 1) {
        StoredAttempt::Unfinished(unfinished) => {
            assert!(unfinished.admission.is_some() && unfinished.record.is_some(), "the known members are readable");
            assert_eq!(unfinished.start.binding.attempt, 1);
        }
        other => panic!("expected an unfinished attempt, got {other:?}"),
    }

    // A plan whose bytes do not hash to the citation is invalid, not stored.
    let mut wrong = source;
    wrong.plan = MemberSource::Bytes(b"{\"head\":\"004f0dbd6a69a59f962693ea78e0bdc3095c2a70\"}".to_vec());
    let outcome = store(&MemoryStore::new(), &wrong);
    assert_eq!(states(&outcome.receipt)["plan"], "invalid");
}

#[test]
fn an_attempt_that_admitted_nothing_writes_no_index_entry() {
    let mut source = source(1, 1);
    source.admission = AdmissionSource::NotAdmitted("ci-admission: attempt 1 lists no job named 'Admit CI request'".to_owned());
    let bucket = MemoryStore::new();
    let outcome = store(&bucket, &source);
    assert_eq!(outcome.receipt.state, "not-admitted");
    assert_eq!(outcome.receipt.admitted_head, None);
    assert!(bucket.keys().is_empty(), "nothing is written: {:?}", bucket.keys());

    // The same through GitHub: the admission job was cancelled before it
    // uploaded anything.
    let forge = StubForge::new(run_value(1, "cancelled")).jobs(1, vec![job(7000, "Admit CI request", 1)]).tip(TIP);
    let outcome = ready(ingest_attempt(&forge, &graph(), &context(), &bucket, RUN, 1, MemberSource::Missing("no plan".to_owned())));
    assert_eq!(outcome.receipt.state, "not-admitted", "{:?}", outcome.receipt);
    assert!(bucket.keys().is_empty());
}

#[test]
fn a_foreign_admission_or_a_record_of_another_attempt_or_run_is_refused() {
    // Another repository's admission.
    let (first, _) = admission(1);
    let foreign = Admission { repository_id: 7, ..first.clone() };
    let foreign_bytes = foreign.to_canonical().expect("valid").into_bytes();
    let mut source_foreign = source(1, 1);
    source_foreign.admission = verified(&foreign, &foreign_bytes);
    let bucket = MemoryStore::new();
    let outcome = store(&bucket, &source_foreign);
    assert_eq!(outcome.receipt.state, "refused");
    assert!(outcome.receipt.reasons.iter().any(|reason| reason.contains("repository 7")), "{:?}", outcome.receipt.reasons);
    assert!(bucket.keys().is_empty());

    // Bytes that are not the verified admission.
    let mut mismatched = source(1, 1);
    mismatched.admission = verified(&first, &admission(2).1);
    assert_eq!(store(&MemoryStore::new(), &mismatched).receipt.state, "refused");

    // A record of attempt 2, or of run 901, is never stored as attempt 1's.
    for (says, edit) in [("GitHub attempt", 2u64), ("admission run", 901u64)] {
        let mut other = record(&first, 1);
        if edit == 2 {
            other.github.attempt = 2;
        } else {
            other.admission.run_id = 901;
            other.github.run_id = 901;
        }
        let mut source = source(1, 1);
        source.record = MemberSource::Bytes(bytes_of(&other));
        let bucket = MemoryStore::new();
        let outcome = store(&bucket, &source);
        let record = outcome.receipt.members.iter().find(|member| member.member == "record").expect("record");
        assert_eq!(record.state, "invalid", "{says}");
        assert!(record.reason.as_deref().is_some_and(|reason| reason.contains(says)), "{says}: {record:?}");
        assert!(bucket.bytes(&member_key(1, "post-merge-record.json")).is_none(), "{says}: never stored");
        assert!(bucket.bytes(&index_key(1, "ref.json")).is_none(), "{says}: never referenced");
    }
}

#[test]
fn unknown_admission_and_record_versions_are_refused() {
    let (first, bytes) = admission(1);
    let future = edited(&bytes, |document| document["schema_version"] = json!(2));
    let mut source_admission = source(1, 1);
    source_admission.admission = verified(&first, &future);
    let outcome = store(&MemoryStore::new(), &source_admission);
    assert_eq!(outcome.receipt.state, "refused");
    assert!(outcome.receipt.reasons.iter().any(|reason| reason.contains("version")), "{:?}", outcome.receipt.reasons);

    let record_bytes = bytes_of(&record(&first, 1));
    let mut source_record = source(1, 1);
    source_record.record = MemberSource::Bytes(edited(&record_bytes, |document| document["schema_version"] = json!(3)));
    let bucket = MemoryStore::new();
    let outcome = store(&bucket, &source_record);
    let record = outcome.receipt.members.iter().find(|member| member.member == "record").expect("record");
    assert_eq!(record.state, "invalid");
    assert!(record.reason.as_deref().is_some_and(|reason| reason.contains("version 3")), "{record:?}");
    assert!(bucket.bytes(&index_key(1, "ref.json")).is_none());
}

#[test]
fn two_attempts_sharing_one_admitted_head_stay_distinguishable() {
    let bucket = MemoryStore::new();
    store(&bucket, &source(1, 1));
    // Attempt 2 reran failed jobs and kept attempt 1's admission.
    store(&bucket, &source(2, 1));

    let index = ready(list_head(&bucket, &keys(), &ObjectId(ADMITTED.to_owned()))).expect("listed");
    assert!(index.unrecognized.is_empty());
    let entries: Vec<(u64, u64, bool, bool)> = index.entries.iter().map(|entry| (entry.run_id, entry.attempt, entry.started, entry.referenced)).collect();
    assert_eq!(entries, [(RUN, 1, true, true), (RUN, 2, true, true)]);
    let (one, two) = (finished(&bucket, 1), finished(&bucket, 2));
    assert_eq!((one.record.github.attempt, two.record.github.attempt), (1, 2));
    assert_eq!((one.manifest.binding.attempt, two.manifest.binding.attempt), (1, 2));
    assert_eq!(one.admission, two.admission, "the retained admission is attempt 1's");
    assert_ne!(one.reference.manifest_sha256, two.reference.manifest_sha256);
}

#[test]
fn a_stored_attempt_that_does_not_verify_is_invalid() {
    let bucket = MemoryStore::new();
    store(&bucket, &source(1, 1));
    let (first, _) = admission(1);
    let mut other = record(&first, 1);
    other.latency.request_observed_at = "2026-11-22T11:00:00Z".to_owned();
    bucket.insert(&member_key(1, "post-merge-record.json"), bytes_of(&other));
    match read(&bucket, 1) {
        StoredAttempt::Invalid(reasons) => assert!(reasons.iter().any(|reason| reason.contains("post-merge-record.json")), "{reasons:?}"),
        other => panic!("expected an invalid attempt, got {other:?}"),
    }
    assert_eq!(read(&bucket, 3), StoredAttempt::Absent);
}

// --- through GitHub ------------------------------------------------------------

fn graph() -> Commits {
    let commit = |parents: &[&str]| (TREE.to_owned(), parents.iter().map(|parent| (*parent).to_owned()).collect());
    Commits(BTreeMap::from([
        (ROOT.to_owned(), commit(&[])),
        (TRIGGER.to_owned(), commit(&[ROOT])),
        (ADMITTED.to_owned(), commit(&[TRIGGER])),
        (TIP.to_owned(), commit(&[ADMITTED])),
    ]))
}

fn run_value(attempt: u64, conclusion: &str) -> Value {
    let id = context().repository_id;
    json!({
        "id": RUN, "run_attempt": attempt, "path": WORKFLOW_PATH, "event": "push", "status": "completed",
        "conclusion": conclusion, "head_sha": TRIGGER, "head_branch": "main",
        "repository": {"id": id, "full_name": "yankeeinlondon/rusty-biscuit"},
        "head_repository": {"id": id}, "pull_requests": [],
    })
}

/// Attempt 1 of a failed push: its admission, its plan, and `record` (by
/// default [`record`]'s), each uploaded by its own job; `edit` applies to
/// every listing entry.
fn forge_with(record: Option<&PostMergeRecord>, edit: impl Fn(&mut Value)) -> StubForge {
    let (first, admission_bytes) = admission(1);
    let record_bytes = bytes_of(record.unwrap_or(&self::record(&first, 1)));
    let mut forge = StubForge::new(run_value(1, "failure"))
        .jobs(1, vec![job(7000, "Admit CI request", 1), job(7001, "Choose required work", 1), job(7099, RECORD_JOB, 1)])
        .tip(TIP);
    for commit in [TRIGGER, ADMITTED, TIP] {
        forge = forge.tree(commit, TREE);
    }
    forge
        .artifact_with("ci-admission-1", &[("admission.json", &admission_bytes)], &edit)
        .artifact_with("ci-resolved-plan-1", &[("resolved-plan.json", fixtures::PLAN_MIXED)], &edit)
        .artifact_with("ci-post-merge-record-1", &[("post-merge-record.json", &record_bytes)], &edit)
}

fn forge() -> StubForge {
    forge_with(None, |_| {})
}

#[test]
fn a_linux_compile_failure_linked_to_wsl2_is_readable_after_the_artifacts_expire() {
    let (first, _) = admission(1);
    let broken = fixtures::with_linux_compile_failure(
        record(&first, 1),
        "alpha",
        fixtures::compiler_error("E0308", "error[E0308]: mismatched types"),
    );
    let live = forge_with(Some(&broken), |_| {});
    let bucket = MemoryStore::new();
    let plan = MemberSource::Bytes(fixtures::PLAN_MIXED.to_vec());
    let outcome = ready(ingest_attempt(&live, &graph(), &context(), &bucket, RUN, 1, plan.clone()));
    assert_eq!(outcome.receipt.state, "complete", "{:?}", outcome.receipt);

    // Ninety days later every artifact has expired: a replay stores nothing
    // new, and the stored set still answers.
    let expired = forge_with(Some(&broken), |entry| entry["expired"] = json!(true));
    let before = bucket.keys();
    let replay = ready(ingest_attempt(&expired, &graph(), &context(), &bucket, RUN, 1, MemberSource::Missing("expired".to_owned())));
    assert_eq!(replay.receipt.state, "not-admitted", "{:?}", replay.receipt);
    assert!(expired.downloads().is_empty(), "an expired artifact is never downloaded");
    assert_eq!(bucket.keys(), before);

    let stored = finished(&bucket, 1);
    let wsl2: Vec<_> = stored.record.builds_for("wsl2-ubuntu").filter(|row| row.compile_failure().is_some()).collect();
    assert_eq!(wsl2.len(), 1, "one failed build blocked WSL2: {wsl2:?}");
    assert_eq!((wsl2[0].package.as_str(), wsl2[0].producer.as_str()), ("alpha", "ubuntu-latest"));
    let diagnostic = wsl2[0].compile_failure().expect("a compile failure");
    assert_eq!(diagnostic.compiler_code.as_deref(), Some("E0308"));
}

#[test]
fn a_partial_ingestion_is_repaired_by_replay_without_another_ci_run() {
    let forge = forge();
    let bucket = MemoryStore::new();
    let plan = MemberSource::Bytes(fixtures::PLAN_MIXED.to_vec());
    bucket.hook(Op::PutCreate, &member_key(1, "post-merge-record.json"), 1, |_| interrupted());
    let partial = ready(ingest_attempt(&forge, &graph(), &context(), &bucket, RUN, 1, plan.clone()));
    assert_eq!(partial.receipt.state, "incomplete", "{:?}", partial.receipt);
    let listed = ready(list_head(&bucket, &keys(), &ObjectId(ADMITTED.to_owned()))).expect("listed");
    assert_eq!(listed.entries.iter().map(|entry| (entry.started, entry.referenced)).collect::<Vec<_>>(), [(true, false)]);

    // The same run and attempt, read again from the same GitHub facts.
    let repaired = ready(ingest_attempt(&forge, &graph(), &context(), &bucket, RUN, 1, plan));
    assert_eq!(repaired.receipt.state, "complete", "{:?}", repaired.receipt);
    finished(&bucket, 1);

    // A replay whose source lost the record and plan still completes from
    // what the bucket already holds.
    let bucket = MemoryStore::new();
    let mut first = source(1, 1);
    first.plan = MemberSource::Missing("not yet".to_owned());
    assert_eq!(store(&bucket, &first).receipt.state, "incomplete");
    let mut later = source(1, 1);
    later.record = MemberSource::Missing("ci-post-merge-record-1 has expired".to_owned());
    assert_eq!(store(&bucket, &later).receipt.state, "complete");
}

// --- the ingestion source receipt ----------------------------------------------

fn ingestion() -> IngestionRun {
    IngestionRun { run_id: 5000, attempt: 2, workflow_path: INGESTION_WORKFLOW_PATH.to_owned(), event: "workflow_run".to_owned() }
}

fn request<'a>(receipt: Option<&'a [u8]>) -> SourceRequest<'a> {
    SourceRequest { ingestion: ingestion(), run_id: RUN, attempt: 1, ingest_outcome: "success", certify_outcome: "skipped", receipt }
}

#[test]
fn the_source_receipt_binds_the_exact_attempt_its_admitted_mode_and_the_run_record_receipt() {
    let forge = forge();
    let bucket = MemoryStore::new();
    let stored = ready(ingest_attempt(&forge, &graph(), &context(), &bucket, RUN, 1, MemberSource::Bytes(fixtures::PLAN_MIXED.to_vec())));
    let receipt = stored.receipt.to_canonical().expect("valid").into_bytes();

    let source = ready(source_receipt(&forge, &context(), &request(Some(&receipt)))).expect("a source receipt");
    assert_eq!((source.mode.as_str(), source.mode_proof.as_deref()), ("push", Some("admission")));
    assert_eq!((source.admission_state.as_str(), source.admitted_head.as_deref()), ("admitted", Some(ADMITTED)));
    assert_eq!((source.source.run_id, source.source.attempt, source.source.head_sha.as_str()), (RUN, 1, TRIGGER));
    assert_eq!((source.source.event.as_str(), source.source.workflow_path.as_str()), ("push", WORKFLOW_PATH));
    assert_eq!(source.receipt, Some((biscuit_hash::sha256_hash_bytes(&receipt), "complete".to_owned())));
    assert_eq!((source.ingest_outcome.as_str(), source.certify_outcome.as_str()), ("success", "skipped"));
    source.attribute(context().repository_id, 5000, 2).expect("attributed");
    assert!(IngestionSource::load(source.to_canonical().expect("valid").as_bytes()).is_ok());
}

#[test]
fn a_source_attempt_without_an_admission_is_recorded_with_an_unknown_mode() {
    let forge = StubForge::new(run_value(1, "cancelled")).jobs(1, vec![job(7000, "Admit CI request", 1)]).tip(TIP);
    let source = ready(source_receipt(&forge, &context(), &request(None))).expect("a source receipt");
    assert_eq!((source.mode.as_str(), source.mode_proof.as_deref(), source.admission_state.as_str()), ("unknown", None, "absent"));
    assert_eq!(source.receipt, None);
    assert!(source.attribute(context().repository_id, 5000, 2).expect_err("unattributed").contains("not proved"));
}

#[test]
fn a_source_receipt_refuses_a_receipt_of_another_attempt_or_head_and_an_unknown_outcome() {
    let forge = forge();
    let (first, _) = admission(1);
    let mut other = fixtures::receipt_complete(context().repository_id, &first, &"a".repeat(64));
    other.attempt = 2;
    let bytes = other.to_canonical().expect("valid").into_bytes();
    let refusal = |request: SourceRequest<'_>| match ready(source_receipt(&forge, &context(), &request)) {
        Err(IngestFailure::Refused(reason)) => reason,
        other => panic!("expected a refusal, got {other:?}"),
    };
    assert!(refusal(request(Some(&bytes))).contains("attempt 2"));

    let mut moved = fixtures::receipt_complete(context().repository_id, &first, &"a".repeat(64));
    moved.admitted_head = Some(TIP.to_owned());
    let bytes = moved.to_canonical().expect("valid").into_bytes();
    assert!(refusal(request(Some(&bytes))).contains("admitted head"));

    assert!(refusal(request(Some(b"{\"kind\":\"ci_run_record_receipt\"}"))).contains("the run-record receipt"));
    assert!(refusal(SourceRequest { ingest_outcome: "neutral", ..request(None) }).contains("ingest outcome"));
}
