//! Canonical plans stored by content: `rb/plans/sha256/<sha256>`.
//!
//! Anchors and release manifests cite the exact plan bytes they were decided
//! against by digest, so a reader can fetch and re-validate the same plan
//! later. The planner owns the bytes; this module only stores and returns
//! them unchanged.
//!
//! The same module reads the selection lookup records
//! (`rb/plans/context/sha256/<context>.json`) and conflict markers
//! (`rb/plans/conflicts/sha256/<context>.json`) of
//! [`crate::plan_contract::transport`], and the lists of pushed commits
//! (`rb/plans/commits/<commit>.json`).

use bytes::Bytes;

use crate::contracts::Document;
use crate::error::EvidenceError;
use crate::git_inputs::ObjectId;
use crate::keys::Keys;
use crate::plan_contract::transport::{CommitPlan, LOOKUP_SIZE_LIMIT, PlanConflict, PlanEnvelope};
use crate::qualification::PLAN_SIZE_LIMIT;
use crate::retention::scan::put_content_named;
use crate::storage::{ETag, ObjectStore};

/// Store `bytes` under their SHA-256 and return that digest. Writing the same
/// bytes again is the same write.
///
/// # Errors
///
/// `InvalidInput` for an empty or oversized plan; `Integrity` when different
/// bytes already exist under the digest; the store's own errors.
pub async fn put_plan(store: &dyn ObjectStore, keys: &Keys, bytes: &[u8]) -> Result<String, EvidenceError> {
    if bytes.is_empty() || bytes.len() > PLAN_SIZE_LIMIT {
        return Err(EvidenceError::InvalidInput(format!(
            "a stored plan must be 1 to {PLAN_SIZE_LIMIT} bytes, not {}",
            bytes.len()
        )));
    }
    let sha256 = biscuit_hash::sha256_hash_bytes(bytes);
    let key = keys.plan(&sha256)?;
    put_content_named(store, &key, Bytes::copy_from_slice(bytes), PLAN_SIZE_LIMIT).await?;
    Ok(sha256)
}

/// The plan stored under `sha256`, verified against that digest, or
/// `Ok(None)` when it is absent.
///
/// # Errors
///
/// `Integrity` when the stored bytes do not hash to `sha256`; `Malformed`
/// past the size bound; the store's own errors.
pub async fn get_plan(store: &dyn ObjectStore, keys: &Keys, sha256: &str) -> Result<Option<Vec<u8>>, EvidenceError> {
    let key = keys.plan(sha256)?;
    let Some(body) = store.get(&key, PLAN_SIZE_LIMIT as u64).await? else {
        return Ok(None);
    };
    let bytes = body.bytes().await?;
    if biscuit_hash::sha256_hash_bytes(&bytes) != sha256 {
        return Err(EvidenceError::Integrity(format!("{}: the stored plan does not hash to its name", key.0)));
    }
    Ok(Some(bytes))
}

/// The record of the list stored for `commit`, or `Ok(None)` when that commit
/// has none.
///
/// # Errors
///
/// `Malformed` or `IncompatibleVersion` for a stored record that does not
/// validate; `Integrity` when it names another commit; the store's own errors.
pub async fn get_commit_record(
    store: &dyn ObjectStore, keys: &Keys, commit: &ObjectId,
) -> Result<Option<CommitPlan>, EvidenceError> {
    let key = keys.commit_plan(&commit.0)?;
    let Some(body) = store.get(&key, CommitPlan::MAX_BYTES as u64).await? else {
        return Ok(None);
    };
    let record = CommitPlan::load(&body.bytes().await?).map_err(|error| error.into_stored_error(&key.0))?;
    if record.head != *commit {
        return Err(EvidenceError::Integrity(format!("{}: the record names another commit", key.0)));
    }
    Ok(Some(record))
}

/// The list stored for `commit` and its record, or `Ok(None)` when that
/// commit has none.
///
/// # Errors
///
/// As [`get_commit_record`] and [`get_plan`]; `Missing` when the record's
/// list is absent.
pub async fn get_commit_plan(
    store: &dyn ObjectStore, keys: &Keys, commit: &ObjectId,
) -> Result<Option<(CommitPlan, Vec<u8>)>, EvidenceError> {
    let Some(record) = get_commit_record(store, keys, commit).await? else {
        return Ok(None);
    };
    match get_plan(store, keys, &record.plan_sha256).await? {
        Some(bytes) => Ok(Some((record, bytes))),
        None => Err(EvidenceError::Missing(keys.plan(&record.plan_sha256)?.0)),
    }
}

/// The lookup record stored for `context_sha256`, verified to be a valid
/// [`PlanEnvelope`] whose context hashes to that name, with its tag; or
/// `Ok(None)` when it is absent. Reads are bounded by [`LOOKUP_SIZE_LIMIT`].
///
/// # Errors
///
/// `Malformed` or `IncompatibleVersion` for a stored record that does not
/// validate; `Integrity` when its context does not hash to its name; the
/// store's own errors.
pub async fn get_lookup(
    store: &dyn ObjectStore, keys: &Keys, context_sha256: &str,
) -> Result<Option<(PlanEnvelope, ETag)>, EvidenceError> {
    let key = keys.plan_context(context_sha256)?;
    let Some(body) = store.get(&key, LOOKUP_SIZE_LIMIT as u64).await? else {
        return Ok(None);
    };
    let etag = body.meta.etag.clone();
    let bytes = body.bytes().await?;
    let envelope = PlanEnvelope::load(&bytes).map_err(|error| error.into_stored_error(&key.0))?;
    let named = envelope.context_sha256().map_err(|error| error.into_stored_error(&key.0))?;
    if named != context_sha256 {
        return Err(EvidenceError::Integrity(format!("{}: the lookup record's context does not hash to its name", key.0)));
    }
    Ok(Some((envelope, etag)))
}

/// The conflict marker stored for `context_sha256`, or `Ok(None)` when the
/// context has none. A marker that does not validate is an error, never
/// absence: a reader treats it as a conflict.
///
/// # Errors
///
/// `Malformed`, `IncompatibleVersion`, or `Integrity` (a marker naming
/// another context); the store's own errors.
pub async fn get_conflict(
    store: &dyn ObjectStore, keys: &Keys, context_sha256: &str,
) -> Result<Option<PlanConflict>, EvidenceError> {
    let key = keys.plan_conflict(context_sha256)?;
    let Some(body) = store.get(&key, LOOKUP_SIZE_LIMIT as u64).await? else {
        return Ok(None);
    };
    let bytes = body.bytes().await?;
    let marker = PlanConflict::load(&bytes).map_err(|error| error.into_stored_error(&key.0))?;
    if marker.context_sha256 != context_sha256 {
        return Err(EvidenceError::Integrity(format!("{}: the conflict marker names another context", key.0)));
    }
    Ok(Some(marker))
}
