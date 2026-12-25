//! [`ReportForge`]: every GitHub read and write failure-report delivery
//! needs, as one object-safe seam. The production transport is
//! [`crate::github::GitHubReportForge`];
//! [`super::fake_forge::FakeReportForge`] is the in-memory one tests use.
//!
//! Every listing returns all pages or an error: delivery interprets an
//! absent ref, pull request, or comment as proof of absence, so a partial
//! listing must never be returned as complete.

use async_trait::async_trait;

use crate::git_inputs::ObjectId;

/// Why a forge call did not produce a usable answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ForgeError {
    /// A compare-and-swap lost: the expected branch head moved, or the ref
    /// to create already exists. Nothing was written.
    Conflict(String),
    /// GitHub refused the write (signing, permission, branch protection or
    /// a ruleset). Nothing was written; retrying will not help.
    Refused(String),
    /// The request was sent but its outcome is unknown (a lost response or
    /// a timeout). The write may have happened; look it up before retrying.
    Uncertain(String),
    /// The read or write could not be made (network, rate limit, an
    /// incomplete listing).
    Unavailable(String),
}

impl std::fmt::Display for ForgeError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Conflict(detail) => write!(formatter, "conflict: {detail}"),
            Self::Refused(detail) => write!(formatter, "refused: {detail}"),
            Self::Uncertain(detail) => write!(formatter, "outcome unknown: {detail}"),
            Self::Unavailable(detail) => write!(formatter, "unavailable: {detail}"),
        }
    }
}

impl std::error::Error for ForgeError {}

/// A commit as GitHub reports it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommitFacts {
    pub oid: ObjectId,
    pub parents: Vec<ObjectId>,
    /// The GitHub login of the commit's author (an App's is `name[bot]`),
    /// `None` when the author is not a GitHub account.
    pub author_login: Option<String>,
    /// GitHub verified the commit's signature.
    pub verified: bool,
    /// Paths that differ from the first parent.
    pub changed_paths: Vec<String>,
    pub message: String,
}

/// One file of a commit's tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileFacts {
    pub blob: ObjectId,
    pub bytes: Vec<u8>,
}

/// A branch and its head.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BranchFacts {
    pub name: String,
    pub head: ObjectId,
}

/// A pull request's live state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PullState {
    Open,
    Closed,
}

/// A pull request as GitHub reports it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PullFacts {
    pub number: u64,
    pub state: PullState,
    pub merged: bool,
    pub draft: bool,
    pub author_login: String,
    pub head_ref: String,
    /// The head branch is in this repository, not a fork.
    pub head_same_repository: bool,
    pub base_ref: String,
    pub head_sha: ObjectId,
    pub title: String,
    pub body: String,
}

/// An issue comment on a pull request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommentFacts {
    pub id: u64,
    pub author_login: String,
    pub author_id: Option<u64>,
    pub body: String,
}

/// The GitHub reads and writes of failure-report delivery, for one
/// repository. Writes to refs, commits and draft pull requests use the
/// reporting App's installation token; comment writes use the workflow
/// token.
#[async_trait]
pub trait ReportForge: Send + Sync {
    /// The current `main` head.
    async fn main_head(&self) -> Result<ObjectId, ForgeError>;

    /// The head of `branch`, or `None` when the branch does not exist.
    async fn branch_head(&self, branch: &str) -> Result<Option<ObjectId>, ForgeError>;

    /// Every branch whose name starts with `prefix`, all pages.
    async fn branches(&self, prefix: &str) -> Result<Vec<BranchFacts>, ForgeError>;

    /// One commit, or `None` when it does not exist.
    async fn commit(&self, oid: &ObjectId) -> Result<Option<CommitFacts>, ForgeError>;

    /// The file at `path` in `commit`'s tree, or `None` when absent.
    async fn file_at(&self, commit: &ObjectId, path: &str) -> Result<Option<FileFacts>, ForgeError>;

    /// Creates `branch` at `at`. [`ForgeError::Conflict`] when it exists.
    async fn create_ref(&self, branch: &str, at: &ObjectId) -> Result<(), ForgeError>;

    /// One signed commit on `branch` whose parent is `expected_head`, changing
    /// only `path` to `contents` (GitHub `createCommitOnBranch`).
    /// [`ForgeError::Conflict`] when the branch head is not `expected_head`.
    async fn commit_on_branch(
        &self,
        branch: &str,
        expected_head: &ObjectId,
        path: &str,
        contents: &[u8],
        message: &str,
    ) -> Result<ObjectId, ForgeError>;

    /// Every pull request, open or closed, whose head ref is `head_branch`
    /// in this repository, all pages.
    async fn pull_requests_for_head(&self, head_branch: &str) -> Result<Vec<PullFacts>, ForgeError>;

    /// Every pull request, open, closed or merged, into `base` whose head
    /// branch is in this repository, all pages. Recovery reads it to find
    /// episodes whose report branches were deleted.
    async fn pull_requests_into(&self, base: &str) -> Result<Vec<PullFacts>, ForgeError>;

    /// One pull request, or `None` when it does not exist.
    async fn pull_request(&self, number: u64) -> Result<Option<PullFacts>, ForgeError>;

    /// Opens a draft pull request and returns its number.
    async fn create_draft(&self, head: &str, base: &str, title: &str, body: &str) -> Result<u64, ForgeError>;

    /// Every issue comment on the pull request, all pages, oldest first.
    async fn comments(&self, pull_request: u64) -> Result<Vec<CommentFacts>, ForgeError>;

    /// Posts an issue comment and returns its ID.
    async fn create_comment(&self, pull_request: u64, body: &str) -> Result<u64, ForgeError>;

    /// Replaces an issue comment's body.
    async fn update_comment(&self, id: u64, body: &str) -> Result<(), ForgeError>;

    /// The pull request's commits, oldest first, all pages.
    async fn pull_commits(&self, pull_request: u64) -> Result<Vec<CommitFacts>, ForgeError>;
}
