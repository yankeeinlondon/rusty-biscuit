//! Whether the checkout a command reads is the committed tree it names.
//!
//! A planning context identifies committed inputs (the head and its tree),
//! but selection reads the checkout on disk: Cargo metadata, member
//! manifests, recipes, and test sources. [`checkout_departure`] is the
//! boundary between the two. A request whose checkout departs from its head
//! is a worktree preview ([`crate::context::Unpublishable::WorktreePreview`]),
//! so it has no shared key, reuses no candidate, and writes no claim. The
//! rule is described in `ci-planner/docs/plan-reuse.md`.

use std::collections::BTreeSet;
use std::path::{Component, Path};

use sniff::SniffError;
use sniff::filesystem::git::{ChangedBase, EolConversion, GitPath, GitRepo};

use crate::context::POLICY_INPUTS;
use crate::error::{PlanError, Result};

/// A top-level name that is a planning input although the committed tree
/// need not contain it: Cargo reads its configuration there.
const CARGO_CONFIGURATION: &str = ".cargo";

/// Why the checkout at `repository` is not the clean committed tree of
/// `head`; `None` when it is.
///
/// The checkout departs when its `HEAD` is not `head`'s commit, when any
/// tracked path is staged, modified, or deleted, when any path is unmerged,
/// when the index hides a file on disk from status (an assume-unchanged
/// entry, or a skip-worktree entry whose path exists; a sparse checkout's
/// absent skip-worktree path is no departure),
/// or when a nonignored untracked path lies under a top-level name the
/// committed tree contains (or under `.cargo`, or names a fixed policy
/// input). An untracked top-level name the committed tree does not have
/// (scratch output such as `context.json`, a nested checkout) is not a
/// planning input and does not count. A status that cannot be read is a
/// departure, never a clean checkout.
///
/// Status is read in-process through `sniff` (gix), which compares the
/// working tree through Git's filters, so a checkout whose line endings
/// were converted on checkout is not dirty.
///
/// # Errors
///
/// A runtime error when the repository cannot be opened or `head` is not a
/// commit.
pub fn checkout_departure(repository: &Path, head: &str) -> Result<Option<String>> {
    let failed = |error: &dyn std::fmt::Display| PlanError::runtime(format!("could not read the commit {head}: {error}"));
    let opened = gix::open(repository).map_err(|error| failed(&error))?;
    let wanted = opened
        .rev_parse_single(head)
        .map_err(|error| failed(&error))?
        .object()
        .map_err(|error| failed(&error))?
        .peel_to_commit()
        .map_err(|error| failed(&error))?;
    match opened.head_id() {
        Ok(id) if id.detach() == wanted.id => {}
        Ok(id) => return Ok(Some(format!("its HEAD is {}, not {}", id.detach(), wanted.id))),
        Err(error) => return Ok(Some(format!("its HEAD cannot be read: {error}"))),
    }

    let index = match opened.index_or_empty() {
        Ok(index) => index,
        Err(error) => return Ok(Some(format!("its index cannot be read: {error}"))),
    };
    if let Some(why) = hidden_from_status(&opened, &index) {
        return Ok(Some(why));
    }

    let changed = match GitRepo::discover(repository) {
        Ok(Some(repo)) => repo.changed_paths(ChangedBase::Omitted),
        Ok(None) => return Ok(Some("it is not a Git working tree".to_owned())),
        Err(error) => Err(error),
    };
    let changed = match changed {
        Ok(paths) => paths,
        Err(SniffError::MergeConflicts { paths, .. }) => {
            return Ok(Some(format!("it has {} unmerged path(s)", paths.len())));
        }
        Err(error) => return Ok(Some(format!("its status cannot be read: {error}"))),
    };
    if changed.is_empty() {
        return Ok(None);
    }

    let mut guarded: BTreeSet<String> = POLICY_INPUTS
        .iter()
        .filter_map(|path| path.split('/').next())
        .chain([CARGO_CONFIGURATION])
        .map(str::to_owned)
        .collect();
    let tree = wanted.tree().map_err(|error| failed(&error))?;
    for entry in tree.iter() {
        let entry = entry.map_err(|error| failed(&error))?;
        guarded.insert(entry.filename().to_string());
    }

    let inputs: Vec<String> = changed
        .iter()
        .map(|path| git_spelling(path))
        .filter(|path| {
            let top = path.split('/').next().unwrap_or_default();
            // A spelling that is not plain UTF-8 cannot be matched, so it
            // counts.
            path.contains(char::REPLACEMENT_CHARACTER)
                || guarded.contains(top)
                || index.entry_by_path(path.as_str().into()).is_some()
        })
        .collect();
    Ok(match inputs.as_slice() {
        [] => None,
        [only] => Some(format!("it has an uncommitted change to {only}")),
        [first, rest @ ..] => Some(format!("it has uncommitted changes to {first} and {} other path(s)", rest.len())),
    })
}

/// A path and the contents Git would store there, `None` for a file that is
/// gone.
pub type UncommittedChange = (String, Option<Vec<u8>>);

