//! [`analyze`]: the tests a change reaches in one Rust package, from two
//! committed views of it.
//!
//! Where [`blast_radius`](super::blast_radius) compares a checkout with a
//! base commit, this compares two trees the caller supplies. Every byte,
//! path and layout question is answered by a [`SnapshotView`]: no file on
//! disk, ignore rule, configuration, environment variable or cache can change
//! the answer, so two hosts with the same views get the same report. User
//! contract: `tree-hugger/docs/blast-radius.md`.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::fmt;
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};

use thiserror::Error;

use super::{RunnerPlacement, TestDependent, TestPlacement, UnplacedReason, seed_of, selected_records};
use crate::change::compare::{ComparedSides, CompareOptions, UnitOutcome, compare_units, pair_moves};
use crate::change::{CachePolicy, ChangeKind, ChangeSideKind, FileComparison, FileLevelChange, SymbolChange};
use crate::file::query::{Capability, SymbolQuery};
use crate::package::capture::{BaseSide, ChangedSource, CurrentSide};
use crate::package::checkout::{ChangeRequestError, GitPath};
use crate::package::manifest::CargoTargetKind;
use crate::package::references::inventory::{CommittedPackage, UNPLACEABLE};
use crate::package::references::{
    ListedTest, PackageInventory, PackageReferenceRequest, ReferenceSeed, SeedTests, Tier, package_references_listing_tests,
};
use crate::shared::{SymbolId, SymbolScope};

/// The repository root both sides are analyzed under. Analysis needs an
/// absolute path; this one cannot name anything on disk, so a lookup that
/// escaped the views would find nothing rather than a host's file.
#[cfg(not(windows))]
const REPOSITORY: &str = "/dev/null/repository";
#[cfg(windows)]
const REPOSITORY: &str = r"C:\<repository>";

/// One committed side of a repository.
pub trait SnapshotView: Sync {
    /// Every regular file under `directory` (`""` is the root), as
    /// repository-relative paths with `/`, sorted.
    fn files_under(&self, directory: &str) -> Vec<String>;

    /// The file's bytes; `None` when no regular file has the path.
    ///
    /// ## Errors
    ///
    /// Why the file cannot be read. It is reported as a limit or an error,
    /// never taken for an absent file.
    fn read(&self, path: &str) -> Result<Option<Vec<u8>>, String>;
}

/// One analysis of one package.
#[derive(Clone, Copy)]
pub struct SnapshotRequest<'a> {
    /// The package's manifest directory, repository-relative with `/`; `""`
    /// at the root.
    pub directory: &'a str,
    pub base: &'a dyn SnapshotView,
    pub head: &'a dyn SnapshotView,
    /// Changed repository-relative paths of either side, in any order. A path
    /// that is not a Rust source of this package on either side (one in a
    /// nested package included) is ignored.
    pub changed: &'a [String],
    /// Reference steps to follow from each change toward tests.
    pub depth: NonZeroUsize,
}

/// What [`analyze`] found.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SnapshotReport {
    /// By path, then position in the file.
    pub changes: Vec<SnapshotChange>,
    /// Whatever limited every search of the package: sources that parsed only
    /// with recovery or could not be read, and unusable configuration.
    /// Sorted, each once.
    pub limits: Vec<SnapshotLimit>,
    /// Changed sources a side of which could not be read or analyzed. Their
    /// declarations are in no [`change`](Self::changes). Sorted, each once.
    pub errors: Vec<SnapshotLimit>,
    /// Every runnable test of the head package in every placement, by target,
    /// then name; unplaced ones last. Tests in a module file outside the
    /// package directory, or written by a macro, are not among them.
    pub tests: Vec<SnapshotTest>,
}

/// One change and the tests it reaches.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapshotChange {
    /// The head path, else the base path.
    pub path: String,
    /// The 1-based line on the side `path` names: a declaration's own first
    /// line, below its attributes, or the first changed file-level line (1
    /// when that side has none).
    pub line: u32,
    pub subject: ChangeSubject,
    /// The tests reached, ordered as [`SnapshotReport::tests`]. Empty for a
    /// file-level change and a move, which have no declaration to search from.
    pub tests: Vec<SnapshotTest>,
    /// Sorted, each once; empty when the search accounts for the change. A
    /// caller must still judge an empty [`tests`](Self::tests).
    pub uncertainties: Vec<Uncertainty>,
}

