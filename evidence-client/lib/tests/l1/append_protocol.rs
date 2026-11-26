//! L1: the append protocol over the conditional in-memory store.
//!
//! Interleavings (another writer winning the index race, a lost response, a
//! blob deleted after the index write) are scripted with `MemoryStore`
//! hooks, so every race is deterministic. Records are built through the
//! public contracts, as a producer would build them.
//!
//! The module is not named `append`: Windows Defender holds every process
//! whose command line contains `append:` for about 0.2 s, one at a time, and
//! nextest names the test on each test process's command line, so 33 such
//! tests queued for up to 6 s on a native-Windows host.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime};

use async_trait::async_trait;
use bytes::Bytes;
use evidence_client::canonical::{load_strict, observation_identity};
use evidence_client::contracts::{
    Attachment, Availability, BlobRef, CellIndex, CellRecord, CellRecordHeader, CollectionGroup, Document,
    RECORD_SIZE_LIMIT, ReferenceKind, blob_key,
};
use evidence_client::git_inputs::ObjectId;
use evidence_client::keys::{InputDescriptor, Keys};
use evidence_client::storage::ObjectKey;
use evidence_client::storage::r2::{R2Options, R2Settings, R2Store};
use evidence_client::storage::append::{
    APPEND_ROUNDS, AppendOutcome, AppendReceipt, BlobSource, append_record, append_record_with_clock, append_record_within,
};
use evidence_client::{CellKey, Clock, EvidenceError, RepositoryContext, Scope, SystemClock};
use serde_json::{Value, json};

use crate::attempt_proofs::{LISTING, listing_blob, proven};
use crate::common::memory::{Fault, MemoryStore, Op};
use crate::common::ready;
use crate::common::s3_fake::{Reply, S3Fake};

const HEAD: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
const TREE: &str = "cccccccccccccccccccccccccccccccccccccccc";
const REPORT: &str = "<testsuites tests=\"10\"/>";
const INDEX: &str = "rb/main/alpha/macos-latest/L1/tree-cccccccccccccccccccccccccccccccccccccccc.json";
const REVISIONS: &str = "rb/revisions/";
const BLOBS: &str = "rb/blobs/";

// --- Records ------------------------------------------------------------------

fn sha256(bytes: &[u8]) -> String {
    biscuit_hash::sha256_hash_bytes(bytes)
}

fn cell() -> CellKey {
    CellKey { package: "alpha".into(), environment: "macos-latest".into(), gate: "L1".into() }
}

fn inputs() -> InputDescriptor {
    InputDescriptor::Tree(ObjectId(TREE.to_owned()))
}

fn keys() -> Keys {
    Keys::new(&RepositoryContext::rusty_biscuit())
}

/// One pre-push observation of `alpha` L1; `run` (and `pad`, a filler in
/// its producer) keep observations apart.
fn observation(outcome: &str, run: &str, pad: usize) -> Value {
    let passed = outcome == "pass";
    let mut cell = json!({
        "backends": [], "completion": "complete",
        "counts": {"errored": 0, "failed": if passed { 0 } else { 1 }, "passed": if passed { 9 } else { 8 }, "skipped": 1, "total": 10},
        "duration_s": 35, "exit_code": if passed { 0 } else { 100 }, "gate": "L1",
        "gate_input_identity": "deadbeefcafe", "outcome": outcome, "package": "alpha", "report": "alpha-L1.xml",
    });
    if !passed {
        cell["failed_tests"] = json!(["alpha::tests::broken"]);
    }
    let mut observation = json!({
        "base": "a".repeat(40),
        "cell": cell,
        "completion": "complete",
        "producer": {"host": {"kernel": "Darwin 27.0.0", "os": "MacOS", "report_dir": format!("/evidence/{run}/{}", "p".repeat(pad))}, "kind": "hook"},
        "reports": [{"bytes": REPORT.len(), "path": "alpha-L1.xml", "sha256": sha256(REPORT.as_bytes()), "store": "host-dir"}],
        "scope_identity": "0123456789abcdef",
    });
    let body = load_strict(observation.to_string().as_bytes(), usize::MAX).expect("loads");
    observation["observation_id"] = observation_identity(body.as_object().expect("object")).into();
    observation
}

fn collection_of(observations: Vec<Value>) -> Value {
    json!({"schema_version": 3, "environment": "macos-latest", "head": HEAD, "tree": TREE, "observations": observations})
}

fn collection(outcome: &str, run: &str) -> Vec<u8> {
    collection_of(vec![observation(outcome, run, 0)]).to_string().into_bytes()
}

