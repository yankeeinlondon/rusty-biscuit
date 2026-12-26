//! L1: the workspace read from committed manifests, against `cargo metadata`.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;

use evidence_client::git_inputs::routes::{DependencyKind, Package, TargetKind, Workspace};
use serde_json::Value;

use crate::common::files::Files;
use crate::common::ready;

pub fn repository_root() -> PathBuf {
    let manifest = biscuit_test_harness::manifest_dir!();
    manifest.parent().and_then(Path::parent).expect("two levels below the repository root").to_path_buf()
}

fn load(files: &Files) -> Workspace {
    let repository = files.repository();
    let view = repository.view();
    ready(Workspace::load(&view)).expect("in-memory reads").expect("every blob is present")
}

/// What `cargo metadata --no-deps` says about the workspace at `root`.
fn metadata(root: &Path) -> Value {
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let output = Command::new(cargo)
        .args(["metadata", "--no-deps", "--offline", "--format-version", "1"])
        .current_dir(root)
        .output()
        .expect("cargo starts");
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    serde_json::from_slice(&output.stdout).expect("metadata is JSON")
}

/// One line per fact about a package, comparable with [`cargo_facts`].
fn facts(package: &Package) -> BTreeSet<String> {
    let mut facts = BTreeSet::from([
        format!("directory {:?}", package.directory),
        format!("edition {}", package.edition),
        format!("features {:?}", package.features.iter().collect::<Vec<_>>()),
    ]);
    for target in &package.targets {
        let kind = match target.kind {
            TargetKind::Lib => "lib",
            TargetKind::ProcMacro => "proc-macro",
            TargetKind::Bin => "bin",
            TargetKind::Test => "test",
            TargetKind::Example => "example",
            TargetKind::Bench => "bench",
            TargetKind::BuildScript => "custom-build",
        };
        facts.insert(format!("{kind} {} {} {:?}", target.name, target.root, target.required_features));
    }
    for dependency in &package.dependencies {
        let kind = match dependency.kind {
            DependencyKind::Normal => "null",
            DependencyKind::Development => "\"dev\"",
            DependencyKind::Build => "\"build\"",
        };
        let features: BTreeSet<&String> = dependency.features.iter().collect();
        facts.insert(format!(
            "dependency {} {:?} {kind} {:?} optional={} default={} {features:?} {:?}",
            dependency.package,
            dependency.rename,
            dependency.target,
            dependency.optional,
            dependency.default_features,
            dependency.path,
        ));
    }
    facts
}

fn cargo_facts(root: &str, package: &Value) -> BTreeSet<String> {
    let relative = |path: &str| {
        let path = path.replace('\\', "/");
        let rest = path.strip_prefix(root).unwrap_or_else(|| panic!("{path} is not under {root}"));
        rest.trim_start_matches('/').to_owned()
    };
    let text = |value: &Value| value.as_str().map(str::to_owned);
    let list = |value: &Value| -> Vec<String> { value.as_array().into_iter().flatten().filter_map(text).collect() };
    let manifest = relative(package["manifest_path"].as_str().expect("a path"));
    let features: Vec<(String, Vec<String>)> = package["features"]
        .as_object()
        .expect("features")
        .iter()
        .map(|(name, value)| (name.clone(), list(value)))
        .collect();
    let mut facts = BTreeSet::from([
        format!("directory {:?}", manifest.trim_end_matches("Cargo.toml").trim_end_matches('/')),
        format!("edition {}", package["edition"].as_str().expect("an edition")),
        format!("features {features:?}"),
    ]);
    for target in package["targets"].as_array().expect("targets") {
        let kinds = list(&target["kind"]);
        let kind = match kinds[0].as_str() {
            // A library's `crate-type` replaces its kind.
            "rlib" | "dylib" | "cdylib" | "staticlib" => "lib",
            kind => kind,
        };
        facts.insert(format!(
            "{kind} {} {} {:?}",
            target["name"].as_str().expect("a name"),
            relative(target["src_path"].as_str().expect("a path")),
            list(&target["required-features"])
        ));
    }
    for dependency in package["dependencies"].as_array().expect("dependencies") {
        let features: BTreeSet<String> = list(&dependency["features"]).into_iter().collect();
        facts.insert(format!(
            "dependency {} {:?} {} {:?} optional={} default={} {features:?} {:?}",
            dependency["name"].as_str().expect("a name"),
            text(&dependency["rename"]),
            dependency["kind"],
            text(&dependency["target"]),
            dependency["optional"],
            dependency["uses_default_features"],
            text(&dependency["path"]).map(|path| relative(&path)),
        ));
    }
    facts
}

