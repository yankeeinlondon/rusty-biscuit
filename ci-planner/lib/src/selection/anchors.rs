//! Post-merge coverage anchors: per-environment comparisons, the policy
//! delta against each anchor's certification, inherited coverage and the
//! evidence that reopens it, and the reconciliation of dependents across
//! merged selections.
//!
//! Ported from the retired Python planner's `merge_selections`, `coverage_contract`,
//! `required_contracts`, `contract_cells`, `inherited_candidates`,
//! `inherited_probe`, `inherited_blockers`, `evidence_authority`,
//! `client_blockers`, `apply_policy_delta`, `reconcile_selected_dependents`,
//! `anchor_row`, `coverage_anchor_groups`, and `full_recovery_anchor_input`,
//! with the parts of `evidence_client.py` (`command`, `run`,
//! `read_authority`, `verify`) they call.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use evidence_client::plan_contract::coverage::{
    ComponentDigests, MAINTENANCE_COMPONENT, ORDINARY_COMPONENT, component_contract, digest_map, proven_components,
};
use evidence_client::plan_contract::fields::{
    ANCHOR_INPUT_ENTRY_FIELDS, ANCHOR_INPUT_SCHEMA_VERSION, ANCHOR_SOURCE_DIGESTS, GATES as SCHEMA_GATES,
};
use evidence_client::plan_contract::validate_anchor_input;

use crate::diff::git_changes;
use crate::discovery::declared_target_kinds;
use crate::doc::{Json, Object, ObjectExt, canonical, identity, strings};
use crate::error::{PlanError, Result};
use crate::host::{EntryKind, Tools, Workspace};
use crate::policy::truthy;
use crate::projection::{field, str_field};
use crate::selection::builds::derive_build_records;
use crate::selection::cells::{
    CellKey, Members, Overlay, archive_guard_lint_reason, compile_guard_owner, dependent_seam, dependent_seam_reason,
    never_reusable, package_cells, seam_native, sorted_strings, string_list,
};
use crate::selection::readers::repr_str;
use crate::selection::schedule::{restore_environment, schedule_environments};
use crate::selection::scope::Selection;
use crate::tables::{ARCHIVE_GUARD_SUITE, FULL_RECOVERY_REASONS};

/// The authorities `BISCUIT_CI_EVIDENCE_AUTHORITY` may admit
/// (`evidence_client.AUTHORITIES`).
pub const AUTHORITIES: &[&str] = &["notes", "paused", "r2"];

/// The repository a cutover reading must be for (`read_authority`).
const REPOSITORY_ID: u64 = 1_131_837_348;

/// One comparison several environments share (`coverage_anchor_groups`'
/// dicts): environments at the same incremental anchor share one diff, and
/// every full-scope fallback shares one group with no diff.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Group {
    /// Sorted environment names.
    pub environments: Vec<String>,
    /// Each environment's anchor input entry, by name, in document order.
    pub anchors: Object,
    pub full: bool,
    pub files: Vec<String>,
    pub deleted: Vec<String>,
    pub renamed_from: Vec<String>,
    /// The untrimmed `(files, deleted)` the inventory reports when the
    /// group's diff was narrowed by a release comparison.
    pub inventory: Option<(Vec<String>, Vec<String>)>,
    /// The only packages a `full` group plans; `None` for every one.
    pub packages: Option<BTreeSet<String>>,
    /// The ones among `packages` that get only their lint cell.
    pub lint_only: BTreeSet<String>,
}

/// Why each would-be inherited cell must execute, keyed by cell.
pub type Blocked = BTreeMap<CellKey, String>;

/// `apply_policy_delta`'s evidence question: the blocked cells among
/// `(cells, package records)`, and the candidate projection asked about.
pub type Blockers<'a> = dyn FnMut(&[Object], &[Object]) -> Result<(Blocked, Object)> + 'a;

fn key_error(key: &str) -> PlanError {
    PlanError::runtime(format!("KeyError: '{key}'"))
}

fn objects(items: impl IntoIterator<Item = Object>) -> Json {
    Json::Array(items.into_iter().map(Json::Object).collect())
}

fn package_gate(package: &str, gate: &str) -> Json {
    Json::Object(crate::obj! { "package" => package, "gate" => gate })
}

/// The union of several groups' selections, once per
/// `{package, environment, gate}` (`merge_selections`).
///
/// A package two groups selected keeps the first record, the first seam
/// either carried, and gates covering both. The change inventory comes from
/// the first incremental group (else the first); the merge is full-scope
/// only when every group is. Dependents attributed across groups are not
/// settled here but by [`reconcile_selected_dependents`].
///
/// # Errors
///
/// A `KeyError` for a record or cell without its key members.
pub fn merge_selections(selections: &[Selection]) -> Result<Selection> {
    let first = selections.first().ok_or_else(|| PlanError::runtime("IndexError: list index out of range"))?;
    let mut records: Vec<Object> = Vec::new();
    for selection in selections {
        for record in &selection.package_records {
            let package = str_field(record, "package")?;
            let Some(existing) = records.iter_mut().find(|existing| existing.str_of("package") == Some(package)) else {
                records.push(record.clone());
                continue;
            };
            if let Some(seam) = record.get("dependent_seam")
                && !existing.contains("dependent_seam")
            {
                existing.insert("dependent_seam", seam.clone());
            }
            let (held, added) = (string_list(existing, "gates")?, string_list(record, "gates")?);
            let gates: Vec<&str> = SCHEMA_GATES
                .iter()
                .copied()
                .filter(|gate| held.iter().chain(&added).any(|name| name == gate))
                .collect();
            existing.insert("gates", strings(&gates));
        }
    }
    records.sort_by(|left, right| left.str_of("package").cmp(&right.str_of("package")));
    let mut cells = Vec::new();
    let mut seen = BTreeSet::new();
    for selection in selections {
        for cell in &selection.cells {
            let key = crate::selection::cells::cell_key(cell)?;
            if seen.insert(key) {
                cells.push(cell.clone());
            }
        }
    }
    let all_full = selections.iter().all(|selection| selection.full_scope);
    let described = selections.iter().find(|selection| !selection.full_scope).unwrap_or(first);
    let union = |pick: fn(&Selection) -> &BTreeSet<String>| -> BTreeSet<String> {
        selections.iter().flat_map(|selection| pick(selection).iter().cloned()).collect()
    };
    let source_ids = union(|selection| &selection.source_ids);
    let suite_ids = union(|selection| &selection.suite_ids);
    let input_ids = union(|selection| &selection.input_ids);
    let reverse_ids = union(|selection| &selection.reverse_ids)
        .into_iter()
        .filter(|id| !source_ids.contains(id) && !suite_ids.contains(id) && !input_ids.contains(id))
        .collect();
    let files: BTreeSet<String> = selections.iter().flat_map(|selection| selection.files.iter().cloned()).collect();
    Ok(Selection {
        files: files.into_iter().collect(),
        package_records: records,
        cells,
        source_ids,
        suite_ids,
        input_ids,
        test_code_ids: union(|selection| &selection.test_code_ids),
        reductions: selections.iter().flat_map(|selection| selection.reductions.iter().cloned()).collect(),
        reverse_ids,
        full_scope: all_full,
        full_gates: all_full && selections.iter().any(|selection| selection.full_gates),
        inventory: described.inventory.clone(),
        // Only the group planning the lint host can select the guard owner.
        guard_reason: selections.iter().find_map(|selection| selection.guard_reason.clone()),
    })
}

