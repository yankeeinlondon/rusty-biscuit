//! Indexed symbol queries over one admitted checkout: the declarations
//! behind `get_symbols`, `find_symbol`, and `get_public_symbols`.
//!
//! The index is Tree Hugger's per-file extraction behind its content-keyed
//! [`SymbolCache`]: a file whose bytes were analyzed before is answered from
//! its stored rows. Every listing and every file is put to the caller's
//! [`LocalReadObserver`] before it is listed, probed, or read, and a
//! [`ScopeIndex`] keeps what it listed and read so a caller can record those
//! observations on every use of the answer. User contract:
//! `darkmatter/docs/topics/blast-radius-report.md`.

use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use biscuit_file::{FileReference, FileReferenceKind, GlobReference, PathIdentity};
use serde::Serialize;
use tree_hugger::blast_radius::{LocalProbe, LocalReadObserver};
use tree_hugger::cache::{CacheLookup, CacheMiss, SymbolCache};
use tree_hugger::{ProgrammingLanguage, SourceFile, SymbolKindV2, SymbolQuery, SymbolScope, TreeHuggerError};

use super::SourceRange;
use super::documents::{Declaration, Walked, checkout_context, checkout_context_in, kind_token, names, repo_relative, walk};

/// The most names `get_public_symbols()` returns.
pub const PUBLIC_SYMBOL_CAP: usize = 5_000;

/// Whether a query may analyze files the index has no stored rows for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AnalysisPolicy {
    /// Analyze and store what is missing (composition and validation).
    AnalyzeMissing,
    /// Answer from stored rows alone, never waiting on analysis (the
    /// editor); a file with no stored analysis contributes nothing.
    StoredOnly,
}

/// How an evaluation reads the symbol index: its [`AnalysisPolicy`], and
/// the index generation its caller has published (part of every memo and
/// slot-resolution key, so a stored-only answer computed before a
/// publication is never served after it). `Default` analyzes what is
/// missing at generation 0, what composition and validation use.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SymbolReading {
    pub policy: AnalysisPolicy,
    pub generation: u64,
}

impl Default for SymbolReading {
    fn default() -> Self {
        Self { policy: AnalysisPolicy::AnalyzeMissing, generation: 0 }
    }
}

impl SymbolReading {
    /// Stored rows alone, at the published index `generation` (the editor).
    pub fn stored_only(generation: u64) -> Self {
        Self { policy: AnalysisPolicy::StoredOnly, generation }
    }
}

/// One current declaration, as `get_symbols()` returns it.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize)]
pub struct SymbolRecord {
    pub name: String,
    /// Qualified within its file (`UserEvent::title`).
    pub qualified_name: String,
    /// Tree Hugger's kind, snake_case (`function`, `enum_variant`).
    pub kind: String,
    /// Repository-relative, with `/` separators.
    pub path: String,
    pub span: SourceRange,
}

/// Why a symbol call produced no answer.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum SymbolQueryError {
    /// The query is not a nonempty name glob, `path-glob#name-glob`, or
    /// `{ name: "<glob>" }`. `query` is the query as written (a non-text
    /// value rendered as JSON).
    #[error("symbol query `{query}` is invalid ({reason})")]
    InvalidQuery { query: String, reason: InvalidQueryReason },
    /// The configured symbol index cannot be opened.
    #[error("the symbol index cannot be opened ({reason})")]
    IndexUnavailable { reason: IndexUnavailableReason },
}

impl SymbolQueryError {
    /// The registered event code (`blast-radius/<name>`).
    pub fn code(&self) -> &'static str {
        match self {
            Self::InvalidQuery { .. } => "blast-radius/invalid-symbol-query",
            Self::IndexUnavailable { .. } => "blast-radius/symbol-index-unavailable",
        }
    }
}

