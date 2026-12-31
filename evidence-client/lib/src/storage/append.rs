//! The append protocol: publish one cell record at one input key.
//!
//! Order is blobs (create-only), then the immutable revision (create-only
//! at a fresh attempt key), then the cell index
//! (create, or replace by ETag after rereading and merging), and finally a
//! check that every cited blob still exists, restoring any missing one from
//! the caller's retained bytes. A merged revision keeps the higher of the
//! two cell-record generations. Main's `latest.json` pointer is not written
//! here: advancing it needs ancestry. See `evidence-client/docs/storage.md`.

use std::collections::BTreeMap;
use std::time::{Duration, SystemTime};

use async_trait::async_trait;
use bytes::Bytes;
use tokio::time::{Instant, timeout_at};

use crate::client::{Clock, SystemClock};
use crate::contracts::{
    Availability, BlobRef, CONTROL_DOCUMENT_LIMIT, CellIndex, CellRecord, Document, DocumentError,
    FIRST_GENERATION, MEMBER_LIMIT, RECORD_SIZE_LIMIT,
};
use crate::error::EvidenceError;
use crate::keys::{CellKey, InputDescriptor, Keys, Scope};
use crate::storage::{ETag, ObjectKey, ObjectStore, PutOutcome};

/// Index merge rounds before contention is reported as unavailable.
pub const APPEND_ROUNDS: u32 = 5;
const PUBLICATION_WINDOW: Duration = Duration::from_secs(60 * 60);
const ATTEMPT_IO_LIMIT: Duration = Duration::from_secs(5 * 60);

/// Bounds an attempt from its first revision create through its index CAS.
pub(crate) struct RevisionAttempt<'a> {
    clock: &'a dyn Clock,
    started: SystemTime,
    deadline: Instant,
}

impl<'a> RevisionAttempt<'a> {
    pub(crate) fn start(clock: &'a dyn Clock) -> Self {
        Self { clock, started: clock.now(), deadline: Instant::now() + PUBLICATION_WINDOW }
    }

    pub(crate) fn expired(&self) -> bool {
        self.remaining().is_zero()
    }

    fn remaining(&self) -> Duration {
        let elapsed = self.clock.now().duration_since(self.started).unwrap_or_default();
        PUBLICATION_WINDOW.saturating_sub(elapsed)
            .min(self.deadline.saturating_duration_since(Instant::now()))
    }

    /// A timed-out write is ambiguous. Only a reread can settle it.
    pub(crate) async fn io<T>(&self, future: impl Future<Output = Result<T, EvidenceError>>) -> Result<T, EvidenceError> {
        let limit = self.remaining().min(ATTEMPT_IO_LIMIT);
        if limit.is_zero() {
            return Err(EvidenceError::Unavailable("the revision publication window expired".to_owned()));
        }
        timeout_at(Instant::now() + limit, future).await.map_err(|_| {
            EvidenceError::Unavailable("the revision attempt exhausted its request budget".to_owned())
        })?
    }
}

/// Retained bytes of the blobs a record cites, by SHA-256. A pending bundle
/// implements this from its staged copies.
#[async_trait]
pub trait BlobSource: Send + Sync {
    /// `Ok(None)` when the caller holds no bytes for `sha256`.
    async fn blob(&self, sha256: &str) -> Result<Option<Bytes>, EvidenceError>;
}

/// How the index came to name a revision holding the record.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppendOutcome {
    /// No index existed; this append created it.
    Created,
    /// The index named another revision; the merge was written and indexed.
    Merged,
    /// The indexed revision already held every observation and attachment.
    AlreadyPresent,
}

/// What one append published.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppendReceipt {
    pub index: ObjectKey,
    /// The revision the index names after this append.
    pub revision: ObjectKey,
    /// The index's ETag after this append, exactly as the store returned it.
    pub etag: ETag,
    pub outcome: AppendOutcome,
    /// Index rounds used, 1..=[`APPEND_ROUNDS`].
    pub rounds: u32,
    /// Blob digests found missing after the index write and uploaded again.
    pub restored: Vec<String>,
}

/// Append `record` (whose header names `scope`, its cell, and `inputs`)
/// to the cell index at that key.
///
/// An identical append is a no-op past the blob writes. A response lost on
/// the index write is reconciled by rereading: the append succeeded only if
/// the indexed revision already holds `record`; otherwise the round is
/// retried with a conditional write, never an overwrite.
///
/// # Errors
///
/// `InvalidInput` when the header disagrees with `scope`/`inputs` or a cited
/// blob has no retained bytes (blobs written before that one stay: they are
/// content-addressed and harmless);
/// `Integrity` for different bytes under an immutable key or a conflicting
/// observation; `Malformed`/`IncompatibleVersion` for an unreadable stored
/// index or revision; `Unauthorized` as the store reports it; `Unavailable`
/// when contention or transport retries are exhausted, or when the merged
/// record would exceed [`RECORD_SIZE_LIMIT`] (the index is then left as it
/// was); `Missing` when a cited blob vanished after the index write and the
/// caller's bytes for it are gone too (the index stays published).
pub async fn append_record(
    store: &dyn ObjectStore,
    keys: &Keys,
    scope: &Scope,
    inputs: &InputDescriptor,
    record: &CellRecord,
    blobs: &dyn BlobSource,
) -> Result<AppendReceipt, EvidenceError> {
    append_record_with_clock(store, keys, scope, inputs, record, blobs, &SystemClock).await
}

