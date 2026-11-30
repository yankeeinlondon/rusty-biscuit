//! The Tree Hugger database behind `SymbolCache`: content-addressed
//! analyses rebound to each caller's path, sections that are read only when
//! a query needs them and refused when absent or damaged, projections kept
//! honest by their markers, and fallbacks when the database cannot serve.
//!
//! Every served result is compared with an uncached query of the same path,
//! as the whole serialized index plus completed capabilities.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Barrier};

use serde_json::{Value, json};
use tempfile::TempDir;
use tree_hugger::cache::{CacheError, CacheLookup, CacheMiss, StoreError, SymbolCache, testing};
use tree_hugger::{
    Capability, SourceFile, SymbolKindV2, SymbolQuery, SymbolQueryResult, SymbolScope, TreeFile,
};

const RUST_SOURCE: &str = "\
use std::fmt;

pub struct Point {
    pub x: i32,
    pub y: i32,
}

impl Point {
    pub fn norm(&self) -> i32 {
        let squared = self.x * self.x + self.y * self.y;
        squared
    }
}

pub fn helper(value: i32) -> i32 {
    value + 1
}

pub fn outer() -> i32 {
    let inner = helper(2);
    let point = Point { x: inner, y: 1 };
    point.norm()
}

impl fmt::Display for Point {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, \"{}\", self.x)
    }
}
";

const TS_SOURCE: &str = "\
import { readFile } from 'fs';

export function load(name: string): number {
    const text = readFile(name);
    return parse(text);
}

function parse(text: string): number {
    return text.length;
}

export class Box {
    open(): number {
        return load('box');
    }
}
";

const MISSING: CacheMiss = CacheMiss::Inconsistent("a section its coverage implies is missing");

/// The serialized result: the whole index and the completed capabilities.
fn as_value(result: &SymbolQueryResult) -> Value {
    json!({
        "index": serde_json::to_value(&result.index).expect("serialize index"),
        "completed_capabilities": result.completed_capabilities,
    })
}

fn read(path: &Path) -> SourceFile {
    SourceFile::read(path).expect("read source")
}

fn uncached(path: &Path, query: &SymbolQuery) -> Value {
    as_value(&read(path).query(query).expect("uncached query"))
}

/// Runs `query` through `cache`; the write must succeed.
fn cached(cache: &SymbolCache, path: &Path, query: &SymbolQuery) -> (CacheLookup, Value) {
    let outcome = cache.query(read(path), query).expect("cached query");
    assert!(outcome.write_error.is_none(), "write failed: {:?}", outcome.write_error);
    (outcome.lookup, as_value(&outcome.result))
}

/// Asserts the cached run of `query` is `lookup` and equals an uncached run.
fn expect(cache: &SymbolCache, path: &Path, query: &SymbolQuery, lookup: CacheLookup, label: &str) {
    let (actual, result) = cached(cache, path, query);
    assert_eq!(actual, lookup, "{label}");
    assert_eq!(result, uncached(path, query), "{label}: result");
}

fn write(dir: &Path, relative: &str, source: &str) -> PathBuf {
    let path = dir.join(relative);
    std::fs::create_dir_all(path.parent().expect("parent")).expect("create parent");
    std::fs::write(&path, source).expect("write source");
    path
}

/// The only analysis' generation, read without decoding its sections.
fn generation(db: &Path) -> i64 {
    testing::only_analysis_key(db);
    testing::query_i64(db, "SELECT generation FROM analysis")
}

/// Stores the only analysis again without its `name` section.
fn remove_section(db: &Path, name: &str) {
    let key = testing::only_analysis_key(db);
    let mut analysis = testing::read_analysis(db, &key);
    assert!(analysis.as_object_mut().expect("analysis").remove(name).is_some(), "a {name} section");
    testing::write_analysis(db, &key, &analysis);
}

fn edit_raw(db: &Path, name: &str, edit: impl FnOnce(&mut testing::RawSection)) {
    let key = testing::only_analysis_key(db);
    let mut raw = testing::raw_section(db, &key, name).expect("a stored section");
    edit(&mut raw);
    testing::set_raw_section(db, &key, name, &raw);
}

/// Every ID `index` links to: each `id` string outside the records' own
/// `id` and the diagnostics.
fn index_links(index: &Value) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    for (key, value) in index.as_object().expect("index") {
        match key.as_str() {
            "diagnostics" => {}
            "symbols" => {
                for record in value.as_array().expect("records") {
                    for (field, child) in record.as_object().expect("record") {
                        if field != "id" {
                            linked_ids(child, &mut found);
                        }
                    }
                }
            }
            _ => linked_ids(value, &mut found),
        }
    }
    found
}

fn linked_ids(value: &Value, found: &mut BTreeSet<String>) {
    match value {
        Value::Object(map) => {
            for (key, child) in map {
                match (key.as_str(), child) {
                    ("diagnostics", _) => {}
                    ("id", Value::String(id)) => {
                        found.insert(id.clone());
                    }
                    _ => linked_ids(child, found),
                }
            }
        }
        Value::Array(items) => items.iter().for_each(|item| linked_ids(item, found)),
        _ => {}
    }
}

