//! L1 tests for `ci_planner::discovery`.
//!
//! Ported from the retired Python planner suite's `NoResolveFixtureTests`,
//! `ClosureTests`, `NativeClosureTests` (the closure half),
//! `ShadowWorkspaceTests`, `BuildClosureEdgeTests`, `GraphErrorTests`,
//! `PathIdentityTests`, `ReplacementAndLoaderGuardTests`,
//! `MemberGraphRobustnessMatrixTests`, `LoadMetadataBoundaryTests`, and
//! `CargoComparisonTests`. The reference builds its graph fixtures from real
//! `cargo metadata --no-deps` output; here that output is frozen as JSON
//! records of the same shape, and one test compares against Cargo itself.

use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use ci_planner::discovery::{
    self, DependencyKind, MemberGraph, PathStyle, build_closure, declared_target_kinds, direct_dependents,
    load_metadata, member_dependency_graph, member_dependency_graph_in, validate_no_shadow_workspaces,
    workspace_packages,
};
use ci_planner::doc::{Json, Object};
use ci_planner::error::{PlanError, Result};
use ci_planner::host::{Entry, EntryKind, Output, Tools, Workspace};
use ci_planner::obj;
use test_toolkit::{Level, expect_level};

const ROOT: &str = "/fixture/ws";
const CARGO_HOME: &str = "/fixture/cargo-home";

/// A checkout held in memory: repository-relative files plus files outside
/// it by absolute `/`-spelled path.
struct MemoryWorkspace {
    root: PathBuf,
    files: BTreeMap<String, Vec<u8>>,
    external: BTreeMap<String, Vec<u8>>,
}

impl MemoryWorkspace {
    fn new(root: &str) -> Self {
        Self { root: PathBuf::from(root), files: BTreeMap::new(), external: BTreeMap::new() }
    }

    fn file(mut self, path: &str, text: &str) -> Self {
        self.files.insert(path.to_owned(), text.as_bytes().to_vec());
        self
    }

    fn external(mut self, path: &str, text: &str) -> Self {
        self.external.insert(path.to_owned(), text.as_bytes().to_vec());
        self
    }
}

impl Workspace for MemoryWorkspace {
    fn root(&self) -> &Path {
        &self.root
    }

    fn read(&self, path: &str) -> Result<Option<Vec<u8>>> {
        Ok(self.files.get(path).cloned())
    }

    fn list(&self, path: &str) -> Result<Option<Vec<Entry>>> {
        let prefix = if path == "." { String::new() } else { format!("{path}/") };
        let mut entries = BTreeSet::new();
        for file in self.files.keys() {
            let Some(rest) = file.strip_prefix(&prefix) else { continue };
            let entry = match rest.split_once('/') {
                Some((directory, _)) => Entry { name: directory.to_owned(), kind: EntryKind::Dir, link: false },
                None => Entry { name: rest.to_owned(), kind: EntryKind::File, link: false },
            };
            entries.insert(entry);
        }
        Ok((!entries.is_empty() || path == ".").then(|| entries.into_iter().collect()))
    }

    fn kind(&self, path: &str) -> Result<EntryKind> {
        Ok(if self.files.contains_key(path) { EntryKind::File } else { EntryKind::Missing })
    }

    fn read_external(&self, path: &Path) -> Result<Option<Vec<u8>>> {
        let spelled = path.to_string_lossy().replace('\\', "/");
        Ok(self.external.get(&spelled).cloned())
    }
}

/// Answers `cargo metadata` from a canned output, counting calls, with a
/// fixed environment.
struct StubTools {
    metadata: Output,
    calls: Cell<usize>,
    env: BTreeMap<String, String>,
}

impl StubTools {
    fn with_home(home: &str) -> Self {
        Self::answering(0, "{}").env("CARGO_HOME", home)
    }

    fn answering(status: i32, stdout: &str) -> Self {
        Self {
            metadata: Output { status, stdout: stdout.as_bytes().to_vec(), stderr: Vec::new() },
            calls: Cell::new(0),
            env: BTreeMap::new(),
        }
    }

    fn env(mut self, name: &str, value: &str) -> Self {
        self.env.insert(name.to_owned(), value.to_owned());
        self
    }
}

impl Tools for StubTools {
    fn cargo_metadata(&self, _root: &Path) -> Result<Output> {
        self.calls.set(self.calls.get() + 1);
        Ok(self.metadata.clone())
    }

    fn git_name_status(&self, _root: &Path, _base: &str, _head: &str) -> Result<Output> {
        panic!("discovery never diffs")
    }

    fn git(&self, _root: &Path, _args: &[&str], _stdin: &[u8]) -> Result<Output> {
        panic!("discovery never runs git")
    }

    fn run(&self, _root: &Path, _program: &str, _args: &[String]) -> Result<Output> {
        panic!("discovery never runs a verifier")
    }

    fn env(&self, name: &str) -> Option<String> {
        self.env.get(name).cloned()
    }
}

/// One `dependencies` entry as `cargo metadata --no-deps` reports it.
fn dependency(name: &str, path: Option<&str>) -> Object {
    obj! {
        "name" => name,
        "source" => Json::Null,
        "req" => "*",
        "kind" => Json::Null,
        "rename" => Json::Null,
        "optional" => false,
        "uses_default_features" => true,
        "features" => Json::Array(Vec::new()),
        "target" => Json::Null,
        "registry" => Json::Null,
        "path" => path.map_or(Json::Null, Json::string),
    }
}

fn with(mut entry: Object, key: &str, value: impl Into<Json>) -> Object {
    entry.insert(key, value.into());
    entry
}

fn strings(items: &[&str]) -> Json {
    ci_planner::doc::strings(items)
}

fn features(pairs: &[(&str, &[&str])]) -> Object {
    pairs.iter().map(|(name, items)| ((*name).to_owned(), strings(items))).collect()
}

/// A member record at `{root}/{directory}`, its ID its name.
fn record(name: &str, directory: &str, features: Object, dependencies: Vec<Object>) -> Object {
    obj! {
        "id" => name,
        "name" => name,
        "manifest_path" => format!("{ROOT}/{directory}/Cargo.toml"),
        "metadata" => Json::Null,
        "dependencies" => Json::Array(dependencies.into_iter().map(Json::Object).collect()),
        "features" => features,
    }
}

fn member_path(directory: &str) -> String {
    format!("{ROOT}/{directory}")
}

fn metadata(records: Vec<Object>) -> Object {
    let ids: Vec<Json> = records.iter().map(|record| record.get("id").cloned().unwrap()).collect();
    obj! {
        "workspace_members" => Json::Array(ids),
        "packages" => Json::Array(records.into_iter().map(Json::Object).collect()),
        "resolve" => Json::Null,
    }
}

/// Members named `name` at `{root}/{name}`, each depending on the members
/// `edges` lists as `(target, kind)` (`declare_dependencies`).
fn declared(names: &[&str], edges: &[(&str, &str, Option<&str>)]) -> Object {
    let records = names
        .iter()
        .map(|name| {
            let dependencies = edges
                .iter()
                .filter(|(source, _, _)| source == name)
                .map(|(_, target, kind)| {
                    with(dependency(target, Some(&member_path(target))), "kind", kind.map_or(Json::Null, Json::string))
                })
                .collect();
            record(name, name, Object::new(), dependencies)
        })
        .collect();
    metadata(records)
}

