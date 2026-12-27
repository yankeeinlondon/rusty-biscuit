//! Roll per-job JUnit artifacts into a package × environment × tier grid, and
//! render a merge verdict against a machine-readable baseline.
//!
//! Three subcommands share one data model:
//!
//! - `rollup` walks the downloaded CI artifacts, parses every staged JUnit
//!   document, crosses the observations with the run's resolved execution plan
//!   (or, transitionally, the legacy package policy) and the environment
//!   capability table, and emits both a Markdown grid (for
//!   `GITHUB_STEP_SUMMARY`) and a machine-readable result document.
//! - `verdict` applies `.github/ci/ci-baseline.toml`'s exact skip budget, rules
//!   on the capability-derived policy gaps the rollup recorded, and exits
//!   non-zero when the run must not merge. It must run even when every producer
//!   job failed.
//! - `summarize` folds several area result documents into one reader-facing
//!   view and, for a reporting plan, renders the scope job's evidence
//!   advisory. It applies no policy at all.
//!
//! The split is observation versus judgement. `rollup` never consults the
//! baseline and never excuses anything: its grid shows every cell that is not
//! green. Skip budgets, governed policy gaps, and missing-cell policy live in
//! `verdict`; test, lint, and compile failures are never excused.
//!
//! ## Notes
//!
//! Cell identity is `{package, environment, tier}`, and stays so:
//! `fixes/2026-09-11-cicd-cleanup/spec.md` Design Decision 1 makes the package
//! the stored identity and the area a derived grouping field. It is never
//! derived from a GitHub job display name: when `needs:` skips a matrix job,
//! GitHub never evaluates the matrix context and reports the raw,
//! un-interpolated name expression, so nothing is recoverable from it at all.
//!
//! The absence of an artifact is therefore ambiguous on its own. `NOT
//! SCHEDULED` versus `MISSING` is resolved from the plan (the scope artifact
//! crossed with the run's affected scope), never from what happens to be on
//! disk. A cell the plan satisfied from a local receipt carries its result and
//! its origin rather than producing nothing: omitting an *execution* must never
//! omit the *cell*, which is the PR #76 seven-cell `MISSING` regression.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{anyhow, bail, Context, Result};
use quick_xml::events::Event;
use quick_xml::Reader;
use serde::{Deserialize, Serialize};

#[path = "ci-change-inventory.rs"]
mod change_inventory;

#[path = "ci-rollup-candidates.rs"]
mod candidates;

// The hook's strict loader: refuses duplicate keys at any depth, which a
// typed `serde_json` read ignores in every field it does not declare.
#[path = "ci-push/json.rs"]
#[allow(dead_code)]
mod strict_json;

use change_inventory::{ChangeInventory, NO_PACKAGE_TESTS};

/// Version of the emitted result document (`results.json`).
///
/// Version 1 was area-keyed. Version 2 keyed every identity on the package.
/// Version 3 keeps that identity and adds the area-owned result model: each
/// cell carries its derived `area`, its `origin`, the evidence behind a reused
/// result, its measured duration, and its target coverage, and the document
/// carries the accepted evidence the run was scheduled against. Version 4 makes
/// `counts` an optional measurement alongside `duration_s`, so a cell nobody
/// measured omits the field rather than serializing a zero that reads as a
/// suite which found nothing. Version 5 adds each executing cell's
/// `completion`, and with it a change of meaning: an executing cell's skip set
/// is only what its reports observed, because its producer already compared
/// them with the expected listing. A consumer that reads a higher version must
/// refuse to interpret it.
const RESULT_SCHEMA_VERSION: u32 = 5;

/// Version of the sibling `coverage-proof.json` ([`CoverageProof`]), versioned
/// independently of the result document it is written beside.
const COVERAGE_PROOF_SCHEMA_VERSION: u32 = 1;
const COVERAGE_PROOF_KIND: &str = "ci_slice_proof";
/// The proof's file name, beside `rollup --out`.
const COVERAGE_PROOF_FILE: &str = "coverage-proof.json";

/// Version of `.github/ci/ci-baseline.toml`. Version 3 removed known-failure
/// entries: producer jobs now fail visibly, so a downstream rollup cannot
/// consistently pardon them. The remaining skip budget stays package-keyed.
const BASELINE_SCHEMA_VERSION: u32 = 3;

/// The highest expected-test manifest generation THIS tool reads.
///
/// The legacy path only. A cell the plan executes is judged by its completion
/// record, whose producer already compared its reports with the version-2
/// listing `just/devops.just::_expected_manifest` writes, so a manifest here
/// never applies to one. Version 2 is refused rather than read: its identity
/// sets belong to `scripts/ci/completion.py`, and a second comparison here is
/// the recomputation the completion contract removed.
const EXPECTED_MANIFEST_SCHEMA_VERSION: u32 = 1;

/// The completion record generation this tool reads
/// (`scripts/ci/schema.py::COMPLETION_RECORD_SCHEMA_VERSION`). A record of any
/// other generation proves nothing here: it is reported, never interpreted.
const COMPLETION_RECORD_SCHEMA_VERSION: u64 = 1;

/// The maintenance case report a companion runner stages per cell
/// (`scripts/ci/schema.py::COMPANIONS_RESULT_FILE`).
const COMPANION_REPORT_FILE: &str = "companions.json";

/// The resolved-plan generation the planner writes by default
/// (`scripts/ci/schema.py::RESOLVED_PLAN_SCHEMA_VERSION`).
const PLAN_SCHEMA_VERSION: u32 = 14;

/// The plan generation that adds the reporting arrays
/// (`scripts/ci/schema.py::REPORTING_PLAN_SCHEMA_VERSION`). Read alongside
/// [`PLAN_SCHEMA_VERSION`]; the audit reads dispatch cells only, and
/// `summarize` reads the reporting environments and requirements for its
/// evidence coverage section. A plan must carry the arrays exactly when its
/// generation does. Generations 8 and 9 are their predecessors with the
/// retired top-level `archive_guard`; [`load_plan`] refuses them like any
/// other generation.
const REPORTING_PLAN_SCHEMA_VERSION: u32 = 15;

/// The generations 14 and 15 succeed, still read
/// (`scripts/ci/schema.py::PREDECESSOR_PLAN_SCHEMA_VERSION` and
/// `PREDECESSOR_REPORTING_PLAN_SCHEMA_VERSION`): the same shapes without the
/// change-aware members, which `schema.validate_resolved_plan` refuses in
/// them.
const PREDECESSOR_PLAN_SCHEMA_VERSION: u32 = 12;
const PREDECESSOR_REPORTING_PLAN_SCHEMA_VERSION: u32 = 13;

/// The generations before those, also without the maintenance shapes
/// (`scripts/ci/schema.py::EARLIER_PLAN_SCHEMA_VERSION` and
/// `EARLIER_REPORTING_PLAN_SCHEMA_VERSION`).
const EARLIER_PLAN_SCHEMA_VERSION: u32 = 10;
const EARLIER_REPORTING_PLAN_SCHEMA_VERSION: u32 = 11;

/// `scripts/ci/schema.py::READABLE_PLAN_SCHEMA_VERSIONS`.
const READABLE_PLAN_SCHEMA_VERSIONS: [u32; 6] = [
    EARLIER_PLAN_SCHEMA_VERSION,
    EARLIER_REPORTING_PLAN_SCHEMA_VERSION,
    PREDECESSOR_PLAN_SCHEMA_VERSION,
    PREDECESSOR_REPORTING_PLAN_SCHEMA_VERSION,
    PLAN_SCHEMA_VERSION,
    REPORTING_PLAN_SCHEMA_VERSION,
];

/// Whether `version` is a readable generation that carries the reporting
/// arrays (`scripts/ci/schema.py::REPORTING_PLAN_SCHEMA_VERSIONS`).
fn reports(version: u32) -> bool {
    [EARLIER_REPORTING_PLAN_SCHEMA_VERSION, PREDECESSOR_REPORTING_PLAN_SCHEMA_VERSION, REPORTING_PLAN_SCHEMA_VERSION]
        .contains(&version)
}

/// The readable generations as a message lists them.
fn readable_plan_versions() -> String {
    READABLE_PLAN_SCHEMA_VERSIONS.map(|version| version.to_string()).join(", ")
}

/// `scripts/ci/schema.py::REPORTING_PLAN_FIELDS`.
const REPORTING_PLAN_FIELDS: [&str; 3] =
    ["reporting_environments", "reporting_requirements", "fresh_output_guards"];

/// Version of `.github/ci/environments.json`
/// (`ci-planner/lib/src/tables.rs::ENVIRONMENTS_SCHEMA_VERSION`). Version 2
/// added the per-environment build contract; version 3 the `events` that
/// schedule each environment, which this tool does not read. Every area's
/// coverage audit refused the shipped table for two runs when the planner
/// moved to 3 and this constant did not.
const ENVIRONMENTS_SCHEMA_VERSION: u32 = 3;

/// How the report spells a measurement that does not exist. Shares its prefix
/// with the plan's `not recorded (v1 receipt)` so a reader learns one phrase,
/// and is never substituted with `0` — a zero reads as a measured result.
const UNRECORDED: &str = "not recorded";

/// Process exit codes. A verdict gates merging — per area, through each
/// `_area-ci.yml` rollup; `ci.yml`'s `ci-gate` only folds job results — so a
/// blocked run and a broken tool must be distinguishable but both non-zero.
const EXIT_TOOL_ERROR: i32 = 1;
const EXIT_BLOCKED: i32 = 2;

// ---------------------------------------------------------------------------
// Domain vocabulary
// ---------------------------------------------------------------------------

/// Test tier. `Other` preserves an unrecognized tier verbatim rather than
/// discarding evidence the rollup does not yet understand.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
enum Tier {
    L1,
    L2,
    L3,
    Browser,
    Real,
    Sanity,
    Other(String),
}

impl Tier {
    fn parse(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "l1" => Self::L1,
            "l2" => Self::L2,
            "l3" => Self::L3,
            "browser" => Self::Browser,
            "real" => Self::Real,
            "sanity" => Self::Sanity,
            other => Self::Other(other.to_owned()),
        }
    }
}

impl fmt::Display for Tier {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self {
            Self::L1 => "L1",
            Self::L2 => "L2",
            Self::L3 => "L3",
            Self::Browser => "browser",
            Self::Real => "real",
            Self::Sanity => "sanity",
            Self::Other(value) => value.as_str(),
        };
        f.write_str(text)
    }
}

impl Serialize for Tier {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.to_string())
    }
}

impl<'de> Deserialize<'de> for Tier {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Ok(Self::parse(&String::deserialize(deserializer)?))
    }
}

/// The closed set of cell states. A cell is exactly one of these; the counts
/// and reasons that accompany it are additive detail, never a substitute.
///
/// ## Notes
///
/// Resolution order is `NotScheduled → Missing → Fail → PolicyGap →
/// NothingToRun → Skip → Pass`, and `Pass` additionally requires at least one
/// *executed* test. `Fail` outranks `PolicyGap` because a real failure is the
/// more actionable signal and both block; the policy-gap observation is still
/// recorded in the cell's `reasons`, so nothing is lost by the ordering.
///
/// `NothingToRun` and `NotScheduled` are never conflated (R10): the first is a
/// scheduled package whose invocation selected zero tests — neither a pass
/// implying coverage nor a blocking missing result; the second is a
/// `gates = false` package carrying its governance metadata.
///
/// `AcceptedGap` and `PolicyGap` are likewise never conflated. `AcceptedGap` is
/// the plan's own decision, taken before the run from a governed, unexpired
/// `environments.json` record, and is neither a pass nor a failure. `PolicyGap`
/// is an unowned or undated absence the verdict must never excuse. Neither is
/// ever inferred from a GitHub cancellation conclusion (Design Decision 10), so
/// retry and rollup logic cannot mistake an accepted gap for an interruption.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
enum CellState {
    Pass,
    Fail,
    Skip,
    #[serde(rename = "NOTHING TO RUN")]
    NothingToRun,
    Missing,
    #[serde(rename = "NOT SCHEDULED")]
    NotScheduled,
    #[serde(rename = "POLICY GAP")]
    PolicyGap,
    #[serde(rename = "ACCEPTED GAP")]
    AcceptedGap,
}

impl CellState {
    fn label(self) -> &'static str {
        match self {
            Self::Pass => "PASS",
            Self::Fail => "FAIL",
            Self::Skip => "SKIP",
            Self::NothingToRun => "NOTHING TO RUN",
            Self::Missing => "MISSING",
            Self::NotScheduled => "NOT SCHEDULED",
            Self::PolicyGap => "POLICY GAP",
            Self::AcceptedGap => "ACCEPTED GAP",
        }
    }

    /// Whether this state describes an environment that cannot host the cell's
    /// tier, governed or not. Both kinds are ruled on by the same verdict rule.
    fn is_gap(self) -> bool {
        matches!(self, Self::PolicyGap | Self::AcceptedGap)
    }

    /// Whether this state alone fails the summary gate.
    ///
    /// `Skip` is deliberately absent: a skipped tier is judged by the
    /// exact-identity skip diff, not by its cell state, so an approved skip is
    /// not double-jeopardized.
    ///
    /// ## Notes
    ///
    /// This is the *rollup's* gate, which observes rather than judges. `Fail`
    /// and `PolicyGap` both appear here even though the baseline can excuse the
    /// first and a governed, unexpired `environments.json` capability gap can
    /// excuse the second: the merge decision belongs to `verdict`, and keeping
    /// this predicate policy-free is what makes the rollup's "Cells failing the
    /// summary gate" table an honest inventory of everything not green.
    ///
    /// `AcceptedGap` is absent because it is not an observation of something
    /// missing: the plan decided, from an owned and unexpired policy entry,
    /// that the cell will not execute, and the grid renders it in its own
    /// section with that governance. The verdict still re-checks its expiry —
    /// `policy_gap_findings` blocks an expired or incomplete one without
    /// consulting this predicate — because the verdict runs when the scope job
    /// did not.
    fn blocks(self) -> bool {
        matches!(self, Self::Fail | Self::Missing | Self::PolicyGap)
    }
}

impl fmt::Display for CellState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label())
    }
}

/// Per-record and per-cell test tallies.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
struct Counts {
    total: u32,
    passed: u32,
    failed: u32,
    skipped: u32,
    errored: u32,
}

impl Counts {
    fn add(&mut self, other: &Counts) {
        self.total += other.total;
        self.passed += other.passed;
        self.failed += other.failed;
        self.skipped += other.skipped;
        self.errored += other.errored;
    }

    /// Failures and errors both mean "a test ran and did not pass".
    fn bad(&self) -> u32 {
        self.failed + self.errored
    }
}

/// Where a cell's result came from.
///
/// ## Notes
///
/// The vocabulary is the resolved plan's (`scripts/ci/schema.py::ORIGINS`), so
/// the document that scheduled the run and the document that reports it name a
/// reused result the same way. `PriorLocal` is a receipt from an older head
/// accepted through gate-input identity; `Local` is the outgoing head's own.
#[derive(Clone, Copy, Debug, Default, Eq, Ord, PartialEq, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
enum Origin {
    #[default]
    Ci,
    Local,
    PriorLocal,
    #[serde(rename = "none")]
    Unproduced,
}

impl Origin {
    fn label(self) -> &'static str {
        match self {
            Self::Ci => "ci",
            Self::Local => "local",
            Self::PriorLocal => "prior-local",
            Self::Unproduced => "none",
        }
    }

    /// Whether a result of this origin was produced off this run, so no CI job
    /// is expected to have uploaded anything for it.
    fn is_reused(self) -> bool {
        matches!(self, Self::Local | Self::PriorLocal)
    }
}

impl fmt::Display for Origin {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label())
    }
}

/// What a reused cell's result can be traced back to.
///
/// CI cannot link to a file on a developer host, so the link is the record
/// that carried the receipt (Design Decision 6): a Git notes ref, or an
/// evidence-store locator. The full report stays on the producing host, and
/// `report` records where, so a reviewer can ask for it.
#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
struct Evidence {
    /// A Git notes ref, an inbox ref with its exact commit, or a durable
    /// R2 record locator.
    #[serde(rename = "ref")]
    reference: String,
    /// The store revision the locator was read at, when the verifier named one.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    revision: String,
    /// The note commit the receipt was read from, when the verifier recorded it.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    commit: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    host: String,
    /// Counts and duration as the receipt recorded them, or
    /// `not recorded (v1 receipt)` for a legacy note.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    measurements: String,
    /// The producing host's report directory, when the receipt named one.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    report: String,
}

impl Evidence {
    /// The locator as a reviewer reads it, with the store revision when known.
    fn locator(&self) -> String {
        if self.revision.is_empty() {
            self.reference.clone()
        } else {
            format!("{} (revision {})", self.reference, self.revision)
        }
    }
}

// ---------------------------------------------------------------------------
// Machine-readable result schema
// ---------------------------------------------------------------------------

/// One nextest invocation. Package identity is preserved here so a count can
/// be traced back to the invocation that produced it without parsing any
/// display name.
#[derive(Clone, Debug, Serialize, Deserialize)]
struct RunRecord {
    package: String,
    environment: String,
    tier: Tier,
    /// Downloaded artifact directory this record came from.
    artifact: String,
    /// True when identity was incomplete in the manifest record (a local-dev
    /// run stages no environment, for instance).
    degraded: bool,
    report_present: bool,
    exit_code: i64,
    duration_s: u64,
    counts: Counts,
    failed_tests: Vec<String>,
    skipped_tests: Vec<String>,
    /// Why this record carries no usable counts, when it does not.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    parse_error: Option<String>,
    /// Identities that passed. Deliberately not serialized: the repo has
    /// thousands of tests and no consumer needs them individually, but the
    /// expected-test diff must be able to ask "did this test produce *any*
    /// result", and a pass is a result.
    #[serde(skip)]
    passed_identities: Vec<String>,
    /// The staged report's path relative to its artifact, as the manifest
    /// spelled it, when the manifest recorded one. The completion inventory is
    /// compared against these.
    #[serde(skip)]
    report: Option<String>,
}

impl RunRecord {
    fn cell_key(&self) -> CellKey {
        CellKey {
            package: self.package.clone(),
            environment: self.environment.clone(),
            tier: self.tier.clone(),
        }
    }
}

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize, Deserialize)]
struct CellKey {
    package: String,
    environment: String,
    tier: Tier,
}

impl fmt::Display for CellKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}/{}", self.package, self.environment, self.tier)
    }
}

/// The capability-table gap that explains a `POLICY GAP` cell, carried into
/// `results.json` verbatim.
///
/// ## Notes
///
/// `verdict` reads only the result document — never `environments.json` — so
/// the accountability fields have to travel with the cell. Rendering the gap
/// into a prose `reasons` line is not enough: the verdict has to decide on
/// `owner`, `reason`, and `expiry` individually, and re-parsing them out of
/// prose would be a second, drift-prone encoding of the same policy.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
struct DeclaredGap {
    owner: String,
    reason: String,
    /// `""` when undeclared. See [`policy_gap_findings`].
    #[serde(default)]
    expiry: String,
    /// The capability whose governed absence produced the gap (`tmux`,
    /// `headless_browser`, …). Empty on a document written before the field.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    capability: String,
    /// Where the acceptance is declared, so a reader can reach it without being
    /// told the path.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    policy: String,
    /// The tracked work that closes the gap, when the policy entry names it.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    closes: String,
}

/// How acceptance is changed or revoked. Spec section 6 requires the
/// instructions to travel with the cell; the path is the one authority
/// `verdict` and the grid both point at.
const POLICY_LINK: &str = ".github/ci/environments.json";
const REVOCATION_INSTRUCTIONS: &str = "to revoke, set the capability to `true` \
    (or delete the governed record) in .github/ci/environments.json; the cell \
    then blocks its area until the coverage exists";

impl DeclaredGap {
    fn owner_or_unassigned(&self) -> &str {
        if self.owner.trim().is_empty() {
            "unassigned"
        } else {
            self.owner.as_str()
        }
    }

    fn policy_link(&self) -> &str {
        if self.policy.trim().is_empty() {
            POLICY_LINK
        } else {
            self.policy.as_str()
        }
    }

    /// The `reasons` line rendered into the grid's "why" column.
    fn describe(&self) -> String {
        let expiry = if self.expiry.trim().is_empty() {
            "no expiry".to_owned()
        } else {
            format!("expires {}", self.expiry)
        };
        format!(
            "{} (owner {}, {expiry})",
            self.reason,
            self.owner_or_unassigned()
        )
    }