/// Appends with a supplied clock for the revision publication window.
///
/// # Errors
///
/// As [`append_record`].
pub async fn append_record_with_clock(
    store: &dyn ObjectStore,
    keys: &Keys,
    scope: &Scope,
    inputs: &InputDescriptor,
    record: &CellRecord,
    blobs: &dyn BlobSource,
    clock: &dyn Clock,
) -> Result<AppendReceipt, EvidenceError> {
    let highest = crate::contracts::generation(CellRecord::KIND).map_or(FIRST_GENERATION, |found| found.version);
    append_record_within(store, keys, scope, inputs, record, blobs, clock, highest).await
}

/// Appends as a writer that reads and writes cell records only up to
/// `generation`, as a client of that generation would. An indexed revision
/// of a later generation, read first or after a lost index race, is refused
/// and never replaced; a merge never lowers the indexed generation.
///
/// # Errors
///
/// As [`append_record`]; `InvalidInput` when `record` is past `generation`;
/// `IncompatibleVersion` when the indexed revision is, with the index left
/// as it was.
#[allow(clippy::too_many_arguments)]
pub async fn append_record_within(
    store: &dyn ObjectStore,
    keys: &Keys,
    scope: &Scope,
    inputs: &InputDescriptor,
    record: &CellRecord,
    blobs: &dyn BlobSource,
    clock: &dyn Clock,
    generation: u32,
) -> Result<AppendReceipt, EvidenceError> {
    if record.generation() > generation {
        return Err(EvidenceError::InvalidInput(format!(
            "the record is cell_record version {}; this writer writes at most version {generation}",
            record.generation()
        )));
    }
    let header = record.header();
    let scope_text = scope.label();
    let inputs_text = inputs.segments()?.join("/");
    if header.repository_id != keys.repository_id || header.scope != scope_text || header.inputs != inputs_text {
        return Err(EvidenceError::InvalidInput(format!(
            "the record is for {}/{} and the append targets {scope_text}/{inputs_text}",
            header.scope, header.inputs
        )));
    }
    let cell = &header.cell;
    let index_key = keys.cell_index(scope, cell, inputs)?;
    let target = Target {
        store,
        keys,
        scope,
        cell,
        inputs,
        index_key: &index_key,
        generation,
    };

    let incoming = cited_blobs(record);
    for blob in incoming.values() {
        let bytes = retained(blobs, blob).await?;
        target.write_blob(blob, bytes).await?;
    }

    for round in 1..=APPEND_ROUNDS {
        let current = target.read_current().await?;
        let merged = match &current {
            None => record.clone(),
            Some(current) => target.merge(&current.record, record)?,
        };
        let text = merged.to_canonical().map_err(|error| target.merge_error(error))?;
        let digest = biscuit_hash::sha256_hash_bytes(text.as_bytes());
        if let Some(current) = current.as_ref().filter(|current| current.sha256 == digest) {
            let restored = target.verify_blobs(&cited_blobs(&current.record), blobs).await?;
            return Ok(AppendReceipt {
                index: index_key.clone(),
                revision: current.revision.clone(),
                etag: current.etag.clone(),
                outcome: AppendOutcome::AlreadyPresent,
                rounds: round,
                restored,
            });
        }

        let revision = keys.fresh_revision(scope, cell, inputs)?;
        let attempt = RevisionAttempt::start(clock);
        let created = attempt.io(target.write_revision(&revision, Bytes::from(text.clone()))).await;
        if attempt.expired() {
            continue;
        }
        created?;

        let index = CellIndex {
            revision: relative(&revision),
            sha256: digest,
            bytes: text.len() as u64,
        };
        let index_bytes = Bytes::from(index.to_canonical().map_err(|error| error.into_stored_error(&index_key.0))?);
        let written = match &current {
            None => attempt.io(store.put_create(&index_key, index_bytes)).await,
            Some(current) => attempt.io(store.put_match(&index_key, &current.etag, index_bytes)).await,
        };
        let outcome = if current.is_some() { AppendOutcome::Merged } else { AppendOutcome::Created };
        let etag = match written {
            Ok(PutOutcome::Written(etag)) => etag,
            Ok(PutOutcome::ConditionFailed) => continue,
            // The write may or may not have committed. Only a reread that
            // finds `record` indexed settles it; anything else retries the
            // round conditionally.
            Err(EvidenceError::Unavailable(_)) => match target.read_current().await? {
                Some(now) if target.holds(&now, record)? => {
                    let outcome = if now.revision == revision { outcome } else { AppendOutcome::AlreadyPresent };
                    let restored = target.verify_blobs(&cited_blobs(&now.record), blobs).await?;
                    return Ok(AppendReceipt {
                        index: index_key.clone(),
                        revision: now.revision,
                        etag: now.etag,
                        outcome,
                        rounds: round,
                        restored,
                    });
                }
                _ => continue,
            },
            Err(error) => return Err(error),
        };
        let restored = target.verify_blobs(&cited_blobs(&merged), blobs).await?;
        return Ok(AppendReceipt {
            index: index_key.clone(),
            revision,
            etag,
            outcome,
            rounds: round,
            restored,
        });
    }
    Err(EvidenceError::Unavailable(format!(
        "{}: the index changed under each of {APPEND_ROUNDS} append rounds",
        index_key.0
    )))
}

