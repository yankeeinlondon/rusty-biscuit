//! The test walk of a repository report: from each origin declaration (a
//! changed declaration, a helper that reads a changed path, or an exported
//! path that binds something else now), the tests
//! it reaches within its package and, through Cargo dependency edges, in
//! the packages that use it, to one total depth.
//!
//! Within a package the ordinary search and test walk run unchanged
//! ([`package_references_with_tests`]). A cross-package dependent is always
//! one step from what it uses ([`cross_package_references`]); the walk
//! re-seeds the consumer package with that dependent's declaration for the
//! remaining depth, so a consumer test is reached at its total distance with
//! its witness prefixed by every earlier step. Levels are processed in
//! distance order and each (origin, declaration) is searched once, at its
//! shortest distance. User contract: `tree-hugger/docs/repository-facts.md`.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};

use super::inventory::{InaccessibleSource, PackageInventory};
use super::rust::dependencies::{DependencyEdges, EdgeLimitKind};
use super::rust::workspace::{
    CrossLimit, CrossPackageRequest, CrossPackageSeed, PackageHop, WorkspaceSide, cross_package_references,
};
use super::search::in_file_name;
use super::{
    ConfigLimit, Dependent, LimitedFile, PackageReferenceRequest, ReferenceSeed, Tier,
    package_references_with_tests,
};
use crate::blast_radius::{TestDependent, TestEvidenceStep, TestSelection};
use crate::change::CachePolicy;
use crate::file::query::{Capability, SymbolQuery};
use crate::shared::{FileSymbolIndex, SymbolId};

/// One checkout side's captured packages, by manifest, and its edges.
pub(crate) struct WalkSide<'a> {
    pub packages: BTreeMap<PathBuf, &'a PackageInventory>,
    pub edges: &'a DependencyEdges,
}

/// One walk over a checkout.
pub(crate) struct EvidenceWalk<'a> {
    pub current: WalkSide<'a>,
    /// The pinned base; removed origins are traced through it.
    pub base: Option<WalkSide<'a>>,
    pub depth: usize,
    pub cache: CachePolicy<'a>,
}

/// A declaration the walk starts from.
#[derive(Debug, Clone)]
pub(crate) struct Origin {
    /// The caller's index the results are reported under.
    pub root: usize,
    /// The declaring package's manifest.
    pub package: PathBuf,
    /// `seed.id` is `None` for a removed declaration.
    pub seed: ReferenceSeed,
    pub base_id: Option<SymbolId>,
    /// Set for an exported path whose base binding no longer holds
    /// ([`CrossPackageSeed::export`]): only other packages write that path,
    /// so `package` itself is not searched.
    pub export: Option<Vec<String>>,
}

/// One witness step and the package boundaries it crossed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Step {
    pub step: TestEvidenceStep,
    pub hops: Vec<PackageHop>,
    pub edge_limit: Option<EdgeLimitKind>,
}

/// A test one origin reaches. `test.distance` is the total distance and
/// `test.tier` the weakest tier along the whole witness; `test.selection`
/// is [`TestSelection::ChangedTest`] only for the origin itself.
#[derive(Debug, Clone)]
pub(crate) struct FoundTest {
    pub package: PathBuf,
    pub test: TestDependent,
    pub steps: Vec<Step>,
}

/// A dependent in another package than the one it uses.
#[derive(Debug, Clone)]
pub(crate) struct FoundDependent {
    pub consumer: PathBuf,
    /// `distance` is the total distance; `tier` the weakest along the path.
    pub dependent: Dependent,
    /// One per evidence site: the steps before it, then the site.
    pub sites: Vec<Vec<Step>>,
}

/// What limited one origin's search.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Gaps {
    pub unexpanded_helpers: usize,
    pub name_only_helper_sites_unfollowed: usize,
    pub ownerless_sites_without_tests: usize,
    pub unresolved_placement_sites: usize,
}

/// What one root found.
#[derive(Debug, Clone, Default)]
pub(crate) struct RootFound {
    pub tests: Vec<FoundTest>,
    pub dependents: Vec<FoundDependent>,
    pub gaps: Gaps,
    /// The origin's own package uses it, or a helper reached from it, in a way
    /// the search could not follow ([`super::SeedTests::callers_uncertain`]).
    pub callers_uncertain: bool,
}