/// The identity of what one pending cell must prove beyond its name
/// (`coverage_contract`): its backends, test features, target kinds,
/// companion suites, test filter, dependents, and slow-test inclusion, but
/// not its selection reason or execution plumbing. An anchor's certification
/// records it per covered cell, and a later run inherits the cell only while
/// it is unchanged.
///
/// `cell` must be a pending cell of a full-scope selection, where `backends`
/// is still present; `package` is its package record.
///
/// # Errors
///
/// A `KeyError` for a member read here.
pub fn coverage_contract(cell: &Object, package: &Object) -> Result<String> {
    let gate = str_field(cell, "gate")?;
    let mut terms = crate::obj! {
        "package" => field(cell, "package")?.clone(),
        "environment" => field(cell, "environment")?.clone(),
        "gate" => gate,
        "target_kinds" => strings(sorted_strings(cell, "target_kinds")?),
        "test_filter" => cell.get("test_filter").cloned().unwrap_or_else(|| Json::string("")),
    };
    let mut companions = Vec::new();
    for entry in cell.array_of("companions").unwrap_or_default() {
        let entry = entry.as_object().ok_or_else(|| key_error("name"))?;
        companions.push(str_field(entry, "name")?.to_owned());
    }
    companions.sort();
    terms.insert("companions", strings(&companions));
    let dependents = if cell.contains("dependents") { sorted_strings(cell, "dependents")? } else { Vec::new() };
    terms.insert("dependents", strings(&dependents));
    if evidence_client::plan_contract::fields::BUILD_GATES.contains(&gate) {
        terms.insert("test_args", field(package, "test_args")?.clone());
    }
    if gate == "L1" {
        terms.insert("l1_include_slow", field(package, "l1_include_slow")?.clone());
    }
    if gate == "L2" {
        // Both: the declaration, and the part of it this environment hosts.
        terms.insert("declared_backends", strings(sorted_strings(package, "l2_backends")?));
        let backends = if cell.contains("backends") { sorted_strings(cell, "backends")? } else { Vec::new() };
        terms.insert("backends", strings(&backends));
    }
    if gate == "check" {
        terms.insert("check_args", field(package, "check_args")?.clone());
    }
    Ok(identity(&canonical(&Json::Object(terms))))
}

/// The domain tag of [`maintenance_contract`]'s document, so no other digest
/// can coincide with a maintenance component's.
pub const MAINTENANCE_COVERAGE_DOMAIN: &str = "coverage-maintenance/v1";

/// What one required cell must prove: its legacy whole-cell digest, or, for
/// a maintenance-bearing cell, its component digests and their aggregate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Contract {
    /// The whole-cell [`coverage_contract`], or
    /// [`component_contract`] of `components`.
    pub contract: String,
    pub components: Option<ComponentDigests>,
}

fn is_maintenance(companion: &Json) -> bool {
    companion.as_object().is_some_and(crate::maintenance::is_maintenance_record)
}

/// `cell` before its maintenance attachments: the same cell without the
/// companion records that carry `maintenance` (and without `companions` when
/// none remains). Its [`coverage_contract`] is the ordinary component's
/// digest, which equals the whole-cell digest a certification wrote before
/// the attachment existed.
pub fn ordinary_cell(cell: &Object) -> Object {
    let mut ordinary = cell.clone();
    let kept: Vec<Json> = cell.array_of("companions").unwrap_or_default().iter().filter(|entry| !is_maintenance(entry)).cloned().collect();
    if kept.is_empty() {
        ordinary.remove("companions");
    } else {
        ordinary.insert("companions", Json::Array(kept));
    }
    ordinary
}

/// Whether `cell` runs ordinary work in full: it is neither companion-only
/// (the governed Cargo gap's cell included) nor narrowed by a test filter.
fn carries_ordinary(cell: &Object) -> bool {
    !cell.get("companions_only").is_some_and(truthy) && !cell.get("test_filter").is_some_and(truthy)
}

/// The maintenance component's digest of `cell`, or `None` when it carries
/// no maintenance attachment.
///
/// SHA-256 of the canonical JSON object
///
/// ```text
/// {"domain": "coverage-maintenance/v1", "package", "environment", "gate",
///  "attachments": [{"name", "recipe", "cases", "environments",
///                   "inputs": {"paths", "identity"}}]}   // sorted by name
/// ```
///
/// `recipe` and `cases` are what the attachment executes; `environments` are
/// the environments its registration names for the gate, so a change of
/// applicability changes the digest; `inputs.identity` is the framed
/// LF-normalized content of exactly the attachment's declared `paths` in
/// `workspace` ([`crate::context::implementation_digest`]), so a changed
/// script, fixture, runner, or registration changes it too.
///
/// # Errors
///
/// A runtime error for an attachment whose registration is unknown or whose
/// declared input is not a readable file, or a `KeyError` for a member read
/// here.
pub fn maintenance_contract(cell: &Object, workspace: &dyn Workspace) -> Result<Option<String>> {
    let gate = str_field(cell, "gate")?;
    let mut attachments: Vec<(String, Json)> = Vec::new();
    for companion in cell.array_of("companions").unwrap_or_default().iter().filter(|entry| is_maintenance(entry)) {
        let companion = companion.as_object().ok_or_else(|| key_error("name"))?;
        let name = str_field(companion, "name")?;
        let attachment = companion.object_of("maintenance").ok_or_else(|| key_error("maintenance"))?;
        let registered = crate::maintenance::suite(name).and_then(|suite| suite.gate(gate)).ok_or_else(|| {
            PlanError::Runtime(format!("maintenance attachment '{name}' names no registered {gate} gate"))
        })?;
        let mut environments: Vec<&str> = registered.environments.to_vec();
        environments.sort_unstable();
        let paths = string_list(attachment, "inputs")?;
        let mut contents = Vec::with_capacity(paths.len());
        for path in &paths {
            let content = workspace.read(path)?.ok_or_else(|| {
                PlanError::Runtime(format!("maintenance attachment '{name}' binds {path}, which is not a readable file"))
            })?;
            contents.push(content);
        }
        let files: Vec<(&str, &[u8])> = paths.iter().map(String::as_str).zip(contents.iter().map(Vec::as_slice)).collect();
        let entry = crate::obj! {
            "name" => name,
            "recipe" => field(companion, "recipe")?.clone(),
            "cases" => strings(sorted_strings(attachment, "cases")?),
            "environments" => strings(&environments),
            "inputs" => crate::obj! {
                "paths" => strings(&paths),
                "identity" => crate::context::implementation_digest(&files),
            },
        };
        attachments.push((name.to_owned(), Json::Object(entry)));
    }
    if attachments.is_empty() {
        return Ok(None);
    }
    attachments.sort_by(|left, right| left.0.cmp(&right.0));
    let document = crate::obj! {
        "domain" => MAINTENANCE_COVERAGE_DOMAIN,
        "package" => field(cell, "package")?.clone(),
        "environment" => field(cell, "environment")?.clone(),
        "gate" => gate,
        "attachments" => Json::Array(attachments.into_iter().map(|(_, entry)| entry).collect()),
    };
    Ok(Some(identity(&canonical(&Json::Object(document)))))
}

/// The component digests `cell` actually runs, or `None` for a cell with no
/// maintenance attachment, whose coverage stays one whole-cell digest.
///
/// `maintenance` is [`maintenance_contract`]; `ordinary` is the
/// [`coverage_contract`] of [`ordinary_cell`], present only when the cell
/// [carries ordinary work in full](carries_ordinary): never for the
/// governed Cargo gap's companion-only cell or a narrowed reader.
///
/// # Errors
///
/// As [`maintenance_contract`] and [`coverage_contract`].
pub fn coverage_components(cell: &Object, package: &Object, workspace: &dyn Workspace) -> Result<Option<ComponentDigests>> {
    let Some(maintenance) = maintenance_contract(cell, workspace)? else {
        return Ok(None);
    };
    let mut components = ComponentDigests::new();
    components.insert(MAINTENANCE_COMPONENT.to_owned(), maintenance);
    if carries_ordinary(cell) {
        components.insert(ORDINARY_COMPONENT.to_owned(), coverage_contract(&ordinary_cell(cell), package)?);
    }
    Ok(Some(components))
}

