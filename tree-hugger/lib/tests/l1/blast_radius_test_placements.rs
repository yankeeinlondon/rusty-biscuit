//! Where the tests a blast-radius change reaches run: Cargo target
//! placements and nextest selectors through the public
//! `tree_hugger::blast_radius` API, ownerless sites and file fallback.
//! Shares the helpers of `blast_radius_tests`.

use std::collections::BTreeMap;

use tree_hugger::package::manifest::CargoTargetKind;
use tree_hugger::{NameMatch, RunnerPlacement, TestDependent, TestDiscoveryStatus, TestPlacement, TestSelection, UnplacedReason};

use crate::blast_radius_tests::{MANIFEST, limits, line, run, tests, witness};
use crate::resolution_support::{Repo, dependents, symbol};

const PARSE: &str = "pub fn parse(x: u32) -> u32 {\n    x + 1\n}\n";

/// A package whose `parse` is changed after `files` are committed.
fn changed(files: &[(&str, &str)]) -> Repo {
    let repo = Repo::committed(files);
    repo.edit("src/lib.rs", "x + 1", "x + 2");
    repo
}

fn found<'a>(report: &'a tree_hugger::BlastRadiusReport, name: &str) -> &'a [TestDependent] {
    symbol(report, name).tests.as_deref().expect("tests were searched")
}

#[test]
fn a_library_binding_from_an_integration_test_places_it_in_its_test_target() {
    let lib = format!("{PARSE}\n#[cfg(test)]\nmod tests {{\n    #[test]\n    fn unit() {{\n        assert_eq!(super::parse(1), 2);\n    }}\n}}\n");
    let it = "use demo::parse;\n\n#[test]\nfn integration() {\n    assert_eq!(parse(1), 2);\n}\n";
    let repo = changed(&[("Cargo.toml", MANIFEST), ("src/lib.rs", &lib), ("tests/it.rs", it)]);
    let report = run(&repo, 1, false);
    assert_eq!(tests(&report, "parse"), [
        "ReferencePath @1 Established src/lib.rs#tests::unit -> package(=demo) & kind(lib) & binary(=demo) & test(=tests::unit)",
        "ReferencePath @1 Resolved tests/it.rs#integration -> package(=demo) & kind(test) & binary(=it) & test(=integration)",
    ]);
    assert_eq!(limits(symbol(&report, "parse")), (0, 0, 0, 0));
}

/// `tests/common/mod.rs` is declared by `tests/a.rs` and `tests/b.rs`; its
/// `shared` calls `crate::a_value`, which only target `a` declares.
fn shared_helper() -> Repo {
    let common = "pub fn shared() -> u32 {\n    crate::a_value()\n}\n\n#[test]\nfn in_common() {\n    assert_eq!(shared(), 1);\n}\n";
    let a = "mod common;\n\npub fn a_value() -> u32 {\n    1\n}\n\n#[test]\nfn a_test() {\n    assert_eq!(common::shared(), 1);\n}\n";
    let b = "mod common;\n\npub fn a_value() -> u32 {\n    7\n}\n\n#[test]\nfn b_test() {\n    assert_eq!(common::shared(), 7);\n}\n";
    let repo = Repo::committed(&[
        ("Cargo.toml", MANIFEST),
        ("src/lib.rs", PARSE),
        ("tests/common/mod.rs", common),
        ("tests/a.rs", a),
        ("tests/b.rs", b),
    ]);
    repo.edit("tests/a.rs", "    1\n", "    2\n");
    repo
}

#[test]
fn a_shared_helper_file_never_joins_one_targets_use_with_anothers_test() {
    let repo = shared_helper();
    let report = run(&repo, 3, false);
    assert_eq!(tests(&report, "a_value"), [
        "ReferencePath @2 Resolved tests/a.rs#a_test -> package(=demo) & kind(test) & binary(=a) & test(=a_test)",
        "ReferencePath @2 Resolved tests/common/mod.rs#in_common -> package(=demo) & kind(test) & binary(=a) & test(=common::in_common)",
    ]);
    for test in found(&report, "a_value") {
        let steps = witness(&report, test);
        assert!(steps.iter().all(|step| !step.starts_with("tests/b.rs")), "{steps:?}");
    }
}

#[test]
fn a_gated_module_keeps_its_selector_beside_a_conditional_path() {
    let lib = format!(
        "{PARSE}\n#[cfg(feature = \"x\")]\nmod gated;\n\n#[cfg_attr(feature = \"y\", path = \"gated.rs\")]\nmod cond;\n"
    );
    let gated = "#[test]\nfn reaches() {\n    assert_eq!(crate::parse(1), 2);\n}\n";
    let manifest = format!("{MANIFEST}\n[features]\nx = []\ny = []\n");
    let repo = changed(&[("Cargo.toml", &manifest), ("src/lib.rs", &lib), ("src/gated.rs", gated), ("src/cond.rs", "")]);
    let report = run(&repo, 1, false);
    assert_eq!(tests(&report, "parse"), [
        "ReferencePath @1 Resolved src/gated.rs#reaches -> package(=demo) & kind(lib) & binary(=demo) & test(=gated::reaches)",
        "ReferencePath @1 Resolved src/gated.rs#reaches -> unplaced ConditionalModulePath lib:demo",
    ]);
}

const TARGETS_MANIFEST: &str = "\
[package]
name = \"demo\"
edition = \"2021\"

[features]
x = []

[[test]]
name = \"custom\"
path = \"tests/custom.rs\"
harness = false

