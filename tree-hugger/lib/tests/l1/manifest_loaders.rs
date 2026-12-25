//! The strict Cargo and Node manifest loaders and the package-boundary
//! classifier.
//!
//! Each cell starts from one representative manifest and makes exactly one
//! edit. Every field validator gets the full shape matrix once (control,
//! absent, null for JSON, wrong whole type, wrong one element, wrong every
//! element, empty, where each applies); a further field sharing a validator
//! gets one positive and one invalid wiring cell. The guard tests keep the
//! generated cells and the matrix tables equal.

use std::path::Path;

use tree_hugger::package::manifest::{
    CargoBuildScript, CargoEdition, CargoManifest, CargoTargetKind, ExportCondition, ExportTarget, ManifestError, ManifestFacts, NodeExports, NodeManifest,
    PackageBoundary, RustEdition, classify_manifest, classify_package_root, load_cargo_manifest, load_node_manifest,
};

const CARGO: &str = r#"[package]
name = "sample"
version = "0.1.0"
autolib = true
autobins = true
autotests = true
autoexamples = true
autobenches = true

[lib]
name = "sample_lib"
path = "src/lib.rs"

[[bin]]
name = "tool"
path = "src/bin/tool.rs"

[[test]]
name = "it"
path = "tests/it.rs"

[[example]]
name = "demo"
path = "examples/demo.rs"

[[bench]]
name = "speed"
path = "benches/speed.rs"

[dependencies]
serde = { version = "1", features = ["derive"] }
"#;

const NODE: &str = r#"{
  "name": "@scope/sample",
  "version": "1.0.0",
  "type": "module",
  "exports": {
    ".": {
      "types": "./dist/index.d.ts",
      "import": "./dist/index.js",
      "require": "./dist/index.cjs"
    },
    "./utils": "./dist/utils.js",
    "./internal/*": null
  },
  "dependencies": { "left-pad": "^1.0.0" }
}
"#;

/// `control` with `from` replaced by `to`. A `to` starting with `@root `
/// removes `from` and writes the rest at the top of the document instead,
/// because a TOML root key cannot follow a table header.
fn edited(control: &str, from: &str, to: &str) -> String {
    assert!(control.contains(from), "the cell's edit must apply: {from:?}");
    match to.strip_prefix("@root ") {
        Some(root) => format!("{root}{}", control.replacen(from, "", 1)),
        None => control.replacen(from, to, 1),
    }
}

fn cargo(from: &str, to: &str) -> Result<CargoManifest, ManifestError> {
    load_cargo_manifest(Path::new("Cargo.toml"), edited(CARGO, from, to).as_bytes())
}

fn node(from: &str, to: &str) -> Result<NodeManifest, ManifestError> {
    load_node_manifest(Path::new("package.json"), edited(NODE, from, to).as_bytes())
}

/// The result is a located error at `pointer`.
fn invalid_at<T: std::fmt::Debug>(result: Result<T, ManifestError>, pointer: &str) {
    match result {
        Err(ManifestError::Invalid { pointer: at, location, .. }) => {
            assert_eq!(at, pointer);
            assert!(location.is_some(), "the error must be located");
        }
        other => panic!("expected an invalid manifest at {pointer:?}, got {other:?}"),
    }
}

macro_rules! cells {
    ($table:ident, $load:ident: $($name:ident: $from:expr => $to:expr, |$result:ident| $check:expr;)*) => {
        const $table: &[&str] = &[$(stringify!($name)),*];
        $(
            #[test]
            fn $name() {
                let $result = $load($from, $to);
                $check;
            }
        )*
    };
}

// ─── Cargo ──────────────────────────────────────────────────────────────

/// (validator or wiring field, cases) the Cargo cells must cover.
const CARGO_MATRIX: &[(&str, &[&str])] = &[
    ("package", &["control", "absent_with_workspace", "absent_without_workspace", "wrong_type", "empty"]),
    ("workspace", &["positive", "invalid"]),
    ("lib", &["positive", "invalid"]),
    ("package_name", &["control", "absent", "wrong_type", "empty"]),
    ("lib_name", &["positive", "invalid"]),
    ("target_name", &["positive", "invalid"]),
    ("autolib", &["control", "absent", "wrong_type", "false"]),
    ("autobins", &["positive", "invalid"]),
    ("autotests", &["positive", "invalid"]),
    ("autoexamples", &["positive", "invalid"]),
    ("autobenches", &["positive", "invalid"]),
    ("build", &["absent", "conventional", "disabled", "path", "wrong_type", "table", "empty_path",
        "outside_package", "absolute", "wrong_one_element", "wrong_every_element", "empty_element", "empty_array", "multiple_scripts"]),
    ("package_edition", &["absent", "explicit", "inherited", "dotted", "empty", "unknown", "wrong_type",
        "wrong_inheritance_type", "inheritance_false", "empty_inheritance"]),
    ("package_workspace", &["absent", "positive", "invalid", "empty"]),
    ("workspace_package", &["positive", "invalid"]),
    ("workspace_edition", &["absent", "positive", "invalid"]),
    ("lib_edition", &["absent", "positive", "invalid"]),
    ("bin_edition", &["positive", "invalid"]),
    ("bin", &["control", "absent", "wrong_type", "wrong_one_element", "wrong_every_element", "empty"]),
    ("test", &["positive", "invalid"]),
    ("example", &["positive", "invalid"]),
    ("bench", &["positive", "invalid"]),
    ("lib_path", &["control", "absent", "wrong_type", "empty", "escapes_scope", "absolute"]),
    ("bin_path", &["positive", "invalid"]),
    ("document", &["duplicate_key", "trailing_content", "not_utf8", "unrelated_fields", "null"]),
];

