//! The test search behind blast radius: from each changed declaration,
//! the runnable tests its references reach, each in every module placement
//! the reference path proves.
//!
//! The walk is breadth first over (declaration, placement) states, so a
//! file shared by two targets never joins their paths. It reads the raw
//! sites the ordinary search found (captured with [`SiteTests`]), and
//! searches a helper the ordinary walk did not expand once per invocation,
//! however many changes reach it. Nothing here changes the ordinary
//! dependents. User contract: `tree-hugger/docs/blast-radius.md`.

use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use super::resolver::{PlacementKey, TestPlacementFact, UnresolvedContext, UseSite};
use super::search::{self, LevelSeed, RawSite, Side, SiteTests};
use super::{DependentOwner, EvidenceKind, ReferenceSeed, Tier};
use crate::blast_radius::{
    NextestPlacement, RunnerPlacement, TestDependent, TestEvidenceStep, TestPlacement, TestSelection, UnplacedReason,
};
use crate::package::references::{InaccessibleSource, LimitedFile};
use crate::shared::{SymbolRecord, TextSpan};

/// A searched declaration: its file and ID.
pub(super) type SeedKey = (PathBuf, String);

/// The sites found for each searched declaration, shared by the ordinary
/// walk and the test walk of one invocation.
pub(super) type SearchMemo = HashMap<SeedKey, Arc<Vec<RawSite>>>;

pub(super) fn seed_key(seed: &ReferenceSeed) -> Option<SeedKey> {
    seed.id.as_ref().map(|id| (seed.file.clone(), id.0.clone()))
}

/// What the test search found for one change.
#[derive(Debug, Clone, Default)]
pub(crate) struct SeedTests {
    /// In report order (see [`order`]).
    pub tests: Vec<TestDependent>,
    pub name_only_helper_sites_unfollowed: usize,
    pub unexpanded_helpers: usize,
    pub ownerless_sites_without_tests: usize,
    pub unresolved_placement_sites: usize,
    /// The ordinary search met a use outside tests that it could not follow
    /// to a caller, or a declaration used without its name; set by the
    /// search, not by this walk.
    pub callers_uncertain: bool,
    /// Uses outside any declaration that selected their file's tests, also
    /// where every one of those was selected by a reference as well.
    pub file_fallback_sites: usize,
    /// The declarations the walk went through, the change included, that are
    /// not tests themselves.
    pub helpers: Vec<SeedKey>,
    /// Where an attribute or a format string may use the change or one of
    /// `helpers`; set by a search that lists tests, not by this walk.
    pub text_use: Option<super::resolver::TextUseSite>,
}

/// Where a walk state's declaration is placed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
enum Place {
    /// The change itself: every placement of its declaration.
    Any,
    /// One known module placement in one test target.
    Known(PlacementKey),
    /// A source no known placement reaches, followed by its own identity.
    Unplaced,
}

/// One (declaration, placement) the walk reached.
struct State {
    seed: ReferenceSeed,
    place: Place,
    distance: usize,
    /// The weakest tier along the retained path; `None` for the change.
    tier: Option<Tier>,
    /// The state this one was reached from, and the step that reached it.
    via: Option<(usize, TestEvidenceStep)>,
    owner: Option<DependentOwner>,
    span: TextSpan,
}

/// A distinct site, for the per-change limit counts.
type SiteId = (PathBuf, u32, u32, EvidenceKind);

fn site_id(site: &RawSite) -> SiteId {
    (site.path.clone(), site.site.span.start_byte, site.site.span.end_byte, site.site.kind)
}

/// One selected test placement while a walk runs.
struct Selected {
    path: PathBuf,
    owner: DependentOwner,
    span: TextSpan,
    selection: TestSelection,
    distance: usize,
    tier: Option<Tier>,
    evidence: Vec<TestEvidenceStep>,
    key: Option<PlacementKey>,
    placement: TestPlacement,
}

/// One change's walk.
struct Walk {
    states: Vec<State>,
    index: HashMap<(PathBuf, String, Place), usize>,
    /// The change's own declaration, never reached again.
    origin: Option<SeedKey>,
    removed: bool,
    frontier: Vec<usize>,
    selected: Vec<Selected>,
    unfollowed: BTreeSet<SiteId>,
    ownerless: BTreeSet<SiteId>,
    fallbacks: BTreeSet<SiteId>,
    unresolved: BTreeSet<SiteId>,
    unexpanded: usize,
}

