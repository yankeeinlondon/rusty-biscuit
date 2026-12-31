//! The Rust package resolver: crate roots from `Cargo.toml`, each root's
//! module tree, and name, path, glob and member lookups over them.
//!
//! What it proves and what it reports as limited is the Rust row of the
//! resolution table in `tree-hugger/docs/blast-radius.md`. Every lookup
//! collects all candidate bindings (direct declarations and named imports
//! before globs, per namespace) and proves only a single one; a
//! conditional, ambiguous or unmodeled route is a [`ResolutionLimit`].

mod crates;
pub(crate) mod dependencies;
pub(crate) mod exports;
mod facts;
mod generics;
mod listing;
mod lookup;
mod members;
pub(crate) mod modules;
pub(crate) mod placement;
pub(crate) mod reads;
mod text_uses;
pub(crate) mod workspace;

use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use rayon::prelude::*;
use tree_sitter::Tree;

use super::config::ConfigLimit;
use super::inventory::PackageInventory;
use super::resolver::{
    ImplClause, ListedTest, Lookup, LookupResult, PackageResolver, PlacementIdentity, PlacementKey, ResolutionLimit, ResolverContext, RouteStep, Target,
    TestPlacementFact, TextUseSite, UnresolvedContext, UseSite,
};
use crate::package::manifest::{CargoManifest, RustEdition};
use crate::shared::{Occurrence, SymbolRecord, SymbolRef, SymbolScope};
use lookup::SiteScope;
use crates::Graph;
use facts::FileFacts;
use generics::{Applicability, Argument, ImplArguments};

/// A declaration's input and name-token start: how its record is found.
type DeclKey = (usize, u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum StandardPointer {
    Box,
    Rc,
    Arc,
}

/// What a written name or path segment binds to.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Res {
    /// A module item; `module` is the module node it was found in.
    Item { file: usize, local: usize, index: usize, module: usize },
    /// An enum variant of the item at `(file, local, index)`.
    Variant { file: usize, local: usize, index: usize, variant: usize, module: usize },
    /// An associated item of an `impl` block or trait.
    Assoc {
        file: usize,
        name_start: u32,
        module: usize,
        return_type: Option<String>,
        receiver: Option<facts::MethodReceiver>,
        inherent: bool,
        tr: Option<Box<Res>>,
    },
    Field { file: usize, name_start: u32 },
    Module(usize),
    /// A known module along a route to a standard pointer.
    StandardModule(&'static str),
    StandardPointer(StandardPointer),
    /// A standard trait whose identity survives imports and re-exports.
    StandardTrait(&'static str),
    /// A prelude enum variant can appear in a pattern without binding a local.
    StandardVariant,
    /// A glob whose exports the package cannot inspect.
    OpaqueGlob,
    /// A written type whose package route supplied no binding.
    Unbound,
    /// Something outside the package whose identity is opaque here; the
    /// trail keeps the written path below its crate root for
    /// [`workspace`] to follow into another captured package.
    Extern(ExternTrail),
    Limit(ResolutionLimit),
}

/// A path written below an external crate root (`dep::a::B` is root `dep`,
/// segments `[a, B]`), the root spelled as the extern crate name the code
/// used.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct ExternPath {
    pub root: String,
    pub segments: Vec<String>,
}

/// The [`ExternPath`] an outside binding was reached by, when the resolver
/// saw its crate root (`None` for standard-library leftovers).
///
/// Every trail compares equal: within one package an outside binding is
/// opaque, so two routes into outside code must stay one candidate, as
/// they were before trails existed. Only [`workspace`] reads the path.
#[derive(Debug, Clone, Default)]
pub(crate) struct ExternTrail(Option<Arc<ExternPath>>);

impl ExternTrail {
    fn root(name: &str) -> Self {
        Self(Some(Arc::new(ExternPath { root: facts::name_key(name).into_owned(), segments: Vec::new() })))
    }

    fn child(&self, segment: &str) -> Self {
        Self(self.0.as_ref().map(|path| {
            let mut path = ExternPath::clone(path);
            path.segments.push(facts::name_key(segment).into_owned());
            Arc::new(path)
        }))
    }
}

impl PartialEq for ExternTrail {
    fn eq(&self, _other: &Self) -> bool {
        true
    }
}

impl Eq for ExternTrail {}

/// One candidate binding with the route that reached it.
#[derive(Debug, Clone)]
struct Cand {
    res: Res,
    ns: u8,
    route: Vec<RouteStep>,
    cfg: bool,
}

impl Cand {
    fn limit(limit: ResolutionLimit) -> Self {
        Self { res: Res::Limit(limit), ns: facts::ANY, route: Vec::new(), cfg: false }
    }

    fn of(res: Res, ns: u8) -> Self {
        Self { res, ns, route: Vec::new(), cfg: false }
    }
}

/// An associated item of an `impl` block, indexed by the self type.
#[derive(Debug, Clone)]
struct ImplMember {
    file: usize,
    name: String,
    name_start: u32,
    return_type: Option<String>,
    receiver: Option<facts::MethodReceiver>,
    gate: Option<(u32, u32)>,
    vis: facts::Vis,
    placement: Arc<ImplPlacement>,
}

/// A source file may be mounted in more than one module tree. Each
/// placement contributes availability and visibility and resolves its
/// trait independently.
#[derive(Debug)]
struct ImplPlacement {
    is_trait: bool,
    gate: Option<(u32, u32)>,
    sites: Vec<ImplSite>,
}

/// Concrete owners of one authored block, and whether another placement
/// can introduce a member through an unresolved owner.
#[derive(Debug, Default)]
struct ImplOwners {
    sites: HashMap<DeclKey, Vec<ImplSite>>,
    unmodeled: bool,
    unmodeled_may_be_nominal: bool,
}

#[derive(Debug)]
struct ImplSite {
    module: usize,
    type_module: usize,
    tr: Option<Cand>,
    arguments: Arc<ImplArguments>,
}

#[derive(Debug)]
struct InheritedMember {
    tr: Res,
    type_module: Option<usize>,
    indirect: bool,
    name: String,
    receiver: Option<facts::MethodReceiver>,
    arguments: Option<Arc<ImplArguments>>,
}

#[derive(Debug)]
struct UnplacedMember {
    receiver: Option<facts::MethodReceiver>,
    indirect: bool,
}

#[derive(Clone, Copy)]
struct SelectedMember<'a> {
    tr: &'a Res,
    declaration: DeclKey,
}

