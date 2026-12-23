//! Rust references across the packages of one checkout side.
//!
//! The package resolver stops where a written path enters another crate;
//! it keeps that path ([`ExternPath`]). Here the path's crate root, read as
//! the consumer's extern crate name, is matched against the consumer
//! manifest's [`DependencyEdge`]s for the use's Cargo target kind, and the
//! rest of the path is resolved below the provider's library as another
//! crate sees it (`pub` items and `pub use` re-exports only). A re-export
//! of a third package's item repeats that step, bounded by the
//! (manifest, path) pairs already visited. Only an unconditional edge
//! proves a binding: an optional or target-conditional edge, a resolver
//! limit, or a use whose method receiver is not written is a name-only
//! lead. A package with no edge towards the provider is never searched, so
//! a shared spelling alone proves nothing.
//!
//! A removed declaration is traced as in a single package: a current use
//! is dangling when nothing in the current provider binds its path and the
//! base side's edges and provider bound it to the removed declaration.
//!
//! A changed *export* is traced by the path consumers write, not by a
//! declaration: a current use belongs to it when the base side's edges and
//! providers led that use through the exported path. It dangles when the
//! path binds nothing now, and not when the path was redirected.
//! User contract: `tree-hugger/docs/blast-radius.md`.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};

use serde::Serialize;

use super::dependencies::{DependencyEdge, DependencyEdges, EdgeLimitKind, EdgeLimitation, crate_spelling};
use super::facts::UseKind;
use super::lookup::Cx;
use super::{ExternPath, RustResolver, capturing_extern};
use crate::analysis::name_identity;
use crate::change::CachePolicy;
use crate::file::query::{Capability, SymbolQuery};
use crate::package::manifest::{CargoDependencyKind, CargoTargetKind};
use crate::package::references::inventory::{InventoryFile, PackageInventory};
use crate::package::references::resolver::{Lookup, ResolutionLimit, ResolverFamily, RouteStep, Target, UseSite};
use crate::package::references::search::{Side, in_file_name};
use crate::package::references::{Dependent, DependentOwner, EvidenceKind, EvidenceSite, ReferenceSeed, Tier};
use crate::shared::{FileSymbolIndex, Occurrence, OccurrenceKind, ProgrammingLanguage, SymbolId, SymbolRecord, SymbolScope, SymbolKindV2, TextSpan, VisibilityLevel};

/// Package hops one route may cross before it is given up.
const MAX_HOPS: usize = 16;

/// The packages and edges of one checkout side.
#[derive(Clone, Copy)]
pub(crate) struct WorkspaceSide<'a> {
    /// Captured packages, each identified by its `scope.manifest`; one
    /// without a manifest is ignored.
    pub packages: &'a [&'a PackageInventory],
    pub edges: &'a DependencyEdges,
}

/// A changed declaration of a provider package.
#[derive(Debug, Clone)]
pub(crate) struct CrossPackageSeed {
    /// The provider's manifest.
    pub provider: PathBuf,
    /// `seed.id` is `None` for a removed declaration, which is looked up on
    /// the base side.
    pub seed: ReferenceSeed,
    /// The removed declaration's base ID, when known.
    pub base_id: Option<SymbolId>,
    /// The exported path below the provider's library whose base binding no
    /// longer holds, when that is what is traced: `seed` then only names it
    /// (`seed.name` is the path's last segment) and `seed.id` is `None`.
    pub export: Option<Vec<String>>,
}

/// One cross-package search.
#[derive(Clone, Copy)]
pub(crate) struct CrossPackageRequest<'a> {
    pub current: WorkspaceSide<'a>,
    /// The pinned base side; without it a removed seed finds nothing.
    pub base: Option<WorkspaceSide<'a>>,
    pub seeds: &'a [CrossPackageSeed],
    pub cache: CachePolicy<'a>,
}

/// One package boundary a witness crossed: the consumer's dependency
/// declaration and the provider's own route below its library root.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct PackageHop {
    pub consumer: PathBuf,
    /// The extern crate name the consumer wrote.
    pub alias: String,
    pub provider: PathBuf,
    pub dependency: CargoDependencyKind,
    /// The dependency declaration in the consumer's manifest.
    pub pointer: String,
    /// The path followed below the provider's library.
    pub path: Vec<String>,
    /// The `pub use` and module steps followed inside the provider.
    pub route: Vec<RouteStep>,
}