/// Two unrelated checkouts holding the same bytes share one analysis per
/// file; the second is served from it as a warm hit, and everything the
/// path decides (paths, IDs, stable keys, every linked ID) is its own.
#[test]
fn identical_files_in_unrelated_checkouts_share_analyses_rebound_to_each_path() {
    let files = [("src/lib.rs", RUST_SOURCE), ("web/load.ts", TS_SOURCE)];
    let first = TempDir::new().expect("first checkout");
    let second = TempDir::new().expect("second checkout");
    let store = TempDir::new().expect("store");
    let db = store.path().join("cache.db");
    let query = SymbolQuery::complete_index();

    let cache = SymbolCache::open(db.clone());
    let mut first_results = Vec::new();
    for (relative, source) in files {
        let path = write(first.path(), relative, source);
        expect(&cache, &path, &query, CacheLookup::Miss(CacheMiss::Absent), relative);
        first_results.push(cached(&cache, &path, &query).1);
    }
    assert_eq!(testing::analysis_keys(&db).len(), files.len(), "one analysis per distinct content");

    let first_spellings: Vec<String> = [first.path().to_path_buf(), first.path().canonicalize().expect("canonical")]
        .iter()
        .map(|root| root.to_string_lossy().into_owned())
        .collect();
    let other_run = SymbolCache::open(db.clone());
    for ((relative, source), first_result) in files.into_iter().zip(&first_results) {
        let path = write(second.path(), relative, source);
        let (lookup, served) = cached(&other_run, &path, &query);
        assert_eq!(lookup, CacheLookup::Hit, "{relative}");
        assert_eq!(served, uncached(&path, &query), "{relative}: equals an uncached run of the second path");
        assert_ne!(&served, first_result, "{relative}: rebound, not the first checkout's result");

        let text = served.to_string();
        for spelling in &first_spellings {
            assert!(!text.contains(spelling.as_str()), "{relative}: names the first checkout {spelling}");
        }
        let records: BTreeSet<String> = served["index"]["symbols"]
            .as_array()
            .expect("records")
            .iter()
            .map(|record| record["id"].as_str().expect("record id").to_string())
            .collect();
        let links = index_links(&served["index"]);
        assert!(!links.is_empty(), "{relative}: the file links its declarations");
        assert!(links.is_subset(&records), "{relative}: every linked ID is a record of the second path");
        let occurrence_links = served["index"]["occurrences"]
            .as_array()
            .expect("occurrences")
            .iter()
            .filter(|occurrence| occurrence["target"]["id"].is_string() || occurrence["owner"]["id"].is_string())
            .count();
        assert!(occurrence_links > 0, "{relative}: occurrences link to declarations");
    }
    assert_eq!(testing::analysis_keys(&db).len(), files.len(), "the second checkout stored nothing new");
}

/// Exported callables never export their local declarations, in the complete
/// index (cold, warm and uncached) and through `TreeFile::exported_symbols`;
/// the locals remain records of scope `Local`.
#[test]
fn locals_of_exported_callables_are_records_but_never_exports() {
    let dir = TempDir::new().expect("temp");
    let cache = SymbolCache::open(dir.path().join("cache.db"));
    let query = SymbolQuery::complete_index();
    for (file, source, exported, locals) in [
        ("outer.rs", "pub fn outer() { let inner = 1; }\n", "outer", ["inner"]),
        ("outer.ts", "export function f() { const x = 1; }\n", "f", ["x"]),
    ] {
        let path = write(dir.path(), file, source);
        let check = |result: &Value, label: &str| {
            let exports: BTreeSet<&str> = result["index"]["exports"]
                .as_array()
                .expect("exports")
                .iter()
                .map(|export| export["name"].as_str().expect("export name"))
                .collect();
            assert!(exports.contains(exported), "{file} {label}: {exports:?}");
            for local in locals {
                assert!(!exports.contains(local), "{file} {label}: exports the local {local}");
                let record = result["index"]["symbols"]
                    .as_array()
                    .expect("records")
                    .iter()
                    .find(|record| record["identity"]["name"] == local)
                    .unwrap_or_else(|| panic!("{file} {label}: a record for {local}"));
                assert_eq!(record["scope"], json!(SymbolScope::Local), "{file} {label}: {local}");
            }
        };
        check(&uncached(&path, &query), "uncached");
        let (lookup, cold) = cached(&cache, &path, &query);
        assert_eq!(lookup, CacheLookup::Miss(CacheMiss::Absent), "{file}");
        check(&cold, "cold");
        let (lookup, warm) = cached(&cache, &path, &query);
        assert_eq!(lookup, CacheLookup::Hit, "{file}");
        check(&warm, "warm");

        let direct: Vec<String> = TreeFile::new(&path)
            .expect("parse")
            .exported_symbols()
            .expect("exported symbols")
            .into_iter()
            .map(|symbol| symbol.name)
            .collect();
        assert!(direct.iter().any(|name| name == exported), "{file}: {direct:?}");
        for local in locals {
            assert!(!direct.iter().any(|name| name == local), "{file}: exported_symbols has the local {local}");
        }
    }
}

