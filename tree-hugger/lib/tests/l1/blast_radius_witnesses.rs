//! `repository_facts` code evidence: the tests each changed declaration
//! reaches, in and across packages, to the requested depth; the readers of
//! changed paths and their tests; whole-binary leads; export deltas; and
//! workspace-dependency attribution.
//!
//! One Git fixture holds two packages: `kernel` (a library with unit and
//! integration tests) and `app`, which depends on it under the renamed
//! alias `engine`. The worktree edits are applied once per test.

use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use sniff::filesystem::repo::{Package, PackageEcosystem, RepoInfo};
use tempfile::TempDir;
use tree_hugger::blast_radius::{
    AdmitAll, BuildInputKind, Transclusion, LocalProbe, LocalReadObserver, LocalReadOutcome, CoverageReason, CoverageScope, CoverageStage, CoverageStatus, ExportBinding,
    ExportChangeKind, LedgerChangeKind, NextestPlacement, Proof, ReadSide, RepositoryFacts, RepositoryRequest,
    RunnerPlacement, SeedEvidence, TestPlacement, WitnessKind, WitnessedTest, repository_facts,
};
use tree_hugger::change::{CachePolicy, ChangeKind};
use tree_hugger::package::checkout::{ChangedBase, GitPath};
use tree_hugger::package::references::input_reads::ReadRole;

const MAIN: &str = "refs/heads/main";

fn signature() -> git2::Signature<'static> {
    git2::Signature::now("witness fixture", "fixture@example.com").unwrap()
}

fn write(root: &Path, relative: &str, contents: &str) {
    let full = root.join(relative);
    std::fs::create_dir_all(full.parent().unwrap()).unwrap();
    std::fs::write(full, contents).unwrap();
}

/// A repository on `main` with `files` committed.
fn committed(files: &[(&str, &str)]) -> TempDir {
    let dir = TempDir::new().unwrap();
    let mut opts = git2::RepositoryInitOptions::new();
    opts.initial_head(MAIN);
    let repo = git2::Repository::init_opts(dir.path(), &opts).unwrap();
    let mut index = repo.index().unwrap();
    for (path, contents) in files {
        write(dir.path(), path, contents);
        index.add_path(Path::new(path)).unwrap();
    }
    index.write().unwrap();
    let tree = repo.find_tree(index.write_tree().unwrap()).unwrap();
    repo.commit(Some(MAIN), &signature(), &signature(), "fixture", &tree, &[]).unwrap();
    dir
}

fn cargo_package(relative: &str) -> Package {
    Package {
        relative: relative.into(),
        name: relative.into(),
        ecosystem: PackageEcosystem::Cargo,
        version: Some("0.1.0".into()),
        ..Package::default()
    }
}

fn facts(root: &Path, packages: &[&str], depth: usize) -> RepositoryFacts {
    observed_facts(root, packages, depth, &AdmitAll)
}

fn observed_facts(root: &Path, packages: &[&str], depth: usize, observer: &dyn LocalReadObserver) -> RepositoryFacts {
    let catalog = RepoInfo {
        is_monorepo: true,
        root: root.to_path_buf(),
        packages: Some(packages.iter().map(|relative| cargo_package(relative)).collect()),
        ..RepoInfo::default()
    };
    repository_facts(RepositoryRequest {
        root,
        base: ChangedBase::Omitted,
        depth: NonZeroUsize::new(depth).unwrap(),
        catalog: &catalog,
        observer,
        cache: CachePolicy::Disabled,
        transclusions: None,
    })
    .unwrap()
}

const KERNEL_MANIFEST: &str = "[package]\nname = \"kernel\"\nversion = \"0.1.0\"\nedition = \"2021\"\n";

const APP_MANIFEST: &str = "[package]\nname = \"app\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n\
[dependencies]\nengine = { path = \"../kernel\", package = \"kernel\" }\n";

const API: &str = "pub fn parse(input: &str) -> usize {\n    input.len()\n}\n\n\
pub fn other(input: &str) -> usize {\n    input.len() + 1\n}\n";

const KERNEL_LIB: &str = r#"pub mod api;

pub use api::parse as read_input;

pub fn helper() -> usize {
    api::parse("x")
}

pub fn shared_setup() -> usize {
    1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_directly() {
        assert_eq!(api::parse("ab"), 2);
    }

    #[test]
    fn through_helper() {
        assert_eq!(helper(), 1);
    }

    #[test]
    fn first_user() {
        assert_eq!(shared_setup(), 1);
    }

    #[test]
    fn second_user() {
        assert_eq!(shared_setup(), 1);
    }

    #[test]
    fn third_user() {
        assert_eq!(shared_setup(), 1);
    }

    #[test]
    fn edited_test() {
        assert!(true);
    }
}
"#;

