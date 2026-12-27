//! Result cells: what one selected package owns, and how evidence and
//! constraints resolve each cell's execution.
//!
//! Ported from the retired Python planner's cell builders (`package_cells`,
//! `test_input_only_cells`, `archive_guard_only_selection`,
//! `non_gating_package_record`), the evidence rules (`cell_evidence`,
//! `check_evidence`, `never_reusable`, `project_cell`, `mark_reused`,
//! `mark_known_failure`), and the per-package closure facts a record carries
//! (`native_closure`, `closure_directories`, `dependent_seam`, `seam_native`).
//!
//! Cells and records are [`Object`]s built in the reference's member order,
//! because a `--resolved-plan` stdout prints them in insertion order.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use evidence_client::plan_contract::selectors::{Match, Selector, TEST_FILTER_LIMIT, fitted, selector_filter};
use evidence_client::plan_contract::{REFINED_PLAN_SCHEMA_VERSIONS, is_reporting_generation};
use evidence_client::plan_contract::fields::{BUILD_GATES, CI_PROFILE, GATES as SCHEMA_GATES};
use evidence_client::qualification::COMMAND_PASS;

use crate::discovery::{MemberGraph, Packages, build_closure, declared_target_kinds, manifest_directory};
use crate::doc::{Json, Object, ObjectExt, strings};
use crate::error::{PlanError, Result};
use crate::inputs::Reference;
use crate::policy::{
    backend_hostable, capability, capability_gap, companion_records, native_environments, package_area, truthy,
};
use crate::projection::{field, str_field, update};
use crate::selection::test_code::PackageTests;
use crate::tables::{
    ARCHIVE_GUARD_SUITE, CHECK_SELECTORS, DEPENDENT_SELECTORS,
    L1_TARGET_KINDS, LINT_ENVIRONMENT, POLICY_LINK, TARGET_KINDS, TEST_INPUT_ENVIRONMENT, suite_registry,
};

/// The members that narrow a cell to some of its tier's tests.
const FILTER_MEMBERS: &[&str] = &["test_filter", "filter_kind", "selectors"];

/// The tiers a package record may name, in gate order.
const TIER_ORDER: &[&str] = &["L1", "L2", "browser"];

/// A cell's identity: `(package, environment, gate)`.
pub type CellKey = (String, String, String);

/// Verified passing results keyed by cell, as the reference's
/// `{(package, environment, gate): entry}` comprehension builds them: a
/// repeated key holds the last entry.
pub type Accepted = BTreeMap<CellKey, Object>;

/// The workspace facts the per-package builders read, indexed once.
///
/// `packages` is the metadata by ID (`workspace_packages`), `policy` the
/// package CI policy by name (`package_ci_policy`), `graph` the member
/// dependency graph, and `root` the checkout root Cargo reports.
#[derive(Debug, Clone)]
pub struct Members<'a> {
    pub root: &'a Path,
    pub packages: &'a Packages,
    pub graph: &'a MemberGraph,
    pub policy: &'a Object,
    ids: BTreeMap<String, String>,
}

impl<'a> Members<'a> {
    /// # Errors
    ///
    /// A runtime error when a metadata record has no `name`.
    pub fn new(root: &'a Path, packages: &'a Packages, graph: &'a MemberGraph, policy: &'a Object) -> Result<Self> {
        let mut ids = BTreeMap::new();
        for (id, package) in packages.iter() {
            ids.insert(package.require_str("name")?.to_owned(), id.to_owned());
        }
        Ok(Self { root, packages, graph, policy, ids })
    }

    /// The ID of the member named `name` (`packages_by_name[name]["id"]`).
    ///
    /// # Errors
    ///
    /// The reference's `KeyError` for a name that is not a member.
    pub fn id_of(&self, name: &str) -> Result<&str> {
        self.ids.get(name).map(String::as_str).ok_or_else(|| key_error(name))
    }

    /// The metadata record of the member with `id` (`packages[id]`).
    ///
    /// # Errors
    ///
    /// The reference's `KeyError`.
    pub fn by_id(&self, id: &str) -> Result<&'a Object> {
        self.packages.get(id).ok_or_else(|| key_error(id))
    }

    /// The metadata record of the member named `name` (`packages_by_name[name]`).
    ///
    /// # Errors
    ///
    /// The reference's `KeyError`.
    pub fn by_name(&self, name: &str) -> Result<&'a Object> {
        self.by_id(self.id_of(name)?)
    }

    /// The CI policy record of the member named `name` (`policy[name]`).
    ///
    /// # Errors
    ///
    /// The reference's `KeyError`.
    pub fn policy_of(&self, name: &str) -> Result<&'a Object> {
        self.policy.object_of(name).ok_or_else(|| key_error(name))
    }

    /// The name of the member with `id` (`packages[id]["name"]`).
    ///
    /// # Errors
    ///
    /// The reference's `KeyError`.
    pub fn name_of(&self, id: &str) -> Result<&'a str> {
        self.by_id(id)?.require_str("name")
    }
}

/// The evidence and constraints [`project_cell`] resolves a cell against.
/// The default resolves nothing, which is what every selection-time builder
/// passes: selection decides that a cell exists, projection decides its
/// execution afterwards.
#[derive(Debug, Clone, Copy, Default)]
pub struct Overlay<'a> {
    /// Per-cell accepted passes ([`accepted_passes`]).
    pub accepted: Option<&'a Accepted>,
    /// [`whole_environment_evidence`] of `--accepted-environment`.
    pub whole_environments: Option<&'a Object>,
    /// `--constraints`: each forbidden environment's
    /// `{owner, reason, expiry, source}`.
    pub prohibitions: Option<&'a Object>,
}

fn key_error(key: &str) -> PlanError {
    PlanError::runtime(format!("KeyError: '{key}'"))
}

pub(crate) fn string_list(object: &Object, key: &str) -> Result<Vec<String>> {
    let items = field(object, key)?
        .as_array()
        .ok_or_else(|| PlanError::runtime(format!("'{key}' is not a list")))?;
    items
        .iter()
        .map(|item| {
            item.as_str()
                .map(str::to_owned)
                .ok_or_else(|| PlanError::runtime(format!("an entry of '{key}' is not a string")))
        })
        .collect()
}

pub(crate) fn sorted_strings(object: &Object, key: &str) -> Result<Vec<String>> {
    let mut items = string_list(object, key)?;
    items.sort();
    Ok(items)
}

/// The cell's `(package, environment, gate)`.
///
/// # Errors
///
/// A `KeyError` when a member is missing or not a string.
pub fn cell_key(cell: &Object) -> Result<CellKey> {
    Ok((
        str_field(cell, "package")?.to_owned(),
        str_field(cell, "environment")?.to_owned(),
        str_field(cell, "gate")?.to_owned(),
    ))
}

/// The passing entries of an accepted-cells document, keyed by cell
/// (`{… for entry in accepted_cells if entry.get("outcome") == "pass"}`).
///
/// An entry whose key members are not all strings can never name a cell, so
/// it is left out rather than refused, as the reference's tuple key never
/// matches one.
///
/// # Errors
///
/// The reference's `AttributeError` text for an entry that is not an object
/// (`read_accepted_cells` admits a list naming the fields).
pub fn accepted_passes(entries: &[Json]) -> Result<Accepted> {
    let mut accepted = Accepted::new();
    for entry in entries {
        let Json::Object(entry) = entry else {
            return Err(PlanError::runtime(format!(
                "'{}' object has no attribute 'get'",
                crate::selection::readers::type_name(entry)
            )));
        };
        if entry.str_of("outcome") != Some("pass") {
            continue;
        }
        if let Ok(key) = cell_key(entry) {
            accepted.insert(key, entry.clone());
        }
    }
    Ok(accepted)
}

/// The declared kinds no test gate compiles, in [`TARGET_KINDS`] order
/// (`uncovered_target_kinds`).
pub fn uncovered_target_kinds(target_kinds: &[String]) -> Vec<String> {
    TARGET_KINDS
        .iter()
        .filter(|kind| target_kinds.iter().any(|declared| declared == *kind) && !L1_TARGET_KINDS.contains(kind))
        .map(|kind| (*kind).to_owned())
        .collect()
}

