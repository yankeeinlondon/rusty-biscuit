//! `repository_facts`: the change ledger of a linked worktree before any
//! source filtering, its moves, ownership on each side, lockfile
//! attribution, read admission, and the capture's work.
//!
//! Fixtures are built with `git2` on an explicit `main` branch, opening a
//! fresh handle per index mutation (libgit2 caches one index per handle).

use std::collections::BTreeMap;
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use sniff::filesystem::repo::{Package, PackageEcosystem, RepoInfo};
use tempfile::TempDir;
use tree_hugger::blast_radius::{
    AdmitAll, BuildInputKind, CoverageReason, CoverageScope, CoverageStatus, CurrentRead, FileAnalysisStatus,
    LedgerChangeKind, LedgerRow, LocalProbe, LocalReadObserver, LocalReadOutcome, ReadSide, RepositoryFacts, RepositoryRequest,
    repository_facts,
};
use tree_hugger::change::{CachePolicy, ChangeKind};
use tree_hugger::package::checkout::{ChangedBase, GitPath};
use tree_hugger::{ProgrammingLanguage, work_counters};

const MAIN: &str = "refs/heads/main";

fn signature() -> git2::Signature<'static> {
    git2::Signature::now("repository fixture", "fixture@example.com").unwrap()
}

fn write(root: &Path, relative: &str, contents: &str) {
    let full = root.join(relative);
    std::fs::create_dir_all(full.parent().unwrap()).unwrap();
    std::fs::write(full, contents).unwrap();
}

fn stage(root: &Path, relative: &str) {
    let repo = git2::Repository::open(root).unwrap();
    let mut index = repo.index().unwrap();
    index.add_path(Path::new(relative)).unwrap();
    index.write().unwrap();
}

fn unstage(root: &Path, relative: &str) {
    let repo = git2::Repository::open(root).unwrap();
    let mut index = repo.index().unwrap();
    index.remove_path(Path::new(relative)).unwrap();
    index.write().unwrap();
}

/// `git mv` of a file.
fn staged_move(root: &Path, from: &str, to: &str) {
    std::fs::rename(root.join(from), root.join(to)).unwrap();
    unstage(root, from);
    stage(root, to);
}

/// A repository on `main` with `files` committed.
fn committed(files: &[(&str, &str)]) -> TempDir {
    let dir = TempDir::new().unwrap();
    let mut opts = git2::RepositoryInitOptions::new();
    opts.initial_head(MAIN);
    git2::Repository::init_opts(dir.path(), &opts).unwrap();
    for (path, contents) in files {
        write(dir.path(), path, contents);
        stage(dir.path(), path);
    }
    let repo = git2::Repository::open(dir.path()).unwrap();
    let tree = repo.find_tree(repo.index().unwrap().write_tree().unwrap()).unwrap();
    repo.commit(Some(MAIN), &signature(), &signature(), "fixture", &tree, &[]).unwrap();
    dir
}

fn cargo_package(relative: &str, name: &str, version: Option<&str>) -> Package {
    Package {
        relative: relative.into(),
        name: name.into(),
        ecosystem: PackageEcosystem::Cargo,
        version: version.map(Into::into),
        ..Package::default()
    }
}

fn catalog(root: &Path, packages: Vec<Package>) -> RepoInfo {
    RepoInfo { is_monorepo: true, root: root.to_path_buf(), packages: Some(packages), ..RepoInfo::default() }
}

fn facts(root: &Path, catalog: &RepoInfo, observer: &dyn LocalReadObserver) -> RepositoryFacts {
    repository_facts(RepositoryRequest {
        root,
        base: ChangedBase::Omitted,
        depth: NonZeroUsize::new(2).unwrap(),
        catalog,
        observer,
        cache: CachePolicy::Disabled,
        transclusions: None,
    })
    .unwrap()
}

fn text(path: &GitPath) -> String {
    path.escaped()
}

/// Rows by current path (base path for a deletion).
fn by_path(facts: &RepositoryFacts) -> BTreeMap<String, &LedgerRow> {
    facts.changes.iter().map(|row| (text(row.path()), row)).collect()
}