/// On a complete analysis, a query reads only the sections it needs: a
/// missing `Locals` row leaves an item-scoped declarations query a hit and
/// a missing `Occurrences` row leaves a query without references a hit,
/// while a query needing the missing section is a miss whose rewrite then
/// serves.
#[test]
fn a_missing_section_misses_only_the_queries_that_need_it() {
    let dir = TempDir::new().expect("temp");
    let path = write(dir.path(), "lib.rs", RUST_SOURCE);
    let db = dir.path().join("cache.db");
    let cache = SymbolCache::open(db.clone());
    let complete = SymbolQuery::complete_index();
    let items_only = SymbolQuery::new().scopes([SymbolScope::Item, SymbolScope::Member]);
    let without_references = SymbolQuery::new();
    let references = SymbolQuery::new().capabilities([Capability::References]);
    expect(&cache, &path, &complete, CacheLookup::Miss(CacheMiss::Absent), "cold");

    remove_section(&db, "locals");
    expect(&cache, &path, &items_only, CacheLookup::Hit, "no locals: items-only declarations");
    let before = generation(&db);
    expect(&cache, &path, &complete, CacheLookup::Miss(MISSING), "no locals: complete");
    assert!(generation(&db) > before, "the invalid analysis is replaced");
    assert!(testing::raw_section(&db, &testing::only_analysis_key(&db), "locals").is_some());
    expect(&cache, &path, &complete, CacheLookup::Hit, "no locals: rewritten");

    remove_section(&db, "occurrences");
    expect(&cache, &path, &without_references, CacheLookup::Hit, "no occurrences: declarations");
    expect(&cache, &path, &items_only, CacheLookup::Hit, "no occurrences: items-only declarations");
    expect(&cache, &path, &references, CacheLookup::Miss(MISSING), "no occurrences: references");
    // The refused analysis is replaced by what the refused query computed,
    // even though that covers less than the refused one claimed.
    let (kinds, capabilities) = coverage_of(&testing::read_entry(&db));
    assert_eq!(kinds, None);
    let mut stored = references.required_capabilities();
    stored.push(Capability::Documentation);
    assert_eq!(capabilities, stored.into_iter().collect(), "the references query's coverage");
    expect(&cache, &path, &references, CacheLookup::Hit, "no occurrences: rewritten");
    let (lookup, result) = cached(&cache, &path, &complete);
    assert!(matches!(lookup, CacheLookup::WidenedCapabilities { .. }), "the complete query widens again: {lookup:?}");
    assert_eq!(result, uncached(&path, &complete));
    expect(&cache, &path, &complete, CacheLookup::Hit, "complete again");
}

/// `(section, label, edit, expected miss)`.
type DamageCase = (&'static str, &'static str, fn(&mut testing::RawSection), CacheMiss);

/// A section row of another generation is no section of the analysis, and a
/// damaged frame or a foreign wire version is refused with its reason; each
/// is replaced by the rewrite, which then serves.
#[test]
fn a_section_of_another_generation_or_with_damaged_framing_is_refused_and_replaced() {
    let dir = TempDir::new().expect("temp");
    let path = write(dir.path(), "lib.rs", RUST_SOURCE);
    let db = dir.path().join("cache.db");
    let cache = SymbolCache::open(db.clone());
    let query = SymbolQuery::complete_index();
    expect(&cache, &path, &query, CacheLookup::Miss(CacheMiss::Absent), "cold");

    let cases: [DamageCase; 5] = [
        ("items", "a later generation", |raw| raw.generation += 1, MISSING),
        ("occurrences", "an earlier generation", |raw| raw.generation -= 1, MISSING),
        (
            "imports",
            "a flipped payload byte",
            |raw| raw.payload[0] ^= 1,
            CacheMiss::Malformed("section checksum mismatch".into()),
        ),
        (
            "locals",
            "a wrong checksum",
            |raw| raw.checksum[0] ^= 1,
            CacheMiss::Malformed("section checksum mismatch".into()),
        ),
        (
            "diagnostics",
            "another wire version",
            |raw| raw.wire_version += 1,
            CacheMiss::Mismatched("section wire version"),
        ),
    ];
    for (section, damage, edit, miss) in cases {
        let label = format!("{section} with {damage}");
        edit_raw(&db, section, edit);
        let before = generation(&db);
        expect(&cache, &path, &query, CacheLookup::Miss(miss), &label);
        assert!(generation(&db) > before, "{label}: replaced");
        expect(&cache, &path, &query, CacheLookup::Hit, &format!("{label}: rewritten"));
    }
}