/// What limited the search of one package, on either side.
#[derive(Debug, Clone, Default)]
pub(crate) struct PackageCoverage {
    pub searched: bool,
    pub limited_files: Vec<LimitedFile>,
    pub inaccessible: Vec<InaccessibleSource>,
    pub config_limits: Vec<ConfigLimit>,
    /// Helpers at the depth bound were left unexpanded.
    pub depth_truncated: bool,
    /// Cross-package limits the search of its declarations met.
    pub cross_limits: Vec<CrossLimit>,
}

/// What [`walk`] found.
#[derive(Debug, Default)]
pub(crate) struct WalkResult {
    /// By root.
    pub roots: Vec<RootFound>,
    /// By manifest.
    pub packages: BTreeMap<PathBuf, PackageCoverage>,
}

/// A declaration waiting to be searched at one distance.
#[derive(Debug, Clone)]
struct Pending {
    origin: Origin,
    offset: usize,
    tier: Option<Tier>,
    prefix: Vec<Step>,
}

/// Walks every origin to `request.depth`; `roots` is the number of root
/// indexes the origins use.
pub(crate) fn walk(request: &EvidenceWalk<'_>, origins: Vec<Origin>, roots: usize) -> WalkResult {
    let depth = request.depth;
    let mut result = WalkResult { roots: vec![RootFound::default(); roots], packages: BTreeMap::new() };
    let mut records = Records::new(request.cache);
    let mut levels: BTreeMap<usize, Vec<Pending>> = BTreeMap::new();
    levels.insert(0, origins.into_iter().map(|origin| Pending { origin, offset: 0, tier: None, prefix: Vec::new() }).collect());
    let mut searched: HashSet<(usize, PathBuf, String)> = HashSet::new();
    let mut crossed: HashSet<(usize, PathBuf, String)> = HashSet::new();

    while let Some((offset, pending)) = levels.pop_first() {
        let pending: Vec<Pending> =
            pending.into_iter().filter(|item| searched.insert(origin_key(&item.origin))).collect();
        let (mut candidates, pending): (Vec<Pending>, Vec<Pending>) =
            pending.into_iter().partition(|item| item.origin.export.is_some());

        let mut groups: BTreeMap<PathBuf, Vec<&Pending>> = BTreeMap::new();
        for item in &pending {
            groups.entry(item.origin.package.clone()).or_default().push(item);
        }
        for (package, members) in groups {
            let removed = members.iter().any(|item| item.origin.seed.id.is_none());
            let base = removed.then(|| request.base.as_ref().and_then(|side| side.packages.get(&package).copied())).flatten();
            if offset < depth {
                // A declaration is also searched in its consumers.
                candidates.extend(members.iter().map(|item| (*item).clone()));
            }
            let Some(&inventory) = request.current.packages.get(&package) else { continue };
            let seeds: Vec<ReferenceSeed> = members.iter().map(|item| item.origin.seed.clone()).collect();
            let base_ids: Vec<Option<SymbolId>> = members.iter().map(|item| item.origin.base_id.clone()).collect();
            let search_depth = NonZeroUsize::new(depth.saturating_sub(offset).max(1)).expect("at least one");
            let searched_request = PackageReferenceRequest {
                inventory,
                seeds: &seeds,
                cache: request.cache,
                include_name_only: false,
                depth: search_depth,
                base: base.filter(|_| removed),
            };
            let Ok((report, tests)) = package_references_with_tests(searched_request, &base_ids, false) else { continue };
            let coverage = result.packages.entry(package.clone()).or_default();
            coverage.searched = true;
            merge_files(&mut coverage.limited_files, report.limited_files, |file| file.path.clone());
            merge_files(&mut coverage.inaccessible, report.inaccessible, |file| file.path.clone());
            merge_files(&mut coverage.config_limits, report.config_limits, |limit| (limit.path.clone(), limit.pointer.clone()));

            for ((item, dependents), seed_tests) in members.iter().zip(report.seeds).zip(tests.seeds) {
                let root = &mut result.roots[item.origin.root];
                root.callers_uncertain |= offset == 0 && seed_tests.callers_uncertain;
                if offset < depth {
                    root.gaps.unexpanded_helpers += seed_tests.unexpanded_helpers;
                    root.gaps.name_only_helper_sites_unfollowed += seed_tests.name_only_helper_sites_unfollowed;
                    root.gaps.ownerless_sites_without_tests += seed_tests.ownerless_sites_without_tests;
                    root.gaps.unresolved_placement_sites += seed_tests.unresolved_placement_sites;
                    if seed_tests.unexpanded_helpers > 0 {
                        result.packages.entry(package.clone()).or_default().depth_truncated = true;
                    }
                }
                let root = &mut result.roots[item.origin.root];
                for test in seed_tests.tests {
                    let distance = offset + test.distance;
                    if distance > depth {
                        continue;
                    }
                    let mut test = test;
                    let mut steps = item.prefix.clone();
                    steps.extend(test.evidence.iter().cloned().map(|step| Step { step, hops: Vec::new(), edge_limit: None }));
                    if test.selection == TestSelection::ChangedTest && !item.prefix.is_empty() {
                        test.selection = TestSelection::ReferencePath;
                    }
                    test.distance = distance;
                    test.tier = weakest(item.tier, test.tier);
                    keep_test(&mut root.tests, FoundTest { package: package.clone(), test, steps });
                }
                if offset >= depth {
                    continue;
                }
                for dependent in dependents.dependents {
                    let distance = offset + dependent.distance;
                    let Some(owner) = dependent.owner.as_ref() else { continue };
                    if dependent.tier == Tier::NameOnly || distance >= depth {
                        continue;
                    }
                    let Some(seed) = records.seed(inventory, &dependent.path, &owner.id) else { continue };
                    let mut prefix = item.prefix.clone();
                    if let Some(site) = dependent.evidence.first() {
                        prefix.push(Step {
                            step: TestEvidenceStep {
                                file: dependent.path.clone(),
                                owner: Some(owner.clone()),
                                span: dependent.span.clone(),
                                site: site.clone(),
                                dangling: dependent.dangling,
                            },
                            hops: Vec::new(),
                            edge_limit: None,
                        });
                    }
                    candidates.push(Pending {
                        origin: Origin { root: item.origin.root, package: package.clone(), seed, base_id: None, export: None },
                        offset: distance,
                        tier: weakest(item.tier, Some(dependent.tier)),
                        prefix,
                    });
                }
            }
        }

        candidates.retain(|item| crossed.insert(origin_key(&item.origin)));
        if candidates.is_empty() {
            continue;
        }
        let current_list: Vec<&PackageInventory> = request.current.packages.values().copied().collect();
        let base_list: Vec<&PackageInventory> =
            request.base.as_ref().map(|side| side.packages.values().copied().collect()).unwrap_or_default();
        let seeds: Vec<CrossPackageSeed> = candidates
            .iter()
            .map(|item| CrossPackageSeed {
                provider: item.origin.package.clone(),
                seed: item.origin.seed.clone(),
                base_id: item.origin.base_id.clone(),
                export: item.origin.export.clone(),
            })
            .collect();
        let cross = cross_package_references(&CrossPackageRequest {
            current: WorkspaceSide { packages: &current_list, edges: request.current.edges },
            base: request.base.as_ref().map(|side| WorkspaceSide { packages: &base_list, edges: side.edges }),
            seeds: &seeds,
            cache: request.cache,
        });
        for (item, found) in candidates.into_iter().zip(cross) {
            let coverage = result.packages.entry(item.origin.package.clone()).or_default();
            for limit in found.limits {
                if !coverage.cross_limits.contains(&limit) {
                    coverage.cross_limits.push(limit);
                }
            }
            let distance = item.offset + 1;
            if distance > depth {
                continue;
            }
            for cross in found.dependents {
                let tier = weakest(item.tier, Some(cross.dependent.tier));
                let sites: Vec<Vec<Step>> = cross
                    .dependent
                    .evidence
                    .iter()
                    .zip(&cross.witnesses)
                    .map(|(site, witness)| {
                        let mut steps = item.prefix.clone();
                        steps.push(Step {
                            step: TestEvidenceStep {
                                file: cross.dependent.path.clone(),
                                owner: cross.dependent.owner.clone(),
                                span: cross.dependent.span.clone(),
                                site: site.clone(),
                                dangling: cross.dependent.dangling,
                            },
                            hops: witness.hops.clone(),
                            edge_limit: witness.edge_limit,
                        });
                        steps
                    })
                    .collect();
                let next = cross.dependent.owner.as_ref().filter(|owner| distance < depth || owner.is_runnable_test);
                // Only a declaration can be searched again: the tests that
                // reach an ownerless use are not found.
                if cross.dependent.owner.is_none() && cross.dependent.tier != Tier::NameOnly {
                    result.roots[item.origin.root].gaps.ownerless_sites_without_tests += cross.dependent.evidence.len();
                }
                // A helper in the consumer at the bound has callers nobody
                // searched.
                if next.is_none() && cross.dependent.owner.is_some() && cross.dependent.tier != Tier::NameOnly {
                    result.roots[item.origin.root].gaps.unexpanded_helpers += 1;
                    result.packages.entry(cross.consumer.clone()).or_default().depth_truncated = true;
                }
                if let Some(owner) = next
                    && cross.dependent.tier != Tier::NameOnly
                    && let Some(&inventory) = request.current.packages.get(&cross.consumer)
                    && let Some(seed) = records.seed(inventory, &cross.dependent.path, &owner.id)
                {
                    levels.entry(distance).or_default().push(Pending {
                        origin: Origin { root: item.origin.root, package: cross.consumer.clone(), seed, base_id: None, export: None },
                        offset: distance,
                        tier,
                        prefix: sites.first().cloned().unwrap_or_default(),
                    });
                }
                let mut dependent = cross.dependent;
                dependent.distance = distance;
                dependent.tier = tier.unwrap_or(dependent.tier);
                keep_dependent(&mut result.roots[item.origin.root].dependents, FoundDependent {
                    consumer: cross.consumer,
                    dependent,
                    sites,
                });
            }
        }
    }
    result
}

