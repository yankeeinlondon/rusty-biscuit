//! Applying verified evidence to a carried plan (`apply_accepted_cells`).
//!
//! The carried plan is the selection: nothing here reads a checkout, an
//! environment table, or package policy. Evidence may only change a reusable
//! cell's execution; every cell-derived field is then recomputed from the
//! cells.

use std::collections::BTreeMap;

use evidence_client::plan_contract::fields::BLOCKING_EVIDENCE_FIELDS;
use evidence_client::plan_contract::{PolicyDate, validate_resolved_plan};

use crate::doc::{Json, Object, ObjectExt};
use crate::error::{PlanError, Result};
use crate::policy::truthy;
use crate::projection::{
    attach_rows, field, guard_owner_accounting, legacy_scope_document, outcome_fields, update,
};
use crate::request::{ApplyRequest, Outcome};
use crate::selection::builds::prune_build_records;
use crate::selection::cells::{
    Accepted, CellKey, accepted_passes, cell_evidence, cell_key, credit_clippy, direct_lint_evidence, mark_known_failure,
    mark_reused, narrowing_of, partial_lints, whole_environment_evidence,
};
use crate::selection::readers::{
    load_input, read_accepted_cells, read_blocking_evidence, read_evidence_rejections, read_known_failures,
};

/// The evidence one application overlays, already read and validated
/// against the carried plan by the request readers.
#[derive(Debug, Clone, Copy, Default)]
pub struct AppliedEvidence<'a> {
    /// `read_accepted_cells`; only `outcome: "pass"` entries satisfy a cell,
    /// and a `command-pass` entry its Clippy alone ([`credit_clippy`]).
    pub accepted_cells: &'a [Json],
    /// `read_evidence_rejections`; recorded as the plan's
    /// `evidence_rejections`, replacing the carried ones.
    pub evidence_rejections: &'a [String],
    /// `--accepted-environment` names ([`whole_environment_evidence`]).
    pub accepted_environments: &'a [String],
    /// `read_known_failures`: verified post-merge failures of this plan.
    pub known_failures: &'a [Json],
    /// `read_blocking_evidence`: the verifier's blocking dispositions.
    pub blocking_evidence: &'a [Json],
}

/// The carried plan with verified evidence applied, selection untouched
/// (`apply_accepted_cells`).
///
/// Only a `reusable` cell whose state is `pending` or `prohibited` changes. A
/// blocking disposition is decided first: kind `failure` omits the cell as a
/// `known-failure`, kind `conflict` leaves an executing cell executing with
/// the disposition attached. Then a known failure carrying the cell's own
/// `test_filter` omits it, and otherwise passing evidence under the plan's
/// generation reuses it ([`cell_evidence`]). A lint cell that no disposition
/// blocks and whose Clippy alone is proved keeps only its other suites
/// ([`credit_clippy`]), reusable or not. The builds are pruned, then
/// `rows`, the outcome fields, and the guard-owner accounting are recomputed,
/// in that order. `plan` is not modified.
///
/// # Errors
///
/// A runtime error with the validator's first problem when `plan` is
/// invalid; one beginning `scope-schema:` when `plan_generation` names
/// another generation; or as [`accepted_passes`] and the projections.
pub fn apply_accepted_cells(
    plan: &Json,
    evidence: &AppliedEvidence<'_>,
    plan_generation: Option<u32>,
    today: PolicyDate,
) -> Result<Json> {
    let accepted = accepted_passes(evidence.accepted_cells)?;
    let whole_environments = whole_environment_evidence(evidence.accepted_environments);
    let partial = partial_lints(evidence.accepted_cells.iter().filter_map(Json::as_object));
    overlay(plan, evidence, &partial, plan_generation, today, &|cell, generation| {
        cell_evidence(cell, &accepted, Some(&whole_environments), generation)
    })
}

