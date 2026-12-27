//! [`compare_changes`]: the changed symbols of one checkout against a pinned
//! Git base.
//!
//! Git is pinned before any source is read: repository, base and index
//! failures are request errors and no source is analyzed. Each eligible
//! changed path is then compared side by side. A side that cannot be read
//! or parsed reliably is a [`ChangeFileError`]; the other files still
//! report.

use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::path::{Path, PathBuf};

use rayon::prelude::*;

use super::facts::{ComparisonFacts, DeclarationFacts, FileFacts};
use super::matching::{self, ChangeClass, Matches, Tier};
use crate::cache::SymbolCache;
use crate::error::TreeHuggerError;
use crate::file::extract::live_cargo_manifest;
use crate::file::query::{Capability, SymbolQuery};
use crate::file::source_file::SourceFile;
use crate::package::capture::{BaseSide, BaseTree, ChangedSource, CurrentSide, capture_for_comparison, historical_source};
use crate::package::checkout::{
    ChangeRequestError, ChangedBase, ChangedCheckout, GitPath, ResolvedChangedBase, StatusPolicy,
};
use crate::package::references::{CapturedSource, PackageScope};
use crate::scanner::SourceSelection;
use sniff::filesystem::git::{EolConversion, EolReader};
use crate::shared::{
    ProgrammingLanguage, SymbolId, SymbolKindV2, SymbolRecord, SymbolScope, TextPoint, TextSpan, stable_symbol_key,
    symbol_id_from_stable_key,
};

/// Whether a comparison may reuse and fill the persistent cache.
#[derive(Debug, Clone, Copy)]
pub enum CachePolicy<'a> {
    /// Read and write analyses through this cache.
    Use(&'a SymbolCache),
    /// Analyze in memory only.
    Disabled,
}

/// One comparison request.
#[derive(Debug, Clone)]
pub struct ChangeRequest<'a> {
    /// Where repository discovery starts (the invocation directory).
    pub start: &'a Path,
    pub base: ChangedBase,
    /// Which changed paths are reported: the scanner's own file, language
    /// and exclusion rules. Exact moves are paired before the file filters
    /// apply, and an exact move is kept when they select either path.
    pub selection: SourceSelection,
    /// Restrict both sides to this package scope before either is read: a
    /// current path by today's package and checkout boundaries, a base path
    /// by the base tree's. `None` keeps every path under the root.
    pub scope: Option<PackageScope>,
    pub cache: CachePolicy<'a>,
    /// Report matched declarations that differ only in whitespace or
    /// ordinary comments, as class [`ChangeClass::Formatting`].
    pub include_formatting: bool,
    /// Also compare local declarations (nested functions, locals), for a
    /// declaration selection whose kinds and scopes include them. Their
    /// comparison never changes the classification of the item or member
    /// that contains them.
    pub include_locals: bool,
}

/// How a declaration changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChangeKind {
    Added,
    Removed,
    Modified,
}

/// One side of a symbol change: where the declaration is on that side.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct ChangeSide {
    /// The side's absolute path: the current file identity, or the base
    /// path as it was committed, joined lexically onto the checkout root.
    pub path: PathBuf,
    pub id: SymbolId,
    pub span: TextSpan,
}

/// One added, removed or modified declaration.
#[derive(Debug, Clone)]
pub struct SymbolChange {
    pub kind: ChangeKind,
    /// Ordered `signature`, `body`, `docs`, or `formatting` alone; empty
    /// for additions and removals.
    pub classes: Vec<ChangeClass>,
    pub symbol_kind: SymbolKindV2,
    pub scope: SymbolScope,
    pub name: String,
    /// The in-file qualified name.
    pub qualified_name: String,
    pub base: Option<ChangeSide>,
    pub current: Option<ChangeSide>,
    /// The record of the side the change describes: current for additions
    /// and modifications, base for removals. Its qualified name is in-file.
    pub record: Option<SymbolRecord>,
    /// The other half of a likely in-place rename (`removed` ↔ `added`).
    pub likely_rename: Option<SymbolId>,
}

/// Changed source outside every declaration (imports, file-level
/// statements), or a file moved with its bytes unchanged.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileLevelChange {
    pub base_path: Option<PathBuf>,
    pub current_path: Option<PathBuf>,
    pub base_ranges: Vec<TextSpan>,
    pub current_ranges: Vec<TextSpan>,
    /// An exact move: identical bytes (after Git's end-of-line conversion)
    /// and language at a new path, with no syntax error on either side.
    pub moved: bool,
    /// Only whitespace or ordinary comments differ (reported only when
    /// formatting changes were requested).
    pub formatting: bool,
}

