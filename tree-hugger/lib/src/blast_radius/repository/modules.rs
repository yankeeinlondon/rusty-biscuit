//! The module routes behind
//! [`RepositoryFacts::rust_module_routes`](super::RepositoryFacts::rust_module_routes),
//! kept as captured inventories until a package is asked about: a report
//! touches few of a large repository's packages.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use super::code::rel;
use crate::blast_radius::witnesses::ReadSide;
use crate::package::references::inventory::PackageInventory;
use crate::package::references::rust::modules::{ModuleStep, module_routes};

/// One `mod` item on the way from a crate root to a file.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct RustModuleStep {
    /// The file that writes the item, repository-relative with `/`
    /// separators.
    pub path: String,
    /// The item's qualified name in that file (`outer::api` for an item
    /// written inside `mod outer { … }`), as Rust compares names: without
    /// `r#`.
    pub qualified_name: String,
}

#[derive(Debug, Default)]
pub(super) struct ModuleRoutes {
    current: Vec<PackageRoutes>,
    base: Vec<PackageRoutes>,
}

#[derive(Debug)]
struct PackageRoutes {
    /// Repository-relative directory; empty for the repository root.
    dir: String,
    /// The package holds a changed row on either side, so its current
    /// sources say nothing about its base.
    changed: bool,
    root: PathBuf,
    inventory: PackageInventory,
    routes: OnceLock<BTreeMap<String, Vec<Vec<RustModuleStep>>>>,
}

impl ModuleRoutes {
    pub(super) fn new(
        root: &Path,
        current: BTreeMap<PathBuf, PackageInventory>,
        base: BTreeMap<PathBuf, PackageInventory>,
        changed: &BTreeSet<PathBuf>,
    ) -> Self {
        let side = |inventories: BTreeMap<PathBuf, PackageInventory>| {
            inventories
                .into_iter()
                .map(|(manifest, inventory)| PackageRoutes {
                    dir: rel(root, &inventory.scope.root),
                    changed: changed.contains(&manifest),
                    root: root.to_path_buf(),
                    inventory,
                    routes: OnceLock::new(),
                })
                .collect()
        };
        Self { current: side(current), base: side(base) }
    }

    pub(super) fn of(&self, side: ReadSide, path: &str) -> &[Vec<RustModuleStep>] {
        let within = |package: &&PackageRoutes| {
            package.dir.is_empty() || path.strip_prefix(&package.dir).is_some_and(|rest| rest.starts_with('/'))
        };
        let package = match side {
            ReadSide::Current => self.current.iter().filter(within).max_by_key(|package| package.dir.len()),
            // A package with no changed row is the same on both sides.
            ReadSide::Base => self
                .current
                .iter()
                .filter(|package| !package.changed)
                .chain(&self.base)
                .filter(within)
                .max_by_key(|package| package.dir.len()),
        };
        package.and_then(|package| package.routes().get(path)).map_or(&[], Vec::as_slice)
    }
}

impl PackageRoutes {
    fn routes(&self) -> &BTreeMap<String, Vec<Vec<RustModuleStep>>> {
        self.routes.get_or_init(|| {
            let step = |step: ModuleStep| RustModuleStep { path: rel(&self.root, &step.path), qualified_name: step.qualified_name };
            module_routes(&self.inventory)
                .into_iter()
                .map(|(file, routes)| {
                    let routes = routes.into_iter().map(|route| route.into_iter().map(step).collect()).collect();
                    (rel(&self.root, &file), routes)
                })
                .collect()
        })
    }
}