/// `key` without the repository segment, as an index names a revision. The
/// segment is encoded, so it ends at the key's first `/`.
fn relative(key: &ObjectKey) -> String {
    key.0.split_once('/').map_or(key.0.as_str(), |(_, rest)| rest).to_owned()
}

/// The available blobs `record` cites, by SHA-256.
fn cited_blobs(record: &CellRecord) -> BTreeMap<String, BlobRef> {
    record
        .attachments()
        .iter()
        .filter_map(|attachment| match &attachment.availability {
            Availability::Available(blob) => Some((blob.sha256.clone(), blob.clone())),
            Availability::Unavailable { .. } => None,
        })
        .collect()
}

/// The caller's bytes for `blob`, checked against its digest and length.
async fn retained(blobs: &dyn BlobSource, blob: &BlobRef) -> Result<Bytes, EvidenceError> {
    match blobs.blob(&blob.sha256).await? {
        Some(bytes) if blob.matches(&bytes) => Ok(bytes),
        Some(_) => Err(EvidenceError::InvalidInput(format!(
            "the retained bytes for blob {} are not that blob",
            blob.sha256
        ))),
        None => Err(EvidenceError::InvalidInput(format!(
            "the record cites blob {} and no bytes for it are retained",
            blob.sha256
        ))),
    }
}

/// The index as read, and the revision it names.
struct Current {
    etag: ETag,
    revision: ObjectKey,
    /// The revision's SHA-256, which the index names and its bytes match.
    sha256: String,
    record: CellRecord,
}

/// One append's fixed coordinates.
struct Target<'a> {
    store: &'a dyn ObjectStore,
    keys: &'a Keys,
    scope: &'a Scope,
    cell: &'a CellKey,
    inputs: &'a InputDescriptor,
    index_key: &'a ObjectKey,
    /// The highest cell-record generation this writer reads.
    generation: u32,
}

