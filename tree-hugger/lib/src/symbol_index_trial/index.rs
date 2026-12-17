//! The trial's first-pass symbol index: tables beside a private layout-1
//! analysis cache, staged against a capture token and published by one
//! guarded head update, and the stored read paths the design measures.
//!
//! Disposable: Phase 3 promotes this DDL, with the measured retention and
//! lookup decisions, into the design topic.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::Path;

use rusqlite::{Connection, OptionalExtension, Transaction, params};
use serde::Serialize;

use super::model::{AnalyzedFile, Link, PublicRoutes, Suggestion};
use crate::glob_match;
use crate::package::references::{EvidenceKind, RouteKind, Tier};
use crate::shared::SymbolKindV2;

/// The projection revision stamped on every fact row.
pub const PROJECTION_REVISION: i64 = 1;

/// Files per declaration staging transaction.
pub const FILE_BATCH: usize = 32;
/// Link rows per staging transaction.
pub const LINK_BATCH: usize = 4096;

/// The first-pass layout. `path_key` columns hold native path bytes;
/// `spelling` is the portable `/`-separated display path.
pub const DDL: &str = r#"
CREATE TABLE IF NOT EXISTS trial_checkout (
    checkout_id INTEGER PRIMARY KEY,
    root_key BLOB NOT NULL UNIQUE,
    last_use INTEGER NOT NULL
) STRICT;
CREATE TABLE IF NOT EXISTS trial_scope (
    scope_id INTEGER PRIMARY KEY,
    checkout_id INTEGER NOT NULL REFERENCES trial_checkout ON DELETE CASCADE,
    kind TEXT NOT NULL CHECK (kind IN ('package', 'area', 'checkout')),
    root_key BLOB NOT NULL,
    declarations_head INTEGER,
    links_head INTEGER,
    UNIQUE (checkout_id, kind, root_key)
) STRICT;
CREATE TABLE IF NOT EXISTS trial_capture (
    capture_id INTEGER PRIMARY KEY,
    scope_id INTEGER NOT NULL REFERENCES trial_scope ON DELETE CASCADE,
    family TEXT NOT NULL CHECK (family IN ('declarations', 'links')),
    state TEXT NOT NULL CHECK (state IN ('staging', 'complete', 'superseded')),
    claim BLOB NOT NULL,
    declarations INTEGER REFERENCES trial_capture,
    observed_at INTEGER NOT NULL,
    last_use INTEGER NOT NULL
) STRICT;
CREATE TABLE IF NOT EXISTS trial_capture_input (
    capture_id INTEGER NOT NULL REFERENCES trial_capture ON DELETE CASCADE,
    kind TEXT NOT NULL,
    path_key BLOB NOT NULL,
    digest TEXT,
    PRIMARY KEY (capture_id, kind, path_key)
) STRICT, WITHOUT ROWID;
CREATE INDEX IF NOT EXISTS trial_capture_input_path ON trial_capture_input (path_key);
CREATE TABLE IF NOT EXISTS trial_file_version (
    file_version_id INTEGER PRIMARY KEY,
    scope_id INTEGER NOT NULL REFERENCES trial_scope ON DELETE CASCADE,
    path_key BLOB NOT NULL,
    analysis_key TEXT,
    spelling TEXT NOT NULL,
    read_state TEXT NOT NULL CHECK (read_state IN ('analyzed', 'inaccessible')),
    UNIQUE (scope_id, path_key, analysis_key)
) STRICT;
CREATE INDEX IF NOT EXISTS trial_file_version_analysis ON trial_file_version (analysis_key);
CREATE TABLE IF NOT EXISTS trial_capture_file (
    capture_id INTEGER NOT NULL REFERENCES trial_capture ON DELETE CASCADE,
    file_version_id INTEGER NOT NULL REFERENCES trial_file_version,
    PRIMARY KEY (capture_id, file_version_id)
) STRICT, WITHOUT ROWID;
CREATE INDEX IF NOT EXISTS trial_capture_file_version ON trial_capture_file (file_version_id);
CREATE TABLE IF NOT EXISTS trial_symbol_fact (
    analysis_key TEXT NOT NULL,
    revision INTEGER NOT NULL,
    kind INTEGER NOT NULL,
    qualified_name TEXT NOT NULL,
    ordinal INTEGER NOT NULL,
    name TEXT NOT NULL,
    authored_struct INTEGER NOT NULL CHECK (authored_struct IN (0, 1)),
    docblocked INTEGER CHECK (docblocked IN (0, 1)),
    commented INTEGER CHECK (commented IN (0, 1)),
    local INTEGER NOT NULL CHECK (local IN (0, 1)),
    start_byte INTEGER NOT NULL,
    end_byte INTEGER NOT NULL,
    start_line INTEGER NOT NULL,
    start_column INTEGER NOT NULL,
    PRIMARY KEY (analysis_key, revision, kind, qualified_name, ordinal)
) STRICT, WITHOUT ROWID;
CREATE INDEX IF NOT EXISTS trial_symbol_fact_name ON trial_symbol_fact (analysis_key, name);
CREATE INDEX IF NOT EXISTS trial_symbol_fact_flags ON trial_symbol_fact (kind, docblocked, commented);
CREATE TABLE IF NOT EXISTS trial_symbol_instance (
    instance_id INTEGER PRIMARY KEY,
    file_version_id INTEGER NOT NULL REFERENCES trial_file_version,
    kind INTEGER NOT NULL,
    qualified_name TEXT NOT NULL,
    ordinal INTEGER NOT NULL,
    symbol_id TEXT NOT NULL,
    name TEXT NOT NULL,
    UNIQUE (file_version_id, kind, qualified_name, ordinal)
) STRICT;
CREATE INDEX IF NOT EXISTS trial_symbol_instance_name ON trial_symbol_instance (name);
CREATE INDEX IF NOT EXISTS trial_symbol_instance_qualified ON trial_symbol_instance (qualified_name);
CREATE TABLE IF NOT EXISTS trial_public_name (
    capture_id INTEGER NOT NULL REFERENCES trial_capture ON DELETE CASCADE,
    spelling TEXT NOT NULL,
    instance_id INTEGER NOT NULL REFERENCES trial_symbol_instance,
    alias INTEGER NOT NULL CHECK (alias IN (0, 1)),
    PRIMARY KEY (capture_id, spelling, instance_id)
) STRICT, WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS trial_public_route_step (
    capture_id INTEGER NOT NULL REFERENCES trial_capture ON DELETE CASCADE,
    spelling TEXT NOT NULL,
    instance_id INTEGER NOT NULL,
    ordinal INTEGER NOT NULL,
    kind INTEGER NOT NULL,
    file_version_id INTEGER NOT NULL REFERENCES trial_file_version,
    line INTEGER NOT NULL,
    PRIMARY KEY (capture_id, spelling, instance_id, ordinal)
) STRICT, WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS trial_suggestion (
    capture_id INTEGER NOT NULL REFERENCES trial_capture ON DELETE CASCADE,
    rank INTEGER NOT NULL,
    spelling TEXT NOT NULL,
    instance_id INTEGER NOT NULL REFERENCES trial_symbol_instance,
    PRIMARY KEY (capture_id, rank)
) STRICT, WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS trial_reference_site (
    site_id INTEGER PRIMARY KEY,
    capture_id INTEGER NOT NULL REFERENCES trial_capture ON DELETE CASCADE,
    source_file_version_id INTEGER NOT NULL REFERENCES trial_file_version,
    owner_instance_id INTEGER REFERENCES trial_symbol_instance,
    region_start INTEGER NOT NULL,
    target_instance_id INTEGER NOT NULL REFERENCES trial_symbol_instance,
    kind INTEGER NOT NULL,
    tier INTEGER NOT NULL,
    start_byte INTEGER NOT NULL,
    end_byte INTEGER NOT NULL,
    line INTEGER NOT NULL,
    column INTEGER NOT NULL,
    written TEXT NOT NULL
) STRICT;
CREATE INDEX IF NOT EXISTS trial_reference_site_target ON trial_reference_site (capture_id, target_instance_id);
CREATE INDEX IF NOT EXISTS trial_reference_site_owner ON trial_reference_site (capture_id, owner_instance_id);
CREATE INDEX IF NOT EXISTS trial_reference_site_source ON trial_reference_site (capture_id, source_file_version_id);
CREATE TABLE IF NOT EXISTS trial_reference_route_step (
    site_id INTEGER NOT NULL REFERENCES trial_reference_site ON DELETE CASCADE,
    ordinal INTEGER NOT NULL,
    kind INTEGER NOT NULL,
    file_version_id INTEGER NOT NULL REFERENCES trial_file_version,
    start_byte INTEGER NOT NULL,
    line INTEGER NOT NULL,
    PRIMARY KEY (site_id, ordinal)
) STRICT, WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS trial_index_coverage (
    capture_id INTEGER NOT NULL REFERENCES trial_capture ON DELETE CASCADE,
    family TEXT NOT NULL,
    revision INTEGER NOT NULL,
    state TEXT NOT NULL CHECK (state IN ('complete', 'partial', 'pending')),
    rows INTEGER NOT NULL,
    details TEXT NOT NULL,
    PRIMARY KEY (capture_id, family)
) STRICT, WITHOUT ROWID;
"#;

