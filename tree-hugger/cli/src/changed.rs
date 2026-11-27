//! The `--changed` and `--changed-files` file selection: the set of files
//! Git reports as changed in the repository containing the invocation, keyed
//! so a declaration command's ordinary selection can be narrowed to it.
//!
//! Git paths are candidates, never explicit selectors: the set only removes
//! files from what the scanner already selected, so fixtures, ignored files
//! and out-of-scope paths are never re-included by Git's report.

use std::collections::HashSet;
use std::fmt;
use std::path::{Path, PathBuf};

use sniff::SniffError;
use sniff::filesystem::git::{ChangedBase, GitRepo};
use tree_hugger::file_identity;

/// Which of the two changed-file flags the user wrote. Both select files
/// the same way; the spelling is kept so every message names the flag given.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ChangedFlag {
    /// `--changed`.
    Changed,
    /// `--changed-files`.
    ChangedFiles,
}

impl ChangedFlag {
    fn spelling(self) -> &'static str {
        match self {
            Self::Changed => "--changed",
            Self::ChangedFiles => "--changed-files",
        }
    }
}

/// One changed-file request: the flag, and the base token when one was
/// written after `=`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ChangedRequest {
    flag: ChangedFlag,
    /// `None` for the bare flag: the base is omitted (uncommitted changes
    /// only, and an unborn `HEAD` is valid), which is not the same request
    /// as an explicit `HEAD`.
    base: Option<String>,
}

impl ChangedRequest {
    pub(crate) fn new(flag: ChangedFlag, base: Option<String>) -> Self {
        Self { flag, base }
    }

    /// The sniff base this request resolves against: the bare flag is
    /// omitted, exactly `head`, `upstream` and `default` are keywords, and
    /// any other token is an explicit Git reference.
    fn base(&self) -> ChangedBase {
        self.base
            .as_deref()
            .map_or(ChangedBase::Omitted, ChangedBase::from_token)
    }
}

impl fmt::Display for ChangedRequest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let flag = self.flag.spelling();
        match &self.base {
            None => f.write_str(flag),
            Some(token) => write!(f, "{flag}={token}"),
        }
    }
}

/// The resolved changed-file set one run intersects its selection with:
/// [`file_identity`] keys of present changed paths owned by the active checkout.
#[derive(Debug, Clone)]
pub(crate) struct ChangedFiles {
    identities: HashSet<PathBuf>,
}

impl ChangedFiles {
    /// Whether `identity`, a [`file_identity`] such as every scanned file
    /// is, is a changed file. Other spellings of a changed file do not
    /// match. Deleted paths were dropped while resolving, so an absent path
    /// never matches.
    pub(crate) fn contains_identity(&self, identity: &Path) -> bool {
        self.identities.contains(identity)
    }
}

/// Resolves the changed set for `request`, discovering the repository from
/// `cwd` (the active checkout, so a linked worktree's own root and index
/// are used).
///
/// Absent paths are dropped before canonicalization: a deleted path has no
/// current declarations to report, whether Git reported it as deleted or a
/// later category re-listed it.
///
/// ## Errors
///
/// A one-line message naming the repository or reference and the cause: no
/// repository, a bare repository, an unresolved or non-commit reference, an
/// `upstream` or `default` base that cannot select one merge base, index
/// conflicts anywhere in the repository, a Git failure, or filesystem errors
/// while verifying checkout ownership.
pub(crate) fn resolve(request: &ChangedRequest, cwd: &Path) -> Result<ChangedFiles, String> {
    let repo = match GitRepo::discover(cwd) {
        Ok(Some(repo)) => repo,
        Ok(None) => {
            return Err(format!(
                "{request} needs a git repository; {} is not inside one",
                cwd.display()
            ));
        }
        Err(source) => {
            return Err(format!(
                "could not discover a git repository from {}: {source}",
                cwd.display()
            ));
        }
    };
    let root = repo.repo_root().to_path_buf();
    let paths = repo
        .changed_paths(request.base())
        .map_err(|error| failure(&error, &root, request))?;
    let identity_root = file_identity(&root);
    let mut identities = HashSet::new();
    for relative in paths {
        let path = root.join(relative);
        if !path.try_exists().map_err(|error| ownership_error(request.flag, &path, error))? {
            continue;
        }
        if checkout_owns_path(request.flag, &path, &identity_root, 40)? {
            identities.insert(file_identity(&path));
        }
    }
    Ok(ChangedFiles { identities })
}

