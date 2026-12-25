//! The writer thread: up to [`BATCH_LIMIT`] queued jobs share one
//! `BEGIN IMMEDIATE` transaction, each inside its own savepoint so a failing
//! job leaves the others' changes in place. Every job is answered after the
//! transaction ends; when the commit fails, each gets that error.

use std::collections::BTreeMap;
use std::sync::mpsc::Receiver;

use rusqlite::{Connection, OptionalExtension, Transaction, TransactionBehavior, params};

use super::schema::{self, PROJECTION_REVISION, Projection};
use super::{
    AnalysisKey, BATCH_LIMIT, COLLECTION_INTERVAL_SECONDS, COLLECTION_LEASE_SECONDS, Clock, CollectionReport,
    Coverage, CoverageOrder, Finisher, IDLE_SECONDS, PathKey, ProjectionRepair, Projections, RepairOutcome, Reply,
    ScopePublication, StoreError, WriteBundle, WriteOutcome, finisher,
};
use crate::cache::storage::SECTION_WIRE_VERSION;

const LAST_COLLECTION: &str = "last_collection";
const COLLECTION_CLAIM: &str = "collection_claim";

pub(super) enum WriteJob {
    Publish(Box<WriteBundle>, Reply<WriteOutcome>),
    RepairProjections(Box<ProjectionRepair>, Reply<RepairOutcome>),
    Touch(Vec<AnalysisKey>, Reply<()>),
    /// Replaces `scope`'s whole mapping if its generation is still `seen`.
    PublishScope {
        scope: PathKey,
        seen: i64,
        files: Vec<(PathKey, AnalysisKey)>,
        reply: Reply<ScopePublication>,
    },
    /// Every root when a collection is due and now claimed; `None` otherwise.
    ClaimCollection(Reply<Option<Vec<ListedRoot>>>),
    /// Deletes each of `doomed` still as listed, then unreferenced idle
    /// analyses, and records the collection as done.
    Collect {
        doomed: Vec<ListedRoot>,
        reply: Reply<CollectionReport>,
    },
}

/// A package row as a collection claim listed it.
#[derive(Debug, Clone)]
pub(super) struct ListedRoot {
    pub(super) id: i64,
    pub(super) root: PathKey,
    pub(super) last_used: i64,
    pub(super) generation: i64,
}

impl WriteJob {
    fn execute(self, transaction: &mut Transaction<'_>, now: i64) -> Finisher {
        match self {
            WriteJob::Publish(bundle, reply) => {
                finisher(reply, in_savepoint(transaction, |c| publish(c, &bundle, now)))
            }
            WriteJob::RepairProjections(repair, reply) => {
                finisher(reply, in_savepoint(transaction, |c| repair_projections(c, &repair)))
            }
            WriteJob::Touch(keys, reply) => finisher(reply, in_savepoint(transaction, |c| touch(c, &keys, now))),
            WriteJob::PublishScope { scope, seen, files, reply } => {
                finisher(reply, in_savepoint(transaction, |c| publish_scope(c, &scope, seen, files, now)))
            }
            WriteJob::ClaimCollection(reply) => finisher(reply, in_savepoint(transaction, |c| claim(c, now))),
            WriteJob::Collect { doomed, reply } => {
                finisher(reply, in_savepoint(transaction, |c| collect(c, &doomed, now)))
            }
        }
    }

    fn fail(self, error: StoreError) {
        let finish = match self {
            WriteJob::Publish(_, reply) => finisher(reply, Err(error)),
            WriteJob::RepairProjections(_, reply) => finisher(reply, Err(error)),
            WriteJob::Touch(_, reply) => finisher(reply, Err(error)),
            WriteJob::PublishScope { reply, .. } => finisher(reply, Err(error)),
            WriteJob::ClaimCollection(reply) => finisher(reply, Err(error)),
            WriteJob::Collect { reply, .. } => finisher(reply, Err(error)),
        };
        finish(None);
    }
}

