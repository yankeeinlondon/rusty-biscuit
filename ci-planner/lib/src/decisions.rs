//! Bound evidence decisions: the only path by which verifier output changes
//! a selection.
//!
//! A [`Selection`] is a validated resolved plan held with its exact bytes.
//! [`verify_selection`] asks the evidence client to decide every cell of it,
//! in plan order, and wraps the answer in [`VerifiedDecisions`], which no
//! caller can construct or alter: it is bound to the selection's SHA-256, the
//! request context digest, the repository, scope, and head, the ordered cell
//! keys, and the gate-input policy identity. [`apply_evidence`] re-checks
//! every binding and every accepted cell's reuse eligibility before it
//! mutates anything, so a transplanted or forged result fails without effect.
//! Serialized verifier output (`--accepted-cells`) never reaches this path;
//! it remains only on the reference-compatible `--apply-to` surface
//! ([`crate::apply_carried_evidence`]).

use std::collections::BTreeMap;

use evidence_client::canonical::identity;
use evidence_client::git_inputs::ObjectId;
use evidence_client::plan_contract::{
    PolicyDate, READABLE_PLAN_SCHEMA_VERSIONS, canonical_plan, load_plan, validate_resolved_plan,
};
use evidence_client::qualification::{Plan, blocking_evidence_json};
use evidence_client::{
    CellKey, CellState, EvidenceError, RepositoryContext, Scope, VerificationRequest, VerificationResult,
};

use crate::apply::{AppliedEvidence, overlay};
use crate::doc::{Json, Object, ObjectExt};
use crate::error::{PlanError, Result};
use crate::policy::truthy;
use crate::request::Outcome;
use crate::selection::cells::{cell_key, narrowing_of, never_reusable, partial_lints};

/// A validated resolved plan and the exact bytes it was read from.
#[derive(Debug, Clone, PartialEq)]
pub struct Selection {
    bytes: Vec<u8>,
    plan: Json,
    sha256: String,
    cells: Vec<CellKey>,
}

#[allow(missing_docs)]
impl Selection {
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    pub fn plan(&self) -> &Json {
        &self.plan
    }

    pub fn sha256(&self) -> &str {
        &self.sha256
    }

    /// Every cell of the plan, in plan order: the order decisions must have.
    pub fn cells(&self) -> &[CellKey] {
        &self.cells
    }
}

/// What a verification is asked about besides the selection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerificationContext {
    pub repository: RepositoryContext,
    pub scope: Scope,
    pub head: ObjectId,
    /// The request context's digest (64 lowercase hex digits), which the
    /// receiving command recomputes from its own request.
    pub context_digest: String,
}

/// One verifier evaluation of a request; production passes the evidence
/// client's `decide`, tests a fixed result.
pub type Verifier<'a> = dyn Fn(&VerificationRequest) -> std::result::Result<VerificationResult, EvidenceError> + 'a;

/// The verifier's decisions for one selection under one context. Only
/// [`verify_selection`] constructs it, after checking the result answers the
/// request it was given.
#[derive(Debug, Clone)]
pub struct VerifiedDecisions {
    selection_sha256: String,
    context: VerificationContext,
    cells: Vec<CellKey>,
    policy_digest: String,
    result: VerificationResult,
}

impl VerifiedDecisions {
    /// The verified result, read-only.
    pub fn result(&self) -> &VerificationResult {
        &self.result
    }
}

/// Reads selection bytes as a dispatching reader does: the strict loader,
/// the readable generations, the full resolved-plan validation as of
/// `today`, and canonical form, so that one plan has exactly one byte form
/// to bind to.
///
/// # Errors
///
/// A runtime error naming the first problem.
pub fn validate_selection(bytes: &[u8], today: PolicyDate) -> Result<Selection> {
    let plan = load_plan(bytes, READABLE_PLAN_SCHEMA_VERSIONS)
        .map_err(|problem| PlanError::Runtime(format!("the selection is invalid: {}", problem.message)))?;
    if let Some(problem) = validate_resolved_plan(&plan, today, false).into_iter().next() {
        return Err(PlanError::Runtime(format!("the selection is invalid: {problem}")));
    }
    let text = canonical_plan(&plan);
    if text.as_bytes() != bytes {
        return Err(PlanError::runtime("the selection is invalid: its bytes are not the plan's canonical text"));
    }
    let mut cells = Vec::new();
    for cell in plan
        .as_object()
        .and_then(|root| root.array_of("cells"))
        .ok_or_else(|| PlanError::runtime("the selection is invalid: 'cells' is not a list"))?
    {
        let cell = cell
            .as_object()
            .ok_or_else(|| PlanError::runtime("the selection is invalid: a cell is not an object"))?;
        let (package, environment, gate) = cell_key(cell)?;
        cells.push(CellKey { package, environment, gate });
    }
    Ok(Selection { bytes: bytes.to_vec(), sha256: identity(&text), plan, cells })
}