/// One compared changed path (or exact move).
#[derive(Debug)]
pub struct FileComparison {
    pub language: ProgrammingLanguage,
    pub base_path: Option<PathBuf>,
    pub current_path: Option<PathBuf>,
    /// In report order: current position (base position for removals),
    /// then kind and ID.
    pub changes: Vec<SymbolChange>,
    pub file_level: Option<FileLevelChange>,
    /// The current bytes exactly as compared, for any later query of the
    /// same run.
    pub current_source: Option<SourceFile>,
    /// The base bytes exactly as compared; `None` for an exact move, which
    /// compares no declarations.
    pub base_source: Option<SourceFile>,
}

/// Which side of a comparison failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ChangeSideKind {
    Base,
    Current,
}

/// A changed source that could not be analyzed reliably.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangeFileError {
    pub path: PathBuf,
    pub side: ChangeSideKind,
    pub message: String,
}

/// The changed symbols of one checkout.
#[derive(Debug)]
pub struct ChangeReport {
    pub base: ResolvedChangedBase,
    /// The checkout root (its file identity).
    pub root: PathBuf,
    /// In path order.
    pub files: Vec<FileComparison>,
    pub errors: Vec<ChangeFileError>,
    /// The pinned base tree the comparison read, kept open for a later
    /// base-package inventory; `None` for an unborn base.
    pub base_tree: Option<BaseTree>,
    /// Both sides of every changed source the comparison read, including
    /// the ones no file comparison reports.
    pub captured: CapturedSides,
}

impl ChangeReport {
    /// Every symbol change, in file then report order.
    pub fn changes(&self) -> impl Iterator<Item = &SymbolChange> {
        self.files.iter().flat_map(|file| &file.changes)
    }
}

/// Compares every eligible changed source of the checkout containing
/// `request.start` with its pinned base.
///
/// ## Errors
///
/// [`ChangeRequestError`] for a repository, base, index, ownership or
/// historical object failure; no comparison runs. Unreadable or unreliable
/// sources are [`ChangeReport::errors`] instead.
pub fn compare_changes(request: ChangeRequest<'_>) -> Result<ChangeReport, ChangeRequestError> {
    let checkout = ChangedCheckout::preflight(request.start, request.base.clone(), StatusPolicy::Symbols)?;
    let base_tree = BaseTree::open(&checkout)?;
    compare_pinned(&checkout, base_tree, &request)
}

/// [`compare_changes`] over an already pinned checkout and its opened base
/// tree, so a caller that pinned once never pins again.
pub(crate) fn compare_pinned(
    checkout: &ChangedCheckout,
    base_tree: Option<BaseTree>,
    request: &ChangeRequest<'_>,
) -> Result<ChangeReport, ChangeRequestError> {
    let sources = capture_for_comparison(checkout, &request.selection, request.scope.as_ref(), base_tree.as_ref())?;
    let root = checkout.root().to_path_buf();
    let mut captured = CapturedSides::of(&sources);
    let eol = checkout.repo().eol_reader().map_err(|source| ChangeRequestError::observation(source, &root))?;
    let base = checkout.base().cloned().ok_or(ChangeRequestError::BaseNotPinned)?;
    let options = CompareOptions {
        cache: request.cache,
        include_formatting: request.include_formatting,
        include_locals: request.include_locals,
        language: request.selection.language,
    };

    let mut errors = Vec::new();
    let mut files = Vec::new();
    let sides = ComparedSides::Checkout { eol: &eol, root: &root, base_tree: base_tree.as_ref() };
    let units = pair_moves(sources, &sides)?;
    for outcome in compare_units(units, &sides, &options)? {
        match outcome {
            UnitOutcome::Compared(Some(file)) => files.push(*file),
            UnitOutcome::Compared(None) => {}
            UnitOutcome::Failed { errors: failed, .. } => errors.extend(failed),
        }
    }
    files.sort_by(|left, right| file_order(left).cmp(file_order(right)));
    errors.sort_by(|left, right| (&left.path, left.side as u8).cmp(&(&right.path, right.side as u8)));
    for file in &files {
        if let (Some(path), Some(_)) = (&file.current_path, &file.current_source) {
            captured.current.remove(path);
        }
    }
    Ok(ChangeReport { base, root, files, errors, base_tree, captured })
}

