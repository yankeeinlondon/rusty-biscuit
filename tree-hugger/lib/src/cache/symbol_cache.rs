//! The persistent symbol cache: content-addressed analyses in the Tree
//! Hugger database, read section by section and rebound to the caller's
//! path. `docs/cache-design.md` describes the design and the lookup outcomes.

use std::collections::{BTreeSet, HashMap};
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use tree_sitter::Language;

use super::sections::{self, DecodedSections, implied_sections};
use super::storage::{Binding, LinkTable, Locator, SECTION_WIRE_VERSION, comparison, record_locator};
use super::store::{
    AnalysisKey, Coverage, Projection, ProjectionRepair, ReadAnalysis, RepairOutcome, SectionKind, Store, StoreError,
    WriteBundle, WriteOutcome,
};
use super::stored_evidence::{LineStarts, StoredEvidence, validate_evidence, validate_imports};
use super::stored_reexports::validate_reexports;
use super::{CacheError, PassFingerprint, canonical_digest};
use crate::analysis::coverage::{add_record_passes, project, record_passes_suffice};
use crate::error::TreeHuggerError;
use crate::file::query::{Capability, SymbolQuery, SymbolQueryResult};
use crate::file::source_file::SourceFile;
use crate::queries::{QueryKind, resolve_query_text};
use crate::rule_registry::RuleRegistry;
use crate::shared::{FileSymbolIndex, ProgrammingLanguage, SchemaVersion, SymbolId, SymbolRecord, SymbolScope};

/// The queries whose text decides a file's records, imports and references.
const RECORD_QUERIES: [QueryKind; 3] = [QueryKind::Locals, QueryKind::Imports, QueryKind::References];
/// The queries whose text decides only its diagnostics.
const DIAGNOSTIC_QUERIES: [QueryKind; 2] = [QueryKind::Lint, QueryKind::Comments];

/// How many writes a query attempts when concurrent writers keep the stored
/// coverage incomparable with its own.
const WRITE_ATTEMPTS: u32 = 3;

/// Reused analyses whose last use is recorded in one batch.
const TOUCH_BATCH: usize = 256;

/// Everything besides a file's text that decides its cached analysis: the
/// language, the grammar's identity and the effective text of each query.
///
/// The query text is an input rather than read at hashing time so that a test
/// can change one query's text and observe the entry stop matching.
#[derive(Debug, Clone)]
pub struct FingerprintInputs {
    language: ProgrammingLanguage,
    grammar_id: &'static str,
    grammar_identity: String,
    query_texts: Vec<(QueryKind, String)>,
}

impl FingerprintInputs {
    /// The shipped inputs for `language` with the grammar it uses for `path`.
    ///
    /// ## Errors
    ///
    /// Returns an error when a query's inherited text cannot be resolved.
    pub fn shipped(language: ProgrammingLanguage, path: &Path) -> Result<Self, TreeHuggerError> {
        let (grammar, grammar_id) = language
            .grammar_for_path(path)
            .map_err(|source| TreeHuggerError::GrammarUnavailable { path: path.to_path_buf(), source })?;
        let query_texts = RECORD_QUERIES
            .iter()
            .chain(&DIAGNOSTIC_QUERIES)
            .map(|&kind| Ok((kind, resolve_query_text(language, kind)?)))
            .collect::<Result<_, TreeHuggerError>>()?;
        Ok(Self {
            language,
            grammar_id,
            grammar_identity: grammar_identity(&grammar),
            query_texts,
        })
    }

    /// Replaces the text of the `kind` query.
    pub fn with_query_text(mut self, kind: QueryKind, text: impl Into<String>) -> Self {
        let text = text.into();
        match self.query_texts.iter_mut().find(|(existing, _)| *existing == kind) {
            Some(slot) => slot.1 = text,
            None => self.query_texts.push((kind, text)),
        }
        self
    }

    /// The inputs of the records, imports, exports and every pass but
    /// diagnostics: schema, implementation revision, grammar and the
    /// definition, import and reference queries.
    pub fn records_fingerprint(&self) -> PassFingerprint {
        PassFingerprint {
            schema_version: SchemaVersion::CURRENT,
            tree_hugger_version: implementation_version(),
            grammar_version: self.grammar_identity.clone(),
            grammar_id: self.grammar_id.to_string(),
            query_hash: self.query_digest(&RECORD_QUERIES),
            rule_metadata_hash: String::new(),
            enabled_rules_hash: String::new(),
            config_hash: String::new(),
            external_tool_version: None,
        }
    }

    /// The additional inputs of the diagnostics pass: the lint and comment
    /// queries, the built-in rules and whether experimental semantic rules
    /// run.
    pub fn diagnostics_fingerprint(&self, experimental_semantics: bool) -> PassFingerprint {
        PassFingerprint {
            query_hash: self.query_digest(&DIAGNOSTIC_QUERIES),
            rule_metadata_hash: rule_metadata_digest().to_string(),
            config_hash: format!("experimental_semantics={experimental_semantics}"),
            ..self.records_fingerprint()
        }
    }

    fn query_digest(&self, kinds: &[QueryKind]) -> String {
        let mut fields = vec![self.language.query_name().to_string()];
        for kind in kinds {
            let text = self
                .query_texts
                .iter()
                .find(|(existing, _)| existing == kind)
                .map_or("", |(_, text)| text.as_str());
            fields.push(kind.to_string());
            fields.push(text.to_string());
        }
        canonical_digest(&fields.iter().map(String::as_str).collect::<Vec<_>>())
    }
}

