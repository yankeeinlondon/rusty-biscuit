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
    AdmitAll, BuildInputKind, Transclusion, LocalProbe, LocalReadObserver, LocalReadOutcome, CoverageReason, CoverageScope, CoverageStage, CoverageStatus, ExportBinding, ExportChange,
    ExportChangeKind, LedgerChangeKind, NextestPlacement, Proof, ReadSide, RepositoryFacts, PackageDependent, RepositoryRequest,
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

const PROVIDER_MANIFEST: &str = "[package]\nname = \"kit\"\nversion = \"0.1.0\"\nedition = \"2021\"\n";
const CONSUMER_MANIFEST: &str = "[package]\nname = \"app\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[dependencies]\nkit = { path = \"../kit\" }\n";

/// `kit` and its consumer `app`, committed, then `edits` written.
fn provider_and_consumer(kit: &[(&str, &str)], app: &[(&str, &str)], edits: &[(&str, &str)]) -> TempDir {
    let mut files = vec![
        ("Cargo.toml".to_owned(), "[workspace]\nmembers = [\"kit\", \"app\"]\nresolver = \"2\"\n"),
        ("kit/Cargo.toml".to_owned(), PROVIDER_MANIFEST),
        ("app/Cargo.toml".to_owned(), CONSUMER_MANIFEST),
    ];
    files.extend(kit.iter().map(|(path, text)| (format!("kit/{path}"), *text)));
    files.extend(app.iter().map(|(path, text)| (format!("app/{path}"), *text)));
    let files: Vec<(&str, &str)> = files.iter().map(|(path, text)| (path.as_str(), *text)).collect();
    let repo = committed(&files);
    for (path, text) in edits {
        write(repo.path(), path, text);
    }
    repo
}

/// `package owner`, then ` dangling`, per dependent.
fn users(dependents: &[PackageDependent]) -> Vec<String> {
    dependents
        .iter()
        .map(|dependent| {
            let owner = dependent.owner.as_ref().map_or("-", |owner| owner.qualified_name.as_str());
            format!("{} {owner}{}", dependent.package.as_ref().unwrap().name, if dependent.dangling { " dangling" } else { "" })
        })
        .collect()
}

fn export<'f>(facts: &'f RepositoryFacts, path: &str) -> &'f ExportChange {
    let kit = facts.packages.iter().find(|package| package.owner.name == "kit").expect("kit is listed");
    kit.exports.iter().find(|change| change.path == path).unwrap_or_else(|| panic!("no {path} in {:?}", kit.exports))
}

const ALIASED: &str = "pub mod imp {\n    pub fn first() -> u8 {\n        1\n    }\n\n    pub fn second() -> u8 {\n        2\n    }\n}\n\npub use imp::first as exposed;\n";
const ALIAS_USER: &str = "pub fn used() -> u8 {\n    kit::exposed()\n}\n\npub fn direct() -> u8 {\n    kit::imp::first()\n}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn uses() {\n        assert_eq!(super::used(), 1);\n    }\n}\n";

#[test]
fn a_redirected_alias_reports_the_uses_and_tests_of_its_path() {
    let redirected = ALIASED.replace("imp::first as", "imp::second as");
    let repo = provider_and_consumer(&[("src/lib.rs", ALIASED)], &[("src/lib.rs", ALIAS_USER)], &[("kit/src/lib.rs", &redirected)]);
    let facts = facts(repo.path(), &["kit", "app"], 2);

    let change = export(&facts, "kit::exposed");
    assert_eq!(change.kind, ExportChangeKind::AliasRedirected);
    assert_eq!(users(&change.dependents), ["app used"], "`direct` writes another path to the old declaration");
    assert_eq!(summary(&change.tests), [("uses".to_owned(), 2, WitnessKind::Reference, Proof::Resolved)]);
}

