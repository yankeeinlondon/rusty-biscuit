//! [`repository_facts`]: one pinned, captured view of every change in a
//! checkout, the first stage of a repository blast-radius report.
//!
//! Git is observed once (base, `HEAD`, index and working tree, with rename
//! edges), every changed path is captured on both sides once, and the
//! change ledger is built from that capture before any source filtering:
//! documents, fixtures, manifests and files of a language without a
//! grammar keep their rows. Declarations are compared only where a grammar
//! exists, through the same matcher `hug changed` uses. The code stage
//! ([`code`]) then captures the Cargo packages once and adds export
//! deltas, test witnesses and input reads. Later stages read the captured
//! bytes in [`RepositoryFacts`] instead of the disk. User contract:
//! `tree-hugger/docs/repository-facts.md`.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};

use sniff::filesystem::git::EolConversion;
use sniff::filesystem::repo::{
    CargoLockDependencies, CargoLockPackageId, Package, PackageEcosystem, RepoInfo, parse_cargo_lock_dependencies,
};

use crate::change::compare::{ComparedSides, CompareOptions, Unit, UnitOutcome, compare_units};
use crate::change::{CachePolicy, FileLevelChange, SymbolChange};
use crate::package::capture::{
    BaseSide, BaseTree, CapturedBase, CapturedCurrent, ChangedSource, CurrentSide, LocalReadObserver,
    RepositoryCapture, capture_repository,
};
use crate::package::checkout::{
    ChangeRequestError, ChangedBase, ChangedCheckout, CommittedEntry, CommittedPathKind, GitPath, ResolvedChangedBase,
    StatusPolicy,
};
use crate::package::manifest::load_cargo_manifest;
use crate::package::tree_package::MANIFESTS;
use crate::shared::ProgrammingLanguage;

use super::witnesses::{PackageEvidence, ReadEvidence, ReadSide, SeedEvidence};

mod code;
mod modules;

pub use modules::RustModuleStep;

/// One repository-facts request.
#[derive(Clone)]
pub struct RepositoryRequest<'a> {
    /// The admitted checkout root. Repository discovery starts here; a
    /// linked worktree uses its own root and index.
    pub root: &'a Path,
    pub base: ChangedBase,
    /// How far references are followed from a changed declaration or a
    /// reader of a changed path.
    pub depth: NonZeroUsize,
    /// Sniff's package catalog of the checkout, captured by the caller;
    /// current ownership and workspace membership come from it.
    pub catalog: &'a RepoInfo,
    /// Asked before any local path is probed, and told what each probe
    /// found.
    pub observer: &'a dyn LocalReadObserver,
    pub cache: CachePolicy<'a>,
    /// Which unchanged documents transclude a changed path. Called once,
    /// after the ledger is built, with every changed path on either side;
    /// each returned document is then watched by the reader scan as if it
    /// had changed, and a read of it is reported against the changed
    /// target (see [`ReadEvidence::through`]). `None` follows no
    /// transclusion.
    pub transclusions: Option<TransclusionLookup<'a>>,
}

/// Which documents transclude any of the given changed paths.
pub type TransclusionLookup<'a> = &'a dyn Fn(&[GitPath]) -> Vec<Transclusion>;

/// A document that includes a changed path through a static transclusion
/// chain, as a [`RepositoryRequest::transclusions`] lookup reports it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Transclusion {
    /// The document a test may read.
    pub document: GitPath,
    /// The changed path it includes.
    pub target: GitPath,
    /// The documents from `document` (first) to the one that includes
    /// `target` directly (last); `[document]` for a direct transclusion.
    pub chain: Vec<GitPath>,
}

impl std::fmt::Debug for RepositoryRequest<'_> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("RepositoryRequest")
            .field("root", &self.root)
            .field("base", &self.base)
            .field("depth", &self.depth)
            .field("transclusions", &self.transclusions.is_some())
            .finish_non_exhaustive()
    }
}

/// A package, by its directory and manifest.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PackageOwner {
    /// Repository-relative directory with `/` separators; empty for the
    /// repository root.
    pub dir: String,
    /// Repository-relative manifest path. `None` when the catalog's
    /// ecosystem names no single manifest file (Python, unknown).
    pub manifest: Option<String>,
    pub name: String,
    /// The package area: the directory above the package (`sniff` for
    /// `sniff/lib`); `None` for a top-level package.
    pub area: Option<String>,
}

/// How a file differs between the base and the working tree.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
pub enum LedgerChangeKind {
    Added,
    Deleted,
    Modified,
    /// A base path joined to a current path whose bytes (in Git form) are
    /// identical.
    MovedExact,
    /// A base path joined to a current path whose bytes differ or could not
    /// both be read.
    MovedEdited,
}

/// Why a changed file's declarations were or were not compared. Matches
/// the report's `analysis` values.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
pub enum FileAnalysisStatus {
    Compared,
    /// No language claims the path.
    NotSource,
    /// The language is recognized but this build omits its grammar.
    GrammarUnavailable,
    /// A side could not be read (refused, failed, a link, or unspellable).
    Unreadable,
    /// A side could not be decoded or parsed reliably.
    ParseFailed,
}

