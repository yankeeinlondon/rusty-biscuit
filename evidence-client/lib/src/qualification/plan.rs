//! The resolved-plan facts qualification reads, validated strictly.
//!
//! This is deliberately not a port of `schema.validate_resolved_plan`: the
//! planner owns the whole document, and qualification reads only the fields
//! below. Each is checked with a located problem; every other field is
//! ignored, so a plan generation that adds fields stays readable.
//!
//! | Field | Rule |
//! | --- | --- |
//! | `schema_version` | an integer from 7 to 15 ([`PlanGeneration`]); read first, so another generation is refused before its shape is |
//! | `head` | absent or a string: the commit the plan was resolved for |
//! | `packages` | absent (no closures) or a list of objects |
//! | `packages[].package` | string |
//! | `packages[].input_paths` | absent or `[]`: no closure (exact tree only); otherwise a list of strings; `null` is invalid |
//! | `packages[].input_exclusions`, `input_additions` | both absent, or both lists of strings; one alone is invalid |
//! | `cells[].package` | string |
//! | `cells[].environment` | one of the four environments |
//! | `cells[].gate` | one of the five gates |
//! | `cells[].reusable` | boolean |
//! | `cells[].test_filter` | absent or a string; `""` is not narrowed |
//! | `cells[].backends`, `target_kinds`, `dependents` | absent or a list of strings |
//! | `cells[].build` | absent or a string |
//! | `cells[].companions` | absent or a list of objects with a string `name` |
//! | `cells[].companions[].maintenance` | absent (an ordinary companion) or `{cases: [string], inputs: [string]}`; `null` is invalid |
//! | `cells[].companions_only` | absent (ordinary work) or `true` |
//! | `cells[].execution` | absent or a string; only `"execute"` marks work the run performs |
//! | `builds[]` | absent or a list of `{key: string, identity: {features?: string}}` |
//! | `rust_toolchain` | absent, or a non-empty string: the committed `rust-toolchain.toml` channel the plan was resolved with |
//! | `environments[]`, `reporting_environments[]` | not validated here; [`environment`] derives each record's execution contract, and a record it cannot read yields no contract |
//!
//! A `{package, environment, gate}` key may appear once among `cells`.
//!
//! Versions 11, 13, 15, and historical 9 also carry the reporting arrays
//! ([`PlanGeneration::reports`]), read by [`reporting`] and exposed through
//! [`Plan::reporting`]; any other version carrying one of them, or a
//! `packages[].reporting_only`, is refused. Such a generation's reporting
//! facts are [`ReportingFacts::Unknown`], never an empty selection.

use std::collections::{BTreeMap, BTreeSet};

use crate::canonical::{
    Json, Object, Problem, canonical, child_pointer, identity, index_pointer,
};
use crate::contracts::{ENVIRONMENTS, FILTER_KINDS, FilterKind, GATES, TestFilter};
use crate::error::EvidenceError;
use crate::git_inputs::routes::Refinement;
use crate::git_inputs::{CellInputs, ObjectId, PackageClosure, cell_inputs};
use crate::keys::CellKey;

pub mod environment;
pub mod reporting;

use environment::ExecutionContract;
use reporting::{Reporting, Requirement};

/// The largest plan document read. Resolved plans are not new control
/// documents, and a full-workspace plan is several hundred KiB.
pub const PLAN_SIZE_LIMIT: usize = 8 * 1024 * 1024;

/// A companion suite a cell must run, by name and the identity of the
/// plan's record for it (SHA-256 of its canonical JSON).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct PlannedCompanion {
    pub name: String,
    pub identity: String,
    /// The registered maintenance suite's attachment; `None` for an
    /// ordinary companion, whose result no evidence proves.
    pub maintenance: Option<MaintenanceAttachment>,
}

/// A maintenance attachment as the plan carries it: the exact committed
/// inputs its result is bound to and the cases an L1 run must report (none
/// on lint).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct MaintenanceAttachment {
    pub cases: Vec<String>,
    pub inputs: Vec<String>,
}

