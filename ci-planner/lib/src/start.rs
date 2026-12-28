//! What one GitHub event starts of the lists already stored.
//!
//! A pushed commit's list ([`crate::select`] over every environment) is
//! computed once, by the machine that pushed it. A hosted run computes no
//! selection of its own: [`start_list`] keeps a pull request's environments of
//! the list of its head, and [`start_open_work`] joins the entries `main`
//! still owes ([`evidence_client::open_work`]) into one plan at its head.
//! Which of the kept cells a stored result already proves is decided
//! afterwards, by `evidence-client verify` and [`crate::apply_evidence`].

use std::collections::{BTreeMap, BTreeSet};

use evidence_client::open_work::{LandedList, OpenWork};
use evidence_client::plan_contract::fields::{GATES, OPEN_WORK_REASON};
use evidence_client::plan_contract::{PolicyDate, REPORTING_PLAN_SCHEMA_VERSION, is_reporting_generation, load_plan, validate_resolved_plan};

use crate::NULL_OID;
use crate::discovery::{load_metadata, workspace_packages};
use crate::doc::{Json, Object, ObjectExt, strings};
use crate::error::{PlanError, Result};
use crate::host::{Tools, Workspace};
use crate::policy::{
    ENVIRONMENTS_TABLE, applicable_skip_entries, load_environments, load_skip_policy, package_ci_policy, rust_channel, truthy,
};
use crate::projection::{
    area_records, attach_rows, field, guard_owner_accounting, legacy_scope_document, objects, outcome_fields, str_field,
    update,
};
use crate::request::Outcome;
use crate::selection::anchors::{cell_contract, component_coverage, contract_cells};
use crate::selection::builds::{derive_build_records, fresh_output_guards, prune_build_records, requirement_row};
use crate::selection::release::{ComparisonRequest, release_comparison};
use crate::selection::schedule::{producing_environments, schedule_environments};
use crate::selection::scope::{empty_probe, state_refined_inputs};
use crate::tables::DEPENDENT_SELECTORS;

/// A trusted release comparison and the guard executable that checks it.
#[derive(Debug, Clone, Copy)]
pub struct Release<'a> {
    pub comparison: &'a [u8],
    pub guard: &'a str,
}

fn list(items: impl IntoIterator<Item = Object>) -> Json {
    Json::Array(items.into_iter().map(Json::Object).collect())
}

fn members(plan: &Object, key: &str) -> Result<Vec<Object>> {
    objects(plan.array_of(key).unwrap_or_default(), key)
}

fn names(records: &[Object]) -> Result<BTreeSet<String>> {
    records.iter().map(|record| str_field(record, "name").map(str::to_owned)).collect()
}

fn dispatched(records: &[Object]) -> Vec<Object> {
    records
        .iter()
        .filter(|record| record.get("gates").is_some_and(truthy) && !record.get("reporting_only").is_some_and(truthy))
        .cloned()
        .collect()
}