/// How one evidence site of a [`CrossDependent`] reached the seed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Witness {
    /// The evidence site's span.
    pub span: TextSpan,
    /// The package hops in order, consumer first. The site's own
    /// [`EvidenceSite::route`] is the consumer's route followed by every
    /// hop's route.
    pub hops: Vec<PackageHop>,
    /// The edge condition that kept a reached site a lead.
    pub edge_limit: Option<EdgeLimitKind>,
}

/// A dependent in another package than the seed's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CrossDependent {
    /// The consumer package's manifest.
    pub consumer: PathBuf,
    /// Always at distance 1: a consumer's own dependents are found by
    /// searching it as a package.
    pub dependent: Dependent,
    /// One per evidence site, in the same order.
    pub witnesses: Vec<Witness>,
}

/// A known gap in one seed's cross-package search.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum CrossLimit {
    /// A dependency setting no edge proves through: a conditional edge to
    /// the provider, a source override, an unresolvable declaration, or a
    /// registry or Git dependency on the provider's package name.
    Edge(EdgeLimitation),
    /// A package (by manifest) with a source that could not be read,
    /// analyzed, or parsed cleanly: none of its uses is proven.
    IncompleteSources(PathBuf),
    /// The seed's provider (or a hop's) is not among the side's packages.
    ProviderNotCaptured(PathBuf),
}

/// What [`cross_package_references`] found for one seed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct CrossSeedDependents {
    /// By consumer manifest, path, span and owner.
    pub dependents: Vec<CrossDependent>,
    pub limits: Vec<CrossLimit>,
}

/// The cross-package dependents of each seed, in request order.
pub(crate) fn cross_package_references(request: &CrossPackageRequest<'_>) -> Vec<CrossSeedDependents> {
    let current_providers = request.seeds.iter().filter(|seed| seed.seed.id.is_some()).map(|seed| seed.provider.clone());
    let removed: Vec<PathBuf> = request.seeds.iter().filter(|seed| seed.seed.id.is_none()).map(|seed| seed.provider.clone()).collect();
    let mut wanted = closure(request.current.edges, current_providers.chain(removed.iter().cloned()));
    let base = request.base.filter(|_| !removed.is_empty()).map(|base| {
        let wanted_base = closure(base.edges, removed.iter().cloned());
        wanted.extend(wanted_base.iter().cloned());
        World::build(base, request.cache, &wanted_base)
    });
    let current = World::build(request.current, request.cache, &wanted);
    let mut analyses = Analyses::new(request.cache);
    request.seeds.iter().map(|seed| search_seed(&current, base.as_ref(), seed, &mut analyses)).collect()
}

/// Every manifest that depends on one of `providers`, directly or through
/// other packages, by any edge, and the providers themselves.
fn closure(edges: &DependencyEdges, providers: impl Iterator<Item = PathBuf>) -> BTreeSet<PathBuf> {
    let mut reverse: BTreeMap<&Path, Vec<&Path>> = BTreeMap::new();
    for (consumer, list) in &edges.edges {
        for edge in list {
            reverse.entry(edge.provider.as_path()).or_default().push(consumer.as_path());
        }
    }
    let mut found: BTreeSet<PathBuf> = providers.collect();
    let mut pending: Vec<PathBuf> = found.iter().cloned().collect();
    while let Some(next) = pending.pop() {
        for consumer in reverse.get(next.as_path()).into_iter().flatten() {
            if found.insert(consumer.to_path_buf()) {
                pending.push(consumer.to_path_buf());
            }
        }
    }
    found
}

struct Package<'a> {
    inventory: &'a PackageInventory,
    side: Side<'a>,
    /// Every Rust source was read, analyzed and parsed without recovery.
    clean: bool,
}

impl Package<'_> {
    fn resolver(&self) -> Option<&RustResolver> {
        self.side.resolver(ProgrammingLanguage::Rust).and_then(|resolver| resolver.as_rust())
    }
}

struct World<'a> {
    packages: BTreeMap<PathBuf, Package<'a>>,
    edges: &'a DependencyEdges,
}

/// Where a crate path written in a consumer leads.
enum Followed {
    Target(Target),
    /// The provider binds nothing at the path.
    Missing,
    /// The path's root is no dependency of the use's target kind.
    NotDependency,
    Limited(ResolutionLimit),
}

/// One crate path followed from a consumer.
struct Trail {
    end: Followed,
    /// The boundaries crossed before `end`, the one that bound the target or
    /// re-exported another package's item included.
    hops: Vec<PackageHop>,
    condition: Option<EdgeLimitKind>,
    /// Every package on the way was read and parsed cleanly.
    clean: bool,
}

