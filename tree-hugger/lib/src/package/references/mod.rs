//! [`package_references`]: the dependents of declarations within one
//! package scope.
//!
//! A dependent is the innermost item or member (or a region without a
//! declaration owner) whose code refers to a seed declaration, or whose
//! `extends`/`implements` clause names it. Each is ranked by how strongly
//! the evidence ties the written reference to the seed:
//!
//! - [`Tier::Established`]: the file-local lookup, or the package resolver,
//!   binds it to the seed in the seed's own file;
//! - [`Tier::Resolved`]: the package resolver proves an import, written
//!   path or written receiver type binds it to the seed from another file;
//! - [`Tier::NameOnly`]: the same normalized name, not proven, after the
//!   exclusions below.
//!
//! A use is excluded when its file or the package resolver proves it binds
//! elsewhere (to another declaration, to a binding with no record, or to
//! nothing in the package), when an import of the seed's own file shadows
//! it, when a call cannot name the seed's kind, or when an explicit `Type::`
//! qualifier names another type. Every supported language has a package
//! resolver ([`resolver`]); what each one can prove differs, and a use it
//! cannot prove stays name-only with its [`ResolutionLimit`].
//!
//! A removed seed's surviving uses are traced through the base package when
//! one is given: a use is `dangling` when nothing binds it now and the base
//! package bound it uniquely to the removed declaration.
//!
//! The package model records, for each source, whether it parsed only with
//! recovery anywhere (the parse fact stored with its declarations), so no
//! proof needs a source's occurrences to judge it. A side with an
//! unreadable or unanalyzable source of a family proves neither that
//! nothing binds a use nor a target in another file. A recovered source
//! limits every answer it could change: when the resolver records the
//! sources a lookup consulted (ECMAScript and Python), any of those; else
//! every "nothing binds it" of the family, and every target whose route
//! may not name each source deciding it. A using file, hop or target file
//! that parsed with recovery proves no target, on either side. Those
//! lookups are limited ([`ResolutionLimit::IncompleteSources`]).
//!
//! Candidate files come from the inventory's exact bytes: the store's
//! use-name and import indexes answer which captured files can mention a
//! seed, and only those are decoded with occurrences; a file the store
//! cannot answer for is analyzed (filling the indexes), and with the cache
//! disabled every file is analyzed and judged by the same rule, so every
//! cache state gives the same report. User contract:
//! `tree-hugger/docs/blast-radius.md`.

pub(crate) mod bash;
pub(crate) mod c;
pub mod config;
pub(crate) mod cpp;
pub(crate) mod csharp;
pub(crate) mod ecma;
pub(crate) mod evidence;
pub(crate) mod go;
pub mod input_reads;
pub mod inventory;
pub(crate) mod java;
pub(crate) mod lua;
pub(crate) mod perl;
pub(crate) mod php;
pub(crate) mod python;
pub mod resolver;
pub(crate) mod rust;
pub(crate) mod scala;
mod search;
pub(crate) mod shell;
pub(crate) mod swift;
mod test_walk;
pub(crate) mod zsh;

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::num::NonZeroUsize;
use std::path::PathBuf;

use serde::Serialize;

use crate::change::CachePolicy;
use crate::error::TreeHuggerError;
use crate::package::manifest::CargoTargetKind;
use crate::shared::{
    FieldAccess, ImportRecord, LimitReason, ProgrammingLanguage, SymbolId, SymbolKindV2, SymbolRecord, SymbolScope, TextSpan,
};

pub use config::{ConfigFile, ConfigLimit, PackageConfig};
pub use inventory::{CapturedSource, InaccessibleSource, InventoryFile, PackageInventory, PackageScope, ScopeKind};
pub use resolver::{ResolutionLimit, RouteKind, RouteStep};

use resolver::ResolverFamily;
use search::{LevelSeed, Side};
use test_walk::SearchMemo;
pub(crate) use resolver::ListedTest;
pub(crate) use test_walk::SeedTests;

/// Name-only dependents in at most this many files are listed; above it
/// only their counts are, unless listing was requested.
pub const NAME_ONLY_LIST_LIMIT: usize = 5;