/// Why a symbol query is invalid. The `blast-radius/invalid-symbol-query`
/// template words each token.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum InvalidQueryReason {
    /// Empty (or all-whitespace) text.
    Empty,
    /// Neither text nor a `{ name }` object.
    NotAQuery,
    /// A `{ name }` object without `name`.
    MissingName,
    /// A `{ name }` object with another key.
    UnknownKey,
    /// `#name` with nothing before the `#`.
    EmptyPath,
    /// `path#` with nothing after the `#`.
    EmptyName,
    /// The name glob does not parse.
    InvalidNameGlob,
    /// The path glob does not parse or leaves the checkout.
    InvalidPathGlob,
}

impl InvalidQueryReason {
    /// Every token, in declaration order (the template's enum order).
    pub const ALL: &[Self] = &[
        Self::Empty,
        Self::NotAQuery,
        Self::MissingName,
        Self::UnknownKey,
        Self::EmptyPath,
        Self::EmptyName,
        Self::InvalidNameGlob,
        Self::InvalidPathGlob,
    ];

    /// The snake_case token, as serialized.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Empty => "empty",
            Self::NotAQuery => "not_a_query",
            Self::MissingName => "missing_name",
            Self::UnknownKey => "unknown_key",
            Self::EmptyPath => "empty_path",
            Self::EmptyName => "empty_name",
            Self::InvalidNameGlob => "invalid_name_glob",
            Self::InvalidPathGlob => "invalid_path_glob",
        }
    }
}

impl std::fmt::Display for InvalidQueryReason {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(self.as_str())
    }
}

/// Why the symbol index cannot be opened. The
/// `blast-radius/symbol-index-unavailable` template words each token.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum IndexUnavailableReason {
    /// No database path: `TREE_HUGGER_DB` is empty, or unset with no home
    /// directory, or relative with no launch directory.
    NoDatabasePath,
    /// The database exists or was configured but cannot serve (unopenable,
    /// foreign, corrupt, or locked).
    OpenFailed,
}

impl IndexUnavailableReason {
    /// Every token, in declaration order (the template's enum order).
    pub const ALL: &[Self] = &[Self::NoDatabasePath, Self::OpenFailed];

    /// The snake_case token, as serialized.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NoDatabasePath => "no_database_path",
            Self::OpenFailed => "open_failed",
        }
    }
}

impl std::fmt::Display for IndexUnavailableReason {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(self.as_str())
    }
}

/// A parsed symbol query: a case-sensitive glob over qualified names and,
/// for `path-glob#name-glob`, the path glob that selects the files searched.
#[derive(Debug, Clone)]
pub struct NameQuery {
    /// The path glob as written, when the query names one.
    pub paths: Option<String>,
    /// The qualified-name glob.
    pub name: String,
    matcher: globset::GlobMatcher,
}

impl NameQuery {
    /// Parses `text`.
    ///
    /// ## Errors
    ///
    /// [`SymbolQueryError::InvalidQuery`] for an empty part or a name glob
    /// that does not parse.
    pub fn parse(text: &str) -> Result<Self, SymbolQueryError> {
        let invalid = |reason| SymbolQueryError::InvalidQuery { query: text.to_owned(), reason };
        if text.trim().is_empty() {
            return Err(invalid(InvalidQueryReason::Empty));
        }
        let (paths, name) = match text.rsplit_once('#') {
            Some((paths, _)) if paths.trim().is_empty() => return Err(invalid(InvalidQueryReason::EmptyPath)),
            Some((_, name)) if name.trim().is_empty() => return Err(invalid(InvalidQueryReason::EmptyName)),
            Some((paths, name)) => (Some(paths.to_owned()), name.to_owned()),
            None => (None, text.to_owned()),
        };
        // A qualified name's separators (`::`, `.`) are ordinary characters,
        // so `*` crosses them.
        let matcher = globset::GlobBuilder::new(&name)
            .literal_separator(false)
            .backslash_escape(true)
            .build()
            .map_err(|_| invalid(InvalidQueryReason::InvalidNameGlob))?
            .compile_matcher();
        Ok(Self { paths, name, matcher })
    }

    /// Whether `qualified_name` matches the name glob.
    pub fn matches(&self, qualified_name: &str) -> bool {
        self.matcher.is_match(qualified_name)
    }
}

