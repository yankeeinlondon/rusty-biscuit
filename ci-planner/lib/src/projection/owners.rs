//! Native build owners and the fresh-output guard (`archive_builds`,
//! `build_owner_matrix`, `guard_owner_accounting`,
//! `fresh_output_guard_demand`, `build_slices`).

use std::collections::BTreeSet;

use evidence_client::plan_contract::{
    HISTORICAL_PLAN_SCHEMA_VERSIONS, HISTORICAL_REPORTING_PLAN_SCHEMA_VERSION, PREDECESSOR_PLAN_SCHEMA_VERSION,
    REPORTING_PLAN_SCHEMA_VERSIONS, RESOLVED_PLAN_SCHEMA_VERSION,
};

use crate::doc::{Json, Object, compact, strings};
use crate::error::{PlanError, Result};
use crate::policy::{archive_producers, producer_of};

use super::{
    BUILD_GATES, FRESH_OUTPUT_PACKAGE, array, field, objects, py_repr, runs_cargo, str_field,
};

/// The plan's build records an owner job produces (`archive_builds`): those
/// whose `producer` declares a producer contract, which for a valid plan is
/// every record.
///
/// # Errors
///
/// A runtime error when `environments` or `builds` is missing.
pub fn archive_builds(plan: &Object) -> Result<Vec<Object>> {
    let producers = archive_producers(&objects(array(plan, "environments")?, "environments")?);
    let mut kept = Vec::new();
    for record in objects(array(plan, "builds")?, "builds")? {
        if producers.contains(str_field(&record, "producer")?) {
            kept.push(record);
        }
    }
    Ok(kept)
}

/// The native build-owner projection of a resolved plan
/// (`build_owner_matrix`), sorted by environment.
///
/// One owner per producer environment that owns a build record or runs the
/// fresh-output guard: `{environment, runner, packages, builds,
/// fresh_output_guard, native}`. Each build is `{key, package, artifact,
/// consumers, compatible_environments, native}` with `native` the package's
/// prerequisites on that producer; builds sort by `(package, key)`. A
/// guard-only owner has empty `builds` and `packages`. An owner's `native` is
/// the sorted union of its builds' and its guard's.
///
/// # Errors
///
/// A runtime error when a member the projection reads is missing, or as
/// [`fresh_output_guard_demand`].
pub fn build_owner_matrix(plan: &Object) -> Result<Vec<Object>> {
    let environments = objects(array(plan, "environments")?, "environments")?;
    let mut runners = Object::new();
    for environment in &environments {
        runners.insert(
            str_field(environment, "name")?,
            field(environment, "runner")?.clone(),
        );
    }
    let producers = archive_producers(&environments);
    let mut natives = Object::new();
    for entry in objects(array(plan, "packages")?, "packages")? {
        natives.insert(
            str_field(&entry, "package")?,
            entry
                .get("native")
                .cloned()
                .unwrap_or_else(|| Json::Object(Object::new())),
        );
    }
    let mut guards: Vec<(String, Vec<String>)> = Vec::new();
    for entry in fresh_output_guard_demand(plan)? {
        let producer = str_field(&entry, "producer")?.to_owned();
        if !producers.contains(&producer) {
            continue;
        }
        let native = native_names(field(&entry, "native")?)?;
        match guards.iter_mut().find(|(name, _)| *name == producer) {
            Some((_, slot)) => *slot = native,
            None => guards.push((producer, native)),
        }
    }

    // Owner records in first-seen order; the result is sorted by name.
    let mut owners: Vec<(String, Object, Vec<Object>)> = Vec::new();
    let owner_of = |owners: &mut Vec<(String, Object, Vec<Object>)>, producer: &str| -> usize {
        if let Some(index) = owners.iter().position(|(name, _, _)| name == producer) {
            return index;
        }
        let mut owner = Object::new();
        owner.insert("environment", producer);
        owner.insert(
            "runner",
            runners
                .get(producer)
                .cloned()
                .unwrap_or_else(|| Json::string(producer)),
        );
        owner.insert("packages", Json::Array(Vec::new()));
        owner.insert("builds", Json::Array(Vec::new()));
        owner.insert(
            "fresh_output_guard",
            guards.iter().any(|(name, _)| name == producer),
        );
        owners.push((producer.to_owned(), owner, Vec::new()));
        owners.len() - 1
    };

    for record in archive_builds(plan)? {
        let producer = str_field(&record, "producer")?;
        let package = str_field(&record, "package")?;
        let native = match natives
            .get(package)
            .and_then(Json::as_object)
            .and_then(|map| map.get(producer))
        {
            Some(names) => sorted_names(names)?,
            None => Vec::new(),
        };
        let mut build = Object::new();
        build.insert("key", field(&record, "key")?.clone());
        build.insert("package", package);
        build.insert("artifact", field(&record, "artifact")?.clone());
        build.insert("consumers", field(&record, "consumers")?.clone());
        build.insert(
            "compatible_environments",
            field(&record, "compatible_environments")?.clone(),
        );
        build.insert("native", strings(&native));
        let index = owner_of(&mut owners, producer);
        owners[index].2.push(build);
    }
    let guard_names: Vec<String> = guards.iter().map(|(name, _)| name.clone()).collect();
    for producer in &guard_names {
        owner_of(&mut owners, producer);
    }
    for (producer, owner, builds) in &mut owners {
        let packages: BTreeSet<String> = builds
            .iter()
            .filter_map(|entry| {
                entry
                    .get("package")
                    .and_then(Json::as_str)
                    .map(str::to_owned)
            })
            .collect();
        owner.insert("packages", strings(&packages));
        builds.sort_by(|left, right| build_order(left).cmp(&build_order(right)));
        let mut native: BTreeSet<String> = BTreeSet::new();
        for entry in builds.iter() {
            native.extend(native_names(field(entry, "native")?)?);
        }
        if let Some((_, names)) = guards.iter().find(|(name, _)| name == producer) {
            native.extend(names.iter().cloned());
        }
        owner.insert(
            "builds",
            Json::Array(builds.iter().cloned().map(Json::Object).collect()),
        );
        owner.insert("native", strings(&native));
    }
    owners.sort_by(|left, right| left.0.cmp(&right.0));
    Ok(owners.into_iter().map(|(_, owner, _)| owner).collect())
}

