//! Indexed symbol queries over one admitted checkout: the declarations
//! behind `get_symbols`, `find_symbol`, and `get_public_symbols`.
//!
//! The index is Tree Hugger's per-file extraction behind its content-keyed
//! [`SymbolCache`], which also holds the last **publication** of each scope:
//! which analysis every file of the scope had. Two operations use it, and
//! they never share work:
//!
//! - [`SymbolIndex::refresh`] lists the scope, reads its files, analyzes what
//!   changed, and publishes the result as a whole. Nothing else in this module
//!   lists a directory or reads a source file.
//! - [`SymbolIndex::published`] answers from the last publication alone, so
//!   its answer is as old as that publication.
//!
//! Every listing and every file is put to the caller's
//! [`LocalReadObserver`] before it is listed, probed, read, or served, and a
//! [`ScopeIndex`] keeps what it used so a caller can record those
//! observations on every use of the answer. User contract:
//! `darkmatter/docs/topics/blast-radius-report.md`.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use biscuit_file::{FileReference, FileReferenceKind, FileResolutionContext, GlobReference, PathIdentity};
use serde::Serialize;
use tree_hugger::blast_radius::{LocalProbe, LocalReadObserver, LocalReadOutcome};
use tree_hugger::cache::{
    AnalysisKey, CacheLookup, CacheMiss, ScopeClaim, ScopeName, ScopePublication, StoreError, StoredScope, SymbolCache,
};
use tree_hugger::{Capability, ProgrammingLanguage, SourceFile, SymbolKindV2, SymbolQuery, SymbolScope};

use super::SourceRange;
use super::documents::{Declaration, Walked, checkout_context, checkout_context_in, kind_token, names, repo_relative, walk, without_raw};

/// The files that shape a symbol scope without being source: a `Cargo.toml`
/// decides whether a Rust file under `tests/` is test code, and a
/// `.gitignore` which files a capture lists.
const SCOPE_FILE_NAMES: &[&str] = &["Cargo.toml", ".gitignore"];

/// Whether a change to the file at `path` can change what a capture of a
/// scope holding it finds. Judged by name.
pub fn is_symbol_input(path: &Path) -> bool {
    ProgrammingLanguage::from_path(path).is_some()
        || path.file_name().is_some_and(|name| SCOPE_FILE_NAMES.iter().any(|known| name == *known))
}

/// The file extensions (lowercase, matched in any letter case) and the exact
/// file names [`is_symbol_input`] accepts, for a file watcher.
pub fn symbol_inputs() -> (Vec<&'static str>, &'static [&'static str]) {
    let extensions = ProgrammingLanguage::ALL.iter().flat_map(|language| language.extensions().iter().copied()).collect();
    (extensions, SCOPE_FILE_NAMES)
}

/// The most names `get_public_symbols()` returns.
pub const PUBLIC_SYMBOL_CAP: usize = 5_000;

/// How old a publication a command's advisory answer may come from. An
/// older one is verified again before it answers.
pub(crate) const ADVISORY_AGE: Duration = Duration::from_secs(60 * 60);

/// Whether a query may list, read, and analyze its scope.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AnalysisPolicy {
    /// Refresh the scope when the answer must be current, or when the last
    /// publication is too old for an advisory one (composition and
    /// validation).
    AnalyzeMissing,
    /// Answer from the last publication alone, whatever its age, never
    /// listing a directory or reading a source file (the editor); a scope
    /// never published answers nothing.
    StoredOnly,
}

/// How an evaluation reads the symbol index: its [`AnalysisPolicy`], and
/// the index generation its caller has published (part of every memo and
/// slot-resolution key, so a stored-only answer computed before a
/// publication is never served after it). `Default` refreshes as needed
/// at generation 0, what composition and validation use.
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
    /// The last publication alone, at the published index `generation` (the editor).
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

