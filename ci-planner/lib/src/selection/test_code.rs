//! Which tests a pull request that changes only test code has to run.
//!
//! Each changed file is decided for each test binary that compiles it, and
//! the answers are joined afterwards, so a test found for one edit never
//! hides another edit nothing was found for. An edit the search accounts for
//! selects the tests it reaches; any other selects every test of the binary;
//! and one whose binaries are not known, or are gone, leaves its package to
//! ordinary selection. The rules are described in
//! `docs/cicd/test-inputs.md`.
//!
//! [`shipped`] asks the same search what a change to shipped code reaches.
//! Nothing is selected from its answer.

pub mod shipped;

use std::collections::{BTreeMap, BTreeSet};
use std::num::NonZeroUsize;
use std::time::Instant;

use evidence_client::plan_contract::selectors::{Selector, TEST_FILTER_LIMIT, fitted};
use tree_hugger::blast_radius::snapshot::{
    ChangeSubject, SnapshotChange, SnapshotReport, SnapshotRequest, SnapshotTarget, SnapshotTest, analyze,
};
use tree_hugger::change::ChangeKind;
use tree_hugger::package::manifest::CargoTargetKind;

use crate::doc::Object;
use crate::error::Result;
use crate::host::SourceTree;
use crate::inputs::scan::NON_L1_MARKERS;
use crate::inputs::written::{BinarySources, Holds};
use crate::policy::truthy;
use crate::projection::field;
use crate::selection::cells::string_list;
use crate::selection::changes::{TestTargets, binary_id, compiled_sources};

/// How many references away from a change a test is still searched for.
const DEPTH: NonZeroUsize = NonZeroUsize::new(3).expect("three is not zero");

/// Reasons a cell states before the rest are counted.
const LISTED_REASONS: usize = 12;

/// The tiers a plan has cells for, in gate order.
const TIERS: &[&str] = &["L1", "L2", "browser"];

/// What one tier of a narrowed package runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TierTests {
    /// The selected tests; `None` for the whole tier.
    pub selectors: Option<Vec<Selector>>,
    /// Why, the widest selection's reasons first.
    pub reasons: Vec<String>,
}

/// The tiers a test-only change reaches in one package. One it does not name
/// has no affected test.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PackageTests {
    pub tiers: BTreeMap<&'static str, TierTests>,
    /// Changes that select nothing, and why.
    pub notes: Vec<String>,
}

/// What test-only changes require of one package.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decision {
    Tests(PackageTests),
    /// Ordinary selection, for this reason.
    Ordinary(String),
}

/// What test-only changes require of each package they affect.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TestCode {
    /// Changed files that are no package's source.
    pub test_only: BTreeSet<String>,
    /// Why a package needs ordinary selection, by package.
    pub ordinary: BTreeMap<String, String>,
    pub narrowed: BTreeMap<String, PackageTests>,
}

/// Why no answer can be given at all.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unavailable(pub String);

/// The search, and when it must stop.
pub struct Analysis<'a> {
    pub base: &'a SourceTree,
    pub head: &'a SourceTree,
    pub deadline: Instant,
}