/// The evidence that reuses one eligible cell under the plan's generation,
/// or `None` when the cell keeps its execution.
pub(crate) type ReuseSource<'a> = dyn Fn(&Object, u32) -> Result<Option<Object>> + 'a;

/// [`apply_accepted_cells`] with the reuse decision supplied by `reuse` and
/// the [`partial_lints`] by `partial`; `evidence.accepted_cells` and
/// `accepted_environments` are not read here.
pub(crate) fn overlay(
    plan: &Json,
    evidence: &AppliedEvidence<'_>,
    partial: &Accepted,
    plan_generation: Option<u32>,
    today: PolicyDate,
    reuse: &ReuseSource<'_>,
) -> Result<Json> {
    if let Some(problem) = validate_resolved_plan(plan, today, false).into_iter().next() {
        return Err(PlanError::Runtime(format!("the plan to apply evidence to is invalid: {problem}")));
    }
    let carried = plan
        .as_object()
        .ok_or_else(|| PlanError::runtime("the plan to apply evidence to is invalid: not an object"))?;
    let generation = field(carried, "schema_version")?
        .as_u64()
        .and_then(|value| u32::try_from(value).ok())
        .ok_or_else(|| PlanError::runtime("the plan's 'schema_version' is not an integer"))?;
    if let Some(required) = plan_generation
        && generation != required
    {
        return Err(PlanError::Runtime(format!(
            "scope-schema: the carried plan is version {generation}, this path requires {required}; resolve a fresh \
             plan from the admitted inputs"
        )));
    }
    let mut applied = carried.clone();
    let failures = keyed(evidence.known_failures)?;
    let blocking = keyed(evidence.blocking_evidence)?;

    let mut cells = objects_of(&applied, "cells")?;
    for cell in &mut cells {
        if direct_lint_evidence(generation)
            && let key = cell_key(cell)?
            && let Some(credit) = partial.get(&key).filter(|_| !blocking.contains_key(&key))
            && credit_clippy(cell, credit)?
        {
            continue;
        }
        if !truthy(field(cell, "reusable")?) || !matches!(field(cell, "state")?.as_str(), Some("pending" | "prohibited")) {
            continue;
        }
        let key = cell_key(cell)?;
        if let Some(disposition) = blocking.get(&key) {
            let mut typed = Object::new();
            for name in BLOCKING_EVIDENCE_FIELDS {
                typed.insert(name, field(disposition, name)?.clone());
            }
            if disposition.str_of("kind") == Some("failure") {
                mark_known_failure(cell, &typed)?;
                continue;
            }
            // A conflict is never satisfied by evidence, so no accepted pass
            // reaches the cell either way.
            if cell.str_of("execution") == Some("execute") {
                cell.insert("blocking_evidence", typed);
            }
            continue;
        }
        if let Some(failure) = failures.get(&key)
            && narrowing_of(failure) == narrowing_of(cell)
        {
            let reason = field(failure, "reason")?.clone();
            mark_reused(cell, failure);
            cell.insert("execution", "omit");
            cell.insert("state", "known-failure");
            cell.insert("failure_reason", reason);
            continue;
        }
        if let Some(found) = reuse(cell, generation)? {
            mark_reused(cell, &found);
        }
    }
    let builds = objects_of(&applied, "builds")?;
    let builds = prune_build_records(&builds, &mut cells)?;
    applied.insert("cells", Json::Array(cells.iter().cloned().map(Json::Object).collect()));
    applied.insert("builds", Json::Array(builds.into_iter().map(Json::Object).collect()));
    // Re-derived, never carried forward: a row set describing the pre-overlay
    // plan would dispatch work this document says is already satisfied.
    let rows = attach_rows(&applied)?;
    applied.insert("rows", rows);
    let mut gating = Vec::new();
    for entry in objects_of(&applied, "packages")? {
        if truthy(field(&entry, "gates")?) && !entry.get("reporting_only").is_some_and(truthy) {
            gating.push(entry);
        }
    }
    let full_scope = truthy(field(&applied, "full_scope")?);
    let environments = objects_of(&applied, "environments")?;
    let outcomes = outcome_fields(&cells, &gating, full_scope, &environments, evidence.evidence_rejections)?;
    update(&mut applied, outcomes);
    let accounting = guard_owner_accounting(&applied)?;
    update(&mut applied, accounting);
    Ok(Json::Object(applied))
}

