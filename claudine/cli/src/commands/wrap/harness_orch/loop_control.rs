// `CompositionError` is intentionally large (it carries frontmatter excerpts);
// the whole composition/wrap execution path returns it and opts out of the
// `result_large_err` lint the same way (see `wrap/composition/target.rs`,
// `commands/compose/`, `commands/sequence.rs`).
#![allow(clippy::result_large_err)]

use claudine::composition::preflight::checks::{LIFECYCLE_SHELL_AUDIT, claudine_preflight, run_check};
use darkmatter::lifecycle::preflight::CheckStage;
use darkmatter::lifecycle::run::EntryReason;
use claudine::composition::LifecycleRunGuardExt;
use claudine::composition::LifecycleErrorInfoExt;
use biscuit_terminal::terminal::Terminal;
use claudine::composition::lifecycle::LifecycleSignal;
use claudine::composition::lifecycle_context::{LifecycleErrorInfo, LifecycleTiming};
use claudine::composition::lifecycle_control::{ControlDispatch, control_budget_for};
use claudine::composition::lifecycle_executor::{
    LifecycleEventOutcome, StackControl, StackExecutionContext, SystemShellRunner,
};
use claudine::composition::{
    CompositionError, DocumentTransition, EvaluatedProxyRequest, IterationSummarySignals,
    LifecycleCatchExecution, LifecycleCatchProtocol, LifecycleCatchState, ProxyProvenance,
    LifecycleTransitionAbort, LifecycleTransitionDecision, LifecycleTransitionError,
    LifecycleTransitionInput, RunLedger, SharedRunLedger, SurfacedHandoff,
    commit_proxy, decide_lifecycle_transition,
};
use claudine::events::EnvironmentContext;
use claudine::provider::Provider;
use claudine::stream::stderr::Verbosity;
use color_eyre::eyre::{Result, eyre};
use darkmatter::effects::EffectEngine;
use std::collections::HashMap;
use std::ffi::OsString;
use std::io::IsTerminal;
use std::path::Path;
use tracing::info_span;

use super::{
    CachedHarnessLoopContext, HarnessPromptState, LoopPassPreparation, MaterializedHarnessPrompt,
    RetainedLoopSource, build_harness_launch,
    bootstrap_harness_prompt, execute_harness_attempt, harness_prompt_mode_label,
    preflight_harness_document, resolve_launch_env, session_compat_key, HarnessPromptMode,
};
#[cfg(test)]
use super::materialize_harness_prompt;

type HarnessLoopResult = (
    i32,
    Option<crate::perf::AgentExecutionPerf>,
    Option<IterationSummarySignals>,
    // A proxy handoff the harness surfaced (compose path): a terminal-recovery /
    // start-stack proxy the harness committed against the shared invocation
    // ledger, for the command coordinator to re-prepare through the full
    // canonical launch pipeline. `None` on an ordinary run and on the
    // sequence-contained path (which adopts in place instead).
    Option<SurfacedHandoff>,
);

#[allow(dead_code)]
// `Return` carries the whole `HarnessLoopResult`; adding the surfaced-handoff
// element pushed it past the `large_enum_variant` threshold. This is a
// transient control token returned once per terminal loop decision (not hot),
// so boxing the result just to shrink the enum would trade a real allocation
// for no measurable win.
#[allow(clippy::large_enum_variant)]
enum LoopStep {
    NextAttempt,
    Return(HarnessLoopResult),
    Abort { reason: String, code: i32 },
}

struct HarnessLoopCtx<'a, 'guard> {
    provider: Provider,
    profile: &'a dyn super::super::profile::WrapperProfile,
    child_cwd: &'a Path,
    effective_non_interactive: bool,
    cli_timeout: Option<String>,
    cli_step_timeout: Option<String>,
    cli_stall_timeout: Option<String>,
    // Explicit `--model`, which wins over any document frontmatter `model:` at
    // every rebuild. The rest of the immutable launch intent lives in
    // `launch_intent` below.
    cli_model: Option<String>,
    /// The immutable invocation intent every per-attempt launch rebuild resolves
    /// the refreshed document against (R8). Its document half is what makes the
    /// resume-compatibility facets movable across a canonical refresh.
    launch_intent: LaunchRebuildIntent,
    base_env: &'a HashMap<OsString, OsString>,
    prompt_state: &'a mut HarnessPromptState,
    repo_root: Option<&'a Path>,
    shell_options: claudine::harness::ShellApprovalOptions,
    show_checks: bool,
    stream_verbosity: Verbosity,
    detail_requested: bool,
    // Suppresses the flow-control proxy INFO line and the proxy-target agent
    // prompt preview when the caller requested a silent run.
    silent: bool,
    env_context: &'a EnvironmentContext,
    initial_materialized: Option<MaterializedHarnessPrompt>,
    term: &'a Terminal,
    lifecycle_guard: &'a mut claudine::composition::LifecycleRunGuard<'guard>,
    initial_transition: DocumentTransition,
    // The ledger of the coordinator that owns this run, when one exists: the
    // invocation-wide ledger for `compose`/`inline-compose`, or a `sequence`
    // step's or `prompt:` task's own ledger. A terminal-event proxy commits against it and
    // surfaces the committed handoff up rather than adopting in place. `None`
    // only for the direct wrapper passthrough, which prepares no active document
    // and therefore refuses a hand-off instead of consuming one — see
    // [`surface_or_adopt_terminal_proxy`].
    handoff_ledger: Option<SharedRunLedger>,
    // An already-committed proxy handoff whose target this run adopts for its
    // staged bootstrap. `Some` when the command coordinator re-prepares a
    // proxied target: the hop was already committed against `handoff_ledger`, so
    // the loop runs the target's R4 staging (shell-free bootstrap → `initialize` →
    // stabilized reread → audit) without re-committing. `None` for a
    // directly-invoked document.
    adopted_handoff: Option<Box<claudine::composition::ProxyHandoff>>,
    // `true` when this run's document deferred its schema verdict because it
    // declares an `initialize` the setup pipeline has already routed. The loop
    // then owes it the tail of the staged boot — the stabilized reread and the
    // full audit — which is where the verdict is finally reached (R4).
    stabilize_after_initialize: bool,
    emit_prompt_timing: bool,
    /// Frames this run's live provider stdout under one sequence task's bar.
    ///
    /// Owned, not borrowed: the stdout reader thread takes it. `None` for the
    /// wrapper-passthrough path, which has no task to attribute to.
    task_frame_writer: Option<claudine::render::TaskFrameWriter>,
}

mod control_dispatch;
mod coordinator;
mod error_routing;
mod lifecycle_events;
mod proxy;
mod recovery_wait;
mod requeue;
mod target_launch;

use control_dispatch::*;
use coordinator::{ActiveDocumentCoordinator, BootstrapStage};
use error_routing::*;
use lifecycle_events::*;
use proxy::*;
pub(crate) use target_launch::{LaunchRebuildIntent, planned_fallback_model};
use target_launch::{RebuiltLaunchIdentity, rebuild_launch_identity, rebuild_target_launch};
#[allow(unused_imports)] // entirely dead_code until the rendezvous backend lands
use requeue::*;

#[allow(clippy::too_many_arguments)]
#[allow(unused_assignments)]
pub(crate) fn run_harness_loop(
    provider: Provider,
    profile: &dyn super::super::profile::WrapperProfile,
    child_cwd: &Path,
    effective_non_interactive: bool,
    cli_timeout: Option<String>,
    cli_step_timeout: Option<String>,
    cli_stall_timeout: Option<String>,
    cli_model: Option<String>,
    launch_intent: LaunchRebuildIntent,
    base_env: &HashMap<OsString, OsString>,
    prompt_state: &mut HarnessPromptState,
    repo_root: Option<&Path>,
    shell_options: claudine::harness::ShellApprovalOptions,
    show_checks: bool,
    stream_verbosity: Verbosity,
    detail_requested: bool,
    silent: bool,
    env_context: &EnvironmentContext,
    initial_materialized: Option<MaterializedHarnessPrompt>,
    term: &Terminal,
    lifecycle_guard: &mut claudine::composition::LifecycleRunGuard<'_>,
    // The transition an upstream `initialize` route already decided:
    // `Continue` for an ordinary run, or `Proxy` when the launched document's
    // `initialize` stack handed off. The coordinator commits it exactly as it
    // commits a proxy raised by a terminal event — one commit point, one set
    // of resolution and cycle semantics, no second channel.
    initial_transition: DocumentTransition,
    // The owning coordinator's ledger, or `None` for the direct wrapper
    // passthrough. See [`HarnessLoopCtx::handoff_ledger`].
    handoff_ledger: Option<SharedRunLedger>,
    // An already-committed proxy handoff whose target this run adopts for its
    // staged bootstrap, or `None` for a directly-invoked document. See
    // [`HarnessLoopCtx::adopted_handoff`].
    adopted_handoff: Option<Box<claudine::composition::ProxyHandoff>>,
    // Whether a directly-invoked document still owes the post-`initialize`
    // stabilized reread. See [`HarnessLoopCtx::stabilize_after_initialize`].
    stabilize_after_initialize: bool,
    // When `true`, every structured-stream attempt in the harness loop
    // emits the prompt-scoped timing header and — if the parsed plan
    // carries `timeout_warn` / `step_timeout_warn` — their fire-once
    // warning lines. Wrapper passthrough callers with no prompt file
    // pass `false` to suppress the header entirely; composition callers
    // pass `true`.
    emit_prompt_timing: bool,
    task_frame_writer: Option<claudine::render::TaskFrameWriter>,
) -> Result<HarnessLoopResult> {
    let ctx = HarnessLoopCtx {
        provider,
        profile,
        child_cwd,
        effective_non_interactive,
        cli_timeout,
        cli_step_timeout,
        cli_stall_timeout,
        cli_model,
        launch_intent,
        base_env,
        prompt_state,
        repo_root,
        shell_options,
        show_checks,
        stream_verbosity,
        detail_requested,
        silent,
        env_context,
        initial_materialized,
        term,
        lifecycle_guard: &mut *lifecycle_guard,
        initial_transition,
        handoff_ledger,
        adopted_handoff,
        stabilize_after_initialize,
        emit_prompt_timing,
        task_frame_writer,
    };
    let result = match run_harness_loop_inner(ctx) {
        Err(error) if claudine::composition::lifecycle::cancellation::requested() => {
            let info = LifecycleErrorInfo::from_error_or_action("cancelled_setup", error.as_ref());
            if let Some(event) = info.event.occurrence() {
                lifecycle_guard.emitter().emit_user_event(LifecycleSignal::Cancelled, &event.with_severity(darkmatter::user_events::EventSeverity::Warn), term);
            } else { lifecycle_guard.emitter().emit_warn(info.msg.as_str(), term); }
            return Ok((130, None, None, None));
        }
        result => result?,
    };
    match result {
        LoopStep::Return(result) => Ok(result),
        LoopStep::Abort { reason, code } => Err(eyre!("{reason} (exit code {code})")),
        LoopStep::NextAttempt => unreachable!("the harness loop owns attempt re-entry"),
    }
}

struct HarnessLoopState<'a, 'guard> {
    run: HarnessLoopCtx<'a, 'guard>,
    effect_engine: EffectEngine,
    harness_context: CachedHarnessLoopContext,
    initial_materialized: Option<MaterializedHarnessPrompt>,
    harness_perf: Option<crate::perf::AgentExecutionPerf>,
    loop_start: std::time::Instant,
    /// The one owner of the active document's mutable execution state — the
    /// provider-attempt slice (number, live session, resume follow-up) and the
    /// enclosing iteration's retry/resume budgets. There is no parallel copy:
    /// the attempt number, the ceilings, and the resume session all read from
    /// here. A proxy discards it wholesale (see [`ActiveDocumentCoordinator::adopt`]).
    active: claudine::composition::ActiveDocumentState,
    coordinator: ActiveDocumentCoordinator,
    /// The active document's inline guard, when it is an `inline-compose`
    /// document. `None` for direct compose and wrapper passthrough.
    inline: Option<InlineOperation>,
}

/// The operation-level inline guard for whichever document is active.
///
/// Captured once, from the read the provider will actually run against, and
/// retained across every `retry`/`resume` of that document. A proxy never
/// reaches here: a hand-off ends this loop and the target's own run captures
/// its own baseline, which is exactly the "discard on proxy" rule (spec §D4).
#[derive(Clone)]
struct InlineOperation {
    /// The document exactly as it stood before the provider was launched.
    guard: claudine::composition::InlineClosurePlan,
    /// Whether an earlier attempt of this operation already wrote a
    /// meaningfully changed body, so a metadata-only recovery is not refused as
    /// unchanged (AC18).
    body_changed: bool,
}

/// Which completion policy this run's prompt mode is judged under.
///
/// `None` for the direct provider wrappers: a passthrough run prepares no
/// active document, so there is no instance to validate and no artifact to
/// reconcile.
const fn completion_mode(
    mode: HarnessPromptMode,
) -> Option<claudine::composition::CompositionMode> {
    match mode {
        HarnessPromptMode::Inline => {
            Some(claudine::composition::CompositionMode::InlineFrontmatterPrompt)
        }
        HarnessPromptMode::Compose => {
            Some(claudine::composition::CompositionMode::ChainedDocument)
        }
        HarnessPromptMode::Passthrough => None,
    }
}

/// Restore the active document to its captured baseline before failure handling.
///
/// A successful restore is silent by contract and clears the operation's
/// body-change evidence: the document is the baseline again, so recovery starts
/// where the first attempt did. When restoration itself fails the initiating
/// diagnostic is untouched — it still decides the terminal signal, the `err.*`,
/// and the exit code — and the typed rollback cause is rendered beside it,
/// naming the path and the I/O detail, because a caller about to read "the
/// agent did not update X" needs to know the file is not what it was.
fn rollback_inline_document(inline: Option<&mut InlineOperation>, term: &Terminal) {
    let Some(operation) = inline else {
        return;
    };
    match claudine::composition::restore_inline_baseline(&operation.guard) {
        Ok(()) => operation.body_changed = false,
        Err(rollback) => {
            if let Some(occurrence) = rollback.user_event_occurrence() {
                crate::output::error_walker::emit_user_event(&occurrence, term);
            }
        }
    }
}