/// Every uncommitted change at `repository`; `None` when
/// the checkout's `HEAD` is not `head` or its status cannot vouch for every
/// tracked file. A clean checkout has no change. Submodules and nested
/// repositories are left as `head` has them.
///
/// # Errors
///
/// A runtime error when the repository or a changed file cannot be read.
pub fn uncommitted_changes(repository: &Path, head: &str) -> Result<Option<Vec<UncommittedChange>>> {
    let Some(_) = checkout_departure(repository, head)? else { return Ok(Some(Vec::new())) };
    let failed = |error: &dyn std::fmt::Display| {
        PlanError::runtime(format!("could not read the changes at {}: {error}", repository.display()))
    };
    let opened = gix::open(repository).map_err(|error| failed(&error))?;
    if opened.head_id().ok().map(|id| id.to_hex().to_string()).as_deref() != Some(head) {
        return Ok(None);
    }
    if hidden_departure(repository)?.is_some() {
        return Ok(None);
    }
    let Some(repo) = GitRepo::discover(repository).map_err(|error| failed(&error))? else { return Ok(None) };
    let Ok(changed) = repo.changed_paths(ChangedBase::Omitted) else { return Ok(None) };
    let eol = repo.eol_reader().map_err(|error| failed(&error))?;
    let mut changes = Vec::new();
    for path in changed {
        let (native, spelled) = (repo.repo_root().join(&path), git_spelling(&path));
        let kind = match native.symlink_metadata() {
            Ok(metadata) => metadata.file_type(),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                changes.push((spelled, None));
                continue;
            }
            Err(error) => return Err(failed(&error)),
        };
        if kind.is_dir() {
            continue;
        }
        if !kind.is_file() {
            // A symlink's target is another file's contents.
            return Ok(None);
        }
        let bytes = std::fs::read(&native).map_err(|error| failed(&error))?;
        let git_path = GitPath::new(spelled.clone().into_bytes()).map_err(|error| failed(&error))?;
        let stored = match eol.to_git(&git_path, &bytes).map_err(|error| failed(&error))? {
            EolConversion::Converted(converted) => converted,
            _ => bytes,
        };
        changes.push((spelled, Some(stored)));
    }
    Ok(Some(changes))
}

/// Why the index hides a file on disk at `repository` from status, when it
/// does: the part of [`checkout_departure`] a status-only cleanliness check
/// cannot see. A caller that already asks status whether the checkout is
/// clean (the pre-push hook) adds this check so a file kept out of status by
/// `git update-index --assume-unchanged` or `--skip-worktree` cannot pass
/// for the committed one; a sparse checkout's absent skip-worktree path is
/// no departure.
///
/// # Errors
///
/// A runtime error when the repository cannot be opened. An index that
/// cannot be read is a reason, never a clean checkout.
pub fn hidden_departure(repository: &Path) -> Result<Option<String>> {
    let opened = gix::open(repository)
        .map_err(|error| PlanError::runtime(format!("could not open the repository at {}: {error}", repository.display())))?;
    Ok(match opened.index_or_empty() {
        Ok(index) => hidden_from_status(&opened, &index),
        Err(error) => Some(format!("its index cannot be read: {error}")),
    })
}

/// Why status cannot vouch for every tracked path, when it cannot.
///
/// Status skips an index entry flagged assume-unchanged or skip-worktree
/// without looking at the file. A sparse checkout's skip-worktree entry has
/// no file, so the planner reads nothing there and the entry is no
/// departure. A skip-worktree entry whose path exists on disk, or any
/// assume-unchanged entry (the idiom for hiding a local edit), is a file
/// the planner may read and status never compared.
fn hidden_from_status(repository: &gix::Repository, index: &gix::index::State) -> Option<String> {
    use gix::index::entry::Flags;

    let Some(workdir) = repository.workdir() else {
        return Some("it is not a Git working tree".to_owned());
    };
    let hidden: Vec<String> = index
        .entries()
        .iter()
        .filter(|entry| {
            entry.flags.contains(Flags::ASSUME_VALID)
                || (entry.flags.contains(Flags::SKIP_WORKTREE)
                    && gix::path::from_bstr(entry.path(index))
                        .is_ok_and(|path| workdir.join(path).symlink_metadata().is_ok()))
        })
        .map(|entry| entry.path(index).to_string())
        .collect();
    match hidden.as_slice() {
        [] => None,
        [only] => Some(format!("its index hides {only} from status (assume-unchanged, or skip-worktree and present)")),
        [first, rest @ ..] => Some(format!(
            "its index hides {first} and {} other path(s) from status (assume-unchanged, or skip-worktree and present)",
            rest.len()
        )),
    }
}

/// A repository-relative native path in Git's `/`-separated spelling.
fn git_spelling(path: &Path) -> String {
    path.components()
        .map(|component| match component {
            Component::Normal(part) => part.to_string_lossy(),
            other => other.as_os_str().to_string_lossy(),
        })
        .collect::<Vec<_>>()
        .join("/")
}