#[test]
fn a_removed_alias_and_a_narrowed_export_leave_dangling_uses() {
    let removed = ALIASED.replace("pub use imp::first as exposed;\n", "");
    let repo = provider_and_consumer(&[("src/lib.rs", ALIASED)], &[("src/lib.rs", ALIAS_USER)], &[("kit/src/lib.rs", &removed)]);
    let alias = facts(repo.path(), &["kit", "app"], 1);
    let change = export(&alias, "kit::exposed");
    assert_eq!((change.kind, users(&change.dependents)), (ExportChangeKind::AliasRemoved, vec!["app used dangling".to_owned()]));

    let narrowed = ALIASED.replace("pub fn first", "pub(crate) fn first").replace("pub use imp::first as exposed;\n", "");
    write(repo.path(), "kit/src/lib.rs", &narrowed);
    let narrow = facts(repo.path(), &["kit", "app"], 1);
    let change = export(&narrow, "kit::imp::first");
    assert!(change.current.is_none());
    assert_eq!(users(&change.dependents), ["app direct dangling"]);
}

/// Each marked line is a member another crate can use.
const MEMBERS: &str = "\
pub struct Gauge {
    pub level: u8, // used
    secret: u8,
}

impl Gauge {
    pub fn read(&self, by: u8) {} // used
    fn raw(&self, by: u8) {}
}

pub enum Mode {
    On(u8), // used
}

impl Mode {
    fn inner(&self, by: u8) {}
}

pub trait Show {
    const SIZE: u8; // used
    fn show(&self, by: u8); // used
}

struct Hidden;

impl Hidden {
    pub fn peek(&self, by: u8) {}
}
";

#[test]
fn the_export_delta_names_the_public_members_of_exported_types() {
    let edited = MEMBERS.replace("u8", "u16");
    let repo = provider_and_consumer(&[("src/lib.rs", MEMBERS)], &[("src/lib.rs", "pub fn app() {}\n")], &[("kit/src/lib.rs", &edited)]);
    let facts = facts(repo.path(), &["kit", "app"], 1);

    let kit = facts.packages.iter().find(|package| package.owner.name == "kit").unwrap();
    assert!(kit.exports.iter().all(|change| change.kind == ExportChangeKind::SignatureChanged), "{:?}", kit.exports);
    let delta: Vec<_> = kit.exports.iter().map(|change| change.path.as_str()).collect();
    assert_eq!(delta, ["kit::Gauge::level", "kit::Gauge::read", "kit::Mode::On", "kit::Show::SIZE", "kit::Show::show"]);
}

/// An `impl` may be in another file than its type, but a type declared beside
/// the member is its type, whatever another file exports under that name.
#[test]
fn a_private_types_members_are_not_those_of_an_exported_type_of_the_same_name() {
    let library = "pub mod shape;\nmod scale;\nmod work;\n";
    let scale = "impl crate::shape::Gauge {\n    pub fn scale(&self, by: u8) {}\n}\n";
    let work = "enum Gauge {\n    Low(u8),\n}\n";
    let repo = provider_and_consumer(
        &[("src/lib.rs", library), ("src/shape.rs", "pub struct Gauge;\n"), ("src/scale.rs", scale), ("src/work.rs", work)],
        &[("src/lib.rs", "pub fn app() {}\n")],
        &[("kit/src/scale.rs", &scale.replace("u8", "u16")), ("kit/src/work.rs", &work.replace("u8", "u16"))],
    );
    let facts = facts(repo.path(), &["kit", "app"], 1);

    let kit = facts.packages.iter().find(|package| package.owner.name == "kit").unwrap();
    assert_eq!(kit.exports.iter().map(|change| change.path.as_str()).collect::<Vec<_>>(), ["kit::shape::Gauge::scale"]);
}