impl<'a, 'guard> HarnessLoopState<'a, 'guard> {
    /// Open the loop's state, committing any transition the upstream
    /// `initialize` route already decided.
    ///
    /// ## Errors
    ///
    /// Returns the typed commit failure when an upstream `initialize` proxy
    /// names a target that cannot be resolved or that the ledger refuses. The
    /// same commit runs for a proxy raised mid-run, so both fail identically.
    fn new(mut run: HarnessLoopCtx<'a, 'guard>) -> Result<Self> {
        let source_repo_root = run
            .prompt_state
            .repository_root_or(run.repo_root)
            .map(Path::to_path_buf);
        // Lifecycle writes stay inside the caller's launch scope, not the
        // prompt's own repository (they differ when the prompt comes from a
        // shared library).
        //
        // A direct wrapper's memory-file harness hosts no lifecycle (its guard
        // is built over an empty configuration), so a failed launch discovery
        // must not stop that provider run; every composition route reaching
        // here already passed this check in `construct_lifecycle_runtime`.
        let checked_invocation = if run.lifecycle_guard.config().is_empty() {
            None
        } else {
            run.prompt_state.invocation_context.as_ref()
        };
        let mutation_root = claudine::invocation_context::lifecycle_mutation_root(
            checked_invocation,
            run.prompt_state.file_resolution_context(),
        )?
        .to_path_buf();
        let effect_engine = EffectEngine::builder()
            .mutation_root(&mutation_root)
            .auto_rehash(false)
            .build();
        let harness_context = CachedHarnessLoopContext::with_shell_options(
            &run.prompt_state.source_path,
            source_repo_root.as_deref(),
            run.shell_options.clone(),
        );
        // The chain originates at the document whose lifecycle the guard was
        // built for — the router, when an upstream `initialize` proxy is being
        // committed below — so a hop back to it is a cycle from the first hop.
        let mut coordinator = ActiveDocumentCoordinator::new(
            run.lifecycle_guard.context().source_path.to_path_buf(),
            run.shell_options.approval_cache.clone(),
        );
        // Established before the initial commit rather than in the struct
        // literal below: an upstream `initialize` proxy is committed here, and
        // `adopt` discards the active-document state of the document it replaces.
        let mut active = claudine::composition::ActiveDocumentState::initial();
        if let DocumentTransition::Proxy(request) =
            std::mem::replace(&mut run.initial_transition, DocumentTransition::Continue)
        {
            coordinator.adopt(
                request,
                run.prompt_state,
                run.lifecycle_guard,
                &mut active,
            )?;
        }
        // The command coordinator already committed this handoff against the
        // shared ledger (an `initialize`-route commit-while-live or a
        // terminal-route commit). Adopt it without re-committing so the target's
        // R4 staging runs here — the one canonical bootstrap for every route —
        // rather than the setup pipeline routing the target's `initialize` a
        // second time.
        if let Some(handoff) = run.adopted_handoff.take() {
            coordinator.adopt_committed(
                *handoff,
                run.prompt_state,
                run.lifecycle_guard,
                &mut active,
            );
        }
        // A directly-invoked document that deferred its verdict arms only the
        // tail of the boot. `arm_stabilization` yields to an already-armed full
        // bootstrap, so a document that is both adopted and initialize-declaring
        // still runs exactly one boot.
        if run.stabilize_after_initialize {
            coordinator.arm_stabilization();
        }
        let initial_materialized = run.initial_materialized.take();
        Ok(Self {
            run,
            effect_engine,
            harness_context,
            initial_materialized,
            harness_perf: None,
            loop_start: std::time::Instant::now(),
            active,
            coordinator,
            inline: None,
        })
    }
}

/// One document read plus the launch bundle rebuilt from *that same read*.
///
/// R8 requires an attempt's refreshed body, lifecycle, context, and launch plan
/// to come from one coherent prepared document. Pairing the two in one value is
/// what makes that structural rather than conventional: the child-environment
/// overlay and the session-compatibility key are now derived from a single
/// rebuild, so the key cannot describe a different plan than the environment the
/// child receives.
///
/// It is the whole launch plan: provider argv, the spawned profile and binary,
/// the session mode, the permission mode, and MCP runtime injection all come
/// from this one value, via the re-entrant builder in
/// [`crate::commands::wrap::launch_plan`] — as do the provider-dependent
/// execution adapters (noise policy, stderr suppression, the Codex output
/// artifact, and the dispatch context) the attempt runs with.
struct AttemptDocument {
    materialized: MaterializedHarnessPrompt,
    launch: RebuiltLaunchIdentity,
    /// The fresh read this document was prepared from, with its approvals.
    /// `None` for the command's seed. Only a successful first-attempt
    /// stabilization hands it on ([`HarnessPromptState::stabilized_source`]).
    retained: Option<RetainedLoopSource>,
    /// The text the fresh read loaded and the top-level keys the run
    /// layered over it, kept past the hand-off of `retained`. `None` for the
    /// command's seed.
    authored: Option<(String, std::collections::BTreeSet<String>)>,
}

struct PreparedHarnessAttempt {
    document: AttemptDocument,
    plan: claudine::harness::HarnessPlan,
}

struct AttemptPromptPreparation<'a> {
    prompt_state: &'a mut HarnessPromptState,
    harness_context: &'a mut CachedHarnessLoopContext,
    initial_materialized: &'a mut Option<MaterializedHarnessPrompt>,
    child_cwd: &'a Path,
    repo_root: Option<&'a Path>,
    effective_non_interactive: bool,
    show_checks: bool,
    detail_requested: bool,
    silent: bool,
    /// The command's `--silent`/`--quiet` policy, as the same `Verbosity` the
    /// direct command derives. Read by [`emit_launch_warnings`].
    stream_verbosity: Verbosity,
}

struct AttemptLifecycleExecution<'a, 'guard> {
    guard: &'a mut claudine::composition::LifecycleRunGuard<'guard>,
    effect_engine: &'a EffectEngine,
    term: &'a Terminal,
    loop_start: std::time::Instant,
}

struct AttemptRetryProxyControl<'a> {
    active: &'a mut claudine::composition::ActiveDocumentState,
    coordinator: &'a mut ActiveDocumentCoordinator,
    provider: Provider,
    profile: &'a dyn crate::commands::wrap::profile::WrapperProfile,
    /// Immutable invocation launch intent, read by the R6 target launch rebuild
    /// when a proxied target's launch identity is recomputed. Explicit `--model`
    /// stays authoritative over any target frontmatter `model:`.
    cli_model: Option<&'a str>,
    /// The immutable invocation intent the per-attempt launch rebuild resolves
    /// the refreshed document against (R8).
    launch_intent: &'a LaunchRebuildIntent,
    /// The owning coordinator's ledger a terminal-event proxy commits against
    /// before surfacing up — the invocation ledger on the compose path, the
    /// step's own ledger inside a `sequence`. `None` only for the direct wrapper
    /// passthrough, where a hand-off is refused rather than consumed.
    handoff_ledger: Option<&'a SharedRunLedger>,
}

struct ExecutedHarnessAttempt {
    materialized: MaterializedHarnessPrompt,
    outcome: claudine::harness::AttemptOutcome,
    iteration_signals: Option<IterationSummarySignals>,
    /// The provider this attempt actually spawned, carried out of the per-attempt
    /// bundle rather than re-read from the invocation-fixed `state.run`.
    ///
    /// Terminal recovery negotiates against the live session this attempt opened,
    /// so it must ask *this* provider's profile whether a `resume` is admissible
    /// (`WrapperProfile::supports_resume`) and name *this* provider in the
    /// unowned-hand-off diagnostic. After a Goose → Codex retry the invocation
    /// still says Goose, which would refuse a resume Codex supports — and admit
    /// one in the reverse direction that fails at spawn (review-10 finding 3).
    provider: Provider,
    /// The profile paired with [`Self::provider`], from the same bundle.
    profile: &'static dyn crate::commands::wrap::profile::WrapperProfile,
    /// The provider process exit as the failure report classifies it.
    native_exit: crate::output::native_exit::NativeExit,
    /// The forwarded tail this attempt launched with, from the same bundle.
    provider_tail: claudine::composition::ProviderTail,
}

enum PhaseResult<T> {
    Ready(T),
    Transition(Box<LoopStep>),
}

fn run_harness_loop_inner(ctx: HarnessLoopCtx<'_, '_>) -> Result<LoopStep> {
    let mut state = HarnessLoopState::new(ctx)?;
    let mut entered = false;
    loop {
        // Every re-entry (retry, resume, proxy adoption) is a new attempt with
        // its own, empty child cell. The first attempt keeps the cell its
        // caller prepared with, which its `initialize`/`start` already read.
        // Earlier materializations keep their own cells for their cleanup.
        if std::mem::replace(&mut entered, true) {
            state.run.prompt_state.attempt_pid = claudine::invocation_context::AttemptPid::default();
        }
        let prepared = match prepare_attempt_phase(&mut state)? {
            PhaseResult::Ready(prepared) => prepared,
            PhaseResult::Transition(step) if matches!(*step, LoopStep::NextAttempt) => continue,
            PhaseResult::Transition(step) => return Ok(*step),
        };
        // The baseline is captured from the read the provider is about to run
        // against — after the staged boot, so an `initialize`-time rewrite is
        // part of the baseline rather than something a rollback would undo. A
        // later attempt of the same document keeps the first capture: that is
        // what makes the guard operation-level rather than attempt-level.
        if state.inline.is_none()
            && let Some(guard) = prepared.document.materialized.inline_closure_plan.as_ref()
        {
            state.inline = Some(InlineOperation {
                guard: guard.clone(),
                body_changed: false,
            });
        }
        let executed = execute_attempt_phase(&mut state, prepared)?;
        match classify_attempt_phase(&mut state, executed)? {
            LoopStep::NextAttempt => continue,
            step => return Ok(step),
        }
    }
}

#[allow(unused_assignments)]
fn prepare_attempt_phase(
    state: &mut HarnessLoopState<'_, '_>,
) -> Result<PhaseResult<PreparedHarnessAttempt>> {
    let active_repo_root = state
        .run
        .prompt_state
        .repository_root_or(state.run.repo_root)
        .map(Path::to_path_buf);
    let mut prompt = AttemptPromptPreparation {
        prompt_state: state.run.prompt_state,
        harness_context: &mut state.harness_context,
        initial_materialized: &mut state.initial_materialized,
        child_cwd: state.run.child_cwd,
        repo_root: active_repo_root.as_deref(),
        effective_non_interactive: state.run.effective_non_interactive,
        show_checks: state.run.show_checks,
        detail_requested: state.run.detail_requested,
        silent: state.run.silent,
        stream_verbosity: state.run.stream_verbosity,
    };
    let mut lifecycle = AttemptLifecycleExecution {
        guard: state.run.lifecycle_guard,
        effect_engine: &state.effect_engine,
        term: state.run.term,
        loop_start: state.loop_start,
    };
    let mut control = AttemptRetryProxyControl {
        active: &mut state.active,
        coordinator: &mut state.coordinator,
        provider: state.run.provider,
        profile: state.run.profile,
        cli_model: state.run.cli_model.as_deref(),
        launch_intent: &state.run.launch_intent,
        handoff_ledger: state.run.handoff_ledger.as_ref(),
    };
    let _attempt_cycle_span = info_span!(
        "harness_attempt_cycle",
        provider = %control.provider,
        attempt = control.active.iteration().attempt().number(),
        prompt_mode = harness_prompt_mode_label(prompt.prompt_state.mode),
        source_path = %prompt.prompt_state.source_path.display(),
    )
    .entered();
    let permissions = prompt.prompt_state.shell_permissions();
    prompt.harness_context.refresh(
        &prompt.prompt_state.source_path,
        prompt.prompt_state.repository_root_or(prompt.repo_root),
        permissions,
    );
    if let Some(step) = initialize_adopted_target_phase(&mut prompt, &mut lifecycle, &mut control)? {
        return Ok(PhaseResult::Transition(Box::new(step)));
    }
    preflight_fresh_document_phase(
        &mut prompt,
        &mut lifecycle,
        control.active.iteration().attempt().number(),
        control.coordinator.bootstrap_pending(),
        control.launch_intent.cli_yolo,
    )?;
    // A document still owing its staged boot is being read *before* its own
    // `initialize`, which may add or repair the very property a schema verdict
    // would reject; the stabilized reread inside the boot judges it instead (R4).
    let bootstrap_read_schema = if control.coordinator.bootstrap_pending() {
        claudine::composition::SchemaStage::DeferToStabilizedReread
    } else {
        claudine::composition::SchemaStage::Validate
    };
    let mut document = materialize_attempt_prompt_phase(
        &mut prompt,
        &mut lifecycle,
        &control,
        bootstrap_read_schema,
    )?;

    if let Some(step) = bootstrap_adopted_document_phase(
        &mut prompt,
        &mut lifecycle,
        &mut control,
        &mut document,
    )? {
        return Ok(PhaseResult::Transition(Box::new(step)));
    }
    install_recovery_preparation(&mut prompt, &mut lifecycle, &document.materialized)?;
    publish_pass_preparation(prompt.prompt_state, lifecycle.guard, &document.materialized);

    if let Some(step) = admit_prompt_phase(&mut prompt, &mut lifecycle, &mut control, &document.materialized, document.authored.as_ref())? {
        return Ok(PhaseResult::Transition(Box::new(step)));
    }

    let plan = prepare_harness_plan_phase(
        &mut prompt,
        &mut lifecycle,
        &control,
        &document,
    )?;

    if let Some(step) = start_lifecycle_phase(
        &mut prompt,
        &mut lifecycle,
        &mut control,
        &document.materialized,
    )? {
        return Ok(PhaseResult::Transition(Box::new(step)));
    }

    Ok(PhaseResult::Ready(PreparedHarnessAttempt { document, plan }))
}

