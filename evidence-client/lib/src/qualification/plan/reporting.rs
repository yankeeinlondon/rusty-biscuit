//! The reporting arrays of versions 11, 13, and 15 (and historical 9): the pre-reuse requirements
//! across the reporting view and the selected fresh-output guards.
//!
//! `scripts/ci/schema.py::validate_resolved_plan` owns the whole contract
//! (`.github/ci/schemas/README.md#resolved-plan`). This reads what a
//! reporting or guard consumer acts on and checks it against the dispatch
//! view it shares the plan with; a package record's own fields (area, gates,
//! feature and invocation policy) are the Python validator's to compare.
//!
//! The per-row rules a consumer acts on (the mode a gate demands, where a
//! profile applies, `companions_only`, and `cargo_gap`) are the shared
//! validator's (`plan_contract::reporting`); the mode itself is computed by
//! [`crate::plan_contract::reporting_mode`], so the two readers cannot
//! disagree about it.

use std::collections::{BTreeMap, BTreeSet};

use super::{PlannedCell, problem, read_filter, required_string, string, strings};
use crate::canonical::{Json, Object, Problem, canonical, child_pointer, identity, index_pointer};
use crate::contracts::{ENVIRONMENTS, FilterKind, GATES, TestFilter};
use crate::keys::CellKey;

/// `schema.REPORTING_PLAN_FIELDS`: required in versions 9, 11, 13, and 15, absent in every other.
pub const REPORTING_FIELDS: &[&str] = &["reporting_environments", "reporting_requirements", "fresh_output_guards"];

/// `schema.BUILD_GATES`.
const TEST_GATES: &[&str] = &["L1", "L2", "browser"];

type Fields = &'static [(&'static str, bool)];

const REQUIREMENT_FIELDS: Fields = &[
    ("package", true),
    ("area", true),
    ("environment", true),
    ("gate", true),
    ("coverage", true),
];
const COVERAGE_FIELDS: Fields = &[
    ("mode", true),
    ("target_kinds", true),
    ("features", true),
    ("invocation", true),
    ("companions", true),
    ("gap", true),
    ("profile", false),
    ("test_filter", false),
    ("filter_kind", false),
    ("selectors", false),
    ("backends", false),
    ("dependents", false),
    ("companions_only", false),
    ("cargo_gap", false),
];
const INVOCATION_FIELDS: Fields = &[("check_args", true), ("runner_tools", true)];
const GUARD_FIELDS: Fields = &[("producer", true), ("native", true)];

/// How an attempt must have executed to cover a requirement
/// (`schema.REPORTING_MODES`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CoverageMode {
    /// A native-capable environment's test gate: a compatible native run or
    /// a verified archive.
    NativeOrArchive,
    /// An archive-only environment's test gate: a verified archive only.
    Archive,
    /// A command gate, compiled on the planned environment.
    Native,
}

impl CoverageMode {
    /// The mode a gate on an environment with this `archive_only`
    /// capability requires. A companion-only cell builds nothing, so its
    /// suites run on the environment itself whatever the environment's
    /// archive contract ([`crate::plan_contract::reporting_mode`]).
    pub fn required(gate: &str, archive_only: bool, companions_only: bool) -> Self {
        let mode = crate::plan_contract::reporting_mode(gate, archive_only, companions_only);
        Self::parse(mode).expect("reporting_mode names a mode")
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::NativeOrArchive => "native-or-archive",
            Self::Archive => "archive",
            Self::Native => "native",
        }
    }

    fn parse(text: &str) -> Option<Self> {
        [Self::NativeOrArchive, Self::Archive, Self::Native]
            .into_iter()
            .find(|mode| mode.as_str() == text)
    }
}

/// One environment of the reporting view.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReportingEnvironment {
    pub name: String,
    pub archive_only: bool,
    /// Whether the event dispatches work here (the record is also one of the
    /// plan's `environments`); false for an environment carried only to
    /// report what it requires.
    pub dispatch: bool,
}

/// A requirement's governance record, by the identity of its canonical JSON.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoverageGap {
    /// An accepted gap: reported as a gap, never as a pass.
    pub governed: bool,
    pub identity: String,
}