/// Where the two sides of a comparison come from. It decides whether current
/// bytes need Git's end-of-line conversion, and which tree says how each
/// side's packages are laid out.
#[derive(Clone, Copy)]
pub(crate) enum ComparedSides<'a> {
    /// A checkout on disk against a pinned base tree.
    Checkout { eol: &'a EolReader, root: &'a Path, base_tree: Option<&'a BaseTree> },
    /// Two committed trees, both in Git form already. Each side names the
    /// directories holding a `Cargo.toml` in its own tree; nothing is read
    /// from disk.
    Committed { root: &'a Path, base_packages: &'a HashSet<PathBuf>, current_packages: &'a HashSet<PathBuf> },
}

impl ComparedSides<'_> {
    fn root(&self) -> &Path {
        match self {
            Self::Checkout { root, .. } | Self::Committed { root, .. } => root,
        }
    }

    fn git_form(&self, path: &GitPath, bytes: &[u8]) -> Result<EolConversion, ChangeRequestError> {
        match self {
            Self::Checkout { eol, root, .. } => {
                eol.to_git(path, bytes).map_err(|error| ChangeRequestError::observation(error, root))
            }
            Self::Committed { .. } => Ok(EolConversion::Unchanged),
        }
    }

    /// As [`historical_source`]: the outer error is a base-tree read failure.
    fn base_source(
        &self, path: PathBuf, bytes: Vec<u8>, language: Option<ProgrammingLanguage>,
    ) -> Result<Result<SourceFile, TreeHuggerError>, ChangeRequestError> {
        match self {
            Self::Checkout { base_tree, .. } => historical_source(*base_tree, path, bytes, language),
            Self::Committed { base_packages, .. } => {
                Ok(SourceFile::from_historical_bytes(path, bytes, language, |dir| base_packages.contains(dir)))
            }
        }
    }

    /// The identity was verified by checkout ownership (or names no file on
    /// disk at all); the captured bytes are the ones analyzed, so the path
    /// is not read again.
    fn current_source(
        &self, identity: &Path, bytes: Vec<u8>, language: Option<ProgrammingLanguage>,
    ) -> Result<SourceFile, ChangeFileError> {
        let path = identity.to_path_buf();
        match self {
            Self::Checkout { .. } => SourceFile::from_historical_bytes(path, bytes, language, live_cargo_manifest),
            Self::Committed { current_packages, .. } => {
                SourceFile::from_historical_bytes(path, bytes, language, |dir| current_packages.contains(dir))
            }
        }
        .map_err(|error| file_error(identity.to_path_buf(), ChangeSideKind::Current, &error))
    }
}

/// How [`compare_units`] analyzes each side.
#[derive(Debug, Clone, Copy)]
pub(crate) struct CompareOptions<'a> {
    pub(crate) cache: CachePolicy<'a>,
    pub(crate) include_formatting: bool,
    pub(crate) include_locals: bool,
    /// Analyze every side as this language instead of detecting it.
    pub(crate) language: Option<ProgrammingLanguage>,
}

/// What comparing one [`Unit`] produced.
#[derive(Debug)]
pub(crate) enum UnitOutcome {
    /// Both sides were analyzed; `None` when nothing differs.
    Compared(Option<Box<FileComparison>>),
    /// A side could not be analyzed reliably.
    Failed {
        errors: Vec<ChangeFileError>,
        /// A side could not be read at all (rather than decoded or parsed).
        unreadable: bool,
    },
}

/// Compares each unit, returning one outcome per unit in `units` order.
///
/// ## Errors
///
/// A base-tree read or end-of-line conversion failure, which fails the
/// request.
pub(crate) fn compare_units(
    units: Vec<Unit>,
    sides: &ComparedSides<'_>,
    options: &CompareOptions<'_>,
) -> Result<Vec<UnitOutcome>, ChangeRequestError> {
    let mut prepared = Vec::with_capacity(units.len());
    for unit in units {
        let unreadable = unit.has_unreadable_side();
        let mut errors = Vec::new();
        prepared.push(match prepare_unit(unit, sides, options.language, &mut errors)? {
            Some(unit) => Ok(unit),
            None if errors.is_empty() => Err(None),
            None => Err(Some(UnitOutcome::Failed { errors, unreadable })),
        });
    }
    Ok(prepared
        .into_par_iter()
        .map(|prepared| match prepared {
            Ok(unit) => match compare_unit(unit, options) {
                Ok(file) => UnitOutcome::Compared(file.map(Box::new)),
                Err(errors) => UnitOutcome::Failed { errors, unreadable: false },
            },
            Err(None) => UnitOutcome::Compared(None),
            Err(Some(failed)) => failed,
        })
        .collect())
}

/// What the comparison read of each changed source, kept whether or not
/// the source produced a [`FileComparison`], so a later stage of the same
/// run (a package inventory) never reads it again.
#[derive(Debug, Default)]
pub struct CapturedSides {
    /// Each current side read from disk, by file identity: the raw bytes
    /// (never their Git form) or the read failure. A file whose
    /// [`FileComparison::current_source`] is set is left out; that source
    /// holds the same bytes.
    pub current: HashMap<PathBuf, CapturedSource>,
    /// Each base blob read, by its base path (joined onto the checkout
    /// root, as [`ChangeSide::path`] is).
    pub base: HashMap<PathBuf, Vec<u8>>,
}