impl Trail {
    fn crosses(&self, provider: &Path, export: &[String]) -> bool {
        self.hops.iter().any(|hop| hop.provider == provider && hop.path == export)
    }
}

impl<'a> World<'a> {
    fn build(side: WorkspaceSide<'a>, cache: CachePolicy<'a>, wanted: &BTreeSet<PathBuf>) -> Self {
        let families = BTreeSet::from([ResolverFamily::Rust]);
        let packages = side
            .packages
            .iter()
            .filter_map(|inventory| Some((inventory.scope.manifest.clone()?, *inventory)))
            .filter(|(manifest, _)| wanted.contains(manifest))
            .map(|(manifest, inventory)| {
                let built = Side::build(inventory, cache, &families);
                let unread = inventory.inaccessible.iter().any(|file| {
                    ProgrammingLanguage::from_path(&file.path).is_none_or(|language| language == ProgrammingLanguage::Rust)
                });
                let clean = built.damaged.is_empty() && built.failed.is_empty() && !unread;
                (manifest, Package { inventory, side: built, clean })
            })
            .collect();
        Self { packages, edges: side.edges }
    }

    /// Follows `path`, written in a crate of `consumer` that may use the
    /// dependency `kinds`, through provider libraries to a declaration.
    fn follow(&self, consumer: &Path, kinds: &[CargoDependencyKind], path: ExternPath) -> Trail {
        let mut trail = Trail {
            end: Followed::NotDependency,
            hops: Vec::new(),
            condition: None,
            clean: self.packages.get(consumer).is_some_and(|package| package.clean),
        };
        trail.end = self.follow_into(consumer, kinds, path, &mut trail);
        trail
    }

    fn follow_into(&self, consumer: &Path, kinds: &[CargoDependencyKind], path: ExternPath, trail: &mut Trail) -> Followed {
        let mut consumer = consumer.to_path_buf();
        let mut kinds = kinds.to_vec();
        let mut path = path;
        let mut visited = BTreeSet::new();
        loop {
            if trail.hops.len() >= MAX_HOPS || !visited.insert((consumer.clone(), path.clone())) {
                return Followed::Limited(ResolutionLimit::UnsupportedForm);
            }
            let matching: Vec<&DependencyEdge> = self
                .edges
                .edges
                .get(&consumer)
                .into_iter()
                .flatten()
                .filter(|edge| edge.alias == path.root && kinds.contains(&edge.kind))
                .collect();
            if matching.is_empty() {
                let unresolved = self.edges.limitations.iter().any(|limit| {
                    limit.manifest == consumer
                        && limit.kind == EdgeLimitKind::MissingWorkspaceEntry
                        && limit.package.as_deref().is_some_and(|package| crate_spelling(package) == path.root)
                });
                return if unresolved {
                    trail.condition = Some(EdgeLimitKind::MissingWorkspaceEntry);
                    Followed::Limited(ResolutionLimit::UnsupportedConfig)
                } else {
                    Followed::NotDependency
                };
            }
            let providers: BTreeSet<&Path> = matching.iter().map(|edge| edge.provider.as_path()).collect();
            let edge = matching.iter().find(|edge| edge.condition().is_none()).unwrap_or(&matching[0]);
            trail.condition = trail.condition.or(edge.condition());
            if providers.len() > 1 {
                return Followed::Limited(ResolutionLimit::AmbiguousBinding);
            }
            let Some(provider) = self.packages.get(&edge.provider) else {
                return Followed::Limited(ResolutionLimit::OutsideScope);
            };
            trail.clean &= provider.clean;
            let Some(resolver) = provider.resolver() else {
                return Followed::Limited(ResolutionLimit::UnsupportedConfig);
            };
            let (lookup, next) = resolver.resolve_exported(&path.segments);
            let mut hop = PackageHop {
                consumer: consumer.clone(),
                alias: edge.alias.clone(),
                provider: edge.provider.clone(),
                dependency: edge.kind,
                pointer: edge.pointer.clone(),
                path: path.segments.clone(),
                route: Vec::new(),
            };
            match (lookup, next) {
                (Lookup::Unique { target, route }, _) => {
                    hop.route = route;
                    trail.hops.push(hop);
                    return Followed::Target(target);
                }
                (Lookup::Outside, Some((next, route))) => {
                    hop.route = route;
                    trail.hops.push(hop);
                    consumer = edge.provider.clone();
                    // A library's re-export is compiled in its library crate.
                    kinds = vec![CargoDependencyKind::Normal];
                    path = next;
                }
                (Lookup::Missing | Lookup::Local, _) => return Followed::Missing,
                (Lookup::Limited(limit), _) => return Followed::Limited(limit),
                (Lookup::Outside, None) => return Followed::Limited(ResolutionLimit::OutsideScope),
                (Lookup::AgreedModuleTarget { .. } | Lookup::CompetingModuleTargets(_), _) => {
                    return Followed::Limited(ResolutionLimit::AmbiguousModuleRoute);
                }
            }
        }
    }
}