fn build_order(build: &Object) -> (&str, &str) {
    let text = |key: &str| build.get(key).and_then(Json::as_str).unwrap_or_default();
    (text("package"), text("key"))
}

fn native_names(value: &Json) -> Result<Vec<String>> {
    value
        .as_array()
        .ok_or_else(|| PlanError::runtime("a native prerequisite list is not a list"))?
        .iter()
        .map(|item| {
            item.as_str()
                .map(str::to_owned)
                .ok_or_else(|| PlanError::runtime("a native prerequisite is not a string"))
        })
        .collect()
}

fn sorted_names(value: &Json) -> Result<Vec<String>> {
    let mut names = native_names(value)?;
    names.sort();
    Ok(names)
}

/// `job_estimate` and `preflight_os` with the guard-only owners counted
/// (`guard_owner_accounting`); an empty object when no owner is guard-only.
///
/// The caller merges the result into the plan after [`super::outcome_fields`],
/// on both the planning and the overlay path. Applying it twice counts the
/// guard-only owners twice.
///
/// # Errors
///
/// As [`build_owner_matrix`], or when `job_estimate` or `preflight_os` is
/// missing.
pub fn guard_owner_accounting(plan: &Object) -> Result<Object> {
    let guard_only: Vec<Object> = build_owner_matrix(plan)?
        .into_iter()
        .filter(|owner| {
            owner
                .get("builds")
                .and_then(Json::as_array)
                .is_some_and(<[Json]>::is_empty)
        })
        .collect();
    if guard_only.is_empty() {
        return Ok(Object::new());
    }
    let estimate = field(plan, "job_estimate")?
        .as_u64()
        .ok_or_else(|| PlanError::runtime("the plan's 'job_estimate' is not an integer"))?;
    let mut preflight: BTreeSet<String> = native_names(field(plan, "preflight_os")?)?
        .into_iter()
        .collect();
    for owner in &guard_only {
        preflight.insert(str_field(owner, "runner")?.to_owned());
    }
    let mut fields = Object::new();
    fields.insert("job_estimate", estimate + guard_only.len() as u64);
    fields.insert("preflight_os", strings(&preflight));
    Ok(fields)
}

