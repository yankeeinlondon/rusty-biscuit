//! One admitted attempt's run records in the bucket: stored immutably by
//! protected ingestion, and read back with every digest and binding
//! verified. The layout, write order, and request costs are in
//! `evidence-client/docs/storage.md` ("Run records").
//!
//! Every write is create-only and compares bytes on an existing key, so an
//! identical replay succeeds and different bytes fail visibly. The
//! admitted-commit index entry `started.json` is written after the
//! admission validates and before any member; `ref.json` is written last,
//! only over a finished, validated set. A replay of the same attempt fills
//! what an interrupted ingestion left missing and then writes the
//! reference.

use std::collections::BTreeMap;

use bytes::Bytes;

use crate::canonical::load_strict;
use crate::contracts::Document;
use crate::error::EvidenceError;
use crate::git_inputs::{GitObjects, ObjectId};
use crate::hosted::{self, IngestFailure, RunArtifacts};
use crate::keys::{Keys, RepositoryContext};
use crate::qualification::PLAN_SIZE_LIMIT;
use crate::retention::scan::{list_all, put_content_named};
use crate::storage::plans::{get_plan, put_plan};
use crate::storage::{ObjectKey, ObjectStore};

use super::contracts::{
    AttemptBinding, MANIFEST_MEMBER, MemberReceipt, PostMergeRecord, RECEIPT_MEMBERS, RECORD_ARTIFACT, RECORD_MEMBER,
    REFERENCE_MEMBER, RunRecordManifest, RunRecordReceipt, RunRecordReference, RunRecordStart, START_MEMBER,
    StoredMember,
};
use super::{
    ADMISSION_MEMBER, Admission, AdmissionRead, Producer, Selection, VerifiedAdmission, admission_member,
    attempt_facts, list_attempt_jobs, select_artifact, verify_admission,
};

/// The display name of `ci.yml`'s `post-merge-record` job, which uploads
/// `ci-post-merge-record-<attempt>`.
pub const RECORD_JOB: &str = "Record post-merge observations (advisory)";

// --- inputs and outcome ------------------------------------------------------

/// One member as the source attempt offers it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MemberSource {
    Bytes(Vec<u8>),
    /// The attempt has none to offer: no artifact, an expired one, or no
    /// such member in it.
    Missing(String),
    /// It could not be read now; a replay may read it.
    Unavailable(String),
}

/// The attempt's admission as ingestion found it.
#[derive(Debug, Clone)]
pub enum AdmissionSource {
    /// The exact `admission.json` bytes and their verification against
    /// GitHub and `main`.
    Verified { bytes: Vec<u8>, admission: VerifiedAdmission },
    /// The attempt admitted nothing: no index entry is written.
    NotAdmitted(String),
    /// An admission exists but does not verify.
    Refused(String),
    /// GitHub or the local objects could not be read.
    Unavailable(String),
}

/// What ingestion read of one attempt, before anything is stored.
#[derive(Debug, Clone)]
pub struct AttemptSource {
    pub run_id: u64,
    /// The attempt being stored; its admission may be an earlier attempt's
    /// retained one.
    pub attempt: u64,
    pub admission: AdmissionSource,
    /// `post-merge-record.json`, version 1 or 2.
    pub record: MemberSource,
    /// The resolved-plan member exactly as uploaded, already validated as a
    /// plan; stored only when the record cites its SHA-256.
    pub plan: MemberSource,
}

/// What [`store_attempt`] did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoreOutcome {
    pub receipt: RunRecordReceipt,
    /// Bucket operations that failed, including conflicting bytes. Empty
    /// when every member that is missing is missing from the source.
    pub store_failures: Vec<String>,
}

// --- the receipt -------------------------------------------------------------

struct Receipt {
    run_id: u64,
    attempt: u64,
    repository_id: u64,
    members: BTreeMap<&'static str, MemberReceipt>,
    reasons: Vec<String>,
    failures: Vec<String>,
}

impl Receipt {
    fn new(keys: &Keys, run_id: u64, attempt: u64) -> Self {
        Self { run_id, attempt, repository_id: keys.repository_id, members: BTreeMap::new(), reasons: Vec::new(), failures: Vec::new() }
    }

    fn set(&mut self, member: &'static str, state: &str, sha256: Option<String>, reason: Option<String>) {
        let entry = MemberReceipt { member: member.to_owned(), state: state.to_owned(), sha256, reason };
        self.members.insert(member, entry);
    }

    fn stored(&mut self, member: &'static str, sha256: String) {
        self.set(member, "stored", Some(sha256), None);
    }

