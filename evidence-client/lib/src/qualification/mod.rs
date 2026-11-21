//! Whether recorded observations satisfy a planned cell: ancestry, retries,
//! input equivalence, and the per-cell decision projections.
//!
//! [`decide`] is the storage-independent entry point: given a
//! [`VerificationRequest`], the candidate documents a caller found, Git, and
//! report availability, it returns exactly one [`CellDecision`] per
//! requested cell. `EvidenceClient::evaluate` finds the candidates with R2
//! point lookups and calls it. See `evidence-client/docs/qualification.md`.

mod commands;
mod decision;
mod inbox;

mod lineage;
mod lookup;
mod plan;
mod resolve;

use std::collections::{BTreeMap, BTreeSet};

use crate::canonical::python::repr_string;
use crate::canonical::{Json, JsonString, Object};
use crate::error::EvidenceError;
use crate::git_inputs::{GitObjects, ObjectId};
use crate::keys::{CellKey, RepositoryContext, Scope};
use crate::storage::{ETag, ObjectKey};

pub use commands::{CommandArtifacts, CommandDecision, resolve_command_proofs};
pub use decision::{
    DECISION_SCHEMA_VERSION, DecisionBinding, accepted_json, accepted_text, blocked_json, decision_document,
    rejections_file_text, rejections_json,
};
pub use inbox::{InboxReader, InboxRound, VerifiedInbox, persist_inbox};

pub use lineage::{merge_observations, retry_predecessor};
pub use lookup::{FRESHNESS_ROUNDS, evaluate_sources, input_descriptors};
pub(crate) use lookup::evaluate;
pub use plan::{PLAN_SIZE_LIMIT, Plan, PlannedBuild, PlannedCell, PlannedCompanion};
pub use resolve::{
    AcceptedEvidence, Availability, Candidate, CandidateDocument, ProofFile, Rejection,
    Resolution, Retained, Source, UNRECORDED_MEASUREMENT, observation_refusal, resolve,
};

/// What to evaluate: a validated plan, the cells of it to decide, and the
/// explicit repository, head, and reader scope. Nothing is inferred from the
/// current directory.
#[derive(Debug, Clone)]
pub struct VerificationRequest {
    context: RepositoryContext,
    scope: Scope,
    head: ObjectId,
    plan: Plan,
    cells: Vec<CellKey>,
}