[[test]]
name = \"gated\"
path = \"tests/gated.rs\"
test = false
required-features = [\"x\"]
";

#[test]
fn target_settings_decide_placement_and_kind_tells_lib_from_bin() {
    let lib = format!("{PARSE}\n#[cfg(test)]\nmod unit {{\n    #[test]\n    fn shared() {{\n        crate::parse(1);\n    }}\n}}\n");
    let main = "fn main() {}\n\n#[cfg(test)]\nmod unit {\n    #[test]\n    fn shared() {\n        demo::parse(1);\n    }\n}\n";
    let custom = "#[test]\nfn custom_case() {\n    demo::parse(1);\n}\n\nfn main() {}\n";
    let gated = "#[test]\nfn gated_case() {\n    demo::parse(1);\n}\n";
    let repo = changed(&[
        ("Cargo.toml", TARGETS_MANIFEST),
        ("src/lib.rs", &lib),
        ("src/main.rs", main),
        ("tests/custom.rs", custom),
        ("tests/gated.rs", gated),
    ]);
    let report = run(&repo, 1, false);
    assert_eq!(tests(&report, "parse"), [
        "ReferencePath @1 Established src/lib.rs#unit::shared -> package(=demo) & kind(lib) & binary(=demo) & test(=unit::shared)",
        "ReferencePath @1 Resolved src/main.rs#unit::shared -> package(=demo) & kind(bin) & binary(=demo) & test(=unit::shared)",
        "ReferencePath @1 Resolved tests/custom.rs#custom_case -> unplaced UnsupportedHarness test:custom",
        "ReferencePath @1 Resolved tests/gated.rs#gated_case -> package(=demo) & kind(test) & binary(=gated) & test(=gated_case)",
    ]);
    let target = |file: &str| {
        let test = found(&report, "parse").iter().find(|test| test.file.ends_with(file)).unwrap();
        match &test.placement {
            TestPlacement::Placed(RunnerPlacement::Nextest(nextest)) | TestPlacement::Unplaced { nextest: Some(nextest), .. } => {
                nextest.target.clone().expect("target facts")
            }
            other => panic!("{file}: {other:?}"),
        }
    };
    let custom = target("custom.rs");
    assert_eq!((custom.kind, custom.harness, custom.test), (CargoTargetKind::Test, false, true));
    assert!(custom.root.ends_with("tests/custom.rs"));
    let gated = target("gated.rs");
    assert_eq!((gated.harness, gated.test, gated.required_features), (true, false, vec!["x".to_string()]));
}

#[test]
fn an_rstest_family_is_selected_by_prefix() {
    let it = "use rstest::rstest;\n\n#[rstest]\n#[case(1)]\n#[case(2)]\nfn parses(#[case] value: u32) {\n    assert!(demo::parse(value) > 1);\n}\n";
    let manifest = format!("{MANIFEST}\n[dev-dependencies]\nrstest = \"0.25\"\n");
    let repo = changed(&[("Cargo.toml", &manifest), ("src/lib.rs", PARSE), ("tests/it.rs", it)]);
    let report = run(&repo, 1, false);
    assert_eq!(tests(&report, "parse"), [
        "ReferencePath @1 Resolved tests/it.rs#parses -> package(=demo) & kind(test) & binary(=it) & test(/^parses($|::)/)",
    ]);
    let TestPlacement::Placed(RunnerPlacement::Nextest(nextest)) = &found(&report, "parse")[0].placement else { panic!() };
    assert_eq!(nextest.name_match, Some(NameMatch::Prefix));
    assert_eq!(nextest.test_name.as_deref(), Some("parses"));
}

#[test]
fn emitted_selectors_select_exactly_the_frozen_nextest_rows() {
    let oracle = crate::runnable_nextest::oracle(include_str!("../fixtures/runnable_nextest/listing.json"));
    let main = include_str!("../fixtures/runnable_nextest/src/main.rs")
        .replacen("fn shared() {}", "fn shared() {\n        fixture_lib::double(1);\n    }", 1);
    let checks = include_str!("../fixtures/runnable_nextest/tests/suite/checks.rs")
        .replacen("fn ordinary() {}", "fn ordinary() {\n    fixture_lib::double(1);\n}", 1)
        .replacen("assert!(value > 0);", "assert!(fixture_lib::double(value) > 0);", 1);
    let repo = Repo::committed(&[
        ("Cargo.toml", include_str!("../fixtures/runnable_nextest/Cargo.toml")),
        ("src/lib.rs", include_str!("../fixtures/runnable_nextest/src/lib.rs")),
        ("src/main.rs", &main),
        ("tests/suite/main.rs", include_str!("../fixtures/runnable_nextest/tests/suite/main.rs")),
        ("tests/suite/checks.rs", &checks),
    ]);
    repo.edit("src/lib.rs", "value * 2", "value * 3");
    let report = run(&repo, 2, false);
    let selected: BTreeMap<String, Vec<String>> = found(&report, "double")
        .iter()
        .map(|test| match &test.placement {
            TestPlacement::Placed(RunnerPlacement::Nextest(nextest)) => {
                let filter = nextest.filter.as_deref().unwrap();
                (filter.to_string(), oracle.selected(filter))
            }
            TestPlacement::Unplaced { .. } => panic!("unplaced: {}", line(&report, test)),
        })
        .collect();
    let package = "package(=hug-selector-fixture)";
    let expected: BTreeMap<String, Vec<String>> = [
        (format!("{package} & kind(lib) & binary(=fixture_lib) & test(=unit::shared)"), vec!["lib:fixture_lib/unit::shared"]),
        (format!("{package} & kind(bin) & binary(=fixture_lib) & test(=unit::shared)"), vec!["bin:fixture_lib/unit::shared"]),
        (format!("{package} & kind(test) & binary(=l1) & test(=checks::ordinary)"), vec!["test:l1/checks::ordinary"]),
        (
            format!("{package} & kind(test) & binary(=l1) & test(/^checks::parses($|::)/)"),
            vec!["test:l1/checks::parses::case_1", "test:l1/checks::parses::case_2"],
        ),
    ]
    .into_iter()
    .map(|(filter, rows)| (filter, rows.into_iter().map(String::from).collect()))
    .collect();
    assert_eq!(selected, expected, "{:#?}", tests(&report, "double"));
}

#[test]
fn a_closure_in_a_test_selects_that_test() {
    let lib = format!(
        "{PARSE}\n#[cfg(test)]\nmod tests {{\n    #[test]\n    fn closure() {{\n        let f = || super::parse(1);\n        assert_eq!(f(), 2);\n    }}\n}}\n"
    );
    let repo = changed(&[("Cargo.toml", MANIFEST), ("src/lib.rs", &lib)]);
    let report = run(&repo, 1, false);
    assert_eq!(tests(&report, "parse"), [
        "ReferencePath @1 Established src/lib.rs#tests::closure -> package(=demo) & kind(lib) & binary(=demo) & test(=tests::closure)",
    ]);
    assert_eq!(limits(symbol(&report, "parse")), (0, 0, 0, 0));
}

#[test]
fn a_closure_in_a_helper_continues_through_the_helpers_users() {
    let lib = format!(
        "{PARSE}\npub fn helper() -> u32 {{\n    let f = || parse(1);\n    f()\n}}\n\n#[cfg(test)]\nmod tests {{\n    #[test]\n    fn via_helper() {{\n        assert_eq!(super::helper(), 2);\n    }}\n}}\n"
    );
    let repo = changed(&[("Cargo.toml", MANIFEST), ("src/lib.rs", &lib)]);
    let report = run(&repo, 2, false);
    assert_eq!(tests(&report, "parse"), [
        "ReferencePath @2 Established src/lib.rs#tests::via_helper -> package(=demo) & kind(lib) & binary(=demo) & test(=tests::via_helper)",
    ]);
    let test = &found(&report, "parse")[0];
    assert_eq!(witness(&report, test), ["src/lib.rs#helper parse@6", "src/lib.rs#tests::via_helper super::helper@14"]);
}

#[test]
fn an_ownerless_import_never_falls_back_to_the_files_tests() {
    let it = "use demo::parse;\n\n#[test]\nfn uses() {\n    assert_eq!(parse(1), 2);\n}\n\n#[test]\nfn unrelated() {}\n";
    let repo = changed(&[("Cargo.toml", MANIFEST), ("src/lib.rs", PARSE), ("tests/it.rs", it)]);
    let report = run(&repo, 1, false);
    assert_eq!(tests(&report, "parse"), [
        "ReferencePath @1 Resolved tests/it.rs#uses -> package(=demo) & kind(test) & binary(=it) & test(=uses)",
    ]);
    assert_eq!(limits(symbol(&report, "parse")), (0, 0, 0, 0));
    // The ordinary search records no site inside a Rust `use`, so the
    // import is not a dependent row either.
    assert_eq!(dependents(&report, "parse"), ["Resolved tests/it.rs#uses — Usage parse@5:16"]);
}

#[test]
fn an_ownerless_site_selects_every_test_of_its_file_as_a_fallback() {
    let lib = format!("{PARSE}\npub struct Point;\n");
    let it = "pub trait Local {}\n\nimpl Local for demo::Point {}\n\n#[test]\nfn one() {}\n\n#[test]\nfn two() {}\n";
    let repo = Repo::committed(&[("Cargo.toml", MANIFEST), ("src/lib.rs", &lib), ("tests/it.rs", it)]);
    repo.edit("src/lib.rs", "pub struct Point;", "pub struct Point(u8);");
    let report = run(&repo, 1, false);
    assert_eq!(dependents(&report, "Point"), ["Resolved tests/it.rs#[1:10] — Usage demo::Point@3:22"]);
    assert_eq!(tests(&report, "Point"), [
        "FileFallback @1 - tests/it.rs#one -> package(=demo) & kind(test) & binary(=it) & test(=one)",
        "FileFallback @1 - tests/it.rs#two -> package(=demo) & kind(test) & binary(=it) & test(=two)",
    ]);
    for test in found(&report, "Point") {
        assert_eq!(test.selection, TestSelection::FileFallback);
        assert_eq!(test.tier, None);
        let last = test.evidence.last().expect("the ownerless step");
        assert!(last.owner.is_none(), "{:?}", witness(&report, test));
    }
    assert_eq!(limits(symbol(&report, "Point")), (0, 0, 0, 0));
}

#[test]
fn an_ownerless_site_in_a_file_without_tests_is_counted() {
    let lib = format!("{PARSE}\npub struct Point;\n\nmod shared;\n");
    let shared = "pub trait Local {}\n\nimpl Local for crate::Point {}\n";
    let repo = Repo::committed(&[("Cargo.toml", MANIFEST), ("src/lib.rs", &lib), ("src/shared.rs", shared)]);
    repo.edit("src/lib.rs", "pub struct Point;", "pub struct Point(u8);");
    let report = run(&repo, 1, false);
    let point = symbol(&report, "Point");
    assert_eq!(point.test_discovery.status, TestDiscoveryStatus::Searched);
    assert_eq!(point.tests, Some(vec![]));
    assert_eq!(limits(point), (0, 0, 1, 0));
}

#[test]
fn a_test_without_a_cargo_package_is_unplaced() {
    let lib = format!("{PARSE}\n#[test]\nfn unit() {{\n    assert_eq!(parse(1), 2);\n}}\n");
    for files in [
        vec![("Cargo.toml", "[workspace]\nmembers = []\n"), ("src/lib.rs", lib.as_str())],
        vec![("src/lib.rs", lib.as_str())],
    ] {
        let repo = changed(&files);
        let report = run(&repo, 1, false);
        assert_eq!(tests(&report, "parse"), ["ReferencePath @1 Established src/lib.rs#unit -> unplaced NoCargoPackage"], "{files:?}");
    }
}

#[test]
fn a_test_no_crate_root_reaches_is_unplaced() {
    let orphan = "fn local() -> u32 {\n    1\n}\n\n#[test]\nfn orphan() {\n    assert_eq!(local(), 1);\n}\n";
    let repo = Repo::committed(&[("Cargo.toml", MANIFEST), ("src/lib.rs", PARSE), ("src/orphan.rs", orphan)]);
    repo.edit("src/orphan.rs", "    1\n}", "    2\n}");
    let report = run(&repo, 1, false);
    assert_eq!(tests(&report, "local"), ["ReferencePath @1 Established src/orphan.rs#orphan -> unplaced NoCrateRoot"]);
    let TestPlacement::Unplaced { reason, nextest } = &found(&report, "local")[0].placement else { panic!() };
    assert_eq!((*reason, nextest), (UnplacedReason::NoCrateRoot, &None));
}

#[test]
fn a_site_only_a_conditional_path_mounts_is_counted_unresolved() {
    let lib = format!("{PARSE}\n#[cfg_attr(feature = \"y\", path = \"only.rs\")]\nmod cond;\n");
    let only = "#[test]\nfn reaches() {\n    assert_eq!(crate::parse(1), 2);\n}\n";
    let manifest = format!("{MANIFEST}\n[features]\ny = []\n");
    let repo = changed(&[("Cargo.toml", &manifest), ("src/lib.rs", &lib), ("src/only.rs", only), ("src/cond.rs", "")]);
    let report = run(&repo, 1, false);
    assert_eq!(dependents(&report, "parse"), ["NameOnly src/only.rs#reaches — Usage crate::parse@3:23 (ambiguous_module_route)"]);
    assert_eq!(tests(&report, "parse"), ["ReferencePath @1 NameOnly src/only.rs#reaches -> unplaced ConditionalModulePath lib:demo"]);
    assert_eq!(limits(symbol(&report, "parse")), (0, 0, 0, 1));
}

/// Targets `a` and `b` both mount `tests/common/mod.rs`; each declares its
/// own `decl` and has a test running `call`. Only target `a` then loses
/// `removed` (part of its `decl`), so `b`'s declaration survives.
fn two_targets(common: &str, decl: &str, call: &str, removed: &str) -> Repo {
    let target = |name: &str| format!("mod common;\n\n{decl}\n#[test]\nfn {name}_test() {{\n    {call};\n}}\n");
    let repo = Repo::committed(&[
        ("Cargo.toml", MANIFEST),
        ("src/lib.rs", ""),
        ("tests/common/mod.rs", common),
        ("tests/a.rs", &target("a")),
        ("tests/b.rs", &target("b")),
    ]);
    repo.edit("tests/a.rs", removed, "");
    repo
}

const A_VALUE: &str = "pub fn a_value() -> u32 {\n    1\n}\n";
const SHARED_CALLS_A_VALUE: &str =
    "pub fn shared() -> u32 {\n    crate::a_value()\n}\n\n#[test]\nfn in_common() {\n    shared();\n}\n";

/// The tests of target `a` that reach the shared helper, at `distance`.
fn target_a_tests(distance: usize) -> [String; 2] {
    [
        format!("ReferencePath @{distance} Resolved tests/a.rs#a_test -> package(=demo) & kind(test) & binary(=a) & test(=a_test)"),
        format!(
            "ReferencePath @{distance} Resolved tests/common/mod.rs#in_common -> package(=demo) & kind(test) & binary(=a) & test(=common::in_common)"
        ),
    ]
}

/// Every witness of `name`'s tests starts with a dangling step in the
/// shared file and never passes through target `b`.
fn assert_dangling_from_common(report: &tree_hugger::BlastRadiusReport, name: &str) {
    for test in found(report, name) {
        let steps = witness(report, test);
        assert!(steps[0].starts_with("tests/common/mod.rs#") && steps[0].ends_with(" dangling"), "{steps:?}");
        assert!(steps[1..].iter().all(|step| !step.ends_with(" dangling")), "{steps:?}");
        assert!(steps.iter().all(|step| !step.starts_with("tests/b.rs")), "{steps:?}");
    }
}

#[test]
fn a_removed_declaration_used_through_a_shared_helper_follows_only_the_route_that_lost_it() {
    let repo = two_targets(SHARED_CALLS_A_VALUE, A_VALUE, "common::shared()", A_VALUE);
    let report = run(&repo, 3, false);
    // The ordinary report cannot tell the two routes apart.
    assert_eq!(dependents(&report, "a_value"), ["NameOnly tests/common/mod.rs#shared — Call crate::a_value@2:12 (ambiguous_module_route)"]);
    assert_eq!(tests(&report, "a_value"), target_a_tests(2));
    assert_dangling_from_common(&report, "a_value");
    assert_eq!(witness(&report, &found(&report, "a_value")[0]), [
        "tests/common/mod.rs#shared crate::a_value@2 dangling",
        "tests/a.rs#a_test common::shared@6",
    ]);
    assert_eq!(limits(symbol(&report, "a_value")), (0, 0, 0, 0));
}

#[test]
fn the_name_only_opt_in_keeps_a_removed_declarations_route_specific_tests() {
    let repo = two_targets(SHARED_CALLS_A_VALUE, A_VALUE, "common::shared()", A_VALUE);
    let report = run(&repo, 3, true);
    assert_eq!(tests(&report, "a_value"), target_a_tests(2));
    assert_dangling_from_common(&report, "a_value");
}

#[test]
fn a_shared_test_calling_a_removed_declaration_selects_only_the_route_that_lost_it() {
    let common = "#[test]\nfn in_common() {\n    crate::a_value();\n}\n";
    let repo = two_targets(common, A_VALUE, "assert!(true)", A_VALUE);
    let report = run(&repo, 1, false);
    assert_eq!(tests(&report, "a_value"), [
        "ReferencePath @1 Resolved tests/common/mod.rs#in_common -> package(=demo) & kind(test) & binary(=a) & test(=common::in_common)",
    ]);
    assert_dangling_from_common(&report, "a_value");
}

#[test]
fn a_removed_type_used_in_a_shared_signature_follows_only_the_route_that_lost_it() {
    let common = "pub fn shared() -> Option<crate::Value> {\n    None\n}\n\n#[test]\nfn in_common() {\n    shared();\n}\n";
    let decl = "pub struct Value;\n";
    let repo = two_targets(common, decl, "common::shared()", decl);
    let report = run(&repo, 3, false);
    assert_eq!(tests(&report, "Value"), target_a_tests(2));
    assert_dangling_from_common(&report, "Value");
}

#[test]
fn a_removed_field_initialized_and_read_in_a_shared_helper_follows_only_the_route_that_lost_it() {
    let common =
        "pub fn shared() -> u32 {\n    let value = crate::Value { n: 1 };\n    value.n\n}\n\n#[test]\nfn in_common() {\n    shared();\n}\n";
    let repo = two_targets(common, "pub struct Value {\n    pub n: u32,\n}\n", "common::shared()", "    pub n: u32,\n");
    let report = run(&repo, 3, false);
    assert_eq!(tests(&report, "n"), target_a_tests(2));
    assert_dangling_from_common(&report, "n");
    let removed = symbol(&report, "n");
    let sites: Vec<_> = removed.dependents.as_ref().unwrap().dependents.iter().flat_map(|dependent| &dependent.evidence).collect();
    assert_eq!(sites.len(), 2, "{:?}", dependents(&report, "n"));
    assert_eq!(limits(removed), (0, 0, 0, 0));
}

#[test]
fn a_removed_trait_implemented_in_a_shared_helper_follows_only_the_route_that_lost_it() {
    let common = "pub struct Local;\n\nimpl crate::Value for Local {}\n\npub fn shared() -> Local {\n    Local\n}\n\n#[test]\nfn in_common() {\n    shared();\n}\n";
    let decl = "pub trait Value {}\n";
    let repo = two_targets(common, decl, "common::shared()", decl);
    let report = run(&repo, 3, false);
    assert_eq!(tests(&report, "Value"), target_a_tests(3));
    assert_dangling_from_common(&report, "Value");
}

#[test]
fn a_removed_supertrait_of_a_shared_trait_follows_only_the_route_that_lost_it() {
    let common = "pub trait Local: crate::Value {}\n\npub fn shared(_: Option<&dyn Local>) -> u32 {\n    1\n}\n\n#[test]\nfn in_common() {\n    shared(None);\n}\n";
    let decl = "pub trait Value {}\n";
    let repo = two_targets(common, decl, "common::shared(None)", decl);
    let report = run(&repo, 3, false);
    assert_eq!(tests(&report, "Value"), target_a_tests(3));
    assert_dangling_from_common(&report, "Value");
}

const VALUE: &str = "pub fn value() -> u32 {\n    1\n}\n";

/// A library `value` used by `tests/shared/mod.rs`, mounted by target `a`
/// in the base and by target `b` in the working tree, which also removes
/// `value`. The shared bytes never change.
#[test]
fn a_removed_declarations_use_moved_to_another_target_keeps_no_historical_proof() {
    let shared = "#[test]\nfn t() {\n    demo::value();\n}\n";
    let repo = Repo::committed(&[
        ("Cargo.toml", MANIFEST),
        ("src/lib.rs", VALUE),
        ("tests/a.rs", "mod shared;\n"),
        ("tests/b.rs", ""),
        ("tests/shared/mod.rs", shared),
    ]);
    repo.write("src/lib.rs", "");
    repo.write("tests/a.rs", "");
    repo.write("tests/b.rs", "mod shared;\n");
    let report = run(&repo, 2, false);
    assert_eq!(dependents(&report, "value"), ["Resolved dangling tests/shared/mod.rs#t — Call demo::value@3:11"]);
    assert_eq!(tests(&report, "value"), ["ReferencePath @1 Resolved tests/shared/mod.rs#t -> unplaced UnprovenModuleRoute"]);
    assert_eq!(limits(symbol(&report, "value")), (0, 0, 0, 1));
}

#[test]
fn a_removed_declarations_use_in_a_renamed_module_keeps_no_historical_proof() {
    let shared = "#[test]\nfn t() {\n    demo::value();\n}\n";
    let repo = Repo::committed(&[
        ("Cargo.toml", MANIFEST),
        ("src/lib.rs", VALUE),
        ("tests/a.rs", "#[path = \"common/shared.rs\"]\nmod old;\n"),
        ("tests/common/shared.rs", shared),
    ]);
    repo.write("src/lib.rs", "");
    repo.edit("tests/a.rs", "mod old;", "mod new;");
    let report = run(&repo, 2, false);
    assert_eq!(tests(&report, "value"), ["ReferencePath @1 Resolved tests/common/shared.rs#t -> unplaced UnprovenModuleRoute"]);
    assert_eq!(limits(symbol(&report, "value")), (0, 0, 0, 1));
}

#[test]
fn a_removed_traits_ownerless_impl_moved_to_another_target_falls_back_nowhere() {
    let shared = "impl demo::Value for () {}\n\n#[test]\nfn t() {}\n";
    let repo = Repo::committed(&[
        ("Cargo.toml", MANIFEST),
        ("src/lib.rs", "pub trait Value {}\n"),
        ("tests/a.rs", "mod shared;\n"),
        ("tests/b.rs", ""),
        ("tests/shared/mod.rs", shared),
    ]);
    repo.write("src/lib.rs", "");
    repo.write("tests/a.rs", "");
    repo.write("tests/b.rs", "mod shared;\n");
    let report = run(&repo, 2, false);
    assert_eq!(tests(&report, "Value"), Vec::<String>::new());
    assert_eq!(limits(symbol(&report, "Value")), (0, 0, 1, 1));
}

#[test]
fn a_removed_declarations_use_on_an_unchanged_route_is_followed_with_dangling_evidence() {
    let repo = Repo::committed(&[
        ("Cargo.toml", MANIFEST),
        ("src/lib.rs", VALUE),
        ("tests/a.rs", "mod helper;\n\n#[test]\nfn a_test() {\n    helper::h();\n}\n"),
        ("tests/helper/mod.rs", "pub fn h() -> u32 {\n    demo::value()\n}\n"),
    ]);
    repo.write("src/lib.rs", "");
    let report = run(&repo, 2, false);
    assert_eq!(tests(&report, "value"), [
        "ReferencePath @2 Resolved tests/a.rs#a_test -> package(=demo) & kind(test) & binary(=a) & test(=a_test)",
    ]);
    assert_eq!(witness(&report, &found(&report, "value")[0]), [
        "tests/helper/mod.rs#h demo::value@2 dangling",
        "tests/a.rs#a_test helper::h@5",
    ]);
    assert_eq!(limits(symbol(&report, "value")), (0, 0, 0, 0));
}

/// The shared helper is new, so the base cannot prove which route lost
/// `a_value`: the call stays name-only for the test search too. The opt-in
/// follows it, but never into target `b`, whose own `a_value` binds it.
#[test]
fn the_name_only_opt_in_skips_a_placement_proven_to_bind_another_declaration() {
    let target = |name: &str| format!("{A_VALUE}\n#[test]\nfn {name}_test() {{\n    common::shared();\n}}\n");
    let repo = Repo::committed(&[("Cargo.toml", MANIFEST), ("src/lib.rs", ""), ("tests/a.rs", &target("a")), ("tests/b.rs", &target("b"))]);
    repo.write("tests/common/mod.rs", SHARED_CALLS_A_VALUE);
    repo.write("tests/a.rs", format!("mod common;\n\n{}", target("a").replacen(A_VALUE, "", 1)));
    repo.write("tests/b.rs", format!("mod common;\n\n{}", target("b")));
    assert!(tests(&run(&repo, 3, false), "a_value").is_empty());
    let report = run(&repo, 3, true);
    assert_eq!(tests(&report, "a_value"), target_a_tests(2).map(|line| line.replace(" Resolved ", " NameOnly ")));
}

/// Targets `a` and `b` both mount `common`, which uses `crate::a_value`. Target `a` declares `a_value`; target `b` glob-imports
/// two `a_value`s, so the resolver cannot decide `b`'s route. `edit` then
/// changes target `a`.
fn undecided_in_b(common: &str, edit: impl FnOnce(&Repo)) -> Repo {
    let a = format!("mod common;\n\n{A_VALUE}\n#[test]\nfn a_test() {{\n    common::shared();\n}}\n");
    let b = "mod common;\n\nmod x {\n    pub fn a_value() -> u32 {\n        7\n    }\n}\n\nmod y {\n    pub fn a_value() -> u32 {\n        8\n    }\n}\n\npub use x::*;\npub use y::*;\n\n#[test]\nfn b_test() {\n    common::shared();\n}\n";
    let repo = Repo::committed(&[
        ("Cargo.toml", MANIFEST),
        ("src/lib.rs", ""),
        ("tests/common/mod.rs", common),
        ("tests/a.rs", &a),
        ("tests/b.rs", b),
    ]);
    edit(&repo);
    repo
}

/// The modified or removed declaration's tests in target `a` keep their
/// proof; target `b`'s undecided route is an unfollowed name-only helper
/// site, followed at name-only when opted in, never with `a`'s strength or
/// dangling proof.
fn assert_undecided_in_b(repo: &Repo, removed: bool) {
    let off = run(repo, 3, false);
    assert_eq!(dependents(&off, "a_value"), ["NameOnly tests/common/mod.rs#shared — Call crate::a_value@2:12 (ambiguous_module_route)"]);
    assert_eq!(tests(&off, "a_value"), target_a_tests(2));
    assert_eq!(limits(symbol(&off, "a_value")), (1, 0, 0, 0));
    let on = run(repo, 3, true);
    assert_eq!(dependents(&on, "a_value"), dependents(&off, "a_value"));
    let expected: Vec<String> = target_a_tests(2).into_iter().chain(target_b_tests(2)).collect();
    assert_eq!(tests(&on, "a_value"), expected);
    assert_eq!(limits(symbol(&on, "a_value")), (0, 0, 0, 0));
    for test in found(&on, "a_value") {
        let steps = witness(&on, test);
        let through_b = steps.iter().any(|step| step.starts_with("tests/b.rs"));
        let in_b = matches!(&test.placement, TestPlacement::Placed(RunnerPlacement::Nextest(nextest))
            if nextest.filter.as_deref().is_some_and(|filter| filter.contains("binary(=b)")));
        if in_b {
            assert!(steps.iter().all(|step| !step.ends_with(" dangling")), "{steps:?}");
        } else {
            assert!(!through_b, "{steps:?}");
            assert_eq!(steps[0].ends_with(" dangling"), removed, "{steps:?}");
        }
    }
}

#[test]
fn a_modified_declaration_keeps_its_proven_route_beside_an_undecided_one() {
    let repo = undecided_in_b(SHARED_CALLS_A_VALUE, |repo| repo.edit("tests/a.rs", "    1\n", "    2\n"));
    assert_undecided_in_b(&repo, false);
}

#[test]
fn a_removed_declaration_keeps_its_proven_route_beside_an_undecided_one() {
    let repo = undecided_in_b(SHARED_CALLS_A_VALUE, |repo| repo.edit("tests/a.rs", A_VALUE, ""));
    assert_undecided_in_b(&repo, true);
    assert_dangling_from_common(&run(&repo, 3, false), "a_value");
}

#[test]
fn a_shared_test_using_a_declaration_one_route_cannot_decide_is_a_name_only_candidate_there() {
    let common = "pub fn shared() -> u32 {\n    1\n}\n\n#[test]\nfn in_common() {\n    crate::a_value();\n}\n";
    let repo = undecided_in_b(common, |repo| repo.edit("tests/a.rs", "    1\n", "    2\n"));
    for opt_in in [false, true] {
        let report = run(&repo, 1, opt_in);
        assert_eq!(tests(&report, "a_value"), [
            "ReferencePath @1 Resolved tests/common/mod.rs#in_common -> package(=demo) & kind(test) & binary(=a) & test(=common::in_common)",
            "ReferencePath @1 NameOnly tests/common/mod.rs#in_common -> package(=demo) & kind(test) & binary(=b) & test(=common::in_common)",
        ], "opt-in {opt_in}");
        assert_eq!(limits(symbol(&report, "a_value")), (0, 0, 0, 0), "opt-in {opt_in}");
    }
}

/// An item-level macro call might declare a module, so every placement of
/// the package is also unplaced; that is not the followed site's own route.
#[test]
fn a_followed_site_is_not_counted_for_its_files_graph_level_unresolved_contexts() {
    let lib = format!(
        "{PARSE}\nthread_local! {{}}\n\n#[cfg(test)]\nmod tests {{\n    #[test]\n    fn unit() {{\n        assert_eq!(super::parse(1), 2);\n    }}\n}}\n"
    );
    let repo = changed(&[("Cargo.toml", MANIFEST), ("src/lib.rs", &lib)]);
    let report = run(&repo, 1, false);
    assert_eq!(tests(&report, "parse"), [
        "ReferencePath @1 Established src/lib.rs#tests::unit -> package(=demo) & kind(lib) & binary(=demo) & test(=tests::unit)",
        "ReferencePath @1 Established src/lib.rs#tests::unit -> unplaced IncompleteModuleGraph",
    ]);
    assert_eq!(limits(symbol(&report, "parse")), (0, 0, 0, 0));
}

/// `tests/common/mod.rs` mounted through `#[path]` inside the inline module
/// `checks` of `tests/a.rs`.
const MOUNT: &str = "mod checks {\n    #[path = \"../common/mod.rs\"]\n    mod common;\n}\n";

/// A library `lib` whose working tree replaces `from` with `to`, and the
/// shared `common` file mounted by `tests/a.rs`, which is `base` in the
/// base and `current` in the working tree. The shared bytes never change.
fn remounted(lib: &str, (from, to): (&str, &str), common: &str, base: &str, current: &str) -> Repo {
    let repo = Repo::committed(&[("Cargo.toml", MANIFEST), ("src/lib.rs", lib), ("tests/a.rs", base), ("tests/common/mod.rs", common)]);
    std::fs::create_dir_all(repo.path().join("tests/checks")).unwrap();
    repo.edit("src/lib.rs", from, to);
    repo.write("tests/a.rs", current);
    repo
}

/// `mod unrelated {}` inserted before [`MOUNT`].
fn inserted() -> String {
    format!("mod unrelated {{}}\n\n{MOUNT}")
}

const CALLS_VALUE: &str = "#[test]\nfn t() {\n    demo::value();\n}\n";

/// The one test of `tests/common/mod.rs`, as mounted by [`MOUNT`].
fn checks_common_t(selection: &str, distance: usize, tier: &str) -> [String; 1] {
    [format!(
        "{selection} @{distance} {tier} tests/common/mod.rs#t -> package(=demo) & kind(test) & binary(=a) & test(=checks::common::t)"
    )]
}

#[test]
fn a_removed_declarations_shared_use_keeps_its_route_when_an_unrelated_sibling_is_inserted_before_it() {
    let control = remounted(VALUE, (VALUE, ""), CALLS_VALUE, MOUNT, MOUNT);
    let repo = remounted(VALUE, (VALUE, ""), CALLS_VALUE, MOUNT, &inserted());
    for repo in [control, repo] {
        let report = run(&repo, 3, false);
        assert_eq!(dependents(&report, "value"), ["Resolved dangling tests/common/mod.rs#t — Call demo::value@3:11"]);
        assert_eq!(tests(&report, "value"), checks_common_t("ReferencePath", 1, "Resolved"));
        assert_eq!(witness(&report, &found(&report, "value")[0]), ["tests/common/mod.rs#t demo::value@3 dangling"]);
        assert_eq!(limits(symbol(&report, "value")), (0, 0, 0, 0));
    }
}

#[test]
fn a_removed_declarations_use_in_an_inline_module_keeps_its_route_when_earlier_siblings_change() {
    let checks = "mod checks {\n    #[test]\n    fn t() {\n        demo::value();\n    }\n}\n";
    let edits = [
        (checks.to_owned(), format!("mod unrelated {{}}\n\n{checks}")),
        (format!("mod first {{}}\n\n{checks}"), format!("{checks}\nmod first {{}}\n")),
    ];
    for (base, current) in edits {
        let repo = Repo::committed(&[("Cargo.toml", MANIFEST), ("src/lib.rs", VALUE), ("tests/a.rs", &base)]);
        repo.write("src/lib.rs", "");
        repo.write("tests/a.rs", &current);
        let report = run(&repo, 2, false);
        assert_eq!(tests(&report, "value"), [
            "ReferencePath @1 Resolved tests/a.rs#checks::t -> package(=demo) & kind(test) & binary(=a) & test(=checks::t)",
        ], "{current}");
        assert_eq!(limits(symbol(&report, "value")), (0, 0, 0, 0), "{current}");
    }
}

/// Each collector that feeds historical pairing keeps the route of a use
/// in `tests/common/mod.rs` when `tests/a.rs` gains an unrelated sibling
/// before `checks`.
macro_rules! inserted_sibling_keeps_the_route {
    ($($test:ident: $lib:expr, $removed:expr, $common:expr, $name:literal, $depth:literal => $expected:expr;)*) => {$(
        #[test]
        fn $test() {
            let repo = remounted($lib, ($removed, ""), $common, MOUNT, &inserted());
            let report = run(&repo, 3, false);
            assert_eq!(tests(&report, $name), $expected);
            assert_eq!(limits(symbol(&report, $name)), (0, 0, 0, 0));
        }
    )*};
}

const FIELD: &str = "pub struct Value {\n    pub n: u32,\n}\n";
const TRAIT: &str = "pub trait Value {}\n";

inserted_sibling_keeps_the_route! {
    an_inserted_sibling_keeps_a_helper_call_of_a_removed_function:
        VALUE, VALUE, "pub fn shared() -> u32 {\n    demo::value()\n}\n\n#[test]\nfn t() {\n    shared();\n}\n",
        "value", 2 => checks_common_t("ReferencePath", 2, "Resolved");
    an_inserted_sibling_keeps_a_helper_signature_using_a_removed_type:
        "pub struct Value;\n", "pub struct Value;\n",
        "pub fn shared(_: Option<demo::Value>) -> u32 {\n    1\n}\n\n#[test]\nfn t() {\n    shared(None);\n}\n",
        "Value", 2 => checks_common_t("ReferencePath", 2, "Resolved");
    an_inserted_sibling_keeps_a_removed_fields_initializer:
        FIELD, "    pub n: u32,\n",
        "pub fn shared() {\n    let _ = demo::Value { n: 1 };\n}\n\n#[test]\nfn t() {\n    shared();\n}\n",
        "n", 2 => checks_common_t("ReferencePath", 2, "Resolved");
    an_inserted_sibling_keeps_a_removed_fields_initializer_and_read:
        FIELD, "    pub n: u32,\n",
        "pub fn shared() -> u32 {\n    let value = demo::Value { n: 1 };\n    value.n\n}\n\n#[test]\nfn t() {\n    shared();\n}\n",
        "n", 2 => checks_common_t("ReferencePath", 2, "Resolved");
    an_inserted_sibling_keeps_an_impl_of_a_removed_trait:
        TRAIT, TRAIT,
        "pub struct Local;\n\nimpl demo::Value for Local {}\n\npub fn shared() -> Local {\n    Local\n}\n\n#[test]\nfn t() {\n    shared();\n}\n",
        "Value", 3 => checks_common_t("ReferencePath", 3, "Resolved");
    an_inserted_sibling_keeps_a_removed_supertrait:
        TRAIT, TRAIT,
        "pub trait Local: demo::Value {}\n\npub fn shared(_: Option<&dyn Local>) -> u32 {\n    1\n}\n\n#[test]\nfn t() {\n    shared(None);\n}\n",
        "Value", 3 => checks_common_t("ReferencePath", 3, "Resolved");
    an_inserted_sibling_keeps_the_file_fallback_of_a_removed_traits_ownerless_impl:
        TRAIT, TRAIT, "impl demo::Value for () {}\n\n#[test]\nfn t() {}\n",
        "Value", 1 => checks_common_t("FileFallback", 1, "-");
}

#[test]
fn other_harmless_edits_of_earlier_siblings_keep_a_removed_declarations_shared_route() {
    let sibling = format!("mod unrelated {{}}\n\n{MOUNT}");
    let edits = [
        (sibling.clone(), MOUNT.to_owned()),
        (sibling.clone(), format!("{MOUNT}\nmod unrelated {{}}\n")),
        (sibling, format!("mod unrelated {{\n    mod inner {{}}\n}}\n\n{MOUNT}")),
        (MOUNT.to_owned(), format!("{MOUNT}\nmod unrelated {{}}\n")),
    ];
    for (base, current) in edits {
        let report = run(&remounted(VALUE, (VALUE, ""), CALLS_VALUE, &base, &current), 2, false);
        assert_eq!(tests(&report, "value"), checks_common_t("ReferencePath", 1, "Resolved"), "{current}");
        assert_eq!(limits(symbol(&report, "value")), (0, 0, 0, 0), "{current}");
    }
}

#[test]
fn a_modified_declarations_shared_use_is_placed_beside_an_inserted_sibling() {
    let report = run(&remounted(VALUE, ("    1\n", "    2\n"), CALLS_VALUE, MOUNT, &inserted()), 2, false);
    assert_eq!(tests(&report, "value"), checks_common_t("ReferencePath", 1, "Resolved"));
    assert_eq!(limits(symbol(&report, "value")), (0, 0, 0, 0));
}

#[test]
fn a_removed_declarations_use_under_a_renamed_inline_module_keeps_no_historical_proof_beside_an_inserted_sibling() {
    let renamed = format!("mod unrelated {{}}\n\n{}", MOUNT.replace("mod checks", "mod renamed"));
    let repo = remounted(VALUE, (VALUE, ""), CALLS_VALUE, MOUNT, &renamed);
    std::fs::create_dir_all(repo.path().join("tests/renamed")).unwrap();
    let report = run(&repo, 2, false);
    assert_eq!(tests(&report, "value"), ["ReferencePath @1 Resolved tests/common/mod.rs#t -> unplaced UnprovenModuleRoute"]);
    assert_eq!(limits(symbol(&report, "value")), (0, 0, 0, 1));
}

/// `cfg` twins: two `mod imp` whose order is swapped in the working tree,
/// which also removes `value`. Only the `unix` twin imports it; the other
/// declares its own `v`. The ordinary report cannot choose a twin, but the
/// `unix` twin's use is proven dangling from that same twin's history (its
/// `use` item and its base declarations), never from the twin now at its
/// position, which would bind the local `v`.
#[test]
fn swapped_cfg_twins_keep_each_twins_own_historical_proof() {
    let unix = "#[cfg(unix)]\nmod imp {\n    use demo::value as v;\n\n    #[test]\n    fn t() {\n        v();\n    }\n}\n";
    let other = "#[cfg(not(unix))]\nmod imp {\n    fn v() {}\n\n    #[test]\n    fn t() {\n        v();\n    }\n}\n";
    let repo = Repo::committed(&[("Cargo.toml", MANIFEST), ("src/lib.rs", VALUE), ("tests/a.rs", &format!("{unix}\n{other}"))]);
    repo.write("src/lib.rs", "");
    repo.write("tests/a.rs", format!("{other}\n{unix}"));
    let report = run(&repo, 2, false);
    assert_eq!(dependents(&report, "value"), ["NameOnly tests/a.rs#imp::t — Call v@17:9 (conditional_declaration)"]);
    assert_eq!(tests(&report, "value"), [
        "ReferencePath @1 Resolved tests/a.rs#imp::t -> package(=demo) & kind(test) & binary(=a) & test(=imp::t)",
    ]);
    assert_eq!(witness(&report, &found(&report, "value")[0]), ["tests/a.rs#imp::t v@17 dangling"]);
    assert_eq!(limits(symbol(&report, "value")), (0, 0, 0, 0));
}

/// A package with the feature `use-demo` whose `src/lib.rs` is `lib` and
/// whose test targets mount `tests/common/mod.rs` (`common`), each running
/// `call` in a test. Target `a` (when `with_a`) imports `demo::{item}`, so
/// it proves `common`'s `crate::{item}`; target `b` imports it only with the
/// feature and declares `local` without it, so its route stays undecided.
/// The working tree then replaces `edit.0` with `edit.1` in `src/lib.rs`.
fn conditional(lib: &str, edit: (&str, &str), item: &str, local: &str, common: &str, call: &str, with_a: bool) -> Repo {
    let manifest = format!("{MANIFEST}\n[features]\nuse-demo = []\n");
    let a = format!("mod common;\n\npub use demo::{item};\n\n#[test]\nfn a_test() {{\n    {call};\n}}\n");
    let b = format!(
        "mod common;\n\n#[cfg(feature = \"use-demo\")]\npub use demo::{item};\n#[cfg(not(feature = \"use-demo\"))]\n{local}\n#[test]\nfn b_test() {{\n    {call};\n}}\n"
    );
    let mut files = vec![("Cargo.toml", manifest.as_str()), ("src/lib.rs", lib), ("tests/common/mod.rs", common), ("tests/b.rs", &b)];
    if with_a {
        files.push(("tests/a.rs", &a));
    }
    let repo = Repo::committed(&files);
    repo.edit("src/lib.rs", edit.0, edit.1);
    repo
}

/// The tests of target `b` that reach the shared helper, at `distance`,
/// as name-only candidates.
fn target_b_tests(distance: usize) -> [String; 2] {
    [
        format!("ReferencePath @{distance} NameOnly tests/b.rs#b_test -> package(=demo) & kind(test) & binary(=b) & test(=b_test)"),
        format!(
            "ReferencePath @{distance} NameOnly tests/common/mod.rs#in_common -> package(=demo) & kind(test) & binary(=b) & test(=common::in_common)"
        ),
    ]
}

const B_VALUE: &str = "pub fn value() -> u32 {\n    7\n}\n";
const CALL: &str = "pub fn shared() -> u32 {\n    crate::value()\n}\n\n#[test]\nfn in_common() {\n    shared();\n}\n";
const STRUCT: &str = "pub struct Value;\n";
const FIELD_U64: (&str, &str) = ("n: u32", "n: u64");
const SEND: (&str, &str) = ("Value {}", "Value: Send {}");

/// A helper path into target `b` whose binding is uncertain is followed
/// at name-only only when opted in, beside target `a`'s proven path, and
/// is counted as an unfollowed name-only helper site otherwise.
macro_rules! a_proven_target_keeps_the_uncertain_paths_of_another {
    ($($test:ident: $lib:expr, $edit:expr, $item:literal, $local:expr, $common:expr, $call:literal, $name:literal, $distance:literal, $unfollowed:literal;)*) => {$(
        #[test]
        fn $test() {
            let repo = conditional($lib, $edit, $item, $local, $common, $call, true);
            let off = run(&repo, 3, false);
            assert_eq!(tests(&off, $name), target_a_tests($distance));
            assert_eq!(limits(symbol(&off, $name)), ($unfollowed, 0, 0, 0));
            let on = run(&repo, 3, true);
            let expected: Vec<String> = target_a_tests($distance).into_iter().chain(target_b_tests($distance)).collect();
            assert_eq!(tests(&on, $name), expected);
            assert_eq!(limits(symbol(&on, $name)), (0, 0, 0, 0));
            assert_eq!(dependents(&on, $name), dependents(&off, $name));
            for test in found(&on, $name).iter().filter(|test| test.tier == Some(tree_hugger::package::references::Tier::NameOnly)) {
                assert!(witness(&on, test).iter().all(|step| !step.starts_with("tests/a.rs")), "{:?}", witness(&on, test));
            }
        }
    )*};
}

a_proven_target_keeps_the_uncertain_paths_of_another! {
    a_proven_target_keeps_the_uncertain_helper_call_of_another:
        VALUE, ("    1\n", "    2\n"), "value", B_VALUE, CALL, "common::shared()", "value", 2, 1;
    a_proven_target_keeps_the_uncertain_type_use_of_another:
        STRUCT, ("Value;", "Value {}"), "Value", STRUCT,
        "pub fn shared() -> Option<crate::Value> {\n    None\n}\n\n#[test]\nfn in_common() {\n    shared();\n}\n",
        "common::shared()", "Value", 2, 1;
    a_proven_target_keeps_the_uncertain_field_initializer_of_another:
        FIELD, FIELD_U64, "Value", FIELD,
        "pub fn shared() {\n    let _ = crate::Value { n: 1 };\n}\n\n#[test]\nfn in_common() {\n    shared();\n}\n",
        "common::shared()", "n", 2, 1;
    a_proven_target_keeps_the_uncertain_field_read_of_another:
        FIELD, FIELD_U64, "Value", FIELD,
        "pub fn shared() -> u32 {\n    let v = crate::Value { n: 1 };\n    v.n as u32\n}\n\n#[test]\nfn in_common() {\n    shared();\n}\n",
        "common::shared()", "n", 2, 2;
    a_proven_target_keeps_the_uncertain_impl_of_another:
        TRAIT, SEND, "Value", TRAIT,
        "pub struct Local;\n\nimpl crate::Value for Local {}\n\npub fn shared() -> Local {\n    Local\n}\n\n#[test]\nfn in_common() {\n    shared();\n}\n",
        "common::shared()", "Value", 3, 1;
    a_proven_target_keeps_the_uncertain_supertrait_of_another:
        TRAIT, SEND, "Value", TRAIT,
        "pub trait Local: crate::Value {}\n\npub fn shared(_: Option<&dyn Local>) -> u32 {\n    1\n}\n\n#[test]\nfn in_common() {\n    shared(None);\n}\n",
        "common::shared(None)", "Value", 3, 1;
}

/// A shared test that uses the declaration directly is a name-only
/// candidate in target `b`, placed by its known Cargo name, in both modes.
#[test]
fn a_shared_test_with_an_uncertain_binding_in_one_target_is_placed_there_at_name_only() {
    let common = "pub fn shared() -> u32 {\n    1\n}\n\n#[test]\nfn in_common() {\n    crate::value();\n}\n";
    let repo = conditional(VALUE, ("    1\n", "    2\n"), "value", B_VALUE, common, "common::shared()", true);
    for opt_in in [false, true] {
        let report = run(&repo, 3, opt_in);
        assert_eq!(tests(&report, "value"), [
            "ReferencePath @1 Resolved tests/common/mod.rs#in_common -> package(=demo) & kind(test) & binary(=a) & test(=common::in_common)",
            "ReferencePath @1 NameOnly tests/common/mod.rs#in_common -> package(=demo) & kind(test) & binary(=b) & test(=common::in_common)",
        ], "opt-in {opt_in}");
        assert_eq!(limits(symbol(&report, "value")), (0, 0, 0, 0), "opt-in {opt_in}");
    }
}

/// An ownerless impl in the shared file falls back to the file's tests in
/// both targets, the uncertain one included.
#[test]
fn an_ownerless_impl_with_an_uncertain_binding_in_one_target_falls_back_in_both() {
    let common = "impl crate::Value for () {}\n\n#[test]\nfn t() {}\n";
    let repo = conditional(TRAIT, SEND, "Value", TRAIT, common, "assert!(true)", true);
    for opt_in in [false, true] {
        let report = run(&repo, 3, opt_in);
        assert_eq!(tests(&report, "Value"), [
            "FileFallback @1 - tests/common/mod.rs#t -> package(=demo) & kind(test) & binary(=a) & test(=common::t)",
            "FileFallback @1 - tests/common/mod.rs#t -> package(=demo) & kind(test) & binary(=b) & test(=common::t)",
        ], "opt-in {opt_in}");
        assert_eq!(limits(symbol(&report, "Value")), (0, 0, 0, 0), "opt-in {opt_in}");
    }
}

#[test]
fn an_uncertain_binding_alone_is_followed_only_when_opted_in() {
    let repo = conditional(VALUE, ("    1\n", "    2\n"), "value", B_VALUE, CALL, "common::shared()", false);
    let off = run(&repo, 3, false);
    assert!(tests(&off, "value").is_empty());
    assert_eq!(limits(symbol(&off, "value")), (1, 0, 0, 0));
    let on = run(&repo, 3, true);
    assert_eq!(tests(&on, "value"), target_b_tests(2));
    assert_eq!(limits(symbol(&on, "value")), (0, 0, 0, 0));
}