/// The attempt's admission check, after its stabilized read and before
/// `start` and the provider: a required prompt property this attempt can
/// never supply refuses it through `blocked`, and every other completion
/// finding is reported as a warning before the launch goes ahead.
///
/// One check per attempt: retry, resume, and an adopted handoff each re-enter
/// here with their own values and remaining recoveries.
fn admit_prompt_phase(
    prompt: &mut AttemptPromptPreparation<'_>,
    lifecycle: &mut AttemptLifecycleExecution<'_, '_>,
    control: &mut AttemptRetryProxyControl<'_>,
    materialized: &MaterializedHarnessPrompt,
    authored: Option<&(String, std::collections::BTreeSet<String>)>,
) -> Result<Option<LoopStep>> {
    let mode = match prompt.prompt_state.mode {
        HarnessPromptMode::Passthrough => return Ok(None),
        HarnessPromptMode::Compose => claudine::composition::CompositionMode::ChainedDocument,
        HarnessPromptMode::Inline => claudine::composition::CompositionMode::InlineFrontmatterPrompt,
    };
    let attempt = control.active.iteration().attempt().number();
    let proxy_hops_used = {
        let shared = control.handoff_ledger.map(|ledger| ledger.lock().unwrap());
        shared.as_deref().unwrap_or_else(|| control.coordinator.ledger()).chain().len()
    };
    // What the completion check's `failure` could still do: a spent budget
    // or a provider that cannot resume supplies no repair.
    let recovery = darkmatter::lifecycle::prompt_completion::RecoveryAvailability {
        retry: control.active.iteration().retry_budget().permits(attempt),
        resume: control.profile.supports_resume() && control.active.iteration().resume_budget().permits(attempt),
        proxy: !darkmatter::lifecycle::policy::proxy_budget_exhausted(proxy_hops_used),
    };
    let verdict = claudine::composition::admission::PromptAdmission::new(
        &prompt.prompt_state.source_path,
        mode,
        materialized.launch_schema.as_ref(),
        &materialized.frontmatter,
        materialized.lifecycle.as_ref(),
    )
    .with_inline_plan(materialized.inline_closure_plan.as_ref())
    .with_recovery(recovery)
    .check();
    let reported = (!prompt.silent && !verdict.warnings.is_empty()) || verdict.refusal.is_some();
    // The text the attempt composed locates each declaration: a fresh read's,
    // or for the command's seed the file the invocation just read.
    let read = (reported && authored.is_none())
        .then(|| std::fs::read_to_string(&prompt.prompt_state.source_path).ok())
        .flatten();
    let (text, supplied) = match authored {
        Some((text, supplied)) => (Some(text.as_str()), supplied.clone()),
        None => (read.as_deref(), super::prompt::supplied_keys(prompt.prompt_state)),
    };
    if !prompt.silent && !verdict.warnings.is_empty() {
        let source_path = &prompt.prompt_state.source_path;
        let records: Vec<_> = verdict
            .warnings
            .iter()
            .map(|finding| CompositionError::required_property_record(source_path, finding, text, &supplied))
            .collect();
        crate::output::error_walker::emit_document_entries(&records);
    }
    let Some(error) = verdict.refusal else { return Ok(None) };
    let error = match text {
        Some(text) => {
            let stderr_is_tty = std::io::stderr().is_terminal() || std::env::var_os("FORCE_COLOR").is_some();
            error.enrich_supplied_frontmatter(text, &supplied, stderr_is_tty)
        }
        None => error,
    }
    .capture_user_event();
    let err_info = LifecycleErrorInfo::from_composition_error(&error);
    let lifecycle_guard = &mut *lifecycle.guard;
    let prompt_state = &mut *prompt.prompt_state;
    let repo_root = prompt.repo_root;
    let recovery = {
        let shared = control.handoff_ledger.map(|ledger| ledger.lock().unwrap());
        let ledger: &RunLedger = shared.as_deref().unwrap_or_else(|| control.coordinator.ledger());
        drive_terminal_recovery(
            lifecycle_guard,
            LifecycleSignal::Blocked,
            Some(&err_info),
            materialized,
            repo_root,
            lifecycle.term,
            lifecycle.effect_engine,
            lifecycle.loop_start,
            attempt,
            control.active.iteration_mut(),
            None,
            control.profile,
            control.provider,
            prompt_state,
            ledger,
            prompt.show_checks,
        )?
    };
    match recovery {
        TerminalRecovery::NextAttempt => Ok(Some(LoopStep::NextAttempt)),
        TerminalRecovery::Proxy(request) => surface_or_adopt_terminal_proxy(
            control.handoff_ledger,
            control.provider,
            request,
            repo_root,
            prompt_state,
            lifecycle_guard,
            materialized,
            lifecycle.term,
            lifecycle.effect_engine,
            lifecycle.loop_start,
            None,
            None,
        )
        .map(Some),
        TerminalRecovery::Cancelled => Ok(Some(settle_cancelled_recovery(
            None, lifecycle_guard, materialized, prompt_state,
            repo_root, lifecycle.term, lifecycle.effect_engine, lifecycle.loop_start, None, None,
        ))),
        // Nothing recovered: the refusal is the run's outcome.
        TerminalRecovery::Completed => Err(error.into()),
    }
}

fn start_lifecycle_phase(
    prompt: &mut AttemptPromptPreparation<'_>,
    lifecycle: &mut AttemptLifecycleExecution<'_, '_>,
    control: &mut AttemptRetryProxyControl<'_>,
    materialized: &MaterializedHarnessPrompt,
) -> Result<Option<LoopStep>> {
    let attempt = control.active.iteration().attempt().number();
    let profile = control.profile;
    let provider = control.provider;
    let handoff_ledger = control.handoff_ledger;
    let active = &mut *control.active;
    let coordinator = &mut *control.coordinator;
    let prompt_state = &mut *prompt.prompt_state;
    let repo_root = prompt.repo_root;
    let show_checks = prompt.show_checks;
    let lifecycle_guard = &mut *lifecycle.guard;
    let effect_engine = lifecycle.effect_engine;
    let term = lifecycle.term;
    let loop_start = lifecycle.loop_start;
    if claudine::composition::lifecycle::cancellation::requested() {
        run_cancelled_prompt_cleanup(
            lifecycle_guard, materialized, &prompt_state.source_path,
            repo_root, term, effect_engine, loop_start,
        );
        return Ok(Some(LoopStep::Return((130, None, None, None))));
    }
    let start_outcome = run_start_lifecycle_event(
        lifecycle_guard,
        materialized,
        &prompt_state.source_path,
        repo_root,
        term,
        effect_engine,
        None,
        loop_start,
    );
    if claudine::composition::lifecycle::cancellation::requested() {
        run_cancelled_prompt_cleanup(
            lifecycle_guard, materialized, &prompt_state.source_path,
            repo_root, term, effect_engine, loop_start,
        );
        return Ok(Some(LoopStep::Return((130, None, None, None))));
    }
    let start_early = start_outcome.evaluation_error.as_ref().map(|info| {
        crate::output::error_walker::emit_lifecycle_evaluation_error_early(
            &prompt_state.source_path,
            "start",
            info,
            term,
        )
    });
    let catch_result = run_catch_protocol(
        lifecycle_guard,
        LifecycleSignal::Start,
        start_outcome.clone(),
        materialized,
        &prompt_state.source_path,
        repo_root,
        term,
        effect_engine,
        None,
        loop_start,
    );
    if catch_result.evaluation_error_signal.is_some() {
        return Err(surface_protocol_evaluation(
            &catch_result,
            LifecycleSignal::Start,
            &prompt_state.source_path,
            start_early,
            term,
        ));
    }
    if let Some(setup_error) = catch_result.setup_error.as_ref() {
        return Err(CompositionError::from_lifecycle_error(LifecycleSignal::Start, setup_error).into());
    }
    if let Some(ref control) = catch_result.control {
        match control {
            StackControl::Error { .. } => {
                unreachable!("the catch protocol consumes start error control")
            }
            StackControl::Stop => {}
            StackControl::Break { .. } => {
                return settle_break_before_launch(
                    lifecycle_guard,
                    materialized,
                    &prompt_state.source_path,
                    repo_root,
                    term,
                    effect_engine,
                    loop_start,
                );
            }
            _ => {
                // Provenance and the hop/cycle check use the shared invocation
                // ledger on the compose path (so a hop back to an invocation
                // ancestor is checked against the complete chain), and the
                // harness-local coordinator ledger on the sequence path. The lock
                // guard is dropped before the surface/adopt commit re-locks.
                let dispatch = {
                    let shared_guard = handoff_ledger.map(|l| l.lock().unwrap());
                    let ledger_ref: &RunLedger =
                        shared_guard.as_deref().unwrap_or_else(|| coordinator.ledger());
                    dispatch_terminal_control(
                        LifecycleSignal::Start,
                        &start_outcome,
                        attempt,
                        active.iteration_mut(),
                        None,
                        profile,
                        provider,
                        prompt_state,
                        materialized,
                        lifecycle_guard,
                        ledger_ref,
                        term,
                        show_checks,
                    )
                };
                match dispatch {
                TerminalControlAction::Continue => {
                    // The attempt slice was advanced on `active` by the dispatch;
                    // the next iteration reads its number from there.
                    return Ok(Some(LoopStep::NextAttempt));
                }
                TerminalControlAction::Proxy(request) => {
                    // Compose: commit against the shared ledger and surface up so
                    // the command coordinator re-prepares the target through the
                    // full canonical launch pipeline. Sequence: adopt in place. No
                    // attempt has run at `start`, so no perf/signals ride along.
                    return Ok(Some(surface_or_adopt_terminal_proxy(
                        handoff_ledger,
                        provider,
                        request,
                        repo_root,
                        prompt_state,
                        lifecycle_guard,
                        materialized,
                        term,
                        effect_engine,
                        loop_start,
                        None,
                        None,
                    )?));
                }
                TerminalControlAction::Abort(err) => {
                    let finalize_outcome = run_lifecycle_event(
                        lifecycle_guard,
                        LifecycleSignal::Finalize,
                        materialized,
                        &prompt_state.source_path,
                        repo_root,
                        term,
                        effect_engine,
                        None,
                        loop_start,
                    );
                    if let Some(eval_info) = finalize_outcome.evaluation_error.as_ref() {
                        return Err(
                            crate::output::error_walker::emit_lifecycle_evaluation_error_block(
                                CompositionError::lifecycle_evaluation(
                                    "finalize",
                                    &prompt_state.source_path,
                                    eval_info,
                                ),
                                term,
                            )
                            .into(),
                        );
                    }
                    return Err(err);
                }
                TerminalControlAction::Cancelled => {
                    run_cancelled_recovery_cleanup(
                        lifecycle_guard, materialized, &prompt_state.source_path,
                        repo_root, term, effect_engine, loop_start,
                    );
                    return Ok(Some(LoopStep::Return((130, None, None, None))));
                }
                TerminalControlAction::Fallthrough => {}
                }
            }
        }
    }
    Ok(None)
}

/// Settle a `break` fired before the provider launched (from `start`, or a
/// handoff target's `initialize`): no further event fires but `finalize`,
/// once, and the document publishes nothing. The loop the break ends reads it
/// from its slot.
///
/// ## Errors
///
/// A failed `finalize`, which beats the pending break.
#[allow(clippy::too_many_arguments)]
fn settle_break_before_launch(
    lifecycle_guard: &mut claudine::composition::LifecycleRunGuard<'_>,
    materialized: &MaterializedHarnessPrompt,
    source_path: &Path,
    repo_root: Option<&Path>,
    term: &Terminal,
    effect_engine: &EffectEngine,
    loop_start: std::time::Instant,
) -> Result<Option<LoopStep>> {
    lifecycle_guard.defuse();
    let finalize = run_lifecycle_event(
        lifecycle_guard,
        LifecycleSignal::Finalize,
        materialized,
        source_path,
        repo_root,
        term,
        effect_engine,
        None,
        loop_start,
    );
    if let Some(info) = finalize.evaluation_error.as_ref() {
        return Err(crate::output::error_walker::emit_lifecycle_evaluation_error_block(
            CompositionError::lifecycle_evaluation("finalize", source_path, info),
            term,
        )
        .into());
    }
    if let Some(StackControl::Error { reason }) = finalize.control.as_ref() {
        let info = LifecycleErrorInfo::from_explicit_error(Some("finalize"), reason.as_deref(), "lifecycle finalize marked the run as failed");
        return Err(CompositionError::from_lifecycle_error(LifecycleSignal::Finalize, &info).into());
    }
    Ok(Some(LoopStep::Return((0, None, None, None))))
}

#[allow(clippy::too_many_arguments)]
fn run_start_lifecycle_event(
    lifecycle_guard: &mut claudine::composition::LifecycleRunGuard<'_>,
    materialized: &MaterializedHarnessPrompt,
    source_path: &Path,
    repo_root: Option<&Path>,
    term: &Terminal,
    effect_engine: &EffectEngine,
    err: Option<&LifecycleErrorInfo>,
    loop_start: std::time::Instant,
) -> LifecycleEventOutcome {
    run_lifecycle_event(
        lifecycle_guard,
        LifecycleSignal::Start,
        materialized,
        source_path,
        repo_root,
        term,
        effect_engine,
        err,
        loop_start,
    )
}

/// Install a retried or resumed attempt's fresh read: its lifecycle actions
/// and the context they were prepared against, before its plan is checked.
///
/// A recovery attempt is a new composition run, so its `start`, and the
/// `blocked`/`finalize` a later setup failure routes through, read the
/// attempt's own preparation rather than the attempt it replaced. Its refreshed
/// lifecycle shell commands are audited first, under the policy frozen on the
/// first attempt; a refusal leaves the previous actions and context in place
/// for the failure route. Any other entry is left as installed.
///
/// ## Errors
///
/// A lifecycle shell command the frozen policy refuses, routed through the
/// previous `blocked`/`finalize`.
fn install_recovery_preparation(
    prompt: &mut AttemptPromptPreparation<'_>,
    lifecycle: &mut AttemptLifecycleExecution<'_, '_>,
    materialized: &MaterializedHarnessPrompt,
) -> Result<()> {
    let entry = match prompt.prompt_state.entry {
        claudine::composition::DocumentEntryReason::Retry => EntryReason::Retry,
        claudine::composition::DocumentEntryReason::Resume => EntryReason::Resume,
        _ => return Ok(()),
    };
    let (Some(config), Some(context)) =
        (materialized.lifecycle.clone(), materialized.compose_context.clone())
    else {
        return Ok(());
    };
    if let Err(error) = run_check(claudine_preflight(), LIFECYCLE_SHELL_AUDIT, CheckStage::InRun, entry, || {
        claudine::composition::resolve_lifecycle_shell_approvals(
            &config,
            &prompt.prompt_state.source_path,
            &LifecycleSignal::ALL,
            prompt.harness_context.shell_options(),
        )
    }) {
        let previous = recovery_failure_view(prompt.prompt_state);
        return Err(bootstrap_blocked(prompt, lifecycle, &previous, error.into()));
    }
    crate::commands::wrap::composition::staged_boot::install_prepared_lifecycle(
        lifecycle.guard,
        config,
        context,
        materialized.document_epoch.as_ref(),
        prompt.prompt_state.invocation_context.as_ref(),
    );
    Ok(())
}