/// A column holding a value of another type than the layout's is damage the
/// next query repairs: a section is refused as missing and a coverage as
/// malformed, never reported as an unavailable database that every later
/// run would fall back from.
#[test]
fn a_column_of_another_type_is_refused_and_replaced() {
    let dir = TempDir::new().expect("temp");
    let path = write(dir.path(), "lib.rs", RUST_SOURCE);
    let db = dir.path().join("cache.db");
    let cache = SymbolCache::open(db.clone());
    let query = SymbolQuery::complete_index();
    expect(&cache, &path, &query, CacheLookup::Miss(CacheMiss::Absent), "cold");

    let cases: [(&str, &str); 3] = [
        ("a text payload", "UPDATE section SET payload = CAST(payload AS TEXT) WHERE kind = 1"),
        ("a text checksum", "UPDATE section SET checksum = 'checksum' WHERE kind = 3"),
        ("a real length", "UPDATE section SET length = 1.5 WHERE kind = 2"),
    ];
    for (damage, sql) in cases {
        testing::execute(&db, sql);
        let before = generation(&db);
        expect(&cache, &path, &query, CacheLookup::Miss(MISSING), damage);
        assert!(generation(&db) > before, "{damage}: replaced");
        expect(&cache, &path, &query, CacheLookup::Hit, &format!("{damage}: rewritten"));
    }

    testing::execute(&db, "UPDATE analysis SET coverage = 'all'");
    let before = generation(&db);
    let (lookup, result) = cached(&cache, &path, &query);
    assert_eq!(
        lookup,
        CacheLookup::Miss(CacheMiss::Malformed("coverage: a coverage that is not a blob".into())),
        "a text coverage"
    );
    assert_eq!(result, uncached(&path, &query), "a text coverage: result");
    assert!(generation(&db) > before, "a text coverage: replaced");
    expect(&cache, &path, &query, CacheLookup::Hit, "a text coverage: rewritten");
}

/// A narrow analysis (functions only) is widened in place by a query of
/// every kind: one analysis remains, of every kind, and serves both.
#[test]
fn a_narrow_analysis_is_widened_in_place_by_a_wider_query() {
    let dir = TempDir::new().expect("temp");
    let path = write(dir.path(), "lib.rs", RUST_SOURCE);
    let db = dir.path().join("cache.db");
    let cache = SymbolCache::open(db.clone());
    let narrow = SymbolQuery::new().kinds([SymbolKindV2::Function]);
    let complete = SymbolQuery::complete_index();

    expect(&cache, &path, &narrow, CacheLookup::Miss(CacheMiss::Absent), "narrow cold");
    assert_eq!(testing::read_entry(&db)["covered_kinds"], json!([SymbolKindV2::Function]));
    expect(&cache, &path, &complete, CacheLookup::WidenedKinds, "widened");
    let entry = testing::read_entry(&db);
    assert_eq!(entry["covered_kinds"], "all");
    let capabilities: BTreeSet<Capability> =
        serde_json::from_value(entry["completed_capabilities"].clone()).expect("capabilities");
    assert_eq!(capabilities, complete.required_capabilities().into_iter().collect(), "every capability of the complete index");
    expect(&cache, &path, &complete, CacheLookup::Hit, "complete warm");
    expect(&cache, &path, &narrow, CacheLookup::Hit, "narrow from the wide analysis");
}

/// A computed-empty section (no imports, no occurrences) is a present row
/// holding an empty list and serves as a hit; deleting the row makes it
/// absent, which is a miss for a query needing it.
#[test]
fn a_computed_empty_section_is_a_present_empty_row_distinct_from_an_absent_one() {
    let dir = TempDir::new().expect("temp");
    let path = write(dir.path(), "lonely.rs", "pub struct Lonely;\n");
    let db = dir.path().join("cache.db");
    let cache = SymbolCache::open(db.clone());
    let complete = SymbolQuery::complete_index();
    let references = SymbolQuery::new().capabilities([Capability::Occurrences]);

    expect(&cache, &path, &complete, CacheLookup::Miss(CacheMiss::Absent), "cold");
    let key = testing::only_analysis_key(&db);
    for section in ["imports", "occurrences", "diagnostics"] {
        assert!(testing::raw_section(&db, &key, section).is_some(), "a {section} row");
    }
    let entry = testing::read_entry(&db);
    assert_eq!(entry["imports"], json!([]), "computed-empty imports");
    assert_eq!(entry["occurrences"], json!([]), "computed-empty occurrences");
    expect(&cache, &path, &references, CacheLookup::Hit, "empty occurrences serve");
    expect(&cache, &path, &complete, CacheLookup::Hit, "empty sections serve");

    remove_section(&db, "occurrences");
    expect(&cache, &path, &references, CacheLookup::Miss(MISSING), "absent occurrences");
    expect(&cache, &path, &references, CacheLookup::Hit, "rewritten");
}

fn key_literal(key: &str) -> String {
    format!("x'{key}'")
}

/// `(projection code, table)` of every projection.
const PROJECTIONS: [(i64, &str); 5] = [
    (1, "declared_name"),
    (2, "import_name"),
    (3, "export_name"),
    (4, "impl_member"),
    (5, "used_name"),
];

