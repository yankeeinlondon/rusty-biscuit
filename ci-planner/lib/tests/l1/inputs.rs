//! L1 tests for `ci_planner::inputs`.
//!
//! Ported from the retired Python planner suite's `ToolingPathOwnershipTests`,
//! `ChangeInventoryTests`, `ChangeBucketCorpusTests`,
//! `ArchiveGuardSelectionTests`, `ArchiveGuardConfigurationInputTests`
//! (synthetic parts), `TestInputIndexTests`, `TranscludedPathTests`, and the
//! input half of `SourceInputSelectionTests`. The Python suites that go
//! through `calculate_scope` are asserted here on the owning functions.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::time::Instant;

use ci_planner::doc::{Json, Object, ObjectExt};
use ci_planner::error::{PlanError, Result};
use ci_planner::host::{Entry, EntryKind, Output, Tools, Workspace};
use ci_planner::inputs::scan::{self, Target, l1_features, normalize, targets_from_metadata, transcluded};
use ci_planner::inputs::{
    CHANGE_BUCKETS, InputReader, RecipeChanges, archive_guard_eligible, archive_guard_selection_reason, change_bucket,
    change_inventory, committed_reader, declared_source_inputs, is_package_source_path, markdown_documents,
    normalized_path, normalized_paths, package_has_tests, source_paths_by_package, suite_owner_paths,
    test_input_references, worktree_reader,
};
use ci_planner::obj;
use ci_planner::selection::cells::earlier_filter;
use ci_planner::tables;

// ---------------------------------------------------------------------------
// Fixtures
// ---------------------------------------------------------------------------

fn json(text: &str) -> Json {
    evidence_client::canonical::load_strict(text.as_bytes(), 1 << 26).expect("valid JSON")
}

fn strings(items: &[&str]) -> Vec<String> {
    items.iter().map(|item| (*item).to_owned()).collect()
}

fn runtime(result: Result<impl std::fmt::Debug>) -> String {
    match result {
        Err(PlanError::Runtime(message)) => message,
        other => panic!("expected a runtime error, got {other:?}"),
    }
}

/// A checkout held in memory. Directories are implied by file paths, plus
/// `dirs` for empty ones. Every read and listing is logged.
pub(crate) struct Tree {
    root: PathBuf,
    pub(crate) files: BTreeMap<String, Vec<u8>>,
    reads: RefCell<Vec<String>>,
}

impl Tree {
    pub(crate) fn new(files: &[(&str, &str)]) -> Self {
        Self {
            root: PathBuf::from("/repo"),
            files: files
                .iter()
                .map(|(path, text)| ((*path).to_owned(), text.as_bytes().to_vec()))
                .collect(),
            reads: RefCell::new(Vec::new()),
        }
    }

    fn is_dir(&self, path: &str) -> bool {
        path == "." || self.files.keys().any(|file| file.starts_with(&format!("{path}/")))
    }
}

impl Workspace for Tree {
    fn root(&self) -> &Path {
        &self.root
    }

    fn read(&self, path: &str) -> Result<Option<Vec<u8>>> {
        self.reads.borrow_mut().push(path.to_owned());
        Ok(self.files.get(path).cloned())
    }

    fn list(&self, path: &str) -> Result<Option<Vec<Entry>>> {
        if !self.is_dir(path) {
            return Ok(None);
        }
        let prefix = if path == "." { String::new() } else { format!("{path}/") };
        let mut entries: BTreeMap<String, EntryKind> = BTreeMap::new();
        for file in self.files.keys() {
            if let Some(rest) = file.strip_prefix(&prefix) {
                match rest.split_once('/') {
                    Some((directory, _)) => entries.insert(directory.to_owned(), EntryKind::Dir),
                    None => entries.insert(rest.to_owned(), EntryKind::File),
                };
            }
        }
        Ok(Some(entries.into_iter().map(|(name, kind)| Entry { name, kind, link: false }).collect()))
    }

    fn kind(&self, path: &str) -> Result<EntryKind> {
        Ok(if self.files.contains_key(path) {
            EntryKind::File
        } else if self.is_dir(path) {
            EntryKind::Dir
        } else {
            EntryKind::Missing
        })
    }

    fn read_external(&self, _path: &Path) -> Result<Option<Vec<u8>>> {
        Ok(None)
    }
}

/// The retired Python suite's `package` helper: a `--no-deps` metadata record.
fn package(name: &str, relative_manifest: &str, ci: Option<Json>) -> Object {
    let metadata = match ci {
        Some(ci) => Json::Object(obj! { "ci" => ci }),
        None => Json::Null,
    };
    obj! {
        "id" => name,
        "name" => name,
        "manifest_path" => format!("/repo/{relative_manifest}"),
        "metadata" => metadata,
        "dependencies" => Json::Array(Vec::new()),
        "features" => Object::new(),
    }
}

/// The retired Python suite's `rust_package` helper: targets are `(kind, name, source)`
/// with `source` under `manifest_dir`.
fn rust_package(name: &str, manifest_dir: &str, targets: &[(&str, &str, &str)], ci: Option<Json>) -> Object {
    let mut record = package(name, &format!("{manifest_dir}/Cargo.toml"), ci);
    let targets: Vec<Json> = targets
        .iter()
        .map(|(kind, target, source)| {
            Json::Object(obj! {
                "kind" => Json::Array(vec![Json::string(kind)]),
                "name" => *target,
                "src_path" => format!("/repo/{manifest_dir}/{source}"),
            })
        })
        .collect();
    record.insert("targets", Json::Array(targets));
    record
}

fn ids(packages: &[Object]) -> Vec<(String, &Object)> {
    packages
        .iter()
        .map(|package| (package.require_str("id").expect("an id").to_owned(), package))
        .collect()
}

// ---------------------------------------------------------------------------
// normalize / normalized_path robustness
// ---------------------------------------------------------------------------

#[test]
fn normalize_folds_dots_and_reads_backslashes() {
    assert_eq!(normalize("a/./b/../c"), Some("a/c".to_owned()));
    assert_eq!(normalize("a\\b\\c.md"), Some("a/b/c.md".to_owned()));
    assert_eq!(normalize("/abs/path"), Some("abs/path".to_owned()));
    assert_eq!(normalize("a//b/"), Some("a/b".to_owned()));
}

#[test]
fn normalize_refuses_an_escape_and_an_empty_path() {
    assert_eq!(normalize("../outside"), None);
    assert_eq!(normalize("a/../../b"), None);
    assert_eq!(normalize(""), None);
    assert_eq!(normalize("./."), None);
    assert_eq!(normalize("a/.."), None);
}

#[test]
fn normalized_path_rewrites_separators_and_one_dot_prefix() {
    assert_eq!(normalized_path("alpha\\lib\\src\\lib.rs"), "alpha/lib/src/lib.rs");
    assert_eq!(normalized_path("./docs/a.md"), "docs/a.md");
    assert_eq!(normalized_path("././docs/a.md"), "./docs/a.md");
    assert_eq!(normalized_path(".\\docs\\a.md"), "docs/a.md");
    assert_eq!(normalized_path("/abs/x.rs"), "/abs/x.rs");
    assert_eq!(normalized_path("../x.rs"), "../x.rs");
    assert_eq!(normalized_path(""), "");
}

#[test]
fn normalized_paths_strips_dedupes_sorts_and_drops_blanks() {
    assert_eq!(
        normalized_paths(&strings(&["b.md", "./a.md", " a.md ", "", "   ", "b.md"])),
        strings(&["a.md", "b.md"])
    );
}

#[test]
fn a_source_path_is_named_by_its_last_real_component() {
    assert!(is_package_source_path("a/lib/src/lib.rs"));
    assert!(is_package_source_path("a/build.rs"));
    assert!(is_package_source_path("a/SCRIPT.SH"));
    assert!(is_package_source_path("a/b.rs/"));
    assert!(!is_package_source_path("a/README.md"));
    assert!(!is_package_source_path("a/.rs"));
    assert!(!is_package_source_path(""));
}

// ---------------------------------------------------------------------------
// ToolingPathOwnershipTests
// ---------------------------------------------------------------------------

fn tooling_packages() -> Vec<Object> {
    vec![
        package("alpha-core", "alpha/lib/Cargo.toml", None),
        package("repo-deps", "scripts/Cargo.toml", None),
        package("test-toolkit", "tools/test-toolkit/Cargo.toml", None),
    ]
}

/// The packages a change list selects by ownership: source ownership plus
/// suite ownership, as `calculate_scope` unions them.
fn owners(files: &[&str]) -> Vec<String> {
    let packages = tooling_packages();
    let packages = ids(&packages);
    let files = strings(files);
    let mut selected: BTreeSet<String> = BTreeSet::new();
    for (id, _) in source_paths_by_package(&files, Path::new("/repo"), &packages).expect("owned") {
        selected.insert(id);
    }
    for (id, _) in suite_owner_paths(&files, &packages, &BTreeSet::new()).expect("owned") {
        selected.insert(id);
    }
    selected.into_iter().collect()
}

#[test]
fn a_scope_calculator_change_selects_repo_deps_alone() {
    for path in ["scripts/ci/schema.py", "scripts/ci-rollup.rs", "scripts/ci/test_ci_local.py"] {
        assert_eq!(owners(&[path]), strings(&["repo-deps"]), "{path}");
    }
}

#[test]
fn the_owners_manifest_is_an_explicit_trigger() {
    assert_eq!(owners(&["scripts/Cargo.toml"]), strings(&["repo-deps"]));
    assert_eq!(owners(&["tools/test-toolkit/Cargo.toml"]), strings(&["test-toolkit"]));
}

