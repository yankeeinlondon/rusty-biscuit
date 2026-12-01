//! Pinned, byte-native Git inputs for comparing two sides of a repository:
//! leaf descriptors, object access by id, a pinned index view, and a focused
//! untracked-file enumeration.
//!
//! These APIs keep what the legacy projections drop: non-UTF-8 names,
//! gitlinks, stage-zero modes, intent-to-add entries, and the distinction
//! between a missing object and an absent entry. Nothing here runs a filter,
//! hook, helper, or Git subprocess, and no worktree file content is read:
//! the untracked walk uses ignore rules only, never the status pipeline
//! (whose index/worktree comparison builds a resource cache that can run
//! clean filters).

use std::collections::BTreeMap;
use std::path::PathBuf;

use super::committed_tree::collect_tree_leaves;
use super::open::read_index;
use super::types::GitRepo;
use crate::{Result, SniffError};

/// The mode of one leaf entry in a Git tree or index.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
pub enum LeafMode {
    /// A regular file, `100644`.
    Regular,
    /// An executable regular file, `100755`.
    Executable,
    /// A symbolic link, `120000`; its blob is the link text.
    Symlink,
    /// A submodule pointer, `160000`; its object id is a commit in another
    /// repository.
    Gitlink,
}

impl LeafMode {
    /// The octal mode Git writes for this leaf.
    pub fn as_octal(self) -> &'static str {
        match self {
            Self::Regular => "100644",
            Self::Executable => "100755",
            Self::Symlink => "120000",
            Self::Gitlink => "160000",
        }
    }
}

/// One leaf of a committed tree.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct TreeLeaf {
    #[allow(missing_docs)]
    pub mode: LeafMode,
    /// Full hex id of the blob, or of the pinned commit for a gitlink.
    pub object_id: String,
}

/// A required Git object could not be used.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum ObjectError {
    /// The object database has no object with this id.
    #[error("Git object {object_id} is missing")]
    Missing {
        /// Full hex id of the missing object.
        object_id: String,
    },
    /// The object exists (or its id is malformed) but cannot be read or
    /// decoded as the expected kind.
    #[error("Git object {object_id} is unreadable")]
    Unreadable {
        /// Full hex id (or the malformed spelling) of the object.
        object_id: String,
        /// The backend failure.
        #[source]
        source: Box<SniffError>,
    },
}

impl ObjectError {
    pub(super) fn missing(id: gix::ObjectId) -> Self {
        Self::Missing {
            object_id: id.to_string(),
        }
    }

    pub(super) fn unreadable(id: impl ToString, source: SniffError) -> Self {
        Self::Unreadable {
            object_id: id.to_string(),
            source: Box::new(source),
        }
    }
}

impl From<ObjectError> for SniffError {
    fn from(error: ObjectError) -> Self {
        SniffError::git("object", error)
    }
}

/// Thread-safe, read-only access to a repository's object database by
/// object id. Cheap to clone; `Send + Sync`.
#[derive(Clone)]
pub struct PinnedObjects {
    objects: gix::ThreadSafeRepository,
}

const _: () = {
    const fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<PinnedObjects>();
    assert_send_sync::<PinnedIndex>();
};

impl std::fmt::Debug for PinnedObjects {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PinnedObjects").finish_non_exhaustive()
    }
}

impl PinnedObjects {
    pub(super) fn new(objects: gix::ThreadSafeRepository) -> Self {
        Self { objects }
    }

    /// A reader for the calling thread. Open one per thread and reuse it for
    /// many reads; opening is not free.
    pub fn reader(&self) -> ObjectReader {
        ObjectReader {
            repo: self.objects.to_thread_local(),
        }
    }
}

/// A single-thread object reader from [`PinnedObjects::reader`].
pub struct ObjectReader {
    repo: gix::Repository,
}

impl std::fmt::Debug for ObjectReader {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ObjectReader").finish_non_exhaustive()
    }
}

impl ObjectReader {
    /// The stored size of blob `object_id` from its object header, without
    /// loading its data.
    ///
    /// ## Errors
    ///
    /// [`ObjectError::Missing`] when there is no such object;
    /// [`ObjectError::Unreadable`] when `object_id` is not a full hex id or
    /// the header cannot be read.
    pub fn blob_size(&self, object_id: &str) -> std::result::Result<u64, ObjectError> {
        let id = parse_id(object_id)?;
        match self.repo.try_find_header(id) {
            Ok(Some(header)) => Ok(header.size()),
            Ok(None) => Err(ObjectError::missing(id)),
            Err(error) => Err(ObjectError::unreadable(id, SniffError::git("object header", error))),
        }
    }

