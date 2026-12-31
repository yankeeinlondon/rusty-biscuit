//! Dispatch projections of a resolved plan.
//!
//! Ported from the retired Python planner: `attach_rows`, `outcome_fields`,
//! `classify_preflight`, `row_sets`, `enforce_output_budgets`,
//! `build_owner_matrix`, `archive_builds`, `guard_owner_accounting`,
//! `fresh_output_guard_demand`, `build_slices`, `estimate_jobs`,
//! `policy_record`, `area_records`, `area_slug`, and `legacy_scope_document`.
//!
//! Every function here reads only the plan (or the cells and records it is
//! handed): CI projects a carried plan where there is no checkout. Each
//! builds its objects in the reference's member order, because the stdout
//! projection is printed in insertion order.

mod outcome;
mod owners;
mod rows;

pub use outcome::{area_records, classify_preflight, estimate_jobs, outcome_fields};
pub use owners::{
    archive_builds, build_owner_matrix, build_slices, fresh_output_guard_demand,
    guard_owner_accounting,
};
pub use rows::{attach_rows, enforce_output_budgets, row_sets};

use std::collections::BTreeSet;

use evidence_client::plan_contract::{PolicyDate, validate_resolved_plan};

use crate::doc::{Json, Object, strings};
use crate::error::{PlanError, Result};
use crate::policy::{companion_records, truthy};
use crate::request::Outcome;
use crate::tables::LINT_ENVIRONMENT;

/// `schema.ROW_SET_NAMES`: the four disjoint dispatch sets of one area.
pub const ROW_SET_NAMES: &[&str] = &["test", "check", "lint", "wsl"];

/// `schema.BUILD_GATES`: the test tiers, which execute a built archive.
pub const BUILD_GATES: &[&str] = &["L1", "L2", "browser"];

/// `schema.FRESH_OUTPUT_PACKAGE`: the package whose owners run the
/// fresh-output guard.
pub const FRESH_OUTPUT_PACKAGE: &str = "schematic-gen";

/// The workflow's view of an already-resolved plan.
///
/// The plan is validated, then its cell-derived fields are recomputed exactly
/// as `apply_accepted_cells` recomputes them after an overlay with no
/// evidence: `rows` (through [`attach_rows`], so the budgets are enforced),
/// then [`outcome_fields`] with the plan's own `evidence_rejections` (none
/// when that optional field is absent), then
/// [`guard_owner_accounting`]. For a plan the planner wrote, the recomputed
/// plan equals the input.
///
/// Returns the recomputed plan as [`Outcome::plan`] and its
/// [`legacy_scope_document`] as [`Outcome::stdout`]; there are no diagnostics.
///
/// # Errors
///
/// A runtime error when the plan does not validate (with the validator's first
/// problem), when a row set exceeds the matrix limit or a byte budget, or when
/// a field the projection reads is missing.
pub fn project_workflow(plan: &Json, today: PolicyDate) -> Result<Outcome> {
    let problems = validate_resolved_plan(plan, today, false);
    if let Some(problem) = problems.first() {
        return Err(PlanError::runtime(format!(
            "the plan to project is invalid: {problem}"
        )));
    }
    let Some(carried) = plan.as_object() else {
        return Err(PlanError::runtime(
            "the plan to project is invalid: a resolved plan must be a JSON object",
        ));
    };
    let mut projected = carried.clone();
    let rows = attach_rows(&projected)?;
    projected.insert("rows", rows);
    let cells = objects(array(&projected, "cells")?, "cells")?;
    let mut gating = Vec::new();
    for entry in objects(array(&projected, "packages")?, "packages")? {
        if truthy(field(&entry, "gates")?) && !entry.get("reporting_only").is_some_and(truthy) {
            gating.push(entry);
        }
    }
    let environments = objects(array(&projected, "environments")?, "environments")?;
    // Optional in the plan contract: a valid plan without it has none.
    let rejections = match projected.get("evidence_rejections") {
        None => Vec::new(),
        Some(_) => string_list(array(&projected, "evidence_rejections")?, "evidence_rejections")?,
    };
    let full_scope = field(&projected, "full_scope")?
        .as_bool()
        .is_some_and(|value| value);
    let outcomes = outcome_fields(&cells, &gating, full_scope, &environments, &rejections)?;
    update(&mut projected, outcomes);
    let accounting = guard_owner_accounting(&projected)?;
    update(&mut projected, accounting);
    let stdout = legacy_scope_document(&projected)?;
    Ok(Outcome {
        plan: Json::Object(projected),
        stdout: Json::Object(stdout),
        diagnostics: Vec::new(),
        exclusion_expiries: Vec::new(),
        withheld: None,
    })
}

