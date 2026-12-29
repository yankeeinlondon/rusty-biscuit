//! The evidence bucket, through the `evidence-client` library: the evidence
//! authority and the activation decided with it, read once per push, and the
//! in-process evaluation, recording, and storing the `r2` path makes.
//!
//! The library is async; this is the one blocking facade around it, a
//! current-thread runtime that lives for one push. The authority decides
//! which path every later step takes (`evidence-client/docs/cutover.md`):
//! `paused` reuses and uploads nothing, and `r2` reuses and stores. An
//! authority document that still says `notes` is handled as `paused`, because
//! no Git-note path is left. Under `r2` the activation
//! (`evidence-client/docs/cutover.md#activate-the-attempt-proof-generations`)
//! selects the generations written, or refuses credit and new writes.

use std::path::Path;
use std::sync::Arc;

use evidence_client::activation::{Activation, Capabilities, PinReading, decide};
use evidence_client::migration::AuthorityReading;
use evidence_client::git_inputs::ObjectId;
use evidence_client::keys::{CellKey, Keys, Scope};
use evidence_client::pending::{PendingBundle, PendingStore, store_directly};
use evidence_client::plan_contract::PolicyDate;
use evidence_client::plan_contract::transport::CommitPlan;
use evidence_client::plan_publication::publish_commit_plan;
use evidence_client::storage::plans::get_commit_plan;
use evidence_client::qualification::Plan;
use evidence_client::recording::{NativeFiles, RetryChain, recorded_failure_chain, tested_scope};
use evidence_client::recording::capture::{self, ActualBuild, FinishRequest, Finished, LocalCommand, Session};
use evidence_client::recording::staged::{self, ReceiptContext, ReceiptHost};
use evidence_client::canonical::canonical;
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
    activation: Activation,
    /// `None` only when no runtime could be started.
    runtime: Option<tokio::runtime::Runtime>,
    /// `None` unless a usable store is configured; a `paused` push without
    /// one still records locally.
    store: EvidenceStore,
    /// The bucket under this host's writer key, read on first use.
    writer: Option<Arc<dyn ObjectStore>>,
    /// The developer checkout's objects, opened on first use.
    git: Option<Arc<dyn GitObjects>>,
}

/// The repository `ci-push` reads and writes evidence for.
pub(super) fn context() -> RepositoryContext {
    RepositoryContext::rusty_biscuit()
}

impl Bucket {
    /// Read authority and activation once and retain the separate optional
    /// storage capability.
    pub(super) fn read(session: &mut dyn PushSession) -> Self {
        match tokio::runtime::Builder::new_current_thread().enable_all().build() {
            Ok(runtime) => {
                let (reading, activation) = session.evidence_activation(&runtime);
                let store = if reading.authority == Authority::R2 {
                    let _entered = runtime.enter();
                    session.evidence_store()
                } else {
                    EvidenceStore::Unconfigured
                };
                Self { reading, activation, runtime: Some(runtime), store, writer: None, git: None }
            }
            Err(error) => {
                let reading = AuthorityReading::unavailable(
                    &context(), format!("the evidence client's runtime could not start: {error}"),
                );
                let activation = decide(reading.authority, &PinReading::Unread, &Capabilities::runtime());
                Self { reading, activation, runtime: None, store: EvidenceStore::Unconfigured, writer: None, git: None }
            }
        }
    }

    /// `R2` or `Paused`: a document naming the retired `notes` pauses.
    pub(super) fn authority(&self) -> Authority {
        match self.reading.authority {
            Authority::Notes | Authority::Paused => Authority::Paused,
            Authority::R2 => Authority::R2,
        }
    }

    pub(super) fn activation(&self) -> &Activation {
        &self.activation
    }

    /// Where the reading came from, for the messages that explain it.
    pub(super) fn source(&self) -> String {
        let retired = match self.reading.authority {
            Authority::Notes => "the authority is notes, which is retired; ",
            Authority::Paused | Authority::R2 => "",
        };
        format!("{}: {retired}{}", self.reading.source_name(), self.reading.reason())
    }

    pub(super) fn evaluate(
        &mut self,
        session: &mut dyn PushSession,
        request: &VerificationRequest,
    ) -> Result<VerificationResult, EvidenceError> {
        let git = self.git(session)?;
        session.evaluate_evidence(self.runtime()?, git.as_ref(), &self.store, request)
    }