/// How a record's report attachments name their blob.
#[derive(Clone, Copy, PartialEq)]
enum Report {
    /// The report's own bytes.
    Stored,
    /// A blob of other bytes, so the attachment differs from a stored one.
    Other,
}

const OTHER: &str = "<testsuites tests=\"11\"/>";

fn record_with(originals: &[Vec<u8>], report: Report) -> CellRecord {
    let mut groups = Vec::new();
    let mut attachments = Vec::new();
    for original in originals {
        let ids: Vec<String> = evidence_client::contracts::parse_collection(original, 1 << 20)
            .expect("valid")
            .observation_ids()
            .map(str::to_owned)
            .collect();
        let ids: Vec<&str> = ids.iter().map(String::as_str).collect();
        groups.push(CollectionGroup::from_original(original, &ids).expect("a group"));
        let content = match report {
            Report::Stored => REPORT,
            Report::Other => OTHER,
        };
        for id in ids {
            attachments.push(Attachment {
                observation_id: id.to_owned(),
                reference_kind: ReferenceKind::Report,
                original_reference: "alpha-L1.xml".to_owned(),
                original_digest: sha256(REPORT.as_bytes()),
                availability: Availability::Available(BlobRef::of(content.as_bytes())),
            });
        }
    }
    let header = CellRecordHeader {
        repository_id: RepositoryContext::rusty_biscuit().repository_id,
        scope: "main".to_owned(),
        cell: cell(),
        inputs: format!("tree-{TREE}"),
    };
    CellRecord::new(header, groups, Vec::new(), attachments).expect("a valid record")
}

fn record(originals: &[Vec<u8>]) -> CellRecord {
    record_with(originals, Report::Stored)
}

fn canonical(record: &CellRecord) -> String {
    record.to_canonical().expect("canonical")
}

fn revision_key(record: &CellRecord) -> ObjectKey {
    keys().revision(&Scope::Main, &cell(), &inputs(), &sha256(canonical(record).as_bytes())).expect("revision key")
}

/// A published revision and its index, as another writer leaves them.
fn published(record: &CellRecord) -> (String, Bytes, Bytes) {
    let text = canonical(record);
    let revision = revision_key(record);
    let index = CellIndex {
        revision: revision.0.strip_prefix("rb/").expect("segment").to_owned(),
        sha256: sha256(text.as_bytes()),
        bytes: text.len() as u64,
    };
    (revision.0, Bytes::from(text), Bytes::from(index.to_canonical().expect("index")))
}

fn publish(store: &MemoryStore, record: &CellRecord) {
    let (revision, text, index) = published(record);
    store.insert(&revision, text);
    store.insert(INDEX, index);
}

// --- Retained bytes -------------------------------------------------------------

struct Retained(Mutex<BTreeMap<String, (Bytes, u32)>>);

impl Retained {
    /// Both report contents, each readable any number of times.
    fn all() -> Self {
        Self::reads(u32::MAX)
    }

    /// Both report contents and the attempt-proof listing, each readable
    /// `reads` times.
    fn reads(reads: u32) -> Self {
        let blobs = [REPORT, OTHER, LISTING].map(|content| (sha256(content.as_bytes()), (Bytes::from(content), reads)));
        Self(Mutex::new(BTreeMap::from(blobs)))
    }

    fn none() -> Self {
        Self(Mutex::new(BTreeMap::new()))
    }
}

#[async_trait]
impl BlobSource for Retained {
    async fn blob(&self, sha256: &str) -> Result<Option<Bytes>, EvidenceError> {
        let mut blobs = self.0.lock().expect("lock");
        Ok(blobs.get_mut(sha256).filter(|(_, reads)| *reads > 0).map(|(bytes, reads)| {
            *reads -= 1;
            bytes.clone()
        }))
    }
}

fn append(store: &MemoryStore, record: &CellRecord) -> Result<AppendReceipt, EvidenceError> {
    append_with(store, record, &Retained::all())
}

fn append_with(store: &MemoryStore, record: &CellRecord, blobs: &Retained) -> Result<AppendReceipt, EvidenceError> {
    ready(append_record(store, &keys(), &Scope::Main, &inputs(), record, blobs))
}

/// The record the index names now.
fn indexed(store: &MemoryStore) -> CellRecord {
    let index = CellIndex::load(&store.bytes(INDEX).expect("an index")).expect("a valid index");
    let revision = store.bytes(&format!("rb/{}", index.revision)).expect("the named revision");
    index.verify(&revision).expect("the named bytes");
    CellRecord::load(&revision).expect("a valid revision")
}

fn observation_count(record: &CellRecord) -> usize {
    record.groups().iter().map(|group| group.observations().len()).sum()
}