impl Target<'_> {
    fn malformed(&self, key: &ObjectKey, reason: impl Into<String>) -> EvidenceError {
        EvidenceError::Malformed {
            key: key.0.clone(),
            reason: reason.into(),
        }
    }

    /// The merge's error: a size refusal is a storage limit (the cell stays
    /// unproved, nothing is replaced), anything else a conflict.
    fn merge_error(&self, error: DocumentError) -> EvidenceError {
        if error.problems().iter().any(|problem| problem.code == "document-too-large") {
            return EvidenceError::RecordFull {
                key: self.index_key.0.clone(),
                reason: format!(
                    "record-too-large: the merged record exceeds the {RECORD_SIZE_LIMIT}-byte revision limit; \
                     the index was not replaced ({error})"
                ),
            };
        }
        EvidenceError::Integrity(format!("{}: the record conflicts with the indexed revision: {error}", self.index_key.0))
    }

    fn merge(&self, existing: &CellRecord, record: &CellRecord) -> Result<CellRecord, EvidenceError> {
        existing.merge(record).map_err(|error| self.merge_error(error))
    }

    /// Whether `current`'s revision already holds every part of `record`:
    /// merging changes none of its canonical bytes.
    fn holds(&self, current: &Current, record: &CellRecord) -> Result<bool, EvidenceError> {
        let text = self.merge(&current.record, record)?.to_canonical().map_err(|error| self.merge_error(error))?;
        Ok(biscuit_hash::sha256_hash_bytes(text.as_bytes()) == current.sha256)
    }

    /// The index, its ETag, and the verified revision it names; `None` when
    /// no index exists.
    async fn read_current(&self) -> Result<Option<Current>, EvidenceError> {
        let Some(body) = self.store.get(self.index_key, CONTROL_DOCUMENT_LIMIT as u64).await? else {
            return Ok(None);
        };
        let etag = body.meta.etag.clone();
        let bytes = body.bytes().await?;
        let index = CellIndex::load(&bytes).map_err(|error| error.into_stored_error(&self.index_key.0))?;
        let revision = index.revision_key(self.keys, self.scope, self.cell, self.inputs, self.index_key)?;
        let Some(body) = self.store.get(&revision, RECORD_SIZE_LIMIT as u64).await? else {
            return Err(self.malformed(self.index_key, format!("names revision {}, which is absent", revision.0)));
        };
        let content = body.bytes().await?;
        let record = index.verify_record(&content, self.keys.repository_id, self.scope, self.cell, self.inputs)
            .map_err(|error| error.into_stored_error(&revision.0))?;
        if record.generation() > self.generation {
            return Err(EvidenceError::IncompatibleVersion {
                kind: CellRecord::KIND.to_owned(),
                found: record.generation().to_string(),
                supported: self.generation.to_string(),
            });
        }
        Ok(Some(Current {
            etag,
            revision,
            sha256: index.sha256,
            record,
        }))
    }

    /// Create-only. An existing object is accepted only when its streamed
    /// digest and length are the blob's.
    async fn write_blob(&self, blob: &BlobRef, bytes: Bytes) -> Result<(), EvidenceError> {
        let key = self.keys.blob(&blob.sha256)?;
        let outcome = match self.store.put_create(&key, bytes).await {
            Ok(outcome) => outcome,
            // Content-addressed: whatever happened, the object now either is
            // the blob or is checked below.
            Err(EvidenceError::Unavailable(_)) => PutOutcome::ConditionFailed,
            Err(error) => return Err(error),
        };
        if let PutOutcome::Written(_) = outcome {
            return Ok(());
        }
        let Some(body) = self.store.get(&key, MEMBER_LIMIT as u64).await? else {
            return Err(EvidenceError::Unavailable(format!(
                "{}: the blob write was refused or lost and no object is readable there",
                key.0
            )));
        };
        let (digest, length) = match body.sha256().await {
            Ok(found) => found,
            Err(EvidenceError::Malformed { .. }) => {
                return Err(EvidenceError::Integrity(format!("{}: the stored object exceeds the blob limit", key.0)));
            }
            Err(error) => return Err(error),
        };
        if digest == blob.sha256 && length == blob.bytes {
            Ok(())
        } else {
            Err(EvidenceError::Integrity(format!(
                "{}: the stored object's bytes are not blob {}",
                key.0, blob.sha256
            )))
        }
    }

    /// Create-only at this attempt's key. A lost response or transport
    /// retry is reconciled by comparing the exact bytes.
    async fn write_revision(&self, key: &ObjectKey, text: Bytes) -> Result<(), EvidenceError> {
        let lost = match self.store.put_create(key, text.clone()).await {
            Ok(PutOutcome::Written(_)) => return Ok(()),
            Ok(PutOutcome::ConditionFailed) => None,
            Err(error @ EvidenceError::Unavailable(_)) => Some(error),
            Err(error) => return Err(error),
        };
        match self.store.get(key, RECORD_SIZE_LIMIT as u64).await? {
            Some(body) => match body.bytes().await {
                Ok(stored) if stored == text => Ok(()),
                Ok(_) | Err(EvidenceError::Malformed { .. }) => Err(EvidenceError::Integrity(format!(
                    "{}: a revision with different bytes already exists under this attempt key",
                    key.0
                ))),
                Err(error) => Err(error),
            },
            None => Err(lost.unwrap_or_else(|| {
                EvidenceError::Unavailable(format!("{}: the revision write was refused and no object is readable there", key.0))
            })),
        }
    }

    /// After the index write: every cited blob still exists, restoring any
    /// missing one from the caller's bytes. Returns the restored digests.
    async fn verify_blobs(
        &self,
        cited: &BTreeMap<String, BlobRef>,
        blobs: &dyn BlobSource,
    ) -> Result<Vec<String>, EvidenceError> {
        let mut restored = Vec::new();
        for blob in cited.values() {
            let key = self.keys.blob(&blob.sha256)?;
            if self.store.head(&key).await?.is_some() {
                continue;
            }
            let bytes = match blobs.blob(&blob.sha256).await? {
                Some(bytes) if blob.matches(&bytes) => bytes,
                _ => {
                    return Err(EvidenceError::Missing(format!(
                        "{}: cited by the published index {} and deleted after it was written; \
                         no retained bytes remain to restore it",
                        key.0, self.index_key.0
                    )));
                }
            };
            self.write_blob(blob, bytes).await?;
            restored.push(blob.sha256.clone());
        }
        Ok(restored)
    }
}
