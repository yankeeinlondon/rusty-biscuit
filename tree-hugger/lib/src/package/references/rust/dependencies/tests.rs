//! The edge map over loaded manifests: no file system, paths read
//! lexically.

use std::path::{Path, PathBuf};

use super::*;

const ROOT: &str = "/ws";

fn manifest(text: &str) -> CargoManifest {
    load_cargo_manifest(Path::new("Cargo.toml"), text.as_bytes()).expect("fixture manifest loads")
}

fn at(relative: &str) -> PathBuf {
    Path::new(ROOT).join(relative)
}

fn package(name: &str, extra: &str) -> CargoManifest {
    manifest(&format!("[package]\nname = \"{name}\"\n{extra}"))
}

/// The edges of the member at `consumer` among `members` (relative path,
/// manifest), with the workspace manifest at the root.
fn edges(workspace: Option<&CargoManifest>, members: &[(&str, &CargoManifest)]) -> DependencyEdges {
    let paths: Vec<PathBuf> = members.iter().map(|(path, _)| at(path)).collect();
    let entries: Vec<ManifestEntry<'_>> =
        members.iter().zip(&paths).map(|((_, manifest), path)| ManifestEntry { path, manifest }).collect();
    let root_manifest = at("Cargo.toml");
    let workspace = workspace.map(|manifest| ManifestEntry { path: &root_manifest, manifest });
    dependency_edges(Path::new(ROOT), workspace, &entries)
}

fn limit_kinds(found: &DependencyEdges) -> Vec<(String, EdgeLimitKind)> {
    found.limitations.iter().map(|limit| (limit.pointer.clone(), limit.kind)).collect()
}

#[test]
fn a_renamed_path_dependency_uses_its_key_as_the_alias() {
    let provider = package("prov-core", "");
    let app = package("app", "[dependencies]\nmy-p = { path = \"../prov\", package = \"prov-core\" }\n");
    let found = edges(None, &[("app/Cargo.toml", &app), ("prov/Cargo.toml", &provider)]);
    let edge = &found.edges[&at("app/Cargo.toml")][0];
    assert_eq!((edge.alias.as_str(), edge.provider_lib.as_str()), ("my_p", "prov_core"));
    assert_eq!(edge.provider, at("prov/Cargo.toml"));
    assert_eq!((edge.kind, edge.condition(), edge.inherited), (CargoDependencyKind::Normal, None, false));
    assert!(found.limitations.is_empty());
}

#[test]
fn an_unrenamed_dependency_uses_the_provider_library_name() {
    let provider = package("prov", "[lib]\nname = \"prov_lib\"\npath = \"src/core.rs\"\n");
    let app = package("app", "[dependencies]\nprov = { path = \"../prov\" }\n");
    let found = edges(None, &[("app/Cargo.toml", &app), ("prov/Cargo.toml", &provider)]);
    assert_eq!(found.edges[&at("app/Cargo.toml")][0].alias, "prov_lib");
}

#[test]
fn an_inherited_entry_resolves_its_path_from_the_workspace_root() {
    let workspace = manifest("[workspace]\n[workspace.dependencies]\nprov = { path = \"crates/prov\" }\n");
    let provider = package("prov", "");
    let app = package("app", "[dev-dependencies]\nprov = { workspace = true, optional = true }\n");
    let found = edges(Some(&workspace), &[("apps/app/Cargo.toml", &app), ("crates/prov/Cargo.toml", &provider)]);
    let edge = &found.edges[&at("apps/app/Cargo.toml")][0];
    assert_eq!(edge.provider, at("crates/prov/Cargo.toml"));
    assert!(edge.inherited);
    assert_eq!((edge.kind, edge.condition()), (CargoDependencyKind::Dev, Some(EdgeLimitKind::Optional)));
    assert_eq!(edge.pointer, "/dev-dependencies/prov");
}

