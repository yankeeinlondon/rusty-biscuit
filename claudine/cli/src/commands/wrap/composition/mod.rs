//! Wrapper-grade composition executor.
//!
//! [`execute_composition_request_inner`] is the single execution pipeline for
//! both `claudine compose` and `claudine inline-compose`. It provides
//! full wrapper-grade behavior: environment setup, harness detection from
//! effective (composed) frontmatter, structured streaming, and inline
//! closure.

use std::io::IsTerminal;
use std::path::Path;

use biscuit_terminal::components::prose::Prose;
use biscuit_terminal::components::status::{Status, StatusState};
use biscuit_terminal::prelude::TerminalRenderable;
use biscuit_terminal::terminal::Terminal;
use claudine::composition::lifecycle::{
    DefaultLifecycleEmitter, LifecycleEmitter, LifecycleRunGuard, LifecycleRuntimeContext,
    LifecycleSignal,
};
use claudine::composition::lifecycle_executor::{
    LifecycleEventOutcome, StackControl, StackExecutionContext, SystemShellRunner,
};
use claudine::composition::{
    AgentResolutionState, CompositionClosurePlan, CompositionError, CompositionExecutionRequest,
    CompositionMode, InlineClosurePlan, IterationSummarySignals, ModelResolutionReason,
    ResolvedExecutionTarget, SelectionReason, SessionInteractivitySource, agent_state_breakdown,
    build_installed_snapshot, build_picker_plan, classify_agent_resolution, invalid_agent_message,
    resolve_target_non_tty_with_catalog,
};
use claudine::provider::{PROVIDERS_DISPLAY_ORDER, Provider};
use claudine::stream::stderr::Verbosity;
use color_eyre::eyre::{Result, eyre};
use darkmatter::effects::EffectEngine;
use darkmatter::user_events::catalog::EventAttachment;
use inquire::Select;
use sniff::programs::InstalledAiClients;

use super::env;
use super::exec::switch_process_cwd;
use super::profile::{self, WrapperProfile};
use super::{
    HarnessPromptMode, HarnessPromptState, apply_composition_shell_overrides,
    materialized_harness_prompt_from_prepared, resolve_binary_path_direct, run_harness_loop,
    structured_verbosity, wrap_terminal,
};
use crate::log;

pub(crate) mod launch;
mod pipeline;
mod preflight;
pub(crate) mod interactivity;
pub(crate) mod prep_context;
pub(crate) mod runner;
pub(crate) mod selection;
pub(crate) mod staged_boot;
pub(crate) mod target;
pub(crate) mod timeouts;

pub(crate) use prep_context::CompositionPrepContext;
pub(crate) use selection::{
    SelectionConfig, load_selection_config, load_selection_config_for_repo,
};
pub(crate) use target::{
    ModelResolveMode, TargetDecision, TargetInputs, agent_prompt_message, decide_target, composition_dispatch_context,
    complete_model, report_model_config, eagerly_resolve_target, install_agent_env_for_composition, provider_for_state_non_tty,
    refresh_for_model_validation, resolve_document_model,
    resolve_execution_target, scoped_picker_plan_for_state,
};
#[cfg(test)]
pub(crate) use target::picker_scope_for_state;
#[cfg(test)]
pub(crate) use target::resolve_live_target_with_tty;
pub(crate) use timeouts::{
    TimeoutResolutionInput, build_prompt_timing_context, frontmatter_timeout_duration, resolve_single_timeout, resolve_stall_timeout, resolve_timeouts,
};

use launch::enforce_repo_launch_detection;
pub(crate) use launch::select_launch_workspace;
#[cfg(test)]
pub(crate) use launch::{
    launch_workspace_fallback_count_for_tests, reset_launch_workspace_fallbacks_for_tests,
};
use preflight::{
    PreflightBlockedOutcome, emit_preflight_blocked_and_finalize, preflight_blocked_control_error,
};