/// Each projection's `(rows, trusted marker)`: a marker is trusted when it
/// is of the analysis' generation and its cardinality is the row count.
fn projection_state(db: &Path, key: &str) -> Vec<(i64, bool)> {
    let key = key_literal(key);
    PROJECTIONS
        .iter()
        .map(|(code, table)| {
            let rows = testing::query_i64(db, &format!("SELECT COUNT(*) FROM {table} WHERE analysis_key = {key}"));
            let trusted = testing::query_i64(
                db,
                &format!(
                    "SELECT COUNT(*) FROM projection JOIN analysis ON analysis.key = projection.analysis_key \
                     WHERE projection.analysis_key = {key} AND projection.projection = {code} \
                     AND projection.generation = analysis.generation AND projection.cardinality = {rows}"
                ),
            );
            (rows, trusted == 1)
        })
        .collect()
}

/// Deleting, changing or adding projection rows invalidates that
/// projection's marker through its trigger; the next publish of the
/// analysis (a rewrite after a refused section, or a widening) rebuilds the
/// rows and the marker.
#[test]
fn a_changed_projection_loses_its_marker_and_the_next_publish_rebuilds_it() {
    let dir = TempDir::new().expect("temp");
    let path = write(dir.path(), "lib.rs", RUST_SOURCE);
    let db = dir.path().join("cache.db");
    let cache = SymbolCache::open(db.clone());
    let complete = SymbolQuery::complete_index();
    expect(&cache, &path, &complete, CacheLookup::Miss(CacheMiss::Absent), "cold");
    let key = testing::only_analysis_key(&db);
    let built = projection_state(&db, &key);
    for ((_, table), (rows, trusted)) in PROJECTIONS.iter().zip(&built) {
        assert!(*trusted, "{table}: marked complete when written");
        if *table != "impl_member" {
            assert!(*rows > 0, "{table}: holds rows");
        }
    }

    let literal = key_literal(&key);
    testing::execute(
        &db,
        &format!(
            "DELETE FROM declared_name WHERE analysis_key = {literal};
             UPDATE import_name SET name = 'forged' WHERE analysis_key = {literal};
             INSERT INTO used_name (analysis_key, name) VALUES ({literal}, 'forged');"
        ),
    );
    let damaged = projection_state(&db, &key);
    assert_eq!(damaged[0], (0, false), "deleted rows invalidate the declaration marker");
    assert!(!damaged[1].1, "a changed row invalidates the import marker");
    assert_eq!(damaged[4], (built[4].0 + 1, false), "an added row invalidates the use-name marker");
    assert_eq!(&damaged[2..4], &built[2..4], "untouched projections keep their markers");

    edit_raw(&db, "items", |raw| raw.checksum[0] ^= 1);
    expect(
        &cache,
        &path,
        &complete,
        CacheLookup::Miss(CacheMiss::Malformed("section checksum mismatch".into())),
        "refused section",
    );
    assert_eq!(projection_state(&db, &key), built, "the rewrite rebuilt every projection");
    for table in ["import_name", "used_name"] {
        let forged = testing::query_i64(&db, &format!("SELECT COUNT(*) FROM {table} WHERE name = 'forged'"));
        assert_eq!(forged, 0, "{table}: forged rows are gone");
    }

    let narrow_dir = TempDir::new().expect("temp");
    let narrow_path = write(narrow_dir.path(), "lib.rs", RUST_SOURCE);
    let narrow_db = narrow_dir.path().join("cache.db");
    let narrow_cache = SymbolCache::open(narrow_db.clone());
    let narrow = SymbolQuery::new().kinds([SymbolKindV2::Function]);
    expect(&narrow_cache, &narrow_path, &narrow, CacheLookup::Miss(CacheMiss::Absent), "narrow cold");
    let narrow_key = testing::only_analysis_key(&narrow_db);
    testing::execute(&narrow_db, &format!("DELETE FROM declared_name WHERE analysis_key = {}", key_literal(&narrow_key)));
    assert_eq!(projection_state(&narrow_db, &narrow_key)[0], (0, false));
    expect(&narrow_cache, &narrow_path, &complete, CacheLookup::WidenedKinds, "widening publish");
    assert_eq!(projection_state(&narrow_db, &narrow_key), built, "the widening rebuilt every projection");
}

