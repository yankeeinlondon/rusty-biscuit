//! L1: what a pull request that changes only test code plans, through
//! [`ci_planner::select`]. Most changes are two trees in memory;
//! `Committed` plans a few of them from a repository, with real Git
//! objects and the real `cargo metadata`.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::time::Duration;

use ci_planner::Outcome;
use ci_planner::adapter::checkout_departure;
use ci_planner::context::{ContextRequest, RepositoryIdentity, Unpublishable, prepare_context, selection_claim};
use ci_planner::diff::{ChangedPaths, committed_changes};
use ci_planner::doc::{Object, ObjectExt};
use ci_planner::error::Result;
use ci_planner::host::{ANALYSIS_BUDGET, FsWorkspace, Output, ProcessTools, Revision, SourceTree, Tools};
use ci_planner::maintenance::sweep;
use ci_planner::request::SelectRequest;
use evidence_client::git_inputs::routes::{GitTreeView, TargetKind, Workspace};
use evidence_client::git_inputs::{ObjectId, read_now};
use evidence_client::plan_contract::transport::DiffKind;
use serde_json::json;

use crate::context::{BASE, HEAD, TABLE, TREE, today};
use crate::diff::Fixture as Repository;
use crate::inputs::Tree;
use crate::selection::scope::{DISTRIBUTION_RECIPE, cell, cell_keys, list, record, registered_companions, suite_list, texts};

pub(crate) const LINUX: &str = "ubuntu-latest";
const MACOS: &str = "macos-latest";

/// `alpha` has every tier, an example, and a consumer; `beta` consumes it and
/// compiles one of its test files; `repo-deps` is a registered suite owner.
const FILES: &[(&str, &str)] = &[
    (".github/ci/environments.json", TABLE),
    ("Cargo.toml", "[workspace]\nresolver = \"3\"\nmembers = [\"alpha/lib\", \"beta/lib\"]\n"),
    ("Cargo.lock", "version = 4\n"),
    ("rust-toolchain.toml", "[toolchain]\nchannel = \"1.98.1\"\n"),
    ("docs/note.md", "a note\n"),
    ("scratch/readme.txt", "nothing reads this\n"),
    (
        "alpha/lib/Cargo.toml",
        r#"[package]
name = "alpha"
version = "0.1.0"
edition = "2024"
autotests = false

[features]
prompt-tests = []

[[test]]
name = "l1"
path = "tests/l1/main.rs"

[[test]]
name = "level2"
path = "tests/level2/main.rs"

[[test]]
name = "browser"
path = "tests/browser/main.rs"

[[test]]
name = "prompts"
path = "tests/prompts/main.rs"
required-features = ["prompt-tests"]

[package.metadata.ci.tests]
tiers = ["L1", "L2", "browser"]
l2-backends = ["tmux"]
"#,
    ),
    ("alpha/lib/examples/demo.rs", "fn main() {}\n"),
    (
        "alpha/lib/src/lib.rs",
        "pub fn double(n: u32) -> u32 {\n    n * 2\n}\n\n#[cfg(test)]\nmod tests;\n",
    ),
    ("alpha/lib/src/tests.rs", "use super::double;\n\n#[test]\nfn doubles() {\n    assert_eq!(double(2), 4);\n}\n"),
    (
        "alpha/lib/tests/l1/main.rs",
        "mod cases;\nmod common;\nmod documents;\nmod shared;\n",
    ),
    (
        "alpha/lib/tests/l1/common.rs",
        "pub fn four() -> u32 {\n    4\n}\n\npub fn six() -> u32 {\n    6\n}\n",
    ),
    (
        "alpha/lib/tests/l1/cases.rs",
        "use crate::common;\n\n#[test]\nfn two() {\n    assert_eq!(alpha::double(2), common::four());\n}\n\n#[test]\nfn also_two() {\n    assert_eq!(common::four(), 4);\n}\n\n#[test]\nfn three() {\n    assert_eq!(alpha::double(3), common::six());\n}\n\n#[cfg(unix)]\n#[test]\nfn on_unix() {\n    assert!(true);\n}\n",
    ),
    (
        "alpha/lib/tests/l1/documents.rs",
        "#[test]\nfn the_note_is_a_note() {\n    assert!(include_str!(\"../../../../docs/note.md\").contains(\"note\"));\n}\n",
    ),
    ("alpha/lib/tests/l1/shared.rs", "pub fn shared() -> u32 {\n    1\n}\n\n#[test]\nfn shares() {\n    assert_eq!(shared(), 1);\n}\n"),
    ("alpha/lib/tests/level2/main.rs", "mod level2_terminal;\n"),
    ("alpha/lib/tests/level2/level2_terminal.rs", "#[test]\nfn draws() {\n    assert!(true);\n}\n"),
    ("alpha/lib/tests/browser/main.rs", "#[test]\nfn browser_opens() {\n    assert!(true);\n}\n"),
    ("alpha/lib/tests/prompts/main.rs", "#[test]\nfn asks() {\n    assert!(true);\n}\n"),
    (
        "beta/lib/Cargo.toml",
        "[package]\nname = \"beta\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[dependencies]\nalpha = { path = \"../../alpha/lib\" }\n",
    ),
    ("beta/lib/src/lib.rs", "pub fn four() -> u32 {\n    alpha::double(2)\n}\n"),
    (
        "beta/lib/tests/l1.rs",
        "#[path = \"../../../alpha/lib/tests/l1/shared.rs\"]\nmod shared;\n\n#[test]\nfn uses_it() {\n    assert_eq!(shared::shared(), 1);\n}\n",
    ),
];

/// A pull request over the workspace above: its two sides, in memory. Git and
/// Cargo are left to [`Committed`], because this suite is about what is
/// selected, and a pair of commits costs ten processes.
pub(crate) struct Change {
    base: Vec<(String, Vec<u8>)>,
    pub(crate) head: Tree,
    /// Overrides what the planner's search is allowed or given.
    budget: Option<Duration>,
    pub(crate) tree: Option<TreeAnswer>,
}

pub(crate) type TreeAnswer = fn() -> Result<Option<SourceTree>>;

impl Change {
    /// The workspace above, then `edits` (`None` deletes).
    pub(crate) fn new(edits: &[(&str, Option<&str>)]) -> Self {
        Self::over(&[], edits)
    }

    /// As [`Self::new`], with `extra` files in the base too.
    pub(crate) fn over(extra: &[(&str, &str)], edits: &[(&str, Option<&str>)]) -> Self {
        let mut head = Tree::new(&[FILES, extra].concat());
        let base = head.files.clone().into_iter().collect();
        for (path, text) in edits {
            match text {
                Some(text) => drop(head.files.insert((*path).to_owned(), text.as_bytes().to_vec())),
                None => assert!(head.files.remove(*path).is_some(), "{path} is not there to delete"),
            }
        }
        Self { base, head, budget: None, tree: None }
    }

    /// One file edited by replacing `from` with `to`.
    pub(crate) fn edit(path: &str, from: &str, to: &str) -> Self {
        let text = edited(path, from, to);
        Self::new(&[(path, Some(&text))])
    }

