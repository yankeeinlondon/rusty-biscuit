//! The search behind [`package_references`](super::package_references):
//! candidate selection, per-site evidence rules, resolver lookups, dangling
//! checks against a base package, and the breadth-first walk to deeper
//! dependents.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use rayon::prelude::*;

use super::inventory::{InaccessibleSource, InventoryFile, PackageInventory};
use super::resolver::{
    self, ImplClause, Lookup, LookupResult, PackageResolver, PlacementIdentity, PlacementKey, ResolutionLimit, ResolverContext, ResolverFamily,
    ResolverInput, RouteKind, RouteStep, Target, UnresolvedContext, UseSite,
};
use super::{
    ConfigLimit, Dependent, DependentLimit, DependentOwner, EvidenceKind, EvidenceSite, LimitedFile, NAME_ONLY_LIST_LIMIT,
    NameOnlyCount, ReferenceSeed, SeedDependents, Tier, imported_name,
};
use crate::analysis::name_identity;
use crate::blast_radius::UnplacedReason;
use crate::change::CachePolicy;
use crate::error::TreeHuggerError;
use crate::file::query::{Capability, SymbolQuery};
use crate::shared::{
    Confidence, FieldAccess, FieldUse, FileSymbolIndex, LimitReason, Occurrence, OccurrenceKind, ProgrammingLanguage, ReexportLimitReason,
    SymbolId, SymbolKindV2, SymbolRecord, SymbolRef, SymbolScope, TextSpan,
};

/// One analyzed file: its index with in-file qualified names.
pub(super) struct Analyzed {
    pub index: FileSymbolIndex,
}

type Analysis = Arc<Result<Analyzed, String>>;

/// One side of a search (the current package, or a base package): its
/// inventory, memoized analyses and resolvers.
pub(super) struct Side<'a> {
    pub inventory: &'a PackageInventory,
    cache: CachePolicy<'a>,
    by_path: HashMap<&'a Path, &'a InventoryFile>,
    /// Declarations, containment and re-exports.
    models: HashMap<PathBuf, Analysis>,
    /// The same plus occurrences.
    full: HashMap<PathBuf, Analysis>,
    pub resolvers: BTreeMap<ResolverFamily, Box<dyn PackageResolver>>,
    /// How completely each family's sources are modeled.
    coverage: BTreeMap<ResolverFamily, ModelCoverage>,
    /// Sources of a searched family that parsed only with recovery
    /// (anywhere in the file, as the package model's parse fact records, or
    /// in forwarding syntax the grammar cannot represent), in path order.
    pub damaged: Vec<LimitedFile>,
    /// Every source known to have parsed only with recovery: `damaged`, and
    /// the search candidates of another family limited by a parse error. A
    /// lookup that consulted one proves nothing.
    recovered: BTreeSet<PathBuf>,
    /// Sources of a searched family that were read but could not be
    /// analyzed, in path order.
    pub failed: Vec<InaccessibleSource>,
    /// Whether searches on this side capture each site's [`SiteTests`] for
    /// a test search. Capturing never changes an ordinary answer.
    pub capture_tests: bool,
}

/// How completely a side's package model holds one family's sources.
///
/// Ordered by severity. A resolver answers only from the sources it was
/// built from, so neither "no target" nor "this target" is a proof while a
/// source it could not see might carry the binding.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
enum ModelCoverage {
    #[default]
    Complete,
    /// A source parsed only with recovery. The damaged part may hold the
    /// route a "no target" answer missed, or a competing binding a target
    /// found through that source would lose to.
    Recovered,
    /// A source could not be read or analyzed: it may hold the route or a
    /// competing declaration.
    Unavailable,
}

/// Whether the package model cannot vouch for the file's declarations and
/// forwarding: its syntax tree parsed only with recovery anywhere
/// ([`FileSymbolIndex::parsed_with_recovery`]), or its re-export report
/// records forwarding syntax the grammar cannot represent.
fn model_damaged(index: &FileSymbolIndex) -> bool {
    index.parsed_with_recovery
        || index.reexports.as_ref().is_some_and(|report| {
            report
                .coverage
                .limits
                .iter()
                .any(|limit| matches!(limit.reason, ReexportLimitReason::ParseError | ReexportLimitReason::GrammarGap))
        })
}

// Flags give every owner its test flags, and the test search its entry
// points.
fn model_query() -> SymbolQuery {
    SymbolQuery::new().capabilities([Capability::Declarations, Capability::Containment, Capability::Reexports, Capability::Flags])
}

fn full_query() -> SymbolQuery {
    SymbolQuery::new().capabilities([
        Capability::Declarations,
        Capability::Containment,
        Capability::Reexports,
        Capability::Flags,
        Capability::Occurrences,
    ])
}

fn analyze(file: &InventoryFile, cache: CachePolicy<'_>, query: &SymbolQuery) -> Analysis {
    if query.requires(Capability::Occurrences) {
        crate::analysis::counters::count_package_occurrence_loads(1);
    }
    let source = file.source.clone();
    let result = match cache {
        CachePolicy::Use(cache) => cache.query(source, query).map(|cached| cached.result),
        CachePolicy::Disabled => source.query(query),
    };
    Arc::new(
        result
            .map(|result| {
                let prefix = result.name_prefix().to_string();
                let mut index = result.index;
                for record in &mut index.symbols {
                    record.identity.qualified_name = in_file_name(&record.identity, &prefix);
                }
                Analyzed { index }
            })
            .map_err(|error: TreeHuggerError| error.to_string()),
    )
}

impl<'a> Side<'a> {
    /// Analyzes every file of `families` for its declarations and builds
    /// their resolvers.
    pub fn build(inventory: &'a PackageInventory, cache: CachePolicy<'a>, families: &BTreeSet<ResolverFamily>) -> Self {
        let by_path = inventory.files.iter().map(|file| (file.path.as_path(), file)).collect();
        let mut side = Self {
            inventory,
            cache,
            by_path,
            models: HashMap::new(),
            full: HashMap::new(),
            resolvers: BTreeMap::new(),
            coverage: BTreeMap::new(),
            damaged: Vec::new(),
            recovered: BTreeSet::new(),
            failed: Vec::new(),
            capture_tests: false,
        };
        if families.is_empty() {
            return side;
        }
        for source in &inventory.inaccessible {
            // A source whose language the path does not tell could belong to
            // any family.
            let affected: Vec<ResolverFamily> = match ProgrammingLanguage::from_path(&source.path) {
                Some(language) => vec![ResolverFamily::of(language)],
                None => families.iter().copied().collect(),
            };
            for family in affected.into_iter().filter(|family| families.contains(family)) {
                side.degrade(family, ModelCoverage::Unavailable);
            }
        }
        let wanted: Vec<&InventoryFile> = inventory
            .files
            .iter()
            .filter(|file| families.contains(&ResolverFamily::of(file.source.language())))
            .collect();
        let query = model_query();
        let analyzed: Vec<(PathBuf, Analysis)> =
            wanted.into_par_iter().map(|file| (file.path.clone(), analyze(file, cache, &query))).collect();
        for (path, analysis) in &analyzed {
            let Some(language) = side.by_path.get(path.as_path()).map(|file| file.source.language()) else { continue };
            match analysis.as_ref() {
                Err(message) => {
                    side.failed.push(InaccessibleSource { path: path.clone(), message: message.clone() });
                    side.degrade(ResolverFamily::of(language), ModelCoverage::Unavailable);
                }
                Ok(analyzed) if model_damaged(&analyzed.index) => {
                    side.damaged.push(LimitedFile { path: path.clone(), reasons: vec![LimitReason::ParseError] });
                    side.recover(path, language);
                }
                Ok(_) => {}
            }
        }
        side.models.extend(analyzed);
        for &family in families {
            let inputs: Vec<ResolverInput<'_>> = inventory
                .files
                .iter()
                .filter(|file| ResolverFamily::of(file.source.language()) == family)
                .filter_map(|file| match side.models.get(&file.path).map(|analysis| analysis.as_ref()) {
                    Some(Ok(analyzed)) => Some(ResolverInput { path: &file.path, source: &file.source, index: &analyzed.index }),
                    _ => None,
                })
                .collect();
            let cx = ResolverContext { scope: &inventory.scope, config: &inventory.config, inventory, files: &inputs };
            let built = resolver::build(family, &cx);
            side.resolvers.insert(family, built);
        }
        side
    }

    pub fn contains(&self, path: &Path) -> bool {
        self.by_path.contains_key(path)
    }

    fn degrade(&mut self, family: ResolverFamily, to: ModelCoverage) {
        let coverage = self.coverage.entry(family).or_default();
        *coverage = (*coverage).max(to);
    }

    fn recover(&mut self, path: &Path, language: ProgrammingLanguage) {
        self.recovered.insert(path.to_path_buf());
        self.degrade(ResolverFamily::of(language), ModelCoverage::Recovered);
    }

    fn coverage(&self, language: ProgrammingLanguage) -> ModelCoverage {
        self.coverage.get(&ResolverFamily::of(language)).copied().unwrap_or_default()
    }

    /// The lookup `resolve` makes with this side's resolver for a reference
    /// in the file at `path`, as far as this side's model proves it (see
    /// [`Side::trusted`]). A resolver that [records the sources it
    /// consulted](PackageResolver::records_consulted) has its answer judged
    /// by those; any other by its family's coverage.
    fn judged(
        &self,
        resolver: &dyn PackageResolver,
        path: &Path,
        language: ProgrammingLanguage,
        resolve: impl FnOnce(&dyn PackageResolver) -> Lookup,
    ) -> Lookup {
        if resolver.records_consulted() {
            let (lookup, consulted) = resolver::consulting(|| resolve(resolver));
            self.trusted(lookup, path, language, Some(&consulted))
        } else {
            self.trusted(resolve(resolver), path, language, None)
        }
    }