/// What changed.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChangeSubject {
    Declaration {
        /// The qualified name within its file.
        name: String,
        kind: ChangeKind,
        /// Whether it is itself a test entry point, on the base side for a
        /// removal.
        runnable_test: bool,
    },
    /// Source outside every declaration, such as a `use`, or a file whose
    /// only file-level difference is formatting.
    FileLevel,
    /// A file whose bytes moved unchanged.
    Moved { from: String },
}

/// The Cargo target a test is compiled into.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SnapshotTarget {
    pub kind: CargoTargetKind,
    /// The binary name as nextest spells it.
    pub name: String,
}

/// One test in one placement.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SnapshotTest {
    pub path: String,
    pub target: Option<SnapshotTarget>,
    /// The runtime name within its binary (`checks::parses`), the family name
    /// for an `rstest`; `None` when unplaced.
    pub name: Option<String>,
    /// Why the test has no runnable name here. That a macro might compile
    /// the file into another binary too is no reason for a test with a known
    /// placement.
    pub unplaced: Option<UnplacedReason>,
    /// The `cfg` predicates other than exactly `test` this placement depends
    /// on, as written: on the test, on any module of its route from the crate
    /// root, or inside those modules and files (`#![cfg(…)]`). Several are
    /// joined as `all(…)`, outermost first. One behind a `cfg_attr` is that
    /// whole `cfg_attr(…)`.
    pub condition: Option<String>,
    /// `#[ignore]`, also inside `cfg_attr`.
    pub ignored: bool,
    /// The test may not run as one test of exactly `name`: an `rstest`, or an
    /// attribute macro other than `#[test]` and `#[tokio::test]` is on it.
    pub expands: bool,
}

/// Something that limited the analysis of one file.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct SnapshotLimit {
    pub path: String,
    pub reason: String,
}

/// Why the tests found for a change may not be all of it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Uncertainty {
    NameOnly,
    UnexpandedHelper,
    UnfollowedNameOnlyHelper,
    OwnerlessUse,
    UnresolvedPlacement,
    UncertainCaller,
    FileFallback,
    UnplacedTest,
    /// An attribute (`#[serde(default = "helper")]`) or a format string
    /// (`"{LIMIT}"`) may use the declaration or a helper on the way. The
    /// search reads no names there, so it follows none.
    TextUse {
        /// The declaration's own name; the text may write an alias of it, or
        /// the module around it.
        name: String,
        /// The first such place, by path and line.
        path: String,
        line: u32,
    },
}

impl fmt::Display for Uncertainty {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::TextUse { name, path, line } => {
                return write!(f, "the attribute or format string at {path}:{line} may use `{name}`");
            }
            Self::NameOnly => "a test was matched by name alone",
            Self::UnexpandedHelper => "a helper at the search depth was not followed further",
            Self::UnfollowedNameOnlyHelper => "a helper matched by name alone was not followed",
            Self::OwnerlessUse => "a use outside any declaration reaches no known test",
            Self::UnresolvedPlacement => "a use is in a module whose place in the package could not be proved",
            Self::UncertainCaller => "a declaration on the way may be used without its name, or be rewritten by an attribute macro",
            Self::FileFallback => "a use outside any declaration, such as in a macro that may write tests, selected every test of its file",
            Self::UnplacedTest => "a reached test could not be placed in a test binary",
        })
    }
}

/// Why no analysis was made.
#[derive(Debug, Error)]
pub enum SnapshotError {
    /// The directory is not a normalized repository-relative path.
    #[error("'{directory}' is not a repository-relative directory written with '/'")]
    InvalidDirectory { directory: String },
    /// The comparison or the search failed as a whole.
    #[error(transparent)]
    Analysis(Box<ChangeRequestError>),
}

impl From<ChangeRequestError> for SnapshotError {
    fn from(error: ChangeRequestError) -> Self {
        Self::Analysis(Box::new(error))
    }
}