#[test]
fn a_removed_enum_variant_is_a_removed_export_with_dangling_uses() {
    let repo = provider_and_consumer(
        &[("src/lib.rs", "pub enum Mode {\n    On,\n    Off,\n}\n")],
        &[("src/lib.rs", "pub fn mode() -> kit::Mode {\n    kit::Mode::Off\n}\n")],
        &[("kit/src/lib.rs", "pub enum Mode {\n    On,\n}\n")],
    );
    let facts = facts(repo.path(), &["kit", "app"], 1);

    assert_eq!(export(&facts, "kit::Mode::Off").kind, ExportChangeKind::Removed);
    assert_eq!(users(&seed(&facts, "Off").dependents), ["app mode dangling"]);
}

#[test]
fn a_reader_reports_its_uses_in_other_packages_and_whether_they_were_searched() {
    let kit = "pub fn render() -> &'static str {\n    include_str!(\"page.txt\")\n}\n\nmacro_rules! page {\n    ($text:expr) => {};\n}\n\npage!(include_str!(\"loose.txt\"));\n";
    let app = "pub fn page() -> &'static str {\n    kit::render()\n}\n";
    let repo = provider_and_consumer(
        &[("src/lib.rs", kit), ("src/page.txt", "one\n"), ("src/loose.txt", "one\n")],
        &[("src/lib.rs", app)],
        &[("kit/src/page.txt", "two\n"), ("kit/src/loose.txt", "two\n")],
    );
    let facts = facts(repo.path(), &["kit", "app"], 1);

    let of = |path: &str| {
        let reads: Vec<_> = facts.reads.iter().filter(|read| read.path.escaped() == path).collect();
        assert_eq!(reads.len(), 1, "{path}: {reads:?}");
        (reads[0].role, reads[0].followed, users(&reads[0].dependents))
    };
    assert_eq!(of("kit/src/page.txt"), (ReadRole::ShippedEmbed, true, vec!["app page".to_owned()]));
    assert_eq!(of("kit/src/loose.txt"), (ReadRole::ShippedEmbed, false, Vec::new()), "no declaration holds it");
}

/// `app` owns the only changed file; `kit` just compiles it in.
#[test]
fn a_package_that_ships_another_owners_file_is_listed_with_its_dependents() {
    let kit = "pub const PAGE: &str = include_str!(\"../../app/page.txt\");\n";
    let repo = provider_and_consumer(&[("src/lib.rs", kit)], &[("src/lib.rs", "pub fn app() {}\n"), ("page.txt", "one\n")], &[("app/page.txt", "two\n")]);
    let facts = facts(repo.path(), &["kit", "app"], 1);

    let listed: Vec<_> = facts.packages.iter().map(|package| (package.owner.name.as_str(), package.changed, package.dependents.len())).collect();
    assert_eq!(listed, [("app", true, 0), ("kit", false, 1)]);
}

/// Both packages have a test target `l1`. Only `app`'s reads the constant;
/// `kit`'s compiles the file that embeds the text but no test there uses it.
#[test]
fn another_packages_target_of_the_same_name_keeps_the_readers_whole_binary_lead() {
    let data = "pub const DATA: &str = include_str!(\"data.txt\");\n";
    let repo = provider_and_consumer(
        &[
            ("src/lib.rs", "pub mod data;\n"),
            ("src/data.rs", data),
            ("src/data.txt", "one\n"),
            ("tests/l1.rs", "#[path = \"../src/data.rs\"]\nmod data;\n\n#[test]\nfn unrelated() {}\n"),
        ],
        &[("src/lib.rs", "pub fn app() {}\n"), ("tests/l1.rs", "#[test]\nfn reads_data() {\n    assert!(!kit::data::DATA.is_empty());\n}\n")],
        &[("kit/src/data.txt", "two\n")],
    );
    let facts = facts(repo.path(), &["kit", "app"], 2);

    assert_eq!(facts.reads.len(), 1, "{:?}", facts.reads);
    let read = &facts.reads[0];
    let tests: Vec<_> = read.tests.iter().map(|test| (test.package.as_ref().unwrap().name.as_str(), test.owner.name.as_str())).collect();
    assert_eq!(tests, [("app", "reads_data")]);
    let leads: Vec<_> = read.binary_leads.iter().map(|lead| lead.filter.as_str()).collect();
    assert_eq!(leads, ["package(=kit) & kind(test) & binary(=l1)"]);
}

