//! Crate roots of a Cargo package and the module tree each one reaches.
//!
//! Roots follow Cargo's target rules: the library (`[lib] path`, else
//! `src/lib.rs`), binaries (`[[bin]]`, `src/main.rs`, `src/bin/*.rs`,
//! `src/bin/*/main.rs`), integration tests, examples and benches (each
//! `dir/*.rs` and `dir/*/main.rs`), with explicit paths honored and the
//! `auto*` flags turning discovery off, plus a `build.rs` script. Each root
//! is its own crate namespace. Only captured files exist: a module file the
//! inventory does not hold is not in the tree.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Component, Path, PathBuf};

use super::facts::{FileFacts, Vis};
use crate::package::manifest::{CargoManifest, CargoTarget};
use crate::package::references::resolver::ResolutionLimit;

/// What a `mod` item reaches.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Child {
    Mod(usize),
    Limit(ResolutionLimit),
}

#[derive(Debug, Clone)]
pub(super) struct ModNode {
    pub krate: usize,
    pub parent: Option<usize>,
    /// Whether this scope inherits implicit preludes.
    pub implicit_prelude: bool,
    /// The input holding the module.
    pub file: usize,
    /// Its index in that input's [`FileFacts::modules`].
    pub local: usize,
    /// The declaring `mod` item's input and name start; `None` for a root.
    pub decl: Option<(usize, u32)>,
    /// By name, each with whether its `mod` item is conditional, and its
    /// visibility.
    pub children: BTreeMap<String, Vec<(Child, bool, Vis)>>,
    /// The directory child module files are found in.
    dir: PathBuf,
}

#[derive(Debug, Clone)]
pub(super) struct CrateRoot {
    pub root: usize,
    /// Whether the package's library is reachable by its crate name.
    pub sees_lib: bool,
}

#[derive(Debug, Default)]
pub(super) struct Graph {
    pub crates: Vec<CrateRoot>,
    pub mods: Vec<ModNode>,
    /// Module nodes by `(input, local module)`.
    pub at: HashMap<(usize, usize), Vec<usize>>,
    /// The library's crate name, and its root module when the library's
    /// root file was captured.
    pub lib_name: Option<String>,
    pub lib: Option<usize>,
    /// Inputs that are one of several files a `mod` item could name.
    pub ambiguous: HashSet<usize>,
}

impl Graph {
    pub(super) fn is_ancestor_or_self(&self, ancestor: usize, mut module: usize) -> bool {
        loop {
            if module == ancestor {
                return true;
            }
            match self.mods[module].parent {
                Some(parent) => module = parent,
                None => return false,
            }
        }
    }

    pub(super) fn root_of(&self, module: usize) -> usize {
        self.crates[self.mods[module].krate].root
    }
}

/// The crate root files of `manifest` among `files` (scope-relative
/// paths), and whether each is the library.
fn roots(manifest: &CargoManifest, relative: &[Vec<String>]) -> Vec<(Vec<String>, bool)> {
    let exists = |path: &[String]| relative.iter().any(|known| known == path);
    let split = |path: &str| -> Vec<String> {
        normalize_parts(path.split(['/', '\\']).map(str::to_string))
    };
    let Some(package) = &manifest.package else { return Vec::new() };
    let mut out: Vec<(Vec<String>, bool)> = Vec::new();
    let add = |path: Vec<String>, is_lib: bool, out: &mut Vec<(Vec<String>, bool)>| {
        if exists(&path) && !out.iter().any(|(known, _)| *known == path) {
            out.push((path, is_lib));
        }
    };
    match &manifest.lib {
        Some(lib) => add(split(lib.path.as_deref().unwrap_or("src/lib.rs")), true, &mut out),
        None if package.autolib => add(split("src/lib.rs"), true, &mut out),
        None => {}
    }
    let kinds: [(&Option<Vec<CargoTarget>>, bool, &str); 4] = [
        (&manifest.bins, package.autobins, "src/bin"),
        (&manifest.tests, package.autotests, "tests"),
        (&manifest.examples, package.autoexamples, "examples"),
        (&manifest.benches, package.autobenches, "benches"),
    ];
    for (declared, auto, dir) in kinds {
        for target in declared.iter().flatten() {
            match (&target.path, &target.name) {
                (Some(path), _) => add(split(path), false, &mut out),
                (None, Some(name)) => {
                    add(split(&format!("{dir}/{name}.rs")), false, &mut out);
                    add(split(&format!("{dir}/{name}/main.rs")), false, &mut out);
                    if dir == "src/bin" && package.name.as_deref() == Some(name.as_str()) {
                        add(split("src/main.rs"), false, &mut out);
                    }
                }
                (None, None) => {}
            }
        }
        if auto {
            if dir == "src/bin" {
                add(split("src/main.rs"), false, &mut out);
            }
            let prefix = split(dir);
            for path in relative {
                let Some(rest) = path.strip_prefix(prefix.as_slice()) else { continue };
                let discovered = match rest {
                    [file] => file.ends_with(".rs"),
                    [_, main] => main == "main.rs",
                    _ => false,
                };
                if discovered {
                    add(path.clone(), false, &mut out);
                }
            }
        }
    }
    add(vec!["build.rs".to_string()], false, &mut out);
    out
}

