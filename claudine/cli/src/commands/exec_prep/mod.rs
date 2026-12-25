//! Provider-neutral prep stages shared by the direct-wrapper and
//! composition execution pipelines.
//!
//! Composition forwards a resolved model after overlay materialization.
//! Bare wrappers retain the provider profile's native model delivery, with
//! the same passive configuration reader and non-interactive validation.

use claudine::invocation_context::{EnvBaseline, HomeBaseline};
use claudine::provider::{Provider, provider_info};
use claudine::provider_overlay::{OverlayCapability, OverlayReason};
use color_eyre::eyre::Result;

use super::wrap::env::EnvPlan;
use super::wrap::policy::StructuredCodexOutput;
use super::wrap::profile::{ModelSource, WrapperProfile, no_model_error, resolve_model_source};
use super::wrap::provider_overlay;

/// Failure from [`resolve_model_and_validate`], split so each pipeline
/// keeps its own presentation.
#[derive(Debug)]
pub(crate) enum ModelStageError {
    /// Non-interactive launch of a provider whose catalog requires a model
    /// (`model_required_in_non_tty`) with no model from any source. The
    /// direct wrapper renders `AgentErrorReport::no_model_provided` and
    /// exits; composition propagates the message.
    NoModel(color_eyre::eyre::Error),
    /// Provider-trait non-interactive validation failure; both
    /// pipelines propagate it unchanged.
    Validation(color_eyre::eyre::Error),
}

impl ModelStageError {
    pub(crate) fn into_report(self) -> color_eyre::eyre::Error {
        match self {
            Self::NoModel(report) | Self::Validation(report) => report,
        }
    }
}

/// Resolve a bare wrapper's model and apply its provider-specific delivery.
///
/// The catalog's model environment variables and passive configuration are
/// consulted when the provider requires a model. An overlay that hides
/// native configuration can also require forwarding the configured model.
/// The selected source is returned for the preflight and error report.
#[allow(clippy::too_many_arguments)]
pub(crate) fn resolve_wrapper_model_and_validate(
    provider: Provider,
    profile: &dyn WrapperProfile,
    child_args: &mut Vec<String>,
    model: Option<&str>,
    non_interactive: bool,
    has_model_env: bool,
    hides_native_config: bool,
    // The launching document's captured environment, which the catalog's
    // provider model variables (`OPENCODE_MODEL`) are read from.
    environment: &claudine::invocation_context::DocumentEnvironment,
    configured_default: impl FnOnce() -> Option<super::wrap::profile::ConfiguredModel>,
    env_sink: &mut dyn FnMut(String, String),
    warn_sink: &mut dyn FnMut(String),
) -> Result<Option<ModelSource>, ModelStageError> {
    let info = provider_info(provider);
    let must_find_model = non_interactive && info.model_required_in_non_tty;

    let source = match model.filter(|model| !model.is_empty()) {
        Some(model) => Some(ModelSource::CliSwitch(model.to_string())),
        None if must_find_model => resolve_model_source(
            info.model_env_vars,
            |var| environment.lookup(var),
            configured_default,
        ),
        None if hides_native_config => configured_default().map(ModelSource::ConfigDefault),
        None => None,
    };

    match &source {
        // Every source is delivered explicitly, including a value read from the
        // provider's own configuration. Provider overlays and MCP modes can
        // redirect provider config, so rediscovery could select a different
        // model — or none — than the one Claudine reports.
        Some(resolved) => {
            if let Some(native) = super::wrap::flags::forwarded_model(profile, child_args, non_interactive) {
                env_sink("MODEL".into(), native.to_string());
                return validate_model_launch(profile, child_args, non_interactive)
                    .map(|()| source.filter(|_| must_find_model));
            }
            let mut env_overrides = Vec::new();
            if let Some(warn) = profile.apply_model(child_args, &mut env_overrides, resolved.model())
            {
                warn_sink(warn);
            }
            for (key, value) in env_overrides {
                env_sink(key, value);
            }
        }
        None => {
            if must_find_model && !has_model_env && !super::wrap::flags::has_forwarded_model(profile, child_args) {
                return Err(ModelStageError::NoModel(no_model_error(provider)));
            }
        }
    }

    validate_model_launch(profile, child_args, non_interactive)?;
    Ok(source.filter(|_| must_find_model || hides_native_config))
}