#[test]
fn a_distribution_configuration_change_selects_repo_deps_alone() {
    for path in [
        "docs/deployment.yaml",
        "dist-workspace.toml",
        "about.toml",
        ".github/distribution/build-images.json",
        ".github/distribution/rollout.json",
        "just/distribution.just",
    ] {
        assert_eq!(owners(&[path]), strings(&["repo-deps"]), "{path}");
    }
}

#[test]
fn another_packages_manifest_is_not_a_trigger() {
    assert!(owners(&["alpha/lib/Cargo.toml"]).is_empty());
}

#[test]
fn a_policy_store_change_selects_repo_deps_alone() {
    for path in [".github/ci/ci-baseline.toml", ".github/ci/environments.json"] {
        assert_eq!(owners(&[path]), strings(&["repo-deps"]), "{path}");
    }
}

#[test]
fn a_cross_language_schema_document_selects_both_readers() {
    assert_eq!(
        owners(&[".github/ci/schemas/contract.json"]),
        strings(&["repo-deps", "test-toolkit"])
    );
}

#[test]
fn schema_documents_without_an_explicit_owner_fall_back_to_the_prefix() {
    for path in [
        ".github/ci/schemas/archive_guard_cases.json",
        ".github/ci/schemas/README.md",
        ".github/ci/schemas/unrelated-future-schema.json",
    ] {
        assert_eq!(owners(&[path]), strings(&["repo-deps"]), "{path}");
    }
}

#[test]
fn a_workflow_change_selects_test_toolkit_alone() {
    for path in [
        ".github/workflows/_area-ci.yml",
        ".github/workflows/ci.yml",
        ".github/workflows/_package-ci.yml",
    ] {
        assert_eq!(owners(&[path]), strings(&["test-toolkit"]), "{path}");
    }
}

#[test]
fn a_test_audit_change_selects_test_toolkit_alone() {
    for path in [
        "tools/test-audit/package.json",
        "tools/test-audit/src/cli.ts",
        "pnpm-lock.yaml",
        "pnpm-workspace.yaml",
    ] {
        assert_eq!(owners(&[path]), strings(&["test-toolkit"]), "{path}");
    }
}

#[test]
fn test_toolkit_source_still_selects_itself_alone() {
    assert_eq!(
        owners(&["tools/test-toolkit/tests/ci_workflow_contracts.rs"]),
        strings(&["test-toolkit"])
    );
}

#[test]
fn a_windows_spelled_trigger_selects_the_same_owner() {
    assert_eq!(owners(&[r".github\workflows\ci.yml"]), strings(&["test-toolkit"]));
    assert_eq!(owners(&["./pnpm-lock.yaml"]), strings(&["test-toolkit"]));
}

#[test]
fn inputs_of_two_owners_select_both() {
    assert_eq!(
        owners(&[".github/ci/environments.json", ".github/workflows/ci.yml"]),
        strings(&["repo-deps", "test-toolkit"])
    );
}

#[test]
fn a_suite_trigger_records_the_input_that_selected_it() {
    let packages = tooling_packages();
    let owned = suite_owner_paths(&strings(&[".github/workflows/_area-ci.yml"]), &ids(&packages), &BTreeSet::new()).expect("owned");
    assert_eq!(
        owned,
        vec![("test-toolkit".to_owned(), strings(&[".github/workflows/_area-ci.yml"]))]
    );
    assert!(
        source_paths_by_package(&strings(&[".github/workflows/_area-ci.yml"]), Path::new("/repo"), &ids(&packages))
            .expect("owned")
            .is_empty(),
        "a trigger is not a source change"
    );
}

#[test]
fn documentation_selects_neither_tooling_owner() {
    for path in ["docs/topics/ci-cd.md", "alpha/docs/design.md", "alpha/lib/README.md"] {
        assert!(owners(&[path]).is_empty(), "{path}");
    }
}

#[test]
fn source_ownership_keeps_first_owned_order_and_the_deepest_directory() {
    let packages = vec![
        package("outer", "outer/Cargo.toml", None),
        package("inner", "outer/inner/Cargo.toml", None),
    ];
    let owned = source_paths_by_package(
        &strings(&["outer/inner/src/b.rs", "outer/src/a.rs", ".\\outer\\inner\\src\\c.rs", "outer/README.md"]),
        Path::new("/repo"),
        &ids(&packages),
    )
    .expect("owned");
    assert_eq!(
        owned,
        vec![
            ("inner".to_owned(), strings(&["outer/inner/src/b.rs", "outer/inner/src/c.rs"])),
            ("outer".to_owned(), strings(&["outer/src/a.rs"])),
        ]
    );
}

#[test]
fn a_root_package_owns_every_relative_source_path() {
    let packages = vec![package("root", "Cargo.toml", None)];
    let owned =
        source_paths_by_package(&strings(&["src/lib.rs", "/abs/x.rs"]), Path::new("/repo"), &ids(&packages)).expect("owned");
    assert_eq!(owned, vec![("root".to_owned(), strings(&["src/lib.rs"]))]);
}

// ---------------------------------------------------------------------------
// ChangeInventoryTests
// ---------------------------------------------------------------------------

fn inventory_paths(inventory: &Object) -> BTreeMap<String, Vec<String>> {
    let paths = inventory.object_of("paths").expect("paths");
    CHANGE_BUCKETS
        .iter()
        .map(|bucket| ((*bucket).to_owned(), paths.strings_of(bucket).expect("a bucket")))
        .collect()
}

#[test]
fn the_inventory_buckets_every_changed_path_exactly_once() {
    let files = strings(&[
        "docs/architecture.md",
        "alpha/lib/src/lib.rs",
        ".github/ci/environments.json",
        "LICENSE",
    ]);
    let inventory = change_inventory(&files, false, &[]);
    let paths = inventory_paths(&inventory);
    let mut placed: Vec<String> = paths.values().flatten().cloned().collect();
    placed.sort();
    let mut expected = files.clone();
    expected.sort();
    assert_eq!(placed, expected);
    assert_eq!(paths["documentation"], strings(&["docs/architecture.md"]));
    assert_eq!(paths["source"], strings(&["alpha/lib/src/lib.rs"]));
    assert_eq!(paths["configuration"], strings(&[".github/ci/environments.json"]));
    assert_eq!(paths["other"], strings(&["LICENSE"]));
}

#[test]
fn each_bucket_is_sorted_normalized_and_counted() {
    let inventory = change_inventory(&strings(&["./docs/b.md", "docs/a.md", "alpha\\lib\\src\\lib.rs"]), false, &[]);
    let paths = inventory_paths(&inventory);
    let counts = inventory.object_of("counts").expect("counts");
    for (bucket, entries) in &paths {
        let mut sorted = entries.clone();
        sorted.sort();
        assert_eq!(&sorted, entries);
        assert_eq!(counts.get(bucket).and_then(Json::as_u64), Some(entries.len() as u64));
    }
    assert_eq!(paths["documentation"], strings(&["docs/a.md", "docs/b.md"]));
    assert_eq!(paths["source"], strings(&["alpha/lib/src/lib.rs"]));
    assert_eq!(counts.get("total").and_then(Json::as_u64), Some(3));
}

#[test]
fn the_inventory_members_keep_the_schema_order() {
    let inventory = change_inventory(&strings(&["a.md"]), false, &[]);
    let keys: Vec<String> = inventory.keys().map(|key| key.to_string_lossy()).collect();
    assert_eq!(keys, strings(&["diff_available", "paths", "counts", "deleted"]));
    let counts: Vec<String> = inventory
        .object_of("counts")
        .expect("counts")
        .keys()
        .map(|key| key.to_string_lossy())
        .collect();
    assert_eq!(counts, strings(&["configuration", "documentation", "source", "other", "total"]));
}

#[test]
fn a_rename_contributes_one_logical_path() {
    let inventory = change_inventory(&strings(&["docs/renamed.md", "./docs/renamed.md", "docs\\renamed.md"]), false, &[]);
    assert_eq!(inventory_paths(&inventory)["documentation"], strings(&["docs/renamed.md"]));
    assert_eq!(
        inventory.object_of("counts").and_then(|counts| counts.get("total")).and_then(Json::as_u64),
        Some(1)
    );
}

#[test]
fn a_full_scope_run_records_no_diff_inventory() {
    let inventory = change_inventory(&[], true, &strings(&["a/c.rs"]));
    assert_eq!(inventory.get("diff_available"), Some(&Json::Bool(false)));
    assert!(inventory.str_of("reason").is_some_and(|reason| !reason.is_empty()));
    assert!(!inventory.contains("paths"));
    assert!(!inventory.contains("deleted"));
}

#[test]
fn a_readme_is_documentation_in_the_inventory() {
    let inventory = change_inventory(&strings(&["alpha/lib/README.md"]), false, &[]);
    assert_eq!(inventory_paths(&inventory)["documentation"], strings(&["alpha/lib/README.md"]));
}

#[test]
fn the_inventory_records_deletions_exactly_when_it_has_a_diff() {
    let inventory = change_inventory(&strings(&["a/b.rs", "a/c.rs"]), false, &strings(&["a/c.rs", "./a/c.rs"]));
    assert_eq!(inventory.strings_of("deleted"), Some(strings(&["a/c.rs"])));
}

#[test]
fn bucket_rules_follow_what_a_file_is_before_where_it_sits() {
    assert_eq!(change_bucket(".github/ci/README.md"), "documentation");
    assert_eq!(change_bucket(".github/workflows/ci.yml"), "configuration");
    assert_eq!(change_bucket(".github/CODEOWNERS"), "configuration");
    assert_eq!(change_bucket("alpha/docs/diagram.svg"), "documentation");
    assert_eq!(change_bucket("alpha/Justfile"), "configuration");
    assert_eq!(change_bucket("alpha/SRC.RS"), "source");
    assert_eq!(change_bucket("LICENSE"), "other");
    assert_eq!(change_bucket("docs"), "other");
}

