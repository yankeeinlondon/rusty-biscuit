use std::sync::atomic::{AtomicI64, Ordering};
use std::time::Instant;

use tempfile::TempDir;

use super::*;
use crate::cache::inventory::ScopeName;
use crate::file::query::SymbolQuery;

const DAY: i64 = 86_400;
const T0: i64 = 1_800_000_000;

fn database(dir: &TempDir) -> PathBuf {
    dir.path().join("store.db")
}

fn key(byte: u8) -> AnalysisKey {
    AnalysisKey([byte; 32])
}

fn coverage(kinds: Option<&[SymbolKindV2]>, capabilities: &[Capability], fingerprint: Option<&str>) -> Coverage {
    Coverage {
        kinds: kinds.map(|kinds| kinds.iter().copied().collect()),
        // Every analysis holds its documentation and imports.
        capabilities: SymbolQuery::new()
            .capabilities(capabilities.iter().copied().chain([Capability::Documentation, Capability::Imports]))
            .capability_set()
            .clone(),
        diagnostics_fingerprint: fingerprint.map(str::to_owned),
    }
}

fn declarations_only() -> Coverage {
    coverage(None, &[], None)
}

fn frame(seed: u8) -> Frame {
    let payload = vec![seed; 16];
    Frame {
        length: 40,
        checksum: biscuit_hash::blake3_hash_bytes(&payload),
        payload,
    }
}

fn bundle(key: AnalysisKey, coverage: Coverage) -> WriteBundle {
    WriteBundle {
        key,
        language: ProgrammingLanguage::Rust,
        coverage,
        sections: vec![(SectionKind::Items, frame(1)), (SectionKind::Imports, frame(2))],
        projections: Projections {
            declarations: vec![("run".to_owned(), 1, 1), ("Config".to_owned(), 4, 1)],
            imports: vec![(Some("std::fmt".to_owned()), "Display".to_owned()), (None, "local".to_owned())],
            exports: vec!["run".to_owned()],
            impl_members: vec![("Config".to_owned(), "new".to_owned())],
            used_names: Some(vec!["alpha".to_owned(), "beta".to_owned()]),
        },
        replaces_invalid: None,
    }
}

fn test_clock(start: i64) -> (Arc<AtomicI64>, Clock) {
    let now = Arc::new(AtomicI64::new(start));
    let reading = now.clone();
    (now, Arc::new(move || reading.load(Ordering::SeqCst)))
}

fn names(list: &[&str]) -> Vec<String> {
    list.iter().map(|name| (*name).to_owned()).collect()
}

#[test]
fn creates_then_reopens_the_store() {
    let dir = TempDir::new().unwrap();
    let path = database(&dir);
    let store = Store::open_unshared(&path).unwrap();
    store.write(bundle(key(1), declarations_only())).unwrap();
    drop(store);

    let reopened = Store::open_unshared(&path).unwrap();

    assert_eq!(reopened.keys().unwrap(), vec![key(1)]);
    let identity = with_test_connection(&path, |connection| {
        Ok((
            connection.pragma_query_value(None, "application_id", |row| row.get::<_, i32>(0))?,
            connection.pragma_query_value(None, "user_version", |row| row.get::<_, i32>(0))?,
            connection.pragma_query_value(None, "journal_mode", |row| row.get::<_, String>(0))?,
        ))
    })
    .unwrap();
    assert_eq!(identity, (APPLICATION_ID, LAYOUT_VERSION, "wal".to_owned()));
}

#[test]
fn zero_length_file_is_initialized() {
    let dir = TempDir::new().unwrap();
    let path = database(&dir);
    std::fs::write(&path, b"").unwrap();

    let store = Store::open_unshared(&path).unwrap();

    assert_eq!(store.keys().unwrap(), Vec::new());
    assert!(std::fs::metadata(&path).unwrap().len() > 0);
}

#[test]
fn foreign_sqlite_files_are_refused_untouched() {
    let dir = TempDir::new().unwrap();
    for (name, application_id) in [("zero.db", 0), ("other.db", 7)] {
        let path = dir.path().join(name);
        let connection = rusqlite::Connection::open(&path).unwrap();
        connection
            .execute_batch(&format!("PRAGMA application_id = {application_id}; CREATE TABLE notes (body TEXT);"))
            .unwrap();
        drop(connection);
        let before = std::fs::read(&path).unwrap();

        assert_eq!(Store::open_unshared(&path).unwrap_err(), StoreError::Foreign, "{name}");
        assert_eq!(std::fs::read(&path).unwrap(), before, "{name}");
    }
}

#[test]
fn unknown_layout_is_refused_untouched() {
    let dir = TempDir::new().unwrap();
    let path = database(&dir);
    drop(Store::open_unshared(&path).unwrap());
    with_test_connection(&path, |connection| connection.pragma_update(None, "user_version", 2)).unwrap();
    let before = std::fs::read(&path).unwrap();

    assert_eq!(Store::open_unshared(&path).unwrap_err(), StoreError::UnknownLayout(2));
    assert_eq!(std::fs::read(&path).unwrap(), before);
}