pub(super) fn run(mut connection: Connection, jobs: Receiver<WriteJob>, clock: Clock) {
    while let Ok(first) = jobs.recv() {
        let mut batch = vec![first];
        while batch.len() < BATCH_LIMIT {
            match jobs.try_recv() {
                Ok(job) => batch.push(job),
                Err(_) => break,
            }
        }
        execute_batch(&mut connection, batch, clock());
    }
}

pub(super) fn execute_batch(connection: &mut Connection, batch: Vec<WriteJob>, now: i64) {
    let mut transaction = match connection.transaction_with_behavior(TransactionBehavior::Immediate) {
        Ok(transaction) => transaction,
        Err(error) => {
            let error = schema::classify(error);
            for job in batch {
                job.fail(error.clone());
            }
            return;
        }
    };
    let finishers: Vec<Finisher> = batch.into_iter().map(|job| job.execute(&mut transaction, now)).collect();
    let end_error = transaction.commit().err().map(schema::classify);
    for finish in finishers {
        finish(end_error.clone());
    }
}

/// Runs `job` in a savepoint that is released on success and rolled back on
/// failure.
fn in_savepoint<T>(
    transaction: &mut Transaction<'_>,
    job: impl FnOnce(&Connection) -> rusqlite::Result<T>,
) -> Result<T, StoreError> {
    let savepoint = transaction.savepoint().map_err(schema::classify)?;
    let value = job(&savepoint).map_err(schema::classify)?;
    savepoint.commit().map_err(schema::classify)?;
    Ok(value)
}

/// The stored coverage, or `None` when it is not a decodable blob.
fn coverage_of(value: rusqlite::types::ValueRef<'_>) -> Option<Coverage> {
    match value {
        rusqlite::types::ValueRef::Blob(bytes) => Coverage::decode(bytes).ok(),
        _ => None,
    }
}

fn conversion_error(error: impl std::error::Error + Send + Sync + 'static) -> rusqlite::Error {
    rusqlite::Error::ToSqlConversionFailure(Box::new(error))
}

fn publish(connection: &Connection, bundle: &WriteBundle, now: i64) -> rusqlite::Result<WriteOutcome> {
    let key = &bundle.key.0[..];
    let stored = connection
        .prepare_cached("SELECT generation, coverage FROM analysis WHERE key = ?1")?
        .query_row([key], |row| Ok((row.get::<_, i64>(0)?, coverage_of(row.get_ref(1)?))))
        .optional()?;
    let generation = match stored {
        None => 1,
        Some((generation, _)) if bundle.replaces_invalid == Some(generation) => generation + 1,
        Some((generation, coverage)) => match coverage {
            // Undecodable stored coverage is invalid whatever it claimed.
            None => generation + 1,
            Some(stored) => match Coverage::order(&stored, &bundle.coverage) {
                CoverageOrder::WrittenCovers => generation + 1,
                CoverageOrder::StoredCovers => {
                    touch(connection, &[bundle.key], now)?;
                    return Ok(WriteOutcome::KeptStored);
                }
                CoverageOrder::Incomparable => return Ok(WriteOutcome::NeedsUnion { stored, generation }),
            },
        },
    };
    connection
        .prepare_cached(
            "INSERT INTO analysis (key, language, generation, coverage, last_used) VALUES (?1, ?2, ?3, ?4, ?5) \
             ON CONFLICT (key) DO UPDATE SET language = excluded.language, generation = excluded.generation, \
             coverage = excluded.coverage, last_used = excluded.last_used",
        )?
        .execute(params![
            key,
            bundle.language.name(),
            generation,
            bundle.coverage.encode(),
            now
        ])?;
    connection
        .prepare_cached("DELETE FROM section WHERE analysis_key = ?1")?
        .execute([key])?;
    let mut insert = connection.prepare_cached(
        "INSERT INTO section (analysis_key, kind, wire_version, generation, length, checksum, payload) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
    )?;
    for (kind, frame) in &bundle.sections {
        let length = i64::try_from(frame.length).map_err(conversion_error)?;
        insert.execute(params![
            key,
            kind.code(),
            SECTION_WIRE_VERSION,
            generation,
            length,
            &frame.checksum[..],
            &frame.payload
        ])?;
    }
    replace_projections(connection, key, generation, &bundle.projections)?;
    Ok(WriteOutcome::Written { generation })
}