/// One side of a ledger row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LedgerSide {
    /// The repository-relative path exactly as Git spells it.
    pub path: GitPath,
    /// The package that owns the path on this side: the catalog for the
    /// current side, the base tree's manifests for the base side.
    pub owner: Option<PackageOwner>,
}

impl LedgerSide {
    /// The path as UTF-8 text with `/` separators, or `None` when its bytes
    /// are not UTF-8 and no text spells it losslessly.
    pub fn portable_path(&self) -> Option<&str> {
        std::str::from_utf8(self.path.as_bytes()).ok()
    }
}

/// One logical file change.
#[derive(Debug)]
pub struct LedgerRow {
    pub kind: LedgerChangeKind,
    /// `None` for an addition.
    pub base: Option<LedgerSide>,
    /// `None` for a deletion.
    pub current: Option<LedgerSide>,
    /// From the current path (the base path for a deletion).
    pub language: Option<ProgrammingLanguage>,
    pub analysis: FileAnalysisStatus,
    /// The changed declarations when [`FileAnalysisStatus::Compared`], in
    /// report order.
    pub declarations: Vec<SymbolChange>,
    /// Changed source outside every declaration, when compared.
    pub file_level: Option<FileLevelChange>,
}

impl LedgerRow {
    /// The current path, or the base path for a deletion.
    pub fn path(&self) -> &GitPath {
        match (&self.current, &self.base) {
            (Some(side), _) | (None, Some(side)) => &side.path,
            (None, None) => unreachable!("a row has a side"),
        }
    }
}

/// What made a changed path a build input of several packages.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
pub enum BuildInputKind {
    /// A `Cargo.lock`.
    CargoLock,
    /// A `Cargo.toml` with a `[workspace]` table on either side.
    WorkspaceManifest,
}

/// A changed workspace manifest or lockfile and the workspace members it
/// affects.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuildInputChange {
    pub path: GitPath,
    pub kind: BuildInputKind,
    /// Members the change is attributed to.
    pub affected: Vec<PackageOwner>,
    /// Members the evidence can neither attribute nor clear.
    pub needs_review: Vec<PackageOwner>,
}

/// The stage a coverage entry is about. Later stages fill their own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
pub enum CoverageStage {
    /// The Git comparison and the change ledger.
    Changes,
    /// Declaration matching in changed files.
    Declarations,
    References,
    InputReads,
    Dependents,
    Documents,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
pub enum CoverageScope {
    Repository,
    /// A package, by repository-relative directory.
    Package { dir: String },
    Path { path: GitPath },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
pub enum CoverageStatus {
    Searched,
    Skipped,
    Limited,
}

/// Why a scope was skipped or limited.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
pub enum CoverageReason {
    /// The read observer refused the path.
    ReadDenied,
    /// A current file or base object could not be read.
    ReadFailed,
    /// A side could not be decoded or parsed reliably.
    ParseFailed,
    GrammarUnavailable,
    /// A manifest or lockfile is malformed.
    ManifestInvalid,
    /// Helpers at the depth bound were left with callers unsearched.
    DepthTruncated,
    /// Package configuration limited the resolver.
    ConfigLimited,
    /// A dependency declaration proves no edge (the detail names its
    /// [`EdgeLimitKind`](super::EdgeLimitKind) code and pointer).
    DependencyEdgeLimited,
    /// A package on a cross-package route had a source that could not be
    /// read, analyzed or parsed cleanly.
    IncompleteSources,
    /// A provider on a cross-package route was not captured.
    ProviderNotCaptured,
    /// The owning package is not a Cargo package, or no package owns the
    /// path: no reference search runs.
    UnsupportedPackage,
    /// A package's export view is incomplete (the detail lists the
    /// [`ExportLimit`](super::ExportLimit)s).
    ExportsLimited,
}

/// What one stage covered for one scope.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CoverageEntry {
    pub stage: CoverageStage,
    pub scope: CoverageScope,
    pub status: CoverageStatus,
    /// `None` exactly when `status` is [`CoverageStatus::Searched`].
    pub reason: Option<CoverageReason>,
    /// What varies beneath the reason (an error's text).
    pub detail: Option<String>,
}

/// A current path's one read, kept for every later stage.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CurrentRead {
    Bytes(Vec<u8>),
    /// Nothing is on disk at the path.
    Missing,
    /// The observer refused the path.
    Denied,
    /// The path could not supply bytes; why.
    Unreadable(String),
}

/// Everything later stages of one report build on: the pinned base, the
/// change ledger, workspace build inputs, the code evidence, coverage, and
/// every changed byte read.
///
/// Construct it only through [`repository_facts`].
#[derive(Debug)]
#[non_exhaustive]
pub struct RepositoryFacts {
    /// The checkout root's file identity.
    pub root: PathBuf,
    /// The pinned base; [`ResolvedChangedBase::commit_id`] is `None` for an
    /// unborn `HEAD`.
    pub base: ResolvedChangedBase,
    pub depth: NonZeroUsize,
    /// One row per logical file change, by current path (base path for a
    /// deletion).
    pub changes: Vec<LedgerRow>,
    /// By path.
    pub build_inputs: Vec<BuildInputChange>,
    /// Sorted, each entry once.
    pub coverage: Vec<CoverageEntry>,
    /// The one read of each changed current path.
    pub current_reads: BTreeMap<GitPath, CurrentRead>,
    /// Each base blob read, by path.
    pub base_blobs: BTreeMap<GitPath, Vec<u8>>,
    /// Every Rust package with a changed row, and every in-checkout
    /// dependent of one, by manifest.
    pub packages: Vec<PackageEvidence>,
    /// Every searched changed declaration of a Rust package (formatting-only
    /// and local changes are not), in ledger order.
    pub seeds: Vec<SeedEvidence>,
    /// Every input read naming a changed path, by path, side, reader and
    /// position.
    pub reads: Vec<ReadEvidence>,
    base_tree: Option<BaseTree>,
    modules: modules::ModuleRoutes,
}