    /// `lookup` of a reference in the file at `path` as far as this side's
    /// model proves it: an answer that depends on a source the model lacks,
    /// or holds only in part, is limited.
    ///
    /// A recovered tree can omit the binding a lookup was looking for, or a
    /// competing one, so neither "no target" nor "this target" is a proof
    /// when a source that decided it parsed with recovery. Which sources
    /// decided it is known when the resolver recorded them (`consulted`):
    /// every module whose declarations or forwarding it read, wildcard
    /// branches and redirected forwarders included. Otherwise a "no target"
    /// answer holds only while every source of the family is modeled
    /// completely, and a target only when the using file holds it or its
    /// route names every source that can change it (see
    /// [`Side::route_isolates`]). In every case the using file, the target's
    /// file and each hop must have parsed cleanly.
    fn trusted(&self, lookup: Lookup, path: &Path, language: ProgrammingLanguage, consulted: Option<&BTreeSet<PathBuf>>) -> Lookup {
        let coverage = self.coverage(language);
        let clean = |files: &[&Path]| {
            !files.iter().any(|file| self.parsed_with_recovery(file))
                && consulted.is_none_or(|consulted| !consulted.iter().any(|file| self.parsed_with_recovery(file)))
        };
        let unique_trusted = |target: &Target, route: &[RouteStep]| {
            let modeled = match coverage {
                ModelCoverage::Complete => true,
                ModelCoverage::Unavailable => target.path == path,
                ModelCoverage::Recovered => target.path == path || self.route_isolates(language, target, route),
            };
            let touched: Vec<&Path> =
                [path, target.path.as_path()].into_iter().chain(route.iter().map(|step| step.path.as_path())).collect();
            modeled && clean(&touched)
        };
        let proven = match &lookup {
            Lookup::Missing | Lookup::Outside | Lookup::Local => match coverage {
                ModelCoverage::Complete => clean(&[path]),
                ModelCoverage::Recovered => consulted.is_some() && clean(&[path]),
                ModelCoverage::Unavailable => false,
            },
            Lookup::Unique { target, route } => unique_trusted(target, route),
            Lookup::AgreedModuleTarget { target, routes, context_files } => {
                coverage != ModelCoverage::Unavailable
                    && context_files.iter().all(|file| !self.parsed_with_recovery(file))
                    && routes.iter().all(|route| unique_trusted(target, route))
            }
            Lookup::CompetingModuleTargets(_) => coverage == ModelCoverage::Complete && clean(&[path]),
            Lookup::Limited(_) => true,
        };
        if !proven {
            return Lookup::Limited(ResolutionLimit::IncompleteSources);
        }
        match lookup {
            Lookup::AgreedModuleTarget { target, mut routes, .. } => Lookup::Unique { target, route: routes.swap_remove(0) },
            lookup => lookup,
        }
    }

    /// The placement evidence of a scoped lookup that this side's model
    /// proves (see [`TrustedPlacements`]): none when the ordinary answer
    /// was withheld for incomplete sources, and each context only when its
    /// declaration would be trusted as a unique answer with no recorded
    /// route.
    fn trusted_pairs(
        &self, path: &Path, language: ProgrammingLanguage, judged: &Lookup, scoped: &LookupResult, seed: &Target,
    ) -> TrustedPlacements {
        let mut placements = TrustedPlacements::default();
        if self.withheld(judged, scoped) {
            return placements;
        }
        let trusted = |target: &Target| {
            matches!(
                self.trusted(Lookup::Unique { target: target.clone(), route: Vec::new() }, path, language, None),
                Lookup::Unique { .. }
            )
        };
        placements.undecided.clone_from(&scoped.undecided);
        for edge in &scoped.edges {
            if !trusted(&edge.target) {
                placements.undecided.push(edge.using);
            } else if edge.target == *seed {
                placements.pairs.push((edge.using, Some(edge.endpoint)));
            } else {
                placements.other.push(edge.using);
            }
        }
        placements
    }

    /// The contexts of a scoped lookup where this side's model proves that
    /// nothing binds the use, under the rule that trusts an ordinary
    /// [`Lookup::Missing`].
    fn trusted_absence(&self, path: &Path, language: ProgrammingLanguage, judged: &Lookup, scoped: &LookupResult) -> Vec<PlacementKey> {
        if self.withheld(judged, scoped) || self.trusted(Lookup::Missing, path, language, None) != Lookup::Missing {
            return Vec::new();
        }
        scoped.absent.clone()
    }

    /// Whether the ordinary answer was withheld for incomplete sources
    /// that the scoped lookup did not itself report.
    fn withheld(&self, judged: &Lookup, scoped: &LookupResult) -> bool {
        let withheld = Lookup::Limited(ResolutionLimit::IncompleteSources);
        *judged == withheld && scoped.lookup != withheld
    }

    /// Whether the side's source at `path` parsed only with recovery
    /// anywhere in the file, as the package model (or, for a search
    /// candidate of another family, its occurrence analysis) records. Never
    /// analyzes anything. A path the side does not hold is not.
    fn parsed_with_recovery(&self, path: &Path) -> bool {
        self.recovered.contains(path)
    }

    /// Whether a cross-file route names every source that can change its
    /// answer, so damage elsewhere in the family cannot. True for the
    /// single-chain module routes of ECMAScript, Python and Rust, except
    /// a glob (it merges every module it reaches), a route with no hop
    /// recorded, and a Rust associated item (an `impl` anywhere in the
    /// crate may add a competing one). Other families bind through
    /// package, namespace, include or source sets their routes do not
    /// enumerate, so any recovered source of the family limits them.
    fn route_isolates(&self, language: ProgrammingLanguage, target: &Target, route: &[RouteStep]) -> bool {
        if route.is_empty() || route.iter().any(|step| step.kind == RouteKind::Glob) {
            return false;
        }
        match ResolverFamily::of(language) {
            ResolverFamily::Ecma | ResolverFamily::Python => true,
            ResolverFamily::Rust => self.record(target).is_some_and(|record| {
                record.scope != SymbolScope::Member || matches!(record.kind, SymbolKindV2::Field | SymbolKindV2::EnumVariant)
            }),
            _ => false,
        }
    }

    /// The modeled declaration `target` names.
    pub(super) fn record(&self, target: &Target) -> Option<&SymbolRecord> {
        let analyzed = self.models.get(&target.path)?.as_ref().as_ref().ok()?;
        let mut records = analyzed.index.symbols.iter().filter(|record| target.names(record));
        let record = records.next()?;
        if analyzed.index.language != ProgrammingLanguage::Rust || records.next().is_none() { Some(record) } else { None }
    }

    /// The modeled index of the file at `path` and its source, when it was
    /// analyzed.
    pub(super) fn model(&self, path: &Path) -> Option<(&'a InventoryFile, &FileSymbolIndex)> {
        let file = *self.by_path.get(path)?;
        let analyzed = self.models.get(path)?.as_ref().as_ref().ok()?;
        Some((file, &analyzed.index))
    }

    pub(super) fn resolver(&self, language: ProgrammingLanguage) -> Option<&dyn PackageResolver> {
        self.resolvers.get(&ResolverFamily::of(language)).map(|resolver| resolver.as_ref())
    }