fn base_path(row: &LedgerRow) -> Option<String> {
    row.base.as_ref().map(|side| text(&side.path))
}

fn current_owner(row: &LedgerRow) -> Option<&str> {
    row.current.as_ref()?.owner.as_ref().map(|owner| owner.name.as_str())
}

fn base_owner(row: &LedgerRow) -> Option<&str> {
    row.base.as_ref()?.owner.as_ref().map(|owner| owner.name.as_str())
}

fn declarations(row: &LedgerRow) -> Vec<(ChangeKind, String)> {
    let mut changes: Vec<_> = row.declarations.iter().map(|change| (change.kind, change.name.clone())).collect();
    changes.sort();
    changes
}

const FOUR_FUNCTIONS: &str = "pub fn first() -> u32 {\n    1\n}\n\npub fn second() -> u32 {\n    2\n}\n\n\
pub fn third() -> u32 {\n    3\n}\n\npub fn fourth() -> u32 {\n    4\n}\n";

const BASE_LOCK: &str = r#"version = 4

[[package]]
name = "alpha"
version = "0.1.0"
dependencies = [
 "beta",
 "itoa",
]

[[package]]
name = "beta"
version = "0.1.0"

[[package]]
name = "dup"
version = "0.1.0"

[[package]]
name = "dup"
version = "0.2.0"

[[package]]
name = "gone"
version = "0.1.0"

[[package]]
name = "itoa"
version = "1.0.0"
source = "registry+https://github.com/rust-lang/crates.io-index"
"#;

/// The base commit every ledger case changes, checked out in a linked
/// worktree. Returns `(main checkout, worktree parent, worktree root)`.
fn linked_worktree() -> (TempDir, TempDir, PathBuf) {
    let repo = committed(&[
        (".gitignore", "*.log\n"),
        ("Cargo.toml", "[workspace]\nmembers = [\"alpha\", \"beta\", \"gone\"]\nresolver = \"2\"\n"),
        ("Cargo.lock", BASE_LOCK),
        ("alpha/Cargo.toml", "[package]\nname = \"alpha\"\nversion = \"0.1.0\"\nedition = \"2021\"\n"),
        ("alpha/src/lib.rs", "pub fn keep() {}\n\npub fn edit() -> u8 {\n    1\n}\n"),
        ("alpha/src/moved_exact.rs", "pub fn relocated() -> &'static str {\n    \"same bytes\"\n}\n"),
        ("alpha/src/moved_edited.rs", FOUR_FUNCTIONS),
        ("alpha/src/empty_old.rs", ""),
        ("alpha/src/Legacy.java", "class Legacy {\n    int value() { return 1; }\n}\n"),
        ("alpha/docs/notes.md", "# Notes\n\nA document that only moves.\n"),
        ("alpha/data.txt", "plain data\n"),
        ("beta/Cargo.toml", "[package]\nname = \"beta\"\nversion = \"0.1.0\"\nedition = \"2021\"\n"),
        ("beta/src/lib.rs", "pub fn beta() {}\n"),
        ("gone/Cargo.toml", "[package]\nname = \"gone\"\nversion = \"0.1.0\"\nedition = \"2021\"\n"),
        ("gone/src/lib.rs", "pub fn only_in_the_deleted_package() {}\n"),
    ]);
    let parent = TempDir::new().unwrap();
    let worktree = parent.path().join("feature");
    git2::Repository::open(repo.path()).unwrap().worktree("feature", &worktree, None).unwrap();
    (repo, parent, worktree)
}

