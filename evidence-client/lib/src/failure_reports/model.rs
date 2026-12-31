//! The report model reconciliation produces and rendering consumes.
//!
//! Every string held here is evidence-supplied data, never markup: test
//! names, diagnostics and reasons are rendered as inert text by
//! [`super::render`], which is the only place that turns them into Markdown.

use std::fmt;

use crate::git_inputs::ObjectId;
use crate::keys::CellKey;

/// The two environments that get failure reports. Native Windows and WSL2
/// are never merged, even when their messages match.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ReportEnvironment {
    Windows,
    Wsl2,
}

impl ReportEnvironment {
    pub const ALL: [Self; 2] = [Self::Windows, Self::Wsl2];

    /// The CI environment name cells and plans use.
    pub fn environment(self) -> &'static str {
        match self {
            Self::Windows => "windows-latest",
            Self::Wsl2 => "wsl2-ubuntu",
        }
    }

    /// The `{os}` of `ci/os-failures/{os}/…` and `fixes/{date}-{os}-failures`.
    pub fn slug(self) -> &'static str {
        match self {
            Self::Windows => "windows",
            Self::Wsl2 => "wsl2",
        }
    }

    /// A reader's name for the environment.
    pub fn title(self) -> &'static str {
        match self {
            Self::Windows => "Windows",
            Self::Wsl2 => "WSL2",
        }
    }

    /// Accepts either the environment name or the slug.
    pub fn parse(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|candidate| candidate.environment() == text || candidate.slug() == text)
    }
}

impl fmt::Display for ReportEnvironment {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.environment())
    }
}

/// What a finding is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FindingKind {
    /// A named test failed.
    TestFailure,
    /// A completed test met or exceeded the slow threshold.
    SlowTest,
    /// A cell failed and its evidence does not identify the test.
    CellFailure,
    /// A planned build failed to compile.
    BuildFailure,
}

impl FindingKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::TestFailure => "test-failure",
            Self::SlowTest => "slow-test",
            Self::CellFailure => "cell-failure",
            Self::BuildFailure => "build-failure",
        }
    }
}

/// A build's identity: the actual producer environment (Linux for the
/// archive WSL2 consumes), package, target, profile, and stage.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BuildIdentity {
    pub producer: String,
    pub package: String,
    pub target: String,
    pub profile: String,
    pub stage: String,
}

/// A finding's stable identity. Message text, package area, titles and
/// bodies never take part, so a changed diagnostic updates the same finding.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FindingKey {
    /// cell + kind + exact test identity (`TestFailure` or `SlowTest`).
    Test { cell: CellKey, kind: FindingKind, binary: String, test: String },
    /// A cell failure without a test identity.
    Cell { cell: CellKey },
    /// A build failure.
    Build(BuildIdentity),
}

impl FindingKey {
    pub fn kind(&self) -> FindingKind {
        match self {
            Self::Test { kind, .. } => *kind,
            Self::Cell { .. } => FindingKind::CellFailure,
            Self::Build(_) => FindingKind::BuildFailure,
        }
    }

    /// The canonical text of the key, persisted in delivery state. Fields
    /// are joined by a separator no field can contain unescaped.
    pub fn stable(&self) -> String {
        let escape = |text: &str| text.replace('\\', "\\\\").replace('|', "\\|");
        let cell = |cell: &CellKey| format!("{}|{}|{}", escape(&cell.package), escape(&cell.environment), escape(&cell.gate));
        match self {
            Self::Test { cell: key, kind, binary, test } => {
                format!("{}|{}|{}|{}", kind.as_str(), cell(key), escape(binary), escape(test))
            }
            Self::Cell { cell: key } => format!("{}|{}", FindingKind::CellFailure.as_str(), cell(key)),
            Self::Build(build) => format!(
                "{}|{}|{}|{}|{}|{}",
                FindingKind::BuildFailure.as_str(),
                escape(&build.producer),
                escape(&build.package),
                escape(&build.target),
                escape(&build.profile),
                escape(&build.stage)
            ),
        }
    }
}

/// The section a finding is shown in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FindingStatus {
    /// Unresolved failure supported by verified evidence.
    Failing,
    /// Unordered passing and failing evidence for the same inputs.
    Conflicting,
    /// A verified measurement at or above the threshold.
    Slow,
    /// A later qualifying observation cleared it.
    Resolved,
    /// Canonical coverage proves the test or build was removed.
    NoLongerApplicable,
    /// The evidence needed to decide is missing, invalid or not comparable.
    Unverified,
}

impl FindingStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Failing => "failing",
            Self::Conflicting => "conflicting",
            Self::Slow => "slow",
            Self::Resolved => "resolved",
            Self::NoLongerApplicable => "no-longer-applicable",
            Self::Unverified => "unverified",
        }
    }

    /// Whether the finding is active work (it makes a report actionable).
    pub fn is_active(self) -> bool {
        matches!(self, Self::Failing | Self::Conflicting | Self::Slow)
    }
}

/// Where a piece of evidence lives. Links are built from these validated
/// identifiers only, never from a URL that arrived with the evidence.
#[derive(Debug, Clone, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EvidenceCitation {
    /// The CI workflow run and attempt that produced it.
    pub run_id: Option<u64>,
    pub attempt: Option<u64>,
    /// The exact job, when attributed.
    pub job_id: Option<u64>,
    /// The tested commit.
    pub commit: Option<ObjectId>,
    /// The observation ID, for a cell observation.
    pub observation: Option<String>,
    /// The bucket key of the record or run record it came from.
    pub key: Option<String>,
    /// The SHA-256 (or other recorded digest) of the cited bytes.
    pub digest: Option<String>,
}