    /// Analyzes `files` with occurrences, once each.
    fn analyze_full(&mut self, files: &[&'a InventoryFile]) {
        let query = full_query();
        let cache = self.cache;
        let missing: Vec<&InventoryFile> = files.iter().copied().filter(|file| !self.full.contains_key(&file.path)).collect();
        let analyzed: Vec<(PathBuf, Analysis)> =
            missing.into_par_iter().map(|file| (file.path.clone(), analyze(file, cache, &query))).collect();
        self.full.extend(analyzed);
    }

    pub fn config_limits(&self) -> Vec<ConfigLimit> {
        self.resolvers.values().flat_map(|resolver| resolver.config_limits()).collect()
    }
}

/// A seed of one search level: a request seed (level 1) or a proven
/// dependent being expanded.
#[derive(Debug, Clone)]
pub(super) struct LevelSeed {
    pub seed: ReferenceSeed,
    /// Other names the seed is reachable by.
    pub aliases: Vec<String>,
    pub target: Target,
}

/// One piece of evidence before grouping.
#[derive(Debug, Clone)]
pub(super) struct RawSite {
    pub tier: Tier,
    pub path: PathBuf,
    pub owner: Option<DependentOwner>,
    /// The owner as a seed, for a deeper search.
    pub owner_seed: Option<ReferenceSeed>,
    pub region: TextSpan,
    pub site: EvidenceSite,
    /// What a test search reads of the site; `None` unless the side
    /// [captures tests](Side::capture_tests).
    pub tests: Option<Box<SiteTests>>,
}

/// A site as the test search reads it: the module placements it connects,
/// and the owner only the test search attributes it to.
#[derive(Debug, Clone)]
pub(super) struct SiteTests {
    /// The tier of the placement pairs: the ordinary tier, or the proven
    /// tier when only some module contexts prove the seed (the ordinary
    /// answer then stays name-only). The `uncertain` placements are always
    /// name-only.
    pub tier: Tier,
    /// Proven (use, declaration) placement pairs. A `None` declaration
    /// placement is a removed seed's, which is in the base: the use
    /// placement binds nothing now, and the pinned base proves the removed
    /// declaration in a placement of the same identity.
    pub pairs: Vec<(PlacementKey, Option<PlacementKey>)>,
    /// The site's own placements. A proof is never widened to them.
    pub contexts: Vec<PlacementKey>,
    /// Placements proven to bind another declaration: never a name-only
    /// candidate.
    pub excluded: Vec<PlacementKey>,
    /// Beside proven placement evidence (`pairs`, or a `route_unresolved`
    /// proof): the use placements no answer decides. Each may bind the
    /// seed, so it is a name-only candidate of its own; a proof in another
    /// placement never raises it.
    pub uncertain: Vec<PlacementKey>,
    /// Every context the site's placements do not cover: those of its
    /// file's module graph (a limited mount, possibly hidden modules), and
    /// its `route_unresolved`.
    pub unresolved: Vec<UnresolvedContext>,
    /// The [`UnplacedReason::UnprovenModuleRoute`] contexts of this site's
    /// own lookup: a proof without a placement pair (a removed seed's route
    /// that changed, a binding proven without its module contexts). Unlike
    /// the file's graph-level contexts, these count the site even beside
    /// followed placements.
    pub route_unresolved: Vec<UnresolvedContext>,
    /// For a site without an ordinary owner: the innermost callable whose
    /// declaration contains it, as the test search attributes it.
    pub owner: Option<(DependentOwner, ReferenceSeed, TextSpan)>,
    /// An ownerless site inside an import declaration.
    pub import: bool,
}

/// What one search level found: sites per level seed, and the files that
/// limited it.
pub(super) struct LevelResult {
    pub sites: Vec<Vec<RawSite>>,
    pub limited: Vec<LimitedFile>,
    pub inaccessible: Vec<InaccessibleSource>,
}

/// Searches the direct dependents of `seeds` in `current`. `base` (when
/// given) traces surviving uses of removed seeds through the base package.
pub(super) fn search_level(current: &mut Side<'_>, base: Option<&Side<'_>>, seeds: &[LevelSeed]) -> LevelResult {
    search_level_in(current, base, seeds, None)
}

/// As [`search_level`], judging only the candidate files in `only` when
/// given. The disposable symbol index trial uses it to rebuild one file's
/// outgoing evidence over the whole package model.
pub(super) fn search_level_in(
    current: &mut Side<'_>, base: Option<&Side<'_>>, seeds: &[LevelSeed], only: Option<&BTreeSet<PathBuf>>,
) -> LevelResult {
    let inventory = current.inventory;
    let mut result = LevelResult { sites: vec![Vec::new(); seeds.len()], limited: Vec::new(), inaccessible: Vec::new() };
    if seeds.is_empty() {
        return result;
    }
    crate::analysis::counters::count_package_search_seeds(seeds.len());
    let level = LevelNames::build(&inventory.files, seeds);
    let relevant: Vec<(&InventoryFile, &LanguageSeeds)> = inventory
        .files
        .iter()
        .filter(|file| only.is_none_or(|only| only.contains(&file.path)))
        .filter_map(|file| level.languages.get(&file.source.language()).map(|seeds| (file, seeds)))
        .collect();
    if relevant.is_empty() {
        return result;
    }
    let answers = match current.cache {
        CachePolicy::Use(cache) => {
            let sources: Vec<_> = relevant.iter().map(|(file, _)| &file.source).collect();
            cache.indexed_name_matches(&sources, &level.requested)
        }
        CachePolicy::Disabled => vec![None; relevant.len()],
    };
    let to_analyze: Vec<(&InventoryFile, &LanguageSeeds)> = relevant
        .into_iter()
        .zip(answers)
        .filter(|((file, seeds), answer)| match answer {
            None => true,
            Some(matched) => seeds.eligible(file, matched.iter().map(String::as_str)),
        })
        .map(|(candidate, _)| candidate)
        .collect();
    if !to_analyze.is_empty() {
        let files: Vec<&InventoryFile> = to_analyze.iter().map(|(file, _)| *file).collect();
        current.analyze_full(&files);
    }

    // Every candidate is judged before any lookup is settled: a candidate
    // that parsed only with recovery may itself carry a route, so it limits
    // what the lookups of the others prove.
    let mut searched: Vec<(&InventoryFile, &LanguageSeeds, Analysis)> = Vec::new();
    for (file, seeds) in to_analyze {
        let analysis = current.full.get(&file.path).cloned().expect("analyzed above");
        let analyzed = match analysis.as_ref() {
            Ok(analyzed) => analyzed,
            Err(message) => {
                result.inaccessible.push(InaccessibleSource { path: file.path.clone(), message: message.clone() });
                continue;
            }
        };
        let index = &analyzed.index;
        let language = index.language;
        let used = index
            .occurrences
            .iter()
            .map(|occurrence| name_identity::key(language, &occurrence.target.name))
            .chain(index.imports.iter().map(|import| name_identity::key(language, imported_name(import))));
        if !seeds.eligible(file, used) {
            continue;
        }
        if index.parsed_with_recovery {
            result.limited.push(LimitedFile { path: file.path.clone(), reasons: vec![LimitReason::ParseError] });
            current.recover(&file.path, language);
            continue;
        }
        searched.push((file, seeds, analysis.clone()));
    }

    let current: &Side<'_> = current;
    // Work totals, published once per level.
    let mut indexed = 0;
    let mut visited = 0;
    for (file, file_seeds, analysis) in &searched {
        let Ok(analyzed) = analysis.as_ref() else { continue };
        let index = &analyzed.index;
        let language = index.language;
        let resolver = current.resolver(language);
        let site = UseSite { path: &file.path, source: &file.source, index };
        let records: HashMap<&SymbolId, &SymbolRecord> = index.symbols.iter().map(|record| (&record.id, record)).collect();
        let cx = FileCx {
            path: &file.path,
            site: &site,
            index,
            records: &records,
            resolver,
            current,
            base: base.and_then(|base| base.resolver(language).map(|resolver| (base, resolver))),
        };
        let evidence = FileEvidence::build(&cx);
        indexed += evidence.indexed;
        for (position, matched) in evidence.matches(file_seeds, &mut visited) {
            collect_sites(&cx, &evidence, &seeds[position], &matched, &mut result.sites[position], &mut visited);
        }
    }
    crate::analysis::counters::count_package_evidence_index_entries(indexed);
    crate::analysis::counters::count_package_evidence_match_entries(visited);
    result
}

/// Everything one candidate file's evidence rules read.
struct FileCx<'c> {
    path: &'c Path,
    site: &'c UseSite<'c>,
    index: &'c FileSymbolIndex,
    records: &'c HashMap<&'c SymbolId, &'c SymbolRecord>,
    resolver: Option<&'c dyn PackageResolver>,
    current: &'c Side<'c>,
    base: Option<(&'c Side<'c>, &'c dyn PackageResolver)>,
}

/// How a site's resolver lookup settles it for one seed.
enum Settled {
    /// Proven to bind the seed (or, for a removed seed, its base
    /// declaration).
    Proven { tier: Tier, route: Vec<RouteStep> },
    /// Not proven: kept as name-only, with the reason when a resolver gave
    /// one.
    Unproven(Option<ResolutionLimit>),
    /// Proven to bind something else, or nothing.
    Excluded,
}

/// A side's trusted reading of one scoped lookup's module contexts.
#[derive(Debug, Default)]
struct TrustedPlacements {
    /// (use, declaration) placements that bind the seed. A pair's endpoint
    /// is the declaration's placement.
    pairs: Vec<(PlacementKey, Option<PlacementKey>)>,
    /// Use placements that bind another declaration.
    other: Vec<PlacementKey>,
    /// Use placements neither proven nor excluded: the context's own
    /// answer is limited, or its declaration is not trusted.
    undecided: Vec<PlacementKey>,
}

/// What a test search keeps of one site's lookup (see [`SiteTests`]).
#[derive(Debug, Default)]
struct Captured {
    pairs: Vec<(PlacementKey, Option<PlacementKey>)>,
    /// Use placements proven to bind another declaration.
    excluded: Vec<PlacementKey>,
    /// Use placements whose proof has no compatible route.
    unresolved: Vec<UnresolvedContext>,
    /// Beside a proven context, the use placements no answer decides.
    undecided: Vec<PlacementKey>,
}

/// Settles one site's lookup for the ordinary report and, when the side
/// captures tests, records its placement evidence in `captured`. The
/// ordinary answer is the same either way: placement evidence never
/// changes it.
fn settle_lookup(
    cx: &FileCx<'_>,
    seed: &LevelSeed,
    resolver: &dyn PackageResolver,
    resolve: impl Fn(&dyn PackageResolver) -> Lookup,
    captured: &mut Captured,
) -> Settled {
    if !cx.current.capture_tests {
        let lookup = cx.current.judged(resolver, cx.path, cx.index.language, &resolve);
        return settle_answer(cx, seed, lookup, &resolve);
    }
    let language = cx.index.language;
    let (lookup, scoped) = capturing(cx.current, resolver, cx, &resolve);
    let trusted = cx.current.trusted_pairs(cx.path, language, &lookup, &scoped, &seed.target);
    captured.excluded = trusted.other;
    if seed.seed.id.is_some() {
        captured.pairs = trusted.pairs;
    } else {
        let absent = cx.current.trusted_absence(cx.path, language, &lookup, &scoped);
        (captured.pairs, captured.unresolved) = removed_pairs(cx, seed, resolver, &absent, &resolve);
    }
    // Beside a proven context, one the resolver cannot decide may bind the
    // seed too: a name-only candidate in its own placement, never proven by
    // the other context's answer.
    if !captured.pairs.is_empty() || !captured.unresolved.is_empty() {
        captured.undecided = trusted.undecided;
    }
    settle_answer(cx, seed, lookup, &resolve)
}

/// `side`'s judged answer to `resolve` for a use in `cx`, and the scoped
/// placement evidence behind it.
fn capturing(
    side: &Side<'_>, resolver: &dyn PackageResolver, cx: &FileCx<'_>, resolve: &impl Fn(&dyn PackageResolver) -> Lookup,
) -> (Lookup, LookupResult) {
    let mut scoped = None;
    let lookup = side.judged(resolver, cx.path, cx.index.language, |resolver| {
        let result = resolver.resolve_capturing(cx.site, &mut || resolve(resolver));
        let lookup = result.lookup.clone();
        scoped = Some(result);
        lookup
    });
    let scoped = scoped.unwrap_or_else(|| LookupResult {
        lookup: lookup.clone(),
        edges: Vec::new(),
        absent: Vec::new(),
        undecided: Vec::new(),
        unresolved: Vec::new(),
    });
    (lookup, scoped)
}

/// The placement pairs of a use of a removed seed: a current use
/// placement `absent` proves unbound pairs (with any declaration
/// placement, as the declaration is in the base) only when the pinned base
/// proves the removed declaration in a placement of the same
/// [identity](PlacementIdentity), so a shared file never transfers one
/// route's historical proof to another. While the base proves it anywhere,
/// an unbound placement without that partner (the route moved to another
/// target, or its module was renamed) is unresolved.
fn removed_pairs(
    cx: &FileCx<'_>, seed: &LevelSeed, resolver: &dyn PackageResolver, absent: &[PlacementKey],
    resolve: &impl Fn(&dyn PackageResolver) -> Lookup,
) -> (Vec<(PlacementKey, Option<PlacementKey>)>, Vec<UnresolvedContext>) {
    let Some((base, base_resolver)) = cx.base else { return Default::default() };
    if absent.is_empty() || !base.contains(cx.path) {
        return Default::default();
    }
    let (lookup, scoped) = capturing(base, base_resolver, cx, resolve);
    let proving = base.trusted_pairs(cx.path, cx.index.language, &lookup, &scoped, &seed.target).pairs;
    let proven: Vec<PlacementIdentity> = proving.iter().filter_map(|&(using, _)| base_resolver.placement_identity(using)).collect();
    if proven.is_empty() {
        return Default::default();
    }
    let mut pairs = Vec::new();
    let mut unresolved = Vec::new();
    for &using in absent {
        if resolver.placement_identity(using).is_some_and(|identity| proven.contains(&identity)) {
            pairs.push((using, None));
        } else {
            unresolved.push(UnresolvedContext { target: Some(using.target), reason: UnplacedReason::UnprovenModuleRoute });
        }
    }
    (pairs, unresolved)
}

fn settle_answer(cx: &FileCx<'_>, seed: &LevelSeed, lookup: Lookup, resolve: &impl Fn(&dyn PackageResolver) -> Lookup) -> Settled {
    let target = &seed.target;
    // A public removed seed can omit its original ID. Equal spelling
    // among several Rust records leaves the base declaration uncertain.
    let unknown_base_id = |found: &Target| {
        target.id.is_none() && found.id.is_some() && found.path == target.path && found.qualified_name == target.qualified_name
    };
    let base_matches = |found: &Target| found == target || unknown_base_id(found);
    let same_file = cx.path == seed.seed.file;
    let tier = if same_file { Tier::Established } else { Tier::Resolved };
    match lookup {
        Lookup::Unique { target: found, route } if seed.seed.id.is_some() && &found == target => Settled::Proven { tier, route },
        Lookup::Unique { .. } | Lookup::Local => Settled::Excluded,
        Lookup::Outside if seed.seed.id.is_some() => Settled::Excluded,
        // The base can rule out an unrelated outside use, but an outside
        // current route never supplies the absence needed for dangling.
        Lookup::Outside => match base_lookup(cx, resolve) {
            Some(Lookup::Unique { target: found, .. }) if !base_matches(&found) => Settled::Excluded,
            Some(Lookup::CompetingModuleTargets(found)) if !found.iter().any(base_matches) => Settled::Excluded,
            Some(Lookup::Outside | Lookup::Local | Lookup::Missing) => Settled::Excluded,
            _ => Settled::Unproven(Some(ResolutionLimit::OutsideScope)),
        },
        Lookup::Limited(ResolutionLimit::OutsideScope)
            if seed.seed.id.is_none() && cx.index.language == ProgrammingLanguage::Rust =>
        {
            match base_lookup(cx, resolve) {
                Some(Lookup::Unique { target: found, .. }) if !base_matches(&found) => Settled::Excluded,
                Some(Lookup::CompetingModuleTargets(found)) if !found.iter().any(base_matches) => Settled::Excluded,
                _ => Settled::Unproven(Some(ResolutionLimit::OutsideScope)),
            }
        }
        Lookup::Limited(limit) => Settled::Unproven(Some(limit)),
        Lookup::AgreedModuleTarget { .. } => unreachable!("source validation settles agreeing module targets"),
        Lookup::CompetingModuleTargets(found) => {
            let relevant = if seed.seed.id.is_some() {
                found.contains(target)
            } else {
                match base_lookup(cx, resolve) {
                    Some(Lookup::Unique { target: found, .. }) => base_matches(&found),
                    Some(Lookup::CompetingModuleTargets(found)) => found.iter().any(base_matches),
                    Some(Lookup::Outside | Lookup::Local | Lookup::Missing) => false,
                    Some(Lookup::AgreedModuleTarget { .. }) => unreachable!("source validation settles agreeing module targets"),
                    Some(Lookup::Limited(_)) | None => true,
                }
            };
            if relevant {
                Settled::Unproven(Some(ResolutionLimit::AmbiguousModuleRoute))
            } else {
                Settled::Excluded
            }
        }
        Lookup::Missing if seed.seed.id.is_some() => Settled::Excluded,
        // A removed seed: nothing binds the use now. It is dangling when the
        // base package binds it uniquely to the removed declaration.
        Lookup::Missing => match base_lookup(cx, resolve) {
            None => Settled::Unproven(None),
            Some(Lookup::Unique { target: found, route }) if &found == target => Settled::Proven { tier, route },
            Some(Lookup::Unique { target: found, .. }) if unknown_base_id(&found) => {
                Settled::Unproven(Some(ResolutionLimit::MultipleMemberCandidates))
            }
            Some(Lookup::Limited(limit)) => Settled::Unproven(Some(limit)),
            Some(Lookup::CompetingModuleTargets(found)) if found.iter().any(base_matches) => {
                Settled::Unproven(Some(ResolutionLimit::AmbiguousModuleRoute))
            }
            Some(_) => Settled::Excluded,
        },
    }
}

/// The base lookup of a current use, or `None` when there is no base side;
/// a use in a file the base package did not have cannot be dangling.
fn base_lookup(cx: &FileCx<'_>, resolve: impl FnOnce(&dyn PackageResolver) -> Lookup) -> Option<Lookup> {
    let (side, resolver) = cx.base?;
    if !side.contains(cx.path) {
        return Some(Lookup::Limited(ResolutionLimit::ModuleNotInTree));
    }
    Some(side.judged(resolver, cx.path, cx.index.language, resolve))
}

/// How one seed reaches one evidence name of a file.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Reach {
    /// The name is the seed's declared name.
    declared: bool,
    /// The name is one of the seed's re-export spellings.
    exposed: bool,
    /// The name is a local alias of one of the seed's names: an aliased
    /// import, a renamed module-bound local, or a computed one (an alias of
    /// every seed).
    alias: bool,
    /// The name is a local a resolver binds to a module member.
    bound: bool,
}