impl Analysis<'_> {
    /// Decide `package`, whose changed files are `files` and whose CI policy
    /// record is `policy`. The inner `Err` is a search that ran out of time or
    /// failed, after which no package may be narrowed: which one it was would
    /// otherwise depend on the machine.
    ///
    /// # Errors
    ///
    /// A `KeyError` for a policy member read here.
    pub fn package(
        &self,
        package: &str,
        files: &BTreeMap<String, TestTargets>,
        policy: &Object,
    ) -> Result<std::result::Result<Decision, Unavailable>> {
        if policy.get("unimplemented").is_some_and(truthy) {
            return Ok(Ok(Decision::Ordinary(format!("{package} is declared unimplemented, so its tests are not searched"))));
        }
        let mut enabled: BTreeMap<&str, Vec<Compiled>> = BTreeMap::new();
        for (path, targets) in files {
            match self.compiled(package, targets) {
                Ok(binaries) => {
                    enabled.insert(path, binaries);
                }
                Err(gone) => {
                    return Ok(Ok(Decision::Ordinary(format!(
                        "test code changed in {path}, which {gone} compiled and no target of that name and kind does now"
                    ))));
                }
            }
        }
        let report = match self.search(package, files.keys()) {
            Ok(report) => report,
            Err(unavailable) => return Ok(Err(unavailable)),
        };
        let mut selection = Tiers::new(self.head, package, policy, &report)?;
        self.join(&mut selection, &enabled, &report);
        Ok(Ok(selection.decide()))
    }

    /// Search `package` for the tests its changed files among `paths` reach.
    fn search<'p>(
        &self,
        package: &str,
        paths: impl IntoIterator<Item = &'p String>,
    ) -> std::result::Result<SnapshotReport, Unavailable> {
        if Instant::now() >= self.deadline {
            return Err(Unavailable(format!("the search for changed tests ran out of time before {package}")));
        }
        let directory = self.head.routes().packages().find(|(name, _)| *name == package).map_or("", |(_, directory)| directory);
        let changed: Vec<String> = paths.into_iter().filter(|path| self.owns(package, path)).cloned().collect();
        analyze(SnapshotRequest { directory, base: self.base, head: self.head, changed: &changed, depth: DEPTH })
            .map_err(|error| Unavailable(format!("the search for changed tests failed in {package}: {error}")))
    }

    fn owns(&self, package: &str, path: &str) -> bool {
        self.head.routes().owner(path) == Some(package)
    }

    /// Join what `report` found for each test-only file, given the binaries
    /// that compile it.
    fn join(&self, selection: &mut Tiers<'_>, enabled: &BTreeMap<&str, Vec<Compiled>>, report: &SnapshotReport) {
        let package = selection.package;
        for (path, binaries) in enabled {
            if binaries.is_empty() {
                selection.notes.push(format!("{path} is compiled only by targets CI never builds"));
            }
            let mut resolved = Vec::new();
            for binary in binaries {
                match &binary.unresolved {
                    Some(why) => selection.binary(&binary.id, &format!("it may use {path} in a way that cannot be followed: {why}")),
                    None if binary.removed => selection.binary(&binary.id, &format!("it no longer compiles {path}")),
                    None => resolved.push(binary.id.as_str()),
                }
            }
            let affected = Affected::Binaries(&resolved);
            match self.unsearched(package, path, report) {
                Some(why) => selection.widen(&affected, &why),
                None => selection.file(path, &affected, &report.changes),
            }
        }
    }

    /// Why the search of `package` cannot answer for a changed file.
    fn unsearched(&self, package: &str, path: &str, report: &SnapshotReport) -> Option<String> {
        if !self.owns(package, path) {
            return Some(format!("{path} is outside {package}'s directory, where changes are not searched"));
        }
        if let Some(error) = report.errors.iter().find(|error| error.path == path) {
            return Some(format!("{path} could not be analyzed: {}", error.reason));
        }
        let limit = self.search_limits(package, report).next()?;
        Some(format!("{package} could not be searched completely: {limit}"))
    }

    /// The head binaries that compile, or no longer compile, a file, without
    /// the ones CI never builds. `Err` names a base target the head lacks.
    fn compiled(&self, package: &str, targets: &TestTargets) -> std::result::Result<Vec<Compiled>, String> {
        let (base, head) = (self.base.routes().targets(), self.head.routes().targets());
        let mut found: BTreeMap<usize, Compiled> = BTreeMap::new();
        for used in &targets.head {
            let id = binary_id(&head[used.target]);
            found.insert(used.target, Compiled { id, unresolved: used.unresolved.clone(), removed: false });
        }
        for used in targets.base.iter().filter(|used| !base[used.target].disabled_in_ci) {
            let was = &base[used.target];
            let now = head
                .iter()
                .position(|target| target.package == package && target.kind == was.kind && target.name == was.name)
                .ok_or_else(|| format!("`{}`", binary_id(was)))?;
            // What only the base could not resolve no longer matters: the
            // head's own build is the one under test.
            found.entry(now).or_insert_with(|| Compiled { id: binary_id(was), unresolved: None, removed: true });
        }
        Ok(found.into_iter().filter(|(at, _)| !head[*at].disabled_in_ci).map(|(_, compiled)| compiled).collect())
    }

    /// What limited every search of `package`. A file nothing compiles, such
    /// as a deliberately broken fixture, limits nothing.
    fn search_limits(&self, package: &str, report: &SnapshotReport) -> impl Iterator<Item = String> {
        let compiled = move |path: &str| {
            !path.ends_with(".rs")
                || [self.base, self.head].iter().any(|tree| {
                    tree.routes().routes(path).iter().any(|route| tree.routes().targets()[route.target].package == package)
                })
        };
        report.limits.iter().filter(move |limit| compiled(&limit.path)).map(|limit| format!("{}: {}", limit.path, limit.reason))
    }
}

/// One test binary a changed file concerns.
struct Compiled {
    id: String,
    unresolved: Option<String>,
    /// Only the base's build of it compiled the file.
    removed: bool,
}

