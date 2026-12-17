//! Placement cases over real package layouts on disk, read through the
//! inventory and analysis a search uses, and selectors checked against the
//! frozen nextest listing with nextest's own filterset compiler.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};

use guppy::graph::PackageGraph;
use guppy::graph::cargo::BuildPlatform;
use nextest_filtering::{BinaryQuery, CompiledExpr, EvalContext, Filterset, FiltersetKind, KnownGroups, ParseContext, TestQuery};
use nextest_metadata::{RustBinaryId, RustTestBinaryKind, TestCaseName};
use serde_json::json;

use super::{exact_argument, nextest_filter, regex_argument, runtime_identifier};
use crate::blast_radius::{NameMatch, RunnerPlacement, TestPlacement};
use crate::file::query::{Capability, SymbolQuery};
use crate::package::manifest::{CargoTargetKind, RustEdition};
use crate::package::references::inventory::{PackageInventory, PackageScope};
use crate::package::references::resolver::{
    Lookup, PackageResolver, ResolverContext, ResolverInput, TestPlacementFact, UseSite,
};
use crate::shared::{FileSymbolIndex, SymbolRecord};

/// A captured package and each Rust source's analysis.
struct Package {
    _dir: Option<tempfile::TempDir>,
    inventory: PackageInventory,
    indexes: BTreeMap<PathBuf, FileSymbolIndex>,
    resolver: Box<dyn PackageResolver>,
}

impl Package {
    fn write(files: &[(&str, &str)]) -> Self {
        let dir = tempfile::tempdir().expect("temp dir");
        for (path, text) in files {
            let path = dir.path().join(path);
            std::fs::create_dir_all(path.parent().expect("a parent")).expect("parent dir");
            std::fs::write(path, text).expect("fixture file");
        }
        let mut package = Self::at(dir.path());
        package._dir = Some(dir);
        package
    }

    fn at(root: &Path) -> Self {
        let scope = PackageScope::discover(root, root).expect("a readable manifest");
        let inventory = PackageInventory::capture(scope, HashMap::new()).expect("the package walks");
        let query = SymbolQuery::new().capabilities([
            Capability::Declarations,
            Capability::Containment,
            Capability::Reexports,
            Capability::Occurrences,
            Capability::Flags,
        ]);
        let mut indexes = BTreeMap::new();
        for file in inventory.files.iter().filter(|file| file.source.language() == crate::ProgrammingLanguage::Rust) {
            let result = file.source.clone().query(&query).expect("the source analyzes");
            let prefix = result.name_prefix().to_owned();
            let mut index = result.index;
            for record in &mut index.symbols {
                record.identity.qualified_name = crate::package::references::search::in_file_name(&record.identity, &prefix);
            }
            indexes.insert(file.path.clone(), index);
        }
        let resolver = {
            let inputs: Vec<ResolverInput<'_>> = inventory
                .files
                .iter()
                .filter_map(|file| Some(ResolverInput { path: &file.path, source: &file.source, index: indexes.get(&file.path)? }))
                .collect();
            let cx = ResolverContext { scope: &inventory.scope, config: &inventory.config, inventory: &inventory, files: &inputs };
            super::super::build(&cx)
        };
        Self { _dir: None, inventory, indexes, resolver }
    }

    fn path(&self, relative: &str) -> PathBuf {
        let path = self.inventory.scope.root.join(relative);
        self.indexes.keys().find(|key| **key == path).cloned().unwrap_or_else(|| panic!("no analyzed source {relative}"))
    }

    fn site(&self, relative: &str) -> UseSite<'_> {
        let path = self.path(relative);
        let file = self.inventory.files.iter().find(|file| file.path == path).expect("an inventory file");
        UseSite { path: &file.path, source: &file.source, index: &self.indexes[&path] }
    }

    fn record(&self, relative: &str, name: &str) -> &SymbolRecord {
        self.indexes[&self.path(relative)]
            .symbols
            .iter()
            .find(|record| record.identity.name == name)
            .unwrap_or_else(|| panic!("no declaration {name} in {relative}"))
    }

    fn placements(&self, relative: &str, name: &str) -> Vec<TestPlacementFact> {
        self.resolver.test_placements(&self.site(relative), self.record(relative, name))
    }

    /// Each placement as `placed <kind> <binary> <test name> <match>` or
    /// `unplaced <reason> [<kind> <binary>]`, sorted.
    fn described(&self, relative: &str, name: &str) -> Vec<String> {
        let mut out: Vec<String> = self.placements(relative, name).iter().map(describe).collect();
        out.sort();
        out
    }
}