/// A declared relation target, with the record that declares it.
struct RelationEntry<'e> {
    record: &'e SymbolRecord,
    kind: EvidenceKind,
    target: &'e SymbolRef,
    span: &'e TextSpan,
    looked_up: &'e str,
}

/// The ordinals of one file's evidence written with one normalized name.
#[derive(Default)]
struct EvidenceGroup {
    impls: Vec<usize>,
    relations: Vec<usize>,
    occurrences: Vec<usize>,
    fields: Vec<usize>,
}

/// One eligible file's evidence indexed by normalized name, built once per
/// file and level so that matching visits only the evidence a seed can
/// reach. An ordinal is the entry's position in its original collection
/// (relations in non-member then member record order, `Extends` before
/// `Implements`), which is the order evidence settles in.
struct FileEvidence<'e> {
    impls: &'e [ImplClause],
    relations: Vec<RelationEntry<'e>>,
    groups: HashMap<String, EvidenceGroup>,
    /// The names each local alias stands for: an aliased import's original
    /// name, a renamed module-bound local's member.
    origins: HashMap<String, Vec<String>>,
    /// Module-bound locals of a computed member, which alias every seed.
    computed: HashSet<String>,
    module_bound: HashSet<String>,
    /// Entries examined while building, rejected ones included.
    indexed: usize,
}

impl<'e> FileEvidence<'e> {
    fn build(cx: &FileCx<'e>) -> Self {
        let language = cx.index.language;
        let key = |name: &str| name_identity::key(language, name).into_owned();
        let mut evidence = Self {
            impls: &[],
            relations: Vec::new(),
            groups: HashMap::new(),
            origins: HashMap::new(),
            computed: HashSet::new(),
            module_bound: HashSet::new(),
            indexed: 0,
        };
        // `use a::parse as p` makes `p` a use of the import.
        for import in &cx.index.imports {
            evidence.indexed += 1;
            if import.alias.is_some() {
                evidence.origins.entry(key(&import.name)).or_default().push(key(imported_name(import)));
            }
        }
        // Locals a resolver binds to a module member without an import
        // record (CommonJS destructuring of `require`): every use is looked
        // up, and a renamed one is an alias of its member.
        if let Some(resolver) = cx.resolver {
            for (local, member) in resolver.module_locals(cx.site) {
                evidence.indexed += 1;
                let local = key(&local);
                match member {
                    Some(member) => evidence.origins.entry(local.clone()).or_default().push(key(&member)),
                    None => {
                        evidence.computed.insert(local.clone());
                    }
                }
                evidence.module_bound.insert(local);
            }
            evidence.impls = resolver.impl_clauses(cx.site);
        }
        let text = cx.site.source.source();
        for (ordinal, clause) in evidence.impls.iter().enumerate() {
            evidence.indexed += 1;
            let looked_up =
                text.get(clause.span.start_byte as usize..clause.span.end_byte as usize).expect("span from the same source");
            evidence.groups.entry(key(looked_up)).or_default().impls.push(ordinal);
        }
        let records = cx.index.symbols.iter().filter(|record| record.scope != SymbolScope::Member);
        let members = cx.index.symbols.iter().filter(|record| record.scope == SymbolScope::Member);
        for record in records.chain(members) {
            let relations = [(EvidenceKind::Extends, &record.relations.extends), (EvidenceKind::Implements, &record.relations.implements)];
            for (kind, targets) in relations {
                // The Rust impl summary may repeat or omit clause sites, so
                // only the authored header supplies the relation.
                if language == ProgrammingLanguage::Rust && kind == EvidenceKind::Implements {
                    continue;
                }
                for target in targets {
                    evidence.indexed += 1;
                    let Some(span) = target.source_span.as_ref() else { continue };
                    let looked_up = terminal_name(cx, target);
                    evidence.groups.entry(key(looked_up)).or_default().relations.push(evidence.relations.len());
                    evidence.relations.push(RelationEntry { record, kind, target, span, looked_up });
                }
            }
        }
        for (ordinal, occurrence) in cx.index.occurrences.iter().enumerate() {
            evidence.indexed += 1;
            let group = evidence.groups.entry(key(&occurrence.target.name)).or_default();
            if occurrence.field_use.is_some() {
                group.fields.push(ordinal);
            } else {
                group.occurrences.push(ordinal);
            }
        }
        evidence
    }