/// One source file an answer used.
#[derive(Debug, Clone)]
pub(crate) struct IndexedFile {
    pub(crate) path: PathBuf,
    /// The BLAKE3 of the bytes read; `None` when the declarations came from
    /// the scope's publication and the file was not read.
    pub(crate) hash: Option<[u8; 32]>,
    pub(crate) declarations: Vec<IndexedDeclaration>,
}

/// What one selection's answer used, and the declarations it found. A caller
/// that serves it again admits each file again first and records its
/// listings, files, and probes as the inputs of that use.
#[derive(Debug, Clone, Default)]
pub(crate) struct ScopeIndex {
    pub(crate) files: Vec<IndexedFile>,
    /// Each directory listed, with its entry names; or each root of the
    /// scope with `None`, when the answer came from the publication and
    /// nothing was listed.
    pub(crate) listings: Vec<(PathBuf, Option<Vec<String>>)>,
    /// Each path probed for existence and the answer (the `Cargo.toml` that
    /// decides whether a Rust file under `tests/` is test code).
    pub(crate) probes: Vec<(PathBuf, bool)>,
}

/// An answer from a scope's last publication.
#[derive(Debug, Clone)]
pub(crate) struct PublishedIndex {
    pub(crate) index: ScopeIndex,
    /// Whether the publication may stand in for a refresh: there is one, it
    /// was verified within [`ADVISORY_AGE`], and every admitted file's stored
    /// declarations were usable.
    pub(crate) fresh: bool,
}

/// What [`SymbolIndex::refresh`] captured and did.
#[derive(Debug, Clone, Default)]
pub(crate) struct Refreshed {
    /// The declarations as the files hold them now.
    pub(crate) index: ScopeIndex,
    pub(crate) outcome: RefreshOutcome,
}

/// The index of one admitted checkout.
#[derive(Debug, Clone)]
pub struct SymbolIndex {
    checkout: PathBuf,
    root_identity: PathIdentity,
    cache: Option<Arc<SymbolCache>>,
    gated: bool,
}

impl SymbolIndex {
    /// The index of `checkout` (its root) through `cache`; `None` analyzes
    /// in memory, stores nothing, and has no publications.
    ///
    /// `gated` says the observers passed to this index may refuse a file.
    /// Their captures can be partial, so those are published apart and only
    /// another gated reader, which judges every file itself, is served them.
    pub fn new(checkout: impl Into<PathBuf>, cache: Option<Arc<SymbolCache>>, gated: bool) -> Self {
        let checkout = checkout.into();
        let root_identity = PathIdentity::new(&checkout);
        Self { checkout, root_identity, cache, gated }
    }

    /// The checkout root.
    pub fn checkout(&self) -> &Path {
        &self.checkout
    }