    pub(crate) fn request(&self) -> SelectRequest {
        let base: BTreeMap<&String, &Vec<u8>> = self.base.iter().map(|(path, bytes)| (path, bytes)).collect();
        let deleted: Vec<String> =
            base.keys().filter(|path| !self.head.files.contains_key(**path)).map(|path| (*path).clone()).collect();
        let changed = self.head.files.iter().filter(|(path, bytes)| base.get(path) != Some(bytes)).map(|(path, _)| path.clone());
        SelectRequest {
            today: Some(today()),
            resolved_plan: true,
            base: BASE.to_owned(),
            head: HEAD.to_owned(),
            event: Some("pull_request".to_owned()),
            files: changed.chain(deleted.iter().cloned()).collect(),
            deleted,
            ..SelectRequest::default()
        }
    }

    fn side(&self, revision: Revision<'_>) -> Vec<(String, Vec<u8>)> {
        match revision {
            Revision::Commit(BASE) => self.base.clone(),
            Revision::Checkout(HEAD) => self.head.files.clone().into_iter().collect(),
            other => panic!("nothing here is planned from {other:?}"),
        }
    }

    fn try_select(&self, request: &SelectRequest) -> Result<Outcome> {
        ci_planner::select(request, &self.head, self)
    }

    pub(crate) fn select(&self, request: &SelectRequest) -> Outcome {
        self.try_select(request).expect("a plan")
    }

    pub(crate) fn plan(&self) -> Object {
        plan_of(&self.select(&self.request()))
    }
}

impl Tools for Change {
    /// What `cargo metadata` prints for the head, from its manifests as the
    /// route index reads them; that reader is compared with Cargo itself in
    /// `evidence-client`.
    fn cargo_metadata(&self, root: &Path) -> Result<Output> {
        let root = root.to_str().expect("a UTF-8 root");
        let view = GitTreeView::of_files(self.head.files.clone());
        let workspace = read_now(Workspace::load(&view)).expect("in-memory reads").expect("every manifest is present");
        assert!(workspace.problems.is_empty(), "{:?}", workspace.problems);
        let id = |name: &str| format!("path+file://{root}/{name}#0.1.0");
        let packages: Vec<serde_json::Value> = workspace
            .packages
            .values()
            .map(|package| {
                let manifest = String::from_utf8(self.head.files[&format!("{}/Cargo.toml", package.directory)].clone()).unwrap();
                let manifest: toml::Table = toml::from_str(&manifest).unwrap();
                let targets: Vec<serde_json::Value> = package
                    .targets
                    .iter()
                    .map(|target| {
                        let kind = match target.kind {
                            TargetKind::Lib => "lib",
                            TargetKind::Bin => "bin",
                            TargetKind::Example => "example",
                            TargetKind::Test => "test",
                            other => panic!("no fixture has a {other:?}"),
                        };
                        json!({
                            "kind": [kind], "crate_types": [if kind == "lib" { "lib" } else { "bin" }], "name": target.name,
                            "src_path": format!("{root}/{}", target.root), "edition": package.edition,
                            "required-features": target.required_features, "doc": false, "doctest": false, "test": true,
                        })
                    })
                    .collect();
                let dependencies: Vec<serde_json::Value> = package
                    .dependencies
                    .iter()
                    .map(|dependency| {
                        json!({
                            "name": dependency.package, "source": null, "req": "*", "kind": null, "rename": null, "optional": false,
                            "uses_default_features": true, "features": [], "target": null, "registry": null,
                            "path": format!("{root}/{}", dependency.path.as_deref().expect("a member dependency")),
                        })
                    })
                    .collect();
                json!({
                    "name": package.name, "version": "0.1.0", "id": id(&package.name), "source": null, "targets": targets,
                    "dependencies": dependencies, "features": package.features, "edition": package.edition,
                    "manifest_path": format!("{root}/{}/Cargo.toml", package.directory),
                    "metadata": manifest["package"].get("metadata"),
                })
            })
            .collect();
        let members: Vec<String> = workspace.packages.keys().map(|name| id(name)).collect();
        let document = json!({
            "packages": packages, "workspace_members": members, "resolve": null, "version": 1, "metadata": null,
            "target_directory": format!("{root}/target"), "workspace_root": root,
        });
        Ok(Output { status: 0, stdout: document.to_string().into_bytes(), stderr: Vec::new() })
    }
    fn git_name_status(&self, _root: &Path, base: &str, head: &str) -> Result<Output> {
        panic!("nothing here compares {base} with {head} through Git")
    }
    fn git(&self, _root: &Path, args: &[&str], _stdin: &[u8]) -> Result<Output> {
        panic!("nothing here runs git {args:?}")
    }
    fn run(&self, _root: &Path, program: &str, _args: &[String]) -> Result<Output> {
        panic!("nothing here runs {program}")
    }
    /// A Cargo home nothing reads, so no source replacement applies.
    fn env(&self, name: &str) -> Option<String> {
        (name == "CARGO_HOME").then(|| "/cargo-home".to_owned())
    }
    fn source_tree(&self, _root: &Path, revision: Revision<'_>) -> Result<Option<SourceTree>> {
        if let Some(answer) = self.tree {
            return answer();
        }
        SourceTree::index(GitTreeView::of_files(self.side(revision)))
    }
    fn files(&self, root: &Path, revision: Revision<'_>) -> Result<Option<GitTreeView<'static>>> {
        if self.tree.is_some() {
            // Whatever keeps the whole index away keeps the listing away.
            return self.source_tree(root, revision).map(|_| None);
        }
        Ok(Some(GitTreeView::of_files(self.side(revision))))
    }
    fn analysis_budget(&self) -> Duration {
        self.budget.unwrap_or(ANALYSIS_BUDGET)
    }
}

/// A [`Change`] as two real commits in a real checkout, planned with the
/// production tools.
struct Committed {
    repository: Repository,
    root: PathBuf,
    base: String,
    head: String,
}

impl Committed {
    fn new(change: &Change) -> Self {
        let repository = Repository::new();
        let write = |path: &str, bytes: &[u8]| repository.write(path, std::str::from_utf8(bytes).expect("a text file"));
        change.base.iter().for_each(|(path, bytes)| write(path, bytes));
        let base = repository.commit("base");
        for (path, _) in change.base.iter().filter(|(path, _)| !change.head.files.contains_key(path)) {
            repository.remove(path);
        }
        change.head.files.iter().for_each(|(path, bytes)| write(path, bytes));
        let head = repository.commit("head");
        let root = biscuit_file::canonicalize_simplified(&repository.root).expect("the checkout's root");
        Self { repository, root, base, head }
    }

    fn request(&self) -> SelectRequest {
        let ChangedPaths { changed, deleted, renamed_from } =
            committed_changes(&self.root, &self.base, &self.head).expect("the committed diff");
        SelectRequest {
            today: Some(today()),
            resolved_plan: true,
            base: self.base.clone(),
            head: self.head.clone(),
            event: Some("pull_request".to_owned()),
            files: changed,
            deleted,
            renamed_from,
            ..SelectRequest::default()
        }
    }