fn graph_of(metadata: &Object) -> Result<MemberGraph> {
    member_dependency_graph(metadata, &MemoryWorkspace::new(ROOT), &StubTools::with_home(CARGO_HOME))
}

type Edges = BTreeMap<String, BTreeMap<String, BTreeSet<&'static str>>>;

/// A member graph by package ID with kinds spelled `normal`/`dev`/`build`,
/// empty sources dropped (`named_edges`).
fn edges(graph: &MemberGraph) -> Edges {
    graph
        .iter()
        .filter(|(_, targets)| !targets.is_empty())
        .map(|(source, targets)| {
            let targets = targets
                .iter()
                .map(|(target, kinds)| (target.clone(), kinds.iter().map(|kind| kind_name(*kind)).collect()))
                .collect();
            (source.clone(), targets)
        })
        .collect()
}

fn kind_name(kind: DependencyKind) -> &'static str {
    match kind {
        DependencyKind::Normal => "normal",
        DependencyKind::Dev => "dev",
        DependencyKind::Build => "build",
    }
}

/// Hand-written expected edges, kinds unioned per pair (`edge_set`).
fn edge_set(items: &[(&str, &str, &'static str)]) -> Edges {
    let mut expected = Edges::new();
    for (source, target, kind) in items {
        expected
            .entry((*source).to_owned())
            .or_default()
            .entry((*target).to_owned())
            .or_default()
            .insert(*kind);
    }
    expected
}

/// A `/`-spelled absolute path as the host's identity spelling renders it.
fn native(path: &str) -> String {
    path.replace('/', std::path::MAIN_SEPARATOR_STR)
}

fn set(items: &[&str]) -> BTreeSet<String> {
    items.iter().map(|item| (*item).to_owned()).collect()
}

fn runtime_message(result: Result<impl std::fmt::Debug>) -> String {
    match result {
        Err(PlanError::Runtime(message)) => message,
        other => panic!("expected a runtime error, got {other:?}"),
    }
}

/// The unchanged direct dependents of `seed`, sorted: the plan's
/// `reverse_dependencies` for a change to `seed` alone.
fn dependents_of(metadata: &Object, seed: &str) -> Result<Vec<String>> {
    let packages = workspace_packages(metadata)?;
    let graph = graph_of(metadata)?;
    let mut dependents = direct_dependents(&set(&[seed]), &graph, &packages);
    dependents.remove(seed);
    Ok(dependents.into_iter().collect())
}

// --- NoResolveFixtureTests, ClosureTests, NativeClosureTests, BuildClosureEdgeTests

fn no_resolve_fixture() -> Object {
    declared(
        &["alpha-core", "beta-app", "dev-only"],
        &[("beta-app", "alpha-core", None), ("beta-app", "dev-only", Some("dev"))],
    )
}

#[test]
fn no_deps_edges_are_found_without_a_resolve() {
    let metadata = no_resolve_fixture();
    assert_eq!(dependents_of(&metadata, "alpha-core").unwrap(), ["beta-app"]);
}

#[test]
fn a_dev_dependency_edge_is_a_dependent_and_in_the_seeds_build_closure() {
    let metadata = no_resolve_fixture();
    let packages = workspace_packages(&metadata).unwrap();
    let graph = graph_of(&metadata).unwrap();

    assert_eq!(dependents_of(&metadata, "dev-only").unwrap(), ["beta-app"]);
    assert_eq!(build_closure("beta-app", &graph, &packages), set(&["alpha-core", "beta-app", "dev-only"]));
}

#[test]
fn a_seed_selects_its_direct_dependents_only() {
    let metadata = declared(
        &[
            "biscuit-speaks",
            "biscuit-speaks-cli",
            "claudine",
            "claudine-cli",
            "claudine-contract",
            "research",
            "research-cli",
        ],
        &[
            ("biscuit-speaks-cli", "biscuit-speaks", None),
            ("claudine", "biscuit-speaks", None),
            ("claudine-cli", "claudine", None),
            ("claudine-contract", "claudine", None),
            ("research", "biscuit-speaks", None),
            ("research-cli", "research", None),
        ],
    );
    assert_eq!(
        dependents_of(&metadata, "biscuit-speaks").unwrap(),
        ["biscuit-speaks-cli", "claudine", "research"]
    );
}

#[test]
fn a_dependents_build_closure_reaches_its_dependency() {
    let metadata = declared(&["consumer", "native-lib"], &[("consumer", "native-lib", None)]);
    let closure = build_closure("consumer", &graph_of(&metadata).unwrap(), &workspace_packages(&metadata).unwrap());
    assert_eq!(closure, set(&["consumer", "native-lib"]));
}

#[test]
fn build_closure_keeps_seed_dev_dependencies_and_drops_transitive_ones() {
    let metadata = declared(
        &["seed", "normal", "seed-dev", "transitive-dev", "normal-dev"],
        &[
            ("seed", "normal", None),
            ("seed", "seed-dev", Some("dev")),
            ("seed-dev", "transitive-dev", Some("dev")),
            ("normal", "normal-dev", Some("dev")),
        ],
    );
    let closure = build_closure("seed", &graph_of(&metadata).unwrap(), &workspace_packages(&metadata).unwrap());
    assert_eq!(closure, set(&["normal", "seed", "seed-dev"]));
}

#[test]
fn reverse_dependency_map_has_a_key_for_every_package() {
    let metadata = no_resolve_fixture();
    let packages = workspace_packages(&metadata).unwrap();
    let reverse = discovery::reverse_dependency_map(&graph_of(&metadata).unwrap(), &packages);
    assert_eq!(
        reverse,
        BTreeMap::from([
            ("alpha-core".to_owned(), set(&["beta-app"])),
            ("beta-app".to_owned(), set(&[])),
            ("dev-only".to_owned(), set(&["beta-app"])),
        ])
    );
}

// --- workspace_packages and declared_target_kinds

#[test]
fn workspace_packages_keeps_members_in_metadata_order() {
    let mut document = declared(&["b", "a"], &[]);
    let stranger = record("stranger", "stranger", Object::new(), Vec::new());
    document.get_mut("packages").unwrap().as_array_mut().unwrap().insert(0, Json::Object(stranger));
    let packages = workspace_packages(&document).unwrap();
    assert_eq!(packages.ids().collect::<Vec<_>>(), ["b", "a"]);
}

#[test]
fn workspace_packages_refuses_each_malformed_top_level_field() {
    let cases: [(&str, Json, &str); 4] = [
        ("workspace_members", Json::Null, "'workspace_members' must be list, got NoneType: None"),
        ("workspace_members", Json::Array(vec![Json::uint(1)]), "'workspace_members item' must be str, got int: 1"),
        ("packages", Json::string("x"), "'packages' must be list, got str: 'x'"),
        ("packages", Json::Array(vec![Json::uint(1)]), "'packages item' must be dict, got int: 1"),
    ];
    for (field, value, fragment) in cases {
        let mut document = declared(&["a"], &[]);
        document.insert(field, value);
        let message = runtime_message(workspace_packages(&document));
        assert_eq!(message, format!("member dependency graph: metadata: {fragment}"), "{field}");
    }
}

#[test]
fn declared_target_kinds_report_library_flavors_as_lib_in_table_order() {
    let target = |kinds: &[&str]| Json::Object(obj! { "kind" => strings(kinds) });
    let package = obj! {
        "name" => "p",
        "targets" => Json::Array(vec![target(&["bench"]), target(&["cdylib", "rlib"]), target(&["bin"]), target(&["custom-build"])]),
    };
    assert_eq!(declared_target_kinds(&package).unwrap(), ["lib", "bin", "bench"]);
}

#[test]
fn declared_target_kinds_default_to_a_library_when_targets_are_absent_null_or_empty() {
    for targets in [None, Some(Json::Null), Some(Json::Array(Vec::new()))] {
        let mut package = obj! { "name" => "p" };
        if let Some(targets) = targets {
            package.insert("targets", targets);
        }
        assert_eq!(declared_target_kinds(&package).unwrap(), ["lib"]);
    }
}

#[test]
fn declared_target_kinds_refuse_a_targets_value_that_is_not_a_list() {
    let package = obj! { "name" => "p", "targets" => "lib" };
    assert!(runtime_message(declared_target_kinds(&package)).contains("'targets' must be list"));
}

// --- validate_no_shadow_workspaces (ShadowWorkspaceTests)

#[test]
fn a_member_that_redeclares_a_workspace_fails() {
    let workspace = MemoryWorkspace::new(ROOT)
        .file("Cargo.toml", "[workspace]\nmembers = [\"alpha\"]\n")
        .file("alpha/Cargo.toml", "[package]\nname='alpha'\nversion='0.1.0'\n[workspace]\n");
    let metadata = metadata(vec![record("alpha", "alpha", Object::new(), Vec::new())]);

    let message = runtime_message(validate_no_shadow_workspaces(&metadata, &workspace));

    assert!(message.starts_with(
        "nested [workspace] manifests shadow root workspace members: ['alpha/Cargo.toml']. Delete the nested"
    ));
}

#[test]
fn a_standalone_nested_workspace_and_a_plain_member_are_not_shadows() {
    let workspace = MemoryWorkspace::new(ROOT)
        .file("alpha/Cargo.toml", "[package]\nname='alpha'\n")
        .file("tools/Cargo.toml", "[workspace]\nmembers = [\"x\"]\n");
    let metadata = metadata(vec![record("alpha", "alpha", Object::new(), Vec::new())]);
    validate_no_shadow_workspaces(&metadata, &workspace).unwrap();
}

#[test]
fn a_nested_workspace_containing_a_deeper_member_is_a_shadow() {
    let workspace = MemoryWorkspace::new(ROOT)
        .file("area/Cargo.toml", "[workspace]\n")
        .file("zeta/Cargo.toml", "[workspace]\n");
    let metadata = metadata(vec![
        record("lib", "area/lib", Object::new(), Vec::new()),
        record("z", "zeta", Object::new(), Vec::new()),
    ]);
    let message = runtime_message(validate_no_shadow_workspaces(&metadata, &workspace));
    assert!(message.contains("['area/Cargo.toml', 'zeta/Cargo.toml']"), "{message}");
}

// --- GraphErrorTests and MemberGraphRobustnessMatrixTests

/// The reference's `DerivedGraphBase` document, as Cargo reports it: `a`
/// depends on `b` (feature `extra`) and optionally on `c` (enabled by `a`'s
/// default); `b` reaches `c` only through `extra`.
fn base() -> Object {
    let mut document = metadata(vec![
        record(
            "a",
            "a",
            features(&[("c", &["dep:c"]), ("default", &["c"])]),
            vec![
                with(dependency("b", Some(&member_path("b"))), "features", strings(&["extra"])),
                with(dependency("c", Some(&member_path("c"))), "optional", true),
            ],
        ),
        record(
            "b",
            "b",
            features(&[("extra", &["dep:c"])]),
            vec![with(dependency("c", Some(&member_path("c"))), "optional", true)],
        ),
        record("c", "c", Object::new(), Vec::new()),
    ]);
    document.insert("workspace_root", ROOT);
    document
}

fn base_workspace() -> MemoryWorkspace {
    MemoryWorkspace::new(ROOT).file("Cargo.toml", "[workspace]\nmembers = [\"a\", \"b\", \"c\"]\nresolver = \"2\"\n")
}

fn base_graph(metadata: &Object) -> Result<MemberGraph> {
    member_dependency_graph(metadata, &base_workspace(), &StubTools::with_home(CARGO_HOME))
}

fn record_mut<'a>(metadata: &'a mut Object, name: &str) -> &'a mut Object {
    metadata
        .get_mut("packages")
        .and_then(Json::as_array_mut)
        .unwrap()
        .iter_mut()
        .map(|record| record.as_object_mut().unwrap())
        .find(|record| record.get("name").and_then(Json::as_str) == Some(name))
        .unwrap()
}

