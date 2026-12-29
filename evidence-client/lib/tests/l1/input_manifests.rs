//! L1: the workspace read from committed manifests. `ci-planner`'s
//! `cargo_workspace` tests compare it with `cargo metadata`, which this
//! package's test environments need not have.

use std::path::{Path, PathBuf};

use evidence_client::git_inputs::routes::Workspace;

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