fn origin_key(origin: &Origin) -> (usize, PathBuf, String) {
    let id = origin.seed.id.as_ref().map_or_else(|| format!("removed:{}", origin.seed.qualified_name), |id| id.0.clone());
    (origin.root, origin.seed.file.clone(), id)
}

/// The weaker of two path tiers; `None` is the change itself.
fn weakest(left: Option<Tier>, right: Option<Tier>) -> Option<Tier> {
    match (left, right) {
        (Some(left), Some(right)) => Some(left.max(right)),
        (one, other) => one.or(other),
    }
}

/// Keeps one test per test declaration, placement and selection: the
/// shortest, then the strongest; the first found wins a tie.
fn keep_test(tests: &mut Vec<FoundTest>, candidate: FoundTest) {
    let rank = |found: &FoundTest| (found.test.distance, found.test.tier.map_or(3, |tier| tier as u8));
    let same = |found: &FoundTest| {
        found.test.file == candidate.test.file
            && found.test.owner.id == candidate.test.owner.id
            && found.test.placement == candidate.test.placement
            && found.test.selection == candidate.test.selection
    };
    match tests.iter().position(same) {
        Some(at) => {
            if rank(&candidate) < rank(&tests[at]) {
                tests[at] = candidate;
            }
        }
        None => tests.push(candidate),
    }
}

