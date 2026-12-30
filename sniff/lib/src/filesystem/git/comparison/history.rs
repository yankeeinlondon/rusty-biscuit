//! How two commits are related, in the history Git sees.
//!
//! While replacements, grafts or a shallow boundary are in effect, Git answers
//! every question. gix follows only one replacement of a chain, knows no
//! grafts, and counts differently at a shallow boundary, so it is used for
//! unaltered history only, and never as a substitute for a failed Git query.

use std::io::Error;

use gix::ObjectId;

use super::ComparisonContext;
use super::session::{Session, failure};
use crate::filesystem::git::remote_refresh::ahead_behind;
use crate::{Result, SniffError};

/// What two commits have in common.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Ancestry {
    /// Every best common ancestor, at least one.
    Shared(Vec<ObjectId>),
    /// Complete history proves that there is none.
    Unrelated,
    /// None is visible, but a shallow boundary hides part of the history.
    Unproven,
}

/// A comparison's history queries. Holds the pair's session exactly when the
/// history is altered.
#[derive(Debug)]
pub(crate) struct History<'a> {
    context: &'a ComparisonContext,
    altered: Option<Session<'a>>,
    pub(super) ours: ObjectId,
    pub(super) theirs: ObjectId,
}

impl ComparisonContext {
    /// `ours` and `theirs` are commits, checked by `RepositorySnapshot::commit`.
    pub(crate) fn history(&self, ours: ObjectId, theirs: ObjectId) -> Result<History<'_>> {
        let altered = self.snapshot.alters_history().then(|| self.session(ours, theirs)).transpose()?;
        Ok(History { context: self, altered, ours, theirs })
    }

    /// Whether `descendant` reaches `ancestor`. A commit reaches itself.
    ///
    /// ## Errors
    ///
    /// When either is not the full ID of a commit, or Git cannot walk the
    /// history without a risk of downloading missing objects.
    pub fn is_ancestor(&self, ancestor: &str, descendant: &str) -> Result<bool> {
        const OPERATION: &str = "ancestry check";
        let (ancestor, descendant) = (self.snapshot.commit(ancestor)?, self.snapshot.commit(descendant)?);
        if ancestor == descendant {
            return Ok(true);
        }
        let output = self
            .session(ancestor, descendant)?
            .run(&["merge-base", "--is-ancestor", &ancestor.to_string(), &descendant.to_string()])
            .map_err(|error| SniffError::git(OPERATION, error))?;
        match output.status.code() {
            Some(0) => Ok(true),
            Some(1) => Ok(false),
            _ => Err(failure(OPERATION, &output)),
        }
    }

    /// The number of parents of each commit on `to`'s own line (its
    /// first-parent chain) that `from` cannot reach, newest first.
    ///
    /// ## Errors
    ///
    /// When either is not the full ID of a commit, or Git cannot walk the
    /// history without a risk of downloading missing objects.
    pub fn first_parent_rows(&self, from: &str, to: &str) -> Result<Vec<usize>> {
        const OPERATION: &str = "first-parent history";
        let (from, to) = (self.snapshot.commit(from)?, self.snapshot.commit(to)?);
        let range = format!("{from}..{to}");
        let session = self.session(to, from)?;
        let output = session.query(OPERATION, &["rev-list", "--first-parent", "--parents", &range, "--"])?;
        lines(OPERATION, &output)?
            .map(|line| {
                let ids: Vec<_> = line.split(' ').map(|id| parse_id(OPERATION, id)).collect::<Result<_>>()?;
                // The first ID is the commit itself.
                Ok(ids.len() - 1)
            })
            .collect()
    }
}

impl<'a> History<'a> {
    /// `(commits only ours reaches, commits only theirs reaches)`.
    pub(crate) fn counts(&self) -> Result<(usize, usize)> {
        const OPERATION: &str = "ahead/behind count";
        let Some(session) = &self.altered else {
            return ahead_behind(&self.context.snapshot.repository(), self.ours, self.theirs);
        };
        let range = format!("{}...{}", self.ours, self.theirs);
        let output = session.query(OPERATION, &["rev-list", "--left-right", "--count", &range, "--"])?;
        parse_counts(&output).ok_or_else(|| unexpected(OPERATION, &output))
    }