/// One cell of the plan, reduced to what qualification reads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlannedCell {
    pub cell: CellKey,
    /// The narrowed test filter; `None` for a full-tier cell (absent or
    /// empty in the plan).
    pub test_filter: Option<TestFilter>,
    pub backends: Vec<String>,
    pub build: Option<String>,
    /// The planner's verdict on whether evidence may ever stand in for the
    /// cell. `false` for lint, a check that compiles dependents, and a cell
    /// that runs companion suites.
    pub reusable: bool,
    pub target_kinds: Vec<String>,
    pub dependents: Vec<String>,
    pub companions: Vec<PlannedCompanion>,
    /// The cell's work is its companions alone: no Cargo build or tests.
    pub companions_only: bool,
    /// The plan's `execution` is `execute` (or absent, as in older
    /// samples): the run performs the cell rather than reusing it.
    pub executes: bool,
    /// A reporting plan's requirement features for the cell, which outlive
    /// a pruned build record; `None` for a generation without reporting
    /// arrays.
    pub requirement_features: Option<String>,
    /// Whether the plan gives the tests a changed file selects to one
    /// environment (before version 14) rather than to every one.
    pub input_tests_run_once: bool,
    /// Carried only as a reporting requirement: evaluated for the
    /// advisory, never dispatched or accepted for dispatch.
    pub reporting_only: bool,
}

/// One build record: its key and the feature arguments it was keyed on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlannedBuild {
    pub key: String,
    pub features: String,
}

/// A resolved-plan generation this reader accepts.
///
/// Versions 7, 8, and 9 are stored history: they also carry the retired
/// `archive_guard` scan scope, which no reader here interprets. Versions 10
/// and 11 are 8 and 9 without it, and 12 and 13 are 10 and 11 with the
/// maintenance shapes, and 14 and 15 are 12 and 13 with the change-aware
/// members. This reader reads those whatever the generation
/// (`validate_resolved_plan` refuses them in an earlier one).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PlanGeneration {
    /// Historical: read for stored plans and hosted recovery.
    V7,
    /// Historical: what the planner wrote before version 10.
    V8,
    /// Historical: version 8 plus the reporting arrays.
    V9,
    /// What the planner wrote before version 12; still written on request.
    V10,
    /// Version 10 plus the reporting arrays.
    V11,
    /// What the planner wrote before version 14: version 10 plus the
    /// maintenance shapes. Still written on request.
    V12,
    /// Version 12 plus the reporting arrays.
    V13,
    /// What the planner writes: version 12 plus the change-aware members.
    V14,
    /// Version 14 plus the reporting arrays.
    V15,
}

impl PlannedCell {
    /// Whether another environment's exact-tree run can prove the cell: a
    /// `test-input` filter selects tests that only read a changed file, and a
    /// plan that gives them to one environment lets any prove them. A
    /// maintenance result proves only the environment that ran it.
    pub fn crosses_environments(&self) -> bool {
        self.input_tests_run_once
            && self.test_filter.as_ref().is_some_and(|filter| filter.kind == FilterKind::TestInput) && !self.maintenance_bearing()
    }

    /// Whether a run on `environment` can prove the cell: its own always
    /// can, another only as [`Self::crosses_environments`] says.
    pub fn admits_run_on(&self, environment: &str) -> bool {
        self.cell.environment == environment || self.crosses_environments()
    }

    /// The environments whose records can concern the cell: its own, or every
    /// one when it [crosses environments](Self::crosses_environments).
    pub fn evidence_environments(&self) -> Vec<&str> {
        if self.crosses_environments() {
            return ENVIRONMENTS.to_vec();
        }
        vec![self.cell.environment.as_str()]
    }

    /// Whether any companion is a maintenance attachment, whose result binds
    /// the cell to [`super::maintenance_gate_identity`].
    pub fn maintenance_bearing(&self) -> bool {
        self.companions.iter().any(|companion| companion.maintenance.is_some())
    }

    /// Whether a pass of the cell's selected tests at another commit proves
    /// it when their inputs are unchanged. A plan that runs input tests once
    /// for every environment, and a maintenance check, need the exact tree.
    pub fn selected_tests_qualify_by_inputs(&self) -> bool {
        !self.input_tests_run_once && !self.maintenance_bearing()
    }

    /// Whether a companion carries no maintenance attachment: its result is
    /// never evidence, so the cell is never reused.
    pub fn has_ordinary_companion(&self) -> bool {
        self.companions.iter().any(|companion| companion.maintenance.is_none())
    }
}