impl VerificationRequest {
    /// # Errors
    ///
    /// [`EvidenceError::InvalidInput`] when `head` is not 40 lowercase hex
    /// digits, a branch scope's digest is not 64, a requested cell is not a
    /// plan cell, or a cell is requested twice. An empty `cells` is valid
    /// and evaluates to nothing.
    pub fn new(
        context: RepositoryContext,
        scope: Scope,
        head: ObjectId,
        plan: Plan,
        cells: Vec<CellKey>,
    ) -> Result<Self, EvidenceError> {
        if head.to_raw().is_none() {
            return Err(EvidenceError::InvalidInput(format!(
                "the head {:?} is not a 40-digit lowercase commit ID",
                head.0
            )));
        }
        if let Scope::Branch { digest } = &scope
            && !(digest.len() == 64 && digest.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f')))
        {
            return Err(EvidenceError::InvalidInput(format!(
                "the branch digest {digest:?} is not 64 lowercase hex digits"
            )));
        }
        let mut seen = BTreeSet::new();
        for cell in &cells {
            if plan.cell(cell).is_none() {
                return Err(EvidenceError::InvalidInput(format!(
                    "the requested cell {}/{}/{} is not a cell of the plan",
                    cell.package, cell.environment, cell.gate
                )));
            }
            if !seen.insert(cell) {
                return Err(EvidenceError::InvalidInput(format!(
                    "the cell {}/{}/{} is requested twice",
                    cell.package, cell.environment, cell.gate
                )));
            }
        }
        Ok(Self {
            context,
            scope,
            head,
            plan,
            cells,
        })
    }

    /// A request from plan bytes; `source` names them in an error.
    ///
    /// # Errors
    ///
    /// As [`Plan::from_bytes`] and [`Self::new`].
    pub fn from_plan_bytes(
        context: RepositoryContext,
        scope: Scope,
        head: ObjectId,
        plan: &[u8],
        source: &str,
        cells: Vec<CellKey>,
    ) -> Result<Self, EvidenceError> {
        Self::new(context, scope, head, Plan::from_bytes(plan, source)?, cells)
    }

    /// A request for every cell of `plan`, in plan order.
    ///
    /// # Errors
    ///
    /// As [`Self::new`].
    pub fn every_cell(
        context: RepositoryContext,
        scope: Scope,
        head: ObjectId,
        plan: Plan,
    ) -> Result<Self, EvidenceError> {
        let cells = plan.cells().iter().map(|planned| planned.cell.clone()).collect();
        Self::new(context, scope, head, plan, cells)
    }

    pub fn context(&self) -> &RepositoryContext {
        &self.context
    }

    pub fn scope(&self) -> &Scope {
        &self.scope
    }

    pub fn head(&self) -> &ObjectId {
        &self.head
    }

    pub fn plan(&self) -> &Plan {
        &self.plan
    }

    pub fn cells(&self) -> &[CellKey] {
        &self.cells
    }

    /// The cells resolution reads: the requested ones, plus the plan's L1
    /// cell beside each requested `check`, which may stand in for it.
    pub fn resolved_cells(&self) -> BTreeSet<CellKey> {
        let mut wanted: BTreeSet<CellKey> = self.cells.iter().cloned().collect();
        for cell in &self.cells {
            if cell.gate == "check" {
                let l1 = CellKey {
                    gate: "L1".to_owned(),
                    ..cell.clone()
                };
                if self.plan.cell(&l1).is_some() {
                    wanted.insert(l1);
                }
            }
        }
        wanted
    }
}

/// A cell's outcome. Only [`CellState::Accepted`] lets work be skipped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CellState {
    /// Qualifying passing evidence exists.
    Accepted,
    /// No qualifying evidence; the cell runs.
    Missing,
    /// Evidence exists and was refused (for example, a newer failure).
    Rejected,
    /// Evidence could not be read; the cell runs.
    Unavailable,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CellDecision {
    pub cell: CellKey,
    pub state: CellState,
    /// Every problem string concerning the cell, each beginning with its
    /// code, in the order the resolver reported them.
    pub reasons: Vec<String>,
    /// For an accepted cell, the entry `verify_cells` returns (for a check
    /// covered by its L1, `affected_scope.check_evidence`'s entry).
    pub evidence: Option<Object>,
    /// For a cell evidence requires to execute, why.
    pub blocker: Option<String>,
    /// The candidate identifiers the cell considered, newest first.
    pub candidates: Vec<String>,
}

/// One index or legacy key an evaluation read, and the version it saw.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConsultedVersion {
    pub key: ObjectKey,
    /// `None` when the object was absent.
    pub etag: Option<ETag>,
}

/// Exactly one decision per requested cell, in request order, plus the
/// projections callers consume.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct VerificationResult {
    pub decisions: Vec<CellDecision>,
    /// `verify_cells`'s accepted entries for every resolved cell, in key
    /// order. A cell here is not reusable unless its decision is accepted.
    pub accepted_evidence: Vec<AcceptedEvidence>,
    /// `verify_cells`'s rejections, in order, including document problems
    /// that concern no requested cell.
    pub rejections: Vec<String>,
    /// `blocking_evidence`, which `affected_scope.inherited_blockers` reads.
    pub blocked: BTreeMap<CellKey, String>,
    pub known_failures: BTreeMap<CellKey, Object>,
    /// `git_inputs::policy_digest()`: the gate-input policy decisions used.
    pub policy_digest: String,
    /// Every index and legacy key read, sorted by key, with the version seen.
    pub consulted: Vec<ConsultedVersion>,
    /// Evaluation rounds run; more than one means evidence changed while it
    /// was read.
    pub rounds: u32,
}