    /// Everything spec section 6 requires an accepted gap to show: who owns it,
    /// why, until when, where it is declared, what closes it, and how to revoke
    /// it.
    fn describe_acceptance(&self) -> String {
        let mut out = self.describe();
        if !self.capability.is_empty() {
            out.push_str(&format!("; capability `{}`", self.capability));
        }
        out.push_str(&format!("; policy {}", self.policy_link()));
        if !self.closes.is_empty() {
            out.push_str(&format!("; closed by {}", self.closes));
        }
        out.push_str(&format!("; {REVOCATION_INSTRUCTIONS}"));
        out
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Cell {
    #[serde(flatten)]
    key: CellKey,
    /// The package's package area, derived at plan time and carried here for
    /// grouping only. Package stays the identity (Design Decision 1); this is
    /// never a key. `""` when the producing document predates area derivation.
    #[serde(default)]
    area: String,
    state: CellState,
    /// Whether this result was produced by this run or reused from a receipt.
    #[serde(default)]
    origin: Origin,
    /// The tests behind this cell, or `None` when nothing measured any.
    ///
    /// `duration_s`'s rule, applied to cardinality: a cell nobody reported, one
    /// whose report could not be read, and a version-1 receipt all have no
    /// count measurement, while `Some(Counts::default())` is an invocation that
    /// ran and selected zero tests. Only the first three render as
    /// `not recorded` (AC13). The distinction cannot be recovered from the
    /// number, which is why it is carried rather than derived.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    counts: Option<Counts>,
    /// Wall time of the executions behind this cell, summed across its records,
    /// or the receipt's recorded duration for a reused cell.
    ///
    /// `None` is the absence of a measurement, and it is the ONLY thing that
    /// renders as `not recorded`: `Some(0.0)` is a command that finished faster
    /// than the producer's resolution, which is a measurement (AC13). Presence
    /// is therefore independent of the number, and a legacy slice whose cell
    /// omits the field deserializes as unmeasured rather than as instantaneous.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    duration_s: Option<f64>,
    /// Cargo target kinds the cell's gate covers, from the plan. Empty when the
    /// rollup ran without a plan.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    target_kinds: Vec<String>,
    /// Which gate produced this cell's compile coverage, from the plan. An
    /// archive-only environment names the runner that built its archive rather
    /// than claiming a compile it never performed.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    compile_coverage_from: String,
    /// What satisfied a reused cell. Absent on a CI-origin cell.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    evidence: Option<Evidence>,
    /// `lint satisfied by <environment> (<origin>)`, on a lint cell whose
    /// Clippy a recorded lint satisfied ([`PlanCell::lint_credit`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    lint_credit: Option<String>,
    /// Whether policy scheduled this cell for this run.
    scheduled: bool,
    /// Exact identities of every test observed as skipped, plus — on a legacy
    /// cell only, when an expected-test manifest was supplied — every expected
    /// test absent from the report. An executing cell's absent test is its
    /// producer's `completion-test-missing`, never a skip.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    skipped_tests: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    failed_tests: Vec<String>,
    /// True when a legacy cell's skip set could not be completed because no
    /// expected-test manifest was supplied for this environment and tier.
    /// Always false on a cell with a `completion`.
    skip_evidence_degraded: bool,
    /// Whether this cell's producer certified it, present exactly on a cell
    /// the plan executed. `None` is the legacy path — a reused, gap,
    /// prohibited, or unplanned cell, or any cell read without a plan — which
    /// keeps the expected-manifest and skip-budget checks it always had.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    completion: Option<Completion>,
    /// The capability-table gap covering this cell, when one is governed.
    /// `None` on a `POLICY GAP` cell means the gap is *ungoverned* — the
    /// capability is recorded as plain absent — which the verdict must never
    /// excuse.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    declared_gap: Option<DeclaredGap>,
    /// Unchanged direct reverse dependencies this `check` cell also compiled,
    /// from the producer's status. They have no cell of their own.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    dependents: Vec<String>,
    /// One entry per companion suite this cell expected or observed. Companion
    /// suites have no cell of their own — they are part of their owner's — so
    /// this is the only place their counts and durations reach a report.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    companions: Vec<CompanionResult>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    reasons: Vec<String>,
    /// The build this cell executed and what its stages cost. Reporting only;
    /// the cell's identity is [`CellKey`] and nothing is keyed on a build.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    build: Option<CellBuild>,
    /// Indices into [`Rollup::records`].
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    records: Vec<usize>,
}

/// What the audit found when it held an executing cell's completion record
/// against the plan and the artifacts (`scripts/ci/completion.py`, ruling R10).
///
/// Observation only: the rollup never changes a cell's state for it, and
/// `verdict` decides what an unproven cell costs.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
struct Completion {
    /// The artifact the record was read from; `""` when none was uploaded.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    artifact: String,
    /// The run attempt that wrote the record. A rerun of other jobs keeps a
    /// passing cell's record from an earlier attempt, so this is reported,
    /// never required to be the latest.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    attempt: Option<u64>,
    /// Every reason the record does not certify this cell; empty when it does.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    problems: Vec<String>,
}

impl Completion {
    fn proven(&self) -> bool {
        self.problems.is_empty()
    }
}

/// What one executing cell ran, and what reaching it cost.
///
/// The planned key, realized digest, and producer are the provenance every
/// executing test cell has to display; the stage windows are the consumer half
/// of the reporting contract's transfer/setup/execute split.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
struct CellBuild {
    key: String,
    producer: String,
    digest: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    timings: Option<ConsumerTimings>,
}

/// One consumer's stages, as its own job measured them.
///
/// Seconds where a portable `date +%s` is the only clock every consumer OS
/// spells the same way, milliseconds where the verifier measured itself. Each
/// stage is separately optional: a whole-second window measures a fast stage
/// as `0`, so a stage nobody measured is `None`, never that same `0`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
struct ConsumerTimings {
    /// Downloading the build artifact.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    download_seconds: Option<u64>,
    /// Strict verification, which includes the extraction below.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    verify_seconds: Option<u64>,
    /// Extracting the archive. `cargo nextest run --archive-file` extracts
    /// inside the run, so this is the verifier's own full extraction of the
    /// same archive on the same host — the stage cost, not folded into test
    /// time.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    extract_ms: Option<u64>,
    /// The gate command: the tier recipe, start to finish.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    execute_seconds: Option<u64>,
}

/// One companion suite's result as the report carries it.
///
/// `measurements` is the rendered form of this suite's counts and duration, in
/// the same spelling a reused cell's evidence uses: either
/// `"218 test(s), 0 failed, 1s"` or `"not recorded (<why>)"`. A suite that
/// could not be measured says so and says why; it never reports `0` tests,
/// which a reader would take for a suite that ran and found nothing (AC13).
#[derive(Clone, Debug, Serialize, Deserialize)]
struct CompanionResult {
    suite: String,
    outcome: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    counts: Option<Counts>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    duration_s: Option<f64>,
    measurements: String,
}

impl CompanionResult {
    /// The record of a maintenance suite whose result is part of the reused
    /// result its cell was satisfied by.
    fn reused(suite: &str) -> Self {
        Self {
            suite: suite.to_owned(),
            outcome: "reused".to_owned(),
            counts: None,
            duration_s: None,
            measurements: format!("{UNRECORDED} (part of the cell's reused result)"),
        }
    }

    /// The report's record of one expected suite, from the producer's account
    /// of it — or from its absence, which is itself the finding.
    fn new(suite: &str, observed: Option<&CompanionOutcome>) -> Self {
        let Some(observed) = observed else {
            return Self {
                suite: suite.to_owned(),
                outcome: "no outcome reported".to_owned(),
                counts: None,
                duration_s: None,
                measurements: format!("{UNRECORDED} (the producer reported no outcome for this suite)"),
            };
        };
        let measurements = match (&observed.counts, &observed.reason) {
            (Some(counts), _) => format!(
                "{} test(s), {} failed, {}",
                counts.total,
                counts.bad(),
                match observed.duration_s {
                    Some(duration) => format!("{}s", duration.round() as u64),
                    // Counts without a duration: the one measurement that
                    // exists is reported and the other says it does not.
                    None => format!("duration {UNRECORDED}"),
                }
            ),
            (None, Some(reason)) if !reason.is_empty() => {
                format!("{UNRECORDED} ({reason})")
            }
            (None, _) => format!("{UNRECORDED} (the producer recorded no counts)"),
        };
        Self {
            suite: suite.to_owned(),
            outcome: observed.outcome.clone(),
            counts: observed.counts,
            duration_s: observed.duration_s,
            measurements,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Rollup {
    schema_version: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    run_id: Option<String>,
    /// Packages policy considered in scope for this run.
    scope: Vec<String>,
    /// The package areas this document covers, derived from its cells. A
    /// grouping field, not an identity.
    #[serde(default)]
    areas: Vec<String>,
    /// The `--area` narrowing applied to this document, empty when it covers
    /// the whole run. A narrowed document is one area's own slice: it applies
    /// that area's baseline, gaps, and missing-cell rule and nobody else's.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    area_scope: Vec<String>,
    /// The verified evidence this run was scheduled against, one entry per
    /// reused cell. Written so the reporting path cannot expect a CI result for
    /// a cell a receipt already satisfied — the PR #76 regression — and so a
    /// reviewer can reach the receipt behind every non-CI result.
    #[serde(default)]
    accepted_evidence: Vec<AcceptedEvidence>,
    /// True when the scope was inferred from the artifacts on disk instead of
    /// being supplied. An inferred scope cannot see a package that produced
    /// nothing at all, which is exactly the case `MISSING` exists to catch.
    scope_degraded: bool,
    /// Every `{package, environment, tier}` policy scheduled for this run —
    /// the expected cells, before any evidence. Scope is per gate, so an
    /// in-scope package may legitimately have no test tier here (it was
    /// reached only through a lint-global input); the verdict consults this
    /// to tell "not scheduled" from "scheduled and vanished". `None` on a
    /// document written before the field existed: unknown, so fail closed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    scheduled: Option<Vec<CellKey>>,
    /// The build records whose owners reported, and what each stage cost.
    /// Plumbing, never a result cell: no gate is derived from an entry here,
    /// nothing is baselined on one, and a cell that could not run reports the
    /// block through its own `{package, environment, tier}` identity.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    builds: Vec<BuildReport>,
    /// Completion records no executing cell owns. Unplanned evidence, which
    /// the verdict refuses exactly as it refuses a report nothing scheduled.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    unplanned_completions: Vec<UnplannedCompletion>,
    records: Vec<RunRecord>,
    cells: Vec<Cell>,
}

/// One planned build key's owner leg, as the summary renders it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct BuildReport {
    key: String,
    #[serde(default)]
    package: String,
    #[serde(default)]
    producer: String,
    result: String,
    #[serde(default)]
    stage: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    digest: String,
    /// Queue and upload: the two windows the producer tool cannot see, because
    /// one closes before it starts and the other opens after it exits.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    stage_seconds: Option<ProducerStageSeconds>,
    /// `ci-build`'s own account of what it did, in milliseconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    timings: Option<ProducerTimings>,
}

/// The owner job's whole-second windows. Each is separately optional: a fast
/// stage measures `0`, so one the job could not measure (a queue with no
/// published plan time) is `None`, never that same `0`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
struct ProducerStageSeconds {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    queue_seconds: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    upload_seconds: Option<u64>,
}

/// The producer's internal stages. `cargo nextest archive` compiles and
/// archives in one command, so those two are one window, named for what it
/// measures.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
struct ProducerTimings {
    #[serde(default)]
    setup_ms: u64,
    #[serde(default)]
    compile_archive_ms: u64,
    #[serde(default)]
    sidecars_ms: u64,
    #[serde(default)]
    inventory_ms: u64,
    #[serde(default)]
    checksum_ms: u64,
    #[serde(default)]
    total_ms: u64,
}

impl Rollup {
    /// This document narrowed to one area's own slice.
    ///
    /// ## Notes
    ///
    /// `scope` is narrowed with the cells. A baseline entry naming another
    /// area's package then has the standing of an out-of-scope entry — ignored
    /// with a note — rather than a vanished result, which is what keeps one
    /// area's failure from blocking another's outcome (spec section 5).
    fn narrowed(&self, areas: &BTreeSet<String>) -> Self {
        let cells: Vec<Cell> = self
            .cells
            .iter()
            .filter(|cell| areas.contains(&cell.area))
            .cloned()
            .collect();
        let packages: BTreeSet<&String> = cells.iter().map(|cell| &cell.key.package).collect();
        Self {
            schema_version: self.schema_version,
            run_id: self.run_id.clone(),
            scope: self
                .scope
                .iter()
                .filter(|package| packages.contains(package))
                .cloned()
                .collect(),
            areas: derived_areas(&cells),
            area_scope: areas.iter().cloned().collect(),
            accepted_evidence: self
                .accepted_evidence
                .iter()
                .filter(|entry| areas.contains(&entry.area))
                .cloned()
                .collect(),
            scope_degraded: self.scope_degraded,
            scheduled: self.scheduled.as_ref().map(|keys| {
                keys.iter()
                    .filter(|key| packages.contains(&key.package))
                    .cloned()
                    .collect()
            }),
            // Narrowed with the cells, for the same reason `scope` is: a build
            // owned for another area's package is that area's plumbing to
            // explain, and this document applies nobody else's policy.
            builds: self
                .builds
                .iter()
                .filter(|build| packages.contains(&build.package))
                .cloned()
                .collect(),
            // A record naming no package is attributed by its artifact name,
            // which starts with the package the producer resolved.
            unplanned_completions: self
                .unplanned_completions
                .iter()
                .filter(|entry| {
                    if entry.package.is_empty() {
                        packages.iter().any(|package| {
                            entry.artifact.starts_with(&format!("completion-{package}-"))
                        })
                    } else {
                        packages.contains(&entry.package)
                    }
                })
                .cloned()
                .collect(),
            records: self.records.clone(),
            cells,
        }
    }
}

/// The areas a set of cells covers, deduplicated and ordered.
fn derived_areas(cells: &[Cell]) -> Vec<String> {
    cells
        .iter()
        .filter(|cell| !cell.area.is_empty())
        .map(|cell| cell.area.clone())
        .collect::<BTreeSet<String>>()
        .into_iter()
        .collect()
}

/// One cell the plan satisfied from a receipt instead of scheduling.
///
/// Carried in the result document so the evidence accepted for *scheduling* is
/// the same evidence that satisfies the *result* cell. Recalculating a
/// conflicting expectation in the reporting path is what produced the PR #76
/// seven-cell regression (spec section 3.1).
#[derive(Clone, Debug, Serialize, Deserialize)]
struct AcceptedEvidence {
    #[serde(flatten)]
    key: CellKey,
    area: String,
    origin: Origin,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    measurements: String,
    evidence: Evidence,
}

// ---------------------------------------------------------------------------
// Producer input: manifest.jsonl, staged JUnit, producer status
// ---------------------------------------------------------------------------

/// One record of `$STAGE/manifest.jsonl`, written by `just/devops.just`'s
/// `_stage_junit`. `environment` is `""` when unset (local dev) — never
/// invented by the producer, so never inferred here either.
#[derive(Clone, Debug, Deserialize)]
struct ManifestRecord {
    tier: String,
    package: String,
    xml: String,
    #[serde(default)]
    exit_code: i64,
    #[serde(default)]
    environment: String,
    #[serde(default)]
    duration_s: u64,
    #[serde(default)]
    report_present: bool,
}

/// Explicit status for a producer job, so a job that failed before it could
/// stage anything is distinguishable from one that was never scheduled.
///
/// Uploaded as `status-<package>-<job>[-<environment>]/status.json`.
#[derive(Clone, Debug, Deserialize)]
struct ProducerStatus {
    package: String,
    job: String,
    /// The producer's conclusion for the CELL: `success`, `failure`,
    /// `cancelled`, `skipped`. The status artifact preserves cell identity
    /// and detail for the rollup; a failed gate command also fails the producer
    /// job visibly.
    result: String,
    #[serde(default)]
    environment: Option<String>,
    /// Why this producer has no evidence, when it knows. A dead WSL2 guest and a
    /// tier that genuinely ran no tests both upload nothing; only the producer
    /// can tell them apart, so it says so here rather than leaving the rollup to
    /// render one indistinguishable blank cell for both.
    #[serde(default)]
    detail: Option<String>,
    /// The companion-suite step's single outcome, as producers before the
    /// per-suite registry recorded it. Read only when `companions` is empty, so
    /// an artifact from an older producer still downgrades its cell instead of
    /// reading as "no companion was declared".
    #[serde(default)]
    companion: Option<String>,
    /// One record per companion suite this job ran, keyed by the registered
    /// suite name. Recorded by every job of a package that DECLARES a companion
    /// suite — not only on failure, because a skipped companion leaves no other
    /// evidence and must downgrade the cell just as a failed one does, and not
    /// as one shared outcome, because one suite's success would then satisfy
    /// every suite the package declares (R14).
    #[serde(default)]
    companions: BTreeMap<String, CompanionOutcome>,
    /// Wall time of the gate COMMAND, for a gate with no JUnit report to carry
    /// it (today: `lint`). Absent when the command never ran. Fractional: the
    /// producer times the command with a monotonic clock, so a command faster
    /// than a second records `0.4` rather than being rounded into the `0` that
    /// an unmeasured command used to be indistinguishable from (AC13).
    #[serde(default)]
    duration_s: Option<f64>,
    /// The unchanged direct reverse dependencies a `check` producer also
    /// compiled inside this cell (Open Question 1, Option B). Names only; a
    /// failure of that half arrives as `result: failure` with a `detail`
    /// saying so, because the cell — not a consumer's — owns the outcome.
    #[serde(default)]
    dependents: Vec<String>,
    /// The build this consumer downloaded, verified, and ran, when it ran one.
    /// Absent on a cell that compiled in place.
    #[serde(default)]
    build: Option<ExecutedBuild>,
    /// What this consumer's transfer, verification, extraction, and gate
    /// command cost. Absent on a job that reports no build, and on a guest that
    /// died before its measurements crossed back.
    #[serde(default)]
    timings: Option<ConsumerTimings>,
}

/// What one planned build record's owner leg concluded.
///
/// Uploaded as `build-status-<package>-<producer>-<key>/build-status.json` by
/// `ci.yml`'s owner job, whether or not an archive was produced. A build record
/// is never a result cell — it has no `{package, environment, gate}` identity,
/// it is never baselined, and nothing here creates a cell from one. It exists
/// so a cell that could not run says *which named build* stopped it instead of
/// rendering the same blank MISSING a never-scheduled leg gets.
#[derive(Clone, Debug, Deserialize)]
struct BuildStatus {
    key: String,
    #[serde(default)]
    package: String,
    #[serde(default)]
    producer: String,
    /// `success`, `failure`, or `cancelled`.
    result: String,
    /// Where the owner stopped: `produce`, `compile`, or `upload`.
    #[serde(default)]
    stage: String,
    #[serde(default)]
    digest: Option<String>,
    #[serde(default)]
    detail: Option<String>,
    /// The workflow-observed queue and upload windows, merged into the document
    /// by the owner job: the producer tool is not running for either.
    #[serde(default)]
    stage_seconds: Option<ProducerStageSeconds>,
    /// `ci-build produce`'s own stages, present when it got far enough to have
    /// them.
    #[serde(default)]
    timings: Option<ProducerTimings>,
}

impl BuildStatus {
    /// The one-line account a blocked cell renders.
    fn describe(&self) -> String {
        let mut text = format!(
            "build {} ({} on {}) concluded `{}` at the {} stage",
            self.key,
            if self.package.is_empty() { "unnamed package" } else { &self.package },
            if self.producer.is_empty() { "an unnamed producer" } else { &self.producer },
            self.result,
            if self.stage.is_empty() { "unknown" } else { &self.stage },
        );
        if let Some(digest) = self.digest.as_deref().filter(|value| !value.is_empty()) {
            text.push_str(&format!(" (realized {digest})"));
        }
        if let Some(detail) = self.detail.as_deref().filter(|value| !value.is_empty()) {
            text.push_str(&format!(": {detail}"));
        }
        text
    }
}

/// The build one consumer reports having executed.
///
/// Reporting only. The cell's identity remains `{package, environment, gate}`;
/// nothing is keyed, baselined, or compared on a build.
#[derive(Clone, Debug, Deserialize)]
struct ExecutedBuild {
    #[serde(default)]
    key: String,
    #[serde(default)]
    producer: String,
    #[serde(default)]
    digest: String,
}

/// One companion suite's result, as its producer recorded it.
///
/// `counts` and `duration_s` are separately optional because a suite can run
/// without either being knowable: `tsc --noEmit` is a pass/fail gate with no
/// test cardinality at all. Such a suite carries `reason`, and the report
/// renders `not recorded` with it rather than a `0` a reader would take for
/// evidence (AC13).
#[derive(Clone, Debug, Deserialize)]
struct CompanionOutcome {
    /// `success`, `failure`, or `skipped`.
    outcome: String,
    #[serde(default)]
    counts: Option<Counts>,
    #[serde(default)]
    duration_s: Option<f64>,
    /// Why this suite recorded no counts, when it recorded none.
    #[serde(default)]
    reason: Option<String>,
}

/// Tests the target environment actually compiled, generated *on* that
/// environment (`cargo nextest list`). Without it, a test absent from a JUnit
/// report is ambiguous between `#[cfg]`-absent (N/A) and skipped-at-runtime.
///
/// Version 1, read for legacy cells only; `load_expected_manifests` checks the
/// generation before this shape is read.
#[derive(Clone, Debug, Deserialize)]
struct ExpectedManifest {
    environment: String,
    tier: Tier,
    /// package name → fully-qualified test identities (`<suite>::<test>`).
    packages: BTreeMap<String, Vec<String>>,
}

// ---------------------------------------------------------------------------
// Policy: the scope artifact's resolved package policy + environments.json
// ---------------------------------------------------------------------------

/// One impacted package's resolved CI policy, as emitted by the scope job in
/// its `ci-scope` artifact. Derived from the package's own
/// `[package.metadata.ci]` manifest block; the planner (`ci-planner`) owns and
/// validates that schema.
#[derive(Clone, Debug, Deserialize)]
struct PackagePolicy {
    package: String,
    /// The package's area, derived by the planner. Grouping only.
    #[serde(default)]
    area: String,
    #[serde(default = "default_true")]
    gates: bool,
    /// CI-gating tiers this package owns. Always contains L1 for a gating
    /// package; L2 and browser are declared opt-ins.
    #[serde(default = "default_tiers")]
    tiers: Vec<Tier>,
    /// L2 terminal backends the package's tests require.
    #[serde(default)]
    l2_backends: Vec<String>,
    /// Non-Cargo companion suites the package owns (e.g. `homelab-frontend`).
    /// The rollup needs the declaration itself: a green Rust JUnit report must
    /// not hide a companion suite that never ran (R12).
    #[serde(default)]
    companion_suites: Vec<String>,
    /// The subset that runs in the LINT job, because it declares a lint recipe.
    /// Separate from `companion_suites` so a package whose companions are
    /// test-only does not have its lint cell fail for evidence its lint job was
    /// never asked to produce.
    #[serde(default)]
    lint_companion_suites: Vec<String>,
    /// Governance for a `gates = false` package. Non-gating is never inferred
    /// from zero observed tests; it is always this explicit, owned, dated
    /// record.
    #[serde(default)]
    exclusion: Option<Exclusion>,
}

/// Why a package does not gate, who owns closing that, and when the exclusion
/// runs out.
#[derive(Clone, Debug, Deserialize)]
struct Exclusion {
    exclusion_class: String,
    owner: String,
    reason: String,
    #[serde(default)]
    expiry: Option<String>,
}

impl Exclusion {
    fn describe(&self) -> String {
        let expiry = match &self.expiry {
            Some(expiry) => format!(", expires {expiry}"),
            None => String::new(),
        };
        format!(
            "{} ({} — owner {}{})",
            self.reason, self.exclusion_class, self.owner, expiry
        )
    }
}

/// The scope artifact (`ci-scope/scope.json`). Only `policy` is read here.
#[derive(Clone, Debug, Deserialize)]
struct PolicyDoc {
    policy: Vec<PackagePolicy>,
}

/// `.github/ci/environments.json` — the one versioned capability table.
#[derive(Clone, Debug, Deserialize)]
struct EnvironmentsDoc {
    schema_version: u32,
    environments: Vec<Environment>,
}

#[derive(Clone, Debug, Deserialize)]
struct Environment {
    name: String,
    capabilities: BTreeMap<String, Capability>,
}

/// A capability is either a plain boolean or, for a governed unavailability,
/// an object carrying the accountability fields the verdict rules on.
#[derive(Clone, Debug, Deserialize)]
#[serde(untagged)]
enum Capability {
    Available(bool),
    Governed {
        available: bool,
        #[serde(default)]
        reason: String,
        #[serde(default)]
        owner: String,
        #[serde(default)]
        expiry: String,
        /// The tracked work that closes the gap, when the record names it.
        #[serde(default)]
        closes: String,
    },
}

impl Capability {
    fn available(&self) -> bool {
        match self {
            Self::Available(value) => *value,
            Self::Governed { available, .. } => *available,
        }
    }

    /// The governance record, when this unavailability is governed. A plain
    /// `false` is an UNGOVERNED absence — the gap it produces is never
    /// excused, exactly like an undeclared gap before.
    fn governed_gap(&self, capability: &str) -> Option<DeclaredGap> {
        match self {
            Self::Governed {
                available: false,
                reason,
                owner,
                expiry,
                closes,
            } => Some(DeclaredGap {
                owner: owner.clone(),
                reason: reason.clone(),
                expiry: expiry.clone(),
                capability: capability.to_owned(),
                policy: POLICY_LINK.to_owned(),
                closes: closes.clone(),
            }),
            _ => None,
        }
    }
}

impl Environment {
    fn capable(&self, capability: &str) -> bool {
        self.capabilities
            .get(capability)
            .map(Capability::available)
            .unwrap_or(false)
    }

    fn gap_for(&self, capability: &str) -> Option<DeclaredGap> {
        self.capabilities.get(capability)?.governed_gap(capability)
    }
}

fn default_true() -> bool {
    true
}

fn default_tiers() -> Vec<Tier> {
    vec![Tier::L1]
}

/// Whether the environment can host a cell's tier, and if not, whether the
/// absence is governed.
#[derive(Clone, Debug)]
enum GapStatus {
    /// The capability table carries owner, reason, and expiry for this
    /// absence. The verdict may accept it.
    Governed(DeclaredGap),
    /// A plain `false` in the capability table: nobody owns this absence, so
    /// the verdict must never excuse it.
    Ungoverned,
}

/// A cell policy says should exist.
#[derive(Clone, Debug)]
struct ExpectedCell {
    key: CellKey,
    /// The package's area. Grouping only; `""` without a plan.
    area: String,
    /// L2 backends this package's tests require, empty when the tier is
    /// backend-agnostic.
    backends: Vec<String>,
    /// Set when the environment cannot host this cell's tier.
    gap: Option<GapStatus>,
    /// Set when the package is `gates = false`: the cell renders NOT SCHEDULED
    /// with this governance metadata rather than running.
    exclusion: Option<Exclusion>,
    /// Companion suites expected to run alongside this cell (L1 only, and only
    /// on a Node-capable environment). Non-empty means the cell's producer
    /// status must report the companion step's success; a skipped companion
    /// downgrades an otherwise-green cell (R12).
    companion_suites: Vec<String>,
    /// The [`Self::companion_suites`] that are maintenance attachments. Their
    /// inputs are part of the cell's evidence identity and their outcome is
    /// folded into the recorded result, so a reused result answers for them.
    maintenance_suites: Vec<String>,
    /// True when the plan made this cell's companions its whole required work.
    /// See [`PlanCell::companions_only`].
    companions_only: bool,
    /// The staged case report (`companions/<gate>/<package>/companions.json`,
    /// relative to the cell's staging root) a cell with a maintenance
    /// attachment must certify. `None` when no companion carries one.
    companion_report: Option<String>,
    /// The result a receipt already established for this cell. Present only on
    /// the plan path; a cell carrying one expects no CI job to have run.
    reused: Option<ReusedResult>,
    /// True when the plan accepted this cell's gap from a governed, unexpired
    /// policy entry. The gap itself is in `gap`.
    accepted_gap: bool,
    /// The recorded execution constraint that stopped this cell, when one did.
    prohibition: Option<String>,
    /// A conflict's blocking evidence, shown beside the result the cell still
    /// owes. Context only: it never decides the cell's state.
    blocking_context: Option<String>,
    /// [`PlanCell::lint_credit`]. Context only, as `blocking_context` is.
    lint_credit: Option<String>,
    /// Cargo target kinds the gate covers, from the plan.
    target_kinds: Vec<String>,
    /// Where the cell's compile coverage came from, from the plan.
    compile_coverage_from: String,
    /// The planned build key this cell executes, when it executes one. A build
    /// record is plumbing, never a cell: this is here so a cell whose archive
    /// never arrived can name what blocked it.
    build: Option<String>,
    /// True when the plan executes this cell, which is what makes its
    /// producer's completion record required. Never set on the legacy policy
    /// path.
    executes: bool,
}

impl ExpectedCell {
    /// A cell with no plan-side detail, for the legacy policy path.
    fn new(key: CellKey, area: String) -> Self {
        Self {
            key,
            area,
            backends: Vec::new(),
            gap: None,
            exclusion: None,
            companion_suites: Vec::new(),
            maintenance_suites: Vec::new(),
            companions_only: false,
            companion_report: None,
            reused: None,
            accepted_gap: false,
            prohibition: None,
            blocking_context: None,
            lint_credit: None,
            target_kinds: Vec::new(),
            compile_coverage_from: String::new(),
            build: None,
            executes: false,
        }
    }
}

/// A result a validation receipt established off this run.
#[derive(Clone, Debug)]
struct ReusedResult {
    origin: Origin,
    /// `false` when the receipt recorded a complete failure for the cell. A
    /// complete failed local result stays a failure (spec section 3.5).
    passed: bool,
    /// The receipt's recorded counts, or `None` for an acceptance that carried
    /// none (a version-1 receipt), alongside its `duration_s` sibling.
    counts: Option<Counts>,
    /// The receipt's recorded duration, or `None` for an acceptance that
    /// carried no measurement (a version-1 receipt).
    duration_s: Option<f64>,
    failed_tests: Vec<String>,
    evidence: Evidence,
}

/// Cross the resolved package policy with the run's affected scope to derive
/// every cell that should have produced evidence.
///
/// ## Notes
///
/// An L2 or browser tier is expected on **every** environment, not only the
/// ones that can host it. Omitting the unhostable ones would make them vanish
/// from the grid, which is the failure mode `POLICY GAP` exists to prevent.
/// L2 is hostable where ANY declared backend is (each backend is looked up as
/// its own capability, so `kitty`/`apple-terminal` get an environment axis
/// rather than the tier hardcoding `tmux`); a gap arises only when no
/// declared backend can be hosted, governed by that backend's own capability
/// record.
/// The visible, governed `NOT SCHEDULED` cells of a `gates = false` package —
/// never a pass, never a silent absence.
///
/// ## Notes
///
/// A policy whose exclusion block is absent still renders (backstop):
/// the planner's validation is supposed to reject that shape, and the
/// rollup must not let a config-side regression vanish a package from the grid.
/// The resolved plan gives a non-gating package no cells at all, so this stays
/// keyed off the package policy document under both input paths.
fn exclusion_cells(policy: &PackagePolicy, environments: &[Environment]) -> Vec<ExpectedCell> {
    let exclusion = policy.exclusion.clone().unwrap_or_else(|| Exclusion {
        exclusion_class: "ungoverned".to_owned(),
        owner: "unassigned".to_owned(),
        reason: "`gates = false` without exclusion metadata; the scope \
                 job's validation is supposed to reject this"
            .to_owned(),
        expiry: None,
    });
    environments
        .iter()
        .map(|environment| ExpectedCell {
            exclusion: Some(exclusion.clone()),
            ..ExpectedCell::new(
                CellKey {
                    package: policy.package.clone(),
                    environment: environment.name.clone(),
                    tier: Tier::L1,
                },
                policy.area.clone(),
            )
        })
        .collect()
}

fn expected_cells(
    policies: &[PackagePolicy],
    scope: &BTreeSet<String>,
    environments: &[Environment],
) -> Vec<ExpectedCell> {
    let mut expected = Vec::new();

    for policy in policies {
        if !scope.contains(&policy.package) {
            continue;
        }

        if !policy.gates {
            expected.extend(exclusion_cells(policy, environments));
            continue;
        }

        for environment in environments {
            for tier in &policy.tiers {
                let (backends, gap) = match tier {
                    Tier::L2 => {
                        let gap = if policy
                            .l2_backends
                            .iter()
                            .any(|backend| environment.capable(backend))
                        {
                            None
                        } else {
                            Some(
                                match policy
                                    .l2_backends
                                    .iter()
                                    .find_map(|backend| environment.gap_for(backend))
                                {
                                    Some(governed) => GapStatus::Governed(governed),
                                    None => GapStatus::Ungoverned,
                                },
                            )
                        };
                        (policy.l2_backends.clone(), gap)
                    }
                    Tier::Browser => {
                        // Same rule as L2: an environment that cannot host the
                        // tier renders an explicit POLICY GAP (governed by the
                        // `headless_browser` capability record), never a cell
                        // that silently disappeared from the grid.
                        let gap = if environment.capable("headless_browser") {
                            None
                        } else {
                            Some(match environment.gap_for("headless_browser") {
                                Some(governed) => GapStatus::Governed(governed),
                                None => GapStatus::Ungoverned,
                            })
                        };
                        (Vec::new(), gap)
                    }
                    _ => (Vec::new(), None),
                };
                let companion_suites = if *tier == Tier::L1
                    && !policy.companion_suites.is_empty()
                    && environment.capable("node_pnpm")
                {
                    policy.companion_suites.clone()
                } else {
                    Vec::new()
                };
                expected.push(ExpectedCell {
                    backends,
                    gap,
                    companion_suites,
                    ..ExpectedCell::new(
                        CellKey {
                            package: policy.package.clone(),
                            environment: environment.name.clone(),
                            tier: tier.clone(),
                        },
                        policy.area.clone(),
                    )
                });
            }
        }
    }

    expected.sort_by(|left, right| left.key.cmp(&right.key));
    expected
}

// ---------------------------------------------------------------------------
// Policy: the canonical resolved execution plan
// ---------------------------------------------------------------------------

/// The resolved execution plan (`ci-planner select --plan-out`).
///
/// ## Notes
///
/// The planner already crossed the package policy with the capability table and
/// with the verified evidence, so reading the plan is a *translation*, not a
/// second calculation: this file derives no expectation the plan does not state.
/// That is what spec section 3.1 requires — evidence accepted for scheduling
/// must satisfy the corresponding result cell, and a reporting path that
/// recomputes the expectation can disagree with the scheduler, which is exactly
/// how PR #76 filed seven passing cells as `MISSING`.
///
/// Only the fields this tool consumes are declared; the planner owns the rest.
/// `plan_fields_match_the_frozen_contract` pins these names against
/// `.github/ci/schemas/contract.json` so a rename cannot land silently.
#[derive(Clone, Debug, Deserialize)]
struct ResolvedPlan {
    schema_version: u32,
    /// The one revision this run tests. A completion record must name it.
    #[serde(default)]
    head: String,
    cells: Vec<PlanCell>,
    packages: Vec<PlanPackage>,
    /// What changed, classified once by the planner. Read by `summarize` only;
    /// defaulted so the `rollup` path still accepts a plan written before
    /// schema 3.
    #[serde(default)]
    change_inventory: ChangeInventory,
    /// Packages whose own source changed, as opposed to packages the plan
    /// selected.
    #[serde(default)]
    source_packages: Vec<String>,
    /// Direct reverse Cargo dependents of `source_packages` the plan reported
    /// and did not select. They have no cell, so this is the only place the
    /// report can name them.
    #[serde(default)]
    reverse_dependencies: Vec<String>,
    /// Where each scheduled environment's comparison anchor is and why; present
    /// on a nightly only. Read by `summarize` alone.
    #[serde(default)]
    coverage_anchors: Vec<CoverageAnchor>,
    /// The environments this event dispatches work to. Read by `summarize`
    /// alone, to say which reporting environment the run blocks on.
    #[serde(default)]
    environments: Vec<PlanEnvironmentName>,
    /// Version 11 only: [`load_plan`] requires both arrays there and refuses
    /// them in a version 10 plan, so the default is only ever a version 10
    /// plan's absence. Read by `summarize`'s evidence coverage section.
    #[serde(default)]
    reporting_environments: Vec<PlanEnvironmentName>,
    #[serde(default)]
    reporting_requirements: Vec<ReportingRequirement>,
    /// The work the planner narrowed or left out for this change. An omitted
    /// tier has no cell, so this is the only place a report can name it.
    /// Required from version 14 by the planner's own validators; defaulted
    /// here for an earlier plan, which narrows nothing this way.
    #[serde(default)]
    reductions: Vec<Reduction>,
}

/// One `{package, environment, gate}` that runs less than its whole tier.
#[derive(Clone, Debug, Deserialize)]
struct Reduction {
    package: String,
    environment: String,
    gate: String,
    state: ReductionState,
    reasons: Vec<String>,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "lowercase")]
enum ReductionState {
    /// The plan's cell carries a `test_filter`.
    Filtered,
    /// The plan carries no Cargo work for it, and usually no cell at all.
    Omitted,
}

#[derive(Clone, Debug, Deserialize)]
struct PlanEnvironmentName {
    name: String,
}

/// One `{package, environment, gate}` a reporting plan requires evidence for.
#[derive(Clone, Debug, Deserialize)]
struct ReportingRequirement {
    package: String,
    environment: String,
    gate: String,
}

/// One environment's comparison anchor, as `summarize` reports it. The planner
/// owns the shape (`COVERAGE_ANCHOR_FIELDS`); only the fields shown are read.
#[derive(Clone, Debug, Deserialize)]
struct CoverageAnchor {
    environment: String,
    mode: String,
    reason: String,
    /// A full Git object ID, or null for a full-scope fallback.
    #[serde(default)]
    anchor: Option<String>,
    #[serde(default)]
    policy_delta: Vec<serde_json::Value>,
    #[serde(default)]
    inherited_cells: Vec<serde_json::Value>,
    #[serde(default)]
    reopened_cells: Vec<serde_json::Value>,
}

/// A package the plan selected. The area also travels on every cell; a `gates = false` package's governance stays in the policy
/// document, which is the only place that carries its owner and expiry.
#[derive(Clone, Debug, Deserialize)]
struct PlanPackage {
    package: String,
    /// Read only to place a tier the plan left out, which has no cell.
    #[serde(default)]
    area: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
struct PlanCell {
    package: String,
    area: String,
    environment: String,
    /// `lint`, `check`, `L1`, `L2`, or `browser`.
    gate: String,
    /// `execute`, `reuse`, or `omit`.
    execution: String,
    origin: Origin,
    /// `pending`, `reused`, `accepted-gap`, `prohibited`, or `known-failure`.
    state: String,
    #[serde(default)]
    target_kinds: Vec<String>,
    #[serde(default)]
    compile_coverage_from: String,
    /// The planned build key this cell executes. Present exactly on an
    /// executing L1, L2, or browser cell of a producer whose consumers read an
    /// archive.
    #[serde(default)]
    build: Option<String>,
    #[serde(default)]
    evidence: Option<PlanEvidence>,
    /// What satisfied an executing lint cell's Clippy, leaving it only
    /// companion suites to run.
    #[serde(default, deserialize_with = "present")]
    clippy_evidence: Option<PlanEvidence>,
    #[serde(default)]
    failure_reason: Option<String>,
    /// The verifier's typed disposition (`schema.py::blocking_evidence_problems`).
    /// Absent on every cell planned before the field existed, which is the
    /// only meaning `default` supplies: a present `null` is refused.
    #[serde(default, deserialize_with = "present")]
    blocking_evidence: Option<PlanBlockingEvidence>,
    /// The filterset narrowing an L1, L2, or browser cell to the tests this
    /// change affects. Absent means the whole tier; a present `null` is
    /// refused.
    #[serde(default, deserialize_with = "present")]
    test_filter: Option<String>,
    /// Why the cell is narrowed. Absent on a filter written before the field
    /// existed, which is always [`FilterKind::TestInput`].
    #[serde(default, deserialize_with = "present")]
    filter_kind: Option<FilterKind>,
    /// The decision `test_filter` was derived from, one entry per test binary,
    /// test, or test family. Absent on a filter from an earlier plan.
    #[serde(default, deserialize_with = "present")]
    selectors: Option<Vec<PlanSelector>>,
    /// Why the plan carries the cell. The only reason stated for one narrowed
    /// to the readers of a changed file: `reductions` lists ordinary cells.
    #[serde(default, deserialize_with = "present")]
    selection_reason: Option<String>,
    #[serde(default)]
    gap: Option<PlanGap>,
    #[serde(default)]
    prohibition: Option<PlanProhibition>,
    /// The companion suites the plan attached to THIS cell. The planner owns
    /// the registry that decides which cell each suite belongs to (R7), so
    /// reading the names here is a translation rather than a second answer.
    #[serde(default)]
    companions: Vec<PlanCompanion>,
    /// The plan's mark that this cell's required work is its companion suites
    /// rather than the package's own gate command — the shape a companion the
    /// change selected creates when the package itself was not selected. Its
    /// producer deliberately skips clippy, so a missing companion result
    /// leaves the cell with NO evidence rather than with an uncovered
    /// companion, which is the distinction the diagnostic has to draw.
    #[serde(default)]
    companions_only: bool,
}

impl PlanCell {
    /// Whose recorded lint satisfied this cell's Clippy, when that is not
    /// plain reuse of the cell's own result: another environment's lint, or
    /// one that left the cell companion suites to run.
    fn lint_credit(&self) -> Option<String> {
        let (record, rest) = match (&self.clippy_evidence, &self.evidence) {
            (Some(record), _) => (record, "; only the cell's checks ran in CI"),
            (None, Some(record)) if record.supplied_by.is_some() => (record, ""),
            _ => return None,
        };
        let environment = record.supplied_by.as_deref().unwrap_or(&self.environment);
        let origin = record.origin.unwrap_or(self.origin);
        Some(format!("lint satisfied by {environment} ({origin}){rest}"))
    }
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "kebab-case")]
enum FilterKind {
    #[default]
    TestInput,
    TestCode,
}

impl FilterKind {
    fn describe(self) -> &'static str {
        match self {
            Self::TestInput => "`test-input`: only the tests that read a changed file",
            Self::TestCode => "`test-code`: only the tests that use changed test code",
        }
    }
}

/// The tests of one test binary a narrowed cell runs.
#[derive(Clone, Debug, Deserialize)]
struct PlanSelector {
    binary_id: String,
    #[serde(rename = "match")]
    matcher: SelectorMatch,
    /// Present unless the whole binary is selected.
    #[serde(default, deserialize_with = "present")]
    test: Option<String>,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "lowercase")]
enum SelectorMatch {
    Binary,
    Exact,
    Family,
}

impl PlanSelector {
    fn describe(&self) -> String {
        let binary = code_span(&self.binary_id);
        let test = code_span(self.test.as_deref().unwrap_or_default());
        match self.matcher {
            SelectorMatch::Binary => format!("every test in {binary}"),
            SelectorMatch::Exact => format!("{binary} {test}"),
            SelectorMatch::Family => format!("{binary} {test} and its cases"),
        }
    }
}

/// The named tests a table cell lists before the rest become a count: a
/// selection may hold hundreds, and a step summary has a size limit.
const LISTED_SELECTORS: usize = 10;

/// `selectors` as one table cell. A count of the ones left out names `file`,
/// which holds them all.
fn listed_selectors(selectors: &[PlanSelector], file: &str) -> String {
    let mut listed: Vec<String> = selectors.iter().take(LISTED_SELECTORS).map(PlanSelector::describe).collect();
    if selectors.len() > LISTED_SELECTORS {
        listed.push(format!("and {} more in `{file}`", selectors.len() - LISTED_SELECTORS));
    }
    cell_text(&listed.join("<br>"))
}

/// Deserialize a field that may be absent but, when present, is never `null`.
/// Paired with `#[serde(default)]`, which alone supplies `None`.
fn present<'de, D, T>(deserializer: D) -> std::result::Result<Option<T>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    T::deserialize(deserializer).map(Some)
}