impl CapturedSides {
    fn of(sources: &[(ChangedSource, bool)]) -> Self {
        let mut captured = Self::default();
        for (source, _) in sources {
            match &source.current {
                CurrentSide::Absent => {}
                CurrentSide::Present { identity, bytes } => {
                    captured.current.insert(identity.clone(), CapturedSource::Bytes(bytes.clone()));
                }
                CurrentSide::Error { path, message } => {
                    captured.current.insert(crate::file_identity(path), CapturedSource::Unreadable(message.clone()));
                }
            }
            if let BaseSide::Blob { path, bytes } = &source.base {
                captured.base.insert(path.clone(), bytes.clone());
            }
        }
        captured
    }
}

fn file_order(file: &FileComparison) -> &Path {
    file.current_path.as_deref().or(file.base_path.as_deref()).unwrap_or(Path::new(""))
}

/// One comparison unit: a changed path, an exact move's two paths, or an
/// edited move's two paths.
#[derive(Debug)]
pub(crate) enum Unit {
    Path(ChangedSource),
    Move {
        removed: ChangedSource,
        added: ChangedSource,
        /// The added bytes in Git form, when end-of-line conversion changed
        /// them; these are what equal the removed blob.
        git_form: Option<Vec<u8>>,
    },
    /// A move whose bytes differ: the removed path's base side is compared
    /// with the added path's current side.
    EditedMove { removed: ChangedSource, added: ChangedSource },
}

impl Unit {
    fn has_unreadable_side(&self) -> bool {
        let unreadable = |source: &ChangedSource| {
            matches!(source.current, CurrentSide::Error { .. }) || matches!(source.base, BaseSide::Error { .. })
        };
        match self {
            Unit::Path(source) => unreadable(source),
            Unit::Move { removed, added, .. } | Unit::EditedMove { removed, added } => {
                unreadable(removed) || unreadable(added)
            }
        }
    }
}

/// Pairs a deleted source with an added one when their exact bytes and
/// detected language identify exactly one pair among the eligible changed
/// paths, then keeps the units the file filters select: a path when it is
/// selected, a move when either of its paths is. Edited and ambiguous
/// moves stay a removal and an addition.
///
/// An added file's bytes are compared in the form Git would store them
/// (`sides`' end-of-line conversion), as every other comparison is, so an
/// unedited move in a CRLF checkout of LF blobs is still exact.
pub(crate) fn pair_moves(
    sources: Vec<(ChangedSource, bool)>,
    sides: &ComparedSides<'_>,
) -> Result<Vec<Unit>, ChangeRequestError> {
    let (sources, selected): (Vec<ChangedSource>, Vec<bool>) = sources.into_iter().unzip();
    let key = |path: &Path, bytes: &[u8]| (ProgrammingLanguage::from_path(path), biscuit_hash::blake3_hash_bytes(bytes));
    let mut deleted: HashMap<_, Vec<usize>> = HashMap::new();
    let mut added: HashMap<_, Vec<usize>> = HashMap::new();
    let mut git_forms: HashMap<usize, Vec<u8>> = HashMap::new();
    for (index, source) in sources.iter().enumerate() {
        match (&source.current, &source.base) {
            (CurrentSide::Absent, BaseSide::Blob { path, bytes }) => {
                deleted.entry(key(path, bytes)).or_default().push(index);
            }
            (CurrentSide::Present { identity, bytes }, BaseSide::Absent) => {
                let converted = sides.git_form(&source.git_path, bytes)?;
                let compared = match converted {
                    EolConversion::Converted(git_bytes) => git_forms.entry(index).or_insert(git_bytes).as_slice(),
                    _ => bytes.as_slice(),
                };
                added.entry(key(identity, compared)).or_default().push(index);
            }
            _ => {}
        }
    }
    let mut partner: HashMap<usize, usize> = HashMap::new();
    for (key, removals) in &deleted {
        if key.0.is_none() || removals.len() != 1 {
            continue;
        }
        if let Some(additions) = added.get(key)
            && additions.len() == 1
        {
            partner.insert(removals[0], additions[0]);
            partner.insert(additions[0], removals[0]);
        }
    }
    let mut slots: Vec<Option<ChangedSource>> = sources.into_iter().map(Some).collect();
    let mut units = Vec::new();
    for index in 0..slots.len() {
        let Some(source) = slots[index].take() else { continue };
        match partner.get(&index) {
            Some(&other_index) if selected[index] || selected[other_index] => {
                let other = slots[other_index].take().expect("a move partner is taken once");
                let ((removed, added), added_index) = if matches!(source.current, CurrentSide::Absent) {
                    ((source, other), other_index)
                } else {
                    ((other, source), index)
                };
                let git_form = git_forms.remove(&added_index);
                units.push(Unit::Move { removed, added, git_form });
            }
            Some(&other) => {
                slots[other] = None;
            }
            None if selected[index] => units.push(Unit::Path(source)),
            None => {}
        }
    }
    Ok(units)
}