impl PlanGeneration {
    pub fn number(self) -> u32 {
        match self {
            Self::V7 => 7,
            Self::V8 => 8,
            Self::V9 => crate::contracts::HISTORICAL_REPORTING_PLAN_SCHEMA_VERSION,
            Self::V10 => crate::contracts::EARLIER_PLAN_SCHEMA_VERSION,
            Self::V11 => crate::contracts::EARLIER_REPORTING_PLAN_SCHEMA_VERSION,
            Self::V12 => crate::contracts::PREDECESSOR_PLAN_SCHEMA_VERSION,
            Self::V13 => crate::contracts::PREDECESSOR_REPORTING_PLAN_SCHEMA_VERSION,
            Self::V14 => crate::contracts::RESOLVED_PLAN_SCHEMA_VERSION,
            Self::V15 => crate::contracts::REPORTING_PLAN_SCHEMA_VERSION,
        }
    }

    /// Whether the generation carries the reporting arrays (version 11, 13,
    /// or 15, or historical 9), and with them the decided lint/check acceptance,
    /// command observations, and stated fresh-output guards.
    pub fn reports(self) -> bool {
        matches!(self, Self::V9 | Self::V11 | Self::V13 | Self::V15)
    }

    /// Whether a plan of the generation takes a lint cell's own command
    /// evidence. An earlier plan without reporting arrays always executes lint.
    pub fn credits_lint(self) -> bool {
        self.reports() || self == Self::V14
    }

    fn of(number: u64) -> Option<Self> {
        [
            Self::V7,
            Self::V8,
            Self::V9,
            Self::V10,
            Self::V11,
            Self::V12,
            Self::V13,
            Self::V14,
            Self::V15,
        ]
        .into_iter()
        .find(|generation| u64::from(generation.number()) == number)
    }
}

/// What a plan says about pre-reuse requirements and fresh-output guards.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReportingFacts<'a> {
    /// A generation without the reporting arrays states neither. A consumer runs every guard its
    /// plan could need and reports no requirement as satisfied or absent.
    Unknown { generation: PlanGeneration },
    /// A reporting plan's statement; each list may be empty.
    Known(&'a Reporting),
}

/// What a package record states about its lint and check commands.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct PackageCommands {
    check_args: Option<String>,
    runner_tools: Vec<String>,
}

/// The validated facts of a resolved plan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    generation: PlanGeneration,
    head: Option<ObjectId>,
    packages: Vec<PackageClosure>,
    cells: Vec<PlannedCell>,
    builds: Vec<PlannedBuild>,
    reporting: Option<Reporting>,
    contracts: BTreeMap<String, Result<ExecutionContract, String>>,
    rust_toolchain: Option<String>,
    commands: BTreeMap<String, PackageCommands>,
}

impl Plan {
    /// Loads and validates plan bytes. `source` names the file or object in
    /// the error.
    ///
    /// # Errors
    ///
    /// [`EvidenceError::InvalidInput`] listing every located problem.
    pub fn from_bytes(bytes: &[u8], source: &str) -> Result<Self, EvidenceError> {
        let value = crate::plan_contract::load_document(bytes)
            .map_err(|problem| invalid(source, &[problem]))?;
        Self::from_value(&value, source)
    }

    /// Validates an already loaded plan.
    ///
    /// # Errors
    ///
    /// [`EvidenceError::InvalidInput`] listing every located problem.
    pub fn from_value(value: &Json, source: &str) -> Result<Self, EvidenceError> {
        let mut problems = Vec::new();
        let plan = read_plan(value, &mut problems);
        match plan {
            Some(plan) if problems.is_empty() => Ok(plan),
            _ => Err(invalid(source, &problems)),
        }
    }

    /// The commit the plan was resolved for, when it states one.
    pub(crate) fn head(&self) -> Option<&ObjectId> {
        self.head.as_ref()
    }

    pub fn generation(&self) -> PlanGeneration {
        self.generation
    }

    /// The committed toolchain channel (`rust-toolchain.toml`) the plan was
    /// resolved with; the planner states it in a reporting plan.
    pub fn rust_toolchain(&self) -> Option<&str> {
        self.rust_toolchain.as_deref()
    }

