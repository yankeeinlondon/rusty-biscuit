//! The file-wide test classification of historical and current sources:
//! each side of a comparison is classified by its own tree's package layout
//! (the pinned base tree for a base blob, today's checkout for the current
//! file), captured once with the `SourceFile` and applied identically on
//! uncached, cold and warm queries, so a cache entry shared between trees
//! never carries one tree's classification into the other.

use std::collections::BTreeSet;
use std::num::NonZeroUsize;
use std::path::Path;

use tempfile::TempDir;
use tree_hugger::cache::{CacheLookup, SymbolCache};
use tree_hugger::change::{CachePolicy, ChangeKind, ChangeRequest, compare_changes};
use tree_hugger::package::checkout::ChangedBase;
use tree_hugger::scanner::SourceSelection;
use tree_hugger::{
    BlastEntry, BlastRadiusRequest, Capability, DependentSearch, SourceFile, SymbolQuery, SymbolScope,
};

const MAIN: &str = "refs/heads/main";
const CARGO: &str = "[package]\nname = \"demo\"\n";
const OLD: &str = "pub fn scenario() {}\n";

struct Repo {
    dir: TempDir,
}

impl Repo {
    fn committed(files: &[(&str, &str)]) -> Self {
        let dir = TempDir::new().unwrap();
        let mut opts = git2::RepositoryInitOptions::new();
        opts.initial_head(MAIN);
        git2::Repository::init_opts(dir.path(), &opts).unwrap();
        let repo = Self { dir };
        for (path, contents) in files {
            repo.write(path, contents);
        }
        let git = git2::Repository::open(repo.path()).unwrap();
        let mut index = git.index().unwrap();
        index.add_all(["*"], git2::IndexAddOption::DEFAULT, None).unwrap();
        index.write().unwrap();
        let signature = git2::Signature::now("historical fixture", "fixture@example.com").unwrap();
        let tree = git.find_tree(index.write_tree().unwrap()).unwrap();
        git.commit(Some(MAIN), &signature, &signature, "fixture", &tree, &[]).unwrap();
        repo
    }

    fn path(&self) -> &Path {
        self.dir.path()
    }

    fn write(&self, relative: &str, contents: &str) {
        let full = self.path().join(relative);
        std::fs::create_dir_all(full.parent().unwrap()).unwrap();
        std::fs::write(full, contents).unwrap();
    }

    fn remove(&self, relative: &str) {
        std::fs::remove_file(self.path().join(relative)).unwrap();
    }
}

/// Which test selector a request carries.
#[derive(Debug, Clone, Copy)]
enum Tests {
    Any,
    Only,
    Excluded,
}

/// `(change, name, is_test)` of each reported declaration, under `tests`.
fn reported(repo: &Repo, cache: CachePolicy<'_>, tests: Tests) -> Vec<(ChangeKind, String, bool)> {
    // Flags are required so the unfiltered report carries `is_test` too.
    let query = SymbolQuery::new().scopes([SymbolScope::Item, SymbolScope::Member]).capabilities([Capability::Flags]);
    let query = match tests {
        Tests::Any => query,
        Tests::Only => query.tests_only(true),
        Tests::Excluded => query.exclude_tests(true),
    };
    let report = tree_hugger::blast_radius(BlastRadiusRequest {
        start: repo.path(),
        base: ChangedBase::Omitted,
        selection: SourceSelection::default(),
        cache,
        query,
        has_declaration_selectors: !matches!(tests, Tests::Any),
        changes: BTreeSet::new(),
        classes: BTreeSet::new(),
        include_formatting: false,
        dependents: DependentSearch::Search { depth: NonZeroUsize::MIN, include_name_only: false, include_name_only_test_paths: false },
    })
    .unwrap();
    report
        .entries
        .iter()
        .filter_map(|entry| match entry {
            BlastEntry::Symbol(symbol) => Some((
                symbol.change.kind,
                symbol.change.name.clone(),
                symbol.change.record.as_ref().expect("reported record").visibility.is_test,
            )),
            BlastEntry::FileLevel(_) => None,
        })
        .collect()
}