/// The trial tables' names, for size attribution.
pub const TABLES: [&str; 14] = [
    "trial_checkout",
    "trial_scope",
    "trial_capture",
    "trial_capture_input",
    "trial_file_version",
    "trial_capture_file",
    "trial_symbol_fact",
    "trial_symbol_instance",
    "trial_public_name",
    "trial_public_route_step",
    "trial_suggestion",
    "trial_reference_site",
    "trial_reference_route_step",
    "trial_index_coverage",
];

/// Which head a capture publishes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Family {
    Declarations,
    Links,
}

impl Family {
    fn name(self) -> &'static str {
        match self {
            Self::Declarations => "declarations",
            Self::Links => "links",
        }
    }

    fn head(self) -> &'static str {
        match self {
            Self::Declarations => "declarations_head",
            Self::Links => "links_head",
        }
    }
}

/// A staging capture and the token every write to it must carry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Claim {
    pub capture: i64,
    pub scope: i64,
    pub family: Family,
    pub token: Vec<u8>,
}

/// Why a publication was refused.
#[derive(Debug)]
pub enum PublishError {
    Sqlite(rusqlite::Error),
    /// A newer claim superseded this one, or the capture was cleared.
    Superseded,
}

impl From<rusqlite::Error> for PublishError {
    fn from(error: rusqlite::Error) -> Self {
        Self::Sqlite(error)
    }
}

