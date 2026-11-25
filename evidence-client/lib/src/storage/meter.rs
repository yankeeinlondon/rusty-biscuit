//! A read-only, metered view of a store, for commands that report what a
//! read cost: `failure-report preview` and `evaluate` print it, so a live
//! preview shows the bucket operations and bytes a report needs.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use async_trait::async_trait;
use bytes::Bytes;

use super::{ETag, ListPage, ObjectBody, ObjectKey, ObjectMeta, ObjectStore, PutOutcome};
use crate::error::EvidenceError;

/// What a [`ReadMeter`] has forwarded. Each count is a logical request
/// (transport retries are not repeated); `bytes` is the declared size of
/// every object body returned, and an absent object adds nothing.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ReadCounts {
    pub gets: u64,
    pub heads: u64,
    pub list_pages: u64,
    pub bytes: u64,
}

/// Forwards reads to `inner` and counts them. Every write and delete is
/// refused before it reaches `inner`, so a command run through the meter
/// cannot change the bucket.
pub struct ReadMeter {
    inner: Arc<dyn ObjectStore>,
    gets: AtomicU64,
    heads: AtomicU64,
    list_pages: AtomicU64,
    bytes: AtomicU64,
}

impl ReadMeter {
    pub fn new(inner: Arc<dyn ObjectStore>) -> Self {
        Self {
            inner,
            gets: AtomicU64::new(0),
            heads: AtomicU64::new(0),
            list_pages: AtomicU64::new(0),
            bytes: AtomicU64::new(0),
        }
    }

    /// Everything forwarded so far.
    pub fn counts(&self) -> ReadCounts {
        ReadCounts {
            gets: self.gets.load(Ordering::Relaxed),
            heads: self.heads.load(Ordering::Relaxed),
            list_pages: self.list_pages.load(Ordering::Relaxed),
            bytes: self.bytes.load(Ordering::Relaxed),
        }
    }

    fn refuse(action: &str, key: &ObjectKey) -> EvidenceError {
        EvidenceError::InvalidInput(format!("a metered read-only store does not {action} {}", key.0))
    }
}

#[async_trait]
impl ObjectStore for ReadMeter {
    async fn get(&self, key: &ObjectKey, limit: u64) -> Result<Option<ObjectBody>, EvidenceError> {
        self.gets.fetch_add(1, Ordering::Relaxed);
        let body = self.inner.get(key, limit).await?;
        if let Some(body) = &body {
            self.bytes.fetch_add(body.meta.size, Ordering::Relaxed);
        }
        Ok(body)
    }

    async fn put_create(&self, key: &ObjectKey, _: Bytes) -> Result<PutOutcome, EvidenceError> {
        Err(Self::refuse("write", key))
    }

    async fn put_match(&self, key: &ObjectKey, _: &ETag, _: Bytes) -> Result<PutOutcome, EvidenceError> {
        Err(Self::refuse("write", key))
    }

    async fn head(&self, key: &ObjectKey) -> Result<Option<ObjectMeta>, EvidenceError> {
        self.heads.fetch_add(1, Ordering::Relaxed);
        self.inner.head(key).await
    }

    async fn list_page(&self, prefix: &ObjectKey, continuation: Option<&str>) -> Result<ListPage, EvidenceError> {
        self.list_pages.fetch_add(1, Ordering::Relaxed);
        self.inner.list_page(prefix, continuation).await
    }

    async fn delete(&self, key: &ObjectKey) -> Result<(), EvidenceError> {
        Err(Self::refuse("delete", key))
    }
}
