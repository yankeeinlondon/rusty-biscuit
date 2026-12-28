//! The active Git checkout of a changed request: one pinned observation of
//! the paths Git reports as changed, and the ownership rules that decide
//! which of them belong to this checkout rather than to a nested repository,
//! a submodule, or a location a symbolic link escapes to.
//!
//! Every changed mode starts with [`ChangedCheckout::preflight`], so a
//! repository, base or index failure stops the request before any file is
//! scanned. File selection then projects the observation with
//! [`ChangedCheckout::present_owned_files`]; symbol comparison reads both
//! sides of each path with [`capture_changed_sources`](super::capture::capture_changed_sources).

use std::collections::HashSet;
use std::error::Error;
use std::path::{Path, PathBuf};

pub use sniff::SniffError;
pub use sniff::filesystem::git::{
    ChangedBase, ChangedPathMove, CommittedEntry, CommittedEntryKind, CommittedPathKind, CommittedTreeSnapshot, GitPath, GitRepo,
    ResolvedChangedBase,
};

use crate::analysis::counters::count_changed_base_pin;
use crate::error::TreeHuggerError;
use crate::file_identity;

/// How many symbolic-link hops ownership verification follows before it
/// treats a path as not owned.
const OWNERSHIP_HOPS: usize = 40;

/// Which status pipeline the observation runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatusPolicy {
    /// File selection: the paths `git status` would report, with the
    /// repository's configured content filters. Sniff's file-only projection
    /// does not report the base it pinned, so [`ChangedCheckout::base`] is
    /// `None`.
    FileOnly,
    /// Symbol comparison: content filters are disabled so no
    /// repository-defined command runs, and the pinned base is kept for
    /// reading the committed side.
    Symbols,
    /// A repository report: [`Self::Symbols`] with Git's rename edges kept
    /// and joined into [`ChangedCheckout::moves`]. The path set is the
    /// same.
    Repository,
}

/// The base a caller can give instead, when a keyword base could not select
/// one commit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum BaseSuggestion {
    /// The checked-out branch has no upstream: the remote's default branch
    /// (`default`) or an explicit reference would work.
    DefaultBranch,
    /// No single merge base exists or the ref it needs is missing: give an
    /// explicit local reference.
    ExplicitRef,
}

/// Why a changed request could not be observed or captured.
///
/// The variants carry what a caller needs to word its own message (a CLI
/// names its flag); [`Display`](std::fmt::Display) is a neutral rendering.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum ChangeRequestError {
    /// Discovery from `start` found no repository.
    #[error("{} is not inside a git repository", start.display())]
    NotARepository {
        /// The directory discovery started from.
        start: PathBuf,
    },
    /// Discovery itself failed (trust, permission, corruption).
    #[error("could not discover a git repository from {}: {source}", start.display())]
    Discovery {
        /// The directory discovery started from.
        start: PathBuf,
        /// Sniff's discovery error.
        #[source]
        source: Box<SniffError>,
    },
    /// A Git operation failed without a typed cause.
    #[error("could not read the repository at {}: git {operation} failed: {source}", root.display())]
    Git {
        /// The conceptual operation Sniff tagged the failure with.
        operation: &'static str,
        /// The backend error.
        #[source]
        source: Box<dyn Error + Send + Sync + 'static>,
        /// The repository's working-tree root.
        root: PathBuf,
    },
    /// A keyword base could not select one commit.
    #[error("{source}")]
    Base {
        /// Sniff's typed base failure; its text names the repository.
        #[source]
        source: SniffError,
        /// What the caller could ask for instead.
        suggestion: BaseSuggestion,
    },
    /// Any other typed Sniff failure: a bare repository, conflicts, an
    /// unresolved or non-commit reference, or an unrepresentable path.
    #[error("{source}")]
    Repository {
        /// Sniff's error; its text names the repository.
        #[source]
        source: SniffError,
    },
    /// The filesystem could not be inspected while verifying that a path
    /// belongs to the checkout.
    #[error("could not verify checkout ownership of {}: {source}", path.display())]
    Ownership {
        /// The path being inspected when the error occurred.
        path: PathBuf,
        /// The filesystem error.
        #[source]
        source: std::io::Error,
    },
    /// An object of the pinned base commit could not be read. Fatal: a
    /// report built without it would misstate the base side.
    #[error("could not read '{path}' from the base commit: {source}")]
    BaseRead {
        /// The repository-relative path, escaped ([`GitPath::escaped`]).
        path: String,
        /// Sniff's object-read error.
        #[source]
        source: Box<SniffError>,
    },
    /// An ignore file deciding a path's eligibility could not be compiled.
    #[error("could not read the ignore rules in '{path}': {message}")]
    IgnoreRules {
        /// The ignore file, as an escaped repository-relative path or a
        /// filesystem path.
        path: String,
        /// What was wrong with it.
        message: String,
    },
    /// The source selection itself failed (an invalid glob or a walk error).
    #[error(transparent)]
    Selection(#[from] TreeHuggerError),
    /// The package manifest deciding the request's scope could not be read
    /// or is malformed; no wider scope is tried.
    #[error("could not decide the package scope: {source}")]
    Scope {
        /// The located manifest failure.
        #[source]
        source: crate::package::manifest::ManifestError,
    },
    /// Capture was asked of an observation made with
    /// [`StatusPolicy::FileOnly`], which pins no base to read.
    #[error("the changed observation was made for file selection and pinned no base commit")]
    BaseNotPinned,
}

