//! The reader thread: queued reads are served together, up to
//! [`BATCH_LIMIT`] per short read transaction, and answered with owned
//! bytes once it ends.

use std::sync::mpsc::Receiver;

use rusqlite::{Connection, OptionalExtension, params};
use rusqlite::types::ValueRef;

use super::schema::{self, PROJECTION_REVISION, Projection};
use super::{
    AnalysisKey, BATCH_LIMIT, Coverage, Finisher, NameMatch, ReadAnalysis, Reply, SectionKind, StoreError, finisher,
};
use crate::cache::storage::Frame;
use crate::file::query::Capability;

#[cfg_attr(not(test), allow(dead_code, reason = "the inventory, collection and name-lookup API is consumed from the blast-radius report on"))]
pub(super) enum ReadJob {
    Read {
        key: AnalysisKey,
        sections: Vec<SectionKind>,
        reply: Reply<Option<ReadAnalysis>>,
    },
    /// `names` sorted and distinct.
    Lookup {
        projection: Projection,
        keys: Vec<AnalysisKey>,
        names: Vec<String>,
        reply: Reply<Vec<(AnalysisKey, NameMatch)>>,
    },
    Keys(Reply<Vec<AnalysisKey>>),
}

impl ReadJob {
    fn serve(self, connection: &Connection) -> Finisher {
        match self {
            ReadJob::Read { key, sections, reply } => {
                finisher(reply, read_analysis(connection, key, &sections).map_err(schema::classify))
            }
            ReadJob::Lookup {
                projection,
                keys,
                names,
                reply,
            } => finisher(
                reply,
                lookup(connection, projection, &keys, &names).map_err(schema::classify),
            ),
            ReadJob::Keys(reply) => finisher(reply, all_keys(connection).map_err(schema::classify)),
        }
    }

    fn fail(self, error: StoreError) {
        let finish = match self {
            ReadJob::Read { reply, .. } => finisher(reply, Err(error)),
            ReadJob::Lookup { reply, .. } => finisher(reply, Err(error)),
            ReadJob::Keys(reply) => finisher(reply, Err(error)),
        };
        finish(None);
    }
}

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

fn lookup(
    connection: &Connection,
    projection: Projection,
    keys: &[AnalysisKey],
    names: &[String],
) -> rusqlite::Result<Vec<(AnalysisKey, NameMatch)>> {
    let mut generation = connection.prepare_cached("SELECT generation FROM analysis WHERE key = ?1")?;
    let mut holds = connection.prepare_cached(&format!(
        "SELECT EXISTS (SELECT 1 FROM {} WHERE analysis_key = ?1 AND name = ?2)",
        projection.table()
    ))?;
    let mut matches = Vec::with_capacity(keys.len());
    for key in keys {
        let stored = generation.query_row([&key.0[..]], |row| row.get::<_, i64>(0)).optional()?;
        let trusted = match stored {
            Some(generation) => marker_trusted(connection, *key, projection, generation)?,
            None => false,
        };
        if !trusted {
            matches.push((*key, NameMatch::Unknown));
            continue;
        }
        let mut held = Vec::new();
        for name in names {
            if holds.query_row(params![&key.0[..], name], |row| row.get::<_, bool>(0))? {
                held.push(name.clone());
            }
        }
        matches.push((*key, NameMatch::Known(held)));
    }
    Ok(matches)
}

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