/// Decides every cell of `selection`, in plan order, through `verifier`, and
/// binds the answer.
///
/// # Errors
///
/// A runtime error beginning `evidence-binding:` when the context is
/// malformed, the request cannot be built, the verifier fails, or its result
/// does not answer exactly this request: one decision per requested cell in
/// request order, the requested head and scope, the current gate-input
/// policy, and accepted evidence that names its own cell.
pub fn verify_selection(
    selection: &Selection,
    context: &VerificationContext,
    verifier: &Verifier<'_>,
) -> Result<VerifiedDecisions> {
    if !is_digest(&context.context_digest) {
        return Err(binding(format!(
            "the context digest {:?} is not 64 lowercase hex digits",
            context.context_digest
        )));
    }
    let plan = Plan::from_value(&selection.plan, "selection").map_err(|error| binding(error.to_string()))?;
    let request = VerificationRequest::new(
        context.repository.clone(),
        context.scope.clone(),
        context.head.clone(),
        plan,
        selection.cells.clone(),
    )
    .map_err(|error| binding(error.to_string()))?;
    let result = verifier(&request).map_err(|error| binding(format!("verification failed: {error}")))?;
    check_answers(&request, &result)?;
    Ok(VerifiedDecisions {
        selection_sha256: selection.sha256.clone(),
        context: context.clone(),
        cells: selection.cells.clone(),
        policy_digest: result.policy_digest.clone(),
        result,
    })
}

fn check_answers(request: &VerificationRequest, result: &VerificationResult) -> Result<()> {
    let cells = request.cells();
    if result.decisions.len() != cells.len() {
        return Err(binding(format!(
            "the verifier returned {} decisions for {} requested cells",
            result.decisions.len(),
            cells.len()
        )));
    }
    for (index, (decision, cell)) in result.decisions.iter().zip(cells).enumerate() {
        if &decision.cell != cell {
            return Err(binding(format!(
                "decision {index} is for {}, not the requested {}",
                label(&decision.cell),
                label(cell)
            )));
        }
        if decision.state == CellState::Accepted {
            let Some(evidence) = &decision.evidence else {
                return Err(binding(format!("the accepted decision for {} carries no evidence", label(cell))));
            };
            if cell_key(evidence).ok() != Some((cell.package.clone(), cell.environment.clone(), cell.gate.clone())) {
                return Err(binding(format!("the accepted evidence for {} names another cell", label(cell))));
            }
        }
    }
    if result.head.as_ref() != Some(request.head()) {
        return Err(binding(format!("the decisions are not for the requested head {}", request.head().0)));
    }
    if result.scope.as_ref() != Some(request.scope()) {
        return Err(binding(format!(
            "the decisions are not for the requested scope {}",
            request.scope().label()
        )));
    }
    check_policy(&result.policy_digest)?;
    for cell in result.known_failures.keys().chain(result.blocking_evidence.keys()) {
        if !cells.contains(cell) {
            return Err(binding(format!("the decisions block {}, which was not requested", label(cell))));
        }
    }
    Ok(())
}

/// The gate-input policy identity: a decision computed under another policy,
/// or carrying none, decides nothing for this planner.
fn check_policy(digest: &str) -> Result<()> {
    let current = evidence_client::git_inputs::policy_digest();
    if digest.is_empty() {
        return Err(binding("the decisions carry no gate-input policy digest".to_owned()));
    }
    if digest != current {
        return Err(binding(format!(
            "the decisions were computed under gate-input policy {digest}, not {current}"
        )));
    }
    Ok(())
}