/// The tests one binary is known to hold, by tier.
#[derive(Default)]
struct Held {
    /// Tiers with a test every environment runs.
    certain: BTreeSet<&'static str>,
    /// Tiers whose known tests all have a condition or are ignored.
    conditional: BTreeSet<&'static str>,
}

/// What a change nothing accounts for makes necessary.
enum Affected<'a> {
    /// These binaries compile the file, and nothing else uses it.
    Binaries(&'a [&'a str]),
    /// The file is shipped, so any test of the package may depend on it.
    /// These binaries compile it.
    Package(&'a [&'a str]),
}

/// The selection of one package while its changes are joined.
struct Tiers<'a> {
    tree: &'a SourceTree,
    package: &'a str,
    declared: Vec<&'static str>,
    include_slow: bool,
    held: BTreeMap<String, Held>,
    /// What each binary asked about may hold beyond `held`.
    sources: BTreeMap<String, BinarySources>,
    chosen: BTreeMap<&'static str, Chosen>,
    /// Every test the search named for a change, whatever was then selected.
    named: BTreeMap<&'static str, BTreeSet<Selector>>,
    notes: Vec<String>,
}

#[derive(Default)]
struct Chosen {
    whole: bool,
    selectors: BTreeSet<Selector>,
    reasons: BTreeSet<Reason>,
}

/// Why something was selected. Ordered by how much it selects, so that a
/// widening is never among the reasons [`listed`] only counts.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct Reason(Breadth, String);

#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum Breadth {
    Tier,
    /// The named tests of every binary at once, for want of room.
    FilterLimit,
    Binary,
    Tests,
}

impl Chosen {
    fn because(&mut self, breadth: Breadth, why: String) {
        self.reasons.insert(Reason(breadth, why));
    }

    /// The selectors a cell may carry, `None` for the whole tier. Records why
    /// when a filter's length limit widens what was selected.
    fn fit(&mut self, tier: &str) -> Option<Vec<Selector>> {
        if self.whole {
            return None;
        }
        let selection = fitted(self.selectors.iter().cloned());
        match &selection {
            None => {
                let why = format!("the whole {tier} tier: a {TEST_FILTER_LIMIT}-byte filter cannot name the tests");
                self.because(Breadth::Tier, why);
            }
            Some(kept) if kept.iter().any(|one| !self.selectors.contains(one)) => {
                let why = format!("every {tier} test of each selected binary: a {TEST_FILTER_LIMIT}-byte filter cannot name the tests one by one");
                self.because(Breadth::FilterLimit, why);
            }
            Some(_) => {}
        }
        selection
    }

    fn listed_reasons(self) -> Vec<String> {
        listed(self.reasons.into_iter().map(|Reason(_, why)| why))
    }
}

impl<'a> Tiers<'a> {
    fn new(tree: &'a SourceTree, package: &'a str, policy: &Object, report: &SnapshotReport) -> Result<Self> {
        let declared = string_list(policy, "tiers")?;
        let include_slow = truthy(field(policy, "l1_include_slow")?);
        Ok(Self {
            tree,
            package,
            declared: TIERS.iter().copied().filter(|tier| declared.iter().any(|name| name == tier)).collect(),
            include_slow,
            held: Self::held(package, &report.tests, include_slow),
            sources: BTreeMap::new(),
            chosen: BTreeMap::new(),
            named: BTreeMap::new(),
            notes: Vec::new(),
        })
    }

    fn held(package: &str, tests: &[SnapshotTest], include_slow: bool) -> BTreeMap<String, Held> {
        let mut held: BTreeMap<String, Held> = BTreeMap::new();
        for test in tests {
            let (Some(target), Some(name)) = (&test.target, &test.name) else { continue };
            let binary = held.entry(test_binary(package, target)).or_default();
            for tier in tiers_of(package, name, include_slow) {
                let certain = test.condition.is_none() && !test.ignored;
                if certain { &mut binary.certain } else { &mut binary.conditional }.insert(tier);
            }
        }
        held
    }

    /// Select everything `affected`, because `why`.
    fn widen(&mut self, affected: &Affected<'_>, why: &str) {
        match affected {
            Affected::Binaries(binaries) => binaries.iter().for_each(|binary| self.binary(binary, why)),
            Affected::Package(_) => self.whole(why),
        }
    }

    /// Select every declared tier whole.
    fn whole(&mut self, why: &str) {
        for tier in self.declared.clone() {
            let chosen = self.chosen.entry(tier).or_default();
            chosen.whole = true;
            chosen.because(Breadth::Tier, format!("the whole {tier} tier: {why}"));
        }
    }