const READS: &str = r#"fn load() -> String {
    std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/sample.txt")).unwrap()
}

#[test]
fn reads_sample() {
    assert!(!load().is_empty());
}

#[test]
fn reads_old() {
    let _ = std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/old.txt"));
}
"#;

const LEADS: &str = "const DATA: &str = include_str!(\"data/lead.txt\");\n\n#[test]\nfn unrelated() {}\n";

const APP_LIB: &str = "pub fn run() -> usize {\n    engine::api::parse(\"z\")\n}\n";

const APP_TESTS: &str = r#"use engine::api::parse;

#[test]
fn app_parses() {
    assert_eq!(parse("abc"), 3);
}

#[test]
fn app_runs() {
    assert_eq!(app::run(), 1);
}
"#;

/// The base commit, then the worktree edits every test reads.
fn changed_workspace() -> TempDir {
    let repo = committed(&[
        ("Cargo.toml", "[workspace]\nmembers = [\"kernel\", \"app\"]\nresolver = \"2\"\n"),
        ("kernel/Cargo.toml", KERNEL_MANIFEST),
        ("kernel/src/lib.rs", KERNEL_LIB),
        ("kernel/src/api.rs", API),
        ("kernel/tests/reads.rs", READS),
        ("kernel/tests/fixtures/sample.txt", "sample\n"),
        ("kernel/tests/fixtures/old.txt", "old\n"),
        ("kernel/tests/leads.rs", LEADS),
        ("kernel/tests/data/lead.txt", "lead\n"),
        ("app/Cargo.toml", APP_MANIFEST),
        ("app/src/lib.rs", APP_LIB),
        ("app/tests/it.rs", APP_TESTS),
    ]);
    let root = repo.path();
    write(root, "kernel/src/api.rs", &API.replace("input.len()\n}\n\npub fn other", "input.chars().count()\n}\n\npub fn other"));
    let lib = KERNEL_LIB
        .replace("pub use api::parse as read_input;", "pub use api::other as read_input;\n\npub fn added_fn() {}")
        .replace("pub fn shared_setup() -> usize {\n    1\n}", "pub fn shared_setup() -> usize {\n    2 - 1\n}")
        .replace("assert!(true);", "assert!(!false);");
    write(root, "kernel/src/lib.rs", &lib);
    std::fs::remove_file(root.join("kernel/tests/fixtures/sample.txt")).unwrap();
    std::fs::remove_file(root.join("kernel/tests/fixtures/old.txt")).unwrap();
    write(root, "kernel/tests/reads.rs", &READS.replace("tests/fixtures/old.txt", "tests/fixtures/new.txt"));
    write(root, "kernel/tests/data/lead.txt", "lead, edited\n");
    repo
}

fn seed<'f>(facts: &'f RepositoryFacts, name: &str) -> &'f SeedEvidence {
    facts.seeds.iter().find(|seed| seed.name == name).unwrap_or_else(|| panic!("no seed {name}"))
}

fn nextest(test: &WitnessedTest) -> &NextestPlacement {
    match &test.placement {
        TestPlacement::Placed(RunnerPlacement::Nextest(nextest)) => nextest,
        other => panic!("{} is not placed: {other:?}", test.owner.name),
    }
}

/// `(test name, distance, kind, proof)` in report order.
fn summary(tests: &[WitnessedTest]) -> Vec<(String, usize, WitnessKind, Proof)> {
    tests.iter().map(|test| (test.owner.name.clone(), test.distance, test.kind, test.proof)).collect()
}

fn names(tests: &[WitnessedTest]) -> Vec<&str> {
    tests.iter().map(|test| test.owner.name.as_str()).collect()
}

#[test]
fn reference_tests_reach_depth_one_and_mark_the_truncated_frontier() {
    let repo = changed_workspace();
    let facts = facts(repo.path(), &["kernel", "app"], 1);

    let parse = seed(&facts, "parse");
    assert_eq!(parse.change, ChangeKind::Modified);
    assert_eq!(names(&parse.tests), ["app_parses", "parses_directly"], "depth 1 stops before helpers' callers");
    assert!(parse.gaps.unexpanded_helpers > 0);
    let kernel = CoverageScope::Package { dir: "kernel".to_owned() };
    assert!(facts.coverage.iter().any(|entry| entry.stage == CoverageStage::References
        && entry.scope == kernel
        && entry.status == CoverageStatus::Limited
        && entry.reason == Some(CoverageReason::DepthTruncated)));
}