fn entry_mut<'a>(metadata: &'a mut Object, owner: &str, dependency: &str) -> &'a mut Object {
    record_mut(metadata, owner)
        .get_mut("dependencies")
        .and_then(Json::as_array_mut)
        .unwrap()
        .iter_mut()
        .map(|entry| entry.as_object_mut().unwrap())
        .find(|entry| entry.get("name").and_then(Json::as_str) == Some(dependency))
        .unwrap()
}

fn assert_graph_error(metadata: &Object, fragments: &[&str]) {
    let message = runtime_message(base_graph(metadata));
    assert!(message.starts_with("member dependency graph: "), "{message}");
    for fragment in fragments {
        assert!(message.contains(fragment), "{message:?} lacks {fragment:?}");
    }
}

fn base_edges() -> Edges {
    edge_set(&[("a", "b", "normal"), ("a", "c", "normal"), ("b", "c", "normal")])
}

#[test]
fn the_control_document_is_the_positive_result() {
    assert_eq!(edges(&base_graph(&base()).unwrap()), base_edges());
}

#[test]
fn a_feature_request_naming_no_feature_of_the_member_is_an_error() {
    let mut metadata = base();
    entry_mut(&mut metadata, "a", "b").insert("features", strings(&["nope"]));
    assert_graph_error(&metadata, &["unknown feature 'nope'"]);
}

#[test]
fn dep_syntax_leaves_no_implicit_feature_to_request() {
    let mut metadata = base();
    entry_mut(&mut metadata, "a", "b").insert("features", strings(&["c"]));
    assert_graph_error(&metadata, &["package 'b': unknown feature 'c' (requested by package 'a' dependency 'b')"]);
}

#[test]
fn a_feature_item_naming_an_unknown_dependency_is_an_error() {
    let mut metadata = base();
    record_mut(&mut metadata, "b").insert("features", features(&[("extra", &["dep:c", "zzz/foo"])]));
    assert_graph_error(&metadata, &["package 'b'", "feature 'extra' names unknown dependency 'zzz'"]);
}