    /// ## Errors
    ///
    /// Whenever history could not be walked to its end; that is never
    /// reported as [`Ancestry::Unrelated`].
    pub(crate) fn ancestry(&self) -> Result<Ancestry> {
        const OPERATION: &str = "merge bases";
        let bases = match &self.altered {
            None => merge_bases(&self.context.snapshot.repository(), self.ours, self.theirs)?,
            Some(session) => {
                let (ours, theirs) = (self.ours.to_string(), self.theirs.to_string());
                let output = session
                    .run(&["merge-base", "--all", &ours, &theirs])
                    .map_err(|error| SniffError::git(OPERATION, error))?;
                match output.status.code() {
                    Some(0) if !output.stdout.is_empty() => lines(OPERATION, &output.stdout)?
                        .map(|line| parse_id(OPERATION, line))
                        .collect::<Result<_>>()?,
                    Some(1) if output.stdout.is_empty() => Vec::new(),
                    _ => return Err(failure(OPERATION, &output)),
                }
            }
        };
        Ok(match bases.as_slice() {
            [] if self.context.snapshot.has_shallow_boundary() => Ancestry::Unproven,
            [] => Ancestry::Unrelated,
            _ => Ancestry::Shared(bases),
        })
    }

    /// The session for the merge itself: the one that answered the queries
    /// above, or the first one for unaltered history.
    pub(crate) fn into_session(self) -> Result<Session<'a>> {
        self.altered.map_or_else(|| self.context.session(self.ours, self.theirs), Ok)
    }
}

/// Every best common ancestor in the history gix sees; empty when complete
/// history has none.
pub(crate) fn merge_bases(repo: &gix::Repository, ours: ObjectId, theirs: ObjectId) -> Result<Vec<ObjectId>> {
    let failed = |error: gix::Error| SniffError::git("merge bases", error);
    let cache = repo.commit_graph_if_enabled().map_err(failed)?;
    let objects = CompleteHistory { repo, is_shallow: repo.is_shallow().map_err(failed)? };
    let mut graph = gix::revision::plumbing::Graph::new(&objects, cache.as_ref());
    let bases = gix::revision::plumbing::merge_base(ours, &[theirs], &mut graph).map_err(failed)?;
    Ok(bases.into_iter().flatten().collect())
}

/// Turns a missing commit into an error, except in a shallow repository, where
/// that is how history ends. gix's own search always passes over it, and could
/// then call related commits of a damaged repository unrelated.
struct CompleteHistory<'a> {
    repo: &'a gix::Repository,
    is_shallow: bool,
}

impl gix::objs::Find for CompleteHistory<'_> {
    fn try_find<'b>(
        &self,
        id: &gix::oid,
        buffer: &'b mut Vec<u8>,
    ) -> gix::Result<Option<gix::objs::Data<'b>>> {
        match self.repo.objects.try_find(id, buffer)? {
            Some(data) => Ok(Some(data)),
            None if self.is_shallow => Ok(None),
            None => Err(gix::Error::from_error(Error::other(format!("the commit {id} is missing")))),
        }
    }
}

fn unexpected(operation: &'static str, output: &[u8]) -> SniffError {
    let start: String = String::from_utf8_lossy(output).chars().take(80).collect();
    SniffError::git(operation, Error::other(format!("unexpected output from Git: {start:?}")))
}

/// Output lines, the last of which must be complete.
fn lines<'a>(operation: &'static str, output: &'a [u8]) -> Result<impl Iterator<Item = &'a str>> {
    let text = std::str::from_utf8(output).ok().filter(|text| text.is_empty() || text.ends_with('\n'));
    Ok(text.ok_or_else(|| unexpected(operation, output))?.lines())
}

/// An ID of the only object format a snapshot can have.
pub(super) fn parse_id(operation: &'static str, id: &str) -> Result<ObjectId> {
    ObjectId::from_hex(id.as_bytes())
        .ok()
        .filter(|id| id.kind() == gix::hash::Kind::Sha1)
        .ok_or_else(|| unexpected(operation, id.as_bytes()))
}

fn parse_counts(output: &[u8]) -> Option<(usize, usize)> {
    let (left, right) = std::str::from_utf8(output).ok()?.strip_suffix('\n')?.split_once('\t')?;
    let count = |text: &str| text.bytes().all(|byte| byte.is_ascii_digit()).then(|| text.parse().ok())?;
    Some((count(left)?, count(right)?))
}

#[cfg(test)]
#[path = "history_tests.rs"]
mod tests;
