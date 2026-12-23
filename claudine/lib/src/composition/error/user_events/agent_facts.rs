//! The typed facts of a wrapper classified `agent/*`, `session/conflict`,
//! or `session/runaway`: a `reason` token naming the native variant and the
//! operands its template reads. A provider's own words travel as
//! `provider_message`.

use darkmatter::findings::{Diagnostic as Record, DiagnosticSource};
use serde_json::{Value, json};

use crate::composition::error::{SequenceTaskProviderProblem, SettingOrigin};
use crate::composition::ownership::MismatchKind;
use crate::composition::{AgentResolutionState, CompositionError, ResolutionMode, RunawayTripKind, SessionInteractivitySource};

/// The selected template's facts, or `None` when `code` is not this
/// family's or the variant carries no typed facts of its own. A producer that
/// proves the file holding the problem may set `record.source` when the
/// record has none.
pub(super) fn facts(error: &CompositionError, code: &str, record: &mut Record) -> Option<Value> {
    use CompositionError as E;
    if !(code.starts_with("agent/") || code == "session/conflict" || code.starts_with("session/runaway")) { return None; }
    let path = |path: &std::path::Path| biscuit_file::to_forward_slash_string(path);
    let masked = |text: &str| crate::secrets::mask_secrets(text).into_owned();
    // The native message named this file; the template does not, so it
    // stays the location.
    let mut located = |file: &std::path::Path| {
        if record.source.as_ref().is_none_or(|source| source.file.is_none()) {
            record.source = Some(DiagnosticSource::file_only(Some(file.to_path_buf())));
        }
    };
    let mut facts = match error {
        // agent/exited
        E::SequenceTaskPromptFailed { task, path: prompt, code: exit_code, .. } => {
            json!({"reason": "sequence_task_prompt_failed", "task": task, "target": path(prompt), "exit_code": exit_code})
        }
        E::LoopIterationFailed { iteration, prompt_path, exit_code, exit_reason, .. } => {
            located(prompt_path);
            json!({"reason": "loop_iteration_failed", "iteration": iteration, "exit_code": exit_code, "exit_reason": exit_reason})
        }
        // agent/launch-failed
        E::SequenceTaskPromptLaunch { task, path: prompt, .. } => {
            json!({"reason": "sequence_task_prompt_launch", "task": task, "target": path(prompt)})
        }
        // agent/rate-limited
        E::LoopRateLimited { iteration, prompt_path, provider, model, reset_at, message } => {
            located(prompt_path);
            json!({"reason": "loop_rate_limited", "iteration": iteration, "provider": provider, "model": model,
                "reset_at": reset_at.map(|time| time.to_rfc3339()), "provider_message": message.as_deref().map(masked)})
        }
        // agent/missing
        E::ModelRequired { provider, env_vars, provider_origin } => {
            let mut facts = json!({"reason": "model_required", "provider": provider, "property": "model"});
            if !env_vars.is_empty() { facts["env_vars"] = json!(env_vars); }
            if let Some(origin) = provider_origin { facts["provider_origin"] = origin_facts(origin); }
            facts
        }
        E::ModelSelectionFailed { provider, .. } => {
            json!({"reason": "model_selection_failed", "provider": provider.as_slug(), "property": "model"})
        }
        E::NoRunnableProviders => json!({"reason": "no_runnable_providers"}),
        E::SelectionUnavailable { mode, installed, favorite_agent, frontmatter_agent_present } => {
            let mut facts = json!({"reason": "selection_unavailable",
                "mode": match mode { ResolutionMode::Tty => "tty", ResolutionMode::NonTty => "non_tty" },
                "favorite_agent": favorite_agent.map(|provider| provider.as_slug()),
                "frontmatter_agent_present": frontmatter_agent_present});
            if !installed.is_empty() { facts["installed"] = slugs(installed); }
            facts
        }
        E::InteractiveSelectionRequired => json!({"reason": "interactive_selection_required"}),
        // agent/unknown
        E::AgentHintInvalid(hint) => json!({"reason": "agent_hint_invalid", "property": "agent", "value": hint}),
        // agent/missing, agent/unknown, agent/not-installed
        E::AgentResolutionFailed { source_path, state, .. } => {
            located(source_path);
            let mut facts = state_facts(state)?;
            facts["property"] = "agent".into();
            facts
        }
        E::SequenceTaskProviderSelection { task, property, problem, .. } => {
            let SequenceTaskProviderProblem::Unresolvable { state, .. } = problem.as_ref() else { return None };
            let mut facts = state_facts(state)?;
            facts["property"] = property.clone().into();
            facts["task"] = task.clone().into();
            facts
        }
        // agent/unsupported
        E::ProviderTailMismatch(mismatch) => {
            let spelling = mismatch.value.as_ref().map_or_else(|| mismatch.switch.clone(), |value| format!("{} {value}", mismatch.switch));
            let mut facts = json!({"reason": "provider_tail_mismatch", "provider": mismatch.provider.as_slug(),
                "option": masked(&mismatch.switch), "failure": mismatch.kind.as_str(), "argument": masked(&spelling),
                "setter": mismatch.declared_setter});
            if !mismatch.command_path.is_empty() { facts["provider_command"] = mismatch.command_path.join(" ").into(); }
            if let MismatchKind::TooFewValues { min, given } = mismatch.kind {
                facts["minimum"] = min.into();
                facts["count"] = given.into();
            }
            facts
        }
        E::InlineInteractiveUnsupported { provider, source_kind, origin } => {
            json!({"reason": "inline_interactive_unsupported", "provider": provider,
                "interactive_source": interactivity_token(*source_kind),
                "interactive_origin": origin.as_deref().map(origin_facts)})
        }
        // session/conflict
        E::InteractiveTimeoutConflict { source_kind, flag, interactive_origin, timeout_origin } => {
            json!({"reason": "interactive_timeout_conflict", "interactive_source": interactivity_token(*source_kind),
                "option": flag, "interactive_origin": interactive_origin.as_deref().map(origin_facts),
                "timeout_origin": timeout_origin.as_deref().map(origin_facts)})
        }
        // session/runaway
        E::SequenceTaskShellRunaway { task, command, trip, .. } => {
            json!({"reason": "sequence_task_shell_runaway", "task": task, "command": masked(command),
                "trip": match trip.kind { RunawayTripKind::Lines => "lines", RunawayTripKind::Bytes => "bytes" },
                "observed": trip.observed, "limit": trip.limit})
        }
        _ => return None,
    };
    facts.as_object_mut().expect("typed facts").retain(|_, value| !value.is_null());
    Some(facts)
}