fn describe(fact: &TestPlacementFact) -> String {
    let target = |nextest: &crate::blast_radius::NextestPlacement| {
        nextest.target.as_ref().map(|target| {
            format!(" {} {}", target.kind.as_str(), target.name.as_deref().unwrap_or("<unnamed>"))
        }).unwrap_or_default()
    };
    match &fact.placement {
        TestPlacement::Placed(RunnerPlacement::Nextest(nextest)) => {
            let matching = match nextest.name_match.expect("placed") {
                NameMatch::Exact => "exact",
                NameMatch::Prefix => "prefix",
            };
            format!("placed{} {} {matching}", target(nextest), nextest.test_name.as_deref().expect("placed"))
        }
        TestPlacement::Unplaced { reason, nextest } => {
            let reason = serde_json::to_value(reason).unwrap();
            let name = nextest.as_ref().and_then(|nextest| nextest.test_name.clone()).map(|name| format!(" {name}")).unwrap_or_default();
            format!("unplaced {}{}{name}", reason.as_str().unwrap(), nextest.as_ref().map(target).unwrap_or_default())
        }
    }
}

const FIXTURE_PACKAGE: &str = "hug-selector-fixture";

/// The fixture's frozen `cargo nextest list` and a package graph holding
/// its declared targets.
struct Oracle {
    rows: Vec<serde_json::Value>,
    graph: PackageGraph,
}

impl Oracle {
    fn new(root: &Path, listing: &str) -> Self {
        let listing: serde_json::Value = serde_json::from_str(listing).expect("frozen listing");
        let id = format!("path+file:///fixture#{FIXTURE_PACKAGE}@0.0.0");
        let target = |kind: &str, name: &str, src: &str| json!({
            "kind": [kind], "crate_types": [if kind == "lib" { "lib" } else { "bin" }], "name": name,
            "src_path": root.join(src), "edition": "2024", "doc": true, "doctest": kind == "lib", "test": true,
        });
        let metadata = json!({
            "packages": [{
                "name": FIXTURE_PACKAGE, "version": "0.0.0", "id": id, "source": null, "dependencies": [],
                "targets": [
                    target("lib", "fixture_lib", "src/lib.rs"),
                    target("bin", "fixture_lib", "src/main.rs"),
                    target("test", "l1", "tests/suite/main.rs"),
                ],
                "features": {}, "manifest_path": root.join("Cargo.toml"), "metadata": null, "publish": [],
                "authors": [], "categories": [], "keywords": [], "edition": "2024", "license": null,
                "license_file": null, "description": null, "readme": null, "repository": null, "homepage": null,
                "documentation": null, "links": null, "default_run": null, "rust_version": null,
            }],
            "workspace_members": [id], "workspace_default_members": [id],
            "resolve": { "nodes": [{ "id": id, "dependencies": [], "deps": [], "features": [] }], "root": null },
            "target_directory": root.join("target"), "version": 1, "workspace_root": root, "metadata": null,
        });
        let graph = PackageGraph::from_json(metadata.to_string()).expect("fixture graph");
        Self { rows: listing["tests"].as_array().expect("rows").clone(), graph }
    }

    fn filterset(&self, filter: &str) -> Filterset {
        let cx = ParseContext::new(&self.graph);
        let groups = KnownGroups::Known { custom_groups: HashSet::new() };
        Filterset::parse(filter.to_owned(), &cx, FiltersetKind::Test, &groups)
            .unwrap_or_else(|errors| panic!("nextest rejects {filter:?}: {errors:?}"))
    }

    /// Whether `filter` selects a test named `test` in the fixture library.
    fn matches_name(&self, filter: &str, test: &str) -> bool {
        self.matches(&self.filterset(filter), "lib", "fixture_lib", FIXTURE_PACKAGE, test)
    }

    fn matches(&self, filterset: &Filterset, kind: &str, binary: &str, binary_id: &str, test: &str) -> bool {
        let package = self.graph.packages().next().expect("one package");
        let binary_id = RustBinaryId::new(binary_id);
        let kind = RustTestBinaryKind::new(kind.to_owned());
        let test_name = TestCaseName::new(test);
        let binary_query = BinaryQuery { package_id: package.id(), binary_id: &binary_id, binary_name: binary, kind: &kind, platform: BuildPlatform::Target };
        let all = CompiledExpr::ALL;
        filterset.matches_test(&TestQuery { binary_query, test_name: &test_name }, &EvalContext { default_filter: &all })
    }