// ---------------------------------------------------------------------------
// ChangeBucketCorpusTests (a frozen sample of tracked paths)
// ---------------------------------------------------------------------------

const TRACKED: &[&str] = &[
    ".config/nextest.toml",
    ".github/ci/README.md",
    ".github/ci/environments.json",
    ".github/workflows/ci.yml",
    ".gitignore",
    "Cargo.lock",
    "Cargo.toml",
    "LICENSE",
    "biscuit-hash/lib/src/lib.rs",
    "ci-planner/lib/src/inputs.rs",
    "ci-planner/tests/fixtures/reference/README.md",
    "darkmatter/lib/tests/fixtures/validate/file_match_valid/Cargo.toml",
    "docs/cicd/test-inputs.md",
    "docs/topics/ci-cd.md",
    "evidence-client/docs/cli.md",
    "justfile",
    "just/distribution.just",
    "pnpm-lock.yaml",
    "prompts/_os.md",
    "rust-toolchain.toml",
    "scripts/ci/affected_scope.py",
    "scripts/ci/test_inputs.py",
    "scripts/ci-rollup.rs",
    "tools/test-audit/src/cli.ts",
    "tools/test-toolkit/Cargo.toml",
    "assets/logo.png",
];

#[test]
fn every_tracked_path_lands_in_exactly_one_declared_bucket() {
    for path in TRACKED {
        assert!(CHANGE_BUCKETS.contains(&change_bucket(path)), "{path}");
    }
}

#[test]
fn the_repositorys_own_kinds_are_never_filed_as_other() {
    for path in TRACKED {
        if [".rs", ".py", ".md", ".toml"].iter().any(|suffix| path.ends_with(suffix)) {
            assert_ne!(change_bucket(path), "other", "{path}");
        }
    }
}

#[test]
fn the_suffix_tables_do_not_overlap() {
    let tables = [
        ("source", tables::SOURCE_SUFFIXES),
        ("documentation", tables::DOCUMENTATION_SUFFIXES),
        ("configuration", tables::CONFIGURATION_SUFFIXES),
    ];
    for (index, (left, left_table)) in tables.iter().enumerate() {
        for (right, right_table) in &tables[index + 1..] {
            let shared: Vec<&&str> = left_table.iter().filter(|suffix| right_table.contains(suffix)).collect();
            assert!(shared.is_empty(), "{left} and {right} overlap: {shared:?}");
        }
    }
}

// ---------------------------------------------------------------------------
// ArchiveGuardSelectionTests
// ---------------------------------------------------------------------------

fn linux() -> BTreeSet<String> {
    BTreeSet::from(["ubuntu-latest".to_owned()])
}

fn guard(files: &[&str], deleted: &[&str]) -> Option<String> {
    archive_guard_selection_reason(&strings(files), false, &strings(deleted), &linux())
}

#[test]
fn rust_source_anywhere_selects_the_guard() {
    for path in [
        "alpha/lib/src/lib.rs",
        "claudine/cli/tests/compose_initialize_acceptance.rs",
        "darkmatter/dmls/src/diagnostics/nested_span/nested_span_tests.rs",
        "not-a-member/src/main.rs",
        "tools/test-toolkit/src/lib.rs",
    ] {
        assert_eq!(guard(&[path], &[]), Some(format!("changed path {path}")));
    }
}

#[test]
fn each_guard_owned_input_selects_the_guard() {
    for path in tables::ARCHIVE_GUARD_OWN_INPUTS {
        assert_eq!(guard(&[path], &[]), Some(format!("changed path {path}")));
    }
}

#[test]
fn a_skipped_directory_or_build_script_selects_nothing() {
    for path in [
        "target/debug/build/generated.rs",
        ".git/hooks/sample.rs",
        "node_modules/pkg/index.rs",
        ".gitnexus/cache/entry.rs",
        "scripts/ci-rollup.rs",
        "alpha/lib/examples/demo.rs",
        "alpha/fuzz/fuzz_targets/target.rs",
        "features/2026-01-01-x/sketch.rs",
        "fixes/2026-01-01-x/sketch.rs",
        "alpha/lib/build.rs",
    ] {
        assert_eq!(guard(&[path], &[]), None, "{path}");
        assert!(!archive_guard_eligible(path), "{path}");
    }
}

#[test]
fn documentation_and_unrelated_configuration_select_nothing() {
    for path in [
        "docs/topics/ci-cd.md",
        "alpha/README.md",
        "Cargo.lock",
        "Cargo.toml",
        ".github/workflows/ci.yml",
        ".github/workflows/release-plz.yml",
        ".github/ci/environments.json",
        "clippy.toml",
    ] {
        assert_eq!(guard(&[path], &[]), None, "{path}");
    }
}

#[test]
fn an_ignored_path_does_not_hide_a_trigger() {
    assert_eq!(
        guard(&["Cargo.lock", "alpha/lib/src/lib.rs", "docs/topics/ci-cd.md"], &[]),
        Some("changed path alpha/lib/src/lib.rs".to_owned())
    );
}

#[test]
fn a_full_scope_request_selects_the_guard_without_a_trigger() {
    for files in [vec![], strings(&["docs/topics/ci-cd.md"])] {
        assert_eq!(
            archive_guard_selection_reason(&files, true, &[], &linux()),
            Some("full-scope request".to_owned())
        );
    }
}

#[test]
fn a_deletion_alone_triggers_maintenance() {
    let gone = "alpha/lib/src/gone.rs";
    assert_eq!(guard(&[], &[gone]), Some(format!("changed path {gone}")));
    assert_eq!(guard(&[gone], &[gone]), Some(format!("changed path {gone}")));
}

#[test]
fn a_deleted_path_outside_the_scan_domain_selects_nothing() {
    assert_eq!(guard(&[], &["alpha/lib/build.rs", "docs/old.md"]), None);
}

#[test]
fn a_rename_is_witnessed_by_its_destination() {
    assert_eq!(
        guard(
            &["alpha/lib/src/before.rs", "alpha/lib/src/after.rs"],
            &["alpha/lib/src/before.rs"]
        ),
        Some("changed path alpha/lib/src/after.rs".to_owned())
    );
}

#[test]
fn no_linux_lint_environment_selects_nothing() {
    for scheduled in [
        BTreeSet::new(),
        BTreeSet::from(["macos-latest".to_owned(), "windows-latest".to_owned(), "wsl2-ubuntu".to_owned()]),
    ] {
        assert_eq!(
            archive_guard_selection_reason(&strings(&["alpha/lib/src/lib.rs"]), false, &[], &scheduled),
            None
        );
        assert_eq!(archive_guard_selection_reason(&[], true, &[], &scheduled), None);
    }
}

#[test]
fn path_spellings_normalize_to_one_answer() {
    for spelling in ["./alpha/lib/src/lib.rs", "alpha\\lib\\src\\lib.rs"] {
        assert_eq!(guard(&[spelling], &[]), Some("changed path alpha/lib/src/lib.rs".to_owned()));
        assert_eq!(guard(&[], &[spelling]), Some("changed path alpha/lib/src/lib.rs".to_owned()));
    }
}

#[test]
fn the_witness_is_the_first_trigger_in_sorted_order() {
    for files in [
        vec!["beta/src/lib.rs", "alpha/lib/src/lib.rs"],
        vec!["./beta/src/lib.rs", "beta\\src\\lib.rs", "alpha/lib/src/lib.rs"],
    ] {
        assert_eq!(guard(&files, &[]), Some("changed path alpha/lib/src/lib.rs".to_owned()));
    }
    assert_eq!(
        guard(&["beta/src/lib.rs"], &["alpha/lib/src/gone.rs"]),
        Some("changed path alpha/lib/src/gone.rs".to_owned())
    );
}

#[test]
fn an_empty_or_blank_change_selects_nothing() {
    assert_eq!(guard(&[], &[]), None);
    assert_eq!(guard(&["", "   "], &[""]), None);
}

// ---------------------------------------------------------------------------
// ArchiveGuardConfigurationInputTests (synthetic parts)
// ---------------------------------------------------------------------------

#[test]
fn the_registry_binding_really_is_one() {
    let manifest = std::fs::read_to_string(biscuit_test_harness::manifest_dir!().join("../../tools/test-toolkit/Cargo.toml"))
        .expect("the test-toolkit manifest");
    assert!(manifest.contains("[package.metadata.ci.tests]"));
    assert!(manifest.contains(tables::ARCHIVE_GUARD_SUITE));
}

#[test]
fn each_configuration_input_triggers_the_guard() {
    for path in ["tools/test-toolkit/Cargo.toml", ".github/workflows/_package-ci.yml"] {
        assert_eq!(guard(&[path], &[]), Some(format!("changed path {path}")));
    }
}

#[test]
fn an_unrelated_manifest_or_workflow_triggers_no_guard() {
    for path in [
        "messenger/lib/Cargo.toml",
        ".github/workflows/release-plz.yml",
        ".github/workflows/ci.yml",
    ] {
        assert_eq!(guard(&[path], &[]), None, "{path}");
    }
}

// ---------------------------------------------------------------------------
// TestInputIndexTests
// ---------------------------------------------------------------------------

type Found = Vec<(String, Option<String>, bool)>;

const DEFAULT_TARGETS: &[(&str, &str, &str)] = &[("lib", "pkg", "src/lib.rs"), ("test", "l1", "tests/l1/main.rs")];
const LEVEL2: &[(&str, &str, &str)] = &[("lib", "pkg", "src/lib.rs"), ("test", "level2", "tests/level2/main.rs")];

