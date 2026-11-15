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
    /// Maintenance only: ordinary evaluation never lists.
    async fn list_page(
        &self,
        prefix: &ObjectKey,
        continuation: Option<&str>,
    ) -> Result<ListPage, EvidenceError>;
    async fn delete(&self, key: &ObjectKey) -> Result<(), EvidenceError>;
}
