//! Selection: which cells a change requires.
//!
//! Ported from the retired Python planner's `calculate_scope` and everything it
//! schedules with: `package_cells`, `schedule_environments`,
//! `producing_environments`, `derive_build_records`, the post-merge anchor
//! and policy-delta rules, release readiness and comparison, and `main`'s
//! request handling.

pub mod anchors;
pub mod builds;
pub mod cells;
pub mod changes;
pub mod portability;
pub mod readers;
pub mod release;
pub mod schedule;
pub mod scope;
pub mod test_code;

use std::collections::BTreeSet;

use evidence_client::plan_contract::{RESOLVED_PLAN_SCHEMA_VERSION, validate_resolved_plan};

use crate::context::Unpublishable;
use crate::diff::{ChangedPaths, git_changes};
use crate::discovery::{load_metadata, validate_no_shadow_workspaces, workspace_packages};
use crate::doc::{Json, ObjectExt};
use crate::error::{PlanError, Result};
use crate::host::{Tools, Workspace};
use crate::policy::{ENVIRONMENTS_TABLE, load_environments, package_ci_policy, release_eligible_packages};
use crate::projection::legacy_scope_document;
use crate::request::{Outcome, SelectRequest};
use crate::selection::anchors::{coverage_anchor_groups, full_recovery_anchor_input};
use crate::selection::readers::{load_input, read_accepted_cells, read_evidence_rejections, read_package_list, read_release_packages};
use crate::selection::release::{ComparisonRequest, Narrowed, release_comparison, release_diff};
use crate::selection::scope::{ScopeInputs, ScopePlan, calculate_scope};
use crate::tables::TEST_INPUT_ENVIRONMENT;