cells! { CARGO_CELLS, cargo:
    cargo_package_control: "" => "", |r| {
        let manifest = r.unwrap();
        assert_eq!(manifest.package.unwrap().name.as_deref(), Some("sample"));
        assert!(!manifest.workspace);
    };
    cargo_package_absent_with_workspace: "[package]\nname = \"sample\"\nversion = \"0.1.0\"\nautolib = true\nautobins = true\nautotests = true\nautoexamples = true\nautobenches = true\n" => "[workspace]\n", |r| {
        let manifest = r.unwrap();
        assert!(manifest.package.is_none() && manifest.workspace);
    };
    cargo_package_absent_without_workspace: "[package]\nname = \"sample\"\nversion = \"0.1.0\"\nautolib = true\nautobins = true\nautotests = true\nautoexamples = true\nautobenches = true\n" => "", |r| invalid_at(r, "");
    cargo_package_wrong_type: "[package]\nname = \"sample\"\nversion = \"0.1.0\"\nautolib = true\nautobins = true\nautotests = true\nautoexamples = true\nautobenches = true\n" => "package = \"sample\"\n", |r| invalid_at(r, "/package");
    cargo_package_empty: "name = \"sample\"\nversion = \"0.1.0\"\nautolib = true\nautobins = true\nautotests = true\nautoexamples = true\nautobenches = true\n" => "", |r| {
        let package = r.unwrap().package.expect("an empty [package] still bounds a package");
        assert_eq!(package.name, None);
        assert!(package.autolib && package.autobins.is_none());
    };
    cargo_workspace_positive: "[dependencies]" => "[workspace]\nmembers = []\n\n[dependencies]", |r| {
        let manifest = r.unwrap();
        assert!(manifest.workspace && manifest.package.is_some());
    };
    cargo_workspace_invalid: "" => "@root workspace = 1\n", |r| invalid_at(r, "/workspace");
    cargo_lib_positive: "[lib]\nname = \"sample_lib\"\npath = \"src/lib.rs\"\n" => "", |r| assert_eq!(r.unwrap().lib, None);
    cargo_lib_invalid: "[lib]\nname = \"sample_lib\"\npath = \"src/lib.rs\"\n" => "@root lib = [1]\n", |r| invalid_at(r, "/lib");
    cargo_package_name_control: "" => "", |r| assert_eq!(r.unwrap().package.unwrap().name.as_deref(), Some("sample"));
    cargo_package_name_absent: "name = \"sample\"\n" => "", |r| assert_eq!(r.unwrap().package.unwrap().name, None);
    cargo_package_name_wrong_type: "name = \"sample\"" => "name = 7", |r| invalid_at(r, "/package/name");
    cargo_package_name_empty: "name = \"sample\"" => "name = \"\"", |r| invalid_at(r, "/package/name");
    cargo_lib_name_positive: "name = \"sample_lib\"" => "name = \"renamed\"", |r| assert_eq!(r.unwrap().lib.unwrap().name.as_deref(), Some("renamed"));
    cargo_lib_name_invalid: "name = \"sample_lib\"" => "name = false", |r| invalid_at(r, "/lib/name");
    cargo_target_name_positive: "name = \"tool\"" => "name = \"other\"", |r| assert_eq!(r.unwrap().bins.unwrap()[0].name.as_deref(), Some("other"));
    cargo_target_name_invalid: "name = \"tool\"\n" => "", |r| invalid_at(r, "/bin/0");
    cargo_autolib_control: "" => "", |r| assert!(r.unwrap().package.unwrap().autolib);
    cargo_autolib_absent: "autolib = true\n" => "", |r| assert!(r.unwrap().package.unwrap().autolib, "omitted means true");
    cargo_autolib_wrong_type: "autolib = true" => "autolib = \"yes\"", |r| invalid_at(r, "/package/autolib");
    cargo_autolib_false: "autolib = true" => "autolib = false", |r| assert!(!r.unwrap().package.unwrap().autolib);
    cargo_autobins_positive: "autobins = true" => "autobins = false", |r| assert_eq!(r.unwrap().package.unwrap().autobins, Some(false));
    cargo_autobins_invalid: "autobins = true" => "autobins = 0", |r| invalid_at(r, "/package/autobins");
    cargo_autotests_positive: "autotests = true" => "autotests = false", |r| assert_eq!(r.unwrap().package.unwrap().autotests, Some(false));
    cargo_autotests_invalid: "autotests = true" => "autotests = []", |r| invalid_at(r, "/package/autotests");
    cargo_autoexamples_positive: "autoexamples = true" => "autoexamples = false", |r| assert_eq!(r.unwrap().package.unwrap().autoexamples, Some(false));
    cargo_autoexamples_invalid: "autoexamples = true" => "autoexamples = \"\"", |r| invalid_at(r, "/package/autoexamples");
    cargo_autobenches_positive: "autobenches = true" => "autobenches = false", |r| assert_eq!(r.unwrap().package.unwrap().autobenches, Some(false));
    cargo_autobenches_invalid: "autobenches = true" => "autobenches = 1.5", |r| invalid_at(r, "/package/autobenches");
    cargo_build_absent: "" => "", |r| assert_eq!(r.unwrap().package.unwrap().build, CargoBuildScript::Conventional);
    cargo_build_conventional: "autobins = true" => "autobins = true\nbuild = true", |r| {
        assert_eq!(r.unwrap().package.unwrap().build, CargoBuildScript::Conventional);
    };
    cargo_build_disabled: "autobins = true" => "autobins = true\nbuild = false", |r| {
        assert_eq!(r.unwrap().package.unwrap().build, CargoBuildScript::Disabled);
    };
    cargo_build_path: "autobins = true" => "autobins = true\nbuild = \"tools/build.rs\"", |r| {
        assert_eq!(r.unwrap().package.unwrap().build, CargoBuildScript::Path("tools/build.rs".into()));
    };
    cargo_build_wrong_type: "autobins = true" => "autobins = true\nbuild = 1", |r| invalid_at(r, "/package/build");
    cargo_build_table: "autobins = true" => "autobins = true\nbuild = {}", |r| invalid_at(r, "/package/build");
    cargo_build_empty_path: "autobins = true" => "autobins = true\nbuild = \"\"", |r| invalid_at(r, "/package/build");
    cargo_build_outside_package: "autobins = true" => "autobins = true\nbuild = \"../build.rs\"", |r| invalid_at(r, "/package/build");
    cargo_build_absolute: "autobins = true" => "autobins = true\nbuild = \"/build.rs\"", |r| invalid_at(r, "/package/build");
    cargo_build_wrong_one_element: "autobins = true" => "autobins = true\nbuild = [\"build.rs\", 7]", |r| invalid_at(r, "/package/build/1");
    cargo_build_wrong_every_element: "autobins = true" => "autobins = true\nbuild = [1, false]", |r| invalid_at(r, "/package/build/0");
    cargo_build_empty_element: "autobins = true" => "autobins = true\nbuild = [\"\"]", |r| invalid_at(r, "/package/build/0");
    cargo_build_empty_array: "autobins = true" => "autobins = true\nbuild = []", |r| unsupported_build(r);
    cargo_build_multiple_scripts: "autobins = true" => "autobins = true\nbuild = [\"build.rs\", \"tools/build.rs\"]", |r| unsupported_build(r);
    cargo_package_edition_absent: "" => "", |r| {
        assert_eq!(r.unwrap().package.unwrap().edition, CargoEdition::Known(RustEdition::Rust2015));
    };
    cargo_package_edition_explicit: "version = \"0.1.0\"" => "version = \"0.1.0\"\nedition = \"2021\"", |r| {
        assert_eq!(r.unwrap().package.unwrap().edition, CargoEdition::Known(RustEdition::Rust2021));
    };
    cargo_package_edition_inherited: "version = \"0.1.0\"" => "version = \"0.1.0\"\nedition = { workspace = true }", |r| {
        assert_eq!(r.unwrap().package.unwrap().edition, CargoEdition::Workspace);
    };
    cargo_package_edition_dotted: "version = \"0.1.0\"" => "version = \"0.1.0\"\nedition.workspace = true", |r| {
        assert_eq!(r.unwrap().package.unwrap().edition, CargoEdition::Workspace);
    };
    cargo_package_edition_empty: "version = \"0.1.0\"" => "version = \"0.1.0\"\nedition = \"\"", |r| invalid_at(r, "/package/edition");
    cargo_package_edition_unknown: "version = \"0.1.0\"" => "version = \"0.1.0\"\nedition = \"2099\"", |r| invalid_at(r, "/package/edition");
    cargo_package_edition_wrong_type: "version = \"0.1.0\"" => "version = \"0.1.0\"\nedition = 2021", |r| invalid_at(r, "/package/edition");
    cargo_package_edition_wrong_inheritance_type: "version = \"0.1.0\"" => "version = \"0.1.0\"\nedition.workspace = \"true\"", |r| {
        invalid_at(r, "/package/edition/workspace");
    };
    cargo_package_edition_inheritance_false: "version = \"0.1.0\"" => "version = \"0.1.0\"\nedition.workspace = false", |r| {
        invalid_at(r, "/package/edition/workspace");
    };
    cargo_package_edition_empty_inheritance: "version = \"0.1.0\"" => "version = \"0.1.0\"\nedition = {}", |r| {
        invalid_at(r, "/package/edition/workspace");
    };
    cargo_package_workspace_absent: "" => "", |r| assert_eq!(r.unwrap().package.unwrap().workspace, None);
    cargo_package_workspace_positive: "version = \"0.1.0\"" => "version = \"0.1.0\"\nworkspace = \"..\"", |r| {
        assert_eq!(r.unwrap().package.unwrap().workspace.as_deref(), Some(".."));
    };
    cargo_package_workspace_invalid: "version = \"0.1.0\"" => "version = \"0.1.0\"\nworkspace = 1", |r| invalid_at(r, "/package/workspace");
    cargo_package_workspace_empty: "version = \"0.1.0\"" => "version = \"0.1.0\"\nworkspace = \"\"", |r| invalid_at(r, "/package/workspace");
    cargo_workspace_package_positive: "[dependencies]" => "[workspace]\npackage = { edition = \"2018\" }\n\n[dependencies]", |r| {
        assert_eq!(r.unwrap().workspace_edition, Some(RustEdition::Rust2018));
    };
    cargo_workspace_package_invalid: "[dependencies]" => "[workspace]\npackage = []\n\n[dependencies]", |r| invalid_at(r, "/workspace/package");
    cargo_workspace_edition_absent: "[dependencies]" => "[workspace.package]\n\n[dependencies]", |r| assert_eq!(r.unwrap().workspace_edition, None);
    cargo_workspace_edition_positive: "[dependencies]" => "[workspace.package]\nedition = \"2024\"\n\n[dependencies]", |r| {
        assert_eq!(r.unwrap().workspace_edition, Some(RustEdition::Rust2024));
    };
    cargo_workspace_edition_invalid: "[dependencies]" => "[workspace.package]\nedition = { workspace = true }\n\n[dependencies]", |r| {
        invalid_at(r, "/workspace/package/edition");
    };
    cargo_lib_edition_absent: "" => "", |r| assert_eq!(r.unwrap().lib.unwrap().edition, None);
    cargo_lib_edition_positive: "path = \"src/lib.rs\"" => "path = \"src/lib.rs\"\nedition = \"2015\"", |r| {
        assert_eq!(r.unwrap().lib.unwrap().edition, Some(RustEdition::Rust2015));
    };
    cargo_lib_edition_invalid: "path = \"src/lib.rs\"" => "path = \"src/lib.rs\"\nedition = []", |r| invalid_at(r, "/lib/edition");
    cargo_bin_edition_positive: "path = \"src/bin/tool.rs\"" => "path = \"src/bin/tool.rs\"\nedition = \"2021\"", |r| {
        assert_eq!(r.unwrap().bins.unwrap()[0].edition, Some(RustEdition::Rust2021));
    };
    cargo_bin_edition_invalid: "path = \"src/bin/tool.rs\"" => "path = \"src/bin/tool.rs\"\nedition.workspace = true", |r| {
        invalid_at(r, "/bin/0/edition");
    };
    cargo_bin_control: "" => "", |r| {
        let bins = r.unwrap().bins.unwrap();
        assert_eq!(bins.len(), 1);
        assert_eq!(bins[0].path.as_deref(), Some("src/bin/tool.rs"));
    };
    cargo_bin_absent: "[[bin]]\nname = \"tool\"\npath = \"src/bin/tool.rs\"\n" => "", |r| assert_eq!(r.unwrap().bins, None, "convention discovery");
    cargo_bin_wrong_type: "[[bin]]\nname = \"tool\"\npath = \"src/bin/tool.rs\"\n" => "@root bin = \"tool\"\n", |r| invalid_at(r, "/bin");
    cargo_bin_wrong_one_element: "[[bin]]\nname = \"tool\"\npath = \"src/bin/tool.rs\"\n" => "@root bin = [{ name = \"tool\" }, 1]\n", |r| invalid_at(r, "/bin/1");
    cargo_bin_wrong_every_element: "[[bin]]\nname = \"tool\"\npath = \"src/bin/tool.rs\"\n" => "@root bin = [1, 2]\n", |r| invalid_at(r, "/bin/0");
    cargo_bin_empty: "[[bin]]\nname = \"tool\"\npath = \"src/bin/tool.rs\"\n" => "@root bin = []\n", |r| assert_eq!(r.unwrap().bins, Some(Vec::new()), "no explicit targets");
    cargo_test_positive: "[[test]]\nname = \"it\"\npath = \"tests/it.rs\"\n" => "", |r| assert_eq!(r.unwrap().tests, None);
    cargo_test_invalid: "[[test]]\nname = \"it\"\npath = \"tests/it.rs\"\n" => "@root test = 1\n", |r| invalid_at(r, "/test");
    cargo_example_positive: "path = \"examples/demo.rs\"\n" => "", |r| assert_eq!(r.unwrap().examples.unwrap()[0].path, None, "conventional path");
    cargo_example_invalid: "[[example]]\nname = \"demo\"\npath = \"examples/demo.rs\"\n" => "@root example = [\"demo\"]\n", |r| invalid_at(r, "/example/0");
    cargo_bench_positive: "[[bench]]\nname = \"speed\"\npath = \"benches/speed.rs\"\n" => "@root bench = []\n", |r| assert_eq!(r.unwrap().benches, Some(Vec::new()));
    cargo_bench_invalid: "[[bench]]\nname = \"speed\"\npath = \"benches/speed.rs\"\n" => "@root bench = { name = \"speed\" }\n", |r| invalid_at(r, "/bench");
    cargo_lib_path_control: "" => "", |r| assert_eq!(r.unwrap().lib.unwrap().path.as_deref(), Some("src/lib.rs"));
    cargo_lib_path_absent: "path = \"src/lib.rs\"\n" => "", |r| assert_eq!(r.unwrap().lib.unwrap().path, None);
    cargo_lib_path_wrong_type: "path = \"src/lib.rs\"" => "path = 1", |r| invalid_at(r, "/lib/path");
    cargo_lib_path_empty: "path = \"src/lib.rs\"" => "path = \"\"", |r| invalid_at(r, "/lib/path");
    cargo_lib_path_escapes_scope: "path = \"src/lib.rs\"" => "path = \"src/../../lib.rs\"", |r| invalid_at(r, "/lib/path");
    cargo_lib_path_absolute: "path = \"src/lib.rs\"" => "path = \"/src/lib.rs\"", |r| invalid_at(r, "/lib/path");
    cargo_bin_path_positive: "path = \"src/bin/tool.rs\"" => "path = \"tools\\\\tool.rs\"", |r| assert_eq!(r.unwrap().bins.unwrap()[0].path.as_deref(), Some("tools\\tool.rs"));
    cargo_bin_path_invalid: "path = \"src/bin/tool.rs\"" => "path = \"..\\\\tool.rs\"", |r| invalid_at(r, "/bin/0/path");
    cargo_document_duplicate_key: "version = \"0.1.0\"" => "version = \"0.1.0\"\nname = \"again\"", |r| invalid_at(r, "");
    cargo_document_trailing_content: "[dependencies]" => "[dependencies]\n}", |r| invalid_at(r, "");
    cargo_document_null: "autobins = true" => "autobins = true\nbuild = null", |r| invalid_at(r, "");
    cargo_document_not_utf8: "" => "", |_r| {
        let bytes = [CARGO.as_bytes(), b"# \xff\n"].concat();
        assert!(matches!(load_cargo_manifest(Path::new("Cargo.toml"), &bytes), Err(ManifestError::Invalid { .. })));
    };
    cargo_document_unrelated_fields: "[dependencies]" => "[features]\nextra = []\n\n[package.metadata.x]\nanything = { nested = [1, \"two\"] }\n\n[dependencies]", |r| assert!(r.is_ok());
}

