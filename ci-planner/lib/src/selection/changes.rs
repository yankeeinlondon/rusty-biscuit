//! What each package uses a changed file for, on both sides of a change:
//! compiled into something it ships, or only into its tests.
//!
//! Both sides count. A file that was shipped at the base, or is at the head,
//! is shipped. The answer does not depend on the event being planned; only
//! what a test-only change may then leave out does
//! ([`crate::selection::test_code`]). See `docs/cicd/test-inputs.md`.

use std::collections::{BTreeMap, BTreeSet};

use evidence_client::git_inputs::routes::{FileUse, IndexedTarget, RouteIndex, TargetKind, TestUse};
use evidence_client::plan_contract::selectors::{Match, Selector};
use tree_hugger::blast_radius::snapshot::SnapshotView;

use crate::host::SourceTree;
use crate::inputs::is_package_source_path;
use crate::inputs::scan::{L1Tests, Reference};
use crate::inputs::written::Holds;
use crate::tables::INTERNAL_PROMPT_PREFIXES;

/// The test targets of one package that compile a changed file.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TestTargets {
    /// Indexes into the base's targets.
    pub base: Vec<TestUse>,
    /// Indexes into the head's targets.
    pub head: Vec<TestUse>,
}

/// What a set of changed Rust files is to every package that uses one.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ChangedCode {
    /// The changed files that are not source of the package whose directory
    /// holds them: only tests compile them there.
    pub test_only: BTreeSet<String>,
    /// Why a package needs ordinary selection, by package.
    pub ordinary: BTreeMap<String, String>,
    /// Each remaining package's changed files, all test-only for it.
    pub tests: BTreeMap<String, BTreeMap<String, TestTargets>>,
}

/// One test target of the head that embeds a changed file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TestEmbed {
    pub package: String,
    pub path: String,
    /// An index into the head's targets.
    pub target: usize,
    /// The modules that name the file; empty when only an unresolved include
    /// may.
    pub modules: BTreeSet<String>,
}

/// What a set of changed files that are not Rust is to every package that
/// compiles one in.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ChangedEmbeds {
    /// Why a package ships a changed file, by package.
    pub shipped: BTreeMap<String, String>,
    /// The test targets of every other package, those CI never builds left
    /// out.
    pub tests: Vec<TestEmbed>,
    /// Files that select nothing although shipped code has an include that
    /// cannot be followed: one line per package.
    pub unplaced: BTreeSet<String>,
}

/// What a change is to every package that compiles one of its files.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Compiled {
    pub code: ChangedCode,
    pub embeds: ChangedEmbeds,
}

impl Compiled {
    /// `base` is `None` when only the head is known. Files of the internal
    /// prompt directories affect nothing, whoever embeds them.
    pub fn of(base: Option<&SourceTree>, head: &SourceTree, paths: &BTreeSet<String>) -> Self {
        let (code, embeds) = considered(paths).partition(|path| path.ends_with(".rs"));
        Self { code: classify(base, head, &code), embeds: embedded(base, head, &embeds) }
    }

    /// The packages whose only use of a changed file with a source suffix,
    /// such as a script, is to embed it in a test, by file.
    pub fn source_embeds(&self) -> BTreeMap<String, BTreeSet<String>> {
        let mut found: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for embed in self.embeds.tests.iter().filter(|embed| is_package_source_path(&embed.path)) {
            found.entry(embed.path.clone()).or_default().insert(embed.package.clone());
        }
        found
    }

    /// The L1 readers among the tests that embed a changed file whose embed
    /// is not among `seen`, those the test-input search found: such a test is
    /// written in a form that search does not read, so its whole binary
    /// stands for it, or the whole tier when only a macro may write the
    /// binary's L1 tests. A binary without an L1 test has no reader.
    pub fn unseen_readers(&self, seen: &[Reference], head: &SourceTree, include_slow: &BTreeSet<String>) -> Vec<Reference> {
        let routes = head.routes();
        let mut holds_l1: BTreeMap<usize, Holds> = BTreeMap::new();
        let mut readers = Vec::new();
        for embed in &self.embeds.tests {
            let seen: Vec<&Reference> =
                seen.iter().filter(|found| found.path == embed.path && found.package == embed.package).collect();
            let target = &routes.targets()[embed.target];
            let id = binary_id(target);
            let sees = |module: Option<&str>| seen.iter().any(|found| stands_for(found, routes, embed.target, &id, module));
            let all = if embed.modules.is_empty() { sees(None) } else { embed.modules.iter().all(|module| sees(Some(module.as_str()))) };
            if all {
                continue;
            }
            let holds = *holds_l1.entry(embed.target).or_insert_with(|| {
                holds_l1_tests(head, embed.target, include_slow.contains(&embed.package))
            });
            if holds != Holds::No {
                readers.push(Reference {
                    path: embed.path.clone(),
                    package: embed.package.clone(),
                    source: target.root.clone(),
                    line: 1,
                    embedded: true,
                    product: false,
                    unit: Some(Selector::binary(id)),
                    whole_tier: holds == Holds::Maybe,
                });
            }
        }
        readers
    }
}