/// Applies every ledger case to the worktree at `root`.
fn change_everything(root: &Path) {
    // Staged and unstaged edits.
    write(root, "alpha/src/lib.rs", "pub fn keep() {}\n\npub fn edit() -> u8 {\n    2\n}\n");
    stage(root, "alpha/src/lib.rs");
    write(root, "beta/src/lib.rs", "pub fn beta() {}\n\npub fn beta_two() {}\n");
    // A nonignored untracked file, and an ignored one.
    write(root, "alpha/src/new_file.rs", "pub fn brand_new() {}\n");
    write(root, "alpha/ignored.log", "never reported\n");
    // An exact staged move, an edited unstaged move, a non-code move, and
    // an empty file Git's similarity never pairs.
    staged_move(root, "alpha/src/moved_exact.rs", "alpha/src/relocated.rs");
    std::fs::remove_file(root.join("alpha/src/moved_edited.rs")).unwrap();
    let edited = FOUR_FUNCTIONS.replace("    2\n", "    20\n") + "\npub fn fifth() -> u32 {\n    5\n}\n";
    write(root, "alpha/src/renamed_edited.rs", &edited);
    std::fs::rename(root.join("alpha/docs/notes.md"), root.join("alpha/docs/guide.md")).unwrap();
    std::fs::rename(root.join("alpha/src/empty_old.rs"), root.join("alpha/src/empty_new.rs")).unwrap();
    // A grammar this build may omit, and a file no language claims.
    write(root, "alpha/src/Legacy.java", "class Legacy {\n    int value() { return 2; }\n}\n");
    write(root, "alpha/data.txt", "plain data, edited\n");
    // A package deleted with its manifest, and the workspace and lockfile
    // that named it.
    std::fs::remove_dir_all(root.join("gone")).unwrap();
    write(root, "Cargo.toml", "[workspace]\nmembers = [\"alpha\", \"beta\"]\nresolver = \"2\"\n");
    write(root, "Cargo.lock", &BASE_LOCK.replace("version = \"1.0.0\"", "version = \"1.0.1\""));
}

fn ledger_catalog(root: &Path) -> RepoInfo {
    catalog(
        root,
        vec![
            cargo_package("alpha", "alpha", Some("0.1.0")),
            cargo_package("beta", "beta", Some("0.1.0")),
            cargo_package("dup/a", "dup", Some("0.1.0")),
            cargo_package("dup/b", "dup", Some("0.2.0")),
        ],
    )
}