/// The crate version and extractor revision. A change to Rust extraction code
/// that changes records must bump `EXTRACTOR_REVISION`: query text alone
/// cannot detect it.
fn implementation_version() -> String {
    format!(
        "{}+rev.{}",
        env!("CARGO_PKG_VERSION"),
        crate::file::EXTRACTOR_REVISION
    )
}

/// What the compiled grammar reports about itself: its name and version
/// (when the grammar declares them), ABI and table sizes.
fn grammar_identity(grammar: &Language) -> String {
    let version = grammar.metadata().map_or_else(
        || "unversioned".to_string(),
        |metadata| {
            format!(
                "{}.{}.{}",
                metadata.major_version, metadata.minor_version, metadata.patch_version
            )
        },
    );
    format!(
        "name={};version={version};abi={};kinds={};fields={};states={}",
        grammar.name().unwrap_or("unnamed"),
        grammar.abi_version(),
        grammar.node_kind_count(),
        grammar.field_count(),
        grammar.parse_state_count()
    )
}

/// A digest of every built-in rule's metadata that reaches a diagnostic.
fn rule_metadata_digest() -> &'static str {
    static DIGEST: OnceLock<String> = OnceLock::new();
    DIGEST.get_or_init(|| {
        let registry = RuleRegistry::new();
        let mut ids: Vec<&String> = registry.rule_ids().collect();
        ids.sort();
        let fields: Vec<String> = ids
            .into_iter()
            .filter_map(|id| registry.get(id))
            .map(|rule| {
                format!(
                    "{}|{}|{:?}|{:?}|{:?}|{:?}|{}|{}",
                    rule.id,
                    rule.version,
                    rule.category,
                    rule.default_severity,
                    rule.confidence,
                    rule.languages,
                    rule.enabled_by_default,
                    rule.requires_experimental_semantics
                )
            })
            .collect();
        canonical_digest(&fields.iter().map(String::as_str).collect::<Vec<_>>())
    })
}

/// How a [`SymbolCache::query`] used the stored analysis.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CacheLookup {
    /// The stored analysis held every requested kind and capability: nothing
    /// was parsed or analyzed.
    Hit,
    /// The stored analysis held every requested kind but not every
    /// capability; the missing ones were computed and the analysis stored
    /// again with both. `parsed` is whether that needed the file to be parsed
    /// (only the docs pass, semantics over stored occurrences and, for an
    /// analysis of every kind outside Rust and Swift, containment work from
    /// the stored records alone).
    WidenedCapabilities { parsed: bool },
    /// The stored analysis lacked a requested kind; the file was analyzed
    /// once for the union of stored and requested kinds and capabilities, and
    /// the analysis stored again.
    WidenedKinds,
    /// No usable stored analysis; the query was computed and its result
    /// stored.
    Miss(CacheMiss),
}

/// Why the stored analysis could not be used. Never an empty result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CacheMiss {
    /// No analysis is stored for these bytes and inputs.
    Absent,
    /// The database cannot serve (unopenable, foreign, of an unknown layout,
    /// corrupt or locked past its timeout); analysis runs in memory.
    Unavailable(String),
    /// A section is damaged: a checksum or length mismatch, a value that
    /// does not decode, or trailing bytes. The text names the failure.
    Malformed(String),
    /// A well-formed section made for other inputs (a section wire version).
    Mismatched(&'static str),
    /// Well-formed sections whose contents disagree with their coverage,
    /// their source or each other.
    Inconsistent(&'static str),
}

impl fmt::Display for CacheMiss {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Absent => formatter.write_str("no stored analysis"),
            Self::Unavailable(reason) => write!(formatter, "uncached fallback: {reason}"),
            Self::Malformed(error) => write!(formatter, "malformed stored analysis: {error}"),
            Self::Mismatched(field) => write!(formatter, "stored analysis for a different {field}"),
            Self::Inconsistent(what) => write!(formatter, "inconsistent stored analysis: {what}"),
        }
    }
}

/// The result of a cached query and how the cache was used.
#[derive(Debug)]
pub struct CachedQueryResult {
    /// Exactly what an uncached [`SourceFile::query`] returns.
    pub result: SymbolQueryResult,
    pub lookup: CacheLookup,
    /// Why storing the analysis failed, if it did. The result is complete
    /// either way.
    pub write_error: Option<CacheError>,
}

/// Optional reuse of analyses across runs, backed by the Tree Hugger
/// database.
///
/// An analysis is addressed by content: the source bytes, the language and
/// whether it was forced, the [records fingerprint](FingerprintInputs::records_fingerprint)
/// and the path facts extraction reads (an ECMAScript module extension). The
/// path itself is not an input: the same bytes at another path or in another
/// checkout reuse one analysis, rebound to the caller's path on read. The
/// stored coverage records the kinds and capabilities it holds, so a narrower
/// query is served from a wider analysis and a wider query widens it.
///
/// The database opens on first use. A database that cannot serve makes every
/// query an in-memory analysis ([`CacheMiss::Unavailable`]), never an error.
///
/// ## Examples
///
/// ```no_run
/// use tree_hugger::cache::SymbolCache;
/// use tree_hugger::{SourceFile, SymbolQuery};
///
/// let cache = SymbolCache::configured()?;
/// let cached = cache.query(SourceFile::read("src/lib.rs")?, &SymbolQuery::new())?;
/// println!("{} records ({:?})", cached.result.index.symbols.len(), cached.lookup);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug)]
pub struct SymbolCache {
    path: PathBuf,
    store: OnceLock<Result<Store, StoreError>>,
    query_text_overrides: Vec<(ProgrammingLanguage, QueryKind, String)>,
    fingerprints: Mutex<HashMap<(ProgrammingLanguage, &'static str), Arc<Fingerprints>>>,
    /// Reused analyses whose last use is not yet recorded.
    touches: Mutex<Vec<AnalysisKey>>,
    /// The first reason the database could not serve, kept for callers whose
    /// lookups run inside a library entry point.
    unavailable: OnceLock<String>,
}

#[derive(Debug)]
struct Fingerprints {
    records: String,
    /// Indexed by whether experimental semantic rules run.
    diagnostics: [String; 2],
}

impl SymbolCache {
    /// A cache backed by the database at `path`, opened (and created when
    /// absent) on first use.
    pub fn open(path: PathBuf) -> Self {
        Self {
            path,
            store: OnceLock::new(),
            query_text_overrides: Vec::new(),
            fingerprints: Mutex::new(HashMap::new()),
            touches: Mutex::new(Vec::new()),
            unavailable: OnceLock::new(),
        }
    }