/// Compare every package of `workspace` with Cargo's; returns how many.
fn assert_conforms(workspace: &Workspace, metadata: &Value) -> usize {
    assert_eq!(workspace.problems, Vec::<String>::new());
    let root = metadata["workspace_root"].as_str().expect("a root").replace('\\', "/");
    let packages = metadata["packages"].as_array().expect("packages");
    let expected: BTreeSet<&str> = packages.iter().map(|package| package["name"].as_str().expect("a name")).collect();
    assert_eq!(workspace.packages.keys().map(String::as_str).collect::<BTreeSet<_>>(), expected);
    for package in packages {
        let name = package["name"].as_str().expect("a name");
        let (ours, cargo) = (facts(&workspace.packages[name]), cargo_facts(&root, package));
        let differences: Vec<String> = ours
            .difference(&cargo)
            .map(|fact| format!("read only: {fact}"))
            .chain(cargo.difference(&ours).map(|fact| format!("cargo only: {fact}")))
            .collect();
        assert!(differences.is_empty(), "{name}:\n{}", differences.join("\n"));
        assert_eq!(workspace.packages[name].problems, Vec::<String>::new(), "{name}");
    }
    packages.len()
}

/// The checkout's manifests and the names of its Rust files, which is all
/// target discovery reads. Read from the disk, not from HEAD, so an
/// uncommitted manifest is compared with itself.
fn checkout(root: &Path) -> Files {
    let mut files = Files::default();
    let mut pending = vec![(root.to_path_buf(), String::new())];
    while let Some((directory, prefix)) = pending.pop() {
        for entry in std::fs::read_dir(&directory).expect("a readable directory") {
            let entry = entry.expect("a directory entry");
            let Some(name) = entry.file_name().to_str().map(str::to_owned) else { continue };
            let kind = entry.file_type().expect("a file type");
            if kind.is_dir() {
                if !name.starts_with('.') && !matches!(name.as_str(), "target" | "node_modules") {
                    pending.push((entry.path(), format!("{prefix}{name}/")));
                }
            } else if name == "Cargo.toml" {
                let text = std::fs::read_to_string(entry.path()).expect("a readable manifest");
                files = files.with(&format!("{prefix}{name}"), &text);
            } else if name.ends_with(".rs") {
                files = files.with(&format!("{prefix}{name}"), "");
            }
        }
    }
    files
}

#[test]
fn every_package_of_this_workspace_reads_as_cargo_reads_it() {
    let root = repository_root();
    let compared = assert_conforms(&load(&checkout(&root)), &metadata(&root));
    assert!(compared > 50, "only {compared} packages were compared");
}

/// Write `files` to a directory, ask Cargo about it, and compare.
fn assert_fixture_conforms(files: &[(&str, &str)]) -> Workspace {
    let directory = tempfile::tempdir().expect("a temporary directory");
    for (path, text) in files {
        let path = directory.path().join(path);
        std::fs::create_dir_all(path.parent().expect("a parent")).expect("a directory");
        std::fs::write(path, text).expect("a file");
    }
    let workspace = load(&Files::new(files));
    assert_conforms(&workspace, &metadata(directory.path()));
    workspace
}

#[test]
fn globs_exclusions_and_path_dependencies_select_the_members() {
    let workspace = assert_fixture_conforms(&[
        ("Cargo.toml", "[workspace]\nresolver = \"2\"\nmembers = [\"crates/*\", \"tools/deep\"]\nexclude = [\"crates/left-out\", \"tools\"]\n"),
        ("crates/one/Cargo.toml", "[package]\nname = \"one\"\nversion = \"0.1.0\"\n[dependencies]\nbeside = { path = \"../../beside\" }\n"),
        ("crates/one/src/lib.rs", ""),
        ("crates/left-out/Cargo.toml", "[package]\nname = \"left-out\"\nversion = \"0.1.0\"\n"),
        ("crates/left-out/src/lib.rs", ""),
        ("tools/deep/Cargo.toml", "[package]\nname = \"deep\"\nversion = \"0.1.0\"\n"),
        ("tools/deep/src/main.rs", "fn main() {}"),
        ("beside/Cargo.toml", "[package]\nname = \"beside\"\nversion = \"0.1.0\"\n"),
        ("beside/src/lib.rs", ""),
        ("unlisted/Cargo.toml", "[package]\nname = \"unlisted\"\nversion = \"0.1.0\"\n"),
        ("unlisted/src/lib.rs", ""),
    ]);
    assert_eq!(workspace.packages.keys().collect::<Vec<_>>(), ["beside", "deep", "one"]);
}

