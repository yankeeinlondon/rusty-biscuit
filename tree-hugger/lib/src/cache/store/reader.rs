//! The reader thread: queued reads are served together, up to
//! [`BATCH_LIMIT`] per short read transaction, and answered with owned
//! bytes once it ends.

use std::collections::{BTreeSet, HashMap};
use std::sync::mpsc::Receiver;

use rusqlite::{Connection, OptionalExtension, ToSql, params, params_from_iter};
use rusqlite::types::ValueRef;

use super::schema::{self, PROJECTION_REVISION, Projection};
use super::{
    AnalysisKey, BATCH_LIMIT, Coverage, Finisher, NameMatch, PathKey, ReadAnalysis, ReadScope, ReadScopeFile, Reply, SectionKind,
    StoreError, finisher,
};
use crate::cache::storage::Frame;
use crate::file::query::Capability;

pub(super) enum ReadJob {
    Read {
        key: AnalysisKey,
        sections: Vec<SectionKind>,
        reply: Reply<Option<ReadAnalysis>>,
    },
    /// `keys` distinct; `names` sorted and distinct.
    Lookup {
        projections: LookupProjections,
        keys: Vec<AnalysisKey>,
        names: Vec<String>,
        reply: Reply<Vec<(AnalysisKey, NameMatch)>>,
    },
    /// A scope's published generation, `0` for none.
    ScopeGeneration(PathKey, Reply<i64>),
    /// A published scope's mapping with `sections` of each analysis.
    Scope {
        scope: PathKey,
        sections: Vec<SectionKind>,
        reply: Reply<Option<ReadScope>>,
    },
    #[cfg(test)]
    Keys(Reply<Vec<AnalysisKey>>),
}

impl ReadJob {
    fn serve(self, connection: &Connection) -> Finisher {
        match self {
            ReadJob::Read { key, sections, reply } => {
                finisher(reply, read_analysis(connection, key, &sections).map_err(schema::classify))
            }
            ReadJob::Lookup {
                projections,
                keys,
                names,
                reply,
            } => finisher(
                reply,
                lookup(connection, projections.projections(), &keys, &names).map_err(schema::classify),
            ),
            ReadJob::ScopeGeneration(scope, reply) => finisher(
                reply,
                scope_row(connection, &scope).map(|row| row.map_or(0, |(_, generation, _)| generation)).map_err(schema::classify),
            ),
            ReadJob::Scope { scope, sections, reply } => {
                finisher(reply, read_scope(connection, &scope, &sections).map_err(schema::classify))
            }
            #[cfg(test)]
            ReadJob::Keys(reply) => finisher(reply, all_keys(connection).map_err(schema::classify)),
        }
    }

    fn fail(self, error: StoreError) {
        let finish = match self {
            ReadJob::Read { reply, .. } => finisher(reply, Err(error)),
            ReadJob::Lookup { reply, .. } => finisher(reply, Err(error)),
            ReadJob::ScopeGeneration(_, reply) => finisher(reply, Err(error)),
            ReadJob::Scope { reply, .. } => finisher(reply, Err(error)),
            #[cfg(test)]
            ReadJob::Keys(reply) => finisher(reply, Err(error)),
        };
        finish(None);
    }
}

/// The name indexes one lookup answers from.
#[derive(Debug, Clone, Copy)]
pub(super) enum LookupProjections {
    /// One index.
    #[cfg_attr(not(test), allow(dead_code, reason = "the single-index lookups serve the store's own tests"))]
    One(Projection),
    /// The use-name and import-name indexes together, as a package
    /// reference search reads them.
    References,
}

impl LookupProjections {
    fn projections(&self) -> &[Projection] {
        match self {
            LookupProjections::One(projection) => std::slice::from_ref(projection),
            LookupProjections::References => &[Projection::Used, Projection::Import],
        }
    }
}