    /// A cache backed by the [configured database](super::database::configured_db_path).
    ///
    /// ## Errors
    ///
    /// As [`configured_db_path`](super::database::configured_db_path).
    pub fn configured() -> Result<Self, CacheError> {
        Ok(Self::open(super::database::configured_db_path()?))
    }

    /// A cache backed by the database [`configured_db_path_from`] selects
    /// for captured inputs, the same rule [`configured`](Self::configured)
    /// applies to the process.
    ///
    /// [`configured_db_path_from`]: super::database::configured_db_path_from
    ///
    /// ## Errors
    ///
    /// As [`configured_db_path_from`].
    pub fn configured_from(
        variable: Option<std::ffi::OsString>,
        current_dir: Option<&Path>,
        home: Option<&Path>,
    ) -> Result<Self, CacheError> {
        Ok(Self::open(super::database::configured_db_path_from(variable, current_dir, home)?))
    }

    /// The database path this cache uses.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The reason of the first lookup the database could not serve
    /// ([`CacheMiss::Unavailable`]), across every query and stored-index
    /// lookup made through this cache, including those a library entry point
    /// such as [`blast_radius`](crate::blast_radius) makes internally. `None`
    /// when no lookup was attempted or every one reached the database.
    pub fn unavailable_reason(&self) -> Option<&str> {
        self.unavailable.get().map(String::as_str)
    }

    fn note_unavailable(&self, reason: &str) {
        let _ = self.unavailable.get_or_init(|| reason.to_owned());
    }

    /// Fingerprints `language`'s `kind` query as `text` instead of the
    /// shipped text. Analysis still runs the shipped queries.
    pub fn with_query_text(
        mut self,
        language: ProgrammingLanguage,
        kind: QueryKind,
        text: impl Into<String>,
    ) -> Self {
        self.query_text_overrides.push((language, kind, text.into()));
        self
    }

    /// The analysis key of `source`, as lowercase hex.
    ///
    /// ## Errors
    ///
    /// As [`FingerprintInputs::shipped`].
    pub fn key(&self, source: &SourceFile) -> Result<String, TreeHuggerError> {
        Ok(self.analysis_key(source)?.to_hex())
    }

    pub(crate) fn analysis_key(&self, source: &SourceFile) -> Result<AnalysisKey, TreeHuggerError> {
        Ok(analysis_key(source, &self.fingerprints(source)?.records))
    }

    /// Runs `query` over `source`, from the stored analysis when it covers
    /// the query, and stores what was computed.
    ///
    /// The file is parsed only when the stored analysis lacks a requested
    /// kind, or a requested capability that needs the syntax tree, or when a
    /// served analysis has an untrusted name index and a section it would be
    /// rebuilt from is damaged; the bytes parsed are the bytes `source`
    /// hashed for the key.
    ///
    /// ## Errors
    ///
    /// Returns the errors of [`SourceFile::query`]. Cache failures are not
    /// errors: an unusable analysis is a [`CacheLookup::Miss`] and a failed
    /// write is [`CachedQueryResult::write_error`].
    pub fn query(
        &self,
        source: SourceFile,
        query: &SymbolQuery,
    ) -> Result<CachedQueryResult, TreeHuggerError> {
        self.query_retaining(source, query).map(|(result, _)| result)
    }

