//! Where each source file of a package sits in its crates' module trees:
//! the chain of `mod` items that mounts it, which is what decides the
//! modules a file's declarations belong to. User contract:
//! `tree-hugger/docs/repository-facts.md`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use super::crates::Graph;
use super::facts::{FileFacts, name_key};
use crate::package::references::inventory::PackageInventory;
use crate::shared::ProgrammingLanguage;

/// One `mod` item on the way from a crate root to a file.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct ModuleStep {
    /// The file that writes the item, as the inventory spells it.
    pub path: PathBuf,
    /// The item's qualified name in that file, without `r#`.
    pub qualified_name: String,
}

/// Every route to each Rust file of `inventory`, outermost `mod` item
/// first, sorted and each once; a file no route reaches (a crate root, or
/// one nothing mounts) is absent.
///
/// Only definite mounts count: a `mod` item whose file depends on a `cfg_attr`
/// path, whose name has two files, or that would mount one of its own
/// ancestors adds no route. A `cfg` on the item itself does not matter. There
/// are no routes at all when the package configuration is unusable or the
/// module graph exceeds its size bound.
pub(crate) fn module_routes(inventory: &PackageInventory) -> BTreeMap<PathBuf, Vec<Vec<ModuleStep>>> {
    use rayon::prelude::*;

    let Ok(Some(manifest)) = inventory.config.cargo_manifest() else { return BTreeMap::new() };
    let files: Vec<_> =
        inventory.files.iter().filter(|file| file.source.language() == ProgrammingLanguage::Rust).collect();
    let paths: Vec<&Path> = files.iter().map(|file| file.path.as_path()).collect();
    let facts: Vec<_> = files.par_iter().map(|file| super::source_facts(file.source.source())).collect();
    let graph = super::module_graph(inventory, &manifest, &paths, &facts);
    let mut routes: BTreeMap<PathBuf, Vec<Vec<ModuleStep>>> = BTreeMap::new();
    if graph.incomplete {
        return routes;
    }
    for (at, node) in graph.mods.iter().enumerate() {
        if node.local == 0 && node.parent.is_some() && !node.possible {
            routes.entry(paths[node.file].to_path_buf()).or_default().push(route(&graph, &paths, &facts, at));
        }
    }
    for routes in routes.values_mut() {
        routes.sort();
        routes.dedup();
    }
    routes
}

fn route(graph: &Graph, paths: &[&Path], facts: &[std::sync::Arc<FileFacts>], mut at: usize) -> Vec<ModuleStep> {
    let mut steps = Vec::new();
    while let Some(parent) = graph.mods[at].parent {
        let holder = &graph.mods[parent];
        let module = &facts[holder.file].modules[holder.local];
        let item = graph.mods[at].decl.and_then(|(_, start)| module.mods.iter().find(|item| item.name_start == start));
        if let Some(item) = item {
            let names: Vec<_> = module.inline.iter().chain([&item.name]).map(|name| name_key(name)).collect();
            steps.push(ModuleStep { path: paths[holder.file].to_path_buf(), qualified_name: names.join("::") });
        }
        at = parent;
    }
    steps.reverse();
    steps
}

#[cfg(test)]
mod tests;