/// The [`Contract`] of a required (full-scope, pending) cell.
///
/// # Errors
///
/// As [`coverage_components`].
pub fn cell_contract(cell: &Object, package: &Object, workspace: &dyn Workspace) -> Result<Contract> {
    Ok(match coverage_components(cell, package, workspace)? {
        Some(components) => Contract { contract: component_contract(&components), components: Some(components) },
        None => Contract { contract: coverage_contract(cell, package)?, components: None },
    })
}

fn records_by_name(records: &[Object]) -> Result<BTreeMap<&str, &Object>> {
    records.iter().map(|record| Ok((str_field(record, "package")?, record))).collect()
}

/// `{(package, gate): contract}` for every pending cell of `environment`
/// (`required_contracts`).
///
/// # Errors
///
/// As [`cell_contract`], or a `KeyError` for a cell whose package holds no
/// record.
pub fn required_contracts(
    selection: &Selection,
    environment: &str,
    workspace: &dyn Workspace,
) -> Result<BTreeMap<(String, String), Contract>> {
    let records = records_by_name(&selection.package_records)?;
    let mut contracts = BTreeMap::new();
    for cell in &selection.cells {
        if cell.str_of("environment") != Some(environment) || cell.str_of("state") != Some("pending") {
            continue;
        }
        let package = str_field(cell, "package")?;
        let record = records.get(package).ok_or_else(|| key_error(package))?;
        contracts.insert((package.to_owned(), str_field(cell, "gate")?.to_owned()), cell_contract(cell, record, workspace)?);
    }
    Ok(contracts)
}

fn digests_json(components: &ComponentDigests) -> Object {
    let mut map = Object::new();
    for (name, digest) in components {
        map.insert(name, digest.as_str());
    }
    map
}

/// `[{package, gate, contract, components?}]` sorted by `(package, gate)`
/// (`contract_cells`); `components` only on a maintenance-bearing cell.
pub fn contract_cells(contracts: &BTreeMap<(String, String), Contract>) -> Json {
    Json::Array(
        contracts
            .iter()
            .map(|((package, gate), contract)| {
                let mut cell =
                    crate::obj! { "package" => package.as_str(), "gate" => gate.as_str(), "contract" => contract.contract.as_str() };
                if let Some(components) = &contract.components {
                    cell.insert("components", digests_json(components));
                }
                Json::Object(cell)
            })
            .collect(),
    )
}

/// `need`, a required cell, reduced to the components in `parts`: itself
/// when `parts` names them all; the [`ordinary_cell`] for the ordinary
/// component alone; or a companion-only cell carrying only its maintenance
/// attachments, with no target kinds, build, profile, or filter.
fn component_cell(need: &Object, components: &ComponentDigests, parts: &BTreeSet<String>) -> Result<Object> {
    if components.keys().all(|name| parts.contains(name)) {
        return Ok(need.clone());
    }
    if parts.contains(ORDINARY_COMPONENT) {
        let mut cell = ordinary_cell(need);
        // Generation 10 holds an L1 cell carrying companions back from reuse;
        // one left without any is reusable as its ordinary cell always was.
        if str_field(&cell, "gate")? == "L1" && !cell.contains("companions") && cell.contains("reusable") {
            let reusable = !never_reusable(&cell)?;
            cell.insert("reusable", reusable);
        }
        return Ok(cell);
    }
    let mut cell = need.clone();
    let maintenance: Vec<Json> = need.array_of("companions").unwrap_or_default().iter().filter(|entry| is_maintenance(entry)).cloned().collect();
    cell.insert("companions", Json::Array(maintenance));
    cell.insert("companions_only", true);
    cell.insert("target_kinds", Json::Array(Vec::new()));
    cell.insert("compile_coverage_from", "");
    if cell.contains("reusable") {
        cell.insert("reusable", false);
    }
    for name in ["profile", "requires_node", "test_filter", "filter_kind", "selectors", "build", "backends", "dependents"] {
        cell.remove(name);
    }
    Ok(cell)
}

fn named(parts: &BTreeSet<String>) -> String {
    parts.iter().map(String::as_str).collect::<Vec<_>>().join(" and ")
}

/// Fills each coverage anchor row's `component_coverage` from the final
/// selection: for every required cell with `components`, the components the
/// planned cell of that key actually runs (`selected`, under their actual
/// digests, restricted to the required component names) and the components
/// [`apply_policy_delta`] found proven by the anchor that the cell does not
/// run (`inherited`). A row with no component-bearing cell gets no member.
///
/// # Errors
///
/// As [`coverage_components`], or a runtime error for a malformed row.
pub fn component_coverage(coverage_anchors: &mut [Object], selection: &Selection, workspace: &dyn Workspace) -> Result<()> {
    let records = records_by_name(&selection.package_records)?;
    for row in coverage_anchors {
        let environment = str_field(row, "environment")?.to_owned();
        let mut earlier: BTreeMap<(String, String), ComponentDigests> = BTreeMap::new();
        for entry in row.array_of("component_coverage").unwrap_or_default() {
            let entry = entry.as_object().ok_or_else(|| PlanError::runtime("a component_coverage entry is not an object"))?;
            let key = (str_field(entry, "package")?.to_owned(), str_field(entry, "gate")?.to_owned());
            let inherited = digest_map("component_coverage inherited", entry.get("inherited"), false).map_err(PlanError::Runtime)?;
            earlier.insert(key, inherited);
        }
        let mut entries = Vec::new();
        for required in field(row, "required_cells")?.as_array().unwrap_or_default() {
            let required = required.as_object().ok_or_else(|| key_error("package"))?;
            if !required.contains("components") {
                continue;
            }
            let components = digest_map("required_cells components", required.get("components"), true).map_err(PlanError::Runtime)?;
            let (package, gate) = (str_field(required, "package")?, str_field(required, "gate")?);
            let planned = selection.cells.iter().find(|cell| {
                cell.str_of("package") == Some(package)
                    && cell.str_of("environment") == Some(environment.as_str())
                    && cell.str_of("gate") == Some(gate)
            });
            let mut selected = ComponentDigests::new();
            if let Some(cell) = planned {
                let record = records.get(package).ok_or_else(|| key_error(package))?;
                selected = coverage_components(cell, record, workspace)?.unwrap_or_default();
                selected.retain(|name, _| components.contains_key(name));
            }
            let mut inherited = earlier.remove(&(package.to_owned(), gate.to_owned())).unwrap_or_default();
            inherited.retain(|name, digest| !selected.contains_key(name) && components.get(name) == Some(digest));
            entries.push(Json::Object(crate::obj! {
                "package" => package,
                "gate" => gate,
                "selected" => digests_json(&selected),
                "inherited" => digests_json(&inherited),
            }));
        }
        if entries.is_empty() {
            row.remove("component_coverage");
        } else {
            row.insert("component_coverage", Json::Array(entries));
        }
    }
    Ok(())
}

/// `{cells, packages, builds}`: the plan the would-be inherited `cells` form
/// if selected (`inherited_candidates`). The cells are copies, so the build
/// references derivation attaches stay on the projection.
///
/// # Errors
///
/// As [`derive_build_records`].
pub fn inherited_candidates(
    cells: &[Object],
    package_records: &[Object],
    environments: &[Object],
    workspace: &dyn Workspace,
    head: &str,
) -> Result<Object> {
    let mut candidates = cells.to_vec();
    let builds = derive_build_records(&mut candidates, package_records, environments, workspace, head)?;
    Ok(crate::obj! {
        "cells" => objects(candidates),
        "packages" => objects(package_records.iter().cloned()),
        "builds" => objects(builds),
    })
}