/// A canonical byte encoding of projection rows for their digest: each field
/// is tagged by type and strings are length-prefixed, so distinct row lists
/// never encode alike.
#[derive(Default)]
struct Canonical(Vec<u8>);

impl Canonical {
    fn text(&mut self, text: &str) {
        self.0.push(b's');
        self.0.extend_from_slice(&(text.len() as u64).to_le_bytes());
        self.0.extend_from_slice(text.as_bytes());
    }

    fn integer(&mut self, value: i64) {
        self.0.push(b'i');
        self.0.extend_from_slice(&value.to_le_bytes());
    }

    fn optional_text(&mut self, text: Option<&str>) {
        match text {
            Some(text) => self.text(text),
            None => self.0.push(b'n'),
        }
    }

    fn digest(&self) -> [u8; 32] {
        biscuit_hash::blake3_hash_bytes(&self.0)
    }
}

fn replace_projections(
    connection: &Connection,
    key: &[u8],
    generation: i64,
    projections: &Projections,
) -> rusqlite::Result<()> {
    for projection in Projection::ALL {
        write_projection(connection, key, generation, projection, projections)?;
    }
    Ok(())
}

/// Rewrites the projections `repair` names when the analysis is still at
/// the generation its sections were read at; the guard keeps a repair from
/// marking rows of an analysis a concurrent publish replaced.
fn repair_projections(connection: &Connection, repair: &ProjectionRepair) -> rusqlite::Result<RepairOutcome> {
    let key = &repair.key.0[..];
    let stored = connection
        .prepare_cached("SELECT generation FROM analysis WHERE key = ?1")?
        .query_row([key], |row| row.get::<_, i64>(0))
        .optional()?;
    if stored != Some(repair.generation) {
        return Ok(RepairOutcome::Superseded);
    }
    for &projection in &repair.rebuild {
        write_projection(connection, key, repair.generation, projection, &repair.projections)?;
    }
    Ok(RepairOutcome::Repaired)
}

/// Replaces one projection's rows and marker. The use-name projection is
/// only cleared when `projections` holds no occurrences.
fn write_projection(
    connection: &Connection,
    key: &[u8],
    generation: i64,
    projection: Projection,
    projections: &Projections,
) -> rusqlite::Result<()> {
    clear_projection(connection, key, projection)?;
    let mut canonical = Canonical::default();
    let rows = match projection {
        Projection::Declared => {
            let mut declarations: Vec<&(String, i64, i64)> = projections.declarations.iter().collect();
            declarations.sort_unstable();
            let mut insert = connection.prepare_cached(
                "INSERT INTO declared_name (analysis_key, name, kind, scope) VALUES (?1, ?2, ?3, ?4)",
            )?;
            for (name, kind, scope) in &declarations {
                insert.execute(params![key, name, kind, scope])?;
                canonical.text(name);
                canonical.integer(*kind);
                canonical.integer(*scope);
            }
            declarations.len()
        }
        Projection::Import => {
            let mut imports: Vec<&(Option<String>, String)> = projections.imports.iter().collect();
            imports.sort_unstable();
            let mut insert =
                connection.prepare_cached("INSERT INTO import_name (analysis_key, source, name) VALUES (?1, ?2, ?3)")?;
            for (source, name) in &imports {
                insert.execute(params![key, source, name])?;
                canonical.optional_text(source.as_deref());
                canonical.text(name);
            }
            imports.len()
        }
        Projection::Export => {
            let mut exports: Vec<&String> = projections.exports.iter().collect();
            exports.sort_unstable();
            let mut insert = connection.prepare_cached("INSERT INTO export_name (analysis_key, name) VALUES (?1, ?2)")?;
            for name in &exports {
                insert.execute(params![key, name])?;
                canonical.text(name);
            }
            exports.len()
        }
        Projection::ImplMember => {
            let mut members: Vec<&(String, String)> = projections.impl_members.iter().collect();
            members.sort_unstable();
            let mut insert = connection
                .prepare_cached("INSERT INTO impl_member (analysis_key, type_name, member) VALUES (?1, ?2, ?3)")?;
            for (type_name, member) in &members {
                insert.execute(params![key, type_name, member])?;
                canonical.text(type_name);
                canonical.text(member);
            }
            members.len()
        }
        Projection::Used => {
            let Some(used) = &projections.used_names else { return Ok(()) };
            let mut used: Vec<&String> = used.iter().collect();
            used.sort_unstable();
            let mut insert = connection.prepare_cached("INSERT INTO used_name (analysis_key, name) VALUES (?1, ?2)")?;
            for name in &used {
                insert.execute(params![key, name])?;
                canonical.text(name);
            }
            used.len()
        }
    };
    mark_projection(connection, key, projection, generation, rows, &canonical)
}