/// Every selector, uncached and through a cold then a warm cache, agrees
/// with `expected` (the unfiltered report).
fn assert_every_path(repo: &Repo, expected: &[(ChangeKind, String, bool)]) {
    let database = TempDir::new().unwrap();
    let cache = SymbolCache::open(database.path().join("tree-hugger.db"));
    let policies = [("uncached", CachePolicy::Disabled), ("cold", CachePolicy::Use(&cache)), ("warm", CachePolicy::Use(&cache))];
    for (label, policy) in policies {
        assert_eq!(reported(repo, policy, Tests::Any), expected, "{label}: no selector");
        let tests: Vec<_> = expected.iter().filter(|(_, _, is_test)| *is_test).cloned().collect();
        let others: Vec<_> = expected.iter().filter(|(_, _, is_test)| !*is_test).cloned().collect();
        assert_eq!(reported(repo, policy, Tests::Only), tests, "{label}: tests only");
        assert_eq!(reported(repo, policy, Tests::Excluded), others, "{label}: tests excluded");
    }
}

/// The base side's captured classification and its records' raw flags, as
/// the comparison hands them over.
fn base_classification(repo: &Repo) -> (bool, Vec<bool>) {
    let report = compare_changes(ChangeRequest {
        start: repo.path(),
        base: ChangedBase::Omitted,
        selection: SourceSelection { root: repo.path().to_path_buf(), ..SourceSelection::default() },
        cache: CachePolicy::Disabled,
        include_formatting: false,
        include_locals: false,
        scope: None,
    })
    .unwrap();
    let base = report.files.iter().find_map(|file| file.base_source.clone()).expect("a base side");
    let flags = base.is_test_file();
    let records = base.query(&SymbolQuery::new().capabilities([Capability::Flags])).unwrap().index.symbols;
    (flags, records.iter().map(|record| record.visibility.is_test).collect())
}

/// A removed integration test is a test by the base tree's `Cargo.toml`,
/// though neither the manifest nor the file exists today.
#[test]
fn a_removed_integration_test_is_classified_by_the_base_tree() {
    let repo = Repo::committed(&[("Cargo.toml", CARGO), ("tests/old.rs", OLD)]);
    repo.remove("tests/old.rs");
    repo.remove("Cargo.toml");
    assert_eq!(base_classification(&repo), (true, vec![true]));
    assert_every_path(&repo, &[(ChangeKind::Removed, "scenario".to_string(), true)]);
}

/// A removed file under a `tests/` the base tree held no package for is
/// ordinary code, though a `Cargo.toml` above it exists today.
#[test]
fn a_manifest_added_since_the_base_does_not_make_a_removal_a_test() {
    let repo = Repo::committed(&[("tests/old.rs", OLD), ("src/keep.rs", "pub fn keep() {}\n")]);
    repo.remove("tests/old.rs");
    repo.write("Cargo.toml", CARGO);
    assert_eq!(base_classification(&repo), (false, vec![false]));
    assert_every_path(&repo, &[(ChangeKind::Removed, "scenario".to_string(), false)]);
}

/// The control: the manifest stays, so both trees agree the removal is a
/// test.
#[test]
fn a_removal_under_a_kept_manifest_is_a_test() {
    let repo = Repo::committed(&[("Cargo.toml", CARGO), ("tests/old.rs", OLD)]);
    repo.remove("tests/old.rs");
    assert_eq!(base_classification(&repo), (true, vec![true]));
    assert_every_path(&repo, &[(ChangeKind::Removed, "scenario".to_string(), true)]);
}

/// Each side of one modified file is classified by its own tree: the base
/// record (no manifest then) is ordinary code while the current record (a
/// manifest now) is a test, so an addition beside it is a test.
#[test]
fn each_side_of_a_modified_file_uses_its_own_layout() {
    let repo = Repo::committed(&[("tests/old.rs", OLD)]);
    repo.write("Cargo.toml", CARGO);
    repo.write("tests/old.rs", "pub fn scenario() {}\n\npub fn added() {}\n");
    assert_eq!(base_classification(&repo), (false, vec![false]));
    assert_every_path(&repo, &[(ChangeKind::Added, "added".to_string(), true)]);
}

