//! What current policy requires beyond an anchor's coverage: the port of
//! `ci_planner::selection::anchors::apply_policy_delta`'s per-environment
//! decision and of `inherited_blockers`, which reopens an inherited cell that published
//! evidence requires to execute.

use std::collections::{BTreeMap, BTreeSet};

use crate::client::EvidenceClient;
use crate::contracts::ContractCell;
use crate::plan_contract::coverage::proven_components;
use crate::error::EvidenceError;
use crate::git_inputs::ObjectId;
use crate::keys::{CellKey, Scope};
use crate::qualification::{CellState, Plan, VerificationRequest};

/// A `{package, gate}` cell of one environment.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CellRef {
    pub package: String,
    pub gate: String,
}

impl CellRef {
    pub fn new(package: &str, gate: &str) -> Self {
        Self { package: package.to_owned(), gate: gate.to_owned() }
    }
}

/// How one environment's required cells relate to its anchor, each list
/// sorted. A required cell is in exactly one of `policy_delta`,
/// `inherited`, `reopened`, or the caller's `selected`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CoverageDelta {
    /// Required cells the anchor does not cover under the same contract (a
    /// new gate, a changed contract, or every cell of an anchor that
    /// recorded no contracts) and the diff did not select. Select them.
    pub policy_delta: Vec<CellRef>,
    /// Covered cells the diff did not select and no evidence reopens.
    pub inherited: Vec<CellRef>,
    /// Covered cells that evidence published since requires to execute,
    /// with why. Select them; they are not inherited.
    pub reopened: Vec<(CellRef, String)>,
}

/// `apply_policy_delta` for one environment, given which candidate cells
/// evidence blocks.
///
/// `covered` is `None` for an anchor that recorded no contracts, which
/// proves no cell. `blocked` names the would-be inherited cells evidence
/// requires to execute.
pub fn coverage_delta(
    required: &[ContractCell],
    covered: Option<&[ContractCell]>,
    selected: &BTreeSet<CellRef>,
    blocked: &BTreeMap<CellRef, String>,
) -> CoverageDelta {
    let held: BTreeMap<CellRef, &ContractCell> =
        covered.into_iter().flatten().map(|cell| (CellRef::new(&cell.package, &cell.gate), cell)).collect();
    let mut delta = CoverageDelta::default();
    let need: BTreeMap<CellRef, &ContractCell> =
        required.iter().map(|cell| (CellRef::new(&cell.package, &cell.gate), cell)).collect();
    for (cell, contract) in need {
        if selected.contains(&cell) {
            continue;
        }
        // A component-bearing cell is covered only when every component is.
        let proven = held.get(&cell).is_some_and(|held| match &contract.components {
            None => held.contract == contract.contract,
            Some(required) => {
                proven_components(&held.contract, held.components.as_ref(), required).len() == required.len()
            }
        });
        if !proven {
            delta.policy_delta.push(cell);
        } else if let Some(reason) = blocked.get(&cell) {
            delta.reopened.push((cell, reason.clone()));
        } else {
            delta.inherited.push(cell);
        }
    }
    delta
}

/// One environment's coverage question for the planner.
#[derive(Debug, Clone)]
pub struct CoverageRequest {
    pub environment: String,
    /// The head being planned.
    pub head: ObjectId,
    /// `{package, gate, contract}` for every cell current policy requires of
    /// the environment.
    pub required: Vec<ContractCell>,
    /// The anchor's covered cells; `None` when it recorded no contracts.
    pub covered: Option<Vec<ContractCell>>,
    /// Cells the diff already selects.
    pub selected: BTreeSet<CellRef>,
    /// The plan the would-be inherited cells would form if selected, builds
    /// included, so their evidence qualifies exactly as a selected cell's
    /// would. It must hold every covered, unselected required cell.
    pub candidates: Plan,
}

impl EvidenceClient {
    /// [`coverage_delta`], with the blocked cells found by evaluating the
    /// would-be inherited cells on main at the head: a cell whose decision
    /// carries a blocker (an unsuperseded failure, or results nothing
    /// orders) is reopened, and so is a cell whose evidence could not be
    /// read, because inheriting it would assume no failure exists.
    ///
    /// # Errors
    ///
    /// `InvalidInput` when a candidate cell is not in `candidates`, or as
    /// [`EvidenceClient::evaluate`]. No delta is returned on an error: the
    /// caller must not narrow scope.
    pub async fn plan_coverage(&self, request: &CoverageRequest) -> Result<CoverageDelta, EvidenceError> {
        let unblocked = coverage_delta(
            &request.required,
            request.covered.as_deref(),
            &request.selected,
            &BTreeMap::new(),
        );
        let cells: Vec<CellKey> = unblocked
            .inherited
            .iter()
            .map(|cell| CellKey {
                package: cell.package.clone(),
                environment: request.environment.clone(),
                gate: cell.gate.clone(),
            })
            .collect();
        let verification = VerificationRequest::new(
            self.context.clone(),
            Scope::Main,
            request.head.clone(),
            request.candidates.clone(),
            cells,
        )?;
        let result = self.evaluate(&verification).await?;
        let mut blocked = BTreeMap::new();
        for decision in &result.decisions {
            let cell = CellRef::new(&decision.cell.package, &decision.cell.gate);
            if let Some(blocker) = &decision.blocker {
                blocked.insert(cell, blocker.clone());
            } else if decision.state == CellState::Unavailable {
                blocked.insert(
                    cell,
                    format!("evidence-unavailable: {}", decision.reasons.join("; ")),
                );
            }
        }
        Ok(coverage_delta(&request.required, request.covered.as_deref(), &request.selected, &blocked))
    }
}