impl RepositoryFacts {
    /// Every route from a crate root to the Rust file `path`
    /// (repository-relative, `/`-separated) on `side`: the `mod` items that
    /// mount it, outermost first. A file belongs to each module on each of
    /// its routes.
    ///
    /// Empty for a crate root, a file no `mod` item mounts for certain (a
    /// `cfg_attr` path, or a name with two files), one outside every captured
    /// Cargo package, and one the read observer refused. The routes of a
    /// package are worked out on the first question about it, from the
    /// sources already captured; nothing is read.
    pub fn rust_module_routes(&self, side: ReadSide, path: &str) -> &[Vec<RustModuleStep>] {
        self.modules.of(side, path)
    }

    /// The pinned base tree, kept open for later stages; `None` for an
    /// unborn base.
    pub fn base_tree(&self) -> Option<&BaseTree> {
        self.base_tree.as_ref()
    }

    /// The captured current bytes of `path`, when it was read.
    pub fn current_bytes(&self, path: &GitPath) -> Option<&[u8]> {
        match self.current_reads.get(path) {
            Some(CurrentRead::Bytes(bytes)) => Some(bytes),
            _ => None,
        }
    }
}

/// Pins the base once, captures every changed path once, and builds the
/// change ledger, workspace build inputs, code evidence (to
/// `request.depth`) and coverage of the checkout at `request.root`.
///
/// Moves come first from Git's rename detection, then from unique
/// exact-content pairs among the remaining additions and deletions
/// (non-code files and untracked destinations included). Each joined move
/// is compared as one file, so an edited move carries its declaration
/// changes. No row is dropped because a read or parse failed: the row
/// keeps its paths and owners, and the failure is its analysis status and
/// a coverage entry.
///
/// ## Errors
///
/// [`ChangeRequestError`] for a repository, base, index or end-of-line
/// configuration failure; nothing is captured.
pub fn repository_facts(request: RepositoryRequest<'_>) -> Result<RepositoryFacts, ChangeRequestError> {
    let checkout = ChangedCheckout::preflight(request.root, request.base.clone(), StatusPolicy::Repository)?;
    let base_tree = BaseTree::open(&checkout)?;
    let base = checkout.base().cloned().ok_or(ChangeRequestError::BaseNotPinned)?;
    let root = checkout.root().to_path_buf();
    let eol = checkout.repo().eol_reader().map_err(|error| ChangeRequestError::observation(error, &root))?;
    let captures = capture_repository(&checkout, base_tree.as_ref(), request.observer)?;

    let mut coverage = BTreeSet::new();
    let mut current_reads = BTreeMap::new();
    let mut base_blobs = BTreeMap::new();
    for capture in &captures {
        let read = match &capture.current {
            CapturedCurrent::Absent => CurrentRead::Missing,
            CapturedCurrent::Present { bytes, .. } => CurrentRead::Bytes(bytes.clone()),
            CapturedCurrent::Denied => {
                limit(&mut coverage, CoverageStage::Changes, &capture.git_path, CoverageReason::ReadDenied, None);
                CurrentRead::Denied
            }
            CapturedCurrent::NotRegular { message } | CapturedCurrent::Unreadable { message } => {
                limit(&mut coverage, CoverageStage::Changes, &capture.git_path, CoverageReason::ReadFailed, Some(message));
                CurrentRead::Unreadable(message.clone())
            }
        };
        current_reads.insert(capture.git_path.clone(), read);
        match &capture.base {
            CapturedBase::Blob { bytes } => {
                base_blobs.insert(capture.git_path.clone(), bytes.clone());
            }
            CapturedBase::Unreadable { message } => {
                limit(&mut coverage, CoverageStage::Changes, &capture.git_path, CoverageReason::ReadFailed, Some(message));
            }
            CapturedBase::Absent => {}
        }
    }

    let pairs = join_rows(captures, checkout.moves(), &eol, &root)?;
    let mut owners = Owners::new(request.catalog, base_tree.as_ref());
    let mut rows = Vec::with_capacity(pairs.len());
    let mut units = Vec::new();
    for pair in pairs {
        let (row, unit) = ledger_row(pair, &root, &mut owners, &mut coverage);
        if let Some(unit) = unit {
            units.push((rows.len(), unit));
        }
        rows.push(row);
    }
    coverage.extend(owners.coverage.drain(..));

    let options = CompareOptions { cache: request.cache, include_formatting: false, include_locals: false, language: None };
    let sides = ComparedSides::Checkout { eol: &eol, root: &root, base_tree: base_tree.as_ref() };
    let (indexes, units): (Vec<usize>, Vec<Unit>) = units.into_iter().unzip();
    let outcomes = compare_units(units, &sides, &options)?;
    for (index, outcome) in indexes.into_iter().zip(outcomes) {
        let row: &mut LedgerRow = &mut rows[index];
        match outcome {
            UnitOutcome::Compared(file) => {
                row.analysis = FileAnalysisStatus::Compared;
                if let Some(file) = file {
                    row.declarations = file.changes;
                    row.file_level = file.file_level;
                }
            }
            UnitOutcome::Failed { errors, unreadable } => {
                let (status, reason) = if unreadable {
                    (FileAnalysisStatus::Unreadable, CoverageReason::ReadFailed)
                } else {
                    (FileAnalysisStatus::ParseFailed, CoverageReason::ParseFailed)
                };
                row.analysis = status;
                let detail = errors.first().map(|error| error.message.clone());
                let path = row.path().clone();
                limit(&mut coverage, CoverageStage::Declarations, &path, reason, detail.as_ref());
            }
        }
    }
    rows.sort_by(|left, right| {
        (left.path(), left.base.as_ref().map(|side| &side.path))
            .cmp(&(right.path(), right.base.as_ref().map(|side| &side.path)))
    });

    let mut build_inputs = build_inputs(&rows, &current_reads, &base_blobs, request.catalog, &mut owners, &mut coverage);
    coverage.extend(owners.coverage.drain(..));
    let transclusions = match request.transclusions {
        Some(lookup) => {
            let changed: BTreeSet<GitPath> =
                rows.iter().flat_map(|row| [&row.base, &row.current]).flatten().map(|side| side.path.clone()).collect();
            let changed: Vec<GitPath> = changed.into_iter().collect();
            lookup(&changed)
        }
        None => Vec::new(),
    };
    let evidence = code::code_evidence(
        &code::CodeRequest {
            root: &root,
            depth: request.depth.get(),
            cache: request.cache,
            catalog: request.catalog,
            observer: request.observer,
            rows: &rows,
            transclusions: &transclusions,
            current_reads: &current_reads,
            base_blobs: &base_blobs,
            base_tree: base_tree.as_ref(),
        },
        &mut owners,
        &mut build_inputs,
        &mut coverage,
    );
    coverage.extend(owners.coverage.drain(..));
    for stage in [CoverageStage::Changes, CoverageStage::Declarations] {
        coverage.insert(CoverageEntry {
            stage,
            scope: CoverageScope::Repository,
            status: CoverageStatus::Searched,
            reason: None,
            detail: None,
        });
    }

    Ok(RepositoryFacts {
        root,
        base,
        depth: request.depth,
        changes: rows,
        build_inputs,
        coverage: coverage.into_iter().collect(),
        current_reads,
        base_blobs,
        packages: evidence.packages,
        seeds: evidence.seeds,
        reads: evidence.reads,
        base_tree,
        modules: evidence.modules,
    })
}