/// Check each visited directory before `..` can remove it. Alias targets
/// must obey the same traversal contract before their canonical identity is used.
fn checkout_owns_path(flag: ChangedFlag, path: &Path, root: &Path, hops: usize) -> Result<bool, String> {
    Ok(checkout_path(flag, path, root, hops)?.is_some())
}

fn checkout_path(flag: ChangedFlag, path: &Path, root: &Path, hops: usize) -> Result<Option<PathBuf>, String> {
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
                    .map_err(|error| ownership_error(flag, &resolved, error))?;
                // Filesystem aliases above the checkout (macOS /var, Windows
                // short names) are allowed only along the root's own ancestry.
                if !root.starts_with(&resolved) {
                    return Ok(None);
                }
                entered = resolved == root;
                continue;
            }
            let metadata = std::fs::symlink_metadata(&resolved)
                .map_err(|error| ownership_error(flag, &resolved, error))?;
            if metadata.file_type().is_symlink() {
                let target = std::fs::read_link(&resolved)
                    .map_err(|error| ownership_error(flag, &resolved, error))?;
                let target = if target.is_absolute() { target } else { resolved.parent().unwrap().join(target) };
                let Some(target) = checkout_path(flag, &target, root, hops - 1)? else {
                    return Ok(None);
                };
                resolved = target;
            } else {
                resolved = biscuit_file::canonicalize_simplified(&resolved)
                    .map_err(|error| ownership_error(flag, &resolved, error))?;
            }
        }
        if !resolved.starts_with(root) {
            return Ok(None);
        }
        let metadata = std::fs::metadata(&resolved)
            .map_err(|error| ownership_error(flag, &resolved, error))?;
        let directory = if metadata.is_dir() { resolved.as_path() } else { resolved.parent().unwrap() };
        // Canonicalized reparse points may skip destination ancestors that
        // were never components of the input spelling.
        for ancestor in directory.ancestors().take_while(|ancestor| *ancestor != root) {
            let marker = ancestor.join(".git");
            match std::fs::symlink_metadata(&marker) {
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) => return Err(ownership_error(flag, &marker, error)),
                Ok(_) => return Ok(None),
            }
        }
    }
    Ok(entered.then_some(resolved))
}

fn ownership_error(flag: ChangedFlag, path: &Path, error: std::io::Error) -> String {
    format!("{} could not verify checkout ownership of {}: {error}", flag.spelling(), path.display())
}