    fn not_stored(&mut self, member: &'static str, state: &str, reason: impl Into<String>) {
        self.set(member, state, None, Some(reason.into()));
    }

    /// Records a failed bucket write of `member`: conflicting bytes make it
    /// `invalid`, anything else `unavailable`.
    fn write_failed(&mut self, member: &'static str, key: &ObjectKey, error: &EvidenceError) {
        let state = if matches!(error, EvidenceError::Integrity(_)) { "invalid" } else { "unavailable" };
        let reason = format!("{}: {error}", key.0);
        self.failures.push(reason.clone());
        self.not_stored(member, state, reason);
    }

    fn is(&self, member: &str, states: &[&str]) -> bool {
        self.members.get(member).is_some_and(|entry| states.contains(&entry.state.as_str()))
    }

    fn finish(mut self, state: Option<&str>, admitted_head: Option<String>) -> StoreOutcome {
        for member in RECEIPT_MEMBERS {
            if !self.members.contains_key(member) {
                self.not_stored(member, "missing", "not written: the attempt was not stored");
            }
        }
        let complete = self.members.values().all(|entry| matches!(entry.state.as_str(), "stored" | "absent"));
        let state = state.unwrap_or(if complete { "complete" } else { "incomplete" });
        self.reasons.extend(self.failures.iter().cloned());
        let members = RECEIPT_MEMBERS.iter().filter_map(|member| self.members.remove(member)).collect();
        StoreOutcome {
            receipt: RunRecordReceipt {
                repository_id: self.repository_id,
                run_id: self.run_id,
                attempt: self.attempt,
                state: state.to_owned(),
                admitted_head,
                members,
                reasons: self.reasons,
            },
            store_failures: self.failures,
        }
    }

    /// An attempt nothing of which is stored: `not-admitted` or `refused`.
    fn unstored(mut self, state: &str, admission_state: &str, reason: String) -> StoreOutcome {
        self.not_stored("admission", admission_state, reason.clone());
        self.reasons.push(reason);
        self.finish(Some(state), None)
    }
}

// --- validation ----------------------------------------------------------------

/// The admission `bytes` hold, when it is the verified one and belongs to
/// this repository, run, and an attempt no later than the stored one.
fn check_admission(keys: &Keys, source: &AttemptSource, bytes: &[u8], verified: &VerifiedAdmission) -> Result<Admission, String> {
    let admission = Admission::parse(bytes, ADMISSION_MEMBER)?;
    if admission != verified.admission {
        return Err(format!("{ADMISSION_MEMBER}: the bytes are not the verified admission"));
    }
    if admission.repository_id != keys.repository_id {
        return Err(format!(
            "{ADMISSION_MEMBER}: names repository {}, not this repository {}",
            admission.repository_id, keys.repository_id
        ));
    }
    if admission.run_id != source.run_id || admission.attempt > source.attempt {
        return Err(format!(
            "{ADMISSION_MEMBER}: belongs to run {} attempt {}, not run {} at or before attempt {}",
            admission.run_id, admission.attempt, source.run_id, source.attempt
        ));
    }
    Ok(admission)
}

/// Whether `record` is the record of attempt `attempt` of the request
/// `admission` admitted.
///
/// # Errors
///
/// The first disagreement.
pub fn record_agrees(record: &PostMergeRecord, admission: &Admission, attempt: u64) -> Result<(), String> {
    let claimed = &record.admission;
    let checks: [(&str, String, String); 8] = [
        ("repository", claimed.repository.clone(), admission.repository.clone()),
        ("admission run", claimed.run_id.to_string(), admission.run_id.to_string()),
        ("GitHub run", record.github.run_id.to_string(), admission.run_id.to_string()),
        ("GitHub attempt", record.github.attempt.to_string(), attempt.to_string()),
        ("admission attempt", claimed.source_attempt.to_string(), admission.attempt.to_string()),
        ("mode", claimed.mode.as_str().to_owned(), admission.mode.as_str().to_owned()),
        ("triggering head", claimed.triggering_head.clone(), admission.triggering_head.clone()),
        ("admitted head", claimed.admitted_head.clone(), admission.admitted_head.clone()),
    ];
    for (what, found, expected) in checks {
        if found != expected {
            return Err(format!("{RECORD_MEMBER}: its {what} is {found}, but the stored attempt's is {expected}"));
        }
    }
    Ok(())
}

/// A member checked before anything is written.
enum Checked<T> {
    /// Valid; `true` when it came from the bucket rather than the source.
    Valid(T, bool),
    Invalid(String),
    Missing(String),
    Unavailable(String),
}

