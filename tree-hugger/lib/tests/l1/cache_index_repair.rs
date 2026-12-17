//! Damaged name indexes (projections) of an otherwise sound cache. A warm
//! run that finds an index's marker missing, invalidated by a row edit, of
//! another revision or generation, or disagreeing with its row count still
//! reports exactly what an uncached run does, and rebuilds that index from
//! the stored sections without parsing; the run after it trusts the index
//! and falls back to analyzing no candidate.

use std::collections::BTreeSet;
use std::num::NonZeroUsize;
use std::path::Path;

use tempfile::TempDir;
use tree_hugger::cache::{CacheLookup, SymbolCache, testing};
use tree_hugger::change::CachePolicy;
use tree_hugger::package::checkout::ChangedBase;
use tree_hugger::scanner::SourceSelection;
use tree_hugger::{
    BlastRadiusRequest, Capability, DependentSearch, SourceFile, SymbolQuery, SymbolScope, WorkCounters,
};

const MAIN: &str = "refs/heads/main";

const PARSE: &str = "\
pub struct Parser;

impl Parser {
    pub fn parse(&self, text: &str) -> usize {
        text.len()
    }
}

pub fn parse(text: &str) -> usize {
    text.len()
}

pub fn run() {
    parse(\"x\");
}
";

/// A package where every index holds rows in some analysis: a changed API
/// with a same-file, an imported and an alias-imported caller, and a file
/// whose import and member indexes are computed-empty.
fn package() -> TempDir {
    let dir = TempDir::new().unwrap();
    let files = [
        ("Cargo.toml", "[package]\nname = \"demo\"\n"),
        ("src/parse.rs", PARSE),
        ("src/cli.rs", "use crate::parse::parse;\n\npub fn main() {\n    parse(\"y\");\n}\n"),
        ("src/alias.rs", "use crate::parse::parse as p;\n\npub fn aliased() {\n    p(\"z\");\n}\n"),
        ("src/other.rs", "pub fn unrelated() -> u32 {\n    7\n}\n"),
    ];
    for (path, contents) in files {
        let full = dir.path().join(path);
        std::fs::create_dir_all(full.parent().unwrap()).unwrap();
        std::fs::write(full, contents).unwrap();
    }
    let mut opts = git2::RepositoryInitOptions::new();
    opts.initial_head(MAIN);
    let git = git2::Repository::init_opts(dir.path(), &opts).unwrap();
    let mut index = git.index().unwrap();
    index.add_all(["*"], git2::IndexAddOption::DEFAULT, None).unwrap();
    index.write().unwrap();
    let signature = git2::Signature::now("index fixture", "fixture@example.com").unwrap();
    let tree = git.find_tree(index.write_tree().unwrap()).unwrap();
    git.commit(Some(MAIN), &signature, &signature, "fixture", &tree, &[]).unwrap();
    std::fs::write(dir.path().join("src/parse.rs"), PARSE.replace("text: &str)", "text: &str, strict: bool)")).unwrap();
    dir
}

/// The whole report, every field, as its debug form.
fn report(start: &Path, cache: CachePolicy<'_>) -> String {
    let request = BlastRadiusRequest {
        start,
        base: ChangedBase::Omitted,
        selection: SourceSelection::default(),
        cache,
        query: SymbolQuery::new().scopes([SymbolScope::Item, SymbolScope::Member]),
        has_declaration_selectors: false,
        changes: BTreeSet::new(),
        classes: BTreeSet::new(),
        include_formatting: false,
        dependents: DependentSearch::Search { depth: NonZeroUsize::MIN, include_name_only: true, include_name_only_test_paths: false },
    };
    format!("{:#?}", tree_hugger::blast_radius(request).unwrap())
}

fn warm(start: &Path, cache: &SymbolCache) -> (String, WorkCounters) {
    let before = tree_hugger::work_counters();
    let report = report(start, CachePolicy::Use(cache));
    (report, tree_hugger::work_counters().since(before))
}

/// `(analysis key, projection, revision, generation, cardinality, digest)`
/// of every marker, in key and projection order.
type Marker = (Vec<u8>, i64, i64, i64, i64, Vec<u8>);

fn markers(db: &Path) -> Vec<Marker> {
    let connection = rusqlite::Connection::open(db).unwrap();
    let mut statement = connection
        .prepare(
            "SELECT analysis_key, projection, revision, generation, cardinality, digest FROM projection \
             ORDER BY analysis_key, projection",
        )
        .unwrap();
    statement
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?, row.get(4)?, row.get(5)?)))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap()
}