    /// The exact command a `lint` or `check` cell runs, as every producer
    /// records it: the shared lint recipe, or `cargo check` with the package's
    /// planned arguments. `None` when the plan states no arguments for a
    /// check's package, or `cell` runs no command.
    pub fn planned_command(&self, cell: &CellKey) -> Option<Vec<String>> {
        match cell.gate.as_str() {
            "lint" => Some(["just", "_lint", &cell.package].map(str::to_owned).to_vec()),
            "check" => {
                let arguments = self.commands.get(&cell.package)?.check_args.as_deref()?;
                Some(["cargo", "check"].into_iter().chain(arguments.split_whitespace()).map(str::to_owned).collect())
            }
            _ => None,
        }
    }

    /// The `runner_tools` the record of `package` names.
    pub(crate) fn runner_tools(&self, package: &str) -> &[String] {
        self.commands.get(package).map_or(&[], |commands| &commands.runner_tools)
    }

    /// The pre-reuse requirements and guard selection, separate from the
    /// dispatch [`cells`](Self::cells).
    pub fn reporting(&self) -> ReportingFacts<'_> {
        match &self.reporting {
            Some(reporting) => ReportingFacts::Known(reporting),
            None => ReportingFacts::Unknown {
                generation: self.generation,
            },
        }
    }

    pub fn packages(&self) -> &[PackageClosure] {
        &self.packages
    }

    pub fn cells(&self) -> &[PlannedCell] {
        &self.cells
    }

    pub fn builds(&self) -> &[PlannedBuild] {
        &self.builds
    }

    pub fn cell(&self, key: &CellKey) -> Option<&PlannedCell> {
        self.cells.iter().find(|planned| &planned.cell == key)
    }

    /// The planned cell a run of `key`'s package and gate on `key`'s
    /// environment can satisfy: that cell itself, or, when the plan has none
    /// there, another environment's cell that admits the run
    /// ([`PlannedCell::admits_run_on`]).
    pub fn satisfied_by(&self, key: &CellKey) -> Option<&PlannedCell> {
        self.cell(key).or_else(|| {
            self.cells.iter().find(|planned| {
                planned.cell.package == key.package
                    && planned.cell.gate == key.gate
                    && planned.admits_run_on(&key.environment)
            })
        })
    }

    /// The filter a nextest run of `key`'s package and gate applied on its
    /// environment: the plan's own cell there decides, unless it runs no
    /// Cargo tests. Without one, the run can only have been another
    /// environment's `test-input` cell, and a record that left the filter
    /// out would claim the whole tier.
    pub fn test_filter_here(&self, key: &CellKey) -> Option<&TestFilter> {
        match self.cell(key).filter(|planned| !planned.companions_only) {
            Some(own) => own.test_filter.as_ref(),
            None => self
                .cells
                .iter()
                .filter(|planned| planned.cell.package == key.package && planned.cell.gate == key.gate)
                .filter(|planned| planned.cell.environment != key.environment)
                .filter_map(|planned| planned.test_filter.as_ref())
                .find(|filter| filter.kind == FilterKind::TestInput),
        }
    }

    /// `local_evidence._planned_features`: the features of the build the
    /// cell names, or `""`. A reporting plan's requirement features take
    /// precedence, because a reused cell's build record is pruned.
    pub fn planned_features<'a>(&'a self, planned: &'a PlannedCell) -> &'a str {
        if let Some(features) = &planned.requirement_features {
            return features;
        }
        planned
            .build
            .as_deref()
            .and_then(|key| self.builds.iter().find(|build| build.key == key))
            .map_or("", |build| build.features.as_str())
    }

    /// The reporting requirement row of `cell`, if the plan states one.
    pub fn requirement(&self, cell: &CellKey) -> Option<&Requirement> {
        self.reporting.as_ref()?.requirements().iter().find(|row| &row.cell == cell)
    }

    /// The execution contract of `environment`; `Err` says why the plan
    /// establishes none (including an environment it carries no record for).
    pub fn execution_contract(&self, environment: &str) -> Result<&ExecutionContract, String> {
        match self.contracts.get(environment) {
            Some(Ok(contract)) => Ok(contract),
            Some(Err(reason)) => Err(reason.clone()),
            None => Err(format!("the plan carries no {environment} environment record")),
        }
    }

    /// The plan without its ordinary companion suites, whose results no
    /// evidence states: what remains of each cell is what evidence can prove.
    pub(crate) fn without_unprovable_companions(&self) -> Plan {
        let mut plan = self.clone();
        for cell in &mut plan.cells {
            cell.companions.retain(|companion| companion.maintenance.is_some());
        }
        plan
    }

    /// The plan with every cell's whole tier in place of its selected tests.
    pub(crate) fn un_narrowed(&self) -> Plan {
        let mut plan = self.clone();
        for cell in &mut plan.cells {
            cell.test_filter = None;
        }
        plan
    }

    /// The plan qualification evaluates: for a reporting plan, the dispatch cells
    /// plus a [`PlannedCell::reporting_only`] cell for every requirement no
    /// dispatch cell covers; otherwise the plan itself.
    pub(crate) fn evaluation_plan(&self) -> Plan {
        let mut plan = self.clone();
        let Some(reporting) = &self.reporting else {
            return plan;
        };
        for row in reporting.requirements() {
            if plan.cell(&row.cell).is_some() {
                continue;
            }
            let coverage = &row.coverage;
            let dependents = coverage.dependents.clone().unwrap_or_default();
            plan.cells.push(PlannedCell {
                cell: row.cell.clone(),
                test_filter: coverage.test_filter.clone(),
                backends: coverage.backends.clone().unwrap_or_default(),
                build: None,
                reusable: row.cell.gate != "lint" && coverage.companions.is_empty() && dependents.is_empty(),
                target_kinds: coverage.target_kinds.clone(),
                dependents,
                // A requirement names companions only; the record identity a
                // command observation binds is unknown, so a reporting-only
                // command cell with companions stays unproved.
                companions: coverage
                    .companions
                    .iter()
                    .map(|name| PlannedCompanion { name: name.clone(), identity: String::new(), maintenance: None })
                    .collect(),
                companions_only: false,
                executes: false,
                requirement_features: Some(coverage.features.clone()),
                input_tests_run_once: self.generation < PlanGeneration::V14,
                reporting_only: true,
            });
        }
        plan
    }

    /// What the identity of a cell of `package` under `gate` covers; `None`
    /// means exact tree only.
    pub fn cell_inputs(&self, package: &str, gate: &str) -> Option<CellInputs> {
        cell_inputs(&self.packages, package, gate, self.head.as_ref())
    }

    /// What the identity of `planned` covers: [`cell_inputs`](Self::cell_inputs),
    /// and for selected L1 tests also the paths they name, which the package's
    /// closure need not hold. `None` means exact tree only, as when the plan
    /// does not state those paths.
    pub fn inputs_of(&self, planned: &PlannedCell) -> Option<CellInputs> {
        let CellKey { package, gate, .. } = &planned.cell;
        let mut inputs = self.cell_inputs(package, gate)?;
        if planned.test_filter.is_some() {
            if !planned.selected_tests_qualify_by_inputs() {
                return None;
            }
            if gate == "L1" {
                let entry = self.packages.iter().find(|entry| &entry.package == package)?;
                inputs.whole_paths = entry.selected_test_reads.clone()?;
            }
        }
        Some(inputs)
    }

    /// Whether the plan states the files of the unchanged dependents
    /// `package`'s check compiles, so its identity covers them.
    pub(crate) fn states_dependent_inputs(&self, package: &str) -> bool {
        self.packages.iter().any(|entry| entry.package == package && !entry.dependent_paths.is_empty())
    }
}