#[derive(Clone, Copy)]
enum MemberLookup<'a> {
    Qualified { selected: Option<SelectedMember<'a>> },
    Dot { selected: Option<SelectedMember<'a>>, earlier_layer: bool },
}

enum StandardReceiver<'a> {
    Nominal(&'a facts::MethodReceiver),
    Wrapped { trait_name: &'static str, style: Option<&'a facts::MethodReceiver> },
}

impl<'a> MemberLookup<'a> {
    fn selected(self) -> Option<SelectedMember<'a>> {
        match self {
            Self::Qualified { selected } | Self::Dot { selected, .. } => selected,
        }
    }

    fn allows_unplaced(self, indirect: bool, same_impl_signature: bool) -> bool {
        match self {
            Self::Qualified { .. } => !indirect && !same_impl_signature,
            Self::Dot { earlier_layer, .. } => earlier_layer || !same_impl_signature,
        }
    }
}

#[derive(Debug)]
struct StandardTraitImpl {
    name: &'static str,
    arguments: Arc<ImplArguments>,
    file: usize,
    span: (u32, u32),
}

/// A use site's parse and facts, memoized by source hash.
struct SiteSyntax {
    tree: Tree,
    facts: FileFacts,
    macro_scopes: crate::analysis::rust_macro::ArgumentScopes,
    local_impl_owners: OnceLock<HashMap<u32, u32>>,
}