/// The plan `event` starts of `stored`, the stored list of a pull request's
/// head: the plan [`crate::select`] would resolve for that event alone, or
/// with `all_environments` for the whole table.
///
/// Every requirement stays in the reporting arrays; the cells, and the builds
/// they consume, of environments `event` does not run are dropped.
///
/// # Errors
///
/// A runtime error when `stored` is not a valid list, was not resolved for
/// `event` over every environment of its table, or `event` schedules none.
pub fn start_list(
    stored: &[u8], event: &str, all_environments: bool, today: PolicyDate, resolved_plan: bool,
) -> Result<Outcome> {
    let document = load_plan(stored, &[evidence_client::plan_contract::RESOLVED_PLAN_SCHEMA_VERSION, REPORTING_PLAN_SCHEMA_VERSION])
        .map_err(|problem| PlanError::runtime(format!("the stored list is invalid: {}", problem.message)))?;
    if let Some(problem) = validate_resolved_plan(&document, today, false).into_iter().next() {
        return Err(PlanError::Runtime(format!("the stored list is invalid: {problem}")));
    }
    let Json::Object(mut plan) = document else { unreachable!("a valid plan is an object") };
    if plan.str_of("event") != Some(event) {
        return Err(PlanError::Runtime(format!(
            "the stored list was computed for {:?}, not {event}",
            plan.str_of("event").unwrap_or("no event")
        )));
    }
    if plan.contains("deferred_environments") || plan.contains("proven_environments") {
        return Err(PlanError::runtime("the stored list does not cover every environment; store the list of the whole table"));
    }
    let table = members(&plan, "environments")?;
    let schedule = schedule_environments(&table, Some(event), all_environments, None, None)?;
    if schedule.scheduled.is_empty() {
        return Err(PlanError::Runtime(format!("no environment of the stored list runs on {event}")));
    }
    let scheduled = names(&schedule.scheduled)?;
    let producing: Vec<(Object, Vec<String>)> =
        producing_environments(&table, &schedule.scheduled)?.into_iter().map(|(entry, guests)| (entry.clone(), guests)).collect();
    let producers: BTreeSet<String> =
        producing.iter().map(|(entry, _)| str_field(entry, "name").map(str::to_owned)).collect::<Result<_>>()?;
    let on = |record: &Object| record.str_of("environment").is_some_and(|name| scheduled.contains(name));

    let all_cells = members(&plan, "cells")?;
    let mut cells: Vec<Object> = all_cells.iter().filter(|cell| on(cell)).cloned().collect();
    let environments: Vec<Object> = table
        .into_iter()
        .filter(|entry| entry.str_of("name").is_some_and(|name| scheduled.contains(name) || producers.contains(name)))
        .collect();
    let started: BTreeSet<&str> = cells.iter().filter_map(|cell| cell.str_of("package")).collect();
    let owed: BTreeSet<&str> = all_cells.iter().filter_map(|cell| cell.str_of("package")).collect();
    let mut packages = Vec::new();
    let mut reporting_only = Vec::new();
    for mut record in members(&plan, "packages")? {
        let package = str_field(&record, "package")?.to_owned();
        // A record whose every cell waits for another event stays for the
        // requirements that name it.
        if started.contains(package.as_str()) || !owed.contains(package.as_str()) {
            packages.push(record);
        } else if plan.contains("reporting_requirements") {
            for stated in ["input_exclusions", "input_additions", "selected_test_reads"] {
                record.remove(stated);
            }
            record.insert("reporting_only", true);
            reporting_only.push(record);
        }
    }
    reporting_only.sort_by(|left, right| left.str_of("package").cmp(&right.str_of("package")));
    let kept: BTreeSet<&str> = packages.iter().filter_map(|record| record.str_of("package")).collect();
    let areas = members(&plan, "areas")?
        .into_iter()
        .filter_map(|mut area| {
            let packages: Vec<String> =
                area.strings_of("packages")?.into_iter().filter(|name| kept.contains(name.as_str())).collect();
            area.insert("packages", strings(&packages));
            (!packages.is_empty()).then_some(area)
        })
        .collect::<Vec<_>>();
    let builds = prune_build_records(&members(&plan, "builds")?, &mut cells)?;
    if is_reporting_generation(generation(&plan)?) {
        plan.insert("fresh_output_guards", list(fresh_output_guards(&cells, &packages, &environments)?));
    }
    let full_scope = plan.get("full_scope").is_some_and(truthy);
    let outcomes = outcome_fields(&cells, &dispatched(&packages), full_scope, &environments, &[])?;
    let skip_policy = plan
        .object_of("skip_policy")
        .map(|policy| applicable_skip_entries(policy, &cells))
        .transpose()?
        .ok_or_else(|| PlanError::runtime("the stored list has no skip policy"))?;
    let reductions: Vec<Object> = members(&plan, "reductions")?.into_iter().filter(|reduction| on(reduction)).collect();
    plan.insert("areas", list(areas));
    plan.insert("packages", list(packages.into_iter().chain(reporting_only)));
    plan.insert("environments", list(environments));
    plan.insert("cells", list(cells));
    plan.insert("builds", list(builds));
    plan.insert("skip_policy", skip_policy);
    plan.insert("reductions", list(reductions));
    let deferred: Vec<Object> =
        schedule.deferred.into_iter().filter(|entry| entry.str_of("name").is_none_or(|name| !producers.contains(name))).collect();
    if !deferred.is_empty() {
        plan.insert("deferred_environments", list(deferred));
    }
    if !producing.is_empty() {
        plan.insert("producing_environments", producing_record(&producing)?);
    }
    update(&mut plan, outcomes);
    finish(plan, today, resolved_plan, Vec::new())
}

