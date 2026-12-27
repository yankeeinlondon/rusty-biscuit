//! Whole-workspace audits of `[package.metadata.ci]` declarations, ported
//! from the retired Python planner suite's `ArchiveInventoryClosureTests`
//! (the sidecar rule) and the `source-inputs` half of
//! `RealWorkspaceTestInputTests`.
//!
//! The real-workspace tests read the checkout through the planner's own host
//! (`cargo metadata --no-deps --offline`, once per test) because the classes
//! they close are properties of real packages that no synthetic fixture has.
//! Each rule also runs over a small fixture that violates it.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use ci_planner::discovery::{load_metadata, workspace_packages};
use ci_planner::doc::{Json, Object, ObjectExt, key_text, strings};
use ci_planner::host::{FsWorkspace, ProcessTools, Workspace};
use ci_planner::inputs::recipes::{Readers, compare, declared_just_recipes};
use ci_planner::inputs::scan::{l1_tests, targets_from_metadata};
use ci_planner::inputs::{RecipeChanges, declared_source_inputs, test_input_references, worktree_reader};
use ci_planner::obj;
use ci_planner::policy::{ENVIRONMENTS_TABLE, load_environments, missing_tier_sidecars, package_ci_policy};
use ci_planner::tables::{HOSTABLE_L2_SIDECARS, SUITE_OWNER_RECIPES};
use evidence_client::git_inputs::routes::GitTreeView;
use evidence_client::plan_contract::PolicyDate;

/// The real checkout: `ci-planner/lib`'s grandparent, spelled without `..`
/// so it prefixes the absolute target paths `cargo metadata` reports.
fn repo_root() -> PathBuf {
    let manifest = biscuit_test_harness::manifest_dir!();
    manifest
        .parent()
        .and_then(Path::parent)
        .expect("ci-planner/lib sits two levels below the repository root")
        .to_path_buf()
}

/// The real workspace's packages and their CI policy records.
struct RealWorkspace {
    workspace: FsWorkspace,
    packages: Vec<(String, Object)>,
    policy: Object,
}

fn real_workspace() -> RealWorkspace {
    let workspace = FsWorkspace::new(repo_root());
    // Expiry is the planner's own check, not these audits': an early date
    // keeps them from failing on a governed gap's calendar.
    let today = PolicyDate::new(2000, 1, 1).expect("a valid date");
    let environments = load_environments(&workspace, ENVIRONMENTS_TABLE, today).expect("the environment table");
    let runner_labels: BTreeSet<String> =
        environments.iter().filter_map(|environment| environment.str_of("runner").map(str::to_owned)).collect();
    let metadata = load_metadata(&workspace, &ProcessTools).expect("cargo metadata");
    let packages: Vec<(String, Object)> = workspace_packages(&metadata)
        .expect("workspace packages")
        .iter()
        .map(|(id, record)| (id.to_owned(), record.clone()))
        .collect();
    let policy = package_ci_policy(packages.iter().map(|(_, record)| record), &runner_labels, &workspace, today)
        .expect("every package's CI policy");
    RealWorkspace { workspace, packages, policy }
}

fn records(policy: &Object) -> impl Iterator<Item = (String, &Object)> {
    policy
        .iter()
        .map(|(name, record)| (key_text(name), record.as_object().expect("a policy record is an object")))
}

// ---------------------------------------------------------------------------
// Hostable L2 sidecars
// ---------------------------------------------------------------------------

/// Each package whose CI-hostable L2 tier lacks a sidecar, with what it lacks.
fn sidecar_offenders(policy: &Object) -> Vec<String> {
    records(policy)
        .filter_map(|(name, record)| {
            let missing = missing_tier_sidecars(record);
            (!missing.is_empty()).then(|| format!("{name} is missing {}", missing.join(", ")))
        })
        .collect()
}

fn l2_record(backends: &[&str], sidecars: &[&str]) -> Object {
    obj! {
        "tiers" => strings(["L1", "L2"]),
        "l2_backends" => strings(backends.iter().copied()),
        "sidecars" => strings(sidecars.iter().copied()),
    }
}

#[test]
fn every_ci_hostable_l2_package_declares_the_sidecars_its_recipe_needs() {
    let real = real_workspace();
    let offenders = sidecar_offenders(&real.policy);
    assert!(
        offenders.is_empty(),
        "these packages execute L2 on a CI runner and would have to build the harness broker or the backend \
         proof with a Cargo their archive consumer does not have:\n{}",
        offenders.join("\n")
    );
    // A rule no package triggers proves nothing.
    let declared: BTreeSet<String> = records(&real.policy)
        .filter(|(_, record)| record.strings_of("tiers").unwrap_or_default().iter().any(|tier| tier == "L2"))
        .flat_map(|(_, record)| record.strings_of("sidecars").unwrap_or_default())
        .collect();
    for name in HOSTABLE_L2_SIDECARS {
        assert!(declared.contains(*name), "no L2 package declares the {name} sidecar; the rule is vacuous");
    }
}