/// Full analyses (occurrences included) of consumer files, once each.
struct Analyses<'a> {
    cache: CachePolicy<'a>,
    done: HashMap<PathBuf, Option<FileSymbolIndex>>,
}

impl<'a> Analyses<'a> {
    fn new(cache: CachePolicy<'a>) -> Self {
        Self { cache, done: HashMap::new() }
    }

    /// `None` when the file could not be analyzed.
    fn get(&mut self, file: &InventoryFile) -> Option<&FileSymbolIndex> {
        let cache = self.cache;
        self.done
            .entry(file.path.clone())
            .or_insert_with(|| {
                let query = SymbolQuery::new().capabilities([
                    Capability::Declarations,
                    Capability::Containment,
                    Capability::Reexports,
                    Capability::Flags,
                    Capability::Occurrences,
                ]);
                let source = file.source.clone();
                let result = match cache {
                    CachePolicy::Use(cache) => cache.query(source, &query).map(|cached| cached.result),
                    CachePolicy::Disabled => source.query(&query),
                };
                result.ok().map(|result| {
                    let prefix = result.name_prefix().to_string();
                    let mut index = result.index;
                    for record in &mut index.symbols {
                        record.identity.qualified_name = in_file_name(&record.identity, &prefix);
                    }
                    index
                })
            })
            .as_ref()
    }
}

/// One kept site before grouping.
struct Found {
    consumer: PathBuf,
    path: PathBuf,
    owner: Option<DependentOwner>,
    region: TextSpan,
    tier: Tier,
    dangling: bool,
    site: EvidenceSite,
    witness: Witness,
}

fn search_seed(current: &World<'_>, base: Option<&World<'_>>, seed: &CrossPackageSeed, analyses: &mut Analyses<'_>) -> CrossSeedDependents {
    let mut found = CrossSeedDependents::default();
    let removed = seed.seed.id.is_none();
    let home = if removed { base } else { Some(current) };
    let Some(provider) = home.and_then(|world| world.packages.get(&seed.provider)) else {
        found.limits.push(CrossLimit::ProviderNotCaptured(seed.provider.clone()));
        return found;
    };
    let mut target = Target::named(seed.seed.file.clone(), seed.seed.qualified_name.clone());
    target.id = seed.seed.id.as_ref().or(seed.base_id.as_ref()).map(|id| id.0.clone())
        .or_else(|| provider.side.record(&target).map(|record| record.id.0.clone()));
    let home = home.expect("the provider came from it");
    let names = match &seed.export {
        Some(export) => {
            let name = name_identity::key(ProgrammingLanguage::Rust, &seed.seed.name).into_owned();
            let mut names = BTreeSet::from([name]);
            renamed_imports(&mut names, current, home, |trail| trail.crosses(&seed.provider, export));
            names
        }
        None => search_names(current, home, provider, &target, &seed.seed.name),
    };

    let mut consumers = closure(current.edges, std::iter::once(seed.provider.clone()));
    if let Some(base) = base.filter(|_| removed) {
        consumers.extend(closure(base.edges, std::iter::once(seed.provider.clone())));
    }
    consumers.remove(&seed.provider);
    seed_limits(&mut found, current, &consumers, seed, provider.inventory.scope.name.as_deref());
    if removed && let Some(base) = base {
        seed_limits(&mut found, base, &consumers, seed, provider.inventory.scope.name.as_deref());
    }
    // Without this, any use of the same name that cannot be resolved, such as
    // a method call, would be a lead to a private function.
    if seed.export.is_none() && provider.side.record(&target).is_some_and(private_item) {
        return found;
    }

    let mut kept: Vec<Found> = Vec::new();
    for consumer in &consumers {
        let Some(package) = current.packages.get(consumer) else { continue };
        let Some(resolver) = package.resolver() else { continue };
        for file in &package.inventory.files {
            if file.source.language() != ProgrammingLanguage::Rust || !names.iter().any(|name| file.source.source().contains(name.as_str())) {
                continue;
            }
            let Some(index) = analyses.get(file) else {
                push_limit(&mut found.limits, CrossLimit::IncompleteSources(consumer.clone()));
                continue;
            };
            let site = UseSite { path: &file.path, source: &file.source, index };
            for occurrence in &index.occurrences {
                if !names.contains(name_identity::key(ProgrammingLanguage::Rust, &occurrence.target.name).as_ref()) {
                    continue;
                }
                let cx = SiteCx { world: current, base, consumer, package_clean: package.clean, resolver, site: &site, seed, target: &target };
                if let Some(site) = cx.classify(occurrence) {
                    kept.push(site);
                }
            }
        }
    }
    found.dependents = group(kept);
    found
}