#[test]
fn dep_naming_no_dependency_is_an_error() {
    let mut metadata = base();
    record_mut(&mut metadata, "b").insert("features", features(&[("extra", &["dep:zzz"])]));
    assert_graph_error(&metadata, &["package 'b'", "unknown dependency 'zzz' (listed in feature 'extra')"]);
}

#[test]
fn two_members_sharing_a_manifest_directory_are_ambiguous() {
    let mut metadata = base();
    let manifest = record_mut(&mut metadata, "b").get("manifest_path").cloned().unwrap();
    record_mut(&mut metadata, "c").insert("manifest_path", manifest);
    assert_graph_error(&metadata, &["package 'c'", "shares manifest directory", "with member 'b'"]);
}

#[test]
fn a_path_matching_no_member_and_no_manifest_is_an_error() {
    let mut metadata = base();
    entry_mut(&mut metadata, "a", "c").insert("path", format!("{ROOT}/does-not-exist"));
    assert_graph_error(&metadata, &["package 'a' dependency 'c'", "has no Cargo.toml"]);
}

#[test]
fn a_feature_cycle_terminates_with_the_same_edges() {
    let mut metadata = base();
    record_mut(&mut metadata, "b").insert("features", features(&[("extra", &["dep:c", "other"]), ("other", &["extra"])]));
    assert_eq!(edges(&base_graph(&metadata).unwrap()), base_edges());
}

#[test]
fn a_non_member_record_is_not_a_node_and_adds_no_edge() {
    let mut metadata = base();
    let mut stranger = record_mut(&mut metadata, "a").clone();
    stranger.insert("id", "stranger");
    stranger.insert("name", "stranger");
    metadata.get_mut("packages").unwrap().as_array_mut().unwrap().push(Json::Object(stranger));
    let graph = base_graph(&metadata).unwrap();
    assert_eq!(graph.keys().cloned().collect::<BTreeSet<_>>(), set(&["a", "b", "c"]));
    assert_eq!(edges(&graph), base_edges());
}

#[test]
fn a_registry_dependency_named_like_a_member_is_no_edge() {
    let mut metadata = base();
    let entry = entry_mut(&mut metadata, "a", "c");
    entry.insert("source", "registry+https://github.com/rust-lang/crates.io-index");
    entry.insert("path", Json::Null);
    assert_eq!(
        edges(&base_graph(&metadata).unwrap()),
        edge_set(&[("a", "b", "normal"), ("b", "c", "normal")])
    );
}

#[test]
fn a_path_spelled_with_dot_segments_names_the_same_member() {
    let mut metadata = base();
    entry_mut(&mut metadata, "a", "b").insert("path", format!("{ROOT}/c/../b/."));
    assert_eq!(edges(&base_graph(&metadata).unwrap()), base_edges());
}

#[test]
fn an_empty_member_list_is_an_empty_graph() {
    let mut metadata = base();
    metadata.insert("workspace_members", Json::Array(Vec::new()));
    assert!(base_graph(&metadata).unwrap().is_empty());
}

#[test]
fn duplicate_entries_union_their_kinds_in_the_graph() {
    let mut metadata = base();
    let duplicate = with(entry_mut(&mut metadata, "a", "b").clone(), "kind", "dev");
    record_mut(&mut metadata, "a").get_mut("dependencies").unwrap().as_array_mut().unwrap().push(Json::Object(duplicate));
    assert_eq!(
        edges(&base_graph(&metadata).unwrap()),
        edge_set(&[("a", "b", "normal"), ("a", "b", "dev"), ("a", "c", "normal"), ("b", "c", "normal")])
    );
}

enum Outcome {
    Dependents(&'static [&'static str]),
    Error(&'static str),
}

type Edit = Box<dyn Fn(&mut Object)>;

fn package_field(owner: &'static str, field: &'static str, value: Json) -> Edit {
    Box::new(move |metadata| {
        record_mut(metadata, owner).insert(field, value.clone());
    })
}

fn remove_package_field(owner: &'static str, field: &'static str) -> Edit {
    Box::new(move |metadata| {
        record_mut(metadata, owner).remove(field);
    })
}

fn entry_field(owner: &'static str, dependency: &'static str, field: &'static str, value: Json) -> Edit {
    Box::new(move |metadata| {
        entry_mut(metadata, owner, dependency).insert(field, value.clone());
    })
}

fn remove_entry_field(owner: &'static str, dependency: &'static str, field: &'static str) -> Edit {
    Box::new(move |metadata| {
        entry_mut(metadata, owner, dependency).remove(field);
    })
}

fn top(field: &'static str, value: Json) -> Edit {
    Box::new(move |metadata| {
        metadata.insert(field, value.clone());
    })
}

fn drop_top(field: &'static str) -> Edit {
    Box::new(move |metadata| {
        metadata.remove(field);
    })
}

fn json_features(pairs: &[(&str, Json)]) -> Json {
    Json::Object(pairs.iter().map(|(name, items)| ((*name).to_owned(), items.clone())).collect())
}