/// The test search's settings.
pub(super) struct TestSearch<'r> {
    pub seeds: &'r [ReferenceSeed],
    /// The first level's sites, by request seed.
    pub first: &'r [Vec<RawSite>],
    pub depth: usize,
    pub include_name_only_test_paths: bool,
}

/// What [`walk`] found, by request seed, and the files that limited the
/// searches only the test walk ran.
pub(super) struct WalkResult {
    pub seeds: Vec<SeedTests>,
    pub limited: Vec<LimitedFile>,
    pub inaccessible: Vec<InaccessibleSource>,
}

/// Walks every change to `search.depth`, level by level; each level
/// searches every declaration no earlier search covered, once, in one
/// batch for all changes.
pub(super) fn walk(current: &mut Side<'_>, memo: &mut SearchMemo, search: &TestSearch<'_>) -> WalkResult {
    let mut result = WalkResult { seeds: Vec::new(), limited: Vec::new(), inaccessible: Vec::new() };
    let mut walks: Vec<Walk> = search.seeds.iter().map(|seed| start(current, seed)).collect();
    for distance in 1..=search.depth {
        // The declarations this level expands that no search has covered.
        let mut missing: Vec<ReferenceSeed> = Vec::new();
        let mut wanted: BTreeSet<SeedKey> = BTreeSet::new();
        for walk in &walks {
            for &at in &walk.frontier {
                let state = &walk.states[at];
                if distance == 1 && state.place == Place::Any {
                    continue;
                }
                if let Some(key) = seed_key(&state.seed)
                    && !memo.contains_key(&key)
                    && wanted.insert(key)
                {
                    missing.push(state.seed.clone());
                }
            }
        }
        if !missing.is_empty() {
            let level: Vec<LevelSeed> = missing.iter().map(|seed| super::level_seed(current, seed, None)).collect();
            let found = search::search_level(current, None, &level);
            result.limited.extend(found.limited);
            result.inaccessible.extend(found.inaccessible);
            for (seed, sites) in missing.iter().zip(found.sites) {
                memo.insert(seed_key(seed).expect("a reached declaration has an ID"), Arc::new(sites));
            }
        }
        let current: &Side<'_> = current;
        for (position, walk) in walks.iter_mut().enumerate() {
            let frontier = std::mem::take(&mut walk.frontier);
            for at in frontier {
                let sites: Arc<Vec<RawSite>> = if walk.states[at].place == Place::Any {
                    Arc::new(search.first[position].clone())
                } else {
                    match seed_key(&walk.states[at].seed).and_then(|key| memo.get(&key)) {
                        Some(sites) => sites.clone(),
                        None => continue,
                    }
                };
                advance(current, walk, at, &sites, distance, search.include_name_only_test_paths);
            }
            settle_level(current, walk, distance, search.depth, search.include_name_only_test_paths);
        }
        if walks.iter().all(|walk| walk.frontier.is_empty()) {
            break;
        }
    }
    result.seeds = walks.into_iter().map(finish).collect();
    result
}

/// A change's walk before its first level: the change as the one state,
/// and, for an added or modified runnable test, the change itself.
fn start(current: &Side<'_>, seed: &ReferenceSeed) -> Walk {
    let mut walk = Walk {
        states: Vec::new(),
        index: HashMap::new(),
        origin: seed_key(seed),
        removed: seed.id.is_none(),
        frontier: vec![0],
        selected: Vec::new(),
        unfollowed: BTreeSet::new(),
        ownerless: BTreeSet::new(),
        fallbacks: BTreeSet::new(),
        unresolved: BTreeSet::new(),
        unexpanded: 0,
    };
    let record = seed_record(current, seed);
    walk.states.push(State {
        seed: seed.clone(),
        place: Place::Any,
        distance: 0,
        tier: None,
        via: None,
        owner: record.map(DependentOwner::from_record),
        span: record.map_or_else(TextSpan::default, |record| record.source.declaration_span.clone()),
    });
    // A removed test is never a current selection.
    if let Some(record) = record.filter(|record| record.visibility.is_runnable_test) {
        for fact in placements(current, &seed.file, record) {
            select(&mut walk, Selected {
                path: seed.file.clone(),
                owner: DependentOwner::from_record(record),
                span: record.source.declaration_span.clone(),
                selection: TestSelection::ChangedTest,
                distance: 0,
                tier: None,
                evidence: Vec::new(),
                key: fact.key,
                placement: fact.placement,
            });
        }
    }
    walk
}