/// Which files of the checkout a query searches.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum FileSelection {
    /// Every source file below a repository-relative directory (`""` is the
    /// checkout root): a package or a package area.
    Directory(String),
    /// The files a path glob selects: an explicit relative glob (`./src/**`)
    /// resolves beside `document`, any other from the checkout root.
    Glob { pattern: String, document: PathBuf },
}

/// One declaration the index holds, with what `get_public_symbols()` filters
/// by.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) struct IndexedDeclaration {
    pub(super) declaration: Declaration,
    pub(crate) exported: bool,
    pub(crate) test: bool,
}

impl IndexedDeclaration {
    pub(crate) fn record(&self) -> SymbolRecord {
        let declaration = &self.declaration;
        SymbolRecord {
            name: declaration.name.clone(),
            qualified_name: declaration.qualified_name.clone(),
            kind: kind_token(declaration.kind),
            path: declaration.path.clone(),
            span: declaration.span,
        }
    }

    pub(crate) fn path(&self) -> &str {
        &self.declaration.path
    }
}

/// One source file an index read: its absolute path, the BLAKE3 of the bytes
/// read, and its declarations.
#[derive(Debug, Clone)]
pub(crate) struct IndexedFile {
    pub(crate) path: PathBuf,
    pub(crate) hash: [u8; 32],
    pub(crate) declarations: Vec<IndexedDeclaration>,
}

/// What one selection's index read, and the declarations it found. A caller
/// that serves it again admits each file again first and records its
/// listings, files, and probes as the inputs of that use.
#[derive(Debug, Clone, Default)]
pub(crate) struct ScopeIndex {
    pub(crate) files: Vec<IndexedFile>,
    /// Each directory listed, with its entry names.
    pub(crate) listings: Vec<(PathBuf, Vec<String>)>,
    /// Each path probed for existence and the answer (the `Cargo.toml` that
    /// decides whether a Rust file under `tests/` is test code).
    pub(crate) probes: Vec<(PathBuf, bool)>,
    /// Source files with no stored analysis, under
    /// [`AnalysisPolicy::StoredOnly`]: the answer is incomplete until they
    /// are analyzed.
    pub(crate) unstored: usize,
    /// Source files analyzed (and stored) by this index rather than served
    /// from stored rows, under [`AnalysisPolicy::AnalyzeMissing`].
    pub(crate) analyzed: usize,
}

/// The index of one admitted checkout.
#[derive(Debug, Clone)]
pub struct SymbolIndex {
    checkout: PathBuf,
    root_identity: PathIdentity,
    cache: Option<Arc<SymbolCache>>,
    policy: AnalysisPolicy,
}

impl SymbolIndex {
    /// The index of `checkout` (its root) through `cache`; `None` analyzes
    /// in memory and stores nothing (then [`AnalysisPolicy::StoredOnly`]
    /// answers nothing).
    pub fn new(checkout: impl Into<PathBuf>, cache: Option<Arc<SymbolCache>>, policy: AnalysisPolicy) -> Self {
        let checkout = checkout.into();
        let root_identity = PathIdentity::new(&checkout);
        Self { checkout, root_identity, cache, policy }
    }

    /// The checkout root.
    pub fn checkout(&self) -> &Path {
        &self.checkout
    }