/// `(code, table, a forged row's columns and values)` of each index.
const DECLARED: (i64, &str, &str) = (1, "declared_name", "(analysis_key, name, kind, scope) SELECT key, 'forged', 0, 0");
const IMPORT: (i64, &str, &str) = (2, "import_name", "(analysis_key, source, name) SELECT key, NULL, 'forged'");
const EXPORT: (i64, &str, &str) = (3, "export_name", "(analysis_key, name) SELECT key, 'forged'");
const IMPL_MEMBER: (i64, &str, &str) = (4, "impl_member", "(analysis_key, type_name, member) SELECT key, 'forged', 'forged'");
const USED: (i64, &str, &str) = (5, "used_name", "(analysis_key, name) SELECT key, 'forged'");

#[derive(Debug, Clone, Copy)]
enum Damage {
    /// The marker row is deleted; the index rows stay.
    MissingMarker,
    /// A forged row is added to each marked index, and its trigger deletes
    /// the marker.
    RowEdit,
    /// The marker is of an older projection revision.
    OldRevision,
    /// The marker names another analysis generation.
    StaleGeneration,
    /// The marker counts one row more than the index holds.
    CountMismatch,
}

fn damage(db: &Path, (code, table, forged): (i64, &str, &str), damage: Damage) {
    let sql = match damage {
        Damage::MissingMarker => format!("DELETE FROM projection WHERE projection = {code}"),
        Damage::RowEdit => format!(
            "INSERT INTO {table} {forged} FROM analysis \
             WHERE key IN (SELECT analysis_key FROM projection WHERE projection = {code})"
        ),
        Damage::OldRevision => format!("UPDATE projection SET revision = revision - 1 WHERE projection = {code}"),
        Damage::StaleGeneration => format!("UPDATE projection SET generation = generation + 1 WHERE projection = {code}"),
        Damage::CountMismatch => format!("UPDATE projection SET cardinality = cardinality + 1 WHERE projection = {code}"),
    };
    testing::execute(db, &sql);
}

fn repairs_a_damaged_index(index: (i64, &str, &str), kind: Damage) {
    let repo = package();
    let db_dir = TempDir::new().unwrap();
    let db = db_dir.path().join("cache.db");
    let cache = SymbolCache::open(db.clone());
    let uncached = report(repo.path(), CachePolicy::Disabled);
    assert_eq!(report(repo.path(), CachePolicy::Use(&cache)), uncached, "cold");
    let intact = markers(&db);
    let (code, table, _) = index;
    assert!(
        intact.iter().any(|marker| marker.1 == code && marker.4 > 0),
        "{table}: some analysis holds rows, so the damage is visible"
    );

    damage(&db, index, kind);
    assert_ne!(markers(&db), intact, "{table} {kind:?}: the damage reached the markers");

    let (first, work) = warm(repo.path(), &cache);
    assert_eq!(first, uncached, "{table} {kind:?}: the damaged run reports what an uncached run does");
    assert!(work.index_rebuilds > 0, "{table} {kind:?}: the index was rebuilt");
    assert_eq!(work.parser_constructions, 0, "{table} {kind:?}: rebuilt from the stored sections, not reparsed");
    assert_eq!(markers(&db), intact, "{table} {kind:?}: every marker is the one first written");
    assert_eq!(testing::query_i64(&db, &format!("SELECT COUNT(*) FROM {table} WHERE {}", forged_column(table))), 0);

    let (second, work) = warm(repo.path(), &cache);
    assert_eq!(second, uncached, "{table} {kind:?}: the repaired run");
    assert_eq!(work.index_rebuilds, 0, "{table} {kind:?}: the repaired index is trusted");
    assert_eq!(work.name_index_fallbacks, 0, "{table} {kind:?}: no candidate falls back to analysis");
    assert_eq!(work.parser_constructions, 0);
}

fn forged_column(table: &str) -> &'static str {
    match table {
        "impl_member" => "type_name = 'forged'",
        _ => "name = 'forged'",
    }
}

macro_rules! index_repair_tests {
    ($($name:ident: $index:expr, $damage:expr;)+) => {
        $(
            #[test]
            fn $name() {
                repairs_a_damaged_index($index, $damage);
            }
        )+
    };
}

