//! Canonical plans stored by content: `rb/plans/sha256/<sha256>`.
//!
//! Anchors and release manifests cite the exact plan bytes they were decided
//! against by digest, so a reader can fetch and re-validate the same plan
//! later. The planner owns the bytes; this module only stores and returns
//! them unchanged.

use bytes::Bytes;

use crate::error::EvidenceError;
use crate::keys::Keys;
use crate::qualification::PLAN_SIZE_LIMIT;
use crate::retention::scan::put_content_named;
use crate::storage::ObjectStore;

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