/// Keeps one dependent per consumer file, owner and region: the shortest.
fn keep_dependent(dependents: &mut Vec<FoundDependent>, candidate: FoundDependent) {
    let same = |found: &FoundDependent| {
        found.consumer == candidate.consumer
            && found.dependent.path == candidate.dependent.path
            && found.dependent.span == candidate.dependent.span
            && found.dependent.dangling == candidate.dependent.dangling
            && found.dependent.owner.as_ref().map(|owner| &owner.id) == candidate.dependent.owner.as_ref().map(|owner| &owner.id)
    };
    match dependents.iter().position(same) {
        Some(at) => {
            let known = &dependents[at].dependent;
            if (candidate.dependent.distance, candidate.dependent.tier) < (known.distance, known.tier) {
                dependents[at] = candidate;
            }
        }
        None => dependents.push(candidate),
    }
}

fn merge_files<T, K: PartialEq>(into: &mut Vec<T>, from: Vec<T>, key: impl Fn(&T) -> K) {
    for item in from {
        if !into.iter().any(|known| key(known) == key(&item)) {
            into.push(item);
        }
    }
}

/// Declaration records of captured files, analyzed once each, to turn a
/// reached owner into a seed.
pub(crate) struct Records<'a> {
    cache: CachePolicy<'a>,
    done: HashMap<PathBuf, Option<FileSymbolIndex>>,
}