#[derive(Default)]
struct Index<'a> {
    targets: Option<&'a [(&'a str, &'a str, &'a str)]>,
    include_slow: &'a [&'a str],
    ci: Option<Json>,
    feature_table: Option<Json>,
    required_features: &'a [(&'a str, &'a [&'a str])],
}

fn index_targets(options: &Index<'_>) -> Vec<Target> {
    let mut record = rust_package("pkg", "pkg/lib", options.targets.unwrap_or(DEFAULT_TARGETS), options.ci.clone());
    if let Some(table) = &options.feature_table {
        record.insert("features", table.clone());
    }
    if let Some(Json::Array(targets)) = record.get_mut("targets") {
        for target in targets {
            let target = target.as_object_mut().expect("a target");
            let name = target.str_of("name").expect("a name").to_owned();
            if let Some((_, features)) = options.required_features.iter().find(|(target, _)| *target == name) {
                target.insert("required-features", ci_planner::doc::strings(features.iter()));
            }
        }
    }
    targets_from_metadata([&record], "/repo").expect("targets")
}

fn references_with(files: &[(&str, &str)], candidates: &[&str], options: Index<'_>) -> Found {
    let tree = Tree::new(files);
    let targets = index_targets(&options);
    let include_slow: BTreeSet<String> = options.include_slow.iter().map(|name| (*name).to_owned()).collect();
    scan::scan(&targets, &worktree_reader(&tree), &strings(candidates), &include_slow)
        .expect("scanned")
        .into_iter()
        .map(|reference| (reference.path, reference.unit.as_ref().map(earlier_filter), reference.product))
        .collect()
}

fn references(files: &[(&str, &str)], candidates: &[&str]) -> Found {
    references_with(files, candidates, Index::default())
}

fn found(path: &str, unit: Option<&str>, product: bool) -> (String, Option<String>, bool) {
    (path.to_owned(), unit.map(str::to_owned), product)
}

#[test]
fn a_literal_inside_a_test_names_that_test_exactly() {
    let result = references(
        &[
            ("pkg/lib/src/lib.rs", ""),
            ("pkg/lib/tests/l1/main.rs", "mod docs;\n"),
            (
                "pkg/lib/tests/l1/docs.rs",
                "fn repo_root() -> std::path::PathBuf { todo!() }\n#[test]\nfn wording_holds() {\n    let text = std::fs::read_to_string(repo_root().join(\"docs/guide.md\"));\n}\n",
            ),
        ],
        &["docs/guide.md"],
    );
    assert_eq!(
        result,
        vec![found("docs/guide.md", Some("binary_id(pkg::l1) & test(=docs::wording_holds)"), false)]
    );
}

#[test]
fn a_literal_in_a_helper_names_its_binary() {
    let result = references(
        &[
            ("pkg/lib/src/lib.rs", ""),
            ("pkg/lib/tests/l1/main.rs", "mod docs;\nmod render;\n"),
            (
                "pkg/lib/tests/l1/docs.rs",
                "const PAGES: &[&str] = &[\"pkg/docs/guide.md\"];\npub fn read(page: &str) -> String {\n    std::fs::read_to_string(biscuit_test_harness::manifest_dir!().join(page)).unwrap()\n}\n",
            ),
            (
                "pkg/lib/tests/l1/render.rs",
                "#[test]\nfn renders() { let _ = crate::docs::read(\"x\"); }\n",
            ),
        ],
        &["pkg/docs/guide.md"],
    );
    assert_eq!(result, vec![found("pkg/docs/guide.md", Some("binary_id(pkg::l1)"), false)]);
}

#[test]
fn a_helper_in_a_binary_with_no_tests_is_not_a_unit() {
    let result = references(
        &[
            ("pkg/lib/src/lib.rs", ""),
            ("pkg/lib/tests/l1/main.rs", "mod docs;\n"),
            (
                "pkg/lib/tests/l1/docs.rs",
                "pub fn read() -> std::path::PathBuf {\n    biscuit_test_harness::manifest_dir!().join(\"docs/guide.md\")\n}\n",
            ),
        ],
        &["pkg/lib/docs/guide.md"],
    );
    assert_eq!(result, vec![found("pkg/lib/docs/guide.md", None, false)]);
}

#[test]
fn a_unit_test_module_declared_under_cfg_test_is_test_code() {
    let result = references(
        &[
            ("pkg/lib/src/lib.rs", "pub mod render;\n"),
            ("pkg/lib/src/render.rs", "pub fn go() {}\n#[cfg(test)]\nmod tests;\n"),
            (
                "pkg/lib/src/render/tests.rs",
                "#[test]\nfn fixture_parses() {\n    let _ = include_str!(\"../../fixtures/page.md\");\n}\n",
            ),
        ],
        &["pkg/lib/fixtures/page.md"],
    );
    assert_eq!(
        result,
        vec![found(
            "pkg/lib/fixtures/page.md",
            Some("binary_id(pkg) & test(=render::tests::fixture_parses)"),
            false
        )]
    );
}

#[test]
fn an_include_in_shipped_code_is_product_source() {
    let result = references(
        &[(
            "pkg/lib/src/lib.rs",
            "pub const SCHEMA: &str = include_str!(\"../../schemas/base.yaml\");\n",
        )],
        &["pkg/schemas/base.yaml"],
    );
    assert_eq!(result, vec![found("pkg/schemas/base.yaml", None, true)]);
}

#[test]
fn a_path_joined_onto_a_tempdir_is_a_fixture_not_a_read() {
    let result = references(
        &[
            ("pkg/lib/src/lib.rs", ""),
            (
                "pkg/lib/tests/l1/main.rs",
                "fn repo_root() -> std::path::PathBuf { todo!() }\n#[test]\nfn writes_a_fixture() {\n    let dir = tempfile::tempdir().unwrap();\n    std::fs::write(dir.path().join(\".claude/skills/pkg/SKILL.md\"), \"x\");\n    let _ = repo_root();\n}\n",
            ),
        ],
        &[".claude/skills/pkg/SKILL.md"],
    );
    assert!(result.is_empty(), "{result:?}");
}

#[test]
fn mock_data_in_a_file_that_never_reads_a_root_is_not_a_read() {
    let result = references(
        &[
            ("pkg/lib/src/lib.rs", ""),
            (
                "pkg/lib/tests/l1/main.rs",
                "#[test]\nfn classifies() {\n    assert!(classify(\".github/workflows/ci.yml\"));\n}\n",
            ),
        ],
        &[".github/workflows/ci.yml"],
    );
    assert!(result.is_empty(), "{result:?}");
}

#[test]
fn a_bare_file_name_counts_only_when_joined_onto_a_root() {
    let result = references(
        &[
            ("pkg/lib/src/lib.rs", ""),
            (
                "pkg/lib/tests/l1/main.rs",
                "#[test]\nfn bare() {\n    let _ = std::path::Path::new(\"README.md\");\n}\n",
            ),
        ],
        &["README.md", "pkg/lib/README.md"],
    );
    assert!(result.is_empty(), "{result:?}");
}

#[test]
fn parent_steps_resolve_against_the_manifest() {
    let result = references(
        &[
            ("pkg/lib/src/lib.rs", ""),
            (
                "pkg/lib/tests/l1/main.rs",
                "#[test]\nfn recipe() {\n    let justfile = biscuit_test_harness::manifest_dir!()\n        .parent()\n        .expect(\"area\")\n        .join(\"justfile\");\n}\n",
            ),
        ],
        &["justfile", "pkg/justfile", "pkg/lib/justfile"],
    );
    assert_eq!(result, vec![found("pkg/justfile", Some("binary_id(pkg::l1) & test(=recipe)"), false)]);
}

#[test]
fn a_rooted_directory_walk_reads_every_file_under_it() {
    let result = references(
        &[
            ("pkg/lib/src/lib.rs", ""),
            (
                "pkg/lib/tests/l1/main.rs",
                "#[test]\nfn every_spec_parses() {\n    let root = biscuit_test_harness::manifest_dir!().join(\"..\");\n    walk(root.join(\"features\"));\n}\n",
            ),
        ],
        &["pkg/features/2026-01-01-x/spec.md"],
    );
    assert_eq!(
        result,
        vec![found(
            "pkg/features/2026-01-01-x/spec.md",
            Some("binary_id(pkg::l1) & test(=every_spec_parses)"),
            false
        )]
    );
}

const OUTSIDE_L1: &[(&str, &str)] = &[
    ("pkg/lib/src/lib.rs", ""),
    (
        "pkg/lib/tests/l1/main.rs",
        "fn repo_root() -> std::path::PathBuf { todo!() }\n#[test]\nfn level2_renders() {\n    let _ = repo_root().join(\"docs/guide.md\");\n}\n#[test]\nfn slow_renders() {\n    let _ = repo_root().join(\"docs/guide.md\");\n}\n",
    ),
];

#[test]
fn a_test_outside_the_l1_tier_is_not_a_unit() {
    assert_eq!(
        references(OUTSIDE_L1, &["docs/guide.md"]),
        vec![found("docs/guide.md", None, false), found("docs/guide.md", None, false)]
    );
}

#[test]
fn tests_named_slow_are_units_where_the_package_keeps_them_in_l1() {
    let files = [
        ("pkg/lib/src/lib.rs", ""),
        (
            "pkg/lib/tests/l1/main.rs",
            "fn repo_root() -> std::path::PathBuf { todo!() }\n#[test]\nfn slow_renders() {\n    let _ = repo_root().join(\"docs/guide.md\");\n}\n",
        ),
    ];
    let result = references_with(
        &files,
        &["docs/guide.md"],
        Index {
            include_slow: &["pkg"],
            ..Index::default()
        },
    );
    assert_eq!(
        result,
        vec![found("docs/guide.md", Some("binary_id(pkg::l1) & test(=slow_renders)"), false)]
    );
}

