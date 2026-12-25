//! The typed facts of a wrapper classified `shell/*`, `system/*`,
//! `internal/bug`, or `session/interrupted`: a `reason` token naming the
//! native variant (an `invariant` token for `internal/bug`) and the operands
//! its template reads. The operating system's words travel as `os_error`
//! and a command's as `stderr`, both masked; Claudine's own sentence is
//! never a fact.

use darkmatter::findings::{Diagnostic as Record, DiagnosticSource};
use darkmatter::user_events::execution::io_kind_token;
use serde_json::{Value, json};

use crate::composition::CompositionError;
use crate::composition::error::{MarkdownLoadCause, SequenceLoadCause, SequenceShellCause, ShellApprovalFailure};

fn masked(text: &str) -> String {
    crate::secrets::mask_secrets(text).into_owned()
}

fn forward(path: &std::path::Path) -> String {
    biscuit_file::to_forward_slash_string(path)
}

/// A failed file operation on `path`, with the operating system's account.
fn file_io(reason: &str, operation: Option<&str>, path: &std::path::Path, source: &std::io::Error) -> Value {
    json!({"reason": reason, "operation": operation, "path": forward(path),
        "io_kind": io_kind_token(source.kind()), "os_error": masked(&source.to_string())})
}

/// The selected template's facts, or `None` when `code` is not one of this
/// module's. Every variant classified into these families is answered, so
/// no wrapper falls back to its native message. A producer that proves the
/// file holding the problem may set `record.source` when the record has
/// none.
pub(super) fn facts(error: &CompositionError, code: &str, record: &mut Record) -> Option<Value> {
    let mut facts = if code == "internal/bug" {
        internal(error)
    } else if code == "session/interrupted" {
        interrupted(error)
    } else if code.starts_with("shell/") {
        shell(error)
    } else if code.starts_with("system/") {
        system(error)
    } else {
        return None;
    };
    // The native message named this file; the template names it only as a
    // fact, so it stays the location too.
    let file = match error {
        CompositionError::LoopInterrupted { prompt_path } => Some(prompt_path),
        CompositionError::MarkdownLoad { path, .. } | CompositionError::InlineArtifactUnreadable { path, .. }
        | CompositionError::InlineRollbackFailed { path, .. } | CompositionError::AtomicWriteFailed { path, .. }
        | CompositionError::InsufficientFilePermissions { path, .. } => Some(path),
        CompositionError::LifecycleShellResolution { source_path, .. } | CompositionError::InlineGuardMissing { source_path }
        | CompositionError::LifecycleTransitionUnownedAtStage { source_path, .. } => Some(source_path),
        _ => None,
    };
    if let Some(file) = file
        && record.source.as_ref().is_none_or(|source| source.file.is_none())
    {
        record.source = Some(DiagnosticSource::file_only(Some(file.clone())));
    }
    // Only the shell and internal templates, and the unreadable-file one,
    // declare where the value was written.
    if (code.starts_with("shell/") || code == "internal/bug" || code == "system/file/not-readable")
        && facts.get("property").is_none()
        && let Some(property) = error.sequence_site().and_then(|site| site.property.clone())
    {
        facts["property"] = property.into();
    }
    facts.as_object_mut().expect("typed facts").retain(|_, value| !value.is_null());
    Some(facts)
}

fn shell(error: &CompositionError) -> Value {
    use CompositionError as E;
    match error {
        E::ShellApprovalUnavailable { command, property, failure, .. } => json!({
            "reason": match failure { ShellApprovalFailure::Blacklisted(_) => "blacklisted", ShellApprovalFailure::NoHandler => "approval_required" },
            "command": masked(command), "property": property}),
        E::ShellCommandDenied { command, property, .. } => json!({"reason": "denied", "command": masked(command), "property": property}),
        E::SequenceShellApprovalChanged { command, approved, resolved, changed, .. } => {
            json!({"reason": "approval_changed", "command": masked(command), "approved": masked(approved), "resolved": masked(resolved),
                "changed": (!changed.is_empty()).then_some(changed)})
        }
        E::SequenceShellFailed { command, source, .. } => match source {
            SequenceShellCause::Unavailable => json!({"reason": "approval_required", "command": masked(command)}),
            SequenceShellCause::Spawn(source) => json!({"reason": "spawn_failed", "command": masked(command), "os_error": masked(&source.to_string())}),
            SequenceShellCause::Exited { stderr, .. } => {
                json!({"reason": "execution_failed", "command": masked(command), "stderr": (!stderr.is_empty()).then(|| masked(stderr))})
            }
            // Both carry their own occurrence, attached before this module is asked.
            SequenceShellCause::Approval(_) | SequenceShellCause::Refused { .. } => json!({"reason": "approval_required", "command": masked(command)}),
        },
        E::SequenceTaskShellExit { command, code, .. } => json!({"reason": "execution_failed", "command": masked(command), "exit_code": code}),
        E::SequenceTaskShellTimeout { command, seconds, .. } => {
            let millis = seconds * 1000.0;
            json!({"reason": "timeout", "command": masked(command),
                "timeout_ms": (millis.is_finite() && millis >= 0.0).then(|| millis.round() as u64)})
        }
        E::SequenceTaskShellSpawn { command, source, .. } => {
            json!({"reason": "spawn_failed", "command": masked(command), "os_error": masked(&source.to_string())})
        }
        E::SequenceTaskShellWait { command, source, .. } => {
            json!({"reason": "wait_failed", "command": masked(command), "os_error": masked(&source.to_string())})
        }
        E::SequenceTaskShellIsolation { command, source, .. } => {
            json!({"reason": "isolation_failed", "command": masked(command), "os_error": masked(&source.to_string())})
        }
        E::LifecycleShellResolution { property, raw, .. } => json!({"reason": "resolution_failed", "command": masked(raw), "property": property}),
        E::SequenceShellResolution { command, approval_closed, .. } => {
            json!({"reason": if *approval_closed { "approval_closed" } else { "resolution_failed" }, "command": masked(command)})
        }
        // Darkmatter's shell producer answers an expansion failure; one it
        // could not place still names the stage that failed.
        _ => json!({"reason": "resolution_failed"}),
    }
}