fn generation(plan: &Object) -> Result<u32> {
    field(plan, "schema_version")?
        .as_u64()
        .and_then(|version| u32::try_from(version).ok())
        .ok_or_else(|| PlanError::runtime("the plan's 'schema_version' is not an integer"))
}

fn producing_record(producing: &[(Object, Vec<String>)]) -> Result<Json> {
    producing
        .iter()
        .map(|(environment, guests)| Ok(crate::obj! { "name" => str_field(environment, "name")?, "for" => strings(guests) }))
        .collect::<Result<Vec<_>>>()
        .map(list)
}

/// Accounts for the guards, projects the rows, and validates.
fn finish(mut plan: Object, today: PolicyDate, resolved_plan: bool, diagnostics: Vec<String>) -> Result<Outcome> {
    let accounting = guard_owner_accounting(&plan)?;
    update(&mut plan, accounting);
    let rows = attach_rows(&plan)?;
    plan.insert("rows", rows);
    let document = Json::Object(plan);
    if let Some(problem) = validate_resolved_plan(&document, today, false).into_iter().next() {
        return Err(PlanError::Runtime(format!("the started plan is invalid: {problem}")));
    }
    let Json::Object(plan) = document else { unreachable!("built as an object") };
    let stdout = if resolved_plan { Json::Object(plan.clone()) } else { Json::Object(legacy_scope_document(&plan)?) };
    Ok(Outcome { plan: Json::Object(plan), stdout, diagnostics, exclusion_expiries: Vec::new(), withheld: None })
}

/// One cell `main` owes, joined from every list with an open entry for it.
struct Joined {
    cell: Object,
    /// Positions of the lists that owe it, oldest first.
    lists: Vec<usize>,
}