    /// The evidence each of `seeds` reaches, by seed position in input
    /// order, each list in ordinal order. Only populated groups are visited:
    /// a seed the file never names costs nothing.
    fn matches(&self, seeds: &LanguageSeeds, visited: &mut usize) -> BTreeMap<usize, SeedEvidence> {
        let mut by_seed: BTreeMap<usize, SeedEvidence> = BTreeMap::new();
        let mut reached: BTreeMap<usize, Reach> = BTreeMap::new();
        for (name, group) in &self.groups {
            *visited += 1;
            reached.clear();
            for &(position, roles) in seeds.names.get(name).into_iter().flatten() {
                let reach = reached.entry(position).or_default();
                reach.declared |= roles.declared;
                reach.exposed |= roles.exposed;
            }
            // An alias applies to the seed's own names only; alias chains
            // are not followed.
            for origin in self.origins.get(name).into_iter().flatten() {
                *visited += 1;
                for &(position, _) in seeds.names.get(origin).into_iter().flatten() {
                    reached.entry(position).or_default().alias = true;
                }
            }
            if self.computed.contains(name) {
                for &position in &seeds.positions {
                    reached.entry(position).or_default().alias = true;
                }
            }
            if reached.is_empty() {
                continue;
            }
            let bound = self.module_bound.contains(name);
            for (&position, &reach) in &reached {
                let reach = Reach { bound, ..reach };
                let seed = by_seed.entry(position).or_default();
                seed.impls.extend(group.impls.iter().map(|&ordinal| (ordinal, reach)));
                seed.relations.extend(group.relations.iter().map(|&ordinal| (ordinal, reach)));
                seed.occurrences.extend(group.occurrences.iter().map(|&ordinal| (ordinal, reach)));
                *visited += group.impls.len() + group.relations.len() + group.occurrences.len();
                // A field use is evidence for the field's declared name alone.
                if reach.declared {
                    seed.fields.extend(&group.fields);
                    *visited += group.fields.len();
                }
            }
        }
        // Groups come in hash order; precedence is the original order.
        for seed in by_seed.values_mut() {
            seed.impls.sort_unstable_by_key(|&(ordinal, _)| ordinal);
            seed.relations.sort_unstable_by_key(|&(ordinal, _)| ordinal);
            seed.occurrences.sort_unstable_by_key(|&(ordinal, _)| ordinal);
            seed.fields.sort_unstable();
        }
        by_seed
    }
}

/// The evidence of one file one seed reaches, by ordinal into the
/// [`FileEvidence`] collections.
#[derive(Default)]
struct SeedEvidence {
    impls: Vec<(usize, Reach)>,
    relations: Vec<(usize, Reach)>,
    occurrences: Vec<(usize, Reach)>,
    fields: Vec<usize>,
}

fn collect_sites(
    cx: &FileCx<'_>,
    evidence: &FileEvidence<'_>,
    seed: &LevelSeed,
    matched: &SeedEvidence,
    out: &mut Vec<RawSite>,
    visited: &mut usize,
) {
    let language = cx.index.language;
    let reference = &seed.seed;
    let own_file = reference.id.is_some() && cx.path == reference.file;
    let mut seen: HashMap<u32, usize> = HashMap::new();
    let mut push = |out: &mut Vec<RawSite>, site: RawSite| match seen.get(&site.site.span.start_byte) {
        Some(&at) => {
            if site.tier < out[at].tier {
                out[at] = site;
            }
        }
        None => {
            seen.insert(site.site.span.start_byte, out.len());
            out.push(site);
        }
    };

    // Both sources of relation evidence reserve their terminal names before
    // occurrences are collected.
    let mut proven_terminals: Vec<TextSpan> = Vec::new();
    for &(ordinal, reach) in &matched.impls {
        let clause = &evidence.impls[ordinal];
        let looked_up = cx.site.source.source()
            .get(clause.span.start_byte as usize..clause.span.end_byte as usize)
            .expect("span from the same source");
        let occurrence = written_occurrence(language, &clause.span, looked_up, &cx.index.occurrences, visited);
        let resolver = cx.resolver.expect("impl clauses come from the resolver");
        let binding = |resolver: &dyn PackageResolver| {
            resolver.resolve_impl_path(cx.site, clause.span.start_byte, &clause.trait_path)
        };
        let mut captured = Captured::default();
        let mut lexical = false;
        let (tier, route, limit) = match settle_lookup(cx, seed, resolver, binding, &mut captured) {
            Settled::Proven { tier, route } => (tier, route, None),
            Settled::Unproven(limit) => {
                if own_file && limit != Some(ResolutionLimit::ConditionalDeclaration) && occurrence.is_some_and(|site| {
                    site.confidence == Confidence::Scoped && site.target.id.as_ref() == reference.id.as_ref()
                }) {
                    lexical = true;
                    (Tier::Established, Vec::new(), None)
                } else {
                    if reach.exposed || (reach.alias && !reach.declared) {
                        continue;
                    }
                    (Tier::NameOnly, Vec::new(), limit)
                }
            }
            Settled::Excluded => continue,
        };
        let (owner, owner_seed, region) = match impl_owner(cx, resolver, clause) {
            Some(record) => owned_by(cx, record),
            None => (None, None, occurrence.map_or_else(|| clause.span.clone(), |site| site.owner_span.clone())),
        };
        if tier != Tier::NameOnly {
            proven_terminals.push(clause.span.clone());
        }
        let tests = site_tests(cx, seed, tier, &clause.span, owner.is_none(), captured, lexical);
        push(out, RawSite {
            tier,
            path: cx.path.to_path_buf(),
            owner,
            owner_seed,
            region,
            site: EvidenceSite {
                kind: EvidenceKind::Implements, written: clause.written.clone(), span: clause.span.clone(),
                route, limit, field_access: None,
            },
            tests,
        });
    }

    for &(ordinal, reach) in &matched.relations {
        // A base is identified by the terminal name it writes (`Shape` in
        // `geo::Shape<u8>` or `Geo /* c */ . Shape`), or by a local alias
        // of it (`GeoShape` after `import { Shape as GeoShape }`); the
        // resolver proves which declaration the path names.
        let RelationEntry { record, kind, target, span, looked_up } = evidence.relations[ordinal];
        let file_local = match (&target.id, own_file) {
            (Some(id), true) if Some(id) == reference.id.as_ref() => Some(Tier::Established),
            (Some(_), _) => None,
            (None, _) => Some(Tier::NameOnly),
        };
        let Some(file_local) = file_local else { continue };
        let written = target.name.clone();
        let occurrence = written_occurrence(language, span, looked_up, &cx.index.occurrences, visited);
        let mut captured = Captured::default();
        let lexical = file_local != Tier::NameOnly;
        let (tier, route, limit) = match file_local {
            Tier::NameOnly => match cx.resolver {
                Some(resolver) => {
                    let resolve = |resolver: &dyn PackageResolver| {
                        relation_lookup(resolver, cx.site, record, target, occurrence)
                    };
                    match settle_lookup(cx, seed, resolver, resolve, &mut captured) {
                        Settled::Proven { tier, route } => (tier, route, None),
                        Settled::Excluded => continue,
                        Settled::Unproven(limit) => (Tier::NameOnly, Vec::new(), limit),
                    }
                }
                None => (Tier::NameOnly, Vec::new(), None),
            },
            tier => (tier, Vec::new(), None),
        };
        // A written qualifier excludes only what no resolver limited:
        // a limit says the name may reach the seed by a route the
        // resolver cannot follow (PHP's `class_alias`).
        // Only a proof follows an alias, as for an occurrence.
        if tier == Tier::NameOnly
            && (reach.exposed
                || (reach.alias && !reach.declared)
                || (limit.is_none() && qualifier_excludes(reference, &written)))
        {
            continue;
        }
        // A clause outside the member's declaration belongs to its
        // written region unless a type record already gave it an owner.
        let header = (record.scope == SymbolScope::Member && !within(span, &record.source.declaration_span))
            .then_some(occurrence)
            .flatten();
        let (owner, owner_seed, region) = match header {
            Some(occurrence) => attribute(cx, occurrence.owner.as_ref(), &occurrence.owner_span, span),
            None => owned_by(cx, record),
        };
        if tier != Tier::NameOnly {
            proven_terminals.push(span.clone());
        }
        let tests = site_tests(cx, seed, tier, span, owner.is_none(), captured, lexical);
        push(out, RawSite {
            tier,
            path: cx.path.to_path_buf(),
            owner,
            owner_seed,
            region,
            site: EvidenceSite { kind, written, span: span.clone(), route, limit, field_access: None },
            tests,
        });
    }

    // A field use is a field's evidence alone, read below; a shorthand's
    // value is its own occurrence at the same span.
    for &(ordinal, reach) in &matched.occurrences {
        let occurrence = &cx.index.occurrences[ordinal];
        // A positive trait token always goes through the clause lookup.
        if evidence.impls.binary_search_by_key(&occurrence.span.start_byte, |clause| clause.span.start_byte).is_ok() {
            continue;
        }
        let resolved = cx.resolver.is_some();
        let Some(file_local) = occurrence_tier(reference, own_file, occurrence, reach.alias && !resolved, reach.bound, resolved)
        else {
            continue;
        };
        let written = occurrence.target.qualified_name.clone().unwrap_or_else(|| occurrence.target.name.clone());
        let mut captured = Captured::default();
        let lexical = file_local != Tier::NameOnly;
        let (tier, route, limit) = match file_local {
            Tier::NameOnly => match cx.resolver {
                Some(resolver) => {
                    match settle_lookup(cx, seed, resolver, |resolver| resolver.resolve(cx.site, occurrence), &mut captured) {
                        Settled::Proven { tier, route } => (tier, route, None),
                        Settled::Excluded => continue,
                        Settled::Unproven(limit) => (Tier::NameOnly, Vec::new(), limit),
                    }
                }
                None => (Tier::NameOnly, Vec::new(), None),
            },
            tier => (tier, Vec::new(), None),
        };
        if tier == Tier::NameOnly {
            // Only a proof follows a re-export alias; a same-spelled name
            // alone is no evidence for it.
            if reach.exposed && !reach.declared && !reach.alias {
                continue;
            }
            // The same holds for a local alias the file-local lookup left
            // unbound (Python's `P()` after `from m import Point as P`).
            if reach.alias && !reach.declared && occurrence.import_span.is_none() && !reach.bound {
                continue;
            }
            if (occurrence.kind == OccurrenceKind::Call && !callable(reference.kind))
                || (limit.is_none() && qualifier_excludes(reference, &written))
                || receiver_excludes(reference, language, occurrence, &written)
                || qualifies_another(reference, occurrence, &written, &cx.index.occurrences, visited)
                || qualifies_proven_clause(cx, occurrence, &proven_terminals)
            {
                continue;
            }
        }
        let (owner, owner_seed, region) = attribute(cx, occurrence.owner.as_ref(), &occurrence.owner_span, &occurrence.span);
        let kind = match occurrence.kind {
            OccurrenceKind::Call => EvidenceKind::Call,
            OccurrenceKind::Usage => EvidenceKind::Usage,
        };
        let tests = site_tests(cx, seed, tier, &occurrence.span, owner.is_none(), captured, lexical);
        push(out, RawSite {
            tier,
            path: cx.path.to_path_buf(),
            owner,
            owner_seed,
            region,
            site: EvidenceSite { kind, written, span: occurrence.span.clone(), route, limit, field_access: None },
            tests,
        });
    }

    // Field uses: only a resolver proves the field, from a written type.
    for &ordinal in &matched.fields {
        let occurrence = &cx.index.occurrences[ordinal];
        let field = occurrence.field_use.as_ref().expect("indexed as a field use");
        let mut captured = Captured::default();
        let (tier, route, limit) = match cx.resolver {
            Some(resolver) => {
                match settle_lookup(cx, seed, resolver, |resolver| resolver.resolve(cx.site, occurrence), &mut captured) {
                    Settled::Proven { tier, route } => (tier, route, None),
                    Settled::Excluded => continue,
                    Settled::Unproven(limit) => (Tier::NameOnly, Vec::new(), limit),
                }
            }
            None => (Tier::NameOnly, Vec::new(), None),
        };
        let written = written_field(language, occurrence, field);
        let (owner, owner_seed, region) = attribute(cx, occurrence.owner.as_ref(), &occurrence.owner_span, &occurrence.span);
        let tests = site_tests(cx, seed, tier, &occurrence.span, owner.is_none(), captured, false);
        push(out, RawSite {
            tier,
            path: cx.path.to_path_buf(),
            owner,
            owner_seed,
            region,
            site: EvidenceSite {
                kind: EvidenceKind::Usage,
                written,
                span: occurrence.span.clone(),
                route,
                limit,
                field_access: Some(field.access),
            },
            tests,
        });
    }
}