/// Resolves the plan a selection request asks for: `main`'s branch without
/// `--apply-to` (an [`crate::request::Request::Apply`] goes to
/// [`crate::apply_carried_evidence`] instead).
///
/// The request's files are read in `main`'s order (release packages,
/// accepted cells, evidence rejections), then the environment table,
/// metadata, and package policy; then the anchors (read, or synthesized for
/// `--full-recovery-anchors`) and the release comparison. A release
/// comparison with no anchors and a known base replaces the request's change
/// lists with the committed diff, and a conforming one narrows it
/// ([`release_diff`]) while the change inventory keeps the untrimmed lists.
/// The comparison is recorded as the plan's `release_comparison` and the
/// plan validated again.
///
/// [`Outcome::stdout`] is the plan itself with `--resolved-plan` or a
/// release-packages file (the legacy projection drops `release_scope`),
/// otherwise its legacy scope document. [`Outcome::diagnostics`] holds what
/// the reference prints to stderr. [`Outcome::exclusion_expiries`] is every
/// member's time-bounded exclusion, selected or not, for the selection claim
/// ([`crate::context::selection_claim`]); it never reaches the plan.
///
/// Departures: `--artifact-repo` is accepted but no report probe is made
/// (its only reader is the retired notes authority), and the notes
/// authority blocks every inherited cell
/// ([`crate::selection::anchors::inherited_blockers`]).
///
/// # Errors
///
/// [`crate::PlanError::Usage`] for a refused request and
/// [`crate::PlanError::Runtime`] for an invalid input or tool failure, with
/// the reference's messages. Nothing is returned on error, so no plan is
/// written.
pub fn select(request: &SelectRequest, workspace: &dyn Workspace, tools: &dyn Tools) -> Result<Outcome> {
    request.validate()?;
    let today = request.policy_date()?;
    let root = workspace.root();
    let release_packages = match &request.release_packages {
        Some(bytes) => {
            let source = request.release_packages_source.as_deref().unwrap_or("release packages");
            Some(read_release_packages(source, bytes)?)
        }
        None => None,
    };
    let accepted_cells = request.accepted_cells.as_deref().map(read_accepted_cells).transpose()?.unwrap_or_default();
    let evidence_rejections =
        request.evidence_rejections.as_deref().map(read_evidence_rejections).transpose()?.unwrap_or_default();
    let listed = |what, bytes: &Option<Vec<u8>>| -> Result<Vec<String>> {
        Ok(bytes.as_deref().map(|bytes| read_package_list(what, bytes)).transpose()?.unwrap_or_default())
    };
    let restored = listed(readers::REDUCED_PACKAGES, &request.reduced_packages)?;
    let restored_lint = listed(readers::LINT_PACKAGES, &request.lint_packages)?;

    let environments = load_environments(workspace, ENVIRONMENTS_TABLE, today)?;
    let runner_labels: BTreeSet<String> =
        environments.iter().filter_map(|environment| environment.str_of("runner").map(str::to_owned)).collect();
    let metadata = load_metadata(workspace, tools)?;
    validate_no_shadow_workspaces(&metadata, workspace)?;
    let packages = workspace_packages(&metadata)?;
    let policy = package_ci_policy(packages.iter().map(|(_, record)| record), &runner_labels, workspace, today)?;
    let exclusion_expiries = crate::context::exclusion_expiries(&policy);

    let mut groups = None;
    if request.anchors.is_some() || request.full_recovery_anchors.is_some() {
        let document = match &request.anchors {
            Some(bytes) => load_input(bytes)?,
            None => full_recovery_anchor_input(
                &environments,
                request.event.as_deref(),
                request.proven_event.as_deref(),
                (!restored.is_empty() || !restored_lint.is_empty()).then_some(TEST_INPUT_ENVIRONMENT),
                request.full_recovery_anchors.as_deref().unwrap_or_default(),
            )?,
        };
        groups = Some(coverage_anchor_groups(&document, &request.head, root, tools)?);
    }

    let mut changes = ChangedPaths {
        changed: request.files.clone(),
        deleted: request.deleted.clone(),
        renamed_from: request.renamed_from.clone(),
    };
    if request.release_comparison.is_some() && groups.is_none() && request.base != crate::NULL_OID {
        changes = git_changes(&request.base, &request.head, root, tools)?;
    }
    let mut diagnostics = Vec::new();
    let comparison = match &request.release_comparison {
        Some(bytes) => {
            let comparing = ComparisonRequest {
                comparison: bytes,
                guard: request.release_guard.as_deref().unwrap_or_default(),
                base: &request.base,
                head: &request.head,
                event: request.event.as_deref(),
            };
            release_comparison(&comparing, workspace, tools, &packages, &policy, &mut diagnostics)?
        }
        None => None,
    };
    let untrimmed = (changes.changed.clone(), changes.deleted.clone());
    let applied = release_diff(
        comparison.as_ref(),
        request.all,
        request.event.as_deref(),
        &request.base,
        &mut changes,
        groups.as_mut(),
        root,
        tools,
    )?;
    let release_eligible = match release_packages {
        Some(_) => release_eligible_packages(workspace)?,
        None => BTreeSet::new(),
    };
    let inputs = ScopeInputs {
        files: changes.changed,
        force_all: request.all,
        accepted_cells,
        accepted_environments: request.accepted_environments.clone(),
        prohibitions: request.prohibitions.clone(),
        evidence_rejections,
        base: request.base.clone(),
        head: request.head.clone(),
        event: request.event.clone(),
        all_environments: request.all_environments,
        proven_event: request.proven_event.clone(),
        deleted: changes.deleted,
        renamed_from: changes.renamed_from,
        coverage_groups: groups,
        release_packages: release_packages.clone(),
        release_eligible,
        plan_generation: request.plan_generation.unwrap_or(RESOLVED_PLAN_SCHEMA_VERSION),
        selected_environments: (!request.environments.is_empty()).then(|| request.environments.clone()),
        inventory_changes: comparison.as_ref().map(|_| untrimmed),
        restored,
        restored_lint,
    };
    let ScopePlan { mut plan, withheld } =
        calculate_scope(&inputs, today, &metadata, &environments, &policy, workspace, tools, &mut diagnostics)?;
    if let Some(mut comparison) = comparison {
        let planned: BTreeSet<String> = plan
            .array_of("environments")
            .unwrap_or_default()
            .iter()
            .filter_map(|environment| environment.as_object()?.str_of("name").map(str::to_owned))
            .collect();
        let applied: Vec<String> = match applied {
            Narrowed::All => planned.into_iter().collect(),
            Narrowed::Environments(names) => planned.into_iter().filter(|name| names.contains(name)).collect(),
        };
        comparison.insert("applied_environments", crate::doc::strings(&applied));
        plan.insert("release_comparison", comparison);
        let problems = validate_resolved_plan(&Json::Object(plan.clone()), today, false);
        if !problems.is_empty() {
            return Err(PlanError::Runtime(format!(
                "invalid release comparison projection: {}",
                problems.join("; ")
            )));
        }
    }
    let stdout = if request.resolved_plan || release_packages.is_some() {
        Json::Object(plan.clone())
    } else {
        Json::Object(legacy_scope_document(&plan)?)
    };
    let withheld = withheld.map(|_| Unpublishable::AnalysisUnavailable);
    Ok(Outcome { plan: Json::Object(plan), stdout, diagnostics, exclusion_expiries, withheld })
}

/// `parse_args`' combination checks.
///
/// # Errors
///
/// [`crate::PlanError::Usage`] with the reference's message.
pub fn validate_request(request: &SelectRequest) -> Result<()> {
    readers::validate_request(request)
}