    /// The exact stored bytes of blob `object_id`: no end-of-line
    /// conversion, smudge filter, or LFS resolution.
    ///
    /// ## Errors
    ///
    /// [`ObjectError::Missing`] when there is no such object;
    /// [`ObjectError::Unreadable`] when `object_id` is malformed, the object
    /// is corrupt, or it is not a blob.
    pub fn read_blob(&self, object_id: &str) -> std::result::Result<Vec<u8>, ObjectError> {
        let id = parse_id(object_id)?;
        crate::performance::increment_counter(crate::performance::counters::GIT_BLOB_LOADS, 1);
        match self.repo.try_find_object(id) {
            Ok(Some(object)) => {
                let mut blob = object
                    .try_into_blob()
                    .map_err(|error| ObjectError::unreadable(id, SniffError::git("blob", error)))?;
                Ok(blob.take_data())
            }
            Ok(None) => Err(ObjectError::missing(id)),
            Err(error) => Err(ObjectError::unreadable(id, SniffError::git("blob", error))),
        }
    }

    /// The Git blob id `bytes` would have in this repository (what
    /// `git hash-object` prints), computed without writing anything.
    pub fn blob_id(&self, bytes: &[u8]) -> String {
        gix::objs::compute_hash(self.repo.object_hash(), gix::objs::Kind::Blob, bytes)
            .map(|id| id.to_string())
            // Hashing in-memory bytes cannot fail short of a SHA-1
            // collision attack, which the hasher reports; an id that
            // matches nothing keeps such content visibly changed.
            .unwrap_or_default()
    }
}

fn parse_id(object_id: &str) -> std::result::Result<gix::ObjectId, ObjectError> {
    gix::ObjectId::from_hex(object_id.as_bytes())
        .map_err(|error| ObjectError::unreadable(object_id, SniffError::git("object id", error)))
}

/// One stage-zero index entry.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct IndexLeaf {
    #[allow(missing_docs)]
    pub mode: LeafMode,
    /// Full hex id of the staged blob, or the staged commit of a gitlink.
    pub object_id: String,
    /// The entry was added with `git add --intent-to-add`: the path is
    /// tracked but nothing is staged for it (its id is the empty blob).
    pub intent_to_add: bool,
    /// The entry is outside the sparse checkout (`skip-worktree`), so its
    /// absence on disk is not a deletion.
    pub skip_worktree: bool,
}

/// The index as it was when [`GitRepo::pinned_index`] ran: every stage-zero
/// leaf keyed by its raw Git path, with sparse directory entries expanded
/// from their pinned trees.
pub struct PinnedIndex {
    entries: BTreeMap<Vec<u8>, IndexLeaf>,
    state: gix::worktree::Index,
}

impl std::fmt::Debug for PinnedIndex {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PinnedIndex")
            .field("entries", &self.entries.len())
            .finish_non_exhaustive()
    }
}

impl PinnedIndex {
    /// Every leaf, in raw byte order of its path.
    pub fn entries(&self) -> &BTreeMap<Vec<u8>, IndexLeaf> {
        &self.entries
    }
}

/// Why [`GitRepo::pinned_index`] could not pin the index.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum IndexError {
    /// The repository is bare and has no index.
    #[error("a worktree is required to read the index")]
    WorktreeRequired,
    /// The index has an unmerged (stage 1–3) entry.
    #[error("the index is conflicted")]
    Conflicted {
        /// The first conflicted path, in index order.
        path: Vec<u8>,
    },
    /// The index file exists but cannot be read or decoded.
    #[error("the index is unreadable")]
    Unreadable(#[source] SniffError),
    /// A sparse directory entry's tree cannot be expanded.
    #[error(transparent)]
    Object(#[from] ObjectError),
}

/// What [`GitRepo::untracked_leaves`] found.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UntrackedScan {
    /// Every nonignored untracked leaf, with directories expanded, in raw
    /// byte order of its Git path.
    pub leaves: Vec<(Vec<u8>, UntrackedKind)>,
    /// Untracked directories that hold their own repository; their contents
    /// are not listed.
    pub nested_repositories: Vec<Vec<u8>>,
}

/// The on-disk kind of an untracked leaf.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
pub enum UntrackedKind {
    #[allow(missing_docs)]
    File,
    /// A symbolic link, never followed.
    Symlink,
}

/// How the worktree's filesystem is configured to behave, from `core.*`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WorktreeCapabilities {
    /// `core.fileMode`: the executable bit on disk is meaningful.
    pub executable_bit: bool,
    /// `core.symlinks`: symbolic links are checked out as links rather than
    /// as plain files holding the link text.
    pub symlinks: bool,
    /// `core.ignoreCase`: names differing only in case are the same file.
    pub ignore_case: bool,
    /// `core.precomposeUnicode`.
    pub precompose_unicode: bool,
}