/// Result of executing a single composition step through the wrapper pipeline.
pub(crate) struct SingleCompositionOutcome {
    /// The process exit code.
    pub exit_code: i32,
    /// The provider that ran the step.
    pub provider: Provider,
    /// Execution perf metadata, when `--perf` was enabled.
    pub agent_perf: Option<crate::perf::AgentExecutionPerf>,
    /// Iteration-level summary signals lifted from the structured stream
    /// for consumption by the `compose --loop` orchestrator, and by
    /// [`Self::completed`] for a failed exit's cause.
    ///
    /// The harness loop's terminal-attempt structured summary signals when
    /// available (the rate-limit trailer or watchdog `error_kind`).
    pub iteration_signals: Option<IterationSummarySignals>,
    /// Terminal lifecycle signal emitted by the harness loop, if known.
    ///
    /// Used by the loop engine to apply `fail_fast` semantics and to sequence
    /// the post-`finalize` loop gate.
    pub terminal_signal: Option<LifecycleSignal>,
    /// The entry this execution committed to `outputs`, when it committed one.
    ///
    /// The provider's final assistant text as identified by the semantic stream
    /// pipeline (or the capture-path parsed output), decoded with the same
    /// invalid-byte policy as every other wrapped execution and stripped of one
    /// trailing transport newline. Terminal status rendering, stderr, lifecycle
    /// messages, and protocol records are never part of it. `None` for a
    /// `skip` or a failed run — a failure commits no entry.
    pub final_output: Option<String>,
    /// A proxy handoff this run's lifecycle raised, surfaced to the command
    /// coordinator that owns the document instead of being run inside the
    /// provider harness.
    ///
    /// Every route arrives here: the document's `initialize`, its `start`,
    /// `success`, `failure`, or `finalize` stack, and a proxied target's own
    /// `initialize` chain. `None` on every ordinary run. Populated on any run
    /// that carries a command-owned coordinator ledger:
    /// `compose`/`inline-compose`, each `--loop` iteration, and each `sequence`
    /// step or `prompt:` task, which contains the handoff within its own scope.
    /// The owner re-prepares the target as a fresh document and decides
    /// loop-vs-single on the *target* (R7), so an owner that ignores this field
    /// silently drops the handoff while the ledger already records the hop.
    ///
    /// Carries a [`SurfacedHandoff`]: an `initialize`-route proxy may arrive as
    /// a [`SurfacedHandoff::Request`] awaiting commit by the command ledger; a
    /// terminal-route proxy arrives as a [`SurfacedHandoff::Committed`] the
    /// harness already committed against the shared invocation ledger. Either
    /// way the owner re-prepares the resolved target through the same canonical
    /// launch pipeline a direct invocation uses.
    ///
    /// [`SurfacedHandoff`]: claudine::composition::SurfacedHandoff
    /// [`SurfacedHandoff::Request`]: claudine::composition::SurfacedHandoff::Request
    /// [`SurfacedHandoff::Committed`]: claudine::composition::SurfacedHandoff::Committed
    pub handoff: Option<claudine::composition::SurfacedHandoff>,
    /// The source a harness stabilized reread validated on this run's first
    /// attempt; an owning loop composes its later passes from it. `None` on
    /// every run that did not stabilize in the harness.
    pub stabilized_source: Option<crate::commands::wrap::harness_orch::RetainedLoopSource>,
    /// The preparation the run's last executed attempt installed, which the
    /// owning loop's gate and condition read. `None` when the harness never
    /// installed one (a run ended before its provider attempt).
    pub pass_preparation: Option<crate::commands::wrap::harness_orch::LoopPassPreparation>,
}

impl SingleCompositionOutcome {
    /// This run's result as its document's completed result. A run that
    /// surfaced a `handoff` has none of its own: the target's result
    /// supersedes its status, output, and signals.
    pub(crate) fn completed(&self) -> CompletedDocumentRun {
        CompletedDocumentRun {
            exit_code: self.exit_code,
            final_output: self.final_output.clone(),
            failed_exit_cause: failed_exit_cause(
                self.exit_code,
                self.iteration_signals.as_ref().map(|signals| &signals.event),
            ),
        }
    }
}