/// One declaration whose dependents are searched.
#[derive(Debug, Clone)]
pub struct ReferenceSeed {
    /// The declaring file: its current identity, or for a removed
    /// declaration the path it had in the base.
    pub file: PathBuf,
    pub language: ProgrammingLanguage,
    /// The current declaration's ID; `None` for a removed declaration, which
    /// nothing can bind to any more.
    pub id: Option<SymbolId>,
    pub name: String,
    /// The in-file qualified name (`Point::norm`, `geo.Point.norm`).
    pub qualified_name: String,
    pub kind: SymbolKindV2,
    pub scope: SymbolScope,
    pub container_name: Option<String>,
}

/// One search over a captured inventory.
#[derive(Debug, Clone, Copy)]
pub struct PackageReferenceRequest<'a> {
    pub inventory: &'a PackageInventory,
    pub seeds: &'a [ReferenceSeed],
    pub cache: CachePolicy<'a>,
    /// List name-only dependents whatever the number of their files.
    pub include_name_only: bool,
    /// Steps to follow from each seed; 1 searches direct dependents only.
    pub depth: NonZeroUsize,
    /// The base package, rebuilt from the pinned base tree, through which
    /// surviving uses of removed seeds are traced. `None` leaves those uses
    /// name-only.
    pub base: Option<&'a PackageInventory>,
}

/// How strongly a dependent's evidence ties it to the seed. Ordered
/// strongest first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Tier {
    Established,
    Resolved,
    NameOnly,
}

/// What a piece of evidence is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum EvidenceKind {
    Call,
    Usage,
    Extends,
    Implements,
}

/// One written reference.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct EvidenceSite {
    pub kind: EvidenceKind,
    /// The reference as written (`parse`, `p.norm`, `Point::norm`).
    pub written: String,
    pub span: TextSpan,
    /// The imports, re-exports and module paths a resolver followed to the
    /// declaration, in order; empty for file-local evidence.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub route: Vec<RouteStep>,
    /// Why a name-only site could not be proven, when a resolver said.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub limit: Option<ResolutionLimit>,
    /// How a field use uses the field (read, write, initializer or
    /// pattern), as its occurrence's `field_use` says; absent for every
    /// other site.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub field_access: Option<FieldAccess>,
}

/// The declaration owning a dependent's evidence: the innermost item or
/// member, never a local.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DependentOwner {
    pub id: SymbolId,
    pub name: String,
    /// The in-file qualified name.
    pub qualified_name: String,
    pub kind: SymbolKindV2,
    /// The record's `visibility.is_test`: test-only code.
    pub is_test: bool,
    /// The record's `visibility.is_runnable_test`: a test entry point.
    pub is_runnable_test: bool,
}

impl DependentOwner {
    /// The owner `record` describes. Its flags are read as computed, so the
    /// record must come from a query with [`Capability::Flags`](crate::file::query::Capability::Flags).
    pub(crate) fn from_record(record: &SymbolRecord) -> Self {
        Self {
            id: record.id.clone(),
            name: record.identity.name.clone(),
            qualified_name: record.identity.qualified_name.clone(),
            kind: record.kind,
            is_test: record.visibility.is_test,
            is_runnable_test: record.visibility.is_runnable_test,
        }
    }
}

/// One dependent of a seed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dependent {
    pub tier: Tier,
    /// Steps from the seed; direct dependents are 1.
    pub distance: usize,
    /// A surviving use of a removed declaration: nothing binds it now, and
    /// the base package bound it uniquely to the removed declaration.
    pub dangling: bool,
    /// The dependent's file identity.
    pub path: PathBuf,
    /// `None` for code without a declaration owner (file-level code, an
    /// anonymous callable, an initializer).
    pub owner: Option<DependentOwner>,
    /// The owner's declaration span, or the ownerless region's span.
    pub span: TextSpan,
    /// Distinct sites, in source order.
    pub evidence: Vec<EvidenceSite>,
}

/// The name-only evidence of one seed, whether or not it is listed.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct NameOnlyCount {
    /// Distinct reference sites.
    pub occurrences: usize,
    pub files: usize,
}

/// A known gap in one seed's search.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DependentLimit {
    /// Uses of a member through a value (`p.norm()`) are tied to the member
    /// only where the receiver's type is written; the rest are at best
    /// `name_only`.
    MemberAccessUnresolved,
    /// Package configuration the resolver could not use limited the search
    /// (see [`PackageReferenceReport::config_limits`]).
    ResolverConfigLimited,
}