fn writes(store: &MemoryStore, prefix: &str) -> usize {
    store
        .calls()
        .iter()
        .filter(|(op, key)| matches!(op, Op::PutCreate | Op::PutMatch) && key.starts_with(prefix))
        .count()
}

fn unavailable() -> EvidenceError {
    EvidenceError::Unavailable("connection reset".to_owned())
}

// --- First write, re-append, second producer -------------------------------------

#[test]
fn the_first_append_creates_blob_revision_and_index_in_order() {
    let store = MemoryStore::new();
    let first = record(&[collection("pass", "one")]);

    let receipt = append(&store, &first).expect("appended");

    assert_eq!(receipt.outcome, AppendOutcome::Created);
    assert_eq!(receipt.rounds, 1);
    assert_eq!(receipt.index, ObjectKey(INDEX.to_owned()));
    assert_ne!(receipt.revision, revision_key(&first));
    assert_eq!(keys().parse_revision(&receipt.revision).expect("attempt").1.len(), 32);
    assert!(receipt.restored.is_empty());
    assert_eq!(indexed(&store), first);
    let blob = format!("rb/{}", blob_key(&sha256(REPORT.as_bytes())));
    assert_eq!(store.bytes(&blob).expect("the blob"), REPORT.as_bytes());
    let order: Vec<(Op, String)> = store.calls();
    let expected = [
        (Op::PutCreate, blob.clone()),
        (Op::Get, INDEX.to_owned()),
        (Op::PutCreate, receipt.revision.0.clone()),
        (Op::PutCreate, INDEX.to_owned()),
        (Op::Head, blob),
    ];
    assert_eq!(order, expected);
    assert_eq!(receipt.etag, store.with(|objects| objects.etag(INDEX)).expect("an ETag"));
}

#[test]
fn an_identical_append_is_already_present_and_writes_no_revision_or_index() {
    let store = MemoryStore::new();
    let first = record(&[collection("pass", "one")]);
    let created = append(&store, &first).expect("appended");
    let before = (writes(&store, REVISIONS), writes(&store, INDEX));

    let again = append(&store, &first).expect("appended again");

    assert_eq!(again.outcome, AppendOutcome::AlreadyPresent);
    assert_eq!((again.revision, again.etag), (created.revision, created.etag));
    assert_eq!((writes(&store, REVISIONS), writes(&store, INDEX)), before);
}

#[test]
fn a_second_producer_merges_and_both_observations_survive() {
    let store = MemoryStore::new();
    let first = record(&[collection("pass", "one")]);
    let second = record(&[collection("fail", "two")]);
    let previous = append(&store, &first).expect("first");

    let receipt = append(&store, &second).expect("second");

    assert_eq!(receipt.outcome, AppendOutcome::Merged);
    let merged = first.merge(&second).expect("mergeable");
    assert_ne!(receipt.revision, previous.revision);
    assert_ne!(receipt.revision, revision_key(&merged));
    assert_eq!(indexed(&store), merged);
    assert_eq!(observation_count(&indexed(&store)), 2);
    assert!(store.bytes(&previous.revision.0).is_some(), "the old revision stays until cleanup");
    assert_eq!(store.count(Op::PutMatch), 1);
}

#[test]
fn append_writes_the_attempt_key_and_exact_index_etag_over_s3() {
    let fake = S3Fake::start();
    let store = R2Store::with_options(
        &R2Settings {
            endpoint: fake.endpoint(),
            bucket: "evidence".to_owned(),
            access_key_id: "AKIDTEST".to_owned(),
            secret_access_key: "loopback".to_owned(),
        },
        R2Options { allow_http: true, ..R2Options::default() },
    ).expect("S3 client");
    let first = record(&[collection("pass", "one")]);
    let (historic_key, historic, index) = published(&first);
    fake.reply([
        Reply::put("\"blob\""),
        Reply::object("\"multipart-7\"", index.to_vec()),
        Reply::object("\"historic\"", historic.to_vec()),
        Reply::put("\"revision\""),
        Reply::put("\"next-index\""),
        Reply::head("\"blob\"", REPORT.len() as u64),
    ]);
    let second = record(&[collection("fail", "two")]);
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().expect("runtime");
    let receipt = runtime.block_on(append_record(
        &store, &keys(), &Scope::Main, &inputs(), &second, &Retained::all(),
    )).expect("append over S3");

    let requests = fake.requests();
    assert_eq!(requests.len(), 6);
    assert!(requests[2].path.ends_with(&historic_key));
    assert_eq!(requests[3].header("if-none-match"), Some("*"));
    assert!(requests[3].path.ends_with(&receipt.revision.0));
    assert_eq!(requests[4].header("if-match"), Some("\"multipart-7\""));
    let next = CellIndex::load(&requests[4].body).expect("published binding");
    assert_eq!(next.schema_version(), 2);
    assert_eq!(format!("rb/{}", next.revision), receipt.revision.0);
    next.verify(&requests[3].body).expect("binding matches the body");
    assert_eq!(CellRecord::load(&requests[3].body).expect("record"), first.merge(&second).expect("merge"));
    assert_eq!(receipt.etag.0, "\"next-index\"");
}