/// The `cargo check` arguments for a package's uncovered kinds
/// (`check_arguments`): explicit selectors only, because the L1 build already
/// compiled `lib`, `bin`, and `test`.
pub fn check_arguments(package: &str, target_kinds: &[String], features: &str) -> String {
    let mut parts = vec!["-p", package];
    for kind in uncovered_target_kinds(target_kinds) {
        if let Some((_, selector)) = CHECK_SELECTORS.iter().find(|(name, _)| *name == kind) {
            parts.push(selector);
        }
    }
    parts.push(features);
    parts.into_iter().filter(|part| !part.is_empty()).collect::<Vec<_>>().join(" ")
}

/// The unchanged dependents a changed package compiles in its own check
/// (`dependent_seam`): `{"dependents": sorted names, "check_args": "..."}`, with
/// `input_paths` (the union of the dependents' [`closure_directories`]) in the
/// generations that take a check's own result from another commit, or `None`
/// when `dependents` is empty. The selectors are the union of
/// [`DEPENDENT_SELECTORS`] the dependents' declared kinds need.
///
/// # Errors
///
/// A `KeyError` for a name that is not a member, or as
/// [`declared_target_kinds`].
pub fn dependent_seam(dependents: &[String], members: &Members<'_>, generation: u32) -> Result<Option<Object>> {
    let mut names = dependents.to_vec();
    names.sort();
    if names.is_empty() {
        return Ok(None);
    }
    let mut kinds = BTreeSet::new();
    for name in &names {
        kinds.extend(declared_target_kinds(members.by_name(name)?)?);
    }
    let mut parts: Vec<&str> = names.iter().flat_map(|name| ["-p", name.as_str()]).collect();
    for kind in TARGET_KINDS {
        if kinds.contains(*kind)
            && let Some((_, selector)) = DEPENDENT_SELECTORS.iter().find(|(name, _)| name == kind)
        {
            parts.push(selector);
        }
    }
    let check_args = parts.join(" ");
    let mut seam = crate::obj! { "dependents" => strings(&names), "check_args" => check_args };
    if shared_by_every_environment(generation) {
        let mut inputs = BTreeSet::new();
        for name in &names {
            inputs.extend(closure_directories(members.id_of(name)?, members)?);
        }
        seam.insert("input_paths", strings(inputs));
    }
    Ok(Some(seam))
}

/// The Cargo feature flags a package's check, test, and archive invocations
/// share (`feature_args`).
///
/// # Errors
///
/// A `KeyError` when the policy record lacks `all_features` or `features`.
pub fn feature_args(record: &Object) -> Result<String> {
    if truthy(field(record, "all_features")?) {
        return Ok("--all-features".to_owned());
    }
    let features = field(record, "features")?;
    if truthy(features) {
        return Ok(format!("--features {}", string_list(record, "features")?.join(",")));
    }
    Ok(String::new())
}

/// Why an environment cannot host a tier (`gap_record`): the first governed
/// unavailability among `capabilities` (`governed: true` with its owner,
/// reason, expiry, and `closes`), otherwise an ungoverned record naming the
/// first capability (or `""`). An ungoverned gap blocks its area.
///
/// # Errors
///
/// As [`capability_gap`] for an undeclared capability.
pub fn gap_record(environment: &Object, capabilities: &[String]) -> Result<Object> {
    for name in capabilities {
        if let Some(governed) = capability_gap(environment, name)? {
            let mut record = crate::obj! { "capability" => name.as_str(), "governed" => true, "policy" => POLICY_LINK };
            crate::projection::update(&mut record, governed);
            return Ok(record);
        }
    }
    Ok(crate::obj! {
        "capability" => capabilities.first().map_or("", String::as_str),
        "governed" => false,
        "policy" => POLICY_LINK,
    })
}

/// One whole-environment receipt per `--accepted-environment` name
/// (`whole_environment_evidence`): `{name: {origin: "local", evidence:
/// "refs/notes/ci-local/<name>"}}`. No production caller passes the flag.
pub fn whole_environment_evidence(environments: &[String]) -> Object {
    let mut evidence = Object::new();
    for name in environments {
        evidence.insert(
            name,
            crate::obj! { "origin" => "local", "evidence" => format!("refs/notes/ci-local/{name}") },
        );
    }
    evidence
}

/// Whether plans of `generation` take lint and check results from the
/// verifier (`direct_command_evidence`): the reporting generations.
pub fn direct_command_evidence(generation: u32) -> bool {
    is_reporting_generation(generation)
}

/// Whether a lint cell of `generation` takes the evidence of its own command.
/// Before the generations that record it, lint always executes.
pub fn direct_lint_evidence(generation: u32) -> bool {
    REFINED_PLAN_SCHEMA_VERSIONS.contains(&generation) || direct_command_evidence(generation)
}

/// The clause a check cell's selection reason carries for its compiled seam
/// (`dependent_seam_reason`). `reconcile_selected_dependents` finds and
/// rewrites this exact clause, so both build it here.
pub fn dependent_seam_reason(package: &str, dependents: &[String]) -> String {
    format!(
        "also compiles {} unchanged dependent(s) against {package}'s public API: {}",
        dependents.len(),
        dependents.join(", ")
    )
}

/// The native prerequisites [`LINT_ENVIRONMENT`], the only environment whose
/// closures name any, needs to compile
/// `dependents`, sorted and unique (`seam_native`).
///
/// # Errors
///
/// As [`native_closure`], or a `KeyError` for a name that is not a member.
pub fn seam_native(dependents: &[String], members: &Members<'_>) -> Result<Vec<String>> {
    let mut prerequisites = BTreeSet::new();
    for dependent in dependents {
        let closure = native_closure(members.id_of(dependent)?, members)?;
        if let Some(entries) = closure.get(LINT_ENVIRONMENT).and_then(Json::as_array) {
            prerequisites.extend(entries.iter().filter_map(Json::as_str).map(str::to_owned));
        }
    }
    Ok(prerequisites.into_iter().collect())
}

/// Whether no attempt elsewhere can prove the cell's required work
/// (`never_reusable`): a check that compiles unchanged dependents, unless
/// plans of `generation` take a check's own result, or, before the
/// generations that share every cell, one carrying the archive-path guard.
///
/// # Errors
///
/// A `KeyError` when the cell lacks `gate` or a companion lacks `name`.
pub fn never_reusable(cell: &Object, generation: u32) -> Result<bool> {
    let shared = shared_by_every_environment(generation);
    if str_field(cell, "gate")? == "check" && cell.get("dependents").is_some_and(truthy) {
        return Ok(!(shared && direct_command_evidence(generation)));
    }
    if shared {
        return Ok(false);
    }
    for entry in cell.array_of("companions").unwrap_or_default() {
        let entry = entry
            .as_object()
            .ok_or_else(|| PlanError::runtime("a cell's companion is not an object"))?;
        if field(entry, "name")?.as_str() == Some(ARCHIVE_GUARD_SUITE) {
            return Ok(true);
        }
    }
    Ok(false)
}

/// The verified evidence that satisfies `cell`, or `None` (`cell_evidence`).
///
/// A per-cell acceptance wins over a whole-environment one. Before the
/// reporting generation a `check` takes [`check_evidence`]; from it on, it
/// accepts only its own per-cell result, as a lint does wherever
/// [`direct_lint_evidence`] holds. A narrowed cell
/// (`test_filter`) takes only evidence carrying the same filter of the same
/// kind, `local` before the generations that share every cell, and an
/// unnarrowed cell refuses narrowed evidence. Which
/// environments may prove a filter is the verifier's decision: an accepted
/// record is already filed under the cell it proves.
///
/// # Errors
///
/// A `KeyError` when the cell lacks a member read here.
pub fn cell_evidence(
    cell: &Object,
    accepted: &Accepted,
    whole_environments: Option<&Object>,
    generation: u32,
) -> Result<Option<Object>> {
    if never_reusable(cell, generation)? {
        return Ok(None);
    }
    let key = cell_key(cell)?;
    let gate = key.2.as_str();
    let direct = match gate {
        "lint" => direct_lint_evidence(generation),
        "check" => direct_command_evidence(generation),
        _ => false,
    };
    let evidence = if direct {
        accepted.get(&key).cloned()
    } else if gate == "check" {
        return check_evidence(cell, accepted);
    } else {
        accepted.get(&key).cloned().or_else(|| {
            whole_environments
                .and_then(|whole| whole.object_of(&key.1))
                .filter(|entry| !entry.is_empty())
                .cloned()
        })
    };
    let Some(evidence) = evidence else {
        return Ok(None);
    };
    let narrowing = narrowing_of(cell);
    if narrowing_of(&evidence) != narrowing {
        return Ok(None);
    }
    let exact_tree_only = !shared_by_every_environment(generation);
    if narrowing.is_some() && exact_tree_only && evidence.str_of("origin") != Some("local") {
        return Ok(None);
    }
    Ok(Some(evidence))
}