    /// The `kind:binary/test` rows `filter` selects.
    fn selected(&self, filter: &str) -> Vec<String> {
        let filterset = self.filterset(filter);
        let text = |row: &serde_json::Value, key: &str| row[key].as_str().expect("string field").to_owned();
        self.rows
            .iter()
            .filter(|row| self.matches(&filterset, &text(row, "kind"), &text(row, "binary"), &text(row, "binary_id"), &text(row, "test")))
            .map(|row| format!("{}:{}/{}", text(row, "kind"), text(row, "binary"), text(row, "test")))
            .collect()
    }
}

/// Every runnable test of the frozen fixture gets a selector that nextest
/// accepts and that selects exactly that test's listed rows: library and
/// binary tests of one name by kind, raw identifiers in their runtime
/// spelling, and an `rstest` family without its neighboring prefix.
#[test]
fn fixture_selectors_select_exactly_their_listed_tests() {
    let root = biscuit_test_harness::manifest_dir!().join("tests/fixtures/runnable_nextest");
    let listing = include_str!("../../../../../tests/fixtures/runnable_nextest/listing.json");
    let package = Package::at(&root);
    let oracle = Oracle::new(&root, listing);
    let cases: &[(&str, &str, &[&str])] = &[
        ("src/lib.rs", "shared", &["lib:fixture_lib/unit::shared"]),
        ("src/lib.rs", "lib_only", &["lib:fixture_lib/unit::lib_only"]),
        ("src/lib.rs", "r#match", &["lib:fixture_lib/r#type::r#match"]),
        ("src/lib.rs", "r#ordinary", &["lib:fixture_lib/r#type::ordinary"]),
        ("src/lib.rs", "r#gen", &["lib:fixture_lib/r#type::r#gen"]),
        ("src/lib.rs", "r#async", &["lib:fixture_lib/plain::r#async"]),
        ("src/main.rs", "shared", &["bin:fixture_lib/unit::shared"]),
        ("src/main.rs", "bin_only", &["bin:fixture_lib/unit::bin_only"]),
        ("tests/suite/checks.rs", "ordinary", &["test:l1/checks::ordinary"]),
        ("tests/suite/checks.rs", "ignored", &["test:l1/checks::ignored"]),
        ("tests/suite/checks.rs", "single", &["test:l1/checks::single"]),
        ("tests/suite/checks.rs", "parses", &["test:l1/checks::parses::case_1", "test:l1/checks::parses::case_2"]),
        ("tests/suite/checks.rs", "parses_more", &["test:l1/checks::parses_more::case_1"]),
    ];
    let mut covered = 0;
    for (file, name, want) in cases {
        let placements = package.placements(file, name);
        let [TestPlacementFact { key: Some(_), placement: TestPlacement::Placed(RunnerPlacement::Nextest(nextest)) }] = placements.as_slice() else {
            panic!("{file} {name}: {placements:?}");
        };
        let filter = nextest.filter.as_deref().expect("a placed filter");
        assert_eq!(oracle.selected(filter), *want, "{file} {name}: {filter}");
        assert_eq!(nextest.package.as_deref(), Some(FIXTURE_PACKAGE));
        covered += want.len();
    }
    assert_eq!(covered, oracle.rows.len(), "every listed test has a case");
    let checks = package.placements("tests/suite/checks.rs", "parses");
    let TestPlacement::Placed(RunnerPlacement::Nextest(family)) = &checks[0].placement else { unreachable!() };
    assert_eq!(family.filter.as_deref(), Some(r"package(=hug-selector-fixture) & kind(test) & binary(=l1) & test(/^checks::parses($|::)/)"));
    let target = family.target.as_ref().expect("a target");
    assert_eq!(target.root, package.path("tests/suite/main.rs"), "the target's root, not the test's file");
}