/// What a blocking disposition says about its cell.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "lowercase")]
enum BlockingKind {
    /// A qualifying failure no pass supersedes: the cell is an omitted
    /// `known-failure`.
    Failure,
    /// Passing and failing results nothing orders: the cell still executes.
    Conflict,
}

/// A plan cell's `blocking_evidence`. Closed, like the Python validator.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct PlanBlockingEvidence {
    kind: BlockingKind,
    reason: String,
    /// Nonempty and unique, in the verifier's survivor order.
    references: Vec<PlanReference>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct PlanReference {
    identifier: String,
    /// The locator an accepted entry would cite for the same observation.
    source: String,
}

/// One companion suite as the plan attached it to a cell. Only the name and
/// whether it is a maintenance attachment are read: the recipe, environment,
/// and cases are the producer's instructions, and the rollup judges results
/// rather than issuing them.
#[derive(Clone, Debug, Deserialize)]
struct PlanCompanion {
    name: String,
    /// Present exactly on a maintenance attachment, whose case results the
    /// producer stages beside its reports. A present `null` is refused.
    #[serde(default, deserialize_with = "present")]
    maintenance: Option<serde_json::Value>,
}

/// A plan cell's accepted evidence.
///
/// Two shapes reach this field. A per-cell acceptance carries the whole receipt
/// cell (outcome, counts, duration, report) plus the note it came from; the
/// transitional whole-environment acceptance carries only an origin and a ref
/// string. Every measurement is therefore optional, and an acceptance with no
/// recorded outcome is a version-1 receipt — pass-only by contract (spec
/// section 3.6), rendered with its measurements marked unrecorded.
#[derive(Clone, Debug, Deserialize)]
struct PlanEvidence {
    #[serde(default)]
    origin: Option<Origin>,
    #[serde(default)]
    outcome: Option<String>,
    #[serde(default)]
    counts: Option<Counts>,
    #[serde(default)]
    duration_s: Option<f64>,
    #[serde(default)]
    measurements: Option<String>,
    #[serde(default)]
    failed_tests: Vec<String>,
    #[serde(default)]
    report: Option<String>,
    #[serde(default)]
    evidence: Option<EvidenceLink>,
    /// The environment a credited lint ran on, when it is not the cell's.
    #[serde(default, deserialize_with = "present")]
    supplied_by: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(untagged)]
enum EvidenceLink {
    /// The whole-environment shape: just the notes ref.
    Reference(String),
    Detail {
        #[serde(default, rename = "ref")]
        reference: String,
        #[serde(default)]
        commit: String,
        #[serde(default)]
        host: Option<ReceiptHost>,
        #[serde(default)]
        revision: String,
    },
}

#[derive(Clone, Debug, Deserialize)]
struct ReceiptHost {
    #[serde(default)]
    os: String,
    #[serde(default)]
    kernel: String,
    #[serde(default)]
    report_dir: String,
}

#[derive(Clone, Debug, Deserialize)]
struct PlanGap {
    #[serde(default)]
    capability: String,
    governed: bool,
    #[serde(default)]
    policy: String,
    #[serde(default)]
    owner: String,
    #[serde(default)]
    reason: String,
    #[serde(default)]
    expiry: String,
    #[serde(default)]
    closes: String,
}

#[derive(Clone, Debug, Deserialize)]
struct PlanProhibition {
    #[serde(default)]
    owner: String,
    #[serde(default)]
    reason: String,
    #[serde(default)]
    expiry: String,
}

impl PlanEvidence {
    fn link(&self) -> Evidence {
        match &self.evidence {
            Some(EvidenceLink::Reference(reference)) => Evidence {
                reference: reference.clone(),
                measurements: self.measurements.clone().unwrap_or_default(),
                report: self.report.clone().unwrap_or_default(),
                ..Evidence::default()
            },
            Some(EvidenceLink::Detail {
                reference,
                commit,
                host,
                revision,
            }) => Evidence {
                reference: reference.clone(),
                revision: revision.clone(),
                commit: commit.clone(),
                host: host
                    .as_ref()
                    .map(|host| {
                        let kernel = if host.kernel.is_empty() {
                            String::new()
                        } else {
                            format!(" {}", host.kernel)
                        };
                        format!("{}{kernel}", host.os).trim().to_owned()
                    })
                    .unwrap_or_default(),
                measurements: self.measurements.clone().unwrap_or_default(),
                report: host
                    .as_ref()
                    .map(|host| host.report_dir.clone())
                    .filter(|dir| !dir.is_empty())
                    .or_else(|| self.report.clone())
                    .unwrap_or_default(),
            },
            None => Evidence {
                measurements: self.measurements.clone().unwrap_or_default(),
                report: self.report.clone().unwrap_or_default(),
                ..Evidence::default()
            },
        }
    }
}

/// Refuse a reused cell whose proof could be mistaken for this run's own work.
///
/// ## Notes
///
/// A reused cell owes no completion record, so the plan's evidence is the only
/// thing standing behind it. Defaulting an absent or contradictory record to a
/// pass would let a cell nothing proved read green, and a reused cell carrying
/// the `ci` origin would read as executed in this run. The producers' verifier
/// decides whether a receipt qualifies; this only refuses a record that is not
/// shaped like one it accepted.
fn check_reused_proof(cell: &PlanCell) -> Result<()> {
    let name = format!("{}/{}/{}", cell.package, cell.environment, cell.gate);
    let Some(evidence) = &cell.evidence else {
        bail!("reused cell {name} carries no evidence record; nothing proves it");
    };
    if !matches!(cell.state.as_str(), "reused" | "known-failure") || !cell.origin.is_reused() {
        bail!(
            "reused cell {name} is in state `{}` with origin `{}`; a reused result is \
             `reused` and produced off this run",
            cell.state,
            cell.origin
        );
    }
    if let Some(origin) = evidence.origin.filter(|origin| !origin.is_reused()) {
        bail!("reused cell {name} cites evidence of origin `{origin}`, which was not produced off this run");
    }
    match evidence.outcome.as_deref() {
        None | Some("fail") => {}
        Some("pass") => {
            if evidence.counts.is_some_and(|counts| counts.bad() > 0) {
                bail!("reused cell {name} records a `pass` outcome with failing counts");
            }
        }
        Some(other) => bail!("reused cell {name} records outcome `{other}`, not `pass` or `fail`"),
    }
    Ok(())
}

/// Refuse a `blocking_evidence` its cell cannot carry.
///
/// The planner's validator (`schema.py::_cell_consistency`) already enforces
/// these; a plan reaching the rollup unvalidated must not turn a disposition
/// with no reference behind it into a FAIL that cites nothing, or let a
/// failure ride on a cell that also executes.
fn check_blocking_evidence(cell: &PlanCell, blocking: &PlanBlockingEvidence) -> Result<()> {
    let name = format!("{}/{}/{}", cell.package, cell.environment, cell.gate);
    if blocking.reason.trim().is_empty() {
        bail!("cell {name} blocking_evidence has an empty reason");
    }
    if blocking.references.is_empty() {
        bail!("cell {name} blocking_evidence cites no reference");
    }
    let mut seen = BTreeSet::new();
    for reference in &blocking.references {
        if reference.identifier.trim().is_empty() || reference.source.trim().is_empty() {
            bail!("cell {name} blocking_evidence has a reference with an empty identifier or source");
        }
        if !seen.insert((&reference.identifier, &reference.source)) {
            bail!("cell {name} blocking_evidence repeats reference {}", reference.identifier);
        }
    }
    match blocking.kind {
        BlockingKind::Failure => {
            if cell.state != "known-failure" || cell.execution != "omit" || !cell.origin.is_reused() {
                bail!(
                    "cell {name} carries failure blocking_evidence but is `{}`/`{}` with origin `{}`; \
                     a failure omits an off-run known-failure cell",
                    cell.state,
                    cell.execution,
                    cell.origin
                );
            }
            if cell.evidence.is_some() {
                bail!("known failure {name} carries both evidence and blocking_evidence");
            }
            if cell.failure_reason.as_deref() != Some(blocking.reason.as_str()) {
                bail!("known failure {name} failure_reason does not match its blocking_evidence reason");
            }
        }
        BlockingKind::Conflict => {
            if cell.execution != "execute" {
                bail!("cell {name} carries conflict blocking_evidence but does not execute");
            }
        }
    }
    Ok(())
}

/// The off-run result a `blocking_evidence` failure stands for: a FAIL citing
/// the verifier's first reference, with no measurement and no producer.
fn typed_known_failure(cell: &PlanCell, blocking: &PlanBlockingEvidence) -> ReusedResult {
    ReusedResult {
        origin: cell.origin,
        passed: false,
        counts: None,
        duration_s: None,
        failed_tests: Vec::new(),
        evidence: Evidence {
            reference: blocking.references[0].source.clone(),
            measurements: blocking.reason.clone(),
            ..Evidence::default()
        },
    }
}

/// Read a resolved plan strictly: one JSON value with no duplicate key, then
/// its generation, then its reporting arrays, then the fields declared on
/// [`ResolvedPlan`]. `rollup` and `summarize` both read through here.
///
/// The generation is probed before anything else is interpreted, for the same
/// reason [`parse_rollup`] probes first: a plan from another generation can
/// carry fields of another shape (version 8 and 9 still carry the retired
/// `archive_guard`), and its actual problem is its generation, not the first
/// serde error its shape happens to produce. Only an exact integer generation
/// is read; `9.0`, `"9"`, and `true` are refused like an unknown number.
///
/// ## Errors
///
/// Every refusal names `path` and, where there is one, the field.
fn load_plan(path: &Path) -> Result<ResolvedPlan> {
    let bytes = fs::read(path).with_context(|| format!("failed to read {}", path.display()))?;
    let refuse = |location: &str, problem: &str| {
        let at = if location.is_empty() { String::new() } else { format!(" {location}") };
        anyhow!("invalid resolved plan {}:{at} {problem}", path.display())
    };
    let value = strict_json::load(&bytes).map_err(|located| refuse(&located.location, &located.problem))?;
    let version = match value.get("schema_version") {
        None => return Err(refuse("schema_version", "is required")),
        Some(found) => match found
            .as_u64()
            .filter(|_| found.is_u64())
            .and_then(|version| READABLE_PLAN_SCHEMA_VERSIONS.into_iter().find(|known| u64::from(*known) == version))
        {
            Some(version) => version,
            None => {
                return Err(refuse(
                    "schema_version",
                    &format!(
                        "is {found}, not the {} this tool reads; regenerate it with \
                         ci-planner select --resolved-plan",
                        readable_plan_versions()
                    ),
                ));
            }
        },
    };
    let reporting = reports(version);
    // The reporting generation a message names: the one paired with this
    // plan's.
    let partner = if reporting {
        version
    } else {
        match version {
            EARLIER_PLAN_SCHEMA_VERSION => EARLIER_REPORTING_PLAN_SCHEMA_VERSION,
            PREDECESSOR_PLAN_SCHEMA_VERSION => PREDECESSOR_REPORTING_PLAN_SCHEMA_VERSION,
            _ => REPORTING_PLAN_SCHEMA_VERSION,
        }
    };
    for name in REPORTING_PLAN_FIELDS {
        match (reporting, value.get(name)) {
            (true, Some(serde_json::Value::Array(_))) | (false, None) => {}
            (true, _) => {
                return Err(refuse(name, &format!("must be a list in a version {partner} plan")));
            }
            (false, Some(_)) => {
                return Err(refuse(name, &format!("is defined only in a version {partner} plan")));
            }
        }
    }
    serde_json::from_value::<ResolvedPlan>(value)
        .with_context(|| format!("invalid resolved plan {}", path.display()))
}

/// Turn the plan's cells into the expectations the rollup classifies against.
///
/// ## Errors
///
/// A plan from another schema generation is refused rather than partially
/// interpreted: an unknown vocabulary would silently reclassify cells.
fn plan_expected_cells(plan: &ResolvedPlan) -> Result<Vec<ExpectedCell>> {
    if !READABLE_PLAN_SCHEMA_VERSIONS.contains(&plan.schema_version) {
        bail!(
            "resolved plan schema_version {} is not the {} this tool reads; regenerate it with \
             ci-planner select --resolved-plan",
            plan.schema_version,
            readable_plan_versions()
        );
    }

    let mut expected = Vec::new();
    for cell in &plan.cells {
        let key = CellKey {
            package: cell.package.clone(),
            environment: cell.environment.clone(),
            tier: Tier::parse(&cell.gate),
        };
        let mut expectation = ExpectedCell::new(key, cell.area.clone());
        expectation.target_kinds = cell.target_kinds.clone();
        expectation.compile_coverage_from = cell.compile_coverage_from.clone();
        // Only an EXECUTING cell consumes a build. A reused cell keeps its
        // reference pruned by the overlay, and a governed omission never had
        // one; reading it here regardless would let a failed owner block a cell
        // that was never going to run.
        if cell.execution == "execute" {
            expectation.build = cell.build.clone();
            expectation.executes = true;
        }
        expectation.companion_suites = cell
            .companions
            .iter()
            .map(|companion| companion.name.clone())
            .collect();
        expectation.maintenance_suites = cell
            .companions
            .iter()
            .filter(|companion| companion.maintenance.is_some())
            .map(|companion| companion.name.clone())
            .collect();
        expectation.companions_only = cell.companions_only;
        expectation.lint_credit = cell.lint_credit();
        if !expectation.maintenance_suites.is_empty() {
            expectation.companion_report = Some(format!(
                "companions/{}/{}/{COMPANION_REPORT_FILE}",
                cell.gate, cell.package
            ));
        }

        if let Some(gap) = &cell.gap {
            let declared = DeclaredGap {
                owner: gap.owner.clone(),
                reason: gap.reason.clone(),
                expiry: gap.expiry.clone(),
                capability: gap.capability.clone(),
                policy: gap.policy.clone(),
                closes: gap.closes.clone(),
            };
            // A gap the plan did not govern is never accepted here either. The
            // `accepted-gap` state without a governed record is treated as
            // ungoverned rather than trusted: acceptance that cannot name an
            // owner and an expiry is a permanent exclusion wearing a temporary
            // label.
            if gap.governed {
                expectation.gap = Some(GapStatus::Governed(declared));
                expectation.accepted_gap = cell.state == "accepted-gap";
            } else {
                expectation.gap = Some(GapStatus::Ungoverned);
            }
        } else if cell.state == "accepted-gap" {
            expectation.gap = Some(GapStatus::Ungoverned);
        }

        if let Some(prohibition) = &cell.prohibition {
            expectation.prohibition = Some(format!(
                "a recorded execution constraint forbids {}: {} (owner {}{})",
                cell.environment,
                prohibition.reason,
                if prohibition.owner.is_empty() {
                    "unassigned"
                } else {
                    prohibition.owner.as_str()
                },
                if prohibition.expiry.is_empty() {
                    String::new()
                } else {
                    format!(", expires {}", prohibition.expiry)
                }
            ));
        }

        if let Some(blocking) = &cell.blocking_evidence {
            check_blocking_evidence(cell, blocking)?;
            match blocking.kind {
                BlockingKind::Failure => expectation.reused = Some(typed_known_failure(cell, blocking)),
                BlockingKind::Conflict => {
                    expectation.blocking_context = Some(format!(
                        "executes despite blocking evidence: {} ({})",
                        blocking.reason, blocking.references[0].source
                    ));
                }
            }
        } else if cell.state == "known-failure" && (cell.execution != "omit"
            || cell.evidence.as_ref().and_then(|evidence| evidence.outcome.as_deref()) != Some("fail")
            || cell.failure_reason.as_deref().is_none_or(str::is_empty))
        {
            bail!("known failure {}/{}/{} needs a failure reason and proof and must omit execution",
                cell.package, cell.environment, cell.gate);
        }
        if expectation.reused.is_none() && (cell.execution == "reuse" || cell.state == "known-failure") {
            check_reused_proof(cell)?;
            let evidence = cell.evidence.as_ref();
            let counts = evidence.and_then(|record| record.counts);
            let mut link = evidence.map(PlanEvidence::link).unwrap_or_default();
            if link.measurements.is_empty() {
                // The counts decide, not the outcome. A version-1 acceptance
                // carries an outcome by contract — it is pass-only — and no
                // counts at all, so keying on the outcome rendered its absent
                // cardinality as `0 test(s), 0 failed`, which AC13 forbids.
                // `RECEIPT_CELL_FIELDS` requires counts of every later receipt,
                // so absent counts are exactly the version-1 shape.
                link.measurements = match counts {
                    Some(counts) => format!(
                        "{} test(s), {} failed, {}s",
                        counts.total,
                        counts.bad(),
                        evidence.and_then(|record| record.duration_s).unwrap_or(0.0) as u64
                    ),
                    // Spec section 3.6's verbatim text for a version-1 receipt.
                    None => "not recorded (v1 receipt)".to_owned(),
                };
            }
            if link.reference.is_empty() {
                link.reference = format!("refs/notes/ci-local/{}", cell.environment);
            }
            if let Some(reason) = &cell.failure_reason {
                link.measurements = reason.clone();
            }
            expectation.reused = Some(ReusedResult {
                origin: evidence
                    .and_then(|record| record.origin)
                    .unwrap_or(cell.origin),
                passed: evidence.and_then(|record| record.outcome.as_deref()) != Some("fail"),
                counts,
                duration_s: evidence
                    .and_then(|record| record.duration_s)
                    .map(|duration| duration.max(0.0)),
                failed_tests: evidence
                    .map(|record| record.failed_tests.clone())
                    .unwrap_or_default(),
                evidence: link,
            });
        }

        expected.push(expectation);
    }

    expected.sort_by(|left, right| left.key.cmp(&right.key));
    Ok(expected)
}


// ---------------------------------------------------------------------------
// JUnit parsing
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Default, Eq, PartialEq)]
struct JunitReport {
    counts: Counts,
    failed_tests: Vec<String>,
    skipped_tests: Vec<String>,
    passed_tests: Vec<String>,
}

/// Parse a nextest JUnit document into per-test identities.
///
/// Counts are derived from the `<testcase>` elements actually present, not from
/// the `<testsuite>` summary attributes: the identities are what the
/// exact-identity skip diff needs, and a document whose attributes disagree
/// with its contents should be believed on its contents.
///
/// ## Errors
///
/// Returns an error for malformed or truncated XML. A truncated document is a
/// hard error rather than a partial result — silently accepting the prefix of a
/// report would let a killed job look like a small passing one.
fn parse_junit(xml: &str) -> Result<JunitReport> {
    let mut reader = Reader::from_str(xml);
    let mut report = JunitReport::default();
    let mut buf = Vec::new();
    // Depth-tracked so `<failure>` inside `<system-out>` text cannot be
    // mistaken for a real failure element.
    let mut suite_name = String::new();
    let mut open_case: Option<OpenCase> = None;
    let mut depth: usize = 0;
    let mut saw_root = false;

    loop {
        let event = match reader.read_event_into(&mut buf) {
            Ok(event) => event,
            Err(err) => {
                let position = reader.buffer_position();
                bail!("malformed JUnit XML at byte {position}: {err}");
            }
        };

        match event {
            Event::Start(ref element) | Event::Empty(ref element) => {
                let empty = matches!(event, Event::Empty(_));
                let name = element.local_name();
                match name.as_ref() {
                    b"testsuites" => saw_root = true,
                    b"testsuite" => {
                        suite_name = attribute(element, b"name")?.unwrap_or_default();
                    }
                    b"testcase" => {
                        let case = attribute(element, b"name")?.unwrap_or_default();
                        let classname = attribute(element, b"classname")?.unwrap_or_default();
                        let owner = if suite_name.is_empty() {
                            classname
                        } else {
                            suite_name.clone()
                        };
                        let identity = if owner.is_empty() {
                            case
                        } else {
                            format!("{owner}::{case}")
                        };
                        let open = OpenCase {
                            identity,
                            outcome: CaseOutcome::Passed,
                        };
                        if empty {
                            record_case(&mut report, open);
                        } else {
                            open_case = Some(open);
                        }
                    }
                    b"failure" => mark(&mut open_case, CaseOutcome::Failed),
                    b"error" => mark(&mut open_case, CaseOutcome::Errored),
                    b"skipped" => mark(&mut open_case, CaseOutcome::Skipped),
                    _ => {}
                }
                if !empty {
                    depth += 1;
                }
            }
            Event::End(ref element) => {
                depth = depth.saturating_sub(1);
                if element.local_name().as_ref() == b"testcase" {
                    if let Some(case) = open_case.take() {
                        record_case(&mut report, case);
                    }
                }
            }
            Event::Eof => break,
            _ => {}
        }
        buf.clear();
    }

    if !saw_root {
        bail!("not a JUnit document: no <testsuites> element");
    }
    if depth != 0 {
        bail!("truncated JUnit XML: {depth} unclosed element(s)");
    }

    Ok(report)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum CaseOutcome {
    Passed,
    Failed,
    Errored,
    Skipped,
}

#[derive(Clone, Debug)]
struct OpenCase {
    identity: String,
    outcome: CaseOutcome,
}

fn mark(open_case: &mut Option<OpenCase>, outcome: CaseOutcome) {
    if let Some(case) = open_case.as_mut() {
        // A case carrying both <failure> and <error> keeps the first verdict.
        if case.outcome == CaseOutcome::Passed {
            case.outcome = outcome;
        }
    }
}

fn record_case(report: &mut JunitReport, case: OpenCase) {
    report.counts.total += 1;
    match case.outcome {
        CaseOutcome::Passed => {
            report.counts.passed += 1;
            report.passed_tests.push(case.identity);
        }
        CaseOutcome::Failed => {
            report.counts.failed += 1;
            report.failed_tests.push(case.identity);
        }
        CaseOutcome::Errored => {
            report.counts.errored += 1;
            report.failed_tests.push(case.identity);
        }
        CaseOutcome::Skipped => {
            report.counts.skipped += 1;
            report.skipped_tests.push(case.identity);
        }
    }
}

fn attribute(element: &quick_xml::events::BytesStart<'_>, key: &[u8]) -> Result<Option<String>> {
    for attr in element.attributes() {
        let attr = attr.context("malformed XML attribute")?;
        if attr.key.local_name().as_ref() == key {
            let value = attr.unescape_value().context("malformed XML attribute")?;
            return Ok(Some(value.into_owned()));
        }
    }
    Ok(None)
}

// ---------------------------------------------------------------------------
// Artifact walking
// ---------------------------------------------------------------------------

/// One downloaded CI artifact directory.
#[derive(Clone, Debug)]
struct ArtifactDir {
    name: String,
    path: PathBuf,
}

fn list_artifact_dirs(root: &Path) -> Result<Vec<ArtifactDir>> {
    let mut dirs = Vec::new();
    let entries = fs::read_dir(root)
        .with_context(|| format!("failed to read artifacts root {}", root.display()))?;

    for entry in entries {
        let entry = entry.context("failed to read artifacts root entry")?;
        if !entry.file_type().map(|kind| kind.is_dir()).unwrap_or(false) {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        dirs.push(ArtifactDir {
            name,
            path: entry.path(),
        });
    }

    dirs.sort_by(|left, right| left.name.cmp(&right.name));
    Ok(dirs)
}

/// Join a manifest's forward-slash-relative `xml` path onto a base directory
/// without ever constructing a `/`-joined literal, so the walker works on
/// Windows runners.
fn join_relative(base: &Path, relative: &str) -> PathBuf {
    let mut path = base.to_path_buf();
    for component in relative.split(['/', '\\']).filter(|part| !part.is_empty()) {
        if component == "." {
            continue;
        }
        path.push(component);
    }
    path
}

fn read_manifest(path: &Path) -> Result<Vec<ManifestRecord>> {
    let text = fs::read_to_string(path)
        .with_context(|| format!("failed to read manifest {}", path.display()))?;
    let mut records = Vec::new();

    for (index, line) in text.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let record: ManifestRecord = serde_json::from_str(line).with_context(|| {
            format!("malformed manifest record at {}:{}", path.display(), index + 1)
        })?;
        records.push(record);
    }

    Ok(records)
}

/// Turn one artifact directory into run records.
///
/// The manifest is the ONLY identity source. A staged report with no covering
/// manifest record has no trustworthy package/environment identity at all —
/// artifact-name parsing was retired with the area model — so it is dropped;
/// `_stage_junit` writes a record for every invocation, including one whose
/// report is absent.
fn records_from_artifact(dir: &ArtifactDir) -> Result<Vec<RunRecord>> {
    let manifest_path = dir.path.join("manifest.jsonl");
    let manifest = if manifest_path.is_file() {
        read_manifest(&manifest_path)?
    } else {
        Vec::new()
    };

    let mut records = Vec::new();

    for entry in &manifest {
        let relative = entry.xml.replace('\\', "/");
        let report_path = join_relative(&dir.path, &relative);

        let outcome = if entry.report_present {
            ReportOutcome::read(&report_path)
        } else {
            ReportOutcome::default()
        };

        // The producer writes "" rather than inventing a value; an empty
        // environment marks the record as local-dev evidence, which surfaces
        // as unscheduled rather than being guessed at.
        let environment = non_empty(&entry.environment).unwrap_or_default();
        let identity_degraded = entry.environment.trim().is_empty();

        records.push(RunRecord {
            package: entry.package.clone(),
            environment,
            tier: Tier::parse(&entry.tier),
            artifact: dir.name.clone(),
            degraded: identity_degraded,
            report_present: entry.report_present && outcome.parse_error.is_none(),
            exit_code: entry.exit_code,
            duration_s: entry.duration_s,
            counts: outcome.report.counts,
            failed_tests: outcome.report.failed_tests,
            skipped_tests: outcome.report.skipped_tests,
            parse_error: outcome.parse_error,
            passed_identities: outcome.report.passed_tests,
            report: entry.report_present.then_some(relative),
        });
    }

    Ok(records)
}

/// A staged report, or the reason it could not be read.
///
/// An unreadable report is never an empty passing one: `parse_error` propagates
/// to the cell and makes it `MISSING`.
#[derive(Debug, Default)]
struct ReportOutcome {
    report: JunitReport,
    parse_error: Option<String>,
}

impl ReportOutcome {
    fn read(path: &Path) -> Self {
        let outcome = fs::read_to_string(path)
            .with_context(|| format!("failed to read {}", path.display()))
            .and_then(|text| {
                parse_junit(&text).with_context(|| format!("failed to parse {}", path.display()))
            });
        match outcome {
            Ok(report) => Self {
                report,
                parse_error: None,
            },
            Err(err) => Self {
                report: JunitReport::default(),
                parse_error: Some(format!("{err:#}")),
            },
        }
    }
}

fn non_empty(value: &str) -> Option<String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_owned())
    }
}

/// Every build-record outcome this run published, by planned key.
///
/// A duplicate key is possible on a rerun, where the run-wide overlay can bring
/// both attempts' artifacts in. A failure wins: an owner leg that concluded
/// `failure` on either attempt did not deliver the archive the current attempt's
/// consumers were told to download, and the cell must say so rather than be
/// silently upgraded by a stale success.
fn read_build_statuses(root: &Path) -> Result<BTreeMap<String, BuildStatus>> {
    let mut statuses: BTreeMap<String, BuildStatus> = BTreeMap::new();
    for dir in list_artifact_dirs(root)? {
        if !dir.name.starts_with("build-status-") {
            continue;
        }
        let path = dir.path.join("build-status.json");
        if !path.is_file() {
            continue;
        }
        let text = fs::read_to_string(&path)
            .with_context(|| format!("failed to read {}", path.display()))?;
        let status: BuildStatus = serde_json::from_str(&text)
            .with_context(|| format!("malformed build status {}", path.display()))?;
        match statuses.get(&status.key) {
            Some(existing) if existing.result != "success" => {}
            _ => {
                statuses.insert(status.key.clone(), status);
            }
        }
    }
    Ok(statuses)
}

fn read_producer_statuses(root: &Path) -> Result<Vec<ProducerStatus>> {
    let mut statuses = Vec::new();
    for dir in list_artifact_dirs(root)? {
        if !dir.name.starts_with("status-") {
            continue;
        }
        let path = dir.path.join("status.json");
        if !path.is_file() {
            continue;
        }
        let text = fs::read_to_string(&path)
            .with_context(|| format!("failed to read {}", path.display()))?;
        let status: ProducerStatus = serde_json::from_str(&text)
            .with_context(|| format!("malformed producer status {}", path.display()))?;
        statuses.push(status);
    }
    Ok(statuses)
}

// ---------------------------------------------------------------------------
// Producer completion records
// ---------------------------------------------------------------------------

/// One downloaded `completion-*` artifact, parsed no further than JSON.
///
/// Held as a value rather than a typed record: a record that lacks a field or
/// comes from another generation is a finding about ITS cell, while a whole
/// audit that could not read its inputs is an infrastructure failure. Typed
/// deserialization would turn the first into the second.
#[derive(Clone, Debug)]
struct CompletionArtifact {
    artifact: String,
    document: serde_json::Value,
}

/// A completion artifact no executing cell owns — unplanned evidence.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct UnplannedCompletion {
    artifact: String,
    /// The package the record names, `""` when it names none.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    package: String,
}

/// Every `completion-*/completion.json` under the artifacts root. An artifact
/// directory with no record in it reads as `null`, which no cell accepts.
///
/// ## Errors
///
/// A record that is not JSON at all. An unreadable audit input is an
/// infrastructure failure (exit 1), never an invented test failure.
fn read_completion_records(root: &Path) -> Result<Vec<CompletionArtifact>> {
    let mut records = Vec::new();
    for dir in list_artifact_dirs(root)? {
        if !dir.name.starts_with("completion-") {
            continue;
        }
        let path = dir.path.join("completion.json");
        let document = if path.is_file() {
            let text = fs::read_to_string(&path)
                .with_context(|| format!("failed to read {}", path.display()))?;
            serde_json::from_str(&text)
                .with_context(|| format!("malformed completion record {}", path.display()))?
        } else {
            serde_json::Value::Null
        };
        records.push(CompletionArtifact {
            artifact: dir.name,
            document,
        });
    }
    Ok(records)
}

/// The artifact an executing cell's producer uploads its record as. Must spell
/// what `scripts/ci/cell_contract.py` derives as `completion_artifact`.
fn completion_artifact_name(key: &CellKey) -> String {
    format!("completion-{}-{}-{}", key.package, key.tier, key.environment)
}

/// A report path as both the manifest and the record spell it, so `./L1/x.xml`
/// and `L1\x.xml` compare equal to `L1/x.xml`.
fn normalized_report(path: &str) -> String {
    path.replace('\\', "/").trim_start_matches("./").to_owned()
}

/// What the plan requires of one executing cell's completion record.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Executing {
    /// The planned build key the cell consumes, when it consumes one.
    build: Option<String>,
    /// The staged case report the record must certify, on a cell with a
    /// maintenance attachment. See [`ExpectedCell::companion_report`].
    companion_report: Option<String>,
}

/// The planned case reports the cells' staging artifacts actually carry.
///
/// A cell's stage is uploaded as `junit-<package>-<gate>-<environment>/`, the
/// directory the companion runner writes `companions/<gate>/<package>/` into.
/// Only a report found there counts as uploaded.
fn staged_companion_reports(
    root: &Path,
    executing: &BTreeMap<CellKey, Executing>,
) -> BTreeMap<CellKey, String> {
    executing
        .iter()
        .filter_map(|(key, cell)| {
            let report = cell.companion_report.as_deref()?;
            let artifact = root.join(format!(
                "junit-{}-{}-{}",
                key.package, key.tier, key.environment
            ));
            join_relative(&artifact, report)
                .is_file()
                .then(|| (key.clone(), normalized_report(report)))
        })
        .collect()
}

