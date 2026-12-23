//! Scope inventories: which analysis each file of a scope was last seen to
//! have, so a reader can list a whole scope's declarations without listing a
//! directory or reading a source file. `docs/cache-design.md` ("Scope
//! inventories") describes the publication rules.
//!
//! A publisher [begins](SymbolCache::begin_scope) before it walks the scope,
//! queries every file through the cache, then
//! [publishes](SymbolCache::publish_scope) the path-to-analysis mapping as a
//! whole. A reader gets the last whole mapping or none
//! ([`SymbolCache::stored_scope`]).

use std::path::{Path, PathBuf};
use std::time::Duration;

use super::store::{self, AnalysisKey, PathKey, ReadScopeFile, StoreError};
use super::symbol_cache::{CacheMiss, checked_records, covered_query, decode_sections, sections_for};
use super::{SectionKind, SymbolCache};
use crate::analysis::coverage::project;
use crate::file::extract::is_test_file;
use crate::file::query::SymbolQuery;
use crate::shared::{FileSymbolIndex, ProgrammingLanguage, SchemaVersion, SymbolRecord};

/// The tag of a scope key that carries a selector. An older binary reads it
/// as a path of another platform, so it keeps the scope until it is idle.
const SELECTED_SCOPE_TAG: u8 = 2;

/// The identity of a scope: the directory it lives under and, when it is not
/// simply every source file below that directory, a text saying which files it
/// holds.
///
/// Two scopes are the same only when both parts are equal, so a caller with
/// several kinds of scope under one root must make their selectors distinct.
/// Collection removes the scope once `root` no longer exists.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ScopeName {
    pub root: PathBuf,
    /// Empty for every source file below `root`.
    pub selector: String,
}

impl ScopeName {
    /// Every source file below `root`.
    pub fn directory(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into(), selector: String::new() }
    }

    /// The files below `root` that `selector` names.
    pub fn selected(root: impl Into<PathBuf>, selector: impl Into<String>) -> Self {
        Self { root: root.into(), selector: selector.into() }
    }

    pub(super) fn key(&self) -> PathKey {
        let root = PathKey::from_path(&self.root);
        if self.selector.is_empty() {
            return root;
        }
        let mut key = vec![SELECTED_SCOPE_TAG];
        key.extend_from_slice(&(root.0.len() as u64).to_le_bytes());
        key.extend_from_slice(&root.0);
        key.extend_from_slice(self.selector.as_bytes());
        PathKey(key)
    }
}

/// The root directory of a stored scope key; `None` for a key written on the
/// other platform family or by a newer binary.
pub(super) fn scope_root(key: &PathKey) -> Option<PathBuf> {
    let Some(selected) = key.0.strip_prefix(&[SELECTED_SCOPE_TAG]) else {
        return key.to_path();
    };
    let (length, rest) = selected.split_first_chunk::<8>()?;
    let root = rest.get(..usize::try_from(u64::from_le_bytes(*length)).ok()?)?;
    PathKey(root.to_vec()).to_path()
}

/// The right to publish one inventory of a scope, taken before the scope is
/// walked. It stops being good as soon as anyone else publishes the scope.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScopeClaim {
    scope: ScopeName,
    seen: i64,
}

impl ScopeClaim {
    pub fn scope(&self) -> &ScopeName {
        &self.scope
    }

    /// The generation the claim would replace; `0` when the scope was never
    /// published.
    pub fn generation(&self) -> i64 {
        self.seen
    }
}

/// What [`SymbolCache::publish_scope`] did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScopePublication {
    /// The scope's mapping is now exactly the published files.
    Published { generation: i64 },
    /// The mapping already was exactly these files: the generation stays and
    /// the scope counts as verified now.
    Unchanged { generation: i64 },
    /// Another publication (or a collection) changed the scope after the
    /// claim was taken; nothing changed, and what is stored may be newer.
    Superseded,
    /// `missing` mapped analyses are not stored; nothing changed.
    Incomplete { missing: usize },
}

/// The last published inventory of a scope.
#[derive(Debug, Clone)]
pub struct StoredScope {
    /// Goes up by one each time the mapping changes.
    pub generation: i64,
    /// When the mapping was last published or confirmed unchanged, in unix
    /// seconds on the store's clock.
    pub verified_at: i64,
    /// The store's clock when the inventory was read.
    pub read_at: i64,
    pub files: Vec<StoredScopeFile>,
}

impl StoredScope {
    /// Whether the inventory was verified at most `age` before it was read.
    /// A verification in the future (the clock moved back) proves nothing.
    pub fn verified_within(&self, age: Duration) -> bool {
        u64::try_from(self.read_at.saturating_sub(self.verified_at)).is_ok_and(|elapsed| elapsed <= age.as_secs())
    }
}

/// One file of a [`StoredScope`].
#[derive(Debug, Clone)]
pub struct StoredScopeFile {
    /// The path as published.
    pub path: PathBuf,
    /// `None` when the stored name is not a language of this build.
    pub language: Option<ProgrammingLanguage>,
    /// What to publish again to carry the file over without reading it.
    pub analysis: AnalysisKey,
    /// The records [`SymbolCache::query`] returns for the analyzed bytes at
    /// this path, with two differences: `identity.qualified_name` is the
    /// in-file name, and `visibility.is_test` is set only where the source
    /// marks a test, because which files are test files depends on the
    /// package layout ([`is_test_file`](Self::is_test_file)).
    pub declarations: Result<Vec<SymbolRecord>, UnusableFile>,
}

impl StoredScopeFile {
    /// Whether the whole file is test code by its path, as
    /// [`SourceFile::is_test_file`](crate::SourceFile::is_test_file) decides
    /// it; `holds_cargo_manifest` is asked only for Rust.
    pub fn is_test_file(&self, holds_cargo_manifest: impl FnMut(&Path) -> bool) -> bool {
        self.language.is_some_and(|language| is_test_file(&self.path, language, holds_cargo_manifest))
    }
}

