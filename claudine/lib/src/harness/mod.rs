//! Harness module for timeouts, shell audit, and runtime classification.
//!
//! Turns Markdown-backed non-interactive prompts into a small, typed job
//! harness with per-page timeout configuration and lifecycle recovery.

pub mod audit;
pub mod error;
pub mod model;
pub mod parse;
pub mod report;
pub mod resolve;
pub mod runtime;
pub mod shell;
pub mod speech;
pub mod timeout;

pub use audit::{audit_shell_commands, collect_auditable_commands};
pub use error::{HarnessError, PathResolutionFailure, ResolutionDetail};
pub use model::*;
pub use parse::{HarnessDurationChecks, check_harness_durations, has_harness_properties, locate_timeout_refusal, parse_harness_duration, parse_harness_plan};
pub use resolve::{
    resolve_bound_harness_path, resolve_harness_path,
};
pub use runtime::{build_attempt_outcome, classify_failure, concise_message, failure_message};
pub use shell::{
    CapturedPermissions, ShellApprovalOptions, execute_approved_command, validate_and_approve_command,
    validate_and_approve_command_parts,
};
pub use speech::speak_when_able;
pub use timeout::{parse_timeout, parse_timeout_allow_zero};