// ─── Cargo target settings ──────────────────────────────────────────────

/// A usable manifest whose targets write every target setting the loader
/// models, so each cell below is one edit away from a loadable package.
const CARGO_TARGETS: &str = r#"[package]
name = "sample-targets"
version = "0.1.0"
edition = "2021"

[lib]
crate-type = ["rlib"]
proc-macro = false
required-features = ["extra"]

[[bin]]
name = "tool"
path = "src/bin/tool.rs"
test = true
harness = true
required-features = ["cli", "extra"]

[[test]]
name = "it"
harness = false

[[example]]
name = "demo"

[[bench]]
name = "speed"

[features]
cli = []
extra = []
"#;

fn targets(from: &str, to: &str) -> Result<CargoManifest, ManifestError> {
    load_cargo_manifest(Path::new("Cargo.toml"), edited(CARGO_TARGETS, from, to).as_bytes())
}

/// (validator or wiring field, cases) the target-setting cells must cover.
/// `test`, `harness` and `proc_macro` share `flag`, whose full matrix the
/// `autolib` cells walk; `required_features` walks the string-array
/// validator that `crate_type` shares.
const TARGET_MATRIX: &[(&str, &[&str])] = &[
    ("defaults", &["control"]),
    ("test", &["positive", "absent", "invalid"]),
    ("harness", &["positive", "invalid"]),
    ("proc_macro", &["positive", "invalid"]),
    ("required_features", &["control", "absent", "wrong_type", "wrong_one_element", "wrong_every_element", "empty",
        "empty_element", "library"]),
    ("crate_type", &["positive", "invalid", "precedence", "mixed", "duplicate", "empty"]),
];