/// Hold every executing cell's completion record against the plan and the
/// artifacts, and return the completion artifacts no executing cell owns.
///
/// `executing` maps each cell the plan executes to what its record must bind;
/// `companion_reports` names the staged case report each cell's artifacts
/// actually carry.
///
/// ## Notes
///
/// A record is found by the name its cell's contract derives and must then
/// NAME that cell, so a record uploaded under another cell's name is refused
/// rather than moved. Nothing here reads a skip, an expected identity, or a
/// count: the producer compared those before it wrote the record, and this
/// only asks whether the record exists, is bound to this run's plan, and is
/// supported by what was uploaded.
fn attach_completions(
    cells: &mut [Cell],
    executing: &BTreeMap<CellKey, Executing>,
    records: &[RunRecord],
    companion_reports: &BTreeMap<CellKey, String>,
    completions: &[CompletionArtifact],
    head: &str,
    run_id: Option<&str>,
) -> Vec<UnplannedCompletion> {
    let mut owned: BTreeSet<&str> = BTreeSet::new();
    for cell in cells.iter_mut() {
        let Some(planned) = executing.get(&cell.key) else {
            continue;
        };
        let name = completion_artifact_name(&cell.key);
        let found = completions.iter().find(|entry| entry.artifact == name);
        let mut staged: BTreeSet<String> = records
            .iter()
            .filter(|record| record.cell_key() == cell.key)
            .filter_map(|record| record.report.as_deref().map(normalized_report))
            .collect();
        staged.extend(companion_reports.get(&cell.key).cloned());
        cell.completion = Some(match found {
            Some(found) => {
                owned.insert(found.artifact.as_str());
                check_completion(&cell.key, planned, found, &staged, head, run_id)
            }
            None => Completion {
                problems: vec![format!(
                    "no completion record: nothing uploaded `{name}`, so nothing \
                     certifies that this cell ran every test its listing expected"
                )],
                ..Completion::default()
            },
        });
    }

    completions
        .iter()
        .filter(|entry| !owned.contains(entry.artifact.as_str()))
        .map(|entry| UnplannedCompletion {
            artifact: entry.artifact.clone(),
            package: entry
                .document
                .get("package")
                .and_then(serde_json::Value::as_str)
                .unwrap_or_default()
                .to_owned(),
        })
        .collect()
}

/// Every reason one completion record fails to certify its cell.
fn check_completion(
    key: &CellKey,
    planned: &Executing,
    found: &CompletionArtifact,
    staged: &BTreeSet<String>,
    head: &str,
    run_id: Option<&str>,
) -> Completion {
    use serde_json::Value;

    let document = &found.document;
    let mut completion = Completion {
        artifact: found.artifact.clone(),
        ..Completion::default()
    };
    let problems = &mut completion.problems;

    let Some(fields) = document.as_object() else {
        problems.push(format!(
            "the completion record in `{}` is not a JSON object",
            found.artifact
        ));
        return completion;
    };
    let version = fields.get("schema_version").and_then(Value::as_u64);
    if version != Some(COMPLETION_RECORD_SCHEMA_VERSION) {
        problems.push(format!(
            "the completion record is schema_version {}, and this audit reads \
             {COMPLETION_RECORD_SCHEMA_VERSION}; a record it cannot interpret proves nothing",
            fields
                .get("schema_version")
                .map_or_else(|| "absent".to_owned(), Value::to_string)
        ));
        return completion;
    }
    for field in [
        "package", "environment", "gate", "complete", "head", "run", "attempt", "reports",
    ] {
        if !fields.contains_key(field) {
            problems.push(format!("the completion record lacks `{field}`"));
        }
    }

    let text = |field: &str| fields.get(field).and_then(Value::as_str);
    let names_this_cell = text("package") == Some(key.package.as_str())
        && text("environment") == Some(key.environment.as_str())
        && text("gate").map(Tier::parse).as_ref() == Some(&key.tier);
    if !names_this_cell {
        problems.push(format!(
            "the completion record names {}/{}/{}, not this cell",
            text("package").unwrap_or("?"),
            text("environment").unwrap_or("?"),
            text("gate").unwrap_or("?"),
        ));
    }

    if fields.get("complete") != Some(&Value::Bool(true)) {
        problems.push(
            "the completion record does not claim completeness; only a producer \
             whose validation succeeded writes one, so it certifies nothing"
                .to_owned(),
        );
    }

    match text("head") {
        _ if head.is_empty() => problems.push(
            "the plan names no tested revision, so no completion record can be \
             bound to one"
                .to_owned(),
        ),
        Some(recorded) if recorded == head => {}
        recorded => problems.push(format!(
            "the completion record names revision {} but this run tests {head}; \
             it is evidence about a different tree",
            recorded.unwrap_or("none")
        )),
    }

    match (text("build"), planned.build.as_deref()) {
        (recorded, planned) if recorded == planned => {}
        (Some(recorded), Some(planned)) => problems.push(format!(
            "the completion record names build {recorded} but the plan resolved \
             {planned}; it is evidence from a different compile"
        )),
        (None, Some(planned)) => problems.push(format!(
            "the completion record names no build but the plan resolved {planned}"
        )),
        (Some(recorded), None) => problems.push(format!(
            "the completion record names build {recorded} but the plan's cell \
             consumes none"
        )),
        (None, None) => {}
    }

    if let Some(run_id) = run_id {
        let recorded = match fields.get("run") {
            Some(Value::String(run)) => Some(run.clone()),
            Some(Value::Number(run)) => Some(run.to_string()),
            _ => None,
        };
        if recorded.as_deref() != Some(run_id) {
            problems.push(format!(
                "the completion record was written by run {}, not this run \
                 ({run_id}); hosted evidence is never carried across runs",
                recorded.as_deref().unwrap_or("none")
            ));
        }
    }

    completion.attempt = fields.get("attempt").and_then(Value::as_u64).filter(|n| *n > 0);
    if completion.attempt.is_none() {
        problems.push("the completion record's `attempt` is not a positive integer".to_owned());
    }

    let declared: Option<BTreeSet<String>> = fields
        .get("reports")
        .and_then(Value::as_array)
        .and_then(|reports| {
            reports
                .iter()
                .map(|report| report.as_str().map(normalized_report))
                .collect()
        });
    match declared {
        None => problems.push(
            "the completion record's `reports` is not a list of report paths".to_owned(),
        ),
        Some(declared) => {
            if let Some(report) = planned.companion_report.as_deref().map(normalized_report) {
                if !declared.contains(&report) {
                    problems.push(format!(
                        "the completion record does not certify the staged case report \
                         `{report}`; a cell with a maintenance attachment is proven only \
                         with its case results, whatever its commands exited"
                    ));
                }
            }
            for report in declared.difference(staged) {
                problems.push(format!(
                    "the completion record declares report `{report}`, which no \
                     uploaded artifact carries for this cell"
                ));
            }
            for report in staged.difference(&declared) {
                problems.push(format!(
                    "the artifacts carry report `{report}` for this cell, which the \
                     completion record does not certify"
                ));
            }
        }
    }

    completion
}

// ---------------------------------------------------------------------------
// Cell classification
// ---------------------------------------------------------------------------

struct ClassifyInputs<'a> {
    expected: &'a [ExpectedCell],
    records: &'a [RunRecord],
    statuses: &'a [ProducerStatus],
    /// Build-record outcomes, by planned key.
    builds: &'a BTreeMap<String, BuildStatus>,
    /// (environment, tier) → package → expected test identities.
    expected_tests: &'a BTreeMap<(String, Tier), BTreeMap<String, Vec<String>>>,
}

fn classify(inputs: &ClassifyInputs<'_>) -> Vec<Cell> {
    let mut by_key: BTreeMap<CellKey, Vec<usize>> = BTreeMap::new();
    for (index, record) in inputs.records.iter().enumerate() {
        by_key.entry(record.cell_key()).or_default().push(index);
    }

    let mut cells: BTreeMap<CellKey, Cell> = BTreeMap::new();

    for expectation in inputs.expected {
        let indices = by_key.remove(&expectation.key).unwrap_or_default();
        cells.insert(
            expectation.key.clone(),
            classify_one(inputs, &expectation.key, Some(expectation), &indices),
        );
    }

    // Evidence for a cell policy did not schedule. Reported rather than
    // dropped: an unexpected report is itself a policy/scope defect.
    for (key, indices) in by_key {
        let mut cell = classify_one(inputs, &key, None, &indices);
        cell.reasons.push(
            "produced evidence but policy did not schedule it for this run; \
             the resolved package policy or the affected scope is wrong"
                .to_owned(),
        );
        cells.insert(key, cell);
    }

    cells.into_values().collect()
}

fn classify_one(
    inputs: &ClassifyInputs<'_>,
    key: &CellKey,
    expectation: Option<&ExpectedCell>,
    indices: &[usize],
) -> Cell {
    let mut counts = Counts::default();
    let mut failed_tests = BTreeSet::new();
    let mut observed_skips = BTreeSet::new();
    let mut observed_tests = BTreeSet::new();
    let mut packages_with_evidence = BTreeSet::new();
    let mut reasons = Vec::new();
    let mut has_unusable_record = false;
    // `None` until a record contributes one: a cell with no records has no
    // measurement, which is not the same as a run that took no time (AC13).
    let mut duration_s: Option<f64> = None;

    for &index in indices {
        let record = &inputs.records[index];
        counts.add(&record.counts);
        duration_s = Some(duration_s.unwrap_or(0.0) + record.duration_s as f64);
        failed_tests.extend(record.failed_tests.iter().cloned());
        observed_skips.extend(record.skipped_tests.iter().cloned());
        observed_tests.extend(record.failed_tests.iter().cloned());
        observed_tests.extend(record.skipped_tests.iter().cloned());

        if let Some(err) = &record.parse_error {
            has_unusable_record = true;
            reasons.push(format!("{}: unreadable report — {err}", record.package));
        } else if !record.report_present {
            has_unusable_record = true;
            reasons.push(format!(
                "{}: {}",
                record.package,
                missing_report_reason(record.exit_code)
            ));
        } else {
            packages_with_evidence.insert(record.package.clone());
            // nextest exits 100 only when a test failed. A report that parses
            // clean under exit 100 means the report and the exit code disagree,
            // and the report is the less trustworthy of the two.
            if record.exit_code == 100 && record.counts.bad() == 0 {
                has_unusable_record = true;
                reasons.push(format!(
                    "{}: nextest exited 100 (test failure) but its report shows no \
                     failure; the report is incomplete",
                    record.package
                ));
            }
        }
        if record.degraded {
            reasons.push(format!(
                "{}: the manifest record carried no environment — a local-dev \
                 staging tree, not CI evidence",
                record.package
            ));
        }
    }

    let exclusion = expectation.and_then(|cell| cell.exclusion.clone());
    let scheduled = expectation.is_some() && exclusion.is_none();

    // An executing cell's producer already compared its reports with the
    // listing taken on its own target, and refuses to certify an absent test;
    // recomputing that here is the second answer the completion contract
    // removed. The manifest diff survives for legacy cells only.
    let executes = expectation.is_some_and(|cell| cell.executes);
    let expected_for_cell = inputs
        .expected_tests
        .get(&(key.environment.clone(), key.tier.clone()))
        .filter(|_| !executes);
    let skip_evidence_degraded = !executes && expected_for_cell.is_none();
    let mut absent_skips = BTreeSet::new();

    if let Some(by_package) = expected_for_cell {
        for (package, tests) in by_package {
            // Only judge packages this cell actually produced evidence for;
            // otherwise a MISSING report would masquerade as N test skips.
            if !packages_with_evidence.contains(package) {
                continue;
            }
            for test in tests {
                if !produced_a_result(inputs, indices, test) {
                    absent_skips.insert(test.clone());
                }
            }
        }
    }

    let mut all_skips: BTreeSet<String> = observed_skips.clone();
    all_skips.extend(absent_skips.iter().cloned());
    if !absent_skips.is_empty() {
        reasons.push(format!(
            "{} expected test(s) compiled on this environment produced no result",
            absent_skips.len()
        ));
    }

    let backends: Vec<String> = expectation
        .map(|cell| cell.backends.clone())
        .unwrap_or_default();
    let mut policy_gap = false;

    let declared_gap = expectation.and_then(|cell| match &cell.gap {
        Some(GapStatus::Governed(gap)) => Some(gap.clone()),
        _ => None,
    });

    if let Some(gap) = &declared_gap {
        policy_gap = true;
        if expectation.is_some_and(|cell| cell.accepted_gap) {
            // Spec section 6: the visible description must carry the owner,
            // expiry, policy link, what closes the gap, and how to revoke the
            // acceptance. A reader must not have to be told where to look.
            reasons.push(format!("accepted policy gap: {}", gap.describe_acceptance()));
        } else {
            reasons.push(format!("governed policy gap: {}", gap.describe()));
        }
    } else if matches!(expectation.and_then(|cell| cell.gap.as_ref()), Some(GapStatus::Ungoverned)) {
        // An *ungoverned* gap: the package declares this tier on an environment
        // the capability table records as plainly unable to host it, with no
        // owner, reason, or expiry. The planner is supposed to keep
        // such a table from landing; catching it here too means a config-side
        // regression surfaces as a blocking cell rather than a green one.
        policy_gap = true;
        let requirement = match key.tier {
            Tier::L2 => format!(
                "tier requires backend(s) [{}] but {} cannot host any of them",
                backends.join(", "),
                key.environment
            ),
            Tier::Browser => format!(
                "the browser tier but {} cannot host a headless browser",
                key.environment
            ),
            _ => format!("the {} tier but {} cannot host it", key.tier, key.environment),
        };
        reasons.push(format!(
            "UNGOVERNED policy gap: {requirement}, and environments.json records \
             no governed unavailability for it"
        ));
    }

    // A cell may only be blamed on a job that actually gates it. Only the
    // `needs:` edges `_package-ci.yml` actually declares are encoded here.
    let gating_jobs: &[&str] = match key.tier {
        Tier::L2 | Tier::Browser => &["L1"],
        _ => &[],
    };
    let upstream = inputs
        .statuses
        .iter()
        .find(|status| {
            status.package == key.package
                && gating_jobs.contains(&status.job.as_str())
                && matches!(status.result.as_str(), "failure" | "cancelled")
        })
        .cloned();

    // The build this cell was told to execute, when its owner did not deliver
    // it. A cell whose named build failed, was cancelled, or could not be
    // uploaded has no archive to run and no licence to compile a replacement,
    // so it is MISSING and blocking — never PASS, and never eligible for a
    // skip baseline, which only judges skipped test identities.
    //
    // A build with no status at all is deliberately NOT treated as blocking:
    // an absent status says nothing about whether the record compiled or its
    // archive was published. A runner-lost owner is attributed by the status
    // `runner_loss.py` synthesizes before this reads; any other absence fails
    // the consumer's own pre-download check, and the area audit reports the
    // completion record that cell never wrote.
    let blocking_build = expectation
        .and_then(|cell| cell.build.as_deref())
        .and_then(|key| inputs.builds.get(key))
        .filter(|status| status.result != "success");

    // The producer's own word for this cell, when it has one: a producer
    // status naming THIS package, tier, and environment. A `failure` here with
    // a clean JUnit report is the companion-suite case — a green Rust report
    // must never hide a failed companion suite (or fixture, or backend proof),
    // so the status DOWNGRADES the cell below. It can never upgrade one.
    let own_status = find_status(inputs.statuses, key);

    // The plan's own decisions, taken before the run. A reused cell's result
    // came off a receipt the scheduler already accepted; an accepted gap is an
    // owned, unexpired entry in the capability table. Both are *states of the
    // cell*, not reasons to drop it, which is what makes the PR #76 shape —
    // omitting an execution and losing the cell — unrepresentable here.

    // The same seam `classify_state_from_evidence` uses to tell MISSING from
    // NOTHING TO RUN: with no record, or with one that could not be read, the
    // zeros accumulated above are the absence of evidence rather than a suite
    // that selected nothing. A partly unreadable cell counts as unmeasured —
    // it is MISSING, and half a report is not this cell's cardinality.
    let mut counts_measured = !indices.is_empty() && !has_unusable_record;

    let reused = expectation.and_then(|cell| cell.reused.as_ref());
    let reuse_contested = reused.is_some() && !indices.is_empty();
    if reuse_contested {
        reasons.push(
            "a cell satisfied by a receipt also produced CI evidence; the run \
             executed work the plan reused, and the executed result is the one \
             reported"
                .to_owned(),
        );
    }
    if let Some(result) = reused.filter(|_| !reuse_contested) {
        reasons.push(format!(
            "reused {} evidence from {}: {}",
            result.origin, result.evidence.locator(), result.evidence.measurements
        ));
        counts = result.counts.unwrap_or_default();
        counts_measured = result.counts.is_some();
        duration_s = result.duration_s;
        failed_tests.extend(result.failed_tests.iter().cloned());
    }
    if let Some(prohibition) = expectation.and_then(|cell| cell.prohibition.as_deref()) {
        reasons.push(prohibition.to_owned());
    }
    if let Some(context) = expectation.and_then(|cell| cell.blocking_context.as_deref()) {
        reasons.push(context.to_owned());
    }

    let mut state = if let Some(result) = reused.filter(|_| !reuse_contested) {
        // A complete failed local result stays a failure (spec section 3.5):
        // reuse must not turn a failure into a success or conceal it.
        if result.passed {
            CellState::Pass
        } else {
            CellState::Fail
        }
    } else if expectation.is_some_and(|cell| cell.accepted_gap) && counts.bad() == 0 {
        // Governed and unexpired at plan time, so the cell is neither a pass
        // nor a failure and no test or archive build was started for it. Real
        // failures still outrank it, as they do for POLICY GAP.
        CellState::AcceptedGap
    } else if let Some(exclusion) = &exclusion {
        if indices.is_empty() {
            // `gates = false`: NOT SCHEDULED with its governance metadata —
            // never conflated with NOTHING TO RUN, never a pass.
            reasons.push(format!("not gating: {}", exclusion.describe()));
            CellState::NotScheduled
        } else {
            // Evidence for a package policy excludes: someone ran it anyway.
            // The counts are reported honestly and the verdict blocks on the
            // disagreement (`cell-unscheduled-evidence`).
            reasons.push(format!(
                "produced evidence but the package is `gates = false` ({})",
                exclusion.describe()
            ));
            classify_state_from_evidence(
                &counts,
                declared_gap.is_some(),
                policy_gap,
                indices,
                has_unusable_record,
                &mut reasons,
                own_status,
                upstream.as_ref(),
            )
        }
    } else if !scheduled && indices.is_empty() {
        // Policy did not schedule it and nothing was uploaded for it, so the
        // cell genuinely does not exist.
        CellState::NotScheduled
    } else {
        classify_state_from_evidence(
            &counts,
            declared_gap.is_some(),
            policy_gap,
            indices,
            has_unusable_record,
            &mut reasons,
            own_status,
            upstream.as_ref(),
        )
    };

    // What this cell actually executed, as the consumer reported it. One line,
    // so a reader can confirm that the L1, L2, browser, and WSL2 cells of one
    // package really did run one planned key and one realized digest.
    if let Some(executed) = own_status.and_then(|status| status.build.as_ref()) {
        reasons.push(format!(
            "ran build {} produced on {} (realized {})",
            executed.key, executed.producer, executed.digest
        ));
    }

    // A real test result outranks plumbing diagnostics: when the cell produced
    // failing or passing tests, that evidence is what it reports, and the build
    // note is added as context. Only a cell with nothing to show is *blocked*
    // by its build, and only that cell says it did not run.
    if let Some(build) = blocking_build {
        if matches!(
            state,
            CellState::Missing | CellState::NothingToRun | CellState::Skip | CellState::Pass
        ) && counts.bad() == 0
            && counts.passed == 0
        {
            state = CellState::Missing;
            reasons.push(format!("not run: producer failed; {}", build.describe()));
        } else {
            reasons.push(format!("producer failed; {}", build.describe()));
        }
    }

    // R12: a DECLARED companion suite must leave success evidence. A skipped
    // companion step — or no reported outcome at all — leaves the Rust JUnit
    // report green while the suite never ran, so it downgrades the cell
    // exactly as a failed companion does. Only green-reading states are
    // downgraded; MISSING and FAIL already block.
    //
    // A reused cell ran no job, so it has no status to report one. Its
    // accepted result already answers for its maintenance attachments; an
    // ordinary companion is bound to no recorded input, so it is still owed.
    let expected_companions = expectation
        .map(|cell| cell.companion_suites.as_slice())
        .unwrap_or(&[]);
    let maintenance_suites = expectation
        .filter(|cell| cell.reused.is_some() && !reuse_contested)
        .map(|cell| cell.maintenance_suites.as_slice())
        .unwrap_or(&[]);
    let (answered, owed): (Vec<String>, Vec<String>) = expected_companions
        .iter()
        .cloned()
        .partition(|suite| maintenance_suites.contains(suite));
    let companion_problems = companion_problems(&owed, own_status);
    let mut companions = companion_results(&owed, own_status);
    companions.extend(answered.iter().map(|suite| CompanionResult::reused(suite)));
    if !companion_problems.is_empty()
        && matches!(state, CellState::Pass | CellState::NothingToRun | CellState::Skip)
    {
        reasons.extend(companion_problems);
        state = CellState::Fail;
    }

    Cell {
        key: key.clone(),
        area: expectation.map(|cell| cell.area.clone()).unwrap_or_default(),
        state,
        // A cell nothing produced is `none`, not `ci`: reporting a CI origin
        // for a result that does not exist would make a MISSING cell look like
        // something CI answered for.
        origin: match reused {
            Some(result) if !reuse_contested => result.origin,
            _ if indices.is_empty() => Origin::Unproduced,
            _ => Origin::Ci,
        },
        counts: counts_measured.then(|| Counts {
            skipped: counts.skipped + absent_skips.len() as u32,
            ..counts
        }),
        duration_s,
        target_kinds: expectation
            .map(|cell| cell.target_kinds.clone())
            .unwrap_or_default(),
        compile_coverage_from: expectation
            .map(|cell| cell.compile_coverage_from.clone())
            .unwrap_or_default(),
        evidence: reused
            .filter(|_| !reuse_contested)
            .map(|result| result.evidence.clone()),
        // Lint has no JUnit report, so its cell is built by `status_cells`.
        lint_credit: None,
        scheduled,
        // JUnit-backed tiers compile no dependents; only a check status does.
        dependents: Vec::new(),
        companions,
        skipped_tests: all_skips.into_iter().collect(),
        failed_tests: failed_tests.into_iter().collect(),
        skip_evidence_degraded,
        // Filled in by `attach_completions` once every cell exists.
        completion: None,
        declared_gap,
        reasons,
        build: own_status.and_then(|status| {
            status.build.as_ref().map(|executed| CellBuild {
                key: executed.key.clone(),
                producer: executed.producer.clone(),
                digest: executed.digest.clone(),
                timings: status.timings,
            })
        }),
        records: indices.to_vec(),
    }
}

/// Resolve a cell's state from the evidence it produced. Handles the shared
/// tail of [`classify_one`] for scheduled, unscheduled-with-evidence, and
/// exclusion-violating cells alike.
#[allow(clippy::too_many_arguments)]
fn classify_state_from_evidence(
    counts: &Counts,
    has_declared_gap: bool,
    policy_gap: bool,
    indices: &[usize],
    has_unusable_record: bool,
    reasons: &mut Vec<String>,
    own_status: Option<&ProducerStatus>,
    upstream: Option<&ProducerStatus>,
) -> CellState {
    let mut state = if counts.bad() == 0 && has_declared_gap {
        // A *governed* gap explains the absence of evidence, so MISSING would
        // be the wrong answer: nobody failed to upload anything. It still
        // blocks — the point of the state is that the cell cannot go green.
        // Actual failures still outrank it, handled below.
        CellState::PolicyGap
    } else if indices.is_empty() || has_unusable_record {
        // The cell's own observation comes FIRST. The upstream edge is
        // context, not cause, and a renderer showing only the leading reason
        // must show what this cell actually saw.
        if indices.is_empty() {
            reasons.push("scheduled but produced no report at all".to_owned());
        }
        // The producer's own explanation, when it has one. "No report at all"
        // is equally true of a dead guest and of a tier that ran no tests, and
        // only the producer can tell them apart, so it says which.
        if let Some(detail) = own_status.and_then(|status| status.detail.as_deref()) {
            reasons.push(detail.to_owned());
        }
        if let Some(status) = upstream {
            reasons.push(format!(
                "upstream job `{}` concluded `{}`, so this leg never ran and \
                 GitHub never evaluated its matrix context",
                status.job, status.result
            ));
        }
        CellState::Missing
    } else if counts.bad() > 0 {
        CellState::Fail
    } else if policy_gap {
        CellState::PolicyGap
    } else if counts.total == 0 {
        // A scheduled package whose invocation selected ZERO tests. Not a pass
        // (nothing executed), not a blocking missing result (the invocation
        // succeeded and said so), and never conflated with NOT SCHEDULED.
        reasons.push(
            "the invocation selected zero tests; a package with no tests is not a pass".to_owned(),
        );
        CellState::NothingToRun
    } else if counts.passed == 0 {
        // Evidence exists but nothing executed. Never PASS.
        CellState::Skip
    } else {
        CellState::Pass
    };

    // A producer status of `failure` for THIS cell downgrades any clean
    // reading: a gate command or the job failed although its JUnit shows no
    // failing test, which is exactly the companion-suite / fixture /
    // backend-proof case. Status evidence can worsen a cell, never improve it.
    if matches!(state, CellState::Pass | CellState::NothingToRun | CellState::Skip)
        && own_status.is_some_and(|status| status.result == "failure")
    {
        let detail = own_status
            .and_then(|status| status.detail.as_deref())
            .map(str::to_owned)
            .unwrap_or_else(|| {
                "the producer status reports `failure` although its report shows no \
                 failing test"
                    .to_owned()
            });
        reasons.push(format!("producer reported failure: {detail}"));
        state = CellState::Fail;
    }

    state
}

/// Environment assumed for a producer status that does not name one. The lint
/// job is Linux-only today (`_package-ci.yml`).
const DEFAULT_STATUS_ENVIRONMENT: &str = "ubuntu-latest";

/// Why a scheduled invocation staged no report.
///
/// `exit_code` is nextest's raw code, not a normalized 0/1, and the distinction
/// matters: `101` means the crate never built, so the tier's test set is
/// unknown — emphatically *not* an empty tier, which would be `N/A`.
fn missing_report_reason(exit_code: i64) -> String {
    match exit_code {
        101 => "the crate failed to BUILD (nextest exit 101); no test ran, so this \
                tier's test set is unknown and cannot be treated as empty"
            .to_owned(),
        100 => "nextest reported test failures (exit 100) but staged no report; the \
                failing tests cannot be identified"
            .to_owned(),
        0 => "nextest exited 0 but staged no report; nothing was recorded".to_owned(),
        other => format!("nextest exited {other} and staged no report"),
    }
}

/// Turn producer statuses for non-test jobs (today: `lint`, `check`) into
/// cells, so a job that emits no JUnit can still be baselined and can still
/// block, under the same stable `{package, environment, tier}` identity as a
/// test tier.
///
/// ## Notes
///
/// This is why a verdict can gate merging at all. GitHub's own job name for a
/// skipped matrix leg is an un-interpolated expression, so the run's job list
/// cannot supply this; an explicit status artifact can. It is also why these
/// gates are always CI-origin: with no JUnit report to attribute, a local
/// receipt has nothing to contribute for them.
fn status_cells(
    statuses: &[ProducerStatus],
    scope: &BTreeSet<String>,
    existing: &[Cell],
    policies: &[PackagePolicy],
    planned_gates: &[ExpectedCell],
) -> Vec<Cell> {
    let mut cells: Vec<Cell> = Vec::new();

    // A gate the plan scheduled that uploaded no status at all is MISSING, not
    // absent. Without the plan there is nothing to notice its absence against,
    // which is why this half only exists on the plan path.
    for expectation in planned_gates {
        if existing.iter().any(|cell| cell.key == expectation.key)
            || cells.iter().any(|cell| cell.key == expectation.key)
        {
            continue;
        }
        let status = find_status(statuses, &expectation.key);
        // A gate the plan reused expects no producer status at all: the
        // pushing host's L1 stood in for its check cell
        // (`ci-planner`'s `check_evidence`), so no job was scheduled for it and
        // its silence is the plan working, not a job that never reported. As
        // for a JUnit-backed tier, an executed status still outranks the reuse.
        let reused = expectation.reused.as_ref().filter(|_| status.is_none());
        let (state, reason) = match (status, reused) {
            (Some(status), _) => state_from_status(status),
            (None, Some(result)) => (
                if result.passed {
                    CellState::Pass
                } else {
                    CellState::Fail
                },
                Some(format!(
                    "reused {} evidence from {}: {}",
                    result.origin, result.evidence.locator(), result.evidence.measurements
                )),
            ),
            (None, None) => (
                CellState::Missing,
                Some(
                    "scheduled but uploaded no producer status; the job never \
                     reported a result"
                        .to_owned(),
                ),
            ),
        };
        let (state, reason) = companion_lint_downgrade(
            status,
            &expectation.companion_suites,
            expectation.companions_only,
            state,
            reason,
        );
        cells.push(Cell {
            area: expectation.area.clone(),
            state,
            origin: match (status, reused) {
                (Some(_), _) => Origin::Ci,
                (None, Some(result)) => result.origin,
                (None, None) => Origin::Unproduced,
            },
            // A gate with no JUnit report carries its command duration in its
            // producer status, or carries none at all.
            duration_s: status
                .and_then(|status| status.duration_s)
                .or_else(|| reused.and_then(|result| result.duration_s)),
            evidence: reused.map(|result| result.evidence.clone()),
            target_kinds: expectation.target_kinds.clone(),
            compile_coverage_from: expectation.compile_coverage_from.clone(),
            scheduled: true,
            dependents: status.map(|status| status.dependents.clone()).unwrap_or_default(),
            companions: companion_results(&expectation.companion_suites, status),
            reasons: reason
                .into_iter()
                .chain(status.and_then(dependents_note))
                .chain(expectation.blocking_context.clone())
                .chain(expectation.lint_credit.clone())
                .collect(),
            lint_credit: expectation.lint_credit.clone(),
            ..blank_cell(expectation.key.clone())
        });
    }

    for status in statuses {
        if !scope.contains(&status.package) {
            continue;
        }
        let tier = Tier::parse(&status.job);
        if is_test_tier(&tier) {
            continue;
        }
        let key = CellKey {
            package: status.package.clone(),
            environment: status
                .environment
                .clone()
                .unwrap_or_else(|| DEFAULT_STATUS_ENVIRONMENT.to_owned()),
            tier,
        };
        if existing.iter().any(|cell| cell.key == key)
            || cells.iter().any(|cell: &Cell| cell.key == key)
        {
            continue;
        }

        let (state, reason) = state_from_status(status);

        let expected_companions = lint_companions(policies, &status.package);
        // No plan cell behind this status, so nothing records whether the cell
        // was companions-only; the package policy's own lint companions are
        // the expectation and the ordinary wording applies.
        let (state, reason) =
            companion_lint_downgrade(Some(status), &expected_companions, false, state, reason);
        let area = policies
            .iter()
            .find(|policy| policy.package == status.package)
            .map(|policy| policy.area.clone())
            .unwrap_or_default();
        cells.push(Cell {
            area,
            state,
            origin: Origin::Ci,
            duration_s: status.duration_s,
            scheduled: true,
            dependents: status.dependents.clone(),
            companions: companion_results(&expected_companions, Some(status)),
            reasons: reason.into_iter().chain(dependents_note(status)).collect(),
            ..blank_cell(key)
        });
    }

    cells
}

/// The "also compiled N dependent(s): …" line of a check cell whose producer
/// compiled the changed package's unchanged consumers (Open Question 1,
/// Option B). Rendered whatever the state: on a pass it is the only record
/// that the seam was checked, and on a failure the producer's `detail` says
/// which half broke while this line says against whom.
fn dependents_note(status: &ProducerStatus) -> Option<String> {
    (!status.dependents.is_empty()).then(|| {
        format!(
            "also compiled {} dependent(s): {}",
            status.dependents.len(),
            status.dependents.join(", ")
        )
    })
}

/// Tiers whose evidence is a JUnit report. Everything else (`lint`, `check`)
/// reports through an explicit producer status.
fn is_test_tier(tier: &Tier) -> bool {
    matches!(
        tier,
        Tier::L1 | Tier::L2 | Tier::L3 | Tier::Browser | Tier::Real
    )
}