/// The tests a cell or its evidence is narrowed to, and why; `None` for a
/// whole tier. A record without a `filter_kind` predates the second kind, so
/// it is `test-input`.
pub(crate) fn narrowing_of(record: &Object) -> Option<(&Json, &str)> {
    let filter = record.get("test_filter").filter(|narrow| truthy(narrow))?;
    let kind = record.get("filter_kind").map_or(Some("test-input"), Json::as_str)?;
    Some((filter, kind))
}

/// The package's passing, unnarrowed L1 on the same environment standing in
/// for its check (`check_evidence`): evidence that links the L1 receipt
/// (`evidence`, when it has one) but carries none of its counts.
///
/// # Errors
///
/// A `KeyError` when the cell lacks a member read here.
pub fn check_evidence(cell: &Object, accepted: &Accepted) -> Result<Option<Object>> {
    let package = str_field(cell, "package")?;
    let environment = str_field(cell, "environment")?;
    let key = (package.to_owned(), environment.to_owned(), "L1".to_owned());
    let Some(l1) = accepted.get(&key) else {
        return Ok(None);
    };
    if l1.get("test_filter").is_some_and(truthy) {
        return Ok(None);
    }
    let mut evidence = crate::obj! {
        "package" => package,
        "environment" => environment,
        "gate" => "check",
        "origin" => l1.get("origin").cloned().unwrap_or_else(|| Json::string("local")),
        "outcome" => "pass",
        "covered_by" => "L1",
        "measurements" => format!("compile-only; covered by the passing L1 on {environment}"),
    };
    if let Some(receipt) = l1.get("evidence").filter(|receipt| !receipt.is_null()) {
        evidence.insert("evidence", receipt.clone());
    }
    Ok(Some(evidence))
}

/// Resolves `cell` to reuse of `evidence`, in place (`mark_reused`), shedding
/// the prohibition and every execution input (`profile`, `requires_node`,
/// `backends`). The one place a reused cell's shape is decided.
pub fn mark_reused(cell: &mut Object, evidence: &Object) {
    cell.insert("execution", "reuse");
    cell.insert("origin", evidence.get("origin").cloned().unwrap_or_else(|| Json::string("local")));
    cell.insert("state", "reused");
    cell.insert("evidence", evidence.clone());
    for name in ["prohibition", "profile", "requires_node", "backends"] {
        cell.remove(name);
    }
}

/// The entries of an accepted-cells document that prove a lint cell's Clippy
/// and not all of its companions, keyed by cell.
pub fn partial_lints<'a>(entries: impl IntoIterator<Item = &'a Object>) -> Accepted {
    entries
        .into_iter()
        .filter(|entry| entry.str_of("outcome") == Some(COMMAND_PASS) && entry.str_of("gate") == Some("lint"))
        .filter_map(|entry| Some((cell_key(entry).ok()?, entry.clone())))
        .collect()
}

/// Leaves an executing lint `cell` only the companion suites `partial` does
/// not prove, in place: its Clippy is satisfied, and `clippy_evidence` says by
/// what. `false`, and no change, when the cell is not one that runs Clippy or
/// `partial` names a suite the cell does not carry.
///
/// # Errors
///
/// A `KeyError` when the cell lacks a member read here.
pub fn credit_clippy(cell: &mut Object, partial: &Object) -> Result<bool> {
    let executes = cell.str_of("execution") == Some("execute") && cell.str_of("state") == Some("pending");
    if !executes || cell.get("companions_only").is_some_and(truthy) {
        return Ok(false);
    }
    let remaining = string_list(partial, "remaining_companions")?;
    let companions: Vec<Json> = cell
        .array_of("companions")
        .unwrap_or_default()
        .iter()
        .filter(|entry| {
            let name = entry.as_object().and_then(|entry| entry.str_of("name"));
            name.is_some_and(|name| remaining.iter().any(|left| left == name))
        })
        .cloned()
        .collect();
    if companions.is_empty() || companions.len() != remaining.len() {
        return Ok(false);
    }
    let mut evidence = partial.clone();
    evidence.remove("remaining_companions");
    evidence.insert("outcome", "pass");
    let reason = format!(
        "{}; Clippy is satisfied by a local run, so this cell runs only {}",
        str_field(cell, "selection_reason")?,
        remaining.join(", ")
    );
    cell.insert("companions", Json::Array(companions));
    cell.insert("companions_only", true);
    cell.insert("target_kinds", Json::Array(Vec::new()));
    cell.insert("reusable", false);
    cell.insert("selection_reason", reason);
    cell.insert("clippy_evidence", evidence);
    Ok(true)
}

/// Omits `cell` as a known failure the verifier's `blocking` disposition
/// names, in place (`mark_known_failure`). `blocking` must carry `reason`.
///
/// # Errors
///
/// A `KeyError` when `blocking` has no `reason`.
pub fn mark_known_failure(cell: &mut Object, blocking: &Object) -> Result<()> {
    let reason = field(blocking, "reason")?.clone();
    cell.insert("execution", "omit");
    cell.insert("origin", "local");
    cell.insert("state", "known-failure");
    cell.insert("failure_reason", reason);
    cell.insert("blocking_evidence", blocking.clone());
    for name in ["evidence", "prohibition", "profile", "requires_node", "backends"] {
        cell.remove(name);
    }
    Ok(())
}

/// Resolves one selected cell's execution against evidence, then
/// constraints, in place (`project_cell`). Evidence comes first because a
/// constraint stops an execution, never a satisfied cell; a prohibited cell
/// stays a cell and sheds its execution inputs and filter.
///
/// # Errors
///
/// A `KeyError` when the cell lacks a member read here.
pub fn project_cell(cell: &mut Object, overlay: &Overlay<'_>, generation: u32) -> Result<()> {
    if str_field(cell, "execution")? == "execute" && truthy(field(cell, "reusable")?) {
        let empty = Accepted::new();
        let accepted = overlay.accepted.unwrap_or(&empty);
        if let Some(evidence) = cell_evidence(cell, accepted, overlay.whole_environments, generation)? {
            mark_reused(cell, &evidence);
        }
    }
    let environment = str_field(cell, "environment")?;
    let constraint = overlay.prohibitions.and_then(|prohibitions| prohibitions.get(environment)).cloned();
    if let Some(constraint) = constraint
        && str_field(cell, "execution")? == "execute"
    {
        cell.insert("execution", "omit");
        cell.insert("origin", "none");
        cell.insert("state", "prohibited");
        cell.insert("prohibition", constraint);
        for name in ["profile", "requires_node", "backends"].iter().chain(FILTER_MEMBERS) {
            cell.remove(name);
        }
    }
    Ok(())
}

/// What one `add` of `package_cells` describes.
struct CellSpec<'s> {
    environment: &'s str,
    gate: &'s str,
    kinds: Vec<String>,
    coverage: String,
    reason: String,
    gap: Option<Object>,
    reusable: bool,
    compiled_dependents: &'s [String],
    companions: Vec<Object>,
    backends: Vec<String>,
    /// The cell runs only its companions: no Cargo build, profile, or tests.
    companions_only: bool,
    /// The governed Cargo gap a companion-only L1 cell stands beside.
    cargo_gap: Option<Object>,
}

impl<'s> CellSpec<'s> {
    fn new(environment: &'s str, gate: &'s str, kinds: Vec<String>, coverage: &str, reason: String) -> Self {
        Self {
            environment,
            gate,
            kinds,
            coverage: coverage.to_owned(),
            reason,
            gap: None,
            reusable: true,
            compiled_dependents: &[],
            companions: Vec::new(),
            backends: Vec::new(),
            companions_only: false,
            cargo_gap: None,
        }
    }
}