    /// Captures `selection` as it is now and publishes it.
    ///
    /// Every listing and file is admitted through `observer` before it is
    /// listed or read; a refused file, or one in no supported language,
    /// contributes nothing. Once `cancel` is set nothing further is admitted
    /// and nothing is published. A publication that fails does not fail the
    /// capture: the index returned is current either way.
    ///
    /// ## Errors
    ///
    /// [`SymbolQueryError::InvalidQuery`] for a path glob that does not
    /// parse; [`SymbolQueryError::IndexUnavailable`] when the cache cannot
    /// serve.
    pub(crate) fn refresh(
        &self,
        selection: &FileSelection,
        observer: &dyn LocalReadObserver,
        cancel: &AtomicBool,
    ) -> Result<Refreshed, SymbolQueryError> {
        let scope = self.resolve(selection)?;
        // Taken before the walk, so a publication made while this one walks
        // supersedes it. A failure matters only if something was admitted.
        let claims = self.claim(&scope);
        let capture = Capture { observer, cancel, refused: Mutex::default() };
        let walked = self.walk(&scope, &capture);
        crate::note_work!(SymbolScopeListing, walked.listings.len());
        let mut refreshed = Refreshed {
            index: ScopeIndex {
                listings: walked.listings.into_iter().map(|(directory, names)| (directory, Some(names))).collect(),
                ..ScopeIndex::default()
            },
            outcome: RefreshOutcome { roots: scope.roots.clone(), ..RefreshOutcome::default() },
        };
        let mut files = walked.files;
        files.sort();
        files.dedup();
        let admitted = !files.is_empty();
        let claims = if admitted { claims? } else { claims.unwrap_or_default() };
        let manifests = ManifestProbes::new(&capture);
        let mut mapping = Vec::with_capacity(files.len());
        for path in files {
            if cancel.load(Ordering::Acquire) {
                break;
            }
            let Some(relative) = repo_relative(&self.root_identity, &path) else { continue };
            // A link is never followed: its target may leave the checkout.
            if std::fs::symlink_metadata(&path).is_ok_and(|metadata| metadata.file_type().is_symlink()) {
                continue;
            }
            crate::note_work!(SymbolSourceRead);
            let Ok(bytes) = std::fs::read(&path) else { continue };
            let hash = biscuit_hash::blake3_hash_bytes(&bytes);
            let extracted = self.extract(&path, &relative, bytes, &manifests)?;
            refreshed.outcome.analyzed += usize::from(extracted.analyzed);
            mapping.extend(extracted.analysis.map(|analysis| (path.clone(), analysis)));
            refreshed.index.files.push(IndexedFile { path, hash: Some(hash), declarations: extracted.declarations });
        }
        refreshed.index.probes = manifests.into_probes();
        // Read after the last admission: a capture that was not canceled by
        // now was refused only what the caller's observer refused.
        refreshed.outcome.canceled = cancel.load(Ordering::Acquire);
        let refused = capture.refused.into_inner().unwrap_or_else(PoisonError::into_inner);
        if !refreshed.outcome.canceled {
            let published = self.publish(&scope, &claims, mapping, &refused, admitted, refreshed.outcome.analyzed > 0);
            refreshed.outcome.published = published.changed;
            refreshed.outcome.unstored = published.unstored;
        }
        refreshed.outcome.refused = refused.into_paths();
        Ok(refreshed)
    }

    /// Publishes a finished capture.
    fn publish(
        &self,
        scope: &Scope,
        claims: &Claims,
        mut mapping: Vec<(PathBuf, AnalysisKey)>,
        refused: &Refused,
        admitted: bool,
        analyzed: bool,
    ) -> Publish {
        let mut published = Publish::default();
        let Some(cache) = &self.cache else { return published };
        let partial = !refused.is_empty();
        // Nothing admitted proves an empty scope only when nothing was
        // refused either, and is worth storing only to replace an inventory.
        if !admitted && (partial || !claims.replace_something()) {
            return published;
        }
        if partial {
            let carried = match self.last_publication(cache, scope) {
                Ok(previous) => previous.into_iter().flat_map(|stored| stored.files),
                Err(error) => {
                    tracing::debug!(%error, "the symbol index's previous publication could not be read");
                    published.unstored = true;
                    return published;
                }
            };
            mapping.extend(carried.filter(|file| refused.covers(&file.path)).map(|file| (file.path, file.analysis)));
        }
        // A gated reader takes the newer of the two publications and, within
        // one second, the restricted one, so a capture that finds nothing
        // refused any more replaces that one too.
        let restricted = claims.restricted.as_ref().filter(|claim| partial || claim.generation() > 0);
        let complete = claims.complete.as_ref().filter(|_| !partial);
        for claim in complete.into_iter().chain(restricted) {
            published.changed |= match cache.publish_scope(claim, mapping.clone()) {
                Ok(ScopePublication::Published { .. } | ScopePublication::Superseded) => true,
                // Same files, but rows that were damaged or too narrow to
                // serve have been written again.
                Ok(ScopePublication::Unchanged { .. }) => analyzed,
                Ok(ScopePublication::Incomplete { missing }) => {
                    tracing::debug!(missing, "the symbol index was not published: analyses could not be stored");
                    published.unstored = true;
                    false
                }
                Err(error) => {
                    tracing::debug!(%error, "the symbol index was not published");
                    published.unstored = true;
                    false
                }
            };
        }
        published
    }