cells! { TARGET_CELLS, targets:
    targets_defaults_control: "" => "", |r| {
        let manifest = r.unwrap();
        let lib = manifest.lib.unwrap();
        assert_eq!((lib.kind, lib.test, lib.harness, lib.proc_macro), (CargoTargetKind::Lib, true, true, false));
        let bin = &manifest.bins.unwrap()[0];
        assert_eq!((bin.kind, bin.test, bin.harness), (CargoTargetKind::Bin, true, true));
        let test = &manifest.tests.unwrap()[0];
        assert_eq!((test.kind, test.test, test.harness), (CargoTargetKind::Test, true, false));
        assert!(test.required_features.is_empty());
        let example = &manifest.examples.unwrap()[0];
        assert_eq!((example.kind, example.test, example.harness), (CargoTargetKind::Example, false, true));
        let bench = &manifest.benches.unwrap()[0];
        assert_eq!((bench.kind, bench.test, bench.harness), (CargoTargetKind::Bench, false, true));
        assert!(!example.proc_macro && !bench.proc_macro && bench.required_features.is_empty());
    };
    targets_test_positive: "test = true" => "test = false", |r| assert!(!r.unwrap().bins.unwrap()[0].test);
    targets_test_absent: "test = true\n" => "", |r| assert!(r.unwrap().bins.unwrap()[0].test, "a bin is tested by default");
    targets_test_invalid: "test = true" => "test = \"yes\"", |r| invalid_at(r, "/bin/0/test");
    targets_harness_positive: "harness = false" => "harness = true", |r| assert!(r.unwrap().tests.unwrap()[0].harness);
    targets_harness_invalid: "harness = false" => "harness = 0", |r| invalid_at(r, "/test/0/harness");
    targets_proc_macro_positive: "crate-type = [\"rlib\"]\nproc-macro = false" => "proc-macro = true", |r| {
        let lib = r.unwrap().lib.unwrap();
        assert_eq!((lib.kind, lib.proc_macro), (CargoTargetKind::ProcMacro, true));
    };
    targets_proc_macro_invalid: "proc-macro = false" => "proc-macro = []", |r| invalid_at(r, "/lib/proc-macro");
    targets_required_features_control: "" => "", |r| {
        let bin = &r.unwrap().bins.unwrap()[0];
        assert_eq!(bin.required_features, ["cli", "extra"], "written order");
        assert_eq!(bin.effective_required_features(), ["cli", "extra"]);
    };
    targets_required_features_absent: "required-features = [\"cli\", \"extra\"]\n" => "", |r| {
        assert!(r.unwrap().bins.unwrap()[0].required_features.is_empty());
    };
    targets_required_features_wrong_type: "[\"cli\", \"extra\"]" => "\"cli\"", |r| invalid_at(r, "/bin/0/required-features");
    targets_required_features_wrong_one_element: "[\"cli\", \"extra\"]" => "[\"cli\", 7]", |r| invalid_at(r, "/bin/0/required-features/1");
    targets_required_features_wrong_every_element: "[\"cli\", \"extra\"]" => "[1, false]", |r| invalid_at(r, "/bin/0/required-features/0");
    targets_required_features_empty: "[\"cli\", \"extra\"]" => "[]", |r| {
        let bin = &r.unwrap().bins.unwrap()[0];
        assert!(bin.required_features.is_empty() && bin.effective_required_features().is_empty());
    };
    targets_required_features_empty_element: "[\"cli\", \"extra\"]" => "[\"\", \"extra\"]", |r| {
        assert_eq!(r.unwrap().bins.unwrap()[0].required_features, ["", "extra"], "an empty string is a literal requirement");
    };
    targets_required_features_library: "[\"extra\"]" => "[\"extra\", 1]", |r| invalid_at(r, "/lib/required-features/1");
    targets_crate_type_positive: "[\"rlib\"]" => "[\"proc-macro\"]", |r| {
        let lib = r.unwrap().lib.unwrap();
        assert_eq!((lib.kind, lib.proc_macro), (CargoTargetKind::ProcMacro, false), "crate-type decides the kind");
    };
    targets_crate_type_invalid: "[\"rlib\"]" => "\"rlib\"", |r| invalid_at(r, "/lib/crate-type");
    targets_crate_type_precedence: "proc-macro = false" => "proc-macro = true", |r| {
        let lib = r.unwrap().lib.unwrap();
        assert_eq!((lib.kind, lib.proc_macro), (CargoTargetKind::Lib, true), "an explicit crate-type wins over proc-macro");
    };
    targets_crate_type_mixed: "[\"rlib\"]" => "[\"proc-macro\", \"rlib\"]", |r| invalid_at(r, "/lib/crate-type");
    targets_crate_type_duplicate: "[\"rlib\"]" => "[\"proc-macro\", \"proc-macro\"]", |r| {
        assert_eq!(r.unwrap().lib.unwrap().kind, CargoTargetKind::ProcMacro);
    };
    targets_crate_type_empty: "[\"rlib\"]" => "[]", |r| assert_eq!(r.unwrap().lib.unwrap().kind, CargoTargetKind::Lib);
}