/// `(label, edit, outcome)`: each load-bearing metadata field absent,
/// `null`, the wrong type, and empty, through the dependents of `c`.
fn matrix() -> Vec<(&'static str, Edit, Outcome)> {
    use Outcome::{Dependents, Error};
    const AB: &[&str] = &["a", "b"];
    vec![
        ("control", Box::new(|_: &mut Object| {}), Dependents(AB)),
        ("features absent", remove_package_field("a", "features"), Error("'features'")),
        ("features null", package_field("a", "features", Json::Null), Error("'features'")),
        ("features wrong type", package_field("a", "features", Json::uint(123)), Error("'features'")),
        (
            "features one element wrong",
            package_field("b", "features", json_features(&[("extra", Json::Array(vec![Json::string("dep:c"), Json::uint(7)]))])),
            Error("extra"),
        ),
        (
            "features every element wrong",
            package_field("b", "features", json_features(&[("extra", Json::Array(vec![Json::uint(7)]))])),
            Error("extra"),
        ),
        ("features empty on a: no default, no c edge", package_field("a", "features", Json::Object(Object::new())), Dependents(&["b"])),
        ("dependencies absent", remove_package_field("a", "dependencies"), Error("'dependencies'")),
        ("dependencies null", package_field("a", "dependencies", Json::Null), Error("'dependencies'")),
        ("dependencies wrong type", package_field("a", "dependencies", Json::string("x")), Error("'dependencies'")),
        ("dependencies one element wrong", package_field("a", "dependencies", Json::Array(vec![Json::uint(123)])), Error("dependencies item")),
        ("dependencies empty but a feature still names a", package_field("a", "dependencies", Json::Array(Vec::new())), Error("unknown dependency 'c'")),
        (
            "dependencies and features empty: no edges from a",
            Box::new(|metadata: &mut Object| {
                let record = record_mut(metadata, "a");
                record.insert("dependencies", Json::Array(Vec::new()));
                record.insert("features", Json::Object(Object::new()));
            }),
            Dependents(&[]),
        ),
        (
            "duplicate entries merge their kinds",
            Box::new(|metadata: &mut Object| {
                let duplicate = with(entry_mut(metadata, "a", "b").clone(), "kind", "dev");
                record_mut(metadata, "a").get_mut("dependencies").unwrap().as_array_mut().unwrap().push(Json::Object(duplicate));
            }),
            Dependents(AB),
        ),
        ("path absent is an external entry", remove_entry_field("a", "c", "path"), Dependents(&["b"])),
        ("path null is an external entry", entry_field("a", "c", "path", Json::Null), Dependents(&["b"])),
        ("path wrong type", entry_field("a", "c", "path", Json::uint(123)), Error("'path'")),
        ("path empty", entry_field("a", "c", "path", Json::string("")), Error("'path' is empty")),
        ("kind absent is normal", remove_entry_field("a", "c", "kind"), Dependents(AB)),
        ("kind null is normal", entry_field("a", "c", "kind", Json::Null), Dependents(AB)),
        ("kind wrong type", entry_field("a", "c", "kind", Json::uint(123)), Error("unsupported dependency kind 123")),
        ("kind unknown", entry_field("a", "c", "kind", Json::string("bogus")), Error("unsupported dependency kind 'bogus'")),
        ("optional absent", remove_entry_field("a", "c", "optional"), Error("'optional'")),
        ("optional null", entry_field("a", "c", "optional", Json::Null), Error("'optional'")),
        ("optional wrong type", entry_field("a", "c", "optional", Json::string("yes")), Error("'optional'")),
        ("uses_default_features absent", remove_entry_field("a", "b", "uses_default_features"), Error("'uses_default_features'")),
        ("uses_default_features null", entry_field("a", "b", "uses_default_features", Json::Null), Error("'uses_default_features'")),
        ("uses_default_features wrong type", entry_field("a", "b", "uses_default_features", Json::uint(1)), Error("'uses_default_features'")),
        ("dependency features absent", remove_entry_field("a", "b", "features"), Error("'features'")),
        ("dependency features null", entry_field("a", "b", "features", Json::Null), Error("'features'")),
        ("dependency features wrong type", entry_field("a", "b", "features", Json::string("extra")), Error("'features'")),
        (
            "dependency features one element wrong",
            entry_field("a", "b", "features", Json::Array(vec![Json::string("extra"), Json::uint(5)])),
            Error("features item"),
        ),
        ("dependency features empty: b no longer reaches c", entry_field("a", "b", "features", Json::Array(Vec::new())), Dependents(&["a"])),
        ("rename absent is the name", remove_entry_field("a", "b", "rename"), Dependents(AB)),
        ("rename null is the name", entry_field("a", "b", "rename", Json::Null), Dependents(AB)),
        ("rename wrong type", entry_field("a", "b", "rename", Json::uint(5)), Error("'rename'")),
        ("workspace_members absent", drop_top("workspace_members"), Error("'workspace_members'")),
        ("workspace_members null", top("workspace_members", Json::Null), Error("'workspace_members'")),
        ("workspace_members wrong type", top("workspace_members", Json::string("a")), Error("'workspace_members'")),
        ("workspace_members one element wrong", top("workspace_members", Json::Array(vec![Json::uint(1)])), Error("workspace_members item")),
        ("resolve garbage is ignored", top("resolve", Json::Object(obj! { "nodes" => "garbage" })), Dependents(AB)),
        ("resolve absent is ignored", drop_top("resolve"), Dependents(AB)),
    ]
}

#[test]
fn every_matrix_cell_has_its_defined_outcome() {
    for (label, edit, outcome) in matrix() {
        let mut metadata = base();
        edit(&mut metadata);
        let packages = workspace_packages(&metadata);
        let result = packages.and_then(|packages| {
            let graph = base_graph(&metadata)?;
            let mut dependents = direct_dependents(&set(&["c"]), &graph, &packages);
            dependents.remove("c");
            Ok(dependents.into_iter().collect::<Vec<_>>())
        });
        match outcome {
            Outcome::Dependents(expected) => assert_eq!(result.unwrap(), expected, "{label}"),
            Outcome::Error(fragment) => {
                let message = runtime_message(result);
                assert!(message.starts_with("member dependency graph: "), "{label}: {message}");
                assert!(message.contains(fragment), "{label}: {message:?} lacks {fragment:?}");
            }
        }
    }
}

#[test]
fn malformed_field_messages_match_the_reference_text() {
    let mut metadata = base();
    entry_mut(&mut metadata, "a", "c").insert("optional", "yes");
    assert_eq!(
        runtime_message(base_graph(&metadata)),
        "member dependency graph: package 'a' dependency 'c': 'optional' must be bool, got str: 'yes'"
    );
    let mut metadata = base();
    record_mut(&mut metadata, "a").remove("features");
    assert_eq!(
        runtime_message(base_graph(&metadata)),
        "member dependency graph: package 'a': 'features' must be dict, got NoneType: None"
    );
}

// --- PathIdentityTests

/// Members at the given directories with `(dependency, path)` edges
/// (`hand_built`); no `workspace_root`, so no replacement file is read.
fn hand_built(members: &[(&str, &str)], edges: &[(&str, &str, &str)]) -> Object {
    let records = members
        .iter()
        .map(|(name, directory)| {
            let dependencies = edges
                .iter()
                .filter(|(source, _, _)| source == name)
                .map(|(_, dependency_name, path)| dependency(dependency_name, Some(path)))
                .collect::<Vec<_>>();
            obj! {
                "id" => *name,
                "name" => *name,
                "manifest_path" => format!("{directory}/Cargo.toml"),
                "features" => Object::new(),
                "dependencies" => Json::Array(dependencies.into_iter().map(Json::Object).collect()),
            }
        })
        .collect();
    metadata(records)
}

#[test]
fn windows_spelling_matches_by_separator_and_case() {
    let metadata = hand_built(&[("a", "C:/Repo/ws/a"), ("b", "C:/Repo/ws/b")], &[("a", "b", "c:\\repo\\ws\\b")]);
    let workspace = MemoryWorkspace::new("C:\\Repo\\ws");
    let graph = member_dependency_graph_in(&metadata, &workspace, &StubTools::with_home(CARGO_HOME), PathStyle::Windows);
    assert_eq!(edges(&graph.unwrap()), edge_set(&[("a", "b", "normal")]));
}

#[test]
fn unix_spelling_never_folds_case() {
    let metadata = hand_built(&[("a", "/Fixture/ws/a"), ("b", "/Fixture/ws/b")], &[("a", "b", "/Fixture/ws/B")]);
    let workspace = MemoryWorkspace::new("/Fixture/ws");
    let graph = member_dependency_graph_in(&metadata, &workspace, &StubTools::with_home(CARGO_HOME), PathStyle::Posix);
    assert!(runtime_message(graph).contains("package 'a' dependency 'b'"));
}

#[test]
fn a_member_is_never_matched_by_name() {
    let metadata = hand_built(&[("a", "/Fixture/ws/a"), ("b", "/Fixture/ws/b")], &[("a", "b", "/elsewhere/b")]);
    let workspace = MemoryWorkspace::new("/Fixture/ws");
    let graph = member_dependency_graph_in(&metadata, &workspace, &StubTools::with_home(CARGO_HOME), PathStyle::Posix);
    assert_eq!(
        runtime_message(graph),
        "member dependency graph: package 'a' dependency 'b': path dependency /elsewhere/b has no Cargo.toml"
    );
}

