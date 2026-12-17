//! [`blast_radius`]: the changed declarations of one package scope against a
//! pinned Git base, and the declarations and regions that depend on them.
//!
//! One request runs in order: the package scope is decided from the start
//! directory; Git is pinned and every changed source of the scope is
//! compared ([`compare_changes`], which pairs exact moves before the file
//! filters apply); the changes are narrowed by the request's change,
//! class and declaration filters; and, unless the search is skipped or no
//! selected change can have dependents, the scope's sources are captured
//! and searched ([`package_references`]). Each source is read once per run:
//! the inventories take every side the comparison read
//! ([`ChangeReport::captured`](crate::change::ChangeReport::captured)),
//! whether or not it produced a reported change. User contract:
//! `tree-hugger/docs/blast-radius.md`.

mod tests_report;

pub use tests_report::{
    FileBlast, NameMatch, NextestPlacement, NextestTarget, RunnerPlacement, TestDependent, TestDiscoveryCoverage,
    TestDiscoveryStatus, TestEvidenceStep, TestPlacement, TestSearchCoverage, TestSelection, UnplacedReason,
};

use std::collections::{BTreeSet, HashMap};
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};

use crate::change::{
    CachePolicy, ChangeClass, ChangeFileError, ChangeKind, ChangeRequest, ChangeSideKind, FileLevelChange, SymbolChange,
    compare_changes,
};
use crate::file::query::SymbolQuery;
use crate::file::source_file::{SourceFile, file_identity};
use crate::package::checkout::{ChangeRequestError, ChangedBase, ResolvedChangedBase};
use crate::package::references::{
    CapturedSource, ConfigLimit, InaccessibleSource, LimitedFile, PackageInventory, PackageReferenceRequest, PackageScope, ReferenceSeed,
    SeedDependents, package_references_with_base_ids,
};
use crate::scanner::SourceSelection;
use crate::error::TreeHuggerError;
use crate::shared::{ProgrammingLanguage, SymbolId, SymbolRecord, SymbolScope};

/// Whether, and how far, dependents are searched.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DependentSearch {
    /// Report changes only; no package capture or reference analysis runs.
    Skip,
    Search {
        /// Steps to follow from each changed declaration; 1 searches direct
        /// dependents only.
        depth: NonZeroUsize,
        /// List name-only dependents whatever the number of their files.
        include_name_only: bool,
    },
}

/// One blast-radius request.
#[derive(Debug, Clone)]
pub struct BlastRadiusRequest<'a> {
    /// The invocation directory: repository discovery and the package scope
    /// start here.
    pub start: &'a Path,
    pub base: ChangedBase,
    /// The file, language and exclusion filters of the changed sources.
    /// `root` is replaced by the package scope's root.
    pub selection: SourceSelection,
    pub cache: CachePolicy<'a>,
    /// The record predicates (kinds, scopes, names, flags) a symbol change
    /// must pass on its reported side: current for additions and
    /// modifications, base for removals. Local declarations are never
    /// reported.
    pub query: SymbolQuery,
    /// Whether a declaration selector was given; file-level changes are then
    /// omitted, even when no declaration matches.
    pub has_declaration_selectors: bool,
    /// Keep only these change kinds; empty keeps every kind. A nonempty set
    /// omits file-level changes.
    pub changes: BTreeSet<ChangeKind>,
    /// Keep only modified declarations with any of these classes; empty
    /// keeps every change. A file-level change has no classes, so a
    /// nonempty set omits it, [`ChangeClass::Formatting`] included.
    pub classes: BTreeSet<ChangeClass>,
    /// Report formatting-only edits.
    pub include_formatting: bool,
    pub dependents: DependentSearch,
}

/// One reported changed declaration.
#[derive(Debug, Clone)]
pub struct SymbolBlast {
    pub language: ProgrammingLanguage,
    /// Its `record` is the reported side's record as the request's query
    /// selects it: predicate capabilities computed, and the qualified name
    /// prefixed with the file's path relative to the scope root.
    pub change: SymbolChange,
    /// `None` when its dependents were not searched (the search was
    /// skipped, or the change is formatting-only).
    pub dependents: Option<SeedDependents>,
}