/// The dependents of one seed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SeedDependents {
    /// In order of distance, tier, path, owner position and owner ID.
    /// Name-only dependents are present only when `name_only_listed`.
    pub dependents: Vec<Dependent>,
    pub name_only: NameOnlyCount,
    /// Whether the name-only dependents are in `dependents`.
    pub name_only_listed: bool,
    pub limits: Vec<DependentLimit>,
}

/// A captured file whose evidence was withheld.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LimitedFile {
    pub path: PathBuf,
    pub reasons: Vec<LimitReason>,
}

/// What [`package_references`] found.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PackageReferenceReport {
    /// One entry per request seed, in request order.
    pub seeds: Vec<SeedDependents>,
    /// Captured files in the scope.
    pub files_searched: usize,
    /// Files that parsed only with recovery, in path order: every source of
    /// a searched language that did (anywhere in the file, or in forwarding
    /// syntax the grammar cannot represent), and candidate files of another
    /// language, which contribute no evidence. Each withholds the proofs it
    /// could change (`incomplete_sources`). Base files are not listed; a
    /// base lookup they limit carries `incomplete_sources` on its evidence.
    pub limited_files: Vec<LimitedFile>,
    /// Scope sources that could not be read or analyzed, in path order. One
    /// of a searched language withholds every proof that depends on what it
    /// holds (`incomplete_sources`).
    pub inaccessible: Vec<InaccessibleSource>,
    /// Package configuration that limited a resolver, current side first.
    pub config_limits: Vec<ConfigLimit>,
}

/// Searches `request.inventory` for the dependents of each seed, up to
/// `request.depth` steps.
///
/// ## Errors
///
/// None today: a source that cannot be analyzed is
/// [`PackageReferenceReport::inaccessible`], and unusable configuration is
/// [`PackageReferenceReport::config_limits`].
pub fn package_references(request: PackageReferenceRequest<'_>) -> Result<PackageReferenceReport, TreeHuggerError> {
    package_references_with_base_ids(request, &[])
}

/// Blast radius has the exact base record for each removal. Carry those
/// identities alongside the public request's current-side seed IDs.
pub(crate) fn package_references_with_base_ids(
    request: PackageReferenceRequest<'_>, base_ids: &[Option<SymbolId>],
) -> Result<PackageReferenceReport, TreeHuggerError> {
    references(request, base_ids, None).map(|(report, _)| report)
}

/// What the test search found: per request seed, and the sources and
/// configuration that limited it.
#[derive(Debug, Clone, Default)]
pub(crate) struct TestsFound {
    pub seeds: Vec<SeedTests>,
    pub coverage: crate::blast_radius::TestSearchCoverage,
    /// Every placement of every runnable test of the current package, in
    /// file order; empty unless [`package_references_listing_tests`] asked.
    pub listed: Vec<ListedTest>,
    /// Base sources that parsed only with recovery or could not be read or
    /// analyzed, when a base package was searched for a removal.
    pub base_coverage: crate::blast_radius::TestSearchCoverage,
}

/// What a test search returns beside the tests each seed reaches.
#[derive(Clone, Copy)]
struct TestMode {
    include_name_only_test_paths: bool,
    list: bool,
}

/// [`package_references_with_base_ids`] and, beside it, the runnable tests
/// each seed reaches. `include_name_only_test_paths` follows name-only
/// references through helpers for the test search alone; the ordinary
/// report is the same either way, and the same as without a test search.
pub(crate) fn package_references_with_tests(
    request: PackageReferenceRequest<'_>, base_ids: &[Option<SymbolId>], include_name_only_test_paths: bool,
) -> Result<(PackageReferenceReport, TestsFound), TreeHuggerError> {
    references(request, base_ids, Some(TestMode { include_name_only_test_paths, list: false }))
        .map(|(report, tests)| (report, tests.unwrap_or_default()))
}

/// The tests of [`package_references_with_tests`], name-only helper paths
/// unfollowed, with [every test of the package](TestsFound::listed). The
/// package's Rust sources are modeled even when there is no seed.
pub(crate) fn package_references_listing_tests(
    request: PackageReferenceRequest<'_>, base_ids: &[Option<SymbolId>],
) -> Result<TestsFound, TreeHuggerError> {
    references(request, base_ids, Some(TestMode { include_name_only_test_paths: false, list: true }))
        .map(|(_, tests)| tests.unwrap_or_default())
}