    /// As [`query`](Self::query), and gives back `source`, for a caller that
    /// decides from the result whether to keep these exact bytes. The text is
    /// moved through any parse, never copied.
    ///
    /// ## Errors
    ///
    /// As [`query`](Self::query); the source is dropped with the error.
    pub fn query_retaining(
        &self,
        source: SourceFile,
        query: &SymbolQuery,
    ) -> Result<(CachedQueryResult, SourceFile), TreeHuggerError> {
        let fingerprints = self.fingerprints(&source)?;
        let key = analysis_key(&source, &fingerprints.records);
        // Not part of the key: stored records carry only source-derived test
        // flags, and every path below applies this one captured fact.
        let is_test_file = source.is_test_file();
        let diagnostics_fingerprint =
            fingerprints.diagnostics[usize::from(source.uses_experimental_semantics())].as_str();

        let store = match self.store() {
            Ok(store) => store,
            Err(error) => {
                self.note_unavailable(&error.to_string());
                let (analyzed, source) = source.analyze_retaining(query)?;
                let result = CachedQueryResult {
                    result: project(analyzed.index, query).finish(query, is_test_file),
                    lookup: CacheLookup::Miss(CacheMiss::Unavailable(error.to_string())),
                    write_error: None,
                };
                return Ok((result, source));
            }
        };

        let stored = read_stored(store, key, &source, &sections_for(query));
        let mut replaces_invalid = None;
        let (lookup, coverage, index, others, source) = match stored {
            Err((miss, invalid)) => {
                if let CacheMiss::Unavailable(reason) = &miss {
                    self.note_unavailable(reason);
                }
                replaces_invalid = invalid;
                let ((analyzed, unselected), source) = source.analyze_keeping_unselected(query)?;
                (CacheLookup::Miss(miss), query.clone(), analyzed.index, unselected_links(&unselected), source)
            }
            Ok(mut stored) => {
                let mut coverage = stored.coverage_query();
                // Diagnostics made under other rules or settings are missing,
                // not wrong: the rest of the analysis still serves.
                if coverage.requires(Capability::Diagnostics)
                    && stored.coverage.diagnostics_fingerprint.as_deref() != Some(diagnostics_fingerprint)
                {
                    coverage = coverage.without(Capability::Diagnostics);
                    stored.index.diagnostics.clear();
                }
                let missing = coverage.capabilities_missing_for(query);
                if !coverage.selects_all_of(query) {
                    let wider = coverage.union(query);
                    let ((analyzed, unselected), source) = source.analyze_keeping_unselected(&wider)?;
                    (CacheLookup::WidenedKinds, wider, analyzed.index, unselected_links(&unselected), source)
                } else if missing.is_empty() {
                    self.touch(key);
                    let untrusted = std::mem::take(&mut stored.untrusted_projections);
                    let (generation, stored_coverage) = (stored.generation, stored.coverage.clone());
                    let hit = CachedQueryResult {
                        result: project(stored.index, query).finish(query, is_test_file),
                        lookup: CacheLookup::Hit,
                        write_error: None,
                    };
                    let source = if untrusted.is_empty() {
                        source
                    } else {
                        let damaged = DamagedIndexes { key, generation, coverage: &stored_coverage, untrusted };
                        self.repair_indexes(store, damaged, diagnostics_fingerprint, source)?
                    };
                    return Ok((hit, source));
                } else if record_passes_suffice(
                    &missing,
                    coverage.capability_set(),
                    coverage.kind_set(),
                    stored.index.language,
                ) && let Some(mut complete) = stored.complete(store, key, &source)
                {
                    add_record_passes(&mut complete.index, coverage.capability_set(), &missing);
                    let lookup = CacheLookup::WidenedCapabilities { parsed: false };
                    (lookup, coverage.union(query), complete.index, complete.links, source)
                } else {
                    let wider = coverage.union(query);
                    let ((analyzed, unselected), source) = source.analyze_keeping_unselected(&wider)?;
                    let lookup = CacheLookup::WidenedCapabilities { parsed: true };
                    (lookup, wider, analyzed.index, unselected_links(&unselected), source)
                }
            }
        };

        let (write_error, source) = self.publish(
            store,
            Publication { key, coverage, diagnostics_fingerprint, replaces_invalid },
            &index,
            others,
            source,
        )?;
        let result = CachedQueryResult {
            result: project(index, query).finish(query, is_test_file),
            lookup,
            write_error,
        };
        Ok((result, source))
    }

    /// `query` over `source` answered from a stored analysis alone, or
    /// `None` when the store holds none that covers it (or cannot be read).
    /// Nothing is parsed, analyzed, or written, so an answer never waits on
    /// analysis; an editor serves what is stored and leaves the rest to a
    /// background refresh.
    ///
    /// ## Errors
    ///
    /// As [`FingerprintInputs::shipped`].
    pub fn query_stored(
        &self,
        source: &SourceFile,
        query: &SymbolQuery,
    ) -> Result<Option<SymbolQueryResult>, TreeHuggerError> {
        let fingerprints = self.fingerprints(source)?;
        let key = analysis_key(source, &fingerprints.records);
        let is_test_file = source.is_test_file();
        let diagnostics_fingerprint =
            fingerprints.diagnostics[usize::from(source.uses_experimental_semantics())].as_str();
        let store = match self.store() {
            Ok(store) => store,
            Err(error) => {
                self.note_unavailable(&error.to_string());
                return Ok(None);
            }
        };
        let mut stored = match read_stored(store, key, source, &sections_for(query)) {
            Ok(stored) => stored,
            Err((miss, _)) => {
                if let CacheMiss::Unavailable(reason) = &miss {
                    self.note_unavailable(reason);
                }
                return Ok(None);
            }
        };
        let mut coverage = stored.coverage_query();
        if coverage.requires(Capability::Diagnostics)
            && stored.coverage.diagnostics_fingerprint.as_deref() != Some(diagnostics_fingerprint)
        {
            coverage = coverage.without(Capability::Diagnostics);
            stored.index.diagnostics.clear();
        }
        if !coverage.selects_all_of(query) || !coverage.capabilities_missing_for(query).is_empty() {
            return Ok(None);
        }
        self.touch(key);
        Ok(Some(project(stored.index, query).finish(query, is_test_file)))
    }