/// The plan of everything `open` says `main` owes at its head: exactly its
/// open entries, each once.
///
/// Environments, the toolchain, the skip policy, and build identities come
/// from the checkout at that head; packages and cells from the lists, the
/// newest where several own one. A cell that several lists narrow differently
/// runs its whole suite. The plan compares with nothing (`base` is the null
/// ID), and each environment's `coverage_anchors` row, of reason
/// [`OPEN_WORK_REASON`], names the commit it is complete through.
///
/// # Errors
///
/// A runtime error when `open` or one of its lists is invalid, or an open
/// entry names a cell its list does not hold.
pub fn start_open_work(
    source: &str,
    open: &[u8],
    release: Option<Release<'_>>,
    workspace: &dyn Workspace,
    tools: &dyn Tools,
    today: PolicyDate,
    resolved_plan: bool,
) -> Result<Outcome> {
    let open = OpenWork::from_bytes(open, source).map_err(|error| PlanError::runtime(error.to_string()))?;
    let head = open.head.0.as_str();
    let mut diagnostics = Vec::new();
    let lists: Vec<Object> = open.lists.iter().map(checked_list).collect::<Result<_>>()?;
    let table = load_environments(workspace, ENVIRONMENTS_TABLE, today)?;
    let schedule = schedule_environments(&table, Some("push"), false, None, None)?;
    let scheduled = names(&schedule.scheduled)?;
    if scheduled != open.complete.keys().cloned().collect() {
        return Err(PlanError::Runtime(format!(
            "{source} covers {}, but a push runs {}",
            open.complete.keys().cloned().collect::<Vec<_>>().join(", "),
            scheduled.iter().cloned().collect::<Vec<_>>().join(", ")
        )));
    }
    let producing: Vec<(Object, Vec<String>)> =
        producing_environments(&table, &schedule.scheduled)?.into_iter().map(|(entry, guests)| (entry.clone(), guests)).collect();
    let producers: BTreeSet<String> =
        producing.iter().map(|(entry, _)| str_field(entry, "name").map(str::to_owned)).collect::<Result<_>>()?;
    let environments: Vec<Object> = table
        .iter()
        .filter(|entry| entry.str_of("name").is_some_and(|name| scheduled.contains(name) || producers.contains(name)))
        .cloned()
        .collect();

    let mut joined = join_cells(&open, &lists)?;
    drop_removed_dependents(&mut joined, workspace, tools)?;
    let mut packages = join_packages(&lists, &joined)?;
    let mut cells = ordered(joined, &environments);
    for record in &mut packages {
        state_refined_inputs(record, workspace, tools, head, &mut diagnostics)?;
    }
    let held: BTreeSet<&str> = packages.iter().filter_map(|record| record.str_of("package")).collect();

    let mut coverage_anchors = Vec::new();
    for (environment, complete) in &open.complete {
        let mut contracts = BTreeMap::new();
        for cell in cells.iter().filter(|cell| cell.str_of("environment") == Some(environment)) {
            let package = str_field(cell, "package")?;
            let record = record_of(&packages, package)?;
            contracts.insert((package.to_owned(), str_field(cell, "gate")?.to_owned()), cell_contract(cell, record, workspace)?);
        }
        coverage_anchors.push(crate::obj! {
            "environment" => environment.as_str(),
            "mode" => "incremental",
            "anchor" => complete.0.as_str(),
            "reason" => OPEN_WORK_REASON,
            "source" => crate::obj! {
                "kind" => "none", "run_id" => Json::Null, "head" => Json::Null,
                "certification_sha256" => Json::Null, "plan_sha256" => Json::Null,
            },
            "policy_delta" => Json::Array(Vec::new()),
            "inherited_cells" => Json::Array(Vec::new()),
            "reopened_cells" => Json::Array(Vec::new()),
            "required_cells" => contract_cells(&contracts),
            "inherited_probe" => empty_probe(),
        });
    }
    component_coverage(&mut coverage_anchors, &packages, &cells, workspace)?;

    let mut requirements = Vec::with_capacity(cells.len());
    for cell in &cells {
        let environment = str_field(cell, "environment")?;
        let host = environments
            .iter()
            .find(|entry| entry.str_of("name") == Some(environment))
            .ok_or_else(|| PlanError::runtime(format!("the environment table has no {environment}")))?;
        requirements.push(requirement_row(cell, record_of(&packages, str_field(cell, "package")?)?, host)?);
    }
    requirements.sort_by_key(|row| ["package", "environment", "gate"].map(|name| row.str_of(name).unwrap_or_default().to_owned()));
    let mut reporting_environments = schedule.scheduled.clone();
    reporting_environments.sort_by(|left, right| left.str_of("name").cmp(&right.str_of("name")));
    let guards = fresh_output_guards(&cells, &packages, &environments)?;

    let builds = derive_build_records(&mut cells, &packages, &environments, workspace, head)?;
    let outcomes = outcome_fields(&cells, &dispatched(&packages), false, &environments, &[])?;
    let nothing = BTreeSet::new();
    let every: BTreeSet<String> = packages.iter().filter_map(|record| record.str_of("package").map(str::to_owned)).collect();
    let mut areas = area_records(&packages, false, &nothing, &nothing, &nothing, &nothing)?;
    let landed = landed(&open.lists);
    for area in &mut areas {
        let packages = area.strings_of("packages").unwrap_or_default().join(", ");
        area.insert("selection_reason", format!("still owed by {landed}: {packages}"));
    }
    let union = |key: &str| -> BTreeSet<String> {
        lists.iter().flat_map(|plan| plan.strings_of(key).unwrap_or_default()).collect()
    };
    let source_packages: Vec<String> = union("source_packages").intersection(&every).cloned().collect();
    let reverse_dependencies: Vec<String> =
        union("reverse_dependencies").into_iter().filter(|name| !held.contains(name.as_str())).collect();
    // The jobs these flags start belong to no entry: a pull request already
    // ran them, and only a direct push did not.
    let mut flags = Object::new();
    for name in ["claudine", "darkmatter", "sniff", "playa", "area_drift"] {
        let set = open.lists.iter().zip(&lists).any(|(landed, plan)| {
            landed.pull_request.is_none() && plan.object_of("flags").and_then(|flags| flags.bool_of(name)) == Some(true)
        });
        flags.insert(name, set);
    }

    let mut plan = Object::new();
    plan.insert("schema_version", Json::uint(u64::from(REPORTING_PLAN_SCHEMA_VERSION)));
    plan.insert("base", NULL_OID);
    plan.insert("head", head);
    let reason = if open.open.is_empty() { "nothing is open on main".to_owned() } else { format!("open work of {landed}") };
    plan.insert("change_inventory", crate::obj! { "diff_available" => false, "reason" => reason });
    plan.insert("full_scope", false);
    plan.insert("full_scope_gates", Json::Array(Vec::new()));
    plan.insert("areas", list(areas));
    plan.insert("source_packages", strings(&source_packages));
    plan.insert("reverse_dependencies", strings(&reverse_dependencies));
    plan.insert("skip_policy", applicable_skip_entries(&load_skip_policy(workspace, today)?, &cells)?);
    plan.insert("packages", list(packages));
    plan.insert("environments", list(environments));
    plan.insert("cells", list(cells));
    plan.insert("builds", list(builds));
    plan.insert("flags", flags);
    plan.insert("reductions", Json::Array(Vec::new()));
    plan.insert("reporting_environments", list(reporting_environments));
    plan.insert("reporting_requirements", list(requirements));
    plan.insert("fresh_output_guards", list(guards));
    plan.insert("event", "push");
    plan.insert("rust_toolchain", rust_channel(workspace)?);
    let deferred: Vec<Object> =
        schedule.deferred.into_iter().filter(|entry| entry.str_of("name").is_none_or(|name| !producers.contains(name))).collect();
    if !deferred.is_empty() {
        plan.insert("deferred_environments", list(deferred));
    }
    if !producing.is_empty() {
        plan.insert("producing_environments", producing_record(&producing)?);
    }
    plan.insert("coverage_anchors", list(coverage_anchors));
    update(&mut plan, outcomes);
    attach_release(&mut plan, release, workspace, tools, today, &mut diagnostics)?;
    finish(plan, today, resolved_plan, diagnostics)
}