fn references(
    request: PackageReferenceRequest<'_>, base_ids: &[Option<SymbolId>], tests: Option<TestMode>,
) -> Result<(PackageReferenceReport, Option<TestsFound>), TreeHuggerError> {
    let inventory = request.inventory;
    let mut report = PackageReferenceReport {
        seeds: vec![SeedDependents::default(); request.seeds.len()],
        files_searched: inventory.files.len(),
        limited_files: Vec::new(),
        inaccessible: inventory.inaccessible.clone(),
        config_limits: Vec::new(),
    };
    let list = tests.is_some_and(|mode| mode.list);
    if request.seeds.is_empty() && !list {
        let found = tests.map(|_| TestsFound {
            seeds: Vec::new(),
            coverage: crate::blast_radius::TestSearchCoverage {
                limited_files: Vec::new(),
                inaccessible: report.inaccessible.clone(),
                config_limits: Vec::new(),
            },
            ..TestsFound::default()
        });
        return Ok((report, found));
    }
    let mut families: BTreeSet<ResolverFamily> = request.seeds.iter().map(|seed| ResolverFamily::of(seed.language)).collect();
    if list {
        families.insert(ResolverFamily::Rust);
    }
    let removed: BTreeSet<ResolverFamily> = request
        .seeds
        .iter()
        .filter(|seed| seed.id.is_none())
        .map(|seed| ResolverFamily::of(seed.language))
        .collect();
    let mut current = Side::build(inventory, request.cache, &families);
    current.capture_tests = tests.is_some();
    absorb(&mut report, current.damaged.clone(), current.failed.clone());
    let base = request.base.filter(|_| !removed.is_empty()).map(|base| Side::build(base, request.cache, &removed));

    let level_seeds: Vec<LevelSeed> = request
        .seeds
        .iter()
        .enumerate()
        .map(|(at, seed)| {
            let side = if seed.id.is_none() { base.as_ref().unwrap_or(&current) } else { &current };
            level_seed(side, seed, base_ids.get(at).and_then(Option::as_ref))
        })
        .collect();
    let first = search::search_level(&mut current, base.as_ref(), &level_seeds);
    absorb(&mut report, first.limited, first.inaccessible);
    for (position, seed) in request.seeds.iter().enumerate() {
        let mut found = search::settle(seed, &first.sites[position], request.include_name_only);
        found.limits = search::limits(seed, &current);
        report.seeds[position] = found;
    }
    let mut memo = SearchMemo::new();
    let mut uncertain: Vec<Vec<UncertainUse>> =
        first.sites.iter().map(|sites| sites.iter().filter_map(|site| uncertain_use(&current, site, 1)).collect()).collect();
    if request.depth.get() > 1 {
        deepen(&mut current, &mut report, request.seeds, &first.sites, request.depth.get(), &mut memo, &mut uncertain);
    }
    for found in &mut report.seeds {
        search::order(&mut found.dependents);
    }
    // The test walk runs after the ordinary search is final, so nothing it
    // searches alone (or finds limited) can change the ordinary report.
    let found_tests = tests.map(|TestMode { include_name_only_test_paths, list }| {
        let walked = test_walk::walk(&mut current, &mut memo, &test_walk::TestSearch {
            seeds: request.seeds,
            first: &first.sites,
            depth: request.depth.get(),
            include_name_only_test_paths,
        });
        let mut coverage = crate::blast_radius::TestSearchCoverage {
            limited_files: report.limited_files.clone(),
            inaccessible: report.inaccessible.clone(),
            config_limits: Vec::new(),
        };
        for file in walked.limited {
            if !coverage.limited_files.iter().any(|known| known.path == file.path) {
                coverage.limited_files.push(file);
            }
        }
        for file in walked.inaccessible {
            if !coverage.inaccessible.iter().any(|known| known.path == file.path) {
                coverage.inaccessible.push(file);
            }
        }
        let mut seeds = walked.seeds;
        for (at, tests) in seeds.iter_mut().enumerate() {
            let (seed, dependents) = (&request.seeds[at], &report.seeds[at].dependents);
            tests.callers_uncertain = uncertain[at].iter().any(|found| !found.covered(seed, dependents))
                || seed.id.as_ref().is_some_and(|id| used_implicitly(&current, &seed.file, id))
                || dependents.iter().any(|dependent| {
                    dependent.tier != Tier::NameOnly
                        && dependent.distance < request.depth.get()
                        && dependent.owner.as_ref().is_some_and(|owner| {
                            !owner.is_test && !owner.is_runnable_test && used_implicitly(&current, &dependent.path, &owner.id)
                        })
                });
            // A listing caller plans tests alone, so a helper of test code
            // with callers no name shows matters as much as shipped code.
            tests.callers_uncertain |= list
                && tests.helpers.iter().any(|(path, id)| {
                    let id = SymbolId(id.clone());
                    used_implicitly(&current, path, &id) || may_be_rewritten(&current, path, &id)
                });
            if list {
                tests.text_use = text_use(&current, seed, &tests.helpers);
            }
        }
        let base_coverage = base.as_ref().map(|base| crate::blast_radius::TestSearchCoverage {
            limited_files: base.damaged.clone(),
            inaccessible: base.inventory.inaccessible.iter().chain(&base.failed).cloned().collect(),
            config_limits: Vec::new(),
        });
        TestsFound {
            seeds,
            coverage,
            listed: if list { list_tests(&current) } else { Vec::new() },
            base_coverage: base_coverage.unwrap_or_default(),
        }
    });
    report.config_limits = current.config_limits();
    if let Some(base) = &base {
        for limit in base.config_limits() {
            if !report.config_limits.contains(&limit) {
                report.config_limits.push(limit);
            }
        }
    }
    report.limited_files.sort_by(|left, right| left.path.cmp(&right.path));
    report.inaccessible.sort_by(|left, right| left.path.cmp(&right.path));
    let found_tests = found_tests.map(|mut found| {
        found.coverage.config_limits = report.config_limits.clone();
        found.coverage.limited_files.sort_by(|left, right| left.path.cmp(&right.path));
        found.coverage.inaccessible.sort_by(|left, right| left.path.cmp(&right.path));
        found
    });
    Ok((report, found_tests))
}