/// Whether the search's `found` is the embed that `target`, with nextest's
/// identity `id`, has in `module`, or in one that is not known.
fn stands_for(found: &Reference, routes: &RouteIndex, target: usize, id: &str, module: Option<&str>) -> bool {
    match (&found.unit, module) {
        (Some(unit), _) if unit.binary_id != id => false,
        (Some(Selector { matcher: Match::Exact(test) | Match::Family(test), .. }), Some(module)) => {
            test.rsplit_once("::").map_or("", |(inside, _)| inside) == module
        }
        (Some(_), _) => true,
        // No test L1 runs, so only the file is known; the embed may be in any
        // inline module of it.
        (None, _) => routes.routes(&found.source).iter().any(|route| {
            route.target == target
                && module.is_none_or(|module| {
                    route.module.is_empty() || format!("{module}::").starts_with(&format!("{}::", route.module))
                })
        }),
    }
}

fn holds_l1_tests(head: &SourceTree, target: usize, include_slow: bool) -> Holds {
    let mut tests = L1Tests::new(include_slow, true);
    for (module, text) in compiled_sources(head, target) {
        match text {
            Some(text) => tests.read_module(&text, module),
            None => tests.read_unknown(),
        }
        if !tests.names().is_empty() {
            break;
        }
    }
    tests.holds()
}

/// The module and text of every Rust file that `target` compiles, once for
/// each module it is compiled as. `None` stands for a file that cannot be
/// read, or for the ones that a route nothing can follow may compile. A route
/// written in a macro is the macro's to answer for
/// ([`crate::inputs::written::BinarySources`]).
pub fn compiled_sources(tree: &SourceTree, target: usize) -> impl Iterator<Item = (&str, Option<String>)> {
    let routes = tree.routes();
    let unknown = routes.targets()[target].incomplete.iter().any(|incomplete| incomplete.embeds.is_none() && !incomplete.in_macro);
    let sources = routes.files().filter(|path| routes.is_source(path)).flat_map(move |path| {
        routes.routes(path).iter().filter(move |route| route.target == target).map(move |route| {
            let text = tree.read(path).ok().flatten();
            (route.module.as_str(), text.map(|bytes| String::from_utf8_lossy(&bytes).into_owned()))
        })
    });
    sources.chain(unknown.then_some(("", None)))
}

/// The paths of a change that may affect a package.
pub fn considered(paths: &BTreeSet<String>) -> impl Iterator<Item = String> {
    paths.iter().filter(|path| !INTERNAL_PROMPT_PREFIXES.iter().any(|prefix| path.starts_with(prefix))).cloned()
}

fn embedded(base: Option<&SourceTree>, head: &SourceTree, paths: &BTreeSet<String>) -> ChangedEmbeds {
    let members: BTreeSet<&str> = head.routes().packages().map(|(name, _)| name).collect();
    let mut changed = ChangedEmbeds::default();
    let mut unplaced: BTreeMap<&str, (usize, &str, String)> = BTreeMap::new();
    for path in paths {
        let sides: Vec<&SourceTree> = base.into_iter().chain([head]).filter(|tree| tree.is_file(path)).collect();
        let mut used: BTreeSet<&str> = BTreeSet::new();
        for tree in &sides {
            for (package, found) in tree.routes().embedders(path) {
                used.insert(package);
                let why = match found {
                    FileUse::Shipped => format!("embedded file {path} changed; {package} compiles it into shipped code"),
                    FileUse::Unknown(reason) => {
                        format!("embedded file {path} changed; {package} may compile it into shipped code: {reason}")
                    }
                    FileUse::Tests(_) | FileUse::NotCompiled => continue,
                };
                if members.contains(package) {
                    changed.shipped.entry(package.to_owned()).or_insert(why);
                }
            }
        }
        // A test that embedded the file only at the base was itself edited,
        // or no longer builds; either way the head says what to run.
        for (package, found) in head.is_file(path).then(|| head.routes().embedders(path)).into_iter().flatten() {
            let FileUse::Tests(uses) = found else { continue };
            for used in uses.iter().filter(|used| !head.routes().targets()[used.target].disabled_in_ci) {
                let routes = head.routes().routes(path).iter().filter(|route| route.target == used.target);
                changed.tests.push(TestEmbed {
                    package: package.to_owned(),
                    path: path.clone(),
                    target: used.target,
                    modules: routes.map(|route| route.module.clone()).collect(),
                });
            }
        }
        if let Some((package, reason)) = unfollowed(head, path).filter(|(package, _)| !used.contains(package)) {
            unplaced.entry(package).or_insert((0, path, reason)).0 += 1;
        }
    }
    let shipped = &changed.shipped;
    changed.tests.retain(|embed| !shipped.contains_key(&embed.package));
    changed.unplaced = unplaced
        .into_iter()
        .map(|(package, (files, first, reason))| {
            let more = if files > 1 { format!(" and {} more file(s) of its directory", files - 1) } else { String::new() };
            format!("{package}: {first}{more} changed, and no include of its shipped code is known to name it, though one cannot be followed: {reason}")
        })
        .collect();
    changed
}