    fn select(&self, request: &SelectRequest) -> Object {
        plan_of(&ci_planner::select(request, &FsWorkspace::new(&self.root), &ProcessTools).expect("a plan"))
    }
}

pub(crate) fn plan_of(outcome: &Outcome) -> Object {
    outcome.plan.as_object().expect("a plan object").clone()
}

pub(crate) fn original(path: &str) -> &'static str {
    FILES.iter().find(|(name, _)| *name == path).unwrap_or_else(|| panic!("{path} is not in the fixture")).1
}

pub(crate) fn edited(path: &str, from: &str, to: &str) -> String {
    let text = original(path);
    assert_eq!(text.matches(from).count(), 1, "{path} must hold {from:?} once");
    text.replace(from, to)
}

/// `match binary[ test]` of each selector of a cell; `whole` without any.
#[track_caller]
pub(crate) fn selected(plan: &Object, package: &str, environment: &str, gate: &str) -> Vec<String> {
    let Some(cell) = cell(plan, package, environment, gate) else { return vec!["no cell".to_owned()] };
    if !cell.contains("test_filter") {
        assert!(!cell.contains("filter_kind") && !cell.contains("selectors"));
        return vec!["whole".to_owned()];
    }
    list(cell, "selectors")
        .iter()
        .map(|selector| {
            let part = |name: &str| selector.str_of(name).unwrap_or_default();
            format!("{} {} {}", part("match"), part("binary_id"), part("test")).trim_end().to_owned()
        })
        .collect()
}

/// The gates `package` has a cell for on Linux.
fn gates(plan: &Object, package: &str) -> Vec<String> {
    let held = cell_keys(plan);
    let has = |gate: &str| held.iter().any(|(name, environment, held)| name == package && environment == LINUX && held == gate);
    ["lint", "check", "L1", "L2", "browser"].into_iter().filter(|gate| has(gate)).map(str::to_owned).collect()
}

/// `environment gate state` of each reduction of `package`.
fn reductions(plan: &Object, package: &str) -> Vec<String> {
    list(plan, "reductions")
        .iter()
        .filter(|entry| entry.str_of("package") == Some(package))
        .map(|entry| ["environment", "gate", "state"].map(|name| entry.str_of(name).unwrap_or_default()).join(" "))
        .collect()
}

fn reason(plan: &Object, package: &str) -> String {
    record(plan, package).and_then(|record| record.str_of("selection_reason")).unwrap_or_default().to_owned()
}

/// The plan of ordinary scope: nothing filtered, nothing recorded as left
/// out, and the changed package's compile check with its consumer.
#[track_caller]
fn assert_ordinary(plan: &Object, why: &str) {
    assert_eq!(gates(plan, "alpha"), ["lint", "check", "L1", "L2", "browser"], "{}", reason(plan, "alpha"));
    assert!(reason(plan, "alpha").contains(why), "{}", reason(plan, "alpha"));
    assert!(list(plan, "cells").iter().all(|cell| !cell.contains("test_filter")));
    assert_eq!(reductions(plan, "alpha"), Vec::<String>::new());
}

#[test]
fn an_edited_assertion_runs_its_test_and_linux_lint_alone() {
    let plan = Change::edit("alpha/lib/tests/l1/cases.rs", "alpha::double(3)", "alpha::double(1 + 2)").plan();
    assert_eq!(
        cell_keys(&plan).into_iter().map(|(package, environment, gate)| format!("{package} {environment} {gate}")).collect::<Vec<_>>(),
        ["alpha ubuntu-latest lint", "alpha ubuntu-latest L1", "alpha macos-latest L1"],
        "no compile check, no other tier, and no consumer"
    );
    for environment in [LINUX, MACOS] {
        assert_eq!(selected(&plan, "alpha", environment, "L1"), ["exact alpha::l1 cases::three"]);
        let cell = cell(&plan, "alpha", environment, "L1").unwrap();
        assert_eq!(cell.str_of("filter_kind"), Some("test-code"));
        assert_eq!(cell.str_of("test_filter"), Some("(binary_id(=alpha::l1) & test(=cases::three))"));
    }
    assert_eq!(selected(&plan, "alpha", LINUX, "lint"), ["whole"]);
    assert_eq!(texts(&plan, "source_packages"), Vec::<String>::new());
    assert_eq!(texts(&plan, "reverse_dependencies"), Vec::<String>::new());
    assert_eq!(texts(&plan, "reduced_packages"), ["alpha"]);
    assert_eq!(
        reductions(&plan, "alpha"),
        [
            "macos-latest L1 filtered",
            "macos-latest L2 omitted",
            "ubuntu-latest L1 filtered",
            "ubuntu-latest L2 omitted",
            "ubuntu-latest browser omitted",
            "ubuntu-latest check omitted",
        ]
    );
    assert_eq!(list(&plan, "areas")[0].str_of("selection_reason"), Some("changed test code of package(s) alpha"));
    // What a merge still owes on the environments this run defers is whole.
    let deferred: Vec<&Object> = list(&plan, "deferred_environments");
    assert_eq!(deferred.len(), 2);
}

#[test]
fn deferred_requirements_stay_whole() {
    let change = Change::edit("alpha/lib/tests/l1/cases.rs", "alpha::double(3)", "alpha::double(1 + 2)");
    let plan = plan_of(&change.select(&SelectRequest { plan_generation: Some(15), ..change.request() }));
    let filtered = |environment: &str| -> Vec<(String, bool)> {
        list(&plan, "reporting_requirements")
            .iter()
            .filter(|row| row.str_of("environment") == Some(environment))
            .map(|row| (row.str_of("gate").unwrap().to_owned(), row.object_of("coverage").unwrap().contains("test_filter")))
            .collect()
    };
    assert_eq!(filtered(LINUX), [("L1".to_owned(), true), ("lint".to_owned(), false)]);
    assert!(filtered("windows-latest").contains(&("L1".to_owned(), false)), "{:?}", filtered("windows-latest"));
}

#[test]
fn a_helper_selects_every_test_that_uses_it() {
    let plan = Change::edit("alpha/lib/tests/l1/common.rs", "    4\n", "    2 + 2\n").plan();
    assert_eq!(selected(&plan, "alpha", LINUX, "L1"), ["exact alpha::l1 cases::also_two", "exact alpha::l1 cases::two"]);
    assert_eq!(gates(&plan, "alpha"), ["lint", "L1"]);
}

#[test]
fn a_unit_test_module_is_test_code_of_the_library() {
    let plan = Change::edit("alpha/lib/src/tests.rs", "double(2), 4", "double(4), 8").plan();
    assert_eq!(selected(&plan, "alpha", LINUX, "L1"), ["exact alpha tests::doubles"]);
}

#[test]
fn an_edited_integration_test_selects_its_own_tier() {
    let plan = Change::edit("alpha/lib/tests/level2/level2_terminal.rs", "true", "1 < 2").plan();
    assert_eq!(gates(&plan, "alpha"), ["lint", "L2"]);
    assert_eq!(selected(&plan, "alpha", LINUX, "L2"), ["exact alpha::level2 level2_terminal::draws"]);
    assert_eq!(cell(&plan, "alpha", LINUX, "L2").unwrap().strings_of("backends").unwrap(), ["tmux"]);
    let plan = Change::edit("alpha/lib/tests/browser/main.rs", "true", "1 < 2").plan();
    assert_eq!(gates(&plan, "alpha"), ["lint", "browser"]);
    assert_eq!(selected(&plan, "alpha", LINUX, "browser"), ["exact alpha::browser browser_opens"]);
}