#[test]
fn missing_tier_sidecars_names_exactly_what_is_missing() {
    assert_eq!(missing_tier_sidecars(&l2_record(&["tmux"], &[])), vec!["backend-proof", "harness-broker"]);
    assert_eq!(missing_tier_sidecars(&l2_record(&["tmux", "kitty"], &["harness-broker"])), vec!["backend-proof"]);
    assert!(missing_tier_sidecars(&l2_record(&["tmux"], &["backend-proof", "harness-broker"])).is_empty());
    let policy = obj! {
        "complete" => l2_record(&["tmux"], &["backend-proof", "harness-broker"]),
        "short" => l2_record(&["tmux"], &["backend-proof"]),
    };
    assert_eq!(sidecar_offenders(&policy), vec!["short is missing harness-broker"]);
}

#[test]
fn a_gui_only_l2_tier_owes_no_sidecar() {
    assert!(missing_tier_sidecars(&l2_record(&["wezterm", "kitty"], &[])).is_empty());
}

#[test]
fn an_l1_only_package_owes_no_sidecar() {
    let record = obj! { "tiers" => strings(["L1"]), "l2_backends" => strings(["tmux"]), "sidecars" => Json::Array(Vec::new()) };
    assert!(missing_tier_sidecars(&record).is_empty());
}

// ---------------------------------------------------------------------------
// Declared source inputs are read by their declarers
// ---------------------------------------------------------------------------

/// Each `(package, path)` where `package` declares `path` in `source-inputs`
/// and no L1 test of `package` spells it. Such a declaration schedules
/// nothing, so it reads as coverage while providing none.
fn unspelled_source_inputs(workspace: &dyn Workspace, packages: &[(String, Object)], policy: &Object) -> Vec<String> {
    let declared = declared_source_inputs(policy).expect("declared source inputs");
    let include_slow: BTreeSet<String> = records(policy)
        .filter(|(_, record)| record.get("l1_include_slow") == Some(&Json::Bool(true)))
        .map(|(name, _)| name)
        .collect();
    // Only a declarer's references are judged, so only declarers are read.
    let declarers: BTreeSet<&String> = declared.values().flatten().collect();
    let pairs: Vec<(String, &Object)> = packages
        .iter()
        .filter(|(_, record)| record.str_of("name").is_some_and(|name| declarers.iter().any(|declarer| *declarer == name)))
        .map(|(id, record)| (id.clone(), record))
        .collect();
    let paths: Vec<String> = declared.keys().cloned().collect();
    // One search answers every declaration.
    let references = test_input_references(
        &paths,
        workspace,
        &pairs,
        &worktree_reader(workspace),
        &include_slow,
        &declared,
        None,
        &RecipeChanges::default(),
    )
    .expect("test-input references");
    let spelled: BTreeSet<(&str, &str)> = references
        .iter()
        .filter(|reference| reference.unit.is_some())
        .map(|reference| (reference.package.as_str(), reference.path.as_str()))
        .collect();
    declared
        .iter()
        .flat_map(|(path, declarers)| declarers.iter().map(move |declarer| (declarer, path)))
        .filter(|(declarer, path)| !spelled.contains(&(declarer.as_str(), path.as_str())))
        .map(|(declarer, path)| format!("{declarer} declares {path} but no L1 test of it names the path"))
        .collect()
}

#[test]
fn every_declared_source_input_is_spelled_by_a_declarer_l1_test() {
    let real = real_workspace();
    let declared = declared_source_inputs(&real.policy).expect("declared source inputs");
    assert!(!declared.is_empty(), "the workspace declares no source-inputs; the audit is vacuous");
    let unspelled = unspelled_source_inputs(&real.workspace, &real.packages, &real.policy);
    assert!(unspelled.is_empty(), "declared source inputs no declarer test reads:\n{}", unspelled.join("\n"));
}

/// A package `name` at `dir` with one library and one integration test.
fn fixture_package(root: &Path, name: &str, dir: &str) -> (String, Object) {
    let source = |relative: &str| root.join(dir).join(relative).to_string_lossy().into_owned();
    let target = |kind: &str, target: &str, relative: &str| {
        Json::Object(obj! {
            "kind" => strings([kind]),
            "name" => target,
            "src_path" => source(relative),
        })
    };
    let record = obj! {
        "id" => name,
        "name" => name,
        "manifest_path" => source("Cargo.toml"),
        "metadata" => Json::Null,
        "dependencies" => Json::Array(Vec::new()),
        "features" => Object::new(),
        "targets" => Json::Array(vec![target("lib", name, "src/lib.rs"), target("test", "audit", "tests/audit.rs")]),
    };
    (name.to_owned(), record)
}