/// The plan's `head`, which must be the admitted head.
fn plan_head(bytes: &[u8]) -> Option<String> {
    let plan = load_strict(bytes, PLAN_SIZE_LIMIT).ok()?;
    plan.as_object()?.get("head")?.as_str().map(str::to_owned)
}

/// The bytes at `key` up to `limit`: `None` when absent, `Some(Err)` when
/// oversized.
async fn get_bounded(store: &dyn ObjectStore, key: &ObjectKey, limit: usize) -> Result<Option<Result<Vec<u8>, String>>, EvidenceError> {
    let Some(body) = store.get(key, limit as u64).await? else { return Ok(None) };
    match body.bytes().await {
        Ok(bytes) => Ok(Some(Ok(bytes.to_vec()))),
        Err(EvidenceError::Malformed { reason, .. }) => Ok(Some(Err(format!("{}: {reason}", key.0)))),
        Err(error) => Err(error),
    }
}

/// The record from the source, or, on a replay whose source no longer has
/// it, the copy an earlier ingestion stored.
async fn checked_record(
    store: &dyn ObjectStore, key: &ObjectKey, source: &MemberSource, admission: &Admission, attempt: u64, failures: &mut Vec<String>,
) -> Checked<(Vec<u8>, PostMergeRecord)> {
    let validate = |bytes: Vec<u8>, stored: bool| {
        let record = match PostMergeRecord::parse(&bytes, RECORD_MEMBER) {
            Ok(record) => record,
            Err(reason) => return Checked::Invalid(reason),
        };
        match record_agrees(&record, admission, attempt) {
            Ok(()) => Checked::Valid((bytes, record), stored),
            Err(reason) => Checked::Invalid(reason),
        }
    };
    let absent = match source {
        MemberSource::Bytes(bytes) => return validate(bytes.clone(), false),
        MemberSource::Missing(reason) => Checked::Missing(reason.clone()),
        MemberSource::Unavailable(reason) => Checked::Unavailable(reason.clone()),
    };
    match get_bounded(store, key, PostMergeRecord::MAX_BYTES).await {
        Ok(Some(Ok(bytes))) => validate(bytes, true),
        Ok(Some(Err(reason))) => Checked::Invalid(reason),
        Ok(None) => absent,
        Err(error) => {
            let reason = format!("{}: {error}", key.0);
            failures.push(reason.clone());
            Checked::Unavailable(reason)
        }
    }
}

/// The plan `cited` names, from the source or, on a replay, from the plan
/// store.
async fn checked_plan(
    store: &dyn ObjectStore, keys: &Keys, cited: &str, source: &MemberSource, admitted_head: &str, failures: &mut Vec<String>,
) -> Checked<Vec<u8>> {
    let absent = match source {
        MemberSource::Bytes(bytes) => {
            let digest = biscuit_hash::sha256_hash_bytes(bytes);
            if digest != cited {
                return Checked::Invalid(format!("the run's plan is {digest}, but the record cites {cited}"));
            }
            return match plan_head(bytes) {
                Some(head) if head == admitted_head => Checked::Valid(bytes.clone(), false),
                Some(head) => Checked::Invalid(format!("the plan tests {head}, but the request admitted {admitted_head}")),
                None => Checked::Invalid("the plan names no head".to_owned()),
            };
        }
        MemberSource::Missing(reason) => Checked::Missing(reason.clone()),
        MemberSource::Unavailable(reason) => Checked::Unavailable(reason.clone()),
    };
    match get_plan(store, keys, cited).await {
        Ok(Some(bytes)) => Checked::Valid(bytes, true),
        Ok(None) => absent,
        Err(EvidenceError::Integrity(reason)) => Checked::Invalid(reason),
        Err(error) => {
            let reason = format!("plan {cited}: {error}");
            failures.push(reason.clone());
            Checked::Unavailable(reason)
        }
    }
}

// --- storing -------------------------------------------------------------------

/// Writes `bytes` create-only at `key`, recording the member's state.
async fn put(store: &dyn ObjectStore, receipt: &mut Receipt, member: &'static str, key: &ObjectKey, bytes: &[u8], limit: usize) -> bool {
    match put_content_named(store, key, Bytes::copy_from_slice(bytes), limit).await {
        Ok(_) => {
            receipt.stored(member, biscuit_hash::sha256_hash_bytes(bytes));
            true
        }
        Err(error) => {
            receipt.write_failed(member, key, &error);
            false
        }
    }
}

fn canonical_bytes<T: Document>(document: &T) -> Result<Vec<u8>, String> {
    document.to_canonical().map(String::into_bytes).map_err(|error| format!("{}: {error}", T::KIND))
}