    /// The answer of `selection`'s last publication: nothing is listed and no
    /// source file is read. A file `observer` refuses, or whose stored
    /// declarations cannot be used, contributes nothing.
    ///
    /// ## Errors
    ///
    /// As [`refresh`](Self::refresh).
    pub(crate) fn published(
        &self,
        selection: &FileSelection,
        observer: &dyn LocalReadObserver,
    ) -> Result<PublishedIndex, SymbolQueryError> {
        let scope = self.resolve(selection)?;
        let mut index = ScopeIndex {
            listings: scope.roots.iter().map(|root| (root.clone(), None)).collect(),
            ..ScopeIndex::default()
        };
        let stored = match &self.cache {
            Some(cache) => self.last_publication(cache, &scope).map_err(|_| open_failed())?,
            None => None,
        };
        let Some(stored) = stored else { return Ok(PublishedIndex { index, fresh: false }) };
        let mut fresh = stored.verified_within(ADVISORY_AGE);
        let manifests = ManifestProbes::new(observer);
        for file in stored.files {
            let Some(relative) = repo_relative(&self.root_identity, &file.path) else { continue };
            if !observer.admit(&file.path, LocalProbe::Path) {
                continue;
            }
            let test_file = file.is_test_file(|directory| manifests.hold(directory));
            let Ok(records) = file.declarations else {
                fresh = false;
                continue;
            };
            let declarations = records
                .into_iter()
                .map(|record| {
                    let mut declaration = indexed(record, &relative, "");
                    declaration.test |= test_file;
                    declaration
                })
                .collect();
            index.files.push(IndexedFile { path: file.path, hash: None, declarations });
        }
        index.files.sort_by(|left, right| left.path.cmp(&right.path));
        index.probes = manifests.into_probes();
        Ok(PublishedIndex { index, fresh })
    }

    /// The publication a reader of `scope` is served: the complete one, or
    /// for a gated reader the more recently verified of it and the
    /// restricted one.
    fn last_publication(&self, cache: &SymbolCache, scope: &Scope) -> Result<Option<StoredScope>, StoreError> {
        let query = declarations_query();
        let complete = cache.stored_scope(&scope.name(false), &query)?;
        if !self.gated {
            return Ok(complete);
        }
        let restricted = cache.stored_scope(&scope.name(true), &query)?;
        Ok(match (complete, restricted) {
            (Some(complete), Some(restricted)) if complete.verified_at > restricted.verified_at => Some(complete),
            (complete, restricted) => restricted.or(complete),
        })
    }

    fn claim(&self, scope: &Scope) -> Result<Claims, SymbolQueryError> {
        let Some(cache) = &self.cache else { return Ok(Claims::default()) };
        let begin = |restricted| cache.begin_scope(scope.name(restricted)).map_err(|_| open_failed());
        Ok(Claims { complete: Some(begin(false)?), restricted: if self.gated { Some(begin(true)?) } else { None } })
    }

    /// Where `selection` is and what its publications are named. Judges the
    /// glob's spelling; lists nothing.
    fn resolve(&self, selection: &FileSelection) -> Result<Scope, SymbolQueryError> {
        match selection {
            FileSelection::Directory(relative) => {
                let mut directory = self.checkout.clone();
                directory.extend(relative.split('/').filter(|part| !part.is_empty()));
                Ok(Scope { roots: vec![directory.clone()], glob: None, root: directory, selector: Vec::new() })
            }
            FileSelection::Glob { pattern, document } => {
                let invalid =
                    || SymbolQueryError::InvalidQuery { query: pattern.clone(), reason: InvalidQueryReason::InvalidPathGlob };
                let glob = GlobReference::new([pattern.as_str()]).map_err(|_| invalid())?;
                let explicit = FileReference::new(pattern.trim_start_matches('!'))
                    .is_ok_and(|reference| reference.class().kind == FileReferenceKind::ExplicitRelative);
                // An explicit relative glob is written beside the document;
                // any other spelling is relative to the checkout.
                let (context, base) = if explicit {
                    let base = repo_relative(&self.root_identity, document)
                        .unwrap_or_else(|| document.to_string_lossy().into_owned());
                    (checkout_context_in(&self.checkout, document), base)
                } else {
                    (checkout_context(&self.checkout), String::new())
                };
                let roots = glob.roots(&context);
                if roots.iter().any(|root| repo_relative(&self.root_identity, root).is_none()) {
                    return Err(invalid());
                }
                Ok(Scope {
                    roots,
                    glob: Some((glob, context)),
                    root: self.checkout.clone(),
                    selector: vec!["glob".to_owned(), base, pattern.clone()],
                })
            }
        }
    }