/// The producer status covering a cell, if one was uploaded.
///
/// A status that names no environment is the lint job's, which is Linux-only
/// (`_package-ci.yml`); it covers the default environment rather than nothing.
fn find_status<'a>(statuses: &'a [ProducerStatus], key: &CellKey) -> Option<&'a ProducerStatus> {
    statuses.iter().find(|status| {
        status.package == key.package
            && Tier::parse(&status.job) == key.tier
            && status
                .environment
                .as_deref()
                .unwrap_or(DEFAULT_STATUS_ENVIRONMENT)
                == key.environment
    })
}

/// A producer's own account of a gate that emits no JUnit.
fn state_from_status(status: &ProducerStatus) -> (CellState, Option<String>) {
    match status.result.as_str() {
        "success" => (CellState::Pass, None),
        "failure" => (CellState::Fail, status.detail.clone()),
        "cancelled" => (
            CellState::Missing,
            Some("job was cancelled, so it emitted no result".to_owned()),
        ),
        "skipped" => (
            CellState::NotScheduled,
            Some("job was skipped by its `if:` condition".to_owned()),
        ),
        other => (
            CellState::Missing,
            Some(format!("unrecognized job result `{other}`")),
        ),
    }
}

/// Every way a cell's companion suites fail to evidence themselves, one reason
/// each.
///
/// ## Notes
///
/// Each declared suite is answered for SEPARATELY. When the producer records
/// per-suite outcomes, one suite's success says nothing about another's, and a
/// suite the producer never mentions is as much a failure as one that ran and
/// broke — the shape that let a green Rust JUnit report hide a companion that
/// never ran (R12). An outcome for a suite the cell never declared is reported
/// too: a producer running unregistered work is mis-wired, not evidence.
///
/// A producer that predates per-suite records carries one `companion` string
/// for the whole cell; it is read as the answer for every declared suite,
/// because that is exactly what it used to mean.
fn companion_problems(expected: &[String], status: Option<&ProducerStatus>) -> Vec<String> {
    let observed = status.map(|status| &status.companions).filter(|map| !map.is_empty());
    let Some(observed) = observed else {
        // No per-suite records at all. A cell that declared none is answered
        // for; otherwise the whole-cell string this replaced is read as the
        // answer for every declared suite, because that is what it meant.
        if expected.is_empty() {
            return Vec::new();
        }
        let outcome = status
            .and_then(|status| status.companion.as_deref())
            .unwrap_or("no companion outcome");
        if outcome == "success" {
            return Vec::new();
        }
        return vec![format!(
            "declared companion suite(s) [{}] produced no success evidence \
             (the producer reports `{}`); a green result must not hide a \
             companion suite that never ran",
            expected.join(", "),
            outcome,
        )];
    };

    let mut problems: Vec<String> = Vec::new();
    for suite in expected {
        match observed.get(suite) {
            Some(record) if record.outcome == "success" => {}
            Some(record) => problems.push(format!(
                "declared companion suite `{suite}` produced no success \
                 evidence (the producer reports `{}`); another suite's success \
                 must not cover it",
                record.outcome
            )),
            None => problems.push(format!(
                "declared companion suite `{suite}` has no reported outcome; \
                 another suite's success must not cover a suite that never ran"
            )),
        }
    }
    for suite in observed.keys() {
        if !expected.iter().any(|name| name == suite) {
            problems.push(format!(
                "the producer reports the unregistered companion suite \
                 `{suite}`, which this cell never declared; a suite runs only \
                 under the owner that registers it"
            ));
        }
    }
    problems
}

/// The report's record of every companion suite a cell expected or observed.
fn companion_results(
    expected: &[String],
    status: Option<&ProducerStatus>,
) -> Vec<CompanionResult> {
    let empty = BTreeMap::new();
    let observed = status.map(|status| &status.companions).unwrap_or(&empty);
    let mut results: Vec<CompanionResult> = expected
        .iter()
        .map(|suite| CompanionResult::new(suite, observed.get(suite)))
        .collect();
    // An unregistered suite still reaches the report: `companion_problems`
    // blocks on it, and a reader needs to see what actually ran.
    results.extend(
        observed
            .iter()
            .filter(|(suite, _)| !expected.iter().any(|name| &name == suite))
            .map(|(suite, record)| CompanionResult::new(suite, Some(record))),
    );
    results
}

/// A declared companion suite lints too (the lint job runs the frontend lint on
/// its Node-capable leg), so its success must be evidenced exactly as on the L1
/// cell: a skipped companion downgrades a green lint rather than hiding behind
/// it (R12).
///
/// `expected` is the lint cell's own suite set — the suites that declare a lint
/// recipe — never every suite the package owns. A package whose companions are
/// test-only has nothing to evidence here, and demanding it would fail a lint
/// cell for work its job was never asked to run.
///
/// `companions_only` is the plan's mark that the cell has no clippy (or, on
/// L1, no nextest) of its own. The downgrade is the same either way — it
/// already fails a green cell whose companion produced no success evidence —
/// but such a cell has NO evidence rather than partial evidence, and the
/// reason says so. It is also what brings a companion-only L1 status here.
fn companion_lint_downgrade(
    status: Option<&ProducerStatus>,
    expected: &[String],
    companions_only: bool,
    state: CellState,
    reason: Option<String>,
) -> (CellState, Option<String>) {
    let Some(status) = status else {
        return (state, reason);
    };
    // A companion-only cell of any gate is judged here: its companions are
    // its whole work, so they decide it exactly as a lint companion does.
    if (status.job != "lint" && !companions_only) || state != CellState::Pass {
        return (state, reason);
    }
    let problems = companion_problems(expected, Some(status));
    match problems.into_iter().next() {
        Some(problem) if companions_only => (
            CellState::Fail,
            Some(format!(
                "{problem}; this cell's only work is its companions, so it \
                 evidenced nothing at all"
            )),
        ),
        Some(problem) => (CellState::Fail, Some(problem)),
        None => (state, reason),
    }
}

/// The lint-gate companion suites a package declares, for a status with no
/// plan cell behind it.
fn lint_companions(policies: &[PackagePolicy], package: &str) -> Vec<String> {
    policies
        .iter()
        .find(|policy| policy.package == package)
        .map(|policy| policy.lint_companion_suites.clone())
        .unwrap_or_default()
}

/// A cell with no observations yet, for the status-derived gates.
fn blank_cell(key: CellKey) -> Cell {
    Cell {
        key,
        area: String::new(),
        state: CellState::NotScheduled,
        origin: Origin::Unproduced,
        counts: None,
        duration_s: None,
        target_kinds: Vec::new(),
        compile_coverage_from: String::new(),
        evidence: None,
        lint_credit: None,
        scheduled: false,
        skipped_tests: Vec::new(),
        failed_tests: Vec::new(),
        skip_evidence_degraded: false,
        completion: None,
        declared_gap: None,
        dependents: Vec::new(),
        companions: Vec::new(),
        reasons: Vec::new(),
        build: None,
        records: Vec::new(),
    }
}

/// Whether an expected test identity produced any result — pass, fail, or an
/// explicit skip — anywhere in this cell's reports.
fn produced_a_result(inputs: &ClassifyInputs<'_>, indices: &[usize], test: &str) -> bool {
    indices.iter().any(|&index| {
        let record = &inputs.records[index];
        record.passed_identities.iter().any(|id| id == test)
            || record.failed_tests.iter().any(|id| id == test)
            || record.skipped_tests.iter().any(|id| id == test)
    })
}

// ---------------------------------------------------------------------------
// Baseline
// ---------------------------------------------------------------------------

/// `.github/ci/ci-baseline.toml`.
///
/// TOML rather than JSON because this file is *hand-edited policy*: owners add
/// and remove entries and must be able to leave comments explaining why an
/// entry exists and when it expires. JSON has no comments and no multi-line
/// strings, and the repo's config idiom is TOML. The machine-generated rollup
/// (`results.json`) goes the other way for the same reason — nothing hand-edits
/// it.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct Baseline {
    // Required, not defaulted: a version-less file must die here as a missing
    // field rather than silently assume the current schema generation and
    // skip the migration-error path on the next bump.
    schema_version: u32,
    #[serde(default)]
    skip: Vec<SkipEntry>,
}

#[derive(Deserialize)]
struct BaselineVersion {
    schema_version: u32,
}

/// An approved skip budget. `tests` carries exact identities so one removed
/// skip cannot mask one newly-added skip.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct SkipEntry {
    package: String,
    environment: String,
    tier: Tier,
    /// The backend whose absence justifies these skips. Recorded for triage and
    /// to correlate with policy gaps; matching is on `tests`, because JUnit
    /// carries no backend attribution.
    #[serde(default)]
    backend: String,
    tests: Vec<String>,
    owner: String,
    reason: String,
    source_run: String,
    #[serde(default)]
    expiry: Option<String>,
}

fn load_baseline(path: &Path) -> Result<Baseline> {
    let text = fs::read_to_string(path)
        .with_context(|| format!("failed to read baseline {}", path.display()))?;
    let version: BaselineVersion =
        toml::from_str(&text).with_context(|| format!("invalid baseline {}", path.display()))?;

    if version.schema_version > BASELINE_SCHEMA_VERSION {
        bail!(
            "baseline schema_version {} is newer than this tool understands \
             ({BASELINE_SCHEMA_VERSION})",
            version.schema_version
        );
    }
    if version.schema_version == 1 {
        bail!(
            "baseline {} is schema_version {} (area-keyed); this tool reads \
             schema_version {BASELINE_SCHEMA_VERSION} (package-keyed skip budget). Re-key \
             skip entries to packages — see fixes/2026-08-06-cicd/plan.md (Phase 4)",
            path.display(),
            version.schema_version
        );
    }
    if version.schema_version < BASELINE_SCHEMA_VERSION {
        bail!(
            "baseline {} is schema_version {}; this tool reads schema_version \
             {BASELINE_SCHEMA_VERSION}, where known-failure entries are unsupported. \
             Remove every [[failure]] entry; producer failures must remain visible and blocking",
            path.display(),
            version.schema_version
        );
    }
    let baseline: Baseline =
        toml::from_str(&text).with_context(|| format!("invalid baseline {}", path.display()))?;
    debug_assert_eq!(baseline.schema_version, version.schema_version);
    for entry in &baseline.skip {
        validate_date(entry.expiry.as_deref(), "skip", &entry.package)?;
    }

    Ok(baseline)
}

/// Whether `value` is a syntactically valid ISO `YYYY-MM-DD`.
///
/// ## Notes
///
/// Zero-padded ISO dates compare chronologically under plain lexicographic
/// ordering, which is what lets every expiry check in this tool run without a
/// date dependency. That equivalence holds only for well-formed input, so a
/// caller that compares must validate first.
fn is_iso_date(value: &str) -> bool {
    let parts: Vec<&str> = value.split('-').collect();
    parts.len() == 3
        && parts[0].len() == 4
        && parts[1].len() == 2
        && parts[2].len() == 2
        && parts.iter().all(|p| p.chars().all(|c| c.is_ascii_digit()))
}