/// The `{producer, native}` owners that must run Schematic's fresh-output
/// guard (`fresh_output_guard_demand`).
///
/// A reporting generation (11 or 13, or historical 9) states the selection
/// in `fresh_output_guards`, read as given. Generations 10 and 12 and
/// historical 7 and 8 do not, and their `builds` are pruned by reuse, so the answer is
/// conservative: the producer of every environment where the plan carries a
/// `schematic-gen` test-tier cell that runs Cargo work ([`runs_cargo`]),
/// whatever its execution, sorted, each with the package's `native` list for
/// that producer. A companion-only cell compiles nothing on any producer.
///
/// # Errors
///
/// A runtime error for any other generation (the reference's `ValueError`),
/// or as [`producer_of`].
pub fn fresh_output_guard_demand(plan: &Object) -> Result<Vec<Object>> {
    let version = plan.get("schema_version");
    let is = |expected: u32| version.and_then(Json::as_u64) == Some(u64::from(expected));
    if REPORTING_PLAN_SCHEMA_VERSIONS.iter().any(|version| is(*version)) || is(HISTORICAL_REPORTING_PLAN_SCHEMA_VERSION) {
        let mut demand = Vec::new();
        for entry in objects(array(plan, "fresh_output_guards")?, "fresh_output_guards")? {
            let mut stated = Object::new();
            stated.insert("producer", field(&entry, "producer")?.clone());
            stated.insert("native", field(&entry, "native")?.clone());
            demand.push(stated);
        }
        return Ok(demand);
    }
    let known = is(RESOLVED_PLAN_SCHEMA_VERSION)
        || is(PREDECESSOR_PLAN_SCHEMA_VERSION)
        || HISTORICAL_PLAN_SCHEMA_VERSIONS
            .iter()
            .any(|version| is(*version));
    if !known {
        return Err(PlanError::runtime(format!(
            "resolved plan version {} states no fresh-output guard rule",
            repr(version)
        )));
    }
    let packages = objects(array(plan, "packages")?, "packages")?;
    let mut natives = Object::new();
    for entry in &packages {
        if str_field(entry, "package")? == FRESH_OUTPUT_PACKAGE {
            natives = entry
                .get("native")
                .and_then(Json::as_object)
                .cloned()
                .unwrap_or_default();
            break;
        }
    }
    let environments = objects(array(plan, "environments")?, "environments")?;
    let mut producers = BTreeSet::new();
    for cell in objects(array(plan, "cells")?, "cells")? {
        if str_field(&cell, "package")? == FRESH_OUTPUT_PACKAGE
            && BUILD_GATES.contains(&str_field(&cell, "gate")?)
            && runs_cargo(&cell)
        {
            producers.insert(producer_of(
                &environments,
                str_field(&cell, "environment")?,
            )?);
        }
    }
    let mut demand = Vec::new();
    for producer in producers {
        let native = match natives.get(&producer) {
            Some(names) => sorted_names(names)?,
            None => Vec::new(),
        };
        let mut entry = Object::new();
        entry.insert("producer", producer);
        entry.insert("native", strings(&native));
        demand.push(entry);
    }
    Ok(demand)
}

/// Python's `repr` of a scalar JSON value, for the version in an error.
fn repr(value: Option<&Json>) -> String {
    match value {
        None | Some(Json::Null) => "None".to_owned(),
        Some(Json::Bool(true)) => "True".to_owned(),
        Some(Json::Bool(false)) => "False".to_owned(),
        Some(Json::String(text)) => py_repr(&text.to_string_lossy()),
        Some(Json::Number(number)) => number.integer_text().unwrap_or(number.lexeme()).to_owned(),
        Some(other) => compact(other),
    }
}

/// The package-keyed artifact inventory for diagnostics, never a job matrix
/// (`build_slices`): one `{artifact, key, package, producer, runner,
/// consumers, compatible_environments, native}` per owner build, sorted by
/// artifact.
///
/// # Errors
///
/// A runtime error when an owner or build lacks a member the entry reads.
pub fn build_slices(owners: &[Object]) -> Result<Vec<Object>> {
    let mut slices = Vec::new();
    for owner in owners {
        for entry in objects(array(owner, "builds")?, "builds")? {
            let mut slice = Object::new();
            slice.insert("artifact", field(&entry, "artifact")?.clone());
            slice.insert("key", field(&entry, "key")?.clone());
            slice.insert("package", field(&entry, "package")?.clone());
            slice.insert("producer", field(owner, "environment")?.clone());
            slice.insert("runner", field(owner, "runner")?.clone());
            slice.insert("consumers", field(&entry, "consumers")?.clone());
            slice.insert(
                "compatible_environments",
                field(&entry, "compatible_environments")?.clone(),
            );
            slice.insert("native", field(&entry, "native")?.clone());
            slices.push(slice);
        }
    }
    slices.sort_by(|left, right| {
        let artifact = |slice: &Object| {
            slice
                .get("artifact")
                .and_then(Json::as_str)
                .unwrap_or_default()
                .to_owned()
        };
        artifact(left).cmp(&artifact(right))
    });
    Ok(slices)
}