/// `projection` narrowed to the `(package, gate)` keys finally inherited
/// (`inherited_probe`): the package and build records those cells
/// reference, each kept build's `consumers` listing only kept cells, sorted.
///
/// # Errors
///
/// A runtime error when the projection lacks a member read here.
pub fn inherited_probe(projection: &Object, inherited: &BTreeSet<(String, String)>) -> Result<Object> {
    let list = |key: &str| -> Result<Vec<Object>> {
        field(projection, key)?
            .as_array()
            .ok_or_else(|| PlanError::runtime(format!("the probe's '{key}' is not a list")))?
            .iter()
            .map(|item| item.as_object().cloned().ok_or_else(|| PlanError::runtime(format!("an entry of '{key}' is not an object"))))
            .collect()
    };
    let mut cells = Vec::new();
    for cell in list("cells")? {
        let key = (str_field(&cell, "package")?.to_owned(), str_field(&cell, "gate")?.to_owned());
        if inherited.contains(&key) {
            cells.push(cell);
        }
    }
    let named: BTreeSet<&str> = cells.iter().filter_map(|cell| cell.str_of("package")).collect();
    let mut builds = Vec::new();
    for mut record in list("builds")? {
        let key = field(&record, "key")?.clone();
        let consumers: BTreeSet<(String, String)> = cells
            .iter()
            .filter(|cell| cell.get("build") == Some(&key))
            .map(|cell| Ok((str_field(cell, "environment")?.to_owned(), str_field(cell, "gate")?.to_owned())))
            .collect::<Result<_>>()?;
        if consumers.is_empty() {
            continue;
        }
        let consumers: Vec<Json> = consumers
            .into_iter()
            .map(|(environment, gate)| Json::Object(crate::obj! { "environment" => environment, "gate" => gate }))
            .collect();
        record.insert("consumers", consumers);
        builds.push(record);
    }
    let packages: Vec<Object> =
        list("packages")?.into_iter().filter(|record| record.str_of("package").is_some_and(|name| named.contains(name))).collect();
    Ok(crate::obj! {
        "packages" => objects(packages),
        "cells" => objects(cells),
        "builds" => objects(builds),
    })
}

/// The would-be inherited `cells` that published evidence requires to
/// execute (`inherited_blockers`), asked over `plan`, their
/// [`inherited_candidates`] projection, so a result qualifies for an
/// inherited cell exactly as for a selected one.
///
/// The [`evidence_authority`] picks the reader: `r2` takes the `blocked`
/// projection of `evidence-client verify` ([`client_blockers`]); under
/// `paused`, or when the client cannot answer, every cell is blocked: an
/// unreadable authority adds work and never removes it.
///
/// Departure: under `notes` the reference reads Git notes in-process
/// (`local_evidence.blocking_evidence`). That reader is retired with the
/// notes authority, so `notes` blocks every cell as `paused` does, which is
/// the conservative direction.
///
/// # Errors
///
/// A runtime error when the authority cannot be decided because the
/// workspace or a tool failed outright.
pub fn inherited_blockers(
    cells: &[Object],
    head: &str,
    workspace: &dyn Workspace,
    tools: &dyn Tools,
    plan: &Object,
    diagnostics: &mut Vec<String>,
) -> Result<Blocked> {
    if cells.is_empty() {
        return Ok(Blocked::new());
    }
    let authority = evidence_authority(workspace, tools)?;
    let mut why = "nothing readable: the evidence authority is paused, so the inherited cell runs".to_owned();
    if authority == "notes" {
        why = "nothing readable: the notes evidence reader is retired, so the inherited cell runs".to_owned();
    }
    if authority == "r2" {
        match client_blockers(plan, head, workspace, tools)? {
            Ok(blocked) => return Ok(blocked),
            Err(problem) => {
                diagnostics.push(format!("affected_scope: inherited coverage is not confirmed: {problem}"));
                why = format!("nothing readable: evidence-client could not verify it ({problem})");
            }
        }
    }
    let mut blocked = Blocked::new();
    for cell in field(plan, "cells")?.as_array().unwrap_or_default() {
        let cell = cell.as_object().ok_or_else(|| PlanError::runtime("a candidate cell is not an object"))?;
        blocked.insert(crate::selection::cells::cell_key(cell)?, why.clone());
    }
    Ok(blocked)
}

/// `notes`, `paused`, or `r2` (`evidence_authority`): the
/// `BISCUIT_CI_EVIDENCE_AUTHORITY` variable when it names one, otherwise
/// `evidence-client operator cutover` as `evidence_client.read_authority`
/// reads it, `paused` whenever that reading is unusable.
///
/// The fallback runs the client through [`Tools::run`] rather than
/// `evidence_client::activation` in-process: the reference asks the same
/// pinned binary the scope job verified, and the activation decision combines
/// the authority with a pin this planner never reads.
///
/// # Errors
///
/// A runtime error when the workspace cannot be asked whether the client is
/// pinned.
pub fn evidence_authority(workspace: &dyn Workspace, tools: &dyn Tools) -> Result<String> {
    if let Some(admitted) = tools.env("BISCUIT_CI_EVIDENCE_AUTHORITY")
        && AUTHORITIES.contains(&admitted.as_str())
    {
        return Ok(admitted);
    }
    Ok(read_authority(workspace, tools)?.0)
}

/// `evidence_client.read_authority`: the authority sampled at canonical
/// main and its provenance.
fn read_authority(workspace: &dyn Workspace, tools: &dyn Tools) -> Result<(String, String)> {
    let paused = |why: &str| Ok(("paused".to_owned(), why.to_owned()));
    let document = match run_client(&["operator", "cutover", "--output", "json"], workspace, tools)? {
        Ok(document) => document,
        Err(problem) => return Ok(("paused".to_owned(), problem)),
    };
    let Some(reading) = document.as_object().filter(|reading| reading.str_of("kind") == Some("cutover_reading")) else {
        return paused("evidence-client operator cutover printed no cutover_reading document");
    };
    let integer = |name: &str| match reading.get(name) {
        Some(Json::Number(number)) if number.is_integer() => number.as_u64(),
        _ => None,
    };
    if integer("schema_version") != Some(1) {
        return paused("evidence-client operator cutover returned an incompatible reading");
    }
    if integer("repository_id") != Some(REPOSITORY_ID) {
        return paused("evidence-client operator cutover returned a reading for another repository");
    }
    let Some(authority) = reading.str_of("authority").filter(|name| AUTHORITIES.contains(name)) else {
        return Ok((
            "paused".to_owned(),
            format!(
                "evidence-client operator cutover named an unknown authority {}",
                crate::selection::readers::repr(reading.get("authority"))
            ),
        ));
    };
    let Some(reason) = reading.str_of("reason").filter(|reason| !reason.is_empty()) else {
        return paused("evidence-client operator cutover did not report a reason");
    };
    match reading.str_of("source") {
        Some(source @ ("canonical_main" | "local_cache")) => {
            let commit = reading.str_of("commit").filter(|commit| {
                commit.len() == 40 && commit.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
            });
            match commit {
                Some(commit) => Ok((authority.to_owned(), format!("{source} at {commit}: {reason}"))),
                None => paused("evidence-client operator cutover did not identify a full main commit"),
            }
        }
        Some("unavailable") if authority == "paused" => Ok((authority.to_owned(), reason.to_owned())),
        _ => paused("evidence-client operator cutover returned inconsistent authority provenance"),
    }
}

