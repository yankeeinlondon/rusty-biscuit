//! A pinned, read-only view of the tree committed at `HEAD`. See
//! [`GitRepo::committed_tree`].

use std::collections::BTreeMap;

use gix::bstr::{BStr, ByteSlice as _};
use gix::objs::tree::EntryKind;

use super::git_path::GitPath;
use super::repo_contents::{LeafMode, ObjectError, PinnedObjects, TreeLeaf};
use super::types::GitRepo;
use crate::performance::{self, counters};
use crate::{Result, SniffError};

/// What a committed tree holds at one repository-relative path.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum CommittedEntry {
    /// The committed tree has no entry at this path. Also reported for a path
    /// below a file, a symbolic link, or a submodule, since the commit records
    /// nothing there.
    Absent,
    /// A regular file: its committed bytes exactly as stored, with no
    /// end-of-line conversion, smudge filter, or LFS resolution.
    Blob {
        /// The stored bytes.
        bytes: Vec<u8>,
        /// Whether the entry's mode is `100755`.
        executable: bool,
    },
    /// A symbolic link. Never followed: `target` is the link text as
    /// committed, which may be relative, absolute, or dangling.
    Symlink {
        /// The stored link text.
        target: Vec<u8>,
    },
    /// A directory (a tree entry). It has no bytes of its own.
    Directory,
    /// A submodule (a gitlink entry): the commit it pins in another
    /// repository, whose content this snapshot cannot read.
    Submodule {
        /// Full hex id of the pinned commit.
        commit_id: String,
    },
}

/// What kind of non-directory entry a committed tree records at a path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum CommittedEntryKind {
    /// A regular file.
    File {
        /// Whether the entry's mode is `100755`.
        executable: bool,
    },
    /// A symbolic link.
    Symlink,
    /// A submodule (gitlink): a commit in another repository.
    Submodule,
}

/// What a committed tree records at one path, read from tree objects alone:
/// [`CommittedTreeSnapshot::entry_kind`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum CommittedPathKind {
    /// A regular file.
    File {
        /// Whether the entry's mode is `100755`.
        executable: bool,
    },
    /// A symbolic link.
    Symlink,
    /// A directory (a tree entry).
    Directory,
    /// A submodule (gitlink): a commit in another repository.
    Submodule,
}

/// One entry of [`CommittedTreeSnapshot::entries_under`]: its metadata only,
/// with no object content loaded.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct CommittedTreeEntry {
    /// The full repository-relative path, as Git stores it.
    pub path: GitPath,
    /// What the entry is.
    pub kind: CommittedEntryKind,
    /// Full hex id of the entry's object: the blob for a file or symbolic
    /// link, the pinned commit for a submodule.
    pub object_id: String,
}

/// The tree committed at `HEAD` when [`GitRepo::committed_tree`] ran.
///
/// The commit and tree ids are pinned at capture, so later commits, branch
/// switches, staging, and working-copy edits never change what this snapshot
/// reads. It owns its own thread-safe object access and is `Send + Sync`;
/// every read opens a short-lived thread-local handle, so concurrent reads
/// from several threads are allowed.
///
/// Reads go to the object database only: no filters, external helpers,
/// hooks, or Git subprocesses run. A missing or corrupt object is an error,
/// never [`CommittedEntry::Absent`].
pub struct CommittedTreeSnapshot {
    objects: gix::ThreadSafeRepository,
    /// `None` when `HEAD` was unborn: the view is then empty.
    pinned: Option<Pinned>,
}

#[derive(Clone, Copy)]
struct Pinned {
    commit: gix::ObjectId,
    tree: gix::ObjectId,
}

const _: () = {
    const fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<CommittedTreeSnapshot>();
};

impl std::fmt::Debug for CommittedTreeSnapshot {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CommittedTreeSnapshot")
            .field("commit_id", &self.commit_id())
            .field("tree_id", &self.tree_id())
            .finish_non_exhaustive()
    }
}