#[test]
fn shipped_code_in_the_same_package_wins() {
    let library = edited("alpha/lib/src/lib.rs", "n * 2", "n + n");
    let case = edited("alpha/lib/tests/l1/cases.rs", "alpha::double(3)", "alpha::double(1 + 2)");
    let plan = Change::new(&[("alpha/lib/src/lib.rs", Some(&library)), ("alpha/lib/tests/l1/cases.rs", Some(&case))]).plan();
    assert_ordinary(&plan, "source change in alpha/lib/src/lib.rs");
}

#[test]
fn a_file_of_shipped_code_and_tests_is_shipped() {
    let mixed = "pub fn half(n: u32) -> u32 {\n    n / 2\n}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn halves() {\n        assert_eq!(super::half(4), 2);\n    }\n}\n";
    let library = format!("pub mod half;\n{}", original("alpha/lib/src/lib.rs"));
    let edit = mixed.replace("super::half(4), 2", "super::half(6), 3");
    let plan = Change::over(
        &[("alpha/lib/src/half.rs", mixed), ("alpha/lib/src/lib.rs", &library)],
        &[("alpha/lib/src/half.rs", Some(&edit))],
    )
    .plan();
    assert_ordinary(&plan, "source change in alpha/lib/src/half.rs");
}

#[test]
fn another_packages_shipped_change_leaves_a_narrowed_package_narrow() {
    let consumer = edited("beta/lib/src/lib.rs", "alpha::double(2)", "alpha::double(1) * 2");
    let case = edited("alpha/lib/tests/l1/cases.rs", "alpha::double(3)", "alpha::double(1 + 2)");
    let plan = Change::new(&[("beta/lib/src/lib.rs", Some(&consumer)), ("alpha/lib/tests/l1/cases.rs", Some(&case))]).plan();
    assert_eq!(selected(&plan, "alpha", LINUX, "L1"), ["exact alpha::l1 cases::three"]);
    assert_eq!(selected(&plan, "beta", LINUX, "L1"), ["whole"]);
    assert_eq!(texts(&plan, "source_packages"), ["beta"]);
}

#[test]
fn a_narrowed_dependent_is_not_compiled_a_second_time() {
    let library = edited("alpha/lib/src/lib.rs", "n * 2", "n + n");
    let case = edited("beta/lib/tests/l1.rs", "shared::shared(), 1", "1, shared::shared()");
    let plan = Change::new(&[("alpha/lib/src/lib.rs", Some(&library)), ("beta/lib/tests/l1.rs", Some(&case))]).plan();
    assert_eq!(selected(&plan, "beta", LINUX, "L1"), ["exact beta::l1 uses_it"]);
    assert_eq!(gates(&plan, "beta"), ["lint", "L1"]);
    assert!(!cell(&plan, "alpha", LINUX, "check").unwrap().contains("dependents"), "beta's own lint compiles it");
    assert_eq!(texts(&plan, "reverse_dependencies"), Vec::<String>::new());
}

#[test]
fn a_test_file_two_packages_compile_selects_both() {
    let plan = Change::edit("alpha/lib/tests/l1/shared.rs", "    1\n", "    2 - 1\n").plan();
    assert_eq!(selected(&plan, "alpha", LINUX, "L1"), ["exact alpha::l1 shared::shares"]);
    // beta reaches the file from outside its directory, so its search cannot
    // say which of its tests use it.
    assert_eq!(selected(&plan, "beta", LINUX, "L1"), ["binary beta::l1"]);
    assert_eq!(texts(&plan, "reduced_packages"), ["alpha", "beta"]);
}

#[test]
fn one_unresolved_edit_is_not_hidden_by_a_resolved_one() {
    let common = format!("{}\npub fn unused() -> u32 {{\n    7\n}}\n", original("alpha/lib/tests/l1/common.rs"));
    let case = edited("alpha/lib/tests/l1/cases.rs", "alpha::double(3)", "alpha::double(1 + 2)");
    let plan = Change::new(&[("alpha/lib/tests/l1/common.rs", Some(&common)), ("alpha/lib/tests/l1/cases.rs", Some(&case))]).plan();
    assert_eq!(selected(&plan, "alpha", LINUX, "L1"), ["binary alpha::l1"], "the binary stands for the named test too");
    let why = list(&plan, "reductions").iter().find_map(|entry| (entry.str_of("gate") == Some("L1")).then(|| texts(entry, "reasons"))).unwrap();
    assert!(why.iter().any(|why| why.contains("no test was found that uses `unused`")), "{why:?}");
    assert!(why.iter().any(|why| why.contains("test `cases::three` of alpha::l1 changed")), "{why:?}");
}

#[test]
fn an_edit_the_search_cannot_place_runs_its_binary() {
    let imports = edited("alpha/lib/tests/l1/cases.rs", "use crate::common;\n", "use crate::common;\nuse std::fmt as _;\n");
    let deleted = edited("alpha/lib/tests/l1/cases.rs", "#[test]\nfn also_two() {\n    assert_eq!(common::four(), 4);\n}\n\n", "");
    let conditional = edited("alpha/lib/tests/l1/cases.rs", "fn on_unix() {\n    assert!(true);", "fn on_unix() {\n    assert!(1 < 2);");
    for (label, text, why) in [
        ("an import", &imports, "changed outside every function and type"),
        ("a deleted test", &deleted, "the test `also_two` was deleted"),
        ("a conditional test", &conditional, "compiled only under cfg(unix)"),
    ] {
        let plan = Change::new(&[("alpha/lib/tests/l1/cases.rs", Some(text))]).plan();
        assert_eq!(selected(&plan, "alpha", LINUX, "L1"), ["binary alpha::l1"], "{label}");
        assert_eq!(gates(&plan, "alpha"), ["lint", "L1"], "{label}");
        let reasons: Vec<String> = list(&plan, "reductions").iter().flat_map(|entry| texts(entry, "reasons")).collect();
        assert!(reasons.iter().any(|reason| reason.contains(why)), "{label}: {reasons:?}");
    }
}

#[test]
fn a_moved_test_file_runs_the_binary_it_moved_in() {
    let main = edited("alpha/lib/tests/l1/main.rs", "mod cases;", "mod renamed;");
    let plan = Change::new(&[
        ("alpha/lib/tests/l1/cases.rs", None),
        ("alpha/lib/tests/l1/renamed.rs", Some(original("alpha/lib/tests/l1/cases.rs"))),
        ("alpha/lib/tests/l1/main.rs", Some(&main)),
    ])
    .plan();
    assert_eq!(selected(&plan, "alpha", LINUX, "L1"), ["binary alpha::l1"]);
}