    /// Stores `index`, a result of `publication.coverage`. When a concurrent
    /// writer stored an incomparable coverage, the union is analyzed from
    /// `source` and written instead, up to [`WRITE_ATTEMPTS`] times; the
    /// caller's result is `index` either way.
    ///
    /// ## Errors
    ///
    /// Only analyzing the union can fail, as [`SourceFile::query`] does over
    /// bytes already analyzed once.
    fn publish(
        &self,
        store: &Store,
        publication: Publication<'_>,
        index: &FileSymbolIndex,
        others: Vec<(SymbolId, Locator)>,
        source: SourceFile,
    ) -> Result<(Option<CacheError>, SourceFile), TreeHuggerError> {
        let Publication { key, mut coverage, diagnostics_fingerprint, mut replaces_invalid } = publication;
        // A query selecting no kind has nothing worth storing.
        if coverage.kind_set().is_some_and(BTreeSet::is_empty) {
            return Ok((None, source));
        }
        let mut wider: Option<FileSymbolIndex> = None;
        let mut others = others;
        let mut source = source;
        for attempt in 1..=WRITE_ATTEMPTS {
            let written = wider.as_ref().unwrap_or(index);
            let bundle = match bundle(key, written, &coverage, diagnostics_fingerprint, others.clone(), replaces_invalid) {
                Ok(bundle) => bundle,
                Err(error) => return Ok((Some(error), source)),
            };
            let stored = match store.write(bundle) {
                Ok(WriteOutcome::Written { .. } | WriteOutcome::KeptStored) => return Ok((None, source)),
                Ok(WriteOutcome::NeedsUnion { stored, .. }) => stored,
                Err(error) => return Ok((Some(CacheError::Store(error)), source)),
            };
            if attempt == WRITE_ATTEMPTS {
                break;
            }
            coverage = coverage.union(&coverage_query(&stored, diagnostics_fingerprint));
            replaces_invalid = None;
            let ((analyzed, unselected), retained) = source.analyze_keeping_unselected(&coverage)?;
            source = retained;
            others = unselected_links(&unselected);
            wider = Some(analyzed.index);
        }
        Ok((Some(CacheError::Contended(WRITE_ATTEMPTS)), source))
    }

    /// Rebuilds the untrusted projections of a served analysis, so later
    /// lookups can use them again. They are computed from every section the
    /// analysis holds, read and verified again at its generation; when one
    /// of those sections cannot be used, the stored coverage is analyzed
    /// once and the analysis replaced. The served result never depends on
    /// it, and a failed repair write is ignored: the next lookup finds the
    /// projection untrusted again.
    ///
    /// ## Errors
    ///
    /// Only the reanalysis can fail, as [`SourceFile::query`] does.
    fn repair_indexes(
        &self,
        store: &Store,
        damaged: DamagedIndexes<'_>,
        diagnostics_fingerprint: &str,
        source: SourceFile,
    ) -> Result<SourceFile, TreeHuggerError> {
        let DamagedIndexes { key, generation, coverage, untrusted } = damaged;
        let implied: Vec<SectionKind> = implied_sections(coverage).into_iter().collect();
        match read_stored(store, key, &source, &implied) {
            Ok(complete) => {
                // Another generation was published concurrently, with its
                // own projections.
                if complete.generation != generation {
                    return Ok(source);
                }
                let rebuilt = untrusted.len();
                let repair = ProjectionRepair {
                    key,
                    generation,
                    projections: sections::projections(&complete.index, &complete.coverage),
                    rebuild: untrusted,
                };
                if let Ok(RepairOutcome::Repaired) = store.repair_projections(repair) {
                    crate::analysis::counters::count_index_rebuilds(rebuilt);
                }
                Ok(source)
            }
            Err((_, Some(invalid))) => {
                let coverage = coverage_query(coverage, diagnostics_fingerprint);
                let ((analyzed, unselected), source) = source.analyze_keeping_unselected(&coverage)?;
                let publication = Publication { key, coverage, diagnostics_fingerprint, replaces_invalid: Some(invalid) };
                let (_, source) = self.publish(store, publication, &analyzed.index, unselected_links(&unselected), source)?;
                Ok(source)
            }
            // The store could not be read: nothing to repair from or into.
            Err((_, None)) => Ok(source),
        }
    }

    /// Which of `names` (normalized) each of `sources` uses or imports,
    /// from the stored use-name and import indexes, in the order of
    /// `sources`. `None` when the store cannot answer for that source (no
    /// stored analysis, no use-name index, an unusable store), so the
    /// caller must analyze it; an empty list proves it uses none.
    pub(crate) fn indexed_name_matches(&self, sources: &[&SourceFile], names: &[String]) -> Vec<Option<Vec<String>>> {
        let answers = self.stored_name_matches(sources, names).unwrap_or_else(|| vec![None; sources.len()]);
        crate::analysis::counters::count_name_index_fallbacks(answers.iter().filter(|answer| answer.is_none()).count());
        answers
    }

    /// [`indexed_name_matches`](Self::indexed_name_matches), or `None` when
    /// the store cannot answer at all.
    fn stored_name_matches(&self, sources: &[&SourceFile], names: &[String]) -> Option<Vec<Option<Vec<String>>>> {
        let unavailable = |error: &dyn fmt::Display| self.note_unavailable(&error.to_string());
        let store = self.store().inspect_err(|error| unavailable(error)).ok()?;
        let keys: Vec<Option<AnalysisKey>> = sources.iter().map(|source| self.analysis_key(source).ok()).collect();
        let known: Vec<AnalysisKey> = keys.iter().flatten().copied().collect();
        let mut answers = store
            .lookup_reference_names(&known, names)
            .inspect_err(|error| unavailable(error))
            .ok()?
            .into_iter();
        // The store answers each known key in order, so a source without a
        // key consumes no answer.
        Some(
            keys.into_iter()
                .map(|key| match key.and_then(|_| answers.next()) {
                    Some((_, super::store::NameMatch::Known(names))) => Some(names),
                    _ => None,
                })
                .collect(),
        )
    }

    fn store(&self) -> Result<&Store, &StoreError> {
        self.store.get_or_init(|| Store::open(&self.path)).as_ref()
    }

    fn touch(&self, key: AnalysisKey) {
        let batch = {
            let mut touches = self.touches.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            touches.push(key);
            if touches.len() < TOUCH_BATCH {
                return;
            }
            std::mem::take(&mut *touches)
        };
        self.flush(&batch);
    }