/// Cargo ignores a library's `required-features`: the authored list is
/// kept, but none is required to build it.
#[test]
fn manifest_library_required_features_are_kept_but_not_effective() {
    let lib = targets("", "").unwrap().lib.unwrap();
    assert_eq!(lib.required_features, ["extra"]);
    assert!(lib.effective_required_features().is_empty());
}

#[test]
fn manifest_target_kinds_sort_and_spell_as_nextest_does() {
    let mut kinds = [
        CargoTargetKind::Bench,
        CargoTargetKind::Example,
        CargoTargetKind::Test,
        CargoTargetKind::Bin,
        CargoTargetKind::ProcMacro,
        CargoTargetKind::Lib,
    ];
    kinds.sort();
    let spelled: Vec<_> = kinds.iter().map(|kind| kind.as_str()).collect();
    assert_eq!(spelled, ["lib", "proc-macro", "bin", "test", "example", "bench"]);
    let wire: Vec<_> = kinds.iter().map(|kind| serde_json::to_value(kind).unwrap()).collect();
    assert_eq!(wire, spelled.iter().map(|kind| serde_json::json!(kind)).collect::<Vec<_>>());
}

fn unsupported_build(result: Result<CargoManifest, ManifestError>) {
    let CargoBuildScript::Unsupported(limit) = result.unwrap().package.unwrap().build else {
        panic!("multiple build scripts must be limited");
    };
    assert_eq!(limit.pointer, "/package/build");
    assert!(limit.location.is_some());
    assert!(limit.reason.contains("unstable"), "{limit:?}");
}