fn list_tests(side: &Side<'_>) -> Vec<ListedTest> {
    use rayon::prelude::*;

    let listed: Vec<Vec<ListedTest>> = side
        .inventory
        .files
        .par_iter()
        .map(|file| {
            let Some((file, index)) = side.model(&file.path) else { return Vec::new() };
            let site = resolver::UseSite { path: &file.path, source: &file.source, index };
            side.resolver(index.language).map(|resolver| resolver.list_tests(&site)).unwrap_or_default()
        })
        .collect();
    listed.into_iter().flatten().collect()
}

/// A package declaration a reference was proven to bind to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedTarget {
    pub path: PathBuf,
    pub id: SymbolId,
    /// The in-file qualified name.
    pub qualified_name: String,
    pub kind: SymbolKindV2,
    /// The declaration's span.
    pub span: TextSpan,
    pub route: Vec<RouteStep>,
}

/// What [`package_targets`] found: the proven targets and the package
/// coverage that bounds them, shaped as [`PackageReferenceReport`]'s.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PackageTargets {
    /// By occurrence span, in source order. An occurrence bound within its
    /// own file, or one no resolver proves, has no entry.
    pub targets: Vec<(TextSpan, ResolvedTarget)>,
    /// Captured files in the scope.
    pub files_searched: usize,
    /// [`DependentLimit::ResolverConfigLimited`] when the file's resolver
    /// reported `config_limits`; nothing else applies to one file's calls.
    pub limits: Vec<DependentLimit>,
    /// Sources of the file's language that parsed only with recovery (no
    /// target whose lookup they could change is proven), in path order.
    pub limited_files: Vec<LimitedFile>,
    /// Scope sources that could not be read, and those of the file's
    /// language that could not be analyzed, in path order.
    pub inaccessible: Vec<InaccessibleSource>,
    /// Package configuration that limited the file's resolver.
    pub config_limits: Vec<ConfigLimit>,
}