/// The most analysis keys one name-matching statement binds.
pub(super) const LOOKUP_KEY_BATCH: usize = 128;
/// The most names one name-matching statement binds. With
/// [`LOOKUP_KEY_BATCH`] a statement binds at most 896 parameters, under
/// SQLite's oldest default limit of 999.
pub(super) const LOOKUP_NAME_BATCH: usize = 768;

pub(super) fn run(mut connection: Connection, jobs: Receiver<ReadJob>) {
    while let Ok(first) = jobs.recv() {
        let mut batch = vec![first];
        while batch.len() < BATCH_LIMIT {
            match jobs.try_recv() {
                Ok(job) => batch.push(job),
                Err(_) => break,
            }
        }
        serve(&mut connection, batch);
    }
}

fn serve(connection: &mut Connection, batch: Vec<ReadJob>) {
    let transaction = match connection.transaction() {
        Ok(transaction) => transaction,
        Err(error) => {
            let error = schema::classify(error);
            for job in batch {
                job.fail(error.clone());
            }
            return;
        }
    };
    let finishers: Vec<Finisher> = batch.into_iter().map(|job| job.serve(&transaction)).collect();
    let end_error = transaction.commit().err().map(schema::classify);
    for finish in finishers {
        finish(end_error.clone());
    }
}