fn system(error: &CompositionError) -> Value {
    use CompositionError as E;
    match error {
        E::MarkdownLoad { path, source: MarkdownLoadCause::Read(source) } => file_io("file_load", Some("read"), path, source),
        E::InlineArtifactUnreadable { path, source } => file_io("file_load", Some("read"), path, source),
        E::SequenceSourceRead { path, source, .. } => file_io("file_load", Some("read"), path, source),
        E::InlineRollbackFailed { path, source } => file_io("inline_rollback", Some("write"), path, source),
        E::AtomicWriteFailed { path, source } => file_io("atomic_write", Some("write"), path, source),
        E::InsufficientFilePermissions { path, source } => file_io("insufficient_permissions", None, path, source),
        E::InlineBaselineUnstampable { path, source } => match source.as_ref() {
            darkmatter::markdown::MarkdownError::FileLoad(source) => file_io("inline_baseline", Some("write"), path, source),
            _ => json!({"reason": "inline_baseline", "operation": "write", "path": forward(path)}),
        },
        E::InvalidFileReference { context, source } => {
            let failure = match source {
                crate::harness::HarnessError::PathResolutionFailed { failure, .. } => Some(failure.as_str()),
                crate::harness::HarnessError::FileReferenceUnresolvable { source, .. } => Some(crate::harness::error::file_reference_failure_slug(source)),
                _ => None,
            };
            json!({"reason": "invalid_file_reference", "reference": context.reference, "property": context.property, "failure": failure})
        }
        E::SequenceReferenceResolution { reference, source, .. } => match source {
            SequenceLoadCause::Read(source) => json!({"reason": "file_load", "operation": "read", "reference": reference,
                "io_kind": io_kind_token(source.kind()), "os_error": masked(&source.to_string())}),
            SequenceLoadCause::Reference(source) => json!({"reason": "invalid_file_reference", "reference": reference,
                "failure": darkmatter::markdown::errors::resolution_failure_name(source.resolution_failure())}),
            _ => json!({"reason": "invalid_file_reference", "reference": reference}),
        },
        E::LaunchRepositoryUnreadable { launch_dir, source } => crate::diagnostics::user_events::launch_repository_facts(source, Some(launch_dir)),
        E::ResolutionContext(darkmatter::markdown::compose::ContextBuildError::Discovery { dir, .. }) => {
            json!({"reason": "launch_repository_unreadable", "operation": "discover-repository", "path": forward(dir)})
        }
        _ => json!({}),
    }
}

fn interrupted(error: &CompositionError) -> Value {
    match error {
        CompositionError::AutocompleteCancelled { .. } => json!({"reason": "autocomplete_cancelled", "operation": "autocomplete"}),
        _ => json!({"reason": "user_interrupt", "operation": "loop"}),
    }
}

/// The check a wrapper with no typed verdict of its own names, and the
/// operands that say where it failed.
fn internal(error: &CompositionError) -> Value {
    use CompositionError as E;
    match error {
        E::InvalidFileReference { context, .. } => {
            json!({"invariant": "file_reference_context_missing", "operation": "resolve_file_reference", "property": context.property})
        }
        E::SequenceReferenceResolution { .. } => json!({"invariant": "sequence_reference_context_missing", "operation": "resolve_file_reference"}),
        E::ResolutionContext(_) => json!({"invariant": "resolution_context_unbuildable", "operation": "compose"}),
        E::InlineBaselineUnstampable { .. } => json!({"invariant": "inline_baseline_unstampable", "operation": "inline_compose"}),
        E::InlineGuardMissing { .. } => json!({"invariant": "inline_guard_missing", "operation": "inline_compose"}),
        E::InlineHashMalformed(_) => json!({"invariant": "inline_hash_unclassified", "operation": "inline_compose"}),
        E::InlineArtifactEditFailed(_) => json!({"invariant": "inline_artifact_edit_unclassified", "operation": "inline_compose"}),
        E::PreFlightFailed(_) => json!({"invariant": "preflight_failure_untyped", "operation": "preflight"}),
        E::PreFlightDiscoveryFailed(_) => json!({"invariant": "preflight_discovery_unclassified", "operation": "preflight"}),
        E::PreFlightShellAuditFailed { .. } => json!({"invariant": "preflight_shell_audit_unclassified", "operation": "preflight"}),
        E::SequenceShellLateValue { command, .. } => {
            json!({"invariant": "sequence_shell_late_value_unclassified", "operation": "sequence", "command": masked(command)})
        }
        E::LifecycleTransitionUnownedAtStage { property, verb, stage, .. } => {
            json!({"invariant": "lifecycle_transition_unowned", "operation": stage, "name": verb, "property": property})
        }
        E::ComposeFailed(_) => json!({"invariant": "compose_failure_unclassified", "operation": "compose"}),
        E::MarkdownLoad { .. } => json!({"invariant": "markdown_load_unclassified", "operation": "compose"}),
        E::SequenceList { .. } => json!({"invariant": "sequence_list_unclassified", "operation": "sequence"}),
        E::AgentResolutionFailed { .. } | E::SequenceTaskProviderSelection { .. } => {
            json!({"invariant": "agent_resolution_selected", "operation": "agent_selection"})
        }
        _ => json!({"invariant": "composition_wrapper_unclassified", "operation": "compose"}),
    }
}

#[cfg(test)]
mod tests;
