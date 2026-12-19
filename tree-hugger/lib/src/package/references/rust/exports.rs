//! The export view of a package's library: every path another crate can
//! write below the library root (`pub` items, `pub mod` children and
//! `pub use` re-exports), each with what it binds, and the members written
//! below an exported type. Comparing the base and
//! current views of a package gives its export delta. User contract:
//! `tree-hugger/docs/repository-facts.md`.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};

use serde::Serialize;

use super::crates::Child;
use super::facts::{ItemKind, UseKind, Vis};
use super::RustResolver;
use crate::change::CachePolicy;
use crate::package::references::inventory::PackageInventory;
use crate::package::references::resolver::{Lookup, ResolverFamily, RouteKind, RouteStep, Target};
use crate::package::references::search::Side;
use crate::shared::{ProgrammingLanguage, SymbolId, SymbolKindV2, SymbolScope, TextSpan, VisibilityLevel};

/// Export paths one view lists before it stops and says so.
const MAX_ENTRIES: usize = 10_000;

/// Why a package's export view may be missing paths. Stable snake_case
/// codes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum ExportLimit {
    /// The package has no library target the resolver could root.
    NoLibrary,
    /// The package configuration could not be used.
    ConfigLimited,
    /// The module graph was not fully expanded.
    IncompleteModuleGraph,
    /// A Rust source could not be read, analyzed, or parsed cleanly.
    IncompleteSources,
    /// A `pub use path::*` re-export, whose names are not listed.
    GlobReexport,
    /// An item-position macro may declare exported names.
    ItemMacro,
    /// An exported path whose binding the resolver could not prove.
    UnresolvedPath,
    /// The view stopped at its size bound.
    TooManyPaths,
}

/// What one exported path binds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ExportedTarget {
    /// A declaration of the package.
    Declaration {
        /// The declaring file (current identity or checkout-joined base path).
        path: PathBuf,
        qualified_name: String,
        span: TextSpan,
        kind: SymbolKindV2,
        is_test: bool,
    },
    /// A re-export of another crate's item, as the crate path written.
    External { crate_path: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ExportEntry {
    pub target: ExportedTarget,
    /// Reached through at least one `pub use` (an alias or re-export).
    pub alias: bool,
    pub route: Vec<RouteStep>,
}

/// A method, field, variant or associated item and what decides whether
/// other crates can use it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ExportedMember {
    /// The in-file qualified name of the type or trait it belongs to.
    container: String,
    /// The member's own file declares that type or trait.
    beside_type: bool,
    /// Written `pub`. A trait's items and an enum's variants need no `pub`.
    public: bool,
    variant: bool,
    is_test: bool,
}

/// The exported paths of one package's library.
#[derive(Debug, Clone, Default)]
pub(crate) struct ExportView {
    /// The library's crate name.
    pub crate_name: Option<String>,
    /// By path below the library root.
    pub entries: BTreeMap<Vec<String>, ExportEntry>,
    /// The package's type members, by file and ID; a member is written below
    /// its type's path, so it has no entry of its own.
    pub members: HashMap<(PathBuf, SymbolId), ExportedMember>,
    pub limits: BTreeSet<ExportLimit>,
}

/// The export view of `inventory`'s library.
pub(crate) fn export_view(inventory: &PackageInventory, cache: CachePolicy<'_>) -> ExportView {
    let families = BTreeSet::from([ResolverFamily::Rust]);
    let side = Side::build(inventory, cache, &families);
    let mut view = ExportView::default();
    if !side.damaged.is_empty() || !side.failed.is_empty() {
        view.limits.insert(ExportLimit::IncompleteSources);
    }
    let Some(resolver) = side.resolver(ProgrammingLanguage::Rust).and_then(|resolver| resolver.as_rust()) else {
        view.limits.insert(ExportLimit::NoLibrary);
        return view;
    };
    resolver.collect_exports(&side, &mut view);
    let types: HashSet<(&Path, &str)> = side
        .records()
        .filter(|(_, record)| matches!(record.kind, SymbolKindV2::Type | SymbolKindV2::Class | SymbolKindV2::Enum | SymbolKindV2::Trait))
        .map(|(path, record)| (path, record.identity.qualified_name.as_str()))
        .collect();
    view.members = side
        .records()
        .filter(|(_, record)| record.scope == SymbolScope::Member)
        .filter_map(|(path, record)| {
            let (container, _) = record.identity.qualified_name.rsplit_once("::")?;
            let member = ExportedMember {
                container: container.to_owned(),
                beside_type: types.contains(&(path, container)),
                public: record.visibility.level == VisibilityLevel::Public,
                variant: record.kind == SymbolKindV2::EnumVariant,
                is_test: record.visibility.is_test,
            };
            Some(((path.to_path_buf(), record.id.clone()), member))
        })
        .collect();
    view
}