/// Record the preparation this attempt is about to run with, for the owning
/// loop's gate, condition, and actions: the context installed on the guard and
/// the frontmatter and epoch of the same materialization.
///
/// Passthrough runs carry no loop feedback.
fn publish_pass_preparation(
    prompt_state: &mut HarnessPromptState,
    guard: &claudine::composition::LifecycleRunGuard<'_>,
    materialized: &MaterializedHarnessPrompt,
) {
    if matches!(prompt_state.mode, HarnessPromptMode::Passthrough) {
        return;
    }
    let Some(context) = guard
        .effective_prepared_context()
        .or(materialized.compose_context.as_ref())
        .cloned()
    else {
        return;
    };
    prompt_state.pass_preparation = Some(LoopPassPreparation {
        context,
        frontmatter: materialized.frontmatter.as_object().cloned().unwrap_or_default(),
        document_epoch: materialized.document_epoch.clone(),
        attempt_pid: materialized.attempt_pid.clone(),
        sender: materialized.sender.clone(),
    });
}

/// The document view a recovery attempt's failure routes through before its
/// own preparation is installed: no frontmatter, the epoch of the last
/// preparation installed for this pass, which a recovery preflight may already
/// have moved past, and the recovery attempt's own (still empty) cell, never
/// the previous attempt's child.
///
/// A `proxy` or `prep` its stacks make still sends the document's state: its
/// last read's sender and the invocation's runtime cell, so the target gets
/// the invocation's setters and the source's live state. A proxy target not
/// yet read sends only what the invocation supplies.
fn recovery_failure_view(prompt_state: &HarnessPromptState) -> MaterializedHarnessPrompt {
    let file_resolution_context = prompt_state.file_resolution_context().clone();
    let sender = prompt_state.sender.clone().unwrap_or_else(|| {
        claudine::composition::CallSender::new(
            claudine::composition::DocumentInputSnapshot::new(serde_json::Map::new(), file_resolution_context.clone()),
            claudine::composition::InvocationInputLayers::from_layers(&prompt_state.input_layers),
        )
    });
    let mut view = empty_materialized_prompt(
        file_resolution_context,
        prompt_state.input_layers.loop_values.clone(),
        prompt_state.attempt_pid.clone(),
    );
    view.sender = Some(sender);
    view.runtime_state = std::sync::Arc::clone(&prompt_state.runtime_state);
    view.document_epoch = prompt_state
        .pass_preparation
        .as_ref()
        .and_then(|preparation| preparation.document_epoch.clone());
    view
}

/// Stages 1-3 of the staged boot: the bootstrap read's narrow initialize-shell
/// gate, then `initialize` itself.
///
/// Returns `Some(step)` when `initialize` ended the run — a clean `skip`, or a
/// chained proxy that hands the run to a further target — and `None` when the
/// document is cleared to stabilize.
///
/// ## Errors
///
/// A bootstrap validation failure precedes installation of the document's
/// lifecycle config and surfaces directly as a typed diagnostic. Once the gate
/// passes, initialization runs under the installed config and retains its
/// ordinary lifecycle error routing.
fn run_initialize_stages(
    prompt: &mut AttemptPromptPreparation<'_>,
    lifecycle: &mut AttemptLifecycleExecution<'_, '_>,
    control: &mut AttemptRetryProxyControl<'_>,
    materialized: &mut MaterializedHarnessPrompt,
) -> Result<Option<LoopStep>> {
    // Canonical preparation rejects shell actions in initialization.
    let bootstrap_lifecycle = match materialized.lifecycle.clone() {
        Some(config) => config,
        None => {
            return Err(target_bootstrap_failed(
                prompt,
                control.coordinator,
                claudine::composition::ProxyBootstrapStage::BootstrapRead,
            ));
        }
    };

    lifecycle.guard.set_config(bootstrap_lifecycle);
    // The adopted target's bootstrap walk, before its `initialize` fires.
    prewarm_materialized(
        lifecycle.guard.context().settings,
        prompt.prompt_state.invocation_context.as_ref(),
        materialized,
    );

    if claudine::composition::lifecycle::cancellation::requested() {
        run_cancelled_prompt_cleanup(
            lifecycle.guard, materialized, &prompt.prompt_state.source_path,
            prompt.repo_root, lifecycle.term, lifecycle.effect_engine, lifecycle.loop_start,
        );
        return Ok(Some(LoopStep::Return((130, None, None, None))));
    }
    // Stage 3 — `initialize`, through the normal evaluator.
    let chain = control.coordinator.ledger().chain().to_vec();
    let initialize = run_target_initialize(
        lifecycle.guard,
        materialized,
        &prompt.prompt_state.source_path,
        prompt.repo_root,
        &chain,
        lifecycle.term,
        lifecycle.effect_engine,
        lifecycle.loop_start,
    );
    if claudine::composition::lifecycle::cancellation::requested() {
        run_cancelled_prompt_cleanup(
            lifecycle.guard, materialized, &prompt.prompt_state.source_path,
            prompt.repo_root, lifecycle.term, lifecycle.effect_engine, lifecycle.loop_start,
        );
        return Ok(Some(LoopStep::Return((130, None, None, None))));
    }
    match initialize {
        TargetInitializeAction::Proceed => {}
        TargetInitializeAction::ExitCleanly => {
            return Ok(Some(LoopStep::Return((0, None, None, None))));
        }
        TargetInitializeAction::Break => {
            return settle_break_before_launch(
                lifecycle.guard,
                materialized,
                &prompt.prompt_state.source_path,
                prompt.repo_root,
                lifecycle.term,
                lifecycle.effect_engine,
                lifecycle.loop_start,
            );
        }
        TargetInitializeAction::Abort(error) => return Err(error),
        TargetInitializeAction::Reproxy(request) => {
            // A chained proxy hands off exactly like a terminal-event proxy: on
            // the compose/sequence path it commits against the shared invocation
            // ledger while the target's `initialize` guard is still live to catch
            // a refused hop, then surfaces the committed handoff up so the command
            // coordinator re-prepares the next target through the same canonical
            // launch pipeline and staged bootstrap — one atomic hop at a time.
            // Only the direct-passthrough (no shared ledger) still adopts in place.
            return Ok(Some(surface_or_adopt_terminal_proxy(
                control.handoff_ledger,
                control.provider,
                request,
                prompt.repo_root,
                prompt.prompt_state,
                lifecycle.guard,
                materialized,
                lifecycle.term,
                lifecycle.effect_engine,
                lifecycle.loop_start,
                None,
                None,
            )?));
        }
    }
    Ok(None)
}

/// Stages 1-3 for a newly adopted target that authors `initialize`, against its
/// bootstrap read.
///
/// The target's `initialize` may create a file its body includes, so the read
/// feeding the gate and `initialize` composes the frontmatter and lifecycle
/// surface only. The full pre-flight audit and the full read that follow in
/// [`prepare_attempt_phase`] then see the document `initialize` left behind,
/// and [`bootstrap_adopted_document_phase`] finishes the boot from stage 4. A
/// target without `initialize` owes nothing here: its full boot keeps the
/// eager read.
///
/// ## Errors
///
/// A bootstrap-read or gate failure surfaces as its own typed diagnostic, as
/// in [`run_initialize_stages`]: the target's lifecycle is not installed yet.
fn initialize_adopted_target_phase(
    prompt: &mut AttemptPromptPreparation<'_>,
    lifecycle: &mut AttemptLifecycleExecution<'_, '_>,
    control: &mut AttemptRetryProxyControl<'_>,
) -> Result<Option<LoopStep>> {
    if !control.coordinator.owes_full_bootstrap() || prompt.initial_materialized.is_some() {
        return Ok(None);
    }
    let bootstrap = bootstrap_harness_prompt(
        prompt.prompt_state,
        prompt.child_cwd,
        prompt.harness_context.shell_options(),
    )
?;
    let Some(mut materialized) = bootstrap else {
        return Ok(None);
    };
    if let Some(step) = run_initialize_stages(prompt, lifecycle, control, &mut materialized)? {
        return Ok(Some(step));
    }
    control.coordinator.mark_target_initialized();
    Ok(None)
}

/// Run a document's staged canonical boot.
///
/// A newly adopted proxy target runs all five stages; one that authors
/// `initialize` already ran stages 1-3 against its bootstrap read
/// ([`initialize_adopted_target_phase`]) and enters at stage 4. A
/// directly-invoked document enters at stage 4 as well: the setup pipeline
/// already ran the equivalent of stages 1-3 for it, and re-running them here
/// would emit `initialize` twice.
///
/// The staging exists because of an ordering conflict: `initialize` may mutate
/// the document, and the full audit has to read the document it will actually
/// execute. Auditing everything first and then letting `initialize` rewrite the
/// file underneath the audit would invalidate it. Initialization is shell-free:
///
///
/// 1. the **bootstrap read** — the document as adopted, composed with the
///    caller's input layers, giving the lifecycle surface `initialize` needs;
/// 2. reject shell actions and bootstrap frontmatter shell expansion;
/// 3. `initialize` itself, through the normal evaluator, consuming
///    `skip`/`error`/`proxy` atomically;
/// 4. the **stabilized reread** — a fresh read, so an initialize-time file or
///    frontmatter mutation is visible, with the caller's layers reapplied
///    through the same assembly point;
/// 5. the **full audit** over the remaining lifecycle and body shell surfaces.
///
/// `initialize` fires exactly once across all five stages: only step 3 emits
/// it, and the reread re-points the guard's config without touching its
/// emission ledger.
///
/// ## Errors
///
/// The boundary is stage 2/3: a failure before the target's lifecycle config
/// is installed has no target catch events to route to, and the source's were
/// discarded by the clean handoff, so it surfaces as its own typed diagnostic.
/// From stage 3 on, the target owns the run and a stabilized-reread or audit
/// failure routes through its ordinary `blocked`/`finalize` — once, because
/// each stage either routes or propagates, never both.
fn bootstrap_adopted_document_phase(
    prompt: &mut AttemptPromptPreparation<'_>,
    lifecycle: &mut AttemptLifecycleExecution<'_, '_>,
    control: &mut AttemptRetryProxyControl<'_>,
    document: &mut AttemptDocument,
) -> Result<Option<LoopStep>> {
    let Some(stage) = control.coordinator.take_bootstrap_pending() else {
        return Ok(None);
    };
    let materialized = &mut document.materialized;

    // A directly-invoked document has already been through stages 1-3: its
    // bootstrap read is the caller-prepared composition, and the setup pipeline
    // routed its `initialize`. Re-running them here would emit `initialize` a
    // second time. What it has not had is the reread that sees its own
    // initialize-time mutations — and therefore its schema verdict.
    if stage == BootstrapStage::Full
        && let Some(step) = run_initialize_stages(prompt, lifecycle, control, materialized)?
    {
        return Ok(Some(step));
    }

    // Stage 4 — the stabilized reread. `initialize` may have rewritten the
    // document or its frontmatter; the run executes what is on disk now.
    //
    // Kept so a direct document can tell whether its own `initialize` changed
    // the prompt the operator was already shown.
    let reported_prompt = materialized.prompt.clone();
    if let Err(error) = preflight_harness_document(
        prompt.prompt_state,
        prompt.harness_context.shell_options(),
        prompt.child_cwd,
    ) {
        // The body audit precedes the final frontmatter read: only the
        // invocation's bypass request is known.
        let error = crate::commands::wrap::mark_provider_bypass(
            control.launch_intent.cli_yolo, prompt.harness_context.shell_options(), *error,
        );
        return Err(bootstrap_blocked(prompt, lifecycle, materialized, error.into()));
    }
    // The stabilized reread replaces the document *and* the launch bundle
    // together: a launch plan rebuilt from the pre-`initialize` read would
    // describe a document that is no longer the one about to run. The previous
    // document stays in hand until the new one passes its audit, so a refusal
    // is caught by the actions, frontmatter, context, and epoch that belong
    // together.
    let mut stabilized = materialize_attempt_prompt_phase(
        prompt,
        lifecycle,
        control,
        claudine::composition::SchemaStage::Validate,
    )?;
    let (stabilized_lifecycle, stabilized_context) = match (
        stabilized.materialized.lifecycle.clone(),
        stabilized.materialized.compose_context.clone(),
    ) {
        (Some(config), Some(context)) => (config, context),
        _ => {
            return Err(target_bootstrap_failed(
                prompt,
                control.coordinator,
                claudine::composition::ProxyBootstrapStage::StabilizedReread,
            ));
        }
    };

    // Stage 5 — the full audit, then the stabilized actions and their context
    // are installed together. The guard's emission ledger is kept, so
    // `initialize` is not fired a second time.
    if let Err(error) = run_check(claudine_preflight(), LIFECYCLE_SHELL_AUDIT, CheckStage::InRun, EntryReason::Initial, || {
        claudine::composition::resolve_lifecycle_shell_approvals(
            &stabilized_lifecycle,
            &prompt.prompt_state.source_path,
            &LifecycleSignal::ALL,
            prompt.harness_context.shell_options(),
        )
    }) {
        let error = crate::commands::wrap::mark_provider_bypass(
            stabilized.materialized.selection_hints.yolo_enabled(control.launch_intent.cli_yolo),
            prompt.harness_context.shell_options(),
            error,
        );
        return Err(bootstrap_blocked(prompt, lifecycle, &document.materialized, error.into()));
    }
    crate::commands::wrap::composition::staged_boot::install_prepared_lifecycle(
        lifecycle.guard,
        stabilized_lifecycle,
        stabilized_context,
        stabilized.materialized.document_epoch.as_ref(),
        prompt.prompt_state.invocation_context.as_ref(),
    );
    let retained = stabilized.retained.take();
    *document = stabilized;
    let materialized = &mut document.materialized;

    // R6 — rebuild the target's launch identity from its own frontmatter now that
    // its document identity has stabilized. Recomputes provider/model (honoring
    // explicit CLI precedence) into the `AGENT`/`MODEL`/`YOLO` env, then installs
    // it on both consumers: the target's lifecycle early-binding context (so its
    // stacks resolve `env.MODEL`/`ctx.model` to the target's own identity) and
    // this attempt's child environment (via `materialized.env_overrides`).
    // Without this a proxied target keeps the router's launch state — a target
    // pinned to a different model would otherwise launch with the router's empty
    // model.
    //
    // Nothing is cached for later attempts: every subsequent attempt re-reads the
    // document and rebuilds its launch bundle against that read
    // (`materialize_attempt_prompt_phase`), so the identity always comes from the
    // document about to run rather than from this one adoption-time snapshot.
    //
    // Only a *proxied* target needs it. A directly-invoked document's launch
    // bundle was built from this same document by the command coordinator, and
    // its lifecycle already reads the context its stabilized reread prepared
    // (installed above); the identity policy is the command's. Its prompt was
    // likewise already reported.
    if stage != BootstrapStage::StabilizeOnly {
        let launch_area = lifecycle
            .guard
            .context()
            .launch_area
            .map(Path::to_path_buf)
            .or_else(|| prompt.repo_root.map(Path::to_path_buf))
            .unwrap_or_else(|| prompt.child_cwd.to_path_buf());
        let rebuild = match rebuild_target_launch(
            control.launch_intent,
            control.cli_model,
            prompt.repo_root,
            &launch_area,
            materialized,
        ) {
            Ok(rebuild) => rebuild,
            // The adopted target's own frontmatter names a launch plan this
            // invocation cannot assemble for it. Route through the target's
            // `blocked`/`finalize` rather than launching it against the router's
            // bundle — the whole point of the R6 rebuild.
            Err(error) => return Err(bootstrap_blocked(prompt, lifecycle, materialized, launch_plan_report(error))),
        };
        apply_target_env_overrides(materialized, &rebuild.env_overrides);
        // The rebuilt identity updates the installed pair and its
        // materialization together.
        materialized.compose_context = Some(rebuild.prepared_context.clone());
        lifecycle
            .guard
            .set_run_prepared_context(rebuild.prepared_context);

        if prompt.effective_non_interactive {
            crate::output::log_compose_prompt(
                &materialized.prompt,
                prompt.detail_requested,
                prompt.silent,
                false,
                lifecycle.term,
            );
        }
    } else if prompt.effective_non_interactive && materialized.prompt != reported_prompt {
        // The direct document's prompt was reported before its own `initialize`
        // ran. It changed since, and what the operator was shown is not what the
        // agent will receive — so show the delivered text. Unchanged prompts stay
        // reported once.
        crate::output::log_compose_prompt(
            &materialized.prompt,
            prompt.detail_requested,
            prompt.silent,
            false,
            lifecycle.term,
        );
    }
    // Saved before `start`: a provider or lifecycle action may rewrite the
    // root during the attempt, and the owning loop must keep the read this
    // boot validated.
    if control.active.iteration().attempt().number() == 1
        && !matches!(prompt.prompt_state.mode, HarnessPromptMode::Passthrough)
    {
        prompt.prompt_state.stabilized_source = retained;
    }
    Ok(None)
}

