//! The typed facts of a wrapper classified `lifecycle/*` (other than `lifecycle/not-allowed*`) and `loop/*`: a `reason`
//! token naming the native variant and the operands its template reads.
//!
//! The only free text is a named quotation: `description` for a native
//! sub-message the grammar or runtime words as untyped text, `replacement` for
//! the grammar's own words on what replaces a removed spelling, and
//! `authored_message` for the text of an authored `error` directive.

use darkmatter::findings::{Diagnostic as Record, DiagnosticSource};
use serde_json::json;

use crate::composition::CompositionError;

/// The selected template's facts, or `None` when `code` is not this
/// family's or the variant carries no typed facts of its own. A producer that
/// proves the file holding the problem may set `record.source` when the
/// record has none.
pub(super) fn facts(error: &CompositionError, code: &str, record: &mut Record) -> Option<serde_json::Value> {
    use CompositionError as E;
    let family = matches!(code, "lifecycle/conflict" | "lifecycle/unknown" | "lifecycle/invalid-type"
        | "lifecycle/invalid-value" | "lifecycle/removed" | "lifecycle/failed" | "loop/never-ends");
    if !family { return None; }
    let (facts, file) = match error {
        E::LifecycleSayConflict(property) => (json!({"reason": "say_conflict", "property": property}), None),
        E::LifecycleMultipleLifecycleActions { source_path, property } => {
            (json!({"reason": "multiple_flow_controls", "property": property}), Some(source_path))
        }
        E::LifecycleInvalid { property, message, source_file, unknown_field, expected_fields } => match unknown_field {
            Some(field) => {
                let mut facts = json!({"reason": "unknown_field", "property": property, "name": field});
                if !expected_fields.is_empty() { facts["expected"] = json!(expected_fields); }
                (facts, Some(source_file))
            }
            None => (json!({"reason": "invalid_property", "property": property, "description": message}), Some(source_file)),
        },
        E::LifecycleUnknownEffect(property, name) => (json!({"reason": "unknown_effect", "property": property, "name": name}), None),
        E::LifecycleUnknownVerb { source_path, property, verb, .. } => {
            let mut facts = json!({"reason": "unknown_verb", "property": property, "action": verb});
            if let Some(suggestion) = darkmatter::lifecycle::did_you_mean_verb(verb) { facts["suggestion"] = suggestion.into(); }
            (facts, Some(source_path))
        }
        E::LifecycleStackInvalidShape { source_path, property, message } => {
            (json!({"reason": "stack_invalid_shape", "property": property, "description": message}), Some(source_path))
        }
        E::LifecycleActionInvalidShortForm { source_path, property, .. } => {
            (json!({"reason": "empty_action", "property": property}), Some(source_path))
        }
        E::LifecycleActionInvalidLongForm { source_path, property, action, message, .. } => {
            (json!({"reason": "action_invalid_long_form", "property": property, "action": action, "description": message}), Some(source_path))
        }
        E::LifecycleObjectDataThroughInterpolationPositional { source_path, property, verb } => {
            (json!({"reason": "object_data_positional", "property": property, "action": verb}), Some(source_path))
        }
        E::LifecycleObjectDataThroughInterpolationParameter { source_path, property, verb, param } => {
            (json!({"reason": "object_data_parameter", "property": property, "action": verb, "name": param}), Some(source_path))
        }
        E::LifecycleSetNotMapping { source_path, property, path, actual } => {
            (json!({"reason": "set_not_mapping", "property": format!("{property}.{path}"), "actual_type": actual}), Some(source_path))
        }
        E::LifecycleWithNotMapping { source_path, property, path, actual } => {
            (json!({"reason": "with_not_mapping", "property": super::super::with_property_path(property, path), "actual_type": actual}),
                Some(source_path))
        }
        E::LifecycleSetInvalidKey { source_path, property, path, key, .. } => {
            let mut facts = json!({"reason": if key.is_empty() { "set_empty_key" } else { "set_dynamic_key" },
                "property": format!("{property}.{path}")});
            if !key.is_empty() { facts["name"] = key.clone().into(); }
            (facts, Some(source_path))
        }
        E::LifecycleCancellationRecovery { source_path, action } => {
            (json!({"reason": "cancellation_recovery", "action": action}), Some(source_path))
        }
        E::LoopInvalid { source_path, property, message } => {
            // The message names its key under the owner's effective address,
            // which a mapped sequence row never authored; quote it from
            // `loop`, as the preflight report's message does.
            let description = match property.rsplit_once(".loop") {
                Some((owner, _)) => message.replace(&format!("`{owner}.loop"), "`loop"),
                None => message.clone(),
            };
            (json!({"reason": "loop_invalid", "property": property, "description": description}), Some(source_path))
        }
        E::LoopRateLimitPolicyNotAccepted { source_path, property, owner } => {
            (json!({"reason": "rate_limit_policy_not_accepted", "property": property, "owner": owner.as_str()}), Some(source_path))
        }
        E::InvalidAction { iteration, action_index, total_actions, message } => (json!({"reason": "invalid_loop_action",
            "iteration": iteration, "action_index": action_index, "total_actions": total_actions, "description": message}), None),
        E::RemovedGrammar { source_path, path, removed, replacement, .. } => {
            (json!({"reason": "removed_grammar", "property": path, "name": removed, "replacement": replacement}), Some(source_path))
        }
        E::LifecycleSetPositionalRemoved { source_path, property, path } => {
            (json!({"reason": "set_positional_removed", "property": format!("{property}.{path}")}), Some(source_path))
        }
        E::LifecycleShortFormRemoved { source_path, property, raw, rewrite } => {
            (json!({"reason": "short_form_removed", "property": property, "authored": raw, "suggestion": rewrite}), Some(source_path))
        }
        E::LifecycleRenamedEvent { source_path, authored, replacement } => {
            (json!({"reason": "renamed_event", "property": authored, "name": authored, "replacement": replacement}), Some(source_path))
        }
        // A wrapper whose cause carried an occurrence never reaches here; the
        // runtime's own wording of an unclassified failure is quoted.
        E::LifecycleActionFailed { message, info, .. } => {
            (json!({"reason": "action_failed", "action": info.variant, "description": message}), None)
        }
        E::LifecyclePrepFailed { source_path, property, target, message, .. } => (json!({"reason": "prep_failed",
            "property": property, "action": "prep", "target": target, "description": message}), Some(source_path)),
        // The editor failure is the immediate cause the occurrence keeps.
        E::LifecycleEditFailed { source_path, property, target, error } => {
            let mut facts = json!({"reason": "edit_failed", "property": property,
                "action": "edit", "target": biscuit_file::to_forward_slash_string(target)});
            darkmatter::user_events::execution::edit_failure_facts(error, &mut facts);
            (facts, Some(source_path))
        }
        E::LifecycleProxyTargetBootstrapFailed { target_path, source_path, property, reason } => (json!({
            "reason": "proxy_bootstrap_failed", "property": property, "action": "proxy",
            "target": biscuit_file::to_forward_slash_string(target_path), "description": reason}), Some(source_path)),
        E::LifecycleInitializeFailed { source_path, reason } => {
            (json!({"reason": "initialize_failed", "description": reason}), Some(source_path))
        }
        E::LifecycleLoopGateFailed { source_path, iteration, reason } => {
            let mut facts = json!({"reason": "loop_gate_failed", "action": "error", "iteration": iteration});
            if let Some(authored) = reason { facts["authored_message"] = authored.clone().into(); }
            (facts, Some(source_path))
        }
        E::LifecycleRequeueEnqueueFailed { source_path, message, .. } => {
            (json!({"reason": "requeue_failed", "action": "defer", "description": message}), Some(source_path))
        }
        E::LoopLimitExceeded { cap, prompt_path, iteration } => {
            (json!({"reason": "loop_limit_exceeded", "limit": cap, "iteration": iteration}), Some(prompt_path))
        }
        _ => return None,
    };
    if let Some(file) = file && record.source.as_ref().is_none_or(|source| source.file.is_none()) {
        record.source = Some(DiagnosticSource::file_only(Some(file.clone())));
    }
    Some(facts)
}

#[cfg(test)]
mod tests;