impl GitRepo {
    /// Capture the tree committed at this repository's `HEAD` (in a linked
    /// worktree, that worktree's own `HEAD`).
    ///
    /// Uses the already-open repository handle; nothing is rediscovered. A
    /// bare repository is accepted, since only `HEAD` and objects are read.
    ///
    /// ## Returns
    ///
    /// An unborn `HEAD` (a repository with no commit yet) is a valid empty
    /// view: [`CommittedTreeSnapshot::commit_id`] is `None`, `paths` is
    /// empty, and every read is [`CommittedEntry::Absent`].
    ///
    /// ## Errors
    ///
    /// [`SniffError::Git`] tagged `"committed tree"` when `HEAD` cannot be
    /// read or peeled, does not name a commit, or its commit or root tree
    /// object is missing or corrupt.
    pub fn committed_tree(&self) -> Result<CommittedTreeSnapshot> {
        self.with_gix(|repo| {
            let head = repo
                .head()
                .map_err(|error| SniffError::git("committed tree", error))?;
            let Some(commit_id) = head
                .try_into_peeled_id()
                .map_err(|error| SniffError::git("committed tree", error))?
            else {
                return Ok(CommittedTreeSnapshot {
                    objects: repo.clone().into_sync(),
                    pinned: None,
                });
            };
            let commit = repo
                .find_commit(commit_id)
                .map_err(|error| SniffError::git("committed tree", error))?;
            let tree = commit
                .tree_id()
                .map_err(|error| SniffError::git("committed tree", error))?
                .detach();
            // Fail at capture, not at first read, when the root tree is gone.
            repo.find_tree(tree)
                .map_err(|error| SniffError::git("committed tree", error))?;
            Ok(CommittedTreeSnapshot {
                objects: repo.clone().into_sync(),
                pinned: Some(Pinned {
                    commit: commit_id.detach(),
                    tree,
                }),
            })
        })
    }

    /// Capture the tree of the commit whose full hex id is `commit_id`,
    /// whatever `HEAD` names: the same read-only view as
    /// [`Self::committed_tree`], pinned to a commit the caller chose (a pull
    /// request's base and head, for example).
    ///
    /// Only a full object id is accepted, never a ref name, an abbreviation,
    /// or a revision expression, so the view cannot move under the caller
    /// and no revision parsing runs.
    ///
    /// ## Errors
    ///
    /// [`SniffError::Git`] tagged `"committed tree at"` when `commit_id` is
    /// not a full hex object id, or the object is absent, is not a commit,
    /// or its root tree is missing or corrupt.
    pub fn committed_tree_at(&self, commit_id: &str) -> Result<CommittedTreeSnapshot> {
        let id = gix::ObjectId::from_hex(commit_id.as_bytes())
            .map_err(|error| SniffError::git("committed tree at", error))?;
        self.with_gix(|repo| {
            let commit = repo
                .find_commit(id)
                .map_err(|error| SniffError::git("committed tree at", error))?;
            let tree = commit
                .tree_id()
                .map_err(|error| SniffError::git("committed tree at", error))?
                .detach();
            repo.find_tree(tree)
                .map_err(|error| SniffError::git("committed tree at", error))?;
            Ok(CommittedTreeSnapshot {
                objects: repo.clone().into_sync(),
                pinned: Some(Pinned { commit: id, tree }),
            })
        })
    }
}

