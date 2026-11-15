//! [`EvidenceClient`]: the operations callers invoke, over injected services.

use std::path::Path;
use std::sync::Arc;
use std::time::SystemTime;

use async_trait::async_trait;

use crate::error::EvidenceError;
use crate::git_inputs::GitObjects;
use crate::keys::RepositoryContext;
use crate::pending::{AppendResult, PendingBundle};
use crate::promotion::{Forge, PromotionBoundary, PromotionRequest};
use crate::qualification::{VerificationRequest, VerificationResult};
use crate::release::{PreparedPublication, ReadinessReport, ReleaseRequest};
use crate::retention::{RetentionCertificate, RetentionRequest};
use crate::storage::ObjectStore;

/// Time as the client sees it. Injected so retention grace periods and sweep
/// spacing are tested by advancing a clock, never by sleeping.
pub trait Clock: Send + Sync {
    fn now(&self) -> SystemTime;
}

pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> SystemTime {
        SystemTime::now()
    }
}

/// Report and proof bytes on the local host, addressed by native path.
#[async_trait]
pub trait LocalBytes: Send + Sync {
    /// `Ok(None)` when nothing exists at `path`.
    async fn read(&self, path: &Path, limit: u64) -> Result<Option<Vec<u8>>, EvidenceError>;
}

/// Everything the client reaches outside its own process.
#[derive(Clone)]
pub struct Services {
    pub store: Arc<dyn ObjectStore>,
    pub git: Arc<dyn GitObjects>,
    pub forge: Arc<dyn Forge>,
    pub clock: Arc<dyn Clock>,
    pub local: Arc<dyn LocalBytes>,
}

pub struct EvidenceClient {
    context: RepositoryContext,
    #[allow(dead_code)] // read by the operations as they are implemented
    services: Services,
}

impl EvidenceClient {
    pub fn new(context: RepositoryContext, services: Services) -> Self {
        Self { context, services }
    }

    pub fn context(&self) -> &RepositoryContext {
        &self.context
    }

    /// Decide every requested cell: exactly one decision each, plus the
    /// accepted and rejected projections.
    pub async fn evaluate(
        &self,
        _request: &VerificationRequest,
    ) -> Result<VerificationResult, EvidenceError> {
        Err(EvidenceError::Unimplemented("evaluate"))
    }

    /// Publish a retained bundle: blobs, then the immutable revision, then the
    /// index, then any pointer.
    pub async fn append(&self, _bundle: &PendingBundle) -> Result<AppendResult, EvidenceError> {
        Err(EvidenceError::Unimplemented("append"))
    }

    pub async fn promote(
        &self,
        _request: &PromotionRequest,
    ) -> Result<PromotionBoundary, EvidenceError> {
        Err(EvidenceError::Unimplemented("promote"))
    }

    pub async fn certify_retention(
        &self,
        _request: &RetentionRequest,
    ) -> Result<RetentionCertificate, EvidenceError> {
        Err(EvidenceError::Unimplemented("certify_retention"))
    }

    /// Read-only: whether the release scope's cells are proven on every
    /// environment.
    pub async fn release_ready(
        &self,
        _request: &ReleaseRequest,
    ) -> Result<ReadinessReport, EvidenceError> {
        Err(EvidenceError::Unimplemented("release_ready"))
    }

    pub async fn authorize_release(
        &self,
        _request: &ReleaseRequest,
    ) -> Result<PreparedPublication, EvidenceError> {
        Err(EvidenceError::Unimplemented("authorize_release"))
    }
}
