//! Both sides of each changed source file: the bytes on disk today and the
//! bytes the pinned base commit stored, for the paths the scanner's policy
//! makes eligible. See [`capture_changed_sources`]; a repository report
//! captures every changed path instead, with read admission, through
//! [`capture_repository`].

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use super::checkout::{
    ChangeRequestError, ChangedCheckout, CommittedEntry, CommittedPathKind, CommittedTreeSnapshot, GitPath, owned_target,
};
use super::references::PackageScope;
use super::tree_package::MANIFESTS;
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

    /// Whether directory `dir` held a `Cargo.toml` file in this tree. A
    /// directory outside the checkout root is not in the tree and holds
    /// none: the base tree, never today's disk, describes a historical
    /// file's package layout. Read from tree entries alone; the manifest's
    /// blob is never opened.
    ///
    /// ## Errors
    ///
    /// [`ChangeRequestError::BaseRead`] when a tree on the way cannot be
    /// read: never reported as "no manifest", which would reclassify the
    /// file.
    pub fn holds_cargo_manifest(&self, dir: &Path) -> Result<bool, ChangeRequestError> {
        Ok(matches!(self.kind_in(dir, "Cargo.toml")?, Some(CommittedPathKind::File { .. })))
    }

    /// Whether directory `dir` started another package or checkout in this
    /// tree: it held an entry of any type named like a package manifest
    /// (workspace roots included, so a manifest's contents never matter) or
    /// `.git`. A directory outside the checkout root is no boundary. Read
    /// from tree entries alone, like [`Self::holds_cargo_manifest`].
    ///
    /// ## Errors
    ///
    /// [`ChangeRequestError::BaseRead`] when a tree on the way cannot be
    /// read: never reported as "no boundary", which would widen the scope.
    pub fn is_boundary(&self, dir: &Path) -> Result<bool, ChangeRequestError> {
        for name in std::iter::once(".git").chain(MANIFESTS.iter().copied()) {
            if self.kind_in(dir, name)?.is_some() {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// The tree entry `name` in directory `dir`, `None` when absent or when
    /// `dir` is outside the checkout root.
    fn kind_in(&self, dir: &Path, name: &str) -> Result<Option<CommittedPathKind>, ChangeRequestError> {
        let Ok(relative) = dir.strip_prefix(&self.root) else { return Ok(None) };
        let mut bytes = Vec::new();
        for part in relative.iter() {
            bytes.extend_from_slice(part.as_encoded_bytes());
            bytes.push(b'/');
        }
        bytes.extend_from_slice(name.as_bytes());
        let read_error = |source| ChangeRequestError::BaseRead { path: String::from_utf8_lossy(&bytes).into_owned(), source: Box::new(source) };
        let git_path = GitPath::new(bytes.clone()).map_err(read_error)?;
        self.snapshot.entry_kind(&git_path).map_err(|source| ChangeRequestError::BaseRead { path: git_path.escaped(), source: Box::new(source) })
    }
}

/// A base blob at `path` as a source, its test classification read from
/// `tree` (no tree: no manifest anywhere). The outer error is a base-tree
/// read failure met while classifying, which fails the request; the inner
/// one is the file's own failure.
pub(crate) fn historical_source(
    tree: Option<&BaseTree>,
    path: PathBuf,
    bytes: Vec<u8>,
    language: Option<crate::ProgrammingLanguage>,
) -> Result<Result<crate::SourceFile, crate::TreeHuggerError>, ChangeRequestError> {
    let mut probe_error = None;
    let source = crate::SourceFile::from_historical_bytes(path, bytes, language, |dir| {
        let Some(tree) = tree else { return false };
        // The first failure fails the request below; the answer given for it
        // is never used.
        tree.holds_cargo_manifest(dir).unwrap_or_else(|error| {
            probe_error.get_or_insert(error);
            false
        })
    });
    match probe_error {
        Some(error) => Err(error),
        None => Ok(source),
    }
}

/// [`capture_changed_sources`] over an already opened base tree.
pub(crate) fn capture_with_tree(
    checkout: &ChangedCheckout,
    selection: &SourceSelection,
    tree: Option<&BaseTree>,
) -> Result<Vec<ChangedSource>, ChangeRequestError> {
    let mut capture = Capture::new(checkout, selection, None, None, tree)?;
    let mut sources = Vec::new();
    for git_path in checkout.changed_paths() {
        if let Some(source) = capture.one(git_path)? {
            sources.push(source);
        }
    }
    Ok(sources)
}

/// The changed sources a comparison pairs moves among: every path
/// `selection` would capture without its file filters (or with them, for a
/// file only they select), each with whether the file filters select it.
///
/// Moves are paired among all of them so a file filter naming one side of
/// a move cannot turn it into an addition or a removal; the filter is then
/// applied to each paired result.
///
/// With a `scope`, each side outside it is [`CurrentSide::Absent`] or
/// [`BaseSide::Absent`] before anything of it is read: a current path by
/// today's package and checkout boundaries, a base path by the base tree's
/// ([`BaseTree::is_boundary`]). A path with neither side left is dropped.
///
/// ## Errors
///
/// As [`capture_changed_sources`]; a base tree that cannot be read while
/// deciding the scope is [`ChangeRequestError::BaseRead`], never "no
/// boundary".
pub(crate) fn capture_for_comparison(
    checkout: &ChangedCheckout,
    selection: &SourceSelection,
    scope: Option<&PackageScope>,
    tree: Option<&BaseTree>,
) -> Result<Vec<(ChangedSource, bool)>, ChangeRequestError> {
    let filtered = selection.narrows_files().then_some(selection);
    let eligible = match filtered {
        Some(selection) => selection.without_file_filters(),
        None => selection.clone(),
    };
    let mut capture = Capture::new(checkout, &eligible, filtered, scope, tree)?;
    let mut sources = Vec::new();
    for git_path in checkout.changed_paths() {
        if let Some(source) = capture.one(git_path)? {
            let selected = capture.filters_select(&source)?;
            sources.push((source, selected));
        }
    }
    Ok(sources)
}

struct Capture<'a> {
    checkout: &'a ChangedCheckout,
    /// The package scope both sides are restricted to, when given.
    scope: Option<&'a PackageScope>,
    tree: Option<&'a BaseTree>,
    selection: &'a SourceSelection,
    /// The file-filtered selection when `selection` is its unfiltered form:
    /// a path either admits is captured.
    filtered: Option<&'a SourceSelection>,
    snapshot: Option<&'a CommittedTreeSnapshot>,
    /// Identities of the files present today that a selection lists.
    selected: HashSet<PathBuf>,
    /// Those `filtered` lists, when it is given.
    filtered_selected: HashSet<PathBuf>,
    /// [`lexical_key`]s of explicitly named files.
    explicit: HashSet<PathBuf>,
    /// Captured on the first deleted or replaced path.
    ignores: Option<HistoricalIgnores>,
    /// Disk reads by identity, so aliases of one file read it once.
    reads: HashMap<PathBuf, Result<Vec<u8>, String>>,
}

impl<'a> Capture<'a> {
    fn new(
        checkout: &'a ChangedCheckout,
        selection: &'a SourceSelection,
        filtered: Option<&'a SourceSelection>,
        scope: Option<&'a PackageScope>,
        tree: Option<&'a BaseTree>,
    ) -> Result<Self, ChangeRequestError> {
        checkout.base().ok_or(ChangeRequestError::BaseNotPinned)?;
        let mut selected: HashSet<PathBuf> = selection.collect_identities()?.into_iter().collect();
        let mut explicit = selection.explicit_keys();
        let mut filtered_selected = HashSet::new();
        if let Some(filtered) = filtered {
            filtered_selected = filtered.collect_identities()?.into_iter().collect();
            selected.extend(filtered_selected.iter().cloned());
            explicit.extend(filtered.explicit_keys());
        }
        Ok(Self {
            checkout,
            scope,
            tree,
            selection,
            filtered,
            snapshot: tree.map(|tree| tree.snapshot()),
            selected,
            filtered_selected,
            explicit,
            ignores: None,
            reads: HashMap::new(),
        })
    }

    /// Whether the file filters select a captured `source`: its file today
    /// is listed, or, with nothing readable there, its base path would
    /// have been.
    fn filters_select(&mut self, source: &ChangedSource) -> Result<bool, ChangeRequestError> {
        let Some(filtered) = self.filtered else { return Ok(true) };
        if let Ok(native) = source.git_path.to_native_path() {
            let lexical = self.checkout.lexical_root().join(native);
            if self.filtered_selected.contains(&file_identity(&lexical)) {
                return Ok(true);
            }
        }
        if matches!(source.current, CurrentSide::Present { .. }) {
            return Ok(false);
        }
        self.admits_by(filtered, &source.git_path)
    }

    fn one(&mut self, git_path: &GitPath) -> Result<Option<ChangedSource>, ChangeRequestError> {
        let native = match git_path.to_native_path() {
            Ok(native) => native,
            // No file of exactly this name can exist on this host, so only
            // the base side can hold it, and it cannot be read faithfully.
            Err(error) => {
                if !self.admits_historically(git_path)? || !self.base_in_scope(&self.checkout.root().join(git_path.escaped()))? {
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
            Err(message) => {
                let current = self.scoped(&lexical, current_error(&lexical, message));
                return self.with_base(git_path, &native, current);
            }
        }
        let metadata = match std::fs::symlink_metadata(&lexical) {
            Ok(metadata) => Some(metadata),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
            Err(error) => {
                let current = self.scoped(&lexical, current_error(&lexical, error.to_string()));
                return self.with_base(git_path, &native, current);
            }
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
                Err(error) => {
                    let current = self.scoped(&lexical, current_error(&lexical, error.to_string()));
                    self.with_base(git_path, &native, current)
                }
            };
        }
        if file_type.is_symlink() {
            // The walk never yields a link; only an explicit target selects one.
            if !self.explicit.contains(&lexical_key(&lexical)) {
                let current = current_error(&lexical, "is a symbolic link, which is not scanned".to_string());
                return self.historical_only(git_path, &native, current);
            }
            let current = match owned_target(&lexical, self.checkout.root()) {
                Ok(Some(target)) => self.read_current(&lexical, &target),
                Ok(None) => self.scoped(&lexical, current_error(&lexical, "is a link that resolves outside the checkout".to_string())),
                Err(error) => self.scoped(&lexical, current_error(&lexical, error.to_string())),
            };
            return self.with_base(git_path, &native, current);
        }
        if !file_type.is_file() {
            let current = current_error(&lexical, "is not a regular file".to_string());
            return self.historical_only(git_path, &native, current);
        }
        if !self.selected.contains(&file_identity(&lexical)) {
            return Ok(None);
        }
        let current = match owned_target(&lexical, self.checkout.root()) {
            Ok(Some(target)) => self.read_current(&lexical, &target),
            Ok(None) => return Ok(None),
            Err(error) => self.scoped(&lexical, current_error(&lexical, error.to_string())),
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
        let Some(snapshot) = self.snapshot else { return Ok(None) };
        if !self.admits_historically(git_path)? {
            return Ok(None);
        }
        let lexical = self.checkout.lexical_root().join(native);
        let current = match current {
            CurrentSide::Absent => CurrentSide::Absent,
            current => self.scoped(&lexical, current),
        };
        let base = if self.base_in_scope(&self.checkout.root().join(native))? {
            match self.read_base(git_path, native)? {
                Some(base @ BaseSide::Blob { .. }) => base,
                _ => return Ok(None),
            }
        } else {
            // The path is kept for its disk side alone, and only where the
            // base held a regular file; its blob is never read.
            let kind = snapshot
                .entry_kind(git_path)
                .map_err(|source| ChangeRequestError::BaseRead { path: git_path.escaped(), source: Box::new(source) })?;
            if !matches!(kind, Some(CommittedPathKind::File { .. })) {
                return Ok(None);
            }
            BaseSide::Absent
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

    /// An admitted disk side paired with whatever the base holds. `None`
    /// when the base holds a gitlink there.
    fn with_base(
        &mut self,
        git_path: &GitPath,
        native: &Path,
        current: CurrentSide,
    ) -> Result<Option<ChangedSource>, ChangeRequestError> {
        let base = if self.base_in_scope(&self.checkout.root().join(native))? {
            match self.read_base(git_path, native)? {
                Some(base) => base,
                None => return Ok(None),
            }
        } else {
            let kind = match self.snapshot {
                Some(snapshot) => snapshot
                    .entry_kind(git_path)
                    .map_err(|source| ChangeRequestError::BaseRead { path: git_path.escaped(), source: Box::new(source) })?,
                None => None,
            };
            // A gitlink drops the path whichever scope it is in.
            if matches!(kind, Some(CommittedPathKind::Submodule)) {
                return Ok(None);
            }
            BaseSide::Absent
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
        if self.admits_by(self.selection, git_path)? {
            return Ok(true);
        }
        match self.filtered {
            Some(filtered) => self.admits_by(filtered, git_path),
            None => Ok(false),
        }
    }

    fn admits_by(&mut self, selection: &SourceSelection, git_path: &GitPath) -> Result<bool, ChangeRequestError> {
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
        selection.admits_deleted(git_path, snapshot, ignores)
    }

    /// The base side, or `None` for a gitlink (out of scope).
    fn read_base(&self, git_path: &GitPath, native: &Path) -> Result<Option<BaseSide>, ChangeRequestError> {
        let Some(snapshot) = self.snapshot else {
            return Ok(Some(BaseSide::Absent));
        };
        count_base_source_read();
        let entry = snapshot.read_git_path(git_path).map_err(|source| ChangeRequestError::BaseRead {
            path: git_path.escaped(),
            source: Box::new(source),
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

    /// `current`, or [`CurrentSide::Absent`] when the scope excludes the
    /// path today.
    fn scoped(&self, lexical: &Path, current: CurrentSide) -> CurrentSide {
        match self.scope {
            Some(scope) if !scope.contains(&file_identity(lexical)) => CurrentSide::Absent,
            _ => current,
        }
    }

    /// Whether the base path `path` (under the checkout root) lay in the
    /// scope in the base tree.
    fn base_in_scope(&self, path: &Path) -> Result<bool, ChangeRequestError> {
        match (self.scope, self.tree) {
            (None, _) => Ok(true),
            (Some(scope), Some(tree)) => base_admits(scope, tree, path),
            (Some(scope), None) => Ok(scope.contains(path)),
        }
    }

    /// The disk side of an admitted file; never read when the scope
    /// excludes it.
    fn read_current(&mut self, lexical: &Path, target: &Path) -> CurrentSide {
        let identity = file_identity(lexical);
        if self.scope.is_some_and(|scope| !scope.contains(&identity)) {
            return CurrentSide::Absent;
        }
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

/// Whether `path` (a base path under the checkout root) lay in `scope` in
/// the base tree: under its root, with no directory between that is a
/// [`BaseTree::is_boundary`].
fn base_admits(scope: &PackageScope, tree: &BaseTree, path: &Path) -> Result<bool, ChangeRequestError> {
    if !path.starts_with(&scope.root) {
        return Ok(false);
    }
    let mut dir = path.parent();
    while let Some(current) = dir {
        if current == scope.root || !current.starts_with(&scope.root) {
            return Ok(true);
        }
        if tree.is_boundary(current)? {
            return Ok(false);
        }
        dir = current.parent();
    }
    Ok(true)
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

/// What a caller allows and learns of the local reads a repository capture
/// makes. [`Self::admit`] is asked before a path or listing is probed at
/// all; a refused path is never touched and is reported as
/// [`CapturedCurrent::Denied`]. [`Self::observe`] hears each outcome.
pub trait LocalReadObserver: Sync {
    /// Whether `path` (absolute, under the checkout root) may be probed.
    fn admit(&self, path: &Path, probe: LocalProbe) -> bool {
        let _ = (path, probe);
        true
    }

    fn observe(&self, path: &Path, outcome: LocalReadOutcome<'_>) {
        let _ = (path, outcome);
    }
}

/// The observer that admits everything and records nothing.
#[derive(Debug, Clone, Copy, Default)]
pub struct AdmitAll;

impl LocalReadObserver for AdmitAll {}

/// What a capture is about to do with a path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum LocalProbe {
    /// Inspect and, when it is a regular file, read it.
    Path,
    /// List a directory's entries.
    Listing,
}

/// What one admitted probe found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum LocalReadOutcome<'a> {
    /// A regular file was read.
    Read { bytes: usize },
    /// Nothing is at the path.
    Missing,
    /// A directory was listed.
    Listed { entries: usize },
    /// The path could not be inspected or read.
    Failed { message: &'a str },
}

/// The on-disk side of one changed path in a repository capture.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CapturedCurrent {
    /// Nothing is on disk at the path, or a directory replaced the file.
    Absent,
    /// A regular file the checkout owns.
    Present {
        /// The file's [`file_identity`].
        identity: PathBuf,
        /// The raw bytes on disk.
        bytes: Vec<u8>,
    },
    /// The observer refused the path; nothing of it was probed.
    Denied,
    /// The path holds something that cannot supply bytes: a symbolic link
    /// (never followed here), a link out of the checkout, or a non-regular
    /// entry.
    NotRegular { message: String },
    /// The path could not be inspected or read, or this host cannot spell
    /// it.
    Unreadable { message: String },
}

/// The pinned base's side of one changed path in a repository capture.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CapturedBase {
    Absent,
    /// A regular blob, exactly as stored.
    Blob { bytes: Vec<u8> },
    /// A committed symbolic link, or an object that could not be read.
    Unreadable { message: String },
}

/// Both sides of one changed path, before any source selection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepositoryCapture {
    pub git_path: GitPath,
    pub current: CapturedCurrent,
    pub base: CapturedBase,
}

/// Captures both sides of every path `checkout` reports, in Git byte order,
/// with no source selection: a document, a fixture or a file in a language
/// without a grammar is captured like a source.
///
/// Dropped are only paths that are not files on either side: a gitlink in
/// the base, a nested checkout or independent repository on disk, and a
/// path neither side holds. Failures never fail the capture; each is the
/// side's [`CapturedCurrent::Unreadable`] or [`CapturedBase::Unreadable`].
/// Every on-disk file is read once per resolved identity.
///
/// ## Errors
///
/// [`ChangeRequestError::BaseNotPinned`] for a file-only observation.
pub fn capture_repository(
    checkout: &ChangedCheckout,
    tree: Option<&BaseTree>,
    observer: &dyn LocalReadObserver,
) -> Result<Vec<RepositoryCapture>, ChangeRequestError> {
    checkout.base().ok_or(ChangeRequestError::BaseNotPinned)?;
    let mut reads: HashMap<PathBuf, Result<Vec<u8>, String>> = HashMap::new();
    let mut captures = Vec::new();
    for git_path in checkout.changed_paths() {
        let base = match tree {
            None => CapturedBase::Absent,
            Some(tree) => {
                count_base_source_read();
                match tree.snapshot().read_git_path(git_path) {
                    Ok(CommittedEntry::Blob { bytes, .. }) => CapturedBase::Blob { bytes },
                    Ok(CommittedEntry::Symlink { .. }) => CapturedBase::Unreadable {
                        message: format!("'{}' is a symbolic link in the base commit", git_path.escaped()),
                    },
                    Ok(CommittedEntry::Submodule { .. }) => continue,
                    Ok(_) => CapturedBase::Absent,
                    Err(error) => CapturedBase::Unreadable { message: error.to_string() },
                }
            }
        };
        let current = match capture_current(checkout, git_path, observer, &mut reads) {
            Some(current) => current,
            None => continue,
        };
        if current == CapturedCurrent::Absent && base == CapturedBase::Absent {
            continue;
        }
        captures.push(RepositoryCapture { git_path: git_path.clone(), current, base });
    }
    Ok(captures)
}

/// The disk side of `git_path`, or `None` when it lies in another
/// repository.
fn capture_current(
    checkout: &ChangedCheckout,
    git_path: &GitPath,
    observer: &dyn LocalReadObserver,
    reads: &mut HashMap<PathBuf, Result<Vec<u8>, String>>,
) -> Option<CapturedCurrent> {
    let native = match git_path.to_native_path() {
        Ok(native) => native,
        Err(error) => return Some(CapturedCurrent::Unreadable { message: error.to_string() }),
    };
    let lexical = checkout.lexical_root().join(&native);
    if !observer.admit(&lexical, LocalProbe::Path) {
        return Some(CapturedCurrent::Denied);
    }
    let failed = |message: String| {
        observer.observe(&lexical, LocalReadOutcome::Failed { message: &message });
        Some(CapturedCurrent::Unreadable { message })
    };
    match nested_checkout(checkout.lexical_root(), &native) {
        Ok(true) => return None,
        Ok(false) => {}
        Err(message) => return failed(message),
    }
    let metadata = match std::fs::symlink_metadata(&lexical) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            observer.observe(&lexical, LocalReadOutcome::Missing);
            return Some(CapturedCurrent::Absent);
        }
        Err(error) => return failed(error.to_string()),
    };
    let file_type = metadata.file_type();
    if file_type.is_dir() {
        return match std::fs::symlink_metadata(lexical.join(".git")) {
            Ok(_) => None,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                observer.observe(&lexical, LocalReadOutcome::Missing);
                Some(CapturedCurrent::Absent)
            }
            Err(error) => failed(error.to_string()),
        };
    }
    let not_regular = |message: &str| {
        observer.observe(&lexical, LocalReadOutcome::Failed { message });
        Some(CapturedCurrent::NotRegular { message: message.to_string() })
    };
    if file_type.is_symlink() {
        return not_regular("is a symbolic link, which is not followed");
    }
    if !file_type.is_file() {
        return not_regular("is not a regular file");
    }
    let target = match owned_target(&lexical, checkout.root()) {
        Ok(Some(target)) => target,
        Ok(None) => return not_regular("resolves outside the checkout"),
        Err(error) => return failed(error.to_string()),
    };
    let read = reads.entry(target.clone()).or_insert_with(|| read_regular(&target));
    match read {
        Ok(bytes) => {
            observer.observe(&lexical, LocalReadOutcome::Read { bytes: bytes.len() });
            Some(CapturedCurrent::Present { identity: file_identity(&lexical), bytes: bytes.clone() })
        }
        Err(message) => {
            let message = message.clone();
            failed(message)
        }
    }
}