pub(crate) struct RustResolver {
    paths: Vec<PathBuf>,
    by_path: HashMap<PathBuf, usize>,
    facts: Vec<Arc<FileFacts>>,
    /// Item and member records by name-token start, including exact identity
    /// for impl members that share an in-file qualified name.
    records: Vec<HashMap<u32, (String, String)>>,
    graph: Graph,
    config_limit: Option<ConfigLimit>,
    /// Whether a usable `Cargo.toml` declares a `[package]`.
    cargo_package: bool,
    impls: HashMap<DeclKey, Vec<ImplMember>>,
    /// Member names some `impl` block declares for a self type that could
    /// not be resolved: a member lookup by such a name is not provable.
    unplaced_members: HashMap<String, Vec<UnplacedMember>>,
    /// A potential dereference that cannot be narrowed to a receiver crate.
    unplaced_deref: bool,
    /// Trait methods available through an impl even when its body omits them.
    inherited_methods: HashMap<DeclKey, Vec<InheritedMember>>,
    /// A blanket or otherwise unplaced impl might introduce these trait items.
    unplaced_trait_members: HashMap<usize, Vec<InheritedMember>>,
    /// Standard trait impls can supply defaults whose API we do not index.
    standard_trait_impls: HashMap<(DeclKey, usize), Vec<StandardTraitImpl>>,
    unplaced_standard_trait_impls: HashMap<usize, HashSet<(&'static str, bool)>>,
    macros: HashSet<String>,
    sites: Mutex<HashMap<String, Arc<SiteSyntax>>>,
    /// Input source hashes: a use site with its input's bytes needs no
    /// overlay.
    hashes: Vec<String>,
    memo: Mutex<lookup::Memo>,
    text_uses: OnceLock<text_uses::TextUses>,
}

/// The facts of one source; empty when it does not parse.
fn source_facts(source: &str) -> Arc<FileFacts> {
    Arc::new(facts::parse(source).map(|tree| facts::extract(&tree, source, None)).unwrap_or_default())
}

/// The module graph of `inventory` over the sources at `paths`, whose facts
/// are `facts`, under its manifest and effective edition.
fn module_graph(
    inventory: &PackageInventory,
    (manifest, edition): &(CargoManifest, RustEdition),
    paths: &[&Path],
    facts: &[Arc<FileFacts>],
) -> Graph {
    let listed = inventory.files.iter().map(|file| &file.path)
        .chain(inventory.inaccessible.iter().map(|file| &file.path))
        .chain(&inventory.config.cargo_target_paths);
    crates::build(manifest, *edition, &inventory.scope.root, paths, facts, listed)
}

pub(crate) fn build(cx: &ResolverContext<'_>) -> Box<dyn PackageResolver> {
    let (manifest, config_limit) = match cx.config.cargo_manifest() {
        Ok(manifest) => (manifest, None),
        Err(limit) => (None, Some(limit)),
    };
    let facts: Vec<Arc<FileFacts>> = cx
        .files
        .par_iter()
        .map(|input| source_facts(input.source.source()))
        .collect();
    let records = cx
        .files
        .iter()
        .map(|input| {
            input
                .index
                .symbols
                .iter()
                .filter(|record| record.scope != SymbolScope::Local)
                .filter_map(|record| {
                    let start = record.source.name_span.as_ref()?.start_byte;
                    Some((start, (record.identity.qualified_name.clone(), record.id.0.clone())))
                })
                .collect()
        })
        .collect();
    let paths: Vec<PathBuf> = cx.files.iter().map(|input| input.path.to_path_buf()).collect();
    let path_refs: Vec<&Path> = paths.iter().map(PathBuf::as_path).collect();
    let graph = match &manifest {
        Some(manifest) => module_graph(cx.inventory, manifest, &path_refs, &facts),
        None => Graph::default(),
    };
    let cargo_package = manifest.as_ref().is_some_and(|(manifest, _)| manifest.package.is_some());
    let mut resolver = RustResolver {
        by_path: paths.iter().enumerate().map(|(at, path)| (path.clone(), at)).collect(),
        paths,
        facts,
        records,
        graph,
        config_limit,
        cargo_package,
        impls: HashMap::new(),
        unplaced_members: HashMap::new(),
        unplaced_deref: false,
        inherited_methods: HashMap::new(),
        unplaced_trait_members: HashMap::new(),
        standard_trait_impls: HashMap::new(),
        unplaced_standard_trait_impls: HashMap::new(),
        macros: HashSet::new(),
        sites: Mutex::new(HashMap::new()),
        hashes: cx.files.iter().map(|input| input.source.hash().to_string()).collect(),
        memo: Mutex::new(HashMap::new()),
        text_uses: OnceLock::new(),
    };
    if !resolver.graph.incomplete {
        resolver.index_members();
    }
    Box::new(resolver)
}

impl RustResolver {
    /// Indexes macros and impls that can belong to a selected crate.
    fn index_members(&mut self) {
        let writes_deref = |block: &facts::ImplFacts| block.trait_path.is_some()
            && block.members.iter().any(|member| matches!(member.name.as_str(), "deref" | "deref_mut"));
        let possibly_mounted = |file| self.graph.may_reach_unmounted
            || self.graph.at.contains_key(&(file, 0))
            || self.graph.ambiguous.contains(&file);
        for (_, facts) in self.facts.iter().enumerate().filter(|(file, _)| possibly_mounted(*file)) {
            for module in &facts.modules {
                for item in &module.items {
                    if item.kind == facts::ItemKind::Macro {
                        self.macros.insert(item.name.clone());
                    }
                }
            }
        }
        let mut placed: HashMap<(usize, u32), ImplOwners> = HashMap::new();
        let cx = lookup::Cx::new(None, Some(&self.memo));
        for module in 0..self.graph.mods.len() {
            let node = &self.graph.mods[module];
            let (file, local) = (node.file, node.local);
            for block in &self.facts[file].modules[local].impls {
                if block.members.is_empty() && block.trait_path.is_none() {
                    continue;
                }
                if block.unmodeled_scope {
                    if block.trait_path.is_some() {
                        self.graph.unmodeled_trait_crates.insert(node.krate);
                    }
                    continue;
                }
                let trait_binding = block.trait_path.as_ref().and_then(|path| {
                    let scope = SiteScope { facts: &self.facts[file], byte: block.start };
                    let cands = self.resolve_path(&cx, module, path, facts::TYPE, Some(&scope), 0);
                    Self::binding(&cands).ok().flatten().cloned()
                });
                if node.possible {
                    match trait_binding {
                        Some(Cand { res: Res::StandardTrait(name), .. }) => {
                            let indirect = matches!(block.self_type, facts::TypeOutline::Indirect);
                            self.unplaced_standard_trait_impls.entry(node.krate).or_default().insert((name, indirect));
                        }
                        _ if block.trait_path.is_some() => {
                            self.graph.unmodeled_trait_crates.insert(node.krate);
                        }
                        _ => {}
                    }
                    continue;
                }
                let resolve_type = |outline: &facts::TypeOutline, module, facts, byte| {
                    let facts::TypeOutline::Path(path) = outline else { return None };
                    let scope = SiteScope { facts, byte };
                    let cands = self.resolve_path(&cx, module, path, facts::TYPE, Some(&scope), 0);
                    Self::binding(&cands).ok().flatten().map(|candidate| candidate.res.clone())
                };
                let self_type = resolve_type(&block.self_type, module, &self.facts[file], block.start);
                let (placement, alias_owner, indirect) = match self_type {
                    Some(owner @ Res::Item { file, local, index, module }) => {
                        let item = self.item(file, local, index);
                        if let Some(alias) = &item.alias_type {
                            // An alias can establish its outer layer without
                            // establishing the inner type or its arguments.
                            let indirect = matches!(alias, facts::TypeOutline::Indirect)
                                || matches!(resolve_type(alias, module, &self.facts[file], item.name_start), Some(Res::StandardPointer(_)));
                            (None, true, indirect)
                        } else {
                            (item.kind.is_type().then_some(owner), false, false)
                        }
                    }
                    Some(Res::StandardPointer(_)) => (None, false, true),
                    _ => (None, false, matches!(block.self_type, facts::TypeOutline::Indirect)),
                };
                let mut site_cx = lookup::Cx::new(None, Some(&self.memo));
                site_cx.site = Some(&self.facts[file]);
                let arguments = placement.as_ref().map(|owner| {
                    Arc::new(block.generics.resolve(self, &site_cx, module, block.start, owner))
                });
                let placement = placement.and_then(|owner| match owner {
                    Res::Item { module, .. } => self.key(&owner).map(|key| (key, module)),
                    _ => None,
                });
                let owner = placement.map(|(key, _)| key);
                let modeled_unplaced = owner.is_none() && trait_binding.as_ref().is_some_and(|candidate| {
                    match candidate.res {
                        Res::StandardTrait(_) => true,
                        Res::Item { file, local, index, .. } => self.item(file, local, index).kind == facts::ItemKind::Trait,
                        _ => false,
                    }
                });
                if let Some(candidate) = &trait_binding {
                    match candidate.res {
                        Res::StandardTrait(trait_name) => {
                            if let Some((placement, arguments)) = placement.zip(arguments.as_ref()) {
                                self.standard_trait_impls.entry(placement).or_default()
                                    .push(StandardTraitImpl {
                                        name: trait_name, arguments: arguments.clone(), file, span: (block.start, block.end),
                                    });
                            } else {
                                self.unplaced_standard_trait_impls.entry(node.krate).or_default().insert((trait_name, indirect));
                                if !indirect {
                                    // The trait fallback checks methods in receiver order.
                                    // Retain authored static items for qualified lookup.
                                    for member in block.members.iter().filter(|member| member.receiver.is_none()) {
                                        self.unplaced_members.entry(member.name.clone()).or_default().push(UnplacedMember {
                                            receiver: None, indirect: false,
                                        });
                                    }
                                }
                            }
                        }
                        Res::Item { file, local, index, .. } if self.item(file, local, index).kind == facts::ItemKind::Trait => {
                            let members = match owner {
                                Some(owner) => self.inherited_methods.entry(owner).or_default(),
                                None => self.unplaced_trait_members.entry(node.krate).or_default(),
                            };
                            let item = &self.facts[file].modules[local].items[index];
                            members.extend(item.members.iter().filter(|member| {
                                owner.is_none() || !block.members.iter().any(|provided| provided.name == member.name && !provided.cfg)
                            }).map(|member| InheritedMember {
                                tr: candidate.res.clone(),
                                type_module: placement.map(|(_, module)| module),
                                indirect,
                                name: member.name.clone(),
                                receiver: member.receiver.clone(),
                                arguments: arguments.clone(),
                            }));
                        }
                        _ => {}
                    }
                }
                let slot = placed.entry((file, block.start)).or_default();
                if let Some(((owner, type_module), arguments)) = placement.zip(arguments) {
                    slot.sites.entry(owner).or_default().push(ImplSite { module, type_module, tr: trait_binding, arguments });
                } else {
                    slot.unmodeled |= !modeled_unplaced;
                    slot.unmodeled_may_be_nominal |= !modeled_unplaced && !indirect;
                    let may_deref = trait_binding.as_ref().is_none_or(|candidate| match candidate.res {
                        // The crate-scoped standard index covers a known alias.
                        // An unknown self type may hide a route to another crate.
                        Res::StandardTrait(name) => !alias_owner && matches!(name, "Deref" | "DerefMut"),
                        Res::Item { .. } => false,
                        _ => true,
                    });
                    if may_deref && writes_deref(block) {
                        self.unplaced_deref = true;
                    }
                }
            }
        }
        for facts_at in (0..self.facts.len()).filter(|&file| possibly_mounted(file)) {
            for module in &self.facts[facts_at].modules {
                for block in &module.impls {
                    let placement = placed.remove(&(facts_at, block.start));
                    let ambiguous = self.graph.ambiguous.contains(&facts_at);
                    if (placement.is_none() || ambiguous) && writes_deref(block) {
                        self.unplaced_deref = true;
                    }
                    let ImplOwners { sites, unmodeled, unmodeled_may_be_nominal } = placement
                        .unwrap_or_else(|| ImplOwners { unmodeled: true, unmodeled_may_be_nominal: true, ..ImplOwners::default() });
                    for (owner, sites) in sites {
                        let placement = Arc::new(ImplPlacement { is_trait: block.trait_path.is_some(), gate: block.gate, sites });
                        let entry = self.impls.entry(owner).or_default();
                        for member in &block.members {
                            entry.push(ImplMember {
                                file: facts_at,
                                name: member.name.clone(),
                                name_start: member.name_start,
                                return_type: member.type_text.clone(),
                                receiver: member.receiver.clone(),
                                gate: member.cfg.then_some((member.name_start, member.end)),
                                vis: member.vis.clone(),
                                placement: Arc::clone(&placement),
                            });
                        }
                    }
                    if unmodeled || ambiguous {
                        // The impl can be in a selected crate, but its self
                        // type or its authored module route is uncertain.
                        for member in &block.members {
                            self.unplaced_members.entry(member.name.clone()).or_default().push(UnplacedMember {
                                receiver: member.receiver.clone(), indirect: !ambiguous && !unmodeled_may_be_nominal,
                            });
                        }
                    }
                }
            }
        }
    }