    fn walk(&self, scope: &Scope, observer: &dyn LocalReadObserver) -> Walked {
        let mut walked = Walked::default();
        let keep = |path: &Path| {
            ProgrammingLanguage::from_path(path).is_some()
                && scope.glob.as_ref().is_none_or(|(glob, context)| glob.matches(path, context))
                && observer.admit(path, LocalProbe::Path)
        };
        for root in &scope.roots {
            if root.is_dir() && observer.admit(root, LocalProbe::Listing) {
                walk(root, observer, &keep, &mut walked);
            }
        }
        walked
    }

    /// The declarations of one file's bytes; empty for bytes that are not a
    /// supported source.
    fn extract(
        &self,
        path: &Path,
        relative: &str,
        bytes: Vec<u8>,
        manifests: &ManifestProbes<'_>,
    ) -> Result<Extracted, SymbolQueryError> {
        let Ok(source) =
            SourceFile::from_historical_bytes(path.to_path_buf(), bytes, None, |directory| manifests.hold(directory))
        else {
            return Ok(Extracted::default());
        };
        let query = declarations_query();
        let (result, analysis, analyzed) = match &self.cache {
            None => match source.query(&query) {
                Ok(result) => (result, None, false),
                Err(_) => return Ok(Extracted::default()),
            },
            Some(cache) => match cache.query(source, &query) {
                Ok(cached) if matches!(cached.lookup, CacheLookup::Miss(CacheMiss::Unavailable(_))) => {
                    return Err(open_failed());
                }
                Ok(cached) => {
                    let analyzed = !matches!(cached.lookup, CacheLookup::Hit);
                    (cached.result, Some(cached.analysis), analyzed)
                }
                Err(_) => return Ok(Extracted::default()),
            },
        };
        let prefix = result.name_prefix().to_owned();
        let declarations = result.index.symbols.into_iter().map(|record| indexed(record, relative, &prefix)).collect();
        Ok(Extracted { declarations, analysis, analyzed })
    }
}

/// What every capture analyzes and every publication is read for. The flags
/// say which declarations the source itself marks as tests.
fn declarations_query() -> SymbolQuery {
    SymbolQuery::new().scopes([SymbolScope::Item, SymbolScope::Member]).capabilities([Capability::Flags])
}

fn open_failed() -> SymbolQueryError {
    SymbolQueryError::IndexUnavailable { reason: IndexUnavailableReason::OpenFailed }
}