/// One entry of a blast-radius report.
#[derive(Debug, Clone)]
pub enum BlastEntry {
    Symbol(Box<SymbolBlast>),
    FileLevel(FileLevelChange),
}

/// The dependent search's coverage.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BlastCoverage {
    /// Whether the package was searched for any change.
    pub dependents_searched: bool,
    /// Captured files of the scope (0 when not searched).
    pub files_searched: usize,
    pub limited_files: Vec<LimitedFile>,
    pub inaccessible: Vec<InaccessibleSource>,
    /// Package configuration that limited a resolver.
    pub config_limits: Vec<ConfigLimit>,
}

/// What [`blast_radius`] reports.
#[derive(Debug, Clone)]
pub struct BlastRadiusReport {
    pub base: ResolvedChangedBase,
    /// The checkout root (its file identity).
    pub root: PathBuf,
    pub scope: PackageScope,
    /// In file order (current path, else base path); within a file, symbol
    /// changes in report order, then the file-level change.
    pub entries: Vec<BlastEntry>,
    pub coverage: BlastCoverage,
    /// Changed sources that could not be analyzed, by path then side.
    pub errors: Vec<ChangeFileError>,
}

/// Compares the package scope of `request.start` with its pinned base and
/// searches the dependents of the selected changes.
///
/// ## Errors
///
/// [`ChangeRequestError`] for a malformed package manifest, a repository,
/// base, index or historical object failure, or a scope walk error; no
/// report is produced. Changed sources that cannot be analyzed are
/// [`BlastRadiusReport::errors`].
pub fn blast_radius(request: BlastRadiusRequest<'_>) -> Result<BlastRadiusReport, ChangeRequestError> {
    let start = file_identity(request.start);
    let checkout_bound = start.ancestors().find(|dir| dir.join(".git").exists()).unwrap_or(&start).to_path_buf();
    let scope = PackageScope::discover(&start, &checkout_bound).map_err(|source| ChangeRequestError::Scope { source })?;

    let mut selection = request.selection.clone();
    selection.root = scope.root.clone();
    let mut report = compare_changes(ChangeRequest {
        start: &start,
        base: request.base.clone(),
        selection,
        cache: request.cache,
        include_formatting: request.include_formatting,
        include_locals: false,
        scope: Some(scope.clone()),
    })?;
    let base_tree = report.base_tree.take();
    // Every source the comparison read is handed on, reported or not.
    let mut captured: HashMap<PathBuf, CapturedSource> = std::mem::take(&mut report.captured.current);
    let base_captured = std::mem::take(&mut report.captured.base);

    let seed_query = request.query.clone().scan_root(&scope.root);
    let mut entries = Vec::new();
    for file in report.files {
        let language = file.language;
        let mut ids = |source: Option<&SourceFile>, side: ChangeSideKind| {
            selected_records(source, &seed_query, request.cache).unwrap_or_else(|error| {
                let path = source.map(|source| source.path().to_path_buf()).unwrap_or_default();
                report.errors.push(ChangeFileError { path, side, message: error.to_string() });
                HashMap::new()
            })
        };
        let mut current_ids = ids(file.current_source.as_ref(), ChangeSideKind::Current);
        let mut base_ids = ids(file.base_source.as_ref(), ChangeSideKind::Base);
        for mut change in file.changes {
            let (side, ids) = match change.kind {
                ChangeKind::Removed => (change.base.as_ref(), &mut base_ids),
                ChangeKind::Added | ChangeKind::Modified => (change.current.as_ref(), &mut current_ids),
            };
            let record = side.and_then(|side| ids.remove(&side.id));
            let selected = change.scope != SymbolScope::Local
                && record.is_some()
                && (request.changes.is_empty() || request.changes.contains(&change.kind))
                && (request.classes.is_empty() || change.classes.iter().any(|class| request.classes.contains(class)));
            if selected {
                change.record = record;
                entries.push(BlastEntry::Symbol(Box::new(SymbolBlast { language, change, dependents: None })));
            }
        }
        if let Some(file_level) = file.file_level
            && !request.has_declaration_selectors
            && request.changes.is_empty()
            && request.classes.is_empty()
        {
            entries.push(BlastEntry::FileLevel(file_level));
        }
        if let (Some(path), Some(source)) = (file.current_path, file.current_source) {
            captured.insert(path, CapturedSource::Source(source));
        }
    }

    let mut coverage = BlastCoverage::default();
    let searchable: Vec<usize> = entries
        .iter()
        .enumerate()
        .filter_map(|(position, entry)| match entry {
            BlastEntry::Symbol(symbol) if symbol.change.classes != [ChangeClass::Formatting] => Some(position),
            _ => None,
        })
        .collect();
    if let DependentSearch::Search { include_name_only, depth } = request.dependents
        && !searchable.is_empty()
    {
        let inventory = PackageInventory::capture(scope.clone(), captured).map_err(ChangeRequestError::Selection)?;
        // Removed declarations are traced through the base package; nothing
        // of the base is read when no removal is searched.
        let any_removed = searchable.iter().any(|&position| {
            matches!(&entries[position], BlastEntry::Symbol(symbol) if symbol.change.kind == ChangeKind::Removed)
        });
        let base_inventory = match (&base_tree, any_removed) {
            (Some(tree), true) => Some(PackageInventory::capture_base(scope.clone(), tree, base_captured)?),
            _ => None,
        };
        let seeds: Vec<ReferenceSeed> = searchable
            .iter()
            .map(|&position| match &entries[position] {
                BlastEntry::Symbol(symbol) => seed_of(symbol.language, &symbol.change),
                BlastEntry::FileLevel(_) => unreachable!("only symbol entries are searched"),
            })
            .collect();
        let base_ids: Vec<_> = searchable.iter().map(|&position| match &entries[position] {
            BlastEntry::Symbol(symbol) if symbol.change.kind == ChangeKind::Removed => {
                symbol.change.base.as_ref().map(|base| base.id.clone())
            }
            _ => None,
        }).collect();
        let found = package_references_with_base_ids(PackageReferenceRequest {
            inventory: &inventory,
            seeds: &seeds,
            cache: request.cache,
            include_name_only,
            depth,
            base: base_inventory.as_ref(),
        }, &base_ids)
        .map_err(ChangeRequestError::Selection)?;
        for (&position, dependents) in searchable.iter().zip(found.seeds) {
            if let BlastEntry::Symbol(symbol) = &mut entries[position] {
                symbol.dependents = Some(dependents);
            }
        }
        coverage = BlastCoverage {
            dependents_searched: true,
            files_searched: found.files_searched,
            limited_files: found.limited_files,
            inaccessible: found.inaccessible,
            config_limits: found.config_limits,
        };
    }

    let mut errors = report.errors;
    errors.sort_by(|left, right| (&left.path, left.side as u8).cmp(&(&right.path, right.side as u8)));
    Ok(BlastRadiusReport { base: report.base, root: report.root, scope, entries, coverage, errors })
}