/// Surface a terminal-event proxy request up to the command coordinator that
/// owns the invocation, or refuse it when the invoked command owns none.
///
/// This is the one place a terminal-recovery / `start`-stack proxy is turned
/// into a loop step, so both outcomes converge here:
///
/// - **Coordinator-owned** (`handoff_ledger` is `Some`): the harness commits the
///   request against the coordinator's ledger while the source document's stacks
///   are still live to catch a refused hop, then surfaces the committed handoff
///   up as a [`LoopStep::Return`] carrying it. The harness never repoints its own
///   active document; the command coordinator re-prepares the resolved target
///   through the full canonical launch pipeline — the same rebuild a direct
///   invocation performs (R6). The top-level `compose`/`inline-compose`
///   coordinator, each `--loop` iteration, and each `sequence` step's or
///   `prompt:` task's contained coordinator take this arm: a step or task
///   surfaces to its own ledger, staying inside the step while still rebuilding
///   launch state above the harness (R1, R8).
/// - **Unowned** (`handoff_ledger` is `None`): the direct provider wrappers
///   (`claudine claude`, `claudine goose`, …) prepare no active document, so
///   there is no coordinator to surface to. The request is refused with a typed
///   diagnostic rather than adopted in place.
///
/// ### Why the unowned arm refuses instead of adopting
///
/// Adopting here was the R3 "reduced harness path": it repointed the harness's
/// own source document and let the target run under the *invocation's* profile,
/// binary, argv entrypoint, and MCP runtime injection, because nothing on this
/// path can re-enter the selection/MCP/argv pipeline that builds them. Those
/// facets genuinely diverge — a target's frontmatter `interactive:` moves the
/// session mode and with it the argv and structured-output shape, and its body
/// `#tag`s select a different MCP server set — so the adopted target launched
/// against a bundle its own frontmatter did not choose. R6/AC10 require every
/// document-dependent launch decision to be rebuilt for the active target, and
/// the spec's diagnostics list names this exact refusal: *any supported
/// transition returned without an owning coordinator able to consume it*.
///
/// A refused hop routes through the source's `blocked`/`finalize` in both arms,
/// since the source is still the active document either way (AC29).
#[allow(clippy::too_many_arguments)]
fn surface_or_adopt_terminal_proxy(
    handoff_ledger: Option<&SharedRunLedger>,
    provider: Provider,
    request: EvaluatedProxyRequest,
    repo_root: Option<&Path>,
    prompt_state: &mut HarnessPromptState,
    lifecycle_guard: &mut claudine::composition::LifecycleRunGuard<'_>,
    materialized: &MaterializedHarnessPrompt,
    term: &Terminal,
    effect_engine: &EffectEngine,
    loop_start: std::time::Instant,
    perf: Option<crate::perf::AgentExecutionPerf>,
    iteration_signals: Option<IterationSummarySignals>,
) -> Result<LoopStep> {
    match handoff_ledger {
        Some(shared) => commit_proxy(
            &mut shared.lock().unwrap(),
            request,
            prompt_state.file_resolution_context(),
        )
        .map_or_else(
            |error| Err(route_handoff_failure(
                lifecycle_guard,
                materialized,
                &prompt_state.source_path,
                repo_root,
                term,
                effect_engine,
                error,
                loop_start,
            )),
            |handoff| Ok(LoopStep::Return((
                0,
                perf,
                iteration_signals,
                Some(SurfacedHandoff::Committed(Box::new(handoff))),
            ))),
        ),
        None => Err(route_unowned_handoff(
            lifecycle_guard,
            materialized,
            &prompt_state.source_path,
            repo_root,
            term,
            effect_engine,
            handoff_without_owning_coordinator(&request, provider),
            loop_start,
        )),
    }
}

/// Route a launch-plan rebuild failure through the document's own
/// `failure`/`finalize` stacks.
///
/// Reached when a refreshed document names a launch plan this invocation cannot
/// assemble for it — a provider move while a system prompt is composed into the
/// old provider's argv, or a rebuilt provider with no MCP injector. Refusing
/// here is the point: the alternative is launching a fresh session against a
/// bundle the document did not choose, which is exactly the R8 incoherence the
/// rebuild exists to prevent.
#[allow(clippy::too_many_arguments)]
fn launch_plan_failure(
    lifecycle_guard: &mut claudine::composition::LifecycleRunGuard<'_>,
    materialized: &MaterializedHarnessPrompt,
    source_path: &Path,
    repo_root: Option<&Path>,
    term: &Terminal,
    effect_engine: &EffectEngine,
    error: crate::commands::wrap::launch_plan::LaunchPlanError,
    loop_start: std::time::Instant,
) -> color_eyre::eyre::Report {
    let err_info = launch_plan_err_info(&error);
    match emit_failure_finalize_with_err(
        lifecycle_guard,
        materialized,
        source_path,
        repo_root,
        term,
        effect_engine,
        &err_info,
        loop_start,
    ) {
        Some(composition) => composition.into(),
        None => launch_plan_report(error),
    }
}

/// The `err.*` a rebuild failure publishes to the catching lifecycle stacks.
///
/// A provider the invocation's snapshot cannot run is not a launch-plan
/// *assembly* failure: it is the ordinary selection diagnostic a direct
/// invocation of the refreshed document raises, so it keeps that identity —
/// same `err.type`/`err.code` on both routes (review-11 finding 2).
fn launch_plan_err_info(
    error: &crate::commands::wrap::launch_plan::LaunchPlanError,
) -> LifecycleErrorInfo {
    match error {
        crate::commands::wrap::launch_plan::LaunchPlanError::ProviderUnavailable(composition) => {
            LifecycleErrorInfo::from_composition_error(composition)
        }
        other => LifecycleErrorInfo::from_error_or_action("launch_plan", other),
    }
}

/// Carry a rebuild failure out as a report the caller can still downcast.
///
/// A selection refusal is unwrapped back to its own `CompositionError` rather
/// than reported as a `LaunchPlanError` wrapper: the caller's `downcast_ref`
/// is what preserves the typed identity and attaches the frontmatter excerpt a
/// direct invocation of the same document gets.
fn launch_plan_report(
    error: crate::commands::wrap::launch_plan::LaunchPlanError,
) -> color_eyre::eyre::Report {
    match error {
        crate::commands::wrap::launch_plan::LaunchPlanError::ProviderUnavailable(composition) => {
            (*composition).into()
        }
        other => other.into(),
    }
}

fn materialization_err_info(error: &color_eyre::Report) -> LifecycleErrorInfo {
    if let Some(composition) = error.downcast_ref::<CompositionError>() {
        LifecycleErrorInfo::from_composition_error(composition)
    } else if let Some(launch) = error.downcast_ref::<crate::commands::wrap::launch_plan::LaunchPlanError>() {
        LifecycleErrorInfo::from_error_or_action("materialize", launch)
    } else {
        LifecycleErrorInfo::from_error_or_action("materialize", error.as_ref())
    }
}

/// Install the rebuilt target launch-identity env on a materialized prompt.
///
/// The rebuild owns the `AGENT`/`MODEL`/`YOLO` triple outright, so every one of
/// those keys is dropped before the new list is appended — an *entry-wise*
/// replace would let a `MODEL` from a previous attempt survive a refresh that
/// stopped resolving one, which is precisely the stale-value class review-9
/// finding 2 reports.
fn apply_target_env_overrides(
    materialized: &mut MaterializedHarnessPrompt,
    overrides: &[(String, String)],
) {
    const LAUNCH_TRIPLE: [&str; 3] = ["AGENT", "MODEL", "YOLO"];
    materialized
        .env_overrides
        .retain(|(key, _)| !LAUNCH_TRIPLE.contains(&key.as_str()));
    for (key, value) in overrides {
        materialized.env_overrides.retain(|(k, _)| k != key);
        materialized
            .env_overrides
            .push((key.clone(), value.clone()));
    }
}


/// Route a stabilized-stage boot failure through the target's own
/// `blocked`/`finalize` stacks.
///
/// Only called after stage 3 installed the target's lifecycle config: before
/// that there is nothing to catch with.
fn bootstrap_blocked(
    prompt: &mut AttemptPromptPreparation<'_>,
    lifecycle: &mut AttemptLifecycleExecution<'_, '_>,
    materialized: &MaterializedHarnessPrompt,
    error: color_eyre::Report,
) -> color_eyre::eyre::Report {
    let error = match error.downcast::<CompositionError>() {
        Ok(error) => color_eyre::Report::from(error.capture_user_event()),
        Err(error) => error,
    };
    let err_info = LifecycleErrorInfo::from_error_or_action("shell_approval", error.as_ref());
    emit_blocked_finalize_with_err(
        lifecycle.guard,
        materialized,
        &prompt.prompt_state.source_path,
        prompt.repo_root,
        lifecycle.term,
        lifecycle.effect_engine,
        &err_info,
        lifecycle.loop_start,
    )
    .map(color_eyre::eyre::Report::from)
    .unwrap_or(error)
}

/// A materialization with no document content, whose catch stacks resolve
/// through `file_resolution_context` and read `loop_values` as the `loop`
/// global.
fn empty_materialized_prompt(
    file_resolution_context: biscuit_file::FileResolutionContext,
    loop_values: Option<claudine::composition::LoopAmbient>,
    attempt_pid: claudine::invocation_context::AttemptPid,
) -> MaterializedHarnessPrompt {
    MaterializedHarnessPrompt {
        frontmatter: serde_json::Value::Null,
        prompt: String::new(),
        env_overrides: Vec::new(),
        selection_hints: claudine::composition::EffectiveSelectionHints::default(),
        inline_closure_plan: None,
        launch_schema: None,
        file_resolution_context,
        compose_context: None,
        document_epoch: None,
        frontmatter_view: darkmatter::markdown::compose::SharedFrontmatter::default(),
        live_frontmatter: MaterializedHarnessPrompt::live_cell_from(&serde_json::Value::Null, &Default::default()),
        runtime_state: std::sync::Arc::new(claudine::composition::RuntimeState::new()),
        lifecycle: None,
        sender: None,
        loop_values,
        mcp_body_tags: Vec::new(),
        attempt_pid,
    }
}

fn preflight_fresh_document_phase(
    prompt: &mut AttemptPromptPreparation<'_>,
    lifecycle: &mut AttemptLifecycleExecution<'_, '_>,
    attempt: u32,
    proxy_pending: bool,
    // The invocation's provider bypass request: a seedless proxy's audit
    // reads the body before the target's final frontmatter decides its own.
    cli_yolo: bool,
) -> Result<()> {
    let has_seed = prompt.initial_materialized.is_some();
    let prompt_state = &mut *prompt.prompt_state;
    let harness_context = &mut *prompt.harness_context;
    let child_cwd = prompt.child_cwd;
    let repo_root = prompt.repo_root;
    let lifecycle_guard = &mut *lifecycle.guard;
    let effect_engine = lifecycle.effect_engine;
    let term = lifecycle.term;
    let loop_start = lifecycle.loop_start;
    // The "flow control redirected" announcement is emitted once by the command
    // coordinator when it re-prepares a proxied target
    // (`compose::prep::prepare_and_run_active_document`), covering every surfaced
    // route (compose/inline/sequence, looping or not) uniformly. It is
    // deliberately not re-emitted here, where the target has already been
    // adopted, to avoid a doubled redirect line.
    let result = info_span!(
        "harness_fresh_document_preflight",
        attempt,
        source_path = %prompt_state.source_path.display(),
    )
    .in_scope(|| {
        let fresh_reentry = matches!(
            prompt_state.entry,
            claudine::composition::DocumentEntryReason::Retry
                | claudine::composition::DocumentEntryReason::Resume
        );
        if (!proxy_pending && !fresh_reentry) || has_seed {
            return Ok(());
        }
        let entry = match prompt_state.entry {
            claudine::composition::DocumentEntryReason::Retry => EntryReason::Retry,
            claudine::composition::DocumentEntryReason::Resume => EntryReason::Resume,
            _ => EntryReason::Initial,
        };
        let shell_options = harness_context.shell_options();
        run_check(claudine_preflight(), LIFECYCLE_SHELL_AUDIT, CheckStage::InRun, entry, || {
            preflight_harness_document(prompt_state, shell_options, child_cwd)
        })
        // A retry or resume rereads behind the first attempt's approvals and
        // says nothing of the bypass.
        .map_err(|error| Box::new(crate::commands::wrap::mark_provider_bypass(
            cli_yolo && !fresh_reentry, shell_options, *error,
        )))
    });
    if let Err(error) = result {
        let err_info = LifecycleErrorInfo::from_error_or_action("shell_approval", error.as_ref());
        let empty = recovery_failure_view(prompt_state);
        return Err(emit_blocked_finalize_with_err(
            lifecycle_guard,
            &empty,
            &prompt_state.source_path,
            repo_root,
            term,
            effect_engine,
            &err_info,
            loop_start,
        )
        .map(color_eyre::eyre::Report::from)
        // Unbox before the `Report` conversion: `Report::from(Box<CompositionError>)`
        // publishes `Box<CompositionError>` to the cause chain, and `as_diagnostic`'s
        // downcast allowlist is keyed on the concrete type — so the boxed form is
        // invisible to selection and the block silently degrades to `Error:` (D-7).
        .unwrap_or_else(|| color_eyre::eyre::Report::from(*error)));
    }
    Ok(())
}