#[test]
fn garbage_file_is_corrupt_and_untouched() {
    let dir = TempDir::new().unwrap();
    let path = database(&dir);
    let garbage: Vec<u8> = (0..4096u32).map(|index| (index * 31 % 251) as u8).collect();
    std::fs::write(&path, &garbage).unwrap();

    let error = Store::open_unshared(&path).unwrap_err();

    assert!(matches!(error, StoreError::Corrupt(_)), "{error:?}");
    assert_eq!(std::fs::read(&path).unwrap(), garbage);
}

#[test]
fn opening_one_path_twice_shares_the_threads() {
    let dir = TempDir::new().unwrap();
    let path = database(&dir);

    let first = Store::open(&path).unwrap();
    let second = Store::open(&dir.path().join(".").join("store.db")).unwrap();
    let unshared = Store::open_unshared(&path).unwrap();

    assert!(first.shares_with(&second));
    assert!(!first.shares_with(&unshared));
}

#[test]
fn reads_return_only_requested_sections_of_the_current_generation() {
    let dir = TempDir::new().unwrap();
    let path = database(&dir);
    let store = Store::open_unshared(&path).unwrap();
    let written = bundle(key(1), declarations_only());
    store.write(written.clone()).unwrap();
    with_test_connection(&path, |connection| {
        connection.execute(
            "INSERT INTO section VALUES (?1, ?2, 1, 99, 3, ?3, x'010203')",
            rusqlite::params![&key(1).0[..], SectionKind::Locals.code(), &[0u8; 32][..]],
        )
    })
    .unwrap();

    let read = store
        .read(key(1), &[SectionKind::Locals, SectionKind::Items, SectionKind::Diagnostics, SectionKind::Items])
        .unwrap()
        .unwrap();

    assert_eq!(read.generation, 1);
    assert_eq!(read.coverage, Ok(declarations_only()));
    assert_eq!(read.sections, vec![(SectionKind::Items, SECTION_WIRE_VERSION_FOR_TESTS, written.sections[0].1.clone())]);
    assert!(store.read(key(2), &SectionKind::ALL).unwrap().is_none());
}

const SECTION_WIRE_VERSION_FOR_TESTS: u32 = crate::cache::storage::SECTION_WIRE_VERSION;

#[test]
fn writes_merge_against_the_stored_coverage() {
    let dir = TempDir::new().unwrap();
    let store = Store::open_unshared(&database(&dir)).unwrap();
    let functions = coverage(Some(&[SymbolKindV2::Function]), &[], None);
    let wider = coverage(None, &[Capability::Containment], None);
    let other_axis = coverage(Some(&[SymbolKindV2::Function]), &[Capability::Metrics], None);

    assert_eq!(store.write(bundle(key(1), functions.clone())).unwrap(), WriteOutcome::Written { generation: 1 });
    assert_eq!(store.write(bundle(key(1), functions.clone())).unwrap(), WriteOutcome::KeptStored);
    assert_eq!(store.write(bundle(key(1), wider.clone())).unwrap(), WriteOutcome::Written { generation: 2 });
    assert_eq!(
        store.write(bundle(key(1), other_axis.clone())).unwrap(),
        WriteOutcome::NeedsUnion {
            stored: wider.clone(),
            generation: 2
        }
    );

    let stale = WriteBundle {
        replaces_invalid: Some(1),
        ..bundle(key(1), declarations_only())
    };
    assert_eq!(store.write(stale).unwrap(), WriteOutcome::KeptStored);
    let current = WriteBundle {
        replaces_invalid: Some(2),
        ..bundle(key(1), declarations_only())
    };
    assert_eq!(store.write(current).unwrap(), WriteOutcome::Written { generation: 3 });
    let read = store.read(key(1), &[]).unwrap().unwrap();
    assert_eq!((read.generation, read.coverage), (3, Ok(declarations_only())));
}

#[test]
fn name_lookups_trust_only_an_intact_projection() {
    let dir = TempDir::new().unwrap();
    let path = database(&dir);
    let store = Store::open_unshared(&path).unwrap();
    store.write(bundle(key(1), declarations_only())).unwrap();
    store
        .write(WriteBundle {
            projections: Projections {
                used_names: None,
                ..Projections::default()
            },
            ..bundle(key(2), declarations_only())
        })
        .unwrap();
    store.write(bundle(key(3), declarations_only())).unwrap();
    let keys = [key(1), key(2), key(3), key(4)];

    let used = store.lookup_used_names(&keys, &names(&["beta", "gamma", "alpha", "beta"])).unwrap();
    assert_eq!(
        used,
        vec![
            (key(1), NameMatch::Known(names(&["alpha", "beta"]))),
            (key(2), NameMatch::Unknown),
            (key(3), NameMatch::Known(names(&["alpha", "beta"]))),
            (key(4), NameMatch::Unknown),
        ]
    );
    let declared = store.lookup_declared_names(&[key(1), key(2)], &names(&["Config", "absent"])).unwrap();
    assert_eq!(
        declared,
        vec![(key(1), NameMatch::Known(names(&["Config"]))), (key(2), NameMatch::Known(Vec::new()))]
    );

    with_test_connection(&path, |connection| {
        connection.execute("UPDATE used_name SET name = 'zeta' WHERE name = 'beta' AND analysis_key = ?1", [&key(1).0[..]])?;
        // Deleting a row drops the marker; restoring the marker afterwards
        // leaves a count that disagrees with its cardinality.
        let marker: (i64, i64, i64, Vec<u8>) = connection.query_row(
            "SELECT revision, generation, cardinality, digest FROM projection WHERE analysis_key = ?1 AND projection = 5",
            [&key(3).0[..]],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
        )?;
        connection.execute("DELETE FROM used_name WHERE name = 'beta' AND analysis_key = ?1", [&key(3).0[..]])?;
        connection.execute(
            "INSERT INTO projection VALUES (?1, 5, ?2, ?3, ?4, ?5)",
            rusqlite::params![&key(3).0[..], marker.0, marker.1, marker.2, marker.3],
        )
    })
    .unwrap();

    let used = store.lookup_used_names(&[key(1), key(3)], &names(&["alpha"])).unwrap();
    assert_eq!(used, vec![(key(1), NameMatch::Unknown), (key(3), NameMatch::Unknown)]);
}