impl GitRepo {
    /// [`Self::committed_tree_at`] with a typed failure, for callers that
    /// must tell a missing object from an unreadable one.
    ///
    /// ## Errors
    ///
    /// [`ObjectError::Missing`] when the commit or its root tree is absent;
    /// [`ObjectError::Unreadable`] when `commit_id` is not a full hex id, or
    /// either object is corrupt or of the wrong kind.
    pub fn pin_commit_tree(
        &self,
        commit_id: &str,
    ) -> std::result::Result<CommittedTreeSnapshot, ObjectError> {
        let id = gix::ObjectId::from_hex(commit_id.as_bytes()).map_err(|error| {
            ObjectError::unreadable(commit_id, SniffError::git("committed tree at", error))
        })?;
        self.with_gix(|repo| {
            fn unreadable(
                id: gix::ObjectId,
                error: impl Into<Box<dyn std::error::Error + Send + Sync + 'static>>,
            ) -> ObjectError {
                ObjectError::unreadable(id, SniffError::git("committed tree at", error))
            }
            let commit = match repo.try_find_object(id) {
                Ok(Some(object)) => object.try_into_commit().map_err(|error| unreadable(id, error))?,
                Ok(None) => return Err(ObjectError::missing(id)),
                Err(error) => return Err(unreadable(id, error)),
            };
            let tree = commit
                .tree_id()
                .map_err(|error| unreadable(id, error))?
                .detach();
            match repo.try_find_object(tree) {
                Ok(Some(object)) => {
                    object.try_into_tree().map_err(|error| unreadable(tree, error))?;
                }
                Ok(None) => return Err(ObjectError::missing(tree)),
                Err(error) => return Err(unreadable(tree, error)),
            }
            Ok(CommittedTreeSnapshot {
                objects: repo.clone().into_sync(),
                pinned: Some(Pinned { commit: id, tree }),
            })
        })
    }

    /// Resolve a revision (a ref name, an abbreviated or full id, or a
    /// revision expression such as `HEAD~2`) to the full hex id of the
    /// commit it names, peeling annotated tags. Only local refs and objects
    /// are read; nothing is fetched.
    ///
    /// Pair it with [`Self::committed_tree_at`] to pin a revision once.
    ///
    /// ## Errors
    ///
    /// - [`SniffError::UnresolvedReference`] when `revision` names no local
    ///   object (including an empty `revision`).
    /// - [`SniffError::NonCommitReference`] when it names a tree or blob.
    /// - [`SniffError::Git`] for rev-parse, object-read, and peel failures.
    pub fn resolve_commit(&self, revision: &str) -> Result<String> {
        self.with_gix(|repo| {
            super::discovery::resolve_commit_base(repo, revision, self.repo_root())
                .map(|id| id.to_string())
        })
    }
}

impl CommittedTreeSnapshot {
    /// Full hex id of the pinned commit, or `None` when `HEAD` was unborn.
    pub fn commit_id(&self) -> Option<String> {
        self.pinned.map(|pinned| pinned.commit.to_string())
    }

    /// Full hex id of the pinned commit's root tree, or `None` when `HEAD`
    /// was unborn.
    pub fn tree_id(&self) -> Option<String> {
        self.pinned.map(|pinned| pinned.tree.to_string())
    }

    /// What the pinned tree holds at `path`.
    ///
    /// `path` is repository-relative with `/` separators on every OS. A
    /// symbolic link is reported, never followed, including one standing in
    /// for a parent directory of `path`.
    ///
    /// ## Errors
    ///
    /// - [`SniffError::InvalidRepositoryPath`]: `path` is empty, absolute
    ///   (leading `/` or a drive prefix such as `C:`), has an empty, `.`, or
    ///   `..` component, or contains `\` or NUL. `\` is rejected on every OS,
    ///   Windows included, so a path means the same thing on every host;
    ///   convert native separators before calling.
    /// - [`SniffError::Git`] tagged `"committed tree read"`: a tree or blob
    ///   object on the way is missing or corrupt.
    pub fn read_file(&self, path: &str) -> Result<CommittedEntry> {
        let components = repository_components(path)?;
        let components: Vec<&[u8]> = components.iter().map(|name| name.as_bytes()).collect();
        self.read_components(&components)
    }