/// The rebuilt bundle's warnings this run is allowed to show.
///
/// The direct command gates its own capability warnings on `!silent && !quiet`
/// (`composition::pipeline`), and `stream_verbosity` is that same pair already
/// folded into one value — so reading it here is what makes the two routes share
/// a policy rather than agree by coincidence.
fn launch_warnings_to_render(
    launch: &RebuiltLaunchIdentity,
    verbosity: Verbosity,
) -> &[crate::commands::wrap::launch_plan::LaunchWarning] {
    if verbosity == Verbosity::Normal {
        &launch.warnings
    } else {
        &[]
    }
}

/// Render a rebuilt bundle's provider-capability warnings under the command's
/// own output policy.
///
/// The equivalence contract makes warnings observable output, so a retry,
/// resume, or proxy target that lands on a different provider owes the operator
/// the same unsupported-model/output/sandbox/system-prompt notices the direct
/// command writes at its capability stages — through the same `crate::log::warn`
/// renderer (review-11 finding 4).
fn emit_launch_warnings(launch: &RebuiltLaunchIdentity, verbosity: Verbosity) {
    for warning in launch_warnings_to_render(launch, verbosity) {
        crate::log::warn(&warning.message);
    }
}

/// Submit a freshly read document's early phrases for TTS pre-warm, resolved
/// against the frontmatter and `ctx`/`env` binding its events are spoken with.
fn prewarm_materialized(
    settings: &claudine::events::GlobalSettings,
    invocation: Option<&claudine::invocation_context::InvocationContext>,
    materialized: &MaterializedHarnessPrompt,
) {
    let (Some(lifecycle), Some(context)) =
        (materialized.lifecycle.as_ref(), materialized.compose_context.as_ref())
    else {
        return;
    };
    let handle = match (materialized.document_epoch.as_ref(), invocation) {
        (Some(epoch), _) => epoch.prewarm(),
        (None, Some(invocation)) => invocation.prewarm(),
        (None, None) => return,
    };
    claudine::composition::lifecycle::prewarm::collect_and_submit(handle, settings, lifecycle, || {
        let mut context = context.clone();
        for (key, value) in &materialized.env_overrides {
            context.env_mut().insert(key.clone(), value.clone());
        }
        claudine::composition::lifecycle::prewarm::PrewarmInputs::captured(
            &materialized.frontmatter,
            context,
        )
    });
}

fn materialize_attempt_prompt_phase(
    prompt: &mut AttemptPromptPreparation<'_>,
    lifecycle: &mut AttemptLifecycleExecution<'_, '_>,
    control: &AttemptRetryProxyControl<'_>,
    // Whether this read owns the document's schema verdict. Every read except
    // the one taken before a document's own `initialize` does.
    schema: claudine::composition::SchemaStage,
) -> Result<AttemptDocument> {
    let attempt = control.active.iteration().attempt().number();
    // The resume follow-up, when this attempt is a resume, is the provider
    // input the model recorded on the attempt slice — it overrides the composed
    // prompt for exactly this attempt.
    let resume_followup = control
        .active
        .iteration()
        .attempt()
        .resume_followup()
        .map(str::to_string);
    let initial_materialized = &mut *prompt.initial_materialized;
    let prompt_state = &mut *prompt.prompt_state;
    let child_cwd = prompt.child_cwd;
    let repo_root = prompt.repo_root;
    let lifecycle_guard = &mut *lifecycle.guard;
    let effect_engine = lifecycle.effect_engine;
    let term = lifecycle.term;
    let loop_start = lifecycle.loop_start;
    let launch_intent = control.launch_intent;
    let cli_model = control.cli_model;
    let source_path = prompt_state.source_path.clone();
    // The one rebuild an attempt performs. Every downstream consumer — the child
    // environment overlay below, the spawn, and the session-compatibility key —
    // reads this single value, so the plan the key describes is by construction
    // the plan the attempt runs with (R8).
    let stream_verbosity = prompt.stream_verbosity;
    let rebuild = |materialized: &MaterializedHarnessPrompt| {
        let launch = rebuild_launch_identity(
            launch_intent,
            cli_model,
            repo_root,
            materialized,
            Some(source_path.as_path()),
        )?;
        emit_launch_warnings(&launch, stream_verbosity);
        Ok(launch)
    };
    if let Some(seed) = initial_materialized.take() {
        // The seeded first attempt keeps the environment overlay the command
        // coordinator's own canonical preparation installed — this document is
        // exactly the one the invocation built its launch bundle from, so
        // re-overlaying a rebuild would substitute a second capture for the one
        // the run was planned against. The bundle is still rebuilt, because the
        // compatibility key this attempt stores has to be derived the same way as
        // the one a later resume will compare against it.
        let launch = rebuild(&seed).map_err(|error| {
            launch_plan_failure(
                lifecycle_guard,
                &seed,
                &source_path,
                repo_root,
                term,
                effect_engine,
                error,
                loop_start,
            )
        })?;
        return Ok(AttemptDocument {
            materialized: seed,
            launch,
            retained: None,
            authored: None,
        });
    }
    // R8 — this is a fresh-read boundary: the document has just been re-read from
    // disk, so its launch identity is rebuilt from *that* read rather than
    // re-applied from a snapshot taken at invocation or at proxy adoption.
    //
    // Two things depend on the rebuild being live rather than frozen. The
    // provider child must launch under the refreshed document's own
    // `AGENT`/`MODEL`/`YOLO` (R6, for a proxied target and for every later loop
    // iteration alike). And the session-compatibility key, derived from this same
    // bundle, must move when the refreshed document moves — otherwise a `resume`
    // whose refresh changed the launch plan would silently run the live session
    // under a plan it was not opened with, which is precisely what AC15 requires
    // be refused.
    //
    // For an unchanged document this reproduces the identity the invocation
    // already installed, so the key compares equal and the resume proceeds.
    let installed = prompt_state.input_layers.env_overrides.clone();
    let select = |hints: &claudine::composition::EffectiveSelectionHints| {
        target_launch::refreshed_identity_env(launch_intent, hints, cli_model, repo_root, &source_path, &installed)
    };
    // Read before the preparation, which consumes a pending `retry.with`.
    let supplied = super::prompt::supplied_keys(prompt_state);
    info_span!(
        "harness_materialize_prompt",
        attempt,
        source_path = %prompt_state.source_path.display(),
    )
    .in_scope(|| {
        super::prompt::materialize_harness_prompt_selecting(
            prompt_state,
            repo_root,
            child_cwd,
            resume_followup.as_deref(),
            schema,
            Some(&select),
        )
    })
    .and_then(|(mut materialized, retained)| {
        let launch = rebuild(&materialized).map_err(launch_plan_report)?;
        apply_target_env_overrides(&mut materialized, &launch.env_overrides);
        // A fresh read — retry, resume, or a stabilized reread — is a new
        // snapshot; already-queued phrases are not queued again.
        prewarm_materialized(
            lifecycle_guard.context().settings,
            prompt_state.invocation_context.as_ref(),
            &materialized,
        );
        Ok(AttemptDocument {
            materialized,
            launch,
            authored: Some((retained.source.original_text.clone(), supplied.clone())),
            retained: Some(retained),
        })
    })
    .map_err(|error| {
        // Canonical preparation returns concrete `CompositionError`s (a target's
        // malformed lifecycle stack, a schema failure, a shell denial). Keep the
        // typed identity rather than flattening it to a generic "materialize"
        // action failure: a target's parse error must present the same
        // `err.type`/`err.code` whether the target was invoked directly or
        // proxied to.
        let mut err_info = materialization_err_info(&error);
        // Attach the frontmatter excerpt the direct route attaches at its own
        // render boundary. Enrichment happens *after* `err_info` above because
        // it wraps the error, and the classification reads the unwrapped
        // variant; the handlers then read the event the text located. The
        // document is re-read from disk rather than carried, because a fresh
        // read is exactly what this stage just composed.
        let error = match error.downcast::<claudine::composition::CompositionError>() {
            Ok(typed) => {
                let stderr_is_tty = std::io::stderr().is_terminal()
                    || std::env::var_os("FORCE_COLOR").is_some();
                let source_text =
                    std::fs::read_to_string(&prompt_state.source_path).unwrap_or_default();
                let typed = typed.enrich_supplied_frontmatter(&source_text, &supplied, stderr_is_tty);
                if let Some(located) = typed.located_user_event_occurrence() {
                    err_info.event = located.into();
                }
                color_eyre::Report::from(typed)
            }
            Err(other) => other,
        };
        let empty = recovery_failure_view(prompt_state);
        match emit_blocked_finalize_with_err(
            lifecycle_guard,
            &empty,
            &prompt_state.source_path,
            repo_root,
            term,
            effect_engine,
            &err_info,
            loop_start,
        ) {
            Some(lifecycle_error) => lifecycle_error.into(),
            None => error,
        }
    })
}

fn prepare_harness_plan_phase(
    prompt: &mut AttemptPromptPreparation<'_>,
    lifecycle: &mut AttemptLifecycleExecution<'_, '_>,
    control: &AttemptRetryProxyControl<'_>,
    document: &AttemptDocument,
) -> Result<claudine::harness::HarnessPlan> {
    let materialized = &document.materialized;
    let attempt = control.active.iteration().attempt().number();
    let show_checks = prompt.show_checks;
    let prompt_state = &*prompt.prompt_state;
    let harness_context = &mut *prompt.harness_context;
    let repo_root = prompt.repo_root;
    let lifecycle_guard = &mut *lifecycle.guard;
    let effect_engine = lifecycle.effect_engine;
    let term = lifecycle.term;
    let loop_start = lifecycle.loop_start;
    let plan = info_span!(
        "harness_plan_parse",
        attempt,
        source_path = %prompt_state.source_path.display(),
    )
    .in_scope(|| {
        claudine::harness::parse_harness_plan(
            &materialized.frontmatter,
            &prompt_state.source_path,
        )
    })
    .map_err(|error| {
        // Only a fresh read holds the text these durations were written in.
        let error = match &document.authored {
            Some((text, supplied)) => claudine::harness::locate_timeout_refusal(error, &materialized.frontmatter, text, supplied),
            None => error,
        };
        let error = CompositionError::PreFlightShellAuditFailed { source: error }.capture_user_event();
        let err_info = LifecycleErrorInfo::from_composition_error(&error);
        emit_blocked_finalize_with_err(
            lifecycle_guard,
            materialized,
            &prompt_state.source_path,
            repo_root,
            term,
            effect_engine,
            &err_info,
            loop_start,
        )
        .map(color_eyre::eyre::Report::from)
        .unwrap_or_else(|| color_eyre::eyre::Report::from(error))
    })?;

    if show_checks {
        claudine::harness::report::report_source_file(
            &prompt_state.original_ref,
            &prompt_state.source_path,
            term,
        );
    }
    // A later ordinary pass composes the source its loop retained at startup,
    // so it needs no root on disk; every other entry still reads the file.
    let composes_retained_source = matches!(prompt_state.mode, HarnessPromptMode::Compose)
        && prompt_state.entry == claudine::composition::DocumentEntryReason::LoopIteration;
    if !composes_retained_source && !prompt_state.source_path.exists() {
        let error = CompositionError::FileNotFound(biscuit_file::to_forward_slash_string(&prompt_state.source_path)).capture_user_event();
        let err_info = LifecycleErrorInfo::from_composition_error(&error);
        if show_checks {
            crate::output::error_walker::emit_user_event(err_info.event.occurrence().expect("missing source is classified"), term);
        }
        if let Some(error) = emit_blocked_finalize_with_err(
            lifecycle_guard,
            materialized,
            &prompt_state.source_path,
            repo_root,
            term,
            effect_engine,
            &err_info,
            loop_start,
        ) {
            return Err(error.into());
        }
        let report = color_eyre::Report::from(error);
        return Err(if show_checks { report.wrap_err(crate::output::error_walker::DocumentDiagnosticEmitted) } else { report });
    }

    if matches!(prompt_state.mode, HarnessPromptMode::Passthrough) {
        let source_text = std::fs::read_to_string(&prompt_state.source_path).map_err(|source| {
            let error = CompositionError::MarkdownLoad { path: prompt_state.source_path.clone(), source: claudine::composition::MarkdownLoadCause::Read(source) }.capture_user_event();
            let info = LifecycleErrorInfo::from_composition_error(&error);
            if show_checks { crate::output::error_walker::emit_user_event(info.event.occurrence().expect("a source read failure is classified"), term); }
            emit_blocked_finalize_with_err(lifecycle_guard, materialized, &prompt_state.source_path, repo_root,
                term, effect_engine, &info, loop_start).map(color_eyre::Report::from).unwrap_or_else(|| {
                    let report = color_eyre::Report::from(error);
                    if show_checks { report.wrap_err(crate::output::error_walker::DocumentDiagnosticEmitted) } else { report }
                })
        })?;
        let auditable = claudine::harness::collect_auditable_commands(Some(&source_text))?;
        let mut audit_report = info_span!(
            "harness_shell_audit",
            attempt,
            command_count = auditable.len(),
        )
        .in_scope(|| {
            claudine::harness::audit_shell_commands(&auditable, harness_context.shell_options())
        });
        // One shared copy of the prompt for every site the audit captures.
        let retained = std::cell::LazyCell::new(|| std::sync::Arc::<str>::from(source_text.as_str()));
        for outcome in &mut audit_report.outcomes {
            let Some(failure) = outcome.failure.as_mut().and_then(std::sync::Arc::get_mut) else { continue };
            let CompositionError::Captured { records, .. } = failure else { continue };
            let claudine::harness::model::AuditedCommandSource::ComposeSourceLine { line } = outcome.command.source;
            for record in records {
                let mut source = darkmatter::findings::DiagnosticSource::file_only(Some(prompt_state.source_path.clone()));
                source.line = Some(line);
                record.source = Some(source);
                record.display.excerpt =
                    darkmatter::findings::DiagnosticExcerpt::anchored_line(Some(prompt_state.source_path.clone()), &retained, line, None, None);
                darkmatter::user_events::document::refresh(record);
            }
        }
        if show_checks {
            claudine::harness::report::report_shell_audit_header(
                audit_report.outcomes.len(),
                term,
            );
            claudine::harness::report::report_shell_audit_outcomes(&audit_report, term);
        }
        if !audit_report.all_passed() {
            let failure = audit_report.outcomes.into_iter().find_map(|outcome| outcome.failure)
                .expect("a refused audit retains its typed failure");
            // This freshly returned report has never shared ownership with another reader.
            let error = std::sync::Arc::try_unwrap(failure).expect("the fresh audit owns its failure");
            let err_info = LifecycleErrorInfo::from_composition_error(&error);
            if let Some(error) = emit_blocked_finalize_with_err(
                lifecycle_guard,
                materialized,
                &prompt_state.source_path,
                repo_root,
                term,
                effect_engine,
                &err_info,
                loop_start,
            ) {
                return Err(error.into());
            }
            let report = color_eyre::Report::from(error);
            return Err(if show_checks { report.wrap_err(crate::output::error_walker::DocumentDiagnosticEmitted) } else { report });
        }
    }
    if attempt == 1 && !matches!(prompt_state.mode, HarnessPromptMode::Passthrough) {
        harness_context.freeze_shell_approvals();
    }
    Ok(plan)
}