impl std::fmt::Display for PublishError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Sqlite(error) => write!(f, "{error}"),
            Self::Superseded => write!(f, "the claim was superseded"),
        }
    }
}

/// Rows a staging step wrote.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct Written {
    pub facts: usize,
    pub file_versions: usize,
    pub instances: usize,
    pub capture_files: usize,
    pub public_names: usize,
    pub suggestions: usize,
    pub sites: usize,
    pub route_steps: usize,
    pub transactions: usize,
}

/// One declaration a stored query returned, in result order.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct Match {
    pub relative: String,
    pub start_byte: i64,
    pub symbol_id: String,
    pub qualified_name: String,
}

/// A stored selector: the planned query contract's predicates.
#[derive(Debug, Clone, Default)]
pub struct StoredQuery<'a> {
    pub name: &'a str,
    /// Kinds to match; `None` is the authored `struct` predicate.
    pub kinds: Vec<Option<SymbolKindV2>>,
    pub docblocked: Option<bool>,
    pub commented: Option<bool>,
    pub depends_on: Vec<&'a str>,
    pub dependants: Vec<&'a str>,
}

/// A stored link as `stored_links` returns it: source path, owner and
/// target symbol IDs, target path, kind, tier, site start byte, written
/// text, and route steps (kind, path, line).
pub type StoredLink = (String, Option<String>, String, String, i64, i64, i64, String, Vec<(i64, String, i64)>);

/// A stored link before its route steps are attached.
type SiteRow = (String, Option<String>, String, String, i64, i64, i64, String);

/// A declaration's kind code and its `struct`, docblock and comment flags.
type InstanceFlags = (i64, bool, Option<bool>, Option<bool>);

/// The trial index over one database file.
pub struct TrialIndex {
    pub conn: Connection,
    next_token: u64,
}

fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

/// The kind's discriminant: compact, and stable within one build.
pub fn kind_code(kind: SymbolKindV2) -> i64 {
    kind as i64
}

fn evidence_code(kind: EvidenceKind) -> i64 {
    kind as i64
}

fn tier_code(tier: Tier) -> i64 {
    tier as i64
}

fn route_code(kind: RouteKind) -> i64 {
    kind as i64
}

/// Native path bytes, the key every path column joins on.
pub fn path_key(path: &Path) -> Vec<u8> {
    path.as_os_str().as_encoded_bytes().to_vec()
}

impl TrialIndex {
    /// Opens `path` (created when absent) and installs the trial tables.
    ///
    /// ## Errors
    ///
    /// Any SQLite failure.
    pub fn open(path: &Path) -> rusqlite::Result<Self> {
        let conn = Connection::open(path)?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        conn.execute_batch(DDL)?;
        Ok(Self { conn, next_token: 0 })
    }

    /// Opens `path` read-only with a zero busy timeout, for stored reads.
    ///
    /// ## Errors
    ///
    /// Any SQLite failure, including a missing database.
    pub fn open_read_only(path: &Path) -> rusqlite::Result<Self> {
        let conn = Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        conn.busy_timeout(std::time::Duration::ZERO)?;
        Ok(Self { conn, next_token: 0 })
    }

    /// The scope row for `root` (its checkout created as needed).
    ///
    /// ## Errors
    ///
    /// Any SQLite failure.
    pub fn scope(&self, checkout_root: &Path, kind: &str, root: &Path) -> rusqlite::Result<i64> {
        self.conn.execute(
            "INSERT INTO trial_checkout (root_key, last_use) VALUES (?1, ?2) ON CONFLICT (root_key) DO UPDATE SET last_use = ?2",
            params![path_key(checkout_root), now()],
        )?;
        let checkout: i64 =
            self.conn.query_row("SELECT checkout_id FROM trial_checkout WHERE root_key = ?1", [path_key(checkout_root)], |row| row.get(0))?;
        self.conn.execute(
            "INSERT OR IGNORE INTO trial_scope (checkout_id, kind, root_key) VALUES (?1, ?2, ?3)",
            params![checkout, kind, path_key(root)],
        )?;
        self.conn.query_row(
            "SELECT scope_id FROM trial_scope WHERE checkout_id = ?1 AND kind = ?2 AND root_key = ?3",
            params![checkout, kind, path_key(root)],
            |row| row.get(0),
        )
    }

    /// Opens a staging capture; any earlier staging capture of the same
    /// scope and family is superseded.
    ///
    /// ## Errors
    ///
    /// Any SQLite failure.
    pub fn claim(&mut self, scope: i64, family: Family, declarations: Option<i64>) -> rusqlite::Result<Claim> {
        self.next_token += 1;
        let token: Vec<u8> = format!("{}:{}:{}", std::process::id(), now(), self.next_token).into_bytes();
        let transaction = self.conn.transaction()?;
        transaction.execute(
            "UPDATE trial_capture SET state = 'superseded' WHERE scope_id = ?1 AND family = ?2 AND state = 'staging'",
            params![scope, family.name()],
        )?;
        transaction.execute(
            "INSERT INTO trial_capture (scope_id, family, state, claim, declarations, observed_at, last_use) VALUES (?1, ?2, 'staging', ?3, ?4, ?5, ?5)",
            params![scope, family.name(), token, declarations, now()],
        )?;
        let capture = transaction.last_insert_rowid();
        transaction.commit()?;
        Ok(Claim { capture, scope, family, token })
    }