/// Whether every environment that can host a gate gets it. A generation
/// before [`REFINED_PLAN_SCHEMA_VERSIONS`] keeps lint, checks, and the tests a
/// changed file selects on Linux alone.
pub fn shared_by_every_environment(generation: u32) -> bool {
    REFINED_PLAN_SCHEMA_VERSIONS.contains(&generation)
}

/// The environments among `environments` that lint and check a package, each
/// with the archive-only guests it answers for.
fn command_environments(environments: &[Object], generation: u32) -> Result<Vec<(&str, Vec<&str>)>> {
    let mut hosts = Vec::new();
    for environment in native_environments(environments)? {
        let name = str_field(environment, "name")?;
        let hosts_commands =
            if shared_by_every_environment(generation) { capability(environment, "cargo_toolchain")? } else { name == LINT_ENVIRONMENT };
        if !hosts_commands {
            continue;
        }
        let mut guests = Vec::new();
        for guest in environments {
            if capability(guest, "archive_only")? && field(guest, "native_key")?.as_str() == Some(name) {
                guests.push(str_field(guest, "name")?);
            }
        }
        hosts.push((name, guests));
    }
    Ok(hosts)
}

/// Every result cell one gating package owns, with its execution decided
/// (`package_cells`).
///
/// `record` is the package's CI policy record (`package_ci_policy`), possibly
/// reduced by the caller (`tiers`, `companion_suites`); `area` its area;
/// `target_kinds` its declared kinds; `environments` the environments this
/// selection plans for. A cell exists for each `{environment, gate}` the
/// policy requires: on each environment with a toolchain a lint, and a check
/// when some target kind is uncovered or `dependents` (the unchanged direct
/// reverse dependencies, sorted here) need one; and one cell per declared
/// tier per environment. Each cell is projected through [`project_cell`]
/// with `overlay`; every selection-time caller passes the default.
///
/// # Errors
///
/// A `KeyError` when the record or an environment lacks a member read here,
/// or as [`capability`].
pub fn package_cells(
    record: &Object,
    area: &str,
    target_kinds: &[String],
    environments: &[Object],
    overlay: &Overlay<'_>,
    dependents: &[String],
    generation: u32,
) -> Result<Vec<Object>> {
    let package = str_field(record, "package")?;
    let companion_suites = string_list(record, "companion_suites")?;
    let runner_tools = string_list(record, "runner_tools")?;
    let registry = suite_registry();
    let wants_node = companion_suites.iter().any(|suite| {
        registry
            .object_of(suite)
            .and_then(|entry| entry.get("node"))
            .is_some_and(truthy)
    }) || runner_tools.iter().any(|tool| tool == "node-22" || tool == "pnpm-10");
    let table: BTreeMap<&str, &Object> = environments
        .iter()
        .map(|environment| Ok((str_field(environment, "name")?, environment)))
        .collect::<Result<_>>()?;
    let needs_node = |environment: &str| -> Result<bool> {
        if !wants_node {
            return Ok(false);
        }
        let entry = table.get(environment).ok_or_else(|| key_error(environment))?;
        capability(entry, "node_pnpm")
    };

    let mut cells = Vec::new();
    let mut add = |spec: CellSpec<'_>| -> Result<()> {
        let mut cell = crate::obj! {
            "package" => package,
            "area" => area,
            "environment" => spec.environment,
            "gate" => spec.gate,
            "execution" => "execute",
            "origin" => "ci",
            "state" => "pending",
            "reusable" => spec.reusable && spec.gap.is_none(),
            "target_kinds" => strings(&spec.kinds),
            "compile_coverage_from" => spec.coverage,
            "selection_reason" => spec.reason,
        };
        if !spec.compiled_dependents.is_empty() {
            cell.insert("dependents", strings(spec.compiled_dependents));
        }
        if !spec.companions.is_empty() {
            cell.insert("companions", Json::Array(spec.companions.into_iter().map(Json::Object).collect()));
        }
        if spec.companions_only {
            cell.insert("companions_only", true);
        }
        if let Some(cargo_gap) = spec.cargo_gap {
            cell.insert("cargo_gap", cargo_gap);
        }
        let direct = direct_command_evidence(generation) || (spec.gate == "lint" && direct_lint_evidence(generation));
        if direct && spec.gap.is_none() {
            let reusable = !never_reusable(&cell, generation)?;
            cell.insert("reusable", reusable);
        }
        if let Some(gap) = spec.gap {
            let governed = gap.get("governed").is_some_and(truthy);
            cell.insert("execution", "omit");
            cell.insert("origin", "none");
            cell.insert("gap", gap);
            if governed {
                cell.insert("state", "accepted-gap");
            }
        }
        let executes = cell.str_of("execution") == Some("execute");
        if executes && BUILD_GATES.contains(&spec.gate) && !spec.companions_only {
            cell.insert("profile", CI_PROFILE);
            if needs_node(spec.environment)? {
                cell.insert("requires_node", true);
            }
        }
        if executes && !spec.backends.is_empty() {
            let mut backends = spec.backends;
            backends.sort();
            cell.insert("backends", strings(&backends));
        }
        project_cell(&mut cell, overlay, generation)?;
        cells.push(cell);
        Ok(())
    };

    let command_hosts = command_environments(environments, generation)?;
    for (name, guests) in &command_hosts {
        let mut reason = format!("lint gate for {package}, hosted on {name}");
        if shared_by_every_environment(generation) && !guests.is_empty() {
            reason.push_str(&format!("; it also answers for {}, which runs what is built here", guests.join(", ")));
        }
        let mut spec = CellSpec::new(name, "lint", target_kinds.to_vec(), "", reason);
        spec.reusable = false;
        spec.companions = companion_records(&companion_suites, name, "lint");
        add(spec)?;
    }

    let unchecked = uncovered_target_kinds(target_kinds);
    let mut seam = dependents.to_vec();
    seam.sort();
    let seam_reason = dependent_seam_reason(package, &seam);
    let only = if shared_by_every_environment(generation) { "" } else { " only" };
    if !unchecked.is_empty() {
        for (name, stands_for) in &command_hosts {
            let hosts_seam = !seam.is_empty();
            let mut reason =
                format!("{} target(s) are compiled by no test gate; checked on {name}{only}", unchecked.join(", "));
            if !stands_for.is_empty() {
                reason.push_str(&format!(
                    ", which also stands for {} (archive built here, never compiles)",
                    stands_for.join(", ")
                ));
            }
            if hosts_seam {
                reason.push_str(&format!("; {seam_reason}"));
            }
            let mut spec = CellSpec::new(name, "check", unchecked.clone(), "check", reason);
            spec.reusable = !hosts_seam;
            if hosts_seam {
                spec.compiled_dependents = &seam;
            }
            add(spec)?;
        }
    } else if !seam.is_empty() {
        for (name, _) in &command_hosts {
            let mut spec = CellSpec::new(
                name,
                "check",
                Vec::new(),
                "check",
                format!("no target kind of {package} needs a check; {seam_reason}; checked on {name}{only}"),
            );
            spec.reusable = false;
            spec.compiled_dependents = &seam;
            add(spec)?;
        }
    }

    let l1_kinds: Vec<String> = target_kinds
        .iter()
        .filter(|kind| L1_TARGET_KINDS.contains(&kind.as_str()))
        .cloned()
        .collect();
    let tiers = string_list(record, "tiers")?;
    for environment in environments {
        let name = str_field(environment, "name")?;
        let archive_only = capability(environment, "archive_only")?;
        for tier in &tiers {
            match tier.as_str() {
                "L1" => {
                    let companions = companion_records(&companion_suites, name, "L1");
                    let toolchain_gap = if truthy(field(record, "requires_toolchain")?)
                        && !capability(environment, "cargo_toolchain")?
                    {
                        Some(gap_record(environment, &["cargo_toolchain".to_owned()])?)
                    } else {
                        None
                    };
                    let coverage = if archive_only {
                        format!("{} archive build", str_field(environment, "native_key")?)
                    } else {
                        "L1".to_owned()
                    };
                    let reason = format!("{package} declares the L1 tier; {name} is a required environment");
                    // A governed Cargo gap excuses only the Cargo half: the
                    // non-Cargo checks an environment hosts still execute,
                    // alone, carrying the gap they stand beside.
                    let cargo_gap = toolchain_gap
                        .as_ref()
                        .filter(|gap| gap.get("governed").is_some_and(truthy))
                        .filter(|_| companions.iter().any(crate::maintenance::is_maintenance_record))
                        .cloned();
                    if let Some(cargo_gap) = cargo_gap {
                        let mut spec = CellSpec::new(name, "L1", Vec::new(), "", format!(
                            "{reason}; its Cargo tests are an accepted gap ({}), so this cell runs its non-Cargo \
                             checks alone",
                            cargo_gap.str_of("capability").unwrap_or_default()
                        ));
                        // Its only work is the Bash checks, whose evidence is
                        // bound to this environment and the attachment inputs.
                        spec.reusable = true;
                        spec.companions = companions;
                        spec.companions_only = true;
                        spec.cargo_gap = Some(cargo_gap);
                        add(spec)?;
                        continue;
                    }
                    let mut spec = CellSpec::new(name, "L1", l1_kinds.clone(), &coverage, reason);
                    // A legacy companion's result is not bound to its inputs,
                    // so only maintenance attachments leave the cell reusable.
                    spec.reusable = companions.iter().all(crate::maintenance::is_maintenance_record);
                    spec.companions = companions;
                    spec.gap = toolchain_gap;
                    add(spec)?;
                }
                "L2" => {
                    let backends = string_list(record, "l2_backends")?;
                    let mut hostable: Vec<String> = backends
                        .iter()
                        .filter(|backend| backend_hostable(environment, backend))
                        .cloned()
                        .collect();
                    hostable.sort();
                    let mut spec = CellSpec::new(
                        name,
                        "L2",
                        Vec::new(),
                        "",
                        format!("{package} declares the L2 tier with backend(s) {}", backends.join(", ")),
                    );
                    if hostable.is_empty() {
                        spec.gap = Some(gap_record(environment, &backends)?);
                    }
                    spec.backends = hostable;
                    add(spec)?;
                }
                "browser" => {
                    let mut spec =
                        CellSpec::new(name, "browser", Vec::new(), "", format!("{package} declares the browser tier"));
                    if !capability(environment, "headless_browser")? {
                        spec.gap = Some(gap_record(environment, &["headless_browser".to_owned()])?);
                    }
                    add(spec)?;
                }
                _ => {}
            }
        }
    }
    Ok(cells)
}