impl ChangeRequestError {
    /// Classifies a Sniff observation failure for the repository at `root`.
    pub fn observation(error: SniffError, root: &Path) -> Self {
        match error {
            SniffError::Git { operation, source } => Self::Git {
                operation,
                source,
                root: root.to_path_buf(),
            },
            error @ SniffError::NoUpstream { .. } => Self::Base {
                source: error,
                suggestion: BaseSuggestion::DefaultBranch,
            },
            error @ (SniffError::BaseNeedsBranch { .. }
            | SniffError::MissingBaseRef { .. }
            | SniffError::BaseRefNotSymbolic { .. }
            | SniffError::NoMergeBase { .. }
            | SniffError::IncompleteHistory { .. }
            | SniffError::MultipleMergeBases { .. }) => Self::Base {
                source: error,
                suggestion: BaseSuggestion::ExplicitRef,
            },
            other => Self::Repository { source: other },
        }
    }
}

/// One pinned Git observation of the active checkout: the repository found
/// from the invocation directory (a linked worktree uses its own root and
/// index), the base it resolved, and every path Git reports as changed.
#[derive(Debug)]
pub struct ChangedCheckout {
    repo: GitRepo,
    /// The working-tree root as discovered; changed paths join onto it.
    lexical_root: PathBuf,
    /// [`file_identity`] of `lexical_root`.
    root: PathBuf,
    base: Option<ResolvedChangedBase>,
    paths: Vec<GitPath>,
    moves: Vec<ChangedPathMove>,
}

impl ChangedCheckout {
    /// Discovers the repository from `start` and pins `base` and the changed
    /// paths under `policy`, before anything is scanned.
    ///
    /// ## Errors
    ///
    /// [`ChangeRequestError::NotARepository`] or
    /// [`ChangeRequestError::Discovery`] when discovery fails; otherwise the
    /// observation's failure classified by [`ChangeRequestError::observation`].
    pub fn preflight(start: &Path, base: ChangedBase, policy: StatusPolicy) -> Result<Self, ChangeRequestError> {
        let repo = match GitRepo::discover(start) {
            Ok(Some(repo)) => repo,
            Ok(None) => {
                return Err(ChangeRequestError::NotARepository {
                    start: start.to_path_buf(),
                });
            }
            Err(source) => {
                return Err(ChangeRequestError::Discovery {
                    start: start.to_path_buf(),
                    source: Box::new(source),
                });
            }
        };
        let lexical_root = repo.repo_root().to_path_buf();
        let classify = |error| ChangeRequestError::observation(error, &lexical_root);
        let (base, paths, moves) = match policy {
            StatusPolicy::FileOnly => {
                let native = repo.changed_paths(base).map_err(classify)?;
                let paths = native
                    .iter()
                    .map(|path| native_git_path(path))
                    .collect::<Result<Vec<_>, _>>()
                    .map_err(classify)?;
                (None, paths, Vec::new())
            }
            StatusPolicy::Symbols => {
                count_changed_base_pin();
                let observed = repo.observe_changed_paths(base).map_err(classify)?;
                (Some(observed.base), observed.paths, Vec::new())
            }
            StatusPolicy::Repository => {
                count_changed_base_pin();
                let observed = repo.observe_changed_paths_with_renames(base).map_err(classify)?;
                (Some(observed.changed.base), observed.changed.paths, observed.moves)
            }
        };
        let root = file_identity(&lexical_root);
        Ok(Self {
            repo,
            lexical_root,
            root,
            base,
            paths,
            moves,
        })
    }

    /// [`file_identity`] of the checkout's working-tree root.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// The working-tree root as Git discovery spelled it.
    pub fn lexical_root(&self) -> &Path {
        &self.lexical_root
    }

    /// The pinned base, or `None` under [`StatusPolicy::FileOnly`].
    pub fn base(&self) -> Option<&ResolvedChangedBase> {
        self.base.as_ref()
    }