/// The current record `seed` names (`None` for a removed declaration).
fn seed_record<'s>(current: &'s Side<'_>, seed: &ReferenceSeed) -> Option<&'s SymbolRecord> {
    let id = seed.id.as_ref()?;
    let (_, index) = current.model(&seed.file)?;
    index.symbols.iter().find(|record| &record.id == id)
}

/// Every placement of the runnable test `record` declared in `path`.
fn placements(current: &Side<'_>, path: &Path, record: &SymbolRecord) -> Vec<TestPlacementFact> {
    let Some((file, index)) = current.model(path) else { return Vec::new() };
    let Some(resolver) = current.resolver(index.language) else { return Vec::new() };
    let site = UseSite { path, source: &file.source, index };
    resolver.test_placements(&site, record)
}

/// The placements a site connects the state `from` to, each with the tier
/// of the site's evidence there: the use placements of its proven pairs at
/// the site's tier, and each placement a name-only use may bind from `from`
/// at name-only (every placement of a name-only site, or the
/// [`uncertain`](SiteTests::uncertain) ones beside a proof), except those
/// proven to bind another declaration; or the site's own source when no
/// route mounts it. A proof with no pair admits only its uncertain
/// placements (its other contexts are unresolved). A placement admitted
/// twice keeps its strongest tier.
fn admissible(current: &Side<'_>, from: &From, site: &RawSite, tests: &SiteTests) -> Vec<(Place, Tier)> {
    let resolver = current.resolver(current.model(&site.path).map_or(from.language, |(_, index)| index.language));
    let compatible = |using: PlacementKey| match from.place {
        Place::Any => true,
        Place::Known(endpoint) => resolver.is_some_and(|resolver| resolver.name_only_compatible(using, endpoint)),
        Place::Unplaced => false,
    };
    let name_only = |placements: &[PlacementKey]| -> Vec<(Place, Tier)> {
        placements
            .iter()
            .copied()
            .filter(|&using| compatible(using) && !tests.excluded.contains(&using))
            .map(|using| (Place::Known(using), Tier::NameOnly))
            .collect()
    };
    if tests.tier == Tier::NameOnly {
        let mut places = name_only(&tests.contexts);
        places.sort_unstable();
        places.dedup();
        return places;
    }
    let mut places: Vec<(Place, Tier)> = tests
        .pairs
        .iter()
        .filter(|(_, endpoint)| match (from.place, endpoint) {
            (Place::Any, _) | (Place::Known(_), None) => true,
            (Place::Known(known), Some(endpoint)) => known == *endpoint,
            (Place::Unplaced, _) => false,
        })
        .map(|&(using, _)| (Place::Known(using), tests.tier))
        .collect();
    places.extend(name_only(&tests.uncertain));
    // Same-file evidence in a source no route mounts follows the source.
    if tests.contexts.is_empty()
        && tests.pairs.is_empty()
        && site.path == from.file
        && site.tier == Tier::Established
        && matches!(from.place, Place::Any | Place::Unplaced)
    {
        places.push((Place::Unplaced, tests.tier));
    }
    // Strongest first within a placement.
    places.sort_unstable();
    places.dedup_by_key(|(place, _)| *place);
    places
}

/// What a site is followed from: the state's placement, path tier and
/// declaration.
struct From {
    place: Place,
    tier: Option<Tier>,
    file: PathBuf,
    language: crate::shared::ProgrammingLanguage,
}