#[test]
fn renamed_and_inherited_dependencies_keep_their_package() {
    let workspace = assert_fixture_conforms(&[
        (
            "Cargo.toml",
            "[workspace]\nresolver = \"2\"\nmembers = [\"app\", \"real\"]\n[workspace.package]\nedition = \"2024\"\n[workspace.dependencies]\nnick = { package = \"real\", path = \"real\", default-features = false, features = [\"a\"] }\n",
        ),
        (
            "app/Cargo.toml",
            "[package]\nname = \"app\"\nversion = \"0.1.0\"\nedition.workspace = true\n[dependencies]\nnick = { workspace = true, features = [\"b\"], optional = true }\n[target.'cfg(unix)'.dev-dependencies]\nother = { package = \"real\", path = \"../real\" }\n",
        ),
        ("app/src/lib.rs", ""),
        ("real/Cargo.toml", "[package]\nname = \"real\"\nversion = \"0.1.0\"\n[features]\na = []\nb = []\n"),
        ("real/src/lib.rs", ""),
    ]);
    let app = &workspace.packages["app"];
    let nick = app.dependencies.iter().find(|dependency| dependency.kind == DependencyKind::Normal).expect("nick");
    assert_eq!((nick.package.as_str(), nick.rename.as_deref(), nick.path.as_deref()), ("real", Some("nick"), Some("real")));
    assert_eq!(app.features["nick"], ["dep:nick"]);
}

#[test]
fn a_patch_gives_a_registry_dependency_its_directory() {
    // Compared by hand: `cargo metadata --no-deps` lists what the manifest
    // says, without the patch.
    let workspace = load(&Files::new(&[
        ("Cargo.toml", "[workspace]\nmembers = [\"app\"]\n[patch.crates-io]\nserde = { path = \"vendor/serde\" }\n"),
        ("app/Cargo.toml", "[package]\nname = \"app\"\nversion = \"0.1.0\"\n[dependencies]\nserde = \"1\"\n"),
    ]));
    assert_eq!(workspace.packages["app"].dependencies[0].path.as_deref(), Some("vendor/serde"));
}

#[test]
fn targets_are_discovered_as_cargo_discovers_them() {
    assert_fixture_conforms(&[
        ("Cargo.toml", "[workspace]\nresolver = \"2\"\nmembers = [\"all\", \"off\", \"old\", \"moved\", \"derive\"]\n"),
        (
            "all/Cargo.toml",
            "[package]\nname = \"all-kinds\"\nversion = \"0.1.0\"\nedition = \"2021\"\n[features]\nextra = []\n[[test]]\nname = \"named\"\nrequired-features = [\"extra\"]\n[[bin]]\nname = \"tool\"\npath = \"src/bin/other_name.rs\"\n",
        ),
        ("all/build.rs", "fn main() {}"),
        ("all/src/lib.rs", ""),
        ("all/src/main.rs", "fn main() {}"),
        ("all/src/bin/other_name.rs", "fn main() {}"),
        ("all/src/bin/nested/main.rs", "fn main() {}"),
        ("all/src/bin/nested/part.rs", ""),
        ("all/tests/named.rs", ""),
        ("all/tests/found.rs", ""),
        ("all/tests/suite/main.rs", ""),
        ("all/tests/common/mod.rs", ""),
        ("all/examples/show.rs", "fn main() {}"),
        ("all/benches/speed.rs", "fn main() {}"),
        (
            "off/Cargo.toml",
            "[package]\nname = \"off\"\nversion = \"0.1.0\"\nedition = \"2021\"\nbuild = false\nautobins = false\nautotests = false\nautoexamples = false\nautobenches = false\n",
        ),
        ("off/build.rs", ""),
        ("off/src/lib.rs", ""),
        ("off/src/bin/hidden.rs", ""),
        ("off/tests/hidden.rs", ""),
        ("off/examples/hidden.rs", ""),
        ("off/benches/hidden.rs", ""),
        ("old/Cargo.toml", "[package]\nname = \"old\"\nversion = \"0.1.0\"\n[[test]]\nname = \"listed\"\npath = \"tests/listed.rs\"\n"),
        ("old/src/lib.rs", ""),
        ("old/tests/listed.rs", ""),
        ("old/tests/skipped.rs", ""),
        ("old/examples/found.rs", "fn main() {}"),
        (
            "moved/Cargo.toml",
            "[package]\nname = \"moved\"\nversion = \"0.1.0\"\nedition = \"2021\"\nbuild = \"scripts/setup.rs\"\n[lib]\nname = \"renamed\"\npath = \"source/entry.rs\"\n",
        ),
        ("moved/scripts/setup.rs", "fn main() {}"),
        ("moved/source/entry.rs", ""),
        ("derive/Cargo.toml", "[package]\nname = \"derive\"\nversion = \"0.1.0\"\n[lib]\nproc-macro = true\n"),
        ("derive/src/lib.rs", ""),
    ]);
}

