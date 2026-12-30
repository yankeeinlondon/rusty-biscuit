//! Comparing two commits: the counts, and whether the merge would conflict.
//!
//! Git is asked once per diverged pair. Only a Git that is absent, or too old
//! to know the command, is answered by the merge in memory. Every other
//! failure is a failure: it never leads to a second attempt or a guess.

use std::io::Error;
use std::path::PathBuf;

use gix::ObjectId;
use gix::bstr::BStr;

use super::attributes::records;
use super::history::{Ancestry, History, parse_id};
use super::session::{Session, failure};
use super::{Comparison, ComparisonContext, MergeDirection, MergePolicy, Prediction};
use crate::filesystem::git::merge_conflicts::{MergeOutcome, sorted_paths};
use crate::performance::{self, counters};
use crate::process::CapturedOutput;
use crate::{Result, SniffError};

const MERGE: &str = "merge prediction";

/// The status Git ends with when it does not know a command's options. Git
/// before 2.38 does so for `merge-tree --write-tree`.
const USAGE: i32 = 129;

/// How much a merge without Git may cost.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Effort {
    /// One of many: no answer is better than a full rename search.
    Listing,
    /// Asked for by itself, so it is completed whatever it takes.
    Explicit,
}

impl ComparisonContext {
    /// Compares the commits `branch` and `target`, given as full hex IDs. When
    /// `prediction` asks for it, also predicts the merge in `direction`.
    ///
    /// Only diverged commits need a merge. When one contains the other the
    /// answer is clean, whatever the repository configures.
    ///
    /// ## Errors
    ///
    /// When either is not the full ID of a commit, or the history cannot be
    /// counted. A prediction that fails is not an error:
    /// [`Comparison::is_clean`] is then `None`, beside valid counts.
    /// Histories without a common ancestor are `Some(false)`, because Git
    /// refuses to merge them.
    pub fn compare(
        &self,
        branch: &str,
        target: &str,
        direction: MergeDirection,
        prediction: Prediction,
    ) -> Result<Comparison> {
        let (branch, target) = (self.snapshot.commit(branch)?, self.snapshot.commit(target)?);
        let requested = prediction == Prediction::Requested;
        if branch == target {
            return Ok(Comparison { ahead: 0, behind: 0, is_clean: requested.then_some(true) });
        }
        let (ours, theirs) = match direction {
            MergeDirection::IntoBranch => (branch, target),
            MergeDirection::IntoTarget => (target, branch),
        };
        let history = self.history(ours, theirs)?;
        let (ours_only, theirs_only) = history.counts()?;
        let (ahead, behind) = match direction {
            MergeDirection::IntoBranch => (ours_only, theirs_only),
            MergeDirection::IntoTarget => (theirs_only, ours_only),
        };
        let is_clean = if !requested {
            None
        } else if ahead == 0 || behind == 0 {
            Some(true)
        } else {
            history.predict_clean().unwrap_or_else(|error| {
                tracing::debug!(%ours, %theirs, %error, "the merge could not be predicted");
                None
            })
        };
        Ok(Comparison { ahead, behind, is_clean })
    }

    /// The paths that merging `theirs` into `ours` would leave in conflict,
    /// sorted and unique; empty only for a merge proven clean. Counts nothing.
    ///
    /// ## Errors
    ///
    /// Whenever that is not known: also for unrelated histories, and for a
    /// conflict that Git ties to no path.
    pub(crate) fn conflict_paths(&self, ours: ObjectId, theirs: ObjectId) -> Result<Vec<PathBuf>> {
        for commit in [ours, theirs] {
            self.snapshot.commit(&commit.to_string())?;
        }
        if ours == theirs {
            return Ok(Vec::new());
        }
        let history = self.history(ours, theirs)?;
        let bases = match history.ancestry()? {
            Ancestry::Shared(bases) => bases,
            Ancestry::Unrelated => return Err(failed("the histories have no common ancestor")),
            Ancestry::Unproven => return Err(hidden_ancestor()),
        };
        match history.merge(&bases, Effort::Explicit)? {
            MergeOutcome::Clean => Ok(Vec::new()),
            MergeOutcome::Conflicts(paths) if paths.is_empty() => {
                Err(failed("the merge conflicts without naming a path"))
            }
            MergeOutcome::Conflicts(paths) => Ok(paths),
        }
    }
}