    /// Indexes `selection`, admitting every listing and file through
    /// `observer` before it is listed or read. A refused file, one in no
    /// supported language, or one with no stored rows under
    /// [`AnalysisPolicy::StoredOnly`] contributes nothing.
    ///
    /// ## Errors
    ///
    /// [`SymbolQueryError::InvalidQuery`] for a path glob that does not
    /// parse; [`SymbolQueryError::IndexUnavailable`] when the cache cannot
    /// serve.
    pub(crate) fn index(
        &self,
        selection: &FileSelection,
        observer: &dyn LocalReadObserver,
    ) -> Result<ScopeIndex, SymbolQueryError> {
        let mut walked = Walked::default();
        let keep = |path: &Path| ProgrammingLanguage::from_path(path).is_some() && observer.admit(path, LocalProbe::Path);
        match selection {
            FileSelection::Directory(relative) => {
                let mut directory = self.checkout.clone();
                directory.extend(relative.split('/').filter(|part| !part.is_empty()));
                if directory.is_dir() && observer.admit(&directory, LocalProbe::Listing) {
                    walk(&directory, observer, &keep, &mut walked);
                }
            }
            FileSelection::Glob { pattern, document } => {
                let invalid =
                    || SymbolQueryError::InvalidQuery { query: pattern.clone(), reason: InvalidQueryReason::InvalidPathGlob };
                let glob = GlobReference::new([pattern.as_str()]).map_err(|_| invalid())?;
                let explicit = FileReference::new(pattern.trim_start_matches('!'))
                    .is_ok_and(|reference| reference.class().kind == FileReferenceKind::ExplicitRelative);
                // An explicit relative glob is written beside the document;
                // any other spelling is relative to the checkout.
                let context = if explicit {
                    checkout_context_in(&self.checkout, document)
                } else {
                    checkout_context(&self.checkout)
                };
                for root in glob.roots(&context) {
                    if repo_relative(&self.root_identity, &root).is_none() {
                        return Err(invalid());
                    }
                    if root.is_dir() && observer.admit(&root, LocalProbe::Listing) {
                        walk(&root, observer, &|path| glob.matches(path, &context) && keep(path), &mut walked);
                    }
                }
            }
        }
        let mut index = ScopeIndex { listings: walked.listings, ..ScopeIndex::default() };
        let mut files = walked.files;
        files.sort();
        files.dedup();
        let probes = RefCell::new(Vec::new());
        for path in files {
            let Some(relative) = repo_relative(&self.root_identity, &path) else { continue };
            // A link is never followed: its target may leave the checkout.
            if std::fs::symlink_metadata(&path).is_ok_and(|metadata| metadata.file_type().is_symlink()) {
                continue;
            }
            let Ok(bytes) = std::fs::read(&path) else { continue };
            let hash = biscuit_hash::blake3_hash_bytes(&bytes);
            let (declarations, stored) = self.extract(&path, &relative, bytes, observer, &probes)?;
            match stored {
                Stored::Served => {}
                Stored::Missing => index.unstored += 1,
                Stored::Analyzed => index.analyzed += 1,
            }
            index.files.push(IndexedFile { path, hash, declarations });
        }
        index.probes = probes.into_inner();
        Ok(index)
    }

