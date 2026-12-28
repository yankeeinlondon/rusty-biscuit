//! The policy the planner reads: the environment table, the skip baseline,
//! sidecars, package CI declarations, the suite registry, and the build
//! key's repository inputs.
//!
//! Ported from the retired Python planner: `validate_expiry`, `load_skip_policy`,
//! `applicable_skip_entries`, `load_environments`, the build-contract
//! validators, `build_contract`, `archive_producers`, `producer_of`,
//! `native_environments`, `capability`, `capability_gap`, `backend_hostable`,
//! `companion_counts_problems`, `validate_suite_registry`,
//! `validate_native_map`, `validate_package_ci`, `load_sidecars`,
//! `validate_archive_includes`, `validate_sidecars`, `validate_source_inputs`,
//! `package_ci_policy`, `missing_tier_sidecars`, `package_area`,
//! `just_sources`, `companion_records`, `rust_channel`, `lockfile_digest`,
//! and `release_eligible_packages`.
//!
//! Error text is the reference's, including Python's `repr` quoting, so a
//! refusal compares byte for byte with the frozen corpus.

mod baseline;
mod environments;
mod package;
pub(crate) mod pyfmt;
mod suites;
mod toolchain;

pub use baseline::{applicable_skip_entries, load_skip_policy};
pub use environments::{
    ENVIRONMENTS_TABLE, backend_hostable, build_contract, capability_gap, load_environments, native_environments,
    validate_build_contracts,
};
pub use package::{
    just_sources, load_sidecars, missing_tier_sidecars, package_ci_policy, validate_archive_includes, validate_native_map,
    validate_just_recipes, validate_package_ci, validate_sidecars, validate_source_inputs,
};
pub use suites::{companion_counts_problems, ownership_problems, validate_suite_registry};
pub use toolchain::{lockfile_digest, package_area, release_eligible_packages, rust_channel};

use evidence_client::plan_contract::PolicyDate;

use crate::doc::{Json, Object, ObjectExt};
use crate::error::{PlanError, Result};
use crate::host::Workspace;

/// Validates a time-bounded policy date (`validate_expiry`): an ISO
/// `YYYY-MM-DD` string that is not before `today`, so a bound is valid
/// through the day it names.
///
/// # Errors
///
/// A runtime error naming `label`, `field`, and the date when the value is
/// not a string, not a date, or already past.
pub fn validate_expiry(label: &str, field: &str, value: &Json, today: PolicyDate) -> Result<()> {
    let Some(text) = value.as_str() else {
        return Err(PlanError::runtime(format!(
            "{label} field '{field}' must be an ISO date string (YYYY-MM-DD)"
        )));
    };
    let Some(expiry) = PolicyDate::parse(text) else {
        return Err(PlanError::runtime(format!(
            "{label} field '{field}' must be an ISO date (YYYY-MM-DD), got '{text}'"
        )));
    };
    if expiry < today {
        return Err(PlanError::runtime(format!(
            "{label} field '{field}' expired on {text}. Close the item, or move the date out with a fresh \
             justification — a lapsed bound is a permanent exclusion wearing a temporary label."
        )));
    }
    Ok(())
}

/// A repository-relative path under the checkout root, as the reference's
/// messages show `root / path`.
pub(crate) fn display_path(workspace: &dyn Workspace, relative: &str) -> String {
    relative
        .split('/')
        .fold(workspace.root().to_path_buf(), |path, part| path.join(part))
        .display()
        .to_string()
}

/// Every environment that produces an archive its consumers execute: each
/// one whose `build` declares `executes` (`archive_producers`).
pub fn archive_producers(environments: &[Object]) -> std::collections::BTreeSet<String> {
    environments
        .iter()
        .filter(|environment| {
            environment
                .object_of("build")
                .is_some_and(|build| build.contains("executes"))
        })
        .filter_map(|environment| environment.str_of("name").map(str::to_owned))
        .collect()
}

