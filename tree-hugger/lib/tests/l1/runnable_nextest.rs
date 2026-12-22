//! The nextest oracle for runnable-test selectors.
//!
//! `fixtures/runnable_nextest/listing.json` is one frozen
//! `cargo nextest list --message-format json` of the fixture package beside
//! it, captured with nextest 0.9.140 (the capture is recorded in
//! `2026-12-04-runnable-test-dependents`'s implementation log). A filter is
//! compiled by `nextest-filtering`, the filterset crate that nextest ships,
//! and matched against every row, so no L1 run compiles the fixture.

use std::collections::HashSet;
use std::path::Path;

use biscuit_test_harness::manifest_dir;
use guppy::graph::cargo::BuildPlatform;
use guppy::graph::PackageGraph;
use nextest_filtering::{BinaryQuery, CompiledExpr, EvalContext, Filterset, FiltersetKind, KnownGroups, ParseContext, TestQuery};
use nextest_metadata::{RustBinaryId, RustTestBinaryKind, TestCaseName};
use serde::Deserialize;
use serde_json::json;

const FIXTURE_PACKAGE: &str = "hug-selector-fixture";
/// A second package in the graph, so a `package()` matcher can miss.
const OTHER_PACKAGE: &str = "hug-selector-other";

#[derive(Debug, Deserialize)]
pub(crate) struct Listing {
    pub nextest: String,
    pub tests: Vec<Row>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct Row {
    pub package: String,
    pub kind: String,
    pub binary: String,
    pub binary_id: String,
    pub test: String,
    pub ignored: bool,
}

/// The frozen listing and a package graph holding its package.
pub(crate) struct Oracle {
    pub listing: Listing,
    graph: PackageGraph,
}

/// The oracle over `listing`, the text of the frozen `listing.json`. Each
/// test includes that file itself, so a change to it selects the test.
pub(crate) fn oracle(listing: &str) -> Oracle {
    let listing: Listing = serde_json::from_str(listing).expect("frozen listing parses");
    let root = manifest_dir!().join("tests/fixtures/runnable_nextest");
    let graph = PackageGraph::from_json(metadata(&root).to_string()).expect("the fixture graph is valid metadata");
    Oracle { listing, graph }
}

/// `cargo metadata` reduced to what a filterset compiles against: package
/// names and ids, and each package's targets (`binary()` must name one).
/// The fixture's targets are those its `Cargo.toml` declares.
fn metadata(root: &Path) -> serde_json::Value {
    let id = |name: &str| format!("path+file:///fixture#{name}@0.0.0");
    let target = |kind: &str, name: &str, src: &str| {
        let crate_type = if kind == "lib" { "lib" } else { "bin" };
        json!({
            "kind": [kind], "crate_types": [crate_type], "name": name, "src_path": root.join(src),
            "edition": "2024", "doc": true, "doctest": kind == "lib", "test": true,
        })
    };
    let package = |name: &str, targets: Vec<serde_json::Value>| {
        json!({
            "name": name, "version": "0.0.0", "id": id(name), "source": null, "dependencies": [],
            "targets": targets,
            "features": {}, "manifest_path": root.join(name).join("Cargo.toml"), "metadata": null, "publish": [],
            "authors": [], "categories": [], "keywords": [], "edition": "2024", "license": null,
            "license_file": null, "description": null, "readme": null, "repository": null, "homepage": null,
            "documentation": null, "links": null, "default_run": null, "rust_version": null,
        })
    };
    let fixture = package(FIXTURE_PACKAGE, vec![
        target("lib", "fixture_lib", "src/lib.rs"),
        target("bin", "fixture_lib", "src/main.rs"),
        target("test", "l1", "tests/suite/main.rs"),
    ]);
    let other = package(OTHER_PACKAGE, vec![target("test", "l1", "other/tests/l1.rs")]);
    let node = |name: &str| json!({ "id": id(name), "dependencies": [], "deps": [], "features": [] });
    json!({
        "packages": [fixture, other],
        "workspace_members": [id(FIXTURE_PACKAGE), id(OTHER_PACKAGE)],
        "workspace_default_members": [id(FIXTURE_PACKAGE), id(OTHER_PACKAGE)],
        "resolve": { "nodes": [node(FIXTURE_PACKAGE), node(OTHER_PACKAGE)], "root": null },
        "target_directory": root.join("target"),
        "version": 1,
        "workspace_root": root,
        "metadata": null,
    })
}

impl Oracle {
    /// The `kind:binary/test` rows `filter` selects, in listing order.
    /// Panics when nextest rejects the filter.
    pub(crate) fn selected(&self, filter: &str) -> Vec<String> {
        let cx = ParseContext::new(&self.graph);
        let filterset = Filterset::parse(filter.to_owned(), &cx, FiltersetKind::Test, &KnownGroups::Known {
            custom_groups: HashSet::new(),
        })
        .unwrap_or_else(|errors| panic!("nextest rejects {filter:?}: {errors:?}"));
        let all = CompiledExpr::ALL;
        let eval = EvalContext { default_filter: &all };
        self.listing
            .tests
            .iter()
            .filter(|row| {
                let package = self.graph.packages().find(|package| package.name() == row.package).expect("listed package");
                let binary_id = RustBinaryId::new(&row.binary_id);
                let kind = RustTestBinaryKind::new(row.kind.clone());
                let test_name = TestCaseName::new(&row.test);
                let binary_query = BinaryQuery {
                    package_id: package.id(),
                    binary_id: &binary_id,
                    binary_name: &row.binary,
                    kind: &kind,
                    platform: BuildPlatform::Target,
                };
                filterset.matches_test(&TestQuery { binary_query, test_name: &test_name }, &eval)
            })
            .map(|row| format!("{}:{}/{}", row.kind, row.binary, row.test))
            .collect()
    }
}

const PACKAGE: &str = "package(=hug-selector-fixture)";


#[test]
fn the_listing_was_captured_with_the_pinned_nextest() {
    let listing = oracle(include_str!("../fixtures/runnable_nextest/listing.json")).listing;
    assert_eq!(listing.nextest, "cargo-nextest 0.9.140");
    let ignored: Vec<&str> = listing.tests.iter().filter(|row| row.ignored).map(|row| row.test.as_str()).collect();
    assert_eq!(ignored, ["checks::ignored"], "an ignored test is still listed");
    assert!(listing.tests.iter().all(|row| row.package == FIXTURE_PACKAGE));
}

#[test]
fn exact_selectors_tell_a_library_from_a_binary_of_the_same_name() {
    let oracle = oracle(include_str!("../fixtures/runnable_nextest/listing.json"));
    let lib = format!("{PACKAGE} & kind(lib) & binary(=fixture_lib) & test(=unit::shared)");
    let bin = format!("{PACKAGE} & kind(bin) & binary(=fixture_lib) & test(=unit::shared)");
    assert_eq!(oracle.selected(&lib), ["lib:fixture_lib/unit::shared"]);
    assert_eq!(oracle.selected(&bin), ["bin:fixture_lib/unit::shared"]);
    // Without its kind the binary name alone is not a target identity.
    let either = format!("{PACKAGE} & binary(=fixture_lib) & test(=unit::shared)");
    assert_eq!(oracle.selected(&either).len(), 2);
}

#[test]
fn an_exact_selector_selects_an_integration_test_by_its_module_path() {
    let oracle = oracle(include_str!("../fixtures/runnable_nextest/listing.json"));
    for (test, want) in [
        ("checks::ordinary", vec!["test:l1/checks::ordinary"]),
        ("checks::ignored", vec!["test:l1/checks::ignored"]),
        // A nonparameterized `rstest` keeps its plain name.
        ("checks::single", vec!["test:l1/checks::single"]),
        // An `rstest` family has no test of its own name.
        ("checks::parses", vec![]),
    ] {
        let filter = format!("{PACKAGE} & kind(test) & binary(=l1) & test(={test})");
        assert_eq!(oracle.selected(&filter), want, "{filter}");
    }
    let other_package = format!("package(={OTHER_PACKAGE}) & kind(test) & binary(=l1) & test(=checks::ordinary)");
    assert!(oracle.selected(&other_package).is_empty());
}

#[test]
fn a_family_selector_stops_at_the_path_boundary() {
    let oracle = oracle(include_str!("../fixtures/runnable_nextest/listing.json"));
    let family = |name: &str| format!("{PACKAGE} & kind(test) & binary(=l1) & test(/^{name}($|::)/)");
    assert_eq!(
        oracle.selected(&family("checks::parses")),
        ["test:l1/checks::parses::case_1", "test:l1/checks::parses::case_2"],
        "the neighboring `parses_more` is not a case of `parses`",
    );
    assert_eq!(oracle.selected(&family("checks::parses_more")), ["test:l1/checks::parses_more::case_1"]);
    assert_eq!(oracle.selected(&family("checks::single")), ["test:l1/checks::single"]);
}

#[test]
fn runtime_names_keep_only_reserved_raw_identifiers() {
    let oracle = oracle(include_str!("../fixtures/runnable_nextest/listing.json"));
    let lib_tests: Vec<&str> = oracle.listing.tests.iter().filter(|row| row.kind == "lib").map(|row| row.test.as_str()).collect();
    // Source `mod r#type { fn r#match, fn r#ordinary, fn r#gen }` and
    // `mod r#plain { fn r#async }`, edition 2024.
    for name in ["r#type::r#match", "r#type::ordinary", "r#type::r#gen", "plain::r#async"] {
        assert!(lib_tests.contains(&name), "{name} in {lib_tests:?}");
    }
    let raw = format!(r"{PACKAGE} & kind(lib) & binary(=fixture_lib) & test(/^r#type::r#match($|::)/)");
    assert_eq!(oracle.selected(&raw), ["lib:fixture_lib/r#type::r#match"]);
}