fn limit(
    coverage: &mut BTreeSet<CoverageEntry>,
    stage: CoverageStage,
    path: &GitPath,
    reason: CoverageReason,
    detail: Option<&String>,
) {
    coverage.insert(CoverageEntry {
        stage,
        scope: CoverageScope::Path { path: path.clone() },
        status: CoverageStatus::Limited,
        reason: Some(reason),
        detail: detail.cloned(),
    });
}

/// The captures of one ledger row: one path, or the two paths of a move.
enum RowSides {
    Path(RepositoryCapture),
    Move { removed: RepositoryCapture, added: RepositoryCapture, exact: Option<Option<Vec<u8>>> },
}

/// Joins Git's moves, then unique exact-content pairs among the remaining
/// pure deletions and additions.
///
/// `exact` is `Some(git_form)` when the added bytes in Git form equal the
/// removed blob (`git_form` is set when conversion changed them).
fn join_rows(
    captures: Vec<RepositoryCapture>,
    moves: &[sniff::filesystem::git::ChangedPathMove],
    eol: &sniff::filesystem::git::EolReader,
    root: &Path,
) -> Result<Vec<RowSides>, ChangeRequestError> {
    let git_form = |capture: &RepositoryCapture| -> Result<Option<Vec<u8>>, ChangeRequestError> {
        let CapturedCurrent::Present { bytes, .. } = &capture.current else { return Ok(None) };
        match eol.to_git(&capture.git_path, bytes).map_err(|error| ChangeRequestError::observation(error, root))? {
            EolConversion::Converted(converted) => Ok(Some(converted)),
            _ => Ok(None),
        }
    };
    let exact = |removed: &RepositoryCapture, added: &RepositoryCapture| -> Result<Option<Option<Vec<u8>>>, ChangeRequestError> {
        let (CapturedBase::Blob { bytes: old }, CapturedCurrent::Present { bytes: new, .. }) = (&removed.base, &added.current)
        else {
            return Ok(None);
        };
        let converted = git_form(added)?;
        let compared = converted.as_deref().unwrap_or(new);
        Ok((compared == old.as_slice()).then_some(converted))
    };

    let mut slots: Vec<Option<RepositoryCapture>> = captures.into_iter().map(Some).collect();
    let position: HashMap<GitPath, usize> =
        slots.iter().enumerate().map(|(index, slot)| (slot.as_ref().unwrap().git_path.clone(), index)).collect();
    let pure_deletion = |capture: &RepositoryCapture| {
        !matches!(capture.base, CapturedBase::Absent) && capture.current == CapturedCurrent::Absent
    };
    let pure_addition = |capture: &RepositoryCapture| {
        matches!(capture.base, CapturedBase::Absent) && capture.current != CapturedCurrent::Absent
    };

    let mut rows = Vec::new();
    for joined in moves {
        let (Some(&from), Some(&to)) = (position.get(&joined.base), position.get(&joined.current)) else { continue };
        let (Some(removed), Some(added)) = (&slots[from], &slots[to]) else { continue };
        if !pure_deletion(removed) || !pure_addition(added) {
            continue;
        }
        let exact = exact(removed, added)?;
        let (removed, added) = (slots[from].take().unwrap(), slots[to].take().unwrap());
        rows.push(RowSides::Move { removed, added, exact });
    }

    let mut deleted: HashMap<(Option<ProgrammingLanguage>, [u8; 32]), Vec<usize>> = HashMap::new();
    let mut added: HashMap<(Option<ProgrammingLanguage>, [u8; 32]), Vec<usize>> = HashMap::new();
    let mut forms: HashMap<usize, Option<Vec<u8>>> = HashMap::new();
    for (index, slot) in slots.iter().enumerate() {
        let Some(capture) = slot else { continue };
        let language = language_of(&capture.git_path);
        match (&capture.base, &capture.current) {
            (CapturedBase::Blob { bytes }, CapturedCurrent::Absent) => {
                deleted.entry((language, biscuit_hash::blake3_hash_bytes(bytes))).or_default().push(index);
            }
            (CapturedBase::Absent, CapturedCurrent::Present { bytes, .. }) => {
                let converted = git_form(capture)?;
                let key = biscuit_hash::blake3_hash_bytes(converted.as_deref().unwrap_or(bytes));
                forms.insert(index, converted);
                added.entry((language, key)).or_default().push(index);
            }
            _ => {}
        }
    }
    for (key, removals) in &deleted {
        if let ([from], Some([to])) = (removals.as_slice(), added.get(key).map(Vec::as_slice)) {
            let (removed, added) = (slots[*from].take().unwrap(), slots[*to].take().unwrap());
            rows.push(RowSides::Move { removed, added, exact: Some(forms.remove(to).flatten()) });
        }
    }
    rows.extend(slots.into_iter().flatten().map(RowSides::Path));
    Ok(rows)
}