    /// What the pinned tree holds at `path`, spelled with Git's own bytes.
    ///
    /// The byte-native counterpart of [`Self::read_file`]: names that are
    /// not UTF-8, or that this host could not spell natively, are read
    /// exactly. The same entry rules apply.
    ///
    /// ## Errors
    ///
    /// [`SniffError::Git`] tagged `"committed tree read"`: a tree or blob
    /// object on the way is missing or corrupt.
    pub fn read_git_path(&self, path: &GitPath) -> Result<CommittedEntry> {
        let components: Vec<&[u8]> = path.components().collect();
        self.read_components(&components)
    }

    /// [`Self::read_file`] for a byte-native Git path, so a committed name
    /// that is not UTF-8 can be read back.
    ///
    /// Components are raw bytes separated by `/`; every other byte,
    /// including `\` and a drive-letter-like `C:`, is part of a component
    /// name, exactly as Git stores it.
    ///
    /// ## Errors
    ///
    /// - [`SniffError::InvalidRepositoryPath`]: `path` is empty, starts with
    ///   `/`, has an empty, `.`, or `..` component, or contains NUL.
    /// - [`SniffError::Git`] tagged `"committed tree read"`: a tree or blob
    ///   object on the way is missing or corrupt.
    pub fn read_file_bytes(&self, path: &[u8]) -> Result<CommittedEntry> {
        let components = git_path_components(path)?;
        self.read_components(&components)
    }

    /// Every regular file, symbolic link and submodule at or below `prefix`
    /// (the whole tree when `None`), with metadata only: no blob content is
    /// loaded. Entries come in byte order of their full path, and
    /// directories are walked, not listed.
    ///
    /// A `prefix` the tree does not hold as a directory — absent, or a file,
    /// link or submodule — has nothing under it. Empty when `HEAD` was
    /// unborn.
    ///
    /// ## Errors
    ///
    /// [`SniffError::Git`] tagged `"committed tree entries"`: a tree object
    /// is missing or corrupt. [`SniffError::InvalidRepositoryPath`]: the tree
    /// holds a name that is not a valid path component.
    pub fn entries_under(&self, prefix: Option<&GitPath>) -> Result<Vec<CommittedTreeEntry>> {
        let Some(pinned) = self.pinned else {
            return Ok(Vec::new());
        };
        let repo = self.objects.to_thread_local();
        let mut root = pinned.tree;
        let mut start = Vec::new();
        if let Some(prefix) = prefix {
            for name in prefix.components() {
                let tree = repo
                    .find_tree(root)
                    .map_err(|error| SniffError::git("committed tree entries", error))?;
                let decoded = tree
                    .decode()
                    .map_err(|error| SniffError::git("committed tree entries", error))?;
                let Some(entry) = decoded.entries.iter().find(|entry| entry.filename == BStr::new(name))
                else {
                    return Ok(Vec::new());
                };
                if entry.mode.kind() != EntryKind::Tree {
                    return Ok(Vec::new());
                }
                root = entry.oid.to_owned();
            }
            start = prefix.as_bytes().to_vec();
            start.push(b'/');
        }
        let mut entries = Vec::new();
        // Depth-first in tree order, which is byte order of the full path.
        let mut stack = vec![(raw_tree_entries(&repo, root)?.into_iter(), start)];
        while let Some((children, prefix)) = stack.last_mut() {
            let Some((kind, name, id)) = children.next() else {
                stack.pop();
                continue;
            };
            let mut path = prefix.clone();
            path.extend_from_slice(&name);
            let kind = match kind {
                EntryKind::Tree => {
                    path.push(b'/');
                    stack.push((raw_tree_entries(&repo, id)?.into_iter(), path));
                    continue;
                }
                EntryKind::Blob => CommittedEntryKind::File { executable: false },
                EntryKind::BlobExecutable => CommittedEntryKind::File { executable: true },
                EntryKind::Link => CommittedEntryKind::Symlink,
                EntryKind::Commit => CommittedEntryKind::Submodule,
            };
            entries.push(CommittedTreeEntry {
                path: GitPath::new(path)?,
                kind,
                object_id: id.to_string(),
            });
        }
        Ok(entries)
    }