/// Entries keyed by cell, the last repeat winning, as the reference's dict
/// comprehension over already-validated known failures and dispositions.
fn keyed(entries: &[Json]) -> Result<BTreeMap<CellKey, Object>> {
    let mut keyed = BTreeMap::new();
    for entry in entries {
        let entry = entry
            .as_object()
            .ok_or_else(|| PlanError::runtime("an evidence entry is not an object"))?;
        keyed.insert(cell_key(entry)?, entry.clone());
    }
    Ok(keyed)
}

fn objects_of(object: &Object, key: &str) -> Result<Vec<Object>> {
    field(object, key)?
        .as_array()
        .ok_or_else(|| PlanError::runtime(format!("the plan's '{key}' is not a list")))?
        .iter()
        .map(|item| {
            item.as_object()
                .cloned()
                .ok_or_else(|| PlanError::runtime(format!("an entry of the plan's '{key}' is not an object")))
        })
        .collect()
}

/// Applies accepted cells, rejections, known failures, and blocking
/// dispositions to the carried plan without reading any checkout: `main`'s
/// `--apply-to` branch.
///
/// The inputs are read in the reference's order (accepted cells, evidence
/// rejections, the carried plan, the failure decision, the blocking evidence)
/// so the first refusal is its refusal; a reader whose source path is absent
/// names its input generically. [`Outcome::stdout`] is the plan itself with
/// `resolved_plan`, otherwise its [`legacy_scope_document`]; there are no
/// diagnostics.
///
/// # Errors
///
/// A usage error for a refused flag combination, and a runtime error with the
/// reference's message when an input is invalid or the plan does not apply.
pub fn apply_carried_evidence(request: &ApplyRequest) -> Result<Outcome> {
    request.validate()?;
    let today = request.policy_date()?;
    let accepted = request.accepted_cells.as_deref().map(read_accepted_cells).transpose()?.unwrap_or_default();
    let rejections = request
        .evidence_rejections
        .as_deref()
        .map(read_evidence_rejections)
        .transpose()?
        .unwrap_or_default();
    let carried = load_input(&request.plan)?;
    let plan_text = std::str::from_utf8(&request.plan).map_err(|error| PlanError::Runtime(error.to_string()))?;
    let known_failures = match &request.failure_decision {
        Some(bytes) => {
            let source = request.failure_decision_source.as_deref().unwrap_or("failure decision");
            read_known_failures(source, bytes, plan_text, &carried)?
        }
        None => Vec::new(),
    };
    let blocking_evidence = match &request.blocking_evidence {
        Some(bytes) => {
            let source = request.blocking_evidence_source.as_deref().unwrap_or("blocking evidence");
            read_blocking_evidence(source, bytes, &carried, &accepted, today)?
        }
        None => Vec::new(),
    };
    let evidence = AppliedEvidence {
        accepted_cells: &accepted,
        evidence_rejections: &rejections,
        accepted_environments: &request.accepted_environments,
        known_failures: &known_failures,
        blocking_evidence: &blocking_evidence,
    };
    let plan = apply_accepted_cells(&carried, &evidence, request.plan_generation, today)?;
    let stdout = if request.resolved_plan {
        plan.clone()
    } else {
        let object = plan.as_object().ok_or_else(|| PlanError::runtime("the applied plan is not an object"))?;
        Json::Object(legacy_scope_document(object)?)
    };
    Ok(Outcome { plan, stdout, diagnostics: Vec::new(), exclusion_expiries: Vec::new(), withheld: None })
}