/// A unit's sources, read and converted, ready to analyze.
enum Prepared {
    /// An exact move: no declaration changed, once its syntax is known to
    /// be reliable.
    Move {
        language: ProgrammingLanguage,
        base_path: PathBuf,
        current: SourceFile,
        /// The Git form of `current` when end-of-line conversion changed it.
        git_form: Option<SourceFile>,
    },
    Sides { base: Option<SourceFile>, current: Option<CurrentPrepared> },
}

struct CurrentPrepared {
    source: SourceFile,
    /// The Git form of the bytes when end-of-line conversion changed them,
    /// and where each removed carriage return was.
    comparison: Option<(SourceFile, CrMap)>,
}

fn prepare_unit(
    unit: Unit,
    sides: &ComparedSides<'_>,
    language: Option<ProgrammingLanguage>,
    errors: &mut Vec<ChangeFileError>,
) -> Result<Option<Prepared>, ChangeRequestError> {
    // Each side's path-dependent facts come from its own tree.
    match unit {
        Unit::Move { removed, added, git_form } => {
            let (BaseSide::Blob { path: base_path, .. }, CurrentSide::Present { identity, bytes }) =
                (removed.base, added.current)
            else {
                unreachable!("moves pair a deleted blob with an added file");
            };
            let prepared = sides.current_source(&identity, bytes, language).and_then(|current| {
                let git_form = git_form.map(|bytes| sides.current_source(&identity, bytes, language)).transpose()?;
                Ok(Prepared::Move { language: current.language(), base_path, current, git_form })
            });
            match prepared {
                Ok(prepared) => Ok(Some(prepared)),
                Err(error) => {
                    errors.push(error);
                    Ok(None)
                }
            }
        }
        Unit::Path(source) => {
            prepare_sides(source.base, &source.git_path, source.current, &source.git_path, sides, language, errors)
        }
        Unit::EditedMove { removed, added } => {
            prepare_sides(removed.base, &removed.git_path, added.current, &added.git_path, sides, language, errors)
        }
    }
}

/// One base side and one current side, read and converted; `None` when a
/// side failed (its error is in `errors`) or neither side exists.
fn prepare_sides(
    base_side: BaseSide,
    base_git_path: &GitPath,
    current_side: CurrentSide,
    current_git_path: &GitPath,
    sides: &ComparedSides<'_>,
    language: Option<ProgrammingLanguage>,
    errors: &mut Vec<ChangeFileError>,
) -> Result<Option<Prepared>, ChangeRequestError> {
    let mut failed = false;
    let base = match base_side {
        BaseSide::Absent => None,
        BaseSide::Blob { path, bytes } => match sides.base_source(path.clone(), bytes, language)? {
            Ok(file) => Some(file),
            Err(error) => {
                errors.push(file_error(path, ChangeSideKind::Base, &error));
                failed = true;
                None
            }
        },
        BaseSide::Error { message } => {
            let path = sides.root().join(base_git_path.escaped());
            errors.push(ChangeFileError { path, side: ChangeSideKind::Base, message });
            failed = true;
            None
        }
    };
    let current = match current_side {
        CurrentSide::Absent => None,
        CurrentSide::Present { identity, bytes } => {
            let converted = sides.git_form(current_git_path, &bytes)?;
            match sides.current_source(&identity, bytes, language) {
                Ok(raw) => {
                    let comparison = match converted {
                        EolConversion::Converted(git_bytes) => {
                            let map = CrMap::new(raw.source().as_bytes(), &git_bytes);
                            match sides.current_source(&identity, git_bytes, language) {
                                Ok(file) => Some((file, map)),
                                Err(error) => {
                                    errors.push(error);
                                    failed = true;
                                    None
                                }
                            }
                        }
                        _ => None,
                    };
                    Some(CurrentPrepared { source: raw, comparison })
                }
                Err(error) => {
                    errors.push(error);
                    failed = true;
                    None
                }
            }
        }
        CurrentSide::Error { path, message } => {
            errors.push(ChangeFileError { path, side: ChangeSideKind::Current, message });
            failed = true;
            None
        }
    };
    // A failed side would turn every declaration of the other side
    // into an addition or removal.
    Ok((!failed && (base.is_some() || current.is_some())).then_some(Prepared::Sides { base, current }))
}

fn file_error(path: PathBuf, side: ChangeSideKind, error: &TreeHuggerError) -> ChangeFileError {
    ChangeFileError { path, side, message: error.to_string() }
}

/// One side analyzed: its records (by ID) and comparison facts, with
/// offsets in that side's own bytes.
struct Analyzed {
    path: PathBuf,
    language: ProgrammingLanguage,
    source: SourceFile,
    records: HashMap<SymbolId, SymbolRecord>,
    facts: FileFacts,
}