index_repair_tests! {
    declared_missing_marker: DECLARED, Damage::MissingMarker;
    declared_row_edit: DECLARED, Damage::RowEdit;
    declared_old_revision: DECLARED, Damage::OldRevision;
    declared_stale_generation: DECLARED, Damage::StaleGeneration;
    declared_count_mismatch: DECLARED, Damage::CountMismatch;
    import_missing_marker: IMPORT, Damage::MissingMarker;
    import_row_edit: IMPORT, Damage::RowEdit;
    import_old_revision: IMPORT, Damage::OldRevision;
    import_stale_generation: IMPORT, Damage::StaleGeneration;
    import_count_mismatch: IMPORT, Damage::CountMismatch;
    export_missing_marker: EXPORT, Damage::MissingMarker;
    export_row_edit: EXPORT, Damage::RowEdit;
    export_old_revision: EXPORT, Damage::OldRevision;
    export_stale_generation: EXPORT, Damage::StaleGeneration;
    export_count_mismatch: EXPORT, Damage::CountMismatch;
    impl_member_missing_marker: IMPL_MEMBER, Damage::MissingMarker;
    impl_member_row_edit: IMPL_MEMBER, Damage::RowEdit;
    impl_member_old_revision: IMPL_MEMBER, Damage::OldRevision;
    impl_member_stale_generation: IMPL_MEMBER, Damage::StaleGeneration;
    impl_member_count_mismatch: IMPL_MEMBER, Damage::CountMismatch;
    used_missing_marker: USED, Damage::MissingMarker;
    used_row_edit: USED, Damage::RowEdit;
    used_old_revision: USED, Damage::OldRevision;
    used_stale_generation: USED, Damage::StaleGeneration;
    used_count_mismatch: USED, Damage::CountMismatch;
}

/// An undamaged warm run rebuilds nothing and excludes candidates by name:
/// a computed-empty index (no imports, no members) is a trusted marker
/// counting no rows, never a missing index.
#[test]
fn computed_empty_indexes_are_trusted_and_nothing_is_rebuilt() {
    let repo = package();
    let db_dir = TempDir::new().unwrap();
    let db = db_dir.path().join("cache.db");
    let cache = SymbolCache::open(db.clone());
    let uncached = report(repo.path(), CachePolicy::Disabled);
    assert_eq!(report(repo.path(), CachePolicy::Use(&cache)), uncached, "cold");
    let empty_imports = markers(&db).iter().filter(|marker| marker.1 == IMPORT.0 && marker.4 == 0).count();
    assert!(empty_imports > 0, "some analysis has a computed-empty import index");

    let (warm_report, work) = warm(repo.path(), &cache);
    assert_eq!(warm_report, uncached);
    assert_eq!(work.index_rebuilds, 0);
    assert_eq!(work.name_index_fallbacks, 0, "every candidate is answered by its indexes");
    assert_eq!(work.parser_constructions, 0);
}

/// When an index is untrusted and a section the served query did not read
/// is damaged too, the stored coverage is analyzed once and the analysis
/// replaced: its indexes and the damaged section are both whole again.
#[test]
fn an_index_whose_sections_are_damaged_is_rebuilt_by_one_reanalysis() {
    let repo = package();
    let db_dir = TempDir::new().unwrap();
    let db = db_dir.path().join("cache.db");
    let cache = SymbolCache::open(db.clone());
    let path = repo.path().join("src/cli.rs");
    let declarations = SymbolQuery::new();
    let full = SymbolQuery::new().capabilities([Capability::Occurrences]);
    let query = |query: &SymbolQuery| cache.query(SourceFile::read(&path).unwrap(), query).unwrap().lookup;
    assert!(matches!(query(&full), CacheLookup::Miss(_)), "cold");
    let key = testing::only_analysis_key(&db);
    let intact = markers(&db);

    testing::execute(&db, "DELETE FROM projection WHERE projection = 2");
    let mut occurrences = testing::raw_section(&db, &key, "occurrences").expect("an occurrences row");
    occurrences.checksum[0] ^= 1;
    testing::set_raw_section(&db, &key, "occurrences", &occurrences);

    let before = tree_hugger::work_counters();
    assert_eq!(query(&declarations), CacheLookup::Hit, "the declarations still serve");
    assert_eq!(tree_hugger::work_counters().since(before).parser_constructions, 1, "one reanalysis");
    let replaced: Vec<Marker> = intact.iter().map(|marker| (marker.0.clone(), marker.1, marker.2, marker.3 + 1, marker.4, marker.5.clone())).collect();
    assert_eq!(markers(&db), replaced, "every index is rebuilt for the replacing generation");

    let before = tree_hugger::work_counters();
    assert_eq!(query(&full), CacheLookup::Hit, "the damaged section was replaced");
    let work = tree_hugger::work_counters().since(before);
    assert_eq!((work.parser_constructions, work.index_rebuilds), (0, 0));
}