/// What covering one requirement takes. `None` and `false` mean the field is
/// absent, which the gate decides (see the README's field contract).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Coverage {
    pub mode: CoverageMode,
    pub target_kinds: Vec<String>,
    pub features: String,
    pub check_args: String,
    pub runner_tools: Vec<String>,
    pub companions: Vec<String>,
    pub gap: Option<CoverageGap>,
    pub profile: Option<String>,
    pub test_filter: Option<TestFilter>,
    pub backends: Option<Vec<String>>,
    pub dependents: Option<Vec<String>>,
    pub companions_only: bool,
    /// The governed Cargo capability gap a companion-only L1 row stands
    /// beside: the package's Cargo tests are uncovered there, and the row's
    /// required work is its companions alone. Never an accepted gap of the
    /// row itself ([`Requirement::accepted_gap`]).
    pub cargo_gap: Option<CoverageGap>,
}

/// One pre-reuse requirement row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Requirement {
    pub cell: CellKey,
    pub area: String,
    pub coverage: Coverage,
}

impl Requirement {
    pub fn accepted_gap(&self) -> bool {
        self.coverage.gap.as_ref().is_some_and(|gap| gap.governed)
    }
}

/// One archive producer that runs Schematic's fresh-output guard.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FreshOutputGuard {
    pub producer: String,
    /// Sorted native prerequisites for the producer's runner.
    pub native: Vec<String>,
}

/// The facts a reporting plan states. Each list may be empty, and empty is
/// a statement ("none"), unlike an older generation's absence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reporting {
    environments: Vec<ReportingEnvironment>,
    requirements: Vec<Requirement>,
    fresh_output_guards: Vec<FreshOutputGuard>,
}

#[allow(missing_docs)]
impl Reporting {
    pub fn environments(&self) -> &[ReportingEnvironment] {
        &self.environments
    }

    pub fn requirements(&self) -> &[Requirement] {
        &self.requirements
    }

    pub fn fresh_output_guards(&self) -> &[FreshOutputGuard] {
        &self.fresh_output_guards
    }
}

/// Problems for every reporting array an older generation carries.
pub(super) fn refuse_in_older(root: &Object, generation: u32, problems: &mut Vec<Problem>) {
    for name in REPORTING_FIELDS {
        if root.contains(name) {
            problem(
                problems,
                &child_pointer("", name),
                &format!("a version {generation} plan cannot carry it; only versions 9, 11, 13, and 15 define it"),
            );
        }
    }
    for (index, package) in root.get("packages").and_then(Json::as_array).unwrap_or(&[]).iter().enumerate() {
        if package.as_object().is_some_and(|package| package.contains("reporting_only")) {
            problem(
                problems,
                &child_pointer(&index_pointer("/packages", index), "reporting_only"),
                &format!("a version {generation} plan cannot carry it; only versions 9, 11, 13, and 15 define it"),
            );
        }
    }
}

/// Reads the three arrays of a reporting plan whose `cells` already read as
/// `cells`. `None` when an array is structurally unreadable; every problem is
/// reported either way.
pub(super) fn read(root: &Object, cells: &[PlannedCell], problems: &mut Vec<Problem>) -> Option<Reporting> {
    let dispatch = dispatch_table(root, problems);
    let environments = read_environments(root, dispatch.as_ref(), problems);
    let reporting_only = reporting_only_packages(root, problems);
    let view: BTreeMap<&str, &ReportingEnvironment> = environments
        .iter()
        .flatten()
        .map(|environment| (environment.name.as_str(), environment))
        .collect();
    let requirements = read_requirements(root, &view, &reporting_only, problems);
    if let Some(requirements) = &requirements {
        check_dispatch(root, cells, requirements, &reporting_only, problems);
    }
    let guards = read_guards(root, dispatch.as_ref(), &view, problems);
    Some(Reporting {
        environments: environments?,
        requirements: requirements?,
        fresh_output_guards: guards?,
    })
}

