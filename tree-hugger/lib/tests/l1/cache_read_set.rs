//! The read set of a cached query: the item and member records are read by
//! every declaration query, and every other section only by a query that
//! needs it. Damage to a section a query does not read leaves that query a
//! warm hit with no parse; a query that reads the damaged section detects it,
//! recomputes, and the rewrite serves.
//!
//! Every served result is compared with an uncached query of the same path.

use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use tempfile::TempDir;
use tree_hugger::cache::{CacheLookup, CacheMiss, SymbolCache, testing};
use tree_hugger::{
    Capability, SourceFile, SymbolKindV2, SymbolQuery, SymbolQueryResult, SymbolScope, WorkCounters,
    work_counters,
};

/// Documented items, a documented field (a doc slot of the struct's
/// payload), locals, and an import.
const SOURCE: &str = "\
use std::fmt;

/// A documented point.
pub struct Point {
    /// The horizontal coordinate.
    pub x: i32,
}

/// Adds one.
pub fn helper(value: i32) -> i32 {
    let next = value + 1;
    next
}

pub fn undocumented(point: &Point) -> i32 {
    let doubled = point.x * 2;
    helper(doubled)
}

impl fmt::Display for Point {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, \"{}\", self.x)
    }
}
";

const FUNCTION_KINDS: [SymbolKindV2; 3] = [SymbolKindV2::Function, SymbolKindV2::Method, SymbolKindV2::Constructor];

const MISSING: CacheMiss = CacheMiss::Inconsistent("a section its coverage implies is missing");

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

/// The lookup, the result and the analysis work of one cached run; the write
/// must succeed.
fn cached(cache: &SymbolCache, path: &Path, query: &SymbolQuery) -> (CacheLookup, Value, WorkCounters) {
    let before = work_counters();
    let outcome = cache.query(read(path), query).expect("cached query");
    let work = work_counters().since(before);
    assert!(outcome.write_error.is_none(), "write failed: {:?}", outcome.write_error);
    (outcome.lookup, as_value(&outcome.result), work)
}

/// A warm hit equal to an uncached run, with no analysis work at all.
fn assert_warm(cache: &SymbolCache, path: &Path, query: &SymbolQuery, label: &str) {
    let (lookup, served, work) = cached(cache, path, query);
    assert_eq!(lookup, CacheLookup::Hit, "{label}");
    assert_eq!(work, WorkCounters::default(), "{label}: no parse, no pass");
    assert_eq!(served, uncached(path, query), "{label}: result");
}

/// A miss whose recomputed result equals an uncached run, after which the
/// rewritten analysis is a warm hit.
fn assert_recomputed(cache: &SymbolCache, path: &Path, query: &SymbolQuery, miss: fn(&CacheMiss) -> bool, label: &str) {
    let (lookup, served, work) = cached(cache, path, query);
    assert!(matches!(&lookup, CacheLookup::Miss(reason) if miss(reason)), "{label}: {lookup:?}");
    assert_eq!(work.parser_constructions, 1, "{label}: recomputed by one parse");
    assert_eq!(served, uncached(path, query), "{label}: result");
    assert_warm(cache, path, query, &format!("{label}: rewritten"));
}

/// A database holding the complete index of [`SOURCE`] at `lib.rs`.
fn warm_complete() -> (TempDir, PathBuf, PathBuf, SymbolCache) {
    let dir = TempDir::new().expect("temp");
    let path = dir.path().join("lib.rs");
    std::fs::write(&path, SOURCE).expect("write source");
    let db = dir.path().join("cache.db");
    let cache = SymbolCache::open(db.clone());
    let (lookup, ..) = cached(&cache, &path, &SymbolQuery::complete_index());
    assert_eq!(lookup, CacheLookup::Miss(CacheMiss::Absent));
    (dir, path, db, cache)
}

fn remove_section(db: &Path, name: &str) {
    let key = testing::only_analysis_key(db);
    let mut analysis = testing::read_analysis(db, &key);
    assert!(analysis.as_object_mut().expect("analysis").remove(name).is_some(), "a {name} section");
    testing::write_analysis(db, &key, &analysis);
}