/// `source`'s declarations that `query` selects, by ID, named as the
/// query names them. The compared
/// bytes are queried again, so the predicates read exactly what was
/// compared; the analysis is the comparison's, from the cache when enabled.
fn selected_records(
    source: Option<&SourceFile>,
    query: &SymbolQuery,
    cache: CachePolicy<'_>,
) -> Result<HashMap<SymbolId, SymbolRecord>, TreeHuggerError> {
    let Some(source) = source else { return Ok(HashMap::new()) };
    let result = match cache {
        CachePolicy::Use(cache) => cache.query(source.clone(), query).map(|cached| cached.result),
        CachePolicy::Disabled => source.clone().query(query),
    }?;
    Ok(result.index.symbols.into_iter().map(|record| (record.id.clone(), record)).collect())
}

fn seed_of(language: ProgrammingLanguage, change: &SymbolChange) -> ReferenceSeed {
    let side = change.current.as_ref().or(change.base.as_ref()).expect("a symbol change has a side");
    let record = change.record.as_ref();
    ReferenceSeed {
        file: side.path.clone(),
        language,
        id: change.current.as_ref().map(|side| side.id.clone()),
        name: change.name.clone(),
        qualified_name: change.qualified_name.clone(),
        kind: change.symbol_kind,
        scope: change.scope,
        container_name: record.and_then(|record| record.identity.container_name.clone()),
    }
}