/// A write lock held by another connection past the busy timeout makes the
/// write fail with a reason while the query still returns the correct
/// result; once the lock is released the analysis is stored and serves. A
/// lock that also excludes readers when the store opens makes it
/// unavailable, and the query is analyzed in memory.
#[test]
fn a_locked_database_falls_back_to_the_uncached_result_with_a_write_error() {
    let dir = TempDir::new().expect("temp");
    let path = write(dir.path(), "lib.rs", RUST_SOURCE);
    let seed = write(dir.path(), "seed.rs", "fn seed() {}\n");
    let db = dir.path().join("cache.db");
    let cache = SymbolCache::open(db.clone());
    let query = SymbolQuery::complete_index();
    expect(&cache, &seed, &query, CacheLookup::Miss(CacheMiss::Absent), "seed creates the database");

    let holder = rusqlite::Connection::open(&db).expect("a second connection");
    holder.execute_batch("BEGIN EXCLUSIVE").expect("hold the write lock");
    let outcome = cache.query(read(&path), &query).expect("query under the lock");
    assert_eq!(outcome.lookup, CacheLookup::Miss(CacheMiss::Absent));
    assert_eq!(as_value(&outcome.result), uncached(&path, &query), "the result is complete");
    assert!(
        matches!(&outcome.write_error, Some(CacheError::Store(StoreError::Unavailable(reason))) if reason.contains("locked")),
        "{:?}",
        outcome.write_error
    );
    expect(&cache, &seed, &query, CacheLookup::Hit, "reads still serve under the write lock");
    holder.execute_batch("ROLLBACK").expect("release the lock");
    drop(holder);

    expect(&cache, &path, &query, CacheLookup::Miss(CacheMiss::Absent), "stored once unlocked");
    expect(&cache, &path, &query, CacheLookup::Hit, "then served");
    assert_eq!(cache.unavailable_reason(), None, "a failed write is not an unavailable store");

    drop(cache);
    let holder = rusqlite::Connection::open(&db).expect("a second connection");
    holder
        .execute_batch("PRAGMA locking_mode = EXCLUSIVE; BEGIN EXCLUSIVE; UPDATE analysis SET last_used = last_used;")
        .expect("hold every lock");
    let locked_out = SymbolCache::open(db.clone());
    let outcome = locked_out.query(read(&path), &query).expect("query under the lock");
    assert!(
        matches!(&outcome.lookup, CacheLookup::Miss(CacheMiss::Unavailable(reason)) if reason.contains("locked")),
        "{:?}",
        outcome.lookup
    );
    assert!(outcome.write_error.is_none(), "an unavailable store attempts no write");
    assert_eq!(as_value(&outcome.result), uncached(&path, &query), "the result is complete");
    let CacheLookup::Miss(CacheMiss::Unavailable(reason)) = &outcome.lookup else { unreachable!() };
    assert_eq!(locked_out.unavailable_reason(), Some(reason.as_str()), "the cache keeps the lookup's reason");
}

/// A path that cannot be a database (a directory, or a file that is not
/// SQLite) makes every query an uncached analysis reported as
/// `Unavailable`, and the file is left byte-identical.
#[test]
fn a_path_that_cannot_be_a_database_is_an_unavailable_fallback_and_left_untouched() {
    let dir = TempDir::new().expect("temp");
    let path = write(dir.path(), "lib.rs", RUST_SOURCE);
    let garbage = dir.path().join("garbage.db");
    let bytes: Vec<u8> = b"this is not a SQLite database, only text that must survive"
        .iter()
        .copied()
        .cycle()
        .take(8192)
        .collect();
    std::fs::write(&garbage, &bytes).expect("garbage");
    let directory = dir.path().join("a-directory.db");
    std::fs::create_dir(&directory).expect("directory");
    let query = SymbolQuery::complete_index();

    for (label, db) in [("garbage file", &garbage), ("directory", &directory)] {
        let cache = SymbolCache::open(db.clone());
        assert_eq!(cache.unavailable_reason(), None, "{label}: no lookup attempted yet");
        for run in 0..2 {
            let outcome = cache.query(read(&path), &query).expect("query");
            assert!(matches!(outcome.lookup, CacheLookup::Miss(CacheMiss::Unavailable(_))), "{label} {run}: {:?}", outcome.lookup);
            assert_eq!(as_value(&outcome.result), uncached(&path, &query), "{label} {run}: result");
            let CacheLookup::Miss(CacheMiss::Unavailable(reason)) = &outcome.lookup else { unreachable!() };
            assert_eq!(cache.unavailable_reason(), Some(reason.as_str()), "{label} {run}: the first reason is kept");
        }
    }
    assert_eq!(std::fs::read(&garbage).expect("garbage"), bytes, "the garbage file is byte-identical");
    assert!(directory.is_dir());
    assert_eq!(std::fs::read_dir(&directory).expect("directory").count(), 0, "nothing created inside");
}

/// The capabilities of `coverage_query`'s query as a set.
fn coverage_of(entry: &Value) -> (Option<BTreeSet<SymbolKindV2>>, BTreeSet<Capability>) {
    let capabilities = serde_json::from_value(entry["completed_capabilities"].clone()).expect("capabilities");
    let kinds = (entry["covered_kinds"] != "all")
        .then(|| serde_json::from_value(entry["covered_kinds"].clone()).expect("kinds"));
    (kinds, capabilities)
}

fn covers(
    (kinds, capabilities): &(Option<BTreeSet<SymbolKindV2>>, BTreeSet<Capability>),
    query: &SymbolQuery,
) -> bool {
    let kinds_covered = match (kinds, query.selected_kinds()) {
        (None, _) => true,
        (Some(_), None) => false,
        (Some(stored), Some(wanted)) => wanted.iter().all(|kind| stored.contains(kind)),
    };
    kinds_covered && query.required_capabilities().iter().all(|capability| capabilities.contains(capability))
}