impl GitRepo {
    /// Object access by id for this repository, sharing its handle.
    pub fn pinned_objects(&self) -> PinnedObjects {
        self.with_gix(|repo| PinnedObjects::new(repo.clone().into_sync()))
    }

    /// Pin the index: every stage-zero entry with its mode, object id,
    /// intent-to-add and skip-worktree flags, including gitlinks. A sparse
    /// index's directory entries are expanded from their trees, so the view
    /// always lists leaves. A missing index file is an empty index.
    ///
    /// The entries are copied out, so a later `git add` never changes the
    /// returned view; call again to observe the index anew.
    ///
    /// ## Errors
    ///
    /// See [`IndexError`]: a bare repository, a conflicted or unreadable
    /// index, or a sparse directory whose tree is missing or corrupt.
    pub fn pinned_index(&self) -> std::result::Result<PinnedIndex, IndexError> {
        if self.is_bare() {
            return Err(IndexError::WorktreeRequired);
        }
        self.with_gix(|repo| {
            let state = read_index(repo).map_err(IndexError::Unreadable)?;
            let mut entries = BTreeMap::new();
            for entry in state.entries() {
                let path = entry.path(&state);
                if entry.stage_raw() != 0 {
                    return Err(IndexError::Conflicted {
                        path: path.to_vec(),
                    });
                }
                let flags = entry.flags;
                let skip_worktree = flags.contains(gix::index::entry::Flags::SKIP_WORKTREE);
                let mode = entry.mode;
                let leaf_mode = if mode.is_sparse() {
                    // A sparse directory entry's path already ends in `/`
                    // (`out/`); appending another would yield `out//b.txt`.
                    let mut prefix = path.to_vec();
                    if !prefix.ends_with(b"/") {
                        prefix.push(b'/');
                    }
                    let mut leaves = BTreeMap::new();
                    collect_tree_leaves(repo, entry.id, &prefix, &mut leaves)?;
                    for (leaf_path, leaf) in leaves {
                        entries.insert(
                            leaf_path,
                            IndexLeaf {
                                mode: leaf.mode,
                                object_id: leaf.object_id,
                                intent_to_add: false,
                                skip_worktree: true,
                            },
                        );
                    }
                    continue;
                } else if mode.is_submodule() {
                    LeafMode::Gitlink
                } else if mode == gix::index::entry::Mode::SYMLINK {
                    LeafMode::Symlink
                } else if mode == gix::index::entry::Mode::FILE_EXECUTABLE {
                    LeafMode::Executable
                } else {
                    LeafMode::Regular
                };
                entries.insert(
                    path.to_vec(),
                    IndexLeaf {
                        mode: leaf_mode,
                        object_id: entry.id.to_string(),
                        intent_to_add: flags.contains(gix::index::entry::Flags::INTENT_TO_ADD),
                        skip_worktree,
                    },
                );
            }
            Ok(PinnedIndex { entries, state })
        })
    }

    /// The `core.*` filesystem settings that decide how disk entries map to
    /// Git modes.
    ///
    /// ## Errors
    ///
    /// [`SniffError::Git`] tagged `"filesystem options"` for an invalid
    /// boolean in the configuration.
    pub fn worktree_capabilities(&self) -> Result<WorktreeCapabilities> {
        self.with_gix(|repo| {
            let caps = repo
                .filesystem_options()
                .map_err(|error| SniffError::git("filesystem options", error))?;
            Ok(WorktreeCapabilities {
                executable_bit: caps.executable_bit,
                symlinks: caps.symlink,
                ignore_case: caps.ignore_case,
                precompose_unicode: caps.precompose_unicode,
            })
        })
    }