/// The package whose directory holds `path`, and an include of its shipped
/// code that could name any file.
fn unfollowed<'a>(head: &'a SourceTree, path: &str) -> Option<(&'a str, String)> {
    let owner = head.routes().owner(path)?;
    let targets = head.routes().targets().iter().filter(|target| target.package == owner);
    let mut open = targets.flat_map(|target| &target.incomplete).filter(|incomplete| {
        !incomplete.test_only && incomplete.embeds.as_deref().is_none_or(str::is_empty)
    });
    open.next().map(|incomplete| (owner, incomplete.to_string()))
}

/// The first path that differs between the two sides and is not in `listed`:
/// a caller's list without it cannot show that no shipped code changed.
pub fn unlisted_change(base: &SourceTree, head: &SourceTree, listed: &BTreeSet<String>) -> Option<String> {
    let files = |tree: &SourceTree| -> BTreeMap<String, _> {
        tree.files().map(|(path, file)| (path.to_owned(), file.clone())).collect()
    };
    let (base, head) = (files(base), files(head));
    let gone = base.keys().filter(|path| !head.contains_key(*path));
    let changed = head.iter().filter(|(path, file)| base.get(*path) != Some(*file)).map(|(path, _)| path);
    gone.chain(changed).filter(|path| !listed.contains(*path)).min().cloned()
}

/// Classify `paths`, the change's Rust files on either side.
///
/// A package is affected by a file in its own directory and by one it has a
/// known route to. What an unresolved route elsewhere in the workspace might
/// compile is not guessed at: ordinary selection has never followed it.
fn classify(base: Option<&SourceTree>, head: &SourceTree, paths: &BTreeSet<String>) -> ChangedCode {
    let members: BTreeSet<&str> = head.routes().packages().map(|(name, _)| name).collect();
    let mut changed = ChangedCode::default();
    for path in paths {
        let sides: Vec<&RouteIndex> =
            base.into_iter().chain([head]).filter(|tree| tree.is_file(path)).map(SourceTree::routes).collect();
        let owners: BTreeSet<&str> = sides.iter().filter_map(|side| side.owner(path)).collect();
        let consumers = sides.iter().flat_map(|side| side.consumers(path));
        let affected: BTreeSet<&str> = consumers.chain(owners.iter().copied()).collect();
        let used = |package: &str| Use::of(package, path, base, head);
        let unknown_owner = owners.iter().find_map(|owner| match used(owner) {
            Use::Ordinary { unknown: true, why } => Some((*owner, why)),
            _ => None,
        });
        for package in affected.into_iter().filter(|package| members.contains(package)) {
            let found = match (used(package), &unknown_owner) {
                (Use::Tests(_), Some((owner, why))) => Use::Ordinary {
                    unknown: true,
                    why: format!("{path} changed, and what {owner} compiles it into is not known: {why}"),
                },
                (found, _) => found,
            };
            match found {
                Use::Tests(targets) => {
                    if owners.contains(package) {
                        changed.test_only.insert(path.clone());
                    }
                    changed.tests.entry(package.to_owned()).or_default().insert(path.clone(), targets);
                }
                Use::Ordinary { why, .. } => {
                    changed.ordinary.entry(package.to_owned()).or_insert(why);
                }
            }
        }
    }
    // A package's ordinary selection covers its tests too, but the file stays
    // test-only: it is not what made the selection ordinary.
    let ordinary = &changed.ordinary;
    changed.tests.retain(|package, _| !ordinary.contains_key(package));
    changed
}

enum Use {
    Tests(TestTargets),
    Ordinary { unknown: bool, why: String },
}

impl Use {
    fn of(package: &str, path: &str, base: Option<&SourceTree>, head: &SourceTree) -> Self {
        let mut targets = TestTargets::default();
        for (tree, uses) in [(base, &mut targets.base), (Some(head), &mut targets.head)] {
            let Some(tree) = tree else { continue };
            if !tree.is_file(path) {
                continue;
            }
            match tree.routes().file_use(package, path) {
                FileUse::Shipped => {
                    let why = format!("source change in {path}, which {package} compiles outside its tests");
                    return Self::Ordinary { unknown: false, why };
                }
                FileUse::Unknown(reason) => {
                    let why = format!("source change in {path}, and {package} may compile it outside its tests: {reason}");
                    return Self::Ordinary { unknown: true, why };
                }
                FileUse::Tests(found) => *uses = found,
                FileUse::NotCompiled => {}
            }
        }
        if targets.base.is_empty() && targets.head.is_empty() {
            let why = format!("source change in {path}, which no target of {package} is known to compile");
            return Self::Ordinary { unknown: false, why };
        }
        Self::Tests(targets)
    }
}

/// nextest's identity for a target's test binary.
pub fn binary_id(target: &IndexedTarget) -> String {
    match target.kind {
        TargetKind::Lib | TargetKind::ProcMacro => target.package.clone(),
        TargetKind::Bin => format!("{}::bin/{}", target.package, target.name),
        _ => format!("{}::{}", target.package, target.name),
    }
}