#[test]
fn every_changed_path_of_a_linked_worktree_keeps_a_ledger_row() {
    let (_repo, _parent, worktree) = linked_worktree();
    change_everything(&worktree);
    let catalog = ledger_catalog(&worktree);

    let facts = facts(&worktree, &catalog, &AdmitAll);
    let rows = by_path(&facts);

    let summary: Vec<(&str, LedgerChangeKind, Option<String>)> =
        rows.iter().map(|(path, row)| (path.as_str(), row.kind, base_path(row))).collect();
    let moved = |base: &str| Some(base.to_owned());
    assert_eq!(
        summary,
        [
            ("Cargo.lock", LedgerChangeKind::Modified, moved("Cargo.lock")),
            ("Cargo.toml", LedgerChangeKind::Modified, moved("Cargo.toml")),
            ("alpha/data.txt", LedgerChangeKind::Modified, moved("alpha/data.txt")),
            ("alpha/docs/guide.md", LedgerChangeKind::MovedExact, moved("alpha/docs/notes.md")),
            ("alpha/src/Legacy.java", LedgerChangeKind::Modified, moved("alpha/src/Legacy.java")),
            ("alpha/src/empty_new.rs", LedgerChangeKind::MovedExact, moved("alpha/src/empty_old.rs")),
            ("alpha/src/lib.rs", LedgerChangeKind::Modified, moved("alpha/src/lib.rs")),
            ("alpha/src/new_file.rs", LedgerChangeKind::Added, None),
            ("alpha/src/relocated.rs", LedgerChangeKind::MovedExact, moved("alpha/src/moved_exact.rs")),
            ("alpha/src/renamed_edited.rs", LedgerChangeKind::MovedEdited, moved("alpha/src/moved_edited.rs")),
            ("beta/src/lib.rs", LedgerChangeKind::Modified, moved("beta/src/lib.rs")),
            ("gone/Cargo.toml", LedgerChangeKind::Deleted, moved("gone/Cargo.toml")),
            ("gone/src/lib.rs", LedgerChangeKind::Deleted, moved("gone/src/lib.rs")),
        ],
        "the ignored untracked file never enters"
    );

    let java = if ProgrammingLanguage::Java.grammar_available() {
        FileAnalysisStatus::Compared
    } else {
        FileAnalysisStatus::GrammarUnavailable
    };
    for (path, analysis) in [
        ("Cargo.lock", FileAnalysisStatus::NotSource),
        ("alpha/data.txt", FileAnalysisStatus::NotSource),
        ("alpha/docs/guide.md", FileAnalysisStatus::NotSource),
        ("alpha/src/Legacy.java", java),
        ("alpha/src/empty_new.rs", FileAnalysisStatus::Compared),
        ("alpha/src/relocated.rs", FileAnalysisStatus::Compared),
        ("alpha/src/renamed_edited.rs", FileAnalysisStatus::Compared),
        ("gone/src/lib.rs", FileAnalysisStatus::Compared),
    ] {
        assert_eq!(rows[path].analysis, analysis, "{path}");
    }
    assert_eq!(rows["alpha/data.txt"].language, None);
    assert_eq!(rows["alpha/src/Legacy.java"].language, Some(ProgrammingLanguage::Java));

    assert_eq!(declarations(rows["alpha/src/lib.rs"]), [(ChangeKind::Modified, "edit".to_owned())]);
    assert_eq!(declarations(rows["beta/src/lib.rs"]), [(ChangeKind::Added, "beta_two".to_owned())]);
    assert_eq!(declarations(rows["alpha/src/new_file.rs"]), [(ChangeKind::Added, "brand_new".to_owned())]);
    assert!(declarations(rows["alpha/src/relocated.rs"]).is_empty());
    assert_eq!(
        declarations(rows["alpha/src/renamed_edited.rs"]),
        [(ChangeKind::Added, "fifth".to_owned()), (ChangeKind::Modified, "second".to_owned())],
        "an edited move is compared as one file"
    );

    // Ownership: today's catalog for the current side, the base tree's
    // manifests for the base side, including a package deleted whole.
    assert_eq!(current_owner(rows["alpha/src/lib.rs"]), Some("alpha"));
    assert_eq!(base_owner(rows["alpha/src/renamed_edited.rs"]), Some("alpha"));
    assert_eq!(base_owner(rows["gone/src/lib.rs"]), Some("gone"));
    assert_eq!(base_owner(rows["gone/Cargo.toml"]), Some("gone"));
    let gone = rows["gone/src/lib.rs"].base.as_ref().unwrap().owner.as_ref().unwrap();
    assert_eq!((gone.dir.as_str(), gone.manifest.as_deref(), gone.area.as_deref()), ("gone", Some("gone/Cargo.toml"), None));
    assert!(rows["gone/src/lib.rs"].current.is_none());
    assert_eq!(current_owner(rows["Cargo.lock"]), None, "the workspace root owns nothing");
    assert_eq!(base_owner(rows["Cargo.toml"]), None);

    // Every captured byte is kept for later stages.
    assert_eq!(facts.current_bytes(&GitPath::new(b"alpha/data.txt".to_vec()).unwrap()), Some(&b"plain data, edited\n"[..]));
    assert_eq!(facts.current_reads.get(&GitPath::new(b"gone/src/lib.rs".to_vec()).unwrap()), Some(&CurrentRead::Missing));
    assert!(facts.base_blobs.contains_key(&GitPath::new(b"gone/src/lib.rs".to_vec()).unwrap()));
    assert!(facts.base.commit_id.is_some());
}

#[test]
fn a_changed_lockfile_attributes_one_member_and_leaves_an_ambiguous_one_for_review() {
    let (_repo, _parent, worktree) = linked_worktree();
    change_everything(&worktree);
    let catalog = ledger_catalog(&worktree);

    let facts = facts(&worktree, &catalog, &AdmitAll);

    let summary: Vec<_> = facts
        .build_inputs
        .iter()
        .map(|input| {
            let names = |owners: &[tree_hugger::blast_radius::PackageOwner]| {
                owners.iter().map(|owner| owner.dir.clone()).collect::<Vec<_>>()
            };
            (text(&input.path), input.kind, names(&input.affected), names(&input.needs_review))
        })
        .collect();
    assert_eq!(
        summary,
        [
            (
                "Cargo.lock".to_owned(),
                BuildInputKind::CargoLock,
                vec!["alpha".to_owned()],
                vec!["dup/a".to_owned(), "dup/b".to_owned()],
            ),
            (
                "Cargo.toml".to_owned(),
                BuildInputKind::WorkspaceManifest,
                vec![],
                vec!["alpha".to_owned(), "beta".to_owned(), "dup/a".to_owned(), "dup/b".to_owned()],
            ),
        ]
    );
}