/// Follows every site of the state at `at`, found at `distance`.
fn advance(current: &Side<'_>, walk: &mut Walk, at: usize, sites: &[RawSite], distance: usize, opt_in: bool) {
    let from = {
        let state = &walk.states[at];
        From { place: state.place, tier: state.tier, file: state.seed.file.clone(), language: state.seed.language }
    };
    let from = &from;
    for site in sites {
        let Some(tests) = site.tests.as_deref() else { continue };
        let owner = match (&site.owner, &site.owner_seed) {
            (Some(owner), Some(seed)) => Some((owner.clone(), seed.clone(), site.region.clone())),
            _ => tests.owner.clone(),
        };
        let mut admitted = admissible(current, from, site, tests);
        // An unfollowed uncertain reference: only a test named directly by
        // the change is a candidate. A site counts once, whether it is
        // uncertain everywhere or only beside a proven placement.
        if !opt_in {
            let terminal = from.place == Place::Any
                && owner.as_ref().is_none_or(|(owner, _, _)| owner.is_runnable_test);
            if !terminal {
                let before = admitted.len();
                admitted.retain(|&(_, tier)| tier != Tier::NameOnly);
                let name_only = tests.tier == Tier::NameOnly;
                if owner.is_some() && (name_only || admitted.len() < before) {
                    walk.unfollowed.insert(site_id(site));
                }
                if name_only {
                    continue;
                }
            }
        }
        let places: Vec<Place> = admitted.iter().map(|&(place, _)| place).collect();
        let path_tier = |tier: Tier| from.tier.map_or(tier, |from| from.max(tier));
        let tier = path_tier(tests.tier);
        let step = TestEvidenceStep {
            file: site.path.clone(),
            owner: owner.as_ref().map(|(owner, _, _)| owner.clone()),
            span: owner.as_ref().map_or_else(|| site.region.clone(), |(_, _, span)| span.clone()),
            site: site.site.clone(),
            // A removed seed's proven placement pairs are its dangling
            // proof, even where the ordinary answer stays name-only; an
            // uncertain placement beside them is not.
            dangling: walk.removed && from.place == Place::Any && tests.tier != Tier::NameOnly,
        };
        let Some((owner, seed, span)) = owner else {
            if tests.import {
                continue;
            }
            fallback(current, walk, at, site, tests, &admitted, distance, step);
            continue;
        };
        let unresolved = counted_unresolved(tests, &places);
        if !unresolved.is_empty() {
            walk.unresolved.insert(site_id(site));
            if owner.is_runnable_test {
                let path = walk.states[at].path_steps(walk, step.clone());
                let followed = !places.is_empty();
                select_unresolved(current, walk, &site.path, &owner, &span, distance, Some(tier), path, unresolved, followed);
            }
        }
        if places.is_empty() {
            continue;
        }
        if walk.origin.as_ref().is_some_and(|origin| origin.0 == seed.file && Some(&origin.1) == seed.id.as_ref().map(|id| &id.0)) {
            continue;
        }
        let Some(id) = seed.id.as_ref().map(|id| id.0.clone()) else { continue };
        for (place, place_tier) in admitted {
            let tier = path_tier(place_tier);
            let step = TestEvidenceStep { dangling: step.dangling && place_tier != Tier::NameOnly, ..step.clone() };
            let key = (seed.file.clone(), id.clone(), place);
            match walk.index.get(&key) {
                Some(&known) => {
                    let state = &mut walk.states[known];
                    // Equally short paths keep the strongest weakest tier;
                    // the first one found wins a tie.
                    if state.distance == distance && state.tier.is_some_and(|known| tier < known) {
                        state.tier = Some(tier);
                        state.via = Some((at, step.clone()));
                    }
                }
                None => {
                    walk.index.insert(key, walk.states.len());
                    walk.frontier.push(walk.states.len());
                    walk.states.push(State {
                        seed: seed.clone(),
                        place,
                        distance,
                        tier: Some(tier),
                        via: Some((at, step.clone())),
                        owner: Some(owner.clone()),
                        span: span.clone(),
                    });
                }
            }
        }
    }
}

impl State {
    /// The witness of this state followed by `last`.
    fn path_steps(&self, walk: &Walk, last: TestEvidenceStep) -> Vec<TestEvidenceStep> {
        let mut steps = vec![last];
        let mut via = self.via.as_ref();
        while let Some((previous, step)) = via {
            steps.push(step.clone());
            via = walk.states[*previous].via.as_ref();
        }
        steps.reverse();
        steps
    }
}

/// The unresolved contexts that count a site, given the places it is
/// followed into: every one when it is followed nowhere; beside proven
/// placements only its own route's (see [`SiteTests::route_unresolved`]),
/// as its file's graph-level contexts are already carried by the tests
/// placed there; none when it is followed into its unplaced source, which
/// carries its own.
fn counted_unresolved<'t>(tests: &'t SiteTests, places: &[Place]) -> &'t [UnresolvedContext] {
    if places.is_empty() {
        &tests.unresolved
    } else if places.contains(&Place::Unplaced) {
        &[]
    } else {
        &tests.route_unresolved
    }
}