fn language_of(path: &GitPath) -> Option<ProgrammingLanguage> {
    let text = std::str::from_utf8(path.as_bytes()).ok()?;
    ProgrammingLanguage::from_path(Path::new(text))
}

/// The ledger row of `sides` and, when its declarations can be compared,
/// the comparison unit. The row's analysis is final unless a unit is
/// returned.
fn ledger_row(
    sides: RowSides,
    root: &Path,
    owners: &mut Owners<'_>,
    coverage: &mut BTreeSet<CoverageEntry>,
) -> (LedgerRow, Option<Unit>) {
    let (kind, base_capture, current_capture, exact) = match sides {
        RowSides::Move { removed, added, exact } => {
            let kind = if exact.is_some() { LedgerChangeKind::MovedExact } else { LedgerChangeKind::MovedEdited };
            (kind, Some(removed), Some(added), exact)
        }
        RowSides::Path(capture) => {
            let has_base = !matches!(capture.base, CapturedBase::Absent);
            let has_current = capture.current != CapturedCurrent::Absent;
            match (has_base, has_current) {
                (true, true) => (LedgerChangeKind::Modified, Some(capture.clone()), Some(capture), None),
                (true, false) => (LedgerChangeKind::Deleted, Some(capture), None, None),
                _ => (LedgerChangeKind::Added, None, Some(capture), None),
            }
        }
    };
    let base = base_capture.as_ref().map(|capture| LedgerSide {
        path: capture.git_path.clone(),
        owner: owners.base_owner(&capture.git_path),
    });
    let current = current_capture.as_ref().map(|capture| LedgerSide {
        path: capture.git_path.clone(),
        owner: owners.current_owner(&capture.git_path),
    });
    let language = current.as_ref().or(base.as_ref()).and_then(|side| language_of(&side.path));
    let mut row = LedgerRow {
        kind,
        base,
        current,
        language,
        analysis: FileAnalysisStatus::NotSource,
        declarations: Vec::new(),
        file_level: None,
    };
    let Some(language) = language else { return (row, None) };
    if !language.grammar_available() {
        row.analysis = FileAnalysisStatus::GrammarUnavailable;
        let path = row.path().clone();
        limit(coverage, CoverageStage::Declarations, &path, CoverageReason::GrammarUnavailable, None);
        return (row, None);
    }
    let readable_base = base_capture.as_ref().is_none_or(|capture| matches!(capture.base, CapturedBase::Blob { .. }));
    let readable_current =
        current_capture.as_ref().is_none_or(|capture| matches!(capture.current, CapturedCurrent::Present { .. }));
    if !readable_base || !readable_current {
        row.analysis = FileAnalysisStatus::Unreadable;
        return (row, None);
    }
    let source = |capture: RepositoryCapture, keep_base: bool, keep_current: bool| ChangedSource {
        base: match capture.base {
            CapturedBase::Blob { bytes } if keep_base => BaseSide::Blob { path: base_path(root, &capture.git_path), bytes },
            _ => BaseSide::Absent,
        },
        current: match capture.current {
            CapturedCurrent::Present { identity, bytes } if keep_current => CurrentSide::Present { identity, bytes },
            _ => CurrentSide::Absent,
        },
        git_path: capture.git_path,
    };
    let unit = match (kind, base_capture, current_capture) {
        (LedgerChangeKind::MovedExact, Some(removed), Some(added)) => Unit::Move {
            removed: source(removed, true, false),
            added: source(added, false, true),
            git_form: exact.flatten(),
        },
        (LedgerChangeKind::MovedEdited, Some(removed), Some(added)) => {
            Unit::EditedMove { removed: source(removed, true, false), added: source(added, false, true) }
        }
        (_, Some(capture), _) | (_, None, Some(capture)) => Unit::Path(source(capture, true, true)),
        (_, None, None) => unreachable!("a row has a side"),
    };
    (row, Some(unit))
}