// --- Conflicts --------------------------------------------------------------------

#[test]
fn the_same_collection_with_different_original_bytes_is_integrity() {
    let store = MemoryStore::new();
    let compact = collection("pass", "one");
    let value: Value = serde_json::from_slice(&compact).expect("json");
    let pretty = serde_json::to_vec_pretty(&value).expect("pretty");
    append(&store, &record(&[compact])).expect("first");
    let index = store.bytes(INDEX);

    let error = append(&store, &record(&[pretty])).expect_err("conflict");

    assert!(matches!(&error, EvidenceError::Integrity(reason) if reason.contains("conflict")), "{error}");
    assert_eq!(store.bytes(INDEX), index);
}

#[test]
fn a_different_attachment_under_an_existing_observation_is_integrity() {
    let store = MemoryStore::new();
    let original = collection("pass", "one");
    append(&store, &record(std::slice::from_ref(&original))).expect("first");
    let index = store.bytes(INDEX);

    let error = append(&store, &record_with(&[original], Report::Other)).expect_err("conflict");

    assert!(matches!(&error, EvidenceError::Integrity(reason) if reason.contains("conflict")), "{error}");
    assert_eq!(store.bytes(INDEX), index);
    assert_eq!(store.count(Op::PutMatch), 0);
}

#[test]
fn different_bytes_under_the_merged_revision_key_are_integrity() {
    let store = MemoryStore::new();
    let first = record(&[collection("pass", "one")]);
    let second = record(&[collection("fail", "two")]);
    append(&store, &first).expect("first");
    store.hook_key(Op::PutCreate, REVISIONS, 1, |key, objects| {
        objects.insert(key, "not the revision");
        None
    });
    let index = store.bytes(INDEX);

    let error = append(&store, &second).expect_err("collision");

    assert!(matches!(&error, EvidenceError::Integrity(reason) if reason.contains("different bytes")), "{error}");
    assert_eq!(store.bytes(INDEX), index);
}

#[test]
fn a_stored_blob_with_other_bytes_is_integrity_and_nothing_is_indexed() {
    let store = MemoryStore::new();
    store.insert(&format!("rb/{}", blob_key(&sha256(REPORT.as_bytes()))), "tampered");

    let error = append(&store, &record(&[collection("pass", "one")])).expect_err("tampered blob");

    assert!(matches!(&error, EvidenceError::Integrity(reason) if reason.contains("are not blob")), "{error}");
    assert!(store.bytes(INDEX).is_none());
    assert_eq!(writes(&store, REVISIONS), 0);
}

#[test]
fn an_existing_identical_blob_is_accepted_after_one_streamed_check() {
    let store = MemoryStore::new();
    let blob = format!("rb/{}", blob_key(&sha256(REPORT.as_bytes())));
    store.insert(&blob, REPORT);

    let receipt = append(&store, &record(&[collection("pass", "one")])).expect("appended");

    assert_eq!(receipt.outcome, AppendOutcome::Created);
    let reads = store.calls().into_iter().filter(|(op, key)| *op == Op::Get && *key == blob).count();
    assert_eq!(reads, 1);
}

// --- Races and lost responses -------------------------------------------------------

#[test]
fn losing_the_index_race_rereads_and_keeps_the_other_append() {
    let store = MemoryStore::new();
    let first = record(&[collection("pass", "one")]);
    let theirs = record(&[collection("fail", "theirs")]);
    let ours = record(&[collection("fail", "ours")]);
    publish(&store, &first);
    let (revision, text, index) = published(&first.merge(&theirs).expect("mergeable"));
    store.hook(Op::PutMatch, INDEX, 1, move |objects| {
        objects.insert(&revision, text.clone());
        objects.insert(INDEX, index.clone());
        None
    });

    let receipt = append(&store, &ours).expect("appended");

    assert_eq!(receipt.outcome, AppendOutcome::Merged);
    assert_eq!(receipt.rounds, 2);
    let now = indexed(&store);
    assert_eq!(observation_count(&now), 3, "neither append is lost");
    assert_eq!(now, first.merge(&theirs).and_then(|both| both.merge(&ours)).expect("mergeable"));
}