    /// The declarations of one file's bytes; empty for bytes that are not
    /// a supported source, or that have no stored rows when only stored rows
    /// may answer.
    fn extract(
        &self,
        path: &Path,
        relative: &str,
        bytes: Vec<u8>,
        observer: &dyn LocalReadObserver,
        probes: &RefCell<Vec<(PathBuf, bool)>>,
    ) -> Result<(Vec<IndexedDeclaration>, Stored), SymbolQueryError> {
        let holds_manifest = |dir: &Path| {
            let manifest = dir.join("Cargo.toml");
            if !observer.admit(&manifest, LocalProbe::Path) {
                return false;
            }
            let exists = manifest.is_file();
            probes.borrow_mut().push((manifest, exists));
            exists
        };
        let Ok(source) = SourceFile::from_historical_bytes(path.to_path_buf(), bytes, None, holds_manifest) else {
            return Ok((Vec::new(), Stored::Served));
        };
        let query = SymbolQuery::new().scopes([SymbolScope::Item, SymbolScope::Member]);
        let unavailable = || SymbolQueryError::IndexUnavailable { reason: IndexUnavailableReason::OpenFailed };
        let (result, stored) = match (&self.cache, self.policy) {
            (None, AnalysisPolicy::StoredOnly) => return Ok((Vec::new(), Stored::Missing)),
            (None, AnalysisPolicy::AnalyzeMissing) => (source.query(&query), Stored::Served),
            (Some(cache), AnalysisPolicy::AnalyzeMissing) => match cache.query(source, &query) {
                Ok(cached) if matches!(cached.lookup, CacheLookup::Miss(CacheMiss::Unavailable(_))) => {
                    return Err(unavailable());
                }
                Ok(cached) => {
                    let stored = if matches!(cached.lookup, CacheLookup::Hit) { Stored::Served } else { Stored::Analyzed };
                    (Ok(cached.result), stored)
                }
                Err(error) => (Err(error), Stored::Served),
            },
            (Some(cache), AnalysisPolicy::StoredOnly) => match cache.query_stored(&source, &query) {
                Ok(Some(result)) => (Ok(result), Stored::Served),
                Ok(None) if cache.unavailable_reason().is_some() => return Err(unavailable()),
                Ok(None) => return Ok((Vec::new(), Stored::Missing)),
                Err(error) => (Err(error), Stored::Served),
            },
        };
        let result = match result {
            Ok(result) => result,
            Err(TreeHuggerError::GrammarUnavailable { .. }) | Err(_) => return Ok((Vec::new(), Stored::Served)),
        };
        let prefix = result.name_prefix().to_owned();
        let declarations = result
            .index
            .symbols
            .into_iter()
            .map(|record| {
                let span = &record.source.declaration_span;
                let qualified_name = record.identity.qualified_name;
                IndexedDeclaration {
                    declaration: Declaration {
                        path: relative.to_owned(),
                        qualified_name: qualified_name.strip_prefix(&prefix).unwrap_or(&qualified_name).to_owned(),
                        name: record.identity.name,
                        kind: record.kind,
                        span: SourceRange {
                            line: span.start.line as usize,
                            column: span.start.column as usize,
                            end_line: span.end.line as usize,
                            end_column: span.end.column as usize,
                        },
                    },
                    exported: record.visibility.is_exported,
                    test: record.visibility.is_test,
                }
            })
            .collect();
        Ok((declarations, stored))
    }
}

/// Where one file's declarations came from.
enum Stored {
    /// Stored rows, or nothing to analyze (not a supported source, a
    /// grammar that is not built in, an uncached in-memory analysis).
    Served,
    /// Nothing is stored and [`AnalysisPolicy::StoredOnly`] may not analyze.
    Missing,
    /// Analyzed now and stored.
    Analyzed,
}

/// The analysis a stored-only symbol query found missing, to be run off
/// the request path (the editor's background worker): the same checkout,
/// selection, database, and read admission as the query that asked for it,
/// under [`AnalysisPolicy::AnalyzeMissing`].
#[derive(Clone)]
pub struct SymbolRefresh {
    key: SymbolRefreshKey,
    reads: Arc<dyn LocalReadObserver + Send + Sync>,
}

impl std::fmt::Debug for SymbolRefresh {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.debug_struct("SymbolRefresh").field("key", &self.key).finish_non_exhaustive()
    }
}

/// What two [`SymbolRefresh`]es that do the same work share: the checkout,
/// the files selected, and the database they store into.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SymbolRefreshKey {
    pub checkout: PathBuf,
    pub selection: FileSelection,
    pub database: PathBuf,
}

/// What one [`SymbolRefresh::run`] did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RefreshOutcome {
    /// Files analyzed and stored now; `0` when everything admitted was
    /// already stored (or could not be analyzed), so nothing new is visible.
    pub analyzed: usize,
    /// Stopped by its cancel flag before every admitted file was visited.
    pub canceled: bool,
    /// Every directory the refresh listed. An editor resolution that read
    /// the scope recorded the same listings, so these name it.
    pub listed: Vec<PathBuf>,
}

impl SymbolRefresh {
    pub(crate) fn new(key: SymbolRefreshKey, reads: Arc<dyn LocalReadObserver + Send + Sync>) -> Self {
        Self { key, reads }
    }

    pub fn key(&self) -> &SymbolRefreshKey {
        &self.key
    }