/// The base path of `git_path`, joined lexically onto the checkout root as
/// a comparison's base side is.
fn base_path(root: &Path, git_path: &GitPath) -> PathBuf {
    match git_path.to_native_path() {
        Ok(native) => root.join(native),
        Err(_) => root.join(git_path.escaped()),
    }
}

/// Package ownership on each side, memoized by directory.
struct Owners<'a> {
    /// Catalog packages by directory components, deepest first.
    current: Vec<(Vec<String>, PackageOwner)>,
    tree: Option<&'a BaseTree>,
    base_dirs: HashMap<Vec<u8>, Option<PackageOwner>>,
    catalog_names: HashMap<String, String>,
    coverage: Vec<CoverageEntry>,
}

impl<'a> Owners<'a> {
    fn new(catalog: &RepoInfo, tree: Option<&'a BaseTree>) -> Self {
        let packages = catalog.packages.as_deref().unwrap_or(&[]);
        let mut current: Vec<(Vec<String>, PackageOwner)> =
            packages.iter().map(|package| (dir_components(&package.relative), catalog_owner(package))).collect();
        current.sort_by_key(|(dir, _)| std::cmp::Reverse(dir.len()));
        let catalog_names = current.iter().map(|(_, owner)| (owner.dir.clone(), owner.name.clone())).collect();
        Self { current, tree, base_dirs: HashMap::new(), catalog_names, coverage: Vec::new() }
    }

    /// The deepest catalog package whose directory contains `path`,
    /// compared component by component.
    fn current_owner(&self, path: &GitPath) -> Option<PackageOwner> {
        let components: Vec<&[u8]> = path.components().collect();
        self.current
            .iter()
            .find(|(dir, _)| {
                dir.len() < components.len()
                    && dir.iter().zip(&components).all(|(left, right)| left.as_bytes() == *right)
            })
            .map(|(_, owner)| owner.clone())
    }

    /// The package that owned `path` in the base tree: the deepest
    /// directory above it holding a package manifest, where a Cargo
    /// manifest without `[package]` (a workspace root) does not count.
    fn base_owner(&mut self, path: &GitPath) -> Option<PackageOwner> {
        let tree = self.tree?;
        let components: Vec<&[u8]> = path.components().collect();
        for depth in (0..components.len()).rev() {
            let dir = components[..depth].join(&b'/');
            if let Some(owner) = self.base_dirs.get(&dir) {
                if owner.is_some() {
                    return owner.clone();
                }
                continue;
            }
            let owner = self.base_package_at(tree, &dir);
            self.base_dirs.insert(dir, owner.clone());
            if owner.is_some() {
                return owner;
            }
        }
        None
    }

    fn base_package_at(&mut self, tree: &BaseTree, dir: &[u8]) -> Option<PackageOwner> {
        let dir_text = String::from_utf8_lossy(dir).into_owned();
        for name in MANIFESTS {
            let mut bytes = dir.to_vec();
            if !bytes.is_empty() {
                bytes.push(b'/');
            }
            bytes.extend_from_slice(name.as_bytes());
            let Ok(manifest) = GitPath::new(bytes) else { continue };
            match tree.snapshot().entry_kind(&manifest) {
                Ok(Some(CommittedPathKind::File { .. })) => {}
                Ok(_) => continue,
                Err(error) => {
                    self.limited(&manifest, CoverageReason::ReadFailed, error.to_string());
                    continue;
                }
            }
            let mut package_name = None;
            if *name == "Cargo.toml" {
                match tree.snapshot().read_git_path(&manifest) {
                    Ok(CommittedEntry::Blob { bytes, .. }) => match load_cargo_manifest(&base_path(tree.root(), &manifest), &bytes) {
                        Ok(cargo) => match cargo.package {
                            Some(package) => package_name = package.name,
                            // A workspace-only root owns no files.
                            None => continue,
                        },
                        Err(error) => self.limited(&manifest, CoverageReason::ManifestInvalid, error.to_string()),
                    },
                    Ok(_) => {}
                    Err(error) => self.limited(&manifest, CoverageReason::ReadFailed, error.to_string()),
                }
            }
            let name = package_name
                .or_else(|| self.catalog_names.get(&dir_text).cloned())
                .unwrap_or_else(|| dir_text.rsplit('/').next().unwrap_or_default().to_owned());
            return Some(PackageOwner {
                area: area_of(&dir_text),
                manifest: Some(manifest.escaped()),
                dir: dir_text,
                name,
            });
        }
        None
    }