impl History<'_> {
    /// Whether the merge is clean, for one of many comparisons.
    fn predict_clean(self) -> Result<Option<bool>> {
        match self.ancestry()? {
            Ancestry::Shared(bases) => {
                Ok(Some(self.merge(&bases, Effort::Listing)? == MergeOutcome::Clean))
            }
            Ancestry::Unrelated => Ok(Some(false)),
            Ancestry::Unproven => Err(hidden_ancestor()),
        }
    }

    /// Merges the pair, whose best common ancestors are `bases`.
    fn merge(self, bases: &[ObjectId], effort: Effort) -> Result<MergeOutcome> {
        let (ours, theirs) = (self.ours, self.theirs);
        if bases.contains(&ours) || bases.contains(&theirs) {
            return Ok(MergeOutcome::Clean);
        }
        let session = self.into_session()?;
        let prepared = session.prepare_merge(ours, theirs, bases)?;
        if let Some(output) = session.merge_tree(ours, theirs)? {
            return outcome(&output);
        }
        let prepared = match prepared {
            Some(prepared) => prepared,
            None => session.prepare_without_git(ours, theirs, bases)?,
        };
        if effort == Effort::Listing && prepared.needs_rename_search() {
            return Err(failed("without Git 2.38 or newer this merge needs a full rename search"));
        }
        prepared.merge()
    }
}

impl Session<'_> {
    /// What Git's own merge printed; `None` when there is no Git that can.
    fn merge_tree(&self, ours: ObjectId, theirs: ObjectId) -> Result<Option<CapturedOutput>> {
        let (ours, theirs) = match self.context.policy {
            // Git labels displaced files with these names.
            MergePolicy::CommittedOnly => ("HEAD".to_owned(), "MERGE_HEAD".to_owned()),
            // There `HEAD` is the user's own.
            MergePolicy::LiveDrivers => (ours.to_string(), theirs.to_string()),
        };
        let args = ["merge-tree", "--write-tree", "--name-only", "--no-messages", "-z", &ours, &theirs];
        let result = self.run(&args);
        if result.as_ref().is_err_and(|error| error.is_missing()) {
            return Ok(None);
        }
        performance::increment_counter(counters::GIT_MERGE_TREE_ATTEMPTS, 1);
        let output = result.map_err(|error| SniffError::git(MERGE, error))?;
        Ok((output.status.code() != Some(USAGE)).then_some(output))
    }
}

/// Reads `<tree>NUL(<path>NUL)*`. A clean merge names no path. A conflict need
/// not name one either, as when a directory was split between two others.
fn outcome(output: &CapturedOutput) -> Result<MergeOutcome> {
    let conflicts = match output.status.code() {
        Some(0) => false,
        // Also how Git ends for something that is no commit, without output.
        Some(1) if !output.stdout.is_empty() => true,
        _ => return Err(failure(MERGE, output)),
    };
    let mut records = records(MERGE, &output.stdout)?;
    let tree = records.next().ok_or_else(|| failed("Git named no merged tree"))?;
    parse_id(MERGE, &tree.to_string())?;
    let paths: Vec<&BStr> = records.collect();
    if paths.iter().any(|path| path.is_empty()) {
        return Err(failed("Git reported a conflict at an empty path"));
    }
    match (conflicts, paths.as_slice()) {
        (false, []) => Ok(MergeOutcome::Clean),
        (false, _) => Err(failed("Git reported conflicting paths for a clean merge")),
        (true, _) => Ok(MergeOutcome::Conflicts(sorted_paths(paths))),
    }
}

fn failed(reason: &str) -> SniffError {
    SniffError::git(MERGE, Error::other(reason))
}

fn hidden_ancestor() -> SniffError {
    failed("the repository is shallow, and a common ancestor may lie beyond its boundary")
}