#[test]
fn targets_follow_explicit_paths_discovery_switches_and_kinds() {
    let test_fn = "#[test]\nfn works() {}\n";
    let package = Package::write(&[
        ("Cargo.toml", "[package]\nname = \"my-pkg\"\nedition = \"2021\"\nautotests = false\n\n[lib]\nname = \"core_lib\"\npath = \"code/core.rs\"\n\n[[bin]]\nname = \"tool\"\npath = \"tools/run.rs\"\n\n[[test]]\nname = \"suite\"\npath = \"checks/entry.rs\"\n"),
        ("code/core.rs", &format!("#[cfg(test)]\nmod tests {{\n{test_fn}}}\n")),
        ("tools/run.rs", &format!("fn main() {{}}\n{test_fn}")),
        ("checks/entry.rs", &format!("mod nested;\n{test_fn}")),
        ("checks/nested.rs", test_fn),
        // `autotests = false`: neither is a target.
        ("tests/loose.rs", test_fn),
        ("tests/dir/main.rs", test_fn),
        ("examples/demo.rs", &format!("fn main() {{}}\n{test_fn}")),
        ("benches/speed/main.rs", &format!("fn main() {{}}\n{test_fn}")),
        ("src/orphan.rs", test_fn),
    ]);
    assert_eq!(package.described("code/core.rs", "works"), ["placed lib core_lib tests::works exact"]);
    assert_eq!(package.described("tools/run.rs", "works"), ["placed bin tool works exact"]);
    assert_eq!(package.described("checks/entry.rs", "works"), ["placed test suite works exact"]);
    assert_eq!(package.described("checks/nested.rs", "works"), ["placed test suite nested::works exact"]);
    assert_eq!(package.described("tests/loose.rs", "works"), ["unplaced no_crate_root"]);
    assert_eq!(package.described("tests/dir/main.rs", "works"), ["unplaced no_crate_root"]);
    assert_eq!(package.described("examples/demo.rs", "works"), ["placed example demo works exact"]);
    assert_eq!(package.described("benches/speed/main.rs", "works"), ["placed bench speed works exact"]);
    assert_eq!(package.described("src/orphan.rs", "works"), ["unplaced no_crate_root"]);

    let facts = package.placements("examples/demo.rs", "works");
    let TestPlacement::Placed(RunnerPlacement::Nextest(example)) = &facts[0].placement else { unreachable!() };
    let target = example.target.as_ref().unwrap();
    assert!(!target.test && target.harness, "an example is not built by `cargo test` by default");
    assert_eq!(example.filter.as_deref(), Some("package(=my-pkg) & kind(example) & binary(=demo) & test(=works)"));
}

#[test]
fn inferred_targets_use_cargo_names_and_defaults() {
    let test_fn = "#[test]\nfn works() {}\n";
    let package = Package::write(&[
        ("Cargo.toml", "[package]\nname = \"my-pkg\"\nedition = \"2021\"\n\n[lib]\nproc-macro = true\n"),
        ("src/lib.rs", test_fn),
        ("src/main.rs", &format!("fn main() {{}}\n{test_fn}")),
        ("src/bin/other.rs", &format!("fn main() {{}}\n{test_fn}")),
        ("tests/flat.rs", test_fn),
        ("tests/grouped/main.rs", &format!("mod part;\n{test_fn}")),
        ("tests/grouped/part.rs", test_fn),
    ]);
    // A library's binary name replaces `-`; other targets keep Cargo's spelling.
    assert_eq!(package.described("src/lib.rs", "works"), ["placed proc-macro my_pkg works exact"]);
    assert_eq!(package.described("src/main.rs", "works"), ["placed bin my-pkg works exact"]);
    assert_eq!(package.described("src/bin/other.rs", "works"), ["placed bin other works exact"]);
    assert_eq!(package.described("tests/flat.rs", "works"), ["placed test flat works exact"]);
    assert_eq!(package.described("tests/grouped/part.rs", "works"), ["placed test grouped part::works exact"]);
    let facts = package.placements("src/lib.rs", "works");
    let TestPlacement::Placed(RunnerPlacement::Nextest(lib)) = &facts[0].placement else { unreachable!() };
    assert!(lib.target.as_ref().unwrap().proc_macro);
    assert_eq!(lib.target.as_ref().unwrap().kind, CargoTargetKind::ProcMacro);
}