    /// Every changed path, deduplicated and in Git byte order. Deleted
    /// paths are included.
    pub fn changed_paths(&self) -> &[GitPath] {
        &self.paths
    }

    /// The moves Git's rename detection joined, by base path; empty unless
    /// observed under [`StatusPolicy::Repository`].
    pub fn moves(&self) -> &[ChangedPathMove] {
        &self.moves
    }

    /// The repository handle the observation was made with.
    pub fn repo(&self) -> &GitRepo {
        &self.repo
    }

    /// [`file_identity`] of every changed path that exists on disk and that
    /// this checkout owns. Absent paths are dropped before canonicalization:
    /// a deleted path has nothing on disk to select.
    ///
    /// ## Errors
    ///
    /// [`ChangeRequestError::Ownership`] when a path or a link hop cannot be
    /// inspected, and [`ChangeRequestError::Repository`] for a path this host
    /// cannot spell (only possible under [`StatusPolicy::Symbols`]).
    pub fn present_owned_files(&self) -> Result<HashSet<PathBuf>, ChangeRequestError> {
        let mut identities = HashSet::new();
        for git_path in &self.paths {
            let native = git_path
                .to_native_path()
                .map_err(|error| ChangeRequestError::observation(error, &self.lexical_root))?;
            let path = self.lexical_root.join(native);
            if !path.try_exists().map_err(|source| ownership_error(&path, source))? {
                continue;
            }
            if checkout_owns_path(&path, &self.root)? {
                identities.insert(file_identity(&path));
            }
        }
        Ok(identities)
    }
}

/// The Git spelling of a native path Sniff produced from one: lossless,
/// since Sniff only emits paths whose native form is exactly the Git bytes.
fn native_git_path(path: &Path) -> Result<GitPath, SniffError> {
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        GitPath::new(path.as_os_str().as_bytes())
    }
    #[cfg(not(unix))]
    {
        GitPath::new(path.to_string_lossy().as_bytes())
    }
}

/// Whether the checkout rooted at `root` (a [`file_identity`]) owns `path`.
///
/// Check each visited directory before `..` can remove it. Alias targets
/// must obey the same traversal contract before their canonical identity is used.
pub fn checkout_owns_path(path: &Path, root: &Path) -> Result<bool, ChangeRequestError> {
    Ok(checkout_path(path, root, OWNERSHIP_HOPS)?.is_some())
}

/// The canonical path `path` resolves to when the checkout rooted at `root`
/// owns it, or `None` when it leaves the checkout, enters a nested
/// repository, or takes more than `hops` link hops.
pub(crate) fn owned_target(path: &Path, root: &Path) -> Result<Option<PathBuf>, ChangeRequestError> {
    checkout_path(path, root, OWNERSHIP_HOPS)
}

fn checkout_path(path: &Path, root: &Path, hops: usize) -> Result<Option<PathBuf>, ChangeRequestError> {
    if hops == 0 {
        return Ok(None);
    }
    let mut resolved = PathBuf::new();
    // Windows reads `..` in a link target by name: `bridge\..` is the
    // directory holding `bridge`, wherever `bridge` points. So there `..`
    // returns to the walk's state before the last name, which was already
    // checked; on Unix it climbs out of whatever that name resolved to.
    #[cfg(windows)]
    let mut before_name: Vec<PathBuf> = Vec::new();
    let mut entered = false;
    for component in path.components() {
        if matches!(component, std::path::Component::Prefix(_)) {
            resolved.push(component);
            continue;
        }
        if component == std::path::Component::CurDir {
            continue;
        }
        if component == std::path::Component::ParentDir {
            if !entered || resolved == root {
                return Ok(None);
            }
            #[cfg(windows)]
            {
                let Some(before) = before_name.pop() else {
                    return Ok(None);
                };
                resolved = before;
            }
            #[cfg(not(windows))]
            resolved.pop();
        } else {
            #[cfg(windows)]
            before_name.push(resolved.clone());
            resolved.push(component);
            if !entered {
                resolved = biscuit_file::canonicalize_simplified(&resolved)
                    .map_err(|error| ownership_error(&resolved, error))?;
                // Filesystem aliases above the checkout (macOS /var, Windows
                // short names) are allowed only along the root's own ancestry.
                if !root.starts_with(&resolved) {
                    return Ok(None);
                }
                entered = resolved == root;
                continue;
            }
            let metadata = std::fs::symlink_metadata(&resolved)
                .map_err(|error| ownership_error(&resolved, error))?;
            if metadata.file_type().is_symlink() {
                let target = std::fs::read_link(&resolved)
                    .map_err(|error| ownership_error(&resolved, error))?;
                let target = if target.is_absolute() { target } else { resolved.parent().unwrap().join(target) };
                let Some(target) = checkout_path(&target, root, hops - 1)? else {
                    return Ok(None);
                };
                resolved = target;
            } else {
                resolved = biscuit_file::canonicalize_simplified(&resolved)
                    .map_err(|error| ownership_error(&resolved, error))?;
            }
        }
        if !resolved.starts_with(root) {
            return Ok(None);
        }
        let metadata = std::fs::metadata(&resolved)
            .map_err(|error| ownership_error(&resolved, error))?;
        let directory = if metadata.is_dir() { resolved.as_path() } else { resolved.parent().unwrap() };
        // Canonicalized reparse points may skip destination ancestors that
        // were never components of the input spelling.
        for ancestor in directory.ancestors().take_while(|ancestor| *ancestor != root) {
            let marker = ancestor.join(".git");
            match std::fs::symlink_metadata(&marker) {
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) => return Err(ownership_error(&marker, error)),
                Ok(_) => return Ok(None),
            }
        }
    }
    Ok(entered.then_some(resolved))
}