#[test]
fn a_missing_inherited_entry_is_a_located_limitation() {
    let workspace = manifest("[workspace]\n[workspace.dependencies]\nother = \"1\"\n");
    let app = package("app", "[dependencies]\nprov = { workspace = true }\n");
    let found = edges(Some(&workspace), &[("app/Cargo.toml", &app)]);
    assert!(found.edges.is_empty());
    assert_eq!(limit_kinds(&found), [("/dependencies/prov".to_owned(), EdgeLimitKind::MissingWorkspaceEntry)]);
    assert_eq!(found.limitations[0].location.map(|location| location.line), Some(4));
    let without_workspace = edges(None, &[("app/Cargo.toml", &app)]);
    assert_eq!(limit_kinds(&without_workspace), [("/dependencies/prov".to_owned(), EdgeLimitKind::MissingWorkspaceEntry)]);
}

#[test]
fn a_target_table_edge_is_conditional() {
    let provider = package("prov", "");
    let app = package("app", "[target.'cfg(unix)'.dependencies]\nprov = { path = \"../prov\" }\n");
    let found = edges(None, &[("app/Cargo.toml", &app), ("prov/Cargo.toml", &provider)]);
    let edge = &found.edges[&at("app/Cargo.toml")][0];
    assert_eq!((edge.target.as_deref(), edge.condition()), (Some("cfg(unix)"), Some(EdgeLimitKind::TargetConditional)));
}

#[test]
fn nonlocal_and_unreachable_dependencies_are_limitations_not_edges() {
    let provider = package("prov", "");
    let not_lib = manifest("[workspace]\n");
    let app = package(
        "app",
        concat!(
            "[dependencies]\n",
            "serde = \"1\"\n",
            "remote = { git = \"https://example.com/r.git\" }\n",
            "bare = { features = [\"x\"] }\n",
            "outside = { path = \"../../../elsewhere\" }\n",
            "unknown = { path = \"../nowhere\" }\n",
            "wrong = { path = \"../prov\", package = \"not-prov\" }\n",
            "nolib = { path = \"../tools\" }\n",
        ),
    );
    let found = edges(None, &[("app/Cargo.toml", &app), ("prov/Cargo.toml", &provider), ("tools/Cargo.toml", &not_lib)]);
    assert!(found.edges.is_empty(), "{:?}", found.edges);
    assert_eq!(limit_kinds(&found), [
        ("/dependencies/bare".to_owned(), EdgeLimitKind::UnspecifiedSource),
        ("/dependencies/nolib".to_owned(), EdgeLimitKind::PackageMismatch),
        ("/dependencies/outside".to_owned(), EdgeLimitKind::PathOutsideCheckout),
        ("/dependencies/remote".to_owned(), EdgeLimitKind::Git),
        ("/dependencies/serde".to_owned(), EdgeLimitKind::Registry),
        ("/dependencies/unknown".to_owned(), EdgeLimitKind::PathNotCaptured),
        ("/dependencies/wrong".to_owned(), EdgeLimitKind::PackageMismatch),
    ]);
    assert_eq!(found.limitations[4].package.as_deref(), Some("serde"));
}

#[test]
fn overrides_in_any_manifest_are_recorded_once() {
    let workspace = manifest("[workspace]\n[patch.crates-io]\nserde = { path = \"vendor/serde\" }\n");
    let app = package("app", "[replace]\n\"foo:0.1.0\" = { path = \"../foo\" }\n");
    let found = edges(Some(&workspace), &[("app/Cargo.toml", &app)]);
    let kinds: Vec<(PathBuf, EdgeLimitKind)> = found.limitations.iter().map(|limit| (limit.manifest.clone(), limit.kind)).collect();
    assert_eq!(kinds, [(at("Cargo.toml"), EdgeLimitKind::Patch), (at("app/Cargo.toml"), EdgeLimitKind::Replace)]);
}

#[test]
fn a_shared_package_name_without_a_path_makes_no_edge() {
    let provider = package("prov", "");
    let app = package("app", "[dependencies]\nprov = \"0.1\"\n");
    let found = edges(None, &[("app/Cargo.toml", &app), ("prov/Cargo.toml", &provider)]);
    assert!(found.edges.is_empty());
    assert_eq!(limit_kinds(&found), [("/dependencies/prov".to_owned(), EdgeLimitKind::Registry)]);
}