#[test]
fn a_test_file_moved_to_another_package_affects_both() {
    let main = edited("alpha/lib/tests/l1/main.rs", "mod cases;\n", "");
    let plan = Change::new(&[
        ("alpha/lib/tests/l1/cases.rs", None),
        ("alpha/lib/tests/l1/main.rs", Some(&main)),
        ("beta/lib/tests/cases.rs", Some("#[test]\nfn two() {\n    assert_eq!(alpha::double(2), 4);\n}\n")),
    ])
    .plan();
    assert_eq!(selected(&plan, "alpha", LINUX, "L1"), ["binary alpha::l1"]);
    assert_eq!(selected(&plan, "beta", LINUX, "L1"), ["exact beta::cases two"], "a new target's own test");
}

#[test]
fn a_removed_test_target_leaves_its_package_ordinary() {
    let change = Change::over(
        &[("beta/lib/tests/extra.rs", "#[test]\nfn extra() {}\n")],
        &[("beta/lib/tests/extra.rs", None)],
    );
    let plan = change.plan();
    assert_eq!(selected(&plan, "beta", LINUX, "L1"), ["whole"]);
    assert!(reason(&plan, "beta").contains("`beta::extra` compiled and no target of that name and kind does now"), "{}", reason(&plan, "beta"));
    assert!(list(&plan, "reductions").is_empty());
}

#[test]
fn a_test_file_that_becomes_shipped_is_shipped() {
    let library = edited("alpha/lib/src/lib.rs", "#[cfg(test)]\nmod tests;", "mod tests;");
    let plan = Change::new(&[("alpha/lib/src/lib.rs", Some(&library))]).plan();
    assert_ordinary(&plan, "source change in alpha/lib/src/lib.rs");
    let tests = edited("alpha/lib/src/tests.rs", "double(2), 4", "double(4), 8");
    let plan = Change::new(&[("alpha/lib/src/lib.rs", Some(&library)), ("alpha/lib/src/tests.rs", Some(&tests))]).plan();
    assert_ordinary(&plan, "source change in alpha/lib/src/");
}

#[test]
fn a_rust_file_no_target_compiles_stays_source() {
    let plan = Change::over(
        &[("alpha/lib/tests/fixtures/sample.rs", "fn sample() {}\n")],
        &[("alpha/lib/tests/fixtures/sample.rs", Some("fn sample() { }\n"))],
    )
    .plan();
    assert_ordinary(&plan, "source change in alpha/lib/tests/fixtures/sample.rs");
}

#[test]
fn a_target_ci_never_builds_requires_no_test() {
    let plan = Change::edit("alpha/lib/tests/prompts/main.rs", "true", "1 < 2").plan();
    assert_eq!(gates(&plan, "alpha"), ["lint"]);
    assert_eq!(texts(&plan, "reduced_packages"), ["alpha"]);
    assert!(reason(&plan, "alpha").contains("it reaches no test CI runs"), "{}", reason(&plan, "alpha"));
}

#[test]
fn an_unresolved_include_in_shipped_code_leaves_the_package_ordinary() {
    let library = format!("include!(concat!(env!(\"OUT_DIR\"), \"/table.rs\"));\n{}", original("alpha/lib/src/lib.rs"));
    let case = edited("alpha/lib/tests/l1/cases.rs", "alpha::double(3)", "alpha::double(1 + 2)");
    let plan = Change::over(&[("alpha/lib/src/lib.rs", &library)], &[("alpha/lib/tests/l1/cases.rs", Some(&case))]).plan();
    assert_ordinary(&plan, "alpha may compile it outside its tests: alpha/lib/src/lib.rs:1: `include!` has a computed path");
}

#[test]
fn an_unresolved_embed_in_a_test_binary_runs_that_binary_only_for_a_file_it_could_name() {
    let embedding = |path: &str| {
        format!("macro_rules! sample {{\n    ($name:literal) => {{ include_str!({path}) }};\n}}\n{}", original("alpha/lib/tests/l1/main.rs"))
    };
    let edit = edited("alpha/lib/tests/l1/cases.rs", "alpha::double(3)", "alpha::double(1 + 2)");
    for (path, wanted) in [
        ("concat!(\"samples/\", $name, \".yaml\")", "exact alpha::l1 cases::three"),
        ("concat!(\"samples/\", $name)", "binary alpha::l1"),
    ] {
        let main = embedding(path);
        let plan = Change::over(&[("alpha/lib/tests/l1/main.rs", &main)], &[("alpha/lib/tests/l1/cases.rs", Some(&edit))]).plan();
        assert_eq!(selected(&plan, "alpha", LINUX, "L1"), [wanted], "{path}");
    }
}

#[test]
fn a_tier_with_no_certain_test_runs_whole() {
    let conditional = "#[cfg(unix)]\n#[test]\nfn draws() {\n    assert!(true);\n}\n";
    let plan = Change::over(
        &[("alpha/lib/tests/level2/level2_terminal.rs", conditional)],
        &[("alpha/lib/tests/level2/level2_terminal.rs", Some(&conditional.replace("true", "1 < 2")))],
    )
    .plan();
    // A filter naming the binary would match nothing where the test is not
    // compiled, which fails its cell.
    assert_eq!(selected(&plan, "alpha", LINUX, "L2"), ["whole"]);
    assert!(reductions(&plan, "alpha").iter().all(|entry| entry != "ubuntu-latest L2 filtered" && entry != "ubuntu-latest L2 omitted"));
}

#[test]
fn a_filter_too_long_for_a_command_line_names_the_binary() {
    let suite = |value: &str| -> String {
        (0..400).map(|n| format!("#[test]\nfn {}_{n}() {{\n    assert_eq!({value}, {value});\n}}\n", "a_test_with_a_long_name".repeat(3))).collect()
    };
    let main = format!("mod long;\n{}", original("alpha/lib/tests/l1/main.rs"));
    let plan = Change::over(
        &[("alpha/lib/tests/l1/main.rs", &main), ("alpha/lib/tests/l1/long.rs", &suite("1"))],
        &[("alpha/lib/tests/l1/long.rs", Some(&suite("2")))],
    )
    .plan();
    assert_eq!(selected(&plan, "alpha", LINUX, "L1"), ["binary alpha::l1"]);
}

#[test]
fn a_document_reader_joins_the_linux_cell_alone() {
    let common = edited("alpha/lib/tests/l1/common.rs", "    6\n", "    3 + 3\n");
    let plan = Change::new(&[("alpha/lib/tests/l1/common.rs", Some(&common)), ("docs/note.md", Some("another note\n"))]).plan();
    assert_eq!(
        selected(&plan, "alpha", LINUX, "L1"),
        ["exact alpha::l1 cases::three", "exact alpha::l1 documents::the_note_is_a_note"]
    );
    assert_eq!(selected(&plan, "alpha", MACOS, "L1"), ["exact alpha::l1 cases::three"]);
    for environment in [LINUX, MACOS] {
        assert_eq!(cell(&plan, "alpha", environment, "L1").unwrap().str_of("filter_kind"), Some("test-code"), "{environment}");
    }
    let because = cell(&plan, "alpha", LINUX, "L1").unwrap().str_of("selection_reason").unwrap().to_owned();
    assert!(because.contains("only test code of alpha changed") && because.contains("test input docs/note.md changed"), "{because}");
}