/// A selected `gates = false` package, which launches nothing
/// (`non_gating_package_record`): an empty gate list, no cells, and the
/// policy's `exclusion` carried for the rollup.
///
/// # Errors
///
/// A `KeyError` when the policy record lacks `package`,
/// `l1_include_slow`, or `exclusion`.
pub fn non_gating_package_record(record: &Object, area: &str, reason: &str) -> Result<Object> {
    let empty = || Json::Array(Vec::new());
    Ok(crate::obj! {
        "package" => field(record, "package")?.clone(),
        "area" => area,
        "selection_reason" => format!("{reason}; gates = false, so it launches nothing"),
        "gates" => empty(),
        "targets" => empty(),
        "tiers" => empty(),
        "test_args" => "",
        "check_args" => "",
        "l2_backends" => empty(),
        "runner_tools" => empty(),
        "companion_suites" => empty(),
        "archive_includes" => empty(),
        "sidecars" => empty(),
        "l1_include_slow" => field(record, "l1_include_slow")?.clone(),
        "native" => Object::new(),
        "exclusion" => field(record, "exclusion")?.clone(),
    })
}

/// The system packages a package's whole build closure needs, per runner
/// label (`native_closure`): `{label: sorted unique entries}`.
///
/// Labels appear in the order the closure's members first declare them,
/// members visited in sorted ID order. The reference visits a Python `set`
/// in hash order instead; the canonical plan sorts keys, but a printed
/// `--resolved-plan` keeps this order.
///
/// # Errors
///
/// A `KeyError` for a member without a policy record, or a runtime error for
/// a `native` that is not a map of lists of strings.
pub fn native_closure(package_id: &str, members: &Members<'_>) -> Result<Object> {
    let mut native: Vec<(String, Vec<String>)> = Vec::new();
    for member_id in build_closure(package_id, members.graph, members.packages) {
        let policy = members.policy_of(members.name_of(&member_id)?)?;
        let declared = field(policy, "native")?
            .as_object()
            .ok_or_else(|| PlanError::runtime("a package's 'native' is not a map"))?;
        for (label, entries) in declared.iter() {
            let label = label.to_string_lossy();
            let index = match native.iter().position(|(name, _)| *name == label) {
                Some(index) => index,
                None => {
                    native.push((label, Vec::new()));
                    native.len() - 1
                }
            };
            let bucket = &mut native[index].1;
            for entry in entries.as_array().unwrap_or_default() {
                let entry = entry
                    .as_str()
                    .ok_or_else(|| PlanError::runtime("a package's 'native' entry is not a string"))?;
                if !bucket.iter().any(|existing| existing == entry) {
                    bucket.push(entry.to_owned());
                }
            }
        }
    }
    let mut closure = Object::new();
    for (label, mut bucket) in native {
        bucket.sort();
        closure.insert(&label, strings(&bucket));
    }
    Ok(closure)
}

/// The manifest directories of a package's build closure, sorted
/// (`closure_directories`): the path half of its gate-input identity.
///
/// # Errors
///
/// As [`manifest_directory`].
pub fn closure_directories(package_id: &str, members: &Members<'_>) -> Result<Vec<String>> {
    let mut directories = Vec::new();
    for member_id in build_closure(package_id, members.graph, members.packages) {
        directories.push(manifest_directory(members.root, members.by_id(&member_id)?)?);
    }
    directories.sort();
    Ok(directories)
}

/// The archive-path guard owner's lint-only package record and its single
/// cell (`archive_guard_only_selection`).
///
/// `record` is the owner's policy record; `reason` the whole selection reason
/// ([`archive_guard_lint_reason`]); `native` and `input_paths` its
/// [`native_closure`] and [`closure_directories`]. With no `target_kinds` the
/// cell is guard-only (`companions_only`); with the owner's declared kinds it
/// becomes Clippy over them ([`compile_guard_owner`]). Returns the record and
/// the cells (one lint cell when `environments` holds the lint host).
///
/// # Errors
///
/// As [`package_cells`], or a `KeyError` for a policy member read here.
#[allow(clippy::too_many_arguments)]
pub fn archive_guard_only_selection(
    record: &Object,
    area: &str,
    environments: &[Object],
    reason: &str,
    native: Object,
    input_paths: &[String],
    generation: u32,
    target_kinds: &[String],
) -> Result<(Object, Vec<Object>)> {
    let mut lint_only = record.clone();
    lint_only.insert("tiers", Json::Array(Vec::new()));
    lint_only.insert("companion_suites", strings([ARCHIVE_GUARD_SUITE]));
    let mut cells = package_cells(&lint_only, area, &[], environments, &Overlay::default(), &[], generation)?;
    // The guard reads the repository, so one environment carries it. The
    // others have a cell only to compile the owner.
    if target_kinds.is_empty() {
        cells.retain(|cell| cell.array_of("companions").is_some_and(|companions| !companions.is_empty()));
    }
    for cell in &mut cells {
        cell.insert("selection_reason", reason);
        cell.insert("companions_only", true);
    }
    let package = str_field(record, "package")?;
    let gates: Vec<&str> = SCHEMA_GATES
        .iter()
        .copied()
        .filter(|gate| cells.iter().any(|cell| cell.str_of("gate") == Some(gate)))
        .collect();
    let mut package_record = crate::obj! {
        "package" => package,
        "area" => area,
        "selection_reason" => reason,
        "gates" => strings(&gates),
        "targets" => Json::Array(Vec::new()),
        "tiers" => Json::Array(Vec::new()),
        "test_args" => "",
        "check_args" => check_arguments(package, &[], ""),
        "l2_backends" => field(record, "l2_backends")?.clone(),
        "runner_tools" => field(record, "runner_tools")?.clone(),
        "companion_suites" => strings([ARCHIVE_GUARD_SUITE]),
        "archive_includes" => field(record, "archive_includes")?.clone(),
        "sidecars" => field(record, "sidecars")?.clone(),
        "l1_include_slow" => field(record, "l1_include_slow")?.clone(),
        "requires_toolchain" => field(record, "requires_toolchain")?.clone(),
        "native" => native,
        "input_paths" => strings(input_paths),
    };
    if !target_kinds.is_empty() {
        for cell in &mut cells {
            compile_guard_owner(&mut package_record, cell, target_kinds)?;
        }
    }
    Ok((package_record, cells))
}