/// Whether `cell` runs anything through Cargo (`cell_contract.cargo_work`).
///
/// A `companions_only` test-tier cell never does: it has no build, profile,
/// filter, or target kinds, so it needs no producer, toolchain, or nextest. A
/// `companions_only` lint cell does only when an attachment is an ordinary
/// suite (the archive-path guard compiles and runs a nextest binary); one
/// whose every attachment is a `maintenance` check runs Bash alone. Every
/// other cell does. Keep in step with `scripts/ci/cell_contract.py`.
pub fn runs_cargo(cell: &Object) -> bool {
    if !cell.get("companions_only").is_some_and(truthy) {
        return true;
    }
    if cell
        .get("gate")
        .and_then(Json::as_str)
        .is_some_and(|gate| BUILD_GATES.contains(&gate))
    {
        return false;
    }
    cell.get("companions")
        .and_then(Json::as_array)
        .is_some_and(|companions| {
            companions.iter().any(|companion| {
                companion
                    .as_object()
                    .is_none_or(|record| !record.contains("maintenance"))
            })
        })
}

/// `dict.update`: every member of `fields` set on `target`, an existing key
/// keeping its position.
pub fn update(target: &mut Object, fields: Object) {
    for (key, value) in fields.iter() {
        target.insert(&key.to_string_lossy(), value.clone());
    }
}

/// A nested area name spelled so it can be a GitHub artifact name
/// (`area_slug`): `/` is rejected there. Presentation only; every stored
/// record carries the real area.
pub fn area_slug(area: &str) -> String {
    area.replace('/', "--")
}

/// The rollup-facing shape of one impacted package's record (`policy_record`).
///
/// `testing` is the reference's `"test" in gates`: without it the record
/// declares no tiers and no companion suites, so evidence a skipped test job
/// never produced does not roll up as missing. `gates` is `false` exactly when
/// the record carries an `exclusion`, which is then appended.
///
/// # Errors
///
/// A runtime error when the record lacks a member the shape reads.
pub fn policy_record(record: &Object, testing: bool) -> Result<Object> {
    let companions = string_list(array(record, "companion_suites")?, "companion_suites")?;
    let mut shaped = Object::new();
    shaped.insert("package", field(record, "package")?.clone());
    shaped.insert("area", field(record, "area")?.clone());
    shaped.insert("gates", !record.contains("exclusion"));
    shaped.insert(
        "tiers",
        if testing {
            field(record, "tiers")?.clone()
        } else {
            Json::Array(Vec::new())
        },
    );
    shaped.insert("l2_backends", field(record, "l2_backends")?.clone());
    shaped.insert(
        "companion_suites",
        if testing {
            field(record, "companion_suites")?.clone()
        } else {
            Json::Array(Vec::new())
        },
    );
    let lint = companion_records(&companions, LINT_ENVIRONMENT, "lint");
    shaped.insert(
        "lint_companion_suites",
        Json::Array(
            lint.iter()
                .filter_map(|entry| entry.get("name").cloned())
                .collect(),
        ),
    );
    if let Some(exclusion) = record.get("exclusion") {
        shaped.insert("exclusion", exclusion.clone());
    }
    Ok(shaped)
}