#[test]
fn a_document_reader_adds_l1_to_a_package_whose_test_code_reaches_only_l2() {
    let terminal = edited("alpha/lib/tests/level2/level2_terminal.rs", "true", "1 < 2");
    let plan =
        Change::new(&[("alpha/lib/tests/level2/level2_terminal.rs", Some(&terminal)), ("docs/note.md", Some("another note\n"))]).plan();
    assert_eq!(gates(&plan, "alpha"), ["lint", "L1", "L2"]);
    assert_eq!(cell(&plan, "alpha", LINUX, "L1").unwrap().str_of("filter_kind"), Some("test-input"));
    assert_eq!(cell(&plan, "alpha", MACOS, "L1"), None);
    assert_eq!(record(&plan, "alpha").unwrap().strings_of("tiers").unwrap(), ["L1", "L2"]);
}

#[test]
fn every_scheduled_environment_is_narrowed_under_the_all_os_label() {
    let change = Change::edit("alpha/lib/tests/l1/cases.rs", "alpha::double(3)", "alpha::double(1 + 2)");
    let plan = plan_of(&change.select(&SelectRequest { all_environments: true, ..change.request() }));
    let environments: BTreeSet<String> = cell_keys(&plan).into_iter().map(|(_, environment, _)| environment).collect();
    assert_eq!(environments.len(), 4);
    for environment in &environments {
        assert_eq!(selected(&plan, "alpha", environment, "L1"), ["exact alpha::l1 cases::three"], "{environment}");
    }
}

#[test]
fn only_a_pull_requests_complete_comparison_is_narrowed() {
    let change = Change::edit("alpha/lib/tests/l1/cases.rs", "alpha::double(3)", "alpha::double(1 + 2)");
    let request = change.request();
    let ordinary = [
        ("a push", SelectRequest { event: Some("push".to_owned()), ..request.clone() }),
        ("a dispatch", SelectRequest { event: Some("workflow_dispatch".to_owned()), ..request.clone() }),
        ("no event", SelectRequest { event: None, ..request.clone() }),
        ("no base", SelectRequest { base: ci_planner::NULL_OID.to_owned(), ..request.clone() }),
        ("an earlier plan", SelectRequest { plan_generation: Some(12), ..request.clone() }),
    ];
    for (label, request) in ordinary {
        let plan = plan_of(&change.select(&request));
        assert!(list(&plan, "cells").iter().all(|cell| !cell.contains("test_filter")), "{label}");
        assert!(cell(&plan, "alpha", LINUX, "check").is_some() || label == "a push", "{label}");
        assert!(list(&plan, "reductions").is_empty(), "{label}");
    }
}