fn validate_date(value: Option<&str>, kind: &str, package: &str) -> Result<()> {
    let Some(value) = value else { return Ok(()) };
    if !is_iso_date(value) {
        bail!("{kind} entry for `{package}` has an invalid expiry `{value}`; expected YYYY-MM-DD");
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Verdict
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
enum Severity {
    Block,
    Note,
}

#[derive(Clone, Debug, Serialize)]
struct Finding {
    severity: Severity,
    rule: &'static str,
    subject: String,
    detail: String,
}

impl Finding {
    fn block(rule: &'static str, subject: impl Into<String>, detail: impl Into<String>) -> Self {
        Self {
            severity: Severity::Block,
            rule,
            subject: subject.into(),
            detail: detail.into(),
        }
    }

    fn note(rule: &'static str, subject: impl Into<String>, detail: impl Into<String>) -> Self {
        Self {
            severity: Severity::Note,
            rule,
            subject: subject.into(),
            detail: detail.into(),
        }
    }
}

/// Apply every merge-gate rule to a rollup.
///
/// ## Notes
///
/// `scope` is the set of packages this run actually scheduled. An entry naming
/// a package outside it is *ignored* — neither accepted as a pass nor counted
/// as a block — because the run produced no information about it either way.
///
/// A governed, unexpired capability-table gap may excuse a `POLICY GAP` (see
/// [`policy_gap_findings`]). Test, lint, and compile failures always block; the
/// baseline supplies only the exact skip budget applied below.
fn verdict(rollup: &Rollup, baseline: &Baseline, today: Option<&str>) -> Vec<Finding> {
    let scope: BTreeSet<&String> = rollup.scope.iter().collect();
    let mut findings = Vec::new();

    // A cell that produced evidence policy never scheduled means the resolved
    // package policy disagrees with what CI actually ran. Blocking is what
    // makes that self-correcting: the cell's own state is now honest about the
    // tests, so if this did not block, a green leg the policy layer cannot see
    // would report as an ordinary PASS and the divergence would stay
    // invisible.
    for cell in &rollup.cells {
        if cell.scheduled || cell.records.is_empty() {
            continue;
        }
        findings.push(Finding::block(
            "cell-unscheduled-evidence",
            cell.key.to_string(),
            format!(
                "rendered {} from a leg that ran, but policy scheduled no such cell; \
                 the resolved package policy or the affected scope is wrong",
                cell.state
            ),
        ));
    }

    let (gap_findings, ruled_on_gaps) = policy_gap_findings(rollup, today);
    findings.extend(gap_findings);

    for cell in &rollup.cells {
        if !cell.state.blocks() {
            continue;
        }
        if cell.state.is_gap() && ruled_on_gaps.contains(&cell.key) {
            continue;
        }
        let detail = why(cell);
        findings.push(Finding::block(
            match cell.state {
                CellState::Missing => "cell-missing",
                state if state.is_gap() => "cell-policy-gap",
                _ => "cell-failed",
            },
            cell.key.to_string(),
            format!("{} — {detail}", cell.state),
        ));
    }

    findings.extend(completion_findings(rollup));
    findings.extend(skip_findings(rollup, baseline, &scope));
    findings
}

/// The completion contract, judged: every executing cell that otherwise reads
/// green must carry a record that certifies it, and no record may exist for a
/// cell the plan did not execute.
///
/// ## Notes
///
/// A cell that already blocks — FAIL, MISSING — gets no second row here. Its
/// producer refuses to write a record for a failure, so the absence is the
/// failure's consequence, and one problem is one row. A green status or a green
/// report without its record is the case this exists for: nothing proves the
/// cell ran what its listing expected.
fn completion_findings(rollup: &Rollup) -> Vec<Finding> {
    let mut findings = Vec::new();
    for cell in &rollup.cells {
        let Some(completion) = &cell.completion else {
            continue;
        };
        if completion.proven() || cell.state.blocks() {
            continue;
        }
        findings.push(Finding::block(
            "completion-unproven",
            cell.key.to_string(),
            format!(
                "{} with no valid completion record: {}",
                cell.state,
                completion.problems.join("; ")
            ),
        ));
    }
    for entry in &rollup.unplanned_completions {
        findings.push(Finding::block(
            "completion-unplanned",
            entry.artifact.clone(),
            "a completion record for a cell the plan did not execute; unplanned \
             evidence is refused rather than attached to a cell it does not describe",
        ));
    }
    findings
}

/// Whether the area's producer call ran when the plan required it.
///
/// `producers` is the area's `needs.package-ci.result`. A skipped call is
/// correct exactly when the area has no executing cell — an all-reused or
/// gap-only area — and such an area is still judged by everything else. A
/// skipped call over executing cells is missing coverage, never permission to
/// skip the audit.
fn producer_findings(rollup: &Rollup, producers: Option<&str>) -> Vec<Finding> {
    if producers != Some("skipped") {
        return Vec::new();
    }
    let executing: Vec<String> = rollup
        .cells
        .iter()
        .filter(|cell| cell.completion.is_some())
        .map(|cell| cell.key.to_string())
        .collect();
    if executing.is_empty() {
        return Vec::new();
    }
    vec![Finding::block(
        "producers-skipped",
        format!("{} executing cell(s)", executing.len()),
        format!(
            "the producer call was skipped although the plan executes {}; no \
             runner was started for work the plan required",
            executing.join(", ")
        ),
    )]
}

/// Decide, for every gap cell — `POLICY GAP` and `ACCEPTED GAP` alike — whether
/// it is acknowledged work or an unexplained hole. This is the entire
/// accept/block decision for both states.
///
/// Returns the findings to report and the cells this function has already ruled
/// on — accepted *or* rejected — which the caller must therefore not also emit a
/// generic `cell-policy-gap` block for. One cell, one row, whichever way it
/// went.
///
/// ## Notes
///
/// Acknowledged is not acceptable, and neither is invisible. A gap cell renders
/// in the grid with its governance — `classify` decided its state and nothing
/// here can change it — and appears in the verdict table as a `note` naming its
/// owner, expiry, policy entry, and what closes it. Acceptance buys one thing:
/// the run may merge. This is
/// deliberately *not* `soft_os`, which removed the leg from the verdict
/// altogether (plan §1.4).
///
/// The state distinction is *where the decision was taken*, not whether the
/// verdict re-checks it. `ACCEPTED GAP` means the plan already matched the cell
/// to a governed, unexpired entry before the run; `POLICY GAP` means the rollup
/// derived the gap from the capability table itself. Both are ruled on here,
/// because the verdict runs `if: always()` and must catch an expiry that lapsed
/// after the plan was written.
///
/// Three things forfeit acceptance:
///
/// - **ungoverned** — the capability table records the absence as a plain
///   `false`, with no owner, reason, or expiry. This is the case that catches a
///   tier being quietly switched off; it falls through to the generic blocking
///   cell loop.
/// - **incomplete** — no owner, reason, or expiry. An unattributable or undated
///   gap is a permanent exclusion wearing a temporary label.
/// - **expired** — the expiry rule, applied to gaps.
///
/// A gap whose cell produced real *failures* never reaches this function:
/// `classify` ranks `Fail` above `PolicyGap`, so the cell is `FAIL` and is
/// judged as an ordinary failure. A gap declaration can never suppress evidence.
///
/// There is deliberately **no** `policy-gap-now-executing` rule. A
/// `require_level!` gate that skips
/// because its backend is absent early-returns, and nextest records that as a
/// JUnit **pass** — so on this evidence a passing count is exactly what a
/// correctly-governed gap looks like, and such a rule would block the case it
/// was meant to protect. Detecting a gap that has genuinely closed needs
/// per-backend execution proof. Until then `expiry` is the only forcing
/// function, which is why an undated gap is rejected outright.
///
/// ## Errors
///
/// The expiry check duplicates the planner's `validate_expiry` on purpose.
/// That one fails the scope job at config time with the most actionable
/// message, and it is the better place to *learn* about a lapsed gap. But it is
/// not sufficient: every `verdict` invocation — each area's own rollup — runs
/// `if: always()`, precisely so a failed, skipped, or never-scheduled scope job
/// cannot suppress it. If
/// expiry lived only in the Python, an expired gap would be excused by the
/// checks that actually gate merging whenever the check that catches it did not
/// run.
fn policy_gap_findings(rollup: &Rollup, today: Option<&str>) -> (Vec<Finding>, BTreeSet<CellKey>) {
    let mut findings = Vec::new();
    let mut ruled_on: BTreeSet<CellKey> = BTreeSet::new();

    for cell in &rollup.cells {
        if !cell.state.is_gap() {
            continue;
        }
        let subject = cell.key.to_string();
        let Some(gap) = &cell.declared_gap else {
            if cell.state == CellState::AcceptedGap {
                // An acceptance that names no policy entry is not an
                // acceptance. It cannot be traced to an owner or an expiry, so
                // it excuses nothing.
                findings.push(Finding::block(
                    "policy-gap-incomplete",
                    subject,
                    "carries the ACCEPTED GAP state with no governing policy entry; \
                     an ungoverned gap can never excuse missing coverage",
                ));
                ruled_on.insert(cell.key.clone());
            }
            continue;
        };
        ruled_on.insert(cell.key.clone());

        let mut incomplete = Vec::new();
        if gap.owner.trim().is_empty() {
            incomplete.push("an owner");
        }
        if gap.reason.trim().is_empty() {
            incomplete.push("a reason");
        }
        if gap.expiry.trim().is_empty() {
            incomplete.push("an expiry");
        }
        if !incomplete.is_empty() {
            findings.push(Finding::block(
                "policy-gap-incomplete",
                subject,
                format!(
                    "declared policy gap lacks {}; an unattributable or undated gap is a \
                     permanent exclusion wearing a temporary label",
                    incomplete.join(" and ")
                ),
            ));
            continue;
        }

        let expiry = gap.expiry.trim();
        if !is_iso_date(expiry) {
            findings.push(Finding::block(
                "policy-gap-incomplete",
                subject,
                format!(
                    "declared policy gap has an invalid expiry `{expiry}`; expected \
                     YYYY-MM-DD (owner {})",
                    gap.owner
                ),
            ));
            continue;
        }

        if today.is_some_and(|today| expiry < today) {
            findings.push(Finding::block(
                "policy-gap-expired",
                subject,
                format!(
                    "declared policy gap expired on {expiry} (owner {}); close it, or move \
                     the date out with a fresh justification. Declared reason: {}",
                    gap.owner, gap.reason
                ),
            ));
            continue;
        }

        findings.push(Finding::note(
            "policy-gap-accepted",
            subject,
            format!(
                "owned, unexpired policy gap: {} (owner {}, expires {expiry}); policy {}{}; \
                 {REVOCATION_INSTRUCTIONS}",
                gap.reason,
                gap.owner,
                gap.policy_link(),
                if gap.closes.is_empty() {
                    String::new()
                } else {
                    format!("; closed by {}", gap.closes)
                },
            ),
        ));
    }

    (findings, ruled_on)
}

/// Exact-test-identity skip diff.
///
/// Counts alone cannot see a swap: remove one approved skip, add one new one,
/// and the total is unchanged. Comparing identity *sets* catches both halves
/// independently — the new skip blocks, and the resolved one forces cleanup.
fn skip_findings(
    rollup: &Rollup,
    baseline: &Baseline,
    scope: &BTreeSet<&String>,
) -> Vec<Finding> {
    let mut approved: BTreeMap<CellKey, BTreeMap<String, &SkipEntry>> = BTreeMap::new();
    for entry in &baseline.skip {
        let key = CellKey {
            package: entry.package.clone(),
            environment: entry.environment.clone(),
            tier: entry.tier.clone(),
        };
        let bucket = approved.entry(key).or_default();
        for test in &entry.tests {
            bucket.insert(test.clone(), entry);
        }
    }

    let mut findings = Vec::new();

    for cell in &rollup.cells {
        if !cell.scheduled {
            continue;
        }
        let empty = BTreeMap::new();
        let bucket = approved.get(&cell.key).unwrap_or(&empty);
        let observed: BTreeSet<&String> = cell.skipped_tests.iter().collect();

        // An executing cell's skips were approved or refused by its producer,
        // against the plan's skip snapshot, before it wrote its record: an
        // unapproved skip is `completion-skip-unapproved` and leaves no record.
        // A certified cell's observed skips are therefore reported, not
        // re-judged, and an uncertified one is already blocked by
        // `completion_findings`. Retiring a stale approval is still this
        // audit's, because only a certified cell's observation is trustworthy
        // enough to say an approved skip stopped happening.
        if let Some(completion) = &cell.completion {
            if !completion.proven() {
                continue;
            }
            for test in &observed {
                findings.push(Finding::note(
                    "skip-certified",
                    format!("{} :: {test}", cell.key),
                    "observed skip its producer found approved by the plan's skip policy",
                ));
            }
        }

        for test in observed.iter().filter(|_| cell.completion.is_none()) {
            match bucket.get(*test) {
                None => findings.push(Finding::block(
                    "skip-new",
                    format!("{} :: {test}", cell.key),
                    "newly skipped and not in the approved skip budget",
                )),
                Some(entry) => findings.push(Finding::note(
                    "skip-approved",
                    format!("{} :: {test}", cell.key),
                    format!(
                        "approved skip: {} (owner {}, recorded in run {})",
                        entry.reason, entry.owner, entry.source_run
                    ),
                )),
            }
        }

        // A cell with no evidence cannot say an approved skip was resolved.
        if matches!(cell.state, CellState::Missing | CellState::NotScheduled) {
            continue;
        }
        for (test, entry) in bucket {
            if !observed.contains(test) {
                findings.push(Finding::block(
                    "skip-resolved",
                    format!("{} :: {test}", cell.key),
                    format!(
                        "approved skip (backend `{}`) no longer skipped; remove it from \
                         the budget (owner {})",
                        if entry.backend.is_empty() {
                            "any"
                        } else {
                            entry.backend.as_str()
                        },
                        entry.owner
                    ),
                ));
            }
        }

        if cell.skip_evidence_degraded && !bucket.is_empty() {
            findings.push(Finding::note(
                "skip-evidence-degraded",
                cell.key.to_string(),
                "no expected-test manifest for this environment/tier, so a test \
                 absent from the report cannot be told apart from a `#[cfg]`-absent one",
            ));
        }
    }

    let out_of_scope: BTreeSet<&String> = baseline
        .skip
        .iter()
        .filter(|entry| !scope.contains(&entry.package))
        .map(|entry| &entry.package)
        .collect();
    if !out_of_scope.is_empty() {
        findings.push(Finding::note(
            "skip-out-of-scope",
            format!("{} package(s)", out_of_scope.len()),
            format!(
                "outside this run's affected scope; ignored: {}",
                out_of_scope
                    .iter()
                    .map(|package| package.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        ));
    }

    findings
}

// ---------------------------------------------------------------------------
// Coverage proof
// ---------------------------------------------------------------------------

/// What an area's verdict judgments say about one plan cell, for the protected
/// certifier. Closed; documented in `.github/ci/schemas/README.md`.
///
/// Only `proven` claims the whole cell. Every other value claims nothing, and
/// a reader that does not recognize one must treat it as `unproved`.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
enum Disposition {
    /// `PASS` with no blocking finding, on a whole-tier cell.
    Proven,
    /// `PASS` with no blocking finding, on an L1, L2, or browser cell narrowed
    /// by `test_filter`: it proves the narrowed selection, never the whole tier.
    ProvenNarrowed,
    /// `FAIL`, including an omitted known failure.
    Failed,
    /// `MISSING`: nothing this run reported stands for the cell.
    Missing,
    /// A governed, unexpired gap the verdict accepted.
    AcceptedGap,
    /// `SKIP` with no blocking finding: every observed skip is approved.
    SkippedExcused,
    /// `NOTHING TO RUN` with no blocking finding: the selection was empty.
    NothingToRun,
    /// Any other state, or any state with a blocking finding.
    Unproved,
}

/// One plan cell of the slice, keyed exactly as the plan keys it.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
struct ProofCell {
    package: String,
    environment: String,
    gate: String,
    disposition: Disposition,
    /// The sorted, unique rule codes of every verdict finding about this cell,
    /// notes included; only a `block` code changes the disposition.
    findings: Vec<String>,
}

/// `coverage-proof.json`: the per-cell projection of the area verdict,
/// written beside the result document before the verdict is enforced.
///
/// `global_findings` are the blocking codes no plan cell owns (unplanned
/// completions, evidence for an unscheduled cell, an unreadable baseline,
/// a rollup without a plan); any entry invalidates the whole slice's coverage.
/// The producer call's own result is not judged here: the certifier reads it
/// from the run's job facts.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
struct CoverageProof {
    kind: String,
    schema_version: u32,
    cells: Vec<ProofCell>,
    global_findings: Vec<String>,
}

/// Project `rollup`'s verdict onto `plan_cells`, the plan cells of this slice.
///
/// `narrowed` names the cells carrying a `test_filter`. `global` seeds
/// `global_findings` with problems found before judging (for example an
/// unreadable baseline). A finding is owned by the cell its subject names,
/// `{key}` or `{key} :: {test}`, which is how every per-cell rule in
/// [`verdict`] spells it.
fn coverage_proof(
    rollup: &Rollup,
    baseline: &Baseline,
    today: Option<&str>,
    plan_cells: &[CellKey],
    narrowed: &BTreeSet<CellKey>,
    global: Vec<&'static str>,
) -> CoverageProof {
    let findings = verdict(rollup, baseline, today);
    let owner = |finding: &Finding| {
        plan_cells.iter().find(|key| {
            let key = key.to_string();
            finding.subject == key
                || finding.subject.strip_prefix(key.as_str()).is_some_and(|rest| rest.starts_with(" :: "))
        })
    };
    let mut global: BTreeSet<&'static str> = global.into_iter().collect();
    let mut owned: BTreeMap<&CellKey, Vec<&Finding>> = BTreeMap::new();
    for finding in &findings {
        match owner(finding) {
            Some(key) => owned.entry(key).or_default().push(finding),
            None if finding.severity == Severity::Block => {
                global.insert(finding.rule);
            }
            None => {}
        }
    }

    let mut cells: Vec<ProofCell> = plan_cells
        .iter()
        .map(|key| {
            let mine = owned.get(key).map(Vec::as_slice).unwrap_or_default();
            let blocked = mine.iter().any(|finding| finding.severity == Severity::Block);
            let state = rollup.cells.iter().find(|cell| &cell.key == key).map(|cell| cell.state);
            let disposition = match state {
                Some(CellState::Fail) => Disposition::Failed,
                Some(CellState::Missing) | None => Disposition::Missing,
                _ if blocked => Disposition::Unproved,
                Some(CellState::Pass) if narrowed.contains(key) => Disposition::ProvenNarrowed,
                Some(CellState::Pass) => Disposition::Proven,
                Some(CellState::AcceptedGap | CellState::PolicyGap) => Disposition::AcceptedGap,
                Some(CellState::Skip) => Disposition::SkippedExcused,
                Some(CellState::NothingToRun) => Disposition::NothingToRun,
                Some(CellState::NotScheduled) => Disposition::Unproved,
            };
            let codes: BTreeSet<&str> = mine.iter().map(|finding| finding.rule).collect();
            ProofCell {
                package: key.package.clone(),
                environment: key.environment.clone(),
                gate: key.tier.to_string(),
                disposition,
                findings: codes.into_iter().map(str::to_owned).collect(),
            }
        })
        .collect();
    cells.sort_by(|left, right| {
        (&left.package, &left.environment, &left.gate).cmp(&(&right.package, &right.environment, &right.gate))
    });
    CoverageProof {
        kind: COVERAGE_PROOF_KIND.to_owned(),
        schema_version: COVERAGE_PROOF_SCHEMA_VERSION,
        cells,
        global_findings: global.into_iter().map(str::to_owned).collect(),
    }
}

// ---------------------------------------------------------------------------
// Markdown rendering
// ---------------------------------------------------------------------------

/// Escape a value for a GFM pipe-table cell.
fn cell_text(value: &str) -> String {
    value.replace('|', "\\|").replace(['\n', '\r'], " ")
}

/// Render the package × environment × tier grid.
///
/// Plain GFM rather than the `renderable` Markdown tree renderer. `renderable`
/// would work — its tree renderer emits GFM pipe tables with correct cell
/// escaping — but reaching it means linking `renderable` (and, in this package,
/// `biscuit-terminal`) into the one CI job whose entire purpose is to be the
/// fast, always-runs required check, and whose only output target is GitHub's
/// own GFM renderer. Neither the terminal nor the browser fold is ever used
/// here, so the render tree buys nothing for the compile time it costs.
fn render_grid(rollup: &Rollup) -> String {
    let mut out = if rollup.area_scope.is_empty() {
        String::from("## CI rollup\n\n")
    } else {
        format!("## CI rollup — {}\n\n", rollup.area_scope.join(", "))
    };

    if rollup.scope_degraded {
        out.push_str(
            "> **Scope was inferred from the artifacts on disk.** A package that produced \
             nothing at all is invisible to an inferred scope, which is precisely the case \
             `MISSING` exists to catch. Pass `--scope`.\n\n",
        );
    }

    // Area is the reader's entry point and package the identity underneath it;
    // a document with no areas (the legacy policy path) renders one unnamed
    // group, which is the old layout exactly.
    let areas: BTreeSet<&str> = rollup
        .cells
        .iter()
        .map(|cell| cell.area.as_str())
        .collect();

    for area in &areas {
        let area_cells: Vec<&Cell> = rollup
            .cells
            .iter()
            .filter(|cell| cell.area == *area)
            .collect();
        if !area.is_empty() {
            out.push_str(&format!("### area `{}`\n\n", cell_text(area)));
        }
        let tiers: BTreeSet<Tier> = area_cells.iter().map(|cell| cell.key.tier.clone()).collect();

        for tier in &tiers {
            let cells: Vec<&&Cell> = area_cells
                .iter()
                .filter(|cell| &cell.key.tier == tier)
                .collect();
            let environments: BTreeSet<&String> =
                cells.iter().map(|cell| &cell.key.environment).collect();
            let packages: BTreeSet<&String> = cells.iter().map(|cell| &cell.key.package).collect();

            let heading = if area.is_empty() { "###" } else { "####" };
            out.push_str(&format!("{heading} {tier}\n\n| package |"));
            for environment in &environments {
                out.push_str(&format!(" {} |", cell_text(environment)));
            }
            out.push_str("\n| --- |");
            for _ in &environments {
                out.push_str(" --- |");
            }
            out.push('\n');

            for package in &packages {
                out.push_str(&format!("| `{}` |", cell_text(package)));
                for environment in &environments {
                    let found = cells.iter().find(|cell| {
                        cell.key.package == **package && cell.key.environment == **environment
                    });
                    let text = match found {
                        Some(cell) => grid_text(cell),
                        None => CellState::NotScheduled.label().to_owned(),
                    };
                    out.push_str(&format!(" {} |", cell_text(&text)));
                }
                out.push('\n');
            }
            out.push('\n');
        }
    }

    out.push_str(
        "Cells read `STATE pass/fail/skip`; a result produced off this run names its \
         origin.\n\n",
    );

    let reused: Vec<&Cell> = rollup
        .cells
        .iter()
        .filter(|cell| cell.origin.is_reused())
        .collect();
    if !reused.is_empty() {
        out.push_str(
            "### Reused results\n\nNo test runner started for these cells. Their evidence \
             names its source, including the exact inbox commit or durable revision when available.\n\n\
             | cell | origin | measurements | evidence |\n| --- | --- | --- | --- |\n",
        );
        for cell in reused {
            let evidence = cell.evidence.clone().unwrap_or_default();
            out.push_str(&format!(
                "| `{}` | {} | {} | `{}`{} |\n",
                cell_text(&cell.key.to_string()),
                cell_text(cell.lint_credit.as_deref().unwrap_or(cell.origin.label())),
                cell_text(&evidence.measurements),
                cell_text(&evidence.locator()),
                if evidence.host.is_empty() {
                    String::new()
                } else {
                    format!(" ({})", cell_text(&evidence.host))
                },
            ));
        }
        out.push('\n');
    }

    out.push_str(&render_build_provenance(rollup));

    let accepted: Vec<&Cell> = rollup
        .cells
        .iter()
        .filter(|cell| cell.state == CellState::AcceptedGap)
        .collect();
    if !accepted.is_empty() {
        out.push_str(
            "### Accepted policy gaps\n\nNeither a pass nor a test failure: the \
             environment cannot host the tier, and the absence is owned and dated.\n\n\
             | cell | owner | expires | reason | policy | closed by |\n\
             | --- | --- | --- | --- | --- | --- |\n",
        );
        for cell in accepted {
            let gap = cell.declared_gap.clone().unwrap_or_else(|| DeclaredGap {
                owner: String::new(),
                reason: "no governing policy entry".to_owned(),
                expiry: String::new(),
                capability: String::new(),
                policy: String::new(),
                closes: String::new(),
            });
            out.push_str(&format!(
                "| `{}` | {} | {} | {} | `{}` | {} |\n",
                cell_text(&cell.key.to_string()),
                cell_text(gap.owner_or_unassigned()),
                cell_text(if gap.expiry.is_empty() {
                    "no expiry"
                } else {
                    gap.expiry.as_str()
                }),
                cell_text(&gap.reason),
                cell_text(gap.policy_link()),
                cell_text(if gap.closes.is_empty() {
                    "unscheduled"
                } else {
                    gap.closes.as_str()
                }),
            ));
        }
        out.push_str(&format!("\n{REVOCATION_INSTRUCTIONS}.\n\n"));
    }

    let seams: Vec<&Cell> = rollup
        .cells
        .iter()
        .filter(|cell| !cell.dependents.is_empty())
        .collect();
    if !seams.is_empty() {
        out.push_str(
            "### Compiled dependents\n\nUnchanged direct reverse dependencies compiled \
             inside the changed package's own check cell; they are scheduled nowhere \
             else, and a break here belongs to this area.\n\n\
             | cell | state | also compiled |\n| --- | --- | --- |\n",
        );
        for cell in seams {
            out.push_str(&format!(
                "| `{}` | {} | {} dependent(s): {} |\n",
                cell_text(&cell.key.to_string()),
                cell.state.label(),
                cell.dependents.len(),
                cell_text(&cell.dependents.join(", ")),
            ));
        }
        out.push('\n');
    }

    // Green-reading cells the verdict will refuse for want of their producer's
    // proof. Their state is still what the evidence showed, so without this
    // table the grid would read clean over a blocked area.
    let unproven: Vec<&Cell> = rollup
        .cells
        .iter()
        .filter(|cell| !cell.state.blocks())
        .filter(|cell| cell.completion.as_ref().is_some_and(|completion| !completion.proven()))
        .collect();
    if !unproven.is_empty() || !rollup.unplanned_completions.is_empty() {
        out.push_str(
            "### Unproven executions\n\nThe producer's completion record is absent, \
             invalid, or does not match this run's plan and artifacts, so nothing \
             certifies that these cells ran what their listing expected.\n\n\
             | cell | state | why |\n| --- | --- | --- |\n",
        );
        for cell in unproven {
            let problems = cell
                .completion
                .as_ref()
                .map(|completion| completion.problems.join("; "))
                .unwrap_or_default();
            out.push_str(&format!(
                "| `{}` | {} | {} |\n",
                cell_text(&cell.key.to_string()),
                cell.state.label(),
                cell_text(&problems)
            ));
        }
        for entry in &rollup.unplanned_completions {
            out.push_str(&format!(
                "| `{}` | — | a completion record for a cell the plan did not execute |\n",
                cell_text(&entry.artifact)
            ));
        }
        out.push('\n');
    }

    let blocking: Vec<&Cell> = rollup
        .cells
        .iter()
        .filter(|cell| cell.state.blocks())
        .collect();
    if blocking.is_empty() {
        out.push_str("No cell fails the summary gate.\n");
    } else {
        out.push_str("### Cells failing the summary gate\n\n| cell | state | why |\n| --- | --- | --- |\n");
        for cell in blocking {
            out.push_str(&format!(
                "| `{}` | {} | {} |\n",
                cell_text(&cell.key.to_string()),
                cell.state.label(),
                cell_text(&why(cell))
            ));
        }
        out.push('\n');
    }

    out
}

/// A duration in seconds, or an em dash when nothing measured it.
///
/// Zero is a measurement — a stage that finished inside one clock tick — and
/// renders as `0s`. Only an absent measurement is blank.
fn seconds_text(value: Option<u64>) -> String {
    match value {
        Some(seconds) => format!("{seconds}s"),
        None => "—".to_owned(),
    }
}

/// A millisecond duration rendered in seconds, to one decimal.
fn ms_text(value: Option<u64>) -> String {
    match value {
        Some(ms) => format!("{:.1}s", ms as f64 / 1000.0),
        None => "—".to_owned(),
    }
}

/// Where every executing cell's binaries came from, and what reaching them
/// cost.
///
/// Two tables, because they answer two questions and neither is a result cell.
/// The first is the consumer's view — the planned key, realized digest, and
/// producer the reporting contract requires each executing test cell to
/// display, beside its own transfer, verification, extraction, and execution
/// windows. The second is the owner's: what its queue, compile-and-archive,
/// and upload stages cost, and how it concluded.
fn render_build_provenance(rollup: &Rollup) -> String {
    let mut out = String::new();

    let executed: Vec<(&Cell, &CellBuild)> = rollup
        .cells
        .iter()
        .filter_map(|cell| cell.build.as_ref().map(|build| (cell, build)))
        .collect();
    if !executed.is_empty() {
        out.push_str(
            "### Build provenance\n\nEvery cell here ran a producer's archive and compiled \
             nothing. Transfer, verification, extraction, and execution are reported \
             apart, so no setup cost is folded into test time.\n\n\
             | cell | build | realized digest | producer | download | verify | extract | \
             execute |\n| --- | --- | --- | --- | --- | --- | --- | --- |\n",
        );
        for (cell, build) in executed {
            let timings = build.timings;
            out.push_str(&format!(
                "| `{}` | `{}` | `{}` | {} | {} | {} | {} | {} |\n",
                cell_text(&cell.key.to_string()),
                cell_text(&build.key),
                cell_text(&build.digest),
                cell_text(&build.producer),
                seconds_text(timings.and_then(|entry| entry.download_seconds)),
                seconds_text(timings.and_then(|entry| entry.verify_seconds)),
                ms_text(timings.and_then(|entry| entry.extract_ms)),
                seconds_text(timings.and_then(|entry| entry.execute_seconds)),
            ));
        }
        out.push('\n');
    }

    if !rollup.builds.is_empty() {
        out.push_str(
            "### Build records\n\nOne immutable compile per planned key. A record is \
             plumbing, never a result cell: it is not baselined, and a cell it blocks \
             reports that under its own identity above.\n\n\
             | build | package | producer | result | queue | compile+archive | upload |\n\
             | --- | --- | --- | --- | --- | --- | --- |\n",
        );
        for build in &rollup.builds {
            out.push_str(&format!(
                "| `{}` | `{}` | {} | {} | {} | {} | {} |\n",
                cell_text(&build.key),
                cell_text(&build.package),
                cell_text(&build.producer),
                cell_text(&if build.stage.is_empty() {
                    build.result.clone()
                } else {
                    format!("{} ({})", build.result, build.stage)
                }),
                seconds_text(build.stage_seconds.and_then(|entry| entry.queue_seconds)),
                ms_text(build.timings.map(|entry| entry.compile_archive_ms)),
                seconds_text(build.stage_seconds.and_then(|entry| entry.upload_seconds)),
            ));
        }
        out.push('\n');
    }

    out
}

/// One grid cell: its state, its counts, and — when the result did not come
/// from this run — where it did come from.
fn grid_text(cell: &Cell) -> String {
    match cell.state {
        CellState::NotScheduled | CellState::NothingToRun | CellState::AcceptedGap => {
            cell.state.label().to_owned()
        }
        _ => {
            let origin = if cell.origin.is_reused() {
                format!(" ({})", cell.origin)
            } else {
                String::new()
            };
            let tally = match &cell.counts {
                Some(counts) => {
                    format!("{}/{}/{}", counts.passed, counts.bad(), counts.skipped)
                }
                None => UNRECORDED.to_owned(),
            };
            format!("{} {tally}{origin}", cell.state.label())
        }
    }
}

/// One line explaining why a cell is in the state it is in. Failing test
/// identities are the answer when there are any; the classifier's reasons are
/// the answer when there are not.
fn why(cell: &Cell) -> String {
    const SHOWN: usize = 5;
    let mut parts = cell.reasons.clone();

    if !cell.failed_tests.is_empty() {
        let mut listed = cell
            .failed_tests
            .iter()
            .take(SHOWN)
            .cloned()
            .collect::<Vec<_>>()
            .join(", ");
        if cell.failed_tests.len() > SHOWN {
            listed.push_str(&format!(" (+{} more)", cell.failed_tests.len() - SHOWN));
        }
        parts.push(format!("failing: {listed}"));
    }

    if parts.is_empty() {
        match &cell.counts {
            Some(counts) => format!(
                "{} pass / {} fail / {} skip",
                counts.passed,
                counts.bad(),
                counts.skipped
            ),
            None => format!("{UNRECORDED} (nothing measured this cell's tests)"),
        }
    } else {
        parts.join("; ")
    }
}

fn render_verdict(findings: &[Finding], blocked: bool) -> String {
    let mut out = String::from("## CI verdict\n\n");
    out.push_str(if blocked {
        "**BLOCKED** — this run must not merge.\n\n"
    } else {
        "**CLEAR** — every required cell passed or is covered by an exact skip budget or \
         an owned and unexpired policy gap.\n\n"
    });

    if findings.is_empty() {
        out.push_str("No findings.\n");
        return out;
    }

    out.push_str("| severity | rule | subject | detail |\n| --- | --- | --- | --- |\n");
    for finding in findings {
        out.push_str(&format!(
            "| {} | `{}` | `{}` | {} |\n",
            match finding.severity {
                Severity::Block => "BLOCK",
                Severity::Note => "note",
            },
            cell_text(finding.rule),
            cell_text(&finding.subject),
            cell_text(&finding.detail),
        ));
    }
    out
}

// ---------------------------------------------------------------------------
// Dates (expiry evaluation without a date dependency)
// ---------------------------------------------------------------------------

/// Today in UTC as `YYYY-MM-DD`.
fn today_utc() -> Option<String> {
    let secs = SystemTime::now().duration_since(UNIX_EPOCH).ok()?.as_secs();
    let (year, month, day) = civil_from_days((secs / 86_400) as i64);
    Some(format!("{year:04}-{month:02}-{day:02}"))
}

/// Days-since-epoch to a proleptic Gregorian date (Howard Hinnant's algorithm).
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m as u32, d as u32)
}

// ---------------------------------------------------------------------------
// Compare: is this branch worse than its base?
// ---------------------------------------------------------------------------

/// A cell observed in both runs, with the failure identities that moved.
#[derive(Clone, Debug)]
struct CellDelta {
    key: CellKey,
    base_state: CellState,
    head_state: CellState,
    /// Failing on head, not on base.
    new_failures: Vec<String>,
    /// Failing on base, not on head.
    fixed_failures: Vec<String>,
    /// Failing on both.
    shared_failures: usize,
}

impl CellDelta {
    /// Whether this cell got worse.
    ///
    /// A state that starts blocking is a regression even with no named test:
    /// `MISSING` and `POLICY GAP` carry no `failed_tests`, so identity-set
    /// comparison alone would score a cell that stopped reporting as unchanged.
    fn regressed(&self) -> bool {
        !self.new_failures.is_empty() || (self.head_state.blocks() && !self.base_state.blocks())
    }

    fn changed(&self) -> bool {
        self.regressed() || !self.fixed_failures.is_empty() || self.base_state != self.head_state
    }
}

/// A cell that carries no comparable evidence, and why.
///
/// Kept as data rather than dropped: a PR that schedules a narrower scope than
/// its base is the normal case, and silently omitting those cells would read as
/// "no difference" when the truth is "not measured".
#[derive(Clone, Debug)]
struct Incomparable {
    key: CellKey,
    reason: String,
}

#[derive(Debug, Default)]
struct Comparison {
    changed: Vec<CellDelta>,
    unchanged: usize,
    incomparable: Vec<Incomparable>,
}

impl Comparison {
    fn regressed(&self) -> bool {
        self.changed.iter().any(CellDelta::regressed)
    }
}

/// Compare two result documents cell by cell.
///
/// Comparison is keyed on `{package, environment, tier}` and on test
/// *identity*, aggregated to the cell first so the result is stable across
/// changes in how a suite's tests are distributed.
fn compare(base: &Rollup, head: &Rollup) -> Comparison {
    let base_cells: BTreeMap<&CellKey, &Cell> =
        base.cells.iter().map(|cell| (&cell.key, cell)).collect();
    let head_cells: BTreeMap<&CellKey, &Cell> =
        head.cells.iter().map(|cell| (&cell.key, cell)).collect();

    let mut result = Comparison::default();
    let keys: BTreeSet<&CellKey> = base_cells.keys().chain(head_cells.keys()).copied().collect();

    for key in keys {
        let (base_cell, head_cell) = match (base_cells.get(key), head_cells.get(key)) {
            (Some(b), Some(h)) => (*b, *h),
            (None, Some(_)) => {
                result.incomparable.push(Incomparable {
                    key: key.clone(),
                    reason: "absent from the base run".into(),
                });
                continue;
            }
            (Some(_), None) => {
                result.incomparable.push(Incomparable {
                    key: key.clone(),
                    reason: "absent from the head run".into(),
                });
                continue;
            }
            (None, None) => continue,
        };

        let unscheduled = match (
            base_cell.state == CellState::NotScheduled,
            head_cell.state == CellState::NotScheduled,
        ) {
            (true, true) => Some("not scheduled on either side"),
            (true, false) => Some("not scheduled on base"),
            (false, true) => Some("not scheduled on head"),
            (false, false) => None,
        };
        if let Some(reason) = unscheduled {
            result.incomparable.push(Incomparable {
                key: key.clone(),
                reason: reason.to_owned(),
            });
            continue;
        }

        let base_failures: BTreeSet<&str> =
            base_cell.failed_tests.iter().map(String::as_str).collect();
        let head_failures: BTreeSet<&str> =
            head_cell.failed_tests.iter().map(String::as_str).collect();

        let delta = CellDelta {
            key: key.clone(),
            base_state: base_cell.state,
            head_state: head_cell.state,
            new_failures: head_failures
                .difference(&base_failures)
                .map(|t| (*t).to_owned())
                .collect(),
            fixed_failures: base_failures
                .difference(&head_failures)
                .map(|t| (*t).to_owned())
                .collect(),
            shared_failures: base_failures.intersection(&head_failures).count(),
        };

        if delta.changed() {
            result.changed.push(delta);
        } else {
            result.unchanged += 1;
        }
    }

    result
}

fn render_comparison(comparison: &Comparison, base: &Rollup, head: &Rollup) -> String {
    let mut out = String::new();
    let describe = |rollup: &Rollup| match &rollup.run_id {
        Some(id) => format!("run {id}"),
        None => "unidentified run".to_owned(),
    };

    out.push_str("\n## CI comparison\n\n");
    out.push_str(&format!(
        "base: {} · head: {}\n\n",
        describe(base),
        describe(head)
    ));

    if comparison.regressed() {
        out.push_str("**REGRESSED** — the head run fails something its base does not.\n\n");
    } else {
        out.push_str(
            "**CLEAR** — the head run introduces no failure absent from its base.\n\n",
        );
    }

    let new_failures: Vec<_> = comparison
        .changed
        .iter()
        .flat_map(|d| d.new_failures.iter().map(move |t| (&d.key, t)))
        .collect();
    if !new_failures.is_empty() {
        out.push_str(&format!("### New failures ({})\n\n", new_failures.len()));
        out.push_str("| cell | test |\n|---|---|\n");
        for (key, test) in &new_failures {
            out.push_str(&format!("| `{key}` | `{test}` |\n"));
        }
        out.push('\n');
    }

    let state_regressions: Vec<_> = comparison
        .changed
        .iter()
        .filter(|d| d.head_state.blocks() && !d.base_state.blocks())
        .collect();
    if !state_regressions.is_empty() {
        out.push_str(&format!(
            "### Cell state regressions ({})\n\n",
            state_regressions.len()
        ));
        out.push_str("| cell | base | head |\n|---|---|---|\n");
        for delta in &state_regressions {
            out.push_str(&format!(
                "| `{}` | {} | {} |\n",
                delta.key, delta.base_state, delta.head_state
            ));
        }
        out.push('\n');
    }

    // Per-cell counts, not identities. The fixed set is routinely in the
    // hundreds when the base is even slightly stale, and every row of it is
    // something the reader is NOT being asked to act on.
    let fixed_total: usize = comparison.changed.iter().map(|d| d.fixed_failures.len()).sum();
    if fixed_total > 0 {
        out.push_str(&format!("### No longer failing ({fixed_total})\n\n"));
        out.push_str("| cell | count |\n|---|---|\n");
        for delta in comparison.changed.iter().filter(|d| !d.fixed_failures.is_empty()) {
            out.push_str(&format!(
                "| `{}` | {} |\n",
                delta.key,
                delta.fixed_failures.len()
            ));
        }
        out.push_str(
            "\nAttributable to the head branch only if the base is its merge-base. A base older than the branch also credits it with everything `main` fixed in between.\n\n",
        );
    }

    let carried: usize = comparison.changed.iter().map(|d| d.shared_failures).sum();
    if carried > 0 {
        out.push_str(&format!(
            "Pre-existing failures carried by changed cells: {carried} (unchanged, not this branch's).\n\n"
        ));
    }

    if !comparison.incomparable.is_empty() {
        out.push_str(&format!(
            "### Not comparable ({})\n\n",
            comparison.incomparable.len()
        ));
        out.push_str("These cells produced evidence on only one side, usually because the two runs scheduled different scopes. They are neither new nor fixed.\n\n");
        out.push_str("| cell | reason |\n|---|---|\n");
        for entry in &comparison.incomparable {
            out.push_str(&format!("| `{}` | {} |\n", entry.key, entry.reason));
        }
        out.push('\n');
    }

    out.push_str(&format!(
        "{} cell(s) identical between the two runs.\n",
        comparison.unchanged
    ));

    out
}

// ---------------------------------------------------------------------------
// Evidence coverage (advisory)
// ---------------------------------------------------------------------------

/// The `ci-evidence-advisory` generation `summarize` reads. The contract is
/// `evidence-client/docs/contracts.md#ci-evidence-advisory`; this tool links
/// no monorepo crate, so this is a second reader of it, held to the writer's
/// own reader by the fixture both accept
/// (`scripts/ci/fixtures/ci-evidence-advisory/`).
const ADVISORY_KIND: &str = "ci-evidence-advisory";
const ADVISORY_SCHEMA_VERSION: u64 = 1;
/// `evidence_client::qualification::FRESHNESS_ROUNDS`.
const ADVISORY_ROUNDS: u64 = 3;
const ADVISORY_ENVIRONMENTS: [&str; 4] = ["ubuntu-latest", "windows-latest", "macos-latest", "wsl2-ubuntu"];
const ADVISORY_GATES: [&str; 5] = ["lint", "check", "L1", "L2", "browser"];
const ADVISORY_OUTAGES: [&str; 3] = ["not-configured", "read-failed", "changed-every-round"];
/// The verifier's typed outcomes, in the report's column order.
const ADVISORY_OUTCOMES: [&str; 6] = ["passed", "failed", "conflict", "unproved", "unavailable", "accepted-gap"];
const ADVISORY_ROOT_FIELDS: [&str; 9] =
    ["kind", "schema_version", "plan_sha256", "head", "scope", "rounds", "sources", "consulted", "outcomes"];
const ADVISORY_OUTCOME_FIELDS: [&str; 6] = ["package", "environment", "gate", "dispatch", "outcome", "reason"];

/// The `summarize` flags that describe evidence coverage. Any of them asks for
/// the coverage section even when the plan states no requirements.
const EVIDENCE_FLAGS: [&str; 5] =
    ["evidence-advisory", "evidence-authority", "evidence-unavailable", "pr-admitted-head", "pr-live-head"];

type JsonObject = serde_json::Map<String, serde_json::Value>;

/// One located problem in an advisory. `rule` is a literal of this file and
/// `pointer` is built from contract field names and indices, so neither can
/// carry a value read from the document into a log or the report.
#[derive(Clone, Debug, PartialEq, Eq)]
struct AdvisoryProblem {
    pointer: String,
    rule: &'static str,
}

impl fmt::Display for AdvisoryProblem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let at = if self.pointer.is_empty() { "the document" } else { self.pointer.as_str() };
        write!(f, "{at}: {}", self.rule)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum SourceStatus {
    Available,
    /// A reason code from [`ADVISORY_OUTAGES`].
    Unavailable(String),
}

/// One `{package, environment, gate}` an advisory reports on.
#[derive(Clone, Debug, PartialEq, Eq)]
struct AdvisoryCell {
    package: String,
    environment: String,
    gate: String,
    /// Whether the plan dispatches the cell, rather than only requiring it.
    dispatch: bool,
}

impl AdvisoryCell {
    fn key(&self) -> (&str, &str, &str) {
        (&self.package, &self.environment, &self.gate)
    }
}

/// A validated advisory, read against the plan it reports on.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Advisory {
    scope: String,
    rounds: u64,
    durable: SourceStatus,
    inbox: SourceStatus,
    /// `(key, ETag)`; `None` is an index that was absent when read.
    indexes: Vec<(String, Option<String>)>,
    /// `(ref, commit)`.
    inbox_refs: Vec<(String, String)>,
    /// Exactly [`advisory_requirements`] of that plan, each with its outcome
    /// from [`ADVISORY_OUTCOMES`].
    outcomes: Vec<(AdvisoryCell, &'static str)>,
}

/// What a reporting plan requires evidence for, in the order its advisory
/// reports it: the dispatch cells in plan order, then the other reporting
/// requirements in requirement order
/// (`evidence_client::qualification::Plan::evaluation_plan`).
fn advisory_requirements(plan: &ResolvedPlan) -> Vec<AdvisoryCell> {
    let mut cells: Vec<AdvisoryCell> = plan
        .cells
        .iter()
        .map(|cell| AdvisoryCell {
            package: cell.package.clone(),
            environment: cell.environment.clone(),
            gate: cell.gate.clone(),
            dispatch: true,
        })
        .collect();
    for row in &plan.reporting_requirements {
        let key = (row.package.as_str(), row.environment.as_str(), row.gate.as_str());
        if !cells.iter().any(|cell| cell.key() == key) {
            cells.push(AdvisoryCell {
                package: row.package.clone(),
                environment: row.environment.clone(),
                gate: row.gate.clone(),
                dispatch: false,
            });
        }
    }
    cells
}

fn is_hex(text: &str, length: usize) -> bool {
    text.len() == length && text.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

/// The writer's plain-spelling rule (`qualification::advisory::plain`).
fn is_plain(text: &str, limit: usize, extra: &[u8]) -> bool {
    !text.is_empty()
        && text.len() <= limit
        && !text.contains("..")
        && text.bytes().all(|byte| byte.is_ascii_alphanumeric() || extra.contains(&byte))
}

fn is_plain_ref(text: &str) -> bool {
    text.starts_with("refs/") && !text.contains("//") && is_plain(text, 255, b"._/-")
}

fn is_plain_key(text: &str) -> bool {
    is_plain(text, 1024, b"._/=%-")
}

fn is_plain_etag(text: &str) -> bool {
    is_plain(text, 256, b"\"/:._+=-")
}

/// Lowercase letters, digits, and inner hyphens, at most 64 bytes.
fn is_reason_code(text: &str) -> bool {
    !text.is_empty()
        && text.len() <= 64
        && !text.starts_with('-')
        && !text.ends_with('-')
        && text.bytes().all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
}

fn is_scope(text: &str) -> bool {
    text == "main"
        || text.strip_prefix("prs/").is_some_and(|number| {
            !number.is_empty() && !number.starts_with('0') && number.bytes().all(|byte| byte.is_ascii_digit())
        })
        || text.strip_prefix("branches/").is_some_and(|digest| is_hex(digest, 64))
}

/// Reads advisory bytes against the version 11 `plan` they report on: strict
/// JSON, the contract's closed field set at every level, and exactly the
/// plan's requirements in order.
///
/// ## Errors
///
/// Every located problem found; never empty.
fn read_advisory(bytes: &[u8], plan: &ResolvedPlan) -> std::result::Result<Advisory, Vec<AdvisoryProblem>> {
    let Ok(value) = strict_json::load(bytes) else {
        // The loader's message can quote a duplicated key, so only the fact
        // that the document is not one strict JSON value is kept.
        return Err(vec![AdvisoryProblem {
            pointer: String::new(),
            rule: "must be exactly one JSON value with no duplicate key",
        }]);
    };
    let mut reader = AdvisoryReader::default();
    let advisory = reader.root(&value, plan);
    match advisory {
        Some(advisory) if reader.problems.is_empty() => Ok(advisory),
        _ if reader.problems.is_empty() => {
            Err(vec![AdvisoryProblem { pointer: String::new(), rule: "is not a valid advisory" }])
        }
        _ => Err(reader.problems),
    }
}

#[derive(Default)]
struct AdvisoryReader {
    problems: Vec<AdvisoryProblem>,
}

impl AdvisoryReader {
    fn problem(&mut self, pointer: impl Into<String>, rule: &'static str) {
        self.problems.push(AdvisoryProblem { pointer: pointer.into(), rule });
    }

    /// Every missing field and any unknown one; every field is required.
    fn closed(&mut self, object: &JsonObject, pointer: &str, fields: &[&str]) {
        for name in fields {
            if !object.contains_key(*name) {
                self.problem(format!("{pointer}/{name}"), "is required");
            }
        }
        if object.keys().any(|key| !fields.contains(&key.as_str())) {
            self.problem(pointer, "has a field the contract does not define");
        }
    }

    /// A present string member satisfying `valid`; a missing one is reported
    /// by [`Self::closed`].
    fn text<'a>(
        &mut self,
        object: &'a JsonObject,
        pointer: &str,
        name: &str,
        valid: impl Fn(&str) -> bool,
        rule: &'static str,
    ) -> Option<&'a str> {
        match object.get(name)?.as_str() {
            Some(text) if valid(text) => Some(text),
            _ => {
                self.problem(format!("{pointer}/{name}"), rule);
                None
            }
        }
    }

    fn object<'a>(&mut self, value: Option<&'a serde_json::Value>, pointer: &str) -> Option<&'a JsonObject> {
        let object = value?.as_object();
        if object.is_none() {
            self.problem(pointer, "must be an object");
        }
        object
    }

    /// A present list's members, each with its pointer; `None` when it or
    /// any member is not an object, each such member reported.
    fn objects<'a>(
        &mut self,
        value: Option<&'a serde_json::Value>,
        pointer: &str,
    ) -> Option<Vec<(String, &'a JsonObject)>> {
        let Some(items) = value?.as_array() else {
            self.problem(pointer, "must be a list");
            return None;
        };
        let mut all = Some(Vec::with_capacity(items.len()));
        for (index, item) in items.iter().enumerate() {
            let at = format!("{pointer}/{index}");
            match (item.as_object(), all.as_mut()) {
                (Some(object), Some(all)) => all.push((at, object)),
                (Some(_), None) => {}
                (None, _) => {
                    self.problem(at, "must be an object");
                    all = None;
                }
            }
        }
        all
    }

    fn root(&mut self, value: &serde_json::Value, plan: &ResolvedPlan) -> Option<Advisory> {
        let Some(root) = value.as_object() else {
            self.problem("", "must be a JSON object");
            return None;
        };
        self.closed(root, "", &ADVISORY_ROOT_FIELDS);
        if root.get("kind").and_then(serde_json::Value::as_str) != Some(ADVISORY_KIND) {
            self.problem("/kind", "must be ci-evidence-advisory");
        }
        if root.get("schema_version").and_then(serde_json::Value::as_u64) != Some(ADVISORY_SCHEMA_VERSION) {
            self.problem("/schema_version", "must be the integer 1");
        }
        // Format only: the reporting job reads the plan after the scope job's
        // evidence overlay rewrote it, so these are not the bytes the verifier
        // hashed. The overlay never adds or removes a cell, so the exact
        // requirement set `outcomes` must match is what binds the two.
        self.text(root, "", "plan_sha256", |text| is_hex(text, 64), "must be 64 lowercase hex digits");
        let head = self.text(root, "", "head", |text| is_hex(text, 40), "must be a 40-digit lowercase commit ID");
        if head.is_some_and(|head| head != plan.head) {
            self.problem("/head", "must be the head of the plan this report reads");
        }
        let scope = self.text(root, "", "scope", is_scope, "must be main, prs/<number>, or branches/<64 hex digits>");
        let rounds = match root.get("rounds") {
            None => None,
            Some(value) => match value.as_u64() {
                Some(rounds) if rounds <= ADVISORY_ROUNDS => Some(rounds),
                _ => {
                    self.problem("/rounds", "must be an integer from 0 to 3");
                    None
                }
            },
        };
        let sources = self.sources(root.get("sources"));
        let consulted = self.consulted(root.get("consulted"));
        let outcomes = self.outcomes(root.get("outcomes"), plan);
        let (durable, inbox) = sources?;
        let (indexes, inbox_refs) = consulted?;
        Some(Advisory {
            scope: scope?.to_owned(),
            rounds: rounds?,
            durable,
            inbox,
            indexes,
            inbox_refs,
            outcomes: outcomes?,
        })
    }

    fn sources(&mut self, value: Option<&serde_json::Value>) -> Option<(SourceStatus, SourceStatus)> {
        let sources = self.object(value, "/sources")?;
        self.closed(sources, "/sources", &["durable", "inbox"]);
        let durable = self.source(sources.get("durable"), "/sources/durable");
        let inbox = self.source(sources.get("inbox"), "/sources/inbox");
        Some((durable?, inbox?))
    }

    fn source(&mut self, value: Option<&serde_json::Value>, at: &str) -> Option<SourceStatus> {
        let source = self.object(value, at)?;
        self.closed(source, at, &["state", "reason"]);
        let (state, reason) = (source.get("state")?, source.get("reason")?);
        match (state.as_str(), reason) {
            (Some("available"), serde_json::Value::Null) => Some(SourceStatus::Available),
            (Some("available"), _) => {
                self.problem(format!("{at}/reason"), "must be null for an available source");
                None
            }
            (Some("unavailable"), serde_json::Value::String(code)) if ADVISORY_OUTAGES.contains(&code.as_str()) => {
                Some(SourceStatus::Unavailable(code.clone()))
            }
            (Some("unavailable"), _) => {
                self.problem(
                    format!("{at}/reason"),
                    "must be not-configured, read-failed, or changed-every-round for an unavailable source",
                );
                None
            }
            _ => {
                self.problem(format!("{at}/state"), "must be available or unavailable");
                None
            }
        }
    }

    #[allow(clippy::type_complexity)]
    fn consulted(
        &mut self,
        value: Option<&serde_json::Value>,
    ) -> Option<(Vec<(String, Option<String>)>, Vec<(String, String)>)> {
        let consulted = self.object(value, "/consulted")?;
        self.closed(consulted, "/consulted", &["indexes", "inbox"]);
        let indexes = self.objects(consulted.get("indexes"), "/consulted/indexes").and_then(|entries| {
            let mut all = Some(Vec::with_capacity(entries.len()));
            for (at, entry) in entries {
                self.closed(entry, &at, &["key", "etag"]);
                let key = self.text(entry, &at, "key", is_plain_key, "must be a plain object key");
                let etag = match entry.get("etag") {
                    None => None,
                    Some(serde_json::Value::Null) => Some(None),
                    Some(_) => self
                        .text(entry, &at, "etag", is_plain_etag, "must be a plain ETag, or null for an absent index")
                        .map(Some),
                };
                match (key, etag, all.as_mut()) {
                    (Some(key), Some(etag), Some(all)) => all.push((key.to_owned(), etag.map(str::to_owned))),
                    _ => all = None,
                }
            }
            all
        });
        let inbox = self.objects(consulted.get("inbox"), "/consulted/inbox").and_then(|entries| {
            let mut all = Some(Vec::with_capacity(entries.len()));
            for (at, entry) in entries {
                self.closed(entry, &at, &["ref", "commit"]);
                let reference = self.text(entry, &at, "ref", is_plain_ref, "must be a plain refs/ name");
                let commit =
                    self.text(entry, &at, "commit", |text| is_hex(text, 40), "must be a 40-digit lowercase commit ID");
                match (reference, commit, all.as_mut()) {
                    (Some(reference), Some(commit), Some(all)) => all.push((reference.to_owned(), commit.to_owned())),
                    _ => all = None,
                }
            }
            all
        });
        let ascending = |keys: &mut dyn Iterator<Item = &String>| {
            let keys: Vec<&String> = keys.collect();
            keys.windows(2).all(|pair| pair[0] < pair[1])
        };
        if indexes.as_ref().is_some_and(|list| !ascending(&mut list.iter().map(|(key, _)| key))) {
            self.problem("/consulted/indexes", "must be sorted by key with no key repeated");
        }
        if inbox.as_ref().is_some_and(|list| !ascending(&mut list.iter().map(|(reference, _)| reference))) {
            self.problem("/consulted/inbox", "must be sorted by ref with no ref repeated");
        }
        Some((indexes?, inbox?))
    }

    fn outcomes(
        &mut self,
        value: Option<&serde_json::Value>,
        plan: &ResolvedPlan,
    ) -> Option<Vec<(AdvisoryCell, &'static str)>> {
        let entries = self.objects(value, "/outcomes")?;
        if !reports(plan.schema_version) {
            self.problem("/outcomes", "has no requirements to report: only a version 11 or 13 plan states them");
            return None;
        }
        let mut all = Some(Vec::with_capacity(entries.len()));
        for (at, entry) in entries {
            self.closed(entry, &at, &ADVISORY_OUTCOME_FIELDS);
            let package = self.text(entry, &at, "package", |text| !text.is_empty(), "must be a package name");
            let environment = self.text(
                entry,
                &at,
                "environment",
                |text| ADVISORY_ENVIRONMENTS.contains(&text),
                "must be a known environment",
            );
            let gate = self.text(entry, &at, "gate", |text| ADVISORY_GATES.contains(&text), "must be a known gate");
            let dispatch = match entry.get("dispatch") {
                None => None,
                Some(serde_json::Value::Bool(flag)) => Some(*flag),
                Some(_) => {
                    self.problem(format!("{at}/dispatch"), "must be a boolean");
                    None
                }
            };
            let outcome = match entry.get("outcome") {
                None => None,
                Some(value) => {
                    let parsed = value.as_str().and_then(|text| ADVISORY_OUTCOMES.into_iter().find(|known| *known == text));
                    if parsed.is_none() {
                        self.problem(
                            format!("{at}/outcome"),
                            "must be passed, failed, conflict, unproved, unavailable, or accepted-gap",
                        );
                    }
                    parsed
                }
            };
            let reason = match (outcome, entry.get("reason")) {
                (_, None) => None,
                (Some("passed"), Some(serde_json::Value::Null)) => Some(()),
                (Some("passed"), Some(_)) => {
                    self.problem(format!("{at}/reason"), "must be null for a passed outcome");
                    None
                }
                (_, Some(serde_json::Value::String(_))) => {
                    self.text(entry, &at, "reason", is_reason_code, "must be a reason code").map(drop)
                }
                (_, Some(_)) => {
                    self.problem(format!("{at}/reason"), "must be a reason code for an outcome that did not pass");
                    None
                }
            };
            match (package, environment, gate, dispatch, outcome, reason, all.as_mut()) {
                (Some(package), Some(environment), Some(gate), Some(dispatch), Some(outcome), Some(()), Some(all)) => {
                    let cell = AdvisoryCell {
                        package: package.to_owned(),
                        environment: environment.to_owned(),
                        gate: gate.to_owned(),
                        dispatch,
                    };
                    all.push((cell, outcome));
                }
                _ => all = None,
            }
        }
        let all = all?;
        let expected = advisory_requirements(plan);
        for (index, (cell, _)) in all.iter().enumerate() {
            let at = format!("/outcomes/{index}");
            if all[..index].iter().any(|(earlier, _)| earlier.key() == cell.key()) {
                self.problem(at, "reports a requirement an earlier outcome reports");
                continue;
            }
            match expected.iter().find(|required| required.key() == cell.key()) {
                None => self.problem(at, "reports a cell that is no requirement of the plan"),
                Some(required) if required.dispatch != cell.dispatch => {
                    self.problem(format!("{at}/dispatch"), "differs from whether the plan dispatches the cell");
                }
                Some(_) => {}
            }
        }
        if expected.iter().any(|required| !all.iter().any(|(cell, _)| cell.key() == required.key())) {
            self.problem("/outcomes", "omits a requirement of the plan");
        }
        let reported: Vec<_> = all.iter().map(|(cell, _)| cell.key()).collect();
        let ordered: Vec<_> =
            expected.iter().map(AdvisoryCell::key).filter(|key| reported.contains(key)).collect();
        if reported.len() == ordered.len() && reported != ordered {
            self.problem(
                "/outcomes",
                "must list the dispatch cells in plan order, then the other requirements in requirement order",
            );
        }
        Some(all)
    }
}