// ─── Node ───────────────────────────────────────────────────────────────

const NODE_MATRIX: &[(&str, &[&str])] = &[
    ("root", &["control", "wrong_type"]),
    ("name", &["control", "absent", "null", "wrong_type", "empty"]),
    ("workspaces", &["absent", "control", "null", "wrong_type", "wrong_one_element", "wrong_every_element", "empty"]),
    ("workspaces_packages", &["positive", "invalid"]),
    ("exports", &["control", "absent", "null", "wrong_type", "empty", "string", "wrong_one_element", "wrong_every_element"]),
    ("exports_shapes", &["mixed_keys", "bad_subpath_key", "target_outside_package", "unsupported_condition", "fallback_array", "conditions_root"]),
    ("document", &["duplicate_key", "nested_duplicate_key", "trailing_content", "comment", "trailing_comma", "not_utf8"]),
];

const NODE_EXPORTS: &str = r#""exports": {
    ".": {
      "types": "./dist/index.d.ts",
      "import": "./dist/index.js",
      "require": "./dist/index.cjs"
    },
    "./utils": "./dist/utils.js",
    "./internal/*": null
  },
"#;

cells! { NODE_CELLS, node:
    node_root_control: "" => "", |r| assert!(r.unwrap().workspaces.is_none(), "absent workspaces is a package");
    node_root_wrong_type: NODE.trim_end() => "[1]", |r| invalid_at(r, "");
    node_name_control: "" => "", |r| assert_eq!(r.unwrap().name.as_deref(), Some("@scope/sample"));
    node_name_absent: "\"name\": \"@scope/sample\",\n" => "", |r| assert_eq!(r.unwrap().name, None, "self-name lookup disabled");
    node_name_null: "\"@scope/sample\"" => "null", |r| invalid_at(r, "/name");
    node_name_wrong_type: "\"@scope/sample\"" => "[\"a\"]", |r| invalid_at(r, "/name");
    node_name_empty: "\"@scope/sample\"" => "\"\"", |r| invalid_at(r, "/name");
    node_workspaces_absent: "" => "", |r| assert_eq!(r.unwrap().workspaces, None);
    node_workspaces_control: "\"type\"" => "\"workspaces\": [\"packages/*\"],\n  \"type\"", |r| assert_eq!(r.unwrap().workspaces, Some(vec!["packages/*".to_string()]));
    node_workspaces_null: "\"type\"" => "\"workspaces\": null,\n  \"type\"", |r| invalid_at(r, "/workspaces");
    node_workspaces_wrong_type: "\"type\"" => "\"workspaces\": \"packages/*\",\n  \"type\"", |r| invalid_at(r, "/workspaces");
    node_workspaces_wrong_one_element: "\"type\"" => "\"workspaces\": [\"a\", 1],\n  \"type\"", |r| invalid_at(r, "/workspaces/1");
    node_workspaces_wrong_every_element: "\"type\"" => "\"workspaces\": [1, 2],\n  \"type\"", |r| invalid_at(r, "/workspaces/0");
    node_workspaces_empty: "\"type\"" => "\"workspaces\": [],\n  \"type\"", |r| assert_eq!(r.unwrap().workspaces, Some(Vec::new()), "still workspace-only");
    node_workspaces_packages_positive: "\"type\"" => "\"workspaces\": { \"packages\": [\"apps/*\"], \"nohoist\": [] },\n  \"type\"", |r| assert_eq!(r.unwrap().workspaces, Some(vec!["apps/*".to_string()]));
    node_workspaces_packages_invalid: "\"type\"" => "\"workspaces\": { \"packages\": [null] },\n  \"type\"", |r| invalid_at(r, "/workspaces/packages/0");
    node_exports_control: "" => "", |r| match r.unwrap().exports {
        NodeExports::Subpaths(subpaths) => {
            let keys: Vec<_> = subpaths.iter().map(|(key, _)| key.as_str()).collect();
            assert_eq!(keys, [".", "./utils", "./internal/*"], "written order");
            let ExportTarget::Conditions(conditions) = &subpaths[0].1 else { panic!("{subpaths:?}") };
            let order: Vec<_> = conditions.iter().map(|(condition, _)| *condition).collect();
            assert_eq!(order, [ExportCondition::Types, ExportCondition::Import, ExportCondition::Require]);
            assert_eq!(subpaths[2].1, ExportTarget::Excluded);
        }
        other => panic!("{other:?}"),
    };
    node_exports_absent: NODE_EXPORTS => "", |r| assert_eq!(r.unwrap().exports, NodeExports::Absent);
    node_exports_null: NODE_EXPORTS => "\"exports\": null,\n", |r| assert_eq!(r.unwrap().exports, NodeExports::Blocked);
    node_exports_wrong_type: NODE_EXPORTS => "\"exports\": 1,\n", |r| invalid_at(r, "/exports");
    node_exports_empty: NODE_EXPORTS => "\"exports\": {},\n", |r| assert_eq!(r.unwrap().exports, NodeExports::Subpaths(Vec::new()), "exports nothing");
    node_exports_string: NODE_EXPORTS => "\"exports\": \"./index.js\",\n", |r| assert_eq!(
        r.unwrap().exports,
        NodeExports::Subpaths(vec![(".".to_string(), ExportTarget::Path("./index.js".to_string()))])
    );
    node_exports_wrong_one_element: "\"./dist/utils.js\"" => "true", |r| invalid_at(r, "/exports/.~1utils");
    node_exports_wrong_every_element: NODE_EXPORTS => "\"exports\": { \".\": 1, \"./a\": 2 },\n", |r| invalid_at(r, "/exports/.");
    node_exports_shapes_mixed_keys: "\"./utils\"" => "\"import\": \"./a.js\", \"./utils\"", |r| invalid_at(r, "/exports");
    node_exports_shapes_bad_subpath_key: "\"./utils\"" => "\".x\"", |r| invalid_at(r, "/exports/.x");
    node_exports_shapes_target_outside_package: "\"./dist/utils.js\"" => "\"../elsewhere.js\"", |r| invalid_at(r, "/exports/.~1utils");
    node_exports_shapes_unsupported_condition: "\"types\"" => "\"node\": \"./node.js\", \"types\"", |r| match r.unwrap().exports {
        NodeExports::Unsupported(limitation) => {
            assert_eq!(limitation.pointer, "/exports/./node");
            assert!(limitation.location.is_some());
        }
        other => panic!("{other:?}"),
    };
    node_exports_shapes_fallback_array: "\"./dist/utils.js\"" => "[\"./a.js\", \"./b.js\"]", |r| assert!(matches!(
        r.unwrap().exports,
        NodeExports::Unsupported(limitation) if limitation.pointer == "/exports/.~1utils"
    ));
    node_exports_shapes_conditions_root: NODE_EXPORTS => "\"exports\": { \"import\": \"./i.js\", \"default\": \"./d.js\" },\n", |r| assert_eq!(
        r.unwrap().exports,
        NodeExports::Subpaths(vec![(".".to_string(), ExportTarget::Conditions(vec![
            (ExportCondition::Import, ExportTarget::Path("./i.js".to_string())),
            (ExportCondition::Default, ExportTarget::Path("./d.js".to_string())),
        ]))])
    );
    node_document_duplicate_key: "\"type\"" => "\"name\": \"again\",\n  \"type\"", |r| invalid_at(r, "");
    node_document_nested_duplicate_key: "\"./utils\": \"./dist/utils.js\"" => "\"./utils\": \"./dist/utils.js\", \"./utils\": \"./x.js\"", |r| invalid_at(r, "/exports");
    node_document_trailing_content: NODE.trim_end() => "{} {}", |r| invalid_at(r, "");
    node_document_comment: "\"type\"" => "// note\n  \"type\"", |r| invalid_at(r, "");
    node_document_trailing_comma: "\"^1.0.0\" }" => "\"^1.0.0\", }", |r| invalid_at(r, "");
    node_document_not_utf8: "" => "", |_r| {
        let bytes = [NODE.as_bytes(), b"\xff"].concat();
        assert!(matches!(load_node_manifest(Path::new("package.json"), &bytes), Err(ManifestError::Invalid { .. })));
    };
}