/// The `impl` header is in no declaration of the consumer, so it cannot be
/// searched again for the tests that reach it, and the seed says so.
#[test]
fn an_ownerless_use_in_another_package_is_a_counted_gap() {
    let kit = "pub struct Gauge(pub u8);\n";
    let app = "pub struct Page;\n\nimpl AsRef<kit::Gauge> for Page {\n    fn as_ref(&self) -> &Self {\n        self\n    }\n}\n";
    let repo = provider_and_consumer(&[("src/lib.rs", kit)], &[("src/lib.rs", app)], &[("kit/src/lib.rs", "pub struct Gauge<T>(pub T);\n")]);
    let facts = facts(repo.path(), &["kit", "app"], 2);

    let gauge = seed(&facts, "Gauge");
    assert_eq!((users(&gauge.dependents), gauge.gaps.ownerless_sites_without_tests), (vec!["app -".to_owned()], 1));
}

const PAGE_FN: &str = "fn text() -> &'static str {\n    include_str!(\"page.txt\")\n}\n";
const PAGE_METHOD: &str = "struct Page;\n\nimpl Page {\n    fn text(&self) -> &'static str {\n        include_str!(\"page.txt\")\n    }\n}\n\nmacro_rules! page {\n    () => {\n        Page\n    };\n}\n";

const EMBEDDED_DISPLAY: &str = "struct Page;\n\nimpl std::fmt::Display for Page {\n    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {\n        f.write_str(include_str!(\"page.txt\"))\n    }\n}\n";
const PAGE_MACRO: &str = "macro_rules! text {\n    () => {\n        include_str!(\"page.txt\")\n    };\n}\n";

/// Runs `check` on every case at once: each builds a repository of its own,
/// which takes about a second on a busy Windows host.
fn each_case<C: Sync>(cases: &[C], check: impl Fn(&C) + Sync) {
    std::thread::scope(|scope| {
        for case in cases {
            scope.spawn(|| check(case));
        }
    });
}

/// The reads of `kit/src/page.txt` after it changed, with `sources` in `kit`.
fn page_reads(sources: &[(&str, &str)], depth: usize) -> RepositoryFacts {
    let kit = [&[("src/page.txt", "one\n")], sources].concat();
    let repo = provider_and_consumer(&kit, &[("src/lib.rs", "pub fn app() {}\n")], &[("kit/src/page.txt", "two\n")]);
    facts(repo.path(), &["kit", "app"], depth)
}

#[test]
fn a_reader_used_by_name_only_or_outside_a_declaration_has_uncertain_callers() {
    let by_value = "pub fn render() -> &'static str {\n    let page = page!();\n    page.text()\n}\n";
    let cases = [
        ("a method on a value of unwritten type", format!("{PAGE_METHOD}\n{by_value}"), true),
        ("the same on a written type", format!("{PAGE_METHOD}\n{}", by_value.replace("let page =", "let page: Page =")), false),
        ("a helper used that way", format!("{}\n{by_value}", PAGE_METHOD.replace("include_str!(\"page.txt\")", "text()")) + PAGE_FN, true),
        ("a direct call", format!("{PAGE_FN}\npub fn render() -> &'static str {{\n    text()\n}}\n"), false),
        ("a call in a closure of a function that also calls it", format!("{PAGE_FN}\npub fn render() -> usize {{\n    text().len() + [1].iter().map(|_| text().len()).sum::<usize>()\n}}\n"), false),
        ("a call in an item macro", format!("{PAGE_FN}\nregistry! {{\n    static ref PAGE: &str = text();\n}}\n"), true),
        ("a re-export", format!("mod inner {{\n    pub {PAGE_FN}}}\n\npub use inner::text;\n"), false),
        ("a test", format!("{PAGE_METHOD}\n#[cfg(test)]\nmod tests {{\n    #[test]\n    fn renders() {{\n        let page = page!();\n        assert!(!page.text().is_empty());\n    }}\n}}\n"), false),
        ("no use", PAGE_FN.to_owned(), false),
        ("a trait implementation's method", EMBEDDED_DISPLAY.to_owned(), true),
        ("a helper in a trait implementation", format!("{}\n{PAGE_FN}", EMBEDDED_DISPLAY.replace("include_str!(\"page.txt\")", "text()")), true),
        ("a module around an item macro", "pub mod page {\n    registry! {\n        static ref PAGE: &str = include_str!(\"page.txt\");\n    }\n}\n".to_owned(), true),
        ("an exported macro", format!("#[macro_export]\n{PAGE_MACRO}"), true),
        ("a private macro", PAGE_MACRO.to_owned(), false),
    ];
    each_case(&cases, |(name, library, uncertain)| {
        let facts = page_reads(&[("src/lib.rs", library)], 2);
        assert_eq!(facts.reads.len(), 1, "{name}: {:?}", facts.reads);
        assert_eq!((facts.reads[0].followed, facts.reads[0].callers_uncertain), (true, *uncertain), "{name}");
    });
}