/// A failure's bounded summary as stored. `text` is unsanitized data;
/// rendering sanitizes, bounds and escapes it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Diagnostic {
    /// The structured failure class (for example `rustc-error`).
    pub failure_class: Option<String>,
    /// A compiler error code such as `E0308`.
    pub compiler_code: Option<String>,
    pub text: Option<String>,
    /// Where the full diagnostic is retained.
    pub source: Option<EvidenceCitation>,
}

/// The slow threshold in force for a measurement.
#[derive(Debug, Clone, PartialEq)]
pub struct Threshold {
    /// `[profile.default] slow-timeout.period`, in seconds.
    pub seconds: f64,
    /// The `.config/nextest.toml` blob the threshold came from.
    pub config_blob: ObjectId,
    /// The commit the configuration was read at.
    pub commit: ObjectId,
}

/// A slow test's timing.
#[derive(Debug, Clone, PartialEq)]
pub struct SlowMeasurement {
    pub seconds: f64,
    pub threshold: Threshold,
    /// The test's outcome in that measurement (`passed`, `failed`).
    pub outcome: String,
    /// Why a threshold change reclassified it, when one did.
    pub reclassified: Option<String>,
}

/// The evidence behind a finding's displayed status.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LatestEvidence {
    pub citation: EvidenceCitation,
    /// The coverage that observation had (`whole tier`, a narrowed filter,
    /// `inherited`, or `build`).
    pub coverage: String,
    /// The verifier's decision text.
    pub decision: String,
}

/// One finding with everything needed to locate its evidence.
#[derive(Debug, Clone, PartialEq)]
pub struct Finding {
    pub key: FindingKey,
    pub status: FindingStatus,
    pub reason: String,
    /// Every planned cell the finding impacts (a build lists each consumer).
    pub impacted_cells: Vec<CellKey>,
    /// Impacted cells an earlier delivery state dropped at its bound, so
    /// `impacted_cells` is incomplete. A build with omitted cells is never
    /// proven removed from the cells that remain.
    pub impacted_cells_omitted: u64,
    pub diagnostic: Option<Diagnostic>,
    /// The minimal set of earliest matching attempts, unordered among
    /// themselves. Never a single invented "introducing" commit.
    pub first_observed: Vec<EvidenceCitation>,
    /// Why the earliest observation may be missing (retention, a gap in
    /// the available history).
    pub first_observed_gap: Option<String>,
    pub latest: Option<LatestEvidence>,
    /// Present for slow findings and for failures with a slow measurement.
    pub duration: Option<SlowMeasurement>,
    /// The observation IDs (or run references) that resolved it.
    pub resolved_by: Vec<String>,
    /// Resolving IDs an earlier delivery state dropped at its bound.
    pub resolved_by_omitted: u64,
}

/// Work whose outcome is unknown: an infrastructure interruption, missing
/// coverage or unavailable evidence. Never labeled a test defect.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnverifiedWork {
    /// A cell or build label the reader recognizes.
    pub subject: String,
    pub cells: Vec<CellKey>,
    pub reason: String,
    pub source: Option<EvidenceCitation>,
}

/// What can truthfully be said about the environment as a whole.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CoverageVerdict {
    /// Canonical required coverage is fully proven and no finding is active.
    Green,
    /// The evaluated scope was read completely and holds no active finding,
    /// but required coverage is not fully proven.
    ScopeClear,
    /// At least one active finding.
    Active,
    /// The scope was not read completely; no clean claim is made. Active
    /// findings established from what could be read are still reported.
    Incomplete,
}

impl CoverageVerdict {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Green => "green",
            Self::ScopeClear => "scope-clear",
            Self::Active => "active",
            Self::Incomplete => "incomplete",
        }
    }
}

/// The slow threshold as read at the evaluated head.
#[derive(Debug, Clone, PartialEq)]
pub enum ThresholdState {
    Known(Threshold),
    /// The slow side is unverified; `location` names the file and field.
    Unavailable { location: String, reason: String },
}

/// One environment's reconciled report.
#[derive(Debug, Clone, PartialEq)]
pub struct EnvironmentReport {
    pub environment: ReportEnvironment,
    /// `owner/name`, for links.
    pub repository: String,
    pub evaluated_head: ObjectId,
    /// Digests of every validated plan consulted.
    pub plan_digests: Vec<String>,
    /// The recorded coverage boundary, when a plan inherits coverage.
    pub boundary: Option<ObjectId>,
    pub threshold: ThresholdState,
    /// Sorted by status, then key.
    pub findings: Vec<Finding>,
    pub unverified: Vec<UnverifiedWork>,
    /// Canonical required cells for the environment.
    pub required_cells: usize,
    /// Required cells proven by verified evidence.
    pub proven_cells: usize,
    /// Required cells covered only by an accepted capability gap.
    pub accepted_gaps: usize,
    pub verdict: CoverageVerdict,
}

impl EnvironmentReport {
    pub fn active(&self) -> impl Iterator<Item = &Finding> {
        self.findings.iter().filter(|finding| finding.status.is_active())
    }

    /// The active findings this evaluation established from a validated
    /// plan's evidence. An evaluation that read no plan for the head carries
    /// retained findings forward unchanged and records no plan digest; their
    /// statuses are earlier decisions, so none of them counts here.
    pub fn established_active(&self) -> impl Iterator<Item = &Finding> {
        let established = !self.plan_digests.is_empty();
        self.active().filter(move |_| established)
    }
}

/// A notification-level fact shown in the run summary: attribution of the
/// waking ingestion, run events without a plan, enumeration problems.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunEvent {
    pub subject: String,
    pub detail: String,
    pub source: Option<EvidenceCitation>,
}