    fn item(&self, file: usize, local: usize, index: usize) -> &facts::Item {
        &self.facts[file].modules[local].items[index]
    }

    /// An impl may be authored in the caller's crate or in the crate that
    /// declares the receiver, such as a binary's companion library.
    fn impl_crates(&self, caller: usize, owner: &Res) -> impl Iterator<Item = usize> {
        let caller = self.graph.mods[caller].krate;
        let owner = match *owner {
            Res::Item { module, .. } => Some(self.graph.mods[module].krate),
            _ => None,
        };
        std::iter::once(caller).chain(owner.filter(|&owner| owner != caller))
    }

    /// One binding in a single module context. Distinct mounts have distinct
    /// Rust identities even when their declarations share an authored ID.
    /// Prefer a route that can supply the binding in every configuration.
    fn binding(cands: &[Cand]) -> Result<Option<&Cand>, ResolutionLimit> {
        let Some(first) = cands.first() else { return Ok(None) };
        let distinct = cands.iter().skip(1).any(|cand| match (&first.res, &cand.res) {
            // Equal limits can name different declarations the resolver does
            // not index, such as a gated and a definite block-local type.
            (Res::Limit(left), Res::Limit(right)) => left != right || first.cfg || cand.cfg,
            (left, right) => left != right,
        });
        if distinct && cands.iter().any(|cand| cand.cfg) {
            return Err(ResolutionLimit::ConditionalDeclaration);
        }
        if let Some(limit) = cands.iter().find_map(|cand| match cand.res {
            Res::Limit(limit) => Some(limit),
            Res::OpaqueGlob => Some(ResolutionLimit::OutsideScope),
            _ => None,
        }) {
            return Err(limit);
        }
        if distinct {
            return Err(ResolutionLimit::AmbiguousBinding);
        }
        Ok(Some(cands.iter().find(|cand| !cand.cfg).unwrap_or(first)))
    }