    /// What the pinned tree records at `path`, or `None` when it records
    /// nothing there (the same cases [`CommittedEntry::Absent`] covers).
    ///
    /// Only the tree objects on the way to `path` are read; the entry's own
    /// object (a file's or link's blob, a directory's tree) is never opened,
    /// so a missing blob does not hide that its entry exists.
    ///
    /// ## Errors
    ///
    /// [`SniffError::Git`] tagged `"committed tree read"`: a tree object on
    /// the way is missing or corrupt. Never reported as `None`.
    pub fn entry_kind(&self, path: &GitPath) -> Result<Option<CommittedPathKind>> {
        let components: Vec<&[u8]> = path.components().collect();
        let repo = self.objects.to_thread_local();
        Ok(self
            .locate(&repo, &components)?
            .map(|(kind, _)| match kind {
                EntryKind::Tree => CommittedPathKind::Directory,
                EntryKind::Commit => CommittedPathKind::Submodule,
                EntryKind::Link => CommittedPathKind::Symlink,
                EntryKind::Blob => CommittedPathKind::File { executable: false },
                EntryKind::BlobExecutable => CommittedPathKind::File { executable: true },
            }))
    }

    fn read_components(&self, components: &[&[u8]]) -> Result<CommittedEntry> {
        let repo = self.objects.to_thread_local();
        let Some((kind, id)) = self.locate(&repo, components)? else {
            return Ok(CommittedEntry::Absent);
        };
        Ok(match kind {
            EntryKind::Tree => CommittedEntry::Directory,
            EntryKind::Commit => CommittedEntry::Submodule {
                commit_id: id.to_string(),
            },
            EntryKind::Link => CommittedEntry::Symlink {
                target: read_blob(&repo, id)?,
            },
            EntryKind::Blob | EntryKind::BlobExecutable => CommittedEntry::Blob {
                bytes: read_blob(&repo, id)?,
                executable: kind == EntryKind::BlobExecutable,
            },
        })
    }

    /// The kind and object id of the entry at `components`, reading only the
    /// trees on the way; `None` where the commit records nothing.
    fn locate(
        &self,
        repo: &gix::Repository,
        components: &[&[u8]],
    ) -> Result<Option<(EntryKind, gix::ObjectId)>> {
        let Some(pinned) = self.pinned else {
            return Ok(None);
        };
        let mut tree_id = pinned.tree;
        let last = components.len() - 1;
        for (position, name) in components.iter().enumerate() {
            let tree = repo
                .find_tree(tree_id)
                .map_err(|error| SniffError::git("committed tree read", error))?;
            let decoded = tree
                .decode()
                .map_err(|error| SniffError::git("committed tree read", error))?;
            let Some(entry) = decoded
                .entries
                .iter()
                .find(|entry| entry.filename == BStr::new(*name))
            else {
                return Ok(None);
            };
            let kind = entry.mode.kind();
            let id = entry.oid.to_owned();
            if position < last {
                if kind != EntryKind::Tree {
                    return Ok(None);
                }
                tree_id = id;
                continue;
            }
            return Ok(Some((kind, id)));
        }
        unreachable!("a repository path always has a component")
    }

    /// Every leaf of the pinned tree (regular files, symbolic links, and
    /// submodule gitlinks), keyed by its raw repository-relative Git path
    /// with `/` separators, so names that are not UTF-8 are kept.
    ///
    /// Unlike [`Self::paths`], nothing is projected away: a gitlink is a
    /// [`LeafMode::Gitlink`] leaf whose `object_id` is the pinned commit.
    /// Only tree objects are read; no blob is loaded. Empty when `HEAD` was
    /// unborn.
    ///
    /// ## Errors
    ///
    /// [`ObjectError::Missing`] when a tree object is absent from the object
    /// database, [`ObjectError::Unreadable`] when one cannot be decoded.
    pub fn entries(&self) -> std::result::Result<BTreeMap<Vec<u8>, TreeLeaf>, ObjectError> {
        let mut leaves = BTreeMap::new();
        if let Some(pinned) = self.pinned {
            let repo = self.objects.to_thread_local();
            collect_tree_leaves(&repo, pinned.tree, &[], &mut leaves)?;
        }
        Ok(leaves)
    }

