use std::collections::BTreeMap;

use tempfile::TempDir;

use super::*;
use crate::cache::testing;
use crate::file::query::Capability;
use crate::{SourceFile, SymbolScope};

const SOURCE: &str = "\
pub struct Config { pub depth: usize }
impl Config {
    /// Builds one.
    pub fn new() -> Self { Config { depth: helper(1) } }
}
fn helper(n: usize) -> usize { let local = n; local }
#[cfg(test)]
mod tests {
    #[test]
    fn builds() {}
}
";

fn names_query() -> SymbolQuery {
    SymbolQuery::new().scopes([SymbolScope::Item, SymbolScope::Member]).capabilities([Capability::Flags])
}

fn source(path: &Path, text: &str) -> SourceFile {
    SourceFile::from_historical_bytes(path.to_path_buf(), text.as_bytes().to_vec(), None, |_| false).unwrap()
}

/// Analyzes `files` into `cache` and publishes them as `scope`.
fn publish(cache: &SymbolCache, scope: &ScopeName, files: &[(PathBuf, &str)]) -> ScopePublication {
    let claim = cache.begin_scope(scope.clone()).unwrap();
    let mapping = files
        .iter()
        .map(|(path, text)| (path.clone(), cache.query(source(path, text), &names_query()).unwrap().analysis))
        .collect();
    cache.publish_scope(&claim, mapping).unwrap()
}

#[test]
fn a_selected_scope_key_gives_back_its_root_and_never_equals_another_scope() {
    let root = PathBuf::from("/work/repo é");
    let names = [
        ScopeName::directory(&root),
        ScopeName::selected(&root, "src/**"),
        ScopeName::selected(&root, "src/*"),
        ScopeName::directory(root.join("src")),
    ];
    let roots: Vec<_> = names.iter().map(|name| scope_root(&name.key())).collect();

    assert_eq!(roots, [Some(root.clone()), Some(root.clone()), Some(root.clone()), Some(root.join("src"))]);
    let distinct: std::collections::BTreeSet<_> = names.iter().map(ScopeName::key).collect();
    assert_eq!(distinct.len(), names.len());
    // A directory scope keeps the key every version of this layout reads.
    assert_eq!(names[0].key(), PathKey::from_path(&root));
    // An older binary cannot name the root of a selected scope, so it keeps it.
    assert_eq!(names[1].key().to_path(), None);
}

#[test]
fn a_truncated_selected_key_has_no_root() {
    let whole = ScopeName::selected("/work/repo", "").key();
    assert_eq!(scope_root(&whole), Some(PathBuf::from("/work/repo")));
    let selected = ScopeName::selected("/work/repo", "s").key();
    for length in 0..12 {
        assert_eq!(scope_root(&PathKey(selected.0[..length].to_vec())), None, "{length}");
    }
}

#[test]
fn a_scope_is_absent_without_a_database_and_creates_none() {
    let dir = TempDir::new().unwrap();
    let database = dir.path().join("th.db");
    let cache = SymbolCache::open(database.clone());
    let scope = ScopeName::directory(dir.path());

    let claim = cache.begin_scope(scope.clone()).unwrap();
    let stored = cache.stored_scope(&scope, &names_query()).unwrap();

    assert_eq!(claim.generation(), 0);
    assert!(stored.is_none());
    assert!(!database.exists());
    // The claim still publishes once something creates the database.
    assert_eq!(publish(&cache, &scope, &[]), ScopePublication::Published { generation: 1 });
    assert_eq!(cache.publish_scope(&claim, Vec::new()), Ok(ScopePublication::Superseded));
}

#[test]
fn a_database_of_another_program_is_an_error_not_an_absent_scope() {
    let dir = TempDir::new().unwrap();
    let database = dir.path().join("th.db");
    testing::execute(&database, "CREATE TABLE notes (body TEXT)");
    let cache = SymbolCache::open(database);
    let scope = ScopeName::directory(dir.path());

    assert_eq!(cache.begin_scope(scope.clone()), Err(StoreError::Foreign));
    assert_eq!(cache.stored_scope(&scope, &names_query()).map(|_| ()), Err(StoreError::Foreign));
}

