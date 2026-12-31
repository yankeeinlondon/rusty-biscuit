//! The tests a blast-radius change reaches: candidate test entry points,
//! the witness path that selected each, its runner placement, and the
//! coverage a caller must read before trusting an empty list.
//!
//! The walk, selection and placement are language-neutral; runner facts sit
//! under their runner ([`RunnerPlacement::Nextest`] for Rust today). User
//! contract: `tree-hugger/docs/blast-radius.md`.

use std::path::PathBuf;

use serde::Serialize;

use crate::change::FileLevelChange;
use crate::package::manifest::CargoTargetKind;
use crate::package::references::{
    ConfigLimit, DependentOwner, EvidenceSite, InaccessibleSource, LimitedFile, Tier,
};
use crate::shared::TextSpan;

/// One test a change reaches, in one placement.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TestDependent {
    /// The current test source (its file identity).
    pub file: PathBuf,
    /// The test declaration.
    pub owner: DependentOwner,
    /// The test's declaration span.
    pub span: TextSpan,
    pub selection: TestSelection,
    /// Reference steps from the change; 0 for a changed test. A file
    /// fallback has the distance of its ownerless site.
    pub distance: usize,
    /// The weakest tier along the reference path; `None` for a changed test
    /// and a file fallback.
    pub tier: Option<Tier>,
    /// The witness, from the change toward the test: empty for a changed
    /// test; a file fallback ends with its ownerless site.
    pub evidence: Vec<TestEvidenceStep>,
    pub placement: TestPlacement,
}

/// Why a test was selected. Ordered by precedence: when several select the
/// same test placement, the first one is reported.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TestSelection {
    /// The change is itself an added or modified test.
    ChangedTest,
    /// A chain of references leads from the change to the test.
    ReferencePath,
    /// An ownerless site in the test's file and placement; every test there
    /// is selected, with no proven reference from any of them.
    FileFallback,
}

/// One step of a test's witness path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TestEvidenceStep {
    /// The file holding the site (its file identity).
    pub file: PathBuf,
    /// The declaration owning the site: the reported owner or, for a site
    /// only the test search attributes, the enclosing callable it recovered.
    /// `None` for an ownerless site.
    pub owner: Option<DependentOwner>,
    /// The owner's declaration span, or the ownerless region's span.
    pub span: TextSpan,
    pub site: EvidenceSite,
    /// A surviving use of a removed declaration (see
    /// [`Dependent::dangling`](crate::package::references::Dependent::dangling)).
    pub dangling: bool,
}

/// Where a test runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TestPlacement {
    /// A proven placement with a runnable selector.
    Placed(RunnerPlacement),
    /// No runnable selector: the reason, and whatever runner facts are known
    /// (a custom-harness target keeps its package and target).
    Unplaced {
        reason: UnplacedReason,
        nextest: Option<NextestPlacement>,
    },
}

impl TestPlacement {
    /// Whether nothing is known but that some module the graph does not show
    /// could hold the test's file.
    pub(crate) fn may_be_macro_generated(&self) -> bool {
        matches!(self, Self::Unplaced { reason: UnplacedReason::IncompleteModuleGraph, nextest: None })
    }
}

/// A placement under the runner that runs it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RunnerPlacement {
    /// Every field of a placed nextest placement is `Some`.
    Nextest(NextestPlacement),
}

/// A test's Cargo and nextest facts. In an unplaced test, an unknown fact
/// is `None`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NextestPlacement {
    /// The Cargo package name.
    pub package: Option<String>,
    pub target: Option<NextestTarget>,
    /// The crate-relative runtime name (`checks::parses`).
    pub test_name: Option<String>,
    pub name_match: Option<NameMatch>,
    /// The nextest filterset expression; data, never a shell command.
    pub filter: Option<String>,
}

/// The Cargo target a test is compiled into.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NextestTarget {
    pub kind: CargoTargetKind,
    /// The binary name as nextest spells it; `None` when it would come from
    /// a missing package name.
    pub name: Option<String>,
    /// The target's root source (its file identity).
    pub root: PathBuf,
    /// Whether `cargo test` builds the target by default.
    pub test: bool,
    /// Whether libtest supplies the target's `main`.
    pub harness: bool,
    /// The features Cargo requires to build it (none for a library).
    pub required_features: Vec<String>,
    /// The library's written `proc-macro` setting.
    pub proc_macro: bool,
}

/// How [`NextestPlacement::test_name`] selects runtime test names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum NameMatch {
    /// Exactly the name.
    Exact,
    /// The name and its `::` descendants (an `rstest` family).
    Prefix,
}