/// Why a mapped file's stored declarations cannot be served. Never an empty
/// list: the file may well declare something.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UnusableFile {
    /// The stored analysis lacks a kind or capability the query needs, or the
    /// query needs more than the stored item and member records.
    NotCovered,
    /// The stored analysis is damaged or of another version.
    Damaged(CacheMiss),
}

impl SymbolCache {
    /// Takes a claim on `scope`. Call it before listing the scope's files, so
    /// a publication made during the walk supersedes this one. Creates no
    /// database.
    ///
    /// ## Errors
    ///
    /// A [`StoreError`] when the database exists but cannot serve.
    pub fn begin_scope(&self, scope: ScopeName) -> Result<ScopeClaim, StoreError> {
        let seen = match self.existing_store()? {
            Some(store) => store.scope_generation(scope.key())?,
            None => 0,
        };
        Ok(ScopeClaim { scope, seen })
    }

    /// Replaces the claimed scope's inventory with `files`, each an absolute
    /// path and the [`CachedQueryResult::analysis`] of its bytes. Readers see
    /// the whole old inventory or the whole new one.
    ///
    /// An empty list is an inventory too: it publishes that the scope holds no
    /// source file. A publication may also collect idle analyses and missing
    /// scopes, at most once a day.
    ///
    /// [`CachedQueryResult::analysis`]: super::CachedQueryResult::analysis
    ///
    /// ## Errors
    ///
    /// A [`StoreError`] when the database cannot serve or the write failed;
    /// the stored inventory is then as it was.
    pub fn publish_scope(
        &self,
        claim: &ScopeClaim,
        files: Vec<(PathBuf, AnalysisKey)>,
    ) -> Result<ScopePublication, StoreError> {
        self.store().map_err(StoreError::clone)?.publish_scope(claim.scope.key(), claim.seen, files)
    }

    /// The last published inventory of `scope` with the declarations `query`
    /// selects, all read in one transaction; `None` when the scope was never
    /// published. Reads no source file, lists no directory, and creates no
    /// database.
    ///
    /// `query` can ask for item and member records and
    /// [`Capability::Flags`](crate::Capability::Flags); one that needs more
    /// finds every file [`NotCovered`](UnusableFile::NotCovered).
    ///
    /// ## Errors
    ///
    /// A [`StoreError`] when the database exists but cannot serve.
    pub fn stored_scope(&self, scope: &ScopeName, query: &SymbolQuery) -> Result<Option<StoredScope>, StoreError> {
        let Some(store) = self.existing_store()? else { return Ok(None) };
        let Some(read) = store.read_scope(scope.key(), &[SectionKind::Items])? else { return Ok(None) };
        let answerable = sections_for(query) == [SectionKind::Items];
        let files = read
            .files
            .into_iter()
            // A path of the other platform family names no file here.
            .filter_map(|file| stored_file(file, query, answerable))
            .collect();
        Ok(Some(StoredScope { generation: read.generation, verified_at: read.last_used, read_at: store.now(), files }))
    }

    /// The store, or `None` when no database file exists yet.
    fn existing_store(&self) -> Result<Option<&store::Store>, StoreError> {
        if !store::holds_database(self.path())? {
            return Ok(None);
        }
        self.store().map(Some).map_err(StoreError::clone)
    }
}

fn stored_file(file: ReadScopeFile, query: &SymbolQuery, answerable: bool) -> Option<StoredScopeFile> {
    let path = file.path.to_path()?;
    let language = ProgrammingLanguage::all().into_iter().find(|language| language.name() == file.language);
    let declarations = if answerable {
        language
            .ok_or(UnusableFile::Damaged(CacheMiss::Mismatched("language")))
            .and_then(|language| stored_declarations(file.analysis, &path, language, query))
    } else {
        Err(UnusableFile::NotCovered)
    };
    Some(StoredScopeFile { path, language, analysis: file.key, declarations })
}

fn stored_declarations(
    analysis: Option<store::ReadAnalysis>,
    path: &Path,
    language: ProgrammingLanguage,
    query: &SymbolQuery,
) -> Result<Vec<SymbolRecord>, UnusableFile> {
    let read = analysis.ok_or(UnusableFile::Damaged(CacheMiss::Absent))?;
    let mut decoded =
        decode_sections(read, language, path, &[SectionKind::Items]).map_err(UnusableFile::Damaged)?;
    let covered = covered_query(&decoded.coverage);
    if !covered.selects_all_of(query) || !covered.capabilities_missing_for(query).is_empty() {
        return Err(UnusableFile::NotCovered);
    }
    let symbols = checked_records(&decoded.coverage, &mut decoded.sections).map_err(UnusableFile::Damaged)?;
    let index = FileSymbolIndex {
        schema_version: SchemaVersion::CURRENT,
        file: path.to_path_buf(),
        language,
        file_hash: String::new(),
        completed_passes: Vec::new(),
        symbols,
        imports: Vec::new(),
        exports: Vec::new(),
        diagnostics: Vec::new(),
        occurrences: Vec::new(),
        reference_coverage: Vec::new(),
        reexports: None,
        comparison: None,
        input_reads: None,
        parsed_with_recovery: decoded.sections.parsed_with_recovery,
    };
    let mut result = project(index, query).finish(query, false);
    let prefix = result.name_prefix().to_owned();
    for record in &mut result.index.symbols {
        if let Some(in_file) = record.identity.qualified_name.strip_prefix(&prefix) {
            record.identity.qualified_name = in_file.to_owned();
        }
    }
    Ok(result.index.symbols)
}

#[cfg(test)]
mod tests;