/// A key distinct from every [`key`], for requests wider than one batch.
fn wide_key(index: u16) -> AnalysisKey {
    let mut bytes = [0xA5; 32];
    bytes[..2].copy_from_slice(&index.to_be_bytes());
    AnalysisKey(bytes)
}

fn reference_bundle(key: AnalysisKey, used: &[&str], imported: &[&str]) -> WriteBundle {
    WriteBundle {
        projections: Projections {
            imports: imported.iter().map(|name| (Some("api".to_owned()), (*name).to_owned())).collect(),
            used_names: Some(names(used)),
            ..Projections::default()
        },
        ..bundle(key, coverage(None, &[Capability::Occurrences], None))
    }
}

/// One reference lookup spanning both batch limits answers every requested
/// key in input order with the sorted union of both indexes' matches. It
/// decides each distinct key's trust once and runs one statement per
/// projection, key batch and name batch, never one per name.
#[test]
fn a_reference_lookup_matches_both_indexes_in_bounded_batches() {
    let dir = TempDir::new().unwrap();
    let path = database(&dir);
    let store = Store::open_unshared(&path).unwrap();
    const HELD: u16 = 130;
    for index in 0..HELD {
        let own = format!("n{index}");
        // "alpha" twice: several rows for one name.
        store
            .write(reference_bundle(wide_key(index), &["alpha", "alpha", "shared", &own], &["beta", "shared"]))
            .unwrap();
    }
    let (empty, damaged, unrelated, absent) = (key(1), key(2), key(3), key(4));
    store.write(reference_bundle(empty, &[], &[])).unwrap();
    store.write(reference_bundle(damaged, &["alpha"], &["beta"])).unwrap();
    store.write(reference_bundle(unrelated, &["alpha", "shared"], &["beta"])).unwrap();
    with_test_connection(&path, |connection| {
        connection.execute("DELETE FROM projection WHERE analysis_key = ?1 AND projection = 2", [&damaged.0[..]])
    })
    .unwrap();

    // Reverse order, with a key and a name repeated.
    let mut keys: Vec<AnalysisKey> = (0..HELD).rev().map(wide_key).collect();
    keys.extend([empty, damaged, absent, wide_key(7), empty]);
    let mut requested = names(&["shared", "alpha", "beta", "alpha"]);
    requested.extend((0..770).map(|index| format!("n{index}")));
    let distinct_names: usize = 773;
    let trusted_keys = usize::from(HELD) + 1;
    let distinct_keys = usize::from(HELD) + 3;

    let before = crate::analysis::counters::work_counters();
    let answers = store.lookup_reference_names(&keys, &requested).unwrap();
    let work = crate::analysis::counters::work_counters().since(before);

    let held = |index: u16| NameMatch::Known(names(&["alpha", "beta", &format!("n{index}"), "shared"]));
    let mut expected: Vec<(AnalysisKey, NameMatch)> = (0..HELD).rev().map(|index| (wide_key(index), held(index))).collect();
    expected.extend([
        (empty, NameMatch::Known(Vec::new())),
        (damaged, NameMatch::Unknown),
        (absent, NameMatch::Unknown),
        (wide_key(7), held(7)),
        (empty, NameMatch::Known(Vec::new())),
    ]);
    assert_eq!(answers, expected);
    assert_eq!(work.name_lookup_keys_checked, distinct_keys as u64, "one trust decision per distinct key");
    assert_eq!(
        work.name_match_queries,
        (2 * trusted_keys.div_ceil(reader::LOOKUP_KEY_BATCH) * distinct_names.div_ceil(reader::LOOKUP_NAME_BATCH)) as u64
    );
    assert_eq!(work.name_match_queries, 8, "two projections, two key batches, two name batches");

    // The damaged key's use-name index alone is intact: the single-index
    // lookup still trusts it, the reference lookup needs both.
    assert_eq!(
        store.lookup_used_names(&[damaged], &names(&["alpha"])).unwrap(),
        vec![(damaged, NameMatch::Known(names(&["alpha"])))]
    );

    let before = crate::analysis::counters::work_counters();
    let answers = store.lookup_reference_names(&keys, &[]).unwrap();
    let work = crate::analysis::counters::work_counters().since(before);
    assert_eq!(answers.len(), keys.len());
    assert_eq!(answers[0], (wide_key(HELD - 1), NameMatch::Known(Vec::new())));
    assert_eq!(answers[usize::from(HELD) + 1], (damaged, NameMatch::Unknown));
    assert_eq!(work.name_lookup_keys_checked, distinct_keys as u64, "trust is still decided without names");
    assert_eq!(work.name_match_queries, 0, "no names, no matching statement");

    let before = crate::analysis::counters::work_counters();
    assert_eq!(store.lookup_reference_names(&[], &requested).unwrap(), Vec::new());
    assert_eq!(crate::analysis::counters::work_counters().since(before).name_lookup_keys_checked, 0, "no keys, no job");
}

