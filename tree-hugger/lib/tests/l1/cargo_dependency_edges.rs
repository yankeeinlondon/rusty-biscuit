//! Cargo dependency declarations read by `load_cargo_manifest`.
//!
//! The control is a path workspace member with a local rename and an
//! inherited path. Each cell changes one value. The dependency-table and
//! entry validators get their shape matrix once, under `[dependencies]`;
//! every other table that shares them (dev, build, target and workspace)
//! gets one control and one bad value.

use std::path::Path;

use tree_hugger::package::manifest::{
    CargoDependency, CargoDependencyKind, CargoDependencySource, CargoManifest, ManifestError, load_cargo_manifest,
};

const MEMBER: &str = r#"[package]
name = "app"
version = "0.1.0"

[dependencies]
p = { path = "../prov", package = "prov", features = ["fast"] }
shared = { workspace = true, optional = true }
serde = "1"

[dev-dependencies]
probe = { path = "../probe" }

[build-dependencies]
gen = { git = "https://example.com/gen.git" }

[target.'cfg(unix)'.dependencies]
unixy = { path = "../unixy" }
"#;

const WORKSPACE: &str = r#"[workspace]
members = ["app", "prov"]

[workspace.dependencies]
shared = { path = "shared", features = ["x"] }
"#;

fn load(text: &str) -> Result<CargoManifest, ManifestError> {
    load_cargo_manifest(Path::new("Cargo.toml"), text.as_bytes())
}

fn member_with(from: &str, to: &str) -> String {
    assert!(MEMBER.contains(from), "the control holds {from:?}");
    MEMBER.replacen(from, to, 1)
}

/// The pointer and line of an invalid manifest's error.
fn invalid(text: &str) -> (String, Option<usize>) {
    match load(text) {
        Err(ManifestError::Invalid { pointer, location, .. }) => (pointer, location.map(|location| location.line)),
        other => panic!("expected an invalid manifest, got {other:?}"),
    }
}

fn dependency<'m>(manifest: &'m CargoManifest, key: &str) -> &'m CargoDependency {
    manifest.dependencies.iter().find(|dependency| dependency.key == key).unwrap_or_else(|| panic!("no dependency {key}"))
}

#[test]
fn cargo_dependency_edges_control_normalizes_every_declaration() {
    let manifest = load(MEMBER).expect("control loads");
    let keys: Vec<&str> = manifest.dependencies.iter().map(|dependency| dependency.key.as_str()).collect();
    assert_eq!(keys, ["p", "serde", "shared", "probe", "gen", "unixy"]);

    let renamed = dependency(&manifest, "p");
    assert_eq!((renamed.package.as_str(), renamed.renamed), ("prov", true));
    assert_eq!(renamed.source, CargoDependencySource::Path("../prov".to_owned()));
    assert_eq!(renamed.features, ["fast"]);
    assert_eq!((renamed.kind, renamed.optional, renamed.target.as_deref()), (CargoDependencyKind::Normal, false, None));
    assert_eq!(renamed.pointer, "/dependencies/p");
    assert_eq!(renamed.location.map(|location| location.line), Some(6));

    let inherited = dependency(&manifest, "shared");
    assert_eq!((inherited.source.clone(), inherited.optional), (CargoDependencySource::Workspace, true));
    assert_eq!((inherited.package.as_str(), inherited.renamed), ("shared", false));

    assert_eq!(dependency(&manifest, "serde").source, CargoDependencySource::Registry { version: "1".to_owned() });
    assert_eq!(dependency(&manifest, "probe").kind, CargoDependencyKind::Dev);
    let git = dependency(&manifest, "gen");
    assert_eq!(git.kind, CargoDependencyKind::Build);
    assert_eq!(git.source, CargoDependencySource::Git { url: "https://example.com/gen.git".to_owned() });
    let unixy = dependency(&manifest, "unixy");
    assert_eq!(unixy.target.as_deref(), Some("cfg(unix)"));
    assert_eq!(unixy.pointer, "/target/cfg(unix)/dependencies/unixy");
    assert!(manifest.workspace_dependencies.is_empty());
    assert!(manifest.dependency_limits.is_empty());
}

