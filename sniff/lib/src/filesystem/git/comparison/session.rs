//! The Git children that answer questions about one pair of commits.

use std::path::PathBuf;

use gix::ObjectId;

use super::command::{Checkout, GitRunError, Workspace};
use super::private::PrivateRepository;
use super::{ComparisonContext, MergePolicy};
use crate::process::CapturedOutput;
use crate::{Result, SniffError};

/// One pair's private repository, holding the captured history. Every query
/// about the pair goes through the same session, so all of them see the same
/// inputs.
///
/// Under [`MergePolicy::CommittedOnly`] Git works in the private repository.
/// Under [`MergePolicy::LiveDrivers`] it works in the source checkout. There
/// it uses the source's Git directory, or, while object replacements are
/// active, a private stand-in for that directory: Git has no other way to take
/// replacements than from refs, and the source's refs could change.
#[derive(Debug)]
pub(crate) struct Session<'a> {
    pub(super) context: &'a ComparisonContext,
    pub(super) private: PrivateRepository,
    stand_in_index: Option<PathBuf>,
}

impl ComparisonContext {
    /// ## Errors
    ///
    /// Also when Git could download missing objects from here on, which no
    /// comparison may cause.
    pub(crate) fn session(&self, ours: ObjectId, theirs: ObjectId) -> Result<Session<'_>> {
        let failed = |error: std::io::Error| SniffError::git("comparison storage", error);
        let snapshot = &*self.snapshot;
        let private = PrivateRepository::create(ours, theirs).map_err(failed)?;
        private.write_history(snapshot).map_err(failed)?;
        let mut stand_in_index = None;
        match self.policy {
            MergePolicy::CommittedOnly => {
                // Invalid settings leave the history readable. Whoever
                // predicts a merge asks for them, and fails, before Git runs.
                if let Ok(settings) = snapshot.merge_settings() {
                    private.write_settings(settings).map_err(failed)?;
                }
            }
            MergePolicy::LiveDrivers => {
                if !snapshot.replacements.is_empty() {
                    private.mirror_live(snapshot).map_err(failed)?;
                    stand_in_index = Some(snapshot.git_dir.join("index"));
                }
                if snapshot.has_promisor {
                    self.runner
                        .require_no_lazy_fetch(&private)
                        .map_err(|error| SniffError::git("partial clone", error))?;
                }
            }
        }
        Ok(Session { context: self, private, stand_in_index })
    }
}

impl Session<'_> {
    /// Runs `git <args>`, returning its output whatever the exit status.
    pub(crate) fn run<A: AsRef<std::ffi::OsStr>>(&self, args: &[A]) -> std::result::Result<CapturedOutput, GitRunError> {
        let snapshot = &*self.context.snapshot;
        let stand_in = self.stand_in_index.as_ref().map(|_| self.private.git_dir());
        let checkout = match self.context.policy {
            MergePolicy::CommittedOnly => Checkout::Private,
            MergePolicy::LiveDrivers => Checkout::Live {
                git_dir: stand_in.as_deref().unwrap_or(&snapshot.git_dir),
                work_tree: snapshot.work_tree.as_deref(),
                index: self.stand_in_index.as_deref(),
            },
        };
        let workspace = Workspace { private: &self.private, source_stores: &snapshot.object_stores, checkout };
        self.context.runner.run(&workspace, args)
    }

    /// The stdout of `git <args>`, which must succeed.
    pub(crate) fn query<A: AsRef<std::ffi::OsStr>>(&self, operation: &'static str, args: &[A]) -> Result<Vec<u8>> {
        let output = self.run(args).map_err(|error| SniffError::git(operation, error))?;
        if output.status.success() { Ok(output.stdout) } else { Err(failure(operation, &output)) }
    }
}

/// The error for an exit status that answers nothing. Git's own message is
/// for the reader only; no decision is taken from it.
pub(crate) fn failure(operation: &'static str, output: &CapturedOutput) -> SniffError {
    let message = String::from_utf8_lossy(&output.stderr);
    let message = message.trim();
    let separator = if message.is_empty() { "" } else { ": " };
    SniffError::git(operation, std::io::Error::other(format!("Git ended with {}{separator}{message}", output.status)))
}
