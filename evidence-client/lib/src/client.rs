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
    pub(crate) context: RepositoryContext,
    pub(crate) services: Services,
}

impl EvidenceClient {
    pub fn new(context: RepositoryContext, services: Services) -> Self {
        Self { context, services }
    }

    pub fn context(&self) -> &RepositoryContext {
        &self.context
    }

    /// Decide every requested cell: exactly one decision each, plus the
    /// accepted, rejected, and blocker projections.
    ///
    /// Lists each scope's indexes, reads only the ones the request needs
    /// (with their revisions, attachment blobs, and `legacy/` receipts),
    /// lists again before returning, and reevaluates when one changed. See
    /// `evidence-client/docs/qualification.md`.
    ///
    /// # Errors
    ///
    /// `InvalidInput` for a request this client cannot evaluate (another
    /// repository, a head Git does not hold, an unverified pull request),
    /// before any storage read; `IncompatibleVersion` for a stored document
    /// of another generation; `Unauthorized` or `Unavailable` when storage
    /// cannot answer or evidence kept changing. None of these makes a cell
    /// reusable.
    pub async fn evaluate(
        &self,
        request: &VerificationRequest,
    ) -> Result<VerificationResult, EvidenceError> {
        crate::qualification::evaluate(&self.context, &self.services, request).await
    }

    /// The verified observations behind each decision `evaluate` would make
    /// for a `main` request with no inbox: every qualifying candidate before
    /// order reduction and its surviving frontier, the report and expected
    /// listing bytes each cites (verified against its own digests), and the
    /// rechecked read versions.
    ///
    /// Each of `retained` is a `main/` cell index key read on its own, under
    /// the cell and input key it spells (a finding's original record, whose
    /// inputs may since have changed). Its observations are validated at
    /// their own tested revision and returned apart from the resolution:
    /// they grant no coverage credit. See
    /// `evidence-client/docs/qualification.md`.
    ///
    /// # Errors
    ///
    /// As [`Self::evaluate`], plus `InvalidInput` for a request scope other
    /// than `main` or a retained key that is not a `main/` cell index key of
    /// this repository.
    pub async fn observe_cells(
        &self,
        request: &VerificationRequest,
        retained: &[crate::storage::ObjectKey],
    ) -> Result<crate::qualification::ObservedCells, EvidenceError> {
        crate::qualification::observe(&self.context, &self.services, request, retained).await
    }

    /// Publish one staged bundle, target by target, through the append
    /// protocol (blobs, then the immutable revision, then the index), and
    /// acknowledge each target only once its append returned. The bundle is
    /// removed after its last acknowledgment and kept on any failure, which
    /// the target's outcome reports with its error class. Replay is this
    /// same call; see `evidence-client/docs/recording.md`.
    ///
    /// # Errors
    ///
    /// `InvalidInput` for a bundle of another repository; `Integrity` or
    /// `Malformed` for a bundle whose staged files are not what its ID
    /// names; `Unavailable` when the bundle's directory cannot be read or
    /// its acknowledgment state cannot be written. A storage failure is a
    /// target outcome, not an error.
    pub async fn append(&self, bundle: &PendingBundle) -> Result<AppendResult, EvidenceError> {
        crate::pending::publish(&self.context, self.services.store.as_ref(), bundle).await
    }

    /// Reconcile input that reached durable storage after its merge boundary.
    pub async fn reconcile_late(
        &self, scope: &crate::keys::Scope, source: &crate::git_inputs::ObjectId, branch: &str,
    ) -> Result<(), EvidenceError> {
        crate::promotion::reconcile_late(&self.context, &self.services, scope, source, branch).await
    }

    pub async fn promote(
        &self,
        request: &PromotionRequest,
    ) -> Result<PromotionBoundary, EvidenceError> {
        crate::promotion::promote(&self.context, &self.services, request).await
    }

    /// What `main` owes at `head` on `environments`: every entry of every list
    /// that landed since each was last complete, less the ones a stored result
    /// closes. See `evidence-client/docs/open-work.md`.
    ///
    /// # Errors
    ///
    /// As [`crate::open_work::derive`].
    pub async fn open_work(
        &self, head: &crate::git_inputs::ObjectId, environments: &[&str],
    ) -> Result<crate::open_work::OpenWork, EvidenceError> {
        crate::open_work::derive(&self.context, &self.services, head, environments).await
    }

    /// Promote every landed list's results and move each of `environments` to
    /// the newest commit it has nothing open before.
    ///
    /// # Errors
    ///
    /// As [`crate::open_work::advance`].
    pub async fn advance_complete(
        &self, head: &crate::git_inputs::ObjectId, environments: &[&str],
    ) -> Result<Vec<crate::open_work::CompleteThrough>, EvidenceError> {
        crate::open_work::advance(&self.context, &self.services, head, environments).await
    }

    /// Set the commit of `main` `environment` starts from.
    ///
    /// # Errors
    ///
    /// As [`crate::open_work::start_at`].
    pub async fn start_complete_at(
        &self, environment: &str, commit: &crate::git_inputs::ObjectId,
    ) -> Result<crate::open_work::CompleteThrough, EvidenceError> {
        crate::open_work::start_at(&self.context, &self.services, environment, commit).await
    }

    /// Run one retention request: a full maintenance sweep or one closed
    /// pull request's cleanup. Records are compacted by conditional index
    /// writes and indexes are never deleted; a revision or blob is deleted
    /// only when two complete sweeps at least 24 hours apart agree nothing
    /// needs it and every consulted version is unchanged just before. The
    /// certificate is stored and returned. See
    /// `evidence-client/docs/retention.md`.
    ///
    /// # Errors
    ///
    /// `InvalidInput` for another repository or a pull request the forge
    /// does not know; `Unavailable` when a listing cannot be completed, the
    /// evidence kept changing for [`crate::retention::RETENTION_ROUNDS`]
    /// rounds, or another sweep completed concurrently; `Integrity` for
    /// different bytes under a content-named key; `Unauthorized` as the store
    /// reports it. An unreadable record or unknown pinned document is not an
    /// error: it cancels deletion, which the certificate reports.
    pub async fn certify_retention(
        &self,
        request: &RetentionRequest,
    ) -> Result<RetentionCertificate, EvidenceError> {
        crate::retention::certify(&self.context, &self.services, request).await
    }

    /// Read-only: whether the release scope's cells are proven on every
    /// environment.
    pub async fn release_ready(
        &self,
        request: &ReleaseRequest,
    ) -> Result<ReadinessReport, EvidenceError> {
        crate::release::ready(&self.context, &self.services, request).await
    }

    pub async fn authorize_release(
        &self,
        request: &ReleaseRequest,
    ) -> Result<PreparedPublication, EvidenceError> {
        crate::release::authorize(&self.context, &self.services, request).await
    }
}