/// One cache entry serves the same bytes in two trees: whichever tree warmed
/// it, a hit takes its test classification from the source it was asked
/// for, never from the entry or from the other tree.
#[test]
fn a_shared_cache_entry_never_carries_another_trees_classification() {
    let database = TempDir::new().unwrap();
    let cache = SymbolCache::open(database.path().join("tree-hugger.db"));
    let package = TempDir::new().unwrap();
    std::fs::write(package.path().join("Cargo.toml"), CARGO).unwrap();
    let live = package.path().join("tests").join("old.rs");
    std::fs::create_dir_all(live.parent().unwrap()).unwrap();
    std::fs::write(&live, OLD).unwrap();
    let elsewhere = std::env::temp_dir().join("tree-hugger-historical-never-created");
    let loose = elsewhere.join("tests").join("old.rs");
    let query = SymbolQuery::new().capabilities([Capability::Flags]);
    let flag = |source: SourceFile| {
        let cached = cache.query(source, &query).unwrap();
        (matches!(cached.lookup, CacheLookup::Hit), cached.result.index.symbols[0].visibility.is_test)
    };
    // `holds` says whether that tree had a `Cargo.toml` above `tests/`.
    let historical = |holds: bool| {
        SourceFile::from_historical_bytes(loose.clone(), OLD.as_bytes().to_vec(), None, |dir| holds && dir == elsewhere)
            .unwrap()
    };

    assert_eq!(flag(SourceFile::read(&live).unwrap()), (false, true), "cold, current package");
    assert_eq!(flag(historical(false)), (true, false), "warm, historical tree without a package");
    assert_eq!(flag(historical(true)), (true, true), "warm, historical tree with a package");
    assert_eq!(flag(SourceFile::read(&live).unwrap()), (true, true), "warm, current package again");
    let narrowed = cache.query(historical(false), &query).unwrap().result.narrowed(&query.clone().tests_only(true));
    assert_eq!(narrowed.expect("narrows").index.symbols.len(), 0, "narrowed keeps the captured fact");
}

/// Only the Rust rule depends on a package layout: the name rules of Go,
/// Python, JavaScript and TypeScript never ask the tree, and a Rust file
/// outside any `tests/` directory asks only for its own ancestors.
#[test]
fn only_rust_asks_the_tree_for_a_manifest() {
    let root = std::env::temp_dir().join("tree-hugger-historical-never-created");
    for (name, is_test) in [
        ("point_test.go", true),
        ("point.go", false),
        ("test_point.py", true),
        ("conftest.py", true),
        ("point.spec.ts", true),
        ("point.test.js", true),
        ("point.ts", false),
    ] {
        let source = SourceFile::from_historical_bytes(root.join("tests").join(name), b"x".to_vec(), None, |dir| {
            panic!("{name}: asked for a manifest in {}", dir.display())
        })
        .unwrap();
        assert_eq!(source.is_test_file(), is_test, "{name}");
    }
    let mut asked = Vec::new();
    let rust = SourceFile::from_historical_bytes(root.join("pkg/tests/a.rs"), b"fn a() {}\n".to_vec(), None, |dir| {
        asked.push(dir.to_path_buf());
        dir == root.join("pkg")
    })
    .unwrap();
    assert!(rust.is_test_file());
    assert_eq!(asked, [root.join("pkg/tests"), root.join("pkg")]);
}

