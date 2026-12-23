use std::collections::HashMap;

use super::*;
use crate::package::references::inventory::PackageScope;

/// The routes of a package holding `files`, as `file <- step, step` lines
/// with package-relative paths.
fn routes(files: &[(&str, &str)]) -> Vec<String> {
    let dir = tempfile::tempdir().unwrap();
    let manifest = ("Cargo.toml", "[package]\nname = \"kit\"\nversion = \"0.1.0\"\nedition = \"2021\"\n");
    for (path, text) in [manifest].iter().chain(files) {
        let path = dir.path().join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    let scope = PackageScope::discover(dir.path(), dir.path()).unwrap();
    let root = scope.root.clone();
    let inventory = PackageInventory::capture(scope, HashMap::new()).unwrap();
    let spelled = |path: &Path| {
        path.strip_prefix(&root).unwrap().iter().map(|part| part.to_str().unwrap()).collect::<Vec<_>>().join("/")
    };
    module_routes(&inventory)
        .into_iter()
        .flat_map(|(file, routes)| {
            let file = spelled(&file);
            routes.into_iter().map(move |route| (file.clone(), route))
        })
        .map(|(file, route)| {
            let steps: Vec<_> = route.iter().map(|step| format!("{}#{}", spelled(&step.path), step.qualified_name)).collect();
            format!("{file} <- {}", steps.join(", "))
        })
        .collect()
}

#[test]
fn every_definite_layout_has_a_route_from_its_crate_root() {
    let found = routes(&[
        (
            "src/lib.rs",
            "mod flat;\nmod dir;\nmod outer { pub mod inner; }\n#[path = \"odd.rs\"]\nmod named;\n#[cfg(test)]\nmod tests;\nmod r#type;\n",
        ),
        ("src/flat.rs", ""),
        ("src/dir/mod.rs", "mod leaf;\n"),
        ("src/dir/leaf.rs", ""),
        ("src/outer/inner.rs", ""),
        ("src/odd.rs", ""),
        ("src/tests.rs", ""),
        ("src/type.rs", ""),
        ("src/unmounted.rs", ""),
    ]);

    assert_eq!(
        found,
        [
            "src/dir/leaf.rs <- src/lib.rs#dir, src/dir/mod.rs#leaf",
            "src/dir/mod.rs <- src/lib.rs#dir",
            "src/flat.rs <- src/lib.rs#flat",
            "src/odd.rs <- src/lib.rs#named",
            "src/outer/inner.rs <- src/lib.rs#outer, src/lib.rs#outer::inner",
            "src/tests.rs <- src/lib.rs#tests",
            "src/type.rs <- src/lib.rs#type",
        ]
    );
}

#[test]
fn a_file_mounted_twice_keeps_each_whole_route() {
    let found = routes(&[
        ("src/lib.rs", "mod shared;\n"),
        ("src/main.rs", "#[path = \"shared.rs\"]\nmod copy;\nfn main() {}\n"),
        ("src/shared.rs", "mod leaf;\n"),
        ("src/shared/leaf.rs", ""),
        ("src/leaf.rs", ""),
    ]);

    // `#[path]` makes `src/` the directory of `copy`'s children, so each
    // mount of `shared.rs` has its own `leaf`.
    assert_eq!(
        found,
        [
            "src/leaf.rs <- src/main.rs#copy, src/shared.rs#leaf",
            "src/shared/leaf.rs <- src/lib.rs#shared, src/shared.rs#leaf",
            "src/shared.rs <- src/lib.rs#shared",
            "src/shared.rs <- src/main.rs#copy",
        ]
    );
}

#[test]
fn uncertain_mounts_have_no_route() {
    let found = routes(&[
        (
            "src/lib.rs",
            "#[cfg_attr(unix, path = \"unix.rs\")]\nmod platform;\nmod twice;\nmod looped;\n",
        ),
        ("src/platform.rs", "mod below;\n"),
        ("src/unix.rs", ""),
        ("src/platform/below.rs", ""),
        ("src/twice.rs", ""),
        ("src/twice/mod.rs", ""),
        ("src/looped.rs", "#[path = \"looped.rs\"]\nmod again;\n"),
    ]);

    assert_eq!(found, ["src/looped.rs <- src/lib.rs#looped"]);
}