fn clear_projection(connection: &Connection, key: &[u8], projection: Projection) -> rusqlite::Result<()> {
    connection
        .prepare_cached(&format!("DELETE FROM {} WHERE analysis_key = ?1", projection.table()))?
        .execute([key])?;
    connection
        .prepare_cached("DELETE FROM projection WHERE analysis_key = ?1 AND projection = ?2")?
        .execute(params![key, projection.code()])?;
    Ok(())
}

/// Inserts the completion marker; it must follow every row change of the
/// projection in this transaction, since each change's trigger deletes it.
fn mark_projection(
    connection: &Connection,
    key: &[u8],
    projection: Projection,
    generation: i64,
    cardinality: usize,
    canonical: &Canonical,
) -> rusqlite::Result<()> {
    let cardinality = i64::try_from(cardinality).map_err(conversion_error)?;
    connection
        .prepare_cached(
            "INSERT INTO projection (analysis_key, projection, revision, generation, cardinality, digest) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        )?
        .execute(params![
            key,
            projection.code(),
            PROJECTION_REVISION,
            generation,
            cardinality,
            &canonical.digest()[..]
        ])?;
    Ok(())
}

fn touch(connection: &Connection, keys: &[AnalysisKey], now: i64) -> rusqlite::Result<()> {
    let mut update = connection.prepare_cached("UPDATE analysis SET last_used = ?1 WHERE key = ?2")?;
    for key in keys {
        update.execute(params![now, &key.0[..]])?;
    }
    Ok(())
}

fn publish_scope(
    connection: &Connection,
    scope: &PathKey,
    seen: i64,
    files: Vec<(PathKey, AnalysisKey)>,
    now: i64,
) -> rusqlite::Result<ScopePublication> {
    let row = connection
        .prepare_cached("SELECT id, generation FROM package WHERE root = ?1")?
        .query_row([&scope.0], |row| Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)?)))
        .optional()?;
    // An absent row is a scope never published, or one collection removed.
    if row.map_or(0, |(_, generation)| generation) != seen {
        return Ok(ScopePublication::Superseded);
    }
    let files: BTreeMap<PathKey, AnalysisKey> = files.into_iter().collect();
    if let Some((id, generation)) = row
        && generation > 0
        && is_mapping(connection, id, &files)?
    {
        connection.prepare_cached("UPDATE package SET last_used = ?1 WHERE id = ?2")?.execute([now, id])?;
        return Ok(ScopePublication::Unchanged { generation });
    }
    let mut stored = connection.prepare_cached("SELECT EXISTS (SELECT 1 FROM analysis WHERE key = ?1)")?;
    let mut missing = 0;
    for key in files.values() {
        if !stored.query_row([&key.0[..]], |row| row.get::<_, bool>(0))? {
            missing += 1;
        }
    }
    if missing > 0 {
        return Ok(ScopePublication::Incomplete { missing });
    }
    let generation = seen + 1;
    let id: i64 = connection
        .prepare_cached(
            "INSERT INTO package (root, generation, last_used) VALUES (?1, ?2, ?3) \
             ON CONFLICT (root) DO UPDATE SET generation = excluded.generation, last_used = excluded.last_used \
             RETURNING id",
        )?
        .query_row(params![&scope.0, generation, now], |row| row.get(0))?;
    connection.prepare_cached("DELETE FROM file WHERE package_id = ?1")?.execute([id])?;
    let mut insert = connection.prepare_cached("INSERT INTO file (package_id, path, analysis_key) VALUES (?1, ?2, ?3)")?;
    for (path, key) in &files {
        insert.execute(params![id, &path.0, &key.0[..]])?;
    }
    Ok(ScopePublication::Published { generation })
}