#[test]
fn cargo_dependency_edges_workspace_dependencies_are_normal_untargeted_entries() {
    let manifest = load(WORKSPACE).expect("workspace loads");
    let [shared] = manifest.workspace_dependencies.as_slice() else { panic!("one workspace dependency") };
    assert_eq!(shared.source, CargoDependencySource::Path("shared".to_owned()));
    assert_eq!((shared.kind, shared.target.as_deref(), shared.features.as_slice()), (CargoDependencyKind::Normal, None, ["x".to_owned()].as_slice()));
    assert_eq!(shared.pointer, "/workspace/dependencies/shared");
    assert!(manifest.dependencies.is_empty());
}

#[test]
fn cargo_dependency_edges_absent_and_empty_tables_declare_nothing() {
    let absent = load("[package]\nname = \"app\"\n").expect("absent tables load");
    assert!(absent.dependencies.is_empty() && absent.workspace_dependencies.is_empty());
    let empty = load("[package]\nname = \"app\"\n[dependencies]\n[dev-dependencies]\n[build-dependencies]\n[target.'cfg(unix)'.dependencies]\n")
        .expect("empty tables load");
    assert!(empty.dependencies.is_empty());
    let empty_workspace = load("[workspace]\n[workspace.dependencies]\n").expect("an empty workspace table loads");
    assert!(empty_workspace.workspace_dependencies.is_empty());
}

