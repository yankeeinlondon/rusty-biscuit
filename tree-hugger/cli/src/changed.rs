//! The `--changed-files` file selection, the set of files Git reports as
//! changed in the repository containing the invocation, keyed so a
//! declaration command's ordinary selection can be narrowed to it; and the
//! `--changed` comparison request, whose added and modified declarations
//! narrow it further ([`crate::change_selection`]).
//!
//! Git paths are candidates, never explicit selectors: the set only removes
//! files from what the scanner already selected, so fixtures, ignored files
//! and out-of-scope paths are never re-included by Git's report.

use std::collections::HashSet;
use std::fmt;
use std::path::{Path, PathBuf};

use tree_hugger::package::checkout::{
    BaseSuggestion, ChangeRequestError, ChangedBase, ChangedCheckout, StatusPolicy,
};

/// Which of the two changed flags the user wrote; the spelling is kept so
/// every message names the flag given.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ChangedFlag {
    /// `--changed`.
    Changed,
    /// `--changed-files`.
    ChangedFiles,
    /// `hug blast-radius --base`.
    BlastBase,
}

impl ChangedFlag {
    fn spelling(self) -> &'static str {
        match self {
            Self::Changed => "--changed",
            Self::ChangedFiles => "--changed-files",
            Self::BlastBase => "--base",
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

    /// Whether this is `--changed`: declarations, compared with the base.
    pub(crate) fn selects_declarations(&self) -> bool {
        self.flag == ChangedFlag::Changed
    }

    /// The sniff base this request resolves against: the bare flag is
    /// omitted, exactly `head`, `upstream` and `default` are keywords, and
    /// any other token is an explicit Git reference.
    pub(crate) fn base(&self) -> ChangedBase {
        self.base
            .as_deref()
            .map_or(ChangedBase::Omitted, ChangedBase::from_token)
    }
}

impl fmt::Display for ChangedRequest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let flag = self.flag.spelling();
        match &self.base {
            None if self.flag == ChangedFlag::BlastBase => f.write_str("blast-radius"),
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
    let checkout = ChangedCheckout::preflight(cwd, request.base(), StatusPolicy::FileOnly)
        .map_err(|error| failure(&error, request))?;
    let identities = checkout
        .present_owned_files()
        .map_err(|error| failure(&error, request))?;
    Ok(ChangedFiles { identities })
}

/// Compares the changed sources `selection` admits with the request's base
/// (`--changed`). File errors are part of the report; only a request
/// failure is an error, in [`resolve`]'s message form.
pub(crate) fn compare(
    request: &ChangedRequest,
    cwd: &Path,
    selection: tree_hugger::scanner::SourceSelection,
    cache: Option<&tree_hugger::cache::SymbolCache>,
    include_locals: bool,
) -> Result<tree_hugger::change::ChangeReport, String> {
    let request_base = request.base();
    tree_hugger::change::compare_changes(tree_hugger::change::ChangeRequest {
        start: cwd,
        base: request_base,
        selection,
        cache: cache.map_or(tree_hugger::change::CachePolicy::Disabled, tree_hugger::change::CachePolicy::Use),
        include_formatting: false,
        include_locals,
        scope: None,
    })
    .map_err(|error| failure(&error, request))
}

/// The exit-1 message for a failed changed-set resolution.
///
/// Sniff's typed failures already name the repository (and, for conflicts,
/// every conflicted path), so they carry the request's spelling; a raw Git
/// failure names neither, so both are added. A base keyword that cannot
/// pick one commit says how to supply one instead, in the spelling of the
/// flag the user gave.
pub(crate) fn failure(error: &ChangeRequestError, request: &ChangedRequest) -> String {
    let flag = request.flag.spelling();
    match error {
        ChangeRequestError::NotARepository { start } => format!(
            "{request} needs a git repository; {} is not inside one",
            start.display()
        ),
        ChangeRequestError::Discovery { start, source } => format!(
            "could not discover a git repository from {}: {source}",
            start.display()
        ),
        ChangeRequestError::Git { operation, source, root } => format!(
            "{request} could not read the repository at {}: git {operation} failed: {source}",
            root.display()
        ),
        ChangeRequestError::Base {
            source,
            suggestion: BaseSuggestion::DefaultBranch,
        } => format!(
            "{request} failed: {source}; use {flag}=default for the remote's default branch, or {flag}=<ref>"
        ),
        ChangeRequestError::Base { source, .. } => format!(
            "{request} failed: {source}; give an explicit local base with {flag}=<ref>"
        ),
        ChangeRequestError::Ownership { path, source } => format!(
            "{flag} could not verify checkout ownership of {}: {source}",
            path.display()
        ),
        _ => format!("{request} failed: {error}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tree_hugger::package::checkout::{GitRepo, SniffError};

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

    /// An ownership failure names the flag the user wrote and the path.
    #[test]
    fn ownership_inspection_failure_is_an_error_naming_the_flag_and_path() {
        for (flag, spelling) in [(ChangedFlag::Changed, "--changed "), (ChangedFlag::ChangedFiles, "--changed-files ")] {
            let error = ChangeRequestError::Ownership {
                path: PathBuf::from("/repos/app/unavailable.rs"),
                source: std::io::Error::from(std::io::ErrorKind::PermissionDenied),
            };
            let error = failure(&error, &request(flag, None));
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
        let message = failure(&ChangeRequestError::observation(bare, Path::new("/repos/bare.git")), &request);
        assert!(message.contains("--changed=nope"), "{message}");
        let message = failure(&ChangeRequestError::observation(git, Path::new("/repos/app")), &request);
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
        let ancestry = || {
            [
                SniffError::BaseNeedsBranch { base: "upstream", needs: "a checked-out branch", state: "detached", path: path.clone() },
                SniffError::MissingBaseRef { base: "default", reference: "refs/remotes/origin/HEAD".into(), path: path.clone() },
                SniffError::BaseRefNotSymbolic { base: "default", reference: "refs/remotes/origin/HEAD".into(), path: path.clone() },
                SniffError::NoMergeBase { base: "upstream", tip: "refs/heads/x".into(), path: path.clone() },
                SniffError::IncompleteHistory { base: "default", tip: "refs/remotes/origin/main".into(), path: path.clone() },
                SniffError::MultipleMergeBases { base: "upstream", tip: "refs/heads/x".into(), bases: vec!["a".into(), "b".into()], path: path.clone() },
            ]
        };
        for flag in [ChangedFlag::Changed, ChangedFlag::ChangedFiles] {
            let spelling = flag.spelling();
            let upstream = request(flag, Some("upstream"));
            let no_upstream = SniffError::NoUpstream { branch: "feature".into(), path: path.clone() };
            let message = failure(&ChangeRequestError::observation(no_upstream, &path), &upstream);
            assert!(message.starts_with(&format!("{spelling}=upstream failed: branch 'feature'")), "{message}");
            assert!(message.contains(&format!("use {spelling}=default")), "{message}");
            for error in ancestry() {
                let message = failure(&ChangeRequestError::observation(error, &path), &upstream);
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