/// Tree Hugger's `record` of the file at `relative`, without the `prefix` its
/// qualified name carries.
fn indexed(record: tree_hugger::SymbolRecord, relative: &str, prefix: &str) -> IndexedDeclaration {
    let span = &record.source.declaration_span;
    let qualified_name = record.identity.qualified_name;
    IndexedDeclaration {
        declaration: Declaration {
            path: relative.to_owned(),
            qualified_name: qualified_name.strip_prefix(prefix).unwrap_or(&qualified_name).to_owned(),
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
}

/// A [`FileSelection`] resolved in its checkout.
struct Scope {
    /// The directories a capture walks.
    roots: Vec<PathBuf>,
    /// Which files below the roots are selected; `None` for all of them.
    glob: Option<(GlobReference, FileResolutionContext)>,
    root: PathBuf,
    /// The parts that, with `root`, identify the selection; empty for a
    /// directory.
    selector: Vec<String>,
}

impl Scope {
    /// The publication's name. A `restricted` one may lack files that were
    /// refused to the process that captured it.
    fn name(&self, restricted: bool) -> ScopeName {
        let mut parts = self.selector.clone();
        if restricted {
            parts.push("restricted".to_owned());
        }
        let selector = if parts.is_empty() { String::new() } else { serde_json::json!(parts).to_string() };
        ScopeName::selected(&self.root, selector)
    }
}

#[derive(Default)]
struct Claims {
    complete: Option<ScopeClaim>,
    restricted: Option<ScopeClaim>,
}

impl Claims {
    fn replace_something(&self) -> bool {
        self.complete.iter().chain(&self.restricted).any(|claim| claim.generation() > 0)
    }
}

/// What storing a finished capture did.
#[derive(Default)]
struct Publish {
    /// A reader of the scope may now see something else than before.
    changed: bool,
    /// Something could not be stored.
    unstored: bool,
}

#[derive(Default)]
struct Extracted {
    declarations: Vec<IndexedDeclaration>,
    /// `None` when nothing was stored: no cache, or not a file that can be
    /// analyzed.
    analysis: Option<AnalysisKey>,
    /// Analyzed now rather than answered from stored rows.
    analyzed: bool,
}

/// A refresh's reads: refuses everything once canceled, and keeps what the
/// caller's observer refused.
struct Capture<'a> {
    observer: &'a dyn LocalReadObserver,
    cancel: &'a AtomicBool,
    /// Locked only because an observer must be shareable; one walk uses it.
    refused: Mutex<Refused>,
}

impl LocalReadObserver for Capture<'_> {
    fn admit(&self, path: &Path, probe: LocalProbe) -> bool {
        if self.cancel.load(Ordering::Acquire) {
            return false;
        }
        let admitted = self.observer.admit(path, probe);
        if !admitted {
            let mut refused = self.refused.lock().unwrap_or_else(PoisonError::into_inner);
            match probe {
                LocalProbe::Listing => refused.directories.push(path.to_path_buf()),
                // A refused manifest only leaves a test file unrecognized.
                _ if ProgrammingLanguage::from_path(path).is_some() => {
                    refused.files.insert(path.to_path_buf());
                }
                _ => {}
            }
        }
        admitted
    }

    fn observe(&self, path: &Path, outcome: LocalReadOutcome<'_>) {
        self.observer.observe(path, outcome);
    }
}

#[derive(Default)]
struct Refused {
    files: BTreeSet<PathBuf>,
    directories: Vec<PathBuf>,
}

impl Refused {
    fn is_empty(&self) -> bool {
        self.files.is_empty() && self.directories.is_empty()
    }

    fn covers(&self, path: &Path) -> bool {
        self.files.contains(path) || self.directories.iter().any(|directory| path.starts_with(directory))
    }

    fn into_paths(self) -> Vec<PathBuf> {
        self.directories.into_iter().chain(self.files).collect()
    }
}

/// Which directories hold a `Cargo.toml`, each admitted and probed once.
struct ManifestProbes<'a> {
    observer: &'a dyn LocalReadObserver,
    /// By directory; `None` when the probe was refused.
    known: RefCell<BTreeMap<PathBuf, Option<bool>>>,
}

impl<'a> ManifestProbes<'a> {
    fn new(observer: &'a dyn LocalReadObserver) -> Self {
        Self { observer, known: RefCell::default() }
    }

    fn hold(&self, directory: &Path) -> bool {
        if let Some(known) = self.known.borrow().get(directory) {
            return known.unwrap_or(false);
        }
        let manifest = directory.join("Cargo.toml");
        let answer = self.observer.admit(&manifest, LocalProbe::Path).then(|| manifest.is_file());
        self.known.borrow_mut().insert(directory.to_path_buf(), answer);
        answer.unwrap_or(false)
    }