/// `environments`, by name: each record's canonical identity and whether it
/// declares an archive contract (`build.executes`).
fn dispatch_table(root: &Object, problems: &mut Vec<Problem>) -> Option<BTreeMap<String, (String, bool)>> {
    let Some(items) = root.get("environments").and_then(Json::as_array) else {
        problem(problems, "/environments", "must be a list of named environment records");
        return None;
    };
    let mut table = BTreeMap::new();
    for (index, item) in items.iter().enumerate() {
        let at = index_pointer("/environments", index);
        let Some((name, record)) = named(item) else {
            problem(problems, &at, "must be a named environment record");
            return None;
        };
        let producer = record
            .get("build")
            .and_then(Json::as_object)
            .is_some_and(|build| build.contains("executes"));
        table.insert(name.to_owned(), (identity(&canonical(item)), producer));
    }
    Some(table)
}

fn named(item: &Json) -> Option<(&str, &Object)> {
    let record = item.as_object()?;
    Some((record.get("name")?.as_str()?, record))
}

fn read_environments(
    root: &Object,
    dispatch: Option<&BTreeMap<String, (String, bool)>>,
    problems: &mut Vec<Problem>,
) -> Option<Vec<ReportingEnvironment>> {
    let pointer = "/reporting_environments";
    let items = required_array(root, "reporting_environments", problems)?;
    let mut all = Some(Vec::with_capacity(items.len()));
    let mut names = Vec::with_capacity(items.len());
    for (index, item) in items.iter().enumerate() {
        let at = index_pointer(pointer, index);
        let Some((name, record)) = named(item) else {
            problem(problems, &at, "must be a named environment record");
            all = None;
            continue;
        };
        if !ENVIRONMENTS.contains(&name) {
            problem(problems, &child_pointer(&at, "name"), &format!("must be one of {}", ENVIRONMENTS.join(", ")));
            all = None;
            continue;
        }
        names.push(name.to_owned());
        let archive_only = record
            .get("capabilities")
            .and_then(Json::as_object)
            .and_then(|capabilities| capabilities.get("archive_only"))
            .and_then(Json::as_bool);
        let Some(archive_only) = archive_only else {
            problem(problems, &child_pointer(&at, "capabilities"), "must carry a boolean archive_only capability");
            all = None;
            continue;
        };
        let carried = dispatch.and_then(|table| table.get(name));
        if let Some((expected, _)) = carried
            && *expected != identity(&canonical(item))
        {
            problem(problems, &at, "differs from the plan's environments record of the same name; the view carries it verbatim");
        }
        if let Some(all) = all.as_mut() {
            all.push(ReportingEnvironment {
                name: name.to_owned(),
                archive_only,
                dispatch: carried.is_some(),
            });
        }
    }
    sorted_unique(pointer, &names, "environment", problems);
    if let Some(table) = dispatch {
        for name in table.keys().filter(|name| !names.contains(name)) {
            problem(problems, pointer, &format!("omits the dispatch environment {name:?}"));
        }
    }
    all
}

/// Package names, each with whether it is reporting-only. A
/// `reporting_only` other than `true` is refused.
fn reporting_only_packages(root: &Object, problems: &mut Vec<Problem>) -> BTreeMap<String, bool> {
    let mut packages = BTreeMap::new();
    for (index, item) in root.get("packages").and_then(Json::as_array).unwrap_or(&[]).iter().enumerate() {
        let Some(record) = item.as_object() else { continue };
        let Some(name) = record.get("package").and_then(Json::as_str) else { continue };
        let flag = match record.get("reporting_only") {
            None => false,
            Some(Json::Bool(true)) => true,
            Some(_) => {
                problem(
                    problems,
                    &child_pointer(&index_pointer("/packages", index), "reporting_only"),
                    "is present only as true",
                );
                false
            }
        };
        packages.insert(name.to_owned(), flag);
    }
    packages
}

fn required_array<'a>(root: &'a Object, name: &str, problems: &mut Vec<Problem>) -> Option<&'a [Json]> {
    let at = child_pointer("", name);
    match root.get(name) {
        None => {
            problem(problems, &at, "is required in a version 9, 11, 13, or 15 plan; an empty list states none");
            None
        }
        Some(value) => match value.as_array() {
            Some(items) => Some(items),
            None => {
                problem(problems, &at, "must be a list");
                None
            }
        },
    }
}