#[test]
fn contention_past_the_round_limit_is_unavailable() {
    let store = MemoryStore::new();
    let first = record(&[collection("pass", "one")]);
    publish(&store, &first);
    let (_, _, index) = published(&first);
    store.hook(Op::PutMatch, INDEX, APPEND_ROUNDS, move |objects| {
        objects.insert(INDEX, index.clone());
        None
    });

    let error = append(&store, &record(&[collection("fail", "two")])).expect_err("contended");

    assert!(matches!(&error, EvidenceError::Unavailable(reason) if reason.contains("5 append rounds")), "{error}");
    assert_eq!(store.count(Op::PutMatch), APPEND_ROUNDS as usize);
    assert_eq!(indexed(&store), first);
}

#[test]
fn a_lost_index_response_is_reconciled_without_a_second_write() {
    let store = MemoryStore::new();
    let first = record(&[collection("pass", "one")]);
    let second = record(&[collection("fail", "two")]);
    append(&store, &first).expect("first");
    store.hook(Op::PutMatch, INDEX, 1, |_| Some(Fault::LoseResponse(unavailable())));

    let receipt = append(&store, &second).expect("reconciled");

    assert_eq!(receipt.outcome, AppendOutcome::Merged);
    assert_eq!(receipt.rounds, 1);
    assert_eq!(store.count(Op::PutMatch), 1, "the committed write is not repeated");
    assert_eq!(indexed(&store), first.merge(&second).expect("mergeable"));
    assert_eq!(receipt.etag, store.with(|objects| objects.etag(INDEX)).expect("an ETag"));
}

#[test]
fn a_lost_first_index_response_is_reconciled_too() {
    let store = MemoryStore::new();
    let first = record(&[collection("pass", "one")]);
    store.hook(Op::PutCreate, INDEX, 1, |_| Some(Fault::LoseResponse(unavailable())));

    let receipt = append(&store, &first).expect("reconciled");

    assert_eq!(receipt.outcome, AppendOutcome::Created);
    assert_eq!(writes(&store, INDEX), 1);
    assert_eq!(indexed(&store), first);
}

#[test]
fn an_index_write_that_never_committed_is_retried_conditionally() {
    let store = MemoryStore::new();
    let first = record(&[collection("pass", "one")]);
    let second = record(&[collection("fail", "two")]);
    append(&store, &first).expect("first");
    store.hook(Op::PutMatch, INDEX, 1, |_| Some(Fault::Fail(unavailable())));

    let receipt = append(&store, &second).expect("retried");

    assert_eq!(receipt.rounds, 2);
    assert_eq!(store.count(Op::PutMatch), 2);
    assert_eq!(store.count(Op::PutCreate) - writes(&store, BLOBS) - writes(&store, REVISIONS), 1, "only the first append created the index");
    assert_eq!(indexed(&store), first.merge(&second).expect("mergeable"));
}

#[test]
fn a_lost_revision_response_reconciles_only_the_current_attempt() {
    let store = MemoryStore::new();
    let first = record(&[collection("pass", "one")]);
    store.hook(Op::PutCreate, REVISIONS, 1, |_| Some(Fault::LoseResponse(unavailable())));

    let receipt = append(&store, &first).expect("appended");

    assert_ne!(receipt.revision, revision_key(&first));
    assert_eq!(keys().parse_revision(&receipt.revision).expect("attempt").1.len(), 32);
    assert_eq!(writes(&store, REVISIONS), 1, "the revision is written once");
    assert_eq!(indexed(&store), first);
}

#[test]
fn a_retry_after_a_crash_before_indexing_creates_a_new_attempt() {
    let store = MemoryStore::new();
    let first = record(&[collection("pass", "one")]);
    store.hook(Op::PutCreate, INDEX, 1, |_| Some(Fault::Fail(EvidenceError::Unauthorized("token revoked".into()))));
    append(&store, &first).expect_err("the first attempt stops before the index");

    let receipt = append(&store, &first).expect("the retry completes");

    assert_eq!(receipt.outcome, AppendOutcome::Created);
    let revisions: Vec<String> = store.keys().into_iter().filter(|key| key.starts_with(REVISIONS)).collect();
    assert_eq!(revisions.len(), 2);
    assert!(revisions.contains(&receipt.revision.0));
    assert!(revisions.iter().all(|key| store.bytes(key).expect("revision") == canonical(&first)));
    assert_eq!(indexed(&store), first);
}

struct AttemptClock(AtomicU64);

