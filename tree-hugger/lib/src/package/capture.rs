//! Both sides of each changed source file: the bytes on disk today and the
//! bytes the pinned base commit stored, for the paths the scanner's policy
//! makes eligible. See [`capture_changed_sources`].

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use super::checkout::{ChangeRequestError, ChangedCheckout, CommittedEntry, CommittedTreeSnapshot, GitPath, owned_target};
use crate::analysis::counters::{count_base_source_read, count_current_comparison_capture};
use crate::file_identity;
use crate::scanner::{HistoricalIgnores, SourceSelection, lexical_key};

/// One eligible changed path and what each side holds there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangedSource {
    /// The repository-relative path, exactly as Git spells it.
    pub git_path: GitPath,
    /// The on-disk side.
    pub current: CurrentSide,
    /// The pinned base commit's side.
    pub base: BaseSide,
}

/// The on-disk side of a changed path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CurrentSide {
    /// Nothing is on disk at the path (or a directory replaced the file).
    Absent,
    /// A readable regular file the checkout owns.
    Present {
        /// The file's [`file_identity`]; an explicit alias keeps its own
        /// identity while its bytes come from the file it links to.
        identity: PathBuf,
        /// The raw bytes on disk, with no conversion.
        bytes: Vec<u8>,
    },
    /// The path should have supplied source and could not: unreadable, an
    /// explicit alias resolving outside the checkout, or a symbolic link or
    /// other non-regular entry replacing an eligible base file.
    Error {
        /// The path as spelled under the checkout root.
        path: PathBuf,
        /// Why.
        message: String,
    },
}

/// The base commit's side of a changed path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BaseSide {
    /// The base has no file at the path (or the base is the empty tree).
    Absent,
    /// A regular blob, exactly as stored.
    Blob {
        /// The lexical path under the checkout root; no link on disk today
        /// changes what a committed path means.
        path: PathBuf,
        /// The stored bytes.
        bytes: Vec<u8>,
    },
    /// The base holds an eligible entry that cannot supply source: a
    /// committed symbolic link, or a name this host cannot spell.
    Error {
        /// Why; names the path by [`GitPath::escaped`].
        message: String,
    },
}

/// Captures both sides of every eligible changed path of `checkout`, in Git
/// byte order.
///
/// A path present on disk is eligible exactly when `selection` lists it
/// today ([`SourceSelection::collect_identities`]); an excluded present path
/// is dropped, never treated as a deletion. A path absent on disk is judged
/// by [`SourceSelection::admits_deleted`] against the base tree. Paths in a
/// nested checkout, gitlinks, and entries both sides lack are dropped. Only
/// the candidates' blobs are read from the base (no inventory), and each
/// on-disk file is read once per identity. Malformed UTF-8 is not decided
/// here.
///
/// ## Errors
///
/// [`ChangeRequestError::BaseNotPinned`] for a file-only observation, a
/// selection error, and any base object read failure (fatal: a report
/// without it would misstate the base side). Disk-side failures are
/// [`CurrentSide::Error`] entries instead.
pub fn capture_changed_sources(
    checkout: &ChangedCheckout,
    selection: &SourceSelection,
) -> Result<Vec<ChangedSource>, ChangeRequestError> {
    let tree = BaseTree::open(checkout)?;
    capture_with_tree(checkout, selection, tree.as_ref())
}

/// The pinned base commit's tree, opened once and shared by the changed
/// capture and a later base-package inventory.
#[derive(Debug, Clone)]
pub struct BaseTree {
    snapshot: std::sync::Arc<CommittedTreeSnapshot>,
    /// The checkout root's file identity.
    root: PathBuf,
    common_dir: PathBuf,
}

impl BaseTree {
    /// The tree of `checkout`'s pinned base, or `None` for an unborn base.
    ///
    /// ## Errors
    ///
    /// [`ChangeRequestError::BaseNotPinned`] for a file-only observation, and
    /// a failure to open the commit.
    pub fn open(checkout: &ChangedCheckout) -> Result<Option<Self>, ChangeRequestError> {
        let base = checkout.base().ok_or(ChangeRequestError::BaseNotPinned)?;
        let Some(id) = &base.commit_id else { return Ok(None) };
        let snapshot = checkout
            .repo()
            .committed_tree_at(id)
            .map_err(|error| ChangeRequestError::observation(error, checkout.lexical_root()))?;
        Ok(Some(Self {
            snapshot: std::sync::Arc::new(snapshot),
            root: checkout.root().to_path_buf(),
            common_dir: checkout.repo().common_dir().to_path_buf(),
        }))
    }