/// Selects the tests of an ownerless site's file in the site's admissible
/// placements (with their tiers, see [`admissible`]); counts the site when
/// there are none, and as unresolved when [`counted_unresolved`] gives it
/// any context. A test reached only through name-only placements carries no
/// dangling proof.
#[allow(clippy::too_many_arguments)]
fn fallback(
    current: &Side<'_>, walk: &mut Walk, at: usize, site: &RawSite, tests: &SiteTests, admitted: &[(Place, Tier)],
    distance: usize, step: TestEvidenceStep,
) {
    let mut found = false;
    let places: Vec<Place> = admitted.iter().map(|&(place, _)| place).collect();
    let unplaced = places.contains(&Place::Unplaced) || (places.is_empty() && !tests.unresolved.is_empty());
    if let Some((_, index)) = current.model(&site.path) {
        let resolver = current.resolver(index.language);
        // A test of an inline module of the file shares the site's route;
        // the strongest such route's tier decides.
        let routed = |key: PlacementKey| {
            admitted
                .iter()
                .filter(|(place, _)| match place {
                    Place::Known(known) => resolver.is_some_and(|resolver| resolver.same_file_route(*known, key)),
                    _ => false,
                })
                .map(|&(_, tier)| tier)
                .min()
        };
        let records: Vec<&SymbolRecord> = index.symbols.iter().filter(|record| record.visibility.is_runnable_test).collect();
        for record in records {
            for fact in placements(current, &site.path, record) {
                let route = match fact.key {
                    Some(key) => routed(key),
                    None => (unplaced || !places.is_empty()).then_some(tests.tier),
                };
                let Some(route) = route else { continue };
                found = true;
                let step = TestEvidenceStep { dangling: step.dangling && route != Tier::NameOnly, ..step.clone() };
                let evidence = walk.states[at].path_steps(walk, step);
                select(walk, Selected {
                    path: site.path.clone(),
                    owner: DependentOwner::from_record(record),
                    span: record.source.declaration_span.clone(),
                    selection: TestSelection::FileFallback,
                    distance,
                    tier: None,
                    evidence,
                    key: fact.key,
                    placement: fact.placement,
                });
            }
        }
    }
    let sites = if found { &mut walk.fallbacks } else { &mut walk.ownerless };
    sites.insert(site_id(site));
    if !counted_unresolved(tests, &places).is_empty() {
        walk.unresolved.insert(site_id(site));
    }
}

/// Selects a test reached through an unknown placement: its own
/// unresolved placements, or one per unresolved context of the site. A
/// test also `followed` into proven placements lists one per context of
/// the site's route: its own unresolved placements are selected when the
/// followed state is settled.
#[allow(clippy::too_many_arguments)]
fn select_unresolved(
    current: &Side<'_>, walk: &mut Walk, path: &Path, owner: &DependentOwner, span: &TextSpan, distance: usize,
    tier: Option<Tier>, evidence: Vec<TestEvidenceStep>, unresolved: &[UnresolvedContext], followed: bool,
) {
    let record = current
        .model(path)
        .and_then(|(_, index)| index.symbols.iter().find(|record| record.id == owner.id))
        .filter(|_| !followed);
    let mut facts: Vec<TestPlacementFact> = record
        .map(|record| placements(current, path, record))
        .unwrap_or_default()
        .into_iter()
        .filter(|fact| fact.key.is_none())
        .collect();
    if facts.is_empty() {
        facts = unresolved
            .iter()
            .map(|context| TestPlacementFact {
                key: None,
                placement: TestPlacement::Unplaced { reason: context.reason, nextest: None },
            })
            .collect();
    }
    for fact in facts {
        select(walk, Selected {
            path: path.to_path_buf(),
            owner: owner.clone(),
            span: span.clone(),
            selection: TestSelection::ReferencePath,
            distance,
            tier,
            evidence: evidence.clone(),
            key: None,
            placement: fact.placement,
        });
    }
}