fn execute_attempt_phase(
    state: &mut HarnessLoopState<'_, '_>,
    prepared: PreparedHarnessAttempt,
) -> Result<ExecutedHarnessAttempt> {
    let child_cwd = state.run.child_cwd;
    let cli_timeout = &state.run.cli_timeout;
    let cli_step_timeout = &state.run.cli_step_timeout;
    let cli_stall_timeout = &state.run.cli_stall_timeout;
    let base_env = state.run.base_env;
    let show_checks = state.run.show_checks;
    let stream_verbosity = state.run.stream_verbosity;
    let detail_requested = state.run.detail_requested;
    let env_context = state.run.env_context;
    let active_repo_root = state
        .run
        .prompt_state
        .repository_root_or(state.run.repo_root)
        .map(Path::to_path_buf);
    let repo_root = active_repo_root.as_deref();
    let term = state.run.term;
    let emit_prompt_timing = state.run.emit_prompt_timing;
    let attempt = state.active.iteration().attempt().number();
    // The live session to resume, when this attempt is a resume. Read from the
    // single active-document owner rather than a parallel prompt-state field.
    let resume_session = state
        .active
        .iteration()
        .attempt()
        .session_id()
        .map(str::to_string);
    // Cloned out of the loop state so the post-`start` failure arms below can
    // roll the document back while `state`'s other fields are mutably borrowed.
    // The clone is write-only: both arms that touch it propagate `Err` and end
    // the run, so the cleared evidence has no later attempt to reach.
    let mut inline = state.inline.clone();
    let prompt_state = &mut *state.run.prompt_state;
    let lifecycle_guard = &mut *state.run.lifecycle_guard;
    let effect_engine = &state.effect_engine;
    let loop_start = state.loop_start;
    let PreparedHarnessAttempt { document, plan } = prepared;
    // R8 — the one bundle this attempt's own fresh read produced, and the sole
    // authority for the launch. The provider spawned, its profile and binary,
    // the argv, the session mode, the structured-output shape, the permission
    // mode, and the MCP runtime injection all come from here — as do the
    // provider-dependent execution adapters (stdout/stderr noise policy,
    // structured-stderr suppression, the Codex output artifact, and the
    // dispatch context) and the session-compatibility key below. There is no
    // invocation-fixed launch state left for the key to disagree with.
    //
    // `rebuilt` must stay bound as a whole for the rest of this function: it
    // owns the system-prompt temp files a provider-move re-delivery wrote, and
    // the argv/environment below name only their paths. Moving its fields out
    // piecemeal would drop those artifacts here and delete the files the child
    // is about to read (review-10 finding 4).
    let AttemptDocument {
        materialized,
        launch: rebuilt,
        retained: _,
        authored: _,
    } = document;
    let provider = rebuilt.provider;
    let profile = rebuilt.profile;
    let binary_path = rebuilt.binary_path.as_path();
    let effective_non_interactive = rebuilt.non_interactive;
    let use_structured = rebuilt.use_structured;
    let base_args = rebuilt.args.as_slice();
    // R8 — one effective environment for the key and the launch, so the resume
    // the comparison admits is the resume that runs.
    let child_env = resolve_launch_env(base_env, &rebuilt.launch_env, &materialized.env_overrides);

    // R8 — the session-compatibility key describes the bundle this attempt's own
    // fresh read produced, and is compared before the provider is spawned.
    //
    // Both sides of the comparison come from `rebuild_launch_identity` rather
    // than from the invocation-fixed `state.run` values. That is what makes the
    // key movable: a refreshed document that changes `agent:`, `model:`,
    // `yolo:`, or `interactive:`, or that changes the `#tag` set the body
    // selects MCP servers with, resolves to a different provider / binary /
    // resume protocol / permission mode / interactivity / structured-output
    // mode, and the resume is refused naming exactly those facets. `child_cwd`
    // alone stays invocation-read — it has no document surface for a refresh to
    // move.
    let launch_key = session_compat_key(
        rebuilt.provider,
        rebuilt.profile,
        &rebuilt.binary_path,
        child_cwd,
        rebuilt.yolo,
        rebuilt.non_interactive,
        rebuilt.use_structured,
        rebuilt.codex_output.is_some(),
        base_args,
        &rebuilt.mcp_tags,
        &child_env,
        rebuilt.write_posture.as_deref(),
        rebuilt.overlay.as_ref(),
    );
    // A resume carries the key of the session-producing attempt forward with the
    // live session. If the canonical refresh changed a launch property the
    // provider fixed when it opened the session, refuse the resume with a typed
    // diagnostic before launching the provider under the stale session — never
    // mix a live session with a newly prepared launch plan. This runs before the
    // resume's argv is assembled, so a changed setting is always reported as a
    // change rather than as a setting the provider cannot carry.
    //
    // The refusal is post-`start` and pre-spawn, so it owes the same lifecycle
    // tail as every other failure in that window: `failure` then exactly one
    // `finalize`, both carrying the incompatibility as `err.*`.
    if resume_session.is_some()
        && let Some(prior) = state.active.iteration().attempt().compat_key()
    {
        let changed = prior.incompatibilities(&launch_key);
        if !changed.is_empty() {
            return Err(route_resume_refusal(
                inline.as_mut(),
                lifecycle_guard,
                &materialized,
                &prompt_state.source_path,
                repo_root,
                term,
                effect_engine,
                CompositionError::LifecycleResumeIncompatible {
                    source_path: prompt_state.source_path.clone(),
                    changed,
                },
                loop_start,
            ));
        }
    }

    let launch = build_harness_launch(
        provider,
        profile,
        base_args,
        &rebuilt.provider_tail,
        child_env,
        resume_session.as_deref(),
        &materialized,
        effective_non_interactive,
        cli_timeout.clone(),
        plan.timeout,
        cli_step_timeout.clone(),
        plan.step_timeout,
        cli_stall_timeout.clone(),
    );
    if let Err(e) = &launch
        && let Some(unsupported) =
            e.downcast_ref::<super::super::resume::UnsupportedResumeSettings>()
    {
        return Err(route_resume_refusal(
            inline.as_mut(),
            lifecycle_guard,
            &materialized,
            &prompt_state.source_path,
            repo_root,
            term,
            effect_engine,
            CompositionError::LifecycleResumeSettingUnsupported {
                source_path: prompt_state.source_path.clone(),
                provider: unsupported.provider.as_slug().to_string(),
                settings: unsupported.settings.clone(),
            },
            loop_start,
        ));
    }
    let launch = launch.map_err(|e| {
        let err_info = LifecycleErrorInfo::from_error_or_action("harness_launch", e.as_ref());
        // Post-`start` launch construction can fail after the provider may
        // already have been given the document, so the guard is restored before
        // failure handling (spec §D4).
        rollback_inline_document(inline.as_mut(), term);
        // A lifecycle evaluation error raised by the failure/finalize
        // stack takes precedence over the original harness-launch error —
        // the lifecycle raise is the more actionable diagnosis and must
        // halt the run.
        match emit_failure_finalize_with_err(
            lifecycle_guard,
            &materialized,
            &prompt_state.source_path,
            repo_root,
            term,
            effect_engine,
            &err_info,
            loop_start,
        ) {
            Some(ce) => ce.into(),
            None => e,
        }
    })?;
    let _launch_span = info_span!(
        "harness_launch_plan",
        attempt,
        timeout_secs = launch
            .timeout_config
            .timeout
            .map(|d| d.as_secs())
            .unwrap_or(0),
        step_timeout_secs = launch
            .timeout_config
            .step_timeout
            .map(|d| d.as_secs())
            .unwrap_or(0),
    )
    .entered();

    // Record the key of the launch this attempt runs with, so a subsequent
    // resume can compare its refreshed plan against it.
    state
        .active
        .iteration_mut()
        .attempt_mut()
        .set_compat_key(launch_key);

    // Build the prompt-scoped timing context for this attempt. The
    // warn thresholds are re-read from each parsed plan so a
    // handler that redirects to a different source document picks
    // up the replacement document's warn values, not the original's.
    let prompt_timing = if emit_prompt_timing {
        Some(super::super::composition::build_prompt_timing_context(
            &prompt_state.source_path,
            repo_root,
            plan.timeout_warn,
            plan.step_timeout_warn,
        ))
    } else {
        None
    };

    // The attempt's spawn publishes its child into the cell this
    // materialization's events read.
    let mut observation = super::super::exec::SpawnObservation::new(materialized.attempt_pid.clone());
    let attempt_result = execute_harness_attempt(
        attempt,
        provider,
        profile,
        binary_path,
        child_cwd,
        &launch,
        prompt_state.mode,
        prompt_state,
        &materialized,
        effective_non_interactive,
        use_structured,
        rebuilt.codex_output.as_ref(),
        rebuilt.stdout_noise,
        rebuilt.stderr_noise,
        rebuilt.suppress_stderr_on_success,
        show_checks,
        stream_verbosity,
        detail_requested,
        env_context,
        &rebuilt.dispatch_context,
        term,
        &mut observation,
        prompt_timing,
        // Cloned per attempt: a retry starts with an empty partial-line buffer.
        state.run.task_frame_writer.clone(),
    );

    // Mark launched as soon as spawn succeeded — before propagating
    // any post-spawn error — so the guard correctly classifies
    // subsequent failures as `Failure` rather than `Blocked`.
    if observation.any_child_spawned() {
        lifecycle_guard.mark_provider_launched();
        prompt_state.launched_providers.push(provider);
    }
    // `execute_harness_attempt` can fail before spawning a child (e.g. a
    // malformed runaway `exit_expressions` regex in
    // `resolve_guard_inputs`/`compile_for_model`) or while delivering the
    // prompt. This is still post-`start`, so route through the typed
    // failure + finalize stacks (with `err`) before propagating.
    let (outcome, perf, iteration_signals, native_exit) = attempt_result
    .map_err(|e| {
        let err_info = LifecycleErrorInfo::from_error_or_action("harness_attempt", e.as_ref());
        rollback_inline_document(inline.as_mut(), term);
        // A lifecycle evaluation error raised by the failure/finalize
        // stack takes precedence over the original harness-attempt error —
        // the lifecycle raise is the more actionable diagnosis and must
        // halt the run.
        match emit_failure_finalize_with_err(
            lifecycle_guard,
            &materialized,
            &prompt_state.source_path,
            repo_root,
            term,
            effect_engine,
            &err_info,
            loop_start,
        ) {
            Some(ce) => ce.into(),
            None => e,
        }
    })?;
    if let Some(p) = perf {
        match state.harness_perf.as_mut() {
            Some(acc) => {
                acc.launches += p.launches;
                acc.total_elapsed += p.total_elapsed;
                if acc.first_response_latency.is_none() && p.first_response_latency.is_some() {
                    acc.first_response_latency = p.first_response_latency;
                }
                if let Some(api) = p.provider_api_duration {
                    acc.provider_api_duration = Some(
                        acc.provider_api_duration
                            .unwrap_or(std::time::Duration::ZERO)
                            + api,
                    );
                }
            }
            None => {
                state.harness_perf = Some(p);
            }
        }
    }


    Ok(ExecutedHarnessAttempt {
        materialized,
        outcome,
        iteration_signals,
        provider,
        profile,
        native_exit,
        provider_tail: rebuilt.provider_tail.clone(),
    })
}

