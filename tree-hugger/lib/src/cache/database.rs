//! Maintenance of the Tree Hugger database: where it is, clearing it and
//! dumping what it stores for one file. `hug cache path|clear|dump` call
//! these; `docs/cache-design.md` describes the database.

use std::ffi::OsString;
use std::fmt;
use std::path::{Path, PathBuf};

use serde::Serialize;

use super::CacheError;
use super::store::{self, ClearOutcome, SectionKind, StoreError};
use super::symbol_cache::{CacheMiss, SymbolCache, decode_stored};
use crate::error::TreeHuggerError;
use crate::file::query::Capability;
use crate::file::source_file::SourceFile;
use crate::shared::{
    Diagnostic, DocsFacet, ExportRecord, ImportRecord, MetricsFacet, Occurrence, ProgrammingLanguage,
    ReexportReport, ReferenceCoverage, SymbolId, SymbolKindV2, SymbolRecord, SymbolScope,
};

/// The variable that selects the database path.
pub const DATABASE_VARIABLE: &str = "TREE_HUGGER_DB";

/// The database file name under the home directory.
pub const DATABASE_FILE_NAME: &str = ".tree-hugger.db";

/// The configured database path: `TREE_HUGGER_DB` as an OS-native path
/// (relative to the current directory when relative), otherwise
/// `.tree-hugger.db` in the home directory.
///
/// ## Errors
///
/// [`CacheError::Path`] when `TREE_HUGGER_DB` is set but empty, when it is
/// relative and the current directory cannot be read, or when it is unset
/// and there is no absolute home directory.
pub fn configured_db_path() -> Result<PathBuf, CacheError> {
    let current_dir = std::env::current_dir();
    database_path_from(
        std::env::var_os(DATABASE_VARIABLE),
        current_dir.as_deref().ok(),
        biscuit_file::home_dir().as_deref(),
    )
}

/// [`configured_db_path`] over inputs a caller captured: the value of
/// `TREE_HUGGER_DB` in its environment, the directory a relative value
/// resolves from (the launch directory), and the home directory. A host that
/// captured its request once (Darkmatter) passes those instead of reading
/// the process.
///
/// ## Errors
///
/// As [`configured_db_path`].
pub fn configured_db_path_from(
    variable: Option<OsString>,
    current_dir: Option<&Path>,
    home: Option<&Path>,
) -> Result<PathBuf, CacheError> {
    database_path_from(variable, current_dir, home)
}

/// [`configured_db_path`] over explicit inputs.
pub(crate) fn database_path_from(
    variable: Option<OsString>,
    current_dir: Option<&Path>,
    home: Option<&Path>,
) -> Result<PathBuf, CacheError> {
    match variable {
        Some(value) if value.is_empty() => Err(CacheError::Path(format!("{DATABASE_VARIABLE} is set but empty"))),
        Some(value) => {
            let path = PathBuf::from(value);
            if path.is_absolute() {
                return Ok(path);
            }
            let current_dir = current_dir.ok_or_else(|| {
                CacheError::Path(format!(
                    "{DATABASE_VARIABLE} is relative and the current directory cannot be read"
                ))
            })?;
            Ok(current_dir.join(path))
        }
        None => home
            .map(|home| home.join(DATABASE_FILE_NAME))
            .ok_or_else(|| CacheError::Path(format!("no home directory, and {DATABASE_VARIABLE} is not set"))),
    }
}

/// What [`clear`] did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cleared {
    /// No database exists at the path; nothing was created.
    Absent,
    /// Every stored row was deleted; the file, its layout and its identity
    /// remain.
    Cleared,
}

/// Deletes every stored analysis, index row and path mapping in one write
/// transaction. The file is never unlinked, so a scan that has it open
/// keeps working and can repopulate it.
///
/// ## Errors
///
/// [`CacheError::Store`] for a locked, corrupt or foreign database or one of
/// an unknown layout; none of them is changed.
pub fn clear(path: &Path) -> Result<Cleared, CacheError> {
    match store::clear(path)? {
        ClearOutcome::Absent => Ok(Cleared::Absent),
        ClearOutcome::Cleared => Ok(Cleared::Cleared),
    }
}