/// After a level: selects the tests first reached at `distance`, and
/// counts the helpers the depth bound leaves unexpanded. Without the
/// opt-in, a test reached by a name-only reference is not expanded.
fn settle_level(current: &Side<'_>, walk: &mut Walk, distance: usize, depth: usize, opt_in: bool) {
    let reached = walk.frontier.clone();
    for at in reached {
        let state = &walk.states[at];
        let Some(owner) = state.owner.clone() else { continue };
        if !owner.is_runnable_test {
            if distance == depth {
                walk.unexpanded += 1;
            }
            continue;
        }
        let evidence = match &state.via {
            Some((previous, step)) => walk.states[*previous].path_steps(walk, step.clone()),
            None => Vec::new(),
        };
        let (path, span, tier) = (state.seed.file.clone(), state.span.clone(), state.tier);
        let place = state.place;
        let Some(record) = current.model(&path).and_then(|(_, index)| index.symbols.iter().find(|record| record.id == owner.id))
        else {
            continue;
        };
        let facts: Vec<TestPlacementFact> = placements(current, &path, record)
            .into_iter()
            .filter(|fact| match (place, fact.key) {
                (Place::Known(key), Some(fact)) => key == fact,
                (_, None) => true,
                (_, Some(_)) => false,
            })
            .collect();
        let facts = if facts.is_empty() {
            vec![TestPlacementFact {
                key: None,
                placement: TestPlacement::Unplaced { reason: UnplacedReason::IncompleteModuleGraph, nextest: None },
            }]
        } else {
            facts
        };
        for fact in facts {
            select(walk, Selected {
                path: path.clone(),
                owner: owner.clone(),
                span: span.clone(),
                selection: TestSelection::ReferencePath,
                distance,
                tier,
                evidence: evidence.clone(),
                key: fact.key,
                placement: fact.placement,
            });
        }
    }
    if distance == depth {
        walk.frontier.clear();
    }
    let states = &walk.states;
    walk.frontier.retain(|&at| opt_in || states[at].tier != Some(Tier::NameOnly));
}

/// Keeps one selection per test declaration and placement: the first by
/// selection precedence, then distance, then tier; the first found wins a
/// tie.
fn select(walk: &mut Walk, candidate: Selected) {
    let rank = |selected: &Selected| (selected.selection, selected.distance, selected.tier.map_or(3, |tier| tier as u8));
    let same = |selected: &Selected| {
        selected.path == candidate.path
            && selected.owner.id == candidate.owner.id
            && match (selected.key, candidate.key) {
                (Some(left), Some(right)) => left == right,
                (None, None) => selected.placement == candidate.placement,
                _ => false,
            }
    };
    match walk.selected.iter().position(same) {
        Some(at) => {
            if rank(&candidate) < rank(&walk.selected[at]) {
                walk.selected[at] = candidate;
            }
        }
        None => walk.selected.push(candidate),
    }
}

fn finish(walk: Walk) -> SeedTests {
    let helpers: BTreeSet<SeedKey> = walk
        .states
        .iter()
        .filter(|state| state.owner.as_ref().is_some_and(|owner| !owner.is_runnable_test))
        .filter_map(|state| seed_key(&state.seed))
        .collect();
    let mut tests: Vec<TestDependent> = walk
        .selected
        .into_iter()
        .map(|selected| TestDependent {
            file: selected.path,
            owner: selected.owner,
            span: selected.span,
            selection: selected.selection,
            distance: selected.distance,
            tier: selected.tier,
            evidence: selected.evidence,
            placement: selected.placement,
        })
        .collect();
    order(&mut tests);
    SeedTests {
        tests,
        name_only_helper_sites_unfollowed: walk.unfollowed.len(),
        unexpanded_helpers: walk.unexpanded,
        ownerless_sites_without_tests: walk.ownerless.len(),
        unresolved_placement_sites: walk.unresolved.len(),
        callers_uncertain: false,
        file_fallback_sites: walk.fallbacks.len(),
        helpers: helpers.into_iter().collect(),
        text_use: None,
    }
}

/// Sorts tests into report order: distance, selection, tier (strongest
/// first, none last), file, declaration span, then the target's kind and
/// name and the runtime name (missing facts last), the target root and the
/// unplaced reason.
pub(crate) fn order(tests: &mut [TestDependent]) {
    fn last<T: Ord + Clone>(value: Option<&T>) -> (bool, Option<T>) {
        (value.is_none(), value.cloned())
    }
    tests.sort_by_cached_key(|test| {
        let (nextest, reason): (Option<&NextestPlacement>, Option<UnplacedReason>) = match &test.placement {
            TestPlacement::Placed(RunnerPlacement::Nextest(nextest)) => (Some(nextest), None),
            TestPlacement::Unplaced { reason, nextest } => (nextest.as_ref(), Some(*reason)),
        };
        let target = nextest.and_then(|nextest| nextest.target.as_ref());
        (
            test.distance,
            test.selection,
            test.tier.map_or(3, |tier| tier as u8),
            test.file.clone(),
            test.span.start_byte,
            test.span.end_byte,
            last(target.map(|target| &target.kind)),
            last(target.and_then(|target| target.name.as_ref())),
            last(nextest.and_then(|nextest| nextest.test_name.as_ref())),
            target.map(|target| target.root.clone()),
            reason,
        )
    });
}