/// `evidence_client.command` and `run`: the client's single JSON answer to
/// `args`, or the `EvidenceClientError` text. The outer `Err` is a workspace
/// failure deciding the command.
fn run_client(args: &[&str], workspace: &dyn Workspace, tools: &dyn Tools) -> Result<std::result::Result<Json, String>> {
    let root = workspace.root();
    let (program, mut argv) = match tools.env("BISCUIT_EVIDENCE_CLIENT").filter(|binary| !binary.is_empty()) {
        Some(binary) => (binary, Vec::new()),
        None => {
            if workspace.kind(".github/ci/evidence-client-pin.json")? != EntryKind::Missing {
                return Ok(Err(
                    "the evidence client is pinned; set BISCUIT_EVIDENCE_CLIENT to the verified installation".to_owned()
                ));
            }
            let manifest = root.join("Cargo.toml").to_string_lossy().into_owned();
            let prefix = ["run", "--quiet", "--manifest-path", &manifest, "-p", "evidence-client-cli", "--"];
            ("cargo".to_owned(), prefix.iter().map(|part| (*part).to_owned()).collect())
        }
    };
    argv.extend(args.iter().map(|part| (*part).to_owned()));
    let command = args.first().copied().unwrap_or_default();
    let output = match tools.run(root, &program, &argv) {
        Ok(output) => output,
        Err(error) => return Ok(Err(format!("evidence-client could not be started ({program}): {error}"))),
    };
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_owned();
    let message = if stderr.is_empty() { "no message".to_owned() } else { stderr };
    if !(0..8).contains(&output.status) {
        return Ok(Err(format!(
            "evidence-client {command} exited {}, which is no documented exit code: {message}",
            output.status
        )));
    }
    if output.status != 0 {
        return Ok(Err(format!("evidence-client {command} exited {}: {message}", output.status)));
    }
    Ok(evidence_client::canonical::load_strict(&output.stdout, evidence_client::plan_contract::PLAN_SIZE_LIMIT)
        .map_err(|problem| format!("evidence-client {command} printed no single JSON value: {}", problem.message)))
}

/// `client_blockers`: `Ok(blocked)` from `evidence-client verify` over
/// `plan` (written to a temporary file, as the reference writes it), keeping
/// only `plan`'s own cells; `Err(why)` when the client failed or broke
/// protocol. The argument vector is `evidence_client.verify`'s:
/// `verify --plan FILE --base <null> --head HEAD --repo ROOT --output json`.
///
/// # Errors
///
/// A runtime error when the temporary plan cannot be written.
pub fn client_blockers(
    plan: &Object,
    head: &str,
    workspace: &dyn Workspace,
    tools: &dyn Tools,
) -> Result<std::result::Result<Blocked, String>> {
    let mut wanted = BTreeSet::new();
    for cell in field(plan, "cells")?.as_array().unwrap_or_default() {
        if let Some(cell) = cell.as_object() {
            wanted.insert(crate::selection::cells::cell_key(cell)?);
        }
    }
    let scratch = tempfile::Builder::new()
        .prefix("inherited-plan-")
        .tempdir()
        .map_err(|error| PlanError::Runtime(format!("cannot create the inherited plan: {error}")))?;
    let path = scratch.path().join("plan.json");
    std::fs::write(&path, canonical(&Json::Object(plan.clone())))
        .map_err(|error| PlanError::Runtime(format!("cannot write the inherited plan: {error}")))?;
    let resolved = |path: &Path| std::fs::canonicalize(path).unwrap_or_else(|_| path.to_owned()).to_string_lossy().into_owned();
    let (plan_path, repo) = (resolved(&path), resolved(workspace.root()));
    let args = ["verify", "--plan", &plan_path, "--base", crate::NULL_OID, "--head", head, "--repo", &repo, "--output", "json"];
    let document = match run_client(&args, workspace, tools)? {
        Ok(document) => document,
        Err(problem) => return Ok(Err(problem)),
    };
    Ok(decision_blocked(&document).map(|blocked| blocked.into_iter().filter(|(key, _)| wanted.contains(key)).collect()))
}

/// `verify`'s projection of a `decision` document to its `blocked` cells,
/// after checking `accepted` and `rejections` as it does.
fn decision_blocked(document: &Json) -> std::result::Result<Blocked, String> {
    let Some(decision) = document.as_object().filter(|decision| decision.str_of("kind") == Some("decision")) else {
        return Err("evidence-client verify printed no decision document".to_owned());
    };
    let cells = |what: &str, fields: &[&str]| -> std::result::Result<Vec<Object>, String> {
        let refused = || format!("the decision's `{what}` is not a list of cells naming {}", fields.join(", "));
        let items = decision.array_of(what).ok_or_else(refused)?;
        items
            .iter()
            .map(|item| {
                item.as_object()
                    .filter(|cell| fields.iter().all(|name| cell.str_of(name).is_some()))
                    .cloned()
                    .ok_or_else(refused)
            })
            .collect()
    };
    cells("accepted", &["package", "environment", "gate"])?;
    let rejections_ok = decision.array_of("rejections").is_some_and(|items| items.iter().all(|item| item.as_str().is_some()));
    if !rejections_ok {
        return Err("the decision's `rejections` is not a list of strings".to_owned());
    }
    let mut blocked = Blocked::new();
    for cell in cells("blocked", &["package", "environment", "gate", "reason"])? {
        let part = |name: &str| cell.str_of(name).unwrap_or_default().to_owned();
        blocked.insert((part("package"), part("environment"), part("gate")), part("reason"));
    }
    Ok(blocked)
}