#[test]
fn a_lockfile_with_no_attributable_delta_leaves_every_member_in_review() {
    let repo = committed(&[("Cargo.lock", BASE_LOCK), ("alpha/src/lib.rs", "pub fn alpha() {}\n")]);
    write(repo.path(), "Cargo.lock", &format!("# a comment only\n{BASE_LOCK}"));
    let catalog = catalog(repo.path(), vec![cargo_package("alpha", "alpha", None), cargo_package("beta", "beta", None)]);

    let facts = facts(repo.path(), &catalog, &AdmitAll);

    let input = &facts.build_inputs[0];
    assert!(input.affected.is_empty());
    let review: Vec<_> = input.needs_review.iter().map(|owner| owner.name.as_str()).collect();
    assert_eq!(review, ["alpha", "beta"]);
}

/// Records every admission question and observed outcome, and refuses the
/// path with one file name.
#[derive(Default)]
struct CountingObserver {
    refuse: Option<&'static str>,
    asked: Mutex<Vec<PathBuf>>,
    reads: Mutex<Vec<PathBuf>>,
    observed: Mutex<Vec<PathBuf>>,
}

impl LocalReadObserver for CountingObserver {
    fn admit(&self, path: &Path, _probe: LocalProbe) -> bool {
        self.asked.lock().unwrap().push(path.to_path_buf());
        self.refuse.is_none_or(|name| path.file_name().and_then(|file| file.to_str()) != Some(name))
    }

    fn observe(&self, path: &Path, outcome: LocalReadOutcome<'_>) {
        self.observed.lock().unwrap().push(path.to_path_buf());
        if matches!(outcome, LocalReadOutcome::Read { .. }) {
            self.reads.lock().unwrap().push(path.to_path_buf());
        }
    }
}

#[test]
fn one_report_pins_once_and_reads_each_current_file_once() {
    let repo = committed(&[("a.rs", "pub fn a() {}\n"), ("b.rs", "pub fn b() {}\n"), ("c.md", "# c\n")]);
    write(repo.path(), "a.rs", "pub fn a() -> u8 { 1 }\n");
    write(repo.path(), "c.md", "# c, edited\n");
    write(repo.path(), "d.rs", "pub fn d() {}\n");
    std::fs::remove_file(repo.path().join("b.rs")).unwrap();
    let catalog = catalog(repo.path(), Vec::new());
    let observer = CountingObserver::default();

    let before = work_counters();
    let facts = facts(repo.path(), &catalog, &observer);
    let work = work_counters().since(before);

    assert_eq!(work.changed_base_pins, 1);
    let present = facts.current_reads.values().filter(|read| matches!(read, CurrentRead::Bytes(_))).count();
    assert_eq!(present, 3);
    assert_eq!(work.current_comparison_captures, 3, "one disk read per identity, none by the comparison");
    let mut reads = observer.reads.lock().unwrap().clone();
    reads.sort();
    reads.dedup();
    assert_eq!(reads.len(), 3);
    assert_eq!(observer.reads.lock().unwrap().len(), 3);
    assert_eq!(observer.asked.lock().unwrap().len(), 4, "each changed path is asked about once");
}