#[test]
fn targets_sharing_a_root_stay_distinct_and_settings_are_kept() {
    let test_fn = "#[test]\nfn works() {}\n";
    let package = Package::write(&[
        ("Cargo.toml", concat!(
            "[package]\nname = \"pkg\"\nedition = \"2021\"\nautobins = false\nautotests = false\nbuild = \"build.rs\"\n\n",
            "[[bin]]\nname = \"one\"\npath = \"src/shared.rs\"\ntest = false\nrequired-features = [\"cli\"]\n\n",
            "[[test]]\nname = \"two\"\npath = \"src/shared.rs\"\n\n",
            "[[test]]\nname = \"custom\"\npath = \"tests/custom.rs\"\nharness = false\n",
        )),
        ("src/shared.rs", &format!("fn main() {{}}\n{test_fn}")),
        ("tests/custom.rs", &format!("fn main() {{}}\n{test_fn}")),
        ("build.rs", &format!("fn main() {{}}\n{test_fn}")),
    ]);
    assert_eq!(package.described("src/shared.rs", "works"), ["placed bin one works exact", "placed test two works exact"]);
    let facts = package.placements("src/shared.rs", "works");
    let keys: Vec<_> = facts.iter().map(|fact| fact.key.expect("a known placement")).collect();
    assert_eq!(keys[0].module, keys[1].module, "one module node");
    assert_ne!(keys[0].target, keys[1].target, "two targets");
    let one = facts.iter().find_map(|fact| match &fact.placement {
        TestPlacement::Placed(RunnerPlacement::Nextest(nextest)) if nextest.target.as_ref().unwrap().kind == CargoTargetKind::Bin => Some(nextest),
        _ => None,
    }).unwrap();
    let target = one.target.as_ref().unwrap();
    assert!(!target.test, "`test = false` keeps its selector");
    assert_eq!(target.required_features, ["cli"]);

    // A custom harness keeps its package and target, and no libtest name.
    assert_eq!(package.described("tests/custom.rs", "works"), ["unplaced unsupported_harness test custom"]);
    let custom = package.placements("tests/custom.rs", "works");
    let TestPlacement::Unplaced { nextest: Some(nextest), .. } = &custom[0].placement else { unreachable!() };
    assert_eq!((nextest.package.as_deref(), nextest.test_name.as_deref(), nextest.filter.as_deref()), (Some("pkg"), None, None));
    assert!(!nextest.target.as_ref().unwrap().harness);

    assert_eq!(package.described("build.rs", "works"), ["unplaced build_script"]);
}

/// A literal `#[path]` changes the loaded file and keeps the module's
/// name, so one source can be placed twice in one target; a feature gate
/// leaves its name definite.
#[test]
fn shared_source_has_one_placement_per_module_route() {
    let package = Package::write(&[
        ("Cargo.toml", "[package]\nname = \"pkg\"\nedition = \"2021\"\n"),
        ("src/lib.rs", "#[path = \"common/body.rs\"]\nmod first;\n#[path = \"common/body.rs\"]\nmod second;\n#[cfg(feature = \"extra\")]\nmod gated;\n"),
        ("src/common/body.rs", "#[test]\nfn works() {}\n"),
        ("src/gated.rs", "#[test]\nfn works() {}\n"),
    ]);
    assert_eq!(
        package.described("src/common/body.rs", "works"),
        ["placed lib pkg first::works exact", "placed lib pkg second::works exact"],
    );
    assert_eq!(package.described("src/gated.rs", "works"), ["placed lib pkg gated::works exact"]);
}

/// Placing a test reads its attributes without indexing the whole file:
/// a large blast radius places thousands of tests, and a whole-file parent
/// index per test made it about fifteen times slower than the search it
/// follows. `#[rstest]` and `#[test]` still settle the name match.
#[test]
fn placing_a_test_builds_no_whole_file_parent_index() {
    let package = Package::write(&[
        ("Cargo.toml", "[package]\nname = \"pkg\"\nedition = \"2021\"\n"),
        ("src/lib.rs", "mod inner {\n    #[rstest]\n    fn family() {}\n    #[tokio::test]\n    fn single() {}\n}\n"),
    ]);
    let before = crate::file::parents::builds_on_this_thread();
    assert_eq!(package.described("src/lib.rs", "family"), ["placed lib pkg inner::family prefix"]);
    assert_eq!(package.described("src/lib.rs", "single"), ["placed lib pkg inner::single exact"]);
    assert_eq!(crate::file::parents::builds_on_this_thread(), before, "no parent index was built");
}