/// What a test search reads of one kept site at `span` (see [`SiteTests`]),
/// when the side captures it. `captured` is the lookup's placement
/// evidence; `lexical` marks a binding the file's own scope proved, whose
/// pairs are the shared routes of the use and the seed's declaration.
fn site_tests(
    cx: &FileCx<'_>,
    seed: &LevelSeed,
    tier: Tier,
    span: &TextSpan,
    ownerless: bool,
    captured: Captured,
    lexical: bool,
) -> Option<Box<SiteTests>> {
    if !cx.current.capture_tests {
        return None;
    }
    let Some(resolver) = cx.resolver else {
        return Some(Box::new(SiteTests {
            tier,
            pairs: Vec::new(),
            contexts: Vec::new(),
            excluded: Vec::new(),
            uncertain: Vec::new(),
            unresolved: vec![UnresolvedContext { target: None, reason: UnplacedReason::UnsupportedLanguage }],
            route_unresolved: Vec::new(),
            owner: ownerless.then(|| test_owner(cx, span)).flatten(),
            import: false,
        }));
    };
    let (contexts, mut unresolved) = resolver.site_placements(cx.site, span.start_byte);
    let mut test_tier = tier;
    let mut route_unresolved = Vec::new();
    let mut uncertain = Vec::new();
    let pairs = if lexical {
        let declared = cx.current.record(&seed.target).map(|record| {
            record.source.name_span.as_ref().map_or(record.source.declaration_span.start_byte, |name| name.start_byte)
        });
        match declared {
            Some(declared) => {
                let (pairs, lexical_unresolved) = resolver.lexical_pairs(cx.site, span.start_byte, declared);
                unresolved = lexical_unresolved;
                pairs.into_iter().map(|(using, endpoint)| (using, Some(endpoint))).collect()
            }
            None => Vec::new(),
        }
    } else {
        let pairs = captured.pairs;
        // Some module contexts prove the seed while others disagree: the
        // ordinary answer stays name-only, the proven placements do not (the
        // undecided ones stay name-only in `uncertain`).
        if tier == Tier::NameOnly && !pairs.is_empty() {
            test_tier = if cx.path == seed.seed.file { Tier::Established } else { Tier::Resolved };
        }
        route_unresolved = captured.unresolved;
        uncertain = captured.undecided;
        uncertain.sort_unstable();
        uncertain.dedup();
        if test_tier != Tier::NameOnly && pairs.is_empty() && route_unresolved.is_empty() {
            route_unresolved.extend(contexts.iter().map(|key| UnresolvedContext {
                target: Some(key.target),
                reason: UnplacedReason::UnprovenModuleRoute,
            }));
        }
        route_unresolved.sort_unstable();
        route_unresolved.dedup();
        unresolved.extend_from_slice(&route_unresolved);
        unresolved.sort_unstable();
        unresolved.dedup();
        pairs
    };
    Some(Box::new(SiteTests {
        tier: test_tier,
        pairs,
        contexts,
        excluded: captured.excluded,
        uncertain,
        unresolved,
        route_unresolved,
        owner: ownerless.then(|| test_owner(cx, span)).flatten(),
        import: ownerless && resolver.in_import(cx.site, span.start_byte),
    }))
}

/// The innermost function, method or constructor whose declaration
/// contains `span`, as a modeled owner (a nested callable maps to its
/// nearest modeled ancestor): the test search's owner of a site the
/// ordinary search leaves ownerless, such as one inside a closure.
fn test_owner(cx: &FileCx<'_>, span: &TextSpan) -> Option<(DependentOwner, ReferenceSeed, TextSpan)> {
    let record = cx
        .index
        .symbols
        .iter()
        .filter(|record| {
            matches!(record.kind, SymbolKindV2::Function | SymbolKindV2::Method | SymbolKindV2::Constructor)
                && within(span, &record.source.declaration_span)
        })
        .min_by_key(|record| record.source.declaration_span.end_byte - record.source.declaration_span.start_byte)?;
    match owned_by(cx, record) {
        (Some(owner), Some(seed), region) => Some((owner, seed, region)),
        _ => None,
    }
}

/// A field use as written, receiver included: Rust without whitespace
/// (`line.start.x`, `Point { x`), Go, C and C++ with each run of
/// whitespace as one space (`p->x`, `((struct Point *)v)->x`,
/// `geo.Point{X`).
fn written_field(language: ProgrammingLanguage, occurrence: &Occurrence, field: &FieldUse) -> String {
    let path = occurrence.target.qualified_name.as_deref().unwrap_or(&occurrence.target.name);
    let spaced = |text: &str| text.split_whitespace().collect::<Vec<_>>().join(" ");
    match (language, field.access) {
        (ProgrammingLanguage::Rust, FieldAccess::Read | FieldAccess::Write) => compact(path),
        (ProgrammingLanguage::Rust, FieldAccess::Initializer | FieldAccess::Pattern) => {
            format!("{} {{ {}", compact(&field.receiver), occurrence.target.name)
        }
        (_, FieldAccess::Read | FieldAccess::Write) => spaced(path),
        (_, FieldAccess::Initializer | FieldAccess::Pattern) => format!("{}{{{}", spaced(&field.receiver), occurrence.target.name),
    }
}

/// `text` without whitespace: a written field use as one token run
/// (`line.start.x`, `Point::<u8>`).
fn compact(text: &str) -> String {
    text.chars().filter(|c| !c.is_whitespace()).collect()
}

/// Whether a file of `file_language` may refer to a declaration of
/// `seed_language`: the same language, or languages that share
/// declarations (JavaScript and TypeScript, C and C++, Bash and Zsh).
pub(super) fn related(seed_language: ProgrammingLanguage, file_language: ProgrammingLanguage) -> bool {
    use ProgrammingLanguage as L;
    let family = |language| match language {
        L::JavaScript | L::TypeScript => 1,
        L::C | L::Cpp => 2,
        L::Bash | L::Zsh => 3,
        _ => 0,
    };
    seed_language == file_language || (family(seed_language) != 0 && family(seed_language) == family(file_language))
}

/// The CommonJS loader: a local destructured from `require('./m')` has no
/// import record, so neither the stored import index nor the used names
/// carry the member's name (`read` in `const { read: parse } = …`).
const MODULE_LOADER: &str = "require";

fn loads_modules_by_call(language: ProgrammingLanguage) -> bool {
    matches!(language, ProgrammingLanguage::JavaScript | ProgrammingLanguage::TypeScript)
}

/// How a seed is reachable by one normalized name.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct NameRoles {
    /// The seed's declared name.
    declared: bool,
    /// One of its re-export spellings.
    exposed: bool,
}

/// The seeds a file of one language may refer to, built once per level.
#[derive(Debug, Default)]
struct LanguageSeeds {
    /// Every compatible seed position, in input order.
    positions: Vec<usize>,
    /// Each name a compatible seed is reachable by, normalized for the
    /// file's language, with the seeds it reaches in input order. Two
    /// seeds can share a name and keep their own positions.
    names: HashMap<String, Vec<(usize, NameRoles)>>,
    /// The compatible seeds' names as authored, for the loader rule's text
    /// check.
    spellings: BTreeSet<String>,
}

impl LanguageSeeds {
    fn build(language: ProgrammingLanguage, seeds: &[LevelSeed]) -> Self {
        let mut built = Self::default();
        for (position, seed) in seeds.iter().enumerate() {
            if !related(seed.seed.language, language) {
                continue;
            }
            built.positions.push(position);
            let roles = std::iter::once((&seed.seed.name, NameRoles { declared: true, exposed: false }))
                .chain(seed.aliases.iter().map(|alias| (alias, NameRoles { declared: false, exposed: true })));
            for (name, role) in roles {
                built.spellings.insert(name.clone());
                let reached = built.names.entry(name_identity::key(language, name).into_owned()).or_default();
                match reached.last_mut() {
                    Some((last, merged)) if *last == position => {
                        merged.declared |= role.declared;
                        merged.exposed |= role.exposed;
                    }
                    _ => reached.push((position, role)),
                }
            }
        }
        built
    }

    /// Whether `file`, whose used and imported names (normalized for its
    /// language) are `names`, may refer to one of these seeds: it uses one
    /// of their names, or it calls the module loader (or a dynamic
    /// `import()`, which no name index records) and its text spells one of
    /// them, so a member it binds may be the seed. The same rule judges
    /// stored and freshly analyzed files.
    fn eligible<N: AsRef<str>>(&self, file: &InventoryFile, names: impl IntoIterator<Item = N>) -> bool {
        let loads = loads_modules_by_call(file.source.language());
        let mut calls_loader = false;
        for name in names {
            let name = name.as_ref();
            if self.names.contains_key(name) {
                return true;
            }
            calls_loader |= loads && name == MODULE_LOADER;
        }
        if !loads {
            return false;
        }
        let text = file.source.source();
        if !calls_loader && !super::ecma::writes_dynamic_import(text) {
            return false;
        }
        self.spellings.iter().any(|spelling| text.contains(spelling.as_str()))
    }
}

/// The names one search level looks up, per file language.
struct LevelNames {
    /// The seeds of each inventory language with a compatible seed.
    languages: HashMap<ProgrammingLanguage, LanguageSeeds>,
    /// The union of every language's normalized names, plus the module
    /// loader when a file that loads modules by call is searched; sorted
    /// and distinct.
    requested: Vec<String>,
}