#[test]
fn a_module_file_declared_inside_an_inline_module_is_walked() {
    let result = references(
        &[
            ("pkg/lib/src/lib.rs", "#[cfg(test)]\nmod tests {\n    mod golden;\n}\n"),
            (
                "pkg/lib/src/tests/golden.rs",
                "#[test]\nfn matches() {\n    let _ = biscuit_test_harness::manifest_dir!().join(\"golden/out.txt\");\n}\n",
            ),
        ],
        &["pkg/lib/golden/out.txt"],
    );
    assert_eq!(
        result,
        vec![found(
            "pkg/lib/golden/out.txt",
            Some("binary_id(pkg) & test(=tests::golden::matches)"),
            false
        )]
    );
}

#[test]
fn a_file_no_target_reaches_is_not_scanned() {
    let result = references(
        &[
            ("pkg/lib/src/lib.rs", ""),
            (
                "pkg/lib/src/orphan.rs",
                "#[test]\nfn t() { let _ = include_str!(\"x.md\"); }\n",
            ),
        ],
        &["pkg/lib/src/x.md"],
    );
    assert!(result.is_empty(), "{result:?}");
}

const MIXED_TIER: &[(&str, &str)] = &[
    ("pkg/lib/src/lib.rs", ""),
    (
        "pkg/lib/tests/level2/main.rs",
        "fn repo_root() -> std::path::PathBuf { todo!() }\nmod captured;\nmod level2_render;\nmod render;\n",
    ),
    (
        "pkg/lib/tests/level2/captured.rs",
        "#[test]\nfn reads_the_guide() {\n    let _ = crate::repo_root().join(\"docs/guide.md\");\n}\n#[test]\nfn level2_reads_the_guide() {\n    let _ = crate::repo_root().join(\"docs/guide.md\");\n}\n",
    ),
    (
        "pkg/lib/tests/level2/level2_render.rs",
        "#[test]\nfn paints() {\n    let _ = crate::repo_root().join(\"docs/guide.md\");\n}\n",
    ),
    (
        "pkg/lib/tests/level2/render.rs",
        "fn guide() -> String {\n    std::fs::read_to_string(crate::repo_root().join(\"docs/guide.md\")).unwrap()\n}\n#[test]\nfn level2_paints_the_guide() { let _ = guide(); }\n",
    ),
];

fn level2() -> Index<'static> {
    Index {
        targets: Some(LEVEL2),
        ..Index::default()
    }
}

#[test]
fn an_l1_test_in_a_level2_binary_is_a_unit() {
    let result = references_with(MIXED_TIER, &["docs/guide.md"], level2());
    assert!(result.contains(&found(
        "docs/guide.md",
        Some("binary_id(pkg::level2) & test(=captured::reads_the_guide)"),
        false
    )));
}

#[test]
fn tests_at_level2_in_a_mixed_tier_binary_are_still_not_units() {
    let mut result = references_with(MIXED_TIER, &["docs/guide.md"], level2());
    result.sort_by_key(|entry| entry.1.clone().unwrap_or_default());
    assert_eq!(
        result,
        vec![
            found("docs/guide.md", None, false),
            found("docs/guide.md", None, false),
            found("docs/guide.md", Some("binary_id(pkg::level2)"), false),
            found(
                "docs/guide.md",
                Some("binary_id(pkg::level2) & test(=captured::reads_the_guide)"),
                false
            ),
        ]
    );
}

#[test]
fn a_helper_whose_module_is_all_level2_still_covers_its_l1_callers() {
    let files = [
        ("pkg/lib/src/lib.rs", ""),
        (
            "pkg/lib/tests/level2/main.rs",
            "fn repo_root() -> std::path::PathBuf { todo!() }\nmod captured;\nmod render;\n",
        ),
        (
            "pkg/lib/tests/level2/render.rs",
            "pub fn guide() -> String {\n    std::fs::read_to_string(crate::repo_root().join(\"docs/guide.md\")).unwrap()\n}\n#[test]\nfn level2_uses_guide() { let _ = guide(); }\n",
        ),
        (
            "pkg/lib/tests/level2/captured.rs",
            "#[test]\nfn uses_guide() { let _ = crate::render::guide(); }\n",
        ),
    ];
    assert_eq!(
        references_with(&files, &["docs/guide.md"], level2()),
        vec![found("docs/guide.md", Some("binary_id(pkg::level2)"), false)]
    );
}

#[test]
fn a_crate_root_helper_of_a_mixed_tier_binary_names_the_binary() {
    let mut files: Vec<(&str, &str)> = MIXED_TIER.to_vec();
    files[1].1 = "fn repo_root() -> std::path::PathBuf { todo!() }\nfn guide() -> std::path::PathBuf { repo_root().join(\"docs/other.md\") }\nmod captured;\nmod level2_render;\n";
    assert_eq!(
        references_with(&files, &["docs/other.md"], level2()),
        vec![found("docs/other.md", Some("binary_id(pkg::level2)"), false)]
    );
}

#[test]
fn a_crate_root_helper_of_an_all_level2_binary_is_not_a_unit() {
    let files = [
        ("pkg/lib/src/lib.rs", ""),
        (
            "pkg/lib/tests/level2/main.rs",
            "fn repo_root() -> std::path::PathBuf { todo!() }\nfn guide() -> std::path::PathBuf { repo_root().join(\"docs/other.md\") }\nmod level2_render;\n#[path = \"../common/mod.rs\"]\nmod common;\n",
        ),
        ("pkg/lib/tests/level2/level2_render.rs", "#[test]\nfn paints() {}\n"),
        (
            "pkg/lib/tests/common/mod.rs",
            "pub fn guide() -> std::path::PathBuf { crate::repo_root().join(\"docs/other.md\") }\n",
        ),
    ];
    assert_eq!(
        references_with(&files, &["docs/other.md"], level2()),
        vec![found("docs/other.md", None, false), found("docs/other.md", None, false)]
    );
}

const CAPTURED_UNIT: &str = "binary_id(pkg::level2) & test(=captured::reads_the_guide)";

fn captured(ci: Option<Json>, feature_table: Option<Json>) -> Vec<String> {
    let captured = "#[test]\nfn reads_the_guide() {\n    let _ = biscuit_test_harness::manifest_dir!().join(\"docs/guide.md\");\n}\n#[test]\nfn level2_reads_the_guide() {\n    let _ = biscuit_test_harness::manifest_dir!().join(\"docs/guide.md\");\n}\n";
    let files = [
        ("pkg/lib/src/lib.rs", ""),
        ("pkg/lib/tests/level2/main.rs", "mod captured;\n"),
        ("pkg/lib/tests/level2/captured.rs", captured),
    ];
    let result = references_with(
        &files,
        &["pkg/lib/docs/guide.md"],
        Index {
            targets: Some(LEVEL2),
            ci,
            feature_table,
            required_features: &[("level2", &["terminal-tests"])],
            ..Index::default()
        },
    );
    result
        .into_iter()
        .filter_map(|(_, unit, _)| unit)
        .collect::<BTreeSet<String>>()
        .into_iter()
        .collect()
}