fn matrix_names(prefix: &str, matrix: &[(&str, &[&str])]) -> Vec<String> {
    let mut names: Vec<String> = matrix
        .iter()
        .flat_map(|(field, cases)| cases.iter().map(move |case| format!("{prefix}_{field}_{case}")))
        .collect();
    names.sort();
    names
}

fn cell_names(cells: &[&str]) -> Vec<String> {
    let mut names: Vec<String> = cells.iter().map(|name| name.to_string()).collect();
    names.sort();
    names
}

#[test]
fn manifest_cargo_cells_cover_the_matrix_exactly() {
    assert_eq!(cell_names(CARGO_CELLS), matrix_names("cargo", CARGO_MATRIX));
}

#[test]
fn manifest_target_cells_cover_the_matrix_exactly() {
    assert_eq!(cell_names(TARGET_CELLS), matrix_names("targets", TARGET_MATRIX));
}

#[test]
fn manifest_node_cells_cover_the_matrix_exactly() {
    assert_eq!(cell_names(NODE_CELLS), matrix_names("node", NODE_MATRIX));
}

// ─── Classifier ─────────────────────────────────────────────────────────

#[test]
fn manifest_classifier_distinguishes_package_workspace_absent_and_malformed() {
    let dir = tempfile::TempDir::new().unwrap();
    assert_eq!(classify_package_root(dir.path()).unwrap(), None, "no manifest");

    std::fs::write(dir.path().join("Cargo.toml"), "[workspace]\nmembers = []\n").unwrap();
    assert!(matches!(classify_package_root(dir.path()).unwrap(), Some(PackageBoundary::WorkspaceOnly { .. })));

    std::fs::write(dir.path().join("Cargo.toml"), "[package]\n").unwrap();
    assert!(matches!(
        classify_package_root(dir.path()).unwrap(),
        Some(PackageBoundary::Package { facts: ManifestFacts::Cargo(_), .. })
    ));

    std::fs::write(dir.path().join("Cargo.toml"), "[package\n").unwrap();
    let error = classify_package_root(dir.path()).unwrap_err();
    assert!(matches!(&error, ManifestError::Invalid { location: Some(_), .. }), "{error:?}");
    assert!(error.to_string().contains("Cargo.toml"), "{error}");
}