    fn flush(&self, keys: &[AnalysisKey]) {
        if keys.is_empty() {
            return;
        }
        if let Some(Ok(store)) = self.store.get() {
            // A failed touch only lets collection see the analysis as idle
            // sooner; the result is unaffected.
            let _ = store.touch(keys);
        }
    }

    fn fingerprints(&self, source: &SourceFile) -> Result<Arc<Fingerprints>, TreeHuggerError> {
        let language = source.language();
        let (_, grammar_id) = language
            .grammar_for_path(source.path())
            .map_err(|error| TreeHuggerError::GrammarUnavailable { path: source.path().to_path_buf(), source: error })?;
        let memo_key = (language, grammar_id);
        if let Some(found) = self.lock_fingerprints().get(&memo_key) {
            return Ok(Arc::clone(found));
        }
        let mut inputs = FingerprintInputs::shipped(language, source.path())?;
        for (_, kind, text) in self
            .query_text_overrides
            .iter()
            .filter(|(overridden, ..)| *overridden == language)
        {
            inputs = inputs.with_query_text(*kind, text.clone());
        }
        let fingerprints = Arc::new(Fingerprints {
            records: inputs.records_fingerprint().digest(),
            diagnostics: [
                inputs.diagnostics_fingerprint(false).digest(),
                inputs.diagnostics_fingerprint(true).digest(),
            ],
        });
        self.lock_fingerprints()
            .insert(memo_key, Arc::clone(&fingerprints));
        Ok(fingerprints)
    }

    fn lock_fingerprints(
        &self,
    ) -> std::sync::MutexGuard<'_, HashMap<(ProgrammingLanguage, &'static str), Arc<Fingerprints>>>
    {
        // The map only memoizes pure values, so a panic elsewhere cannot have
        // left it inconsistent.
        self.fingerprints
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

impl Drop for SymbolCache {
    fn drop(&mut self) {
        let keys = std::mem::take(self.touches.get_mut().unwrap_or_else(std::sync::PoisonError::into_inner));
        self.flush(&keys);
    }
}

/// A served analysis whose listed projections a lookup would not trust.
struct DamagedIndexes<'a> {
    key: AnalysisKey,
    generation: i64,
    coverage: &'a Coverage,
    untrusted: Vec<Projection>,
}

struct Publication<'a> {
    key: AnalysisKey,
    coverage: SymbolQuery,
    diagnostics_fingerprint: &'a str,
    replaces_invalid: Option<i64>,
}

/// The key of `source`'s analysis. The path is not an input: only the path
/// facts extraction reads are (an ECMAScript module extension; the grammar
/// a path selects is in the fingerprint).
fn analysis_key(source: &SourceFile, records_fingerprint: &str) -> AnalysisKey {
    let content = biscuit_hash::blake3_hash_bytes(source.source().as_bytes());
    let content: String = content.iter().map(|byte| format!("{byte:02x}")).collect();
    let forced = source.forced_language().map_or("detected", |language| language.query_name());
    let module_extension = ecma_module_extension(source.path());
    let digest = canonical_digest(&[
        "analysis",
        &content,
        source.language().query_name(),
        forced,
        records_fingerprint,
        if module_extension { "module-extension" } else { "no-module-extension" },
    ]);
    AnalysisKey::from_hex(&digest).expect("a BLAKE3 hex digest")
}

/// Whether `path` has an extension that makes a JavaScript or TypeScript file
/// a module, as extraction decides it.
fn ecma_module_extension(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| matches!(extension, "mjs" | "cjs" | "mts" | "cts"))
}

/// The sections a query needs: the item and member records always, every
/// other section only for what the query requires. Locals are skipped when
/// its scope predicate excludes them and it reads no reference evidence
/// (whose owners and targets may be locals); imports (which reference
/// evidence requires and is checked against), documentation, metrics,
/// occurrences, comparison facts and input reads only when required.
pub(super) fn sections_for(query: &SymbolQuery) -> Vec<SectionKind> {
    let references = query.requires(Capability::References);
    let mut sections = vec![SectionKind::Items];
    if references || query.may_select_scope(SymbolScope::Local) {
        sections.push(SectionKind::Locals);
    }
    if query.requires(Capability::Imports) {
        sections.push(SectionKind::Imports);
    }
    if query.requires(Capability::Documentation) {
        sections.push(SectionKind::Docs);
    }
    if query.requires(Capability::Metrics) {
        sections.push(SectionKind::Metrics);
    }
    if references {
        sections.push(SectionKind::Occurrences);
    }
    if query.requires(Capability::Diagnostics) {
        sections.push(SectionKind::Diagnostics);
    }
    if query.requires(Capability::Comparison) {
        sections.push(SectionKind::Comparison);
    }
    if query.requires(Capability::InputReads) {
        sections.push(SectionKind::InputReads);
    }
    sections
}

fn unselected_links(unselected: &[SymbolRecord]) -> Vec<(SymbolId, Locator)> {
    unselected
        .iter()
        .filter_map(|record| record_locator(record).ok().map(|locator| (record.id.clone(), locator)))
        .collect()
}