// --- Activation rules on synthetic `--no-deps` records (the RULE_CASES the
// reference also checks against Cargo's own resolve)

const OPTIONAL_B_FEATURE: (&str, &[&str]) = ("b", &["dep:b"]);

fn optional(name: &str) -> Object {
    with(dependency(name, Some(&member_path(name))), "optional", true)
}

/// `b` with `extra = ["dep:c"]` and an optional `c`.
fn b_with_extra() -> Object {
    record("b", "b", features(&[("extra", &["dep:c"])]), vec![optional("c")])
}

fn leaf(name: &str) -> Object {
    record(name, name, Object::new(), Vec::new())
}

#[test]
fn a_default_feature_enables_an_optional_member_dependency() {
    let a = record("a", "a", features(&[OPTIONAL_B_FEATURE, ("default", &["b"])]), vec![optional("b")]);
    let graph = graph_of(&metadata(vec![a, leaf("b"), leaf("c")])).unwrap();
    assert_eq!(edges(&graph), edge_set(&[("a", "b", "normal")]));
}

#[test]
fn an_optional_dependency_no_feature_enables_is_inactive() {
    let a = record("a", "a", features(&[OPTIONAL_B_FEATURE]), vec![optional("b")]);
    assert_eq!(edges(&graph_of(&metadata(vec![a, leaf("b"), leaf("c")])).unwrap()), Edges::new());
}

#[test]
fn dep_syntax_activates_the_dependency_only_when_its_feature_is_on() {
    let on = record("a", "a", features(&[("default", &["fast"]), ("fast", &["dep:b"])]), vec![optional("b")]);
    let off = record("a", "a", features(&[("fast", &["dep:b"])]), vec![optional("b")]);
    assert_eq!(edges(&graph_of(&metadata(vec![on, leaf("b"), leaf("c")])).unwrap()), edge_set(&[("a", "b", "normal")]));
    assert_eq!(edges(&graph_of(&metadata(vec![off, leaf("b"), leaf("c")])).unwrap()), Edges::new());
}

#[test]
fn a_feature_request_and_its_weak_form_both_activate_the_dependency() {
    for item in ["b/extra", "b?/extra"] {
        let a = record("a", "a", features(&[OPTIONAL_B_FEATURE, ("default", &[item])]), vec![optional("b")]);
        let graph = graph_of(&metadata(vec![a, b_with_extra(), leaf("c")])).unwrap();
        assert_eq!(edges(&graph), edge_set(&[("a", "b", "normal"), ("b", "c", "normal")]), "{item}");
    }
}

#[test]
fn only_the_strong_form_turns_on_the_same_named_feature() {
    for (item, z_edge) in [("b/extra", true), ("b?/extra", false)] {
        let a = record(
            "a",
            "a",
            features(&[("b", &["dep:b", "dep:z"]), ("default", &[item])]),
            vec![optional("b"), optional("z")],
        );
        let graph = graph_of(&metadata(vec![a, b_with_extra(), leaf("c"), leaf("z")])).unwrap();
        let mut expected = vec![("a", "b", "normal"), ("b", "c", "normal")];
        if z_edge {
            expected.push(("a", "z", "normal"));
        }
        assert_eq!(edges(&graph), edge_set(&expected), "{item}");
    }
}

#[test]
fn a_renamed_dependency_is_keyed_by_its_rename() {
    let bee = with(optional("b"), "rename", "bee");
    let a = record("a", "a", features(&[("bee", &["dep:bee"]), ("default", &["bee/extra"])]), vec![bee]);
    let graph = graph_of(&metadata(vec![a, b_with_extra(), leaf("c")])).unwrap();
    assert_eq!(edges(&graph), edge_set(&[("a", "b", "normal"), ("b", "c", "normal")]));
}

#[test]
fn a_member_keeps_its_own_default_despite_an_incoming_default_features_false() {
    let a = record("a", "a", Object::new(), vec![with(dependency("b", Some(&member_path("b"))), "uses_default_features", false)]);
    let b = record("b", "b", features(&[("default", &["dep:c"])]), vec![optional("c")]);
    let graph = graph_of(&metadata(vec![a, b, leaf("c")])).unwrap();
    assert_eq!(edges(&graph), edge_set(&[("a", "b", "normal"), ("b", "c", "normal")]));
}

#[test]
fn a_dev_dependency_beside_an_inactive_optional_one_is_dev_only() {
    let dev = with(dependency("b", Some(&member_path("b"))), "kind", "dev");
    let a = record("a", "a", features(&[OPTIONAL_B_FEATURE]), vec![optional("b"), dev]);
    let graph = graph_of(&metadata(vec![a, leaf("b"), leaf("c")])).unwrap();
    assert_eq!(edges(&graph), edge_set(&[("a", "b", "dev")]));
}

#[test]
fn a_dependency_cycle_through_a_dev_dependency_terminates_with_both_edges() {
    let metadata = declared(&["a", "b", "c"], &[("a", "b", Some("dev")), ("b", "a", None)]);
    assert_eq!(edges(&graph_of(&metadata).unwrap()), edge_set(&[("a", "b", "dev"), ("b", "a", "normal")]));
}

const OUTSIDE: &str = "/fixture/outside";

fn outside_member_a() -> Object {
    record("a", "a", Object::new(), vec![dependency("outside", Some(OUTSIDE))])
}

fn outside_graph(manifest: &str) -> Result<MemberGraph> {
    let workspace = MemoryWorkspace::new(ROOT).external(&format!("{OUTSIDE}/Cargo.toml"), manifest);
    let metadata = metadata(vec![outside_member_a(), b_with_extra(), leaf("c")]);
    member_dependency_graph(&metadata, &workspace, &StubTools::with_home(CARGO_HOME))
}

const OUTSIDE_HEADER: &str = "[package]\nname = \"outside\"\nversion = \"0.1.0\"\nedition = \"2021\"\n";

#[test]
fn an_outside_local_package_feeds_a_feature_request_onto_a_member() {
    let manifest = format!("{OUTSIDE_HEADER}[dependencies]\nb = {{ path = \"../ws/b\", features = [\"extra\"] }}\n");
    assert_eq!(edges(&outside_graph(&manifest).unwrap()), edge_set(&[("b", "c", "normal")]));
}

#[test]
fn an_outside_package_inheriting_a_workspace_dependency_feeds_the_same_request() {
    let manifest = format!(
        "[workspace]\n[workspace.dependencies]\nb = {{ path = \"../ws/b\", features = [\"extra\"] }}\n\
         {OUTSIDE_HEADER}[dependencies]\nb = {{ workspace = true }}\n"
    );
    assert_eq!(edges(&outside_graph(&manifest).unwrap()), edge_set(&[("b", "c", "normal")]));
}

#[test]
fn an_outside_packages_dev_dependency_requests_nothing() {
    let manifest = format!("{OUTSIDE_HEADER}[dev-dependencies]\nb = {{ path = \"../ws/b\", features = [\"extra\"] }}\n");
    assert_eq!(edges(&outside_graph(&manifest).unwrap()), Edges::new());
}