/// What one active document finished with, after its own recovery and any
/// handoff chain it raised: the final run's status and output, and the
/// classified occurrence that decided an unsuccessful exit.
#[derive(Debug, Default)]
pub(crate) struct CompletedDocumentRun {
    pub exit_code: i32,
    /// The final provider run's captured text, when one completed. A
    /// `prompt:` task publishes it itself, after `teardown`.
    pub final_output: Option<String>,
    /// Empty for a success, an interruption, and an exit whose only verdict
    /// is the generic `agent/exited`; the sequence task wraps this as its
    /// failure's `err.cause`.
    pub failed_exit_cause: EventAttachment,
}

impl CompletedDocumentRun {
    /// A result no provider run classified: a skip, a cancellation, or a loop.
    pub(crate) fn status(exit_code: i32) -> Self {
        Self { exit_code, ..Self::default() }
    }
}

/// The occurrence that decided a failed, non-interrupted exit, when it says
/// more than the generic `agent/exited` the sequence task already reports.
pub(crate) fn failed_exit_cause(exit_code: i32, event: Option<&EventAttachment>) -> EventAttachment {
    if exit_code == 0 || exit_code == crate::commands::compose::interrupt::USER_INTERRUPT_EXIT_CODE {
        return EventAttachment::default();
    }
    event
        .filter(|event| event.occurrence().is_some_and(|occurrence| {
            !matches!(occurrence.facts().classification.as_str(), "agent/exited" | "session/interrupted")
        }))
        .cloned()
        .unwrap_or_default()
}

/// Execute a composition request through the wrapper-grade pipeline, returning
/// the full [`SingleCompositionOutcome`].
///
/// Handles provider selection, environment setup, harness detection from
/// the effective (composed) frontmatter, structured streaming, and inline
/// closure. All downstream decisions read from
/// `request.prepared.effective_frontmatter`, never from raw source state.
///
/// The outcome carries provider/reason metadata (used by the sequence
/// orchestrator) and any surfaced [`SingleCompositionOutcome::handoff`]
/// the composition command's active-document coordinator must commit.
pub(crate) fn execute_composition_request_inner(
    request: CompositionExecutionRequest,
    verbose: u8,
    startup_timings: Option<crate::perf::StartupTimings>,
    perf_enabled: bool,
) -> Result<SingleCompositionOutcome> {
    pipeline::execute_composition_request_inner_with_guard(
        request,
        verbose,
        startup_timings,
        perf_enabled,
        None,
        false,
    )
}

/// Execute one loop pass using an externally-managed lifecycle guard.
///
/// Used by the loop engine for every pass. The caller has already emitted
/// `initialize` and installed the pass's prepared lifecycle and context on
/// `guard`; this function emits only `start`, the terminal event, and
/// `finalize` through it. `skip_preflight` is set for a later pass, whose
/// source was judged when the loop started and whose commands the caller
/// audited.
pub(crate) fn execute_composition_attempt(
    request: CompositionExecutionRequest,
    verbose: u8,
    perf_enabled: bool,
    guard: &mut claudine::composition::LifecycleRunGuard<'_>,
    skip_preflight: bool,
) -> Result<SingleCompositionOutcome> {
    pipeline::execute_composition_request_inner_with_guard(
        request,
        verbose,
        None,
        perf_enabled,
        Some(guard),
        skip_preflight,
    )
}

/// Execute a staged document's first attempt under the guard that already
/// emitted its `initialize`.
///
/// The command coordinator ran the staged boot (shell-free bootstrap read,
/// `initialize`, stabilized reread), so `request.prepared` is the post-
/// `initialize` read. The pipeline does not route `initialize` again, and it
/// still runs the full lifecycle audit over that read.
pub(crate) fn execute_staged_composition(
    request: CompositionExecutionRequest,
    verbose: u8,
    startup_timings: Option<crate::perf::StartupTimings>,
    perf_enabled: bool,
    guard: &mut claudine::composition::LifecycleRunGuard<'_>,
) -> Result<SingleCompositionOutcome> {
    pipeline::execute_composition_request_inner_with_guard(
        request,
        verbose,
        startup_timings,
        perf_enabled,
        Some(guard),
        false,
    )
}

#[cfg(test)]
mod tests;