/// The package declarations the occurrences of the inventory file at `path`
/// are proven to bind to, with the coverage of the search. A `path` outside
/// the inventory has no targets and only the inventory's own coverage.
pub fn package_targets(inventory: &PackageInventory, path: &std::path::Path, cache: CachePolicy<'_>) -> PackageTargets {
    let mut found = PackageTargets {
        files_searched: inventory.files.len(),
        inaccessible: inventory.inaccessible.clone(),
        ..PackageTargets::default()
    };
    let Some(language) = inventory.files.iter().find(|file| file.path == path).map(|file| file.source.language()) else {
        return found;
    };
    let families: BTreeSet<ResolverFamily> = BTreeSet::from([ResolverFamily::of(language)]);
    let mut side = Side::build(inventory, cache, &families);
    found.targets = search::file_targets(&mut side, path);
    found.config_limits = side.config_limits();
    if !found.config_limits.is_empty() {
        found.limits.push(DependentLimit::ResolverConfigLimited);
    }
    found.limited_files = std::mem::take(&mut side.damaged);
    for file in side.failed {
        if !found.inaccessible.iter().any(|known| known.path == file.path) {
            found.inaccessible.push(file);
        }
    }
    found.limited_files.sort_by(|left, right| left.path.cmp(&right.path));
    found.inaccessible.sort_by(|left, right| left.path.cmp(&right.path));
    found
}

fn level_seed(side: &Side<'_>, seed: &ReferenceSeed, base_id: Option<&SymbolId>) -> LevelSeed {
    let family = ResolverFamily::of(seed.language);
    let mut target = resolver::Target::named(seed.file.clone(), seed.qualified_name.clone());
    if family == ResolverFamily::Rust {
        target.id = seed.id.as_ref().or(base_id).map(|id| id.0.clone()).or_else(|| side.record(&target).map(|record| record.id.0.clone()));
    }
    let aliases = side.resolvers.get(&family).map_or_else(Vec::new, |resolver| {
        resolver.exposed_names(&target).into_iter().filter(|name| *name != seed.name).collect()
    });
    LevelSeed { seed: seed.clone(), aliases, target }
}

fn absorb(report: &mut PackageReferenceReport, limited: Vec<LimitedFile>, inaccessible: Vec<InaccessibleSource>) {
    for file in limited {
        if !report.limited_files.iter().any(|known| known.path == file.path) {
            report.limited_files.push(file);
        }
    }
    for file in inaccessible {
        if !report.inaccessible.iter().any(|known| known.path == file.path) {
            report.inaccessible.push(file);
        }
    }
}

/// A use outside tests that [`deepen`] does not follow: by name only, or
/// outside any declaration.
struct UncertainUse {
    /// The declaration around the use, when one is known.
    owner: Option<(PathBuf, SymbolId)>,
    distance: usize,
}

impl UncertainUse {
    /// Whether the declaration around the use is followed anyway: it is the
    /// seed, or a proven dependent at no greater distance.
    fn covered(&self, seed: &ReferenceSeed, dependents: &[Dependent]) -> bool {
        self.owner.as_ref().is_some_and(|(path, id)| {
            (*path == seed.file && Some(id) == seed.id.as_ref())
                || dependents.iter().any(|dependent| {
                    dependent.tier != Tier::NameOnly
                        && dependent.distance <= self.distance
                        && dependent.path == *path
                        && dependent.owner.as_ref().is_some_and(|owner| owner.id == *id)
                })
        })
    }
}

/// `site` as an [`UncertainUse`]; `None` for a followed use, an import, test
/// code, and a side that does not capture tests.
fn uncertain_use(side: &Side<'_>, site: &search::RawSite, distance: usize) -> Option<UncertainUse> {
    let tests = site.tests.as_deref()?;
    if tests.import || (site.tier != Tier::NameOnly && site.owner.is_some()) {
        return None;
    }
    let owner = site.owner.as_ref().or(tests.owner.as_ref().map(|(owner, ..)| owner));
    if owner.is_some_and(|owner| owner.is_test || owner.is_runnable_test) {
        return None;
    }
    let resolver = side.model(&site.path).and_then(|(_, index)| side.resolver(index.language));
    let test_only = resolver.is_some_and(|resolver| {
        !tests.contexts.is_empty()
            && tests.unresolved.iter().all(|context| context.target.is_none())
            && tests.contexts.iter().all(|&key| {
                resolver.placement_test_gated(key)
                    || resolver.placement_identity(key).is_some_and(|identity| identity.kind == CargoTargetKind::Test)
            })
    });
    (!test_only).then(|| UncertainUse { owner: owner.map(|owner| (site.path.clone(), owner.id.clone())), distance })
}