/// Every member of `object` outside `fields` and every required one missing.
fn closed(object: &Object, pointer: &str, fields: Fields, problems: &mut Vec<Problem>) -> bool {
    let before = problems.len();
    for (name, required) in fields {
        if *required && !object.contains(name) {
            problem(problems, &child_pointer(pointer, name), "is required");
        }
    }
    for (key, _) in object.iter() {
        let known = key.as_str().is_some_and(|key| fields.iter().any(|(name, _)| *name == key));
        if !known {
            problem(problems, pointer, &format!("has unknown field {:?}", key.to_string_lossy()));
        }
    }
    problems.len() == before
}

fn sorted_unique<T: Ord + std::fmt::Debug>(pointer: &str, keys: &[T], what: &str, problems: &mut Vec<Problem>) {
    let mut seen = BTreeSet::new();
    for key in keys {
        if !seen.insert(key) {
            problem(problems, pointer, &format!("names {what} {key:?} twice"));
        }
    }
    if keys.windows(2).any(|pair| pair[0] > pair[1]) {
        problem(problems, pointer, &format!("must be sorted by {what}"));
    }
}

/// A list of strings that must already be sorted and unique.
fn sorted_strings(value: &Json, pointer: &str, problems: &mut Vec<Problem>) -> Option<Vec<String>> {
    let items = strings(value, pointer, problems)?;
    if items.windows(2).any(|pair| pair[0] >= pair[1]) {
        problem(problems, pointer, "must be sorted and unique");
        return None;
    }
    Some(items)
}

fn read_requirements(
    root: &Object,
    view: &BTreeMap<&str, &ReportingEnvironment>,
    packages: &BTreeMap<String, bool>,
    problems: &mut Vec<Problem>,
) -> Option<Vec<Requirement>> {
    let pointer = "/reporting_requirements";
    let items = required_array(root, "reporting_requirements", problems)?;
    let mut all = Some(Vec::with_capacity(items.len()));
    let mut keys = Vec::with_capacity(items.len());
    for (index, item) in items.iter().enumerate() {
        let at = index_pointer(pointer, index);
        let row = match item.as_object() {
            Some(object) => read_requirement(object, &at, view, packages, problems),
            None => {
                problem(problems, &at, "must be an object");
                None
            }
        };
        match row {
            Some(row) => {
                keys.push(row.cell.clone());
                if let Some(all) = all.as_mut() {
                    all.push(row);
                }
            }
            None => all = None,
        }
    }
    sorted_unique(pointer, &keys, "cell", problems);
    all
}

fn read_requirement(
    object: &Object,
    pointer: &str,
    view: &BTreeMap<&str, &ReportingEnvironment>,
    packages: &BTreeMap<String, bool>,
    problems: &mut Vec<Problem>,
) -> Option<Requirement> {
    if !closed(object, pointer, REQUIREMENT_FIELDS, problems) {
        return None;
    }
    let package = required_string(object, pointer, "package", problems);
    let area = required_string(object, pointer, "area", problems);
    let environment = required_string(object, pointer, "environment", problems);
    let gate = required_string(object, pointer, "gate", problems);
    let (package, area, environment, gate) = (package?, area?, environment?, gate?);
    let mut valid = true;
    if !GATES.contains(&gate.as_str()) {
        problem(problems, &child_pointer(pointer, "gate"), &format!("must be one of {}", GATES.join(", ")));
        valid = false;
    }
    if !packages.contains_key(&package) {
        problem(problems, &child_pointer(pointer, "package"), "names a package the plan carries no record for");
        valid = false;
    }
    let environment_record = view.get(environment.as_str()).copied();
    if environment_record.is_none() {
        problem(problems, &child_pointer(pointer, "environment"), "names an environment outside reporting_environments");
        valid = false;
    }
    let at = child_pointer(pointer, "coverage");
    let coverage = match object.get("coverage").and_then(Json::as_object) {
        Some(coverage) => read_coverage(coverage, &at, &gate, environment_record, problems),
        None => {
            problem(problems, &at, "must be an object");
            None
        }
    };
    let coverage = coverage?;
    valid.then_some(Requirement {
        cell: CellKey { package, environment, gate },
        area,
        coverage,
    })
}