    /// Standard trait candidates from authored impls, recognized derives,
    /// and library impls carried through written wrappers.
    fn standard_trait_may_supply_method(
        &self,
        cx: &lookup::Cx<'_>,
        site: (usize, Option<u32>),
        receiver: (&Res, &[Argument]),
        name: &str,
        lookup: MemberLookup<'_>,
        eligible_receiver: impl Fn(StandardReceiver<'_>) -> bool,
    ) -> bool {
        let (module, byte) = site;
        let (owner, arguments) = receiver;
        let may_supply = |trait_name: &'static str, unplaced: Option<bool>, implementation: Option<&StandardTraitImpl>| {
            let tr = Res::StandardTrait(trait_name);
            let selected = lookup.selected().filter(|member| *member.tr == tr);
            let generic = matches!(trait_name, "Extend" | "AsRef" | "AsMut" | "From" | "Into"
                | "TryFrom" | "TryInto" | "PartialEq" | "PartialOrd");
            let eligible = match unplaced {
                Some(indirect) => lookup.allows_unplaced(indirect, selected.is_some() && (!generic || indirect)),
                None => selected.is_none_or(|member| generic && implementation.is_none_or(|implementation| {
                    let (file, byte) = member.declaration;
                    implementation.file != file || !(implementation.span.0..implementation.span.1).contains(&byte)
                })),
            };
            let method = lookup::standard_trait_method(trait_name, name);
            let wrapped = |style| eligible_receiver(StandardReceiver::Wrapped { trait_name, style });
            // A selected override supplies an opaque trait method's
            // receiver shape without enumerating the trait's methods.
            let wrapper_possible = unplaced.is_none() && match &method {
                Some(Some(style)) => wrapped(Some(style)),
                None => selected.is_some() && wrapped(None),
                Some(None) => false,
            };
            (wrapper_possible || (eligible && method.as_ref().is_none_or(|receiver| {
                receiver.as_ref().is_some_and(|style| unplaced.is_some() || eligible_receiver(StandardReceiver::Nominal(style)))
            })))
                && self.trait_visibility(cx, module, byte, &tr).is_some()
        };
        let supplied = |trait_name: &'static str, unplaced, implementation| {
            may_supply(trait_name, unplaced, implementation)
                || (trait_name == "Clone" && may_supply("ToOwned", unplaced, implementation))
                || (trait_name == "Display" && may_supply("ToString", unplaced, implementation))
                || (trait_name == "Future" && may_supply("IntoFuture", unplaced, implementation))
        };
        // An unplaced impl may have a wrapper, reference, or generic self
        // type. Its exact candidate rank is unknown.
        let maybe_unplaced = self.impl_crates(module, owner)
            .filter_map(|krate| self.unplaced_standard_trait_impls.get(&krate)).flatten()
            .any(|&(trait_name, indirect)| supplied(trait_name, Some(indirect), None));
        let explicit = match *owner {
            Res::Item { module, .. } => self.key(owner).and_then(|key| self.standard_trait_impls.get(&(key, module)))
                .is_some_and(|traits| traits.iter().any(|implementation| {
                    implementation.arguments.applicability(arguments) != Applicability::Disjoint
                        && supplied(implementation.name, None, Some(implementation))
                })),
            _ => false,
        };
        let derived = ["Clone", "PartialEq", "PartialOrd", "Ord"].into_iter()
            .any(|tr| self.derived_trait(owner, |name| name == tr) && supplied(tr, None, None));
        maybe_unplaced || explicit || derived
    }

    fn derived_trait(&self, owner: &Res, names: impl Fn(&str) -> bool) -> bool {
        let Res::Item { file, local, index, .. } = *owner else { return false };
        self.item(file, local, index).derives.iter().any(|derive| {
            derive.rsplit("::").next().is_some_and(&names)
        })
    }

    /// The authored declaration identity used by reports.
    fn key(&self, res: &Res) -> Option<DeclKey> {
        match res {
            Res::Item { file, local, index, .. } => Some((*file, self.item(*file, *local, *index).name_start)),
            Res::Variant { file, local, index, variant, .. } => {
                Some((*file, self.item(*file, *local, *index).members[*variant].name_start))
            }
            Res::Assoc { file, name_start, .. } | Res::Field { file, name_start } => Some((*file, *name_start)),
            Res::Module(module) => {
                Some(self.graph.mods[*module].decl.unwrap_or((usize::MAX, self.graph.root_of(*module) as u32)))
            }
            Res::Extern(_) | Res::Unbound | Res::StandardModule(_) | Res::StandardPointer(_) | Res::StandardTrait(_)
            | Res::StandardVariant | Res::OpaqueGlob | Res::Limit(_) => None,
        }
    }

    /// Outside candidates limit a proof of absence as well as a proof of a
    /// package target. Only an empty route can enter historical settlement.
    fn conclude(&self, cands: Vec<Cand>) -> Lookup {
        match Self::binding(&cands) {
            Ok(None) | Ok(Some(Cand { res: Res::Unbound, .. })) => Lookup::Missing,
            Ok(Some(Cand { res: Res::Extern(trail), route, .. })) => {
                note_extern(trail, route);
                Lookup::Outside
            }
            Ok(Some(Cand { res: Res::StandardModule(_) | Res::StandardPointer(_)
                | Res::StandardTrait(_) | Res::StandardVariant, .. })) => Lookup::Outside,
            Ok(Some(one)) => match self.target(&one.res) {
                Some(target) => {
                    if let Some(module) = self.endpoint_module(&one.res) {
                        note_endpoint(&target, module);
                    }
                    Lookup::Unique { target, route: one.route.clone() }
                }
                None => Lookup::Limited(ResolutionLimit::UnsupportedForm),
            },
            Err(limit) => Lookup::Limited(limit),
        }
    }

    fn target(&self, res: &Res) -> Option<Target> {
        let (file, start) = self.key(res)?;
        let (qualified_name, id) = self.records.get(file)?.get(&start)?.clone();
        Some(Target { path: self.paths[file].clone(), qualified_name, id: Some(id) })
    }

    /// The parse and facts of `site`'s source.
    fn site_syntax(&self, site: &UseSite<'_>) -> Option<Arc<SiteSyntax>> {
        let hash = site.source.hash();
        if let Some(found) = self.sites.lock().ok()?.get(hash) {
            return Some(found.clone());
        }
        let source = site.source.source();
        let tree = facts::parse(source)?;
        let mut macro_scopes = crate::analysis::rust_macro::ArgumentScopes::default();
        let facts = facts::extract(&tree, source, Some(&mut macro_scopes));
        let syntax = Arc::new(SiteSyntax { tree, facts, macro_scopes, local_impl_owners: OnceLock::new() });
        self.sites.lock().ok()?.insert(hash.to_string(), syntax.clone());
        Some(syntax)
    }