fn invalid(source: &str, problems: &[Problem]) -> EvidenceError {
    let joined: Vec<String> = problems.iter().map(Problem::to_string).collect();
    EvidenceError::InvalidInput(format!("{source}: {}", joined.join("; ")))
}

fn problem(problems: &mut Vec<Problem>, pointer: &str, detail: &str) {
    problems.push(Problem::new(
        "invalid-plan",
        pointer,
        format!("invalid-plan: {detail}"),
    ));
}

fn read_plan(value: &Json, problems: &mut Vec<Problem>) -> Option<Plan> {
    let Some(root) = value.as_object() else {
        problem(problems, "", "the resolved plan must be a JSON object");
        return None;
    };
    // Version before shape: another generation usually differs in both.
    let generation = read_generation(root, problems)?;
    // Absent is "none"; an invalid list leaves its problems, so the plan is
    // refused whatever the default here.
    let packages = optional_list(root, "", "packages", problems, read_package).unwrap_or_default();
    let cells = required_list(root, "", "cells", problems, read_cell);
    let builds = optional_list(root, "", "builds", problems, read_build).unwrap_or_default();
    let rust_toolchain = match root.get("rust_toolchain").map(Json::as_str) {
        None => None,
        Some(Some(channel)) if !channel.is_empty() => Some(channel.to_owned()),
        Some(_) => {
            problem(problems, "/rust_toolchain", "must be a non-empty string when present");
            None
        }
    };
    let head = optional_string(root, "", "head", problems).ok()?.map(ObjectId);
    let cells = cells?;
    let mut seen = BTreeSet::new();
    for (index, planned) in cells.iter().enumerate() {
        if !seen.insert(&planned.cell) {
            problem(
                problems,
                &index_pointer("/cells", index),
                "repeats a {package, environment, gate} key an earlier cell has",
            );
        }
    }
    let mut cells = cells;
    for planned in &mut cells {
        planned.input_tests_run_once = generation < PlanGeneration::V14;
    }
    let reporting = match generation {
        reporting if reporting.reports() => {
            let reporting = reporting::read(root, &cells, problems)?;
            for planned in &mut cells {
                planned.requirement_features = reporting
                    .requirements()
                    .iter()
                    .find(|row| row.cell == planned.cell)
                    .map(|row| row.coverage.features.clone());
            }
            Some(reporting)
        }
        older => {
            reporting::refuse_in_older(root, older.number(), problems);
            None
        }
    };
    Some(Plan {
        generation,
        head,
        packages,
        cells,
        builds,
        reporting,
        contracts: environment::read(root),
        rust_toolchain,
        commands: read_commands(root),
    })
}