/// The selection reason of the guard owner's lint cell and record
/// (`archive_guard_lint_reason`). `compiled_against` names the changed
/// packages whose seam the owner would otherwise have been compiled in;
/// empty, the cell is guard-only.
pub fn archive_guard_lint_reason(guard_reason: &str, owner: &str, compiled_against: &[String]) -> String {
    if compiled_against.is_empty() {
        return format!(
            "archive-path guard selected by {guard_reason}; this lint cell runs the guard alone and no other {owner} work"
        );
    }
    format!(
        "archive-path guard selected by {guard_reason}; this lint cell runs the guard and Clippy over {owner}'s \
         targets, which compiles it against {} as an unchanged direct dependent, and no other {owner} work",
        compiled_against.join(", ")
    )
}

/// Turns the guard owner's guard-only lint `cell` into Clippy over
/// `target_kinds`, in place (`compile_guard_owner`): the cell loses
/// `companions_only`, and `record` names the kinds and their check
/// arguments.
///
/// # Errors
///
/// A `KeyError` when `record` lacks `package`.
pub fn compile_guard_owner(record: &mut Object, cell: &mut Object, target_kinds: &[String]) -> Result<()> {
    cell.insert("target_kinds", strings(target_kinds));
    cell.remove("companions_only");
    record.insert("targets", strings(target_kinds));
    let package = str_field(record, "package")?.to_owned();
    record.insert("check_args", check_arguments(&package, target_kinds, ""));
    Ok(())
}

/// The maintenance owner's companion-only package record and cells
/// (`maintenance_only_selection`): what a change to registered maintenance
/// inputs selects when nothing else selected the owner.
///
/// `suites` are the triggered registrations the owner claims and `extra`
/// any other suite its lint cell must also carry (the archive-path guard,
/// when the guard selects the same owner). A cell exists for each
/// registered gate on each scheduled environment its registration names;
/// every cell is `companions_only`, with no target kinds, build, profile, or
/// Cargo provisioning. `reason` is the whole selection reason.
///
/// # Errors
///
/// As [`package_cells`], or a `KeyError` for a policy member read here.
#[allow(clippy::too_many_arguments)]
pub fn maintenance_only_selection(
    record: &Object,
    area: &str,
    environments: &[Object],
    suites: &[&crate::maintenance::MaintenanceSuite],
    extra: &[&str],
    reason: &str,
    input_paths: &[String],
    generation: u32,
) -> Result<(Object, Vec<Object>)> {
    let mut names: Vec<String> = suites.iter().map(|suite| suite.name.to_owned()).collect();
    names.extend(extra.iter().map(|name| (*name).to_owned()));
    names.sort();
    names.dedup();
    let has_l1 = suites.iter().any(|suite| suite.gate("L1").is_some());
    let mut reduced = record.clone();
    reduced.insert("tiers", if has_l1 { strings(["L1"]) } else { Json::Array(Vec::new()) });
    reduced.insert("companion_suites", strings(&names));
    // No Cargo work, so no Cargo capability can be missing.
    reduced.insert("requires_toolchain", false);
    reduced.insert("runner_tools", Json::Array(Vec::new()));
    let mut cells: Vec<Object> = package_cells(&reduced, area, &[], environments, &Overlay::default(), &[], generation)?
        .into_iter()
        .filter(|cell| {
            matches!(cell.str_of("gate"), Some("lint" | "L1"))
                && cell.array_of("companions").is_some_and(|companions| !companions.is_empty())
        })
        .collect();
    for cell in &mut cells {
        cell.insert("selection_reason", reason);
        cell.insert("compile_coverage_from", "");
        cell.insert("companions_only", true);
        // Recorded lints prove Clippy, which this cell does not run.
        if cell.str_of("gate") == Some("lint") {
            cell.insert("reusable", false);
        }
        for name in ["profile", "requires_node"] {
            cell.remove(name);
        }
    }
    let package = str_field(record, "package")?;
    let gates: Vec<&str> = SCHEMA_GATES
        .iter()
        .copied()
        .filter(|gate| cells.iter().any(|cell| cell.str_of("gate") == Some(gate)))
        .collect();
    let tiers: Vec<&str> = if gates.contains(&"L1") { vec!["L1"] } else { Vec::new() };
    let package_record = crate::obj! {
        "package" => package,
        "area" => area,
        "selection_reason" => reason,
        "gates" => strings(&gates),
        "targets" => Json::Array(Vec::new()),
        "tiers" => strings(&tiers),
        "test_args" => "",
        "check_args" => check_arguments(package, &[], ""),
        "l2_backends" => field(record, "l2_backends")?.clone(),
        "runner_tools" => Json::Array(Vec::new()),
        "companion_suites" => strings(&names),
        "archive_includes" => field(record, "archive_includes")?.clone(),
        "sidecars" => field(record, "sidecars")?.clone(),
        "l1_include_slow" => field(record, "l1_include_slow")?.clone(),
        "requires_toolchain" => field(record, "requires_toolchain")?.clone(),
        "native" => Object::new(),
        "input_paths" => strings(input_paths),
    };
    Ok((package_record, cells))
}

/// The selection reason of a maintenance-only record and its cells
/// (`maintenance_lint_reason`): which registered input selected which suites.
pub fn maintenance_only_reason(owner: &str, suites: &[&crate::maintenance::MaintenanceSuite], changed: &[String]) -> String {
    let names: Vec<&str> = suites.iter().map(|suite| suite.name).collect();
    let first = changed.first().map_or("", String::as_str);
    let more = if changed.len() > 1 { format!(" (and {} more)", changed.len() - 1) } else { String::new() };
    format!(
        "maintenance input {first} changed{more}; runs only the registered check(s) {} of {owner} and no other \
         {owner} work",
        names.join(", ")
    )
}