/// Stores one admitted attempt and reports what is stored.
///
/// Order: the admission is validated; the start marker is written; then the
/// admission, the record, and the plan the record cites (even for a failed
/// run); then the manifest, and last the reference, only once every member
/// is stored (or the plan is absent because the record says why there is
/// none). A member that is missing or invalid leaves the set unfinished
/// with its reason; an attempt without an admission writes nothing at all.
/// Never fails: every problem is in the receipt, and every bucket failure
/// is also in [`StoreOutcome::store_failures`].
pub async fn store_attempt(store: &dyn ObjectStore, keys: &Keys, source: &AttemptSource) -> StoreOutcome {
    let mut receipt = Receipt::new(keys, source.run_id, source.attempt);
    let (bytes, verified) = match &source.admission {
        AdmissionSource::Verified { bytes, admission } => (bytes, admission),
        AdmissionSource::NotAdmitted(reason) => return receipt.unstored("not-admitted", "missing", reason.clone()),
        AdmissionSource::Refused(reason) => return receipt.unstored("refused", "invalid", reason.clone()),
        AdmissionSource::Unavailable(reason) => {
            return receipt.unstored("refused", "unavailable", format!("the admission could not be read: {reason}"));
        }
    };
    let admission = match check_admission(keys, source, bytes, verified) {
        Ok(admission) => admission,
        Err(reason) => return receipt.unstored("refused", "invalid", reason),
    };
    let head = ObjectId(admission.admitted_head.clone());
    let admitted_head = Some(admission.admitted_head.clone());
    let binding = AttemptBinding {
        repository_id: keys.repository_id,
        admitted_head: admission.admitted_head.clone(),
        run_id: source.run_id,
        attempt: source.attempt,
        admission_sha256: biscuit_hash::sha256_hash_bytes(bytes),
    };
    let key = |member: &str| keys.run_member(source.run_id, source.attempt, member);
    let entry = |name: &str| keys.run_index(&head, source.run_id, source.attempt, name);
    let (Ok(start_key), Ok(admission_key), Ok(record_key), Ok(manifest_key), Ok(reference_key)) =
        (entry(START_MEMBER), key(ADMISSION_MEMBER), key(RECORD_MEMBER), key(MANIFEST_MEMBER), entry(REFERENCE_MEMBER))
    else {
        return receipt.unstored("refused", "invalid", format!("run {} attempt {}: no run-record keys", source.run_id, source.attempt));
    };

    let mut failures = Vec::new();
    let record = checked_record(store, &record_key, &source.record, &admission, source.attempt, &mut failures).await;
    let plan = match &record {
        Checked::Valid((_, record), _) => match (&record.plan_sha256, &record.plan_unavailable_reason) {
            (Some(cited), _) => Some(checked_plan(store, keys, cited, &source.plan, &admission.admitted_head, &mut failures).await),
            (None, reason) => {
                receipt.not_stored("plan", "absent", reason.clone().unwrap_or_else(|| "the record cites no plan".to_owned()));
                None
            }
        },
        _ => {
            receipt.not_stored("plan", "missing", "not read: no validated record cites a plan");
            None
        }
    };
    receipt.failures.extend(failures);

    let start = match canonical_bytes(&RunRecordStart { binding: binding.clone() }) {
        Ok(start) => start,
        Err(reason) => return receipt.unstored("refused", "invalid", reason),
    };
    if !put(store, &mut receipt, "started", &start_key, &start, RunRecordStart::MAX_BYTES).await {
        for member in ["admission", "record", "plan"] {
            receipt.not_stored(member, "missing", "not written: the start marker was not stored");
        }
        return receipt.finish(None, admitted_head);
    }
    put(store, &mut receipt, "admission", &admission_key, bytes, Admission::MAX_BYTES).await;
    let record = match record {
        Checked::Valid((record_bytes, record), from_store) => {
            if from_store {
                receipt.stored("record", biscuit_hash::sha256_hash_bytes(&record_bytes));
            } else {
                put(store, &mut receipt, "record", &record_key, &record_bytes, PostMergeRecord::MAX_BYTES).await;
            }
            Some((record_bytes, record))
        }
        Checked::Invalid(reason) => {
            receipt.not_stored("record", "invalid", reason);
            None
        }
        Checked::Missing(reason) => {
            receipt.not_stored("record", "missing", reason);
            None
        }
        Checked::Unavailable(reason) => {
            receipt.not_stored("record", "unavailable", reason);
            None
        }
    };
    match plan {
        Some(Checked::Valid(plan_bytes, true)) => receipt.stored("plan", biscuit_hash::sha256_hash_bytes(&plan_bytes)),
        Some(Checked::Valid(plan_bytes, false)) => match put_plan(store, keys, &plan_bytes).await {
            Ok(digest) => receipt.stored("plan", digest),
            Err(error) => {
                let key = keys.plan(&biscuit_hash::sha256_hash_bytes(&plan_bytes)).unwrap_or(ObjectKey("plan".to_owned()));
                receipt.write_failed("plan", &key, &error);
            }
        },
        Some(Checked::Invalid(reason)) => receipt.not_stored("plan", "invalid", reason),
        Some(Checked::Missing(reason)) => receipt.not_stored("plan", "missing", reason),
        Some(Checked::Unavailable(reason)) => receipt.not_stored("plan", "unavailable", reason),
        None => {}
    }

    let finished = receipt.is("admission", &["stored"]) && receipt.is("record", &["stored"]) && receipt.is("plan", &["stored", "absent"]);
    let Some((record_bytes, record)) = record.filter(|_| finished) else {
        receipt.not_stored("manifest", "missing", "not written: the set is unfinished");
        receipt.not_stored("reference", "missing", "not written: the set is unfinished");
        return receipt.finish(None, admitted_head);
    };
    let manifest = RunRecordManifest {
        binding: binding.clone(),
        repository: admission.repository.clone(),
        triggering_head: admission.triggering_head.clone(),
        mode: admission.mode,
        admission: StoredMember::of(bytes, 1),
        record: StoredMember::of(&record_bytes, u64::from(record.generation)),
        plan_sha256: record.plan_sha256.clone(),
        plan_unavailable_reason: record.plan_unavailable_reason.clone(),
    };
    let manifest = match canonical_bytes(&manifest) {
        Ok(manifest) => manifest,
        Err(reason) => {
            receipt.not_stored("manifest", "invalid", reason);
            receipt.not_stored("reference", "missing", "not written: the manifest did not validate");
            return receipt.finish(None, admitted_head);
        }
    };
    if !put(store, &mut receipt, "manifest", &manifest_key, &manifest, RunRecordManifest::MAX_BYTES).await {
        receipt.not_stored("reference", "missing", "not written: the manifest was not stored");
        return receipt.finish(None, admitted_head);
    }
    let reference = RunRecordReference { binding, manifest_sha256: biscuit_hash::sha256_hash_bytes(&manifest) };
    match canonical_bytes(&reference) {
        Ok(reference) => {
            put(store, &mut receipt, "reference", &reference_key, &reference, RunRecordReference::MAX_BYTES).await;
        }
        Err(reason) => receipt.not_stored("reference", "invalid", reason),
    }
    receipt.finish(None, admitted_head)
}