/// `(id, generation, last_used)` of `scope`'s row.
fn scope_row(connection: &Connection, scope: &PathKey) -> rusqlite::Result<Option<(i64, i64, i64)>> {
    connection
        .prepare_cached("SELECT id, generation, last_used FROM package WHERE root = ?1")?
        .query_row([&scope.0], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
        .optional()
}

pub(super) fn read_scope(connection: &Connection, scope: &PathKey, sections: &[SectionKind]) -> rusqlite::Result<Option<ReadScope>> {
    let Some((id, generation, last_used)) = scope_row(connection, scope)?.filter(|(_, generation, _)| *generation > 0) else {
        return Ok(None);
    };
    let mut mapped = connection.prepare_cached(
        "SELECT file.path, file.analysis_key, analysis.language FROM file \
         LEFT JOIN analysis ON analysis.key = file.analysis_key WHERE file.package_id = ?1 ORDER BY file.path",
    )?;
    let rows = mapped.query_map([id], |row| {
        // A language of another type is damage the caller reports per file.
        let language = row.get_ref(2)?.as_str().unwrap_or_default().to_owned();
        Ok((PathKey(row.get(0)?), AnalysisKey(row.get(1)?), language))
    })?;
    let mut files = Vec::new();
    for row in rows {
        let (path, key, language) = row?;
        files.push(ReadScopeFile { path, key, language, analysis: read_analysis(connection, key, sections)? });
    }
    Ok(Some(ReadScope { generation, last_used, files }))
}

/// Reads `sections` (in canonical order, each once) of `key` at its stored
/// generation. A section row whose framing columns no frame can hold, or
/// hold values of another type, is left out, like a missing section.
pub(super) fn read_analysis(
    connection: &Connection,
    key: AnalysisKey,
    sections: &[SectionKind],
) -> rusqlite::Result<Option<ReadAnalysis>> {
    let Some((generation, coverage)) = connection
        .prepare_cached("SELECT generation, coverage FROM analysis WHERE key = ?1")?
        .query_row([&key.0[..]], |row| {
            Ok((row.get::<_, i64>(0)?, match row.get_ref(1)? {
                ValueRef::Blob(bytes) => Coverage::decode(bytes),
                _ => Err("a coverage that is not a blob".to_string()),
            }))
        })
        .optional()?
    else {
        return Ok(None);
    };
    let mut kinds = sections.to_vec();
    kinds.sort_unstable();
    kinds.dedup();
    let mut statement = connection.prepare_cached(
        "SELECT wire_version, length, checksum, payload FROM section \
         WHERE analysis_key = ?1 AND kind = ?2 AND generation = ?3",
    )?;
    let mut read = Vec::with_capacity(kinds.len());
    for kind in kinds {
        let row = statement
            .query_row(params![&key.0[..], kind.code(), generation], |row| {
                // A column of another type is damage like any other: leaving
                // the row out makes the analysis miss and be rewritten, where a
                // typed `get` would fail every read of it and nothing would
                // replace it. `get_ref` never converts, so even text that is
                // not UTF-8 cannot fail the read.
                Ok(match (row.get_ref(0)?, row.get_ref(1)?, row.get_ref(2)?, row.get_ref(3)?) {
                    (
                        ValueRef::Integer(wire_version),
                        ValueRef::Integer(length),
                        ValueRef::Blob(checksum),
                        ValueRef::Blob(payload),
                    ) => Some((wire_version, length, checksum.to_vec(), payload.to_vec())),
                    _ => None,
                })
            })
            .optional()?;
        let Some(Some((wire_version, length, checksum, payload))) = row else {
            continue;
        };
        let (Ok(wire_version), Ok(length), Ok(checksum)) = (
            u32::try_from(wire_version),
            u64::try_from(length),
            <[u8; 32]>::try_from(checksum.as_slice()),
        ) else {
            continue;
        };
        read.push((
            kind,
            wire_version,
            Frame {
                length,
                checksum,
                payload,
            },
        ));
    }
    let untrusted_projections = match &coverage {
        Ok(coverage) => untrusted_projections(connection, key, generation, coverage)?,
        Err(_) => Vec::new(),
    };
    Ok(Some(ReadAnalysis {
        generation,
        coverage,
        sections: read,
        untrusted_projections,
    }))
}

/// The projections `coverage` implies (the use-name index only with
/// occurrences) whose marker [`marker_trusted`] refuses at `generation`.
fn untrusted_projections(
    connection: &Connection,
    key: AnalysisKey,
    generation: i64,
    coverage: &Coverage,
) -> rusqlite::Result<Vec<Projection>> {
    let occurrences = coverage.capabilities.contains(&Capability::Occurrences);
    let mut untrusted = Vec::new();
    for projection in Projection::ALL {
        if projection == Projection::Used && !occurrences {
            continue;
        }
        if !marker_trusted(connection, key, projection, generation)? {
            untrusted.push(projection);
        }
    }
    Ok(untrusted)
}

/// Whether `projection`'s rows of `key` are complete for the analysis at
/// `generation`: its marker exists, is of [`PROJECTION_REVISION`] and that
/// generation, and counts exactly the rows present.
fn marker_trusted(
    connection: &Connection,
    key: AnalysisKey,
    projection: Projection,
    generation: i64,
) -> rusqlite::Result<bool> {
    let marker = connection
        .prepare_cached(
            "SELECT revision, generation, cardinality FROM projection WHERE analysis_key = ?1 AND projection = ?2",
        )?
        .query_row(params![&key.0[..], projection.code()], |row| {
            Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)?, row.get::<_, i64>(2)?))
        })
        .optional()?;
    let Some((revision, marked, cardinality)) = marker else {
        return Ok(false);
    };
    if revision != PROJECTION_REVISION || marked != generation {
        return Ok(false);
    }
    let rows = connection
        .prepare_cached(&format!("SELECT COUNT(*) FROM {} WHERE analysis_key = ?1", projection.table()))?
        .query_row([&key.0[..]], |row| row.get::<_, i64>(0))?;
    Ok(rows == cardinality)
}