fn classify_attempt_phase(
    state: &mut HarnessLoopState<'_, '_>,
    executed: ExecutedHarnessAttempt,
) -> Result<LoopStep> {
    let child_cwd = state.run.child_cwd;
    let active_repo_root = state
        .run
        .prompt_state
        .repository_root_or(state.run.repo_root)
        .map(Path::to_path_buf);
    let repo_root = active_repo_root.as_deref();
    let show_checks = state.run.show_checks;
    let term = state.run.term;
    let handoff_ledger = state.run.handoff_ledger.clone();
    let attempt = state.active.iteration().attempt().number();
    let harness_perf = &mut state.harness_perf;
    let prompt_state = &mut *state.run.prompt_state;
    let lifecycle_guard = &mut *state.run.lifecycle_guard;
    let effect_engine = &state.effect_engine;
    let active = &mut state.active;
    let coordinator = &mut state.coordinator;
    let inline = &mut state.inline;
    let loop_start = state.loop_start;
    // R8 — the executed attempt's own provider/profile, never `state.run`'s.
    // Every recovery decision below negotiates over the session this attempt
    // opened, so the capability that gates it has to be the one that opened it.
    let ExecutedHarnessAttempt {
        mut materialized,
        outcome,
        mut iteration_signals,
        provider,
        profile,
        native_exit,
        provider_tail,
    } = executed;
    // A looping document's pass just finished: its terminal events and
    // `finalize` read its result as `loop.last_output`, as the gate after
    // them does, while its body and `start` read the previous pass's. A
    // document inside a looping container keeps the container's values.
    if materialized.frontmatter.get("loop").is_some()
        && let Some(values) = materialized.loop_values.as_mut()
    {
        values.last_output = std::sync::Arc::new(serde_json::Value::String(
            claudine::composition::trim_transport_newline(&outcome.final_response).to_string(),
        ));
        values.last_exit_code = outcome.exit_code;
    }
    if outcome.termination == claudine::harness::ProcessTermination::Interrupted
        || claudine::composition::lifecycle::cancellation::requested()
    {
        // An interrupted agent may have left half a document behind, so the
        // baseline goes back before any terminal event observes the file.
        rollback_inline_document(inline.as_mut(), term);
        run_cancelled_prompt_cleanup(
            lifecycle_guard, &materialized, &prompt_state.source_path,
            repo_root, term, effect_engine, loop_start,
        );
        return Ok(LoopStep::Return((
            130,
            harness_perf.take(),
            iteration_signals,
            None,
        )));
    }

    if claudine::harness::classify_failure(&outcome).is_some() {
        let message = claudine::harness::failure_message(&outcome, attempt);
        let native = crate::output::error_report::AgentErrorReport::for_native_exit(
            provider, &native_exit, &provider_tail, None,
        );
        // Attribute the failure honestly: prefer the per-guard label the
        // outcome already carries (e.g. `step_timeout`, `runaway_repetition`)
        // so a `failure.stack` referencing `err.code` branches correctly;
        // fall back to `agent_failure` when no structured label exists.
        let mut err_info = LifecycleErrorInfo::from_action_failure(
            outcome.error_kind.as_deref().unwrap_or("agent_failure"),
            message.as_str(),
        );
        if let Some(signals) = &iteration_signals
            && signals.event.occurrence().is_some()
        {
            err_info.event = signals.event.clone();
        }
        let prefer_native = err_info.event.occurrence().is_none_or(|event| match event.facts().classification.as_str() {
            "lifecycle/failed" => true,
            "agent/exited" => native.classified,
            _ => false,
        });
        if prefer_native { err_info.event = native.report.event.clone(); }
        // The fallback occurrence is built from the failure message alone, so
        // it has no run identity; the exit code would otherwise reach neither
        // the entry nor a handler's `err.detail`.
        if let Some(event) = err_info.event.occurrence()
            && event.facts().classification.as_str() == "agent/exited"
            && event.facts().detail().get("exit_code").is_none()
        {
            let mut run = serde_json::Map::new();
            run.insert("provider".into(), provider.as_slug().into());
            run.insert("exit_code".into(), outcome.exit_code.into());
            err_info.event = event.with_detail_fields(run).into();
        }
        if let Some(values) = &materialized.loop_values
            && let Some(event) = err_info.event.occurrence()
        {
            let kind = outcome.error_kind.as_deref().map(|kind| format!(" ({kind})")).unwrap_or_default();
            let note = format!("iteration {} failed with exit code {}{kind}", values.iteration, outcome.exit_code);
            let mut evidence = event.evidence().clone();
            if !evidence.notes.contains(&note) { evidence.notes.push(note); }
            err_info.event = event.clone().with_evidence(evidence).into();
        }
        iteration_signals.get_or_insert_with(Default::default).event = err_info.event.clone();
        if show_checks {
            crate::output::error_walker::emit_user_event(err_info.event.occurrence().expect("a provider failure is classified"), term);
        }
        // A non-zero provider exit is the first rollback case: whatever the
        // agent wrote is unattested, so recovery starts from the baseline.
        rollback_inline_document(inline.as_mut(), term);
        let recovery = {
            let shared_guard = handoff_ledger.as_ref().map(|l| l.lock().unwrap());
            let ledger_ref: &RunLedger =
                shared_guard.as_deref().unwrap_or_else(|| coordinator.ledger());
            drive_terminal_recovery(
                lifecycle_guard,
                LifecycleSignal::Failure,
                Some(&err_info),
                &materialized,
                repo_root,
                term,
                effect_engine,
                loop_start,
                attempt,
                active.iteration_mut(),
                outcome.session_id.as_deref(),
                profile,
                provider,
                prompt_state,
                ledger_ref,
                show_checks,
            )?
        };
        match recovery {
            TerminalRecovery::NextAttempt => {
                // The attempt slice was advanced on `active` by the dispatch.
                return Ok(LoopStep::NextAttempt);
            }
            TerminalRecovery::Proxy(request) => {
                return surface_or_adopt_terminal_proxy(
                    handoff_ledger.as_ref(),
                    provider,
                    request,
                    repo_root,
                    prompt_state,
                    lifecycle_guard,
                    &materialized,
                    term,
                    effect_engine,
                    loop_start,
                    harness_perf.take(),
                    iteration_signals,
                );
            }
            TerminalRecovery::Cancelled => {
                return Ok(settle_cancelled_recovery(
                    inline.as_mut(), lifecycle_guard, &materialized, prompt_state,
                    repo_root, term, effect_engine, loop_start, harness_perf.take(), iteration_signals,
                ));
            }
            TerminalRecovery::Completed => {}
        }
        // Quiet failures keep the final forwarded-argument explanation after recovery settles.
        if native.correlated && !show_checks {
            crate::output::error_walker::emit_user_event(err_info.event.occurrence().expect("a provider failure is classified"), term);
        }
        // For provider-level failures, preserve the exit code at the
        // boundary rather than converting it into an `eyre` error. This
        // lets callers (e.g. `compose --loop`) inspect the terminal
        // attempt's iteration signals to build an honest
        // `LoopIterationFailed` cause.
        //
        // The one exception is a provider-semantic failure the provider itself
        // exited 0 for: propagating its 0 would tell the shell caller the run
        // succeeded, which is the same silent success the failure stack just
        // fired to prevent. This arm is unreachable before the `is_error`
        // classification landed — a `Completed` attempt at exit 0 used to
        // classify as success — so no previously failing shape changes code.
        let exit_code = if outcome.termination == claudine::harness::ProcessTermination::Completed
            && outcome.exit_code == 0
        {
            1
        } else {
            outcome.exit_code
        };
        return Ok(LoopStep::Return((
            exit_code,
            harness_perf.take(),
            iteration_signals,
            None,
        )));
    }

    // The provider produced its summary, so it joins `outputs` now — before any
    // terminal lifecycle handling, so `success`, `failure`, and `finalize` alike
    // observe it and a later iteration, step, or standalone
    // `{{ last(seq.outputs) }}` reads it back. It is the agent's report on the work;
    // the document never receives it (spec §D3).
    //
    // A task-driven run withholds the commit: its executor publishes the entry
    // only after `teardown`, because a failing teardown owes no output. The
    // captured text still travels out through `last_final_output`.
    prompt_state.last_final_output = Some(
        claudine::composition::trim_transport_newline(&outcome.final_response).to_string(),
    );
    if !prompt_state.suppress_output_commit {
        commit_run_output(&materialized, &outcome.final_response);
    }

    // The completion verdict — the one seam both composition modes reach, and
    // the last check in the producing slice. `inline-compose` reconciles and
    // writes the agent's artifact here; `compose` judges its live effective
    // frontmatter and touches no file. Whatever it decides chooses between
    // `success` and `failure`; the hooks those states run are unrestricted.
    let verdict_error = match completion_mode(prompt_state.mode) {
        None => None,
        Some(mode) => {
            let (instance, file_values) = {
                let live = materialized
                    .live_frontmatter
                    .lock()
                    .expect("live frontmatter mutex poisoned by a panicking lifecycle action");
                (serde_json::Value::Object(live.to_map()), live.bindings().clone())
            };
            let completed = claudine::composition::complete_active_document(
                claudine::composition::CompletionContext {
                    mode,
                    active_path: &prompt_state.source_path,
                    launch_schema: materialized.launch_schema.as_ref(),
                    live_frontmatter: &instance,
                    file_values: &file_values,
                    inline_guard: inline.as_ref().map(|operation| &operation.guard),
                    prior_body_change: inline
                        .as_ref()
                        .is_some_and(|operation| operation.body_changed),
                    now: chrono::Utc::now(),
                },
            );
            match completed {
                Ok(completion) => {
                    if let Some(artifact) = completion.artifact.as_deref() {
                        if let Some(operation) = inline.as_mut() {
                            operation.body_changed = true;
                        }
                        super::super::inline::report_inline_artifact(
                            artifact,
                            &prompt_state.source_path,
                            child_cwd,
                            show_checks,
                            term,
                        );
                    }
                    let error = completion.verdict.into_error();
                    // A refused body wrote nothing, so the file on disk is
                    // whatever the agent left — restore it. A *schema* failure
                    // is the opposite case: the artifact is valid work and is
                    // kept, and only the run's terminal signal changes (D5).
                    if matches!(error, Some(CompositionError::CompletionBodyUnchanged { .. })) {
                        rollback_inline_document(inline.as_mut(), term);
                    }
                    error
                }
                Err(error) => {
                    // A read, parse, duplicate-owned-key, or hash failure means
                    // the document on disk cannot be trusted; the baseline goes
                    // back before failure handling.
                    rollback_inline_document(inline.as_mut(), term);
                    Some(error)
                }
            }
        }
    };

    if let Some(error) = verdict_error {
        let error = error.capture_user_event();
        let err_info = LifecycleErrorInfo::from_composition_error(&error);
        if show_checks {
            crate::output::error_walker::emit_user_event(err_info.event.occurrence().expect("a completion verdict is classified"), term);
        }
        // Ordinary `failure` recovery: `retry`, `resume`, and `proxy` recover a
        // failed verdict exactly as they recover a provider failure, and
        // `success` never fires because the verdict is taken first.
        let recovery = {
            let shared_guard = handoff_ledger.as_ref().map(|l| l.lock().unwrap());
            let ledger_ref: &RunLedger =
                shared_guard.as_deref().unwrap_or_else(|| coordinator.ledger());
            drive_terminal_recovery(
                lifecycle_guard,
                LifecycleSignal::Failure,
                Some(&err_info),
                &materialized,
                repo_root,
                term,
                effect_engine,
                loop_start,
                attempt,
                active.iteration_mut(),
                outcome.session_id.as_deref(),
                profile,
                provider,
                prompt_state,
                ledger_ref,
                show_checks,
            )?
        };
        match recovery {
            TerminalRecovery::NextAttempt => {
                // The attempt slice was advanced on `active` by the dispatch.
                return Ok(LoopStep::NextAttempt);
            }
            TerminalRecovery::Proxy(request) => {
                return surface_or_adopt_terminal_proxy(
                    handoff_ledger.as_ref(),
                    provider,
                    request,
                    repo_root,
                    prompt_state,
                    lifecycle_guard,
                    &materialized,
                    term,
                    effect_engine,
                    loop_start,
                    harness_perf.take(),
                    iteration_signals,
                );
            }
            TerminalRecovery::Cancelled => {
                return Ok(settle_cancelled_recovery(
                    inline.as_mut(), lifecycle_guard, &materialized, prompt_state,
                    repo_root, term, effect_engine, loop_start, harness_perf.take(), iteration_signals,
                ));
            }
            TerminalRecovery::Completed => {}
        }
        // Nothing recovered, so the verdict is the run's outcome: propagate the
        // typed diagnostic so the walker renders its per-property status block
        // and the process exits non-zero.
        return Err(error.into());
    }

    // The verdict passed, so the run proceeds to the success lifecycle event.
    // The `success.stack` may end in a flow-control action — either a direct
    // `resume`/`retry`/`proxy`/`requeue` (e.g. the agent finished but an
    // expected artifact is missing, so `resume` it), or an `error()` that
    // downgrades the run to failure (handled inside `execute_terminal_event`,
    // which then carries an `err` into `finalize`; left unrecovered, it comes
    // back as this call's `Err`). Both surface as `success.outcome.control`, so
    // dispatch it uniformly.
    let recovery = {
        let shared_guard = handoff_ledger.as_ref().map(|l| l.lock().unwrap());
        let ledger_ref: &RunLedger =
            shared_guard.as_deref().unwrap_or_else(|| coordinator.ledger());
        drive_terminal_recovery(
            lifecycle_guard,
            LifecycleSignal::Success,
            None,
            &materialized,
            repo_root,
            term,
            effect_engine,
            loop_start,
            attempt,
            active.iteration_mut(),
            outcome.session_id.as_deref(),
            profile,
            provider,
            prompt_state,
            ledger_ref,
            show_checks,
        )?
    };
    match recovery {
        TerminalRecovery::NextAttempt => {
            // The attempt slice was advanced on `active` by the dispatch.
            return Ok(LoopStep::NextAttempt);
        }
        TerminalRecovery::Proxy(request) => {
            return surface_or_adopt_terminal_proxy(
                handoff_ledger.as_ref(),
                provider,
                request,
                repo_root,
                prompt_state,
                lifecycle_guard,
                &materialized,
                term,
                effect_engine,
                loop_start,
                harness_perf.take(),
                iteration_signals,
            );
        }
        TerminalRecovery::Cancelled => {
            return Ok(settle_cancelled_recovery(
                inline.as_mut(), lifecycle_guard, &materialized, prompt_state,
                repo_root, term, effect_engine, loop_start, harness_perf.take(), iteration_signals,
            ));
        }
        TerminalRecovery::Completed => {}
    }
    Ok(LoopStep::Return((
        outcome.exit_code,
        harness_perf.take(),
        iteration_signals,
        None,
    )))
}


/// End an attempt whose recovery wait was cancelled: restore an inline
/// document's baseline, run cancellation cleanup, and return the interrupt
/// status with no handoff and no final output. Exit 130 carries no
/// failed-exit cause to an enclosing sequence.
#[allow(clippy::too_many_arguments)]
fn settle_cancelled_recovery(
    inline: Option<&mut InlineOperation>,
    lifecycle_guard: &mut claudine::composition::LifecycleRunGuard<'_>,
    materialized: &MaterializedHarnessPrompt,
    prompt_state: &mut HarnessPromptState,
    repo_root: Option<&Path>,
    term: &Terminal,
    effect_engine: &EffectEngine,
    loop_start: std::time::Instant,
    harness_perf: Option<crate::perf::AgentExecutionPerf>,
    iteration_signals: Option<IterationSummarySignals>,
) -> LoopStep {
    rollback_inline_document(inline, term);
    run_cancelled_recovery_cleanup(
        lifecycle_guard, materialized, &prompt_state.source_path,
        repo_root, term, effect_engine, loop_start,
    );
    prompt_state.last_final_output = None;
    LoopStep::Return((130, harness_perf, iteration_signals, None))
}

#[cfg(test)]
mod tests;