#[test]
fn an_outside_package_between_two_members_is_not_bridged_into_an_edge() {
    let manifest = format!("{OUTSIDE_HEADER}[dependencies]\nb = {{ path = \"../ws/b\" }}\n");
    assert_eq!(edges(&outside_graph(&manifest).unwrap()), Edges::new());
}

#[test]
fn a_cycle_through_an_outside_package_terminates() {
    let manifest = format!(
        "{OUTSIDE_HEADER}[dependencies]\na = {{ path = \"../ws/a\" }}\nb = {{ path = \"../ws/b\", features = [\"extra\"] }}\n"
    );
    assert_eq!(edges(&outside_graph(&manifest).unwrap()), edge_set(&[("b", "c", "normal")]));
}

#[test]
fn an_outside_manifest_with_a_duplicate_key_is_refused() {
    let manifest = format!("{OUTSIDE_HEADER}[dependencies]\nb = \"1\"\nb = \"2\"\n");
    let message = runtime_message(outside_graph(&manifest));
    assert!(
        message.starts_with(&format!(
            "member dependency graph: package 'a' dependency 'outside': cannot read {}",
            native(OUTSIDE)
        )),
        "{message}"
    );
}

// --- ReplacementAndLoaderGuardTests

fn replacement_metadata() -> Object {
    let mut document = hand_built(
        &[("a", &member_path("a")), ("b", &member_path("b"))],
        &[("a", "b", &member_path("b"))],
    );
    document.insert("workspace_root", ROOT);
    document
}

fn root_manifest(extra: &str) -> String {
    format!("[workspace]\nmembers = [\"a\", \"b\"]\n{extra}")
}

fn replacement_graph(workspace: &MemoryWorkspace) -> Result<MemberGraph> {
    member_dependency_graph(&replacement_metadata(), workspace, &StubTools::with_home(CARGO_HOME))
}

#[test]
fn control_without_a_replacement_resolves() {
    let workspace = MemoryWorkspace::new(ROOT).file("Cargo.toml", &root_manifest(""));
    assert_eq!(edges(&replacement_graph(&workspace).unwrap()), edge_set(&[("a", "b", "normal")]));
}

#[test]
fn patching_a_member_by_name_is_refused() {
    let workspace = MemoryWorkspace::new(ROOT).file("Cargo.toml", &root_manifest("[patch.crates-io]\nb = { path = \"b\" }\n"));
    assert_eq!(
        runtime_message(replacement_graph(&workspace)),
        format!(
            "member dependency graph: {}: [patch]/[replace] of 'b' could map a dependency onto a \
             workspace member, which the planner's path matching cannot see",
            native(&format!("{ROOT}/Cargo.toml"))
        )
    );
}

#[test]
fn patching_another_name_onto_a_member_directory_is_refused() {
    let workspace =
        MemoryWorkspace::new(ROOT).file("Cargo.toml", &root_manifest("[patch.crates-io]\nother = { path = \"b\" }\n"));
    assert!(runtime_message(replacement_graph(&workspace)).contains("[patch]/[replace] of 'other'"));
}

#[test]
fn replacing_a_member_is_refused() {
    let workspace = MemoryWorkspace::new(ROOT).file("Cargo.toml", &root_manifest("[replace]\n\"b:0.1.0\" = { path = \"b\" }\n"));
    assert!(runtime_message(replacement_graph(&workspace)).contains("[patch]/[replace] of 'b'"));
}

#[test]
fn a_patch_of_a_non_member_is_allowed() {
    let workspace = MemoryWorkspace::new(ROOT).file("Cargo.toml", &root_manifest("[patch.crates-io]\nzzz = { path = \"zzz\" }\n"));
    assert_eq!(edges(&replacement_graph(&workspace).unwrap()), edge_set(&[("a", "b", "normal")]));
}

#[test]
fn a_config_override_is_refused_from_cargo_home_from_the_workspace_and_from_above_it() {
    let patch = "[patch.crates-io]\nb = { path = \"b\" }\n";
    let from_home = MemoryWorkspace::new(ROOT).file("Cargo.toml", &root_manifest("")).external(&format!("{CARGO_HOME}/config.toml"), patch);
    assert!(runtime_message(replacement_graph(&from_home)).contains("config.toml"));

    let from_workspace = MemoryWorkspace::new(ROOT).file("Cargo.toml", &root_manifest("")).file(".cargo/config.toml", patch);
    assert!(runtime_message(replacement_graph(&from_workspace)).contains("[patch]/[replace] of 'b'"));

    let above = MemoryWorkspace::new(ROOT).file("Cargo.toml", &root_manifest("")).external("/fixture/.cargo/config", patch);
    assert!(runtime_message(replacement_graph(&above)).contains("[patch]/[replace] of 'b'"));
}

#[test]
fn cargo_home_falls_back_to_home_dot_cargo() {
    let patch = "[patch.crates-io]\nb = { path = \"b\" }\n";
    let workspace = MemoryWorkspace::new(ROOT).file("Cargo.toml", &root_manifest("")).external("/home/dev/.cargo/config.toml", patch);
    let tools = StubTools::answering(0, "{}").env("CARGO_HOME", "").env("HOME", "/home/dev").env("USERPROFILE", "/home/dev");
    let message = runtime_message(member_dependency_graph(&replacement_metadata(), &workspace, &tools));
    assert!(message.contains("[patch]/[replace] of 'b'"), "{message}");
}

#[test]
fn a_replacement_file_that_is_not_toml_is_a_graph_error() {
    let workspace = MemoryWorkspace::new(ROOT).file("Cargo.toml", "[patch.crates-io]\nb = \n");
    let message = runtime_message(replacement_graph(&workspace));
    assert!(message.starts_with("member dependency graph: workspace replacements: cannot read "), "{message}");
}

// --- LoadMetadataBoundaryTests