/// `started`, from [`start_list`], with the release comparison of a Release
/// pull request recorded. It narrows nothing: the stored list is already the
/// selection.
///
/// # Errors
///
/// When the checkout's packages or the comparison cannot be read.
pub fn record_release(
    started: Outcome,
    release: Release<'_>,
    workspace: &dyn Workspace,
    tools: &dyn Tools,
    today: PolicyDate,
    resolved_plan: bool,
) -> Result<Outcome> {
    let Json::Object(mut plan) = started.plan else { unreachable!("built as an object") };
    let mut diagnostics = started.diagnostics;
    attach_release(&mut plan, Some(release), workspace, tools, today, &mut diagnostics)?;
    finish(plan, today, resolved_plan, diagnostics)
}

fn attach_release(
    plan: &mut Object,
    release: Option<Release<'_>>,
    workspace: &dyn Workspace,
    tools: &dyn Tools,
    today: PolicyDate,
    diagnostics: &mut Vec<String>,
) -> Result<()> {
    let Some(release) = release else { return Ok(()) };
    let environments = load_environments(workspace, ENVIRONMENTS_TABLE, today)?;
    let runners: BTreeSet<String> = environments.iter().filter_map(|entry| entry.str_of("runner").map(str::to_owned)).collect();
    let metadata = load_metadata(workspace, tools)?;
    let packages = workspace_packages(&metadata)?;
    let policy = package_ci_policy(packages.iter().map(|(_, record)| record), &runners, workspace, today)?;
    let request = ComparisonRequest {
        comparison: release.comparison,
        guard: release.guard,
        base: str_field(plan, "base")?,
        head: str_field(plan, "head")?,
        event: plan.str_of("event"),
    };
    let found = release_comparison(&request, workspace, tools, &packages, &policy, diagnostics)?;
    if let Some(comparison) = found {
        plan.insert("release_comparison", comparison);
    }
    Ok(())
}

fn landed(lists: &[LandedList]) -> String {
    let mut named: Vec<String> = lists
        .iter()
        .map(|list| match list.pull_request {
            Some(number) => format!("#{number}"),
            None => list.commit.0.chars().take(10).collect(),
        })
        .collect();
    named.dedup();
    named.join(", ")
}