#[test]
fn a_target_whose_required_features_ci_enables_is_a_unit() {
    let expected = vec![CAPTURED_UNIT.to_owned()];
    assert_eq!(captured(Some(json(r#"{"tests": {"features": ["terminal-tests"]}}"#)), None), expected);
    assert_eq!(captured(Some(json(r#"{"tests": {"all-features": true}}"#)), None), expected);
    assert_eq!(
        captured(None, Some(json(r#"{"default": ["tests"], "tests": ["terminal-tests"]}"#))),
        expected
    );
}

#[test]
fn a_target_whose_required_features_ci_leaves_off_is_not_a_unit() {
    assert!(captured(None, None).is_empty());
    assert!(captured(Some(json(r#"{"tests": {"features": ["image"]}}"#)), None).is_empty());
    assert!(
        captured(
            Some(json(r#"{"tests": {"features": ["image"]}}"#)),
            Some(json(r#"{"image": ["dep:png", "viewer?/terminal-tests"]}"#)),
        )
        .is_empty()
    );
}

#[test]
fn an_embed_in_a_target_ci_does_not_build_is_still_product() {
    let result = references_with(
        &[
            ("pkg/lib/src/lib.rs", ""),
            (
                "pkg/lib/src/bin/tool.rs",
                "const S: &str = include_str!(\"../../schema.yaml\");\n",
            ),
        ],
        &["pkg/lib/schema.yaml"],
        Index {
            targets: Some(&[("lib", "pkg", "src/lib.rs"), ("bin", "tool", "src/bin/tool.rs")]),
            required_features: &[("tool", &["tools"])],
            ..Index::default()
        },
    );
    assert_eq!(result, vec![found("pkg/lib/schema.yaml", None, true)]);
}

#[test]
fn crlf_text_reads_with_universal_newlines() {
    let result = references(
        &[
            ("pkg/lib/src/lib.rs", ""),
            (
                "pkg/lib/tests/l1/main.rs",
                "fn repo_root() -> std::path::PathBuf { todo!() }\r\n#[test]\r\nfn reads() {\r\n    let _ = repo_root().join(\"docs/guide.md\");\r\n}\r\n",
            ),
        ],
        &["docs/guide.md"],
    );
    assert_eq!(result, vec![found("docs/guide.md", Some("binary_id(pkg::l1) & test(=reads)"), false)]);
}

#[test]
fn a_scan_line_is_one_based() {
    let tree = Tree::new(&[(
        "pkg/lib/src/lib.rs",
        "\n\npub const S: &str = include_str!(\"../x.yaml\");\n",
    )]);
    let targets = index_targets(&Index::default());
    let found = scan::scan(&targets, &worktree_reader(&tree), &strings(&["pkg/lib/x.yaml"]), &BTreeSet::new())
        .expect("scanned");
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].line, 3);
    assert_eq!(found[0].source, "pkg/lib/src/lib.rs");
    assert!(found[0].embedded);
}

#[test]
fn an_empty_candidate_set_reads_nothing() {
    let tree = Tree::new(&[("pkg/lib/src/lib.rs", "")]);
    let targets = index_targets(&Index::default());
    let found = scan::scan(&targets, &worktree_reader(&tree), &strings(&["", "../x"]), &BTreeSet::new())
        .expect("scanned");
    assert!(found.is_empty());
    assert!(tree.reads.borrow().is_empty());
}

// ---------------------------------------------------------------------------
// l1_features / targets_from_metadata robustness
// ---------------------------------------------------------------------------

fn features_of(record: &str) -> Result<Option<BTreeSet<String>>> {
    let package = json(record);
    l1_features(package.as_object().expect("an object"))
}

#[test]
fn l1_features_reads_absent_and_null_tables_as_empty() {
    let default_only = Some(BTreeSet::from(["default".to_owned()]));
    assert_eq!(features_of(r#"{}"#).expect("ok"), default_only);
    assert_eq!(features_of(r#"{"metadata": null, "features": null}"#).expect("ok"), default_only);
    assert_eq!(features_of(r#"{"metadata": {}}"#).expect("ok"), default_only);
    assert_eq!(features_of(r#"{"metadata": {"ci": {"tests": {}}}}"#).expect("ok"), default_only);
}

#[test]
fn l1_features_refuses_wrong_shapes() {
    assert!(runtime(features_of(r#"{"metadata": 3}"#)).contains("package.metadata"));
    assert!(runtime(features_of(r#"{"metadata": {"ci": {"tests": {"features": "x"}}}}"#)).contains("features"));
    assert!(runtime(features_of(r#"{"metadata": {"ci": {"tests": {"features": [1]}}}}"#)).contains("features"));
}

#[test]
fn l1_features_closes_over_the_feature_table() {
    let enabled = features_of(
        r#"{"metadata": {"ci": {"tests": {"features": ["a"]}}},
            "features": {"default": ["b"], "a": ["dep:x", "c/d", "e?/f"], "c": ["g"]}}"#,
    )
    .expect("ok")
    .expect("a set");
    assert_eq!(
        enabled,
        ["a", "b", "c", "default", "g"].iter().map(|name| (*name).to_owned()).collect()
    );
    assert_eq!(features_of(r#"{"metadata": {"ci": {"tests": {"all-features": true}}}}"#).expect("ok"), None);
}

#[test]
fn targets_skip_benches_examples_and_roots_outside_the_checkout() {
    let record = json(
        r#"{"name": "pkg", "manifest_path": "/repo/pkg/Cargo.toml", "targets": [
            {"kind": ["cdylib"], "name": "pkg", "src_path": "/repo/pkg/src/lib.rs"},
            {"kind": ["bench"], "name": "b", "src_path": "/repo/pkg/benches/b.rs"},
            {"kind": ["example"], "name": "e", "src_path": "/repo/pkg/examples/e.rs"},
            {"kind": ["test"], "name": "t", "src_path": "/elsewhere/t.rs"},
            {"kind": ["bin"], "name": "tool", "src_path": "C:\\repo\\pkg\\src\\main.rs"}
        ]}"#,
    );
    let targets = targets_from_metadata([record.as_object().expect("an object")], "/repo/").expect("targets");
    assert_eq!(targets.len(), 1);
    assert_eq!(targets[0].kind, "lib");
    assert_eq!(targets[0].root, "pkg/src/lib.rs");
    assert_eq!(targets[0].manifest_dir, "pkg");
    assert_eq!(targets[0].binary_id(), "pkg");
    let windows = targets_from_metadata([record.as_object().expect("an object")], "C:\\repo").expect("targets");
    assert_eq!(windows.len(), 1, "backslashes read as separators");
    assert_eq!((windows[0].kind.as_str(), windows[0].root.as_str()), ("bin", "pkg/src/main.rs"));
    assert_eq!(windows[0].binary_id(), "pkg::bin/tool");
}

#[test]
fn targets_refuse_a_package_without_a_name() {
    let record = json(r#"{"manifest_path": "/repo/pkg/Cargo.toml", "targets": []}"#);
    assert!(runtime(targets_from_metadata([record.as_object().expect("an object")], "/repo")).contains("name"));
}

// ---------------------------------------------------------------------------
// TranscludedPathTests and transcluding documents
// ---------------------------------------------------------------------------

#[test]
fn each_spelling_resolves_and_expressions_are_skipped() {
    let text = "::file \"../_quoted.md\"\n    ::file ./_bare.md actor={{actor}}\n::file @docs/anchored.md\n::file {{lessons_learned}}\n::filed not-a-directive.md\nprose mentioning ::file inline.md\n";
    assert_eq!(
        transcluded("prompts/_impl/entry.md", text),
        ["docs/anchored.md", "prompts/_impl/_bare.md", "prompts/_quoted.md"]
            .iter()
            .map(|path| (*path).to_owned())
            .collect()
    );
}

#[test]
fn a_target_climbing_out_of_the_repository_is_dropped() {
    assert!(transcluded("entry.md", "::file ../outside.md\n").is_empty());
}

#[test]
fn transclusion_reaches_through_documents() {
    let tree = Tree::new(&[
        ("guides/entry.md", "::file \"./_middle.md\"\n::file {{lessons}}\n"),
        ("guides/_middle.md", "  ::file ../guides/_leaf.md exclude=\"## Notes\"\n"),
        ("guides/_leaf.md", "leaf\n"),
        ("guides/_orphan.md", "orphan\n"),
    ]);
    let documents = markdown_documents(&tree, &strings(&["guides/_leaf.md"])).expect("documents");
    assert_eq!(
        documents,
        strings(&["guides/_leaf.md", "guides/_middle.md", "guides/_orphan.md", "guides/entry.md"])
    );
    let reached =
        scan::transcluding_documents(&strings(&["guides/_leaf.md"]), &documents, &worktree_reader(&tree)).expect("reached");
    let expected: BTreeMap<String, BTreeSet<String>> = [
        ("guides/_middle.md".to_owned(), BTreeSet::from(["guides/_leaf.md".to_owned()])),
        ("guides/entry.md".to_owned(), BTreeSet::from(["guides/_leaf.md".to_owned()])),
    ]
    .into_iter()
    .collect();
    assert_eq!(reached, expected);
}

#[test]
fn markdown_documents_walk_each_top_level_directory_depth_first() {
    let tree = Tree::new(&[
        ("docs/b.md", ""),
        ("docs/a/z.md", ""),
        ("docs/a/notes.txt", ""),
        ("docs/target/skip.md", ""),
        ("docs/node_modules/skip.md", ""),
        ("docs/c/y.md", ""),
        ("other/x.md", ""),
        ("root.md", ""),
    ]);
    assert_eq!(
        markdown_documents(&tree, &strings(&["docs/a/z.md", "root.md", "docs/c/y.md"])).expect("documents"),
        strings(&["docs/b.md", "docs/a/z.md", "docs/c/y.md"])
    );
    assert!(markdown_documents(&tree, &strings(&["missing/x.md"])).expect("documents").is_empty());
}

// ---------------------------------------------------------------------------
// test_input_references and SourceInputSelectionTests (inputs part)
// ---------------------------------------------------------------------------

const READS_TOOL: &str = "fn repo_root() -> std::path::PathBuf { todo!() }\n#[test]\nfn tool_contract_holds() {\n    let _ = repo_root().join(\"scripts/tool.sh\");\n}\n";

fn source_input_tree() -> Tree {
    Tree::new(&[
        ("scripts/src/lib.rs", ""),
        ("scripts/tool.sh", "#!/usr/bin/env bash\n"),
        ("scripts/other.sh", "#!/usr/bin/env bash\n"),
        ("reader/lib/src/lib.rs", ""),
        ("reader/lib/tests/host.rs", READS_TOOL),
        ("bystander/lib/src/lib.rs", ""),
        ("bystander/lib/tests/names.rs", READS_TOOL),
    ])
}

fn source_input_packages() -> Vec<Object> {
    vec![
        rust_package("owner", "scripts", &[("lib", "owner", "src/lib.rs")], None),
        rust_package(
            "reader",
            "reader/lib",
            &[("lib", "reader", "src/lib.rs"), ("test", "host", "tests/host.rs")],
            None,
        ),
        rust_package(
            "bystander",
            "bystander/lib",
            &[("lib", "bystander", "src/lib.rs"), ("test", "names", "tests/names.rs")],
            None,
        ),
    ]
}

fn source_input_units(changed: &[&str], declared: &[&str]) -> Vec<(String, String, Option<String>)> {
    let tree = source_input_tree();
    let packages = source_input_packages();
    let policy = obj! {
        "owner" => Object::new(),
        "reader" => obj! { "source_inputs" => ci_planner::doc::strings(declared.iter()) },
        "bystander" => Object::new(),
    };
    let source_inputs = declared_source_inputs(&policy).expect("declared");
    test_input_references(
        &strings(changed),
        &tree,
        &ids(&packages),
        &worktree_reader(&tree),
        &BTreeSet::new(),
        &source_inputs,
        None,
        &RecipeChanges::default(),
    )
    .expect("references")
    .into_iter()
    .map(|reference| (reference.path, reference.package, reference.unit.as_ref().map(earlier_filter)))
    .collect()
}

#[test]
fn a_declared_script_is_a_test_input_of_its_declarer_alone() {
    assert_eq!(
        source_input_units(&["scripts/tool.sh"], &["scripts/tool.sh"]),
        vec![(
            "scripts/tool.sh".to_owned(),
            "reader".to_owned(),
            Some("binary_id(reader::host) & test(=tool_contract_holds)".to_owned())
        )]
    );
}

#[test]
fn an_undeclared_script_is_no_test_input() {
    assert!(source_input_units(&["scripts/tool.sh"], &[]).is_empty());
}

#[test]
fn a_script_the_declarer_does_not_name_is_no_test_input() {
    assert!(source_input_units(&["scripts/other.sh"], &["scripts/tool.sh"]).is_empty());
}

#[test]
fn declared_source_inputs_maps_paths_to_declarers() {
    let policy = obj! {
        "a" => obj! { "source_inputs" => ci_planner::doc::strings(["x.sh", "y.sh"]) },
        "b" => obj! { "source_inputs" => ci_planner::doc::strings(["x.sh"]) },
        "c" => Object::new(),
    };
    let declared = declared_source_inputs(&policy).expect("declared");
    assert_eq!(declared["x.sh"], BTreeSet::from(["a".to_owned(), "b".to_owned()]));
    assert_eq!(declared["y.sh"], BTreeSet::from(["a".to_owned()]));
    assert_eq!(declared.len(), 2);
}

#[test]
fn declared_source_inputs_refuses_wrong_shapes() {
    for record in [
        obj! { "source_inputs" => Json::Null },
        obj! { "source_inputs" => "x.sh" },
        obj! { "source_inputs" => Json::Array(vec![Json::from(1u64)]) },
    ] {
        let policy = obj! { "a" => record };
        assert!(runtime(declared_source_inputs(&policy)).contains("source_inputs"));
    }
    assert!(runtime(declared_source_inputs(&obj! { "a" => 1u64 })).contains("object"));
    assert!(
        declared_source_inputs(&obj! { "a" => obj! { "source_inputs" => Json::Array(Vec::new()) } })
            .expect("declared")
            .is_empty()
    );
}

#[test]
fn a_test_reading_a_transcluding_document_reads_its_fragments() {
    let tree = Tree::new(&[
        ("reader/lib/src/lib.rs", ""),
        (
            "reader/lib/tests/l1/main.rs",
            "fn repo_root() -> std::path::PathBuf { todo!() }\n#[test]\nfn entry_composes() {\n    let _ = repo_root().join(\"guides/entry.md\");\n}\n",
        ),
        ("guides/entry.md", "::file \"./_middle.md\"\n"),
        ("guides/_middle.md", "::file ./_leaf.md\n"),
        ("guides/_leaf.md", "leaf\n"),
        ("prompts/plan.md", "x\n"),
    ]);
    let packages = vec![rust_package(
        "reader",
        "reader/lib",
        &[("lib", "reader", "src/lib.rs"), ("test", "l1", "tests/l1/main.rs")],
        None,
    )];
    let references = test_input_references(
        &strings(&["guides/_leaf.md", "prompts/plan.md", "reader/lib/src/lib.rs"]),
        &tree,
        &ids(&packages),
        &worktree_reader(&tree),
        &BTreeSet::new(),
        &BTreeMap::new(),
        None,
        &RecipeChanges::default(),
    )
    .expect("references");
    let found: Vec<(String, Option<String>)> =
        references.into_iter().map(|reference| (reference.path, reference.unit.as_ref().map(earlier_filter))).collect();
    assert_eq!(
        found,
        vec![(
            "guides/_leaf.md".to_owned(),
            Some("binary_id(reader::l1) & test(=entry_composes)".to_owned())
        )]
    );
}

#[test]
fn nothing_is_read_when_no_path_is_a_candidate() {
    let tree = source_input_tree();
    let packages = source_input_packages();
    let references = test_input_references(
        &strings(&["prompts/x.md", "darkmatter/prompts/y.md", "reader/lib/src/lib.rs", " "]),
        &tree,
        &ids(&packages),
        &worktree_reader(&tree),
        &BTreeSet::new(),
        &BTreeMap::new(),
        None,
        &RecipeChanges::default(),
    )
    .expect("references");
    assert!(references.is_empty());
    assert!(tree.reads.borrow().is_empty());
}

// ---------------------------------------------------------------------------
// package_has_tests
// ---------------------------------------------------------------------------

#[test]
fn a_test_marker_or_a_tests_file_counts_as_tests() {
    let package = package("pkg", "pkg/Cargo.toml", None);
    for (path, text) in [
        ("pkg/src/lib.rs", "#[tokio::test]\nasync fn t() {}\n"),
        ("pkg/src/lib.rs", "proptest! { }\n"),
        ("pkg/src/deep/mod.rs", "#[ rstest ]\nfn t() {}\n"),
        ("pkg/tests/anything.rs", ""),
    ] {
        let tree = Tree::new(&[("pkg/Cargo.toml", ""), (path, text)]);
        assert!(package_has_tests(&tree, &package).expect("walked"), "{path}");
    }
}

#[test]
fn a_package_without_markers_has_no_tests() {
    let package = package("pkg", "pkg/Cargo.toml", None);
    let tree = Tree::new(&[
        ("pkg/Cargo.toml", "[package]\n"),
        ("pkg/src/main.rs", "fn main() { let test = 1; }\n"),
        ("pkg/target/debug/x.rs", "#[test]\nfn t() {}\n"),
        ("pkg/README.md", "#[test]\n"),
    ]);
    assert!(!package_has_tests(&tree, &package).expect("walked"));
}

#[test]
fn package_has_tests_stops_at_the_first_test() {
    let package = package("pkg", "pkg/Cargo.toml", None);
    let tree = Tree::new(&[
        ("pkg/a.rs", "#[test]\nfn t() {}\n"),
        ("pkg/src/b.rs", ""),
    ]);
    assert!(package_has_tests(&tree, &package).expect("walked"));
    assert_eq!(*tree.reads.borrow(), strings(&["pkg/a.rs"]));
}

// ---------------------------------------------------------------------------
// committed_reader
// ---------------------------------------------------------------------------

/// Answers `git cat-file --batch` from a map of `<commit>:<path>` to
/// `(type, bytes)`, and logs each request.
struct Batch {
    objects: BTreeMap<String, (&'static str, Vec<u8>)>,
    requests: RefCell<Vec<String>>,
}

impl Tools for Batch {
    fn cargo_metadata(&self, _root: &Path) -> Result<Output> {
        unreachable!("not consulted")
    }

    fn git_name_status(&self, _root: &Path, _base: &str, _head: &str) -> Result<Output> {
        unreachable!("not consulted")
    }

    fn git(&self, _root: &Path, args: &[&str], stdin: &[u8]) -> Result<Output> {
        assert_eq!(args, ["cat-file", "--batch"]);
        let request = String::from_utf8(stdin.to_vec()).expect("text");
        self.requests.borrow_mut().push(request.clone());
        let mut stdout = Vec::new();
        for line in request.lines() {
            match self.objects.get(line) {
                Some((kind, bytes)) => {
                    stdout.extend_from_slice(format!("{:040} {kind} {}\n", 0, bytes.len()).as_bytes());
                    stdout.extend_from_slice(bytes);
                    stdout.push(b'\n');
                }
                None => stdout.extend_from_slice(format!("{line} missing\n").as_bytes()),
            }
        }
        Ok(Output {
            status: 0,
            stdout,
            stderr: Vec::new(),
        })
    }

    fn run(&self, _root: &Path, _program: &str, _args: &[String]) -> Result<Output> {
        unreachable!("not consulted")
    }

    fn env(&self, _name: &str) -> Option<String> {
        None
    }
}

const COMMIT: &str = "0123456789abcdef0123456789abcdef01234567";

fn batch() -> Batch {
    let object = |path: &str, kind, bytes: &[u8]| (format!("{COMMIT}:{path}"), (kind, bytes.to_vec()));
    Batch {
        objects: [
            object("a/lib.rs", "blob", b"mod x;\r\n"),
            object("docs/guide.md", "blob", b"# Guide\n"),
            object("bad.rs", "blob", b"\xff\xfe"),
            object("link.md", "tree", b""),
            object("Cargo.toml", "blob", b"[package]\n"),
        ]
        .into_iter()
        .collect(),
        requests: RefCell::new(Vec::new()),
    }
}

fn tracked(paths: &[&str]) -> BTreeSet<String> {
    paths.iter().map(|path| (*path).to_owned()).collect()
}

#[test]
fn a_committed_reader_reads_text_blobs_in_one_batch() {
    let tools = batch();
    let reader = committed_reader(
        &tools,
        Path::new("/repo"),
        COMMIT,
        tracked(&["a/lib.rs", "docs/guide.md", "bad.rs", "link.md", "Cargo.toml"]),
    );
    assert_eq!(reader.read("a/lib.rs").expect("read"), Some("mod x;\r\n".to_owned()));
    assert_eq!(reader.read("docs/guide.md").expect("read"), Some("# Guide\n".to_owned()));
    assert_eq!(reader.read("bad.rs").expect("read"), None, "not UTF-8 reads as absent");
    assert_eq!(reader.read("link.md").expect("read"), None, "not a blob reads as absent");
    assert_eq!(tools.requests.borrow().len(), 1, "one batch for every .rs and .md");
    assert_eq!(reader.read("Cargo.toml").expect("read"), Some("[package]\n".to_owned()));
    assert_eq!(tools.requests.borrow().len(), 2, "another suffix is asked for alone");
}

#[test]
fn an_untracked_path_reads_as_absent_without_git() {
    let tools = batch();
    let reader = committed_reader(&tools, Path::new("/repo"), COMMIT, tracked(&["a/lib.rs"]));
    assert_eq!(reader.read("untracked.rs").expect("read"), None);
    assert_eq!(reader.read("a\nb.rs").expect("read"), None);
    assert!(tools.requests.borrow().is_empty());
}

#[test]
fn a_tracked_path_git_cannot_read_is_an_error() {
    let tools = batch();
    let reader = committed_reader(&tools, Path::new("/repo"), COMMIT, tracked(&["gone.rs"]));
    assert_eq!(
        runtime(reader.read("gone.rs")),
        "git cat-file cannot read tracked 'gone.rs' at 012345678"
    );
}

// ---------------------------------------------------------------------------
// The reference corpus: pr-docs-hook's recorded inputs
// ---------------------------------------------------------------------------

/// A checkout rebuilt from a corpus case's `inputs`: a read, listing, or stat
/// the case did not record is refused, as the corpus replay refuses it.
struct Corpus {
    root: PathBuf,
    blobs: PathBuf,
    /// Each blob already read, by digest. Most recorded paths share a blob,
    /// and on Windows every file open is scanned by antivirus software.
    loaded: RefCell<BTreeMap<String, Vec<u8>>>,
    files: BTreeMap<String, String>,
    listings: BTreeMap<String, Vec<Entry>>,
    stats: BTreeMap<String, String>,
}

impl Corpus {
    fn refuse(&self, what: &str, path: &str) -> PlanError {
        PlanError::runtime(format!("the case did not record a {what} of {path}"))
    }
}

impl Workspace for Corpus {
    fn root(&self) -> &Path {
        &self.root
    }

    fn read(&self, path: &str) -> Result<Option<Vec<u8>>> {
        if let Some(digest) = self.files.get(path) {
            if let Some(bytes) = self.loaded.borrow().get(digest) {
                return Ok(Some(bytes.clone()));
            }
            let bytes = std::fs::read(self.blobs.join(digest)).map_err(|error| PlanError::runtime(error.to_string()))?;
            self.loaded.borrow_mut().insert(digest.clone(), bytes.clone());
            return Ok(Some(bytes));
        }
        match self.stats.get(path).map(String::as_str) {
            Some("missing" | "dir") => Ok(None),
            _ => Err(self.refuse("read", path)),
        }
    }

    fn list(&self, path: &str) -> Result<Option<Vec<Entry>>> {
        if let Some(entries) = self.listings.get(path) {
            return Ok(Some(entries.clone()));
        }
        match self.stats.get(path).map(String::as_str) {
            Some("missing" | "file") => Ok(None),
            _ => Err(self.refuse("listing", path)),
        }
    }

    fn kind(&self, path: &str) -> Result<EntryKind> {
        match self.stats.get(path).map(String::as_str) {
            Some("file") => Ok(EntryKind::File),
            Some("dir") => Ok(EntryKind::Dir),
            Some("missing") => Ok(EntryKind::Missing),
            _ => Err(self.refuse("stat", path)),
        }
    }

    fn read_external(&self, _path: &Path) -> Result<Option<Vec<u8>>> {
        Ok(None)
    }
}

fn string_map(object: &Object) -> BTreeMap<String, String> {
    object
        .iter()
        .map(|(key, value)| (key.to_string_lossy(), value.as_str().expect("a string").to_owned()))
        .collect()
}

#[test]
fn the_pr_docs_hook_case_finds_its_narrowed_tests_from_recorded_inputs() {
    let reference = biscuit_test_harness::manifest_dir!().join("../tests/fixtures/reference");
    let case_dir = reference.join("cases/pr-docs-hook");
    let blobs = reference.join("blobs");
    let case = json(&std::fs::read_to_string(case_dir.join("case.json")).expect("case.json"));
    let case = case.as_object().expect("a case");
    let inputs = case.object_of("inputs").expect("inputs");
    let listings = inputs
        .object_of("listings")
        .expect("listings")
        .iter()
        .map(|(path, entries)| {
            let entries = entries
                .as_array()
                .expect("entries")
                .iter()
                .map(|entry| {
                    let pair = entry.as_array().expect("a pair");
                    let kind = match pair[1].as_str() {
                        Some("dir") => EntryKind::Dir,
                        Some("file") => EntryKind::File,
                        Some("missing") => EntryKind::Missing,
                        _ => EntryKind::Other,
                    };
                    Entry {
                        name: pair[0].as_str().expect("a name").to_owned(),
                        kind,
                        link: false,
                    }
                })
                .collect();
            (path.to_string_lossy(), entries)
        })
        .collect();
    let workspace = Corpus {
        root: PathBuf::from("/corpus"),
        blobs: blobs.clone(),
        loaded: RefCell::default(),
        files: string_map(inputs.object_of("files").expect("files")),
        listings,
        stats: string_map(inputs.object_of("stats").expect("stats")),
    };

    let tape = case
        .array_of("tapes")
        .expect("tapes")
        .iter()
        .filter_map(Json::as_object)
        .find(|tape| tape.array_of("argv").and_then(|argv| argv.get(1)).and_then(Json::as_str) == Some("metadata"))
        .expect("a cargo metadata tape");
    let metadata_text = std::fs::read_to_string(blobs.join(tape.str_of("stdout").expect("a digest")))
        .expect("metadata")
        .replace("{root}", "/corpus");
    let metadata = json(&metadata_text);
    let metadata = metadata.as_object().expect("metadata");
    let members: BTreeSet<String> = metadata.strings_of("workspace_members").expect("members").into_iter().collect();
    let packages: Vec<Object> = metadata
        .array_of("packages")
        .expect("packages")
        .iter()
        .filter_map(Json::as_object)
        .filter(|package| package.str_of("id").is_some_and(|id| members.contains(id)))
        .cloned()
        .collect();
    let tests_of = |package: &Object| {
        package
            .object_of("metadata")
            .and_then(|metadata| metadata.object_of("ci"))
            .and_then(|ci| ci.object_of("tests"))
            .cloned()
    };
    let mut include_slow = BTreeSet::new();
    let mut source_inputs: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for package in &packages {
        let name = package.require_str("name").expect("a name").to_owned();
        if let Some(tests) = tests_of(package) {
            if tests.bool_of("l1-include-slow") == Some(true) {
                include_slow.insert(name.clone());
            }
            for path in tests.strings_of("source-inputs").unwrap_or_default() {
                source_inputs.entry(path).or_default().insert(name.clone());
            }
        }
    }

    let lists = case.object_of("path_lists").expect("path lists");
    let mut changed = lists.strings_of("changed").expect("changed");
    changed.extend(lists.strings_of("renamed_from").expect("renamed_from"));
    // The time limit is the search's: opening the fixture's files takes most of
    // a loaded Windows host's time here.
    for path in workspace.files.keys() {
        workspace.read(path).expect("a recorded file");
    }
    let started = Instant::now();
    let references = test_input_references(
        &changed,
        &workspace,
        &ids(&packages),
        &worktree_reader(&workspace),
        &include_slow,
        &source_inputs,
        None,
        &RecipeChanges::default(),
    )
    .expect("every read is recorded");
    let searched = started.elapsed();
    let units: BTreeSet<String> = references.iter().filter_map(|reference| reference.unit.as_ref().map(earlier_filter)).collect();

    let plan = json(&std::fs::read_to_string(case_dir.join("plan.json")).expect("plan.json"));
    let narrowed: Vec<String> = plan
        .as_object()
        .and_then(|plan| plan.array_of("cells"))
        .expect("cells")
        .iter()
        .filter_map(Json::as_object)
        .filter_map(|cell| cell.str_of("test_filter").map(str::to_owned))
        .collect();
    assert!(!narrowed.is_empty(), "the case narrows at least one cell");
    for filter in &narrowed {
        for clause in filter.split(" | ") {
            let unit = clause
                .strip_prefix('(')
                .and_then(|clause| clause.strip_suffix(')'))
                .expect("a parenthesized unit");
            assert!(units.contains(unit), "{unit} is not among {units:?}");
        }
    }
    assert!(searched.as_secs_f64() < 10.0, "took {searched:?}");
}

/// `os.walk` and `Path.rglob` list a symbolic link to a directory but never
/// descend into it; the real workspace must report the link so both walks
/// stop there too.
#[cfg(unix)]
#[test]
fn walks_do_not_descend_into_a_linked_directory() {
    let checkout = tempfile::tempdir().expect("a temporary checkout");
    let root = checkout.path();
    std::fs::create_dir_all(root.join("docs/real")).expect("a real directory");
    std::fs::write(root.join("docs/real/guide.md"), "# Guide\n").expect("a document");
    std::os::unix::fs::symlink("real", root.join("docs/linked")).expect("a linked directory");
    std::fs::create_dir_all(root.join("pkg/src")).expect("a package");
    std::fs::create_dir_all(root.join("elsewhere")).expect("a link target");
    std::fs::write(root.join("elsewhere/case.rs"), "#[test]\nfn t() {}\n").expect("a test file");
    std::os::unix::fs::symlink("../../elsewhere", root.join("pkg/src/linked")).expect("a linked source directory");
    let workspace = ci_planner::host::FsWorkspace::new(root);

    let documents = markdown_documents(&workspace, &strings(&["docs/x.md"])).expect("a document search");
    assert_eq!(documents, strings(&["docs/real/guide.md"]));

    let manifest = root.join("pkg/Cargo.toml");
    let package = obj! { "name" => "pkg", "manifest_path" => manifest.to_string_lossy().into_owned() };
    assert!(!package_has_tests(&workspace, &package).expect("a test search"));
}