/// Under the bucket authority a push compares each environment with its own
/// certified anchor. Test code changed since then is planned whole there, and
/// a certified narrowed run has no contract that could cover it.
#[test]
fn a_push_from_an_anchor_plans_changed_test_code_whole() {
    let change = Committed::new(&Change::edit("alpha/lib/tests/l1/cases.rs", "alpha::double(3)", "alpha::double(1 + 2)"));
    let entries: Vec<String> = [LINUX, MACOS, "windows-latest", "wsl2-ubuntu"]
        .iter()
        .map(|environment| {
            format!(
                r#"{{"environment":"{environment}","mode":"incremental","anchor":"{base}","reason":"certified-ancestor","source":{{"kind":"nightly-certified","run_id":7,"head":"{base}"}},"covered_cells":[]}}"#,
                base = change.base
            )
        })
        .collect();
    let anchors = format!(r#"{{"schema_version":1,"anchors":[{}]}}"#, entries.join(","));
    let request = SelectRequest {
        today: Some(today()),
        resolved_plan: true,
        base: ci_planner::NULL_OID.to_owned(),
        head: change.head.clone(),
        event: Some("push".to_owned()),
        anchors: Some(anchors.into_bytes()),
        ..SelectRequest::default()
    };
    let plan = change.select(&request);
    for environment in [LINUX, MACOS, "windows-latest", "wsl2-ubuntu"] {
        assert_eq!(selected(&plan, "alpha", environment, "L1"), ["whole"], "{environment}");
    }
    assert!(list(&plan, "cells").iter().all(|cell| !cell.contains("test_filter")));
    assert!(list(&plan, "reductions").is_empty());
}

#[test]
fn a_partial_path_list_is_planned_as_ordinary_scope() {
    let library = edited("alpha/lib/src/lib.rs", "n * 2", "n + n");
    let case = edited("alpha/lib/tests/l1/cases.rs", "alpha::double(3)", "alpha::double(1 + 2)");
    let change = Change::new(&[("alpha/lib/src/lib.rs", Some(&library)), ("alpha/lib/tests/l1/cases.rs", Some(&case))]);
    let request = SelectRequest { files: vec!["alpha/lib/tests/l1/cases.rs".to_owned()], ..change.request() };
    let outcome = change.select(&request);
    assert_ordinary(&plan_of(&outcome), "source change in alpha/lib/tests/l1/cases.rs");
    assert!(
        outcome.diagnostics.iter().any(|line| line.contains("alpha/lib/src/lib.rs differs from the base and is not in the change list")),
        "{:?}",
        outcome.diagnostics
    );
}

/// Real Git objects, a rename Git reports as one, and Cargo's own metadata
/// lead to the plan the in-memory sides do.
#[test]
fn two_commits_plan_what_the_same_trees_in_memory_do() {
    let main = edited("alpha/lib/tests/l1/main.rs", "mod cases;", "mod renamed;");
    let terminal = edited("alpha/lib/tests/level2/level2_terminal.rs", "true", "1 < 2");
    let change = Change::new(&[
        ("alpha/lib/tests/l1/cases.rs", None),
        ("alpha/lib/tests/l1/renamed.rs", Some(original("alpha/lib/tests/l1/cases.rs"))),
        ("alpha/lib/tests/l1/main.rs", Some(&main)),
        ("alpha/lib/tests/level2/level2_terminal.rs", Some(&terminal)),
    ]);
    let committed = Committed::new(&change);
    let request = committed.request();
    assert_eq!(request.renamed_from, ["alpha/lib/tests/l1/cases.rs"]);
    let (real, memory) = (committed.select(&request), change.plan());
    assert_eq!(selected(&real, "alpha", LINUX, "L1"), ["binary alpha::l1"]);
    assert_eq!(selected(&real, "alpha", LINUX, "L2"), ["exact alpha::level2 level2_terminal::draws"]);
    let cells = |plan: &Object| -> Vec<Object> { list(plan, "cells").iter().map(|cell| cell.without("build")).collect() };
    assert_eq!(cells(&real), cells(&memory));
    let kept = |plan: &Object| -> Vec<Vec<String>> { ["reduced_packages", "source_packages"].map(|key| texts(plan, key)).to_vec() };
    assert_eq!(kept(&real), kept(&memory));
}

#[test]
fn uncommitted_changes_are_part_of_the_head() {
    let committed = Committed::new(&Change::new(&[("scratch/readme.txt", Some("still nothing\n"))]));
    let path = "alpha/lib/tests/l1/cases.rs";
    committed.repository.write(path, &edited(path, "alpha::double(3)", "alpha::double(1 + 2)"));
    committed.repository.write("alpha/lib/tests/l1/fresh.rs", "#[test]\nfn fresh() {}\n");
    committed.repository.write("alpha/lib/tests/l1/main.rs", &format!("mod fresh;\n{}", original("alpha/lib/tests/l1/main.rs")));
    assert!(checkout_departure(&committed.root, &committed.head).unwrap().is_some());
    let mut request = committed.request();
    request.files.extend([path, "alpha/lib/tests/l1/fresh.rs", "alpha/lib/tests/l1/main.rs"].map(str::to_owned));
    let plan = committed.select(&request);
    assert_eq!(selected(&plan, "alpha", LINUX, "L1"), ["binary alpha::l1"], "`mod fresh;` is outside every function");
    // An untracked file the list leaves out makes the list incomplete.
    request.files.retain(|path| !path.ends_with("fresh.rs"));
    assert_eq!(selected(&committed.select(&request), "alpha", LINUX, "L1"), ["whole"]);
}

#[test]
fn an_unavailable_analysis_plans_ordinary_scope_and_shares_nothing() {
    let mut change = Change::edit("alpha/lib/tests/l1/cases.rs", "alpha::double(3)", "alpha::double(1 + 2)");
    let request = change.request();
    let context = prepare_context(
        &ContextRequest {
            repository: Some(RepositoryIdentity { repository_id: 1, integration_ref: "refs/heads/main".to_owned() }),
            base: Some(ObjectId(BASE.to_owned())),
            head: ObjectId(HEAD.to_owned()),
            tree: ObjectId(TREE.to_owned()),
            diff_kind: DiffKind::Computed,
            changed: request.files.clone(),
            deleted: Vec::new(),
            renamed_from: Vec::new(),
            event: "pull_request".to_owned(),
            request_mode: None,
            full_workspace: false,
            all_environments: false,
            environments: Vec::new(),
            whole_run_proof: None,
            post_merge_proof: None,
            resolved_plan_version: 14,
            policy_date: today(),
            worktree_preview: false,
            partial_paths: false,
            release: false,
        },
        &change.head,
    )
    .expect("a context");
    let control = change.select(&request);
    assert_eq!(control.withheld, None);
    assert!(selection_claim(&context, &control).expect("a claim").is_some());

    let cases: [(&str, Duration, Option<TreeAnswer>, &str); 3] = [
        ("a spent budget", Duration::ZERO, None, "ran out of time before alpha"),
        ("no objects", ANALYSIS_BUDGET, Some(|| Ok(None)), "the base's files are not all available"),
        (
            "a failed read",
            ANALYSIS_BUDGET,
            Some(|| Err(ci_planner::PlanError::runtime("the pack is corrupt"))),
            "the pack is corrupt",
        ),
    ];
    for (label, budget, tree, why) in cases {
        (change.budget, change.tree) = (Some(budget), tree);
        let outcome = change.select(&request);
        assert_ordinary(&plan_of(&outcome), "source change in alpha/lib/tests/l1/cases.rs");
        assert_eq!(outcome.withheld, Some(Unpublishable::AnalysisUnavailable), "{label}");
        assert!(outcome.diagnostics.iter().any(|line| line.contains(why)), "{label}: {:?}", outcome.diagnostics);
        assert_eq!(selection_claim(&context, &outcome).expect("no claim"), None, "{label}");
        let text = ci_planner::doc::canonical(&outcome.plan);
        assert!(!text.contains("ran out of time") && !text.contains("corrupt"), "{label}: a plan states no local accident");
    }
}

#[test]
fn a_prohibited_narrowed_cell_is_prohibited_rather_than_reduced() {
    let change = Change::edit("alpha/lib/tests/l1/cases.rs", "alpha::double(3)", "alpha::double(1 + 2)");
    let mut request = change.request();
    request.prohibitions.insert(
        MACOS,
        ci_planner::obj! { "owner" => "@o", "reason" => "no runner", "expiry" => "2027-01-31", "source" => "a.toml" },
    );
    let plan = plan_of(&change.select(&request));
    let held = cell(&plan, "alpha", MACOS, "L1").unwrap();
    assert_eq!(held.str_of("state"), Some("prohibited"));
    assert!(!held.contains("test_filter"));
    assert_eq!(selected(&plan, "alpha", LINUX, "L1"), ["exact alpha::l1 cases::three"], "the control");
    assert!(!reductions(&plan, "alpha").contains(&"macos-latest L1 filtered".to_owned()));
    assert!(reductions(&plan, "alpha").contains(&"ubuntu-latest L1 filtered".to_owned()));
}

#[test]
fn one_cell_keeps_a_helper_a_document_reader_and_a_maintenance_check() {
    let mut claims = registered_companions("repo-deps");
    claims.push("sweep".to_owned());
    let manifest = format!(
        "[package]\nname = \"repo-deps\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[package.metadata.ci.tests]\ntiers = [\"L1\"]\nrequires-toolchain = true\ncompanion-suites = {}\n",
        suite_list(&claims)
    );
    let stubs = sweep::SWEEP.inputs();
    let mut extra: Vec<(&str, &str)> = stubs.iter().map(|path| (*path, "# fixture\n")).collect();
    extra.extend([
        DISTRIBUTION_RECIPE,
        ("tools/test-toolkit/justfile", "archive-path-guard:\n"),
        ("Cargo.toml", "[workspace]\nresolver = \"3\"\nmembers = [\"alpha/lib\", \"beta/lib\", \"scripts\"]\n"),
        ("scripts/Cargo.toml", &manifest),
        ("scripts/src/lib.rs", "pub fn one() -> u32 {\n    1\n}\n"),
        (
            "scripts/tests/l1.rs",
            "fn helper() -> u32 {\n    1\n}\n\n#[test]\nfn helped() {\n    assert_eq!(helper(), 1);\n}\n\n#[test]\nfn reads() {\n    assert!(include_str!(\"../../scratch/readme.txt\").len() > 0);\n}\n\n#[test]\nfn neither() {}\n",
        ),
    ]);
    let source = extra.last().unwrap().1.replace("    1\n", "    2 - 1\n");
    let change = Change::over(
        &extra,
        &[
            ("scripts/tests/l1.rs", Some(&source)),
            ("scratch/readme.txt", Some("a test reads this\n")),
            ("scripts/sweep.sh", Some("# another fixture\n")),
        ],
    );
    let plan = change.plan();
    let companions = |environment: &str| -> Vec<String> {
        list(cell(&plan, "repo-deps", environment, "L1").unwrap(), "companions")
            .iter()
            .filter_map(|companion| companion.str_of("name").map(str::to_owned))
            .collect()
    };
    assert_eq!(
        selected(&plan, "repo-deps", LINUX, "L1"),
        ["exact repo-deps::l1 helped", "exact repo-deps::l1 reads"],
        "{}",
        reason(&plan, "repo-deps")
    );
    assert!(companions(LINUX).contains(&"sweep".to_owned()), "{:?}", companions(LINUX));
    assert_eq!(companions(LINUX).iter().filter(|name| *name == "sweep").count(), 1);
    // The document is a Linux input; the check runs wherever its suite does.
    assert_eq!(selected(&plan, "repo-deps", MACOS, "L1"), ["exact repo-deps::l1 helped"]);
    assert_eq!(companions(MACOS), ["sweep"]);
    for environment in [LINUX, MACOS] {
        let held = cell(&plan, "repo-deps", environment, "L1").unwrap();
        assert_eq!(held.str_of("filter_kind"), Some("test-code"), "{environment}");
        assert!(!held.contains("companions_only"), "{environment}: its Cargo tests run");
    }
    let why = reason(&plan, "repo-deps");
    assert!(why.contains("maintenance input scripts/sweep.sh changed") && why.contains("only test code"), "{why}");
    assert_eq!(gates(&plan, "repo-deps"), ["lint", "L1"]);
}

// ---------------------------------------------------------------------------
// What the merge of a narrowed pull request restores
// ---------------------------------------------------------------------------

/// The push that merges a change: its pull request proved Linux on this tree,
/// except for `reduced`'s ordinary work.
pub(crate) fn push(reduced: Option<&str>) -> SelectRequest {
    SelectRequest {
        today: Some(today()),
        resolved_plan: true,
        head: HEAD.to_owned(),
        base: ci_planner::NULL_OID.to_owned(),
        event: Some("push".to_owned()),
        proven_event: Some("pull_request".to_owned()),
        full_recovery_anchors: Some("policy-uncertified".to_owned()),
        reduced_packages: reduced.map(|text| text.as_bytes().to_vec()),
        ..SelectRequest::default()
    }
}

#[test]
fn a_narrowed_packages_whole_linux_work_is_restored_beside_the_proven_rest() {
    let change = Change::edit("alpha/lib/tests/l1/cases.rs", "alpha::double(3)", "alpha::double(1 + 2)");
    let list_of = ci_planner::doc::canonical(change.plan().get("reduced_packages").unwrap());
    assert_eq!(list_of, r#"["alpha"]"#);
    let plan = plan_of(&change.select(&push(Some(&list_of))));

    assert_eq!(texts(&plan, "restored"), ["alpha"]);
    // Exactly what a push without the proof plans for the package on Linux,
    // the browser tier and compile check the pull request left out included.
    let unproven = plan_of(&change.select(&SelectRequest { proven_event: None, ..push(None) }));
    let linux = |plan: &Object, package: &str| -> Vec<Object> {
        let mine = |cell: &&&Object| cell.str_of("package") == Some(package) && cell.str_of("environment") == Some(LINUX);
        list(plan, "cells").iter().filter(mine).map(|cell| cell.without("selection_reason")).collect()
    };
    assert_eq!(gates(&plan, "alpha"), ["lint", "check", "L1", "L2", "browser"]);
    assert_eq!(linux(&plan, "alpha"), linux(&unproven, "alpha"));
    assert_eq!(linux(&plan, "beta"), Vec::<Object>::new(), "its Linux work was proven whole");
    assert!(list(&plan, "cells").iter().all(|cell| !cell.contains("test_filter")));
    let windows = |package: &str| cell(&plan, package, "windows-latest", "L1").is_some();
    assert!(windows("alpha") && windows("beta"), "every other environment is planned as before");

    let names = |member: &str| -> Vec<&str> { list(&plan, member).iter().filter_map(|entry| entry.str_of("name")).collect() };
    assert!(names("environments").contains(&LINUX) && !names("proven_environments").contains(&LINUX));
    assert_eq!(names("proven_environments"), [MACOS]);
    assert!(!names("producing_environments").contains(&LINUX), "it is scheduled, not a producer alone");

    // Restored cells reach the archive builds and the dispatch rows.
    let build = cell(&plan, "alpha", LINUX, "L1").unwrap().str_of("build").expect("a build").to_owned();
    assert!(list(&plan, "builds").iter().any(|record| record.str_of("key") == Some(build.as_str())));
    let rows = ci_planner::doc::canonical(plan.get("rows").unwrap());
    assert!(rows.contains(r#""environment":"ubuntu-latest","gate":"browser""#), "{rows}");
    // One package is not the environment's coverage: its anchor still names
    // what every package owes, so nothing certifies Linux from this run.
    let anchors = list(&plan, "coverage_anchors");
    let linux = anchors.iter().find(|row| row.str_of("environment") == Some(LINUX)).expect("a Linux row");
    let owed: BTreeSet<&str> = list(linux, "required_cells").iter().filter_map(|cell| cell.str_of("package")).collect();
    assert_eq!(owed, BTreeSet::from(["alpha", "beta"]));
}

#[test]
fn an_empty_or_absent_list_keeps_the_whole_shortcut() {
    let change = Change::edit("docs/note.md", "a note", "another note");
    let absent = plan_of(&change.select(&push(None)));
    assert!(!absent.contains("restored"));
    assert!(gates(&absent, "alpha").is_empty() && cell(&absent, "alpha", "windows-latest", "L1").is_some());
    assert_eq!(plan_of(&change.select(&push(Some("[]")))), absent);
}

#[test]
fn a_list_that_cannot_be_planned_is_refused_where_it_is_wrong() {
    let change = Change::edit("docs/note.md", "a note", "another note");
    let refused = |request: &SelectRequest| -> String {
        change.try_select(request).expect_err("refused").to_string()
    };
    let list = |text: &str| refused(&push(Some(text)));
    for (text, why) in [
        ("null", "reduced packages: must be an array, found"),
        ("7", "reduced packages: must be an array, found"),
        ("{}", "reduced packages: must be an array, found"),
        (r#"["alpha", 7]"#, "reduced packages: [1] must be a package name, found 7"),
        (r#"[null, 7]"#, "reduced packages: [0] must be a package name, found None"),
        (r#"["alpha", ""]"#, "reduced packages: [1] must be a package name"),
        (r#"["beta", "alpha"]"#, "reduced packages: [1] 'alpha' is out of order or repeated"),
        (r#"["alpha", "alpha"]"#, "reduced packages: [1] 'alpha' is out of order or repeated"),
        (r#"["alpha"] x"#, "reduced packages: invalid JSON"),
        ("", "reduced packages: invalid JSON"),
        (r#"["alpha", "gone"]"#, "restored packages name ['gone'], which are not workspace members"),
    ] {
        let message = list(text);
        assert!(message.contains(why), "{text}: {message}");
    }
    let bytes = SelectRequest { reduced_packages: Some(b"[\"\xff\"]".to_vec()), ..push(None) };
    assert!(refused(&bytes).contains("reduced packages: invalid JSON"));
    let earlier = SelectRequest { plan_generation: Some(12), ..push(Some(r#"["alpha"]"#)) };
    assert!(refused(&earlier).contains("resolved plan version 12 cannot record restored packages"));
    let unproven = SelectRequest { proven_event: None, ..push(Some(r#"["alpha"]"#)) };
    assert!(refused(&unproven).contains("no proven event excused it"), "{}", refused(&unproven));
}