/// A route the graph cannot follow is an unresolved placement beside the
/// known ones, in the targets it affects.
#[test]
fn limited_routes_are_unresolved_beside_known_placements() {
    let package = Package::write(&[
        ("Cargo.toml", "[package]\nname = \"pkg\"\nedition = \"2021\"\n"),
        ("src/lib.rs", concat!(
            "mod known;\n",
            "#[cfg_attr(unix, path = \"known.rs\")]\nmod maybe;\n",
            "mod twice;\n",
        )),
        ("src/known.rs", "#[test]\nfn works() {}\n"),
        ("src/twice.rs", "#[test]\nfn works() {}\n"),
        ("src/twice/mod.rs", "#[test]\nfn works() {}\n"),
        ("src/main.rs", "fn main() {}\n"),
    ]);
    assert_eq!(
        package.described("src/known.rs", "works"),
        ["placed lib pkg known::works exact", "unplaced conditional_module_path lib pkg"],
    );
    assert_eq!(package.described("src/twice.rs", "works"), ["unplaced ambiguous_module_route lib pkg"]);
    // A file that mounts itself keeps its root placement and records the
    // recursive route; the graph can no longer rule out other mounts.
    let root_tests = Package::write(&[
        ("Cargo.toml", "[package]\nname = \"pkg\"\nedition = \"2021\"\n"),
        ("src/lib.rs", "#[path = \"lib.rs\"]\nmod again;\n#[test]\nfn works() {}\n"),
    ]);
    assert_eq!(
        root_tests.described("src/lib.rs", "works"),
        ["placed lib pkg works exact", "unplaced ambiguous_module_route lib pkg", "unplaced incomplete_module_graph"],
    );
}

#[test]
fn a_possible_generated_module_or_an_exhausted_budget_is_package_wide() {
    let package = Package::write(&[
        ("Cargo.toml", "[package]\nname = \"pkg\"\nedition = \"2021\"\n"),
        ("src/lib.rs", "mod known;\ngenerate_modules!();\n"),
        ("src/known.rs", "#[test]\nfn works() {}\n"),
    ]);
    assert_eq!(package.described("src/known.rs", "works"), ["placed lib pkg known::works exact", "unplaced incomplete_module_graph"]);

    // Each file mounts the next twice: 2^13 placements exceed the budget.
    let mut files = vec![("Cargo.toml".to_owned(), "[package]\nname = \"pkg\"\nedition = \"2021\"\n".to_owned())];
    files.push(("src/lib.rs".to_owned(), "#[path = \"f1.rs\"]\nmod a;\n#[path = \"f1.rs\"]\nmod b;\n#[test]\nfn works() {}\n".to_owned()));
    for at in 1..13 {
        files.push((format!("src/f{at}.rs"), format!("#[path = \"f{0}.rs\"]\nmod a;\n#[path = \"f{0}.rs\"]\nmod b;\n", at + 1)));
    }
    files.push(("src/f13.rs".to_owned(), "#[test]\nfn deep() {}\n".to_owned()));
    let files: Vec<(&str, &str)> = files.iter().map(|(path, text)| (path.as_str(), text.as_str())).collect();
    let package = Package::write(&files);
    assert_eq!(package.described("src/lib.rs", "works"), ["placed lib pkg works exact", "unplaced incomplete_module_graph"]);
    assert!(package.described("src/f13.rs", "deep").contains(&"unplaced incomplete_module_graph".to_owned()));
}

#[test]
fn a_source_outside_a_cargo_package_is_unplaced() {
    let package = Package::write(&[("lib.rs", "#[test]\nfn works() {}\n")]);
    assert_eq!(package.described("lib.rs", "works"), ["unplaced no_cargo_package"]);
}

#[test]
fn a_package_without_a_name_cannot_be_selected() {
    let package = Package::write(&[
        ("Cargo.toml", "[package]\nedition = \"2021\"\n"),
        ("src/lib.rs", "#[test]\nfn works() {}\n"),
    ]);
    let facts = package.placements("src/lib.rs", "works");
    assert_eq!(facts.iter().map(describe).collect::<Vec<_>>(), ["unplaced missing_package_name lib <unnamed> works"]);
    let TestPlacement::Unplaced { nextest: Some(nextest), .. } = &facts[0].placement else { unreachable!() };
    assert_eq!((nextest.package.as_deref(), nextest.filter.as_deref()), (None, None));
}