// --- exact-attempt ingestion ---------------------------------------------------

/// Reads attempt `attempt`'s `post-merge-record.json` through the
/// exact-attempt artifact selection.
async fn read_record(github: &dyn RunArtifacts, run_id: u64, attempt: u64) -> MemberSource {
    let run = match attempt_facts(github, run_id, attempt).await {
        Ok(run) => run,
        Err(IngestFailure::Refused(reason) | IngestFailure::Unlisted(reason)) => return MemberSource::Unavailable(reason),
        Err(IngestFailure::Git(error)) => return MemberSource::Unavailable(error.to_string()),
    };
    let jobs = match list_attempt_jobs(github, run_id, attempt).await {
        Ok(jobs) => jobs,
        Err(reason) => return MemberSource::Unavailable(reason),
    };
    let listing = match hosted::list_artifacts(github, run_id).await {
        Ok(listing) => listing,
        Err(reason) => return MemberSource::Unavailable(reason),
    };
    let artifact = match select_artifact(&run, &jobs, &listing, RECORD_ARTIFACT, Producer::Name(RECORD_JOB)) {
        Selection::Current(artifact) | Selection::Retained { artifact, .. } => artifact,
        Selection::Unavailable(reason) => return MemberSource::Missing(reason),
    };
    match hosted::artifact_members(github, &artifact, PostMergeRecord::MAX_BYTES).await {
        Ok(mut members) => match members.remove(RECORD_MEMBER) {
            Some(bytes) => MemberSource::Bytes(bytes),
            None => MemberSource::Missing(format!("{} holds no {RECORD_MEMBER}", artifact.name)),
        },
        Err(reason) => MemberSource::Unavailable(reason),
    }
}