/// Replaces `name`'s postcard value with bytes no stored type decodes.
fn corrupt_section(db: &Path, name: &str) {
    testing::set_section_bytes(db, &testing::only_analysis_key(db), name, &[0xff; 9]);
}

fn edit_section(db: &Path, name: &str, edit: impl FnOnce(&mut Value)) {
    let key = testing::only_analysis_key(db);
    let mut analysis = testing::read_analysis(db, &key);
    edit(&mut analysis[name]);
    testing::write_analysis(db, &key, &analysis);
}

/// The declaration-only lookups: `hug functions --count`, a listing of
/// every kind, and a locals listing (which reads the locals section).
fn declaration_only() -> [(SymbolQuery, &'static str); 3] {
    [
        (SymbolQuery::new().kinds(FUNCTION_KINDS), "functions count"),
        (SymbolQuery::new().scopes([SymbolScope::Item, SymbolScope::Member]), "item and member declarations"),
        (SymbolQuery::new().scopes([SymbolScope::Local]), "locals"),
    ]
}

fn is_missing(miss: &CacheMiss) -> bool {
    *miss == MISSING
}

fn is_malformed(miss: &CacheMiss) -> bool {
    matches!(miss, CacheMiss::Malformed(_))
}

/// Damages `section` both ways (deleted, undecodable): each declaration-only
/// lookup stays a warm hit, and `reader` (a query that needs the section)
/// detects the damage and recomputes.
fn assert_read_only_by(section: &str, reader: &SymbolQuery) {
    type Damage = (&'static str, fn(&Path, &str), fn(&CacheMiss) -> bool);
    let damages: [Damage; 2] = [("deleted", remove_section, is_missing), ("undecodable", corrupt_section, is_malformed)];
    for (label, damage, miss) in damages {
        let (_dir, path, db, cache) = warm_complete();
        assert_warm(&cache, &path, reader, &format!("{section}: intact, the reader"));
        damage(&db, section);
        for (query, name) in declaration_only() {
            assert_warm(&cache, &path, &query, &format!("{section} {label}: {name}"));
        }
        assert_recomputed(&cache, &path, reader, miss, &format!("{section} {label}: the reader"));
    }
}

#[test]
fn a_declaration_only_query_is_served_without_the_docs_section() {
    assert_read_only_by("docs", &SymbolQuery::new().capabilities([Capability::Documentation]));
    // Structured docs are parsed from the documentation, so they read it too.
    assert_read_only_by("docs", &SymbolQuery::new().capabilities([Capability::StructuredDocs]));
}

#[test]
fn a_declaration_only_query_is_served_without_the_metrics_section() {
    // The `--undocumented` selector reads `has_docs`, a metric.
    assert_read_only_by("metrics", &SymbolQuery::new().undocumented(true));
    assert_read_only_by("metrics", &SymbolQuery::new().capabilities([Capability::Metrics]));
}

#[test]
fn a_declaration_only_query_is_served_without_the_imports_section() {
    assert_read_only_by("imports", &SymbolQuery::new().capabilities([Capability::Imports]));
    // Re-exports and reference evidence are checked against the imports.
    assert_read_only_by("imports", &SymbolQuery::new().capabilities([Capability::Reexports]));
    assert_read_only_by("imports", &SymbolQuery::new().capabilities([Capability::Occurrences]));
}

/// The documentation and metrics a query asks for are the ones an uncached
/// query computes, item, member and local alike, including a field's doc
/// comment in its type's payload; a query that does not ask holds none.
#[test]
fn served_documentation_and_metrics_equal_an_uncached_query() {
    let (_dir, path, _db, cache) = warm_complete();
    let documented = SymbolQuery::new().capabilities([Capability::Documentation, Capability::Metrics]);
    assert_warm(&cache, &path, &documented, "documentation and metrics");
    let served = cached(&cache, &path, &documented).1;
    let symbols = served["index"]["symbols"].as_array().expect("symbols");
    let point = symbols.iter().find(|record| record["identity"]["name"] == "Point").expect("Point");
    assert_eq!(point["docs"]["raw_doc"], "A documented point.");
    assert_eq!(point["kind_data"]["data"]["fields"][0]["docs"], "The horizontal coordinate.", "a payload doc slot");
    assert!(symbols.iter().any(|record| record["scope"] == "Local"), "locals are served with their entries");
    assert!(symbols.iter().all(|record| record["metrics"].is_object()), "every record has its metrics");

    let plain = cached(&cache, &path, &SymbolQuery::new()).1;
    let plain_point = plain["index"]["symbols"]
        .as_array()
        .expect("symbols")
        .iter()
        .find(|record| record["identity"]["name"] == "Point")
        .expect("Point")
        .clone();
    assert!(plain_point["docs"].get("raw_doc").is_none(), "{plain_point}");
    assert!(plain_point["kind_data"]["data"]["fields"][0].get("docs").is_none(), "{plain_point}");
    assert!(plain_point.get("metrics").is_none(), "{plain_point}");
    assert_eq!(plain["index"]["imports"], json!([]), "no imports without the capability");
}

fn is_inconsistent(reason: &'static str) -> impl Fn(&CacheMiss) -> bool {
    move |miss| *miss == CacheMiss::Inconsistent(reason)
}

/// One edit to the stored `docs` or `metrics` section and the reason a query
/// that reads it reports.
type FacetEdit = (&'static str, &'static str, fn(&mut Value), &'static str);

/// A per-record section is checked against the records it is read with: its
/// identity digests, its entry counts and each entry's payload slots. A
/// query that reads both refuses a disagreement and recomputes; an
/// item-scoped query, which reads no locals, is not affected by a local
/// entry's.
#[test]
fn a_docs_or_metrics_section_written_for_other_records_is_refused_by_the_queries_that_read_it() {
    let edits: [FacetEdit; 6] = [
        ("docs", "item identity", |docs| docs["items_identity"][0] = json!(docs["items_identity"][0].as_u64().unwrap() ^ 1), "a per-record section written for other item records"),
        ("docs", "local identity", |docs| docs["locals_identity"][0] = json!(docs["locals_identity"][0].as_u64().unwrap() ^ 1), "a per-record section written for other local records"),
        ("docs", "an item entry dropped", |docs| drop(docs["items"].as_array_mut().unwrap().pop()), "a per-record section whose entries do not match its records"),
        ("docs", "a local entry dropped", |docs| drop(docs["locals"].as_array_mut().unwrap().pop()), "a per-record section whose entries do not match its records"),
        ("docs", "an extra payload slot", |docs| docs["items"].as_array_mut().unwrap().iter_mut().for_each(|entry| entry["slots"].as_array_mut().unwrap().push(Value::Null)), "documentation that disagrees with its record's payload"),
        ("metrics", "a record without metrics", |metrics| metrics["items"][0] = Value::Null, "a record without metrics under the metrics capability"),
    ];
    for (section, label, edit, reason) in edits {
        let (_dir, path, db, cache) = warm_complete();
        edit_section(&db, section, edit);
        for (query, name) in declaration_only() {
            assert_warm(&cache, &path, &query, &format!("{section} {label}: {name}"));
        }
        let capability = if section == "docs" { Capability::Documentation } else { Capability::Metrics };
        // Only the locals' identity needs the locals read; their count is
        // checked against the item section's local slots.
        if label == "local identity" {
            let items = SymbolQuery::new().scopes([SymbolScope::Item, SymbolScope::Member]).capabilities([capability]);
            assert_warm(&cache, &path, &items, &format!("{section} {label}: item-scoped, no locals read"));
        }
        let reader = SymbolQuery::new().capabilities([capability]);
        let check = is_inconsistent(reason);
        let (lookup, served, _) = cached(&cache, &path, &reader);
        assert!(matches!(&lookup, CacheLookup::Miss(miss) if check(miss)), "{section} {label}: {lookup:?}");
        assert_eq!(served, uncached(&path, &reader), "{section} {label}: result");
        assert_warm(&cache, &path, &reader, &format!("{section} {label}: rewritten"));
    }
}