    fn into_probes(self) -> Vec<(PathBuf, bool)> {
        let known = self.known.into_inner();
        known.into_iter().filter_map(|(directory, answer)| Some((directory.join("Cargo.toml"), answer?))).collect()
    }
}

/// The capture a stored-only symbol query asks for, to be run off the
/// request path (the editor's background worker): the same checkout,
/// selection, database, and read admission as the query that asked for it.
#[derive(Clone)]
pub struct SymbolRefresh {
    key: SymbolRefreshKey,
    reads: Arc<dyn LocalReadObserver + Send + Sync>,
    gated: bool,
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
    /// Files analyzed and stored now; `0` when every admitted file was
    /// already stored or could not be analyzed. Says nothing about whether an
    /// answer changed: a deletion analyzes nothing. Use
    /// [`published`](Self::published).
    pub analyzed: usize,
    /// Stopped by its cancel flag, so nothing was published.
    pub canceled: bool,
    /// A later answer from the publication may differ from an earlier one:
    /// this was the first publication, the scope's files or their contents
    /// changed, or another process published meanwhile. `false` when the
    /// publication was confirmed unchanged or nothing could be published.
    pub published: bool,
    /// The capture finished but could not be stored (in whole or in part), so
    /// the publication may not hold what it found.
    pub unstored: bool,
    /// The directories and source files the read admission refused.
    pub refused: Vec<PathBuf>,
    /// The directories the scope is rooted at. An answer from the publication
    /// recorded a listing of each, so these name it.
    pub roots: Vec<PathBuf>,
}

impl SymbolRefresh {
    /// `gated` as in [`SymbolIndex::new`].
    pub(crate) fn new(key: SymbolRefreshKey, reads: Arc<dyn LocalReadObserver + Send + Sync>, gated: bool) -> Self {
        Self { key, reads, gated }
    }

    pub fn key(&self) -> &SymbolRefreshKey {
        &self.key
    }

    /// The directories a capture would walk; empty for an invalid glob.
    /// Lists nothing.
    pub fn roots(&self) -> Vec<PathBuf> {
        SymbolIndex::new(&self.key.checkout, None, self.gated)
            .resolve(&self.key.selection)
            .map(|scope| scope.roots)
            .unwrap_or_default()
    }

    /// Whether this refresh would read any of `refused`, the paths another
    /// refresh of the same key reported in
    /// [`RefreshOutcome::refused`]. Its capture then holds declarations the
    /// other's cannot.
    pub fn admits_any(&self, refused: &[PathBuf]) -> bool {
        refused.iter().any(|path| {
            let probe = if path.is_dir() { LocalProbe::Listing } else { LocalProbe::Path };
            self.reads.admit(path, probe)
        })
    }

