//! The search behind [`package_references`](super::package_references):
//! candidate selection, per-site evidence rules, resolver lookups, dangling
//! checks against a base package, and the breadth-first walk to deeper
//! dependents.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use rayon::prelude::*;

use super::inventory::{InaccessibleSource, InventoryFile, PackageInventory};
use super::resolver::{
    self, Lookup, PackageResolver, ResolutionLimit, ResolverContext, ResolverFamily, ResolverInput, RouteStep, Target,
    UseSite,
};
use super::{
    ConfigLimit, Dependent, DependentLimit, DependentOwner, EvidenceKind, EvidenceSite, LimitedFile, NAME_ONLY_LIST_LIMIT,
    NameOnlyCount, ReferenceSeed, SeedDependents, Tier, imported_name,
};
use crate::analysis::name_identity;
use crate::change::CachePolicy;
use crate::error::TreeHuggerError;
use crate::file::query::{Capability, SymbolQuery};
use crate::shared::{
    Confidence, FileSymbolIndex, LimitReason, Occurrence, OccurrenceKind, ProgrammingLanguage, SymbolId, SymbolKindV2,
    SymbolRecord, SymbolRef, SymbolScope, TextSpan,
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
}

fn model_query() -> SymbolQuery {
    SymbolQuery::new().capabilities([Capability::Declarations, Capability::Containment, Capability::Reexports])
}

fn full_query() -> SymbolQuery {
    SymbolQuery::new().capabilities([
        Capability::Declarations,
        Capability::Containment,
        Capability::Reexports,
        Capability::Occurrences,
    ])
}

fn analyze(file: &InventoryFile, cache: CachePolicy<'_>, query: &SymbolQuery) -> Analysis {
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
        let mut side = Self { inventory, cache, by_path, models: HashMap::new(), full: HashMap::new(), resolvers: BTreeMap::new() };
        if families.is_empty() {
            return side;
        }
        let wanted: Vec<&InventoryFile> = inventory
            .files
            .iter()
            .filter(|file| ResolverFamily::of(file.source.language()).is_some_and(|family| families.contains(&family)))
            .collect();
        let query = model_query();
        let analyzed: Vec<(PathBuf, Analysis)> =
            wanted.into_par_iter().map(|file| (file.path.clone(), analyze(file, cache, &query))).collect();
        side.models.extend(analyzed);
        for &family in families {
            let inputs: Vec<ResolverInput<'_>> = inventory
                .files
                .iter()
                .filter(|file| ResolverFamily::of(file.source.language()) == Some(family))
                .filter_map(|file| match side.models.get(&file.path).map(|analysis| analysis.as_ref()) {
                    Some(Ok(analyzed)) => Some(ResolverInput { path: &file.path, source: &file.source, index: &analyzed.index }),
                    _ => None,
                })
                .collect();
            let cx = ResolverContext { scope: &inventory.scope, config: &inventory.config, files: &inputs };
            let built = resolver::build(family, &cx);
            side.resolvers.insert(family, built);
        }
        side
    }

    pub fn contains(&self, path: &Path) -> bool {
        self.by_path.contains_key(path)
    }

    fn resolver(&self, language: ProgrammingLanguage) -> Option<&dyn PackageResolver> {
        ResolverFamily::of(language).and_then(|family| self.resolvers.get(&family)).map(|resolver| resolver.as_ref())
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
}