#[test]
fn a_target_no_ci_tier_enables_is_disabled() {
    let manifest = |features: &str, metadata: &str| {
        format!(
            "[package]\nname = \"p\"\nversion = \"0.1.0\"\nedition = \"2021\"\n{metadata}[features]\nprompt-tests = []\nall = [\"prompt-tests\"]\n{features}[[test]]\nname = \"prompts\"\npath = \"tests/prompts.rs\"\nrequired-features = [\"prompt-tests\"]\n"
        )
    };
    let tests = "[package.metadata.ci.tests]\n";
    for (what, features, metadata, disabled) in [
        ("no declaration", "", String::new(), true),
        ("other features", "", format!("{tests}features = [\"other\"]\n"), true),
        ("the feature", "", format!("{tests}features = [\"prompt-tests\"]\n"), false),
        ("a feature that enables it", "", format!("{tests}features = [\"all\"]\n"), false),
        ("a default feature", "default = [\"prompt-tests\"]\n", String::new(), false),
        ("only local runs", "", format!("{tests}local-features = [\"prompt-tests\"]\n"), false),
        ("every feature", "", format!("{tests}all-features = true\n"), false),
        ("an unreadable declaration", "", format!("{tests}features = \"prompt-tests\"\n"), false),
    ] {
        let workspace = load(&Files::new(&[("Cargo.toml", &manifest(features, &metadata)), ("tests/prompts.rs", "")]));
        let package = &workspace.packages["p"];
        assert_eq!(package.disabled_in_ci(&package.targets[0]), disabled, "{what}");
    }
}

#[test]
fn unreadable_manifests_are_reported() {
    let member = "[workspace]\nmembers = [\"p\"]\n";
    let package = "[package]\nname = \"p\"\nversion = \"0.1.0\"\n";
    for (what, files, expected) in [
        ("no root manifest", Files::new(&[("README.md", "")]), "Cargo.toml is missing"),
        ("an empty root manifest", Files::new(&[("Cargo.toml", "[")]), "not TOML"),
        ("a member without a manifest", Files::new(&[("Cargo.toml", member)]), "member `p`"),
        ("a member that is not TOML", Files::new(&[("Cargo.toml", member), ("p/Cargo.toml", "name = ")]), "member `p`"),
        ("a member a glob finds", Files::new(&[("Cargo.toml", "[workspace]\nmembers = [\"*\"]\n"), ("p/Cargo.toml", "name = ")]), "member `p`"),
        (
            "a member another one depends on",
            Files::new(&[
                ("Cargo.toml", member),
                ("p/Cargo.toml", &format!("{package}[dependencies]\nq = {{ path = \"../q\" }}\n")),
                ("q/Cargo.toml", "name = "),
            ]),
            "member `q`",
        ),
        ("a member that is not UTF-8", Files::new(&[("Cargo.toml", member)]).with_bytes("p/Cargo.toml", b"\xff\xfe"), "member `p`"),
        ("a member without a package", Files::new(&[("Cargo.toml", member), ("p/Cargo.toml", "")]), "no [package] table"),
        ("a name that is not text", Files::new(&[("Cargo.toml", member), ("p/Cargo.toml", "[package]\nname = 1\n")]), "package.name"),
        ("members that are not text", Files::new(&[("Cargo.toml", "[workspace]\nmembers = [1]\n")]), "workspace.members"),
        ("an inherited edition nobody sets", Files::new(&[("Cargo.toml", member), ("p/Cargo.toml", "[package]\nname = \"p\"\nedition.workspace = true\n")]), "edition"),
    ] {
        let problems = load(&files).problems;
        assert!(problems.iter().any(|problem| problem.contains(expected)), "{what}: {problems:?}");
    }
    for (what, extra, expected) in [
        ("a malformed feature", "[features]\na = \"b\"\n", "feature `a`"),
        ("a malformed dependency", "[dependencies]\na = 1\n", "dependency `a`"),
        ("a dependency outside the repository", "[dependencies]\na = { path = \"../../a\" }\n", "dependency `a`"),
        ("a test without a name", "[[test]]\npath = \"tests/a.rs\"\n", "no name"),
        ("a test without a file", "[[test]]\nname = \"a\"\n", "`a` cannot be located"),
    ] {
        let workspace = load(&Files::new(&[("Cargo.toml", member), ("p/Cargo.toml", &format!("{package}{extra}"))]));
        let problems = &workspace.packages["p"].problems;
        assert!(problems.iter().any(|problem| problem.contains(expected)), "{what}: {problems:?}");
    }
}

#[test]
fn a_missing_manifest_blob_is_reported_by_its_id() {
    let files = Files::new(&[("Cargo.toml", "[workspace] # a missing blob\n")]).with_missing_blob("Cargo.toml");
    let repository = files.repository();
    let view = repository.view();
    let missing = ready(Workspace::load(&view)).expect("in-memory reads").err();
    assert_eq!(missing.as_ref(), view.file("Cargo.toml").map(|file| &file.id));
}