#[test]
fn a_use_by_name_only_from_an_integration_test_leaves_the_callers_certain() {
    let library = PAGE_METHOD.replace("struct Page", "pub struct Page").replace("    fn text", "    pub fn text");
    let helper = "fn rendered() -> usize {\n    let page = make();\n    page.text().len()\n}\n\n#[test]\nfn renders() {\n    assert!(rendered() > 0);\n}\n";
    let facts = page_reads(&[("src/lib.rs", &library), ("tests/it.rs", helper)], 2);
    assert!(!facts.reads[0].callers_uncertain, "{:?}", facts.reads);
}

/// `(name, sources of kit, expected may_ship)`.
type ShipCase<'a> = (&'a str, &'a [(&'a str, &'a str)], bool);

const EMBEDS: &str = "pub fn render() -> &'static str {\n    include_str!(\"page.txt\")\n}\n";

#[test]
fn an_embed_may_ship_when_only_an_unproven_route_compiles_its_file_into_the_product() {
    let conditional = "#[cfg_attr(unix, path = \"shared.rs\")]\npub mod page;\n";
    let mounts = "#[path = \"../src/shared.rs\"]\nmod shared;\n\n#[test]\nfn renders() {\n    assert!(!shared::render().is_empty());\n}\n";
    let gated = format!("#[cfg(test)]\n{conditional}");
    let macros = "registry! {\n    a\n}\n";
    let shared = ("src/shared.rs", EMBEDS);
    let cases: &[ShipCase<'_>] = &[
        ("a conditional path", &[("src/lib.rs", conditional), shared], true),
        ("also mounted by a test target", &[("src/lib.rs", conditional), shared, ("tests/it.rs", mounts)], true),
        ("competing module files", &[("src/lib.rs", "pub mod shared;\n"), shared, ("src/shared/mod.rs", "pub fn other() {}\n")], true),
        ("a conditional path of a test module", &[("src/lib.rs", &gated), shared], false),
        ("no crate mounts it", &[("src/lib.rs", "pub fn kit() {}\n"), shared], false),
        ("a macro may mount it", &[("src/lib.rs", macros), shared], true),
        ("only a test target, beside an item macro", &[("src/lib.rs", macros), shared, ("tests/it.rs", mounts)], false),
        ("a proven module", &[("src/lib.rs", "pub mod shared;\n"), shared], false),
    ];
    each_case(cases, |(name, sources, may_ship)| {
        let facts = page_reads(sources, 2);
        assert_eq!(facts.reads.len(), 1, "{name}: {:?}", facts.reads);
        assert_eq!(facts.reads[0].may_ship, *may_ship, "{name}: {:?}", facts.reads[0]);
        assert_eq!(facts.reads[0].role == ReadRole::ShippedEmbed, *name == "a proven module", "{name}");
    });
}