#[test]
fn cargo_dependency_edges_omitted_settings_take_cargo_defaults() {
    let manifest = load(&member_with(r#"p = { path = "../prov", package = "prov", features = ["fast"] }"#, r#"p = { path = "../prov" }"#))
        .expect("loads");
    let plain = dependency(&manifest, "p");
    assert_eq!((plain.package.as_str(), plain.renamed, plain.optional), ("p", false, false));
    assert!(plain.features.is_empty());
    let explicit = load(&member_with(r#"features = ["fast"]"#, "features = []")).expect("loads");
    assert!(dependency(&explicit, "p").features.is_empty());
    let other = load(&member_with(r#"serde = "1""#, r#"serde = { features = ["std"] }"#)).expect("loads");
    assert_eq!(dependency(&other, "serde").source, CargoDependencySource::Other);
    let versioned_path = load(&member_with(r#"{ path = "../prov","#, r#"{ path = "../prov", version = "0.1","#)).expect("loads");
    assert_eq!(dependency(&versioned_path, "p").source, CargoDependencySource::Path("../prov".to_owned()));
}

#[test]
fn cargo_dependency_edges_table_and_entry_shapes_are_located_errors() {
    let cases: &[(&str, &str, &str, Option<usize>)] = &[
        (r#"serde = "1""#, "serde = 1", "/dependencies/serde", Some(8)),
        (r#"serde = "1""#, r#"serde = """#, "/dependencies/serde", Some(8)),
        (r#"serde = "1""#, r#"serde = ["1"]"#, "/dependencies/serde", Some(8)),
        (r#"path = "../prov""#, "path = 1", "/dependencies/p/path", Some(6)),
        (r#"path = "../prov""#, r#"path = """#, "/dependencies/p/path", Some(6)),
        (r#"package = "prov""#, "package = true", "/dependencies/p/package", Some(6)),
        (r#"package = "prov""#, r#"package = """#, "/dependencies/p/package", Some(6)),
        ("workspace = true,", r#"workspace = "true","#, "/dependencies/shared/workspace", Some(7)),
        ("workspace = true,", "workspace = false,", "/dependencies/shared/workspace", Some(7)),
        ("optional = true", r#"optional = "yes""#, "/dependencies/shared/optional", Some(7)),
        (r#"features = ["fast"]"#, r#"features = "fast""#, "/dependencies/p/features", Some(6)),
        (r#"features = ["fast"]"#, "features = [1]", "/dependencies/p/features/0", Some(6)),
        (r#"features = ["fast"]"#, r#"features = ["fast", 2]"#, "/dependencies/p/features/1", Some(6)),
        (r#"features = ["fast"]"#, r#"features = [""]"#, "/dependencies/p/features/0", Some(6)),
        (r#"{ path = "../prov","#, r#"{ path = "../prov", git = "https://example.com/p.git","#, "/dependencies/p", Some(6)),
        (r#"git = "https://example.com/gen.git""#, "git = 3", "/build-dependencies/gen/git", Some(14)),
    ];
    for (from, to, pointer, line) in cases {
        assert_eq!(invalid(&member_with(from, to)), (pointer.to_string(), *line), "{from} -> {to}");
    }
    // A root key must precede the first table header.
    assert_eq!(invalid(&format!("dependencies = 1\n{MEMBER}").replacen("[dependencies]\n", "[other]\n", 1)), ("/dependencies".to_owned(), Some(1)));
}

#[test]
fn cargo_dependency_edges_every_other_table_shares_the_validators() {
    let cases: &[(&str, &str, &str)] = &[
        ("[dev-dependencies]\nprobe = { path = \"../probe\" }", "[dev-dependencies]\nprobe = 7", "/dev-dependencies/probe"),
        ("unixy = { path = \"../unixy\" }", "unixy = { path = 1 }", "/target/cfg(unix)/dependencies/unixy/path"),
        ("[target.'cfg(unix)'.dependencies]\n", "[target.'cfg(unix)']\ndependencies = 1\n", "/target/cfg(unix)/dependencies"),
    ];
    for (from, to, pointer) in cases {
        assert_eq!(invalid(&member_with(from, to)).0, *pointer, "{from} -> {to}");
    }
    let target_dev = member_with("[target.'cfg(unix)'.dependencies]", "[target.'cfg(unix)'.dev-dependencies]");
    let manifest = load(&target_dev).expect("a target dev table loads");
    let unixy = dependency(&manifest, "unixy");
    assert_eq!((unixy.kind, unixy.target.as_deref()), (CargoDependencyKind::Dev, Some("cfg(unix)")));
    let bad_target_dev = target_dev.replacen(r#"unixy = { path = "../unixy" }"#, "unixy = false", 1);
    assert_eq!(invalid(&bad_target_dev).0, "/target/cfg(unix)/dev-dependencies/unixy");
    assert_eq!(invalid("target = 1\n[package]\nname = \"app\"\n").0, "/target");
    assert_eq!(invalid("build-dependencies = []\n[package]\nname = \"app\"\n"), ("/build-dependencies".to_owned(), Some(1)));
    assert_eq!(invalid("[package]\nname = \"app\"\n[target]\nlinux = 1\n").0, "/target/linux");

    let workspace_cases: &[(&str, &str, &str)] = &[
        (r#"shared = { path = "shared", features = ["x"] }"#, "shared = 1", "/workspace/dependencies/shared"),
        (r#"features = ["x"]"#, r#"features = ["x"], workspace = true"#, "/workspace/dependencies/shared/workspace"),
        (r#"features = ["x"]"#, r#"features = ["x"], optional = true"#, "/workspace/dependencies/shared/optional"),
        ("[workspace.dependencies]\n", "[workspace]\ndependencies = \"x\"\n", "/workspace/dependencies"),
    ];
    for (from, to, pointer) in workspace_cases {
        assert!(WORKSPACE.contains(from), "the workspace control holds {from:?}");
        let text = if from.starts_with("[workspace.") {
            WORKSPACE.replacen("[workspace]\n", "", 1).replacen(from, to, 1)
        } else {
            WORKSPACE.replacen(from, to, 1)
        };
        assert_eq!(invalid(&text).0, *pointer, "{from} -> {to}");
    }
}

#[test]
fn cargo_dependency_edges_overrides_and_legacy_spellings_are_recorded_limits() {
    let text = format!("{MEMBER}\n[patch.crates-io]\nserde = {{ path = \"../serde\" }}\n\n[replace]\n\"foo:0.1.0\" = {{ path = \"../foo\" }}\n\n[dev_dependencies]\nold = \"1\"\n");
    let manifest = load(&text).expect("overrides load");
    let pointers: Vec<&str> = manifest.dependency_limits.iter().map(|limit| limit.pointer.as_str()).collect();
    assert_eq!(pointers, ["/dev_dependencies", "/patch", "/replace"]);
    assert!(manifest.dependency_limits.iter().all(|limit| limit.location.is_some()));
    assert!(manifest.dependencies.iter().all(|dependency| dependency.key != "old"), "a legacy table adds no declarations");
    assert_eq!(invalid(&format!("patch = 1\n{MEMBER}")).0, "/patch");
}