fn read_coverage(
    object: &Object,
    pointer: &str,
    gate: &str,
    environment: Option<&ReportingEnvironment>,
    problems: &mut Vec<Problem>,
) -> Option<Coverage> {
    if !closed(object, pointer, COVERAGE_FIELDS, problems) {
        return None;
    }
    let field = |name: &str| object.get(name).expect("closed proved the required field");
    let before = problems.len();
    let companions_only = matches!(object.get("companions_only"), Some(Json::Bool(true)));
    let mode = match field("mode").as_str().and_then(CoverageMode::parse) {
        Some(mode) => Some(mode),
        None => {
            problem(problems, &child_pointer(pointer, "mode"), "must be native-or-archive, archive, or native");
            None
        }
    };
    if let (Some(mode), Some(environment)) = (mode, environment) {
        let required = CoverageMode::required(gate, environment.archive_only, companions_only);
        if mode != required {
            problem(
                problems,
                &child_pointer(pointer, "mode"),
                &format!("is {}; a {gate} row on {} requires {}", mode.as_str(), environment.name, required.as_str()),
            );
        }
    }
    let target_kinds = strings(field("target_kinds"), &child_pointer(pointer, "target_kinds"), problems);
    let features = string(field("features"), &child_pointer(pointer, "features"), problems);
    let companions = sorted_strings(field("companions"), &child_pointer(pointer, "companions"), problems);
    let invocation_at = child_pointer(pointer, "invocation");
    let invocation = match field("invocation").as_object() {
        Some(invocation) if closed(invocation, &invocation_at, INVOCATION_FIELDS, problems) => {
            let check_args = required_string(invocation, &invocation_at, "check_args", problems);
            let runner_tools = strings(
                invocation.get("runner_tools").expect("closed proved it"),
                &child_pointer(&invocation_at, "runner_tools"),
                problems,
            );
            check_args.zip(runner_tools)
        }
        Some(_) => None,
        None => {
            problem(problems, &invocation_at, "must be an object");
            None
        }
    };
    let gap = read_gap(field("gap"), &child_pointer(pointer, "gap"), problems);
    // Each optional field exists exactly where its gate can use it.
    for (name, applies) in [
        ("profile", TEST_GATES.contains(&gate) && !companions_only),
        ("backends", gate == "L2"),
        ("dependents", gate == "check"),
    ] {
        match (applies, object.contains(name)) {
            (true, false) => problem(problems, &child_pointer(pointer, name), &format!("is required on a {gate} row")),
            (false, true) => problem(problems, &child_pointer(pointer, name), &format!("a {gate} row cannot use it")),
            _ => {}
        }
    }
    let profile = optional(object, pointer, "profile", problems, |value, at, problems| {
        string(value, at, problems).filter(|profile| {
            let present = !profile.is_empty();
            if !present {
                problem(problems, at, "must be a non-empty string");
            }
            present
        })
    });
    let test_filter = read_filter(object, pointer, problems);
    if let Some(Some(filter)) = &test_filter {
        let at = child_pointer(pointer, "test_filter");
        match filter.kind {
            FilterKind::TestInput if gate != "L1" => problem(problems, &at, "only an L1 row runs the tests that read a file"),
            FilterKind::TestCode if !TEST_GATES.contains(&gate) => problem(problems, &at, "only an L1, L2 or browser row narrows its tests"),
            _ => {}
        }
        if filter.expression.trim().is_empty() {
            problem(problems, &at, "must be a non-empty filterset");
        }
    }
    let backends = optional(object, pointer, "backends", problems, sorted_strings);
    let dependents = optional(object, pointer, "dependents", problems, sorted_strings);
    let companions_only = match object.get("companions_only") {
        None => false,
        Some(Json::Bool(true))
            if matches!(gate, "lint" | "L1") && companions.as_ref().is_some_and(|names| !names.is_empty()) =>
        {
            true
        }
        Some(_) => {
            problem(
                problems,
                &child_pointer(pointer, "companions_only"),
                "is present only as true, on a lint or L1 row that names companions",
            );
            false
        }
    };
    let cargo_gap = match object.get("cargo_gap") {
        None => Some(None),
        Some(_) if !(companions_only && gate == "L1") => {
            problem(
                problems,
                &child_pointer(pointer, "cargo_gap"),
                "only a companion-only L1 row stands beside a Cargo gap",
            );
            None
        }
        Some(_) if gap.as_ref().is_some_and(Option::is_some) => {
            problem(
                problems,
                &child_pointer(pointer, "cargo_gap"),
                "cannot stand beside gap: a whole-row gap runs nothing",
            );
            None
        }
        Some(value) => match read_gap(value, &child_pointer(pointer, "cargo_gap"), problems) {
            Some(Some(record)) if record.governed => Some(Some(record)),
            Some(Some(_)) => {
                problem(problems, &child_pointer(pointer, "cargo_gap"), "must be governed; only an accepted gap excuses the Cargo half");
                None
            }
            Some(None) => {
                problem(problems, &child_pointer(pointer, "cargo_gap"), "must be a governance record, never null");
                None
            }
            None => None,
        },
    };
    let (check_args, runner_tools) = invocation?;
    if problems.len() != before {
        return None;
    }
    Some(Coverage {
        mode: mode?,
        target_kinds: target_kinds?,
        features: features?,
        check_args,
        runner_tools,
        companions: companions?,
        gap: gap?,
        profile: profile?,
        test_filter: test_filter?,
        backends: backends?,
        dependents: dependents?,
        companions_only,
        cargo_gap: cargo_gap?,
    })
}

