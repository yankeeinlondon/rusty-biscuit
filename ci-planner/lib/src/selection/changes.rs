//! What each package uses a changed Rust file for, on both sides of a
//! change: compiled into something it ships, or only into its tests.
//!
//! Both sides count. A file that was shipped at the base, or is at the head,
//! is shipped. See `docs/cicd/test-inputs.md`.

use std::collections::{BTreeMap, BTreeSet};

use evidence_client::git_inputs::routes::{FileUse, IndexedTarget, RouteIndex, TargetKind, TestUse};

use crate::host::SourceTree;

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

/// Classify the Rust files among `paths`, the change's paths on either side.
///
/// A package is affected by a file in its own directory and by one it has a
/// known route to. What an unresolved route elsewhere in the workspace might
/// compile is not guessed at: ordinary selection has never followed it.
pub fn classify(base: &SourceTree, head: &SourceTree, paths: &BTreeSet<String>) -> ChangedCode {
    let members: BTreeSet<&str> = head.routes().packages().map(|(name, _)| name).collect();
    let mut changed = ChangedCode::default();
    for path in paths.iter().filter(|path| path.ends_with(".rs")) {
        let sides: Vec<&RouteIndex> =
            [base, head].into_iter().filter(|tree| tree.is_file(path)).map(SourceTree::routes).collect();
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
    fn of(package: &str, path: &str, base: &SourceTree, head: &SourceTree) -> Self {
        let mut targets = TestTargets::default();
        for (tree, uses) in [(base, &mut targets.base), (head, &mut targets.head)] {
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