impl LevelSeed {
    fn target(&self) -> Target {
        Target { path: self.seed.file.clone(), qualified_name: self.seed.qualified_name.clone() }
    }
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
    let inventory = current.inventory;
    let mut result = LevelResult { sites: vec![Vec::new(); seeds.len()], limited: Vec::new(), inaccessible: Vec::new() };
    if seeds.is_empty() {
        return result;
    }
    let relevant: Vec<&InventoryFile> = inventory
        .files
        .iter()
        .filter(|file| seeds.iter().any(|seed| related(seed.seed.language, file.source.language())))
        .collect();
    let mut names: BTreeSet<String> = BTreeSet::new();
    for file in &relevant {
        for seed in seeds {
            for name in std::iter::once(&seed.seed.name).chain(&seed.aliases) {
                names.insert(name_identity::key(file.source.language(), name).into_owned());
            }
        }
    }
    let names: Vec<String> = names.into_iter().collect();
    let answers = match current.cache {
        CachePolicy::Use(cache) => {
            let sources: Vec<_> = relevant.iter().map(|file| &file.source).collect();
            cache.indexed_name_matches(&sources, &names)
        }
        CachePolicy::Disabled => vec![None; relevant.len()],
    };
    let to_analyze: Vec<&InventoryFile> = relevant
        .into_iter()
        .zip(answers)
        .filter(|(file, answer)| {
            let language = file.source.language();
            let members: Vec<String> = current
                .resolver(language)
                .map(|resolver| resolver.member_names(&file.path))
                .unwrap_or_default();
            let by_member = mentions(seeds, language, |key| members.iter().any(|name| name_identity::key(language, name) == key));
            by_member
                || match answer {
                    None => true,
                    Some(matched) => mentions(seeds, language, |key| matched.iter().any(|name| name == key)),
                }
        })
        .map(|(file, _)| file)
        .collect();
    current.analyze_full(&to_analyze);

    for file in to_analyze {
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
        let resolver = current.resolver(language);
        let site = UseSite { path: &file.path, source: &file.source, index };
        let members = resolver.map(|resolver| resolver.member_sites(&site)).unwrap_or_default();
        let used: BTreeSet<String> = index
            .occurrences
            .iter()
            .map(|occurrence| name_identity::key(language, &occurrence.target.name).into_owned())
            .chain(index.imports.iter().map(|import| name_identity::key(language, imported_name(import)).into_owned()))
            .chain(members.iter().map(|member| name_identity::key(language, &member.name).into_owned()))
            .collect();
        if !mentions(seeds, language, |key| used.contains(key)) {
            continue;
        }
        let mut reasons: Vec<LimitReason> = index
            .reference_coverage
            .iter()
            .flat_map(|region| region.reasons.iter().copied())
            .filter(|reason| *reason == LimitReason::ParseError)
            .collect();
        reasons.dedup();
        if !reasons.is_empty() {
            result.limited.push(LimitedFile { path: file.path.clone(), reasons });
            continue;
        }
        let records: HashMap<&SymbolId, &SymbolRecord> = index.symbols.iter().map(|record| (&record.id, record)).collect();
        let cx = FileCx {
            path: &file.path,
            site: &site,
            index,
            records: &records,
            resolver,
            base: base.and_then(|base| base.resolver(language).map(|resolver| (base, resolver))),
            members: &members,
        };
        for (position, seed) in seeds.iter().enumerate() {
            if related(seed.seed.language, language) {
                collect_sites(&cx, seed, &mut result.sites[position]);
            }
        }
    }
    result
}