/// The base package inventory, which traces removed declarations to their
/// dangling dependents, classifies each base source by the base tree's
/// layout: `tests/old.rs` is a test where only the base held the
/// `Cargo.toml`, and ordinary code where only today's checkout does.
#[test]
fn the_base_inventory_classifies_by_the_base_tree() {
    use tree_hugger::package::capture::BaseTree;
    use tree_hugger::package::checkout::{ChangedCheckout, StatusPolicy};
    use tree_hugger::package::references::inventory::{PackageInventory, PackageScope, ScopeKind};

    let base_test_file = |repo: &Repo| {
        let checkout = ChangedCheckout::preflight(repo.path(), ChangedBase::Omitted, StatusPolicy::Symbols).unwrap();
        let tree = BaseTree::open(&checkout).unwrap().expect("a born base");
        let scope =
            PackageScope { kind: ScopeKind::Directory, root: tree.root().to_path_buf(), name: None, manifest: None };
        let inventory = PackageInventory::capture_base(scope, &tree, std::collections::HashMap::new()).unwrap();
        let old = tree.root().join("tests").join("old.rs");
        inventory.files.iter().find(|file| file.path == old).expect("the base inventory holds tests/old.rs").source.is_test_file()
    };

    let removed_manifest = Repo::committed(&[("Cargo.toml", CARGO), ("tests/old.rs", OLD)]);
    removed_manifest.remove("Cargo.toml");
    assert!(base_test_file(&removed_manifest), "the base held the manifest");

    let added_manifest = Repo::committed(&[("tests/old.rs", OLD)]);
    added_manifest.write("Cargo.toml", CARGO);
    assert!(!base_test_file(&added_manifest), "only today's checkout holds the manifest");
}

/// The base-tree probes read tree entries alone: a manifest whose blob is
/// gone still marks its directory, and a tree that cannot be read is an
/// error, never "no manifest" or "no boundary".
#[test]
fn base_tree_probes_read_entries_and_fail_on_unreadable_trees() {
    use tree_hugger::package::capture::BaseTree;
    use tree_hugger::package::checkout::{ChangeRequestError, ChangedCheckout, StatusPolicy};

    let repo = Repo::committed(&[
        ("Cargo.toml", CARGO),
        ("pkg/Cargo.toml", CARGO),
        ("web/package.json", "{}\n"),
        ("src/lib.rs", OLD),
    ]);
    let git = git2::Repository::open(repo.path()).unwrap();
    #[allow(clippy::permissions_set_readonly_false)]
    let delete = |spec: &str| {
        let hex = git.revparse_single(spec).unwrap().id().to_string();
        let path = git.path().join("objects").join(&hex[..2]).join(&hex[2..]);
        let mut permissions = std::fs::metadata(&path).expect("a loose object").permissions();
        permissions.set_readonly(false);
        std::fs::set_permissions(&path, permissions).unwrap();
        std::fs::remove_file(path).unwrap();
    };
    delete("HEAD:pkg/Cargo.toml");
    delete("HEAD:web/package.json");
    let checkout = ChangedCheckout::preflight(repo.path(), ChangedBase::Omitted, StatusPolicy::Symbols).unwrap();
    let tree = BaseTree::open(&checkout).unwrap().expect("a born base");
    let root = tree.root().to_path_buf();

    assert!(tree.holds_cargo_manifest(&root.join("pkg")).unwrap(), "the entry marks it, not the blob");
    assert!(tree.is_boundary(&root.join("pkg")).unwrap());
    assert!(!tree.holds_cargo_manifest(&root.join("web")).unwrap());
    assert!(tree.is_boundary(&root.join("web")).unwrap(), "a package.json entry is a boundary too");
    assert!(!tree.is_boundary(&root.join("src")).unwrap());
    let outside = root.parent().unwrap().to_path_buf();
    assert!(!tree.holds_cargo_manifest(&outside).unwrap());
    assert!(!tree.is_boundary(&outside).unwrap());

    delete("HEAD:pkg");
    delete("HEAD:web");
    for dir in ["pkg", "web"] {
        let dir = root.join(dir);
        assert!(matches!(tree.holds_cargo_manifest(&dir), Err(ChangeRequestError::BaseRead { .. })), "{}", dir.display());
        assert!(matches!(tree.is_boundary(&dir), Err(ChangeRequestError::BaseRead { .. })), "{}", dir.display());
    }
}