#[test]
fn a_refused_path_is_never_probed_and_keeps_its_row() {
    let repo = committed(&[("a.rs", "pub fn a() {}\n"), ("secret.rs", "pub fn hidden() {}\n")]);
    write(repo.path(), "a.rs", "pub fn a() -> u8 { 1 }\n");
    write(repo.path(), "secret.rs", "pub fn hidden() -> u8 { 1 }\n");
    let catalog = catalog(repo.path(), Vec::new());
    let observer = CountingObserver { refuse: Some("secret.rs"), ..CountingObserver::default() };

    let facts = facts(repo.path(), &catalog, &observer);

    let is_secret = |path: &PathBuf| path.ends_with("secret.rs");
    assert_eq!(observer.asked.lock().unwrap().iter().filter(|path| is_secret(path)).count(), 1);
    assert!(!observer.observed.lock().unwrap().iter().any(is_secret), "a refused path is never probed");
    let rows = by_path(&facts);
    assert_eq!(rows["secret.rs"].kind, LedgerChangeKind::Modified);
    assert_eq!(rows["secret.rs"].analysis, FileAnalysisStatus::Unreadable);
    assert_eq!(rows["a.rs"].analysis, FileAnalysisStatus::Compared);
    let secret = GitPath::new(b"secret.rs".to_vec()).unwrap();
    assert_eq!(facts.current_reads.get(&secret), Some(&CurrentRead::Denied));
    assert!(facts.coverage.iter().any(|entry| entry.scope == CoverageScope::Path { path: secret.clone() }
        && entry.status == CoverageStatus::Limited
        && entry.reason == Some(CoverageReason::ReadDenied)));
}

/// `path`'s routes on `side`, each as its steps' `file#name`.
fn module_routes(facts: &RepositoryFacts, side: ReadSide, path: &str) -> Vec<Vec<String>> {
    facts
        .rust_module_routes(side, path)
        .iter()
        .map(|route| route.iter().map(|step| format!("{}#{}", step.path, step.qualified_name)).collect())
        .collect()
}

#[test]
fn module_routes_follow_each_side_of_the_change() {
    let manifest = |name: &str| format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2021\"\n");
    let (edited, same, added) = (manifest("edited"), manifest("same"), manifest("added"));
    let repo = committed(&[
        ("edited/Cargo.toml", &edited),
        ("edited/src/lib.rs", "pub mod old;\npub mod outer {\n    pub mod api;\n}\n"),
        ("edited/src/old.rs", "pub fn run() {}\n"),
        ("edited/src/outer/api.rs", "pub fn run() {}\n"),
        ("same/Cargo.toml", &same),
        ("same/src/lib.rs", "pub mod api;\n"),
        ("same/src/api.rs", "pub fn run() {}\n"),
    ]);
    let root = repo.path();
    std::fs::remove_file(root.join("edited/src/old.rs")).unwrap();
    write(root, "edited/src/lib.rs", "pub mod new;\npub mod outer {\n    pub mod api;\n}\n");
    write(root, "edited/src/new.rs", "pub fn run() {}\n");
    write(root, "added/Cargo.toml", &added);
    write(root, "added/src/lib.rs", "pub mod api;\n");
    write(root, "added/src/api.rs", "pub fn run() {}\n");
    let packages = ["edited", "same", "added"].map(|name| cargo_package(name, name, Some("0.1.0")));
    let facts = facts(root, &catalog(root, packages.to_vec()), &AdmitAll);
    let none: [[&str; 0]; 0] = [];

    let outer = [["edited/src/lib.rs#outer", "edited/src/lib.rs#outer::api"]];
    for side in [ReadSide::Current, ReadSide::Base] {
        assert_eq!(module_routes(&facts, side, "edited/src/outer/api.rs"), outer);
        assert_eq!(module_routes(&facts, side, "same/src/api.rs"), [["same/src/lib.rs#api"]]);
        assert_eq!(module_routes(&facts, side, "edited/src/lib.rs"), none, "a crate root has no route");
        assert_eq!(module_routes(&facts, side, "elsewhere/src/api.rs"), none);
    }
    assert_eq!(module_routes(&facts, ReadSide::Base, "edited/src/old.rs"), [["edited/src/lib.rs#old"]]);
    assert_eq!(module_routes(&facts, ReadSide::Current, "edited/src/old.rs"), none);
    assert_eq!(module_routes(&facts, ReadSide::Current, "edited/src/new.rs"), [["edited/src/lib.rs#new"]]);
    assert_eq!(module_routes(&facts, ReadSide::Base, "edited/src/new.rs"), none);
    assert_eq!(module_routes(&facts, ReadSide::Current, "added/src/api.rs"), [["added/src/lib.rs#api"]]);
    assert_eq!(module_routes(&facts, ReadSide::Base, "added/src/api.rs"), none, "the base has no such package");
}