    /// Join the changes of one file.
    fn file(&mut self, path: &str, affected: &Affected<'_>, changes: &[SnapshotChange]) {
        let (Affected::Binaries(binaries) | Affected::Package(binaries)) = affected;
        let here = |change: &&SnapshotChange| {
            change.path == path || matches!(&change.subject, ChangeSubject::Moved { from } if from == path)
        };
        let changes: Vec<&SnapshotChange> = changes.iter().filter(here).collect();
        if changes.is_empty() {
            let why = format!("no changed declaration was found in {path}");
            self.widen(affected, &why);
        }
        for change in changes {
            let at = format!("{path}:{}", change.line);
            let unaccounted = match &change.subject {
                ChangeSubject::FileLevel => Some(format!("{at} changed outside every function and type")),
                ChangeSubject::Moved { from } => Some(format!("{from} moved to {}", change.path)),
                ChangeSubject::Declaration { name, kind: ChangeKind::Removed, runnable_test: true } => {
                    Some(format!("the test `{name}` was deleted from {path}"))
                }
                ChangeSubject::Declaration { name, .. } if !change.uncertainties.is_empty() => {
                    let why: Vec<String> = change.uncertainties.iter().map(ToString::to_string).collect();
                    Some(format!("the callers of `{name}` ({at}) are not all known: {}", why.join("; ")))
                }
                ChangeSubject::Declaration { name, .. } if change.tests.is_empty() => {
                    Some(format!("no test was found that uses `{name}` ({at})"))
                }
                ChangeSubject::Declaration { .. } => None,
            };
            if let Some(why) = unaccounted {
                change.tests.iter().for_each(|test| drop(self.name(test)));
                self.widen(affected, &why);
                continue;
            }
            let ChangeSubject::Declaration { name, .. } = &change.subject else { continue };
            let mut reached = BTreeSet::new();
            for test in &change.tests {
                if let Some(binary) = self.test(test, name, &at) {
                    reached.insert(binary);
                }
            }
            for binary in binaries.iter().filter(|binary| !reached.contains(**binary)) {
                self.binary(binary, &format!("no test of it was found that uses `{name}` ({at})"));
            }
        }
    }

    /// Record one reached test, and return its binary and the tiers that run
    /// it, none for one CI never builds. `None` for a test without a place.
    fn name(&mut self, test: &SnapshotTest) -> Option<(String, Vec<&'static str>)> {
        let (target, name) = test.target.as_ref().zip(test.name.as_ref())?;
        let binary = test_binary(self.package, target);
        let disabled = self.tree.routes().targets().iter().any(|target| target.disabled_in_ci && binary_id(target) == binary);
        if disabled {
            return Some((binary, Vec::new()));
        }
        let tiers: Vec<&'static str> =
            tiers_of(self.package, name, self.include_slow).into_iter().filter(|tier| self.declared.contains(tier)).collect();
        if tiers.is_empty() {
            self.notes.push(format!("`{name}` of {binary} belongs to no tier CI runs for {}", self.package));
        }
        for tier in &tiers {
            self.named.entry(tier).or_default().insert(selector_of(&binary, name, test));
        }
        Some((binary, tiers))
    }

    /// Select one reached test, and return its binary.
    fn test(&mut self, test: &SnapshotTest, changed: &str, at: &str) -> Option<String> {
        let (binary, tiers) = self.name(test)?;
        let name = test.name.as_ref()?;
        for tier in tiers {
            let uncertain = match (&test.condition, test.ignored) {
                (Some(condition), _) => Some(format!("`{name}` is compiled only under cfg({condition})")),
                (None, true) => Some(format!("`{name}` is ignored")),
                (None, false) => None,
            };
            if let Some(why) = uncertain {
                self.tier_of_binary(&binary, tier, &why);
                continue;
            }
            let chosen = self.chosen.entry(tier).or_default();
            chosen.selectors.insert(selector_of(&binary, name, test));
            let why = if changed.rsplit("::").next() == name.rsplit("::").next() {
                format!("test `{name}` of {binary} changed ({at})")
            } else {
                format!("tests of {binary} use `{changed}` ({at})")
            };
            chosen.because(Breadth::Tests, why);
        }
        Some(binary)
    }

    /// Select every test of `binary`, in every tier it can contribute to.
    fn binary(&mut self, binary: &str, why: &str) {
        for tier in self.declared.clone() {
            if self.may_hold(binary, tier) {
                self.tier_of_binary(binary, tier, why);
            }
        }
    }