/// Whether an environment can host a capability, boolean or governed object
/// (`capability`).
///
/// # Errors
///
/// A runtime error when the environment does not declare the capability;
/// [`load_environments`] guarantees every known capability is declared.
pub fn capability(environment: &Object, name: &str) -> Result<bool> {
    let value = environment
        .object_of("capabilities")
        .and_then(|capabilities| capabilities.get(name))
        .ok_or_else(|| PlanError::runtime(format!("KeyError: '{name}'")))?;
    Ok(match value {
        Json::Bool(value) => *value,
        Json::Object(governed) => governed.get("available").is_some_and(truthy),
        other => truthy(other),
    })
}

/// Python truthiness of a JSON value.
pub fn truthy(value: &Json) -> bool {
    match value {
        Json::Null => false,
        Json::Bool(value) => *value,
        Json::Number(number) => number.as_f64() != 0.0,
        Json::String(text) => !text.is_empty(),
        Json::Array(items) => !items.is_empty(),
        Json::Object(object) => !object.is_empty(),
    }
}

/// The environment that compiles for `execution` (`producer_of`).
///
/// # Errors
///
/// A runtime error when no producer claims `execution`.
pub fn producer_of(environments: &[Object], execution: &str) -> Result<String> {
    for environment in environments {
        let claims = environment
            .object_of("build")
            .and_then(|build| build.array_of("executes"))
            .is_some_and(|executes| executes.iter().any(|item| item.as_str() == Some(execution)));
        if claims {
            return Ok(environment.require_str("name")?.to_owned());
        }
    }
    Err(PlanError::runtime(format!(
        "no environment in the plan's table declares it executes '{execution}'"
    )))
}

/// The registry records one `{environment, gate}` cell must run
/// (`companion_records`), one per attached suite, sorted by name and
/// deduplicated.
///
/// A companion attaches only to the one environment it declares, and to the
/// lint gate only through its `lint_recipe`. Each record carries `name`,
/// `recipe` (the command for this gate), `environment`, and `counts`; with
/// no counts strategy it carries `counts_reason`, otherwise `counts_args`. A
/// lint half never expects counts: a linter has no test cardinality. A
/// maintenance suite attaches to each gate and environment it registers, with
/// [`crate::maintenance::companion_record`]'s shape.
pub fn companion_records(names: &[String], environment: &str, gate: &str) -> Vec<Object> {
    let command_field = if gate == "lint" { "lint_recipe" } else { "recipe" };
    let unique: std::collections::BTreeSet<&str> = names.iter().map(String::as_str).collect();
    let registry = crate::tables::suite_registry();
    let mut records = Vec::new();
    for name in unique {
        let Some(entry) = registry.get(name).and_then(Json::as_object) else {
            continue;
        };
        if entry.str_of("kind") == Some(crate::maintenance::MAINTENANCE_KIND) {
            if let Some(record) =
                crate::maintenance::suite(name).and_then(|suite| crate::maintenance::companion_record(suite, environment, gate))
            {
                records.push(record);
            }
            continue;
        }
        if entry.str_of("kind") != Some("companion") || entry.str_of("environment") != Some(environment) {
            continue;
        }
        let Some(command) = entry.get(command_field).filter(|command| truthy(command)) else {
            continue;
        };
        let strategy = if gate == "lint" {
            Json::Null
        } else {
            entry.get("counts").cloned().unwrap_or(Json::Null)
        };
        let mut record = Object::new();
        record.insert("name", name);
        record.insert("recipe", command.clone());
        record.insert("environment", environment);
        record.insert("counts", strategy.clone());
        if strategy.is_null() {
            let reason = if gate == "lint" {
                Json::string("a lint gate reports no test counts")
            } else {
                entry.get("counts_reason").cloned().unwrap_or_else(|| Json::string(""))
            };
            record.insert("counts_reason", reason);
        } else {
            record.insert("counts_args", entry.get("counts_args").cloned().unwrap_or(Json::Null));
        }
        records.push(record);
    }
    records
}