    /// The lookup context of a use site in input `file`: the shared memo when
    /// the site holds its input's bytes, else an overlay of its own facts.
    fn site_cx<'a>(&'a self, file: usize, site: &UseSite<'_>, facts: &'a FileFacts) -> lookup::Cx<'a> {
        let mut cx = if self.hashes[file] == site.source.hash() {
            lookup::Cx::new(None, Some(&self.memo))
        } else {
            lookup::Cx::new(Some((file, facts)), None)
        };
        cx.site = Some(facts);
        cx
    }

    /// The module nodes containing `byte`, one per authored route into
    /// the file in each selected crate.
    fn positions(&self, file: usize, facts: &FileFacts, byte: u32) -> Result<Vec<usize>, ResolutionLimit> {
        if self.graph.incomplete || self.graph.ambiguous.contains(&file) {
            return Err(ResolutionLimit::AmbiguousModuleRoute);
        }
        let inline = &facts.modules[facts.module_at(byte)].inline;
        let roots = self.graph.at.get(&(file, 0)).cloned().unwrap_or_default();
        if roots.is_empty() {
            return Err(if self.graph.ambiguous_roots.contains(&file) {
                ResolutionLimit::AmbiguousModuleRoute
            } else {
                ResolutionLimit::ModuleNotInTree
            });
        }
        let mut found = Vec::new();
        for root in roots {
            let mut module = root;
            for name in inline {
                let children = self.graph.mods[module].children.get(name).map(Vec::as_slice).unwrap_or_default();
                match children {
                    [(crates::Child::Mod(child), _, _)] => module = *child,
                    [(crates::Child::Limit(limit), _, _)] => return Err(*limit),
                    [] => return Err(ResolutionLimit::ModuleNotInTree),
                    _ => return Err(ResolutionLimit::ConditionalDeclaration),
                }
            }
            found.push(module);
        }
        Ok(found)
    }

    /// [`conclude`](Self::conclude) for field candidates of `owner`: a
    /// field's placement is its struct's module.
    fn conclude_field(&self, cands: Vec<Cand>, owner: &Res) -> Lookup {
        let lookup = self.conclude(cands);
        if let (Lookup::Unique { target, .. }, Res::Item { module, .. }) = (&lookup, owner) {
            note_endpoint(target, *module);
        }
        lookup
    }

    /// Runs `at` in every module position of `byte` and keeps an answer
    /// only when all agree. Inside [`scoped`], also resolves every definite
    /// module context of the site, even where the positions disagree or
    /// the file has another, limited route, and records each context's
    /// proven endpoint, that nothing binds there, or that its own answer
    /// decides nothing. `facts` may be another checkout of the input (a
    /// current use asked of the base), so its contexts are the input's
    /// module on the same authored [route](facts::FileFacts::inline_route),
    /// never the one at the same index.
    fn across(&self, file: usize, facts: &FileFacts, byte: u32, at: impl Fn(usize) -> Lookup) -> Lookup {
        let Some(mut contexts) = SCOPED.with(|scoped| scoped.borrow_mut().take()) else {
            return self.across_positions(file, facts, byte, at);
        };
        let local = self.facts[file].module_by_route(&facts.inline_route(facts.module_at(byte)));
        let modules = match local {
            Some(local) if !self.graph.incomplete => self.graph.at.get(&(file, local)).cloned().unwrap_or_default(),
            _ => Vec::new(),
        };
        let answers: HashMap<usize, (Lookup, Option<(Target, usize)>)> =
            modules.iter().map(|&module| (module, capturing_endpoint(|| at(module)))).collect();
        let lookup = self.across_positions(file, facts, byte, |module| match answers.get(&module) {
            Some((answer, _)) => answer.clone(),
            None => at(module),
        });
        contexts.extend(modules.iter().map(|module| {
            let (answer, endpoint) = &answers[module];
            let decided = match answer {
                Lookup::Missing => ContextAnswer::Missing,
                Lookup::Local | Lookup::Outside => ContextAnswer::Other,
                _ if endpoint.is_some() => ContextAnswer::Other,
                _ => ContextAnswer::Undecided,
            };
            (*module, endpoint.clone(), decided)
        }));
        SCOPED.with(|scoped| *scoped.borrow_mut() = Some(contexts));
        lookup
    }

    fn across_positions(&self, file: usize, facts: &FileFacts, byte: u32, at: impl Fn(usize) -> Lookup) -> Lookup {
        let positions = match self.positions(file, facts, byte) {
            Ok(positions) => positions,
            Err(limit) => return Lookup::Limited(limit),
        };
        let mut answers = positions.iter().copied().map(at);
        let Some(first) = answers.next() else { return Lookup::Limited(ResolutionLimit::ModuleNotInTree) };
        if positions.len() == 1 {
            return first;
        }
        let ambiguous = Lookup::Limited(ResolutionLimit::AmbiguousModuleRoute);
        let definite = |answer: &Lookup| matches!(answer, Lookup::Unique { .. } | Lookup::Missing | Lookup::Local);
        let mut routes = Vec::new();
        let mut competitors = BTreeSet::new();
        let mut unanimous = true;
        for answer in answers {
            match (&first, answer) {
                (Lookup::Unique { target, .. }, Lookup::Unique { target: other, route }) if *target == other => {
                    if !routes.contains(&route) {
                        routes.push(route);
                    }
                }
                (first, answer) if *first == answer => {}
                (first, answer) if definite(first) && definite(&answer) => {
                    unanimous = false;
                    if let Lookup::Unique { target, .. } = answer {
                        competitors.insert(target);
                    }
                }
                _ => return ambiguous,
            }
        }
        if !unanimous {
            if let Lookup::Unique { target, .. } = first {
                competitors.insert(target);
            }
            return Lookup::CompetingModuleTargets(competitors);
        }
        let Lookup::Unique { target, route } = first else { return first };
        if !routes.contains(&route) {
            routes.push(route);
        }
        routes.sort_unstable_by(|left, right| route_order(left, right));
        let mut context_files = BTreeSet::new();
        for position in positions {
            let mut next = Some(position);
            while let Some(module) = next {
                let node = &self.graph.mods[module];
                context_files.insert(&self.paths[node.file]);
                next = node.parent;
            }
        }
        Lookup::AgreedModuleTarget { target, routes, context_files: context_files.into_iter().cloned().collect() }
    }
}