#[test]
fn reference_tests_reach_depth_two_in_and_across_packages() {
    let repo = changed_workspace();
    let facts = facts(repo.path(), &["kernel", "app"], 2);

    let parse = seed(&facts, "parse");
    assert_eq!(
        summary(&parse.tests),
        [
            ("app_parses".to_owned(), 1, WitnessKind::Reference, Proof::Resolved),
            ("parses_directly".to_owned(), 1, WitnessKind::Reference, Proof::Resolved),
            ("app_runs".to_owned(), 2, WitnessKind::Reference, Proof::Resolved),
            ("through_helper".to_owned(), 2, WitnessKind::Reference, Proof::Resolved),
        ],
        "distance, proof, then package manifest"
    );
    let through = &parse.tests[3];
    let steps: Vec<_> = through.witness.iter().map(|step| step.owner.as_ref().unwrap().name.as_str()).collect();
    assert_eq!(steps, ["helper", "through_helper"]);

    // The consumer test is reached through the renamed dependency and
    // placed in its own package's integration target.
    let app_parses = &parse.tests[0];
    assert_eq!(app_parses.package.as_ref().unwrap().name, "app");
    assert_eq!(app_parses.path.escaped(), "app/tests/it.rs");
    let crossing = &app_parses.witness[0].crossings[0];
    assert_eq!((crossing.alias.as_str(), crossing.consumer.as_str(), crossing.provider.as_str()), (
        "engine",
        "app/Cargo.toml",
        "kernel/Cargo.toml"
    ));
    assert_eq!(nextest(app_parses).filter.as_deref(), Some("package(=app) & kind(test) & binary(=it) & test(=app_parses)"));

    // Re-seeding the consumer finds its own test at the total distance.
    let app_runs = &parse.tests[2];
    let owners: Vec<_> = app_runs.witness.iter().map(|step| step.owner.as_ref().unwrap().name.as_str()).collect();
    assert_eq!(owners, ["run", "app_runs"]);
    assert_eq!(app_runs.witness[0].crossings.len(), 1, "the crossing is on the consumer's step");
    assert!(app_runs.witness[1].crossings.is_empty());

    let dependents: Vec<_> = parse.dependents.iter().map(|dependent| (dependent.owner.as_ref().unwrap().name.as_str(), dependent.distance)).collect();
    assert_eq!(dependents, [("run", 1), ("app_parses", 1)], "by path: src before tests");
    assert_eq!(parse.gaps.unexpanded_helpers, 0);
}

#[test]
fn a_changed_test_is_its_own_test_at_distance_zero() {
    let repo = changed_workspace();
    let facts = facts(repo.path(), &["kernel", "app"], 2);

    let edited = seed(&facts, "edited_test");
    assert_eq!(summary(&edited.tests), [("edited_test".to_owned(), 0, WitnessKind::ChangedTest, Proof::ChangedTest)]);
    assert!(edited.tests[0].witness.is_empty());
    assert_eq!(nextest(&edited.tests[0]).test_name.as_deref(), Some("tests::edited_test"));
}

#[test]
fn a_helper_reached_by_three_tests_keeps_one_witness_each_in_order() {
    let repo = changed_workspace();
    let facts = facts(repo.path(), &["kernel", "app"], 2);

    let shared = seed(&facts, "shared_setup");
    assert_eq!(names(&shared.tests), ["first_user", "second_user", "third_user"]);
    for test in &shared.tests {
        assert_eq!((test.distance, test.kind, test.witness.len()), (1, WitnessKind::Reference, 1), "{}", test.owner.name);
        assert_eq!(test.witness[0].owner.as_ref().unwrap().name, test.owner.name);
    }
}