impl VerificationResult {
    pub fn accepted(&self) -> impl Iterator<Item = &CellDecision> {
        self.with_state(CellState::Accepted)
    }

    pub fn rejected(&self) -> impl Iterator<Item = &CellDecision> {
        self.with_state(CellState::Rejected)
    }

    fn with_state(&self, state: CellState) -> impl Iterator<Item = &CellDecision> {
        self.decisions
            .iter()
            .filter(move |decision| decision.state == state)
    }
}

/// Decides every requested cell among `candidates`.
///
/// Resolution is the frozen note-era rule set ([`resolve`]); the plan's
/// policy is then applied per cell: a cell the plan marks not `reusable`
/// (lint, a check compiling unchanged dependents, a cell running companion
/// suites) is never accepted; a `check` cell is accepted only through the
/// package's passing per-cell L1 on the same environment; a narrowed cell
/// only through evidence of the same filter.
///
/// # Errors
///
/// As [`resolve`].
pub async fn decide(
    request: &VerificationRequest,
    candidates: &[Candidate],
    git: &dyn GitObjects,
    availability: &dyn Availability,
) -> Result<VerificationResult, EvidenceError> {
    let wanted = request.resolved_cells();
    let resolution = resolve(
        request.plan(),
        request.head(),
        &wanted,
        candidates,
        git,
        availability,
    )
    .await?;
    Ok(project(request, resolution))
}

/// The per-cell decisions `resolution` implies for `request`.
pub fn project(request: &VerificationRequest, resolution: Resolution) -> VerificationResult {
    let decisions = request
        .cells()
        .iter()
        .map(|cell| decision(request, cell, &resolution))
        .collect();
    VerificationResult {
        decisions,
        rejections: resolution
            .rejections
            .iter()
            .map(|rejection| rejection.message.clone())
            .collect(),
        accepted_evidence: resolution.accepted,
        blocked: resolution.blocked,
        known_failures: resolution.known_failures,
        policy_digest: crate::git_inputs::policy_digest().to_owned(),
        consulted: Vec::new(),
        rounds: 0,
    }
}

fn label(cell: &CellKey) -> String {
    format!("{}/{}/{}", cell.package, cell.environment, cell.gate)
}