/// Both production projections' matching statement searches by the key
/// index, so it reads only the requested analyses' rows.
#[test]
fn the_name_matching_statements_search_by_analysis_key() {
    let dir = TempDir::new().unwrap();
    let path = database(&dir);
    Store::open_unshared(&path).unwrap().write(bundle(key(1), declarations_only())).unwrap();
    for projection in [Projection::Used, Projection::Import] {
        let table = projection.table();
        let plan = with_test_connection(&path, |connection| {
            let sql = format!("EXPLAIN QUERY PLAN {}", reader::match_names_sql(projection, 3, 2));
            let mut statement = connection.prepare(&sql)?;
            let parameters = rusqlite::params![&key(1).0[..], &key(2).0[..], &key(3).0[..], "alpha", "beta"];
            let rows = statement.query_map(parameters, |row| row.get::<_, String>(3))?;
            rows.collect::<rusqlite::Result<Vec<String>>>()
        })
        .unwrap();
        let searched = format!("INDEX {table}_key (analysis_key=?)");
        assert!(
            plan.iter().any(|detail| detail.starts_with(&format!("SEARCH {table} ")) && detail.contains(&searched)),
            "{table}: {plan:?}"
        );
        assert!(!plan.iter().any(|detail| detail.starts_with(&format!("SCAN {table}"))), "{table}: {plan:?}");
    }
}

fn markers(path: &Path, key: AnalysisKey) -> Vec<(i64, i64, i64, i64, Vec<u8>)> {
    with_test_connection(path, |connection| {
        let mut statement = connection.prepare(
            "SELECT projection, revision, generation, cardinality, digest FROM projection \
             WHERE analysis_key = ?1 ORDER BY projection",
        )?;
        let rows = statement.query_map([&key.0[..]], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?, row.get(4)?)))?;
        rows.collect()
    })
    .unwrap()
}

/// A read lists the implied projections a lookup would refuse; a repair at
/// the read generation rebuilds exactly those, rows and marker, and one at
/// another generation changes nothing. The use-name projection is implied
/// only by occurrences, and a computed-empty projection is trusted.
#[test]
fn a_repair_rebuilds_the_untrusted_projections_of_the_read_generation_only() {
    let dir = TempDir::new().unwrap();
    let path = database(&dir);
    let store = Store::open_unshared(&path).unwrap();
    let with_occurrences = coverage(None, &[Capability::Occurrences], None);
    let written = bundle(key(1), with_occurrences.clone());
    store.write(written.clone()).unwrap();
    let intact = markers(&path, key(1));
    let read = |key| store.read(key, &[SectionKind::Items]).unwrap().unwrap().untrusted_projections;
    assert_eq!(read(key(1)), Vec::<Projection>::new());

    with_test_connection(&path, |connection| {
        connection.execute("DELETE FROM projection WHERE analysis_key = ?1 AND projection = 2", [&key(1).0[..]])?;
        connection.execute("UPDATE projection SET revision = revision - 1 WHERE analysis_key = ?1 AND projection = 5", [&key(1).0[..]])
    })
    .unwrap();
    assert_eq!(read(key(1)), vec![Projection::Import, Projection::Used]);
    assert_eq!(store.lookup_imported_names(&[key(1)], &names(&["local"])).unwrap()[0].1, NameMatch::Unknown);

    let repair = |generation, rebuild: Vec<Projection>| {
        store
            .repair_projections(ProjectionRepair { key: key(1), generation, projections: written.projections.clone(), rebuild })
            .unwrap()
    };
    assert_eq!(repair(2, vec![Projection::Import, Projection::Used]), RepairOutcome::Superseded);
    assert_eq!(read(key(1)), vec![Projection::Import, Projection::Used], "a superseded repair changes nothing");
    assert_eq!(repair(1, vec![Projection::Import, Projection::Used]), RepairOutcome::Repaired);
    assert_eq!(read(key(1)), Vec::<Projection>::new());
    assert_eq!(markers(&path, key(1)), intact, "the rebuilt markers are the ones first written");
    assert_eq!(
        store.lookup_imported_names(&[key(1)], &names(&["local"])).unwrap()[0].1,
        NameMatch::Known(names(&["local"]))
    );

    store
        .write(WriteBundle {
            projections: Projections { used_names: None, ..Projections::default() },
            ..bundle(key(2), declarations_only())
        })
        .unwrap();
    assert_eq!(read(key(2)), Vec::<Projection>::new(), "computed-empty projections and no use-name index are trusted");
    store
        .write(WriteBundle {
            projections: Projections { used_names: None, ..Projections::default() },
            ..bundle(key(3), with_occurrences)
        })
        .unwrap();
    assert_eq!(read(key(3)), vec![Projection::Used], "occurrences imply a use-name index");
    assert_eq!(store.repair_projections(ProjectionRepair {
        key: key(4), generation: 1, projections: Projections::default(), rebuild: vec![Projection::Declared],
    }).unwrap(), RepairOutcome::Superseded, "an absent analysis is not repaired");
}

