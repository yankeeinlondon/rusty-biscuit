pub mod api;
pub mod changed_paths;
#[cfg(test)]
mod changed_paths_tests;
pub mod commit_links;
pub mod committed_tree;
pub mod comparison;
pub mod discovery;
pub mod eol_reader;
#[cfg(test)]
mod eol_reader_tests;
pub mod git_path;
mod merge_conflicts;
pub mod open;
pub mod recent_commits;
#[cfg(feature = "network")]
pub mod remote_observation;
pub mod remote_refresh;
pub mod remote_resolver;
pub mod repo_contents;
pub mod status;
pub mod status_report;
pub mod tracked_state;
#[cfg(test)]
mod tracked_state_tests;
pub mod types;
pub mod worktree;
pub mod working_state;
#[cfg(test)]
mod working_state_tests;

pub use api::{
    branches_at, commit_browser_url, commit_by_sha_at, commit_files_at, commit_links_at,
    commits_for_branch_at,
    commits_for_path_at, merge_conflicts_at, merge_conflicts_with_branch_at, preferred_remote_url,
    remote_url, repo_root,
};
#[cfg(feature = "network")]
pub use remote_observation::{branch_exists_on_remote_at, remote_vendor_at};
pub use remote_resolver::{ApiFlavor, RemoteEndpoint, ResolvedRemote, resolve_remote_at};

pub use commit_links::{
    CommitLink, RemoteIdentity, RepositoryLink, commit_url, remote_identity, repository_link,
};
pub use discovery::{
    DEFAULT_PATH_HISTORY_SCAN_LIMIT, DeltaKind, PathHistoryOptions, PathHistoryResult, detect_git,
    detect_git_with_request, get_commit_by_sha, get_commit_files, get_commit_files_with_cache,
    get_commits_for_branch, get_commits_for_path,
};
pub use recent_commits::{
    DEFAULT_RECENT_COMMIT_COUNT, NamedDate, RecentCommit, RecentCommitAuthor, RecentCommitFile,
    RecentCommitFileKind, RecentCommitFileTypes, RecentCommitPackages, RecentCommits,
    RecentCommitsOptions, RecentCommitsProjection, RecentCommitsVerbosity, Selection,
};
pub use changed_paths::{
    ChangedPathMove, ChangedPaths, ChangedPathsWithRenames, RenameEdge, RenameStage, ResolvedChangedBase,
};
pub use committed_tree::{
    CommittedEntry, CommittedEntryKind, CommittedPathKind, CommittedTreeEntry, CommittedTreeSnapshot,
};
pub use comparison::{
    Comparison, ComparisonContext, MergeDirection, MergePolicy, MergeState, Prediction,
};
pub use eol_reader::{EolConversion, EolReader};
pub use git_path::GitPath;
pub use repo_contents::{
    IndexError, IndexLeaf, LeafMode, ObjectError, ObjectReader, PinnedIndex, PinnedObjects,
    TreeLeaf, UntrackedKind, UntrackedScan, WorktreeCapabilities,
};
pub use status::detect_merge_conflicts;
pub use status_report::{GitStatusOptions, PreparedGitStatus, WorktreePrediction};
pub use types::{
    BehindStatus, BranchInfo, ChangedBase, CommitInfo, ConventionalCommit, FileAction, FileChange,
    FileStatus, GitConfig, GitHostingProvider, GitHostingProviderMetadata, GitInfo, GitRepo,
    LocalBranchInfo, RefDecoration, RefKind, RemoteInfo, RemoteTrackingStatus, RepoStatus,
    UntrackedFile, WorktreeInfo, parse_commit_message,
};
pub use tracked_state::TrackedState;
pub use working_state::{ChangedContent, PathContent, WorkingState};
pub use worktree::{
    WorktreeEntry, current_worktree_name_with_repo, get_current_worktree_info,
    get_current_worktree_name, list_worktrees, list_worktrees_with_repo,
};