/// What the database stores for one file's current bytes.
#[derive(Debug, Clone, Serialize)]
pub struct CacheDump {
    pub database: PathBuf,
    pub source: PathBuf,
    /// The content-addressed key, as lowercase hex.
    pub analysis_key: String,
    pub language: ProgrammingLanguage,
    pub generation: i64,
    pub coverage: DumpCoverage,
    /// The sections present, in section order, rebound to `source`.
    pub sections: Vec<DumpSection>,
}

/// The kinds and capabilities a stored analysis covers.
#[derive(Debug, Clone, Serialize)]
pub struct DumpCoverage {
    /// `None` when it covers every kind.
    pub kinds: Option<Vec<SymbolKindV2>>,
    pub capabilities: Vec<Capability>,
    pub diagnostics_fingerprint: Option<String>,
}

/// One stored section.
#[derive(Debug, Clone, Serialize)]
pub struct DumpSection {
    pub kind: SectionKind,
    pub compressed_bytes: u64,
    pub uncompressed_bytes: u64,
    pub contents: SectionContents,
}

/// A section's decoded contents.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SectionContents {
    /// `parsed_with_recovery` is the file's parse fact
    /// ([`crate::shared::FileSymbolIndex::parsed_with_recovery`]).
    Items { records: Vec<SymbolRecord>, parsed_with_recovery: bool },
    Locals { records: Vec<SymbolRecord> },
    Imports { imports: Vec<ImportRecord>, exports: Vec<ExportRecord>, reexports: Option<ReexportReport> },
    Occurrences { occurrences: Vec<Occurrence>, reference_coverage: Vec<ReferenceCoverage> },
    Diagnostics { fingerprint: String, diagnostics: Vec<Diagnostic> },
    Comparison { facts: crate::change::ComparisonFacts },
    /// The repository files the source reads by a path it spells.
    InputReads { reads: Vec<crate::package::references::input_reads::InputReadFact> },
    /// Each record's documentation, which the records sections omit.
    Docs { records: Vec<RecordDocs> },
    /// Each record's metrics facet, which the records sections omit.
    Metrics { records: Vec<RecordMetrics> },
}

/// One record's entry in the `docs` section.
#[derive(Debug, Clone, Serialize)]
pub struct RecordDocs {
    pub id: SymbolId,
    pub docs: DocsFacet,
    /// The doc comments of the record's fields, enum variants and
    /// parameters, in payload order.
    pub kind_data_docs: Vec<Option<String>>,
}

/// One record's entry in the `metrics` section.
#[derive(Debug, Clone, Serialize)]
pub struct RecordMetrics {
    pub id: SymbolId,
    pub metrics: Option<MetricsFacet>,
}

/// Why [`dump`] has nothing to show.
#[derive(Debug)]
pub enum DumpError {
    /// No analysis is stored for these exact bytes and inputs (or no
    /// database exists).
    Miss,
    /// An analysis is stored but cannot be served: the reason a query would
    /// miss.
    Damaged(CacheMiss),
    /// The database cannot be read.
    Store(StoreError),
    /// The source's analysis key cannot be computed.
    Source(TreeHuggerError),
}

impl fmt::Display for DumpError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Miss => formatter.write_str("no stored analysis for this file's current bytes"),
            Self::Damaged(miss) => write!(formatter, "the stored analysis cannot be read: {miss}"),
            Self::Store(error) => write!(formatter, "{error}"),
            Self::Source(error) => write!(formatter, "{error}"),
        }
    }
}

impl std::error::Error for DumpError {}