#[test]
fn a_failing_bundle_leaves_the_rest_of_its_batch_written() {
    let dir = TempDir::new().unwrap();
    let path = database(&dir);
    let mut connection = schema::open(&path).unwrap();
    let broken = WriteBundle {
        sections: vec![(SectionKind::Items, frame(1)), (SectionKind::Items, frame(2))],
        ..bundle(key(2), declarations_only())
    };
    let mut answers = Vec::new();
    let mut jobs = Vec::new();
    for bundle in [bundle(key(1), declarations_only()), broken, bundle(key(3), declarations_only())] {
        let (reply, answer) = mpsc::sync_channel(1);
        jobs.push(writer::WriteJob::Publish(Box::new(bundle), reply));
        answers.push(answer);
    }

    writer::execute_batch(&mut connection, jobs, T0);

    let outcomes: Vec<_> = answers.iter().map(|answer| answer.recv().unwrap()).collect();
    assert_eq!(outcomes[0], Ok(WriteOutcome::Written { generation: 1 }));
    assert!(matches!(outcomes[1], Err(StoreError::Unavailable(_))), "{:?}", outcomes[1]);
    assert_eq!(outcomes[2], Ok(WriteOutcome::Written { generation: 1 }));
    drop(connection);
    assert_eq!(Store::open_unshared(&path).unwrap().keys().unwrap(), vec![key(1), key(3)]);
}

#[test]
fn a_locked_database_fails_the_write_after_the_busy_timeout() {
    let dir = TempDir::new().unwrap();
    let path = database(&dir);
    let store = Store::open_unshared(&path).unwrap();
    let blocker = rusqlite::Connection::open(&path).unwrap();
    blocker.execute_batch("BEGIN IMMEDIATE").unwrap();

    let started = Instant::now();
    let outcome = store.write(bundle(key(1), declarations_only()));

    assert_eq!(outcome, Err(StoreError::Unavailable("database is locked".to_owned())));
    let elapsed = started.elapsed();
    assert!(elapsed >= BUSY_TIMEOUT / 2 && elapsed < BUSY_TIMEOUT * 4, "{elapsed:?}");
    blocker.execute_batch("ROLLBACK").unwrap();
    assert_eq!(store.write(bundle(key(1), declarations_only())).unwrap(), WriteOutcome::Written { generation: 1 });
}

#[test]
fn clear_empties_a_recognized_store_and_refuses_others() {
    let dir = TempDir::new().unwrap();
    let absent = dir.path().join("absent.db");
    assert_eq!(clear(&absent), Ok(ClearOutcome::Absent));
    assert!(!absent.exists());

    let path = database(&dir);
    let store = Store::open_unshared(&path).unwrap();
    store.write(bundle(key(1), declarations_only())).unwrap();
    let root = dir.path().join("root");
    store.publish_scope(scope(&root), 0, vec![(root.join("a.rs"), key(1))]).unwrap();

    assert_eq!(clear(&path), Ok(ClearOutcome::Cleared));
    assert!(path.exists());
    assert_eq!(store.keys().unwrap(), Vec::new());
    let rows: i64 = with_test_connection(&path, |connection| {
        connection.query_row(
            "SELECT (SELECT COUNT(*) FROM package) + (SELECT COUNT(*) FROM file) + (SELECT COUNT(*) FROM used_name) \
             + (SELECT COUNT(*) FROM projection) + (SELECT COUNT(*) FROM section) + (SELECT COUNT(*) FROM meta)",
            [],
            |row| row.get(0),
        )
    })
    .unwrap();
    assert_eq!(rows, 0);
    assert_eq!(store.write(bundle(key(1), declarations_only())).unwrap(), WriteOutcome::Written { generation: 1 });

    let foreign = dir.path().join("foreign.db");
    rusqlite::Connection::open(&foreign).unwrap().execute_batch("CREATE TABLE notes (body TEXT)").unwrap();
    let before = std::fs::read(&foreign).unwrap();
    assert_eq!(clear(&foreign), Err(StoreError::Foreign));
    assert_eq!(std::fs::read(&foreign).unwrap(), before);
}

#[test]
fn probe_reads_without_creating_or_changing_anything() {
    let dir = TempDir::new().unwrap();
    let absent = dir.path().join("absent.db");
    assert_eq!(probe(&absent, key(1), &SectionKind::ALL).map(|read| read.is_none()), Ok(true));
    assert!(!absent.exists());

    let path = database(&dir);
    let store = Store::open_unshared(&path).unwrap();
    store.write(bundle(key(1), declarations_only())).unwrap();
    drop(store);
    let before = std::fs::read(&path).unwrap();

    let read = probe(&path, key(1), &[SectionKind::Imports]).unwrap().unwrap();
    let missing = probe(&path, key(2), &[SectionKind::Imports]).unwrap();

    assert_eq!(read.sections.len(), 1);
    assert!(missing.is_none());
    assert_eq!(std::fs::read(&path).unwrap(), before);
}

