//! Whether recorded observations satisfy a planned cell: ancestry, retries,
//! input equivalence, and the per-cell decision projections.

use crate::git_inputs::ObjectId;
use crate::keys::{CellKey, RepositoryContext, Scope};

#[derive(Debug, Clone)]
pub struct VerificationRequest {
    pub context: RepositoryContext,
    pub scope: Scope,
    pub head: ObjectId,
    pub cells: Vec<CellKey>,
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CellDecision {
    pub cell: CellKey,
    pub state: CellState,
    /// Rejection codes or the missing reason, in a stable order.
    pub reasons: Vec<String>,
}

/// Exactly one decision per requested cell, in request order.
#[derive(Debug, Clone, Default)]
pub struct VerificationResult {
    pub decisions: Vec<CellDecision>,
}

impl VerificationResult {
    pub fn accepted(&self) -> impl Iterator<Item = &CellDecision> {
        self.with_state(CellState::Accepted)
    }

    pub fn rejected(&self) -> impl Iterator<Item = &CellDecision> {
        self.with_state(CellState::Rejected)
    }

    fn with_state(&self, state: CellState) -> impl Iterator<Item = &CellDecision> {
        self.decisions.iter().filter(move |decision| decision.state == state)
    }
}