/// A module context of a scoped lookup, the declaration and module it
/// proved there, and what its own answer decided.
pub(super) type ScopedContext = (usize, Option<(Target, usize)>, ContextAnswer);

/// What one module context's own lookup decided.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ContextAnswer {
    /// Nothing binds the use there.
    Missing,
    /// No answer: limited, or a declaration with no placed module.
    Undecided,
    /// A placed declaration, a local or an outside binding.
    Other,
}

thread_local! {
    /// The contexts of the running [`scoped`] lookup.
    static SCOPED: RefCell<Option<Vec<ScopedContext>>> = const { RefCell::new(None) };
    /// The last endpoint a [`capturing_endpoint`] lookup concluded.
    static ENDPOINT: RefCell<Option<Option<(Target, usize)>>> = const { RefCell::new(None) };
    /// The outside trails a [`capturing_extern`] lookup concluded.
    static EXTERN: RefCell<Option<Vec<ExternConclusion>>> = const { RefCell::new(None) };
}

/// An outside conclusion: its trail and the route that reached it.
type ExternConclusion = (ExternTrail, Vec<RouteStep>);

fn note_extern(trail: &ExternTrail, route: &[RouteStep]) {
    EXTERN.with(|slot| {
        if let Some(found) = slot.borrow_mut().as_mut() {
            found.push((trail.clone(), route.to_vec()));
        }
    });
}

/// `lookup`'s answer and, when it is [`Lookup::Outside`] and every outside
/// conclusion on the way named one crate path, that path and the route of
/// the first conclusion. Lookups run on the calling thread.
fn capturing_extern(lookup: impl FnOnce() -> Lookup) -> (Lookup, Option<(ExternPath, Vec<RouteStep>)>) {
    let outer = EXTERN.with(|slot| slot.borrow_mut().replace(Vec::new()));
    let answer = lookup();
    let found = EXTERN.with(|slot| std::mem::replace(&mut *slot.borrow_mut(), outer)).unwrap_or_default();
    if answer != Lookup::Outside {
        return (answer, None);
    }
    // Several module contexts (or a nested conclusion) may each name a
    // path; only one agreed path is followed.
    let mut paths = found.iter().map(|(trail, _)| trail.0.as_deref());
    let path = match paths.next() {
        Some(Some(first)) if paths.all(|other| other == Some(first)) => Some((first.clone(), found[0].1.clone())),
        _ => None,
    };
    (answer, path)
}

/// Runs `lookup` and returns the module contexts its outermost
/// [`RustResolver::across`] resolved.
fn scoped(lookup: impl FnOnce() -> Lookup) -> (Lookup, Vec<ScopedContext>) {
    let outer = SCOPED.with(|scoped| scoped.borrow_mut().replace(Vec::new()));
    let answer = lookup();
    let contexts = SCOPED.with(|scoped| std::mem::replace(&mut *scoped.borrow_mut(), outer)).unwrap_or_default();
    (answer, contexts)
}

/// `lookup`'s answer and, when it is unique, the module of the declaration
/// it concluded.
fn capturing_endpoint(lookup: impl FnOnce() -> Lookup) -> (Lookup, Option<(Target, usize)>) {
    let outer = ENDPOINT.with(|slot| slot.borrow_mut().replace(None));
    let answer = lookup();
    let found = ENDPOINT.with(|slot| std::mem::replace(&mut *slot.borrow_mut(), outer)).flatten();
    // A nested conclusion may have been overwritten by a later answer that
    // did not conclude; only an endpoint naming the answer counts.
    let endpoint = match (&answer, found) {
        (Lookup::Unique { target, .. }, Some((found, module))) if *target == found => Some((found, module)),
        _ => None,
    };
    (answer, endpoint)
}

fn note_endpoint(target: &Target, module: usize) {
    ENDPOINT.with(|slot| {
        if let Some(slot) = slot.borrow_mut().as_mut() {
            *slot = Some((target.clone(), module));
        }
    });
}

/// Use stable evidence when several contexts reach the same declaration.
fn route_order(left: &[RouteStep], right: &[RouteStep]) -> std::cmp::Ordering {
    fn key(step: &RouteStep) -> (&Path, u32, u32, super::resolver::RouteKind) {
        (&step.path, step.span.start_byte, step.span.end_byte, step.kind)
    }
    left.iter().map(key).cmp(right.iter().map(key))
}

/// A relation target's written path without generic arguments
/// (`geo::Shape` in `geo::Shape<u8>`).
fn relation_segments(target: &SymbolRef) -> Vec<String> {
    let written = target.name.split('<').next().unwrap_or_default().trim();
    written.split("::").map(|part| part.trim().to_string()).collect()
}

impl PackageResolver for RustResolver {
    fn as_rust(&self) -> Option<&RustResolver> {
        Some(self)
    }

    fn resolve(&self, site: &UseSite<'_>, occurrence: &Occurrence) -> Lookup {
        if self.config_limit.is_some() {
            return Lookup::Limited(ResolutionLimit::UnsupportedConfig);
        }
        let Some(&file) = self.by_path.get(site.path) else { return Lookup::Limited(ResolutionLimit::ModuleNotInTree) };
        let Some(syntax) = self.site_syntax(site) else { return Lookup::Limited(ResolutionLimit::UnsupportedForm) };
        let source = site.source.source();
        let span = &occurrence.span;
        let Some(node) = syntax
            .tree
            .root_node()
            .descendant_for_byte_range(span.start_byte as usize, span.end_byte as usize)
            .filter(|node| node.start_byte() == span.start_byte as usize && node.end_byte() == span.end_byte as usize)
        else {
            return Lookup::Limited(ResolutionLimit::UnsupportedForm);
        };
        if occurrence.field_use.is_some() {
            return self.resolve_field(file, site, &syntax, source, node);
        }
        if syntax.macro_scopes.possibly_shadowed(node, source) {
            return Lookup::Limited(ResolutionLimit::UnmodeledScopeRule);
        }
        let form = members::written_form(node, source);
        let cx = self.site_cx(file, site, &syntax.facts);
        self.across(file, &syntax.facts, span.start_byte, |module| self.resolve_form(&cx, module, &syntax, source, node, &form))
    }