fn scope(root: &Path) -> PathKey {
    ScopeName::directory(root).key()
}

/// The `(path, analysis)` rows of `scope` and its generation, as a reader on
/// `store` sees them.
fn mapping(store: &Store, scope: &PathKey) -> Option<(i64, Vec<(PathBuf, AnalysisKey)>)> {
    let read = store.read_scope(scope.clone(), &[SectionKind::Items]).unwrap()?;
    Some((read.generation, read.files.into_iter().map(|file| (file.path.to_path().unwrap(), file.key)).collect()))
}

#[test]
fn a_publication_is_seen_whole_by_another_process_and_supersedes_older_claims() {
    let dir = TempDir::new().unwrap();
    let (first, second) =
        (Store::open_unshared(&database(&dir)).unwrap(), Store::open_unshared(&database(&dir)).unwrap());
    for byte in [1, 2] {
        first.write(bundle(key(byte), declarations_only())).unwrap();
    }
    let root = dir.path().to_path_buf();
    let scope = scope(&root);
    let (a, b) = (root.join("a.rs"), root.join("b.rs"));
    assert_eq!(mapping(&second, &scope), None);
    // Both walk the unpublished scope; the second one finishes first.
    let (seen_by_first, seen_by_second) =
        (first.scope_generation(scope.clone()).unwrap(), second.scope_generation(scope.clone()).unwrap());
    assert_eq!((seen_by_first, seen_by_second), (0, 0));

    let newer = second.publish_scope(scope.clone(), seen_by_second, vec![(b.clone(), key(2)), (a.clone(), key(1))]);
    let stale = first.publish_scope(scope.clone(), seen_by_first, vec![(a.clone(), key(1))]);

    assert_eq!(newer, Ok(ScopePublication::Published { generation: 1 }));
    assert_eq!(stale, Ok(ScopePublication::Superseded));
    assert_eq!(mapping(&first, &scope), Some((1, vec![(a.clone(), key(1)), (b, key(2))])));

    let replaced = first.publish_scope(scope.clone(), 1, vec![(a.clone(), key(2))]);

    assert_eq!(replaced, Ok(ScopePublication::Published { generation: 2 }));
    assert_eq!(mapping(&second, &scope), Some((2, vec![(a, key(2))])));
}

#[test]
fn a_reader_that_started_before_a_publication_keeps_the_whole_old_mapping() {
    let dir = TempDir::new().unwrap();
    let path = database(&dir);
    let store = Store::open_unshared(&path).unwrap();
    for byte in [1, 2, 3] {
        store.write(bundle(key(byte), declarations_only())).unwrap();
    }
    let root = dir.path().to_path_buf();
    let scope = scope(&root);
    let old = vec![(root.join("a.rs"), key(1)), (root.join("b.rs"), key(2))];
    store.publish_scope(scope.clone(), 0, old).unwrap();
    let mut reader = schema::connect_verified(&path, schema::Access::ReadWrite).unwrap();
    let transaction = reader.transaction().unwrap();
    let paths = |connection: &rusqlite::Connection| -> Vec<PathBuf> {
        let read = reader::read_scope(connection, &scope, &[]).unwrap().unwrap();
        read.files.into_iter().map(|file| file.path.to_path().unwrap()).collect()
    };
    let before = paths(&transaction);

    let published = store.publish_scope(scope.clone(), 1, vec![(root.join("c.rs"), key(3))]).unwrap();

    assert_eq!(published, ScopePublication::Published { generation: 2 });
    assert_eq!(before, [root.join("a.rs"), root.join("b.rs")]);
    assert_eq!(paths(&transaction), before);
    transaction.commit().unwrap();
    assert_eq!(paths(&reader), [root.join("c.rs")]);
}

#[test]
fn a_publication_that_cannot_finish_changes_nothing() {
    let dir = TempDir::new().unwrap();
    let path = database(&dir);
    let store = Store::open_unshared(&path).unwrap();
    for byte in [1, 2] {
        store.write(bundle(key(byte), declarations_only())).unwrap();
    }
    let root = dir.path().to_path_buf();
    let scope = scope(&root);
    let (a, b) = (root.join("a.rs"), root.join("b.rs"));
    store.publish_scope(scope.clone(), 0, vec![(a.clone(), key(1))]).unwrap();
    let old = Some((1, vec![(a.clone(), key(1))]));

    let unstored = store.publish_scope(scope.clone(), 1, vec![(a.clone(), key(2)), (b.clone(), key(9))]);

    assert_eq!(unstored, Ok(ScopePublication::Incomplete { missing: 1 }));
    assert_eq!(mapping(&store, &scope), old);

    // The old rows are already deleted and one new row is written when the
    // second insert fails.
    with_test_connection(&path, |connection| {
        connection.execute_batch(
            "CREATE TRIGGER second_row BEFORE INSERT ON file WHEN (SELECT COUNT(*) FROM file) = 1 \
             BEGIN SELECT RAISE(ABORT, 'disk full'); END;",
        )
    })
    .unwrap();
    let failed = store.publish_scope(scope.clone(), 1, vec![(a, key(2)), (b, key(2))]);

    assert!(matches!(failed, Err(StoreError::Unavailable(_))), "{failed:?}");
    assert_eq!(mapping(&store, &scope), old);
}