    fn limited(&mut self, path: &GitPath, reason: CoverageReason, detail: String) {
        self.coverage.push(CoverageEntry {
            stage: CoverageStage::Changes,
            scope: CoverageScope::Path { path: path.clone() },
            status: CoverageStatus::Limited,
            reason: Some(reason),
            detail: Some(detail),
        });
    }
}

/// A catalog package's repository-relative directory as components; the
/// catalog may spell it with either separator.
fn dir_components(relative: &str) -> Vec<String> {
    relative
        .split(['/', '\\'])
        .filter(|part| !part.is_empty() && *part != ".")
        .map(str::to_owned)
        .collect()
}

fn catalog_owner(package: &Package) -> PackageOwner {
    let dir = dir_components(&package.relative).join("/");
    let manifest_name = match package.ecosystem {
        PackageEcosystem::Cargo => Some("Cargo.toml"),
        PackageEcosystem::Node => Some("package.json"),
        PackageEcosystem::Go => Some("go.mod"),
        _ => None,
    };
    PackageOwner {
        manifest: manifest_name.map(|name| if dir.is_empty() { name.to_owned() } else { format!("{dir}/{name}") }),
        area: area_of(&dir),
        name: package.name.clone(),
        dir,
    }
}

/// Sniff's package-area rule: the directory above the package.
fn area_of(dir: &str) -> Option<String> {
    dir.rsplit_once('/').map(|(area, _)| area.to_owned())
}

fn is_under(dir: &str, ancestor: &str) -> bool {
    ancestor.is_empty() || dir == ancestor || dir.starts_with(&format!("{ancestor}/"))
}

/// The workspace build inputs among the ledger rows: every changed
/// `Cargo.lock`, and every changed `Cargo.toml` with `[workspace]` on
/// either side.
fn build_inputs(
    rows: &[LedgerRow],
    current_reads: &BTreeMap<GitPath, CurrentRead>,
    base_blobs: &BTreeMap<GitPath, Vec<u8>>,
    catalog: &RepoInfo,
    owners: &mut Owners<'_>,
    coverage: &mut BTreeSet<CoverageEntry>,
) -> Vec<BuildInputChange> {
    let members: Vec<(PackageOwner, Option<String>)> = catalog
        .packages
        .as_deref()
        .unwrap_or(&[])
        .iter()
        .filter(|package| package.ecosystem == PackageEcosystem::Cargo && !package.is_excluded)
        .map(|package| (catalog_owner(package), package.version.clone()))
        .collect();
    let mut inputs = Vec::new();
    for row in rows {
        for side in [&row.base, &row.current].into_iter().flatten() {
            if inputs.iter().any(|input: &BuildInputChange| input.path == side.path) {
                continue;
            }
            let components: Vec<&[u8]> = side.path.components().collect();
            let Some((file, dir)) = components.split_last() else { continue };
            let dir = String::from_utf8_lossy(&dir.join(&b'/')).into_owned();
            let in_workspace: Vec<&(PackageOwner, Option<String>)> =
                members.iter().filter(|(owner, _)| is_under(&owner.dir, &dir)).collect();
            let current = match current_reads.get(&side.path) {
                Some(CurrentRead::Bytes(bytes)) => Some(Some(bytes.as_slice())),
                Some(CurrentRead::Missing) | None => Some(None),
                Some(CurrentRead::Denied | CurrentRead::Unreadable(_)) => None,
            };
            let base = base_blobs.get(&side.path).map(Vec::as_slice);
            match *file {
                b"Cargo.lock" => {
                    let attribution = attribute_lockfile(&side.path, base, current, &in_workspace, coverage);
                    inputs.push(BuildInputChange {
                        path: side.path.clone(),
                        kind: BuildInputKind::CargoLock,
                        affected: attribution.0,
                        needs_review: attribution.1,
                    });
                }
                b"Cargo.toml" => {
                    let workspace = |bytes: &[u8]| match load_cargo_manifest(Path::new(&side.path.escaped()), bytes) {
                        Ok(manifest) => Some(manifest.workspace),
                        Err(_) => None,
                    };
                    let base_workspace = base.map(workspace);
                    let current_workspace = current.flatten().map(workspace);
                    let invalid = base_workspace == Some(None) || current_workspace == Some(None);
                    if invalid {
                        let path = side.path.clone();
                        limit(coverage, CoverageStage::Changes, &path, CoverageReason::ManifestInvalid, None);
                    }
                    // An unread or invalid side may be the one with `[workspace]`.
                    let unparsed = invalid || current.is_none();
                    let is_workspace = base_workspace.flatten() == Some(true) || current_workspace.flatten() == Some(true);
                    let owner = owners.current_owner(&side.path).or_else(|| owners.base_owner(&side.path));
                    let owned_here = owner.as_ref().is_some_and(|owner| owner.dir == dir);
                    if !is_workspace && !(unparsed && !owned_here) {
                        continue;
                    }
                    let affected: Vec<PackageOwner> = owner.into_iter().filter(|owner| owner.dir == dir).collect();
                    let needs_review = in_workspace
                        .iter()
                        .map(|(owner, _)| owner.clone())
                        .filter(|owner| !affected.contains(owner))
                        .collect();
                    inputs.push(BuildInputChange {
                        path: side.path.clone(),
                        kind: BuildInputKind::WorkspaceManifest,
                        affected,
                        needs_review,
                    });
                }
                _ => {}
            }
        }
    }
    inputs.sort_by(|left, right| left.path.cmp(&right.path));
    inputs
}