/// A package without a string `check_args` states none, so no check of it is
/// ever compared as equal.
fn read_commands(root: &Object) -> BTreeMap<String, PackageCommands> {
    let packages = root.get("packages").and_then(Json::as_array).unwrap_or_default();
    packages
        .iter()
        .filter_map(|package| {
            let package = package.as_object()?;
            let tools = package.get("runner_tools").and_then(Json::as_array).unwrap_or_default();
            let commands = PackageCommands {
                check_args: package.get("check_args").and_then(Json::as_str).map(str::to_owned),
                runner_tools: tools.iter().filter_map(Json::as_str).map(str::to_owned).collect(),
            };
            Some((package.get("package")?.as_str()?.to_owned(), commands))
        })
        .collect()
}

fn read_generation(root: &Object, problems: &mut Vec<Problem>) -> Option<PlanGeneration> {
    let readable = "7 to 15";
    let detail = match root.get("schema_version") {
        None => format!("is required; this reader reads versions {readable}"),
        Some(value) => match value.as_u64() {
            Some(number) => match PlanGeneration::of(number) {
                Some(generation) => return Some(generation),
                None => format!("is {number}; this reader reads versions {readable}"),
            },
            None => format!("must be an integer from {readable}"),
        },
    };
    problem(problems, "/schema_version", &detail);
    None
}

type Reader<T> = fn(&Object, &str, &mut Vec<Problem>) -> Option<T>;

/// Every element read; `None` when any element (or the list) is invalid,
/// with each bad element reported. A bad member is never filtered away.
fn list<T>(value: &Json, pointer: &str, problems: &mut Vec<Problem>, read: Reader<T>) -> Option<Vec<T>> {
    let Some(items) = value.as_array() else {
        problem(problems, pointer, "must be a list");
        return None;
    };
    let mut read_all = Some(Vec::with_capacity(items.len()));
    for (index, item) in items.iter().enumerate() {
        let at = index_pointer(pointer, index);
        let element = match item.as_object() {
            Some(object) => read(object, &at, problems),
            None => {
                problem(problems, &at, "must be an object");
                None
            }
        };
        match (element, read_all.as_mut()) {
            (Some(element), Some(all)) => all.push(element),
            _ => read_all = None,
        }
    }
    read_all
}

fn required_list<T>(
    object: &Object,
    pointer: &str,
    name: &str,
    problems: &mut Vec<Problem>,
    read: Reader<T>,
) -> Option<Vec<T>> {
    let at = child_pointer(pointer, name);
    match object.get(name) {
        None => {
            problem(problems, &at, "is required");
            None
        }
        Some(value) => list(value, &at, problems, read),
    }
}

/// `None` when absent; an explicit `null` is invalid.
fn optional_list<T>(
    object: &Object,
    pointer: &str,
    name: &str,
    problems: &mut Vec<Problem>,
    read: Reader<T>,
) -> Option<Vec<T>> {
    let value = object.get(name)?;
    list(value, &child_pointer(pointer, name), problems, read)
}