fn bundle(
    key: AnalysisKey,
    index: &FileSymbolIndex,
    coverage: &SymbolQuery,
    diagnostics_fingerprint: &str,
    others: Vec<(SymbolId, Locator)>,
    replaces_invalid: Option<i64>,
) -> Result<WriteBundle, CacheError> {
    // Every analysis reads the documentation and the imports, whatever its
    // query required.
    let mut capabilities = coverage.capability_set().clone();
    capabilities.extend([Capability::Documentation, Capability::Imports]);
    let coverage = Coverage {
        kinds: coverage.kind_set().cloned(),
        capabilities,
        diagnostics_fingerprint: coverage
            .requires(Capability::Diagnostics)
            .then(|| diagnostics_fingerprint.to_string()),
    };
    let links = LinkTable::new(&index.symbols, others)?;
    Ok(WriteBundle {
        key,
        language: index.language,
        sections: sections::encode_sections(index, &coverage, &links)?,
        projections: sections::projections(index, &coverage),
        coverage,
        replaces_invalid,
    })
}

/// `coverage` as the query that computes it.
fn coverage_query(coverage: &Coverage, diagnostics_fingerprint: &str) -> SymbolQuery {
    let mut capabilities = coverage.capabilities.clone();
    if coverage.diagnostics_fingerprint.as_deref() != Some(diagnostics_fingerprint) {
        capabilities.remove(&Capability::Diagnostics);
    }
    let query = SymbolQuery::new().capabilities(capabilities);
    match &coverage.kinds {
        Some(kinds) => query.kinds(kinds.iter().copied()),
        None => query,
    }
}

/// A stored analysis as read, decoded, validated and rebound.
pub(super) struct Stored {
    pub(super) generation: i64,
    pub(super) coverage: Coverage,
    /// The sections read.
    pub(super) loaded: BTreeSet<SectionKind>,
    pub(super) index: FileSymbolIndex,
    /// Every locator the read rebound, for storing the analysis again.
    pub(super) links: Vec<(SymbolId, Locator)>,
    /// As [`ReadAnalysis::untrusted_projections`].
    pub(super) untrusted_projections: Vec<Projection>,
}

impl Stored {
    fn coverage_query(&self) -> SymbolQuery {
        let query = SymbolQuery::new().capabilities(self.coverage.capabilities.iter().copied());
        match &self.coverage.kinds {
            Some(kinds) => query.kinds(kinds.iter().copied()),
            None => query,
        }
    }

    /// This analysis with every section its coverage implies, reading the
    /// ones not read yet; `None` when they cannot be read at this
    /// generation.
    fn complete(self, store: &Store, key: AnalysisKey, source: &SourceFile) -> Option<Stored> {
        let implied = implied_sections(&self.coverage);
        if self.loaded == implied {
            return Some(self);
        }
        let all: Vec<SectionKind> = implied.into_iter().collect();
        let mut complete = read_stored(store, key, source, &all).ok()?;
        (complete.generation == self.generation).then(|| {
            // Diagnostics were cleared for a fingerprint mismatch; keep that.
            if self.index.diagnostics.is_empty() {
                complete.index.diagnostics.clear();
            }
            complete
        })
    }
}

/// Reads `sections` of `key` and decodes, validates and rebinds them for
/// `source`. A miss carries the generation it found unusable, which a write
/// may then replace whatever its coverage.
pub(super) fn read_stored(
    store: &Store,
    key: AnalysisKey,
    source: &SourceFile,
    sections: &[SectionKind],
) -> Result<Stored, (CacheMiss, Option<i64>)> {
    match store.read(key, sections) {
        Err(error) => Err((CacheMiss::Unavailable(error.to_string()), None)),
        Ok(None) => Err((CacheMiss::Absent, None)),
        Ok(Some(read)) => {
            let generation = read.generation;
            decode_stored(read, source, sections).map_err(|miss| (miss, Some(generation)))
        }
    }
}

/// Decodes and validates one read analysis for `source`.
pub(super) fn decode_stored(
    read: ReadAnalysis,
    source: &SourceFile,
    requested: &[SectionKind],
) -> Result<Stored, CacheMiss> {
    let coverage = read.coverage.map_err(|error| CacheMiss::Malformed(format!("coverage: {error}")))?;
    let implied = implied_sections(&coverage);
    let mut binding = Binding::new(source.language(), source.path());
    let mut decoded = DecodedSections::default();
    let mut loaded = BTreeSet::new();
    for (kind, wire_version, frame) in &read.sections {
        if *wire_version != SECTION_WIRE_VERSION {
            return Err(CacheMiss::Mismatched("section wire version"));
        }
        if !implied.contains(kind) {
            return Err(CacheMiss::Inconsistent("a section its coverage does not imply"));
        }
        sections::decode_section(*kind, frame, &mut binding, &mut decoded)
            .map_err(|error| CacheMiss::Malformed(error.0))?;
        loaded.insert(*kind);
    }
    if requested.iter().any(|kind| implied.contains(kind) && !loaded.contains(kind)) {
        return Err(CacheMiss::Inconsistent("a section its coverage implies is missing"));
    }
    let index = assemble(&coverage, decoded, source)?;
    Ok(Stored {
        generation: read.generation,
        coverage,
        loaded,
        index,
        links: binding.into_links().collect(),
        untrusted_projections: read.untrusted_projections,
    })
}

