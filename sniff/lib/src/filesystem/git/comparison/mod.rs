//! Comparing two committed branch tips: how far they have diverged, and
//! whether one would merge into the other.
//!
//! A [`ComparisonContext`] holds everything a comparison reads besides the
//! two commits: the repository's object stores, effective configuration and
//! history overrides, captured once. Two contexts can therefore answer
//! differently for the same pair of commits.
//!
//! - `snapshot`: the captured inputs.
//! - `settings`: the merge settings among them, read as data.
//! - `object_stores`: where the repository's objects are, and how to name
//!   those places to Git.
//! - `private`: the temporary repository a Git child works in.
//! - `command`: starting Git, with its environment, deadline and accounting.
//! - `version`: which Git may work in a partial clone.
//! - `session`: the Git children for one pair of commits.
//! - `history`: counts and merge bases.
//! - `attributes`: whether a merge can be predicted, and the attributes for it.
//! - `prediction`: the comparison itself, and what Git's merge said.
//! - `live_fallback`: whether a live merge may do without Git.

use std::sync::Arc;

mod attributes;
mod command;
mod history;
mod live_fallback;
mod object_stores;
mod prediction;
mod private;
mod session;
mod settings;
mod snapshot;
mod version;

#[cfg(test)]
pub(super) mod test_support;

use command::GitRunner;
use snapshot::RepositorySnapshot;

pub(crate) use attributes::{SelectedPrograms, reject_external_programs};
#[cfg(test)]
pub(crate) use history::merge_bases;
pub(crate) use settings::MergeSettings;

use super::types::GitRepo;
use crate::Result;

/// One branch measured against one target tip.
///
/// The counts do not depend on which side is merged into the other.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Comparison {
    /// Commits on the branch that the target lacks.
    pub ahead: usize,
    /// Commits on the target that the branch lacks.
    pub behind: usize,
    /// Whether the merge would not conflict; `None` when Git could not tell,
    /// and always when the prediction was [`Prediction::Disabled`].
    pub is_clean: Option<bool>,
}

/// What merging a branch into a target would do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MergeState {
    /// Merging the branch into the target would not conflict (including when
    /// it has nothing to merge).
    Clean,
    /// Git would not complete the merge: contents conflict, or the histories
    /// are unrelated.
    Conflicts,
    /// Git could not try the merge.
    Unknown,
}

impl Comparison {
    /// The state to show for a branch merged into its target.
    ///
    /// A branch with nothing to merge is [`MergeState::Clean`] whatever
    /// `is_clean` says, so a caller that must tell "not checked" from "clean"
    /// reads `is_clean` instead.
    pub fn merge_state(&self) -> MergeState {
        if self.ahead == 0 {
            return MergeState::Clean;
        }
        match self.is_clean {
            Some(true) => MergeState::Clean,
            Some(false) => MergeState::Conflicts,
            None => MergeState::Unknown,
        }
    }
}

/// Which tip is merged into which.
///
/// The destination is "ours". It decides which side's attributes apply, the
/// argument order of merge drivers, and the names Git gives displaced files.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MergeDirection {
    /// The target is merged into the branch, as when a worktree takes in its
    /// base branch.
    IntoBranch,
    /// The branch is merged into the target.
    IntoTarget,
}

/// Which programs a comparison may run besides Git itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MergePolicy {
    /// None. Only committed content and attributes count, and Git runs in a
    /// private repository. A merge that a configured driver, filter or
    /// renormalization could change is not predicted.
    CommittedOnly,
    /// The merge drivers the repository configures. Git runs in the live
    /// checkout with its configuration and attributes. Git's own writes still
    /// go to temporary storage, but a driver can do anything its user can.
    LiveDrivers,
}

/// Whether a comparison should try the merge.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Prediction {
    /// Count commits only. [`Comparison::is_clean`] is `None`, even when one
    /// tip contains the other.
    Disabled,
    /// Also predict whether the merge would conflict.
    Requested,
}

/// A repository's comparison inputs, captured once and shared by every
/// comparison made from it, on any thread.
#[derive(Debug, Clone)]
pub struct ComparisonContext {
    snapshot: Arc<RepositorySnapshot>,
    policy: MergePolicy,
    runner: GitRunner,
}

impl ComparisonContext {
    /// Captures `repo`'s comparison inputs as they are now. Later changes to
    /// its configuration, replacements, grafts, shallow boundary or alternates
    /// do not reach this context.
    ///
    /// ## Errors
    ///
    /// When an input cannot be read completely or is not supported: a SHA-256
    /// or reftable repository, a malformed record in one of these files, or an
    /// environment variable such as `GIT_REPLACE_REF_BASE` that gives Git other
    /// history or objects. An invalid merge setting is not among them. It only
    /// prevents predictions.
    pub fn capture(repo: &GitRepo, policy: MergePolicy) -> Result<Self> {
        repo.with_gix(|repo| Self::capture_from(repo, policy))
    }

    pub(crate) fn capture_from(repo: &gix::Repository, policy: MergePolicy) -> Result<Self> {
        Ok(Self::from_snapshot(RepositorySnapshot::capture(repo)?, policy))
    }

    /// Whether `other` captured the same inputs under the same policy, and runs
    /// the same Git, so that every pair of commits compares alike in both.
    /// Spawn observers do not matter.
    pub fn same_inputs(&self, other: &Self) -> bool {
        self.policy == other.policy
            && (Arc::ptr_eq(&self.snapshot, &other.snapshot) || self.snapshot.same_inputs(&other.snapshot))
            && self.runner.same_program(&other.runner)
    }

    fn from_snapshot(snapshot: RepositorySnapshot, policy: MergePolicy) -> Self {
        let runner = GitRunner::outside(snapshot.repository_roots());
        Self { snapshot: Arc::new(snapshot), policy, runner }
    }

    /// Calls `observer` with the arguments of every Git process this context
    /// starts, on the thread that started it. A process is reported once it
    /// exists, even if it fails later; an attempt that started none is not.
    #[must_use]
    pub fn with_spawn_observer(mut self, observer: fn(&[&str])) -> Self {
        self.runner = self.runner.with_observer(observer);
        self
    }
}

const _: () = {
    const fn shared<T: Send + Sync>() {}
    shared::<ComparisonContext>();
};

#[cfg(test)]
#[path = "isolation_tests.rs"]
mod isolation_tests;

#[cfg(test)]
#[path = "tests.rs"]
mod prediction_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merge_state_reads_ahead_first() {
        let state = |ahead, behind, is_clean| Comparison { ahead, behind, is_clean }.merge_state();
        assert_eq!(state(0, 5, Some(false)), MergeState::Clean);
        assert_eq!(state(0, 5, None), MergeState::Clean);
        assert_eq!(state(0, 0, Some(true)), MergeState::Clean);
        assert_eq!(state(0, 0, Some(false)), MergeState::Clean);
        assert_eq!(state(2, 0, Some(true)), MergeState::Clean);
        assert_eq!(state(2, 3, Some(true)), MergeState::Clean);
        assert_eq!(state(2, 3, Some(false)), MergeState::Conflicts);
        assert_eq!(state(2, 3, None), MergeState::Unknown);
    }
}
