//! Dispatch rows and their output budgets (`row_sets`,
//! `enforce_output_budgets`, `attach_rows`).

use crate::doc::{Json, Object, canonical};
use crate::error::{PlanError, Result};
use crate::tables::{AREA_ROW_SET_BUDGET, MATRIX_LIMIT, TOTAL_ROW_SET_BUDGET};

use super::{ROW_SET_NAMES, array, field, objects, py_repr, str_field};

/// The plan's dispatch rows, refused before they can be carried when over
/// budget (`attach_rows`): [`row_sets`] then [`enforce_output_budgets`].
///
/// # Errors
///
/// As [`row_sets`] and [`enforce_output_budgets`].
pub fn attach_rows(plan: &Object) -> Result<Object> {
    let rows = row_sets(plan)?;
    enforce_output_budgets(&rows)?;
    Ok(rows)
}

/// The area-local dispatch rows the hosted matrices expand (`row_sets`).
///
/// Returns `{area: {test, check, lint, wsl, has_test_rows, has_check_rows,
/// has_lint_rows, has_wsl_rows}}` with one key per `plan.areas` record in that
/// order, executing or not. Each executing cell of a listed area becomes one
/// `{package, gate, environment, runner}` row: every `wsl2-ubuntu` cell in
/// `wsl`, a `check` or `lint` gate in its own set, any other gate in `test`;
/// each set sorted by `(package, gate, environment)`. A cell of an unlisted
/// area is skipped (the validator refuses such a plan).
///
/// # Errors
///
/// A runtime error when the plan lacks `environments`, `areas`, `cells`, or a
/// cell member the rows read.
pub fn row_sets(plan: &Object) -> Result<Object> {
    let mut runners = Object::new();
    for entry in array(plan, "environments")? {
        if let Some(entry) = entry.as_object() {
            runners.insert(str_field(entry, "name")?, field(entry, "runner")?.clone());
        }
    }
    let mut areas: Vec<(String, [Vec<Object>; 4])> = Vec::new();
    for entry in objects(array(plan, "areas")?, "areas")? {
        let area = str_field(&entry, "area")?.to_owned();
        match areas.iter_mut().find(|(name, _)| *name == area) {
            Some((_, sets)) => *sets = Default::default(),
            None => areas.push((area, Default::default())),
        }
    }

    for cell in array(plan, "cells")? {
        let cell = cell
            .as_object()
            .ok_or_else(|| PlanError::runtime("an entry of the plan's 'cells' is not an object"))?;
        if field(cell, "execution")?.as_str() != Some("execute") {
            continue;
        }
        let area = str_field(cell, "area")?;
        let Some((_, sets)) = areas.iter_mut().find(|(name, _)| name == area) else {
            continue;
        };
        let environment = str_field(cell, "environment")?;
        let gate = str_field(cell, "gate")?;
        let index = if environment == "wsl2-ubuntu" {
            3
        } else if gate == "check" {
            1
        } else if gate == "lint" {
            2
        } else {
            0
        };
        let mut row = Object::new();
        row.insert("package", field(cell, "package")?.clone());
        row.insert("gate", gate);
        row.insert("environment", environment);
        row.insert(
            "runner",
            runners
                .get(environment)
                .cloned()
                .unwrap_or_else(|| Json::string(environment)),
        );
        sets[index].push(row);
    }

    let mut document = Object::new();
    for (area, mut sets) in areas {
        let mut members = Object::new();
        for set in &mut sets {
            set.sort_by(|left, right| row_key(left).cmp(&row_key(right)));
        }
        for (name, set) in ROW_SET_NAMES.iter().zip(&sets) {
            members.insert(
                name,
                Json::Array(set.iter().cloned().map(Json::Object).collect()),
            );
        }
        for (name, set) in ROW_SET_NAMES.iter().zip(&sets) {
            members.insert(&format!("has_{name}_rows"), !set.is_empty());
        }
        document.insert(&area, members);
    }
    Ok(document)
}

fn row_key(row: &Object) -> (&str, &str, &str) {
    let text = |key: &str| row.get(key).and_then(Json::as_str).unwrap_or_default();
    (text("package"), text("gate"), text("environment"))
}

/// Refuses row sets that cannot be carried (`enforce_output_budgets`), whole
/// and never truncated.
///
/// Areas are checked in sorted order: first each set against
/// [`MATRIX_LIMIT`], then the area's canonical serialization against
/// [`AREA_ROW_SET_BUDGET`]; finally the whole document's canonical
/// serialization against [`TOTAL_ROW_SET_BUDGET`]. Sizes are the length of
/// `schema.canonical` (sorted keys, tight separators, ASCII-escaped), so
/// characters and bytes agree.
///
/// # Errors
///
/// A runtime error with the reference's message naming the exceeded ceiling.
pub fn enforce_output_budgets(rows: &Object) -> Result<()> {
    for (area, document) in rows.sorted() {
        let area = area.to_string_lossy();
        let empty = Object::new();
        let members = document.as_object().unwrap_or(&empty);
        for name in ROW_SET_NAMES {
            let count = members
                .get(name)
                .and_then(Json::as_array)
                .map_or(0, <[Json]>::len);
            if count > MATRIX_LIMIT {
                return Err(PlanError::runtime(format!(
                    "area {} dispatches {count} {name} rows, over GitHub's {MATRIX_LIMIT}-job matrix \
                     ceiling; the area must be split before it can be scheduled",
                    py_repr(&area)
                )));
            }
        }
        let size = canonical(document).len();
        if size > AREA_ROW_SET_BUDGET {
            return Err(PlanError::runtime(format!(
                "area {} serializes {size} bytes of dispatch rows, over the {AREA_ROW_SET_BUDGET}-byte \
                 per-area output budget; the rows are refused whole rather than truncated",
                py_repr(&area)
            )));
        }
    }
    let total = canonical(&Json::Object(rows.clone())).len();
    if total > TOTAL_ROW_SET_BUDGET {
        return Err(PlanError::runtime(format!(
            "the plan serializes {total} bytes of dispatch rows across {} areas, over the \
             {TOTAL_ROW_SET_BUDGET}-byte scope output budget; the rows are refused whole rather than truncated",
            rows.len()
        )));
    }
    Ok(())
}