impl<'a> Records<'a> {
    pub(crate) fn new(cache: CachePolicy<'a>) -> Self {
        Self { cache, done: HashMap::new() }
    }

    /// The indexed declarations of `path` in `inventory`, with in-file
    /// qualified names; `None` when it is not captured or not analyzable.
    pub(crate) fn index(&mut self, inventory: &PackageInventory, path: &Path) -> Option<&FileSymbolIndex> {
        let cache = self.cache;
        self.done
            .entry(path.to_path_buf())
            .or_insert_with(|| {
                let file = inventory.files.iter().find(|file| file.path == path)?;
                let query = SymbolQuery::new().capabilities([Capability::Declarations, Capability::Containment, Capability::Flags]);
                let result = match cache {
                    CachePolicy::Use(cache) => cache.query(file.source.clone(), &query).map(|cached| cached.result),
                    CachePolicy::Disabled => file.source.clone().query(&query),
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

    /// The declaration `id` of `path` as a seed.
    pub(crate) fn seed(&mut self, inventory: &PackageInventory, path: &Path, id: &SymbolId) -> Option<ReferenceSeed> {
        let index = self.index(inventory, path)?;
        let record = index.symbols.iter().find(|record| &record.id == id)?;
        Some(ReferenceSeed {
            file: path.to_path_buf(),
            language: index.language,
            id: Some(record.id.clone()),
            name: record.identity.name.clone(),
            qualified_name: record.identity.qualified_name.clone(),
            kind: record.kind,
            scope: record.scope,
            container_name: record.identity.container_name.clone(),
        })
    }

    /// The non-local declarations of `path` with in-file qualified name
    /// `qualified_name`: several when `#[cfg]` variants share it.
    pub(crate) fn seeds_named(&mut self, inventory: &PackageInventory, path: &Path, qualified_name: &str) -> Vec<ReferenceSeed> {
        let Some(index) = self.index(inventory, path) else { return Vec::new() };
        let ids: Vec<SymbolId> = index
            .symbols
            .iter()
            .filter(|record| record.scope != crate::shared::SymbolScope::Local && record.identity.qualified_name == qualified_name)
            .map(|record| record.id.clone())
            .collect();
        ids.iter().filter_map(|id| self.seed(inventory, path, id)).collect()
    }
}

/// Every manifest that depends on one of `providers` through `edges`,
/// directly or through other packages; the providers are not included.
pub(crate) fn dependents_of(edges: &DependencyEdges, providers: &BTreeSet<PathBuf>) -> BTreeSet<PathBuf> {
    let mut reverse: BTreeMap<&Path, Vec<&Path>> = BTreeMap::new();
    for (consumer, list) in &edges.edges {
        for edge in list {
            reverse.entry(edge.provider.as_path()).or_default().push(consumer.as_path());
        }
    }
    let mut found: BTreeSet<PathBuf> = BTreeSet::new();
    let mut pending: Vec<&Path> = providers.iter().map(PathBuf::as_path).collect();
    while let Some(next) = pending.pop() {
        for consumer in reverse.get(next).into_iter().flatten() {
            if !providers.contains(*consumer) && found.insert(consumer.to_path_buf()) {
                pending.push(consumer);
            }
        }
    }
    found
}