/// Why a test has no runnable selector. The order is the report's fixed
/// tie-break order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum UnplacedReason {
    /// No Cargo package encloses the source.
    NoCargoPackage,
    /// No crate root of the package reaches the source.
    NoCrateRoot,
    /// A conditional `#[path]` decides the module route.
    ConditionalModulePath,
    /// Competing module declarations could each mount the source.
    AmbiguousModuleRoute,
    /// The module graph was not fully expanded (a limit, a macro-generated
    /// module, an unreadable source).
    IncompleteModuleGraph,
    /// A reference is proven, but not in this module route: a removed
    /// declaration's use whose pinned-base proof was made in a route the
    /// working tree no longer has (another target, a renamed or remounted
    /// module), or a binding proven without its module contexts. A route
    /// whose own binding the resolver cannot decide is not unplaced: beside
    /// a proven route it stays a placed `name_only` candidate.
    UnprovenModuleRoute,
    /// The package has no name to place its targets under.
    MissingPackageName,
    /// A build script, which is never a test target.
    BuildScript,
    /// A `harness = false` target, which takes no libtest name selector.
    UnsupportedHarness,
    /// The language has no placement support yet.
    UnsupportedLanguage,
}

/// Whether test discovery ran for a change, how, and what it could not
/// cover. Every counter is 0 unless discovery ran.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TestDiscoveryCoverage {
    pub status: TestDiscoveryStatus,
    /// The requested depth; `None` when the search was skipped.
    pub depth: Option<usize>,
    /// Whether name-only references were followed through helpers.
    pub include_name_only_test_paths: bool,
    /// Name-only helper sites the walk did not follow.
    pub name_only_helper_sites_unfollowed: usize,
    /// Helpers reached at the depth bound and left unexpanded.
    pub unexpanded_helpers: usize,
    /// Ownerless sites with no recognized test in their file and placement.
    pub ownerless_sites_without_tests: usize,
    /// Reference sites whose module placement could not be proved.
    pub unresolved_placement_sites: usize,
}

/// Whether a change's tests were searched.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TestDiscoveryStatus {
    /// Searched; the test list is present, possibly empty.
    Searched,
    /// The dependent search was skipped.
    Skipped,
    /// A formatting-only change, which is never searched.
    FormattingOnly,
    /// A file-level change, which has no declaration to search from.
    FileLevel,
}

/// A file-level change and why it has no test list.
#[derive(Debug, Clone)]
pub struct FileBlast {
    pub change: FileLevelChange,
    pub test_discovery: TestDiscoveryCoverage,
}

/// The sources and configuration that limited the test search, kept apart
/// from the ordinary dependent search's coverage.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TestSearchCoverage {
    pub limited_files: Vec<LimitedFile>,
    pub inaccessible: Vec<InaccessibleSource>,
    pub config_limits: Vec<ConfigLimit>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wire<T: Serialize>(values: &[T]) -> Vec<String> {
        values.iter().map(|value| serde_json::to_value(value).unwrap().as_str().unwrap().to_owned()).collect()
    }

    #[test]
    fn enums_keep_their_wire_names_and_report_order() {
        let selections = [TestSelection::ChangedTest, TestSelection::ReferencePath, TestSelection::FileFallback];
        assert!(selections.is_sorted(), "precedence order");
        assert_eq!(wire(&selections), ["changed_test", "reference_path", "file_fallback"]);

        assert!(NameMatch::Exact < NameMatch::Prefix);
        assert_eq!(wire(&[NameMatch::Exact, NameMatch::Prefix]), ["exact", "prefix"]);

        let reasons = [
            UnplacedReason::NoCargoPackage,
            UnplacedReason::NoCrateRoot,
            UnplacedReason::ConditionalModulePath,
            UnplacedReason::AmbiguousModuleRoute,
            UnplacedReason::IncompleteModuleGraph,
            UnplacedReason::UnprovenModuleRoute,
            UnplacedReason::MissingPackageName,
            UnplacedReason::BuildScript,
            UnplacedReason::UnsupportedHarness,
            UnplacedReason::UnsupportedLanguage,
        ];
        assert!(reasons.is_sorted(), "tie-break order");
        assert_eq!(
            wire(&reasons),
            [
                "no_cargo_package",
                "no_crate_root",
                "conditional_module_path",
                "ambiguous_module_route",
                "incomplete_module_graph",
                "unproven_module_route",
                "missing_package_name",
                "build_script",
                "unsupported_harness",
                "unsupported_language",
            ]
        );

        let statuses = [
            TestDiscoveryStatus::Searched,
            TestDiscoveryStatus::Skipped,
            TestDiscoveryStatus::FormattingOnly,
            TestDiscoveryStatus::FileLevel,
        ];
        assert_eq!(wire(&statuses), ["searched", "skipped", "formatting_only", "file_level"]);
    }
}