/// Compares two committed views of one package and finds the runnable tests
/// each change reaches.
///
/// A changed test selects itself, even when only its formatting changed. A
/// removed declaration is traced through the base package to its surviving
/// uses.
///
/// ## Errors
///
/// [`SnapshotError`] for a malformed request. A file that cannot be read or
/// analyzed is one of [`SnapshotReport::errors`] when it changed, and one of
/// [`SnapshotReport::limits`] otherwise.
pub fn analyze(request: SnapshotRequest<'_>) -> Result<SnapshotReport, SnapshotError> {
    let directory = request.directory;
    if !directory.is_empty() && directory.split('/').any(|part| matches!(part, "" | "." | "..") || part.contains(['\\', ':'])) {
        return Err(SnapshotError::InvalidDirectory { directory: directory.to_string() });
    }
    let repository = Path::new(REPOSITORY);
    let sides = Sides {
        base: CommittedPackage::new(request.base, repository, directory),
        head: CommittedPackage::new(request.head, repository, directory),
    };
    let mut errors = BTreeSet::new();
    let files = compare(&sides, repository, request.changed, &mut errors)?;

    let mut changes = Vec::new();
    let mut seeds: Vec<ReferenceSeed> = Vec::new();
    let mut base_ids: Vec<Option<SymbolId>> = Vec::new();
    let mut seeded: Vec<usize> = Vec::new();
    let query = SymbolQuery::new().scan_root(sides.head.root()).capabilities([Capability::Declarations, Capability::Flags]);
    for file in files {
        let records = |source: Option<&crate::SourceFile>| selected_records(source, &query, CachePolicy::Disabled);
        let (base_records, head_records) = match (records(file.base_source.as_ref()), records(file.current_source.as_ref())) {
            (Ok(base), Ok(head)) => (base, head),
            (base, head) => {
                for (result, side) in [(base, ChangeSideKind::Base), (head, ChangeSideKind::Current)] {
                    if let (Err(error), Some(path)) = (result, compared_path(&file)) {
                        errors.insert(sides.failure(path, side, &error.to_string()));
                    }
                }
                continue;
            }
        };
        let path = compared_path(&file).map(|path| sides.path(path)).unwrap_or_default();
        for mut change in file.changes {
            if change.scope == SymbolScope::Local {
                continue;
            }
            let records = if change.kind == ChangeKind::Removed { &base_records } else { &head_records };
            let side = change.current.as_ref().or(change.base.as_ref()).expect("a symbol change has a side");
            let Some(record) = records.get(&side.id) else {
                errors.insert(SnapshotLimit {
                    path: path.clone(),
                    reason: format!("the changed declaration '{}' has no symbol record", change.qualified_name),
                });
                continue;
            };
            change.record = Some(record.clone());
            seeded.push(changes.len());
            seeds.push(seed_of(file.language, &change));
            base_ids.push(removed_id(&change));
            changes.push((
                side.span.start_byte,
                SnapshotChange {
                    path: path.clone(),
                    line: side.span.start.line,
                    subject: ChangeSubject::Declaration {
                        name: change.qualified_name.clone(),
                        kind: change.kind,
                        runnable_test: record.visibility.is_runnable_test,
                    },
                    tests: Vec::new(),
                    uncertainties: Vec::new(),
                },
            ));
        }
        if let Some(file_level) = file.file_level {
            changes.push(sides.file_level(path, &file_level));
        }
    }

    let head = PackageInventory::capture_committed(&sides.head);
    let base = base_ids.iter().any(Option::is_some).then(|| PackageInventory::capture_committed(&sides.base));
    let found = package_references_listing_tests(
        PackageReferenceRequest {
            inventory: &head,
            seeds: &seeds,
            cache: CachePolicy::Disabled,
            include_name_only: false,
            depth: request.depth,
            base: base.as_ref(),
        },
        &base_ids,
    )
    .map_err(ChangeRequestError::Selection)?;

    let mut listed: HashMap<(&Path, &SymbolId), Vec<&ListedTest>> = HashMap::new();
    for test in &found.listed {
        listed.entry((test.path.as_path(), &test.id)).or_default().push(test);
    }
    for (at, reached) in seeded.into_iter().zip(&found.seeds) {
        let change = &mut changes[at].1;
        change.tests = in_order(sides.reached(&reached.tests, &listed));
        change.uncertainties = sides.uncertainties(reached, &change.tests);
    }

    let mut limits = BTreeSet::new();
    for package in [Some(&sides.head), base.as_ref().map(|_| &sides.base)].into_iter().flatten() {
        limits.extend(package.unplaceable().iter().map(|path| SnapshotLimit { path: path.clone(), reason: UNPLACEABLE.to_string() }));
    }
    for (coverage, side) in [(&found.coverage, ""), (&found.base_coverage, "in the base: ")] {
        for file in &coverage.limited_files {
            limits.insert(SnapshotLimit { path: sides.path(&file.path), reason: format!("{side}parsed only by recovering from a syntax error") });
        }
        for file in coverage.inaccessible.iter().filter(|file| file.message != UNPLACEABLE) {
            limits.insert(SnapshotLimit { path: sides.path(&file.path), reason: format!("{side}{}", sides.message(&file.path, &file.message)) });
        }
    }
    for limit in &found.coverage.config_limits {
        let at = if limit.pointer.is_empty() { String::new() } else { format!("{}: ", limit.pointer) };
        limits.insert(SnapshotLimit { path: sides.path(&limit.path), reason: format!("{at}{}", limit.reason) });
    }

    changes.sort_by_cached_key(|(byte, change)| (change.path.clone(), change.line, *byte, change.subject.clone()));
    Ok(SnapshotReport {
        changes: changes.into_iter().map(|(_, change)| change).collect(),
        limits: limits.into_iter().collect(),
        errors: errors.into_iter().collect(),
        tests: in_order(found.listed.iter().map(|test| sides.test(test)).collect()),
    })
}