/// The exit-1 message for a failed changed-set resolution.
///
/// The typed sniff variants already name the repository (and, for conflicts,
/// every conflicted path), so they carry the request's spelling; a raw Git
/// failure names neither, so both are added here. A base keyword that
/// cannot pick one commit says how to supply one instead, in the spelling
/// of the flag the user gave.
fn failure(error: &SniffError, root: &Path, request: &ChangedRequest) -> String {
    let flag = request.flag.spelling();
    match error {
        SniffError::Git { operation, source } => format!(
            "{request} could not read the repository at {}: git {operation} failed: {source}",
            root.display()
        ),
        SniffError::NoUpstream { .. } => format!(
            "{request} failed: {error}; use {flag}=default for the remote's default branch, or {flag}=<ref>"
        ),
        SniffError::BaseNeedsBranch { .. }
        | SniffError::MissingBaseRef { .. }
        | SniffError::NoMergeBase { .. }
        | SniffError::IncompleteHistory { .. }
        | SniffError::MultipleMergeBases { .. } => format!(
            "{request} failed: {error}; give an explicit local base with {flag}=<ref>"
        ),
        _ => format!("{request} failed: {error}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(flag: ChangedFlag, base: Option<&str>) -> ChangedRequest {
        ChangedRequest::new(flag, base.map(str::to_string))
    }

    #[test]
    fn a_request_displays_the_form_the_user_wrote() {
        assert_eq!(request(ChangedFlag::Changed, None).to_string(), "--changed");
        assert_eq!(request(ChangedFlag::Changed, Some("main")).to_string(), "--changed=main");
        assert_eq!(request(ChangedFlag::ChangedFiles, None).to_string(), "--changed-files");
        assert_eq!(
            request(ChangedFlag::ChangedFiles, Some("upstream")).to_string(),
            "--changed-files=upstream"
        );
    }

    #[test]
    fn both_flags_map_bases_to_sniff_the_same_way() {
        // The unborn-HEAD exception is decided by the omitted/explicit
        // split, so the bare flag must not collapse into an explicit "HEAD",
        // and only the lowercase keywords are keywords.
        for flag in [ChangedFlag::Changed, ChangedFlag::ChangedFiles] {
            assert_eq!(request(flag, None).base(), ChangedBase::Omitted);
            assert_eq!(request(flag, Some("head")).base(), ChangedBase::Head);
            assert_eq!(request(flag, Some("upstream")).base(), ChangedBase::Upstream);
            assert_eq!(request(flag, Some("default")).base(), ChangedBase::DefaultBranch);
            assert_eq!(request(flag, Some("HEAD")).base(), ChangedBase::Reference("HEAD".to_string()));
            assert_eq!(request(flag, Some("main")).base(), ChangedBase::Reference("main".to_string()));
        }
    }

    #[test]
    fn ownership_inspection_failure_is_an_error_naming_the_flag_and_path() {
        let dir = tempfile::tempdir().unwrap();
        let missing = dir.path().join("unavailable.rs");
        for (flag, spelling) in [(ChangedFlag::Changed, "--changed "), (ChangedFlag::ChangedFiles, "--changed-files ")] {
            let error = checkout_owns_path(flag, &missing, &file_identity(dir.path()), 40).unwrap_err();
            assert!(error.starts_with(&format!("{spelling}could not verify checkout ownership")), "{error}");
            assert!(error.contains("unavailable.rs"), "{error}");
        }
    }

    #[test]
    fn an_empty_changed_set_contains_nothing() {
        let changed = ChangedFiles {
            identities: HashSet::new(),
        };
        assert!(!changed.contains_identity(Path::new("src/lib.rs")));
    }

    /// Every typed sniff failure keeps the request's spelling in the
    /// message, and a raw Git failure names the repository.
    #[test]
    fn failure_messages_name_the_request_and_the_repository() {
        let request = request(ChangedFlag::Changed, Some("nope"));
        let bare = SniffError::BareRepository {
            path: PathBuf::from("/repos/bare.git"),
        };
        let git = SniffError::Git {
            operation: "status",
            source: "corrupt index".into(),
        };
        let message = failure(&bare, Path::new("/repos/bare.git"), &request);
        assert!(message.contains("--changed=nope"), "{message}");
        let message = failure(&git, Path::new("/repos/app"), &request);
        assert!(message.contains("--changed=nope"), "{message}");
        assert!(message.contains("/repos/app"), "{message}");
        assert!(message.contains("git status failed"), "{message}");
    }

    /// A keyword base that cannot pick one commit names the way forward in
    /// the flag the user wrote: `default` when there is no upstream, an
    /// explicit ref otherwise.
    #[test]
    fn keyword_failures_suggest_a_base_in_the_given_flag() {
        let path = PathBuf::from("/repos/app");
        let no_upstream = SniffError::NoUpstream { branch: "feature".into(), path: path.clone() };
        let ancestry = [
            SniffError::BaseNeedsBranch { base: "upstream", needs: "a checked-out branch", state: "detached", path: path.clone() },
            SniffError::MissingBaseRef { base: "default", reference: "refs/remotes/origin/HEAD".into(), path: path.clone() },
            SniffError::NoMergeBase { base: "upstream", tip: "refs/heads/x".into(), path: path.clone() },
            SniffError::IncompleteHistory { base: "default", tip: "refs/remotes/origin/main".into(), path: path.clone() },
            SniffError::MultipleMergeBases { base: "upstream", tip: "refs/heads/x".into(), bases: vec!["a".into(), "b".into()], path: path.clone() },
        ];
        for flag in [ChangedFlag::Changed, ChangedFlag::ChangedFiles] {
            let spelling = flag.spelling();
            let upstream = request(flag, Some("upstream"));
            let message = failure(&no_upstream, &path, &upstream);
            assert!(message.starts_with(&format!("{spelling}=upstream failed: branch 'feature'")), "{message}");
            assert!(message.contains(&format!("use {spelling}=default")), "{message}");
            for error in &ancestry {
                let message = failure(error, &path, &upstream);
                assert!(message.contains(&format!("{spelling}=<ref>")), "{message}");
            }
        }
    }

    /// Discovery outside any repository is the one failure sniff reports as
    /// `Ok(None)`; the message must still name the directory searched.
    #[test]
    fn resolving_outside_a_repository_names_the_directory() {
        // A system temp directory is outside any repository the test
        // controls; should one happen to sit inside a work tree, the
        // assertion still holds only for the error arm, so skip when
        // discovery finds something.
        if let Ok(dir) = tempfile::tempdir()
            && GitRepo::discover(dir.path()).ok().flatten().is_none()
        {
            let error = resolve(&request(ChangedFlag::ChangedFiles, None), dir.path()).unwrap_err();
            assert!(error.contains("--changed-files"), "{error}");
            assert!(error.contains(&dir.path().display().to_string()), "{error}");
        }
    }
}