/// Whether the package row `id` maps exactly `files`.
fn is_mapping(connection: &Connection, id: i64, files: &BTreeMap<PathKey, AnalysisKey>) -> rusqlite::Result<bool> {
    let mut statement = connection.prepare_cached("SELECT path, analysis_key FROM file WHERE package_id = ?1 ORDER BY path")?;
    let mut rows = statement.query([id])?;
    let mut expected = files.iter();
    while let Some(row) = rows.next()? {
        // Blobs and path keys both order by unsigned bytes.
        let same = expected.next().is_some_and(|(path, key)| {
            row.get_ref(0).and_then(|value| Ok(value.as_blob()? == path.0)).unwrap_or(false)
                && row.get_ref(1).and_then(|value| Ok(value.as_blob()? == key.0)).unwrap_or(false)
        });
        if !same {
            return Ok(false);
        }
    }
    Ok(expected.next().is_none())
}

fn meta(connection: &Connection, key: &str) -> rusqlite::Result<Option<i64>> {
    connection
        .prepare_cached("SELECT value FROM meta WHERE key = ?1")?
        .query_row([key], |row| row.get(0))
        .optional()
}

fn set_meta(connection: &Connection, key: &str, value: i64) -> rusqlite::Result<()> {
    connection
        .prepare_cached("INSERT INTO meta (key, value) VALUES (?1, ?2) ON CONFLICT (key) DO UPDATE SET value = excluded.value")?
        .execute(params![key, value])?;
    Ok(())
}

/// A clock that moved backwards makes nothing due: collecting early is the
/// risk to avoid, collecting late is harmless.
fn elapsed_since(now: i64, then: Option<i64>, interval: i64) -> bool {
    then.is_none_or(|then| now >= then.saturating_add(interval))
}

fn claim(connection: &Connection, now: i64) -> rusqlite::Result<Option<Vec<ListedRoot>>> {
    let due = elapsed_since(now, meta(connection, LAST_COLLECTION)?, COLLECTION_INTERVAL_SECONDS)
        && elapsed_since(now, meta(connection, COLLECTION_CLAIM)?, COLLECTION_LEASE_SECONDS);
    if !due {
        return Ok(None);
    }
    set_meta(connection, COLLECTION_CLAIM, now)?;
    let mut statement = connection.prepare_cached("SELECT id, root, last_used, generation FROM package ORDER BY id")?;
    let roots = statement.query_map([], |row| {
        Ok(ListedRoot {
            id: row.get(0)?,
            root: PathKey(row.get(1)?),
            last_used: row.get(2)?,
            generation: row.get(3)?,
        })
    })?;
    roots.collect::<rusqlite::Result<Vec<_>>>().map(Some)
}

fn collect(connection: &Connection, doomed: &[ListedRoot], now: i64) -> rusqlite::Result<CollectionReport> {
    let mut report = CollectionReport::default();
    let mut delete =
        connection.prepare_cached("DELETE FROM package WHERE id = ?1 AND last_used = ?2 AND generation = ?3")?;
    for root in doomed {
        report.roots_removed += delete.execute(params![root.id, root.last_used, root.generation])?;
    }
    report.analyses_removed = connection
        .prepare_cached(
            "DELETE FROM analysis WHERE last_used <= ?1 \
             AND NOT EXISTS (SELECT 1 FROM file WHERE file.analysis_key = analysis.key)",
        )?
        .execute([now.saturating_sub(IDLE_SECONDS)])?;
    set_meta(connection, LAST_COLLECTION, now)?;
    connection
        .prepare_cached("DELETE FROM meta WHERE key = ?1")?
        .execute([COLLECTION_CLAIM])?;
    Ok(report)
}
