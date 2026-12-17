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
