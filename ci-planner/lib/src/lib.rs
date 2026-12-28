//! The CI planner: decides which `{package, environment, gate}` cells a change
//! requires, and projects them onto the rows the workflows dispatch.
//!
//! This crate replaced the Python planner, `scripts/ci/affected_scope.py`
//! (retired; last present at revision `41df3cce5`). Its contract is byte
//! parity with that reference under the same inputs: the frozen corpus in
//! `ci-planner/tests/fixtures/reference/` replays every case through
//! [`select`] and [`apply_carried_evidence`] and compares the canonical plan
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
//! | [`maintenance`] | maintenance-script registrations: exact triggers, gates, environments, cases, bound inputs |
//! | [`selection`] | `calculate_scope`: cells, scheduling, post-merge anchors, release readiness, build records |
//! | [`apply`] | applying verified evidence and blocking dispositions to a carried plan |
//! | [`start`] | the part of stored lists one event starts: a pull request's own systems, or what `main` still owes |
//! | [`decisions`] | validated selections and verifier decisions bound to them |
//! | [`context`] | planning contexts: the lookup key, the implementation and policy digests, approval state, selection claims |
//! | [`adapter`] | the context, resolve, and bound-apply steps a workflow runs as separate commands |
//! | [`admission`] | lookup admission of published and open-submission selections, named misses, [`resolve_selection`] |
//! | [`notes`] | `notes-helper`: gate-input identities for the Git-note scripts |
//! | [`tables`] | the reference's module constants and suite registry |
//! | [`projection`] | rows, preflight, owner matrix, slices, job estimate, the legacy scope document |

pub mod adapter;
pub mod admission;
pub mod apply;
pub mod context;
pub mod decisions;
pub mod diff;
pub mod discovery;
pub mod doc;
pub mod error;
pub mod host;
pub mod inputs;
pub mod maintenance;
pub mod notes;
pub mod policy;
pub mod projection;
pub mod request;
pub mod selection;
pub mod start;
pub mod tables;

pub use admission::{Admission, Miss, Resolution, admit, resolve_selection};
pub use apply::apply_carried_evidence;
pub use context::{ContextRequest, PreparedContext, prepare_context, selection_claim};
pub use decisions::{Selection, VerificationContext, VerifiedDecisions, apply_evidence, validate_selection, verify_selection};
pub use error::PlanError;
pub use projection::project_workflow;
pub use request::{Outcome, SelectRequest};
pub use selection::select;

/// The all-zero object ID the workflows pass when a revision is unknown.
pub const NULL_OID: &str = "0000000000000000000000000000000000000000";
