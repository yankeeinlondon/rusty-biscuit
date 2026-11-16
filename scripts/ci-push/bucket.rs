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
use evidence_client::keys::Keys;
use evidence_client::migration::{AuthorityReading, AuthoritySource, read_authority};
use evidence_client::pending::PendingStore;
use evidence_client::promotion::{PullRequestFacts, PullRequestPage, ReleaseFacts};
use evidence_client::recording::{self, NativeFiles, Recorded, RecordingRequest, RunOutcome};
use evidence_client::{
    EvidenceClient, EvidenceError, Forge, GitObjects, ObjectStore, RepositoryContext, Services,
    SystemClock, VerificationRequest, VerificationResult,
};

pub use evidence_client::migration::Authority;

use super::PushSession;

/// What [`PushSession::evidence_store`] found on this host.
#[derive(Clone)]
pub enum EvidenceStore {
    /// No `EVIDENCE_R2_*` variables and no host configuration file: the
    /// Git-note path is authoritative without any read.
    Unconfigured,
    /// A configuration exists but cannot be used. Read as `paused`, like an
    /// unreadable cutover document, so a broken configuration can neither
    /// reuse nor publish on either path.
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
    store: Option<Arc<dyn ObjectStore>>,
    /// The developer checkout's objects, opened on first use.
    git: Option<Arc<dyn GitObjects>>,
}

/// The repository `ci-push` reads and writes evidence for.
pub(super) fn context() -> RepositoryContext {
    RepositoryContext::rusty_biscuit()
}

impl Bucket {
    /// Reads the authority once. An unconfigured host reads nothing.
    pub(super) fn read(session: &mut dyn PushSession) -> Self {
        let paused = |why: String| AuthorityReading {
            authority: Authority::Paused,
            source: AuthoritySource::Unreadable(why),
        };
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build();
        let (runtime, store) = match runtime {
            Ok(runtime) => {
                // The store is built inside the runtime: its HTTP client may need one.
                let store = {
                    let _entered = runtime.enter();
                    session.evidence_store()
                };
                (Some(runtime), Ok(store))
            }
            Err(error) => (None, Err(error)),
        };
        let mut bucket = Bucket {
            reading: AuthorityReading::unconfigured(),
            runtime,
            store: None,
            git: None,
        };
        bucket.reading = match store {
            Ok(EvidenceStore::Unconfigured) => AuthorityReading::unconfigured(),
            Ok(EvidenceStore::Invalid(why)) => {
                paused(format!("the evidence store configuration cannot be used: {why}"))
            }
            Ok(EvidenceStore::Configured(store)) => {
                let keys = Keys::new(&context());
                let runtime = bucket.runtime.as_ref().expect("a store is only read inside a runtime");
                let reading = runtime.block_on(read_authority(Some(store.as_ref()), &keys));
                bucket.store = Some(store);
                reading
            }
            Err(error) => match session.evidence_store() {
                EvidenceStore::Unconfigured => AuthorityReading::unconfigured(),
                _ => paused(format!("the evidence client's runtime could not start: {error}")),
            },
        };
        bucket
    }

    pub(super) fn authority(&self) -> Authority {
        self.reading.authority
    }

    /// Where the reading came from, for the messages that explain it.
    pub(super) fn source(&self) -> String {
        match &self.reading.source {
            AuthoritySource::Unconfigured => "no evidence store is configured".to_owned(),
            AuthoritySource::Absent => "the bucket holds no cutover document".to_owned(),
            AuthoritySource::Stored(stored) => format!("rb/control/cutover.json: {}", stored.reason),
            AuthoritySource::Unreadable(why) => format!("the cutover document cannot be read: {why}"),
        }
    }

    pub(super) fn evaluate(
        &mut self,
        session: &mut dyn PushSession,
        request: &VerificationRequest,
    ) -> Result<VerificationResult, EvidenceError> {
        let client = self.client(session)?;
        self.runtime()?.block_on(client.evaluate(request))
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

    /// One upload attempt of a staged bundle.
    pub(super) fn publish(
        &mut self,
        session: &mut dyn PushSession,
        recorded: &Recorded,
    ) -> Result<RunOutcome, EvidenceError> {
        let client = self.client(session)?;
        Ok(self.runtime()?.block_on(recording::publish(&client, recorded)))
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

    fn client(&mut self, session: &mut dyn PushSession) -> Result<EvidenceClient, EvidenceError> {
        let store = self
            .store
            .clone()
            .ok_or_else(|| EvidenceError::Unavailable("no usable evidence store is configured".to_owned()))?;
        let services = Services {
            store,
            git: self.git(session)?,
            forge: Arc::new(NoForge),
            clock: Arc::new(SystemClock),
            local: Arc::new(NativeFiles),
        };
        Ok(EvidenceClient::new(context(), services))
    }
}

/// A hook reads and writes branch scopes, whose identity it derives from
/// the pushed ref; it never asks GitHub about a pull request.
struct NoForge;

impl NoForge {
    fn refused() -> EvidenceError {
        EvidenceError::InvalidInput("ci-push reads nothing from GitHub through the evidence client".to_owned())
    }
}

#[async_trait::async_trait]
impl Forge for NoForge {
    async fn pull_request(&self, _: u64) -> Result<Option<PullRequestFacts>, EvidenceError> {
        Err(Self::refused())
    }
    async fn merged_pull_requests(&self, _: Option<&str>) -> Result<PullRequestPage, EvidenceError> {
        Err(Self::refused())
    }
    async fn branch_head(&self, _: &str) -> Result<Option<ObjectId>, EvidenceError> {
        Err(Self::refused())
    }
    async fn tag_target(&self, _: &str) -> Result<Option<ObjectId>, EvidenceError> {
        Err(Self::refused())
    }
    async fn release(&self, _: &str) -> Result<Option<ReleaseFacts>, EvidenceError> {
        Err(Self::refused())
    }
}