/// The `scope.json` projection of a resolved plan (`legacy_scope_document`).
///
/// Byte-compatible member order with the reference's dict literal. The plan is
/// its only input. `scheduled_areas` are the areas owning at least one gating,
/// dispatched package, scheduled even when every cell is reused; a
/// `reporting_only` package is projected nowhere. `area_rows` is recomputed by
/// [`row_sets`] rather than read from the plan's `rows`. Members carried from
/// the plan (`areas`, `flags`, each build's `consumers`) keep the plan's own
/// member order, so a plan loaded from canonical text projects them sorted.
///
/// # Errors
///
/// A runtime error when a field the projection reads is missing.
pub fn legacy_scope_document(plan: &Object) -> Result<Object> {
    let mut dispatched = Vec::new();
    for entry in objects(array(plan, "packages")?, "packages")? {
        if !entry.get("reporting_only").is_some_and(truthy) {
            dispatched.push(entry);
        }
    }
    let mut scheduled = BTreeSet::new();
    for entry in &dispatched {
        if truthy(field(entry, "gates")?) {
            scheduled.insert(str_field(entry, "area")?.to_owned());
        }
    }
    let owners = build_owner_matrix(plan)?;
    let slices = build_slices(&owners)?;

    let mut document = Object::new();
    document.insert(
        "packages",
        Json::Array(
            dispatched
                .iter()
                .map(|entry| field(entry, "package").cloned())
                .collect::<Result<_>>()?,
        ),
    );
    document.insert("areas", field(plan, "areas")?.clone());
    document.insert("scheduled_areas", strings(&scheduled));
    document.insert("area_rows", row_sets(plan)?);
    let mut slugs = Object::new();
    for area in &scheduled {
        slugs.insert(area, area_slug(area));
    }
    document.insert("area_slugs", slugs);
    for name in [
        "source_packages",
        "reverse_dependencies",
        "full_scope",
        "full_scope_gates",
        "change_class",
        "preflight_os",
        "preflight_reason",
    ] {
        document.insert(name, field(plan, name)?.clone());
    }
    let mut policy = Vec::new();
    for entry in &dispatched {
        policy.push(Json::Object(policy_record(
            entry,
            truthy(field(entry, "tiers")?),
        )?));
    }
    document.insert("policy", policy);
    document.insert(
        "build_owners",
        Json::Array(owners.into_iter().map(Json::Object).collect()),
    );
    let mut artifacts = Vec::new();
    let mut runners = Object::new();
    for entry in &slices {
        let artifact = field(entry, "artifact")?;
        artifacts.push(artifact.clone());
        let key = artifact
            .as_str()
            .ok_or_else(|| PlanError::runtime("a build record's 'artifact' is not a string"))?;
        runners.insert(key, field(entry, "runner")?.clone());
    }
    document.insert(
        "build_slices",
        Json::Array(slices.into_iter().map(Json::Object).collect()),
    );
    document.insert("build_artifacts", artifacts);
    document.insert("build_runners", runners);
    document.insert("job_estimate", field(plan, "job_estimate")?.clone());
    document.insert("flags", field(plan, "flags")?.clone());
    Ok(document)
}

/// A member the projection reads; its absence is the reference's `KeyError`.
pub(crate) fn field<'a>(object: &'a Object, key: &str) -> Result<&'a Json> {
    object
        .get(key)
        .ok_or_else(|| PlanError::runtime(format!("KeyError: '{key}'")))
}

pub(crate) fn str_field<'a>(object: &'a Object, key: &str) -> Result<&'a str> {
    field(object, key)?
        .as_str()
        .ok_or_else(|| PlanError::runtime(format!("the plan's '{key}' is not a string")))
}

pub(crate) fn array<'a>(object: &'a Object, key: &str) -> Result<&'a [Json]> {
    field(object, key)?
        .as_array()
        .ok_or_else(|| PlanError::runtime(format!("the plan's '{key}' is not a list")))
}

/// The members of a list that must hold only objects, cloned.
pub(crate) fn objects(items: &[Json], key: &str) -> Result<Vec<Object>> {
    items
        .iter()
        .map(|item| {
            item.as_object().cloned().ok_or_else(|| {
                PlanError::runtime(format!("an entry of the plan's '{key}' is not an object"))
            })
        })
        .collect()
}

pub(crate) fn string_list(items: &[Json], key: &str) -> Result<Vec<String>> {
    items
        .iter()
        .map(|item| {
            item.as_str().map(str::to_owned).ok_or_else(|| {
                PlanError::runtime(format!("an entry of the plan's '{key}' is not a string"))
            })
        })
        .collect()
}

/// Python's `repr` of a string, as the reference's `{area!r}` renders it.
pub(crate) fn py_repr(text: &str) -> String {
    let quote = if text.contains('\'') && !text.contains('"') {
        '"'
    } else {
        '\''
    };
    let mut rendered = String::with_capacity(text.len() + 2);
    rendered.push(quote);
    for character in text.chars() {
        match character {
            '\\' => rendered.push_str("\\\\"),
            '\n' => rendered.push_str("\\n"),
            '\r' => rendered.push_str("\\r"),
            '\t' => rendered.push_str("\\t"),
            other if other == quote => {
                rendered.push('\\');
                rendered.push(other);
            }
            other if (other as u32) < 0x20 || other as u32 == 0x7f => {
                rendered.push_str(&format!("\\x{:02x}", other as u32));
            }
            other => rendered.push(other),
        }
    }
    rendered.push(quote);
    rendered
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn py_repr_matches_python_quoting() {
        assert_eq!(py_repr("huge"), "'huge'");
        assert_eq!(py_repr("it's"), "\"it's\"");
        assert_eq!(py_repr("a'b\"c"), "'a\\'b\"c'");
        assert_eq!(py_repr("a\\b\n"), "'a\\\\b\\n'");
    }
}