/// Which of `names` each of `keys` (distinct) holds across `projections`,
/// in the order of `keys`: the union of the matched names, sorted and
/// distinct, when every projection's marker is trusted at the stored
/// generation, and [`NameMatch::Unknown`] otherwise. Each key's trust is
/// decided once, before any of its rows are matched, in the caller's
/// transaction, so the answer comes from one snapshot.
fn lookup(
    connection: &Connection,
    projections: &[Projection],
    keys: &[AnalysisKey],
    names: &[String],
) -> rusqlite::Result<Vec<(AnalysisKey, NameMatch)>> {
    crate::analysis::counters::count_name_lookup_keys_checked(keys.len());
    let mut generation = connection.prepare_cached("SELECT generation FROM analysis WHERE key = ?1")?;
    let mut trusted: Vec<AnalysisKey> = Vec::with_capacity(keys.len());
    for key in keys {
        let Some(stored) = generation.query_row([&key.0[..]], |row| row.get::<_, i64>(0)).optional()? else {
            continue;
        };
        let mut complete = true;
        for &projection in projections {
            if !marker_trusted(connection, *key, projection, stored)? {
                complete = false;
                break;
            }
        }
        if complete {
            trusted.push(*key);
        }
    }
    let mut held: HashMap<AnalysisKey, BTreeSet<String>> =
        trusted.iter().map(|key| (*key, BTreeSet::new())).collect();
    if !names.is_empty() {
        let mut statements = 0;
        for &projection in projections {
            for key_batch in trusted.chunks(LOOKUP_KEY_BATCH) {
                for name_batch in names.chunks(LOOKUP_NAME_BATCH) {
                    match_names(connection, projection, key_batch, name_batch, &mut held)?;
                    statements += 1;
                }
            }
        }
        crate::analysis::counters::count_name_match_queries(statements);
    }
    Ok(keys
        .iter()
        .map(|key| match held.remove(key) {
            Some(names) => (*key, NameMatch::Known(names.into_iter().collect())),
            None => (*key, NameMatch::Unknown),
        })
        .collect())
}

/// Adds the rows of `projection` that belong to `keys` and hold one of
/// `names` to `held`. The key index constrains the search to the requested
/// analyses; the unary `+` keeps `name` a filter over their rows, so the
/// statement never probes key/name pairs that no row holds.
fn match_names(
    connection: &Connection,
    projection: Projection,
    keys: &[AnalysisKey],
    names: &[String],
    held: &mut HashMap<AnalysisKey, BTreeSet<String>>,
) -> rusqlite::Result<()> {
    let mut statement = connection.prepare_cached(&match_names_sql(projection, keys.len(), names.len()))?;
    let parameters = keys
        .iter()
        .map(|key| &key.0 as &dyn ToSql)
        .chain(names.iter().map(|name| name as &dyn ToSql));
    let mut rows = statement.query(params_from_iter(parameters))?;
    while let Some(row) = rows.next()? {
        // Only a stored text equal to a requested name can match, so the key
        // is one of `keys`; a value of another type is left out like damage.
        let (ValueRef::Blob(key), ValueRef::Text(name)) = (row.get_ref(0)?, row.get_ref(1)?) else {
            continue;
        };
        let (Ok(key), Ok(name)) = (<[u8; 32]>::try_from(key), std::str::from_utf8(name)) else {
            continue;
        };
        if let Some(names) = held.get_mut(&AnalysisKey(key)) {
            names.insert(name.to_owned());
        }
    }
    Ok(())
}

/// The statement [`match_names`] runs for `keys` keys and `names` names.
pub(super) fn match_names_sql(projection: Projection, keys: usize, names: usize) -> String {
    let table = projection.table();
    format!(
        "SELECT analysis_key, name FROM {table} INDEXED BY {table}_key \
         WHERE analysis_key IN ({}) AND +name IN ({})",
        placeholders(keys),
        placeholders(names)
    )
}

fn placeholders(count: usize) -> String {
    let mut text = "?,".repeat(count);
    text.pop();
    text
}

#[cfg(test)]
fn all_keys(connection: &Connection) -> rusqlite::Result<Vec<AnalysisKey>> {
    let mut statement = connection.prepare_cached("SELECT key FROM analysis ORDER BY key")?;
    let rows = statement.query_map([], |row| row.get::<_, Vec<u8>>(0))?;
    let mut keys = Vec::new();
    for key in rows {
        // The schema's length check makes every key 32 bytes.
        if let Ok(key) = <[u8; 32]>::try_from(key?.as_slice()) {
            keys.push(AnalysisKey(key));
        }
    }
    Ok(keys)
}