/// Whether no other package can name `record`: an item, not a member, that
/// is not `pub`. An exported macro needs no `pub`.
fn private_item(record: &SymbolRecord) -> bool {
    record.scope == SymbolScope::Item && record.kind != SymbolKindV2::Macro && !matches!(record.visibility.level, VisibilityLevel::Public | VisibilityLevel::Unknown)
}

/// The normalized names a use of `target` can be written with: the seed's
/// own, its provider's re-export aliases, and every renaming import in the
/// searched packages that leads to it.
fn search_names(current: &World<'_>, home: &World<'_>, provider: &Package<'_>, target: &Target, name: &str) -> BTreeSet<String> {
    let mut names = BTreeSet::from([name_identity::key(ProgrammingLanguage::Rust, name).into_owned()]);
    if let Some(resolver) = provider.side.resolver(ProgrammingLanguage::Rust) {
        names.extend(resolver.exposed_names(target));
    }
    renamed_imports(&mut names, current, home, |trail| matches!(&trail.end, Followed::Target(reached) if reached == target));
    names
}

/// Adds the bound name of every renaming import in the searched packages
/// whose path, followed on the `home` side, `leads` to what is searched.
fn renamed_imports(names: &mut BTreeSet<String>, current: &World<'_>, home: &World<'_>, leads: impl Fn(&Trail) -> bool) {
    let every = [CargoDependencyKind::Normal, CargoDependencyKind::Dev, CargoDependencyKind::Build];
    let mut importers: Vec<(&PathBuf, &Package<'_>)> = home.packages.iter().collect();
    importers.extend(current.packages.iter().filter(|(manifest, _)| !home.packages.contains_key(*manifest)));
    for (manifest, package) in importers {
        let Some(resolver) = package.resolver() else { continue };
        for (bound, path) in resolver.renaming_imports() {
            if names.contains(&bound) {
                continue;
            }
            if leads(&home.follow(manifest, &every, path)) {
                names.insert(bound);
            }
        }
    }
}

fn push_limit(limits: &mut Vec<CrossLimit>, limit: CrossLimit) {
    if !limits.contains(&limit) {
        limits.push(limit);
    }
}

fn seed_limits(found: &mut CrossSeedDependents, world: &World<'_>, consumers: &BTreeSet<PathBuf>, seed: &CrossPackageSeed, package: Option<&str>) {
    let concerned = |manifest: &PathBuf| consumers.contains(manifest) || *manifest == seed.provider;
    for (consumer, edges) in &world.edges.edges {
        for edge in edges.iter().filter(|edge| edge.provider == seed.provider) {
            if let Some(kind) = edge.condition() {
                push_limit(&mut found.limits, CrossLimit::Edge(EdgeLimitation {
                    manifest: consumer.clone(),
                    kind,
                    alias: Some(edge.alias.clone()),
                    package: package.map(str::to_owned),
                    provider: Some(edge.provider.clone()),
                    dependency: Some(edge.kind),
                    pointer: edge.pointer.clone(),
                    location: edge.location,
                }));
            }
        }
    }
    for limitation in world.edges.limitations.iter().filter(|limitation| concerned(&limitation.manifest)) {
        let elsewhere = matches!(limitation.kind, EdgeLimitKind::Registry | EdgeLimitKind::Git | EdgeLimitKind::UnspecifiedSource);
        if !elsewhere || limitation.package.as_deref() == package {
            push_limit(&mut found.limits, CrossLimit::Edge(limitation.clone()));
        }
    }
    for (manifest, package) in world.packages.iter().filter(|(manifest, _)| concerned(manifest)) {
        if !package.clean {
            push_limit(&mut found.limits, CrossLimit::IncompleteSources(manifest.clone()));
        }
    }
}

/// One consumer file being searched for one seed.
struct SiteCx<'s, 'w> {
    world: &'s World<'w>,
    base: Option<&'s World<'w>>,
    consumer: &'s Path,
    package_clean: bool,
    resolver: &'s RustResolver,
    site: &'s UseSite<'s>,
    seed: &'s CrossPackageSeed,
    target: &'s Target,
}

impl SiteCx<'_, '_> {
    fn classify(&self, occurrence: &Occurrence) -> Option<Found> {
        let (lookup, extern_path) = self.resolver.resolve_extern(self.site, occurrence);
        let (owner_record, region) = attribute(self.site.index, occurrence);
        let is_test = owner_record.is_some_and(|record| record.visibility.is_test);
        let mut witness = Witness { span: occurrence.span.clone(), hops: Vec::new(), edge_limit: None };
        let mut route = Vec::new();
        let (tier, dangling, limit) = match (lookup, extern_path) {
            (Lookup::Outside, Some((path, consumer_route))) => {
                let kinds = match self.resolver.site_target_kinds(self.site, occurrence.span.start_byte) {
                    Ok(kinds) => allowed_kinds(&kinds, is_test),
                    Err(limit) => return self.lead(occurrence, owner_record, region, limit, witness),
                };
                route = consumer_route;
                let (trail, dangling) = match &self.seed.export {
                    Some(export) => self.through_export(export, &kinds, path)?,
                    None => self.to_declaration(&kinds, path)?,
                };
                route.extend(trail.hops.iter().flat_map(|hop| hop.route.iter().cloned()));
                witness.edge_limit = trail.condition;
                let limited = match (&trail.end, trail.condition) {
                    (Followed::Limited(limit), _) => Some(*limit),
                    (_, Some(_)) => Some(ResolutionLimit::ConditionalDeclaration),
                    (_, None) => (!trail.clean || !self.package_clean).then_some(ResolutionLimit::IncompleteSources),
                };
                witness.hops = trail.hops;
                match limited {
                    Some(limit) => (Tier::NameOnly, false, Some(limit)),
                    None => (Tier::Resolved, dangling, None),
                }
            }
            (Lookup::Limited(limit), _) => (Tier::NameOnly, false, Some(limit)),
            _ => return None,
        };
        let mut site = evidence(occurrence);
        site.route = route;
        site.limit = limit;
        Some(Found {
            consumer: self.consumer.to_path_buf(),
            path: self.site.path.to_path_buf(),
            owner: owner_record.map(DependentOwner::from_record),
            region,
            tier,
            dangling,
            site,
            witness,
        })
    }

    /// The trail of a use that binds to the seed's declaration, or whose
    /// binding could not be decided, and whether the use dangles.
    fn to_declaration(&self, kinds: &[CargoDependencyKind], path: ExternPath) -> Option<(Trail, bool)> {
        let removed = self.seed.seed.id.is_none();
        let mut trail = self.world.follow(self.consumer, kinds, path.clone());
        match &trail.end {
            Followed::Target(target) => (!removed && target == self.target).then_some((trail, false)),
            Followed::Limited(_) => {
                trail.hops.clear();
                Some((trail, false))
            }
            Followed::Missing | Followed::NotDependency if removed => {
                let mut trail = self.base?.follow(self.consumer, kinds, path);
                trail.clean &= self.provider_clean();
                matches!(&trail.end, Followed::Target(target) if target == self.target).then_some((trail, true))
            }
            Followed::Missing | Followed::NotDependency => None,
        }
    }

    /// The trail of a use that the base led through `export`, or that the
    /// base could not follow, and whether the path now binds nothing.
    fn through_export(&self, export: &[String], kinds: &[CargoDependencyKind], path: ExternPath) -> Option<(Trail, bool)> {
        let mut trail = self.base?.follow(self.consumer, kinds, path.clone());
        if !trail.crosses(&self.seed.provider, export) {
            trail.hops.clear();
            return matches!(trail.end, Followed::Limited(_)).then_some((trail, false));
        }
        let now = self.world.follow(self.consumer, kinds, path);
        // What the export bound to on the far side does not matter; only
        // whether the path through it can still be followed does.
        trail.end = match now.end {
            Followed::Limited(limit) => Followed::Limited(limit),
            _ => Followed::Missing,
        };
        let dangling = match now.end {
            Followed::Missing => true,
            Followed::NotDependency => !now.crosses(&self.seed.provider, export),
            Followed::Target(_) | Followed::Limited(_) => false,
        };
        trail.clean &= self.provider_clean();
        Some((trail, dangling))
    }

    fn provider_clean(&self) -> bool {
        self.world.packages.get(&self.seed.provider).is_none_or(|package| package.clean)
    }

    fn lead(&self, occurrence: &Occurrence, owner: Option<&SymbolRecord>, region: TextSpan, limit: ResolutionLimit, witness: Witness) -> Option<Found> {
        let mut site = evidence(occurrence);
        site.limit = Some(limit);
        Some(Found {
            consumer: self.consumer.to_path_buf(),
            path: self.site.path.to_path_buf(),
            owner: owner.map(DependentOwner::from_record),
            region,
            tier: Tier::NameOnly,
            dangling: false,
            site,
            witness,
        })
    }
}

fn evidence(occurrence: &Occurrence) -> EvidenceSite {
    EvidenceSite {
        kind: match occurrence.kind {
            OccurrenceKind::Call => EvidenceKind::Call,
            OccurrenceKind::Usage => EvidenceKind::Usage,
        },
        written: occurrence.target.qualified_name.clone().unwrap_or_else(|| occurrence.target.name.clone()),
        span: occurrence.span.clone(),
        route: Vec::new(),
        limit: None,
        field_access: occurrence.field_use.as_ref().map(|field| field.access),
    }
}

/// The dependency kinds a use may bind through, in every Cargo target its
/// code is built in: build dependencies in a build script, dev
/// dependencies in a test, example or bench, or in test-only library or
/// binary code (`is_test`), and normal dependencies everywhere else.
fn allowed_kinds(placements: &[Option<CargoTargetKind>], is_test: bool) -> Vec<CargoDependencyKind> {
    use CargoDependencyKind::{Build, Dev, Normal};
    let mut allowed: Option<BTreeSet<CargoDependencyKind>> = None;
    for placement in placements {
        let kinds: BTreeSet<_> = match placement {
            None => [Build].into(),
            Some(CargoTargetKind::Test | CargoTargetKind::Example | CargoTargetKind::Bench) => [Normal, Dev].into(),
            Some(_) if is_test => [Normal, Dev].into(),
            Some(_) => [Normal].into(),
        };
        allowed = Some(match allowed {
            Some(known) => known.intersection(&kinds).copied().collect(),
            None => kinds,
        });
    }
    allowed.unwrap_or_default().into_iter().collect()
}

/// The owner of an occurrence and its region, as the package search
/// attributes one: its recorded owner, else for file-level code the
/// innermost enclosing item, lifted out of locals.
fn attribute<'i>(index: &'i FileSymbolIndex, occurrence: &Occurrence) -> (Option<&'i SymbolRecord>, TextSpan) {
    let within = |inner: &TextSpan, outer: &TextSpan| inner.start_byte >= outer.start_byte && inner.end_byte <= outer.end_byte;
    let by_id = |id: &SymbolId| index.symbols.iter().find(|record| record.id == *id);
    let file_region = occurrence.owner_span.start_byte == 0
        && index.reference_coverage.iter().all(|region| region.span.end_byte <= occurrence.owner_span.end_byte);
    let record = match &occurrence.owner {
        Some(owner) => owner.id.as_ref().and_then(by_id),
        None if file_region => index
            .symbols
            .iter()
            .filter(|record| {
                record.scope != SymbolScope::Local
                    && !matches!(record.kind, SymbolKindV2::Module | SymbolKindV2::Namespace)
                    && within(&occurrence.span, &record.source.declaration_span)
            })
            .min_by_key(|record| record.source.declaration_span.end_byte - record.source.declaration_span.start_byte),
        None => None,
    };
    let Some(mut record) = record else { return (None, occurrence.owner_span.clone()) };
    while record.scope == SymbolScope::Local {
        match record.relations.parent.as_ref().and_then(|parent| parent.id.as_ref()).and_then(by_id) {
            Some(parent) => record = parent,
            None => break,
        }
    }
    (Some(record), record.source.declaration_span.clone())
}