/// [`PackageResolver::used_implicitly`](resolver::PackageResolver::used_implicitly)
/// for the declaration `id` of `path`.
fn used_implicitly(side: &Side<'_>, path: &std::path::Path, id: &SymbolId) -> bool {
    at_name(side, path, id, |resolver, site, byte| resolver.used_implicitly(site, byte))
}

/// [`PackageResolver::may_be_rewritten`](resolver::PackageResolver::may_be_rewritten)
/// for the declaration `id` of `path`.
fn may_be_rewritten(side: &Side<'_>, path: &std::path::Path, id: &SymbolId) -> bool {
    at_name(side, path, id, |resolver, site, byte| resolver.may_be_rewritten(site, byte))
}

/// The first [`PackageResolver::text_use`](resolver::PackageResolver::text_use)
/// of the changed declaration `seed`, unless it is a test, or of a helper.
fn text_use(side: &Side<'_>, seed: &ReferenceSeed, helpers: &[test_walk::SeedKey]) -> Option<resolver::TextUseSite> {
    let resolver = side.resolver(seed.language)?;
    let record = |path: &std::path::Path, id: &str| {
        side.model(path).and_then(|(_, index)| index.symbols.iter().find(|record| record.id.0 == id))
    };
    let changed_test =
        seed.id.as_ref().and_then(|id| record(&seed.file, &id.0)).is_some_and(|record| record.visibility.is_runnable_test);
    let through = helpers.iter().filter_map(|(path, id)| Some((path, record(path, id)?))).filter_map(|(path, record)| {
        resolver.text_use(&ReferenceSeed {
            file: path.clone(),
            language: seed.language,
            id: Some(record.id.clone()),
            name: record.identity.name.clone(),
            qualified_name: record.identity.qualified_name.clone(),
            kind: record.kind,
            scope: record.scope,
            container_name: record.identity.container_name.clone(),
        })
    });
    (!changed_test).then(|| resolver.text_use(seed)).flatten().into_iter().chain(through).min()
}

