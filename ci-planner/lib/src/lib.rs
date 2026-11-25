//! The CI planner: decides which `{package, environment, gate}` cells a change
//! requires, and projects them onto the rows the workflows dispatch.
//!
//! This crate is the Rust port of `scripts/ci/affected_scope.py`. Its
//! contract is byte parity with that reference under the same inputs: the
//! frozen corpus in `ci-planner/tests/fixtures/reference/` replays every case
//! through [`select`] and [`apply_evidence`] and compares the canonical plan
//! and stdout projection byte for byte.
//!
//! Every read of the checkout goes through [`host::Workspace`] and every
//! external tool through [`host::Tools`], so the same selection runs over a
//! checkout, a committed tree, or a recorded corpus case.
//!
//! | Module | Owns |
//! | --- | --- |
//! | [`discovery`] | Cargo metadata, workspace members, the member dependency graph, build closures |
//! | [`diff`] | committed diffs (`git diff --name-status -z` semantics) and NUL argument tails |
//! | [`inputs`] | path ownership, change inventory, test-input scanning, archive-guard inputs |
//! | [`policy`] | the environment table, skip baseline, sidecars, package CI policy, suite registry |
//! | [`selection`] | `calculate_scope`: cells, scheduling, post-merge anchors, release readiness, build records |
//! | [`apply`] | applying verified evidence and blocking dispositions to a carried plan |
//! | [`tables`] | the reference's module constants and suite registry |
//! | [`projection`] | rows, preflight, owner matrix, slices, job estimate, the legacy scope document |

pub mod apply;
pub mod diff;
pub mod discovery;
pub mod doc;
pub mod error;
pub mod host;
pub mod inputs;
pub mod policy;
pub mod projection;
pub mod request;
pub mod selection;
pub mod tables;

pub use apply::apply_evidence;
pub use error::PlanError;
pub use projection::project_workflow;
pub use request::{Outcome, SelectRequest};
pub use selection::select;

/// The all-zero object ID the workflows pass when a revision is unknown.
pub const NULL_OID: &str = "0000000000000000000000000000000000000000";