    fn resolve_capturing(&self, site: &UseSite<'_>, lookup: &mut dyn FnMut() -> Lookup) -> LookupResult {
        let (lookup, contexts) = scoped(lookup);
        self.scoped_result(self.by_path.get(site.path).copied(), lookup, contexts)
    }

    fn test_placements(&self, site: &UseSite<'_>, record: &SymbolRecord) -> Vec<TestPlacementFact> {
        self.rust_test_placements(site, record)
    }

    fn may_be_rewritten(&self, site: &UseSite<'_>, byte: u32) -> bool {
        self.rust_may_be_rewritten(site, byte)
    }

    fn text_use(&self, declaration: &super::ReferenceSeed) -> Option<TextUseSite> {
        self.rust_text_use(declaration)
    }

    fn list_tests(&self, site: &UseSite<'_>) -> Vec<ListedTest> {
        self.rust_list_tests(site)
    }

    fn placement_identity(&self, key: PlacementKey) -> Option<PlacementIdentity> {
        Some(self.rust_placement_identity(key))
    }

    fn placement_test_gated(&self, key: PlacementKey) -> bool {
        self.rust_placement_test_gated(key)
    }

    fn may_ship_unproven(&self, site: &UseSite<'_>) -> bool {
        self.rust_may_ship_unproven(site)
    }

    fn site_placements(&self, site: &UseSite<'_>, byte: u32) -> (Vec<PlacementKey>, Vec<UnresolvedContext>) {
        self.rust_site_placements(site, byte)
    }

    fn lexical_pairs(
        &self, site: &UseSite<'_>, use_byte: u32, decl_byte: u32,
    ) -> (Vec<(PlacementKey, PlacementKey)>, Vec<UnresolvedContext>) {
        self.rust_lexical_pairs(site, use_byte, decl_byte)
    }

    fn same_file_route(&self, left: PlacementKey, right: PlacementKey) -> bool {
        self.rust_same_file_route(left, right)
    }

    fn name_only_compatible(&self, using: PlacementKey, endpoint: PlacementKey) -> bool {
        self.rust_name_only_compatible(using, endpoint)
    }

    fn in_import(&self, site: &UseSite<'_>, byte: u32) -> bool {
        self.site_syntax(site).is_some_and(|syntax| {
            let mut node = syntax.tree.root_node().descendant_for_byte_range(byte as usize, byte as usize);
            while let Some(at) = node {
                if at.kind() == "use_declaration" {
                    return true;
                }
                node = at.parent();
            }
            false
        })
    }

    fn used_implicitly(&self, site: &UseSite<'_>, byte: u32) -> bool {
        self.rust_used_implicitly(site, byte)
    }

    fn resolve_relation(&self, site: &UseSite<'_>, record: &SymbolRecord, target: &SymbolRef) -> Lookup {
        self.resolve_impl_path(site, record.source.declaration_span.start_byte, &relation_segments(target))
    }

    fn impl_clauses(&self, site: &UseSite<'_>) -> &[ImplClause] {
        self.by_path.get(site.path).map_or(&[], |&file| &self.facts[file].impl_clauses)
    }

    fn resolve_impl_path(&self, site: &UseSite<'_>, byte: u32, path: &[String]) -> Lookup {
        if self.config_limit.is_some() {
            return Lookup::Limited(ResolutionLimit::UnsupportedConfig);
        }
        let Some(&file) = self.by_path.get(site.path) else { return Lookup::Limited(ResolutionLimit::ModuleNotInTree) };
        if !path.iter().all(|segment| segment.is_empty() || facts::is_identifier(segment)) {
            return Lookup::Limited(ResolutionLimit::UnsupportedForm);
        }
        let syntax;
        let facts = if self.hashes[file] == site.source.hash() {
            self.facts[file].as_ref()
        } else {
            let Some(overlay) = self.site_syntax(site) else { return Lookup::Limited(ResolutionLimit::UnsupportedForm) };
            syntax = overlay;
            &syntax.facts
        };
        let cx = self.site_cx(file, site, facts);
        self.across(file, facts, byte, |module| {
            let scope = SiteScope { facts, byte };
            self.conclude(self.resolve_path(&cx, module, path, facts::TYPE, Some(&scope), 0))
        })
    }

    fn local_impl_owner(&self, site: &UseSite<'_>, self_name: u32) -> Option<u32> {
        let syntax = self.site_syntax(site)?;
        let owners = syntax.local_impl_owners.get_or_init(|| {
            crate::file::parents::with_parent_index(&syntax.tree, || {
                crate::file::tree_file::rust_local_impl_owners(
                    syntax.tree.root_node(), site.source.source(), &site.index.symbols,
                )
            })
        });
        owners.get(&self_name).copied()
    }

    fn config_limits(&self) -> Vec<ConfigLimit> {
        self.config_limit.iter().cloned().collect()
    }

    fn exposed_names(&self, target: &Target) -> Vec<String> {
        if self.graph.incomplete {
            return Vec::new();
        }
        let cx = lookup::Cx::new(None, Some(&self.memo));
        let mut names: Vec<String> = Vec::new();
        for module in 0..self.graph.mods.len() {
            let node = &self.graph.mods[module];
            if node.possible {
                continue;
            }
            for entry in &self.facts[node.file].modules[node.local].uses {
                let facts::UseKind::Named { name } = &entry.kind else { continue };
                if entry.block.is_some() || entry.path.last() == Some(name) || names.contains(name) {
                    continue;
                }
                let cands = self.import_endpoint(&cx, module, entry, None, 0);
                if let Lookup::Unique { target: found, .. } = self.conclude(cands)
                    && found == *target
                {
                    names.push(name.clone());
                }
            }
        }
        names
    }
}