    /// Analyzes and stores every admitted file of the selection that has no
    /// stored analysis. Each listing and file is admitted again first, and
    /// once `cancel` is set nothing further is admitted.
    ///
    /// ## Errors
    ///
    /// As [`SymbolIndex::index`].
    pub fn run(&self, cancel: &AtomicBool) -> Result<RefreshOutcome, SymbolQueryError> {
        struct Canceling<'a> {
            reads: &'a dyn LocalReadObserver,
            cancel: &'a AtomicBool,
        }
        impl LocalReadObserver for Canceling<'_> {
            fn admit(&self, path: &Path, probe: LocalProbe) -> bool {
                !self.cancel.load(Ordering::Acquire) && self.reads.admit(path, probe)
            }
        }
        let cache = Arc::new(SymbolCache::open(self.key.database.clone()));
        let index = SymbolIndex::new(&self.key.checkout, Some(cache), AnalysisPolicy::AnalyzeMissing)
            .index(&self.key.selection, &Canceling { reads: self.reads.as_ref(), cancel })?;
        Ok(RefreshOutcome {
            analyzed: index.analyzed,
            canceled: cancel.load(Ordering::Acquire),
            listed: index.listings.into_iter().map(|(directory, _)| directory).collect(),
        })
    }
}

/// The records of `declarations` whose qualified names `query` matches, in
/// report order: qualified name, path, kind, span.
pub(crate) fn matching_records<'d>(
    declarations: impl IntoIterator<Item = &'d IndexedDeclaration>,
    query: &NameQuery,
) -> Vec<SymbolRecord> {
    let mut records: Vec<SymbolRecord> = declarations
        .into_iter()
        .filter(|declaration| query.matches(&declaration.declaration.qualified_name))
        .map(IndexedDeclaration::record)
        .collect();
    records.sort_by(|left, right| {
        (&left.qualified_name, &left.path, &left.kind, left.span).cmp(&(&right.qualified_name, &right.path, &right.kind, right.span))
    });
    records.dedup();
    records
}

/// The preferred-kind rank `get_public_symbols()` orders by: functions, then
/// structs and classes, then enums, then the rest.
fn kind_rank(kind: SymbolKindV2) -> u8 {
    match kind {
        SymbolKindV2::Function | SymbolKindV2::Method | SymbolKindV2::Constructor => 0,
        SymbolKindV2::Type | SymbolKindV2::Class => 1,
        SymbolKindV2::Enum => 2,
        _ => 3,
    }
}

/// Every spelling the authored-name rule resolves `declaration` by: its
/// short name and each `::`/`.`-bounded suffix of its qualified name.
fn spellings(declaration: &Declaration) -> BTreeSet<String> {
    let qualified = &declaration.qualified_name;
    let mut spellings = BTreeSet::from([declaration.name.clone(), qualified.clone()]);
    for (index, _) in qualified.match_indices("::").chain(qualified.match_indices('.')) {
        let separator = if qualified[index..].starts_with("::") { 2 } else { 1 };
        let suffix = &qualified[index + separator..];
        if !suffix.is_empty() {
            spellings.insert(suffix.to_owned());
        }
    }
    spellings.retain(|spelling| !spelling.is_empty() && names(declaration, spelling));
    spellings
}

/// How many distinct declarations of `candidates` each spelling resolves to.
fn spelling_counts<'d>(candidates: impl IntoIterator<Item = &'d IndexedDeclaration>) -> HashMap<String, usize> {
    let mut seen = std::collections::HashSet::new();
    let mut counts: HashMap<String, usize> = HashMap::new();
    for candidate in candidates {
        if !seen.insert(&candidate.declaration) {
            continue;
        }
        for spelling in spellings(&candidate.declaration) {
            *counts.entry(spelling).or_default() += 1;
        }
    }
    counts
}