struct Sides<'a> {
    base: CommittedPackage<'a>,
    head: CommittedPackage<'a>,
}

/// Compares every changed source of the package, on the sides that hold it.
fn compare(
    sides: &Sides<'_>, repository: &Path, changed: &[String], errors: &mut BTreeSet<SnapshotLimit>,
) -> Result<Vec<FileComparison>, SnapshotError> {
    let changed: BTreeSet<&str> = changed.iter().map(String::as_str).collect();
    let placed = |package: &CommittedPackage<'_>| -> HashMap<String, PathBuf> {
        let sources = package.sources().iter();
        sources.filter(|(_, path)| changed.contains(path.as_str())).map(|(placed, path)| (path.clone(), placed.clone())).collect()
    };
    let (base, head) = (placed(&sides.base), placed(&sides.head));
    let mut sources = Vec::new();
    for path in changed {
        if [&sides.base, &sides.head].iter().any(|package| package.unplaceable().iter().any(|name| name == path)) {
            errors.insert(SnapshotLimit { path: path.to_string(), reason: UNPLACEABLE.to_string() });
            continue;
        }
        let mut failed = false;
        let mut read = |package: &CommittedPackage<'_>, placed: Option<&PathBuf>, side| {
            let placed = placed?;
            match package.read_listed(path) {
                Ok(bytes) => Some((placed.clone(), bytes)),
                Err(message) => {
                    failed = true;
                    errors.insert(sides.failure(placed, side, &message));
                    None
                }
            }
        };
        let base = read(&sides.base, base.get(path), ChangeSideKind::Base);
        let head = read(&sides.head, head.get(path), ChangeSideKind::Current);
        if failed || (base.is_none() && head.is_none()) {
            continue;
        }
        let Ok(git_path) = GitPath::new(path.as_bytes().to_vec()) else {
            errors.insert(SnapshotLimit { path: path.to_string(), reason: "is not a path Git can store".to_string() });
            continue;
        };
        sources.push((
            ChangedSource {
                git_path,
                base: base.map_or(BaseSide::Absent, |(path, bytes)| BaseSide::Blob { path, bytes }),
                current: head.map_or(CurrentSide::Absent, |(identity, bytes)| CurrentSide::Present { identity, bytes }),
            },
            true,
        ));
    }
    let compared = ComparedSides::Committed {
        root: repository,
        base_packages: sides.base.packages(),
        current_packages: sides.head.packages(),
    };
    let options = CompareOptions { cache: CachePolicy::Disabled, include_formatting: true, include_locals: false, language: None };
    let mut files = Vec::new();
    for outcome in compare_units(pair_moves(sources, &compared)?, &compared, &options)? {
        match outcome {
            UnitOutcome::Compared(file) => files.extend(file.map(|file| *file)),
            UnitOutcome::Failed { errors: failed, .. } => {
                errors.extend(failed.iter().map(|error| sides.failure(&error.path, error.side, &error.message)));
            }
        }
    }
    Ok(files)
}

fn compared_path(file: &FileComparison) -> Option<&Path> {
    file.current_path.as_deref().or(file.base_path.as_deref())
}

fn removed_id(change: &SymbolChange) -> Option<SymbolId> {
    (change.kind == ChangeKind::Removed).then(|| change.base.as_ref().map(|base| base.id.clone())).flatten()
}

fn in_order(mut tests: Vec<SnapshotTest>) -> Vec<SnapshotTest> {
    tests.sort_by_cached_key(|test| {
        (
            (test.target.is_none(), test.target.clone()),
            (test.name.is_none(), test.name.clone()),
            test.path.clone(),
            test.unplaced,
            test.condition.clone(),
            (test.ignored, test.expands),
        )
    });
    tests.dedup();
    tests
}