/// Adds one narrowed L1 cell per package whose tests read a changed file
/// (`select_test_inputs`), extending `package_records` and `cells` in place.
///
/// A package whose record already gates `L1` needs nothing. A package the
/// plan carries for another reason gains `L1` on its existing record (gates,
/// `tiers = ["L1"]`, `test_args`, and the reason appended). A reader that
/// stands for the whole tier ([`Reference::whole_tier`]) leaves the cell
/// without a filter. Returns, by ID, each package this selection brought in
/// and the reason its cell gives for that. Every new cell is unprojected.
///
/// # Errors
///
/// A `KeyError` for a reference naming no member or policy, or as
/// [`test_input_only_cells`], [`native_closure`], and
/// [`closure_directories`].
pub fn select_test_inputs(
    references: &[Reference],
    package_records: &mut Vec<Object>,
    cells: &mut Vec<Object>,
    members: &Members<'_>,
    environments: &[Object],
    generation: u32,
) -> Result<BTreeMap<String, String>> {
    // A package whose L1 cells all run no Cargo test, or only the ones a
    // test-code change selects, covers no test reader with its L1 gate.
    let partial_l1 = |package: &str| {
        let l1: Vec<&Object> = cells
            .iter()
            .filter(|cell| cell.str_of("package") == Some(package) && cell.str_of("gate") == Some("L1"))
            .collect();
        !l1.is_empty()
            && l1.iter().all(|cell| cell.get("companions_only").is_some_and(truthy) || cell.contains("test_filter"))
    };
    let covered: BTreeSet<String> = package_records
        .iter()
        .filter(|entry| entry.array_of("gates").unwrap_or_default().iter().any(|gate| gate.as_str() == Some("L1")))
        .filter_map(|entry| entry.str_of("package").map(str::to_owned))
        .filter(|package| !partial_l1(package))
        .collect();
    let mut units: BTreeMap<&str, BTreeMap<&Selector, BTreeSet<&str>>> = BTreeMap::new();
    // By package, a binary that may turn out to hold no L1 test.
    let mut whole: BTreeMap<&str, &str> = BTreeMap::new();
    for reference in references {
        let Some(unit) = reference.unit.as_ref() else { continue };
        if reference.product || covered.contains(&reference.package) {
            continue;
        }
        units
            .entry(reference.package.as_str())
            .or_default()
            .entry(unit)
            .or_default()
            .insert(reference.path.as_str());
        if reference.whole_tier {
            whole.entry(reference.package.as_str()).or_insert(&unit.binary_id);
        }
    }

    let mut selected = BTreeMap::new();
    for (name, read_by) in &units {
        let record = members.policy_of(name)?;
        let tiers = string_list(record, "tiers")?;
        if !truthy(field(record, "gates")?) || !tiers.iter().any(|tier| tier == "L1") {
            continue;
        }
        let package_id = members.id_of(name)?.to_owned();
        let metadata = members.by_id(&package_id)?;
        let area = package_area(&manifest_directory(members.root, metadata)?)?;
        let read: BTreeSet<&str> = read_by.values().flatten().copied().collect();
        let first = read.iter().next().copied().unwrap_or_default();
        let more = if read.len() > 1 { format!(" (and {} more)", read.len() - 1) } else { String::new() };
        let runs = match whole.get(name) {
            Some(binary) => format!("every L1 test of {name}, because only a macro may write the tests of {binary} that read it"),
            None => format!("only the {} test unit(s) of {name} that read it", read_by.len()),
        };
        let reason = format!("test input {first} changed{more}; runs {runs}");
        let target_kinds = declared_target_kinds(metadata)?;
        let owned = test_input_only_cells(record, &area, &target_kinds, environments, &reason, read_by.keys().copied(), generation)?;
        if owned.is_empty() {
            continue;
        }
        let mut stated = reason.clone();
        for mut narrowed in owned {
            if whole.contains_key(name) {
                for member in FILTER_MEMBERS {
                    narrowed.remove(member);
                }
            }
            let key = cell_key(&narrowed)?;
            stated = str_field(&narrowed, "selection_reason")?.to_owned();
            match cells.iter_mut().find(|cell| cell_key(cell).is_ok_and(|existing| existing == key)) {
                // The narrowed Cargo reader joins the companion-only cell of
                // the same identity: one cell executes both components.
                Some(existing) if existing.contains("test_filter") => stated.push_str(&merge_filters(existing, &narrowed)?),
                Some(existing) => merge_narrowed_reader(existing, narrowed)?,
                None => cells.push(narrowed),
            }
        }
        selected.insert(package_id.clone(), stated);
        let test_args = feature_args(record)?;
        if let Some(existing) = package_records.iter_mut().find(|entry| entry.str_of("package") == Some(name)) {
            let held = existing.strings_of("gates").unwrap_or_default();
            let gates: Vec<&str> = SCHEMA_GATES
                .iter()
                .copied()
                .filter(|gate| *gate == "L1" || held.iter().any(|existing| existing == gate))
                .collect();
            let tiers = existing.strings_of("tiers").unwrap_or_default();
            let tiers: Vec<&str> =
                TIER_ORDER.iter().copied().filter(|tier| *tier == "L1" || tiers.iter().any(|held| held == tier)).collect();
            existing.insert("gates", strings(&gates));
            existing.insert("tiers", strings(&tiers));
            existing.insert("test_args", test_args);
            let previous = str_field(existing, "selection_reason")?.to_owned();
            existing.insert("selection_reason", format!("{previous}; {reason}"));
            continue;
        }
        package_records.push(crate::obj! {
            "package" => *name,
            "area" => area,
            "selection_reason" => reason,
            "gates" => strings(["L1"]),
            "targets" => strings(&target_kinds),
            "tiers" => strings(["L1"]),
            "test_args" => test_args,
            "check_args" => check_arguments(name, &[], ""),
            "l2_backends" => field(record, "l2_backends")?.clone(),
            "runner_tools" => field(record, "runner_tools")?.clone(),
            "companion_suites" => Json::Array(Vec::new()),
            "archive_includes" => field(record, "archive_includes")?.clone(),
            "sidecars" => field(record, "sidecars")?.clone(),
            "l1_include_slow" => field(record, "l1_include_slow")?.clone(),
            "requires_toolchain" => field(record, "requires_toolchain")?.clone(),
            "native" => native_closure(&package_id, members)?,
            "input_paths" => strings(closure_directories(&package_id, members)?),
        });
    }
    Ok(selected)
}

/// The package record and cells of a package whose only changes are test
/// code: its ordinary lint cell, one cell per environment for each tier in
/// `tests`, filtered to the selected tests, and no compile check, because
/// nothing it ships and nothing that depends on it compiles the change.
///
/// `record` is the package's CI policy record, `reason` the whole selection
/// reason.
///
/// # Errors
///
/// As [`package_cells`].
#[allow(clippy::too_many_arguments)]
pub fn test_code_selection(
    record: &Object,
    area: &str,
    target_kinds: &[String],
    environments: &[Object],
    tests: &PackageTests,
    reason: &str,
    native: Object,
    input_paths: &[String],
    generation: u32,
) -> Result<(Object, Vec<Object>)> {
    let tiers: Vec<String> =
        string_list(record, "tiers")?.into_iter().filter(|tier| tests.tiers.contains_key(tier.as_str())).collect();
    let mut reduced = record.clone();
    reduced.insert("tiers", strings(&tiers));
    let mut cells: Vec<Object> = package_cells(&reduced, area, target_kinds, environments, &Overlay::default(), &[], generation)?
        .into_iter()
        .filter(|cell| cell.str_of("gate") != Some("check"))
        .collect();
    for cell in &mut cells {
        let Some(tier) = cell.str_of("gate").and_then(|gate| tests.tiers.get(gate)) else { continue };
        let earlier = str_field(cell, "selection_reason")?;
        cell.insert("selection_reason", format!("{reason}; {earlier}"));
        let runs_tests = cell.str_of("execution") == Some("execute") && !cell.get("companions_only").is_some_and(truthy);
        if let Some(selectors) = tier.selectors.as_ref().filter(|_| runs_tests) {
            update(cell, narrowing(selectors, "test-code", generation).members);
        }
    }
    let package = str_field(record, "package")?;
    let features = feature_args(record)?;
    let gates: Vec<&str> = SCHEMA_GATES
        .iter()
        .copied()
        .filter(|gate| cells.iter().any(|cell| cell.str_of("gate") == Some(gate)))
        .collect();
    let package_record = crate::obj! {
        "package" => package,
        "area" => area,
        "selection_reason" => reason,
        "gates" => strings(&gates),
        "targets" => strings(target_kinds),
        "tiers" => strings(&tiers),
        "test_args" => features.as_str(),
        "check_args" => check_arguments(package, target_kinds, &features),
        "l2_backends" => field(record, "l2_backends")?.clone(),
        "runner_tools" => field(record, "runner_tools")?.clone(),
        "companion_suites" => field(record, "companion_suites")?.clone(),
        "archive_includes" => field(record, "archive_includes")?.clone(),
        "sidecars" => field(record, "sidecars")?.clone(),
        "l1_include_slow" => field(record, "l1_include_slow")?.clone(),
        "requires_toolchain" => field(record, "requires_toolchain")?.clone(),
        "native" => native,
        "input_paths" => strings(input_paths),
    };
    Ok((package_record, cells))
}