    pub fn snapshot(&self) -> &CommittedTreeSnapshot {
        &self.snapshot
    }

    /// The checkout root's file identity; base paths join onto it.
    pub fn root(&self) -> &Path {
        &self.root
    }

    pub(crate) fn common_dir(&self) -> &Path {
        &self.common_dir
    }
}

/// [`capture_changed_sources`] over an already opened base tree.
pub(crate) fn capture_with_tree(
    checkout: &ChangedCheckout,
    selection: &SourceSelection,
    tree: Option<&BaseTree>,
) -> Result<Vec<ChangedSource>, ChangeRequestError> {
    checkout.base().ok_or(ChangeRequestError::BaseNotPinned)?;
    let snapshot = tree.map(|tree| tree.snapshot());
    let selected: HashSet<PathBuf> = selection.collect_identities()?.into_iter().collect();
    let explicit = selection.explicit_keys();
    let mut capture = Capture {
        checkout,
        selection,
        snapshot,
        ignores: None,
        reads: HashMap::new(),
    };
    let mut sources = Vec::new();
    for git_path in checkout.changed_paths() {
        if let Some(source) = capture.one(git_path, &selected, &explicit)? {
            sources.push(source);
        }
    }
    Ok(sources)
}

struct Capture<'a> {
    checkout: &'a ChangedCheckout,
    selection: &'a SourceSelection,
    snapshot: Option<&'a CommittedTreeSnapshot>,
    /// Captured on the first deleted or replaced path.
    ignores: Option<HistoricalIgnores>,
    /// Disk reads by identity, so aliases of one file read it once.
    reads: HashMap<PathBuf, Result<Vec<u8>, String>>,
}