    /// Read access to the objects of the repository this snapshot was taken
    /// from, sharing its handle.
    pub fn objects(&self) -> PinnedObjects {
        PinnedObjects::new(self.objects.clone())
    }

    /// Every regular-file and symbolic-link path in the pinned tree,
    /// repository-relative with `/` separators, in byte order (the order of
    /// `git ls-tree -r --name-only`). Directories and submodules are not
    /// listed. Empty when `HEAD` was unborn.
    ///
    /// ## Errors
    ///
    /// [`SniffError::Git`] tagged `"committed tree paths"`: a tree object is
    /// missing or corrupt, or a committed path is not valid UTF-8 (reported
    /// rather than spelled lossily, since a lossy path could not be read
    /// back).
    pub fn paths(&self) -> Result<Vec<String>> {
        let Some(pinned) = self.pinned else {
            return Ok(Vec::new());
        };
        let repo = self.objects.to_thread_local();
        let mut paths = Vec::new();
        // Depth-first in tree order, which is byte order of the full path.
        // An explicit stack keeps a deeply nested tree off the call stack.
        let mut stack = vec![(
            tree_entries(&repo, pinned.tree, "")?.into_iter(),
            String::new(),
        )];
        while let Some((entries, prefix)) = stack.last_mut() {
            let Some((kind, name, id)) = entries.next() else {
                stack.pop();
                continue;
            };
            let path = format!("{prefix}{name}");
            match kind {
                EntryKind::Tree => {
                    let prefix = format!("{path}/");
                    stack.push((tree_entries(&repo, id, &prefix)?.into_iter(), prefix));
                }
                EntryKind::Commit => {}
                EntryKind::Blob | EntryKind::BlobExecutable | EntryKind::Link => paths.push(path),
            }
        }
        Ok(paths)
    }
}

/// The entries of tree `id` as owned `(kind, name, id)` triples, in tree
/// order. `prefix` only labels a non-UTF-8 name in the error.
fn tree_entries(
    repo: &gix::Repository,
    id: gix::ObjectId,
    prefix: &str,
) -> Result<Vec<(EntryKind, String, gix::ObjectId)>> {
    let tree = repo
        .find_tree(id)
        .map_err(|error| SniffError::git("committed tree paths", error))?;
    let decoded = tree
        .decode()
        .map_err(|error| SniffError::git("committed tree paths", error))?;
    decoded
        .entries
        .iter()
        .map(|entry| {
            let name = entry.filename.to_str().map_err(|_| {
                SniffError::git(
                    "committed tree paths",
                    std::io::Error::new(
                        std::io::ErrorKind::InvalidData,
                        format!("committed path is not UTF-8: {prefix}{}", entry.filename),
                    ),
                )
            })?;
            Ok((entry.mode.kind(), name.to_owned(), entry.oid.to_owned()))
        })
        .collect()
}

/// The entries of tree `id` as owned `(kind, name bytes, id)` triples, in
/// tree order.
fn raw_tree_entries(
    repo: &gix::Repository,
    id: gix::ObjectId,
) -> Result<Vec<(EntryKind, Vec<u8>, gix::ObjectId)>> {
    let tree = repo
        .find_tree(id)
        .map_err(|error| SniffError::git("committed tree entries", error))?;
    let decoded = tree
        .decode()
        .map_err(|error| SniffError::git("committed tree entries", error))?;
    Ok(decoded
        .entries
        .iter()
        .map(|entry| (entry.mode.kind(), entry.filename.to_vec(), entry.oid.to_owned()))
        .collect())
}