#[test]
fn runtime_names_are_raw_only_where_the_edition_reserves_the_word() {
    use RustEdition::*;
    for (name, edition, printed) in [
        ("type", Rust2015, "r#type"),
        ("ordinary", Rust2024, "ordinary"),
        ("async", Rust2015, "async"),
        ("async", Rust2018, "r#async"),
        ("dyn", Rust2018, "r#dyn"),
        ("try", Rust2021, "r#try"),
        ("gen", Rust2021, "gen"),
        ("gen", Rust2024, "r#gen"),
        ("union", Rust2024, "union"),
        ("macro_rules", Rust2024, "macro_rules"),
        ("yield", Rust2015, "r#yield"),
    ] {
        assert_eq!(runtime_identifier(name, edition), printed, "{name} in {edition:?}");
    }
    let package = Package::write(&[
        ("Cargo.toml", "[package]\nname = \"pkg\"\nedition = \"2015\"\n"),
        ("src/lib.rs", "mod r#async {\n    #[test]\n    fn r#type() {}\n    #[test]\n    fn caf\u{0065}\u{0301}() {}\n}\n"),
    ]);
    assert_eq!(package.described("src/lib.rs", "r#type"), ["placed lib pkg async::r#type exact"]);
    assert_eq!(package.described("src/lib.rs", "caf\u{0065}\u{0301}"), ["placed lib pkg async::caf\u{00e9} exact"], "NFC");
}

/// Exact and family arguments survive nextest's parser for every character
/// its grammar treats specially, and a family stops at a path boundary.
#[test]
fn selector_arguments_escape_filter_and_regex_syntax() {
    let root = biscuit_test_harness::manifest_dir!().join("tests/fixtures/runnable_nextest");
    let listing = include_str!("../../../../../tests/fixtures/runnable_nextest/listing.json");
    let oracle = Oracle::new(&root, listing);
    let names = [
        "plain::name",
        "with,comma",
        "with)paren(",
        "back\\slash",
        "slash/here",
        "regex.*+?[]{}^$|",
        "tab\tline\nfeed\rreturn",
        " leading and trailing ",
        "\u{1}control",
        "r#type::r#match",
    ];
    for name in names {
        let exact = format!("test(={})", exact_argument(name));
        assert!(oracle.matches_name(&exact, name), "{exact:?} selects {name:?}");
        assert!(!oracle.matches_name(&exact, &format!("{name}x")), "{exact:?} is exact");
        let family = format!("test(/^{}($|::)/)", regex_argument(name));
        assert!(oracle.matches_name(&family, name), "{family:?} selects {name:?}");
        assert!(oracle.matches_name(&family, &format!("{name}::case_1")), "{family:?} selects a case");
        assert!(!oracle.matches_name(&family, &format!("{name}_more")), "{family:?} stops at the boundary");
        assert!(!oracle.matches_name(&family, &format!("x{name}")), "{family:?} is anchored");
    }
    assert_eq!(
        nextest_filter("hug-selector-fixture", CargoTargetKind::Lib, "fixture_lib", "a,b", NameMatch::Exact),
        r"package(=hug-selector-fixture) & kind(lib) & binary(=fixture_lib) & test(=a\,b)",
    );
}