/// Groups sites into dependents by consumer, file, owner and whether they
/// dangle; a dependent's tier is its strongest site's.
fn group(kept: Vec<Found>) -> Vec<CrossDependent> {
    type Key = (PathBuf, PathBuf, u32, Option<String>, bool);
    let mut groups: BTreeMap<Key, CrossDependent> = BTreeMap::new();
    for found in kept {
        let key = (found.consumer.clone(), found.path.clone(), found.region.start_byte, found.owner.as_ref().map(|owner| owner.id.0.clone()), found.dangling);
        let entry = groups.entry(key).or_insert_with(|| CrossDependent {
            consumer: found.consumer.clone(),
            dependent: Dependent {
                tier: found.tier,
                distance: 1,
                dangling: found.dangling,
                path: found.path.clone(),
                owner: found.owner.clone(),
                span: found.region.clone(),
                evidence: Vec::new(),
            },
            witnesses: Vec::new(),
        });
        if entry.dependent.evidence.iter().any(|site| site.span == found.site.span) {
            continue;
        }
        entry.dependent.tier = entry.dependent.tier.min(found.tier);
        let at = entry.dependent.evidence.partition_point(|site| site.span.start_byte < found.site.span.start_byte);
        entry.dependent.evidence.insert(at, found.site);
        entry.witnesses.insert(at, found.witness);
    }
    groups.into_values().collect()
}