/// A list's plan, of a generation whose members this module joins.
fn checked_list(landed: &LandedList) -> Result<Object> {
    let named = |detail: String| PlanError::Runtime(format!("the list of {}: {detail}", landed.list_head.0));
    let plan = landed.plan.as_object().ok_or_else(|| named("is not an object".to_owned()))?;
    let version = generation(plan)?;
    if version != REPORTING_PLAN_SCHEMA_VERSION && version != evidence_client::plan_contract::RESOLVED_PLAN_SCHEMA_VERSION {
        return Err(named(format!("is version {version}, which this planner does not start")));
    }
    Ok(plan.clone())
}

fn join_cells(open: &OpenWork, lists: &[Object]) -> Result<Vec<Joined>> {
    let mut owed: BTreeMap<(String, String, String), Vec<usize>> = BTreeMap::new();
    for entry in &open.open {
        let cell = &entry.cell;
        owed.entry((cell.package.clone(), cell.gate.clone(), cell.environment.clone())).or_default().push(entry.list);
    }
    let mut joined = Vec::with_capacity(owed.len());
    for ((package, gate, environment), mut positions) in owed {
        positions.sort_unstable();
        let found: Vec<Object> = positions
            .iter()
            .map(|position| {
                members(&lists[*position], "cells")?
                    .into_iter()
                    .find(|cell| {
                        cell.str_of("package") == Some(&package)
                            && cell.str_of("gate") == Some(&gate)
                            && cell.str_of("environment") == Some(&environment)
                    })
                    .ok_or_else(|| {
                        PlanError::Runtime(format!(
                            "{package}/{environment}/{gate} is open, but the list of {} has no such cell",
                            open.lists[*position].list_head.0
                        ))
                    })
            })
            .collect::<Result<_>>()?;
        joined.push(Joined { cell: join_cell(&found)?, lists: positions });
    }
    Ok(joined)
}

/// One cell that runs everything `found`, the same cell of several lists
/// (oldest first), asks for.
fn join_cell(found: &[Object]) -> Result<Object> {
    let base = found.iter().rev().find(|cell| !cell.get("companions_only").is_some_and(truthy)).or(found.last());
    let mut cell = base.cloned().ok_or_else(|| PlanError::runtime("an open cell has no list"))?;
    cell.remove("build");
    let filters: BTreeSet<Option<&str>> = found
        .iter()
        .filter(|cell| !cell.get("companions_only").is_some_and(truthy))
        .map(|cell| cell.str_of("test_filter"))
        .collect();
    if filters.len() > 1 {
        for narrowing in ["test_filter", "filter_kind", "selectors"] {
            cell.remove(narrowing);
        }
    }
    let mut companions: BTreeMap<String, Json> = BTreeMap::new();
    for companion in found.iter().flat_map(|cell| cell.array_of("companions").unwrap_or_default()) {
        let name = companion.as_object().and_then(|companion| companion.str_of("name")).unwrap_or_default();
        companions.insert(name.to_owned(), companion.clone());
    }
    if !companions.is_empty() {
        cell.insert("companions", Json::Array(companions.into_values().collect()));
    }
    let dependents: BTreeSet<String> = found.iter().flat_map(|cell| cell.strings_of("dependents").unwrap_or_default()).collect();
    if !dependents.is_empty() {
        cell.insert("dependents", strings(&dependents));
    }
    Ok(cell)
}