/// Forward a selected composition model against the materialized overlay.
/// The return value is exactly the generic `MODEL` the child should receive.
pub(crate) fn resolve_model_and_validate(
    profile: &dyn WrapperProfile,
    child_args: &mut Vec<String>,
    model: Option<&str>,
    reason: &claudine::composition::ModelResolutionReason,
    non_interactive: bool,
    overlay: Option<&claudine::provider_overlay::OverlayPlan>,
    warn: &mut dyn FnMut(String),
) -> Result<Option<String>, ModelStageError> {
    use claudine::composition::ModelResolutionReason;
    use claudine::provider_overlay::OverlayPlan;

    let provider = profile.provider();
    let info = provider_info(provider);
    let required = non_interactive && info.model_required_in_non_tty;
    let forwarded = if let Some(native) = super::wrap::flags::forwarded_model(profile, child_args, non_interactive) {
        if model.is_some_and(|model| model != native) {
            warn("the provider tail supplies its own model argument; forwarding that value".into());
        }
        Some(native.to_string())
    } else if let Some(model) = model.filter(|_| {
        !matches!(reason, ModelResolutionReason::ConfiguredDefault(_))
            || required || overlay.is_some_and(OverlayPlan::hides_native_config)
    }) {
        if let Some(flag) = info.model_cli_flag {
            let index = child_args.iter().position(|arg| arg == "--").unwrap_or(child_args.len());
            child_args.splice(index..index, [flag.to_string(), model.to_string()]);
            Some(model.to_string())
        } else {
            warn(format!("{provider} has no model-selection argument"));
            None
        }
    } else {
        None
    };
    if required && forwarded.is_none() {
        return Err(ModelStageError::NoModel(no_model_error(provider)));
    }
    validate_model_launch(profile, child_args, non_interactive)?;
    Ok(forwarded)
}

fn validate_model_launch(
    profile: &dyn WrapperProfile, child_args: &[String], non_interactive: bool,
) -> Result<(), ModelStageError> {
    if non_interactive {
        profile.validate_non_interactive_requirements(child_args).map_err(ModelStageError::Validation)?;
    }
    Ok(())
}

/// Guarantee a materialized provider overlay before provider-config injection
/// writes into it.
///
/// `env::build_child_env_with_launch` builds the overlay whenever the caller's
/// reason set asks for one, and a build failure already stopped the launch, so
/// on the direct path this is a no-op. It does work only when the launch was
/// planned without an `Mcp` reason — a composition session whose MCP servers
/// were resolved after the child environment was built. A failure here is a
/// typed pre-spawn error, like the builder's.
///
/// Also a no-op for a provider whose MCP delivery needs no Claudine-provided
/// config root: its overlay plan has no `Mcp` reason to satisfy.
pub(crate) fn ensure_provider_overlay(
    provider: Provider,
    needs_overlay: bool,
    env_plan: &mut EnvPlan,
    home_baseline: &HomeBaseline,
    env_baseline: &EnvBaseline,
) -> Result<()> {
    if !needs_overlay
        || env_plan.overlay_visible_root().is_some()
        || provider.overlay_capability(OverlayReason::Mcp) != OverlayCapability::NativeRoot
    {
        return Ok(());
    }
    let repo_resources = env_plan
        .overlay
        .as_ref()
        .is_some_and(|plan| plan.reasons().contains(OverlayReason::RepoResources));
    let reasons =
        provider_overlay::overlay_reasons(provider, repo_resources, true, &env_plan.child_cwd);
    let (plan, _) = provider_overlay::build_overlay(
        provider,
        reasons,
        env_plan.child_cwd.as_path(),
        false,
        Some(env_plan.child_cwd.as_path()),
        home_baseline,
        env_baseline,
    )?;
    provider_overlay::apply_overlay_env(&mut env_plan.env, &plan);
    env_plan.overlay = Some(plan);
    Ok(())
}

/// Attach Codex `--output-last-message` capture when Claudine must
/// recover the final assistant message from a file.
///
/// Gated on Codex plus a session shape that hides the final message
/// from stdout: a structured-stream run (`use_structured`) or an
/// interactive inline composition (`inline_interactive`, where the TUI
/// owns the terminal). A no-op for every other provider or mode.
pub(crate) fn prepare_codex_structured_output(
    provider: Provider,
    use_structured: bool,
    inline_interactive: bool,
    child_args: &mut Vec<String>,
) -> Option<StructuredCodexOutput> {
    if provider != Provider::Codex || !(use_structured || inline_interactive) {
        return None;
    }
    Some(StructuredCodexOutput::prepare(child_args))
}

#[cfg(test)]
mod tests;