/// Adds what current policy requires beyond the diff, and records each
/// anchor (`apply_policy_delta`).
///
/// `required` is a full-scope selection of the group's environments
/// evaluated now. A pending cell there is inherited only when the anchor's
/// certification covered it under the same [`Contract`]; otherwise it is
/// selected (a legacy anchor, `covered_cells: null`, proves nothing).
/// A covered cell is still not inherited when `blockers` reports evidence
/// requiring it to execute: it is selected and listed in `reopened_cells`.
/// The row keeps the candidate projection narrowed to its final inherited
/// cells as `inherited_probe`. Every record's gates are then recomputed from
/// the selection's cells and the records sorted by package.
///
/// A maintenance-bearing cell is decided by component. A component is
/// proven by the anchor when its covered entry records the same digest, or,
/// for a legacy whole-cell entry, when that digest is today's ordinary one
/// ([`proven_components`]). A component the diff selected keeps the diff's
/// cell and runs (or reuses) under the ordinary rules even when proven. What
/// neither carries is scheduled: a focused cell for the missing component
/// when the rest is proven, the whole required cell otherwise, and a
/// selected cell missing a component is widened to run it as anchor policy
/// debt (an uncovered ordinary component runs the full gate). The proven
/// components such a cell does not run are recorded for
/// [`component_coverage`], and are reopened, like a whole cell, when
/// evidence blocks them.
///
/// # Errors
///
/// A `KeyError` for a member read here, as [`required_contracts`], or what
/// `blockers` returns.
pub fn apply_policy_delta(
    selection: &mut Selection,
    chosen: &Selection,
    required: &Selection,
    group: &Group,
    coverage_anchors: &mut Vec<Object>,
    blockers: &mut Blockers<'_>,
    workspace: &dyn Workspace,
) -> Result<()> {
    type Key = (String, String);
    let full_records = records_by_name(&required.package_records)?;
    let chosen_records = records_by_name(&chosen.package_records)?;
    for name in &group.environments {
        let entry = group.anchors.object_of(name).ok_or_else(|| key_error(name))?;
        let mut need: BTreeMap<Key, &Object> = BTreeMap::new();
        for cell in &required.cells {
            if cell.str_of("environment") == Some(name) && cell.str_of("state") == Some("pending") {
                need.insert((str_field(cell, "package")?.to_owned(), str_field(cell, "gate")?.to_owned()), cell);
            }
        }
        let contracts = required_contracts(required, name, workspace)?;
        let mut selected: BTreeMap<Key, &Object> = BTreeMap::new();
        for cell in &chosen.cells {
            if cell.str_of("environment") == Some(name) {
                selected.insert((str_field(cell, "package")?.to_owned(), str_field(cell, "gate")?.to_owned()), cell);
            }
        }
        let covered = field(entry, "covered_cells")?.as_array();
        let mut held: BTreeMap<Key, (&str, Option<ComponentDigests>)> = BTreeMap::new();
        for cell in covered.unwrap_or_default() {
            let cell = cell.as_object().ok_or_else(|| key_error("package"))?;
            let contract = field(cell, "contract")?.as_str().unwrap_or_default();
            let components = match cell.get("components") {
                None => None,
                Some(value) => Some(digest_map("covered_cells components", Some(value), true).map_err(PlanError::Runtime)?),
            };
            held.insert((str_field(cell, "package")?.to_owned(), str_field(cell, "gate")?.to_owned()), (contract, components));
        }

        let mut proven: BTreeSet<Key> = BTreeSet::new();
        // Component-bearing keys: the proven components the plan's cell will
        // not run, and the components to schedule (in a new or widened cell).
        let mut anchored: BTreeMap<Key, ComponentDigests> = BTreeMap::new();
        let mut schedule: BTreeMap<Key, BTreeSet<String>> = BTreeMap::new();
        for (key, contract) in &contracts {
            let Some(components) = &contract.components else {
                if held.get(key).map(|(digest, _)| *digest) == Some(contract.contract.as_str()) {
                    proven.insert(key.clone());
                }
                continue;
            };
            let by_anchor = held
                .get(key)
                .map(|(digest, map)| proven_components(digest, map.as_ref(), components))
                .unwrap_or_default();
            let carried = match selected.get(key) {
                Some(cell) => {
                    let record = chosen_records.get(key.0.as_str()).or_else(|| full_records.get(key.0.as_str()));
                    let record = record.ok_or_else(|| key_error(&key.0))?;
                    coverage_components(cell, record, workspace)?.unwrap_or_default()
                }
                None => ComponentDigests::new(),
            };
            let satisfied: BTreeSet<String> =
                components.iter().filter(|(part, digest)| carried.get(*part) == Some(*digest)).map(|(part, _)| part.clone()).collect();
            let inherited: ComponentDigests = components
                .iter()
                .filter(|(part, _)| by_anchor.contains(*part) && !carried.contains_key(*part))
                .map(|(part, digest)| (part.clone(), digest.clone()))
                .collect();
            let missing: BTreeSet<String> = components
                .keys()
                .filter(|part| !satisfied.contains(*part) && !inherited.contains_key(*part))
                .cloned()
                .collect();
            if missing.is_empty() && !selected.contains_key(key) {
                proven.insert(key.clone());
            } else if !missing.is_empty() {
                let mut parts: BTreeSet<String> = components.keys().filter(|part| !inherited.contains_key(*part)).cloned().collect();
                parts.extend(carried.keys().filter(|part| components.contains_key(*part)).cloned());
                schedule.insert(key.clone(), parts);
            }
            if !inherited.is_empty() {
                anchored.insert(key.clone(), inherited);
            }
        }
        // Whole cells: selected nowhere and not proven. A component-bearing
        // key with nothing proven is one too.
        let delta: Vec<Key> = need
            .keys()
            .filter(|key| !proven.contains(*key) && !selected.contains_key(*key) && !anchored.contains_key(*key))
            .cloned()
            .collect();
        // Would-be inherited cells, whole or by component, asked about evidence.
        let candidates: Vec<Key> = proven.iter().filter(|key| !selected.contains_key(*key)).cloned().collect();
        let mut candidate_cells: Vec<Object> = candidates.iter().map(|key| need[key].clone()).collect();
        for (key, parts) in &anchored {
            if candidates.contains(key) {
                continue;
            }
            let components = contracts[key].components.as_ref().ok_or_else(|| key_error("components"))?;
            candidate_cells.push(component_cell(need[key], components, &parts.keys().cloned().collect())?);
        }
        let candidate_packages: BTreeSet<&str> = candidate_cells.iter().filter_map(|cell| cell.str_of("package")).collect();
        let candidate_records: Vec<Object> = candidate_packages
            .iter()
            .map(|package| full_records.get(package).map(|record| (*record).clone()).ok_or_else(|| key_error(package)))
            .collect::<Result<_>>()?;
        let (blocked, projection) = blockers(&candidate_cells, &candidate_records)?;
        let is_blocked = |(package, gate): &Key| blocked.contains_key(&(package.clone(), name.clone(), gate.clone()));
        let mut reopened: Vec<Key> = candidates.iter().filter(|key| is_blocked(key)).cloned().collect();
        let inherited: Vec<Key> = candidates.iter().filter(|key| !reopened.contains(key)).cloned().collect();
        let partly_reopened: Vec<Key> =
            anchored.keys().filter(|key| !candidates.contains(*key) && is_blocked(key)).cloned().collect();
        for key in &partly_reopened {
            anchored.remove(key);
            reopened.push(key.clone());
        }
        reopened.sort();
        for key in &inherited {
            if let Some(components) = &contracts[key].components {
                anchored.insert(key.clone(), components.clone());
            }
        }

        let add = |selection: &mut Selection, key: &Key, cell: Object, reason: String| -> Result<()> {
            let mut cell = cell;
            cell.insert("selection_reason", reason.as_str());
            match selection.cells.iter_mut().find(|existing| {
                existing.str_of("package") == Some(key.0.as_str())
                    && existing.str_of("environment") == Some(name.as_str())
                    && existing.str_of("gate") == Some(key.1.as_str())
            }) {
                Some(existing) => *existing = cell,
                None => selection.cells.push(cell),
            }
            let package = key.0.as_str();
            if !selection.package_records.iter().any(|record| record.str_of("package") == Some(package)) {
                let mut record = (*full_records.get(package).ok_or_else(|| key_error(package))?).clone();
                record.insert("selection_reason", reason);
                selection.package_records.push(record);
            }
            Ok(())
        };
        let earlier = |key: &Key| selected.get(key).and_then(|cell| cell.str_of("selection_reason")).map(str::to_owned);
        for key @ (package, gate) in &reopened {
            let why = &blocked[&(package.clone(), name.clone(), gate.clone())];
            let mut reason = format!("the anchor's certification covers {gate} on {name}, but published evidence shows {why}");
            if let Some(earlier) = earlier(key) {
                reason = format!("{earlier}; {reason}");
            }
            add(selection, key, need[key].clone(), reason)?;
        }
        for key @ (package, gate) in &delta {
            let reason = if covered.is_none() {
                format!(
                    "current policy requires {gate} on {name}; the legacy anchor recorded no coverage contract that \
                     could prove it"
                )
            } else if held.contains_key(&(package.clone(), gate.clone())) {
                format!("current policy changed what {gate} on {name} must prove since the anchor's certification")
            } else {
                format!("current policy requires {gate} on {name}, which the anchor's certification does not cover")
            };
            add(selection, key, need[key].clone(), reason)?;
        }
        let mut debt: Vec<Key> = Vec::new();
        for (key @ (_, gate), parts) in &schedule {
            if reopened.contains(key) || delta.contains(key) {
                continue;
            }
            let components = contracts[key].components.as_ref().ok_or_else(|| key_error("components"))?;
            let inherited: BTreeSet<String> = anchored.get(key).map(|parts| parts.keys().cloned().collect()).unwrap_or_default();
            let missing: BTreeSet<String> = parts.iter().filter(|part| !inherited.contains(*part)).cloned().collect();
            let reason = match earlier(key) {
                Some(earlier) => format!(
                    "{earlier}; the anchor's certification does not cover its {} component, so {gate} on {name} \
                     also runs it as anchor policy debt",
                    named(&missing)
                ),
                None => format!(
                    "current policy requires the {} component of {gate} on {name}, which the anchor's \
                     certification does not cover; its {} component is inherited",
                    named(&missing),
                    named(&inherited)
                ),
            };
            add(selection, key, component_cell(need[key], components, parts)?, reason)?;
            debt.push(key.clone());
        }
        let mut policy_delta: Vec<Key> = delta.iter().chain(&debt).cloned().collect();
        policy_delta.sort();
        let pairs = |keys: &[Key]| Json::Array(keys.iter().map(|(package, gate)| package_gate(package, gate)).collect());
        let mut row = anchor_row(entry)?;
        row.insert("policy_delta", pairs(&policy_delta));
        row.insert("inherited_cells", pairs(&inherited));
        row.insert("reopened_cells", pairs(&reopened));
        row.insert("required_cells", contract_cells(&contracts));
        row.insert("inherited_probe", inherited_probe(&projection, &inherited.iter().cloned().collect())?);
        if !anchored.is_empty() {
            // Provisional: `component_coverage` fills `selected` from the
            // final selection.
            let entries: Vec<Json> = anchored
                .iter()
                .map(|((package, gate), parts)| {
                    Json::Object(crate::obj! {
                        "package" => package.as_str(),
                        "gate" => gate.as_str(),
                        "selected" => Object::new(),
                        "inherited" => digests_json(parts),
                    })
                })
                .collect();
            row.insert("component_coverage", Json::Array(entries));
        }
        coverage_anchors.push(row);
    }
    let mut owned: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for cell in &selection.cells {
        owned.entry(str_field(cell, "package")?.to_owned()).or_default().insert(str_field(cell, "gate")?.to_owned());
    }
    for record in &mut selection.package_records {
        let gates = owned.get(str_field(record, "package")?).cloned().unwrap_or_default();
        let gates: Vec<&str> = SCHEMA_GATES.iter().copied().filter(|gate| gates.contains(*gate)).collect();
        record.insert("gates", strings(&gates));
    }
    selection.package_records.sort_by(|left, right| left.str_of("package").cmp(&right.str_of("package")));
    Ok(())
}