fn analyze_side(
    source: SourceFile,
    comparison: Option<(SourceFile, CrMap)>,
    cache: CachePolicy<'_>,
    side: ChangeSideKind,
) -> Result<Analyzed, ChangeFileError> {
    let path = source.path().to_path_buf();
    let fail = |error: TreeHuggerError| file_error(path.clone(), side, &error);
    // A change entry's record carries its documentation.
    let records_query = SymbolQuery::new().capabilities([Capability::Documentation]);
    let comparison_query = SymbolQuery::new().capabilities([Capability::Comparison, Capability::Documentation]);
    let (facts, records, source) = match comparison {
        None => {
            let (result, source) = run(source, &comparison_query, cache).map_err(fail)?;
            let facts = result.index.comparison.clone();
            (facts, result.index.symbols, source)
        }
        Some((git_form, map)) => {
            let (compared, _) = run(git_form, &comparison_query, cache).map_err(fail)?;
            let (result, source) = run(source, &records_query, cache).map_err(fail)?;
            let facts = compared.index.comparison.map(|facts| map.facts_to_raw(facts));
            (facts, result.index.symbols, source)
        }
    };
    let facts = match facts {
        Some(ComparisonFacts::Analyzable(facts)) => facts,
        Some(ComparisonFacts::Unanalyzable { reason, .. }) => {
            return Err(ChangeFileError { path, side, message: reason });
        }
        None => unreachable!("a comparison query computes comparison facts"),
    };
    Ok(Analyzed {
        path,
        language: source.language(),
        records: records.into_iter().map(|record| (record.id.clone(), record)).collect(),
        source,
        facts,
    })
}

fn run(
    source: SourceFile,
    query: &SymbolQuery,
    cache: CachePolicy<'_>,
) -> Result<(crate::file::query::SymbolQueryResult, SourceFile), TreeHuggerError> {
    match cache {
        CachePolicy::Use(cache) => {
            cache.query_retaining(source, query).map(|(cached, source)| (cached.result, source))
        }
        CachePolicy::Disabled => source.query_retaining(query),
    }
}

fn compare_unit(unit: Prepared, request: &CompareOptions<'_>) -> Result<Option<FileComparison>, Vec<ChangeFileError>> {
    let (base, current) = match unit {
        Prepared::Move { language, base_path, current, git_form } => {
            let current = reliable_move(&base_path, current, git_form, request.cache)?;
            let current_path = current.path().to_path_buf();
            return Ok(Some(FileComparison {
                language,
                base_path: Some(base_path.clone()),
                current_path: Some(current_path.clone()),
                changes: Vec::new(),
                file_level: Some(FileLevelChange {
                    base_path: Some(base_path),
                    current_path: Some(current_path),
                    base_ranges: Vec::new(),
                    current_ranges: Vec::new(),
                    moved: true,
                    formatting: false,
                }),
                current_source: Some(current),
                base_source: None,
            }));
        }
        Prepared::Sides { base, current } => (base, current),
    };
    let base =
        base.map(|source| analyze_side(source, None, request.cache, ChangeSideKind::Base)).transpose().map_err(|error| vec![error])?;
    let current = current
        .map(|prepared| analyze_side(prepared.source, prepared.comparison, request.cache, ChangeSideKind::Current))
        .transpose()
        .map_err(|error| vec![error])?;

    let language = current.as_ref().or(base.as_ref()).map(|side| side.language).expect("a unit has a side");
    let empty = Vec::new();
    let base_decls = base.as_ref().map_or(&empty, |side| &side.facts.declarations);
    let current_decls = current.as_ref().map_or(&empty, |side| &side.facts.declarations);

    let mut changes = Vec::new();
    let mut tiers = vec![Tier::Primary];
    if request.include_locals {
        tiers.push(Tier::Local);
    }
    for tier in tiers {
        let matches = matching::match_declarations(base_decls, current_decls, tier);
        collect_changes(&matches, base.as_ref(), current.as_ref(), request.include_formatting, &mut changes);
    }
    changes.sort_by(change_order);

    let file_level = file_level(base.as_ref(), current.as_ref(), request.include_formatting);
    if changes.is_empty() && file_level.is_none() {
        return Ok(None);
    }
    Ok(Some(FileComparison {
        language,
        base_path: base.as_ref().map(|side| side.path.clone()),
        current_path: current.as_ref().map(|side| side.path.clone()),
        changes,
        file_level,
        current_source: current.map(|side| side.source),
        base_source: base.map(|side| side.source),
    }))
}