/// What `summarize` reports about evidence coverage.
#[derive(Clone, Debug)]
struct EvidenceCoverage {
    state: CoverageState,
    pr_head: Option<PrHead>,
}

#[derive(Clone, Debug)]
enum CoverageState {
    /// No resolved plan reached the report, so no advisory can be checked.
    NoPlan,
    /// The plan's generation, older than 9, states no reporting requirements.
    NotStated(u32),
    /// `reason` is a reason code; `note` is safe prose built by this file.
    Unavailable { reason: String, note: Option<String> },
    Read(Advisory),
}

/// GitHub's PR source head at admission against its live value. Both are
/// distinct from the plan `head`, which on a pull request is the merge commit
/// the run evaluated.
#[derive(Clone, Debug)]
struct PrHead {
    admitted: Option<String>,
    live: Option<String>,
    status: PrHeadStatus,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PrHeadStatus {
    Current,
    Stale,
    Unverified,
}

/// The coverage section `summarize` renders, or `None` when it renders none:
/// no evidence flag was given and the plan, if any, states no requirements.
/// Every problem degrades to an unavailable section and a stderr line; none
/// fails the command, because the report around it must still render.
fn evidence_coverage(args: &Args, plan: Option<&ResolvedPlan>) -> Option<EvidenceCoverage> {
    let flagged = EVIDENCE_FLAGS.iter().any(|name| args.one(name).is_some());
    let stated = plan.is_some_and(|plan| reports(plan.schema_version));
    if !flagged && !stated {
        return None;
    }
    let pr_head = pr_head(args.one("pr-admitted-head"), args.one("pr-live-head"));
    let state = match plan {
        None => CoverageState::NoPlan,
        Some(plan) if !stated => CoverageState::NotStated(plan.schema_version),
        Some(plan) => advisory_state(args, plan),
    };
    Some(EvidenceCoverage { state, pr_head })
}

fn advisory_state(args: &Args, plan: &ResolvedPlan) -> CoverageState {
    let unavailable = |reason: &str, note: Option<&str>| CoverageState::Unavailable {
        reason: reason.to_owned(),
        note: note.map(str::to_owned),
    };
    let invalid_argument = |note: &'static str| {
        eprintln!("ci-rollup: {note}; evidence coverage is reported unavailable");
        unavailable("invalid-argument", Some(note))
    };
    match args.one("evidence-authority") {
        None | Some("r2") => {}
        Some("notes") => return unavailable("authority-notes", None),
        Some("paused") => return unavailable("authority-paused", None),
        Some(_) => return invalid_argument("--evidence-authority is not notes, paused, or r2"),
    }
    let stated = match args.one("evidence-unavailable") {
        None => None,
        Some(code) if is_reason_code(code) => Some(code),
        Some(_) => return invalid_argument("--evidence-unavailable is not a reason code"),
    };
    let missing = || unavailable(stated.unwrap_or("artifact-missing"), None);
    let Some(path) = args.one("evidence-advisory") else {
        return missing();
    };
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return missing(),
        Err(_) => {
            eprintln!("ci-rollup: the evidence advisory could not be read; evidence coverage is reported unavailable");
            return unavailable("artifact-invalid", Some("the advisory artifact could not be read"));
        }
    };
    match read_advisory(&bytes, plan) {
        Ok(advisory) => CoverageState::Read(advisory),
        Err(problems) => {
            for problem in &problems {
                eprintln!("ci-rollup: invalid evidence advisory: {problem}");
            }
            let first = problems.first().map_or_else(String::new, |problem| format!(", the first at {problem}"));
            let note = format!("the advisory artifact is invalid: {} problem(s){first}", problems.len());
            unavailable("artifact-invalid", Some(&note))
        }
    }
}

fn pr_head(admitted: Option<&str>, live: Option<&str>) -> Option<PrHead> {
    if admitted.is_none() && live.is_none() {
        return None;
    }
    let valid = |flag: &str, value: Option<&str>| -> Option<String> {
        let value = value?;
        if is_hex(value, 40) {
            return Some(value.to_owned());
        }
        if !(flag == "pr-live-head" && value == "unreadable") {
            eprintln!("ci-rollup: --{flag} is not a 40-digit lowercase commit ID; the PR head is reported unverified");
        }
        None
    };
    let admitted = valid("pr-admitted-head", admitted);
    let live = valid("pr-live-head", live);
    let status = match (&admitted, &live) {
        (Some(admitted), Some(live)) if admitted == live => PrHeadStatus::Current,
        (Some(_), Some(_)) => PrHeadStatus::Stale,
        _ => PrHeadStatus::Unverified,
    };
    Some(PrHead { admitted, live, status })
}

/// `text` safe inside a Markdown table cell and outside a code span: every
/// character Markdown or a table would interpret is escaped, and a line break
/// cannot end the row.
fn markdown_cell(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for character in text.chars() {
        match character {
            '\\' | '|' | '`' | '*' | '_' | '[' | ']' => {
                out.push('\\');
                out.push(character);
            }
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '&' => out.push_str("&amp;"),
            '\n' | '\r' => out.push(' '),
            other => out.push(other),
        }
    }
    out
}

/// `text` as one code span, whatever backticks it holds. A table cell still
/// needs [`cell_text`] around it.
fn code_span(text: &str) -> String {
    let longest = text.split(|character| character != '`').map(str::len).max().unwrap_or_default();
    let fence = "`".repeat(longest + 1);
    let pad = if longest > 0 { " " } else { "" };
    format!("{fence}{pad}{text}{pad}{fence}")
}

/// A commit ID as a code span when it is one, escaped text otherwise.
fn markdown_commit(text: &str) -> String {
    if is_hex(text, 40) {
        format!("`{text}`")
    } else {
        markdown_cell(text)
    }
}

/// The evidence coverage section: per reporting environment what the plan
/// requires and what the advisory found, each source's availability, and what
/// was consulted. It renders the verifier's outcomes and derives none.
fn render_evidence_coverage(plan: Option<&ResolvedPlan>, coverage: &EvidenceCoverage) -> String {
    let mut out = String::from("## Evidence coverage (advisory)\n\n");
    if let Some(plan) = plan.filter(|plan| !plan.head.is_empty()) {
        out.push_str(&format!(
            "Evaluated checkout: {} (the plan head; on a pull request, the merge commit GitHub built, not the \
             PR source head).\n\n",
            markdown_commit(&plan.head)
        ));
    }
    if let Some(head) = &coverage.pr_head {
        let spelled = |sha: &Option<String>, missing: &str| sha.as_deref().map_or_else(|| missing.to_owned(), markdown_commit);
        let status = match head.status {
            PrHeadStatus::Current => "**current**: the PR source has not moved since admission",
            PrHeadStatus::Stale => "**stale**: the PR source moved after admission, so this run evaluated an older head",
            PrHeadStatus::Unverified => "**unverified**: the live PR source head could not be read or compared",
        };
        out.push_str(&format!(
            "PR source head at admission: {}; live PR source head: {}; {status}.\n\n",
            spelled(&head.admitted, "not given"),
            spelled(&head.live, "unreadable"),
        ));
    }
    let plan = match (&coverage.state, plan) {
        (CoverageState::NoPlan, _) | (_, None) => {
            out.push_str(
                "Evidence coverage is **unavailable** (`plan-missing`): no resolved plan reached this report, \
                 so no advisory can be checked against it.\n\n",
            );
            return out;
        }
        (CoverageState::NotStated(generation), _) => {
            out.push_str(&format!(
                "A version {generation} plan states no reporting requirements, so this run has no evidence \
                 advisory.\n\n"
            ));
            return out;
        }
        (_, Some(plan)) => plan,
    };
    let advisory = match &coverage.state {
        CoverageState::Read(advisory) => Some(advisory),
        CoverageState::Unavailable { reason, note } => {
            let why = match reason.as_str() {
                "authority-notes" => {
                    "the evidence authority is `notes`: scheduling reuses Git-note evidence as before, and \
                     advisory evidence is unavailable under the R2 contract"
                }
                "authority-paused" => {
                    "the evidence authority is `paused`: no evidence is reused or published and every attempt \
                     is retained"
                }
                "artifact-missing" => "no evidence advisory reached this report",
                "artifact-invalid" => "the evidence advisory that reached this report is invalid, so none of it is shown",
                "invalid-argument" => "this report was given an invalid evidence argument",
                _ => "the scope job published no evidence advisory",
            };
            out.push_str(&format!("Evidence coverage is **unavailable** (`{reason}`): {why}.\n\n"));
            if let Some(note) = note {
                out.push_str(&format!("Note: {}.\n\n", markdown_cell(note)));
            }
            None
        }
        CoverageState::NoPlan | CoverageState::NotStated(_) => None,
    };
    if let Some(advisory) = advisory {
        out.push_str(&format!(
            "Scope: {}; freshness rounds: {}.\n\n",
            markdown_cell(&advisory.scope),
            advisory.rounds
        ));
    }

    let required = advisory_requirements(plan);
    out.push_str(
        "| environment | dispatched | required | passed | failed | conflict | unproved | unavailable | accepted gap |\n\
         | --- | --- | --- | --- | --- | --- | --- | --- | --- |\n",
    );
    for environment in &plan.reporting_environments {
        let name = environment.name.as_str();
        let dispatched = plan.environments.iter().any(|dispatched| dispatched.name == name);
        let count = required.iter().filter(|cell| cell.environment == name).count();
        let outcomes: Vec<String> = match advisory {
            // Only an evaluated environment may say it required nothing: an
            // unread advisory leaves the requirement set unproved.
            Some(_) if count == 0 => {
                let mut columns = vec!["No cells required".to_owned()];
                columns.extend(std::iter::repeat_n("—".to_owned(), ADVISORY_OUTCOMES.len() - 1));
                columns
            }
            Some(advisory) => ADVISORY_OUTCOMES
                .iter()
                .map(|outcome| {
                    advisory
                        .outcomes
                        .iter()
                        .filter(|(cell, found)| cell.environment == name && found == outcome)
                        .count()
                        .to_string()
                })
                .collect(),
            None => vec!["unavailable".to_owned(); ADVISORY_OUTCOMES.len()],
        };
        out.push_str(&format!(
            "| {} | {} | {count} | {} |\n",
            markdown_cell(name),
            if dispatched { "yes" } else { "no" },
            outcomes.join(" | ")
        ));
    }
    out.push('\n');

    let source = |status: Option<&SourceStatus>| match status {
        Some(SourceStatus::Available) => "available | —".to_owned(),
        Some(SourceStatus::Unavailable(reason)) => format!("unavailable | {}", markdown_cell(reason)),
        None => "not read | —".to_owned(),
    };
    let artifact = match &coverage.state {
        CoverageState::Unavailable { reason, .. } => format!("unavailable | {}", markdown_cell(reason)),
        _ => "available | —".to_owned(),
    };
    out.push_str("| evidence source | state | reason |\n| --- | --- | --- |\n");
    out.push_str(&format!("| advisory artifact | {artifact} |\n"));
    out.push_str(&format!("| durable (R2) | {} |\n", source(advisory.map(|advisory| &advisory.durable))));
    out.push_str(&format!("| inbox | {} |\n\n", source(advisory.map(|advisory| &advisory.inbox))));

    if let Some(advisory) = advisory {
        if advisory.indexes.is_empty() {
            out.push_str("Consulted R2 index versions: none.\n\n");
        } else {
            out.push_str("Consulted R2 index versions:\n\n| key | ETag |\n| --- | --- |\n");
            for (key, etag) in &advisory.indexes {
                let etag = etag.as_deref().map_or_else(|| "absent".to_owned(), markdown_cell);
                out.push_str(&format!("| {} | {etag} |\n", markdown_cell(key)));
            }
            out.push('\n');
        }
        if advisory.inbox_refs.is_empty() {
            out.push_str("Consulted inbox refs: none.\n\n");
        } else {
            out.push_str("Consulted inbox refs:\n\n| ref | commit |\n| --- | --- |\n");
            for (reference, commit) in &advisory.inbox_refs {
                out.push_str(&format!("| {} | {} |\n", markdown_cell(reference), markdown_commit(commit)));
            }
            out.push('\n');
        }
    }
    out
}

// ---------------------------------------------------------------------------
// CLI
// ---------------------------------------------------------------------------

const USAGE: &str = "\
ci-rollup — package × environment × tier CI rollup and merge verdict

USAGE:
  ci-rollup rollup    --artifacts <dir> [options]
  ci-rollup verdict   --results <file> --baseline <file> [options]
  ci-rollup compare   --base <file>… --head <file>… [options]
  ci-rollup summarize [--plan <file>] [--results <file>…] [options]

ROLLUP OPTIONS:
  --artifacts <dir>              root holding the downloaded per-job artifacts
  --plan <file>                  the scope job's resolved execution plan
                                 (resolved-plan.json): every cell it scheduled,
                                 reused, or accepted as a policy gap
  --policy <file>                the scope job's policy artifact (scope.json), carrying
                                 every impacted package's resolved CI policy. Required
                                 without --plan; with it, supplies `gates = false`
                                 governance
  --environments <file>          environment capability table
                                 (default .github/ci/environments.json)
  --scope <a,b,c>                packages this run scheduled; repeatable. Omitting it
                                 takes scope from the plan, or infers it from the
                                 artifacts and marks the run degraded
  --area <a,b>                   emit only these areas' slice; repeatable. Each area
                                 then applies its own baseline, gaps, and missing-cell
                                 rule and nobody else's
  --expected-manifest <file>     version-1 expected-test manifest generated ON the
                                 target environment; repeatable. Legacy cells
                                 only: an executing cell is judged by its
                                 producer's completion record
  --out <file>                   write the machine-readable result document
  --summary <file>               append Markdown (default $GITHUB_STEP_SUMMARY)
  --run-id <id>                  record the producing CI run; every completion
                                 record must name it
  --baseline <file>              the skip baseline the coverage proof is judged
                                 with (default .github/ci/ci-baseline.toml)
  --today <YYYY-MM-DD>           override today's date for the proof's expiry
                                 evaluation

  With --out, also writes coverage-proof.json beside it: one disposition and
  the verdict's finding codes per plan cell of the slice, plus the findings no
  cell owns. It is written before any verdict and never changes the exit code.

VERDICT OPTIONS:
  --results <file>               a result document written by `rollup --out`
  --baseline <file>              .github/ci/ci-baseline.toml
  --area <a,b>                   judge only these areas; repeatable
  --summary <file>               append Markdown (default $GITHUB_STEP_SUMMARY)
  --today <YYYY-MM-DD>           override today's date for expiry evaluation
  --producers <success|skipped>  the area's producer-call result. `skipped` is
                                 correct only for an area with no executing
                                 cell; over executing cells it blocks

SUMMARIZE OPTIONS:
  --plan <file>                  the scope job's resolved execution plan, for the
                                 change inventory and the dependency sets
  --results <file>               an area's result slice; repeatable. Absent for a
                                 run that scheduled no package, which the report
                                 states rather than leaving blank
  --evidence-advisory <file>     the scope job's ci-evidence-advisory artifact. An
                                 absent flag or file reports evidence unavailable
                                 (`artifact-missing`); an unreadable or invalid one
                                 reports `artifact-invalid` and prints its located
                                 problems to stderr
  --evidence-authority <notes|paused|r2>
                                 the evidence authority (default r2). `notes` and
                                 `paused` report evidence unavailable whatever the
                                 artifact says
  --evidence-unavailable <code>  the scope job's reason code for publishing no
                                 advisory, reported in place of `artifact-missing`
  --pr-admitted-head <sha>       the PR source head captured at admission
  --pr-live-head <sha|unreadable>
                                 GitHub's current PR source head; the report labels
                                 the PR head current, stale, or unverified
  --candidate-selection <file>   the scope job's candidate-selection document; adds
                                 the section comparing it with the failed tests
  --plan-sha256 <hex>            the SHA-256 of the --plan file, which that document
                                 must name
  --candidate-misses <file>      the reviewed misses
                                 (default .github/ci/candidate-misses.toml)
  --summary <file>               append Markdown (default $GITHUB_STEP_SUMMARY)

  One of --plan or --results is required.

  A reporting plan, or any evidence flag, adds the evidence coverage section:
  per reporting environment, the required count and the verifier's outcome
  counts, each evidence source's availability, and the consulted R2 index
  versions and inbox refs. Its problems never fail the command, and neither do
  the candidate selection's or the reviewed misses'.

  Folds area slices into one view and applies NO policy: no baseline, no gap
  acceptance, no missing-cell rule, no merge decision. Each area's own rollup
  already made those decisions, and a second evaluation could contradict it.
  Always exits 0.

COMPARE OPTIONS:
  --base <file>                  result document to compare against (usually main);
                                 repeat to fold one run's per-area slices
  --head <file>                  result document under judgement (the branch);
                                 repeatable the same way
  --summary <file>               append Markdown (default $GITHUB_STEP_SUMMARY)

  Answers `is this branch worse than its base`, which is the only question a
  repo with known-red cells can ask of a run. Cells scheduled on one side only
  are reported as not comparable rather than counted either way. Folding
  slices applies no policy: their cells are concatenated, and a cell present
  in two slices is an error rather than a silent shadow.

EXIT CODES:
  0  clear
  1  tool error (bad usage, unreadable input)
  2  blocked (verdict), or the head run regressed against its base (compare)
";

/// Subcommands, for the dispatch table and the unknown-command error.
const COMMANDS: [&str; 4] = ["rollup", "verdict", "compare", "summarize"];

fn main() {
    match run() {
        Ok(code) => std::process::exit(code),
        Err(err) => {
            eprintln!("ci-rollup: {err:#}");
            std::process::exit(EXIT_TOOL_ERROR);
        }
    }
}

#[derive(Debug, Default)]
struct Args {
    flags: BTreeMap<String, Vec<String>>,
}

impl Args {
    fn parse(raw: impl Iterator<Item = String>) -> Result<Self> {
        let mut flags: BTreeMap<String, Vec<String>> = BTreeMap::new();
        let mut iter = raw.peekable();

        while let Some(token) = iter.next() {
            let Some(name) = token.strip_prefix("--") else {
                bail!("unexpected positional argument `{token}`");
            };
            let (name, inline) = match name.split_once('=') {
                Some((name, value)) => (name.to_owned(), Some(value.to_owned())),
                None => (name.to_owned(), None),
            };
            let value = match inline {
                Some(value) => value,
                None => iter
                    .next()
                    .ok_or_else(|| anyhow!("missing value for `--{name}`"))?,
            };
            flags.entry(name).or_default().push(value);
        }

        Ok(Self { flags })
    }

    fn one(&self, name: &str) -> Option<&str> {
        self.flags.get(name).and_then(|v| v.last()).map(String::as_str)
    }

    fn required(&self, name: &str) -> Result<&str> {
        self.one(name)
            .ok_or_else(|| anyhow!("`--{name}` is required\n\n{USAGE}"))
    }

    fn many(&self, name: &str) -> Vec<String> {
        self.flags.get(name).cloned().unwrap_or_default()
    }

    /// Comma-separated values, flattened across repeated occurrences.
    fn list(&self, name: &str) -> Vec<String> {
        self.many(name)
            .iter()
            .flat_map(|raw| raw.split(','))
            .map(str::trim)
            .filter(|part| !part.is_empty())
            .map(str::to_owned)
            .collect()
    }
}

fn run() -> Result<i32> {
    let mut argv = std::env::args().skip(1);
    let command = argv.next().unwrap_or_default();
    let args = Args::parse(argv)?;

    match command.as_str() {
        "rollup" => cmd_rollup(&args),
        "verdict" => cmd_verdict(&args),
        "compare" => cmd_compare(&args),
        "summarize" => cmd_summarize(&args),
        "--help" | "-h" | "help" | "" => {
            println!("{USAGE}");
            Ok(0)
        }
        other => bail!(
            "unknown subcommand `{other}`; expected one of {}\n\n{USAGE}",
            COMMANDS.join(", ")
        ),
    }
}

fn cmd_rollup(args: &Args) -> Result<i32> {
    let artifacts = PathBuf::from(args.required("artifacts")?);
    let plan_path = args.one("plan").map(PathBuf::from);
    let policy_path = args.one("policy").map(PathBuf::from);
    if plan_path.is_none() && policy_path.is_none() {
        bail!("`--plan` or `--policy` is required\n\n{USAGE}");
    }
    let environments_path = args
        .one("environments")
        .map(PathBuf::from)
        .unwrap_or_else(|| Path::new(".github").join("ci").join("environments.json"));

    let policy_doc = match &policy_path {
        Some(path) => {
            let text = fs::read_to_string(path)
                .with_context(|| format!("failed to read {}", path.display()))?;
            serde_json::from_str::<PolicyDoc>(&text)
                .with_context(|| format!("invalid package policy {}", path.display()))?
        }
        None => PolicyDoc { policy: Vec::new() },
    };
    let plan = match &plan_path {
        Some(path) => Some(load_plan(path)?),
        None => None,
    };

    let environments_text = fs::read_to_string(&environments_path)
        .with_context(|| format!("failed to read {}", environments_path.display()))?;
    let environments_doc: EnvironmentsDoc = serde_json::from_str(&environments_text)
        .with_context(|| format!("invalid environments {}", environments_path.display()))?;
    if environments_doc.schema_version != ENVIRONMENTS_SCHEMA_VERSION {
        bail!(
            "environments {} has schema_version {}; expected {ENVIRONMENTS_SCHEMA_VERSION}",
            environments_path.display(),
            environments_doc.schema_version
        );
    }

    let mut records = Vec::new();
    for dir in list_artifact_dirs(&artifacts)? {
        if dir.name.starts_with("status-") {
            continue;
        }
        records.extend(records_from_artifact(&dir)?);
    }
    let statuses = read_producer_statuses(&artifacts)?;
    let build_statuses = read_build_statuses(&artifacts)?;
    let completions = read_completion_records(&artifacts)?;

    let explicit_scope = args.list("scope");
    // The plan names every package it selected, so a run with a plan is never
    // scope-degraded: a package that produced nothing at all is still visible.
    let plan_scope: Vec<String> = plan
        .as_ref()
        .map(|plan| {
            plan.packages
                .iter()
                .map(|entry| entry.package.clone())
                .collect()
        })
        .unwrap_or_default();
    let scope_degraded = explicit_scope.is_empty() && plan_scope.is_empty();
    let scope: BTreeSet<String> = if !explicit_scope.is_empty() {
        explicit_scope.into_iter().collect()
    } else if !plan_scope.is_empty() {
        plan_scope.into_iter().collect()
    } else {
        records.iter().map(|record| record.package.clone()).collect()
    };

    let expected_tests = load_expected_manifests(args)?;

    // One expectation set, from the plan when there is one. The planner already
    // crossed policy, capabilities, and evidence; deriving a second expectation
    // here is how the scheduler and the report come to disagree.
    let all_expected = match &plan {
        Some(plan) => {
            let mut expected = plan_expected_cells(plan)?;
            for policy in &policy_doc.policy {
                if !policy.gates && scope.contains(&policy.package) {
                    expected.extend(exclusion_cells(policy, &environments_doc.environments));
                }
            }
            expected.sort_by(|left, right| left.key.cmp(&right.key));
            expected
        }
        None => expected_cells(&policy_doc.policy, &scope, &environments_doc.environments),
    };
    // `lint` and `check` stage no JUnit; their evidence is an explicit producer
    // status, so they are classified from `status_cells` rather than from the
    // reports on disk.
    // A companion-only L1 runs no nextest either, so it is classified from its
    // own producer status like `lint`, never as an L1 that lost its JUnit.
    let (expected, planned_gates): (Vec<ExpectedCell>, Vec<ExpectedCell>) = all_expected
        .into_iter()
        .partition(|cell| is_test_tier(&cell.key.tier) && !cell.companions_only);

    let mut cells = classify(&ClassifyInputs {
        expected: &expected,
        records: &records,
        statuses: &statuses,
        builds: &build_statuses,
        expected_tests: &expected_tests,
    });
    cells.extend(status_cells(
        &statuses,
        &scope,
        &cells,
        &policy_doc.policy,
        &planned_gates,
    ));
    cells.sort_by(|left, right| left.key.cmp(&right.key));

    // Only a plan says which cells execute, so the legacy policy path has no
    // executing cell and owes no completion record anywhere.
    let executing: BTreeMap<CellKey, Executing> = expected
        .iter()
        .chain(planned_gates.iter())
        .filter(|cell| cell.executes)
        .map(|cell| {
            (
                cell.key.clone(),
                Executing {
                    build: cell.build.clone(),
                    companion_report: cell.companion_report.clone(),
                },
            )
        })
        .collect();
    let companion_reports = staged_companion_reports(&artifacts, &executing);
    let unplanned_completions = attach_completions(
        &mut cells,
        &executing,
        &records,
        &companion_reports,
        &completions,
        plan.as_ref().map_or("", |plan| plan.head.as_str()),
        args.one("run-id"),
    );

    let accepted_evidence = accepted_evidence(&cells);
    let mut scheduled: Vec<CellKey> = expected.iter().map(|cell| cell.key.clone()).collect();
    scheduled.extend(planned_gates.iter().map(|cell| cell.key.clone()));

    let rollup = Rollup {
        schema_version: RESULT_SCHEMA_VERSION,
        run_id: args.one("run-id").map(str::to_owned),
        scope: scope.into_iter().collect(),
        areas: derived_areas(&cells),
        area_scope: Vec::new(),
        accepted_evidence,
        scope_degraded,
        scheduled: Some(scheduled),
        builds: build_reports(&build_statuses),
        unplanned_completions,
        records,
        cells,
    };

    let areas = args.list("area");
    let rollup = narrow(rollup, &areas)?;

    if let Some(out) = args.one("out") {
        let json = serde_json::to_string_pretty(&rollup)?;
        write_out(Path::new(out), &json)?;
        // Beside the result and before any verdict, so a slice whose verdict
        // later fails still says which of its cells it proved.
        let proof = slice_proof(args, &rollup, plan.as_ref(), &areas);
        write_out(
            &Path::new(out).with_file_name(COVERAGE_PROOF_FILE),
            &serde_json::to_string_pretty(&proof)?,
        )?;
    }

    let mut markdown = render_grid(&rollup);
    if let Some(plan) = &plan {
        markdown.push_str(&render_partial_coverage(plan, &areas));
    }
    append_summary(args, &markdown)?;
    print!("{markdown}");

    let blocked = rollup.cells.iter().any(|cell| cell.state.blocks());
    Ok(if blocked { EXIT_BLOCKED } else { 0 })
}