fn decision(request: &VerificationRequest, cell: &CellKey, resolution: &Resolution) -> CellDecision {
    let planned = request
        .plan()
        .cell(cell)
        .expect("a request names only plan cells");
    let mut reasons: Vec<String> = Vec::new();
    for rejection in &resolution.rejections {
        if rejection.cells.contains(cell) && !reasons.contains(&rejection.message) {
            reasons.push(rejection.message.clone());
        }
    }
    let candidates = resolution.considered.get(cell).cloned().unwrap_or_default();
    let blocker = resolution.blocked.get(cell).cloned();
    let accepted = resolution.accepted.iter().find(|accepted| &accepted.cell == cell);
    let evidence_state = if blocker.is_some() || !reasons.is_empty() || !candidates.is_empty() {
        CellState::Rejected
    } else {
        CellState::Missing
    };
    let refuse = |reason: String, state: CellState| CellDecision {
        cell: cell.clone(),
        state,
        reasons: {
            let mut all = reasons.clone();
            all.push(reason);
            all
        },
        evidence: None,
        blocker: blocker.clone(),
        candidates: candidates.clone(),
    };
    let label = label(cell);

    if cell.gate == "check" {
        if !planned.dependents.is_empty() {
            return refuse(
                format!(
                    "not-reusable: {label} also compiles unchanged dependent(s) {}, which no \
                     recorded run builds; it executes",
                    planned.dependents.join(", ")
                ),
                CellState::Missing,
            );
        }
        if !planned.reusable {
            return refuse(not_reusable(&label), CellState::Missing);
        }
        let l1 = CellKey {
            gate: "L1".to_owned(),
            ..cell.clone()
        };
        let covering = resolution
            .accepted
            .iter()
            .find(|accepted| accepted.cell == l1)
            .filter(|accepted| accepted.test_filter.is_none());
        let Some(l1_evidence) = covering else {
            return refuse(
                format!(
                    "check-not-covered: {label} has no passing per-cell L1 on {} to stand in for it",
                    cell.environment
                ),
                CellState::Missing,
            );
        };
        if l1_evidence.legacy {
            return refuse(
                format!(
                    "check-not-covered: {label} is covered only by a version-1 receipt, which \
                     proves no particular package was built"
                ),
                CellState::Missing,
            );
        }
        return CellDecision {
            cell: cell.clone(),
            state: CellState::Accepted,
            reasons,
            evidence: Some(check_evidence(cell, l1_evidence)),
            blocker: None,
            candidates: l1_candidates(resolution, &l1),
        };
    }

    if !planned.reusable {
        let state = if blocker.is_some() {
            CellState::Rejected
        } else {
            CellState::Missing
        };
        return refuse(not_reusable(&label), state);
    }
    if blocker.is_some() {
        return CellDecision {
            cell: cell.clone(),
            state: CellState::Rejected,
            reasons,
            evidence: None,
            blocker,
            candidates,
        };
    }
    let Some(accepted) = accepted else {
        return CellDecision {
            cell: cell.clone(),
            state: evidence_state,
            reasons,
            evidence: None,
            blocker: None,
            candidates,
        };
    };
    // `affected_scope.cell_evidence`: a narrowed cell and its evidence name
    // the same tests on the exact tree; whole-tier evidence never stands in
    // for a narrowed cell, nor narrowed evidence for a whole tier.
    match (&planned.test_filter, &accepted.test_filter) {
        (Some(wanted), found) if found.as_ref() != Some(wanted) || accepted.origin != "local" => {
            return refuse(
                format!(
                    "narrowed-mismatch: {label} is narrowed to {}, and evidence of another \
                     selection does not stand in for it",
                    repr_string(&JsonString::from(wanted.as_str()))
                ),
                CellState::Rejected,
            );
        }
        (None, Some(_)) => {
            return refuse(
                format!("narrowed-mismatch: {label} is a whole tier, and narrowed evidence does not stand in for it"),
                CellState::Rejected,
            );
        }
        _ => {}
    }
    CellDecision {
        cell: cell.clone(),
        state: CellState::Accepted,
        reasons,
        evidence: Some(accepted.entry.clone()),
        blocker: None,
        candidates,
    }
}

fn not_reusable(label: &str) -> String {
    format!(
        "not-reusable: {label} is never satisfied from evidence (the plan marks it not \
         reusable); it executes"
    )
}

fn l1_candidates(resolution: &Resolution, l1: &CellKey) -> Vec<String> {
    resolution.considered.get(l1).cloned().unwrap_or_default()
}

/// `affected_scope.check_evidence`: the L1 acceptance, linked but carrying
/// none of its counts, so test counts never read as a check measurement.
fn check_evidence(cell: &CellKey, l1: &AcceptedEvidence) -> Object {
    let mut evidence = Object::new();
    evidence
        .insert("package", Json::string(&cell.package))
        .insert("environment", Json::string(&cell.environment))
        .insert("gate", "check")
        .insert("origin", Json::string(&l1.origin))
        .insert("outcome", "pass")
        .insert("covered_by", "L1")
        .insert(
            "measurements",
            Json::string(&format!(
                "compile-only; covered by the passing L1 on {}",
                cell.environment
            )),
        );
    if let Some(linked) = l1.entry.get("evidence") {
        evidence.insert("evidence", linked.clone());
    }
    evidence
}