/// Everything one candidate file's evidence rules read.
struct FileCx<'c> {
    path: &'c Path,
    site: &'c UseSite<'c>,
    index: &'c FileSymbolIndex,
    records: &'c HashMap<&'c SymbolId, &'c SymbolRecord>,
    resolver: Option<&'c dyn PackageResolver>,
    base: Option<(&'c Side<'c>, &'c dyn PackageResolver)>,
    members: &'c [resolver::MemberSite],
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

fn settle_lookup(cx: &FileCx<'_>, seed: &LevelSeed, lookup: Lookup, base_lookup: impl FnOnce() -> Option<Lookup>) -> Settled {
    let target = seed.target();
    let same_file = cx.path == seed.seed.file;
    let tier = if same_file { Tier::Established } else { Tier::Resolved };
    match lookup {
        Lookup::Unique { target: found, route } if seed.seed.id.is_some() && found == target => Settled::Proven { tier, route },
        Lookup::Unique { .. } => Settled::Excluded,
        Lookup::Limited(limit) => Settled::Unproven(Some(limit)),
        Lookup::Missing if seed.seed.id.is_some() => Settled::Excluded,
        // A removed seed: nothing binds the use now. It is dangling when the
        // base package binds it uniquely to the removed declaration.
        Lookup::Missing => match base_lookup() {
            None => Settled::Unproven(None),
            Some(Lookup::Unique { target: found, route }) if found == target => Settled::Proven { tier, route },
            Some(Lookup::Limited(limit)) => Settled::Unproven(Some(limit)),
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
    Some(resolve(resolver))
}

fn collect_sites(cx: &FileCx<'_>, seed: &LevelSeed, out: &mut Vec<RawSite>) {
    let language = cx.index.language;
    let reference = &seed.seed;
    let seed_key = name_identity::key(language, &reference.name).into_owned();
    let exposed: BTreeSet<String> =
        seed.aliases.iter().map(|alias| name_identity::key(language, alias).into_owned()).collect();
    let own_file = reference.id.is_some() && cx.path == reference.file;
    // Aliases of an import of the seed's name: `use a::parse as p` makes
    // `p` a use of the import.
    let mut aliases: BTreeSet<String> = BTreeSet::new();
    for import in &cx.index.imports {
        let original = name_identity::key(language, imported_name(import));
        if import.alias.is_some() && (original == seed_key || exposed.contains(original.as_ref())) {
            aliases.insert(name_identity::key(language, &import.name).into_owned());
        }
    }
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

    // Relations first: a relation and an occurrence at one site are one
    // piece of evidence, owned by the declaration whose clause it is.
    for record in &cx.index.symbols {
        let relations = [(EvidenceKind::Extends, &record.relations.extends), (EvidenceKind::Implements, &record.relations.implements)];
        for (kind, targets) in relations {
            for target in targets {
                // Python writes a module-qualified base as one dotted name
                // (`math.Point`); its last segment is the name looked up.
                let looked_up = match language {
                    ProgrammingLanguage::Python => target.name.rsplit('.').next().unwrap_or(&target.name),
                    _ => &target.name,
                };
                let key = name_identity::key(language, looked_up);
                let by_exposed = exposed.contains(key.as_ref());
                if key != seed_key && !by_exposed {
                    continue;
                }
                let file_local = match (&target.id, own_file) {
                    (Some(id), true) if Some(id) == reference.id.as_ref() => Some(Tier::Established),
                    (Some(_), _) => None,
                    (None, _) => Some(Tier::NameOnly),
                };
                let Some(file_local) = file_local else { continue };
                let written = target.qualified_name.clone().unwrap_or_else(|| target.name.clone());
                let (tier, route, limit) = match file_local {
                    Tier::NameOnly => match cx.resolver {
                        Some(resolver) => {
                            let lookup = resolver.resolve_relation(cx.site, record, target);
                            let base = || base_lookup(cx, |base| base.resolve_relation(cx.site, record, target));
                            match settle_lookup(cx, seed, lookup, base) {
                                Settled::Proven { tier, route } => (tier, route, None),
                                Settled::Excluded => continue,
                                Settled::Unproven(limit) => (Tier::NameOnly, Vec::new(), limit),
                            }
                        }
                        None => (Tier::NameOnly, Vec::new(), None),
                    },
                    tier => (tier, Vec::new(), None),
                };
                if tier == Tier::NameOnly && (by_exposed || qualifier_excludes(reference, &written)) {
                    continue;
                }
                let Some(span) = relation_span(language, target, looked_up, record, &cx.index.occurrences) else { continue };
                let owner_ref = SymbolRef {
                    id: Some(record.id.clone()),
                    name: record.identity.name.clone(),
                    qualified_name: None,
                    source_span: None,
                };
                let (owner, owner_seed, region) = attribute(cx, Some(&owner_ref), &record.source.declaration_span);
                push(out, RawSite {
                    tier,
                    path: cx.path.to_path_buf(),
                    owner,
                    owner_seed,
                    region,
                    site: EvidenceSite { kind, written, span, route, limit },
                });
            }
        }
    }

    for occurrence in &cx.index.occurrences {
        let key = name_identity::key(language, &occurrence.target.name);
        let by_alias = aliases.contains(key.as_ref());
        let by_exposed = exposed.contains(key.as_ref());
        if key != seed_key && !by_alias && !by_exposed {
            continue;
        }
        let Some(file_local) = occurrence_tier(reference, own_file, occurrence, by_alias && cx.resolver.is_none())
        else {
            continue;
        };
        let written = occurrence.target.qualified_name.clone().unwrap_or_else(|| occurrence.target.name.clone());
        let (tier, route, limit) = match file_local {
            Tier::NameOnly => match cx.resolver {
                Some(resolver) => {
                    let lookup = resolver.resolve(cx.site, occurrence);
                    let base = || base_lookup(cx, |base| base.resolve(cx.site, occurrence));
                    match settle_lookup(cx, seed, lookup, base) {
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
            if by_exposed && key != seed_key && !by_alias {
                continue;
            }
            // The same holds for a local alias the file-local lookup left
            // unbound (Python's `P()` after `from m import Point as P`).
            if by_alias && key != seed_key && occurrence.import_span.is_none() {
                continue;
            }
            if (occurrence.kind == OccurrenceKind::Call && !callable(reference.kind))
                || qualifier_excludes(reference, &written)
                || receiver_excludes(reference, language, occurrence, &written)
                || qualifies_another(reference, occurrence, &written, &cx.index.occurrences)
            {
                continue;
            }
        }
        let (owner, owner_seed, region) = attribute(cx, occurrence.owner.as_ref(), &occurrence.owner_span);
        let kind = match occurrence.kind {
            OccurrenceKind::Call => EvidenceKind::Call,
            OccurrenceKind::Usage => EvidenceKind::Usage,
        };
        push(out, RawSite {
            tier,
            path: cx.path.to_path_buf(),
            owner,
            owner_seed,
            region,
            site: EvidenceSite { kind, written, span: occurrence.span.clone(), route, limit },
        });
    }

    for member in cx.members {
        if name_identity::key(language, &member.name) != seed_key {
            continue;
        }
        let base = || {
            base_lookup(cx, |base| {
                base.member_sites(cx.site)
                    .into_iter()
                    .find(|other| other.span == member.span)
                    .map(|other| other.lookup)
                    .unwrap_or(Lookup::Missing)
            })
        };
        let (tier, route, limit) = match settle_lookup(cx, seed, member.lookup.clone(), base) {
            Settled::Proven { tier, route } => (tier, route, None),
            Settled::Excluded => continue,
            Settled::Unproven(limit) => (Tier::NameOnly, Vec::new(), limit),
        };
        let (owner, owner_seed, region) = owner_at(cx, &member.span);
        let kind = match member.kind {
            OccurrenceKind::Call => EvidenceKind::Call,
            OccurrenceKind::Usage => EvidenceKind::Usage,
        };
        push(out, RawSite {
            tier,
            path: cx.path.to_path_buf(),
            owner,
            owner_seed,
            region,
            site: EvidenceSite { kind, written: member.written.clone(), span: member.span.clone(), route, limit },
        });
    }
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

/// Whether a file of `language` whose used and imported names satisfy
/// `holds` can mention any seed.
fn mentions(seeds: &[LevelSeed], language: ProgrammingLanguage, holds: impl Fn(&str) -> bool) -> bool {
    seeds.iter().any(|seed| {
        related(seed.seed.language, language)
            && std::iter::once(&seed.seed.name).chain(&seed.aliases).any(|name| holds(&name_identity::key(language, name)))
    })
}

/// Where a relation's written target is: its own span, else the same-named
/// occurrence inside the declaration's header (before its body), else the
/// declaration's name.
fn relation_span(
    language: ProgrammingLanguage,
    target: &SymbolRef,
    looked_up: &str,
    record: &SymbolRecord,
    occurrences: &[Occurrence],
) -> Option<TextSpan> {
    if let Some(span) = &target.source_span {
        return Some(span.clone());
    }
    let declaration = &record.source.declaration_span;
    let header_end = record.source.body_span.as_ref().map_or(declaration.end_byte, |body| body.start_byte);
    let key = name_identity::key(language, looked_up);
    occurrences
        .iter()
        .find(|occurrence| {
            occurrence.span.start_byte >= declaration.start_byte
                && occurrence.span.end_byte <= header_end
                && name_identity::key(language, &occurrence.target.name) == key
        })
        .map(|occurrence| occurrence.span.clone())
        .or_else(|| record.source.name_span.clone())
}

/// The file-local tier of a same-named occurrence, or `None` when its file
/// proves it refers to something else. `NameOnly` is what a resolver may
/// still prove. `drop_alias`: an unbound use of a local import alias is no evidence
/// without a resolver to prove it.
fn occurrence_tier(seed: &ReferenceSeed, own_file: bool, occurrence: &Occurrence, drop_alias: bool) -> Option<Tier> {
    match occurrence.confidence {
        Confidence::Scoped => match (&occurrence.target.id, occurrence.import_span.is_some()) {
            (Some(id), _) if own_file && Some(id) == seed.id.as_ref() => Some(Tier::Established),
            // Bound to another declaration, or to a binding without a record.
            (Some(_), _) | (None, false) => None,
            // An import in the seed's own file names something elsewhere.
            (None, true) if own_file => None,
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

/// Whether a call can name a declaration of `kind`.
fn callable(kind: SymbolKindV2) -> bool {
    !matches!(kind, SymbolKindV2::Module | SymbolKindV2::Namespace | SymbolKindV2::Interface | SymbolKindV2::Trait)
}

/// Whether `written`'s explicit `::` qualifier names a type that is not the
/// seed's container (`Other::parse` for a free `parse`, or for
/// `Point::norm`). A lowercase qualifier is a module path and is kept.
fn qualifier_excludes(seed: &ReferenceSeed, written: &str) -> bool {
    let Some((qualifier, _)) = written.rsplit_once("::") else { return false };
    let last = qualifier.rsplit("::").next().unwrap_or(qualifier);
    let last = last.split('<').next().unwrap_or(last).trim();
    if matches!(last, "" | "Self" | "self" | "super" | "crate") || !last.starts_with(|c: char| c.is_uppercase()) {
        return false;
    }
    seed.container_name.as_deref() != Some(last)
}

/// A record's qualified name without its result's file prefix.
fn in_file_name(identity: &crate::shared::IdentityFacet, prefix: &str) -> String {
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
fn qualifies_another(seed: &ReferenceSeed, occurrence: &Occurrence, written: &str, all: &[Occurrence]) -> bool {
    if is_container_kind(seed.kind) {
        return false;
    }
    let longer = format!("{written}::");
    // A path's occurrences may each cover only their own segment, so the
    // longer path's occurrence starts at most a separator (and whitespace)
    // after this one ends.
    all.iter().any(|other| {
        let follows = other.span.start_byte >= occurrence.span.start_byte
            && other.span.start_byte <= occurrence.span.end_byte + 4;
        follows
            && other.span != occurrence.span
            && other.target.qualified_name.as_deref().is_some_and(|name| name.starts_with(&longer))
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

/// The innermost item or member owning a reference, as a dependent owner
/// and as a seed for a deeper search, and its span; or the ownerless
/// region's span.
fn attribute(
    cx: &FileCx<'_>,
    owner: Option<&SymbolRef>,
    owner_span: &TextSpan,
) -> (Option<DependentOwner>, Option<ReferenceSeed>, TextSpan) {
    let Some(record) = owner.and_then(|owner| owner.id.as_ref()).and_then(|id| cx.records.get(id).copied()) else {
        return (None, None, owner_span.clone());
    };
    owned_by(cx, record)
}

/// The innermost item or member whose declaration contains `span`, else the
/// whole file as an ownerless region.
fn owner_at(cx: &FileCx<'_>, span: &TextSpan) -> (Option<DependentOwner>, Option<ReferenceSeed>, TextSpan) {
    let innermost = cx
        .index
        .symbols
        .iter()
        .filter(|record| record.scope != SymbolScope::Local)
        .filter(|record| {
            let declaration = &record.source.declaration_span;
            declaration.start_byte <= span.start_byte && span.end_byte <= declaration.end_byte
        })
        .min_by_key(|record| record.source.declaration_span.end_byte - record.source.declaration_span.start_byte);
    match innermost {
        Some(record) => owned_by(cx, record),
        None => {
            let whole = cx.index.reference_coverage.iter().map(|region| &region.span).max_by_key(|region| region.end_byte - region.start_byte);
            (None, None, whole.cloned().unwrap_or_else(|| span.clone()))
        }
    }
}

fn owned_by<'r>(cx: &FileCx<'r>, mut record: &'r SymbolRecord) -> (Option<DependentOwner>, Option<ReferenceSeed>, TextSpan) {
    while record.scope == SymbolScope::Local {
        let parent = record.relations.parent.as_ref().and_then(|parent| parent.id.as_ref()).and_then(|id| cx.records.get(id));
        match parent {
            Some(parent) => record = parent,
            None => break,
        }
    }
    let owner = DependentOwner {
        id: record.id.clone(),
        name: record.identity.name.clone(),
        qualified_name: record.identity.qualified_name.clone(),
        kind: record.kind,
    };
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
    match ResolverFamily::of(seed.language).and_then(|family| current.resolvers.get(&family)) {
        None => limits.push(DependentLimit::CrossFileResolverUnavailable),
        Some(resolver) if !resolver.config_limits().is_empty() => limits.push(DependentLimit::ResolverConfigLimited),
        Some(_) => {}
    }
    if matches!(seed.kind, SymbolKindV2::Method | SymbolKindV2::Field | SymbolKindV2::Property) {
        limits.push(DependentLimit::MemberAccessUnresolved);
    }
    limits
}

/// The package declaration each occurrence of the file at `path` binds to,
/// where a resolver proves one: by occurrence span.
pub(super) fn file_targets(side: &mut Side<'_>, path: &Path) -> Vec<(TextSpan, super::ResolvedTarget)> {
    let Some(file) = side.by_path.get(path).copied() else { return Vec::new() };
    side.analyze_full(&[file]);
    let analysis = side.full.get(path).cloned().expect("analyzed above");
    let Ok(analyzed) = analysis.as_ref() else { return Vec::new() };
    let index = &analyzed.index;
    let Some(resolver) = side.resolver(index.language) else { return Vec::new() };
    let site = UseSite { path, source: &file.source, index };
    let mut found = Vec::new();
    for occurrence in &index.occurrences {
        // A file-local target is already the occurrence's own.
        if occurrence.confidence == Confidence::Scoped && occurrence.import_span.is_none() {
            continue;
        }
        let Lookup::Unique { target, route } = resolver.resolve(&site, occurrence) else { continue };
        let record = side.models.get(&target.path).and_then(|analysis| analysis.as_ref().as_ref().ok()).and_then(|analyzed| {
            analyzed.index.symbols.iter().find(|record| record.identity.qualified_name == target.qualified_name)
        });
        let Some(record) = record else { continue };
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