/// The coverage proof for `rollup`, judged with the baseline the verdict will
/// use (`--baseline`, default `.github/ci/ci-baseline.toml`).
///
/// An unreadable baseline or an absent plan is a global finding rather than a
/// tool error: the result document is still written, and the proof says it
/// can vouch for nothing.
fn slice_proof(args: &Args, rollup: &Rollup, plan: Option<&ResolvedPlan>, areas: &[String]) -> CoverageProof {
    let mut global = Vec::new();
    let baseline_path = args
        .one("baseline")
        .map(PathBuf::from)
        .unwrap_or_else(|| Path::new(".github").join("ci").join("ci-baseline.toml"));
    let baseline = load_baseline(&baseline_path).unwrap_or_else(|_| {
        global.push("baseline-unreadable");
        Baseline::default()
    });
    let today = args.one("today").map(str::to_owned).or_else(today_utc);
    let selected = plan.map(|plan| {
        plan.cells
            .iter()
            .filter(|cell| areas.is_empty() || areas.contains(&cell.area))
            .collect::<Vec<_>>()
    });
    if selected.is_none() {
        global.push("plan-absent");
    }
    let key = |cell: &PlanCell| CellKey {
        package: cell.package.clone(),
        environment: cell.environment.clone(),
        tier: Tier::parse(&cell.gate),
    };
    let selected = selected.unwrap_or_default();
    let plan_cells: Vec<CellKey> = selected.iter().map(|cell| key(cell)).collect();
    let narrowed: BTreeSet<CellKey> =
        selected.iter().filter(|cell| cell.test_filter.is_some()).map(|cell| key(cell)).collect();
    coverage_proof(rollup, &baseline, today.as_deref(), &plan_cells, &narrowed, global)
}

/// Every owner leg that reported, in planned-key order.
///
/// A report here never becomes a cell: the gate a build blocks is already
/// reported through that cell's own `{package, environment, tier}` identity.
/// This is the producer half of the timing contract and nothing else.
fn build_reports(statuses: &BTreeMap<String, BuildStatus>) -> Vec<BuildReport> {
    statuses
        .values()
        .map(|status| BuildReport {
            key: status.key.clone(),
            package: status.package.clone(),
            producer: status.producer.clone(),
            result: status.result.clone(),
            stage: status.stage.clone(),
            digest: status.digest.clone().unwrap_or_default(),
            stage_seconds: status.stage_seconds,
            timings: status.timings,
        })
        .collect()
}

/// Apply the `--area` narrowing, refusing a narrowing that selects nothing.
///
/// ## Errors
///
/// An area naming no cell in a document that has cells. That is a broken
/// invocation — a misspelled area, or a slice asked of a document that predates
/// area derivation — and the honest answer is a tool error. Left unchecked it
/// would produce a green verdict over an empty grid, which is precisely the
/// vacuous pass the area-owned model exists to prevent.
fn narrow(rollup: Rollup, areas: &[String]) -> Result<Rollup> {
    if areas.is_empty() {
        return Ok(rollup);
    }
    let wanted: BTreeSet<String> = areas.iter().cloned().collect();
    let narrowed = rollup.narrowed(&wanted);
    if narrowed.cells.is_empty() && !rollup.cells.is_empty() {
        bail!(
            "`--area {}` selects no cell; the document covers {}",
            areas.join(","),
            if rollup.areas.is_empty() {
                "no area at all".to_owned()
            } else {
                rollup.areas.join(", ")
            }
        );
    }
    Ok(narrowed)
}

/// The evidence behind every reused cell, in cell order.
///
/// Derived from the cells rather than copied from the plan so the document
/// cannot claim evidence for a cell it did not report, or report a reused cell
/// whose evidence it does not carry.
fn accepted_evidence(cells: &[Cell]) -> Vec<AcceptedEvidence> {
    cells
        .iter()
        .filter(|cell| cell.origin.is_reused())
        .map(|cell| {
            let evidence = cell.evidence.clone().unwrap_or_default();
            AcceptedEvidence {
                key: cell.key.clone(),
                area: cell.area.clone(),
                origin: cell.origin,
                measurements: evidence.measurements.clone(),
                evidence,
            }
        })
        .collect()
}

fn cmd_verdict(args: &Args) -> Result<i32> {
    let results_path = PathBuf::from(args.required("results")?);
    let baseline_path = PathBuf::from(args.required("baseline")?);

    let rollup = load_rollup(&results_path)?;

    // Narrowing to an area is what makes the outcome area-owned: this verdict
    // sees that area's cells, that area's scope, and that area's accepted
    // evidence, so another area's failure can neither block it nor be excused
    // by it (spec section 5).
    let rollup = narrow(rollup, &args.list("area"))?;

    let baseline = load_baseline(&baseline_path)?;
    let today = args.one("today").map(str::to_owned).or_else(today_utc);
    let producers = args.one("producers");
    if let Some(value) = producers {
        if !["success", "skipped"].contains(&value) {
            bail!(
                "`--producers {value}` is not judged: only `success` and `skipped` \
                 producer calls are enforced, because a failed or cancelled one \
                 already blocks through its own job result"
            );
        }
    }
    let mut findings = verdict(&rollup, &baseline, today.as_deref());
    findings.extend(producer_findings(&rollup, producers));
    let blocked = findings
        .iter()
        .any(|finding| finding.severity == Severity::Block);

    let markdown = render_verdict(&findings, blocked);
    append_summary(args, &markdown)?;
    print!("{markdown}");

    Ok(if blocked { EXIT_BLOCKED } else { 0 })
}

fn cmd_compare(args: &Args) -> Result<i32> {
    let base = load_rollups(&args.many("base"), "base")?;
    let head = load_rollups(&args.many("head"), "head")?;

    let comparison = compare(&base, &head);
    let markdown = render_comparison(&comparison, &base, &head);
    append_summary(args, &markdown)?;
    print!("{markdown}");

    Ok(if comparison.regressed() {
        EXIT_BLOCKED
    } else {
        0
    })
}

/// Fold several area result slices into one reader-facing view.
///
/// ## Notes
///
/// This applies no policy: no baseline, no gap acceptance, no missing-cell
/// rule, no merge decision. Each area's own rollup already took those decisions
/// and owns its outcome; a combined job that evaluated them again could
/// contradict a green area, which is the global verdict this specification
/// removes (spec section 5). It therefore always exits 0 — its failure mode is
/// being unreadable, not being wrong.
fn cmd_summarize(args: &Args) -> Result<i32> {
    let paths = args.many("results");
    let plan_path = args.one("plan").map(PathBuf::from);
    if paths.is_empty() && plan_path.is_none() {
        bail!("`--results` or `--plan` is required\n\n{USAGE}");
    }
    let slices = paths
        .iter()
        .map(|raw| load_rollup(Path::new(raw)))
        .collect::<Result<Vec<Rollup>>>()?;
    let plan = match &plan_path {
        Some(path) => Some(load_plan(path)?),
        None => None,
    };

    let coverage = evidence_coverage(args, plan.as_ref());
    let candidates = candidates::candidate_report(args, plan.as_ref(), &slices);
    let markdown = render_report_with(plan.as_ref(), &slices, coverage.as_ref(), candidates.as_ref());
    append_summary(args, &markdown)?;
    print!("{markdown}");
    Ok(0)
}

/// The whole advisory report: what changed, who it reached, and what the run
/// measured (spec section 6).
///
/// ## Notes
///
/// Policy-free by construction, like the per-area fold it wraps. It states that
/// a run required no package test — an affirmative scheduling decision — but
/// never that a change may merge: `ci-gate` is the only authority on that, and
/// a second claim here could contradict a red area.
#[cfg(test)]
fn render_report(plan: Option<&ResolvedPlan>, slices: &[Rollup]) -> String {
    render_report_with(plan, slices, None, None)
}

/// [`render_report`] with the evidence coverage and candidate selection
/// sections, when there are any, before the closing sentence.
fn render_report_with(
    plan: Option<&ResolvedPlan>,
    slices: &[Rollup],
    coverage: Option<&EvidenceCoverage>,
    candidates: Option<&candidates::CandidateReport>,
) -> String {
    let mut out = String::new();
    if let Some(plan) = plan {
        out.push_str(&render_change_report(plan));
        out.push_str(&render_partial_coverage(plan, &[]));
    }
    if !slices.is_empty() {
        out.push_str(&render_combined_summary(slices));
        out.push_str(&render_environment_report(slices));
        out.push_str(&render_lint_report(slices));
    }
    // No slice is two different runs, and conflating them would report a
    // vanished area as a change that required nothing.
    if slices.is_empty() {
        match plan {
            Some(plan) if plan.cells.is_empty() => {
                out.push_str(&format!("{NO_PACKAGE_TESTS}\n\n"));
            }
            Some(plan) => out.push_str(&format!(
                "The plan scheduled {} cell(s), and no area result slice reached this \
                 report: every area's coverage audit uploads one under `always()`, so an \
                 area that produced none never started. Open the run's `area-ci` \
                 entries.\n\n",
                plan.cells.len()
            )),
            None => {}
        }
    }
    if let Some(coverage) = coverage {
        out.push_str(&render_evidence_coverage(plan, coverage));
    }
    if let Some(candidates) = candidates {
        out.push_str(&candidates.render());
    }
    out.push_str(
        "The merge decision belongs to `ci-gate` and the other required checks; this report \
         makes none.\n",
    );
    out
}

/// What changed and whom it reached, from the plan alone.
fn render_change_report(plan: &ResolvedPlan) -> String {
    let mut out = String::from("## What changed\n\n");
    out.push_str(&plan.change_inventory.headline());
    out.push_str("\n\n");
    for entry in plan.change_inventory.markdown_entries() {
        out.push_str(&format!("- {entry}\n"));
    }
    out.push('\n');

    let render_set = |packages: &[String]| -> String {
        if packages.is_empty() {
            "none".to_owned()
        } else {
            packages
                .iter()
                .map(|package| format!("`{package}`"))
                .collect::<Vec<_>>()
                .join(", ")
        }
    };
    out.push_str("| dependency set | packages |\n| --- | --- |\n");
    out.push_str(&format!(
        "| direct (own source changed) | {} |\n",
        render_set(&plan.source_packages)
    ));
    out.push_str(&format!(
        "| reverse (reported, not selected) | {} |\n\n",
        render_set(&plan.reverse_dependencies)
    ));
    if !plan.coverage_anchors.is_empty() {
        out.push_str(
            "## Coverage anchors\n\n\
             | environment | mode | reason | anchor | policy delta | inherited | reopened |\n\
             | --- | --- | --- | --- | --- | --- | --- |\n",
        );
        for anchor in &plan.coverage_anchors {
            out.push_str(&format!(
                "| {} | {} | {} | {} | {} | {} | {} |\n",
                anchor.environment,
                anchor.mode,
                anchor.reason,
                anchor
                    .anchor
                    .as_deref()
                    .map_or_else(|| "none".to_owned(), |sha| format!("`{}`", &sha[..sha.len().min(7)])),
                anchor.policy_delta.len(),
                anchor.inherited_cells.len(),
                anchor.reopened_cells.len(),
            ));
        }
        out.push('\n');
    }
    out
}

/// The plan's file name, in the artifact the scope job publishes it as.
const PLAN_FILE: &str = "resolved-plan.json";

/// What this run did not run in full, and why: every narrowed cell, and every
/// tier the plan left out. Empty when the plan narrowed nothing in `areas`
/// (every area when `areas` is empty).
///
/// A left-out tier usually has no cell, so its area is read from the package's
/// record or from its other cells.
fn render_partial_coverage(plan: &ResolvedPlan, areas: &[String]) -> String {
    let in_scope = |package: &str| {
        areas.is_empty()
            || plan.cells.iter().any(|cell| cell.package == package && areas.contains(&cell.area))
            || plan
                .packages
                .iter()
                .any(|known| known.package == package && known.area.as_ref().is_some_and(|area| areas.contains(area)))
    };
    let mut rows: BTreeMap<(&str, &str, &str), (String, String, String)> = BTreeMap::new();
    for cell in plan.cells.iter().filter(|cell| in_scope(&cell.package)) {
        let Some(filter) = &cell.test_filter else { continue };
        let tests = match cell.selectors.as_deref() {
            Some(selectors) if !selectors.is_empty() => listed_selectors(selectors, PLAN_FILE),
            _ => cell_text(&code_span(filter)),
        };
        rows.insert(
            (&cell.package, &cell.environment, &cell.gate),
            (
                cell.filter_kind.unwrap_or_default().describe().to_owned(),
                tests,
                cell.selection_reason.clone().unwrap_or_default(),
            ),
        );
    }
    for entry in plan.reductions.iter().filter(|entry| in_scope(&entry.package)) {
        let row = rows.entry((&entry.package, &entry.environment, &entry.gate)).or_default();
        row.2 = entry.reasons.join("; ");
        if entry.state == ReductionState::Omitted {
            row.0 = "left out: no test, build, or lint work was scheduled".to_owned();
            row.1 = "none".to_owned();
        }
    }
    if rows.is_empty() {
        return String::new();
    }
    let mut out = String::from(
        "## Work narrowed for this change\n\n\
         These cells ran less than their whole tier, so a pass covers only the tests listed. \
         The complete lists are in `resolved-plan.json`, in this run's resolved-plan artifact.\n\n\
         | cell | what ran | affected tests | why |\n| --- | --- | --- | --- |\n",
    );
    for ((package, environment, gate), (ran, tests, why)) in rows {
        out.push_str(&format!(
            "| `{}` | {} | {} | {} |\n",
            cell_text(&format!("{package}/{environment}/{gate}")),
            cell_text(&ran),
            tests,
            markdown_cell(if why.is_empty() { "not recorded" } else { &why }),
        ));
    }
    out.push('\n');
    out
}

/// A measured duration, in the report's whole-second spelling — except below a
/// second, where two decimals keep the measurement visible.
///
/// A fast command that rendered as `0s` would read as no measurement at all,
/// which is the one thing `not recorded` is reserved to say (AC13).
fn format_duration(seconds: f64) -> String {
    if seconds < 1.0 {
        format!("{seconds:.2}s")
    } else {
        format!("{}s", seconds.round() as u64)
    }
}

/// Per-environment test counts, durations, and origins (spec section 6).
///
/// Companion counts are carried separately because a companion suite has no
/// cell of its own: folding them into the Rust total would overstate what
/// `cargo nextest` ran on that environment.
fn render_environment_report(slices: &[Rollup]) -> String {
    let mut by_environment: BTreeMap<String, Vec<&Cell>> = BTreeMap::new();
    for slice in slices {
        for cell in &slice.cells {
            if is_test_tier(&cell.key.tier) {
                by_environment
                    .entry(cell.key.environment.clone())
                    .or_default()
                    .push(cell);
            }
        }
    }

    if by_environment.is_empty() {
        return format!("\n{NO_PACKAGE_TESTS}\n\n");
    }

    let mut out = String::from("\n## Tests by environment\n\n");
    out.push_str(
        "| environment | cells | tests | companion tests | duration | origins |\n\
         | --- | --- | --- | --- | --- | --- |\n",
    );
    for (environment, cells) in &by_environment {
        let origins = cells
            .iter()
            .map(|cell| cell.origin.label())
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect::<Vec<_>>()
            .join(", ");
        out.push_str(&format!(
            "| {} | {} | {} | {} | {} | {} |\n",
            cell_text(environment),
            cells.len(),
            cell_text(&environment_tests(cells)),
            cell_text(&companion_tally(cells)),
            cell_text(&environment_duration(cells)),
            origins
        ));
    }
    out.push('\n');
    out
}

/// The report's three-way spelling for a measurement summed over cells: the
/// sum, that sum labeled partial and naming the cells missing from it, or
/// `not recorded` with a reason when nothing measured anything (AC13).
///
/// `measured` is `None` exactly when no cell contributed a measurement — the
/// only thing that renders as `not recorded`, since a measured zero is still a
/// measurement. `unmeasured` labels the cells the sum leaves out; an unlabeled
/// sum over a subset would read as the whole, which is a complete-looking
/// number manufactured out of a partial measurement.
///
/// The list is bounded because one row is one table cell and a whole-workspace
/// run can leave dozens of cells unmeasured, as `why` does for failing tests.
fn partial_measurement(measured: Option<String>, unmeasured: &[String], absent: &str) -> String {
    const SHOWN: usize = 5;
    let Some(measured) = measured else {
        return format!("{UNRECORDED} ({absent})");
    };
    if unmeasured.is_empty() {
        return measured;
    }
    let mut listed = unmeasured.iter().take(SHOWN).cloned().collect::<Vec<_>>().join(", ");
    if unmeasured.len() > SHOWN {
        listed.push_str(&format!(" (+{} more)", unmeasured.len() - SHOWN));
    }
    format!("{measured} (partial; {UNRECORDED}: {listed})")
}

/// One environment's summed test duration, or how much of the environment that
/// sum leaves out.
fn environment_duration(cells: &[&Cell]) -> String {
    // Presence, never the number: a cell that measured a sub-second run carries
    // `Some(0.4)` and one nothing produced carries `None`, so `Some(0.0)` is a
    // measurement and belongs in the sum rather than in the missing list.
    // `reduce` is what makes that hold — it yields `None` for an empty sum
    // rather than the `0` a `sum()` would manufacture.
    let measured = cells.iter().filter_map(|cell| cell.duration_s).reduce(|a, b| a + b);
    let unmeasured: Vec<String> = cells
        .iter()
        .filter(|cell| cell.duration_s.is_none())
        .map(package_tier)
        .collect();
    partial_measurement(
        measured.map(format_duration),
        &unmeasured,
        "no producer recorded a test duration for this environment",
    )
}

/// One environment's summed Rust test count, or how much of the environment
/// that sum leaves out.
fn environment_tests(cells: &[&Cell]) -> String {
    let measured = cells
        .iter()
        .filter_map(|cell| cell.counts)
        .map(|counts| counts.total)
        .reduce(|a, b| a + b);
    let unmeasured: Vec<String> = cells
        .iter()
        .filter(|cell| cell.counts.is_none())
        .map(package_tier)
        .collect();
    partial_measurement(
        measured.map(|total| total.to_string()),
        &unmeasured,
        "no producer recorded a test count for this environment",
    )
}

/// One area's summed Rust test count, over the test cells that can carry one.
///
/// `lint` and `check` have no cardinality to report and never will, so they are
/// excluded rather than named: listing every compile gate as an unmeasured cell
/// would bury the test cell that genuinely failed to record one.
fn area_tests(cells: &[&Cell]) -> String {
    let test_cells: Vec<&&Cell> = cells
        .iter()
        .filter(|cell| is_test_tier(&cell.key.tier))
        .collect();
    if test_cells.is_empty() {
        return format!("{UNRECORDED} (this area has no test cell)");
    }
    let measured = test_cells
        .iter()
        .filter_map(|cell| cell.counts)
        .map(|counts| counts.total)
        .reduce(|a, b| a + b);
    // The whole key, not `package_tier`: an area spans environments, so the
    // shorter label would name the same cell once per leg.
    let unmeasured: Vec<String> = test_cells
        .iter()
        .filter(|cell| cell.counts.is_none())
        .map(|cell| cell.key.to_string())
        .collect();
    partial_measurement(
        measured.map(|total| total.to_string()),
        &unmeasured,
        "no producer recorded a test count for this area",
    )
}

/// How an unmeasured cell names itself in a row that already fixes its
/// environment.
fn package_tier(cell: &&Cell) -> String {
    format!("{}/{}", cell.key.package, cell.key.tier)
}

/// One environment's companion-suite test count, or why there is none.
///
/// A suite that reported no cardinality — `tsc --noEmit` is pass/fail and has
/// none — is named rather than counted as `0`, which a reader would take for a
/// suite that ran and found nothing (AC13).
fn companion_tally(cells: &[&Cell]) -> String {
    let companions: Vec<&CompanionResult> =
        cells.iter().flat_map(|cell| cell.companions.iter()).collect();
    if companions.is_empty() {
        return "none declared".to_owned();
    }
    let counted: u32 = companions
        .iter()
        .filter_map(|companion| companion.counts.map(|counts| counts.total))
        .sum();
    let uncounted: Vec<&str> = companions
        .iter()
        .filter(|companion| companion.counts.is_none())
        .map(|companion| companion.suite.as_str())
        .collect();
    match (counted, uncounted.as_slice()) {
        (0, []) => "0".to_owned(),
        (total, []) => total.to_string(),
        (0, absent) => format!("{UNRECORDED} ({})", absent.join(", ")),
        (total, absent) => format!("{total} (+{UNRECORDED}: {})", absent.join(", ")),
    }
}

/// The lint gate's command duration, labeled as what it is.
///
/// A lint cell is always Linux's, but a recorded local lint may have satisfied
/// it, and then its row says whose. The duration is the `just _lint` command's,
/// not the job's elapsed time (R14).
fn render_lint_report(slices: &[Rollup]) -> String {
    let lint = Tier::parse("lint");
    let cells: Vec<&Cell> = slices
        .iter()
        .flat_map(|slice| slice.cells.iter())
        .filter(|cell| cell.key.tier == lint)
        .collect();
    if cells.is_empty() {
        return String::new();
    }

    let mut out = String::from("## Lint command duration\n\n");
    out.push_str(
        "The Linux lint result. Duration is the lint COMMAND's, not the job's \
         elapsed time.\n\n",
    );
    out.push_str("| package | environment | origin | command duration |\n| --- | --- | --- | --- |\n");
    for cell in cells {
        out.push_str(&format!(
            "| {} | {} | {} | {} |\n",
            cell_text(&cell.key.package),
            cell_text(&cell.key.environment),
            cell_text(cell.lint_credit.as_deref().unwrap_or(cell.origin.label())),
            match cell.duration_s {
                Some(duration) => format_duration(duration),
                None => format!("{UNRECORDED} (the producer recorded no command duration)"),
            }
        ));
    }
    out.push('\n');
    out
}

/// Render the combined view: one row per area, counted from the states its own
/// rollup already recorded.
fn render_combined_summary(slices: &[Rollup]) -> String {
    let mut by_area: BTreeMap<String, Vec<&Cell>> = BTreeMap::new();
    for slice in slices {
        for cell in &slice.cells {
            by_area.entry(cell.area.clone()).or_default().push(cell);
        }
    }

    let mut out = String::from("## CI results by area\n\n");
    out.push_str(
        "A reporting view of the slices each area's own rollup produced. It applies no \
         baseline, gap, missing-cell, or merge policy: each area owns its outcome.\n\n",
    );
    out.push_str(
        "| area | cells | passed | failed | missing | accepted gaps | reused | tests |\n\
         | --- | --- | --- | --- | --- | --- | --- | --- |\n",
    );

    for (area, cells) in &by_area {
        let count = |state: CellState| cells.iter().filter(|cell| cell.state == state).count();
        out.push_str(&format!(
            "| {} | {} | {} | {} | {} | {} | {} | {} |\n",
            cell_text(if area.is_empty() { "(ungrouped)" } else { area }),
            cells.len(),
            count(CellState::Pass),
            count(CellState::Fail),
            count(CellState::Missing),
            count(CellState::AcceptedGap),
            cells.iter().filter(|cell| cell.origin.is_reused()).count(),
            cell_text(&area_tests(cells)),
        ));
    }

    let evidence: Vec<&AcceptedEvidence> = slices
        .iter()
        .flat_map(|slice| slice.accepted_evidence.iter())
        .collect();
    if !evidence.is_empty() {
        out.push_str(&format!(
            "\n{} cell(s) were satisfied by verified evidence rather than executed; each \
             area's slice links the note that carried it.\n",
            evidence.len()
        ));
    }

    out
}

/// One result document, or one run's per-area slices folded into one.
///
/// A fold is a concatenation, never a re-judgement: each area's rollup already
/// took every policy decision its slice records. The run id is the first one
/// any slice carries. The same `{package, environment, tier}` in two slices is
/// refused, because a package belongs to exactly one area and letting one
/// slice shadow another would compare against a cell nobody produced.
fn load_rollups(paths: &[String], flag: &str) -> Result<Rollup> {
    let (first, rest) = paths
        .split_first()
        .ok_or_else(|| anyhow!("`--{flag}` is required\n\n{USAGE}"))?;
    let mut folded = load_rollup(Path::new(first))?;
    for raw in rest {
        let slice = load_rollup(Path::new(raw))?;
        if folded.run_id.is_none() {
            folded.run_id = slice.run_id;
        }
        for cell in slice.cells {
            if folded.cells.iter().any(|known| known.key == cell.key) {
                bail!("{raw}: cell {} is already present in an earlier `--{flag}` slice", cell.key);
            }
            folded.cells.push(cell);
        }
        folded.scope.extend(slice.scope);
        folded.accepted_evidence.extend(slice.accepted_evidence);
        folded.unplanned_completions.extend(slice.unplanned_completions);
        folded.records.extend(slice.records);
    }
    folded.areas = derived_areas(&folded.cells);
    Ok(folded)
}

fn load_rollup(path: &Path) -> Result<Rollup> {
    let text = fs::read_to_string(path)
        .with_context(|| format!("failed to read {}", path.display()))?;
    parse_rollup(&text, path)
}

/// Parse a result document, refusing another schema generation before any cell
/// is interpreted.
///
/// The version guard has to outrank the cell shape, because each generation
/// changed that shape: a version-3 cell's `counts` is a required object, so a
/// reader that deserialized first would report a serde field error for a
/// document whose actual problem is its generation. Both read paths go through
/// here so they cannot disagree about that order.
fn parse_rollup(text: &str, path: &Path) -> Result<Rollup> {
    /// Just enough of the document to decide whether the rest may be read.
    #[derive(Deserialize)]
    struct SchemaProbe {
        schema_version: u32,
    }

    let probe: SchemaProbe = serde_json::from_str(text).with_context(|| {
        format!(
            "result document {} has no readable `schema_version`",
            path.display()
        )
    })?;
    reject_old_schema(probe.schema_version, path)?;
    serde_json::from_str(text)
        .with_context(|| format!("invalid result document {}", path.display()))
}

/// Refuse a result document from another schema generation, in both
/// directions.
///
/// Every generation redefined what a cell means — version 1 was area-keyed,
/// version 2 moved identity onto the package, version 3 added the area-owned
/// result model, version 4 made `counts` an optional measurement, version 5
/// added the completion contract — so reading
/// one as another mis-keys or mis-reads cells instead of failing loudly. The
/// error names the migration that actually applies, and a generation with no
/// named migration says so rather than claiming someone else's.
fn reject_old_schema(version: u32, path: &Path) -> Result<()> {
    if version > RESULT_SCHEMA_VERSION {
        bail!(
            "result schema_version {} in {} is newer than this tool understands \
             ({RESULT_SCHEMA_VERSION})",
            version,
            path.display()
        );
    }
    if version == RESULT_SCHEMA_VERSION {
        return Ok(());
    }
    let migration = match version {
        1 => "schema_version 1 is area-keyed, and this tool reads package-keyed, \
              area-grouped cells — see fixes/2026-08-06-cicd/plan.md (Phase 4)",
        2 => "schema_version 3 adds each cell's area, origin, and evidence — see \
              fixes/2026-09-11-cicd-cleanup/plan.md (Phase 5)",
        3 => "schema_version 4 makes each cell's counts an optional measurement, so a cell \
              nobody measured carries no count instead of a zero — see \
              fixes/2026-09-13-cicd-redundancies/spec.md",
        4 => "schema_version 5 judges each executing cell by its producer's completion \
              record, and a version-4 cell carries none, so reading one here would \
              certify it without its proof — see 2026-09-19-direct-cell-execution",
        _ => "its cell contract is not the one this tool reads",
    };
    bail!(
        "result document {} is schema_version {version}; this tool reads \
         schema_version {RESULT_SCHEMA_VERSION}: {migration}. Re-run the rollup that \
         produced it",
        path.display()
    );
}

type ExpectedTests = BTreeMap<(String, Tier), BTreeMap<String, Vec<String>>>;

fn load_expected_manifests(args: &Args) -> Result<ExpectedTests> {
    let mut expected: ExpectedTests = BTreeMap::new();
    for raw in args.many("expected-manifest") {
        let path = PathBuf::from(raw);
        let text = fs::read_to_string(&path)
            .with_context(|| format!("failed to read {}", path.display()))?;
        // The generation outranks the shape, as for a result document: a
        // version-2 manifest's per-package value is an object, and a reader
        // that deserialized first would report a field error instead of the
        // manifest's actual problem.
        #[derive(Deserialize)]
        struct VersionProbe {
            #[serde(default)]
            schema_version: u32,
        }
        let probe: VersionProbe = serde_json::from_str(&text)
            .with_context(|| format!("invalid expected-test manifest {}", path.display()))?;
        if probe.schema_version > EXPECTED_MANIFEST_SCHEMA_VERSION {
            bail!(
                "expected-test manifest {} has schema_version {} (max \
                 {EXPECTED_MANIFEST_SCHEMA_VERSION}); a version-2 listing is its \
                 producer's, compared by scripts/ci/completion.py before the \
                 completion record is written, and this audit reads the record instead",
                path.display(),
                probe.schema_version
            );
        }
        let manifest: ExpectedManifest = serde_json::from_str(&text)
            .with_context(|| format!("invalid expected-test manifest {}", path.display()))?;
        let bucket = expected
            .entry((manifest.environment.clone(), manifest.tier.clone()))
            .or_default();
        for (package, tests) in manifest.packages {
            bucket.entry(package).or_default().extend(tests);
        }
    }
    Ok(expected)
}

fn write_out(path: &Path, contents: &str) -> Result<()> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)
                .with_context(|| format!("failed to create {}", parent.display()))?;
        }
    }
    fs::write(path, contents).with_context(|| format!("failed to write {}", path.display()))
}

fn append_summary(args: &Args, markdown: &str) -> Result<()> {
    let target = args
        .one("summary")
        .map(str::to_owned)
        .or_else(|| std::env::var("GITHUB_STEP_SUMMARY").ok());
    let Some(target) = target else { return Ok(()) };
    if target.trim().is_empty() {
        return Ok(());
    }

    use std::io::Write;
    let path = Path::new(&target);
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).ok();
        }
    }
    let mut file = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .with_context(|| format!("failed to open summary {}", path.display()))?;
    file.write_all(markdown.as_bytes())
        .with_context(|| format!("failed to write summary {}", path.display()))
}

#[cfg(test)]
#[path = "ci-rollup-tests.rs"]
mod tests;