    /// Select what `tier` runs of `binary`: the binary, when a test certain
    /// to run proves the filter matches something, and otherwise the tier.
    fn tier_of_binary(&mut self, binary: &str, tier: &'static str, why: &str) {
        let certain = self.held.get(binary).is_some_and(|held| held.certain.contains(tier));
        let chosen = self.chosen.entry(tier).or_default();
        if certain {
            chosen.selectors.insert(Selector::binary(binary));
            chosen.because(Breadth::Binary, format!("every {tier} test of {binary}: {why}"));
        } else {
            chosen.whole = true;
            let why = format!("the whole {tier} tier: {why}, and no {tier} test of {binary} is certain to run in every environment");
            chosen.because(Breadth::Tier, why);
        }
    }

    /// Whether `binary` may hold a test of `tier`. The search does not see a
    /// test that a macro writes, or one in a file outside the package's
    /// directory, so its files are read for what may write or hold one. A
    /// binary the search found no test in at all may always hold an L1 test.
    fn may_hold(&mut self, binary: &str, tier: &str) -> bool {
        let held = self.held.get(binary);
        if held.is_some_and(|held| held.certain.contains(tier) || held.conditional.contains(tier))
            || (tier == "L1" && held.is_none_or(|held| held.certain.is_empty() && held.conditional.is_empty()))
        {
            return true;
        }
        let tree = self.tree;
        let sources = self.sources.entry(binary.to_owned()).or_insert_with(|| {
            let mut sources = BinarySources::new(true);
            for at in (0..tree.routes().targets().len()).filter(|at| binary_id(&tree.routes().targets()[*at]) == binary) {
                for (module, text) in compiled_sources(tree, at) {
                    let module: Vec<String> = module.split("::").filter(|part| !part.is_empty()).map(str::to_owned).collect();
                    match text {
                        Some(text) => sources.add(&module, &text),
                        None => sources.add_unknown(),
                    }
                }
            }
            sources
        });
        let written = match tier {
            "L1" => sources.writes_l1(self.include_slow) != Holds::No,
            "L2" => sources.may_write_marked("level2_"),
            _ => sources.may_write_marked("browser_"),
        };
        written || sources.tests().iter().any(|name| tiers_of(self.package, name, self.include_slow).contains(&tier))
    }

    fn decide(self) -> Decision {
        let mut tests = PackageTests { tiers: BTreeMap::new(), notes: self.notes };
        for (tier, mut chosen) in self.chosen {
            let selectors = chosen.fit(tier);
            if selectors.is_none() && !chosen.whole {
                return Decision::Ordinary(format!(
                    "test code changed in more {tier} tests than a {TEST_FILTER_LIMIT}-byte filter can name"
                ));
            }
            tests.tiers.insert(tier, TierTests { selectors, reasons: chosen.listed_reasons() });
        }
        tests.notes.sort();
        tests.notes.dedup();
        Decision::Tests(tests)
    }
}

fn selector_of(binary: &str, name: &str, test: &SnapshotTest) -> Selector {
    if test.expands { Selector::family(binary, name) } else { Selector::exact(binary, name) }
}

/// The first [`LISTED_REASONS`] of `reasons`, and how many more there are.
fn listed(reasons: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut listed: Vec<String> = reasons.into_iter().collect();
    let more = listed.len().saturating_sub(LISTED_REASONS);
    if more > 0 {
        listed.truncate(LISTED_REASONS);
        listed.push(format!("{more} more reason(s)"));
    }
    listed
}

/// nextest's identity for the binary a search placed a test in.
fn test_binary(package: &str, target: &SnapshotTarget) -> String {
    match target.kind {
        CargoTargetKind::Lib | CargoTargetKind::ProcMacro => package.to_owned(),
        CargoTargetKind::Bin => format!("{package}::bin/{}", target.name),
        _ => format!("{package}::{}", target.name),
    }
}

/// The tiers whose name rule (`just _tier_filter`) admits the test `name`.
fn tiers_of(package: &str, name: &str, include_slow: bool) -> Vec<&'static str> {
    let marked = |marker: &str| name.split("::").any(|segment| segment.starts_with(marker));
    let excluded = NON_L1_MARKERS.iter().any(|marker| marked(marker) && !(include_slow && *marker == "slow_"));
    let mut tiers = Vec::new();
    if !excluded && !(package == "git-wt-cli" && marked("perf_")) {
        tiers.push("L1");
    }
    tiers.extend([("level2_", "L2"), ("browser_", "browser")].into_iter().filter(|(marker, _)| marked(marker)).map(|(_, tier)| tier));
    tiers
}
