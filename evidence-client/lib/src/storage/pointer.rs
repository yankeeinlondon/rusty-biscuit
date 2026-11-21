//! Main's per-cell pointer, `main/<package>/<environment>/<gate>/latest.json`
//! (`main_pointer` version 2), written last, after the index it names.
//!
//! The pointer only moves forward: it is created when absent, and replaced
//! (by ETag) only with a pointer for the same head or a descendant of the
//! head it names. A writer that loses the race rereads and decides again by
//! ancestry, so an older post-merge run finishing late never moves it back.
//! It is a maintenance hint, not retention authority.

use bytes::Bytes;

use crate::contracts::{CONTROL_DOCUMENT_LIMIT, Document, MainPointer};
use crate::error::EvidenceError;
use crate::git_inputs::{GitObjects, ObjectId};
use crate::keys::{CellKey, InputDescriptor, Keys, Scope};
use crate::storage::append::APPEND_ROUNDS;
use crate::storage::{ETag, ObjectKey, ObjectStore, PutOutcome};

/// What [`advance_pointer`] did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PointerOutcome {
    /// No pointer existed; this one was created.
    Created,
    /// The stored pointer named the same head or an ancestor; it was replaced.
    Advanced,
    /// The stored pointer was already exactly this one.
    Unchanged,
    /// The stored pointer names a head that is not an ancestor of this one
    /// (newer, unrelated, or unknown to Git); it was left as it is.
    Refused,
}

/// Points `cell`'s `latest.json` at `pointer`, never backward.
///
/// # Errors
///
/// `Malformed`/`IncompatibleVersion` for a stored pointer that does not
/// validate; `Unavailable` when the pointer changed under each of
/// [`APPEND_ROUNDS`] rounds or the store could not answer; the store's other
/// errors.
pub async fn advance_pointer(
    store: &dyn ObjectStore,
    keys: &Keys,
    git: &dyn GitObjects,
    cell: &CellKey,
    pointer: &MainPointer,
) -> Result<PointerOutcome, EvidenceError> {
    let key = keys.latest(cell)?;
    let bytes = Bytes::from(pointer.to_canonical().map_err(|error| error.into_stored_error(&key.0))?);
    validate_key(keys, cell, pointer, &key)?;
    for _ in 0..APPEND_ROUNDS {
        let current = read(store, &key).await?;
        if let Some((_, current)) = &current {
            validate_key(keys, cell, current, &key)?;
        }
        if pointer.schema_version() == 1 {
            return if current.is_some_and(|(_, current)| current == *pointer) {
                Ok(PointerOutcome::Unchanged)
            } else {
                Err(EvidenceError::InvalidInput("a historical digest-key pointer is read-only".to_owned()))
            };
        }
        let written = match current {
            None => (store.put_create(&key, bytes.clone()).await, PointerOutcome::Created),
            Some((_, current)) if current == *pointer => return Ok(PointerOutcome::Unchanged),
            Some((etag, current)) => {
                let forward = current.head == pointer.head
                    || git
                        .is_ancestor(&ObjectId(current.head.clone()), &ObjectId(pointer.head.clone()))
                        .await?
                        == Some(true);
                if !forward {
                    return Ok(PointerOutcome::Refused);
                }
                (store.put_match(&key, &etag, bytes.clone()).await, PointerOutcome::Advanced)
            }
        };
        match written {
            (Ok(PutOutcome::Written(_)), outcome) => return Ok(outcome),
            (Ok(PutOutcome::ConditionFailed), _) => {}
            // The write may have committed; the reread at the top of the next
            // round finds this pointer (`Unchanged`) or decides again.
            (Err(EvidenceError::Unavailable(_)), _) => {}
            (Err(error), _) => return Err(error),
        }
    }
    Err(EvidenceError::Unavailable(format!(
        "{}: the pointer changed under each of {APPEND_ROUNDS} rounds",
        key.0
    )))
}

fn validate_key(keys: &Keys, cell: &CellKey, pointer: &MainPointer, key: &ObjectKey) -> Result<(), EvidenceError> {
    let segments: Vec<_> = pointer.inputs.split('/').collect();
    let bound = InputDescriptor::from_segments(&segments)
        .and_then(|inputs| keys.bound_revision(&pointer.revision, &Scope::Main, cell, &inputs));
    if bound.is_none() {
        return Err(EvidenceError::Malformed {
            key: key.0.clone(),
            reason: format!("names revision {}, which is not this cell's revision", pointer.revision),
        });
    }
    Ok(())
}

async fn read(store: &dyn ObjectStore, key: &ObjectKey) -> Result<Option<(ETag, MainPointer)>, EvidenceError> {
    let Some(body) = store.get(key, CONTROL_DOCUMENT_LIMIT as u64).await? else {
        return Ok(None);
    };
    let etag = body.meta.etag.clone();
    let bytes = body.bytes().await?;
    let pointer = MainPointer::load(&bytes).map_err(|error| error.into_stored_error(&key.0))?;
    Ok(Some((etag, pointer)))
}