fn required_string(object: &Object, pointer: &str, name: &str, problems: &mut Vec<Problem>) -> Option<String> {
    let at = child_pointer(pointer, name);
    match object.get(name) {
        None => {
            problem(problems, &at, "is required");
            None
        }
        Some(value) => string(value, &at, problems),
    }
}

fn string(value: &Json, pointer: &str, problems: &mut Vec<Problem>) -> Option<String> {
    match value.as_str() {
        Some(text) => Some(text.to_owned()),
        None => {
            problem(problems, pointer, "must be a string");
            None
        }
    }
}

/// `Ok(None)` when absent.
fn optional_string(object: &Object, pointer: &str, name: &str, problems: &mut Vec<Problem>) -> Result<Option<String>, ()> {
    match object.get(name) {
        None => Ok(None),
        Some(value) => string(value, &child_pointer(pointer, name), problems)
            .map(Some)
            .ok_or(()),
    }
}

/// Absent is `[]`.
fn string_list(object: &Object, pointer: &str, name: &str, problems: &mut Vec<Problem>) -> Option<Vec<String>> {
    let Some(value) = object.get(name) else {
        return Some(Vec::new());
    };
    strings(value, &child_pointer(pointer, name), problems)
}

fn strings(value: &Json, pointer: &str, problems: &mut Vec<Problem>) -> Option<Vec<String>> {
    let Some(items) = value.as_array() else {
        problem(problems, pointer, "must be a list of strings");
        return None;
    };
    let mut all = Some(Vec::with_capacity(items.len()));
    for (index, item) in items.iter().enumerate() {
        match (string(item, &index_pointer(pointer, index), problems), all.as_mut()) {
            (Some(text), Some(all)) => all.push(text),
            _ => all = None,
        }
    }
    all
}

fn one_of(value: Option<String>, allowed: &[&str], pointer: &str, problems: &mut Vec<Problem>) -> Option<String> {
    let value = value?;
    if allowed.contains(&value.as_str()) {
        Some(value)
    } else {
        problem(
            problems,
            pointer,
            &format!("must be one of {}", allowed.join(", ")),
        );
        None
    }
}

fn read_package(object: &Object, pointer: &str, problems: &mut Vec<Problem>) -> Option<PackageClosure> {
    let package = required_string(object, pointer, "package", problems);
    let input_paths = match object.get("input_paths") {
        None => Some(None),
        Some(value) => strings(value, &child_pointer(pointer, "input_paths"), problems).map(Some),
    };
    let stated = ["input_exclusions", "input_additions"].map(|name| object.contains(name));
    let refinement = match stated {
        [false, false] => Some(None),
        [true, true] => {
            let exclusions = string_list(object, pointer, "input_exclusions", problems);
            let additions = string_list(object, pointer, "input_additions", problems);
            exclusions
                .zip(additions)
                .map(|(exclusions, additions)| Some(Refinement { exclusions, additions }))
        }
        _ => {
            problem(problems, pointer, "input_exclusions and input_additions are written together");
            None
        }
    };
    let dependent_paths = match object.get("dependent_seam").and_then(Json::as_object) {
        None => Some(Vec::new()),
        Some(seam) => string_list(seam, &child_pointer(pointer, "dependent_seam"), "input_paths", problems),
    };
    let selected_test_reads = if object.contains("selected_test_reads") {
        string_list(object, pointer, "selected_test_reads", problems).map(Some)
    } else {
        Some(None)
    };
    Some(PackageClosure {
        package: package?,
        input_paths: input_paths?,
        refinement: refinement?,
        dependent_paths: dependent_paths?,
        selected_test_reads: selected_test_reads?,
    })
}