impl LevelNames {
    /// The names of `seeds` for the languages of `files`.
    fn build(files: &[InventoryFile], seeds: &[LevelSeed]) -> Self {
        let mut languages: HashMap<ProgrammingLanguage, LanguageSeeds> = HashMap::new();
        let mut absent: Vec<ProgrammingLanguage> = Vec::new();
        for file in files {
            let language = file.source.language();
            if languages.contains_key(&language) || absent.contains(&language) {
                continue;
            }
            let built = LanguageSeeds::build(language, seeds);
            if built.positions.is_empty() {
                absent.push(language);
            } else {
                languages.insert(language, built);
            }
        }
        let mut requested: BTreeSet<String> =
            languages.values().flat_map(|seeds| seeds.names.keys().cloned()).collect();
        if languages.keys().any(|language| loads_modules_by_call(*language)) {
            requested.insert(MODULE_LOADER.to_string());
        }
        Self { languages, requested: requested.into_iter().collect() }
    }
}

/// The self type owns the impl only when its own written path establishes
/// a concrete declaration of this file.
fn impl_owner<'a>(cx: &FileCx<'a>, resolver: &dyn PackageResolver, clause: &ImplClause) -> Option<&'a SymbolRecord> {
    let (path, span) = clause.self_type.as_ref()?;
    let lookup = cx.current.judged(resolver, cx.path, cx.index.language, |resolver| {
        resolver.resolve_impl_path(cx.site, span.start_byte, path)
    });
    let is_type = |record: &&SymbolRecord| matches!(record.kind, SymbolKindV2::Type | SymbolKindV2::Class | SymbolKindV2::Enum);
    match lookup {
        Lookup::Unique { target, .. } if target.path == cx.path => {
            let mut records = cx.index.symbols.iter().filter(is_type)
                .filter(|record| target.names(record));
            let record = records.next()?;
            records.next().is_none().then_some(record)
        }
        Lookup::Limited(ResolutionLimit::ModuleNotInTree | ResolutionLimit::UnsupportedConfig | ResolutionLimit::UnmodeledScopeRule) => {
            let start = resolver.local_impl_owner(cx.site, span.start_byte)?;
            cx.index.symbols.iter().filter(is_type).find(|record| {
                record.source.name_span.as_ref().is_some_and(|name| name.start_byte == start)
            })
        }
        _ => None,
    }
}

/// The name a relation's target is identified by: the source text at its
/// recorded terminal name, else (a base without a path, which no
/// occurrence writes) the last segment of its written text.
fn terminal_name<'s>(cx: &FileCx<'s>, target: &'s SymbolRef) -> &'s str {
    target
        .source_span
        .as_ref()
        .and_then(|span| cx.site.source.source().get(span.start_byte as usize..span.end_byte as usize))
        .unwrap_or_else(|| last_segment(&target.name))
}

/// The occurrence that writes a relation's target at `span`: the same token,
/// so its ordinary lookup is the clause's. `visited` counts the occurrences
/// read.
fn written_occurrence<'o>(
    language: ProgrammingLanguage,
    span: &TextSpan,
    looked_up: &str,
    occurrences: &'o [Occurrence],
    visited: &mut usize,
) -> Option<&'o Occurrence> {
    let key = name_identity::key(language, looked_up);
    let from = occurrences.partition_point(|occurrence| occurrence.span.start_byte < span.start_byte);
    occurrences[from..].iter().take_while(|occurrence| occurrence.span.start_byte == span.start_byte).find(|occurrence| {
        *visited += 1;
        occurrence.field_use.is_none()
            && occurrence.span == *span
            && name_identity::key(language, &occurrence.target.name) == key
    })
}

/// A relation's lookup. A resolver that does not model the clause's form
/// (Scala, Swift, or a form its relation rule skips) answers with the
/// binding it proves for the written token, so the site keeps its relation
/// kind and owner; every other answer, a limit included, is the clause's.
fn relation_lookup(
    resolver: &dyn PackageResolver,
    site: &UseSite<'_>,
    record: &SymbolRecord,
    target: &SymbolRef,
    written: Option<&Occurrence>,
) -> Lookup {
    match (resolver.resolve_relation(site, record, target), written) {
        (Lookup::Limited(ResolutionLimit::UnsupportedForm), Some(occurrence)) => resolver.resolve(site, occurrence),
        (lookup, _) => lookup,
    }
}

/// The file-local tier of a same-named occurrence, or `None` when its file
/// proves it refers to something else. `NameOnly` is what a resolver may
/// still prove. `drop_alias`: an unbound use of a local import alias is no evidence
/// without a resolver to prove it. `resolved`: a resolver judges this file,
/// so an import in the seed's own file is its lookup to decide.
fn occurrence_tier(
    seed: &ReferenceSeed,
    own_file: bool,
    occurrence: &Occurrence,
    drop_alias: bool,
    module_bound: bool,
    resolved: bool,
) -> Option<Tier> {
    match occurrence.confidence {
        Confidence::Scoped => match (&occurrence.target.id, occurrence.import_span.is_some()) {
            (Some(id), _) if own_file && Some(id) == seed.id.as_ref() => Some(Tier::Established),
            // A local a resolver may bind to a module member: its lookup
            // decides.
            (_, false) if module_bound => Some(Tier::NameOnly),
            // Bound to another declaration, or to a binding without a record.
            (Some(_), _) | (None, false) => None,
            // Without a resolver, an import in the seed's own file is taken
            // to name something elsewhere; with one, its lookup decides
            // (Rust's `use super::helper;` in an inline module).
            (None, true) if own_file && !resolved => None,
            (None, true) => Some(Tier::NameOnly),
        },
        Confidence::NameOnly | Confidence::Unresolved if drop_alias => None,
        Confidence::NameOnly if own_file => occurrence
            .candidates
            .iter()
            .any(|candidate| candidate.id.as_ref() == seed.id.as_ref())
            .then_some(Tier::NameOnly),
        Confidence::NameOnly | Confidence::Unresolved => Some(Tier::NameOnly),
    }
}

/// The last segment of a written path (`Shape` in `geo::Shape`,
/// `math.Point` or `App\Shape`).
fn last_segment(written: &str) -> &str {
    written.rsplit(['.', '\\']).next().and_then(|tail| tail.rsplit("::").next()).unwrap_or(written)
}

/// Whether a call can name a declaration of `kind`.
fn callable(kind: SymbolKindV2) -> bool {
    !matches!(kind, SymbolKindV2::Module | SymbolKindV2::Namespace | SymbolKindV2::Interface | SymbolKindV2::Trait)
}

/// Whether `written`'s explicit `::` qualifier names a type that is not the
/// seed's container (`Other::parse` for a free `parse`, or for
/// `Point::norm`). A lowercase qualifier is a module path and is kept.
/// Callers apply it only to a use no resolver limited: spelling is no
/// proof once a lookup has found an alias it cannot follow.
fn qualifier_excludes(seed: &ReferenceSeed, written: &str) -> bool {
    let Some((qualifier, _)) = written.rsplit_once("::") else { return false };
    let last = qualifier.rsplit("::").next().unwrap_or(qualifier);
    let last = last.split('<').next().unwrap_or(last).trim();
    if matches!(last, "" | "Self" | "self" | "super" | "crate") || !last.starts_with(|c: char| c.is_uppercase()) {
        return false;
    }
    // A container may be a path itself (Perl's `Foo::Bar`).
    seed.container_name.as_deref().map(last_segment) != Some(last)
}

/// A record's qualified name without its result's file prefix.
pub(super) fn in_file_name(identity: &crate::shared::IdentityFacet, prefix: &str) -> String {
    let name = &identity.qualified_name;
    match name.strip_prefix(prefix) {
        Some(rest) if !identity.is_namespace_rooted && !prefix.is_empty() => rest.to_string(),
        _ => name.clone(),
    }
}

/// Whether a call through a value (`p.norm()`, `p->norm()`) is excluded
/// for a free function: in Rust, C and C++ that form reaches only a member.
/// Elsewhere `a.f()` may name a module's function, so it is kept.
fn receiver_excludes(seed: &ReferenceSeed, language: ProgrammingLanguage, occurrence: &Occurrence, written: &str) -> bool {
    use ProgrammingLanguage as L;
    occurrence.kind == OccurrenceKind::Call
        && seed.scope == SymbolScope::Item
        && seed.kind == SymbolKindV2::Function
        && matches!(language, L::Rust | L::C | L::Cpp)
        && (written.contains('.') || written.contains("->"))
}

/// Whether `occurrence` is only the qualifier of a longer written path at
/// the same site (`demo::parse` in `demo::parse::parse()`), which names a
/// module or type: it can refer to the seed only when the seed is one.
/// `all` is in span-start order; `visited` counts the occurrences read.
fn qualifies_another(
    seed: &ReferenceSeed,
    occurrence: &Occurrence,
    written: &str,
    all: &[Occurrence],
    visited: &mut usize,
) -> bool {
    if is_container_kind(seed.kind) {
        return false;
    }
    let longer = format!("{written}::");
    // A path's occurrences may each cover only their own segment, so the
    // longer path's occurrence starts at most a separator (and whitespace)
    // after this one ends.
    let from = all.partition_point(|other| other.span.start_byte < occurrence.span.start_byte);
    let last = occurrence.span.end_byte.saturating_add(4);
    all[from..].iter().take_while(|other| other.span.start_byte <= last).any(|other| {
        *visited += 1;
        other.span != occurrence.span
            && other.target.qualified_name.as_deref().is_some_and(|name| name.starts_with(&longer))
    })
}

/// Whether `occurrence` is a qualifier of a clause whose terminal name is
/// proven to bind the seed (the first `Shape` of `extends Shape.Shape`):
/// only a path (`.`, `::`, `\` and names, comments aside) separates it
/// from that name. Such a qualifier names the seed's namespace, package or
/// module, never the seed, so its unproven use is no evidence.
fn qualifies_proven_clause(cx: &FileCx<'_>, occurrence: &Occurrence, terminals: &[TextSpan]) -> bool {
    let text = cx.site.source.source();
    let hash_comments = matches!(cx.index.language, ProgrammingLanguage::Python | ProgrammingLanguage::Php);
    terminals.iter().any(|terminal| {
        occurrence.span.end_byte <= terminal.start_byte
            && text.get(occurrence.span.end_byte as usize..terminal.start_byte as usize).is_some_and(|gap| {
                let gap = super::resolver::written_path(gap, hash_comments);
                gap.ends_with(['.', ':', '\\'])
                    && gap.chars().all(|c| c.is_alphanumeric() || matches!(c, '_' | '$' | '.' | ':' | '\\'))
            })
    })
}