impl RustResolver {
    /// [`resolve`](super::super::resolver::PackageResolver::resolve) and,
    /// for an outside binding written below a crate root, that crate path
    /// with the route to it.
    pub(crate) fn resolve_extern(&self, site: &UseSite<'_>, occurrence: &Occurrence) -> (Lookup, Option<(ExternPath, Vec<RouteStep>)>) {
        use super::super::resolver::PackageResolver;
        capturing_extern(|| self.resolve(site, occurrence))
    }

    /// What `segments` below this package's library binds to for a crate of
    /// another package, and the crate path of a re-export of yet another
    /// crate's item.
    pub(crate) fn resolve_exported(&self, segments: &[String]) -> (Lookup, Option<(ExternPath, Vec<RouteStep>)>) {
        if self.config_limit.is_some() {
            return (Lookup::Limited(ResolutionLimit::UnsupportedConfig), None);
        }
        if self.graph.incomplete {
            return (Lookup::Limited(ResolutionLimit::AmbiguousModuleRoute), None);
        }
        if segments.is_empty() {
            return (Lookup::Limited(ResolutionLimit::UnsupportedForm), None);
        }
        capturing_extern(|| self.conclude(self.exported_path(segments)))
    }

    /// The Cargo target kind of each crate the code at `byte` is built in;
    /// `None` for a build script.
    pub(crate) fn site_target_kinds(&self, site: &UseSite<'_>, byte: u32) -> Result<Vec<Option<CargoTargetKind>>, ResolutionLimit> {
        let Some(&file) = self.by_path.get(site.path) else { return Err(ResolutionLimit::ModuleNotInTree) };
        let syntax = self.site_syntax(site).ok_or(ResolutionLimit::UnsupportedForm)?;
        let mut kinds = Vec::new();
        for module in self.positions(file, &syntax.facts, byte)? {
            let krate = &self.graph.crates[self.graph.mods[module].krate];
            if krate.targets.is_empty() {
                kinds.push(None);
            }
            kinds.extend(krate.targets.iter().map(|&target| Some(self.graph.targets[target].kind)));
        }
        Ok(kinds)
    }

    /// Every module-level named import whose bound name differs from its
    /// path's last segment and which leads outside the package, as (bound
    /// name, crate path).
    pub(crate) fn renaming_imports(&self) -> Vec<(String, ExternPath)> {
        if self.config_limit.is_some() || self.graph.incomplete {
            return Vec::new();
        }
        let cx = Cx::new(None, Some(&self.memo));
        let mut found = Vec::new();
        for module in 0..self.graph.mods.len() {
            let node = &self.graph.mods[module];
            if node.possible {
                continue;
            }
            for entry in &self.facts[node.file].modules[node.local].uses {
                let UseKind::Named { name } = &entry.kind else { continue };
                if entry.block.is_some() || entry.path.last() == Some(name) {
                    continue;
                }
                let (_, path) = capturing_extern(|| self.conclude(self.import_endpoint(&cx, module, entry, None, 0)));
                if let Some((path, _)) = path {
                    found.push((name_identity::key(ProgrammingLanguage::Rust, name).into_owned(), path));
                }
            }
        }
        found
    }
}

#[cfg(test)]
mod tests;