/// `current`, the added side of an exact move, once the syntax check every
/// compared side passes holds for the move too; otherwise an error for each
/// side, since recovery would hide declarations on both.
///
/// The Git form of the added bytes equals the removed blob and syntax
/// reliability depends on the bytes and language alone, so one analysis
/// answers for both sides.
fn reliable_move(
    base_path: &Path,
    current: SourceFile,
    git_form: Option<SourceFile>,
    cache: CachePolicy<'_>,
) -> Result<SourceFile, Vec<ChangeFileError>> {
    let query = SymbolQuery::new().capabilities([Capability::Comparison, Capability::Documentation]);
    let current_path = current.path().to_path_buf();
    let fail = |error: TreeHuggerError| vec![file_error(current_path.clone(), ChangeSideKind::Current, &error)];
    let (facts, current) = match git_form {
        None => {
            let (result, current) = run(current, &query, cache).map_err(fail)?;
            (result.index.comparison, current)
        }
        Some(git_form) => (run(git_form, &query, cache).map_err(fail)?.0.index.comparison, current),
    };
    match facts {
        Some(ComparisonFacts::Analyzable(_)) => Ok(current),
        Some(ComparisonFacts::Unanalyzable { reason, .. }) => Err(vec![
            ChangeFileError { path: base_path.to_path_buf(), side: ChangeSideKind::Base, message: reason.clone() },
            ChangeFileError { path: current_path, side: ChangeSideKind::Current, message: reason },
        ]),
        None => unreachable!("a comparison query computes comparison facts"),
    }
}

fn collect_changes(
    matches: &Matches,
    base: Option<&Analyzed>,
    current: Option<&Analyzed>,
    include_formatting: bool,
    changes: &mut Vec<SymbolChange>,
) {
    let hints = match (base, current) {
        (Some(base), Some(current)) => {
            matching::rename_hints(&base.facts.declarations, &current.facts.declarations, matches)
        }
        _ => Vec::new(),
    };
    let removed_hint: HashMap<usize, usize> = hints.iter().copied().collect();
    let added_hint: HashMap<usize, usize> = hints.iter().map(|&(old, new)| (new, old)).collect();

    for &(old, new) in &matches.pairs {
        let (base, current) = (base.expect("a pair has a base"), current.expect("a pair has a current side"));
        let (left, right) = (&base.facts.declarations[old], &current.facts.declarations[new]);
        let classes = matching::classes(left, right);
        if classes.is_empty() || (classes == [ChangeClass::Formatting] && !include_formatting) {
            continue;
        }
        let current_side = side(current, right);
        changes.push(SymbolChange {
            kind: ChangeKind::Modified,
            classes,
            symbol_kind: right.kind,
            scope: right.scope,
            name: right.name.clone(),
            qualified_name: right.qualified_name.clone(),
            base: Some(side(base, left)),
            record: current.records.get(&current_side.id).cloned(),
            current: Some(current_side),
            likely_rename: None,
        });
    }
    if let Some(base) = base {
        for &old in &matches.removed {
            let facts = &base.facts.declarations[old];
            let base_side = side(base, facts);
            let likely_rename = removed_hint
                .get(&old)
                .and_then(|&new| current.map(|current| side(current, &current.facts.declarations[new]).id));
            changes.push(SymbolChange {
                kind: ChangeKind::Removed,
                classes: Vec::new(),
                symbol_kind: facts.kind,
                scope: facts.scope,
                name: facts.name.clone(),
                qualified_name: facts.qualified_name.clone(),
                record: base.records.get(&base_side.id).cloned(),
                base: Some(base_side),
                current: None,
                likely_rename,
            });
        }
    }
    if let Some(current) = current {
        for &new in &matches.added {
            let facts = &current.facts.declarations[new];
            let current_side = side(current, facts);
            let likely_rename = added_hint
                .get(&new)
                .and_then(|&old| base.map(|base| side(base, &base.facts.declarations[old]).id));
            changes.push(SymbolChange {
                kind: ChangeKind::Added,
                classes: Vec::new(),
                symbol_kind: facts.kind,
                scope: facts.scope,
                name: facts.name.clone(),
                qualified_name: facts.qualified_name.clone(),
                base: None,
                record: current.records.get(&current_side.id).cloned(),
                current: Some(current_side),
                likely_rename,
            });
        }
    }
}

/// Current position for additions and modifications, base position for
/// removals, then change kind and ID.
fn change_order(left: &SymbolChange, right: &SymbolChange) -> std::cmp::Ordering {
    let key = |change: &SymbolChange| {
        let side = change.current.as_ref().or(change.base.as_ref()).expect("a change has a side");
        (side.span.start_byte, side.span.end_byte, change.kind, side.id.0.clone())
    };
    key(left).cmp(&key(right))
}

fn side(analyzed: &Analyzed, facts: &DeclarationFacts) -> ChangeSide {
    let key = stable_symbol_key(analyzed.language, &analyzed.path, facts.kind, &facts.qualified_name, facts.ordinal);
    let id = symbol_id_from_stable_key(&key);
    let span = analyzed
        .records
        .get(&id)
        .map(|record| record.source.declaration_span.clone())
        .unwrap_or_else(|| span_of(analyzed.source.source(), facts.declaration.clone()));
    ChangeSide { path: analyzed.path.clone(), id, span }
}