#[test]
fn an_unchanged_publication_keeps_the_generation_and_moves_the_verification_time() {
    let dir = TempDir::new().unwrap();
    let (now, clock) = test_clock(T0);
    let store = Store::open_with_clock(&database(&dir), clock).unwrap();
    store.write(bundle(key(1), declarations_only())).unwrap();
    let root = dir.path().to_path_buf();
    let scope = scope(&root);
    let files = vec![(root.join("a.rs"), key(1))];
    let verified_at = |store: &Store| store.read_scope(scope.clone(), &[]).unwrap().map(|read| read.last_used);
    store.publish_scope(scope.clone(), 0, files.clone()).unwrap();

    now.store(T0 + 60, Ordering::SeqCst);
    assert_eq!(store.scope_generation(scope.clone()), Ok(1));
    assert_eq!(verified_at(&store), Some(T0), "a claim alone verifies nothing");
    let unchanged = store.publish_scope(scope.clone(), 1, files);

    assert_eq!(unchanged, Ok(ScopePublication::Unchanged { generation: 1 }));
    assert_eq!(verified_at(&store), Some(T0 + 60));
}

#[test]
fn an_empty_first_publication_is_not_an_unpublished_scope() {
    let dir = TempDir::new().unwrap();
    let path = database(&dir);
    let store = Store::open_unshared(&path).unwrap();
    let scope = scope(dir.path());
    // A row nobody published, as an earlier version could leave.
    with_test_connection(&path, |connection| {
        connection.execute("INSERT INTO package (root, generation, last_used) VALUES (?1, 0, 0)", [&scope.0])
    })
    .unwrap();
    assert_eq!(mapping(&store, &scope), None);

    let first = store.publish_scope(scope.clone(), 0, Vec::new());
    let again = store.publish_scope(scope.clone(), 1, Vec::new());

    assert_eq!(first, Ok(ScopePublication::Published { generation: 1 }));
    assert_eq!(again, Ok(ScopePublication::Unchanged { generation: 1 }));
    assert_eq!(mapping(&store, &scope), Some((1, Vec::new())));
}

#[test]
fn collection_removes_missing_and_idle_roots_and_unreferenced_idle_analyses() {
    let dir = TempDir::new().unwrap();
    let (now, clock) = test_clock(T0);
    let path = database(&dir);
    let store = Store::open_with_clock(&path, clock).unwrap();
    let present = dir.path().to_path_buf();
    let missing = dir.path().join("missing");
    let unknown = PathBuf::from("/unknown-root");
    let idle_present = dir.path().join("idle");
    let idle_unknown = PathBuf::from("/idle-unknown-root");
    std::fs::create_dir(&idle_present).unwrap();
    for byte in [1, 2, 3] {
        store.write(bundle(key(byte), declarations_only())).unwrap();
    }
    let meta = |name: &str| -> Option<i64> {
        with_test_connection(&path, |connection| {
            connection.query_row("SELECT (SELECT value FROM meta WHERE key = ?1)", [name], |row| row.get(0))
        })
        .unwrap()
    };
    let files = vec![(present.join("a.rs"), key(1))];
    store.publish_scope(scope(&present), 0, files.clone()).unwrap();
    assert_eq!(meta("last_collection"), Some(T0), "the first publication collects");
    store.publish_scope(scope(&idle_present), 0, Vec::new()).unwrap();
    store.publish_scope(scope(&idle_unknown), 0, Vec::new()).unwrap();

    now.store(T0 + 31 * DAY, Ordering::SeqCst);
    store.touch(&[key(3)]).unwrap();
    // Held by another run, so the publications below collect nothing.
    let claim = |value: i64| {
        with_test_connection(&path, |connection| {
            connection.execute("INSERT OR REPLACE INTO meta (key, value) VALUES ('collection_claim', ?1)", [value])
        })
        .unwrap()
    };
    claim(T0 + 31 * DAY);
    store.publish_scope(scope(&present), 1, files).unwrap();
    let selected = ScopeName::selected(&missing, "every other file").key();
    for scope in [scope(&missing), selected, scope(&unknown)] {
        store.publish_scope(scope, 0, Vec::new()).unwrap();
    }
    claim(0);
    let check = |path: &Path| {
        if path == unknown || path == idle_unknown {
            RootState::Unknown
        } else {
            root_state(path)
        }
    };

    let report = store.collect_if_due(&check).unwrap();

    assert_eq!(report, Some(CollectionReport { roots_removed: 4, analyses_removed: 1 }));
    assert_eq!(store.keys().unwrap(), vec![key(1), key(3)]);
    let roots: Vec<PathBuf> = with_test_connection(&path, |connection| {
        let mut statement = connection.prepare("SELECT root FROM package ORDER BY id")?;
        let roots = statement.query_map([], |row| row.get::<_, Vec<u8>>(0))?;
        roots.map(|root| root.map(|root| PathKey(root).to_path().unwrap())).collect()
    })
    .unwrap();
    assert_eq!(roots, vec![present.clone(), unknown.clone()]);

    now.store(T0 + 31 * DAY + 23 * 3_600, Ordering::SeqCst);
    assert_eq!(store.collect_if_due(&check).unwrap(), None);
    now.store(T0 + 32 * DAY, Ordering::SeqCst);
    assert_eq!(store.collect_if_due(&check).unwrap(), Some(CollectionReport::default()));
}