/// The members a lockfile change is attributed to, and those left for
/// review.
///
/// Records are compared by `(name, version, source)`; a record whose
/// dependency list changed is changed too. A member is matched to the one
/// local record of its name on each side (its catalog version breaks a
/// tie); it is affected when its record changed or reaches a changed record
/// through either side's dependency graph. Ambiguously matched members are
/// left for review, and so is every unaffected member when the lockfile
/// could not be parsed, no record changed, or a changed record is reached
/// by no matched member.
///
/// `current` is `None` when the current side could not be read, and
/// `Some(None)` when the lockfile is gone.
fn attribute_lockfile(
    path: &GitPath,
    base: Option<&[u8]>,
    current: Option<Option<&[u8]>>,
    members: &[&(PackageOwner, Option<String>)],
    coverage: &mut BTreeSet<CoverageEntry>,
) -> (Vec<PackageOwner>, Vec<PackageOwner>) {
    let everyone = || members.iter().map(|(owner, _)| owner.clone()).collect::<Vec<_>>();
    let parse = |bytes: Option<&[u8]>, coverage: &mut BTreeSet<CoverageEntry>| match bytes {
        None => Some(CargoLockDependencies { records: Vec::new() }),
        Some(bytes) => match parse_cargo_lock_dependencies(Path::new(&path.escaped()), bytes) {
            Ok(lock) => Some(lock),
            Err(error) => {
                limit(coverage, CoverageStage::Changes, path, CoverageReason::ManifestInvalid, Some(&error.to_string()));
                None
            }
        },
    };
    let Some(current) = current else { return (Vec::new(), everyone()) };
    let (Some(base), Some(current)) = (parse(base, coverage), parse(current, coverage)) else {
        return (Vec::new(), everyone());
    };
    let sides = [&base, &current];

    let mut changed: HashSet<&CargoLockPackageId> = HashSet::new();
    for (one, other) in [(&base, &current), (&current, &base)] {
        for record in &one.records {
            match other.record(&record.id) {
                Some(twin) if twin.dependencies == record.dependencies => {}
                _ => {
                    changed.insert(&record.id);
                }
            }
        }
    }

    let mut affected = Vec::new();
    let mut ambiguous = Vec::new();
    let mut unreached = Vec::new();
    let mut attributed: HashSet<&CargoLockPackageId> = HashSet::new();
    for (owner, version) in members {
        let mut matched = Vec::new();
        let mut unique = members.iter().filter(|(other, _)| other.name == owner.name).count() == 1;
        for lock in sides {
            let mut candidates: Vec<&CargoLockPackageId> = lock
                .records
                .iter()
                .map(|record| &record.id)
                .filter(|id| id.name == owner.name && id.source.is_none())
                .collect();
            if candidates.len() > 1
                && let Some(version) = version
            {
                candidates.retain(|id| id.version == *version);
            }
            match candidates.as_slice() {
                [] => {}
                [only] => matched.push((lock, *only)),
                _ => unique = false,
            }
        }
        if !unique {
            ambiguous.push(owner.clone());
            continue;
        }
        let mut reached = false;
        for (lock, id) in matched {
            for found in reachable(lock, id) {
                if changed.contains(found) {
                    reached = true;
                    attributed.insert(found);
                }
            }
        }
        if reached {
            affected.push(owner.clone());
        } else {
            unreached.push(owner.clone());
        }
    }
    let mut review = ambiguous;
    let fully_attributed = !changed.is_empty() && changed.iter().all(|id| attributed.contains(id));
    if !fully_attributed {
        review.extend(unreached);
    }
    affected.sort();
    review.sort();
    (affected, review)
}

/// `start` and every record it reaches in `lock`; a dependency that names
/// no unique record is not followed.
fn reachable<'l>(lock: &'l CargoLockDependencies, start: &'l CargoLockPackageId) -> Vec<&'l CargoLockPackageId> {
    let mut seen: HashSet<&CargoLockPackageId> = HashSet::from([start]);
    let mut stack = vec![start];
    while let Some(id) = stack.pop() {
        let Some(record) = lock.record(id) else { continue };
        for dependency in &record.dependencies {
            if let Some(next) = lock.resolve(dependency)
                && seen.insert(next)
            {
                stack.push(next);
            }
        }
    }
    seen.into_iter().collect()
}