/// Applies bound decisions to `selection`: only a cell's own
/// [`CellState::Accepted`] decision reuses it, a missing lint cell's partial
/// credit satisfies its Clippy, verified known failures and blocking
/// dispositions are overlaid as [`crate::apply::apply_accepted_cells`] does,
/// and every cell-derived field is recomputed. The plan is the stdout
/// document; there are no diagnostics. `selection` is never modified.
///
/// # Errors
///
/// A runtime error beginning `evidence-binding:`, before any mutation, when
/// `decisions` were verified against other selection bytes, another context
/// (digest, repository, scope, head), another cell order, or another
/// gate-input policy, or accept a cell the selection marks not reusable or
/// evidence of another test filter; otherwise as the overlay.
pub fn apply_evidence(
    selection: &Selection,
    context: &VerificationContext,
    decisions: &VerifiedDecisions,
    today: PolicyDate,
) -> Result<Outcome> {
    if decisions.selection_sha256 != selection.sha256 {
        return Err(binding(format!(
            "the decisions were verified against selection {}, not {}",
            decisions.selection_sha256, selection.sha256
        )));
    }
    if decisions.context.context_digest != context.context_digest {
        return Err(binding(format!(
            "the decisions were verified under context {}, not {}",
            decisions.context.context_digest, context.context_digest
        )));
    }
    if decisions.context != *context {
        return Err(binding("the decisions were verified for another repository, scope, or head".to_owned()));
    }
    if decisions.cells != selection.cells {
        return Err(binding("the decisions are not in the selection's cell order".to_owned()));
    }
    check_policy(&decisions.policy_digest)?;
    let reuse = eligible_reuse(selection, &decisions.result)?;

    let result = &decisions.result;
    let known_failures: Vec<Json> = result.known_failures.values().cloned().map(Json::Object).collect();
    let blocking_evidence = match blocking_evidence_json(result) {
        Json::Array(items) => items,
        _ => Vec::new(),
    };
    let evidence = AppliedEvidence {
        accepted_cells: &[],
        evidence_rejections: &result.rejections,
        accepted_environments: &[],
        known_failures: &known_failures,
        blocking_evidence: &blocking_evidence,
    };
    let partial = partial_lints(
        result.decisions.iter().filter(|decision| decision.state == CellState::Missing).filter_map(|decision| decision.evidence.as_ref()),
    );
    let plan = overlay(&selection.plan, &evidence, &partial, None, today, &|cell, _generation| {
        let (package, environment, gate) = cell_key(cell)?;
        Ok(reuse.get(&CellKey { package, environment, gate }).cloned())
    })?;
    Ok(Outcome { stdout: plan.clone(), plan, diagnostics: Vec::new(), exclusion_expiries: Vec::new(), withheld: None })
}

/// The evidence of each accepted decision whose cell can take it. A cell the
/// selection already decided (a gap, an omission, a reuse) keeps its state;
/// an accepted cell the selection marks not reusable, or evidence of another
/// test filter, means the decisions are not for this selection's policy.
fn eligible_reuse(selection: &Selection, result: &VerificationResult) -> Result<BTreeMap<CellKey, Object>> {
    let cells = selection
        .plan
        .as_object()
        .and_then(|root| root.array_of("cells"))
        .ok_or_else(|| PlanError::runtime("the selection's 'cells' is not a list"))?;
    let version = selection.plan.as_object().and_then(|root| root.get("schema_version")).and_then(Json::as_u64);
    let generation = version.and_then(|version| u32::try_from(version).ok()).unwrap_or_default();
    let mut reuse = BTreeMap::new();
    for (decision, cell) in result.decisions.iter().zip(cells) {
        if decision.state != CellState::Accepted {
            continue;
        }
        let cell = cell
            .as_object()
            .ok_or_else(|| PlanError::runtime("a cell of the selection is not an object"))?;
        let evidence = decision.evidence.clone().ok_or_else(|| {
            binding(format!("the accepted decision for {} carries no evidence", label(&decision.cell)))
        })?;
        if !matches!(cell.str_of("state"), Some("pending" | "prohibited")) {
            continue;
        }
        if !cell.get("reusable").is_some_and(truthy) || never_reusable(cell, generation)? {
            return Err(binding(format!(
                "the verifier accepted {}, which the selection marks not reusable",
                label(&decision.cell)
            )));
        }
        if narrowing_of(&evidence) != narrowing_of(cell) {
            return Err(binding(format!(
                "the accepted evidence for {} carries another test filter",
                label(&decision.cell)
            )));
        }
        reuse.insert(decision.cell.clone(), evidence);
    }
    Ok(reuse)
}

fn binding(message: String) -> PlanError {
    PlanError::Runtime(format!("evidence-binding: {message}"))
}

fn label(cell: &CellKey) -> String {
    format!("{}/{}/{}", cell.package, cell.environment, cell.gate)
}

fn is_digest(text: &str) -> bool {
    text.len() == 64 && text.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}
