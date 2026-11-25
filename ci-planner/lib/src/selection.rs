//! Selection: which cells a change requires.
//!
//! Ports of `affected_scope.py`'s `calculate_scope` and everything it
//! schedules with: `package_cells`, `schedule_environments`,
//! `producing_environments`, `derive_build_records`, the post-merge anchor
//! and policy-delta rules, release readiness and comparison, and `main`'s
//! request handling.

pub mod anchors;
pub mod builds;
pub mod cells;
pub mod readers;
pub mod release;
pub mod schedule;
pub mod scope;

use crate::error::Result;
use crate::host::{Tools, Workspace};
use crate::request::{Outcome, SelectRequest};

/// Resolves the plan a request asks for.
///
/// # Errors
///
/// [`crate::PlanError::Usage`] for a refused request and
/// [`crate::PlanError::Runtime`] for an invalid input or tool failure, with
/// the reference's messages.
pub fn select(request: &SelectRequest, workspace: &dyn Workspace, tools: &dyn Tools) -> Result<Outcome> {
    let _ = (request, workspace, tools);
    Err(crate::PlanError::runtime("select is not implemented yet"))
}

/// `parse_args`' combination checks.
///
/// # Errors
///
/// [`crate::PlanError::Usage`] with the reference's message.
pub fn validate_request(request: &SelectRequest) -> Result<()> {
    readers::validate_request(request)
}