    /// Captures the selection as it is now and publishes it. Each listing and
    /// file is admitted again first, and once `cancel` is set nothing further
    /// is admitted.
    ///
    /// ## Errors
    ///
    /// [`SymbolQueryError`] when the selection's glob is invalid or the
    /// database cannot serve.
    pub fn run(&self, cancel: &AtomicBool) -> Result<RefreshOutcome, SymbolQueryError> {
        let cache = Arc::new(SymbolCache::open(self.key.database.clone()));
        SymbolIndex::new(&self.key.checkout, Some(cache), self.gated)
            .refresh(&self.key.selection, self.reads.as_ref(), cancel)
            .map(|refreshed| refreshed.outcome)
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
/// short name and each `::`/`.`-bounded suffix of its qualified name, without
/// `r#`, whose `#` an entry would read as a path's.
fn spellings(declaration: &Declaration) -> BTreeSet<String> {
    let qualified = &without_raw(&declaration.qualified_name);
    let mut spellings = BTreeSet::from([without_raw(&declaration.name).into_owned(), qualified.to_string()]);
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

/// The names that could belong to another declaration through the module its
/// file is, without working out which file each module mounts: a spelling
/// `api::run` may also name the `run` of `api.rs` when some `mod api;` and
/// some file-level `run` both exist.
struct ModuleNames {
    /// Names of modules that hold nothing in their own file, so whose `mod`
    /// item may mount another.
    mounts: std::collections::HashSet<String>,
    /// Every Rust declaration's complete in-file name.
    in_file: std::collections::HashSet<String>,
}

impl ModuleNames {
    fn of(declarations: &[&IndexedDeclaration]) -> Self {
        let rust = || {
            declarations
                .iter()
                .map(|indexed| &indexed.declaration)
                .filter(|declaration| ProgrammingLanguage::from_path(Path::new(&declaration.path)) == Some(ProgrammingLanguage::Rust))
        };
        let holders: std::collections::HashSet<(&str, &str)> = rust()
            .filter_map(|declaration| Some((declaration.path.as_str(), declaration.qualified_name.rsplit_once("::")?.0)))
            .collect();
        Self {
            mounts: rust()
                .filter(|module| module.kind == SymbolKindV2::Module)
                .filter(|module| !holders.contains(&(module.path.as_str(), module.qualified_name.as_str())))
                .map(|module| without_raw(&module.name).into_owned())
                .collect(),
            in_file: rust().map(|declaration| without_raw(&declaration.qualified_name).into_owned()).collect(),
        }
    }

    fn may_also_name(&self, spelling: &str) -> bool {
        spelling.match_indices("::").any(|(at, separator)| {
            let module = spelling[..at].rsplit("::").next().unwrap_or_default();
            self.mounts.contains(module) && self.in_file.contains(&spelling[at + separator.len()..])
        })
    }
}

/// The public names of `scope`'s declarations, as `get_public_symbols()`
/// returns them: for each exported non-test declaration, the shortest
/// spelling that resolves to it alone among every declaration of `scope`
/// and, when given, of the enclosing `area` (a package's names must also be
/// unique where an authored entry resolves them), and that names no other
/// through its module ([`ModuleNames`]); a declaration with no such spelling
/// is left out. Preferred kinds first, then spelling order,
/// deduplicated, at most [`PUBLIC_SYMBOL_CAP`].
pub(crate) fn public_names<'d>(
    scope: &[&'d IndexedDeclaration],
    area: Option<&[&'d IndexedDeclaration]>,
) -> Vec<String> {
    let in_scope = spelling_counts(scope.iter().copied());
    let in_area = area.map(|area| spelling_counts(area.iter().copied()));
    let modules = ModuleNames::of(area.unwrap_or(scope));
    let unique = |spelling: &String| {
        !modules.may_also_name(spelling)
            && in_scope.get(spelling) == Some(&1) && in_area.as_ref().is_none_or(|area| area.get(spelling) == Some(&1))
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
    fn public_names_leave_out_a_spelling_another_module_file_may_answer() {
        let at = |path: &str, qualified_name: &str, kind| {
            let mut indexed = declaration(qualified_name, kind, true);
            indexed.declaration.path = path.into();
            indexed
        };
        let function = SymbolKindV2::Function;
        let declarations = [
            // `api::run` is written in `lib.rs` and is also `api.rs`'s `run`.
            at("a/lib/src/lib.rs", "api::run", function),
            at("a/cli/src/main.rs", "api", SymbolKindV2::Module),
            at("a/cli/src/api.rs", "run", function),
            // `title` is no module's, and `inline` holds its items itself.
            at("a/lib/src/lib.rs", "Event::title", SymbolKindV2::Method),
            at("a/lib/src/lib.rs", "inline", SymbolKindV2::Module),
            at("a/lib/src/lib.rs", "inline::title", function),
            at("a/lib/src/lib.rs", "title", function),
            at("a/lib/src/lib.rs", "r#type", function),
        ];
        let area: Vec<&IndexedDeclaration> = declarations.iter().collect();
        let names = public_names(&area[..1], Some(&area));
        assert!(names.is_empty(), "{names:?}");
        assert_eq!(public_names(&area[3..], Some(&area)), ["Event::title", "inline::title", "type", "inline"]);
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