fn ownership_error(path: &Path, source: std::io::Error) -> ChangeRequestError {
    ChangeRequestError::Ownership {
        path: path.to_path_buf(),
        source,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checkout_ownership_inspection_failure_names_the_path() {
        let dir = tempfile::tempdir().unwrap();
        let missing = dir.path().join("unavailable.rs");
        let error = checkout_owns_path(&missing, &file_identity(dir.path())).unwrap_err();
        assert!(
            matches!(&error, ChangeRequestError::Ownership { path, .. } if path.ends_with("unavailable.rs")),
            "{error:?}"
        );
        assert!(error.to_string().starts_with("could not verify checkout ownership of"), "{error}");
    }

    #[test]
    fn checkout_ownership_rejects_a_path_outside_the_root() {
        let checkout = tempfile::tempdir().unwrap();
        let elsewhere = tempfile::tempdir().unwrap();
        let file = elsewhere.path().join("lib.rs");
        std::fs::write(&file, "").unwrap();
        assert!(!checkout_owns_path(&file, &file_identity(checkout.path())).unwrap());
        let inside = checkout.path().join("lib.rs");
        std::fs::write(&inside, "").unwrap();
        assert!(checkout_owns_path(&inside, &file_identity(checkout.path())).unwrap());
    }

    #[test]
    fn checkout_ownership_stops_at_a_nested_repository() {
        let checkout = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(checkout.path().join("vendor/.git")).unwrap();
        let file = checkout.path().join("vendor/lib.rs");
        std::fs::write(&file, "").unwrap();
        assert!(!checkout_owns_path(&file, &file_identity(checkout.path())).unwrap());
    }

    /// The suggestion a keyword failure carries decides how a caller words
    /// the way forward; a raw Git failure gains the repository root.
    #[test]
    fn checkout_observation_failures_are_classified() {
        let root = PathBuf::from("/repos/app");
        let no_upstream = SniffError::NoUpstream { branch: "feature".into(), path: root.clone() };
        assert!(matches!(
            ChangeRequestError::observation(no_upstream, &root),
            ChangeRequestError::Base { suggestion: BaseSuggestion::DefaultBranch, .. }
        ));
        let ancestry = [
            SniffError::BaseNeedsBranch { base: "upstream", needs: "a checked-out branch", state: "detached", path: root.clone() },
            SniffError::MissingBaseRef { base: "default", reference: "refs/remotes/origin/HEAD".into(), path: root.clone() },
            SniffError::BaseRefNotSymbolic { base: "default", reference: "refs/remotes/origin/HEAD".into(), path: root.clone() },
            SniffError::NoMergeBase { base: "upstream", tip: "refs/heads/x".into(), path: root.clone() },
            SniffError::IncompleteHistory { base: "default", tip: "refs/remotes/origin/main".into(), path: root.clone() },
            SniffError::MultipleMergeBases { base: "upstream", tip: "refs/heads/x".into(), bases: vec!["a".into(), "b".into()], path: root.clone() },
        ];
        for error in ancestry {
            assert!(matches!(
                ChangeRequestError::observation(error, &root),
                ChangeRequestError::Base { suggestion: BaseSuggestion::ExplicitRef, .. }
            ));
        }
        let git = SniffError::Git { operation: "status", source: "corrupt index".into() };
        let git = ChangeRequestError::observation(git, &root);
        assert!(matches!(&git, ChangeRequestError::Git { operation: "status", root: r, .. } if *r == root));
        assert_eq!(git.to_string(), "could not read the repository at /repos/app: git status failed: corrupt index");
        let bare = SniffError::BareRepository { path: root.clone() };
        assert!(matches!(ChangeRequestError::observation(bare, &root), ChangeRequestError::Repository { .. }));
    }
}