fn read_blob(repo: &gix::Repository, id: gix::ObjectId) -> Result<Vec<u8>> {
    performance::increment_counter(counters::GIT_BLOB_LOADS, 1);
    let mut blob = repo
        .find_blob(id)
        .map_err(|error| SniffError::git("committed tree read", error))?;
    Ok(blob.take_data())
}

/// The components of a byte-native Git path, or a typed error naming why it
/// is not one. Only `/` separates components.
fn git_path_components(path: &[u8]) -> Result<Vec<&[u8]>> {
    let reject = |reason: &'static str| SniffError::InvalidRepositoryPath {
        path: String::from_utf8_lossy(path).into_owned(),
        reason,
    };
    if path.is_empty() {
        return Err(reject("path is empty"));
    }
    if path.starts_with(b"/") {
        return Err(reject("path is absolute"));
    }
    if path.contains(&0) {
        return Err(reject("path contains NUL"));
    }
    let components: Vec<&[u8]> = path.split(|byte| *byte == b'/').collect();
    for component in &components {
        match *component {
            b"" => return Err(reject("path has an empty component")),
            b"." | b".." => return Err(reject("path has a '.' or '..' component")),
            _ => {}
        }
    }
    Ok(components)
}

/// Insert every leaf below tree `root` into `out`, each keyed by `prefix`
/// followed by its path inside `root`. An explicit stack keeps a deeply
/// nested tree off the call stack.
pub(super) fn collect_tree_leaves(
    repo: &gix::Repository,
    root: gix::ObjectId,
    prefix: &[u8],
    out: &mut BTreeMap<Vec<u8>, TreeLeaf>,
) -> std::result::Result<(), ObjectError> {
    let mut stack = vec![(root, prefix.to_vec())];
    while let Some((id, prefix)) = stack.pop() {
        let tree = match repo.try_find_object(id) {
            Ok(Some(object)) => object
                .try_into_tree()
                .map_err(|error| ObjectError::unreadable(id, SniffError::git("tree", error)))?,
            Ok(None) => return Err(ObjectError::missing(id)),
            Err(error) => return Err(ObjectError::unreadable(id, SniffError::git("tree", error))),
        };
        let decoded = tree
            .decode()
            .map_err(|error| ObjectError::unreadable(id, SniffError::git("tree", error)))?;
        for entry in &decoded.entries {
            let mut path = prefix.clone();
            path.extend_from_slice(entry.filename);
            let mode = match entry.mode.kind() {
                EntryKind::Tree => {
                    path.push(b'/');
                    stack.push((entry.oid.to_owned(), path));
                    continue;
                }
                EntryKind::Blob => LeafMode::Regular,
                EntryKind::BlobExecutable => LeafMode::Executable,
                EntryKind::Link => LeafMode::Symlink,
                EntryKind::Commit => LeafMode::Gitlink,
            };
            out.insert(
                path,
                TreeLeaf {
                    mode,
                    object_id: entry.oid.to_string(),
                },
            );
        }
    }
    Ok(())
}

/// The components of a repository-relative `/`-separated path, or a typed
/// error naming why it is not one.
fn repository_components(path: &str) -> Result<Vec<&str>> {
    let reject = |reason: &'static str| SniffError::InvalidRepositoryPath {
        path: path.to_owned(),
        reason,
    };
    if path.is_empty() {
        return Err(reject("path is empty"));
    }
    if path.starts_with('/') {
        return Err(reject("path is absolute"));
    }
    if path.contains('\\') {
        return Err(reject("path contains '\\'; use '/' separators"));
    }
    if path.contains('\0') {
        return Err(reject("path contains NUL"));
    }
    let components: Vec<&str> = path.split('/').collect();
    let first = components[0].as_bytes();
    if first.len() == 2 && first[0].is_ascii_alphabetic() && first[1] == b':' {
        return Err(reject("path has a drive prefix"));
    }
    for component in &components {
        match *component {
            "" => return Err(reject("path has an empty component")),
            "." | ".." => return Err(reject("path has a '.' or '..' component")),
            _ => {}
        }
    }
    Ok(components)
}