/// Adds a [`test_code_selection`] to a plan that may already carry its
/// package for its registered checks alone, whose companions then join the
/// new cells.
///
/// # Errors
///
/// A `KeyError` for a member read here.
pub fn add_test_code(
    (record, owned): (Object, Vec<Object>),
    package_records: &mut Vec<Object>,
    cells: &mut Vec<Object>,
) -> Result<()> {
    for cell in owned {
        let key = cell_key(&cell)?;
        match cells.iter_mut().find(|held| cell_key(held).is_ok_and(|held| held == key)) {
            Some(held) => {
                let companions = joined_companions(&cell, held);
                merge_narrowed_reader(held, cell)?;
                held.insert("companions", companions);
            }
            None => cells.push(cell),
        }
    }
    let package = str_field(&record, "package")?.to_owned();
    let Some(held) = package_records.iter_mut().find(|held| held.str_of("package") == Some(package.as_str())) else {
        package_records.push(record);
        return Ok(());
    };
    let earlier = std::mem::replace(held, record);
    for (name, order) in [("gates", SCHEMA_GATES), ("tiers", TIER_ORDER)] {
        let both = [string_list(&earlier, name)?, string_list(held, name)?].concat();
        let joined: Vec<&str> = order.iter().copied().filter(|item| both.iter().any(|held| held == item)).collect();
        held.insert(name, strings(&joined));
    }
    let reason = format!("{}; {}", str_field(&earlier, "selection_reason")?, str_field(held, "selection_reason")?);
    held.insert("selection_reason", reason);
    Ok(())
}

/// The companions of two cells of one identity, once each, by name.
fn joined_companions(left: &Object, right: &Object) -> Json {
    let named = |cell: &Object| -> Vec<Json> { cell.array_of("companions").unwrap_or_default().to_vec() };
    let companions: BTreeMap<String, Json> = named(right)
        .into_iter()
        .chain(named(left))
        .filter_map(|companion| Some((companion.as_object()?.str_of("name")?.to_owned(), companion)))
        .collect();
    Json::Array(companions.into_values().collect())
}

/// Folds the tests a changed test input selects into a cell that test-code
/// changes already narrow, in place. The kind stays `test-code`, the stricter
/// of the two; a selection too long to name leaves the whole tier. Returns
/// what joining them added to the reason, empty unless it widened something.
fn merge_filters(existing: &mut Object, narrowed: &Object) -> Result<String> {
    let mut reason = format!("{}; {}", str_field(existing, "selection_reason")?, str_field(narrowed, "selection_reason")?);
    let selectors = |cell: &Object| -> Result<Option<Vec<Selector>>> {
        let Some(listed) = cell.array_of("selectors") else { return Ok(None) };
        let read = listed.iter().map(Selector::from_json).collect::<std::result::Result<Vec<_>, _>>();
        read.map(Some).map_err(|problems| PlanError::Runtime(problems.join("; ")))
    };
    let both = selectors(existing)?.zip(selectors(narrowed)?);
    for name in FILTER_MEMBERS {
        existing.remove(name);
    }
    let mut widened = String::new();
    if let Some((left, right)) = both {
        let joined = narrowing(left.iter().chain(&right), "test-code", evidence_client::plan_contract::RESOLVED_PLAN_SCHEMA_VERSION);
        update(existing, joined.members);
        widened = joined.widened;
    }
    reason.push_str(&widened);
    existing.insert("selection_reason", reason);
    Ok(widened)
}

/// Folds a narrowed reader's L1 cell into the companion-only cell of the same
/// identity, in place: the cell keeps its companions, gains the reader's
/// target kinds, Cargo profile, and filter, stops being `companions_only`,
/// and states both reasons. Where a governed gap excuses the reader, only the
/// companions run, beside that gap.
fn merge_narrowed_reader(existing: &mut Object, narrowed: Object) -> Result<()> {
    let reason = format!("{}; {}", str_field(existing, "selection_reason")?, str_field(&narrowed, "selection_reason")?);
    if let Some(gap) = narrowed.object_of("gap").filter(|gap| gap.get("governed").is_some_and(truthy)) {
        existing.insert("cargo_gap", gap.clone());
        existing.insert("selection_reason", reason);
        return Ok(());
    }
    let companions = existing.get("companions").cloned();
    let reader_reusable = narrowed.get("reusable").is_some_and(truthy);
    *existing = narrowed;
    let mut bound = true;
    if let Some(companions) = companions {
        bound = companions
            .as_array()
            .is_some_and(|records| records.iter().filter_map(Json::as_object).all(crate::maintenance::is_maintenance_record));
        existing.insert("companions", companions);
    }
    existing.insert("selection_reason", reason);
    // The evidence verifier reuses such a cell only from a result carrying
    // both the exact filter and the attachments' input identity; a legacy
    // companion's result binds neither, so its cell is never reused.
    existing.insert("reusable", reader_reusable && bound);
    Ok(())
}

/// The narrowed L1 cells a changed test input schedules, one for each of
/// `environments` that runs them (`test_input_only_cells`).
///
/// Built through [`package_cells`] from the policy reduced to its L1 tier,
/// so it is an ordinary L1 cell except for `reason` and, when it executes,
/// its filter: the tests `units` select, or none when naming them would
/// exceed the expression limit. Returned unprojected: evidence is applied
/// after the filter is set, because [`cell_evidence`] reads it.
///
/// # Errors
///
/// As [`package_cells`].
pub fn test_input_only_cells<'u>(
    record: &Object,
    area: &str,
    target_kinds: &[String],
    environments: &[Object],
    reason: &str,
    units: impl IntoIterator<Item = &'u Selector>,
    generation: u32,
) -> Result<Vec<Object>> {
    let hosts: Vec<Object> = environments
        .iter()
        .filter(|entry| shared_by_every_environment(generation) || entry.str_of("name") == Some(TEST_INPUT_ENVIRONMENT))
        .cloned()
        .collect();
    if hosts.is_empty() {
        return Ok(Vec::new());
    }
    let mut l1_only = record.clone();
    l1_only.insert("tiers", strings(["L1"]));
    l1_only.insert("companion_suites", Json::Array(Vec::new()));
    let filter = narrowing(units, "test-input", generation);
    let mut owned: Vec<Object> = package_cells(&l1_only, area, target_kinds, &hosts, &Overlay::default(), &[], generation)?
        .into_iter()
        .filter(|cell| cell.str_of("gate") == Some("L1"))
        .collect();
    for cell in &mut owned {
        let executes = cell.str_of("execution") == Some("execute");
        cell.insert("selection_reason", if executes { format!("{reason}{}", filter.widened) } else { reason.to_owned() });
        if executes {
            update(cell, filter.members.clone());
        }
    }
    Ok(owned)
}

/// `unit` as the filter text of a plan before
/// [`REFINED_PLAN_SCHEMA_VERSIONS`] spells it.
pub fn earlier_filter(unit: &Selector) -> String {
    match &unit.matcher {
        Match::Binary => format!("binary_id({})", unit.binary_id),
        Match::Exact(test) | Match::Family(test) => format!("binary_id({}) & test(={test})", unit.binary_id),
    }
}

/// How `narrowing` narrows a cell.
struct Narrowing {
    members: Object,
    /// Text for the end of the cell's reason when the filter's length limit
    /// made it run more than was selected; empty otherwise.
    widened: String,
}

/// The members that narrow an L1 cell to the tests `units` select, empty
/// when nothing narrower than the whole tier fits. A generation before
/// [`REFINED_PLAN_SCHEMA_VERSIONS`] has only the filter's text, in the form
/// its plans were always written.
fn narrowing<'u>(units: impl IntoIterator<Item = &'u Selector>, kind: &str, generation: u32) -> Narrowing {
    let mut members = Object::new();
    let mut widened = String::new();
    if !REFINED_PLAN_SCHEMA_VERSIONS.contains(&generation) {
        let terms: Vec<String> = units.into_iter().map(|unit| format!("({})", earlier_filter(unit))).collect();
        members.insert("test_filter", terms.join(" | "));
        return Narrowing { members, widened };
    }
    let given: BTreeSet<Selector> = units.into_iter().cloned().collect();
    let selection = fitted(given.iter().cloned());
    if selection.as_ref().is_none_or(|kept| kept.iter().any(|one| !given.contains(one))) {
        let runs = if selection.is_some() { "every test of their binaries" } else { "the whole tier" };
        widened = format!("; a {TEST_FILTER_LIMIT}-byte filter cannot name them, so {runs} runs");
    }
    if let Some(selectors) = selection {
        members.insert("test_filter", selector_filter(&selectors));
        members.insert("filter_kind", kind);
        members.insert("selectors", Json::Array(selectors.iter().map(Selector::to_json).collect()));
    }
    Narrowing { members, widened }
}