    /// Finishes the captured run `request` names, staging it as a pending
    /// bundle under `evidence_dir`; nothing is sent, and no store is needed.
    pub(super) fn finish(
        &mut self,
        session: &mut dyn PushSession,
        request: &FinishRequest,
        evidence_dir: &Path,
    ) -> Result<Finished, EvidenceError> {
        let git = self.git(session)?;
        let pending = PendingStore::open(evidence_dir, &context())?;
        let inspector = session.checkout_inspector();
        self.runtime()?
            .block_on(capture::finish(request, inspector, git.as_ref(), &NativeFiles, &pending))
    }

    /// The version-2 validation receipt of the reports staged under `stage`
    /// (`recording::staged::record_cells`, what `evidence-client
    /// record-cells` records), bound to `context` and naming `host`, as the
    /// canonical bytes and a newline.
    pub(super) fn hook_receipt(
        &mut self, session: &mut dyn PushSession, context: &ReceiptContext<'_>, host: &ReceiptHost, stage: &Path,
    ) -> Result<Vec<u8>, EvidenceError> {
        let git = self.git(session)?;
        let receipt = self.runtime()?.block_on(staged::record_cells(git.as_ref(), context, host, stage, None))?;
        Ok(format!("{}\n", canonical(&receipt)).into_bytes())
    }

    /// The command observation of a lint or check the gates ran in
    /// `capture`'s session (`capture::local_command`).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn local_command(
        &mut self,
        session: &mut dyn PushSession,
        capture: &Session,
        cell: &CellKey,
        status: &[u8],
        completion: Option<&[u8]>,
        argv: Vec<String>,
        build: Option<ActualBuild>,
    ) -> Result<LocalCommand, EvidenceError> {
        let git = self.git(session)?;
        self.runtime()?
            .block_on(capture::local_command(capture, &context(), git.as_ref(), cell, status, completion, argv, build))
    }

    /// The stored failure of `cell` at `head` that a run starting now replaces
    /// (`recording::recorded_failure_chain`).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn failure_chain(
        &mut self, session: &mut dyn PushSession, scope: &Scope, plan: &Plan, cell: &CellKey, head: &ObjectId, tree: &ObjectId,
        results: &[String],
    ) -> Result<Option<RetryChain>, EvidenceError> {
        let git = self.git(session)?;
        let writer = self.writer(session)?;
        self.runtime()?.block_on(recorded_failure_chain(
            writer.as_ref(), git.as_ref(), &context(), scope, plan, cell, head, tree, results,
        ))
    }

    /// Stores every result of the staged bundle.
    pub(super) fn publish(&mut self, session: &mut dyn PushSession, bundle: &PendingBundle) -> Result<(), EvidenceError> {
        let writer = self.writer(session)?;
        self.runtime()?.block_on(store_directly(&context(), writer.as_ref(), bundle)).map(|_| ())
    }

    /// The list of tests stored for `commit`, with its record.
    pub(super) fn stored_list(
        &mut self, session: &mut dyn PushSession, commit: gix::ObjectId,
    ) -> Result<Option<(CommitPlan, Vec<u8>)>, EvidenceError> {
        let writer = self.writer(session)?;
        let commit = ObjectId(commit.to_string());
        self.runtime()?.block_on(get_commit_plan(writer.as_ref(), &Keys::new(&context()), &commit))
    }

    /// Stores `plan` as the one list of tests of the commit it plans.
    pub(super) fn store_list(
        &mut self, session: &mut dyn PushSession, plan: &[u8], today: PolicyDate,
    ) -> Result<CommitPlan, EvidenceError> {
        let writer = self.writer(session)?;
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |elapsed| elapsed.as_secs());
        self.runtime()?.block_on(publish_commit_plan(writer.as_ref(), &Keys::new(&context()), plan, today, now))
    }

    /// Whether this machine holds a key that stores results.
    pub(super) fn require_writer(&mut self, session: &mut dyn PushSession) -> Result<(), EvidenceError> {
        self.writer(session).map(|_| ())
    }

    /// The scope of results tested at `head`, a commit `main` reaches.
    pub(super) fn main_scope(
        &mut self, session: &mut dyn PushSession, head: gix::ObjectId, main: gix::ObjectId,
    ) -> Result<Scope, EvidenceError> {
        let git = self.git(session)?;
        let (head, main) = (ObjectId(head.to_string()), ObjectId(main.to_string()));
        self.runtime()?.block_on(tested_scope(&context(), git.as_ref(), &head, Some(&main), None)).map(|(scope, _)| scope)
    }

    fn writer(&mut self, session: &mut dyn PushSession) -> Result<Arc<dyn ObjectStore>, EvidenceError> {
        if let Some(writer) = &self.writer {
            return Ok(Arc::clone(writer));
        }
        let writer = {
            let _entered = self.runtime()?.enter();
            session.evidence_writer()?
        };
        self.writer = Some(Arc::clone(&writer));
        Ok(writer)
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