fn file_level(base: Option<&Analyzed>, current: Option<&Analyzed>, include_formatting: bool) -> Option<FileLevelChange> {
    let hunks = matching::file_hunks(base.map(|side| &side.facts), current.map(|side| &side.facts));
    let ranges = |side: Option<&Analyzed>, ranges: Vec<Range<u32>>| -> Vec<TextSpan> {
        side.map_or_else(Vec::new, |side| ranges.into_iter().map(|range| span_of(side.source.source(), range)).collect())
    };
    let base_path = base.map(|side| side.path.clone());
    let current_path = current.map(|side| side.path.clone());
    match hunks {
        Some(hunks) => Some(FileLevelChange {
            base_path,
            current_path,
            base_ranges: ranges(base, hunks.base),
            current_ranges: ranges(current, hunks.current),
            moved: false,
            formatting: false,
        }),
        None => {
            let (Some(left), Some(right)) = (base, current) else { return None };
            (include_formatting && left.facts.file_text != right.facts.file_text).then(|| FileLevelChange {
                base_path,
                current_path,
                base_ranges: Vec::new(),
                current_ranges: Vec::new(),
                moved: false,
                formatting: true,
            })
        }
    }
}

/// The 1-based span of `range` in `source`; columns count bytes, as record
/// spans do.
pub(crate) fn span_of(source: &str, range: Range<u32>) -> TextSpan {
    let point = |offset: u32| {
        let offset = (offset as usize).min(source.len());
        let before = &source.as_bytes()[..offset];
        let line_start = before.iter().rposition(|&byte| byte == b'\n').map_or(0, |newline| newline + 1);
        TextPoint {
            line: u32::try_from(before.iter().filter(|&&byte| byte == b'\n').count() + 1).unwrap_or(u32::MAX),
            column: u32::try_from(offset - line_start + 1).unwrap_or(u32::MAX),
        }
    };
    TextSpan { start: point(range.start), end: point(range.end), start_byte: range.start, end_byte: range.end }
}

/// Where end-of-line conversion removed carriage returns: offsets into the
/// converted text map back to the raw bytes the checkout holds.
struct CrMap {
    /// The converted offset of each removed carriage return (the offset of
    /// the line feed that followed it), ascending.
    removed: Vec<u32>,
}

impl CrMap {
    fn new(raw: &[u8], converted: &[u8]) -> Self {
        let mut removed = Vec::new();
        let (mut r, mut c) = (0usize, 0usize);
        while r < raw.len() {
            if c < converted.len() && raw[r] == converted[c] {
                r += 1;
                c += 1;
            } else {
                // Converting to Git form only drops carriage returns.
                removed.push(u32::try_from(c).unwrap_or(u32::MAX));
                r += 1;
            }
        }
        Self { removed }
    }

    /// A start offset lands after a removed carriage return at the same
    /// position, an end offset before it.
    fn start(&self, offset: u32) -> u32 {
        offset + self.removed.partition_point(|&at| at <= offset) as u32
    }

    fn end(&self, offset: u32) -> u32 {
        offset + self.removed.partition_point(|&at| at < offset) as u32
    }

    fn range(&self, range: Range<u32>) -> Range<u32> {
        self.start(range.start)..self.end(range.end).max(self.start(range.start))
    }

    fn facts_to_raw(&self, facts: ComparisonFacts) -> ComparisonFacts {
        match facts {
            ComparisonFacts::Analyzable(mut file) => {
                for declaration in &mut file.declarations {
                    declaration.declaration = self.range(declaration.declaration.clone());
                    declaration.name_span = self.range(declaration.name_span.clone());
                    declaration.doc_span = declaration.doc_span.clone().map(|span| self.range(span));
                }
                for atom in &mut file.file_atoms {
                    atom.range = self.range(atom.range.clone());
                }
                ComparisonFacts::Analyzable(file)
            }
            ComparisonFacts::Unanalyzable { reason, byte } => {
                ComparisonFacts::Unanalyzable { reason, byte: self.start(byte) }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converted_offsets_map_back_around_removed_carriage_returns() {
        let raw = b"ab\r\ncd\r\nef";
        let converted = b"ab\ncd\nef";
        let map = CrMap::new(raw, converted);
        assert_eq!(map.removed, [2, 5]);
        // `cd` is 3..5 converted, 4..6 raw.
        assert_eq!(map.range(3..5), 4..6);
        // A line ending's start is after its carriage return, an end before.
        assert_eq!(map.range(0..2), 0..2);
        assert_eq!(map.range(6..8), 8..10);
    }

    #[test]
    fn spans_are_one_based_byte_columns() {
        let span = span_of("ab\ncd", 3..5);
        assert_eq!((span.start.line, span.start.column, span.end.line, span.end.column), (2, 1, 2, 3));
    }
}
