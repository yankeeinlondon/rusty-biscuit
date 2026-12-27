//! The SDK-independent object-store seam.
//!
//! Production wraps an S3 client configured for R2; tests inject a scripted
//! in-process store. Conditional writes are the only concurrency control the
//! bucket offers, so the seam exposes them directly: create-only and
//! replace-if-ETag-matches.

use std::pin::Pin;

use async_trait::async_trait;
use bytes::Bytes;
use futures_core::Stream;

use crate::error::EvidenceError;

pub mod append;
pub mod meter;
pub mod plans;
pub mod pointer;
pub mod r2;

/// A full object key, `rb/...`, already segment-encoded.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ObjectKey(pub String);

/// An entity tag exactly as the store returned it, quotes included. Opaque:
/// never parsed, normalized, or compared other than byte for byte.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ETag(pub String);

/// What `head` and a listing report about one object.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ObjectMeta {
    pub key: ObjectKey,
    pub etag: ETag,
    pub size: u64,
}

/// A streamed object body. A reader must stop, with an error, once more than
/// `limit` bytes arrive; `limit` is the bound the caller asked for, not the
/// object's declared length.
pub struct ObjectBody {
    pub meta: ObjectMeta,
    pub limit: u64,
    pub chunks: Pin<Box<dyn Stream<Item = Result<Bytes, EvidenceError>> + Send>>,
}

impl ObjectBody {
    /// The whole body.
    ///
    /// # Errors
    ///
    /// [`EvidenceError::Malformed`] as soon as more than `limit` bytes have
    /// arrived (the rest is never read), or the stream's own error.
    pub async fn bytes(mut self) -> Result<Vec<u8>, EvidenceError> {
        let mut bytes = Vec::new();
        let mut read = 0;
        while let Some(chunk) = self.next_chunk(&mut read).await? {
            bytes.extend_from_slice(&chunk);
        }
        Ok(bytes)
    }

    /// The body's SHA-256 (lowercase hex) and length, hashed as it streams so
    /// a 64 MiB blob is never held in memory.
    ///
    /// # Errors
    ///
    /// As [`Self::bytes`].
    pub async fn sha256(mut self) -> Result<(String, u64), EvidenceError> {
        let mut hasher = biscuit_hash::Sha256Hasher::new();
        let mut length = 0;
        while let Some(chunk) = self.next_chunk(&mut length).await? {
            hasher.update(&chunk);
        }
        Ok((hasher.finalize(), length))
    }

    /// The next chunk, with `read` advanced past it.
    async fn next_chunk(&mut self, read: &mut u64) -> Result<Option<Bytes>, EvidenceError> {
        let Some(chunk) = std::future::poll_fn(|context| self.chunks.as_mut().poll_next(context)).await
        else {
            return Ok(None);
        };
        let chunk = chunk?;
        *read += chunk.len() as u64;
        if *read > self.limit {
            return Err(EvidenceError::Malformed {
                key: self.meta.key.0.clone(),
                reason: format!("is larger than the {}-byte limit", self.limit),
            });
        }
        Ok(Some(chunk))
    }
}

/// Outcome of a conditional write.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PutOutcome {
    /// The write happened; the new object's tag.
    Written(ETag),
    /// The condition failed: the key already existed (create-only) or held a
    /// different tag (match). Nothing was written.
    ConditionFailed,
}

/// One page of a prefix listing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListPage {
    pub objects: Vec<ObjectMeta>,
    /// Present when another page follows.
    pub continuation: Option<String>,
}

#[async_trait]
pub trait ObjectStore: Send + Sync {
    /// Read an object, or `Ok(None)` when it is absent.
    async fn get(&self, key: &ObjectKey, limit: u64) -> Result<Option<ObjectBody>, EvidenceError>;
    /// Write only if no object exists at `key`.
    async fn put_create(&self, key: &ObjectKey, body: Bytes) -> Result<PutOutcome, EvidenceError>;
    /// Replace only if the current object's tag is `expected`.
    async fn put_match(
        &self,
        key: &ObjectKey,
        expected: &ETag,
        body: Bytes,
    ) -> Result<PutOutcome, EvidenceError>;
    async fn head(&self, key: &ObjectKey) -> Result<Option<ObjectMeta>, EvidenceError>;
    /// One page of the objects whose key starts with `prefix`, which need not
    /// end at a `/`.
    async fn list_page(
        &self,
        prefix: &ObjectKey,
        continuation: Option<&str>,
    ) -> Result<ListPage, EvidenceError>;
    async fn delete(&self, key: &ObjectKey) -> Result<(), EvidenceError>;
}