#[test]
fn coverage_round_trips_through_its_stored_form() {
    let samples = [
        declarations_only(),
        coverage(Some(&[SymbolKindV2::Function, SymbolKindV2::Type]), &[Capability::Occurrences], None),
        coverage(None, &[Capability::Diagnostics, Capability::Metrics], Some("lint-v3")),
    ];
    for sample in samples {
        assert_eq!(Coverage::decode(&sample.encode()), Ok(sample));
    }
}

#[test]
fn coverage_decode_rejects_shapes_encode_never_writes() {
    let stored = |kinds: Option<Vec<SymbolKindV2>>, capabilities: Vec<Capability>, fingerprint: Option<&str>| {
        postcard::to_allocvec(&StoredCoverage {
            kinds,
            capabilities,
            diagnostics_fingerprint: fingerprint.map(str::to_owned),
        })
        .unwrap()
    };
    let mut trailing = declarations_only().encode();
    trailing.push(0);
    let diagnostics: Vec<Capability> = coverage(None, &[Capability::Diagnostics], Some("f"))
        .capabilities
        .into_iter()
        .collect();
    let cases = [
        ("trailing bytes", trailing),
        (
            "unordered kinds",
            stored(Some(vec![SymbolKindV2::Type, SymbolKindV2::Function]), vec![Capability::Declarations], None),
        ),
        (
            "repeated kinds",
            stored(Some(vec![SymbolKindV2::Type, SymbolKindV2::Type]), vec![Capability::Declarations], None),
        ),
        (
            "unordered capabilities",
            stored(None, vec![Capability::Containment, Capability::Declarations], None),
        ),
        ("empty kind list", stored(Some(Vec::new()), vec![Capability::Declarations], None)),
        (
            "not closed",
            stored(None, vec![Capability::Declarations, Capability::References], None),
        ),
        ("no capabilities", stored(None, Vec::new(), None)),
        ("fingerprint without diagnostics", stored(None, vec![Capability::Declarations], Some("f"))),
        ("diagnostics without fingerprint", stored(None, diagnostics, None)),
    ];
    for (case, bytes) in cases {
        assert!(Coverage::decode(&bytes).is_err(), "{case}");
    }
}

#[test]
fn coverage_order_compares_kinds_capabilities_and_fingerprints() {
    let all = declarations_only();
    let functions = coverage(Some(&[SymbolKindV2::Function]), &[], None);
    let functions_with_metrics = coverage(Some(&[SymbolKindV2::Function]), &[Capability::Metrics], None);
    let lint_a = coverage(None, &[Capability::Diagnostics], Some("a"));
    let lint_b = coverage(None, &[Capability::Diagnostics], Some("b"));
    let functions_lint_b = coverage(Some(&[SymbolKindV2::Function]), &[Capability::Diagnostics], Some("b"));

    assert_eq!(Coverage::order(&all, &all), CoverageOrder::StoredCovers);
    assert_eq!(Coverage::order(&all, &functions), CoverageOrder::StoredCovers);
    assert_eq!(Coverage::order(&functions, &all), CoverageOrder::WrittenCovers);
    assert_eq!(Coverage::order(&all, &functions_with_metrics), CoverageOrder::Incomparable);
    assert_eq!(Coverage::order(&lint_a, &lint_a), CoverageOrder::StoredCovers);
    assert_eq!(Coverage::order(&lint_a, &lint_b), CoverageOrder::WrittenCovers);
    assert_eq!(Coverage::order(&lint_a, &all), CoverageOrder::StoredCovers);
    assert_eq!(Coverage::order(&lint_a, &functions_lint_b), CoverageOrder::Incomparable);
}

#[test]
fn path_keys_round_trip_and_refuse_the_other_platform() {
    let path = Path::new("some/dir/file name.rs");
    let key = PathKey::from_path(path);

    assert_eq!(key.0[0], NATIVE_PATH_TAG);
    assert_eq!(key.to_path().as_deref(), Some(path));
    let mut foreign = key.clone();
    foreign.0[0] = 1 - NATIVE_PATH_TAG;
    assert_eq!(foreign.to_path(), None);
    assert_eq!(PathKey(Vec::new()).to_path(), None);
}

#[cfg(unix)]
#[test]
fn path_keys_keep_non_utf8_unix_paths() {
    use std::os::unix::ffi::OsStrExt;
    let path = Path::new(std::ffi::OsStr::from_bytes(b"dir/\xff\xfe.rs"));

    assert_eq!(PathKey::from_path(path).to_path().as_deref(), Some(path));
}