impl Clock for AttemptClock {
    fn now(&self) -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_secs(self.0.load(Ordering::Relaxed))
    }
}

#[test]
fn an_expired_revision_is_never_indexed_even_when_its_bytes_match() {
    let store = MemoryStore::new();
    let first = record(&[collection("pass", "one")]);
    let clock = Arc::new(AttemptClock(AtomicU64::new(1)));
    store.hook(Op::PutCreate, REVISIONS, 1, {
        let clock = clock.clone();
        move |_| {
            clock.0.fetch_add(3600, Ordering::Relaxed);
            None
        }
    });

    let receipt = ready(append_record_with_clock(
        &store, &keys(), &Scope::Main, &inputs(), &first, &Retained::all(), clock.as_ref(),
    )).expect("fresh attempt");

    assert_eq!(receipt.rounds, 2);
    let creates: Vec<_> = store.calls().into_iter()
        .filter(|(op, key)| *op == Op::PutCreate && key.starts_with(REVISIONS))
        .collect();
    assert_eq!(creates.len(), 2);
    assert_ne!(creates[0].1, creates[1].1);
    assert_eq!(creates[1].1, receipt.revision.0);
    assert_eq!(store.bytes(&creates[0].1), store.bytes(&creates[1].1));
    assert_eq!(writes(&store, INDEX), 1);
    assert_eq!(indexed(&store), first);
}

#[test]
fn replay_of_an_indexed_historical_revision_does_not_republish_its_key() {
    let store = MemoryStore::new();
    let first = record(&[collection("pass", "one")]);
    publish(&store, &first);
    let original = store.bytes(INDEX).expect("historic index");
    let receipt = append(&store, &first).expect("reconciles historic index");
    assert_eq!(receipt.outcome, AppendOutcome::AlreadyPresent);
    assert_eq!(receipt.revision, revision_key(&first));
    assert_eq!(store.bytes(INDEX), Some(original));
    assert_eq!(writes(&store, REVISIONS), 0);
    assert_eq!(writes(&store, INDEX), 0);
}

// --- Limits and blobs -----------------------------------------------------------------

/// A collection of `count` observations of about 2 KiB each.
fn big_collection(run: &str, count: usize) -> Vec<u8> {
    let mut observations: Vec<Value> =
        (0..count).map(|index| observation("fail", &format!("{run}-{index}"), 1600)).collect();
    observations.sort_by(|left, right| left["observation_id"].as_str().cmp(&right["observation_id"].as_str()));
    collection_of(observations).to_string().into_bytes()
}

#[test]
fn a_merge_over_the_revision_limit_fails_before_the_index_is_replaced() {
    let store = MemoryStore::new();
    let first = record(&[big_collection("one", 60)]);
    let second = record(&[big_collection("two", 60)]);
    assert!(canonical(&first).len() < RECORD_SIZE_LIMIT && canonical(&second).len() < RECORD_SIZE_LIMIT);
    append(&store, &first).expect("first");
    let index = store.bytes(INDEX);
    let revisions = writes(&store, REVISIONS);

    let error = append(&store, &second).expect_err("too large");

    assert!(matches!(&error, EvidenceError::RecordFull { reason, .. } if reason.contains("record-too-large")), "{error}");
    assert_eq!(store.bytes(INDEX), index);
    assert_eq!(writes(&store, REVISIONS), revisions, "no oversized revision is written");
    assert_eq!(store.count(Op::PutMatch), 0);
}

#[test]
fn a_blob_deleted_after_the_index_write_is_restored() {
    let store = MemoryStore::new();
    let blob = format!("rb/{}", blob_key(&sha256(REPORT.as_bytes())));
    let deleted = blob.clone();
    store.hook(Op::PutCreate, INDEX, 1, move |objects| {
        objects.remove(&deleted);
        None
    });

    let receipt = append(&store, &record(&[collection("pass", "one")])).expect("appended");

    assert_eq!(receipt.restored, [sha256(REPORT.as_bytes())]);
    assert_eq!(store.bytes(&blob).expect("restored"), REPORT.as_bytes());
}

#[test]
fn a_vanished_blob_without_retained_bytes_is_missing_and_the_index_stays() {
    let store = MemoryStore::new();
    let blob = format!("rb/{}", blob_key(&sha256(REPORT.as_bytes())));
    store.hook(Op::PutCreate, INDEX, 1, move |objects| {
        objects.remove(&blob);
        None
    });

    let error = append_with(&store, &record(&[collection("pass", "one")]), &Retained::reads(1)).expect_err("unrestorable");

    assert!(matches!(&error, EvidenceError::Missing(reason) if reason.contains("no retained bytes")), "{error}");
    assert!(store.bytes(INDEX).is_some(), "the index is published and stays");
}