    fn check_claim(transaction: &Transaction<'_>, claim: &Claim) -> Result<(), PublishError> {
        let state: Option<(String, Vec<u8>)> = transaction
            .query_row("SELECT state, claim FROM trial_capture WHERE capture_id = ?1", [claim.capture], |row| {
                Ok((row.get(0)?, row.get(1)?))
            })
            .optional()?;
        match state {
            Some((state, token)) if state == "staging" && token == claim.token => Ok(()),
            _ => Err(PublishError::Superseded),
        }
    }

    /// Records each captured input (source digest per path) of the capture.
    ///
    /// ## Errors
    ///
    /// A superseded claim, or any SQLite failure.
    pub fn stage_inputs(&mut self, claim: &Claim, inputs: &[(&str, Vec<u8>, Option<String>)]) -> Result<(), PublishError> {
        let transaction = self.conn.transaction()?;
        Self::check_claim(&transaction, claim)?;
        {
            let mut insert = transaction
                .prepare_cached("INSERT OR REPLACE INTO trial_capture_input (capture_id, kind, path_key, digest) VALUES (?1, ?2, ?3, ?4)")?;
            for (kind, key, digest) in inputs {
                insert.execute(params![claim.capture, kind, key, digest])?;
            }
        }
        transaction.commit()?;
        Ok(())
    }

    /// Stages `files` into a declarations capture in transactions of
    /// [`FILE_BATCH`] files: shared facts once per analysis, one file
    /// version per path and content, instances per file version.
    ///
    /// ## Errors
    ///
    /// A superseded claim, or any SQLite failure.
    pub fn stage_files(&mut self, claim: &Claim, files: &[AnalyzedFile]) -> Result<Written, PublishError> {
        let mut written = Written::default();
        for batch in files.chunks(FILE_BATCH) {
            let transaction = self.conn.transaction()?;
            Self::check_claim(&transaction, claim)?;
            for file in batch {
                stage_file(&transaction, claim, file, &mut written)?;
            }
            transaction.commit()?;
            written.transactions += 1;
        }
        Ok(written)
    }