impl Capture<'_> {
    fn one(
        &mut self,
        git_path: &GitPath,
        selected: &HashSet<PathBuf>,
        explicit: &HashSet<PathBuf>,
    ) -> Result<Option<ChangedSource>, ChangeRequestError> {
        let native = match git_path.to_native_path() {
            Ok(native) => native,
            // No file of exactly this name can exist on this host, so only
            // the base side can hold it, and it cannot be read faithfully.
            Err(error) => {
                if !self.admits_historically(git_path)? {
                    return Ok(None);
                }
                return Ok(Some(ChangedSource {
                    git_path: git_path.clone(),
                    current: CurrentSide::Absent,
                    base: BaseSide::Error {
                        message: error.to_string(),
                    },
                }));
            }
        };
        let lexical = self.checkout.lexical_root().join(&native);
        match nested_checkout(self.checkout.lexical_root(), &native) {
            Ok(true) => return Ok(None),
            Ok(false) => {}
            Err(message) => return self.with_base(git_path, &native, current_error(&lexical, message)),
        }
        let metadata = match std::fs::symlink_metadata(&lexical) {
            Ok(metadata) => Some(metadata),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
            Err(error) => return self.with_base(git_path, &native, current_error(&lexical, error.to_string())),
        };
        let Some(metadata) = metadata else {
            return self.historical_only(git_path, &native, CurrentSide::Absent);
        };
        let file_type = metadata.file_type();
        if file_type.is_dir() {
            // A directory with its own `.git` is a gitlink or an independent
            // repository: out of scope. Otherwise it replaced the file.
            return match std::fs::symlink_metadata(lexical.join(".git")) {
                Ok(_) => Ok(None),
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                    self.historical_only(git_path, &native, CurrentSide::Absent)
                }
                Err(error) => self.with_base(git_path, &native, current_error(&lexical, error.to_string())),
            };
        }
        if file_type.is_symlink() {
            // The walk never yields a link; only an explicit target selects one.
            if !explicit.contains(&lexical_key(&lexical)) {
                let current = current_error(&lexical, "is a symbolic link, which is not scanned".to_string());
                return self.historical_only(git_path, &native, current);
            }
            let current = match owned_target(&lexical, self.checkout.root()) {
                Ok(Some(target)) => self.read_current(&lexical, &target),
                Ok(None) => current_error(&lexical, "is a link that resolves outside the checkout".to_string()),
                Err(error) => current_error(&lexical, error.to_string()),
            };
            return self.with_base(git_path, &native, current);
        }
        if !file_type.is_file() {
            let current = current_error(&lexical, "is not a regular file".to_string());
            return self.historical_only(git_path, &native, current);
        }
        if !selected.contains(&file_identity(&lexical)) {
            return Ok(None);
        }
        let current = match owned_target(&lexical, self.checkout.root()) {
            Ok(Some(target)) => self.read_current(&lexical, &target),
            Ok(None) => return Ok(None),
            Err(error) => current_error(&lexical, error.to_string()),
        };
        self.with_base(git_path, &native, current)
    }

    /// A path today's scan cannot list: it is kept only when the base holds
    /// an eligible regular file there, with `current` as its disk side. A
    /// committed link the walk would have skipped is dropped like one on
    /// disk.
    fn historical_only(
        &mut self,
        git_path: &GitPath,
        native: &Path,
        current: CurrentSide,
    ) -> Result<Option<ChangedSource>, ChangeRequestError> {
        if self.snapshot.is_none() || !self.admits_historically(git_path)? {
            return Ok(None);
        }
        let Some(base) = self.read_base(git_path, native)? else {
            return Ok(None);
        };
        if !matches!(base, BaseSide::Blob { .. }) {
            return Ok(None);
        }
        Ok(Some(ChangedSource {
            git_path: git_path.clone(),
            current,
            base,
        }))
    }

    /// An admitted disk side paired with whatever the base holds. `None`
    /// when the base holds a gitlink there.
    fn with_base(
        &mut self,
        git_path: &GitPath,
        native: &Path,
        current: CurrentSide,
    ) -> Result<Option<ChangedSource>, ChangeRequestError> {
        let Some(base) = self.read_base(git_path, native)? else {
            return Ok(None);
        };
        if current == CurrentSide::Absent && base == BaseSide::Absent {
            return Ok(None);
        }
        Ok(Some(ChangedSource {
            git_path: git_path.clone(),
            current,
            base,
        }))
    }

    fn admits_historically(&mut self, git_path: &GitPath) -> Result<bool, ChangeRequestError> {
        let Some(snapshot) = self.snapshot else {
            return Ok(false);
        };
        if self.ignores.is_none() {
            self.ignores = Some(HistoricalIgnores::capture(
                self.checkout.root(),
                self.checkout.repo().common_dir(),
                &file_identity(&self.selection.root),
            )?);
        }
        let ignores = self.ignores.as_mut().expect("captured above");
        self.selection.admits_deleted(git_path, snapshot, ignores)
    }

    /// The base side, or `None` for a gitlink (out of scope).
    fn read_base(&self, git_path: &GitPath, native: &Path) -> Result<Option<BaseSide>, ChangeRequestError> {
        let Some(snapshot) = self.snapshot else {
            return Ok(Some(BaseSide::Absent));
        };
        count_base_source_read();
        let entry = snapshot.read_git_path(git_path).map_err(|source| ChangeRequestError::BaseRead {
            path: git_path.escaped(),
            source,
        })?;
        Ok(match entry {
            CommittedEntry::Blob { bytes, .. } => Some(BaseSide::Blob {
                path: self.checkout.root().join(native),
                bytes,
            }),
            CommittedEntry::Symlink { .. } => Some(BaseSide::Error {
                message: format!("'{}' is a symbolic link in the base commit", git_path.escaped()),
            }),
            CommittedEntry::Submodule { .. } => None,
            _ => Some(BaseSide::Absent),
        })
    }

    fn read_current(&mut self, lexical: &Path, target: &Path) -> CurrentSide {
        let identity = file_identity(lexical);
        let read = self
            .reads
            .entry(target.to_path_buf())
            .or_insert_with(|| read_regular(target));
        match read {
            Ok(bytes) => CurrentSide::Present {
                identity,
                bytes: bytes.clone(),
            },
            Err(message) => current_error(lexical, message.clone()),
        }
    }
}

fn read_regular(target: &Path) -> Result<Vec<u8>, String> {
    let metadata = std::fs::metadata(target).map_err(|error| error.to_string())?;
    if !metadata.is_file() {
        return Err("is not a regular file".to_string());
    }
    count_current_comparison_capture();
    std::fs::read(target).map_err(|error| error.to_string())
}

fn current_error(path: &Path, message: String) -> CurrentSide {
    CurrentSide::Error {
        path: path.to_path_buf(),
        message,
    }
}

/// Whether a directory strictly between the checkout root and `native`'s
/// final component holds a `.git` entry on disk.
fn nested_checkout(root: &Path, native: &Path) -> Result<bool, String> {
    let mut directory = root.to_path_buf();
    let names: Vec<_> = native.iter().collect();
    for name in &names[..names.len().saturating_sub(1)] {
        directory.push(name);
        match std::fs::symlink_metadata(directory.join(".git")) {
            Ok(_) => return Ok(true),
            // Nothing further down exists on disk to be nested.
            Err(error) if error.kind() == std::io::ErrorKind::NotADirectory => return Ok(false),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                if !directory.is_dir() {
                    return Ok(false);
                }
            }
            Err(error) => return Err(error.to_string()),
        }
    }
    Ok(false)
}