/// Makes a selected package neither a reported nor a compiled dependent, in
/// place (`reconcile_selected_dependents`).
///
/// Invariant (the validator refuses its breach): a package named in
/// `reverse_ids` or in a record's `dependent_seam` holds no package record.
/// Merging anchor groups, and the records [`apply_policy_delta`] adds, can
/// select a package after another group attributed it, so this runs once on
/// the final selection. Where a check cell compiled a held package as a
/// dependent, that consumer compile moves to the package's own lint cell on
/// the check's environment (an existing lint cell already does; a guard-only
/// cell is turned into one; otherwise its ordinary lint cell is added). A
/// check left with no dependents is dropped when it existed for them alone.
///
/// `environments` are the scheduled environments by name. Returns the keys
/// of the cells it added, which the caller projects.
///
/// # Errors
///
/// A `KeyError` for a member read here, or the reference's runtime error for
/// a dependent compiled on an environment that hosts no lint gate.
pub fn reconcile_selected_dependents(
    selection: &mut Selection,
    environments: &BTreeMap<String, Object>,
    members: &Members<'_>,
    generation: u32,
) -> Result<Vec<CellKey>> {
    let held: BTreeSet<String> =
        selection.package_records.iter().map(|record| str_field(record, "package").map(str::to_owned)).collect::<Result<_>>()?;
    let mut reverse = BTreeSet::new();
    for id in &selection.reverse_ids {
        if !held.contains(members.name_of(id)?) {
            reverse.insert(id.clone());
        }
    }
    selection.reverse_ids = reverse;
    let mut compiled_against: BTreeMap<(String, String), BTreeSet<String>> = BTreeMap::new();
    let mut touched: BTreeSet<String> = BTreeSet::new();
    let holds_any = |names: &[String]| names.iter().any(|name| held.contains(name));
    for index in 0..selection.package_records.len() {
        let owner = str_field(&selection.package_records[index], "package")?.to_owned();
        let seam = selection.package_records[index].object_of("dependent_seam").cloned();
        // The check cell is read on its own: the merged record kept the first
        // group's seam, which another group's check cell need not match.
        let mut checks = Vec::new();
        for (position, cell) in selection.cells.iter().enumerate() {
            if cell.str_of("package") == Some(owner.as_str())
                && cell.str_of("gate") == Some("check")
                && cell.contains("dependents")
                && holds_any(&string_list(cell, "dependents")?)
            {
                checks.push(position);
            }
        }
        let seam_holds = match &seam {
            Some(seam) => holds_any(&string_list(seam, "dependents")?),
            None => false,
        };
        if checks.is_empty() && !seam_holds {
            continue;
        }
        let mut dropped = Vec::new();
        for position in checks {
            let check = &mut selection.cells[position];
            let dependents = string_list(check, "dependents")?;
            let kept: Vec<String> = dependents.iter().filter(|name| !held.contains(*name)).cloned().collect();
            let environment = str_field(check, "environment")?.to_owned();
            for name in dependents.iter().filter(|name| held.contains(*name)) {
                compiled_against.entry((name.clone(), environment.clone())).or_default().insert(owner.clone());
            }
            let replacement =
                if kept.is_empty() { String::new() } else { format!("; {}", dependent_seam_reason(&owner, &kept)) };
            let reason = str_field(check, "selection_reason")?
                .replace(&format!("; {}", dependent_seam_reason(&owner, &dependents)), &replacement);
            check.insert("selection_reason", reason);
            if !kept.is_empty() {
                check.insert("dependents", strings(&kept));
                continue;
            }
            check.remove("dependents");
            touched.insert(owner.clone());
            if string_list(check, "target_kinds")?.is_empty() {
                dropped.push(position);
            } else {
                // A generation-10 cell was projected while it was never
                // reusable. It stays executing rather than being projected
                // again: that adds a run and loses no coverage.
                let reusable = !never_reusable(check)?;
                check.insert("reusable", reusable);
            }
        }
        for position in dropped.into_iter().rev() {
            selection.cells.remove(position);
        }
        let Some(seam) = seam else { continue };
        let remaining: Vec<String> = string_list(&seam, "dependents")?.into_iter().filter(|name| !held.contains(name)).collect();
        let record = &mut selection.package_records[index];
        match dependent_seam(&remaining, members)? {
            None => {
                record.remove("dependent_seam");
            }
            Some(mut seam) => {
                seam.insert("native", strings(seam_native(&remaining, members)?));
                record.insert("dependent_seam", seam);
            }
        }
    }

    let mut added = Vec::new();
    for ((name, environment), owners) in &compiled_against {
        let owners: Vec<String> = owners.iter().cloned().collect();
        let record_index = selection
            .package_records
            .iter()
            .position(|record| record.str_of("package") == Some(name.as_str()))
            .ok_or_else(|| key_error(name))?;
        let kinds = declared_target_kinds(members.by_name(name)?)?;
        let lint = selection.cells.iter().position(|cell| {
            cell.str_of("package") == Some(name.as_str())
                && cell.str_of("environment") == Some(environment.as_str())
                && cell.str_of("gate") == Some("lint")
        });
        match lint {
            Some(position) if selection.cells[position].get("companions_only").is_some_and(truthy) => {
                let record = &mut selection.package_records[record_index];
                let carries_guard = selection.cells[position]
                    .array_of("companions")
                    .unwrap_or_default()
                    .iter()
                    .any(|companion| companion.as_object().and_then(|entry| entry.str_of("name")) == Some(ARCHIVE_GUARD_SUITE));
                let earlier = str_field(&selection.cells[position], "selection_reason")?.to_owned();
                compile_guard_owner(record, &mut selection.cells[position], &kinds)?;
                let reason = if carries_guard {
                    let guard_reason = selection.guard_reason.as_deref().unwrap_or("None");
                    archive_guard_lint_reason(guard_reason, name, &owners)
                } else {
                    // A maintenance-only lint cell: Clippy joins its checks.
                    format!(
                        "{earlier}; this lint cell also runs Clippy over {name}'s targets, which compiles it against {} \
                         as an unchanged direct dependent",
                        owners.join(", ")
                    )
                };
                selection.cells[position].insert("selection_reason", reason.as_str());
                record.insert("selection_reason", reason);
            }
            Some(_) => {}
            None => {
                // The dependent's ordinary lint gate, companions included;
                // with no tier and no seam of its own `package_cells` makes no
                // other cell that matters here.
                let mut lint_policy = members.policy_of(name)?.clone();
                lint_policy.insert("tiers", Json::Array(Vec::new()));
                let host = environments.get(environment).ok_or_else(|| key_error(environment))?;
                let area = str_field(&selection.package_records[record_index], "area")?.to_owned();
                let owned: Vec<Object> = package_cells(
                    &lint_policy,
                    &area,
                    &kinds,
                    std::slice::from_ref(host),
                    &Overlay::default(),
                    &[],
                    generation,
                )?
                .into_iter()
                .filter(|cell| cell.str_of("gate") == Some("lint"))
                .collect();
                if owned.is_empty() {
                    return Err(PlanError::Runtime(format!(
                        "{name} was compiled as a dependent on {environment}, which hosts no lint gate"
                    )));
                }
                for mut cell in owned {
                    cell.insert(
                        "selection_reason",
                        format!(
                            "lint gate for {name}, hosted on {environment}; Clippy over its targets compiles it \
                             against {} as an unchanged direct dependent, because another selection holds a record \
                             for {name}",
                            owners.join(", ")
                        ),
                    );
                    added.push(crate::selection::cells::cell_key(&cell)?);
                    selection.cells.push(cell);
                }
                touched.insert(name.clone());
            }
        }
    }
    let mut owned_gates: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for cell in &selection.cells {
        owned_gates.entry(str_field(cell, "package")?.to_owned()).or_default().insert(str_field(cell, "gate")?.to_owned());
    }
    for record in &mut selection.package_records {
        let package = str_field(record, "package")?.to_owned();
        if !touched.contains(&package) {
            continue;
        }
        let gates = owned_gates.get(&package).cloned().unwrap_or_default();
        let gates: Vec<&str> = SCHEMA_GATES.iter().copied().filter(|gate| gates.contains(*gate)).collect();
        record.insert("gates", strings(&gates));
    }
    Ok(added)
}