fn normalize_parts(parts: impl Iterator<Item = String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for part in parts {
        match part.as_str() {
            "" | "." => {}
            ".." => {
                out.pop();
            }
            _ => out.push(part),
        }
    }
    out
}

/// `path` with `.` and `..` folded lexically.
fn normalize(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

/// The module trees of every crate root of `manifest`.
pub(super) fn build(
    manifest: &CargoManifest,
    scope_root: &Path,
    paths: &[&Path],
    facts: &[std::sync::Arc<FileFacts>],
) -> Graph {
    let by_path: HashMap<PathBuf, usize> = paths.iter().enumerate().map(|(at, path)| (normalize(path), at)).collect();
    let relative: Vec<Vec<String>> = paths
        .iter()
        .map(|path| match path.strip_prefix(scope_root) {
            Ok(rest) => rest.components().map(|part| part.as_os_str().to_string_lossy().into_owned()).collect(),
            Err(_) => Vec::new(),
        })
        .collect();
    let mut graph = Graph::default();
    let package_name = manifest.package.as_ref().and_then(|package| package.name.clone());
    let lib_name = manifest
        .lib
        .as_ref()
        .and_then(|lib| lib.name.clone())
        .or(package_name)
        .map(|name| name.replace('-', "_"));
    graph.lib_name = lib_name;
    let found = roots(manifest, &relative);
    for (root_path, is_lib) in found {
        let mut full = scope_root.to_path_buf();
        full.extend(&root_path);
        let Some(&file) = by_path.get(&normalize(&full)) else { continue };
        let krate = graph.crates.len();
        let dir = paths[file].parent().map(Path::to_path_buf).unwrap_or_default();
        let implicit_prelude = !facts[file].modules[0].no_implicit_prelude;
        let root = push(&mut graph, ModNode {
            krate, parent: None, implicit_prelude, file, local: 0, decl: None, children: BTreeMap::new(), dir,
        });
        let sees_lib = !is_lib && root_path != ["build.rs"];
        graph.crates.push(CrateRoot { root, sees_lib });
        if is_lib {
            graph.lib = Some(root);
        }
        let mut in_crate: HashSet<usize> = HashSet::from([file]);
        let mut pending = vec![root];
        while let Some(module) = pending.pop() {
            let node = graph.mods[module].clone();
            let declared = facts[node.file].modules[node.local].mods.clone();
            for decl in declared {
                let child = match decl.inline {
                    Some(local) => {
                        let dir = node.dir.join(&decl.name);
                        let child = push(&mut graph, ModNode {
                            krate,
                            parent: Some(module),
                            implicit_prelude: node.implicit_prelude && !decl.no_implicit_prelude
                                && !facts[node.file].modules[local].no_implicit_prelude,
                            file: node.file,
                            local,
                            decl: Some((node.file, decl.name_start)),
                            children: BTreeMap::new(),
                            dir,
                        });
                        pending.push(child);
                        Child::Mod(child)
                    }
                    None if decl.conditional_path => Child::Limit(ResolutionLimit::ConditionalDeclaration),
                    None => {
                        let file_dir = paths[node.file].parent().map(Path::to_path_buf).unwrap_or_default();
                        let (candidates, path_loaded) = match &decl.path_attr {
                            Some(path) if node.local == 0 => (vec![file_dir.join(path)], true),
                            Some(path) => (vec![node.dir.join(path)], true),
                            None => (
                                vec![node.dir.join(format!("{}.rs", decl.name)), node.dir.join(&decl.name).join("mod.rs")],
                                false,
                            ),
                        };
                        let hits: Vec<usize> =
                            candidates.iter().filter_map(|candidate| by_path.get(&normalize(candidate)).copied()).collect();
                        match hits.as_slice() {
                            [] => Child::Limit(ResolutionLimit::ModuleNotInTree),
                            [file] if !in_crate.insert(*file) => Child::Limit(ResolutionLimit::AmbiguousModuleRoute),
                            [file] => {
                                let path = paths[*file];
                                let mod_rs = path_loaded || path.file_name().is_some_and(|name| name == "mod.rs");
                                let parent_dir = path.parent().map(Path::to_path_buf).unwrap_or_default();
                                let dir = if mod_rs {
                                    parent_dir
                                } else {
                                    parent_dir.join(path.file_stem().unwrap_or_default())
                                };
                                let child = push(&mut graph, ModNode {
                                    krate,
                                    parent: Some(module),
                                    implicit_prelude: node.implicit_prelude && !decl.no_implicit_prelude
                                        && !facts[*file].modules[0].no_implicit_prelude,
                                    file: *file,
                                    local: 0,
                                    decl: Some((node.file, decl.name_start)),
                                    children: BTreeMap::new(),
                                    dir,
                                });
                                pending.push(child);
                                Child::Mod(child)
                            }
                            _ => {
                                graph.ambiguous.extend(hits.iter().copied());
                                Child::Limit(ResolutionLimit::AmbiguousModuleRoute)
                            }
                        }
                    }
                };
                graph.mods[module].children.entry(decl.name.clone()).or_default().push((child, decl.cfg, decl.vis.clone()));
            }
        }
    }
    graph
}

fn push(graph: &mut Graph, node: ModNode) -> usize {
    let at = graph.mods.len();
    graph.at.entry((node.file, node.local)).or_default().push(at);
    graph.mods.push(node);
    at
}