/// Reads attempt `attempt` of run `run_id` from GitHub (its admission,
/// verified against GitHub and `main`, and its record, each through the
/// exact-attempt selection) and stores it with `plan`, the run's validated
/// plan member when collection read one.
pub async fn ingest_attempt(
    github: &dyn RunArtifacts,
    git: &dyn GitObjects,
    context: &RepositoryContext,
    store: &dyn ObjectStore,
    run_id: u64,
    attempt: u64,
    plan: MemberSource,
) -> StoreOutcome {
    let admission = match admission_member(github, run_id, attempt).await {
        Ok(member) => match verify_admission(github, git, context, &member.admission, &member.written_by, None).await {
            Ok(verified) => AdmissionSource::Verified { bytes: member.bytes, admission: verified },
            Err(IngestFailure::Refused(reason)) => AdmissionSource::Refused(reason),
            Err(IngestFailure::Unlisted(reason)) => AdmissionSource::Unavailable(reason),
            Err(IngestFailure::Git(error)) => AdmissionSource::Unavailable(error.to_string()),
        },
        Err(AdmissionRead::NotAdmitted(reason)) => AdmissionSource::NotAdmitted(format!("run {run_id} attempt {attempt} admitted nothing: {reason}")),
        Err(AdmissionRead::Failed(IngestFailure::Refused(reason))) => AdmissionSource::Refused(reason),
        Err(AdmissionRead::Failed(IngestFailure::Unlisted(reason))) => AdmissionSource::Unavailable(reason),
        Err(AdmissionRead::Failed(IngestFailure::Git(error))) => AdmissionSource::Unavailable(error.to_string()),
    };
    let record = match admission {
        AdmissionSource::Verified { .. } => read_record(github, run_id, attempt).await,
        _ => MemberSource::Missing("not read: the attempt has no verified admission".to_owned()),
    };
    let source = AttemptSource { run_id, attempt, admission, record, plan };
    store_attempt(store, &Keys::new(context), &source).await
}

// --- reading -------------------------------------------------------------------

/// One attempt under an admitted commit's index.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IndexEntry {
    pub run_id: u64,
    pub attempt: u64,
    /// `started.json` is listed.
    pub started: bool,
    /// `ref.json` is listed: ingestion finished the set.
    pub referenced: bool,
}

/// The complete listing of one admitted commit's index.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct HeadIndex {
    /// Sorted by run, then attempt.
    pub entries: Vec<IndexEntry>,
    /// Listed keys that are not index entries this client writes.
    pub unrecognized: Vec<String>,
}

/// Lists every attempt indexed under `head`, every page consumed.
///
/// # Errors
///
/// The store's error, or `Unavailable`/`Malformed` for a listing that
/// cannot be completed; a partial listing is never returned.
pub async fn list_head(store: &dyn ObjectStore, keys: &Keys, head: &ObjectId) -> Result<HeadIndex, EvidenceError> {
    let prefix = keys.run_index_prefix(Some(head))?;
    let mut entries: BTreeMap<(u64, u64), IndexEntry> = BTreeMap::new();
    let mut unrecognized = Vec::new();
    for meta in list_all(store, &prefix).await? {
        match keys.parse_run_index(&meta.key) {
            Some((listed, run_id, attempt, name)) if listed == *head => {
                let entry = entries.entry((run_id, attempt)).or_insert(IndexEntry { run_id, attempt, started: false, referenced: false });
                if name == START_MEMBER {
                    entry.started = true;
                } else {
                    entry.referenced = true;
                }
            }
            _ => unrecognized.push(meta.key.0),
        }
    }
    Ok(HeadIndex { entries: entries.into_values().collect(), unrecognized })
}

/// A finished attempt, every member verified against its manifest and
/// reference.
#[derive(Debug, Clone, PartialEq)]
pub struct FinishedAttempt {
    pub reference: RunRecordReference,
    pub manifest: RunRecordManifest,
    pub admission: Admission,
    pub record: PostMergeRecord,
    /// The stored plan's exact bytes, when the manifest cites one.
    pub plan: Option<Vec<u8>>,
}

/// An attempt with a start marker and no reference: an ingestion that was
/// interrupted, or whose source set was incomplete. The members it could
/// read are verified against the start marker.
#[derive(Debug, Clone, PartialEq)]
pub struct UnfinishedAttempt {
    pub start: RunRecordStart,
    pub admission: Option<Admission>,
    pub record: Option<PostMergeRecord>,
    /// Why each member that is not here is not usable.
    pub problems: Vec<String>,
}

/// What the bucket holds for one indexed attempt.
#[derive(Debug, Clone, PartialEq)]
pub enum StoredAttempt {
    /// Neither index entry exists.
    Absent,
    Unfinished(Box<UnfinishedAttempt>),
    Finished(Box<FinishedAttempt>),
    /// An entry exists but does not verify; nothing of it may be used.
    Invalid(Vec<String>),
}