/// The public names of `scope`'s declarations, as `get_public_symbols()`
/// returns them: for each exported non-test declaration, the shortest
/// spelling that resolves to it alone among every declaration of `scope`
/// and, when given, of the enclosing `area` (a package's names must also be
/// unique where an authored entry resolves them); a declaration with no such
/// spelling is left out. Preferred kinds first, then spelling order,
/// deduplicated, at most [`PUBLIC_SYMBOL_CAP`].
pub(crate) fn public_names<'d>(
    scope: &[&'d IndexedDeclaration],
    area: Option<&[&'d IndexedDeclaration]>,
) -> Vec<String> {
    let in_scope = spelling_counts(scope.iter().copied());
    let in_area = area.map(|area| spelling_counts(area.iter().copied()));
    let unique = |spelling: &String| {
        in_scope.get(spelling) == Some(&1) && in_area.as_ref().is_none_or(|area| area.get(spelling) == Some(&1))
    };
    let mut chosen: Vec<(u8, String)> = scope
        .iter()
        .filter(|candidate| candidate.exported && !candidate.test)
        .filter_map(|candidate| {
            let spelling = spellings(&candidate.declaration)
                .into_iter()
                .filter(|spelling| unique(spelling))
                .min_by(|left, right| left.len().cmp(&right.len()).then_with(|| left.cmp(right)))?;
            Some((kind_rank(candidate.declaration.kind), spelling))
        })
        .collect();
    chosen.sort();
    let mut seen = std::collections::HashSet::new();
    chosen
        .into_iter()
        .filter_map(|(_, spelling)| seen.insert(spelling.clone()).then_some(spelling))
        .take(PUBLIC_SYMBOL_CAP)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn declaration(qualified_name: &str, kind: SymbolKindV2, exported: bool) -> IndexedDeclaration {
        let name = qualified_name.rsplit("::").next().unwrap().to_owned();
        IndexedDeclaration {
            declaration: Declaration {
                path: "a/lib/src/lib.rs".into(),
                qualified_name: qualified_name.into(),
                name,
                kind,
                span: SourceRange { line: 1, column: 1, end_line: 1, end_column: 2 },
            },
            exported,
            test: false,
        }
    }

    #[test]
    fn a_query_splits_its_path_glob_and_rejects_empty_parts() {
        let query = NameQuery::parse("src/**#*Event").unwrap();
        assert_eq!(query.paths.as_deref(), Some("src/**"));
        assert!(query.matches("UserEvent") && query.matches("events::UserEvent") && !query.matches("userevent"));
        let reason = |text: &str| match NameQuery::parse(text) {
            Err(SymbolQueryError::InvalidQuery { reason, .. }) => reason,
            other => panic!("{text}: {other:?}"),
        };
        assert_eq!(reason(" "), InvalidQueryReason::Empty);
        assert_eq!(reason("#Name"), InvalidQueryReason::EmptyPath);
        assert_eq!(reason("src/**#"), InvalidQueryReason::EmptyName);
        assert_eq!(reason("[a"), InvalidQueryReason::InvalidNameGlob);
    }

    #[test]
    fn public_names_take_the_shortest_unique_suffix_and_prefer_functions() {
        let declarations = [
            declaration("Thing", SymbolKindV2::Type, true),
            declaration("one::run", SymbolKindV2::Function, true),
            declaration("two::run", SymbolKindV2::Function, true),
            declaration("Mode", SymbolKindV2::Enum, true),
            declaration("hidden", SymbolKindV2::Function, false),
        ];
        let scope: Vec<&IndexedDeclaration> = declarations.iter().collect();
        assert_eq!(public_names(&scope, None), ["one::run", "two::run", "Thing", "Mode"]);
    }

    #[test]
    fn a_package_name_must_also_be_unique_in_its_area() {
        let package = [declaration("Thing", SymbolKindV2::Type, true), declaration("lone", SymbolKindV2::Function, true)];
        let sibling = declaration("Thing", SymbolKindV2::Type, true);
        let mut sibling = sibling;
        sibling.declaration.path = "a/other/src/lib.rs".into();
        let scope: Vec<&IndexedDeclaration> = package.iter().collect();
        let area: Vec<&IndexedDeclaration> = package.iter().chain([&sibling]).collect();
        assert_eq!(public_names(&scope, Some(&area)), ["lone"], "an ambiguous name in the area is left out");
    }
}