#[test]
fn load_metadata_returns_cargos_document() {
    let tools = StubTools::answering(0, r#"{"packages": []}"#);
    let metadata = load_metadata(&MemoryWorkspace::new("/x"), &tools).unwrap();
    assert_eq!(metadata, obj! { "packages" => Json::Array(Vec::new()) });
    assert_eq!(tools.calls.get(), 1);
}

#[test]
fn a_cargo_failure_propagates_without_a_second_attempt() {
    let tools = StubTools::answering(101, "");
    let message = runtime_message(load_metadata(&MemoryWorkspace::new("/x"), &tools));
    assert_eq!(
        message,
        "Command '['cargo', 'metadata', '--no-deps', '--offline', '--format-version', '1']' returned non-zero exit status 101."
    );
    assert_eq!(tools.calls.get(), 1, "there is no fallback to a full resolve");
}

#[test]
fn trailing_content_after_the_document_is_rejected() {
    let tools = StubTools::answering(0, r#"{"packages": []} garbage"#);
    assert!(runtime_message(load_metadata(&MemoryWorkspace::new("/x"), &tools)).starts_with("cargo metadata: "));
}

#[test]
fn load_metadata_refuses_empty_duplicate_keyed_and_non_object_output() {
    for stdout in ["", r#"{"a": 1, "a": 2}"#, "[]"] {
        let tools = StubTools::answering(0, stdout);
        let message = runtime_message(load_metadata(&MemoryWorkspace::new("/x"), &tools));
        assert!(message.starts_with("cargo metadata: "), "{stdout:?}: {message}");
    }
}

// --- The corpus's recorded `cargo metadata` document

#[test]
fn the_corpus_metadata_document_yields_its_two_package_graph() {
    let root = tempfile::tempdir().unwrap();
    let root_text = root.path().to_string_lossy().into_owned();
    let escaped = root_text.replace('\\', "\\\\");
    let blob = include_str!(
        "../../../tests/fixtures/reference/blobs/4e008bafd11c3783b2532026bea63a74fa6bba8a4cb937eaa64f03542bc1ada2"
    );
    let tools = StubTools::answering(0, &blob.replace("{root}", &escaped)).env("CARGO_HOME", CARGO_HOME);
    let workspace = MemoryWorkspace::new(&root_text);

    let metadata = load_metadata(&workspace, &tools).unwrap();
    let packages = workspace_packages(&metadata).unwrap();
    let graph = member_dependency_graph(&metadata, &workspace, &tools).unwrap();

    let name_of = |id: &str| packages.get(id).unwrap().get("name").and_then(Json::as_str).unwrap().to_owned();
    let names: Vec<String> = packages.ids().map(name_of).collect();
    assert_eq!(names, ["alpha-core", "beta-app"]);
    let named: BTreeMap<String, Vec<String>> = graph
        .iter()
        .map(|(source, targets)| (name_of(source), targets.keys().map(|target| name_of(target)).collect()))
        .collect();
    assert_eq!(
        named,
        BTreeMap::from([("alpha-core".to_owned(), vec![]), ("beta-app".to_owned(), vec!["alpha-core".to_owned()])])
    );
}

// --- CargoComparisonTests (needs Cargo)

fn cargo_available() -> bool {
    std::process::Command::new("cargo")
        .arg("--version")
        .output()
        .is_ok_and(|output| output.status.success())
}

fn cargo_metadata_at(workspace: &Path, home: &Path, no_deps: bool) -> Object {
    let mut command = std::process::Command::new("cargo");
    command.args(["metadata", "--offline", "--format-version", "1"]).current_dir(workspace).env("CARGO_HOME", home);
    if no_deps {
        command.arg("--no-deps");
    }
    let output = command.output().unwrap();
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    match evidence_client::canonical::load_strict(&output.stdout, usize::MAX).unwrap() {
        Json::Object(metadata) => metadata,
        other => panic!("not an object: {other:?}"),
    }
}

/// Cargo's own member-to-member edges from a full resolve, by package name.
fn resolved_edges(full: &Object) -> Edges {
    let members: BTreeSet<&str> = full.get("workspace_members").and_then(Json::as_array).unwrap().iter().filter_map(Json::as_str).collect();
    let names: BTreeMap<&str, &str> = full
        .get("packages")
        .and_then(Json::as_array)
        .unwrap()
        .iter()
        .map(|package| {
            let package = package.as_object().unwrap();
            (package.get("id").and_then(Json::as_str).unwrap(), package.get("name").and_then(Json::as_str).unwrap())
        })
        .collect();
    let mut edges = Edges::new();
    let nodes = full.get("resolve").and_then(Json::as_object).and_then(|resolve| resolve.get("nodes")).and_then(Json::as_array).unwrap();
    for node in nodes {
        let node = node.as_object().unwrap();
        let id = node.get("id").and_then(Json::as_str).unwrap();
        if !members.contains(id) {
            continue;
        }
        for dependency in node.get("deps").and_then(Json::as_array).unwrap() {
            let dependency = dependency.as_object().unwrap();
            let target = dependency.get("pkg").and_then(Json::as_str).unwrap();
            if !members.contains(target) {
                continue;
            }
            for kind in dependency.get("dep_kinds").and_then(Json::as_array).unwrap() {
                let kind = match kind.as_object().unwrap().get("kind").and_then(Json::as_str) {
                    None => "normal",
                    Some("dev") => "dev",
                    Some("build") => "build",
                    Some(other) => panic!("unexpected kind {other}"),
                };
                edges.entry(names[id].to_owned()).or_default().entry(names[target].to_owned()).or_default().insert(kind);
            }
        }
    }
    edges
}

#[test]
fn the_derived_graph_equals_cargos_resolve() {
    expect_level!(Level::L1, cargo_available(), "cargo");
    let temporary = tempfile::tempdir().unwrap();
    // Cargo reports canonical paths (`/private/var/…` on macOS).
    let base = std::fs::canonicalize(temporary.path()).unwrap();
    let home = base.join("cargo-home");
    let workspace = base.join("ws");
    std::fs::create_dir_all(&home).unwrap();
    std::fs::create_dir_all(&workspace).unwrap();
    let toolchain = biscuit_test_harness::manifest_dir!().join("../../rust-toolchain.toml");
    std::fs::copy(toolchain, base.join("rust-toolchain.toml")).unwrap();
    std::fs::write(workspace.join("Cargo.toml"), "[workspace]\nmembers = [\"a\", \"b\", \"c\"]\nresolver = \"2\"\n").unwrap();
    let bodies = [
        ("a", "[dependencies]\nb = { path = \"../b\", features = [\"extra\"] }\nc = { path = \"../c\", optional = true }\n[features]\ndefault = [\"c\"]\n[dev-dependencies]\nc = { path = \"../c\" }\n"),
        ("b", "[dependencies]\nc = { path = \"../c\", optional = true }\n[features]\nextra = [\"dep:c\"]\n"),
        ("c", ""),
    ];
    for (name, body) in bodies {
        std::fs::create_dir_all(workspace.join(name).join("src")).unwrap();
        std::fs::write(workspace.join(name).join("src/lib.rs"), "").unwrap();
        std::fs::write(
            workspace.join(name).join("Cargo.toml"),
            format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n{body}"),
        )
        .unwrap();
    }

    let no_deps = cargo_metadata_at(&workspace, &home, true);
    let tools = StubTools::with_home(&home.to_string_lossy());
    let fs = ci_planner::host::FsWorkspace::new(&workspace);
    let graph = member_dependency_graph(&no_deps, &fs, &tools).unwrap();
    let packages = workspace_packages(&no_deps).unwrap();
    let derived: Edges = edges(&graph)
        .into_iter()
        .map(|(source, targets)| {
            let name = |id: &str| packages.get(id).unwrap().get("name").and_then(Json::as_str).unwrap().to_owned();
            (name(&source), targets.into_iter().map(|(target, kinds)| (name(&target), kinds)).collect())
        })
        .collect();

    let expected = edge_set(&[("a", "b", "normal"), ("a", "c", "normal"), ("a", "c", "dev"), ("b", "c", "normal")]);
    assert_eq!(derived, expected);
    assert_eq!(resolved_edges(&cargo_metadata_at(&workspace, &home, false)), derived);
    let caches: Vec<_> = std::fs::read_dir(&home)
        .unwrap()
        .filter_map(|entry| entry.ok().map(|entry| entry.file_name()))
        .filter(|name| name == "registry" || name == "git")
        .collect();
    assert!(caches.is_empty(), "no registry or git cache may appear");
}