/// A document at `key`: `None` when absent, `Some(Err)` when it is
/// oversized or does not validate, with its exact bytes otherwise.
async fn read_document<T: Document>(store: &dyn ObjectStore, key: &ObjectKey) -> Result<Option<Result<(Vec<u8>, T), String>>, EvidenceError> {
    Ok(get_bounded(store, key, T::MAX_BYTES).await?.map(|read| {
        let bytes = read?;
        let document = T::load(&bytes).map_err(|error| format!("{}: {error}", key.0))?;
        Ok((bytes, document))
    }))
}

fn binding_problem(binding: &AttemptBinding, keys: &Keys, head: &ObjectId, run_id: u64, attempt: u64, what: &str) -> Option<String> {
    (binding.repository_id != keys.repository_id || binding.admitted_head != head.0 || binding.run_id != run_id || binding.attempt != attempt)
        .then(|| format!("{what} binds repository {} head {} run {} attempt {}, not the key's", binding.repository_id, binding.admitted_head, binding.run_id, binding.attempt))
}

fn member_problem(bytes: &[u8], expected: &StoredMember, what: &str) -> Option<String> {
    let found = StoredMember::of(bytes, expected.schema_version);
    (found != *expected).then(|| format!("{what} is {} bytes with SHA-256 {}, not the manifest's {} and {}", found.bytes, found.sha256, expected.bytes, expected.sha256))
}

fn admission_problem(admission: &Admission, binding: &AttemptBinding) -> Option<String> {
    (admission.admitted_head != binding.admitted_head
        || admission.run_id != binding.run_id
        || admission.attempt > binding.attempt
        || admission.repository_id != binding.repository_id)
        .then(|| format!("{ADMISSION_MEMBER} is not the admission of the indexed attempt"))
}

/// Reads and verifies run `run_id` attempt `attempt` as indexed under
/// `head`. A reference must verify end to end, or the attempt is
/// [`StoredAttempt::Invalid`]; a start marker alone is
/// [`StoredAttempt::Unfinished`] with the members it could read.
///
/// # Errors
///
/// The store's errors other than an oversized object, which is invalid.
pub async fn read_attempt(store: &dyn ObjectStore, keys: &Keys, head: &ObjectId, run_id: u64, attempt: u64) -> Result<StoredAttempt, EvidenceError> {
    let member = |name: &str| keys.run_member(run_id, attempt, name);
    let reference = read_document::<RunRecordReference>(store, &keys.run_index(head, run_id, attempt, REFERENCE_MEMBER)?).await?;
    let Some(reference) = reference else {
        return read_unfinished(store, keys, head, run_id, attempt).await;
    };
    let invalid = |reason: String| Ok(StoredAttempt::Invalid(vec![reason]));
    let (_, reference) = match reference {
        Ok(read) => read,
        Err(reason) => return invalid(reason),
    };
    if let Some(problem) = binding_problem(&reference.binding, keys, head, run_id, attempt, REFERENCE_MEMBER) {
        return invalid(problem);
    }
    let manifest_key = member(MANIFEST_MEMBER)?;
    let (manifest_bytes, manifest) = match read_document::<RunRecordManifest>(store, &manifest_key).await? {
        Some(Ok(read)) => read,
        Some(Err(reason)) => return invalid(reason),
        None => return invalid(format!("{}: the reference cites a manifest that is not stored", manifest_key.0)),
    };
    if biscuit_hash::sha256_hash_bytes(&manifest_bytes) != reference.manifest_sha256 || manifest.binding != reference.binding {
        return invalid(format!("{}: is not the manifest the reference binds", manifest_key.0));
    }
    let admission_key = member(ADMISSION_MEMBER)?;
    let admission = match get_bounded(store, &admission_key, Admission::MAX_BYTES).await? {
        Some(Ok(bytes)) => match member_problem(&bytes, &manifest.admission, ADMISSION_MEMBER) {
            Some(problem) => return invalid(problem),
            None => match Admission::parse(&bytes, &admission_key.0) {
                Ok(admission) => admission,
                Err(reason) => return invalid(reason),
            },
        },
        Some(Err(reason)) => return invalid(reason),
        None => return invalid(format!("{}: the manifest cites an admission that is not stored", admission_key.0)),
    };
    let consistent = admission.repository == manifest.repository
        && admission.triggering_head == manifest.triggering_head
        && admission.mode == manifest.mode;
    if let Some(problem) = admission_problem(&admission, &manifest.binding).or_else(|| (!consistent).then(|| format!("{MANIFEST_MEMBER} does not repeat the admission"))) {
        return invalid(problem);
    }
    let record_key = member(RECORD_MEMBER)?;
    let record = match get_bounded(store, &record_key, PostMergeRecord::MAX_BYTES).await? {
        Some(Ok(bytes)) => match member_problem(&bytes, &manifest.record, RECORD_MEMBER) {
            Some(problem) => return invalid(problem),
            None => match PostMergeRecord::parse(&bytes, &record_key.0) {
                Ok(record) => record,
                Err(reason) => return invalid(reason),
            },
        },
        Some(Err(reason)) => return invalid(reason),
        None => return invalid(format!("{}: the manifest cites a record that is not stored", record_key.0)),
    };
    if u64::from(record.generation) != manifest.record.schema_version {
        return invalid(format!("{RECORD_MEMBER} is version {}, not the manifest's {}", record.generation, manifest.record.schema_version));
    }
    if let Err(problem) = record_agrees(&record, &admission, attempt) {
        return invalid(problem);
    }
    if record.plan_sha256 != manifest.plan_sha256 || record.plan_unavailable_reason != manifest.plan_unavailable_reason {
        return invalid(format!("{MANIFEST_MEMBER} does not cite the record's plan"));
    }
    let plan = match &manifest.plan_sha256 {
        Some(digest) => match get_plan(store, keys, digest).await {
            Ok(Some(bytes)) => Some(bytes),
            Ok(None) => return invalid(format!("plan {digest}: the manifest cites a plan that is not stored")),
            Err(EvidenceError::Integrity(reason) | EvidenceError::Malformed { reason, .. }) => return invalid(reason),
            Err(error) => return Err(error),
        },
        None => None,
    };
    Ok(StoredAttempt::Finished(Box::new(FinishedAttempt { reference, manifest, admission, record, plan })))
}