/// Why agent resolution selected no provider, and the names it weighed.
fn state_facts(state: &AgentResolutionState) -> Option<Value> {
    use AgentResolutionState as State;
    Some(match state {
        State::NoAgent => json!({"reason": "no_agent"}),
        State::SingleInvalid { hint } => json!({"reason": "single_invalid", "value": hint}),
        State::SingleNotInstalled { provider } => json!({"reason": "single_not_installed", "provider": provider.as_slug()}),
        State::ZeroInstalledList { not_installed, invalid } => {
            let mut facts = json!({"reason": "zero_installed_list"});
            if !not_installed.is_empty() { facts["providers"] = slugs(not_installed); }
            if !invalid.is_empty() { facts["unrecognized"] = json!(invalid); }
            facts
        }
        State::ListMultipleInstalled { .. } | State::Selected { .. } | State::ListOneInstalled { .. } => return None,
    })
}

fn slugs(providers: &[crate::provider::Provider]) -> Value {
    json!(providers.iter().map(|provider| provider.as_slug()).collect::<Vec<_>>())
}

/// Who supplied a setting: the document key that wrote it and where, or its
/// supplier.
fn origin_facts(origin: &SettingOrigin) -> Value {
    match origin {
        SettingOrigin::Document { file, key, line, column } => {
            json!({"file": biscuit_file::to_forward_slash_string(file), "key": key, "line": line, "column": column})
        }
        SettingOrigin::Supplied { supplier } => json!({"supplier": supplier}),
    }
}

fn interactivity_token(source: SessionInteractivitySource) -> &'static str {
    match source {
        SessionInteractivitySource::NoInteractiveFlag => "no_interactive_flag",
        SessionInteractivitySource::InteractiveFlag => "interactive_flag",
        SessionInteractivitySource::Frontmatter => "frontmatter",
        SessionInteractivitySource::Default => "default",
    }
}

#[cfg(test)]
mod tests;