/// What `ask` says of the declaration `id` of `path`, asked at the start of
/// its name; `false` for a declaration the side does not hold.
fn at_name(
    side: &Side<'_>, path: &std::path::Path, id: &SymbolId,
    ask: impl FnOnce(&dyn resolver::PackageResolver, &resolver::UseSite<'_>, u32) -> bool,
) -> bool {
    let Some((file, index)) = side.model(path) else { return false };
    let name = index.symbols.iter().find(|record| record.id == *id).and_then(|record| record.source.name_span.as_ref());
    name.zip(side.resolver(index.language))
        .is_some_and(|(name, resolver)| ask(resolver, &resolver::UseSite { path, source: &file.source, index }, name.start_byte))
}

/// One owner reached at a search level.
struct Reached {
    tier: Tier,
    owner: Option<DependentOwner>,
    owner_seed: Option<ReferenceSeed>,
    path: PathBuf,
    region: TextSpan,
    evidence: Vec<EvidenceSite>,
}

/// Follows proven edges from each seed's direct dependents, breadth first,
/// to `depth` steps. An owner is reported once, at its shortest distance,
/// with the strongest of the weakest tiers along its shortest paths.
/// Name-only evidence and code without an owner are never expanded, and an
/// edge back to the seed is not followed again.
///
/// Each level searches a declaration once, however many walks reach it,
/// and records its sites in `memo` for the test walk. The uses it does not
/// follow are added to `uncertain`, by seed.
fn deepen(
    current: &mut Side<'_>, report: &mut PackageReferenceReport, seeds: &[ReferenceSeed], first: &[Vec<search::RawSite>],
    depth: usize, memo: &mut SearchMemo, uncertain: &mut [Vec<UncertainUse>],
) {
    struct Walk {
        root: search::OwnerKey,
        visited: HashMap<search::OwnerKey, usize>,
        frontier: Vec<(ReferenceSeed, Tier)>,
    }
    let mut walks: Vec<Walk> = Vec::new();
    for (seed, sites) in seeds.iter().zip(first) {
        let root = (seed.file.clone(), seed.id.as_ref().map(|id| id.0.clone()), 0);
        let mut visited = HashMap::new();
        visited.insert(root.clone(), 0);
        let mut best: BTreeMap<search::OwnerKey, (Tier, ReferenceSeed)> = BTreeMap::new();
        for site in sites.iter().filter(|site| site.tier != Tier::NameOnly) {
            let key = search::owner_key(&site.path, site.owner.as_ref(), &site.region);
            if key == root {
                continue;
            }
            visited.insert(key.clone(), 1);
            if let Some(owner_seed) = &site.owner_seed {
                let entry = best.entry(key).or_insert((site.tier, owner_seed.clone()));
                entry.0 = entry.0.min(site.tier);
            }
        }
        let frontier = best.into_values().map(|(tier, seed)| (seed, tier)).collect();
        walks.push(Walk { root, visited, frontier });
    }
    for distance in 2..=depth {
        let mut level: Vec<LevelSeed> = Vec::new();
        let mut level_keys: Vec<Option<test_walk::SeedKey>> = Vec::new();
        let mut owners: Vec<(usize, Tier, usize)> = Vec::new();
        let mut positions: HashMap<test_walk::SeedKey, usize> = HashMap::new();
        for (walk_at, walk) in walks.iter().enumerate() {
            for (seed, tier) in &walk.frontier {
                let key = test_walk::seed_key(seed);
                let at = match key.as_ref().and_then(|key| positions.get(key)) {
                    Some(&at) => at,
                    None => {
                        if let Some(key) = &key {
                            positions.insert(key.clone(), level.len());
                        }
                        level.push(level_seed(current, seed, None));
                        level_keys.push(key);
                        level.len() - 1
                    }
                };
                owners.push((walk_at, *tier, at));
            }
        }
        if level.is_empty() {
            break;
        }
        let found = search::search_level(current, None, &level);
        absorb(report, found.limited, found.inaccessible);
        let found: Vec<std::sync::Arc<Vec<search::RawSite>>> = found.sites.into_iter().map(std::sync::Arc::new).collect();
        for (key, sites) in level_keys.into_iter().zip(&found) {
            if let Some(key) = key {
                memo.insert(key, sites.clone());
            }
        }
        let mut reached: Vec<BTreeMap<search::OwnerKey, Reached>> = (0..walks.len()).map(|_| BTreeMap::new()).collect();
        for (walk_at, parent_tier, at) in owners {
            let walk = &walks[walk_at];
            uncertain[walk_at].extend(found[at].iter().filter_map(|site| uncertain_use(current, site, distance)));
            for site in found[at].iter().filter(|site| site.tier != Tier::NameOnly) {
                let key = search::owner_key(&site.path, site.owner.as_ref(), &site.region);
                if key == walk.root || walk.visited.get(&key).is_some_and(|&at| at < distance) {
                    continue;
                }
                // The weakest edge bounds a path; of equally short paths the
                // strongest bound wins.
                let tier = site.tier.max(parent_tier);
                let entry = reached[walk_at].entry(key).or_insert_with(|| Reached {
                    tier,
                    owner: site.owner.clone(),
                    owner_seed: site.owner_seed.clone(),
                    path: site.path.clone(),
                    region: site.region.clone(),
                    evidence: Vec::new(),
                });
                entry.tier = entry.tier.min(tier);
                if !entry.evidence.iter().any(|known| known.span == site.site.span && known.kind == site.site.kind) {
                    entry.evidence.push(site.site.clone());
                }
            }
        }
        for (walk_at, found) in reached.into_iter().enumerate() {
            let walk = &mut walks[walk_at];
            walk.frontier.clear();
            for (key, reached) in found {
                walk.visited.insert(key, distance);
                if let Some(seed) = &reached.owner_seed {
                    walk.frontier.push((seed.clone(), reached.tier));
                }
                report.seeds[walk_at].dependents.push(Dependent {
                    tier: reached.tier,
                    distance,
                    dangling: false,
                    path: reached.path,
                    owner: reached.owner,
                    span: reached.region,
                    evidence: reached.evidence,
                });
            }
        }
    }
}

/// The name an import brings in from its source: the original name of an
/// aliased import (`parse` in `use a::parse as p`, `import { parse as p }`),
/// else the bound name. Both the store's import index and the in-memory
/// candidate rule use it, so cached and uncached runs pick the same files.
pub(crate) fn imported_name(import: &ImportRecord) -> &str {
    if import.alias.is_some()
        && let Some(original) = import.symbol.qualified_name.as_deref()
    {
        let last = original.rsplit("::").next().unwrap_or(original);
        let last = last.rsplit('.').next().unwrap_or(last);
        if !last.is_empty() {
            return last;
        }
    }
    &import.name
}