async fn read_unfinished(store: &dyn ObjectStore, keys: &Keys, head: &ObjectId, run_id: u64, attempt: u64) -> Result<StoredAttempt, EvidenceError> {
    let start = match read_document::<RunRecordStart>(store, &keys.run_index(head, run_id, attempt, START_MEMBER)?).await? {
        None => return Ok(StoredAttempt::Absent),
        Some(Err(reason)) => return Ok(StoredAttempt::Invalid(vec![reason])),
        Some(Ok((_, start))) => start,
    };
    if let Some(problem) = binding_problem(&start.binding, keys, head, run_id, attempt, START_MEMBER) {
        return Ok(StoredAttempt::Invalid(vec![problem]));
    }
    let mut problems = Vec::new();
    let admission_key = keys.run_member(run_id, attempt, ADMISSION_MEMBER)?;
    let admission = match get_bounded(store, &admission_key, Admission::MAX_BYTES).await? {
        Some(Ok(bytes)) if biscuit_hash::sha256_hash_bytes(&bytes) != start.binding.admission_sha256 => {
            problems.push(format!("{}: is not the admission the start marker binds", admission_key.0));
            None
        }
        Some(Ok(bytes)) => match Admission::parse(&bytes, &admission_key.0) {
            Ok(admission) => match admission_problem(&admission, &start.binding) {
                Some(problem) => {
                    problems.push(problem);
                    None
                }
                None => Some(admission),
            },
            Err(reason) => {
                problems.push(reason);
                None
            }
        },
        Some(Err(reason)) => {
            problems.push(reason);
            None
        }
        None => {
            problems.push(format!("{}: not stored", admission_key.0));
            None
        }
    };
    let record_key = keys.run_member(run_id, attempt, RECORD_MEMBER)?;
    let record = match (get_bounded(store, &record_key, PostMergeRecord::MAX_BYTES).await?, &admission) {
        (None, _) => {
            problems.push(format!("{}: not stored", record_key.0));
            None
        }
        (Some(Err(reason)), _) => {
            problems.push(reason);
            None
        }
        (Some(Ok(_)), None) => {
            problems.push(format!("{}: cannot be verified without its admission", record_key.0));
            None
        }
        (Some(Ok(bytes)), Some(admission)) => match PostMergeRecord::parse(&bytes, &record_key.0)
            .and_then(|record| record_agrees(&record, admission, attempt).map(|()| record))
        {
            Ok(record) => Some(record),
            Err(reason) => {
                problems.push(reason);
                None
            }
        },
    };
    problems.push(format!("run {run_id} attempt {attempt}: ingestion did not finish the set; no reference is stored"));
    Ok(StoredAttempt::Unfinished(Box::new(UnfinishedAttempt { start, admission, record, problems })))
}