#[test]
fn a_declared_source_input_no_declarer_test_spells_is_named() {
    let checkout = tempfile::tempdir().expect("a temporary checkout");
    let root = checkout.path();
    let reads_tool = "fn repo_root() -> std::path::PathBuf { todo!() }\n#[test]\nfn reads_the_tool() {\n    let _ = \
                      repo_root().join(\"owner/src/tool.rs\");\n}\n";
    for (path, text) in [
        ("owner/src/lib.rs", ""),
        ("owner/src/tool.rs", ""),
        ("owner/src/other.rs", ""),
        ("reader/src/lib.rs", ""),
        ("reader/tests/audit.rs", reads_tool),
    ] {
        let full = root.join(path);
        std::fs::create_dir_all(full.parent().expect("a parent")).expect("a directory");
        std::fs::write(full, text).expect("a fixture file");
    }
    let workspace = FsWorkspace::new(root);
    let packages = vec![fixture_package(root, "owner", "owner"), fixture_package(root, "reader", "reader")];
    let policy = obj! {
        "owner" => Object::new(),
        "reader" => obj! { "source_inputs" => strings(["owner/src/tool.rs", "owner/src/other.rs"]) },
    };
    assert_eq!(
        unspelled_source_inputs(&workspace, &packages, &policy),
        vec!["reader declares owner/src/other.rs but no L1 test of it names the path"]
    );
}

// ---------------------------------------------------------------------------
// Declared recipe readers
// ---------------------------------------------------------------------------

/// Every `just-recipes` entry names an existing test, and what its recipes
/// run can be compared, as can what the owner triggers name. One that could
/// not would select its test, or its owner, on every edit.
#[test]
fn every_declared_recipe_reader_is_current_and_comparable() {
    let real = real_workspace();
    let declared = declared_just_recipes(&real.policy).expect("the shipped declarations");
    assert!(declared.len() >= 10, "{declared:?}");
    let mut files: Vec<(String, PathBuf)> = vec![
        ("justfile".to_owned(), repo_root().join("justfile")),
        ("biscuit-icon/justfile".to_owned(), repo_root().join("biscuit-icon/justfile")),
        ("tools/test-audit/justfile".to_owned(), repo_root().join("tools/test-audit/justfile")),
    ];
    for entry in std::fs::read_dir(repo_root().join("just")).expect("the shared Just files") {
        let path = entry.expect("a directory entry").path();
        files.push((format!("just/{}", path.file_name().unwrap().to_string_lossy()), path));
    }
    let paths: BTreeSet<String> = files.iter().map(|(path, _)| path.clone()).collect();
    // The same files on both sides, each listed as changed: whatever is
    // selected was not comparable or not found.
    let tree = GitTreeView::of_files(
        files.into_iter().map(|(name, path)| (name, std::fs::read(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display())))),
    );
    let root = repo_root().to_string_lossy().replace('\\', "/");
    let targets = targets_from_metadata(real.packages.iter().map(|(_, package)| package), &root).expect("targets");
    let reader = worktree_reader(&real.workspace);
    let include_slow = BTreeSet::new();
    let readers = Readers { declarations: &declared, targets: &targets, reader: &reader, include_slow: &include_slow };
    let changes = compare(&paths, &tree, &tree, &readers).expect("a comparison").expect("every file");
    assert!(changes.readers.is_empty(), "{:?}", changes.notes);
    assert_eq!(changes.settled_reads.len(), declared.len(), "{:?}", changes.notes);
    let owners: BTreeSet<String> = SUITE_OWNER_RECIPES.iter().map(|(path, _, _)| (*path).to_owned()).collect();
    assert_eq!(changes.settled_owners, owners, "{:?}", changes.notes);

    let target = targets.iter().find(|target| target.name == "just_recipes").expect("the binary");
    let mut undeclared = l1_tests(target, &reader, false).expect("its tests").names().clone();
    undeclared.retain(|test| !declared.iter().any(|declaration| declaration.test == *test));
    let undeclared: Vec<String> = undeclared.into_iter().collect();
    assert_eq!(
        undeclared,
        ["an_image_flag_anywhere_else_enables_nothing", "justfile_carries_no_stale_kache_policy_text"],
        "a test that examines only some recipes is declared in tools/test-toolkit/Cargo.toml"
    );
}