/// The stored analysis of `source`'s current bytes in the database at
/// `path`. Read-only: nothing is created, written or touched, and nothing is
/// parsed or scanned.
///
/// ## Errors
///
/// See [`DumpError`].
pub fn dump(path: &Path, source: &SourceFile) -> Result<CacheDump, DumpError> {
    let key = SymbolCache::open(path.to_path_buf()).analysis_key(source).map_err(DumpError::Source)?;
    let read = store::probe(path, key, &SectionKind::ALL).map_err(DumpError::Store)?.ok_or(DumpError::Miss)?;
    let sizes: Vec<(SectionKind, u64, u64)> = read
        .sections
        .iter()
        .map(|(kind, _, frame)| (*kind, frame.payload.len() as u64, frame.length))
        .collect();
    let stored = decode_stored(read, source, &SectionKind::ALL).map_err(DumpError::Damaged)?;
    let mut index = stored.index;
    let docs: Vec<RecordDocs> = index
        .symbols
        .iter()
        .map(|record| RecordDocs {
            id: record.id.clone(),
            docs: record.docs.clone(),
            kind_data_docs: record.kind_data.doc_slots().into_iter().cloned().collect(),
        })
        .collect();
    let metrics: Vec<RecordMetrics> = index
        .symbols
        .iter()
        .map(|record| RecordMetrics { id: record.id.clone(), metrics: record.metrics })
        .collect();
    for record in &mut index.symbols {
        record.clear_documentation();
        record.metrics = None;
    }
    let mut docs = Some(docs);
    let mut metrics = Some(metrics);
    let (locals, items): (Vec<_>, Vec<_>) =
        index.symbols.into_iter().partition(|record| record.scope == SymbolScope::Local);
    let mut items = Some(items);
    let mut locals = Some(locals);
    let mut imports = Some((index.imports, index.exports, index.reexports));
    let mut evidence = Some((index.occurrences, index.reference_coverage));
    let mut diagnostics = Some(index.diagnostics);
    let mut comparison = index.comparison;
    let mut input_reads = index.input_reads;
    let sections = sizes
        .into_iter()
        .filter_map(|(kind, compressed_bytes, uncompressed_bytes)| {
            let contents = match kind {
                SectionKind::Items => {
                    SectionContents::Items { records: items.take()?, parsed_with_recovery: index.parsed_with_recovery }
                }
                SectionKind::Locals => SectionContents::Locals { records: locals.take()? },
                SectionKind::Imports => {
                    let (imports, exports, reexports) = imports.take()?;
                    SectionContents::Imports { imports, exports, reexports }
                }
                SectionKind::Occurrences => {
                    let (occurrences, reference_coverage) = evidence.take()?;
                    SectionContents::Occurrences { occurrences, reference_coverage }
                }
                SectionKind::Diagnostics => SectionContents::Diagnostics {
                    fingerprint: stored.coverage.diagnostics_fingerprint.clone()?,
                    diagnostics: diagnostics.take()?,
                },
                SectionKind::Comparison => SectionContents::Comparison { facts: comparison.take()? },
                SectionKind::InputReads => SectionContents::InputReads { reads: input_reads.take()? },
                SectionKind::Docs => SectionContents::Docs { records: docs.take()? },
                SectionKind::Metrics => SectionContents::Metrics { records: metrics.take()? },
            };
            Some(DumpSection { kind, compressed_bytes, uncompressed_bytes, contents })
        })
        .collect();
    Ok(CacheDump {
        database: path.to_path_buf(),
        source: source.path().to_path_buf(),
        analysis_key: key.to_hex(),
        language: index.language,
        generation: stored.generation,
        coverage: DumpCoverage {
            kinds: stored.coverage.kinds.map(|kinds| kinds.into_iter().collect()),
            capabilities: stored.coverage.capabilities.into_iter().collect(),
            diagnostics_fingerprint: stored.coverage.diagnostics_fingerprint,
        },
        sections,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_configured_path_follows_the_variable_then_the_home_directory() {
        let home = std::env::temp_dir().join("home");
        let cwd = std::env::temp_dir().join("work");
        let absolute = std::env::temp_dir().join("elsewhere.db");
        assert_eq!(
            database_path_from(Some(absolute.clone().into_os_string()), Some(&cwd), Some(&home)).expect("absolute"),
            absolute
        );
        assert_eq!(
            database_path_from(Some(OsString::from("rel/store.db")), Some(&cwd), Some(&home)).expect("relative"),
            cwd.join("rel/store.db")
        );
        assert_eq!(database_path_from(None, Some(&cwd), Some(&home)).expect("default"), home.join(".tree-hugger.db"));

        let empty = database_path_from(Some(OsString::new()), Some(&cwd), Some(&home)).unwrap_err();
        assert_eq!(empty.to_string(), "database path: TREE_HUGGER_DB is set but empty");
        let no_home = database_path_from(None, Some(&cwd), None).unwrap_err();
        assert_eq!(no_home.to_string(), "database path: no home directory, and TREE_HUGGER_DB is not set");
        let no_cwd = database_path_from(Some(OsString::from("rel.db")), None, Some(&home)).unwrap_err();
        assert!(no_cwd.to_string().contains("current directory"), "{no_cwd}");
    }
}