/// `kit` owns no changed row, but may compile the changed file in.
#[test]
fn a_package_that_may_ship_another_owners_file_is_listed_with_its_dependents() {
    let kit = [("src/lib.rs", "#[cfg_attr(unix, path = \"shared.rs\")]\npub mod page;\n"), ("src/shared.rs", "pub const PAGE: &str = include_str!(\"../../app/page.txt\");\n")];
    let repo = provider_and_consumer(&kit, &[("src/lib.rs", "pub fn app() {}\n"), ("page.txt", "one\n")], &[("app/page.txt", "two\n")]);
    let facts = facts(repo.path(), &["kit", "app"], 1);

    let listed: Vec<_> = facts.packages.iter().map(|package| (package.owner.name.as_str(), package.changed, package.dependents.len())).collect();
    assert_eq!(listed, [("app", true, 0), ("kit", false, 1)]);
}

#[test]
fn a_base_reader_is_removed_only_when_no_declaration_keeps_its_name() {
    let twins = format!("#[cfg(unix)]\n{EMBEDS}\n#[cfg(not(unix))]\n{EMBEDS}");
    let quiet = |library: &str| library.replace("include_str!(\"page.txt\")", "\"\"");
    for (name, library, edited, expected) in [
        ("one survives", EMBEDS, quiet(EMBEDS), (true, false)),
        ("two variants survive", twins.as_str(), quiet(&twins), (false, false)),
        ("none survives", EMBEDS, "pub fn other() {}\n".to_owned(), (false, true)),
    ] {
        let repo = provider_and_consumer(&[("src/lib.rs", library), ("src/page.txt", "one\n")], &[("src/lib.rs", "pub fn app() {}\n")], &[("kit/src/lib.rs", &edited)]);
        std::fs::remove_file(repo.path().join("kit/src/page.txt")).unwrap();
        let facts = facts(repo.path(), &["kit", "app"], 2);
        assert!(!facts.reads.is_empty(), "{name}");
        for read in &facts.reads {
            assert_eq!((read.side, read.followed, read.reader_removed), (ReadSide::Base, expected.0, expected.1), "{name}");
        }
    }
}

#[test]
fn a_member_whose_current_manifest_is_refused_is_cleared_by_nothing_in_its_base_manifest() {
    let workspace = "[workspace]\nmembers = [\"a\", \"b\"]\nresolver = \"2\"\n\n[workspace.dependencies]\nserde = \"1\"\nitoa = \"1\"\n";
    let member = |name: &str, key: &str| {
        format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[dependencies]\n{key} = {{ workspace = true }}\n")
    };
    for (base_key, affected, review) in [("itoa", vec!["a"], vec!["b"]), ("serde", vec!["a", "b"], vec![])] {
        let repo = committed(&[
            ("Cargo.toml", workspace),
            ("a/Cargo.toml", &member("a", "serde")),
            ("a/src/lib.rs", "pub fn a() {}\n"),
            ("b/Cargo.toml", &member("b", base_key)),
            ("b/src/lib.rs", "pub fn b() {}\n"),
        ]);
        write(repo.path(), "Cargo.toml", &workspace.replace("serde = \"1\"", "serde = \"1.0.200\""));
        let observer = Reads { refuse: "b/Cargo.toml", read: Mutex::new(Vec::new()) };

        let facts = observed_facts(repo.path(), &["a", "b"], 1, &observer);

        let names = |owners: &[tree_hugger::blast_radius::PackageOwner]| owners.iter().map(|owner| owner.name.clone()).collect::<Vec<_>>();
        let input = &facts.build_inputs[0];
        assert_eq!((names(&input.affected), names(&input.needs_review)), (affected.iter().map(|name| (*name).to_owned()).collect(), review.iter().map(|name: &&str| (*name).to_owned()).collect()), "{base_key}");
    }
}