/// `Some(None)` when absent; `None` when present and invalid.
fn optional<T>(
    object: &Object,
    pointer: &str,
    name: &str,
    problems: &mut Vec<Problem>,
    read: impl FnOnce(&Json, &str, &mut Vec<Problem>) -> Option<T>,
) -> Option<Option<T>> {
    match object.get(name) {
        None => Some(None),
        Some(value) => read(value, &child_pointer(pointer, name), problems).map(Some),
    }
}

/// `Some(None)` for an explicit `null`; a governance record must state
/// whether it is governed.
fn read_gap(value: &Json, pointer: &str, problems: &mut Vec<Problem>) -> Option<Option<CoverageGap>> {
    match value {
        Json::Null => Some(None),
        Json::Object(record) => match record.get("governed").and_then(Json::as_bool) {
            Some(governed) => Some(Some(CoverageGap {
                governed,
                identity: identity(&canonical(value)),
            })),
            None => {
                problem(problems, &child_pointer(pointer, "governed"), "must be a boolean");
                None
            }
        },
        _ => {
            problem(problems, pointer, "must be null or a governance record");
            None
        }
    }
}

/// Every dispatch cell has a requirement row it agrees with, and no cell
/// dispatches a reporting-only package.
///
/// A field the cell carries must equal the requirement's; an executing cell
/// also carries every execution input the requirement names. A reused or
/// omitted cell may have shed them. A lint cell with `clippy_evidence` runs
/// only companions the requirement names, without its target kinds.
fn check_dispatch(
    root: &Object,
    cells: &[PlannedCell],
    requirements: &[Requirement],
    packages: &BTreeMap<String, bool>,
    problems: &mut Vec<Problem>,
) {
    let rows: BTreeMap<&CellKey, &Requirement> = requirements.iter().map(|row| (&row.cell, row)).collect();
    let raw = root.get("cells").and_then(Json::as_array).unwrap_or(&[]);
    for (index, (planned, raw)) in cells.iter().zip(raw).enumerate() {
        let at = index_pointer("/cells", index);
        if packages.get(&planned.cell.package) == Some(&true) {
            problem(problems, &at, "dispatches a reporting-only package");
        }
        let Some(row) = rows.get(&planned.cell) else {
            problem(problems, &at, "has no reporting requirement; the dispatch view is a projection of the requirements");
            continue;
        };
        let Some(raw) = raw.as_object() else { continue };
        let coverage = &row.coverage;
        let executing = raw.get("execution").and_then(Json::as_str) == Some("execute");
        let mut differs = |name: &str| {
            problem(problems, &child_pointer(&at, name), "differs from the cell's reporting requirement");
        };
        let mut companions: Vec<&str> = planned.companions.iter().map(|companion| companion.name.as_str()).collect();
        companions.sort_unstable();
        if raw.contains("clippy_evidence") {
            if !companions.iter().all(|name| coverage.companions.iter().any(|required| required == name)) {
                differs("companions");
            }
        } else {
            if planned.target_kinds != coverage.target_kinds {
                differs("target_kinds");
            }
            if companions != coverage.companions.iter().map(String::as_str).collect::<Vec<_>>() {
                differs("companions");
            }
            if raw.get("companions_only").and_then(Json::as_bool).unwrap_or(false) != coverage.companions_only {
                differs("companions_only");
            }
        }
        let gap = raw.get("gap").map(|gap| identity(&canonical(gap)));
        if gap.as_deref() != coverage.gap.as_ref().map(|gap| gap.identity.as_str()) {
            differs("gap");
        }
        let cargo_gap = raw.get("cargo_gap").map(|gap| identity(&canonical(gap)));
        if cargo_gap.as_deref() != coverage.cargo_gap.as_ref().map(|gap| gap.identity.as_str()) {
            differs("cargo_gap");
        }
        if planned.cell.gate == "check" && Some(&planned.dependents) != coverage.dependents.as_ref() {
            differs("dependents");
        }
        let carried = |name: &str| raw.contains(name);
        if (carried("profile") || executing && coverage.profile.is_some())
            && raw.get("profile").and_then(Json::as_str) != coverage.profile.as_deref()
        {
            differs("profile");
        }
        if (carried("backends") || executing && coverage.backends.is_some())
            && Some(&planned.backends) != coverage.backends.as_ref()
        {
            differs("backends");
        }
        if (carried("test_filter") || executing && coverage.test_filter.is_some())
            && planned.test_filter != coverage.test_filter
        {
            differs("test_filter");
        }
    }
}