/// A use in one target binds to the helper mounted in that same target; a
/// shared helper mounted in two targets never links a use in one to the
/// other. A crate-name binding from an integration test proves an edge
/// into the library.
#[test]
fn scoped_lookups_keep_edges_inside_their_target() {
    let package = Package::write(&[
        ("Cargo.toml", "[package]\nname = \"pkg\"\nedition = \"2021\"\n"),
        ("src/lib.rs", "pub fn api() {}\n"),
        ("tests/common/helper.rs", "pub fn help() {}\n"),
        ("tests/one.rs", "#[path = \"common/helper.rs\"]\nmod helper;\n#[test]\nfn first() { helper::help(); }\n"),
        ("tests/two.rs", "#[path = \"common/helper.rs\"]\nmod helper;\n#[test]\nfn second() { helper::help(); pkg::api(); }\n"),
    ]);
    let help = package.placements("tests/common/helper.rs", "help");
    assert_eq!(help.iter().map(describe).collect::<Vec<_>>().len(), 2, "the helper is mounted in two targets");
    let site = package.site("tests/two.rs");
    let occurrences: Vec<_> = site.index.occurrences.iter().filter(|occurrence| occurrence.target.name == "help").collect();
    let [occurrence] = occurrences.as_slice() else { panic!("{occurrences:?}") };
    let scoped = package.resolver.resolve_scoped(&site, occurrence);
    assert_eq!(scoped.lookup, package.resolver.resolve(&site, occurrence), "the ordinary answer is unchanged");
    let [edge] = scoped.edges.as_slice() else { panic!("{:?}", scoped.edges) };
    assert_eq!(edge.using.target, edge.endpoint.target, "a same-crate edge stays in its target");
    let second = package.placements("tests/two.rs", "second");
    assert_eq!(second[0].key.map(|key| key.target), Some(edge.using.target));
    let helper_in_two = help.iter().filter_map(|fact| fact.key).find(|key| key.target == edge.using.target);
    assert_eq!(helper_in_two, Some(edge.endpoint), "the endpoint is the helper's placement in target two");
    assert!(scoped.unresolved.is_empty(), "{:?}", scoped.unresolved);

    let api: Vec<_> = site.index.occurrences.iter().filter(|occurrence| occurrence.target.name == "api").collect();
    let scoped = package.resolver.resolve_scoped(&site, api[0]);
    assert!(matches!(scoped.lookup, Lookup::Unique { .. }), "{:?}", scoped.lookup);
    let [edge] = scoped.edges.as_slice() else { panic!("{:?}", scoped.edges) };
    let lib = package.placements("src/lib.rs", "api");
    assert_eq!(Some(edge.endpoint), lib[0].key, "a library binding crosses into the library target");
    assert_ne!(edge.using.target, edge.endpoint.target);
}

/// Where the ordinary answer is limited because two module contexts of a
/// shared file disagree, each context still contributes its own edge.
#[test]
fn scoped_lookups_keep_per_context_edges_when_contexts_disagree() {
    let package = Package::write(&[
        ("Cargo.toml", "[package]\nname = \"pkg\"\nedition = \"2021\"\nautotests = false\n\n[[test]]\nname = \"a\"\npath = \"tests/a.rs\"\n\n[[test]]\nname = \"b\"\npath = \"tests/b.rs\"\n"),
        ("tests/a.rs", "#[path = \"a/shared.rs\"]\nmod shared;\nmod helper { pub fn help() {} }\n"),
        ("tests/b.rs", "#[path = \"a/shared.rs\"]\nmod shared;\nmod helper { pub fn help() {} }\n"),
        ("tests/a/shared.rs", "#[test]\nfn uses() { crate::helper::help(); }\n"),
    ]);
    let site = package.site("tests/a/shared.rs");
    let occurrence = site.index.occurrences.iter().find(|occurrence| occurrence.target.name == "help").expect("a use");
    let scoped = package.resolver.resolve_scoped(&site, occurrence);
    assert!(matches!(scoped.lookup, Lookup::CompetingModuleTargets(_)), "{:?}", scoped.lookup);
    assert_eq!(scoped.edges.len(), 2, "{:?}", scoped.edges);
    let paths: HashSet<_> = scoped.edges.iter().map(|edge| edge.target.path.clone()).collect();
    assert_eq!(paths, HashSet::from([package.path("tests/a.rs"), package.path("tests/b.rs")]));
    assert!(scoped.edges.iter().all(|edge| edge.using.target == edge.endpoint.target));
}

/// An inline module with a conditional directory keeps its own name; the
/// files it mounts through that directory have no definite route.
#[test]
fn an_inline_conditional_redirect_leaves_only_its_descendants_unresolved() {
    let package = Package::write(&[
        ("Cargo.toml", "[package]\nname = \"pkg\"\nedition = \"2021\"\n"),
        ("src/lib.rs", "#[cfg_attr(unix, path = \"alt\")]\nmod inner {\n    #[test]\n    fn own() {}\n    mod deeper;\n}\n"),
        ("src/inner/deeper.rs", "#[test]\nfn below() {}\n"),
        ("src/alt/deeper.rs", "#[test]\nfn below() {}\n"),
    ]);
    assert_eq!(package.described("src/lib.rs", "own"), ["placed lib pkg inner::own exact"]);
    assert_eq!(package.described("src/inner/deeper.rs", "below"), ["unplaced conditional_module_path lib pkg"]);
    assert_eq!(package.described("src/alt/deeper.rs", "below"), ["unplaced conditional_module_path lib pkg"]);
}