/// Writers on separate handles (and two threads sharing one) query one file
/// at once with incomparable coverage. Every result equals an uncached run;
/// afterwards one analysis exists, covering the union or at least one input,
/// and it serves a hit for its coverage and for each input it covers.
#[test]
fn concurrent_writers_with_incomparable_coverage_leave_one_covering_analysis() {
    let dir = TempDir::new().expect("temp");
    let path = write(dir.path(), "lib.rs", RUST_SOURCE);
    let db = dir.path().join("cache.db");
    let queries = [
        SymbolQuery::new().kinds([SymbolKindV2::Function, SymbolKindV2::Method]).capabilities([Capability::Occurrences]),
        SymbolQuery::new().kinds([SymbolKindV2::Type, SymbolKindV2::Class]).capabilities([Capability::Diagnostics]),
        SymbolQuery::new().kinds([SymbolKindV2::Variable]).capabilities([Capability::Metrics]),
    ];
    let expected: Vec<Value> = queries.iter().map(|query| uncached(&path, query)).collect();
    let shared = Arc::new(SymbolCache::open(db.clone()));
    let threads = 6;
    let barrier = Arc::new(Barrier::new(threads));

    let handles: Vec<_> = (0..threads)
        .map(|thread| {
            let barrier = Arc::clone(&barrier);
            let shared = Arc::clone(&shared);
            let path = path.clone();
            let db = db.clone();
            let query = queries[thread % queries.len()].clone();
            std::thread::spawn(move || {
                let own = (thread >= 2).then(|| SymbolCache::open(db));
                let cache = own.as_ref().unwrap_or(&*shared);
                barrier.wait();
                let outcome = cache.query(read(&path), &query).expect("query");
                assert!(
                    matches!(outcome.write_error, None | Some(CacheError::Contended(_))),
                    "thread {thread}: {:?}",
                    outcome.write_error
                );
                as_value(&outcome.result)
            })
        })
        .collect();
    for (thread, handle) in handles.into_iter().enumerate() {
        let result = handle.join().expect("thread");
        assert_eq!(result, expected[thread % queries.len()], "thread {thread}: equals an uncached run");
    }

    let entry = testing::read_entry(&db);
    let coverage = coverage_of(&entry);
    assert!(queries.iter().any(|query| covers(&coverage, query)), "covers at least one input: {coverage:?}");
    let cache = SymbolCache::open(db.clone());
    let mut stored_query = SymbolQuery::new().capabilities(coverage.1.iter().copied());
    if let Some(kinds) = &coverage.0 {
        stored_query = stored_query.kinds(kinds.iter().copied());
    }
    expect(&cache, &path, &stored_query, CacheLookup::Hit, "its own coverage");
    for (query, expected) in queries.iter().zip(&expected) {
        if covers(&coverage, query) {
            let (lookup, served) = cached(&cache, &path, query);
            assert_eq!(lookup, CacheLookup::Hit, "a covered input");
            assert_eq!(&served, expected, "a covered input: result");
        }
    }
    testing::only_analysis_key(&db);
}

/// The comparison facts a cached run of `query` serves, after asserting its
/// lookup and that the facts equal an uncached run's.
fn expect_comparison(
    cache: &SymbolCache,
    path: &Path,
    query: &SymbolQuery,
    lookup: CacheLookup,
    label: &str,
) -> Option<tree_hugger::change::ComparisonFacts> {
    let outcome = cache.query(read(path), query).expect("cached query");
    assert!(outcome.write_error.is_none(), "{label}: write failed: {:?}", outcome.write_error);
    assert_eq!(outcome.lookup, lookup, "{label}");
    let uncached = read(path).query(query).expect("uncached query");
    assert_eq!(as_value(&outcome.result), as_value(&uncached), "{label}: result");
    assert_eq!(outcome.result.index.comparison, uncached.index.comparison, "{label}: comparison facts");
    outcome.result.index.comparison
}