    /// Every nonignored untracked leaf of the worktree, relative to `index`.
    ///
    /// Directories outside a sparse checkout are read like any other, so a
    /// file created there is listed unless the index tracks its path.
    /// Untracked directories are expanded to their leaves; ignored entries
    /// and the contents of untracked nested repositories are not listed
    /// (the repositories themselves are, in
    /// [`UntrackedScan::nested_repositories`]). Symbolic links are listed,
    /// never followed. Only directory entries and ignore files are read:
    /// no file content, filter, or status comparison runs.
    ///
    /// ## Errors
    ///
    /// [`SniffError::Git`] tagged `"untracked walk"` for a bare repository,
    /// unreadable ignore rules, or a directory that cannot be listed.
    pub fn untracked_leaves(&self, index: &PinnedIndex) -> Result<UntrackedScan> {
        use gix::dir::entry::{Kind, Status};
        self.with_gix(|repo| {
            let options = repo
                .dirwalk_options()
                .map_err(|error| SniffError::git("untracked walk", error))?
                .emit_untracked(gix::dir::walk::EmissionMode::Matching)
                .emit_ignored(None)
                .emit_tracked(false)
                .emit_pruned(false)
                .emit_empty_directories(false)
                .recurse_repositories(false);
            // gix-dir prunes a directory whose index entries are all
            // skip-worktree, or one sparse directory entry, without reading
            // it, so untracked files created there would be missed. The walk
            // runs without those entries; `index.entries` below still marks
            // their leaves as tracked.
            let walk_index = if index.entries.values().any(|leaf| leaf.skip_worktree) {
                let mut file: gix::index::File = (**index.state).clone();
                file.remove_entries(|_, _, entry| {
                    entry.flags.contains(gix::index::entry::Flags::SKIP_WORKTREE) || entry.mode.is_sparse()
                });
                gix::worktree::IndexPersistedOrInMemory::InMemory(file)
            } else {
                gix::worktree::IndexPersistedOrInMemory::Persisted(index.state.clone())
            };
            let walk = repo
                .dirwalk_iter(
                    walk_index,
                    None::<gix::bstr::BString>,
                    Default::default(),
                    options,
                )
                .map_err(|error| SniffError::git("untracked walk", error))?;
            let mut scan = UntrackedScan::default();
            for item in walk {
                let item = item.map_err(|error| SniffError::git("untracked walk", error))?;
                let entry = item.entry;
                if entry.status != Status::Untracked {
                    continue;
                }
                let path = entry.rela_path.to_vec();
                // The walk classifies against the index it was given; a path
                // the pinned view lists is tracked whatever the walk says.
                if index.entries.contains_key(&path) {
                    continue;
                }
                match entry.disk_kind {
                    Some(Kind::File) => scan.leaves.push((path, UntrackedKind::File)),
                    Some(Kind::Symlink) => scan.leaves.push((path, UntrackedKind::Symlink)),
                    Some(Kind::Repository) => scan.nested_repositories.push(path),
                    // Sockets, FIFOs and devices cannot be tracked; an
                    // emitted directory is empty.
                    Some(Kind::Untrackable | Kind::Directory) | None => {}
                }
            }
            scan.leaves.sort();
            scan.nested_repositories.sort();
            Ok(scan)
        })
    }

    /// The commit checked out in the gitlink (submodule) directory at the
    /// Git path `path`, read from that checkout's own `HEAD` only (a
    /// detached `HEAD` included). Its tracked content and dirty state are
    /// never inspected.
    ///
    /// ## Returns
    ///
    /// `Ok(None)` when the directory holds no `.git` entry (an
    /// uninitialized submodule).
    ///
    /// ## Errors
    ///
    /// [`SniffError::Git`] tagged `"gitlink head"` when the repository is
    /// bare, `path` cannot be spelled on this host, the checkout cannot be
    /// opened, or its `HEAD` is unborn or unreadable.
    pub fn gitlink_checkout(&self, path: &[u8]) -> Result<Option<String>> {
        let fail = |reason: &str| {
            SniffError::git(
                "gitlink head",
                std::io::Error::new(std::io::ErrorKind::InvalidData, reason.to_owned()),
            )
        };
        if self.is_bare() {
            return Err(fail("a bare repository has no checkout"));
        }
        let Some(relative) = host_relative_path(path) else {
            return Err(fail("the gitlink path cannot be spelled on this host"));
        };
        let checkout = self.repo_root().join(relative);
        match std::fs::symlink_metadata(checkout.join(".git")) {
            Ok(_) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(SniffError::git("gitlink head", error)),
        }
        let nested = super::open::trusted_open(&checkout)
            .map_err(|error| SniffError::git("gitlink head", error))?;
        let head = nested
            .head_id()
            .map_err(|error| SniffError::git("gitlink head", error))?;
        Ok(Some(head.to_string()))
    }
}

/// `path` (raw Git bytes, `/`-separated) as a relative host path, or `None`
/// when this host cannot spell it.
fn host_relative_path(path: &[u8]) -> Option<PathBuf> {
    let mut out = PathBuf::new();
    for component in path.split(|byte| *byte == b'/') {
        if component.is_empty() || component == b"." || component == b".." {
            return None;
        }
        #[cfg(unix)]
        {
            use std::os::unix::ffi::OsStrExt as _;
            out.push(std::ffi::OsStr::from_bytes(component));
        }
        #[cfg(not(unix))]
        {
            let text = std::str::from_utf8(component).ok()?;
            if text.contains(['\\', ':']) {
                return None;
            }
            out.push(text);
        }
    }
    Some(out)
}