#[test]
fn stored_declarations_equal_a_query_of_the_same_bytes() {
    let dir = TempDir::new().unwrap();
    let cache = SymbolCache::open(dir.path().join("th.db"));
    let scope = ScopeName::directory(dir.path());
    let files: Vec<(PathBuf, &str)> = vec![
        (dir.path().join("src/lib.rs"), SOURCE),
        (dir.path().join("web/app.ts"), "export class App { run() { return 1 } }\nfunction hidden() {}\n"),
        (dir.path().join("tool.py"), "class Tool:\n    def go(self):\n        pass\n"),
    ];
    assert_eq!(publish(&cache, &scope, &files), ScopePublication::Published { generation: 1 });

    let stored = cache.stored_scope(&scope, &names_query()).unwrap().unwrap();

    assert_eq!(stored.generation, 1);
    let stored: BTreeMap<PathBuf, Vec<SymbolRecord>> =
        stored.files.into_iter().map(|file| (file.path, file.declarations.unwrap())).collect();
    let expected: BTreeMap<PathBuf, Vec<SymbolRecord>> = files
        .iter()
        .map(|(path, text)| {
            let uncached = source(path, text).query(&names_query()).unwrap();
            let prefix = uncached.name_prefix().to_owned();
            let records = uncached.index.symbols.into_iter().map(|mut record| {
                let name = record.identity.qualified_name.strip_prefix(&prefix).unwrap().to_owned();
                record.identity.qualified_name = name;
                record
            });
            (path.clone(), records.collect())
        })
        .collect();
    assert_eq!(serde_json::to_value(&stored).unwrap(), serde_json::to_value(&expected).unwrap());
    // Spelled out for one file, so an extraction that returned nothing on
    // both sides cannot pass.
    let facts: Vec<(&str, u32, bool, bool)> = stored[&files[0].0]
        .iter()
        .map(|record| {
            let visibility = &record.visibility;
            let line = record.source.declaration_span.start.line;
            (record.identity.qualified_name.as_str(), line, visibility.is_exported, visibility.is_test)
        })
        .collect();
    assert_eq!(
        facts,
        [
            ("Config", 1, true, false),
            ("Config::depth", 1, false, false),
            ("Config::new", 4, false, false),
            ("helper", 6, false, false),
            ("tests", 8, false, true),
            ("tests::builds", 10, false, true),
        ]
    );
}

#[test]
fn a_file_below_a_packages_tests_directory_is_a_test_file() {
    let dir = TempDir::new().unwrap();
    let cache = SymbolCache::open(dir.path().join("th.db"));
    let scope = ScopeName::directory(dir.path());
    let package = dir.path().join("pkg");
    publish(&cache, &scope, &[(package.join("tests/it.rs"), "fn run() {}\n"), (package.join("src/lib.rs"), "fn run() {}\n")]);

    let files = cache.stored_scope(&scope, &names_query()).unwrap().unwrap().files;

    let test_files: Vec<&PathBuf> =
        files.iter().filter(|file| file.is_test_file(|dir| dir == package)).map(|file| &file.path).collect();
    assert_eq!(test_files, [&package.join("tests/it.rs")]);
    assert!(files.iter().all(|file| !file.is_test_file(|_| false)));
}

#[test]
fn a_damaged_or_uncovered_file_is_unusable_and_the_others_still_answer() {
    let dir = TempDir::new().unwrap();
    let database = dir.path().join("th.db");
    let cache = SymbolCache::open(database.clone());
    let scope = ScopeName::directory(dir.path());
    let (good, damaged) = (dir.path().join("a.rs"), dir.path().join("b.rs"));
    publish(&cache, &scope, &[(good, "fn good() {}\n"), (damaged.clone(), "fn lost() {}\n")]);
    let key = cache.key(&source(&damaged, "fn lost() {}\n")).unwrap();
    let mut raw = testing::raw_section(&database, &key, "items").unwrap();
    raw.payload[0] ^= 0xff;
    testing::set_raw_section(&database, &key, "items", &raw);

    let files = cache.stored_scope(&scope, &names_query()).unwrap().unwrap().files;

    assert_eq!(files[0].declarations.as_ref().unwrap().len(), 1);
    assert!(
        matches!(files[1].declarations, Err(UnusableFile::Damaged(CacheMiss::Malformed(_)))),
        "{:?}",
        files[1].declarations
    );

    testing::execute(&database, &format!("DELETE FROM section WHERE analysis_key = x'{key}'"));
    let files = cache.stored_scope(&scope, &names_query()).unwrap().unwrap().files;
    assert!(matches!(files[1].declarations, Err(UnusableFile::Damaged(CacheMiss::Inconsistent(_)))));

    // Metrics were never computed, and locals are not an inventory's to give.
    for query in [names_query().capabilities([Capability::Metrics]), SymbolQuery::new()] {
        let files = cache.stored_scope(&scope, &query).unwrap().unwrap().files;
        assert_eq!(files[0].declarations.as_ref().err(), Some(&UnusableFile::NotCovered));
    }
}

#[test]
fn an_analysis_stored_without_flags_does_not_cover_a_query_for_them() {
    let dir = TempDir::new().unwrap();
    let cache = SymbolCache::open(dir.path().join("th.db"));
    let scope = ScopeName::directory(dir.path());
    let path = dir.path().join("a.rs");
    let plain = SymbolQuery::new().scopes([SymbolScope::Item, SymbolScope::Member]);
    let claim = cache.begin_scope(scope.clone()).unwrap();
    let analysis = cache.query(source(&path, SOURCE), &plain).unwrap().analysis;
    cache.publish_scope(&claim, vec![(path, analysis)]).unwrap();

    let covered = |query: &SymbolQuery| cache.stored_scope(&scope, query).unwrap().unwrap().files.remove(0).declarations;

    assert!(covered(&plain).is_ok_and(|records| records.len() == 6));
    assert_eq!(covered(&names_query()).err(), Some(UnusableFile::NotCovered));
}

#[test]
fn a_verification_is_fresh_up_to_the_bound_and_never_from_the_future() {
    let at = |verified_at| StoredScope { generation: 1, verified_at, read_at: 10_000, files: Vec::new() };
    let hour = Duration::from_secs(3_600);

    assert!(at(10_000).verified_within(hour));
    assert!(at(6_400).verified_within(hour));
    assert!(!at(6_399).verified_within(hour));
    assert!(!at(10_001).verified_within(hour));
}