    /// Stages the public names and the bounded suggestion projection of a
    /// declarations capture.
    ///
    /// ## Errors
    ///
    /// A superseded claim, or any SQLite failure.
    pub fn stage_public(&mut self, claim: &Claim, routes: &PublicRoutes, suggestions: &[Suggestion]) -> Result<Written, PublishError> {
        let mut written = Written::default();
        let transaction = self.conn.transaction()?;
        Self::check_claim(&transaction, claim)?;
        let instances = instance_ids(&transaction, claim.capture)?;
        let versions = file_versions(&transaction, claim.capture)?;
        {
            let mut name = transaction.prepare_cached(
                "INSERT OR IGNORE INTO trial_public_name (capture_id, spelling, instance_id, alias) VALUES (?1, ?2, ?3, ?4)",
            )?;
            let mut step = transaction.prepare_cached(
                "INSERT OR IGNORE INTO trial_public_route_step (capture_id, spelling, instance_id, ordinal, kind, file_version_id, line) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            )?;
            for public in &routes.names {
                let Some(&instance) = instances.get(public.target.as_str()) else { continue };
                written.public_names += name.execute(params![claim.capture, public.spelling, instance, public.alias])?;
                for (ordinal, (kind, relative, line)) in public.route.iter().enumerate() {
                    let Some(&version) = versions.get(relative.as_str()) else { continue };
                    written.route_steps +=
                        step.execute(params![claim.capture, public.spelling, instance, ordinal as i64, route_code(*kind), version, line])?;
                }
            }
            transaction.execute("DELETE FROM trial_suggestion WHERE capture_id = ?1", [claim.capture])?;
            let mut suggestion = transaction.prepare_cached(
                "INSERT INTO trial_suggestion (capture_id, rank, spelling, instance_id) VALUES (?1, ?2, ?3, ?4)",
            )?;
            for (rank, item) in suggestions.iter().enumerate() {
                let Some(&instance) = instances.get(item.target.as_str()) else { continue };
                written.suggestions += suggestion.execute(params![claim.capture, rank as i64, item.spelling, instance])?;
            }
        }
        transaction.commit()?;
        written.transactions += 1;
        Ok(written)
    }

    /// Stages `links` into a links capture pinned to its declarations
    /// capture, in transactions of [`LINK_BATCH`] rows. A link whose owner
    /// or target has no instance in that capture is skipped and counted.
    ///
    /// ## Errors
    ///
    /// A superseded claim, or any SQLite failure.
    pub fn stage_links(&mut self, claim: &Claim, links: &[Link]) -> Result<(Written, usize), PublishError> {
        let mut written = Written::default();
        let mut unbound = 0;
        let declarations: i64 =
            self.conn.query_row("SELECT declarations FROM trial_capture WHERE capture_id = ?1", [claim.capture], |row| row.get(0))?;
        let (instances, versions) = {
            let transaction = self.conn.transaction()?;
            let found = (instance_ids(&transaction, declarations)?, file_versions(&transaction, declarations)?);
            transaction.commit()?;
            found
        };
        for batch in links.chunks(LINK_BATCH) {
            let transaction = self.conn.transaction()?;
            Self::check_claim(&transaction, claim)?;
            {
                let mut site = transaction.prepare_cached(
                    "INSERT INTO trial_reference_site (capture_id, source_file_version_id, owner_instance_id, region_start, target_instance_id, kind, tier, start_byte, end_byte, line, column, written) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
                )?;
                let mut step = transaction.prepare_cached(
                    "INSERT INTO trial_reference_route_step (site_id, ordinal, kind, file_version_id, start_byte, line) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                )?;
                for link in batch {
                    let (Some(&source), Some(&target)) = (versions.get(link.source.as_str()), instances.get(link.target.as_str())) else {
                        unbound += 1;
                        continue;
                    };
                    let owner = match &link.owner {
                        Some(owner) => match instances.get(owner.as_str()) {
                            Some(&owner) => Some(owner),
                            None => {
                                unbound += 1;
                                continue;
                            }
                        },
                        None => None,
                    };
                    site.execute(params![
                        claim.capture,
                        source,
                        owner,
                        link.region_start,
                        target,
                        evidence_code(link.kind),
                        tier_code(link.tier),
                        link.start_byte,
                        link.end_byte,
                        link.line,
                        link.column,
                        link.written
                    ])?;
                    let site_id = transaction.last_insert_rowid();
                    written.sites += 1;
                    for (ordinal, (kind, relative, start, line)) in link.route.iter().enumerate() {
                        let Some(&version) = versions.get(relative.as_str()) else { continue };
                        written.route_steps += step.execute(params![site_id, ordinal as i64, route_code(*kind), version, start, line])?;
                    }
                }
            }
            transaction.commit()?;
            written.transactions += 1;
        }
        Ok((written, unbound))
    }

    /// Publishes `claim`: checks its token, moves the scope's head, writes
    /// the coverage marker and supersedes the previous head, in one
    /// transaction. A `partial` publication (an early advisory batch) moves
    /// the head but keeps the capture staging, so later batches still write
    /// to it under the same token.
    ///
    /// ## Errors
    ///
    /// A superseded claim, or any SQLite failure.
    pub fn publish(&mut self, claim: &Claim, state: &str, rows: usize, details: &str) -> Result<Option<i64>, PublishError> {
        let complete = state == "complete";
        let transaction = self.conn.transaction()?;
        Self::check_claim(&transaction, claim)?;
        let previous: Option<i64> = transaction.query_row(
            &format!("SELECT {} FROM trial_scope WHERE scope_id = ?1", claim.family.head()),
            [claim.scope],
            |row| row.get(0),
        )?;
        // A partial batch never replaces an earlier complete snapshot.
        let replaces = complete || previous.is_none_or(|previous| previous == claim.capture);
        if replaces {
            transaction
                .execute(&format!("UPDATE trial_scope SET {} = ?1 WHERE scope_id = ?2", claim.family.head()), params![claim.capture, claim.scope])?;
        }
        if complete {
            transaction.execute("UPDATE trial_capture SET state = 'complete' WHERE capture_id = ?1", [claim.capture])?;
        }
        transaction.execute(
            "INSERT OR REPLACE INTO trial_index_coverage (capture_id, family, revision, state, rows, details) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![claim.capture, claim.family.name(), PROJECTION_REVISION, state, rows as i64, details],
        )?;
        if let Some(previous) = previous.filter(|previous| complete && *previous != claim.capture) {
            transaction.execute("UPDATE trial_capture SET state = 'superseded' WHERE capture_id = ?1", [previous])?;
        }
        transaction.commit()?;
        Ok(previous)
    }

    /// The published head of `scope` for `family`.
    ///
    /// ## Errors
    ///
    /// Any SQLite failure.
    pub fn head(&self, scope: i64, family: Family) -> rusqlite::Result<Option<i64>> {
        self.conn.query_row(&format!("SELECT {} FROM trial_scope WHERE scope_id = ?1", family.head()), [scope], |row| row.get(0))
    }

    /// Deletes superseded captures and every row only they held, in
    /// bounded chunks. Returns the number of rows deleted.
    ///
    /// ## Errors
    ///
    /// Any SQLite failure.
    pub fn cleanup(&mut self) -> rusqlite::Result<usize> {
        let mut deleted = 0;
        let transaction = self.conn.transaction()?;
        // Superseded captures no live links capture is pinned to.
        transaction.execute_batch(
            "CREATE TEMP TABLE IF NOT EXISTS trial_dead (capture_id INTEGER PRIMARY KEY);
             DELETE FROM trial_dead;
             INSERT INTO trial_dead SELECT capture_id FROM trial_capture WHERE state = 'superseded'
                 AND capture_id NOT IN (SELECT declarations FROM trial_capture WHERE declarations IS NOT NULL AND state != 'superseded');",
        )?;
        deleted += transaction.execute(
            "DELETE FROM trial_reference_route_step WHERE site_id IN (SELECT site_id FROM trial_reference_site WHERE capture_id IN (SELECT capture_id FROM trial_dead))",
            [],
        )?;
        deleted += transaction.execute("DELETE FROM trial_reference_site WHERE capture_id IN (SELECT capture_id FROM trial_dead)", [])?;
        for table in ["trial_public_route_step", "trial_public_name", "trial_suggestion", "trial_capture_file", "trial_capture_input", "trial_index_coverage"] {
            deleted += transaction.execute(&format!("DELETE FROM {table} WHERE capture_id IN (SELECT capture_id FROM trial_dead)"), [])?;
        }
        deleted += transaction.execute("DELETE FROM trial_capture WHERE capture_id IN (SELECT capture_id FROM trial_dead)", [])?;
        deleted += transaction.execute(
            "DELETE FROM trial_symbol_instance WHERE file_version_id NOT IN (SELECT file_version_id FROM trial_capture_file)",
            [],
        )?;
        deleted += transaction.execute(
            "DELETE FROM trial_file_version WHERE file_version_id NOT IN (SELECT file_version_id FROM trial_capture_file)",
            [],
        )?;
        deleted += transaction.execute(
            "DELETE FROM trial_symbol_fact WHERE analysis_key NOT IN (SELECT analysis_key FROM trial_file_version WHERE analysis_key IS NOT NULL)",
            [],
        )?;
        transaction.commit()?;
        Ok(deleted)
    }

    /// The declarations of `capture` that `query` selects, in result order
    /// (path, declaration start, ID), each once.
    ///
    /// ## Errors
    ///
    /// Any SQLite failure.
    pub fn query(&self, declarations: i64, links: Option<i64>, query: &StoredQuery<'_>) -> rusqlite::Result<Vec<Match>> {
        let mut selected = self.select(declarations, query.name)?;
        if !query.kinds.is_empty() || query.docblocked.is_some() || query.commented.is_some() {
            let flags = self.flags(&selected)?;
            selected.retain(|instance| {
                let Some((kind, authored_struct, docblocked, commented)) = flags.get(instance) else { return false };
                let kind_ok = query.kinds.is_empty()
                    || query.kinds.iter().any(|wanted| match wanted {
                        Some(wanted) => kind_code(*wanted) == *kind,
                        None => *authored_struct,
                    });
                kind_ok
                    && query.docblocked.is_none_or(|wanted| *docblocked == Some(wanted))
                    && query.commented.is_none_or(|wanted| *commented == Some(wanted))
            });
        }
        if !query.depends_on.is_empty() || !query.dependants.is_empty() {
            let Some(links) = links else { return Ok(Vec::new()) };
            if !query.depends_on.is_empty() {
                let mut targets = BTreeSet::new();
                for pattern in &query.depends_on {
                    targets.extend(self.select(declarations, pattern)?);
                }
                let owners = self.related(links, "target_instance_id", "owner_instance_id", &targets)?;
                selected.retain(|instance| owners.contains(instance));
            }
            if !query.dependants.is_empty() {
                let mut owners = BTreeSet::new();
                for pattern in &query.dependants {
                    owners.extend(self.select(declarations, pattern)?);
                }
                let targets = self.related(links, "owner_instance_id", "target_instance_id", &owners)?;
                selected.retain(|instance| targets.contains(instance));
            }
        }
        self.materialize(&selected)
    }

    /// The instances of `capture` whose in-file or alias qualification and
    /// path match `pattern`. A wildcard-free name is one index probe; a
    /// glob scans the range of its literal prefix.
    ///
    /// ## Errors
    ///
    /// Any SQLite failure.
    pub fn select(&self, capture: i64, pattern: &str) -> rusqlite::Result<BTreeSet<i64>> {
        let (path, name) = match pattern.rsplit_once('#') {
            Some((path, name)) => (Some(path), name),
            None => (None, pattern),
        };
        let prefix = name.split('*').next().unwrap_or_default();
        let exact = !name.contains('*');
        let mut found = BTreeSet::new();
        let mut keep = |instance: i64, qualified: String, spelling: String| {
            if path.is_none_or(|path| glob_match(path, &spelling)) && glob_match(name, &qualified) {
                found.insert(instance);
            }
        };
        let in_file = if exact {
            "SELECT i.instance_id, i.qualified_name, v.spelling FROM trial_symbol_instance i JOIN trial_capture_file c ON c.capture_id = ?1 AND c.file_version_id = i.file_version_id JOIN trial_file_version v ON v.file_version_id = i.file_version_id WHERE i.qualified_name = ?2"
        } else {
            "SELECT i.instance_id, i.qualified_name, v.spelling FROM trial_symbol_instance i JOIN trial_capture_file c ON c.capture_id = ?1 AND c.file_version_id = i.file_version_id JOIN trial_file_version v ON v.file_version_id = i.file_version_id WHERE i.qualified_name >= ?2 AND i.qualified_name < ?2 || char(1114111)"
        };
        let mut statement = self.conn.prepare_cached(in_file)?;
        let rows = statement.query_map(params![capture, prefix], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?;
        for row in rows {
            let (instance, qualified, spelling) = row?;
            keep(instance, qualified, spelling);
        }
        let aliases = if exact {
            "SELECT p.instance_id, p.spelling, v.spelling FROM trial_public_name p JOIN trial_symbol_instance i ON i.instance_id = p.instance_id JOIN trial_file_version v ON v.file_version_id = i.file_version_id WHERE p.capture_id = ?1 AND p.spelling = ?2"
        } else {
            "SELECT p.instance_id, p.spelling, v.spelling FROM trial_public_name p JOIN trial_symbol_instance i ON i.instance_id = p.instance_id JOIN trial_file_version v ON v.file_version_id = i.file_version_id WHERE p.capture_id = ?1 AND p.spelling >= ?2 AND p.spelling < ?2 || char(1114111)"
        };
        let mut statement = self.conn.prepare_cached(aliases)?;
        let rows = statement.query_map(params![capture, prefix], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?;
        for row in rows {
            let (instance, spelling, path_spelling) = row?;
            keep(instance, spelling, path_spelling);
        }
        Ok(found)
    }

    fn flags(&self, instances: &BTreeSet<i64>) -> rusqlite::Result<HashMap<i64, InstanceFlags>> {
        let mut statement = self.conn.prepare_cached(
            "SELECT f.kind, f.authored_struct, f.docblocked, f.commented FROM trial_symbol_instance i JOIN trial_file_version v ON v.file_version_id = i.file_version_id JOIN trial_symbol_fact f ON f.analysis_key = v.analysis_key AND f.revision = ?2 AND f.kind = i.kind AND f.qualified_name = i.qualified_name AND f.ordinal = i.ordinal WHERE i.instance_id = ?1",
        )?;
        let mut flags = HashMap::new();
        for &instance in instances {
            if let Some(row) = statement
                .query_row(params![instance, PROJECTION_REVISION], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)))
                .optional()?
            {
                flags.insert(instance, row);
            }
        }
        Ok(flags)
    }

    /// The `to` endpoints of `capture`'s sites whose `from` endpoint is in
    /// `endpoints`; an ownerless site contributes no owner.
    fn related(&self, capture: i64, from: &str, to: &str, endpoints: &BTreeSet<i64>) -> rusqlite::Result<HashSet<i64>> {
        let mut statement = self
            .conn
            .prepare_cached(&format!("SELECT DISTINCT {to} FROM trial_reference_site WHERE capture_id = ?1 AND {from} = ?2 AND {to} IS NOT NULL"))?;
        let mut found = HashSet::new();
        for &endpoint in endpoints {
            for row in statement.query_map(params![capture, endpoint], |row| row.get(0))? {
                found.insert(row?);
            }
        }
        Ok(found)
    }

    fn materialize(&self, instances: &BTreeSet<i64>) -> rusqlite::Result<Vec<Match>> {
        let mut statement = self.conn.prepare_cached(
            "SELECT v.spelling, f.start_byte, i.symbol_id, i.qualified_name FROM trial_symbol_instance i JOIN trial_file_version v ON v.file_version_id = i.file_version_id JOIN trial_symbol_fact f ON f.analysis_key = v.analysis_key AND f.revision = ?2 AND f.kind = i.kind AND f.qualified_name = i.qualified_name AND f.ordinal = i.ordinal WHERE i.instance_id = ?1",
        )?;
        let mut found = Vec::new();
        for &instance in instances {
            found.push(statement.query_row(params![instance, PROJECTION_REVISION], |row| {
                Ok(Match { relative: row.get(0)?, start_byte: row.get(1)?, symbol_id: row.get(2)?, qualified_name: row.get(3)? })
            })?);
        }
        found.sort();
        found.dedup();
        Ok(found)
    }

    /// The stored links of `capture` as the model holds them, for the
    /// round-trip check.
    ///
    /// ## Errors
    ///
    /// Any SQLite failure.
    pub fn stored_links(&self, capture: i64) -> rusqlite::Result<Vec<StoredLink>> {
        let mut statement = self.conn.prepare(
            "SELECT s.site_id, v.spelling, o.symbol_id, t.symbol_id, tv.spelling, s.kind, s.tier, s.start_byte, s.written FROM trial_reference_site s JOIN trial_file_version v ON v.file_version_id = s.source_file_version_id LEFT JOIN trial_symbol_instance o ON o.instance_id = s.owner_instance_id JOIN trial_symbol_instance t ON t.instance_id = s.target_instance_id JOIN trial_file_version tv ON tv.file_version_id = t.file_version_id WHERE s.capture_id = ?1",
        )?;
        let mut steps = self.conn.prepare(
            "SELECT r.kind, v.spelling, r.line FROM trial_reference_route_step r JOIN trial_file_version v ON v.file_version_id = r.file_version_id WHERE r.site_id = ?1 ORDER BY r.ordinal",
        )?;
        let rows: Vec<(i64, SiteRow)> = statement
            .query_map([capture], |row| {
                Ok((row.get(0)?, (row.get(1)?, row.get(2)?, row.get(3)?, row.get(4)?, row.get(5)?, row.get(6)?, row.get(7)?, row.get(8)?)))
            })?
            .collect::<rusqlite::Result<_>>()?;
        let mut found = Vec::new();
        for (site, (source, owner, target, target_path, kind, tier, start, written)) in rows {
            let route = steps.query_map([site], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?.collect::<rusqlite::Result<_>>()?;
            found.push((source, owner, target, target_path, kind, tier, start, written, route));
        }
        found.sort();
        Ok(found)
    }

    /// Up to `cap` stored suggestions of `capture` in rank order, each a
    /// spelling and its target's path and qualified name, keeping only rows
    /// whose target file `admitted` holds, deduplicated by spelling. The cap
    /// applies after admission, so denied rows never consume slots.
    ///
    /// ## Errors
    ///
    /// Any SQLite failure.
    pub fn stored_suggestions(&self, capture: i64, admitted: &HashSet<Vec<u8>>, cap: usize) -> rusqlite::Result<Vec<(String, String, String)>> {
        let mut statement = self.conn.prepare_cached(
            "SELECT s.spelling, v.spelling, v.path_key, i.qualified_name FROM trial_suggestion s JOIN trial_symbol_instance i ON i.instance_id = s.instance_id JOIN trial_file_version v ON v.file_version_id = i.file_version_id WHERE s.capture_id = ?1 ORDER BY s.rank",
        )?;
        let mut seen = HashSet::new();
        let mut found = Vec::new();
        let mut rows = statement.query([capture])?;
        while let Some(row) = rows.next()? {
            let key: Vec<u8> = row.get(2)?;
            if !admitted.contains(&key) {
                continue;
            }
            let spelling: String = row.get(0)?;
            if !seen.insert(spelling.clone()) {
                continue;
            }
            found.push((spelling, row.get(1)?, row.get(3)?));
            if found.len() == cap {
                break;
            }
        }
        Ok(found)
    }

    /// `EXPLAIN QUERY PLAN` of `sql`, one detail line per row.
    ///
    /// ## Errors
    ///
    /// Any SQLite failure.
    pub fn plan(&self, sql: &str) -> rusqlite::Result<Vec<String>> {
        let mut statement = self.conn.prepare(&format!("EXPLAIN QUERY PLAN {sql}"))?;
        let rows = statement.query_map([], |row| row.get::<_, String>(3))?;
        rows.collect()
    }
}

fn stage_file(transaction: &Transaction<'_>, claim: &Claim, file: &AnalyzedFile, written: &mut Written) -> rusqlite::Result<()> {
    {
        let mut fact = transaction.prepare_cached(
            "INSERT OR IGNORE INTO trial_symbol_fact (analysis_key, revision, kind, qualified_name, ordinal, name, authored_struct, docblocked, commented, local, start_byte, end_byte, start_line, start_column) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
        )?;
        for d in &file.declarations {
            written.facts += fact.execute(params![
                file.analysis_key,
                PROJECTION_REVISION,
                kind_code(d.kind()),
                d.qualified_name(),
                d.locator.2,
                d.name,
                d.authored_struct,
                d.docblocked,
                d.commented,
                d.local,
                d.span.start_byte,
                d.span.end_byte,
                d.span.start.line,
                d.span.start.column
            ])?;
        }
    }
    let inserted = transaction.execute(
        "INSERT OR IGNORE INTO trial_file_version (scope_id, path_key, analysis_key, spelling, read_state) VALUES (?1, ?2, ?3, ?4, 'analyzed')",
        params![claim.scope, path_key(&file.path), file.analysis_key, file.relative],
    )?;
    written.file_versions += inserted;
    let version: i64 = transaction.query_row(
        "SELECT file_version_id FROM trial_file_version WHERE scope_id = ?1 AND path_key = ?2 AND analysis_key = ?3",
        params![claim.scope, path_key(&file.path), file.analysis_key],
        |row| row.get(0),
    )?;
    if inserted > 0 {
        let mut instance = transaction.prepare_cached(
            "INSERT OR IGNORE INTO trial_symbol_instance (file_version_id, kind, qualified_name, ordinal, symbol_id, name) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        )?;
        for d in &file.declarations {
            written.instances += instance.execute(params![version, kind_code(d.kind()), d.qualified_name(), d.locator.2, d.id.0, d.name])?;
        }
    }
    written.capture_files +=
        transaction.execute("INSERT OR IGNORE INTO trial_capture_file (capture_id, file_version_id) VALUES (?1, ?2)", params![claim.capture, version])?;
    Ok(())
}

/// Instance IDs of `capture` by public symbol ID. Two declarations whose
/// IDs collide keep the first; the trial counts none.
fn instance_ids(transaction: &Transaction<'_>, capture: i64) -> rusqlite::Result<HashMap<String, i64>> {
    let mut statement = transaction.prepare_cached(
        "SELECT i.symbol_id, i.instance_id FROM trial_symbol_instance i JOIN trial_capture_file c ON c.file_version_id = i.file_version_id WHERE c.capture_id = ?1",
    )?;
    let rows = statement.query_map([capture], |row| Ok((row.get(0)?, row.get(1)?)))?;
    let mut found = HashMap::new();
    for row in rows {
        let (id, instance): (String, i64) = row?;
        found.entry(id).or_insert(instance);
    }
    Ok(found)
}

/// File version IDs of `capture` by display path.
fn file_versions(transaction: &Transaction<'_>, capture: i64) -> rusqlite::Result<HashMap<String, i64>> {
    let mut statement = transaction.prepare_cached(
        "SELECT v.spelling, v.file_version_id FROM trial_file_version v JOIN trial_capture_file c ON c.file_version_id = v.file_version_id WHERE c.capture_id = ?1",
    )?;
    let rows = statement.query_map([capture], |row| Ok((row.get(0)?, row.get(1)?)))?;
    rows.collect()
}