/// One record per package with an open cell, from the newest list that owes
/// one, sorted by package.
fn join_packages(lists: &[Object], joined: &[Joined]) -> Result<Vec<Object>> {
    let mut owners: BTreeMap<&str, BTreeSet<usize>> = BTreeMap::new();
    for entry in joined {
        owners.entry(str_field(&entry.cell, "package")?).or_default().extend(&entry.lists);
    }
    let mut packages = Vec::with_capacity(owners.len());
    for (package, positions) in owners {
        let records: Vec<Object> =
            positions.iter().map(|position| record_of(&members(&lists[*position], "packages")?, package).cloned()).collect::<Result<_>>()?;
        let mut record = records.last().cloned().ok_or_else(|| PlanError::runtime(format!("{package} has no list")))?;
        let mine: Vec<&Joined> = joined.iter().filter(|entry| entry.cell.str_of("package") == Some(package)).collect();
        let gates: Vec<&str> =
            GATES.iter().copied().filter(|gate| mine.iter().any(|entry| entry.cell.str_of("gate") == Some(gate))).collect();
        record.insert("gates", strings(&gates));
        for stated in ["input_exclusions", "input_additions", "selected_test_reads", "dependent_seam"] {
            record.remove(stated);
        }
        let compiled: BTreeSet<String> = mine.iter().flat_map(|entry| entry.cell.strings_of("dependents").unwrap_or_default()).collect();
        if !compiled.is_empty() {
            record.insert("dependent_seam", join_seams(&records, &compiled));
        }
        if mine.iter().any(|entry| entry.cell.str_of("gate") == Some("L1") && entry.cell.contains("test_filter")) {
            let reads: BTreeSet<String> =
                records.iter().flat_map(|record| record.strings_of("selected_test_reads").unwrap_or_default()).collect();
            if records.iter().any(|record| record.contains("selected_test_reads")) {
                record.insert("selected_test_reads", strings(&reads));
            }
        }
        packages.push(record);
    }
    Ok(packages)
}

/// The compiled dependents of `records` together, with every target selector
/// one of them states.
fn join_seams(records: &[Object], compiled: &BTreeSet<String>) -> Object {
    let seams: Vec<&Object> = records.iter().filter_map(|record| record.object_of("dependent_seam")).collect();
    let mut seam = seams.last().map(|seam| (*seam).clone()).unwrap_or_default();
    let together = |key: &str| -> BTreeSet<String> { seams.iter().flat_map(|seam| seam.strings_of(key).unwrap_or_default()).collect() };
    let stated: BTreeSet<&str> =
        seams.iter().flat_map(|seam| seam.str_of("check_args").unwrap_or_default().split_whitespace()).collect();
    let targets: Vec<&str> =
        DEPENDENT_SELECTORS.iter().map(|(_, selector)| *selector).filter(|selector| stated.contains(selector)).collect();
    let packages = compiled.iter().map(|name| format!("-p {name}")).collect::<Vec<_>>().join(" ");
    seam.insert("dependents", strings(compiled));
    seam.insert("check_args", format!("{packages} {}", targets.join(" ")).trim_end());
    seam.insert("native", strings(together("native")));
    if seam.contains("input_paths") {
        seam.insert("input_paths", strings(together("input_paths")));
    }
    seam
}

/// Drops the dependents that left the workspace after their list was made:
/// Cargo refuses to compile a package that is not a member.
fn drop_removed_dependents(joined: &mut [Joined], workspace: &dyn Workspace, tools: &dyn Tools) -> Result<()> {
    if joined.iter().all(|entry| !entry.cell.contains("dependents")) {
        return Ok(());
    }
    let metadata = load_metadata(workspace, tools)?;
    let packages = workspace_packages(&metadata)?;
    let members: BTreeSet<&str> = packages.iter().filter_map(|(_, record)| record.str_of("name")).collect();
    for entry in joined {
        let Some(dependents) = entry.cell.strings_of("dependents") else { continue };
        let present: Vec<String> = dependents.into_iter().filter(|name| members.contains(name.as_str())).collect();
        if present.is_empty() {
            entry.cell.remove("dependents");
        } else {
            entry.cell.insert("dependents", strings(&present));
        }
    }
    Ok(())
}

fn record_of<'a>(packages: &'a [Object], package: &str) -> Result<&'a Object> {
    packages
        .iter()
        .find(|record| record.str_of("package") == Some(package))
        .ok_or_else(|| PlanError::Runtime(format!("{package} has a cell and no package record")))
}

/// Cells by package, then gate, then the table's environment order.
fn ordered(joined: Vec<Joined>, environments: &[Object]) -> Vec<Object> {
    let rank = |cell: &Object| {
        let gate = GATES.iter().position(|gate| cell.str_of("gate") == Some(gate));
        let environment = environments.iter().position(|entry| entry.str_of("name") == cell.str_of("environment"));
        (cell.str_of("package").unwrap_or_default().to_owned(), gate, environment)
    };
    let mut cells: Vec<Object> = joined.into_iter().map(|entry| entry.cell).collect();
    cells.sort_by_key(rank);
    cells
}