impl Sides<'_> {
    fn uncertainties(&self, reached: &SeedTests, tests: &[SnapshotTest]) -> Vec<Uncertainty> {
        [
            (Uncertainty::NameOnly, reached.tests.iter().any(|test| test.tier == Some(Tier::NameOnly))),
            (Uncertainty::UnexpandedHelper, reached.unexpanded_helpers > 0),
            (Uncertainty::UnfollowedNameOnlyHelper, reached.name_only_helper_sites_unfollowed > 0),
            (Uncertainty::OwnerlessUse, reached.ownerless_sites_without_tests > 0),
            (Uncertainty::UnresolvedPlacement, reached.unresolved_placement_sites > 0),
            (Uncertainty::UncertainCaller, reached.callers_uncertain),
            (Uncertainty::FileFallback, reached.file_fallback_sites > 0),
            (Uncertainty::UnplacedTest, tests.iter().any(|test| test.unplaced.is_some())),
        ]
        .into_iter()
        .filter_map(|(uncertainty, holds)| holds.then_some(uncertainty))
        .chain(reached.text_use.as_ref().map(|site| Uncertainty::TextUse {
            name: site.name.clone(),
            path: self.path(&site.path),
            line: site.line,
        }))
        .collect()
    }

    fn path(&self, placed: &Path) -> String {
        self.head.repository_path(placed).unwrap_or_else(|| placed.display().to_string())
    }

    /// `message` without the stand-in root, which differs between hosts.
    fn message(&self, placed: &Path, message: &str) -> String {
        message.replace(&placed.display().to_string(), &self.path(placed))
    }

    fn failure(&self, placed: &Path, side: ChangeSideKind, message: &str) -> SnapshotLimit {
        let side = match side {
            ChangeSideKind::Base => "base",
            ChangeSideKind::Current => "head",
        };
        SnapshotLimit { path: self.path(placed), reason: format!("{side}: {}", self.message(placed, message)) }
    }

    fn file_level(&self, path: String, change: &FileLevelChange) -> (u32, SnapshotChange) {
        let first = if change.current_path.is_some() { change.current_ranges.first() } else { change.base_ranges.first() };
        let from = change.base_path.as_ref().filter(|_| change.moved).map(|from| self.path(from));
        let change = SnapshotChange {
            path,
            line: first.map_or(1, |span| span.start.line),
            subject: from.map_or(ChangeSubject::FileLevel, |from| ChangeSubject::Moved { from }),
            tests: Vec::new(),
            uncertainties: Vec::new(),
        };
        (first.map_or(0, |span| span.start_byte), change)
    }

    /// The listed entries of each reached test in the placement it was
    /// reached in. A placement the listing leaves out as merely possible is
    /// left out here too when the change reaches the test in another one;
    /// any other unlisted placement takes the test's remaining facts from
    /// its listed ones.
    fn reached(&self, tests: &[TestDependent], listed: &HashMap<(&Path, &SymbolId), Vec<&ListedTest>>) -> Vec<SnapshotTest> {
        let certain: HashSet<(&Path, &SymbolId)> = tests
            .iter()
            .filter(|test| !test.placement.may_be_macro_generated())
            .map(|test| (test.file.as_path(), &test.owner.id))
            .collect();
        let mut out = Vec::new();
        for test in tests {
            let key = (test.file.as_path(), &test.owner.id);
            let entries = listed.get(&key).map(Vec::as_slice).unwrap_or_default();
            let found = out.len();
            out.extend(entries.iter().filter(|entry| entry.placement == test.placement).map(|entry| self.test(entry)));
            if out.len() > found || (test.placement.may_be_macro_generated() && certain.contains(&key)) {
                continue;
            }
            out.push(self.test(&ListedTest {
                path: test.file.clone(),
                id: test.owner.id.clone(),
                placement: test.placement.clone(),
                condition: entries.iter().find_map(|entry| entry.condition.clone()),
                ignored: entries.iter().any(|entry| entry.ignored),
                expands: entries.iter().any(|entry| entry.expands),
            }));
        }
        out
    }

    fn test(&self, test: &ListedTest) -> SnapshotTest {
        let (nextest, unplaced) = match &test.placement {
            TestPlacement::Placed(RunnerPlacement::Nextest(nextest)) => (Some(nextest), None),
            TestPlacement::Unplaced { reason, nextest } => (nextest.as_ref(), Some(*reason)),
        };
        let target = nextest.and_then(|nextest| nextest.target.as_ref());
        SnapshotTest {
            path: self.path(&test.path),
            target: target.and_then(|target| Some(SnapshotTarget { kind: target.kind, name: target.name.clone()? })),
            name: nextest.filter(|_| unplaced.is_none()).and_then(|nextest| nextest.test_name.clone()),
            unplaced,
            condition: test.condition.clone(),
            ignored: test.ignored,
            expands: test.expands,
        }
    }
}