/// An anchor input `entry` as a plan's coverage anchor row begins
/// (`anchor_row`): without `covered_cells`, its source carrying both
/// [`ANCHOR_SOURCE_DIGESTS`], null when the input supplied none.
///
/// # Errors
///
/// A runtime error when the entry has no `source` object.
pub fn anchor_row(entry: &Object) -> Result<Object> {
    let mut row = entry.without("covered_cells");
    let mut source = field(&row, "source")?
        .as_object()
        .cloned()
        .ok_or_else(|| PlanError::runtime("an anchor's 'source' is not an object"))?;
    for name in ANCHOR_SOURCE_DIGESTS {
        let value = source.get(name).cloned().unwrap_or(Json::Null);
        source.insert(name, value);
    }
    row.insert("source", source);
    Ok(row)
}

/// Groups a validated anchor document by the comparison each environment
/// shares (`coverage_anchor_groups`), sorted by `(mode, anchor)`, each
/// incremental group carrying the diff from its anchor to `head`.
///
/// # Errors
///
/// `invalid anchor input: …` listing every reason `document` is invalid (a
/// malformed document stops planning rather than reducing the plan), or as
/// [`git_changes`].
pub fn coverage_anchor_groups(document: &Json, head: &str, root: &Path, tools: &dyn Tools) -> Result<Vec<Group>> {
    let problems = validate_anchor_input(document);
    if !problems.is_empty() {
        return Err(PlanError::Runtime(format!("invalid anchor input: {}", problems.join("; "))));
    }
    let entries = document.as_object().and_then(|document| document.array_of("anchors")).unwrap_or_default();
    let mut keyed: Vec<((String, Option<String>), Group)> = Vec::new();
    for entry in entries {
        let entry = entry.as_object().ok_or_else(|| PlanError::runtime("an anchor entry is not an object"))?;
        let mode = str_field(entry, "mode")?.to_owned();
        let key = (mode.clone(), entry.str_of("anchor").map(str::to_owned));
        let index = match keyed.iter().position(|(existing, _)| *existing == key) {
            Some(index) => index,
            None => {
                keyed.push((key, Group { full: mode == "full", ..Group::default() }));
                keyed.len() - 1
            }
        };
        let environment = str_field(entry, "environment")?.to_owned();
        let group = &mut keyed[index].1;
        group.environments.push(environment.clone());
        group.anchors.insert(&environment, entry.clone());
    }
    keyed.sort_by(|(left, _), (right, _)| {
        (&left.0, left.1.as_deref().unwrap_or_default()).cmp(&(&right.0, right.1.as_deref().unwrap_or_default()))
    });
    let mut groups = Vec::with_capacity(keyed.len());
    for ((mode, anchor), mut group) in keyed {
        group.environments.sort();
        if mode != "full" {
            let changes = git_changes(anchor.as_deref().unwrap_or_default(), head, root, tools)?;
            group.files = changes.changed;
            group.deleted = changes.deleted;
            group.renamed_from = changes.renamed_from;
        }
        groups.push(group);
    }
    Ok(groups)
}

/// An anchor input holding one full-scope fallback per environment `event`
/// schedules (`full_recovery_anchor_input`), standing in for an anchor read
/// that failed or an unavailable evidence authority. An environment a
/// `proven_event` run validated owes nothing, so it gets no fallback, unless
/// it is `restored`.
/// Unvalidated here; [`coverage_anchor_groups`] validates it as it validates a
/// read document.
///
/// # Errors
///
/// A runtime error for a reason outside [`FULL_RECOVERY_REASONS`], or as
/// [`schedule_environments`].
pub fn full_recovery_anchor_input(
    environments: &[Object],
    event: Option<&str>,
    proven_event: Option<&str>,
    restored: Option<&str>,
    reason: &str,
) -> Result<Json> {
    if !FULL_RECOVERY_REASONS.contains(&reason) {
        let listed: Vec<String> = FULL_RECOVERY_REASONS.iter().map(|name| repr_str(name)).collect();
        return Err(PlanError::Runtime(format!(
            "--full-recovery-anchors reason {} is not a full-scope fallback reason; expected one of [{}]",
            repr_str(reason),
            listed.join(", ")
        )));
    }
    let values = crate::obj! {
        "mode" => "full",
        "anchor" => Json::Null,
        "reason" => reason,
        "source" => crate::obj! { "kind" => "none", "run_id" => Json::Null, "head" => Json::Null },
        "covered_cells" => Json::Null,
    };
    let mut schedule = schedule_environments(environments, event, false, proven_event, None)?;
    if let Some(restored) = restored {
        restore_environment(&mut schedule, environments, restored)?;
    }
    let scheduled = schedule.scheduled;
    let mut anchors = Vec::with_capacity(scheduled.len());
    for environment in &scheduled {
        let mut entry = Object::new();
        for (name, _) in ANCHOR_INPUT_ENTRY_FIELDS {
            if *name == "environment" {
                entry.insert(name, field(environment, "name")?.clone());
            } else {
                entry.insert(name, field(&values, name)?.clone());
            }
        }
        anchors.push(Json::Object(entry));
    }
    Ok(Json::Object(crate::obj! {
        "schema_version" => Json::from(u64::from(ANCHOR_INPUT_SCHEMA_VERSION)),
        "anchors" => anchors,
    }))
}