#[test]
fn a_deleted_input_is_attributed_to_its_readers_and_their_tests() {
    let repo = changed_workspace();
    let facts = facts(repo.path(), &["kernel", "app"], 2);

    let row = facts.changes.iter().find(|row| row.path().escaped() == "kernel/tests/fixtures/sample.txt").unwrap();
    assert_eq!(row.kind, LedgerChangeKind::Deleted);
    assert_eq!(row.base.as_ref().unwrap().owner.as_ref().unwrap().name, "kernel");

    // A surviving reader: the helper is followed to the test that calls it.
    let sample: Vec<_> = facts.reads.iter().filter(|read| read.path.escaped() == "kernel/tests/fixtures/sample.txt").collect();
    assert_eq!(sample.len(), 1);
    let read = sample[0];
    assert_eq!((read.side, read.owner.as_ref().unwrap().qualified_name.as_str()), (ReadSide::Current, "load"));
    assert_eq!(read.role, ReadRole::TestRead);
    assert_eq!(summary(&read.tests), [("reads_sample".to_owned(), 1, WitnessKind::InputRead, Proof::Established)]);
    assert!(read.binary_leads.is_empty(), "a narrowed test needs no binary lead");

    // A reader that stopped reading the deleted path: found in the base,
    // placed through the same test in the working tree.
    let old: Vec<_> = facts.reads.iter().filter(|read| read.path.escaped() == "kernel/tests/fixtures/old.txt").collect();
    assert_eq!(old.len(), 1);
    let read = old[0];
    assert_eq!(read.side, ReadSide::Base);
    assert_eq!(read.package.as_ref().unwrap().name, "kernel");
    assert!(!read.reader_removed);
    assert_eq!(summary(&read.tests), [("reads_old".to_owned(), 0, WitnessKind::InputRead, Proof::Established)]);
    assert_eq!(nextest(&read.tests[0]).filter.as_deref(), Some("package(=kernel) & kind(test) & binary(=reads) & test(=reads_old)"));
}

#[test]
fn an_input_of_a_test_binary_with_no_narrowed_test_is_a_whole_binary_lead() {
    let repo = changed_workspace();
    let facts = facts(repo.path(), &["kernel", "app"], 2);

    let reads: Vec<_> = facts.reads.iter().filter(|read| read.path.escaped() == "kernel/tests/data/lead.txt").collect();
    assert_eq!(reads.len(), 1);
    let read = reads[0];
    assert!(read.tests.is_empty());
    assert_eq!(read.role, ReadRole::TestRead);
    let leads: Vec<_> = read.binary_leads.iter().map(|lead| lead.filter.as_str()).collect();
    assert_eq!(leads, ["package(=kernel) & kind(test) & binary(=leads)"]);
}

#[test]
fn the_export_delta_lists_added_and_redirected_paths_but_not_body_edits() {
    let repo = changed_workspace();
    let facts = facts(repo.path(), &["kernel", "app"], 1);

    let kernel = facts.packages.iter().find(|package| package.owner.name == "kernel").unwrap();
    assert!(kernel.changed);
    let delta: Vec<_> = kernel.exports.iter().map(|change| (change.kind, change.path.as_str())).collect();
    assert_eq!(delta, [(ExportChangeKind::Added, "kernel::added_fn"), (ExportChangeKind::AliasRedirected, "kernel::read_input")]);
    assert!(kernel.export_limits.is_empty(), "{:?}", kernel.export_limits);
    let redirect = &kernel.exports[1];
    let target = |binding: &Option<ExportBinding>| match binding {
        Some(ExportBinding::Declaration { qualified_name, .. }) => qualified_name.clone(),
        other => panic!("{other:?}"),
    };
    assert_eq!((target(&redirect.base), target(&redirect.current)), ("parse".to_owned(), "other".to_owned()));

    let app = facts.packages.iter().find(|package| package.owner.name == "app").unwrap();
    assert!(!app.changed, "a dependent the edge map reached");
    assert_eq!(kernel.dependents.iter().map(|owner| owner.name.as_str()).collect::<Vec<_>>(), ["app"]);
}

#[test]
fn a_changed_workspace_dependency_affects_only_the_members_that_inherit_it() {
    let workspace = "[workspace]\nmembers = [\"a\", \"b\"]\nresolver = \"2\"\n\n[workspace.dependencies]\nserde = \"1\"\nitoa = \"1\"\n";
    let member = |name: &str, key: &str| {
        format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[dependencies]\n{key} = {{ workspace = true }}\n")
    };
    let repo = committed(&[
        ("Cargo.toml", workspace),
        ("a/Cargo.toml", &member("a", "serde")),
        ("a/src/lib.rs", "pub fn a() {}\n"),
        ("b/Cargo.toml", &member("b", "itoa")),
        ("b/src/lib.rs", "pub fn b() {}\n"),
    ]);
    write(repo.path(), "Cargo.toml", &workspace.replace("serde = \"1\"", "serde = \"1.0.200\""));

    let facts = facts(repo.path(), &["a", "b"], 1);

    let input = &facts.build_inputs[0];
    assert_eq!(input.kind, BuildInputKind::WorkspaceManifest);
    assert_eq!(input.affected.iter().map(|owner| owner.name.as_str()).collect::<Vec<_>>(), ["a"]);
    assert!(input.needs_review.is_empty(), "{:?}", input.needs_review);
}

