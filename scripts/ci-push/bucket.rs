//! The evidence bucket, through the `evidence-client` library: the evidence
//! authority, read once per push, and the in-process evaluation, recording,
//! and publication the `r2` path makes.
//!
//! The library is async; this is the one blocking facade around it, a
//! current-thread runtime that lives for one push. The authority decides
//! which path every later step takes (`evidence-client/docs/cutover.md`):
//! `notes` keeps the Python Git-note helpers, `paused` reuses and uploads
//! nothing, and `r2` uses only the library.

use std::path::Path;
use std::sync::Arc;

use evidence_client::git_inputs::ObjectId;
use evidence_client::migration::AuthorityReading;
use evidence_client::pending::PendingStore;
use evidence_client::recording::{self, NativeFiles, Recorded, RecordingRequest};
use evidence_client::{
    EvidenceError, GitObjects, ObjectStore, RepositoryContext, VerificationRequest, VerificationResult,
};

pub use evidence_client::migration::Authority;

use super::PushSession;

/// What [`PushSession::evidence_store`] found on this host.
#[derive(Clone)]
pub enum EvidenceStore {
    Unconfigured,
    Invalid(String),
    Configured(Arc<dyn ObjectStore>),
}

/// The push's evidence authority, and the runtime, store, and checkout
/// objects every library call of the push shares.
pub(super) struct Bucket {
    reading: AuthorityReading,
    /// `None` only when no runtime could be started.
    runtime: Option<tokio::runtime::Runtime>,
    /// `None` unless a usable store is configured; a `paused` push without
    /// one still records locally.
    store: EvidenceStore,
    /// The developer checkout's objects, opened on first use.
    git: Option<Arc<dyn GitObjects>>,
}

/// The repository `ci-push` reads and writes evidence for.
pub(super) fn context() -> RepositoryContext {
    RepositoryContext::rusty_biscuit()
}

impl Bucket {
    /// Read authority once and retain the separate optional storage capability.
    pub(super) fn read(session: &mut dyn PushSession) -> Self {
        match tokio::runtime::Builder::new_current_thread().enable_all().build() {
            Ok(runtime) => {
                let reading = session.evidence_authority(&runtime);
                let store = if reading.authority == Authority::R2 {
                    let _entered = runtime.enter();
                    session.evidence_store()
                } else {
                    EvidenceStore::Unconfigured
                };
                Self { reading, runtime: Some(runtime), store, git: None }
            }
            Err(error) => Self {
                reading: AuthorityReading::unavailable(&context(), format!("the evidence client's runtime could not start: {error}")),
                runtime: None,
                store: EvidenceStore::Unconfigured,
                git: None,
            },
        }
    }

    pub(super) fn authority(&self) -> Authority {
        self.reading.authority
    }

    /// Where the reading came from, for the messages that explain it.
    pub(super) fn source(&self) -> String {
        format!("{}: {}", self.reading.source_name(), self.reading.reason())
    }

    pub(super) fn evaluate(
        &mut self,
        session: &mut dyn PushSession,
        request: &VerificationRequest,
    ) -> Result<VerificationResult, EvidenceError> {
        let git = self.git(session)?;
        session.evaluate_evidence(self.runtime()?, git.as_ref(), &self.store, request)
    }

    /// `commit`'s root tree in the developer checkout.
    pub(super) fn commit_tree(
        &mut self,
        session: &mut dyn PushSession,
        commit: &ObjectId,
    ) -> Result<Option<ObjectId>, EvidenceError> {
        let git = self.git(session)?;
        self.runtime()?.block_on(git.commit_tree(commit))
    }

    /// Stages `request` as a pending bundle under `evidence_dir`; nothing is
    /// sent, and no store is needed.
    pub(super) fn record(
        &mut self,
        session: &mut dyn PushSession,
        request: &RecordingRequest,
        evidence_dir: &Path,
    ) -> Result<Recorded, EvidenceError> {
        let git = self.git(session)?;
        let pending = PendingStore::open(evidence_dir, &context())?;
        self.runtime()?
            .block_on(recording::record(request, git.as_ref(), &NativeFiles, &pending))
    }

    /// Submit the public proof named by the staged bundle.
    pub(super) fn publish(
        &self, session: &mut dyn PushSession, remote: &str, recorded: &Recorded,
    ) -> Result<String, EvidenceError> {
        session.submit_evidence(self.runtime()?, remote, &recorded.bundle)
    }

    fn runtime(&self) -> Result<&tokio::runtime::Runtime, EvidenceError> {
        self.runtime
            .as_ref()
            .ok_or_else(|| EvidenceError::Unavailable("the evidence client's runtime did not start".to_owned()))
    }

    fn git(&mut self, session: &mut dyn PushSession) -> Result<Arc<dyn GitObjects>, EvidenceError> {
        if let Some(git) = &self.git {
            return Ok(Arc::clone(git));
        }
        let git = session.evidence_git()?;
        self.git = Some(Arc::clone(&git));
        Ok(git)
    }
}