#[test]
fn manifest_classifier_reads_node_and_presence_only_manifests() {
    let path = Path::new("pkg/package.json");
    assert!(matches!(
        classify_manifest(path, br#"{"workspaces": []}"#).unwrap(),
        PackageBoundary::WorkspaceOnly { .. }
    ));
    assert!(matches!(
        classify_manifest(path, br#"{"name": "a"}"#).unwrap(),
        PackageBoundary::Package { facts: ManifestFacts::Node(_), .. }
    ));
    assert!(classify_manifest(path, b"{\"name\": \"a\",}").is_err(), "strict JSON");
    assert!(matches!(
        classify_manifest(Path::new("go.mod"), b"not parsed").unwrap(),
        PackageBoundary::Package { facts: ManifestFacts::Other, .. }
    ));
}

#[test]
fn manifest_errors_name_the_line_and_column() {
    let error = load_node_manifest(Path::new("package.json"), b"{\n  \"a\": 1,\n  \"a\": 2\n}").unwrap_err();
    let ManifestError::Invalid { location, message, .. } = &error else { panic!("{error:?}") };
    assert_eq!(location.map(|at| (at.line, at.column)), Some((3, 3)));
    assert_eq!(message, "repeats the key `a`");
    let error = load_cargo_manifest(Path::new("Cargo.toml"), b"[package]\nname = 1\n").unwrap_err();
    let ManifestError::Invalid { location, .. } = &error else { panic!("{error:?}") };
    assert_eq!(location.map(|at| at.line), Some(2));
}