fn is_container_kind(kind: SymbolKindV2) -> bool {
    matches!(
        kind,
        SymbolKindV2::Module
            | SymbolKindV2::Namespace
            | SymbolKindV2::Type
            | SymbolKindV2::Class
            | SymbolKindV2::Interface
            | SymbolKindV2::Enum
            | SymbolKindV2::Trait
            | SymbolKindV2::TypeAlias
    )
}

/// The innermost item or member owning a reference at `span`, as a
/// dependent owner and as a seed for a deeper search, and its span; or the
/// ownerless region's span.
///
/// An occurrence's owner is a callable with a body; file-level code has
/// none. There, the reference belongs to the innermost declaration whose
/// span encloses it (a field's or variant's type, a property annotation, a
/// constant's initializer, a bodiless signature), never to a module or
/// namespace, whose body is file-level code; with no such declaration (an
/// `impl` header) it stays the file's. Other ownerless regions (closures,
/// initializers whose ownership is unknown) keep their region.
fn attribute(
    cx: &FileCx<'_>,
    owner: Option<&SymbolRef>,
    owner_span: &TextSpan,
    span: &TextSpan,
) -> (Option<DependentOwner>, Option<ReferenceSeed>, TextSpan) {
    let record = match owner {
        Some(owner) => owner.id.as_ref().and_then(|id| cx.records.get(id).copied()),
        None if is_file_region(cx, owner_span) => enclosing_declaration(cx, span),
        None => None,
    };
    match record {
        Some(record) => owned_by(cx, record),
        None => (None, None, owner_span.clone()),
    }
}

fn within(inner: &TextSpan, outer: &TextSpan) -> bool {
    inner.start_byte >= outer.start_byte && inner.end_byte <= outer.end_byte
}

/// Whether `span` is the region of the whole file: it starts the file and
/// encloses every other region.
fn is_file_region(cx: &FileCx<'_>, span: &TextSpan) -> bool {
    span.start_byte == 0 && cx.index.reference_coverage.iter().all(|region| region.span.end_byte <= span.end_byte)
}

/// The innermost item or member declaration enclosing `span`, modules and
/// namespaces excepted.
fn enclosing_declaration<'r>(cx: &FileCx<'r>, span: &TextSpan) -> Option<&'r SymbolRecord> {
    cx.index
        .symbols
        .iter()
        .filter(|record| {
            record.scope != SymbolScope::Local
                && !matches!(record.kind, SymbolKindV2::Module | SymbolKindV2::Namespace)
                && within(span, &record.source.declaration_span)
        })
        .min_by_key(|record| record.source.declaration_span.end_byte - record.source.declaration_span.start_byte)
}

fn owned_by<'r>(cx: &FileCx<'r>, mut record: &'r SymbolRecord) -> (Option<DependentOwner>, Option<ReferenceSeed>, TextSpan) {
    while record.scope == SymbolScope::Local {
        let parent = record.relations.parent.as_ref().and_then(|parent| parent.id.as_ref()).and_then(|id| cx.records.get(id));
        match parent {
            Some(parent) => record = parent,
            None => break,
        }
    }
    let owner = DependentOwner::from_record(record);
    let seed = ReferenceSeed {
        file: cx.path.to_path_buf(),
        language: cx.index.language,
        id: Some(record.id.clone()),
        name: record.identity.name.clone(),
        qualified_name: record.identity.qualified_name.clone(),
        kind: record.kind,
        scope: record.scope,
        container_name: record.identity.container_name.clone(),
    };
    (Some(owner), Some(seed), record.source.declaration_span.clone())
}

/// Groups one seed's direct sites into dependents, counts its name-only
/// evidence and decides whether to list it.
pub(super) fn settle(seed: &ReferenceSeed, raw: &[RawSite], include_name_only: bool) -> SeedDependents {
    let name_only_sites: BTreeSet<(&PathBuf, u32)> =
        raw.iter().filter(|site| site.tier == Tier::NameOnly).map(|site| (&site.path, site.site.span.start_byte)).collect();
    let name_only = NameOnlyCount {
        occurrences: name_only_sites.len(),
        files: name_only_sites.iter().map(|(path, _)| *path).collect::<BTreeSet<_>>().len(),
    };
    let name_only_listed = include_name_only || name_only.files <= NAME_ONLY_LIST_LIMIT;
    let removed = seed.id.is_none();

    let mut groups: Vec<Dependent> = Vec::new();
    let mut slots: HashMap<(Tier, PathBuf, Option<SymbolId>, u32), usize> = HashMap::new();
    for site in raw {
        if site.tier == Tier::NameOnly && !name_only_listed {
            continue;
        }
        let key = (site.tier, site.path.clone(), site.owner.as_ref().map(|owner| owner.id.clone()), site.region.start_byte);
        match slots.get(&key) {
            Some(&at) => groups[at].evidence.push(site.site.clone()),
            None => {
                slots.insert(key, groups.len());
                groups.push(Dependent {
                    tier: site.tier,
                    distance: 1,
                    dangling: removed && site.tier != Tier::NameOnly,
                    path: site.path.clone(),
                    owner: site.owner.clone(),
                    span: site.region.clone(),
                    evidence: vec![site.site.clone()],
                });
            }
        }
    }
    SeedDependents { dependents: groups, name_only, name_only_listed, limits: Vec::new() }
}

/// The key of a dependent owner: file and declaration ID, or file and
/// region start for code without an owner.
pub(super) type OwnerKey = (PathBuf, Option<String>, u32);

pub(super) fn owner_key(path: &Path, owner: Option<&DependentOwner>, region: &TextSpan) -> OwnerKey {
    match owner {
        Some(owner) => (path.to_path_buf(), Some(owner.id.0.clone()), 0),
        None => (path.to_path_buf(), None, region.start_byte),
    }
}

/// Sorts dependents and their evidence into report order.
pub(super) fn order(dependents: &mut [Dependent]) {
    for dependent in dependents.iter_mut() {
        dependent.evidence.sort_by(|left, right| {
            (left.span.start_byte, left.kind, &left.written).cmp(&(right.span.start_byte, right.kind, &right.written))
        });
        dependent.evidence.dedup_by(|left, right| left.span == right.span && left.kind == right.kind);
    }
    dependents.sort_by(|left, right| {
        let id = |dependent: &Dependent| dependent.owner.as_ref().map(|owner| owner.id.0.clone());
        (left.distance, left.tier, &left.path, left.span.start_byte, id(left))
            .cmp(&(right.distance, right.tier, &right.path, right.span.start_byte, id(right)))
    });
}

/// The per-seed limits of a search.
pub(super) fn limits(seed: &ReferenceSeed, current: &Side<'_>) -> Vec<DependentLimit> {
    let mut limits = Vec::new();
    if current.resolvers.get(&ResolverFamily::of(seed.language)).is_some_and(|resolver| !resolver.config_limits().is_empty()) {
        limits.push(DependentLimit::ResolverConfigLimited);
    }
    if matches!(seed.kind, SymbolKindV2::Method | SymbolKindV2::Field | SymbolKindV2::Property) {
        limits.push(DependentLimit::MemberAccessUnresolved);
    }
    limits
}

/// The package declaration each occurrence of the file at `path` binds to,
/// where a resolver proves one: by occurrence span. A file that parsed with
/// recovery anywhere proves no target (the incoming search's candidate
/// rule) and is one of [`Side::damaged`]. Only the file at `path` is
/// analyzed with occurrences.
pub(super) fn file_targets(side: &mut Side<'_>, path: &Path) -> Vec<(TextSpan, super::ResolvedTarget)> {
    let Some(file) = side.by_path.get(path).copied() else { return Vec::new() };
    if side.parsed_with_recovery(path) {
        return Vec::new();
    }
    side.analyze_full(&[file]);
    let analysis = side.full.get(path).cloned().expect("analyzed above");
    let Ok(analyzed) = analysis.as_ref() else { return Vec::new() };
    let index = &analyzed.index;
    let Some(resolver) = side.resolver(index.language) else { return Vec::new() };
    let site = UseSite { path, source: &file.source, index };
    let module_bound: BTreeSet<String> = resolver.module_locals(&site).into_iter().map(|(local, _)| local).collect();
    let mut found = Vec::new();
    for occurrence in &index.occurrences {
        // A file-local target is already the occurrence's own, unless a
        // resolver binds that local to a module member.
        if occurrence.confidence == Confidence::Scoped
            && occurrence.import_span.is_none()
            && !module_bound.contains(&occurrence.target.name)
        {
            continue;
        }
        let lookup = side.judged(resolver, path, index.language, |resolver| resolver.resolve(&site, occurrence));
        let Lookup::Unique { target, route } = lookup else { continue };
        let Some(record) = side.record(&target) else { continue };
        found.push((occurrence.span.clone(), super::ResolvedTarget {
            path: target.path,
            id: record.id.clone(),
            qualified_name: record.identity.qualified_name.clone(),
            kind: record.kind,
            span: record.source.declaration_span.clone(),
            route,
        }));
    }
    found
}

/// The declaration each written path of `queries` (a byte of the file at
/// `path` and the path's segments) names, as the model proves it: the
/// disposable symbol index trial's re-export lookup.
pub(super) fn trial_resolve_paths(side: &Side<'_>, path: &Path, queries: &[(u32, Vec<String>)]) -> Vec<Option<super::ResolvedTarget>> {
    let Some((file, index)) = side.model(path) else { return vec![None; queries.len()] };
    let Some(resolver) = side.resolver(index.language) else { return vec![None; queries.len()] };
    let site = UseSite { path, source: &file.source, index };
    queries
        .iter()
        .map(|(byte, segments)| {
            let lookup = side.judged(resolver, path, index.language, |resolver| resolver.trial_resolve_written(&site, *byte, segments));
            let Lookup::Unique { target, route } = lookup else { return None };
            let record = side.record(&target)?;
            Some(super::ResolvedTarget {
                path: target.path,
                id: record.id.clone(),
                qualified_name: record.identity.qualified_name.clone(),
                kind: record.kind,
                span: record.source.declaration_span.clone(),
                route,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests;