#[test]
fn comparison_facts_are_their_own_section_served_equal_to_an_uncached_analysis() {
    let dir = TempDir::new().expect("temp");
    let path = write(dir.path(), "lib.rs", RUST_SOURCE);
    let db = dir.path().join("cache.db");
    let cache = SymbolCache::open(db.clone());
    let comparison = SymbolQuery::new().capabilities([Capability::Comparison]);
    let declarations = SymbolQuery::new();

    let cold = expect_comparison(&cache, &path, &comparison, CacheLookup::Miss(CacheMiss::Absent), "cold");
    assert!(matches!(cold, Some(tree_hugger::change::ComparisonFacts::Analyzable(_))), "{cold:?}");
    let key = testing::only_analysis_key(&db);
    assert!(testing::raw_section(&db, &key, "comparison").is_some(), "a comparison row");
    let dump = tree_hugger::cache::database::dump(&db, &read(&path)).expect("dump");
    let dumped = serde_json::to_value(&dump).expect("dump JSON");
    let section = dumped["sections"]
        .as_array()
        .expect("sections")
        .iter()
        .find(|section| section["kind"] == "comparison")
        .expect("a dumped comparison section");
    let header = &section["contents"]["comparison"]["facts"]["analyzable"]["declarations"][0]["header"];
    assert_eq!(header.as_str().map(str::len), Some(64), "a hex fingerprint: {header}");
    let warm = expect_comparison(&cache, &path, &comparison, CacheLookup::Hit, "warm");
    assert_eq!(warm, cold);
    // A narrower query is served from the same analysis without the facts.
    assert_eq!(expect_comparison(&cache, &path, &declarations, CacheLookup::Hit, "narrowed"), None);
    let functions = SymbolQuery::new().kinds([SymbolKindV2::Function]).capabilities([Capability::Comparison]);
    assert_eq!(expect_comparison(&cache, &path, &functions, CacheLookup::Hit, "fewer kinds"), cold);

    // An analysis without the capability has no comparison row and widens.
    let other = write(dir.path(), "other/lib.rs", TS_SOURCE);
    expect_comparison(&cache, &other, &declarations, CacheLookup::Miss(CacheMiss::Absent), "declarations cold");
    let other_key = testing::analysis_keys(&db).into_iter().find(|candidate| *candidate != key).expect("second key");
    assert!(testing::raw_section(&db, &other_key, "comparison").is_none());
    let widened = expect_comparison(
        &cache,
        &other,
        &comparison,
        CacheLookup::WidenedCapabilities { parsed: true },
        "widened by comparison",
    );
    assert!(widened.is_some());
    assert!(testing::raw_section(&db, &other_key, "comparison").is_some());
}

#[test]
fn a_damaged_comparison_section_is_refused_and_recomputed_and_declarations_never_read_it() {
    let dir = TempDir::new().expect("temp");
    let path = write(dir.path(), "lib.rs", RUST_SOURCE);
    let db = dir.path().join("cache.db");
    let cache = SymbolCache::open(db.clone());
    let comparison = SymbolQuery::new().capabilities([Capability::Comparison]);
    let declarations = SymbolQuery::new().scopes([SymbolScope::Item, SymbolScope::Member]);
    let facts = expect_comparison(&cache, &path, &comparison, CacheLookup::Miss(CacheMiss::Absent), "cold");

    type Edit = fn(&mut Value);
    let cases: [(&str, Edit, CacheMiss); 5] = [
        (
            "another revision",
            |section| section["revision"] = json!(section["revision"].as_u64().expect("revision") + 1),
            CacheMiss::Malformed("a comparison section of another revision".into()),
        ),
        (
            "a parent after its child",
            |section| section["facts"]["Analyzable"]["declarations"][0]["parent"] = json!(5),
            CacheMiss::Malformed("a comparison parent that is not an earlier declaration".into()),
        ),
        (
            "a range past the source",
            |section| section["facts"]["Analyzable"]["declarations"][0]["declaration"] = json!([0, 1_000_000]),
            CacheMiss::Inconsistent("a comparison range past the source"),
        ),
        (
            "a renamed declaration",
            |section| section["facts"]["Analyzable"]["declarations"][0]["qualified_name"] = json!("Renamed"),
            CacheMiss::Inconsistent("comparison declarations that disagree with the records"),
        ),
        (
            "a dropped declaration",
            |section| {
                section["facts"]["Analyzable"]["declarations"].as_array_mut().expect("declarations").pop();
            },
            CacheMiss::Inconsistent("comparison declarations that disagree with the records"),
        ),
    ];
    for (label, damage, miss) in cases {
        let key = testing::only_analysis_key(&db);
        let mut analysis = testing::read_analysis(&db, &key);
        damage(&mut analysis["comparison"]);
        testing::write_analysis(&db, &key, &analysis);

        // A declaration query reads no comparison section.
        let before = generation(&db);
        expect(&cache, &path, &declarations, CacheLookup::Hit, &format!("{label}: declarations"));
        assert_eq!(generation(&db), before, "{label}: nothing rewritten for declarations");

        let refused = expect_comparison(&cache, &path, &comparison, CacheLookup::Miss(miss), label);
        assert_eq!(refused, facts, "{label}: recomputed");
        assert!(generation(&db) > before, "{label}: replaced");
        expect_comparison(&cache, &path, &comparison, CacheLookup::Hit, &format!("{label}: rewritten"));
    }

    edit_raw(&db, "comparison", |raw| raw.payload[0] ^= 1);
    expect(&cache, &path, &declarations, CacheLookup::Hit, "flipped byte: declarations");
    expect_comparison(
        &cache,
        &path,
        &comparison,
        CacheLookup::Miss(CacheMiss::Malformed("section checksum mismatch".into())),
        "flipped byte",
    );

    remove_section(&db, "comparison");
    expect(&cache, &path, &declarations, CacheLookup::Hit, "no comparison row: declarations");
    expect_comparison(&cache, &path, &comparison, CacheLookup::Miss(MISSING), "no comparison row");
}