#[test]
fn a_cited_blob_without_retained_bytes_is_invalid_input_and_nothing_is_written() {
    let store = MemoryStore::new();

    let error = append_with(&store, &record(&[collection("pass", "one")]), &Retained::none()).expect_err("no bytes");

    assert!(matches!(error, EvidenceError::InvalidInput(_)), "{error}");
    assert!(store.keys().is_empty());
}

#[test]
fn a_record_for_another_scope_is_invalid_input() {
    let store = MemoryStore::new();

    let error = ready(append_record(
        &store,
        &keys(),
        &Scope::PullRequest(7),
        &inputs(),
        &record(&[collection("pass", "one")]),
        &Retained::all(),
    ))
    .expect_err("wrong scope");

    assert!(matches!(error, EvidenceError::InvalidInput(_)), "{error}");
    assert!(store.calls().is_empty());
}

// --- Distinct errors -----------------------------------------------------------------

#[test]
fn store_errors_on_the_index_read_propagate_as_they_are() {
    type Case = (fn() -> EvidenceError, fn(&EvidenceError) -> bool);
    let cases: [Case; 2] = [
        (|| EvidenceError::Unauthorized("bad token".into()), |error| matches!(error, EvidenceError::Unauthorized(_))),
        (unavailable, |error| matches!(error, EvidenceError::Unavailable(_))),
    ];
    for (make, expected) in cases {
        let store = MemoryStore::new();
        store.hook(Op::Get, INDEX, 1, move |_| Some(Fault::Fail(make())));

        let error = append(&store, &record(&[collection("pass", "one")])).expect_err("refused");

        assert!(expected(&error), "{error}");
        assert!(store.bytes(INDEX).is_none());
    }
}

#[test]
fn an_unreadable_stored_index_is_malformed() {
    let store = MemoryStore::new();
    store.insert(INDEX, "{not json");

    let error = append(&store, &record(&[collection("pass", "one")])).expect_err("malformed");

    assert!(matches!(&error, EvidenceError::Malformed { key, .. } if key == INDEX), "{error}");
    assert_eq!(store.bytes(INDEX).expect("kept"), "{not json".as_bytes());
}

#[test]
fn an_index_cannot_read_a_valid_attempt_key_for_another_cell() {
    let store = MemoryStore::new();
    let first = record(&[collection("pass", "one")]);
    let written = append(&store, &first).expect("published");
    let mut index = CellIndex::load(&store.bytes(INDEX).expect("index")).expect("valid");
    index.revision = index.revision.replace("/alpha/", "/bravo/");
    let another_cell = format!("rb/{}", index.revision);
    store.insert(&another_cell, store.bytes(&written.revision.0).expect("same revision bytes"));
    store.insert(INDEX, index.to_canonical().expect("shaped index"));

    let error = ready(evidence_client::recording::read_record(
        &store, &keys(), &Scope::Main, &cell(), &inputs(),
    )).expect_err("cross-cell citation");

    assert!(matches!(error, EvidenceError::Malformed { key, .. } if key == INDEX));
    assert!(!store.calls().iter().any(|(op, key)| *op == Op::Get && key == &another_cell));
}

#[test]
fn a_stored_index_of_another_generation_is_incompatible() {
    let store = MemoryStore::new();
    let first = record(&[collection("pass", "one")]);
    let text = canonical(&first);
    let index = json!({
        "kind": "cell_index", "schema_version": 3,
        "revision": revision_key(&first).0.strip_prefix("rb/").expect("segment"),
        "sha256": sha256(text.as_bytes()), "bytes": text.len(),
    });
    store.insert(INDEX, index.to_string());

    let error = append(&store, &record(&[collection("fail", "two")])).expect_err("incompatible");

    assert!(matches!(&error, EvidenceError::IncompatibleVersion { kind, found, .. } if kind == "cell_index" && found == "3"), "{error}");
}

#[test]
fn an_index_naming_an_absent_revision_is_malformed() {
    let store = MemoryStore::new();
    let (_, _, index) = published(&record(&[collection("pass", "one")]));
    store.insert(INDEX, index);

    let error = append(&store, &record(&[collection("fail", "two")])).expect_err("dangling");

    assert!(matches!(&error, EvidenceError::Malformed { reason, .. } if reason.contains("absent")), "{error}");
}

// --- Cell-record generations -----------------------------------------------------------

/// `record` at version 2, proving its first observation.
fn proven_first(record: &CellRecord) -> CellRecord {
    let id = record.groups()[0].observations()[0].id().to_owned();
    proven(record, &[id.as_str()])
}