fn read_cell(object: &Object, pointer: &str, problems: &mut Vec<Problem>) -> Option<PlannedCell> {
    let package = required_string(object, pointer, "package", problems);
    let environment = one_of(
        required_string(object, pointer, "environment", problems),
        ENVIRONMENTS,
        &child_pointer(pointer, "environment"),
        problems,
    );
    let gate = one_of(
        required_string(object, pointer, "gate", problems),
        GATES,
        &child_pointer(pointer, "gate"),
        problems,
    );
    let reusable = match object.get("reusable") {
        None => {
            problem(problems, &child_pointer(pointer, "reusable"), "is required");
            None
        }
        Some(Json::Bool(flag)) => Some(*flag),
        Some(_) => {
            problem(problems, &child_pointer(pointer, "reusable"), "must be a boolean");
            None
        }
    };
    let test_filter = read_filter(object, pointer, problems);
    let build = optional_string(object, pointer, "build", problems);
    let backends = string_list(object, pointer, "backends", problems);
    let target_kinds = string_list(object, pointer, "target_kinds", problems);
    let dependents = string_list(object, pointer, "dependents", problems);
    let companions = match object.get("companions") {
        None => Some(Vec::new()),
        Some(value) => list(value, &child_pointer(pointer, "companions"), problems, read_companion),
    };
    let companions_only = match object.get("companions_only") {
        None => Some(false),
        Some(Json::Bool(true)) => Some(true),
        Some(_) => {
            problem(problems, &child_pointer(pointer, "companions_only"), "must be true when present");
            None
        }
    };
    let execution = optional_string(object, pointer, "execution", problems);
    Some(PlannedCell {
        cell: CellKey {
            package: package?,
            environment: environment?,
            gate: gate?,
        },
        test_filter: test_filter?,
        backends: backends?,
        build: build.ok()?,
        reusable: reusable?,
        target_kinds: target_kinds?,
        dependents: dependents?,
        companions: companions?,
        companions_only: companions_only?,
        executes: execution.ok()?.is_none_or(|execution| execution == "execute"),
        requirement_features: None,
        input_tests_run_once: false,
        reporting_only: false,
    })
}

/// A cell's or coverage row's `test_filter` and `filter_kind`. The outer
/// `None` means a problem was recorded.
fn read_filter(object: &Object, pointer: &str, problems: &mut Vec<Problem>) -> Option<Option<TestFilter>> {
    let expression = optional_string(object, pointer, "test_filter", problems);
    let kind = optional_string(object, pointer, "filter_kind", problems).ok()?;
    // Absent in every generation before 14, which knew only one kind.
    let kind = kind.map_or(Some(FilterKind::TestInput), |kind| FilterKind::parse(&kind));
    let Some(kind) = kind else {
        problem(problems, &child_pointer(pointer, "filter_kind"), &format!("must be one of {}", FILTER_KINDS.join(", ")));
        return None;
    };
    Some(expression.ok()?.filter(|filter| !filter.is_empty()).map(|filter| TestFilter::new(kind, filter)))
}

fn read_companion(object: &Object, pointer: &str, problems: &mut Vec<Problem>) -> Option<PlannedCompanion> {
    let name = required_string(object, pointer, "name", problems);
    let maintenance = match object.get("maintenance") {
        None => Some(None),
        Some(Json::Object(attachment)) => {
            let at = child_pointer(pointer, "maintenance");
            let cases = required_strings(attachment, &at, "cases", problems);
            let inputs = required_strings(attachment, &at, "inputs", problems);
            match (cases, inputs) {
                (Some(cases), Some(inputs)) => Some(Some(MaintenanceAttachment { cases, inputs })),
                _ => None,
            }
        }
        Some(_) => {
            problem(problems, &child_pointer(pointer, "maintenance"), "must be an object when present");
            None
        }
    };
    Some(PlannedCompanion {
        name: name?,
        identity: identity(&canonical(&Json::Object(object.clone()))),
        maintenance: maintenance?,
    })
}

/// A required list of strings; absent and `null` are both invalid.
fn required_strings(object: &Object, pointer: &str, name: &str, problems: &mut Vec<Problem>) -> Option<Vec<String>> {
    let at = child_pointer(pointer, name);
    match object.get(name) {
        None => {
            problem(problems, &at, "is required");
            None
        }
        Some(value) => strings(value, &at, problems),
    }
}

fn read_build(object: &Object, pointer: &str, problems: &mut Vec<Problem>) -> Option<PlannedBuild> {
    let key = required_string(object, pointer, "key", problems);
    let at = child_pointer(pointer, "identity");
    let features = match object.get("identity") {
        None => {
            problem(problems, &at, "is required");
            None
        }
        Some(Json::Object(identity)) => optional_string(identity, &at, "features", problems)
            .ok()
            .map(Option::unwrap_or_default),
        Some(_) => {
            problem(problems, &at, "must be an object");
            None
        }
    };
    Some(PlannedBuild {
        key: key?,
        features: features?,
    })
}