fn read_guards(
    root: &Object,
    dispatch: Option<&BTreeMap<String, (String, bool)>>,
    view: &BTreeMap<&str, &ReportingEnvironment>,
    problems: &mut Vec<Problem>,
) -> Option<Vec<FreshOutputGuard>> {
    let pointer = "/fresh_output_guards";
    let items = required_array(root, "fresh_output_guards", problems)?;
    let mut all = Some(Vec::with_capacity(items.len()));
    let mut producers = Vec::with_capacity(items.len());
    for (index, item) in items.iter().enumerate() {
        let at = index_pointer(pointer, index);
        let guard = match item.as_object() {
            Some(object) if closed(object, &at, GUARD_FIELDS, problems) => {
                let producer = required_string(object, &at, "producer", problems);
                let native = sorted_strings(
                    object.get("native").expect("closed proved it"),
                    &child_pointer(&at, "native"),
                    problems,
                );
                if let Some(producer) = &producer {
                    producers.push(producer.clone());
                    let at = child_pointer(&at, "producer");
                    match dispatch.and_then(|table| table.get(producer)) {
                        Some((_, true)) => {}
                        Some((_, false)) => problem(problems, &at, "names an environment that produces no archive"),
                        None if view.contains_key(producer.as_str()) => problem(
                            problems,
                            &at,
                            "names an environment carried for reporting only; a guard runs on a dispatch producer",
                        ),
                        None => problem(problems, &at, "names an environment outside the plan's environment table"),
                    }
                }
                producer.zip(native).map(|(producer, native)| FreshOutputGuard { producer, native })
            }
            Some(_) => None,
            None => {
                problem(problems, &at, "must be an object");
                None
            }
        };
        match (guard, all.as_mut()) {
            (Some(guard), Some(all)) => all.push(guard),
            _ => all = None,
        }
    }
    sorted_unique(pointer, &producers, "producer", problems);
    all
}