impl ExportView {
    /// The exported paths of the type or trait through which other crates
    /// can use the member `id` of `file`; empty when they cannot.
    pub(crate) fn member_types(&self, file: &Path, id: &SymbolId) -> BTreeSet<&Vec<String>> {
        let Some(member) = self.members.get(&(file.to_path_buf(), id.clone())).filter(|member| !member.is_test) else {
            return BTreeSet::new();
        };
        let last = |name: &str| name.rsplit("::").next().unwrap_or(name).to_owned();
        let types = |same: &dyn Fn(&Path, &str) -> bool| -> BTreeSet<&Vec<String>> {
            self.entries
                .iter()
                .filter(|(_, entry)| match &entry.target {
                    ExportedTarget::Declaration { path, qualified_name, kind, .. } => {
                        same(path, qualified_name) && (member.public || member.variant || *kind == SymbolKindV2::Trait)
                    }
                    ExportedTarget::External { .. } => false,
                })
                .map(|(path, _)| path)
                .collect()
        };
        if member.beside_type {
            return types(&|path, name| path == file && name == member.container);
        }
        // An `impl` may be in another file than its type; its in-file name
        // is then only the type's last segment.
        types(&|path, name| path != file && last(name) == last(&member.container))
    }
}

impl RustResolver {
    fn collect_exports(&self, side: &Side<'_>, view: &mut ExportView) {
        if self.config_limit.is_some() {
            view.limits.insert(ExportLimit::ConfigLimited);
            return;
        }
        if self.graph.incomplete {
            view.limits.insert(ExportLimit::IncompleteModuleGraph);
        }
        let Some(root) = self.graph.lib else {
            view.limits.insert(ExportLimit::NoLibrary);
            return;
        };
        view.crate_name = self.graph.lib_name.clone();
        let mut pending: Vec<(usize, Vec<String>)> = vec![(root, Vec::new())];
        while let Some((module, prefix)) = pending.pop() {
            let node = &self.graph.mods[module];
            if node.possible {
                continue;
            }
            let decls = &self.facts[node.file].modules[node.local];
            if decls.has_item_macro {
                view.limits.insert(ExportLimit::ItemMacro);
            }
            let mut names: BTreeSet<&str> = BTreeSet::new();
            for item in &decls.items {
                if item.vis == Vis::Pub && !matches!(item.kind, ItemKind::Macro | ItemKind::ExternCrate) {
                    names.insert(&item.name);
                }
            }
            for entry in &decls.uses {
                if entry.vis != Vis::Pub || entry.block.is_some() {
                    continue;
                }
                match &entry.kind {
                    UseKind::Named { name } => {
                        names.insert(name);
                    }
                    UseKind::Glob => {
                        view.limits.insert(ExportLimit::GlobReexport);
                    }
                    UseKind::Anonymous => {}
                }
            }
            for (name, children) in &node.children {
                if !children.iter().any(|(_, _, vis)| *vis == Vis::Pub) {
                    continue;
                }
                for (child, _, vis) in children {
                    if *vis == Vis::Pub
                        && let Child::Mod(child) = child
                    {
                        let mut path = prefix.clone();
                        path.push(name.clone());
                        pending.push((*child, path));
                    }
                }
                // A `pub mod` is a path, not an exported declaration.
                names.remove(name.as_str());
            }
            for name in names {
                if view.entries.len() >= MAX_ENTRIES {
                    view.limits.insert(ExportLimit::TooManyPaths);
                    return;
                }
                let mut path = prefix.clone();
                path.push(name.to_owned());
                let (lookup, external) = self.resolve_exported(&path);
                let entry = match (lookup, external) {
                    (Lookup::Unique { target, route }, _) => match declaration(side, &target) {
                        Some(target) => Some(ExportEntry { alias: is_alias(&route), target, route }),
                        None => {
                            view.limits.insert(ExportLimit::UnresolvedPath);
                            None
                        }
                    },
                    (Lookup::Outside, Some((external, route))) => {
                        let mut crate_path = vec![external.root];
                        crate_path.extend(external.segments);
                        Some(ExportEntry {
                            target: ExportedTarget::External { crate_path: crate_path.join("::") },
                            alias: true,
                            route,
                        })
                    }
                    _ => {
                        view.limits.insert(ExportLimit::UnresolvedPath);
                        None
                    }
                };
                if let Some(entry) = entry {
                    view.entries.insert(path, entry);
                }
            }
        }
    }
}

fn is_alias(route: &[RouteStep]) -> bool {
    route.iter().any(|step| matches!(step.kind, RouteKind::Reexport | RouteKind::Glob | RouteKind::Import))
}

fn declaration(side: &Side<'_>, target: &Target) -> Option<ExportedTarget> {
    let record = side.record(target)?;
    Some(ExportedTarget::Declaration {
        path: target.path.clone(),
        qualified_name: target.qualified_name.clone(),
        span: record.source.declaration_span.clone(),
        kind: record.kind,
        is_test: record.visibility.is_test,
    })
}