/// The index of `source` the decoded sections hold, after every check a
/// stored analysis must pass.
fn assemble(coverage: &Coverage, decoded: DecodedSections, source: &SourceFile) -> Result<FileSymbolIndex, CacheMiss> {
    let DecodedSections { items, parsed_with_recovery, locals, imports, evidence, diagnostics, comparison, input_reads, docs, metrics } =
        decoded;
    let (mut items, slots) = items.ok_or(CacheMiss::Inconsistent("no items section"))?;
    let mut locals = locals;
    if let Some(docs) = docs {
        docs.apply(&mut items, slots.len(), locals.as_deref_mut(), |record, entry| entry.apply(record))
            .map_err(CacheMiss::Inconsistent)?;
    }
    if let Some(metrics) = metrics {
        metrics
            .apply(&mut items, slots.len(), locals.as_deref_mut(), |record, entry| {
                let metrics = entry.ok_or("a record without metrics under the metrics capability")?;
                record.metrics = Some(metrics.into());
                Ok(())
            })
            .map_err(CacheMiss::Inconsistent)?;
    }
    let full_records = locals.is_some();
    let records = sections::merge_records(items, &slots, locals).map_err(CacheMiss::Inconsistent)?;
    let capabilities = &coverage.capabilities;
    let language = source.language();

    let diagnostics = match diagnostics {
        Some((fingerprint, diagnostics)) => {
            if coverage.diagnostics_fingerprint.as_deref() != Some(fingerprint.as_str()) {
                return Err(CacheMiss::Inconsistent("a diagnostics fingerprint that disagrees with the coverage"));
            }
            diagnostics
        }
        None => Vec::new(),
    };
    // Without its capability a record holds no set flag; a stored one would
    // be served as computed when it was not. Metrics are their own section,
    // which exists exactly under their capability and holds a facet per
    // record.
    if !capabilities.contains(&Capability::Flags)
        && records.iter().any(|record| {
            record.visibility.is_test || record.visibility.is_deprecated || record.visibility.is_runnable_test
        })
    {
        return Err(CacheMiss::Inconsistent("a flag set without the flags capability"));
    }
    if let Some(kinds) = &coverage.kinds
        && records.iter().any(|record| !kinds.contains(&record.kind))
    {
        return Err(CacheMiss::Inconsistent("a record of a kind the analysis does not cover"));
    }
    let lines = LineStarts::new(source.source());
    if let Some(imports) = &imports {
        let has_reexports = capabilities.contains(&Capability::Reexports);
        if has_reexports != imports.reexports.is_some() {
            return Err(CacheMiss::Inconsistent(
                "a re-export report without the reexports capability, or the reverse",
            ));
        }
        if !has_reexports && imports.imports.iter().any(|import| import.reexported) {
            return Err(CacheMiss::Inconsistent("a reexported marker without the reexports capability"));
        }
        validate_imports(&lines, language, &imports.imports, &imports.import_inventory)
            .map_err(CacheMiss::Inconsistent)?;
        if let Some(report) = &imports.reexports {
            validate_reexports(&lines, language, &imports.imports, report).map_err(CacheMiss::Inconsistent)?;
        }
    }
    if comparison.is_some() && !capabilities.contains(&Capability::Comparison) {
        return Err(CacheMiss::Inconsistent("comparison facts without the comparison capability"));
    }
    if let Some(facts) = &comparison {
        comparison::validate(facts, source.source().len(), &records, coverage.kinds.as_ref(), full_records)
            .map_err(CacheMiss::Inconsistent)?;
    }
    if input_reads.is_some() && !capabilities.contains(&Capability::InputReads) {
        return Err(CacheMiss::Inconsistent("input reads without the input reads capability"));
    }
    if let Some(reads) = &input_reads
        && (language != ProgrammingLanguage::Rust && !reads.is_empty()
            || reads.iter().any(|read| !lines.is_region(&read.span) || read.span.start_byte == read.span.end_byte))
    {
        return Err(CacheMiss::Inconsistent("an input read outside the source or outside Rust"));
    }
    // Evidence without occurrences reads no import; occurrences are read
    // only with the imports they are checked against.
    let import_records = imports.as_ref().map_or(&[][..], |imports| imports.imports.as_slice());
    if evidence.is_some() && imports.is_none() {
        return Err(CacheMiss::Inconsistent("occurrences read without the imports they are checked against"));
    }
    // Reference evidence is checked against every record of the covered
    // kinds, so only when the locals were read too, and against all of it.
    let full_evidence = evidence.is_some() || !capabilities.contains(&Capability::Occurrences);
    let (occurrences, reference_coverage) = match evidence {
        Some(evidence) => {
            if full_records {
                validate_evidence(&StoredEvidence {
                    lines: &lines,
                    language,
                    capabilities,
                    covered_kinds: coverage.kinds.as_ref(),
                    occurrences: &evidence.occurrences,
                    path_starts: &evidence.path_starts,
                    import_starts: &evidence.import_starts,
                    coverage: &evidence.reference_coverage,
                    records: &records,
                    imports: import_records,
                })
                .map_err(CacheMiss::Inconsistent)?;
            }
            (evidence.occurrences, evidence.reference_coverage)
        }
        None => {
            if full_records && full_evidence {
                validate_evidence(&StoredEvidence {
                    lines: &lines,
                    language,
                    capabilities,
                    covered_kinds: coverage.kinds.as_ref(),
                    occurrences: &[],
                    path_starts: &[],
                    import_starts: &[],
                    coverage: &[],
                    records: &records,
                    imports: import_records,
                })
                .map_err(CacheMiss::Inconsistent)?;
            }
            (Vec::new(), Vec::new())
        }
    };
    let (imports, exports, reexports) = match imports {
        Some(imports) => (imports.imports, imports.exports, imports.reexports),
        None => (Vec::new(), Vec::new(), None),
    };
    Ok(FileSymbolIndex {
        schema_version: SchemaVersion::CURRENT,
        file: source.path().to_path_buf(),
        language,
        file_hash: source.hash().to_string(),
        completed_passes: Vec::new(),
        symbols: records,
        imports,
        exports,
        diagnostics,
        occurrences,
        reference_coverage,
        reexports,
        comparison,
        input_reads,
        parsed_with_recovery,
    })
}