fn append_as(store: &MemoryStore, record: &CellRecord, generation: u32) -> Result<AppendReceipt, EvidenceError> {
    ready(append_record_within(store, &keys(), &Scope::Main, &inputs(), record, &Retained::all(), &SystemClock, generation))
}

#[test]
fn a_v1_append_that_loses_the_race_to_a_v2_record_keeps_its_proof() {
    let store = MemoryStore::new();
    let first = record(&[collection("pass", "one")]);
    let theirs = proven_first(&record(&[collection("fail", "theirs")]));
    let ours = record(&[collection("fail", "ours")]);
    publish(&store, &first);
    let raced = first.merge(&theirs).expect("mergeable");
    assert_eq!(raced.generation(), 2);
    let (revision, text, index) = published(&raced);
    store.hook(Op::PutMatch, INDEX, 1, move |objects| {
        objects.insert(&revision, text.clone());
        objects.insert(INDEX, index.clone());
        None
    });

    let receipt = append(&store, &ours).expect("appended");

    assert_eq!((receipt.outcome, receipt.rounds), (AppendOutcome::Merged, 2));
    let now = indexed(&store);
    assert_eq!(now.generation(), 2, "the merge keeps the higher generation");
    assert_eq!(now.attempt_proofs(), theirs.attempt_proofs(), "the other writer's proof survives");
    assert_eq!(observation_count(&now), 3);
    assert!(store.bytes(&keys().blob(&listing_blob().sha256).expect("blob key").0).is_some(), "the proof's member blob is stored");
}

#[test]
fn a_v1_only_writer_refuses_an_indexed_v2_record_and_leaves_it() {
    let store = MemoryStore::new();
    let existing = proven_first(&record(&[collection("pass", "one")]));
    publish(&store, &existing);
    let index = store.bytes(INDEX);

    let error = append_as(&store, &record(&[collection("fail", "ours")]), 1).expect_err("refused");

    assert!(
        matches!(&error, EvidenceError::IncompatibleVersion { kind, found, supported } if (kind.as_str(), found.as_str(), supported.as_str()) == ("cell_record", "2", "1")),
        "{error}"
    );
    assert_eq!(store.bytes(INDEX), index);
    assert_eq!(writes(&store, REVISIONS), 0, "nothing is written past the blobs");
    assert_eq!(indexed(&store), existing);
}

#[test]
fn a_v1_only_writer_refuses_a_v2_record_installed_by_a_lost_race() {
    let store = MemoryStore::new();
    let first = record(&[collection("pass", "one")]);
    publish(&store, &first);
    let raced = first.merge(&proven_first(&record(&[collection("fail", "theirs")]))).expect("mergeable");
    let (revision, text, index) = published(&raced);
    store.hook(Op::PutMatch, INDEX, 1, move |objects| {
        objects.insert(&revision, text.clone());
        objects.insert(INDEX, index.clone());
        None
    });

    let error = append_as(&store, &record(&[collection("fail", "ours")]), 1).expect_err("refused after the reread");

    assert!(matches!(error, EvidenceError::IncompatibleVersion { .. }), "{error}");
    assert_eq!(indexed(&store), raced, "the version-2 record is never replaced");
    assert_eq!(store.count(Op::PutMatch), 1, "the lost race was the only index write");
}

#[test]
fn a_v1_only_writer_refuses_to_write_a_v2_record() {
    let store = MemoryStore::new();

    let error = append_as(&store, &proven_first(&record(&[collection("pass", "one")])), 1).expect_err("refused");

    assert!(matches!(error, EvidenceError::InvalidInput(_)), "{error}");
    assert!(store.calls().is_empty(), "nothing is read or written");
}

#[test]
fn a_v2_merge_over_the_revision_limit_keeps_the_existing_record() {
    let store = MemoryStore::new();
    let first = record(&[big_collection("one", 60)]);
    let second = proven_first(&record(&[big_collection("two", 60)]));
    assert!(canonical(&second).len() < RECORD_SIZE_LIMIT);
    append(&store, &first).expect("first");
    let index = store.bytes(INDEX);
    let revisions = writes(&store, REVISIONS);

    let error = append(&store, &second).expect_err("too large");

    assert!(matches!(&error, EvidenceError::RecordFull { reason, .. } if reason.contains("record-too-large")), "{error}");
    assert_eq!(store.bytes(INDEX), index, "the existing record stays indexed");
    assert_eq!(writes(&store, REVISIONS), revisions);
    assert_eq!(indexed(&store).generation(), 1);
}