/// Records every file read and refuses paths ending in `refuse`.
struct Reads {
    refuse: &'static str,
    read: Mutex<Vec<PathBuf>>,
}

impl LocalReadObserver for Reads {
    fn admit(&self, path: &Path, _probe: LocalProbe) -> bool {
        !path.ends_with(self.refuse)
    }

    fn observe(&self, path: &Path, outcome: LocalReadOutcome<'_>) {
        if matches!(outcome, LocalReadOutcome::Read { .. }) {
            self.read.lock().unwrap().push(path.to_path_buf());
        }
    }
}

#[test]
fn package_sources_are_read_once_through_the_observer() {
    let repo = changed_workspace();
    let observer = Reads { refuse: "leads.rs", read: Mutex::new(Vec::new()) };

    let facts = observed_facts(repo.path(), &["kernel", "app"], 1, &observer);

    let read = observer.read.lock().unwrap().clone();
    let count = |relative: &str| read.iter().filter(|path| path.ends_with(relative)).count();
    assert_eq!(count("kernel/src/api.rs"), 1, "a changed source is read once, by the ledger");
    assert_eq!(count("app/tests/it.rs"), 1, "an unchanged source is read once, by its inventory");
    assert_eq!(count("app/Cargo.toml"), 1);
    assert_eq!(count("kernel/tests/leads.rs"), 0);
    let mut unique = read.clone();
    unique.sort();
    unique.dedup();
    assert_eq!(unique.len(), read.len(), "no path is read twice");

    // The refused reader's input has no evidence, and the package says why.
    assert!(!facts.reads.iter().any(|read| read.path.escaped() == "kernel/tests/data/lead.txt"));
    let kernel = CoverageScope::Package { dir: "kernel".to_owned() };
    assert!(facts.coverage.iter().any(|entry| entry.stage == CoverageStage::References
        && entry.scope == kernel
        && entry.reason == Some(CoverageReason::ReadDenied)));
}

#[test]
fn a_test_reading_an_unchanged_document_is_reached_through_its_changed_transclusion() {
    let reader = "#[test]\nfn reads_guide() {\n    let guide = std::path::Path::new(env!(\"CARGO_MANIFEST_DIR\")).join(\"tests/fixtures/guide.md\");\n    assert!(guide.exists());\n}\n";
    let repo = committed(&[
        ("kernel/Cargo.toml", KERNEL_MANIFEST),
        ("kernel/src/lib.rs", "pub fn kernel() {}\n"),
        ("kernel/tests/docs.rs", reader),
        ("kernel/tests/fixtures/guide.md", "# Guide\n\n::file ./part.md\n"),
        ("kernel/tests/fixtures/part.md", "part\n"),
    ]);
    write(repo.path(), "kernel/tests/fixtures/part.md", "part, edited\n");
    let catalog = RepoInfo {
        is_monorepo: true,
        root: repo.path().to_path_buf(),
        packages: Some(vec![cargo_package("kernel")]),
        ..RepoInfo::default()
    };
    let git = |text: &str| GitPath::new(text.as_bytes().to_vec()).unwrap();
    let asked = Mutex::new(Vec::new());
    let lookup = |changed: &[GitPath]| {
        asked.lock().unwrap().extend(changed.iter().map(GitPath::escaped));
        vec![Transclusion {
            document: git("kernel/tests/fixtures/guide.md"),
            target: git("kernel/tests/fixtures/part.md"),
            chain: vec![git("kernel/tests/fixtures/guide.md")],
        }]
    };

    let facts = repository_facts(RepositoryRequest {
        root: repo.path(),
        base: ChangedBase::Omitted,
        depth: NonZeroUsize::new(2).unwrap(),
        catalog: &catalog,
        observer: &AdmitAll,
        cache: CachePolicy::Disabled,
        transclusions: Some(&lookup),
    })
    .unwrap();

    assert_eq!(*asked.lock().unwrap(), ["kernel/tests/fixtures/part.md"], "asked once, with the changed paths");
    let reads: Vec<_> = facts.reads.iter().filter(|read| read.path.escaped() == "kernel/tests/fixtures/part.md").collect();
    assert_eq!(reads.len(), 1, "{:?}", facts.reads);
    let read = reads[0];
    assert_eq!(read.reader.escaped(), "kernel/tests/docs.rs");
    assert_eq!(read.through.iter().map(GitPath::escaped).collect::<Vec<_>>(), ["kernel/tests/fixtures/guide.md"]);
    assert_eq!(read.role, ReadRole::TestRead);
    assert_eq!(summary(&read.tests), [("reads_guide".to_owned(), 0, WitnessKind::InputRead, Proof::Established)]);
}
