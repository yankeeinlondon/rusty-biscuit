//! Blocked/failure/finalize error routing: threading a setup failure or a
//! late-binding evaluation error through the catch events (Decisions #2/#3/#5)
//! and deciding which raise surfaces.
//!
//! ## Error-transport seam
//!
//! Everything here is **transport**: it decides which lifecycle events a
//! failure passes through and which error survives, and it keeps the concrete
//! `CompositionError` / `HarnessError` intact end to end. It deliberately owns
//! no error registry and no rendering mechanics — those belong to
//! `claudine/features/2026-07-13-error-propogation/spec.md`, which is still a
//! draft here. When that feature lands it replaces the *rendering* side; the
//! typed transport below is what it plugs into and should not need to change.
//! The rule this seam exists to hold: no new `eyre!` stringification of an
//! already-typed error on any transition path.

use claudine::composition::LifecycleRunGuardExt;
use claudine::composition::LifecycleCatchProtocolExt;
use claudine::composition::lifecycle::cancellation::CancellationCauseExt;
use super::*;

#[allow(clippy::too_many_arguments)]
pub(super) fn run_catch_protocol(
    guard: &mut claudine::composition::LifecycleRunGuard<'_>,
    origin: LifecycleSignal,
    origin_outcome: LifecycleEventOutcome,
    materialized: &MaterializedHarnessPrompt,
    source_path: &Path,
    repo_root: Option<&Path>,
    term: &Terminal,
    effect_engine: &EffectEngine,
    err: Option<&LifecycleErrorInfo>,
    loop_start: std::time::Instant,
) -> claudine::composition::LifecycleCatchResult {
    let mut protocol = LifecycleCatchProtocol::new(
        origin,
        LifecycleCatchState {
            terminal_slot: guard.terminal_signal(),
            finalize_emitted: guard.finalize_emitted(),
        },
        err.cloned(),
        origin_outcome,
    );
    while let Some(step) = protocol.next_step().cloned() {
        let outcome = match step.execution {
            LifecycleCatchExecution::Record => run_lifecycle_event(
                guard,
                step.signal,
                materialized,
                source_path,
                repo_root,
                term,
                effect_engine,
                step.error.as_ref(),
                loop_start,
            ),
            LifecycleCatchExecution::RedesignateBlockedAsFailure => {
                guard.redesignate_terminal_to_failure();
                let timing = capture_lifecycle_timing(loop_start);
                let failure_ctx = build_lifecycle_stack_context_for_materialized(
                    step.signal,
                    materialized,
                    source_path,
                    repo_root,
                    guard.context().launch_area,
                    guard.effective_prepared_context(),
                    term,
                    guard.emitter(),
                    guard.context().settings,
                    guard.context().messaging,
                    effect_engine,
                    step.error.as_ref(),
                    Some(&timing),
                );
                run_event_stack_reported(guard, step.signal, &failure_ctx)
            }
        };
        assert!(protocol.record(step.signal, outcome));
    }
    protocol.finish().expect("lifecycle catch protocol completed")
}

pub(super) fn render_catch_evaluation(
    result: &claudine::composition::LifecycleCatchResult,
    source_path: &Path,
    term: &Terminal,
) -> Option<CompositionError> {
    let signal = result.evaluation_error_signal?;
    let info = result
        .evaluation_error
        .as_ref()
        .expect("evaluation signal carries error info");
    Some(crate::output::error_walker::emit_lifecycle_evaluation_error_block(
        CompositionError::lifecycle_evaluation(
            match signal {
                LifecycleSignal::Blocked => "blocked",
                LifecycleSignal::Failure => "failure",
                LifecycleSignal::Finalize => "finalize",
                _ => unreachable!("catch protocol returned an unexpected signal"),
            },
            source_path,
            info,
        ),
        term,
    ))
}

/// Route a pre-launch setup failure through the stack-aware terminal +
/// `Finalize` events carrying an `err` payload.
///
/// The policy kernel's `failure_event` selects the terminal event for a setup
/// failure (`Failure` once the provider launched, `Blocked` before). Unlike
/// the legacy `emit_blocked_or_err`, this runs the typed stack and the
/// `finalize` event so user-authored `blocked.stack`/`failure.stack`/`finalize.stack` fire with
/// `err.type`/`err.code`/`err.message` available. Used by the harness-loop
/// setup-failure sites (materialize / target-lifecycle parse / harness-plan
/// parse) that occur after the lifecycle has already started.
///
/// Returns `Some(CompositionError::LifecycleEvaluationError)` when the
/// terminal stack or the `finalize` stack itself raised a late-binding
/// evaluation error — the caller must propagate that error in place of the
/// original setup error so the run halts non-zero on the lifecycle raise
/// instead of the (less informative) setup failure. Returns `None` when no
/// evaluation error occurred, so the caller propagates the original setup
/// error unchanged.
///
/// Terminal-slot conflict: when `Blocked` is selected and its stack raises,
/// the terminal slot is already taken. To still fire the `failure` stack with
/// the evaluation error as `err`, the helper redesignates the slot to
/// `Failure` and runs the failure stack directly via
/// [`LifecycleRunGuard::run_event_stack`] (bypassing
/// [`LifecycleRunGuard::record_event_emission`], which would refuse the taken
/// slot). This is the same terminal-slot rule used by
/// [`run_failure_event_for_downgrade`].
#[allow(clippy::too_many_arguments)]
pub(super) fn emit_blocked_finalize_with_err(
    guard: &mut claudine::composition::LifecycleRunGuard<'_>,
    materialized: &MaterializedHarnessPrompt,
    source_path: &Path,
    repo_root: Option<&Path>,
    term: &Terminal,
    effect_engine: &EffectEngine,
    err: &LifecycleErrorInfo,
    loop_start: std::time::Instant,
) -> Option<CompositionError> {
    if claudine::composition::lifecycle::cancellation::requested() {
        run_cancelled_prompt_cleanup(
            guard, materialized, source_path, repo_root, term, effect_engine, loop_start,
        );
        return None;
    }
    let terminal = claudine::composition::lifecycle::policy::failure_event(
        darkmatter::lifecycle::run::FailureStage::Setup,
        guard.provider_launched(),
    );
    // NOTE: these are rare internal setup-failure paths (materialize /
    // target-lifecycle parse) reached inside `inspect_err`/`Err` arms that
    // propagate their own error. A `blocked.stack` flow-control action here is
    // not yet dispatched — the common compose pre-flight `blocked` path (shell
    // audit / schema) is handled by `preflight_blocked_control_error`.
    let terminal_outcome = run_lifecycle_event(
        guard,
        terminal,
        materialized,
        source_path,
        repo_root,
        term,
        effect_engine,
        Some(err),
        loop_start,
    );
    let result = run_catch_protocol(
        guard,
        terminal,
        terminal_outcome,
        materialized,
        source_path,
        repo_root,
        term,
        effect_engine,
        Some(err),
        loop_start,
    );
    render_catch_evaluation(&result, source_path, term)
}

/// Route a **post-`start`** setup failure through the stack-aware `Failure` +
/// `Finalize` events carrying an `err` payload.
///
/// Uses `Failure` as the terminal signal because these sites run after `start`
/// has fired and pre-flight has
/// already passed, so the failure is never semantically `Blocked` (which means
/// pre-flight failed). The harness setup steps between `start` and the first
/// terminal event — launch construction and the pre-spawn portion of attempt
/// execution — propagate their errors with a bare `?`; without this routing
/// only `LifecycleRunGuard::drop`'s legacy
/// `emit_signal` path would run, which never executes the typed
/// `failure.stack`/`finalize.stack` nor exposes `err.type`/`err.code`/
/// `err.message`. Used for the launch and attempt `?` sites.
///
/// Returns `Some(CompositionError::LifecycleEvaluationError)` when the
/// `failure` stack or the `finalize` stack raised a late-binding evaluation
/// error; the caller must propagate that error in place of the original setup
/// error so the run halts on the lifecycle raise. `Failure` is the terminal
/// signal, so there is no slot-conflict redesignation here (unlike
/// [`emit_blocked_finalize_with_err`]).
#[allow(clippy::too_many_arguments)]
pub(super) fn emit_failure_finalize_with_err(
    guard: &mut claudine::composition::LifecycleRunGuard<'_>,
    materialized: &MaterializedHarnessPrompt,
    source_path: &Path,
    repo_root: Option<&Path>,
    term: &Terminal,
    effect_engine: &EffectEngine,
    err: &LifecycleErrorInfo,
    loop_start: std::time::Instant,
) -> Option<CompositionError> {
    if claudine::composition::lifecycle::cancellation::requested() {
        run_cancelled_prompt_cleanup(
            guard, materialized, source_path, repo_root, term, effect_engine, loop_start,
        );
        return None;
    }
    let failure_outcome = run_lifecycle_event(
        guard,
        LifecycleSignal::Failure,
        materialized,
        source_path,
        repo_root,
        term,
        effect_engine,
        Some(err),
        loop_start,
    );
    let result = run_catch_protocol(
        guard,
        LifecycleSignal::Failure,
        failure_outcome,
        materialized,
        source_path,
        repo_root,
        term,
        effect_engine,
        Some(err),
        loop_start,
    );
    render_catch_evaluation(&result, source_path, term)
}

/// Route a refused proxy hand-off through the source document's catch events
/// and return the error to propagate.
///
/// A hand-off that fails to commit leaves the **source** active — the
/// coordinator rejects before it touches document identity, so nothing is
/// half-activated and the source's lifecycle config is still installed. The
/// source therefore still owes its closure, and the failure is an ordinary
/// setup failure of the source: it routes through the same terminal-then-
/// `finalize` transition as a shell denial or a materialize failure, carrying
/// the hand-off's concrete cause as `err`.
///
/// Event-awareness comes from the guard's emission ledger rather than from a
/// branch here, which is what keeps it honest:
///
/// - **Before the terminal event** (a `start`-stack proxy, or a chained
///   re-proxy during bootstrap) the slot is empty, so the terminal signal and
///   `finalize` both fire.
/// - **After the terminal event** (a `success`/`failure`-stack proxy) the slot
///   is taken; [`record_event_emission`] refuses the second terminal and only
///   the owed `finalize` fires.
/// - **After `finalize`** nothing fires and the error surfaces directly.
///
/// Before this existed every one of those sites was a bare `?`. The
/// post-terminal ones were the visible bug: `failure` had already fired, so
/// the guard's `Drop` net stayed silent and the run exited **without its
/// owed `finalize`** — a `finalize.stack` that releases a lock or posts a
/// status simply never ran, on the one path where it mattered most.
///
/// [`record_event_emission`]: claudine::composition::LifecycleRunGuard::record_event_emission
#[allow(clippy::too_many_arguments)]
pub(super) fn route_handoff_failure(
    guard: &mut claudine::composition::LifecycleRunGuard<'_>,
    materialized: &MaterializedHarnessPrompt,
    source_path: &Path,
    repo_root: Option<&Path>,
    term: &Terminal,
    effect_engine: &EffectEngine,
    error: claudine::composition::ProxyCommitError,
    loop_start: std::time::Instant,
) -> color_eyre::eyre::Report {
    let info = LifecycleErrorInfo::from_proxy_commit_error(&error);
    route_refused_handoff(
        guard,
        materialized,
        source_path,
        repo_root,
        term,
        effect_engine,
        &info,
        error,
        loop_start,
    )
}

/// Route a hand-off the invoked command owns no coordinator for through the
/// same source-owned `blocked`/`finalize` transition as a refused commit.
///
/// Refusal happens *before* any commit, so the source is unambiguously still
/// the active document and owes its closure — the AC29 routing contract is
/// identical to a cycle or resolution refusal, only the typed cause differs.
#[allow(clippy::too_many_arguments)]
pub(super) fn route_unowned_handoff(
    guard: &mut claudine::composition::LifecycleRunGuard<'_>,
    materialized: &MaterializedHarnessPrompt,
    source_path: &Path,
    repo_root: Option<&Path>,
    term: &Terminal,
    effect_engine: &EffectEngine,
    error: CompositionError,
    loop_start: std::time::Instant,
) -> color_eyre::eyre::Report {
    let error = error.capture_user_event();
    let info = LifecycleErrorInfo::from_composition_error(&error);
    route_refused_handoff(
        guard,
        materialized,
        source_path,
        repo_root,
        term,
        effect_engine,
        &info,
        error,
        loop_start,
    )
}

/// Route a refused `resume` through the post-`start` `failure` + `finalize`
/// transition and return the error to propagate.
///
/// Both resume refusals take this route: a refreshed launch plan that no
/// longer matches the session (`lifecycle/not-allowed/resume`) and a setting
/// the provider's resume command cannot carry
/// (`lifecycle/not-allowed/resume-setting`).
///
/// A resume re-enters at `start`, so a refusal is a post-`start`, pre-spawn
/// failure — the same lifecycle shape as a failed launch construction, never
/// a pre-flight `blocked`. Like that path it restores the inline document
/// first and then takes `emit_failure_finalize_with_err`: the terminal slot
/// was reset when the resume re-entered, so `failure` and `finalize` each fire
/// exactly once with the refusal as `err.*`, and a `failure`/`finalize` stack
/// authored for the active document can release its locks and branch on
/// `err.code`.
///
/// Nothing here launches a provider, and the recovery control a re-run
/// `failure` stack may return is discarded — the run halts on the returned
/// error. A sequence container's own `failure` stack can still retry the task.
#[allow(clippy::too_many_arguments)]
pub(super) fn route_resume_refusal(
    inline: Option<&mut InlineOperation>,
    guard: &mut claudine::composition::LifecycleRunGuard<'_>,
    materialized: &MaterializedHarnessPrompt,
    source_path: &Path,
    repo_root: Option<&Path>,
    term: &Terminal,
    effect_engine: &EffectEngine,
    error: CompositionError,
    loop_start: std::time::Instant,
) -> color_eyre::eyre::Report {
    rollback_inline_document(inline, term);
    let error = error.capture_user_event();
    let info = LifecycleErrorInfo::from_composition_error(&error);
    let raised = emit_failure_finalize_with_err(
        guard,
        materialized,
        source_path,
        repo_root,
        term,
        effect_engine,
        &info,
        loop_start,
    );
    // Same precedence rule as a refused hand-off: a raise inside the catch
    // stacks is the more recent and more specific failure, so it supersedes the
    // refusal. Otherwise the typed refusal propagates by value and the renderer
    // still picks its styled block.
    match raised {
        Some(evaluation_error) => evaluation_error.into(),
        None => color_eyre::eyre::Report::new(error),
    }
}

/// The shared tail both refusal routes take once their typed cause is snapshot
/// into `err.*`.
#[allow(clippy::too_many_arguments)]
fn route_refused_handoff<E>(
    guard: &mut claudine::composition::LifecycleRunGuard<'_>,
    materialized: &MaterializedHarnessPrompt,
    source_path: &Path,
    repo_root: Option<&Path>,
    term: &Terminal,
    effect_engine: &EffectEngine,
    info: &LifecycleErrorInfo,
    error: E,
    loop_start: std::time::Instant,
) -> color_eyre::eyre::Report
where
    E: std::error::Error + Send + Sync + 'static,
{
    let raised = emit_blocked_finalize_with_err(
        guard,
        materialized,
        source_path,
        repo_root,
        term,
        effect_engine,
        info,
        loop_start,
    );
    // A raise inside the catch stacks supersedes the hand-off failure: the run
    // must halt on the lifecycle raise, which is the more specific and more
    // recent failure. Otherwise the hand-off's own typed error propagates by
    // value, so the renderer can still walk `source()` down to its concrete
    // `HarnessError` / `CompositionError` and pick the styled block.
    match raised {
        Some(evaluation_error) => evaluation_error.into(),
        None => color_eyre::eyre::Report::new(error),
    }
}

/// Build the typed diagnostic for a hand-off raised where no coordinator can
/// consume it (R3/R6/AC10, spec "Errors and Diagnostics": *any supported
/// transition returned without an owning coordinator able to consume it*).
///
/// Nothing is committed and nothing is resolved: the request is refused while
/// it is still an [`EvaluatedProxyRequest`], so the ledger, the active document,
/// and the target are all untouched. The provenance names the `proxy` action the
/// user actually authored, which is the only line they can act on.
pub(super) fn handoff_without_owning_coordinator(
    request: &EvaluatedProxyRequest,
    provider: Provider,
) -> CompositionError {
    CompositionError::LifecycleProxyWithoutOwningCoordinator {
        source_path: request.provenance().source_path().to_path_buf(),
        property: request.provenance().location().to_string(),
        target: request.target().to_string(),
        command: format!("claudine {}", provider.as_slug()),
    }
}

/// Build the typed diagnostic for a proxy target that could not be brought up.
///
/// Reached only from the staged boot, where the coordinator has already
/// committed the hand-off, so the target is the active document and its
/// provenance names the `proxy` that asked for it. Attributing the failure to
/// that action is the point: the user authored the source and may never have
/// heard of the target, so a diagnostic that named only the target would be
/// unactionable.
///
/// Falls back to a target-only message when no provenance exists. That is
/// unreachable today — the staged boot runs only for an adopted document —
/// but it keeps the type honest rather than asserting a cross-module
/// invariant.
pub(super) fn target_bootstrap_failed(
    prompt: &AttemptPromptPreparation<'_>,
    coordinator: &super::coordinator::ActiveDocumentCoordinator,
    stage: claudine::composition::ProxyBootstrapStage,
) -> color_eyre::eyre::Report {
    let target_path = prompt.prompt_state.source_path.clone();
    let (source_path, property) = coordinator.active_provenance().map_or_else(
        || (target_path.clone(), "proxy".to_string()),
        |provenance| {
            (
                provenance.source_path().to_path_buf(),
                provenance.location().to_string(),
            )
        },
    );
    CompositionError::LifecycleProxyTargetBootstrapFailed {
        target_path,
        source_path,
        property,
        reason: stage.reason().to_string(),
        stage,
    }
    .into()
}

pub(super) fn surface_protocol_evaluation(
    result: &claudine::composition::LifecycleCatchResult,
    origin: LifecycleSignal,
    source_path: &Path,
    early: Option<CompositionError>,
    term: &Terminal,
) -> color_eyre::eyre::Report {
    let surfaced = result
        .evaluation_error_signal
        .filter(|signal| *signal != origin)
        .map(|signal| {
            let info = result
                .evaluation_error
                .as_ref()
                .expect("evaluation signal carries error info");
            crate::output::error_walker::emit_lifecycle_evaluation_error_early(
                source_path,
                match signal {
                    LifecycleSignal::Failure => "failure",
                    LifecycleSignal::Finalize => "finalize",
                    _ => unreachable!("catch protocol returned an unexpected signal"),
                },
                info,
                term,
            )
        })
        .unwrap_or_else(|| early.expect("origin evaluation error was emitted"));
    surfaced.into()
}

/// Handle a terminal-phase lifecycle **evaluation** error (Decision #3).
///
/// A `when:` guard, top-level string, or action-value interpolation that
/// *raised* on `success`/`failure`/`loop` halts the run: the provider already
/// ran (and may have genuinely succeeded), so this does **not** retroactively
/// fire `failure`. Instead it runs `finalize` exactly once carrying the error
/// as the `err` global (so a `finalize.stack` can react), then returns the
/// typed run failure for the caller to propagate non-zero.
///
/// Returns `None` when `outcome` carries no evaluation error, so the caller
/// continues with its normal terminal handling (control dispatch + finalize).
#[allow(clippy::too_many_arguments)]
pub(super) fn handle_terminal_evaluation_error(
    outcome: &LifecycleEventOutcome,
    event: &str,
    guard: &mut claudine::composition::LifecycleRunGuard<'_>,
    materialized: &MaterializedHarnessPrompt,
    source_path: &Path,
    repo_root: Option<&Path>,
    term: &Terminal,
    effect_engine: &EffectEngine,
    loop_start: std::time::Instant,
) -> Option<color_eyre::eyre::Report> {
    let info = outcome.evaluation_error.as_ref()?;
    // Surface the original crash to stderr at the point of error, before the
    // `finalize` catch event fires (Decision #2). The returned error is marked
    // already-emitted so the outer renderer does not print the styled block a
    // second time — unless a later raise inside `finalize` supersedes it.
    let early = crate::output::error_walker::emit_lifecycle_evaluation_error_early(
        source_path,
        event,
        info,
        term,
    );
    let origin = match event {
        "success" => LifecycleSignal::Success,
        "failure" => LifecycleSignal::Failure,
        "loop" => LifecycleSignal::Loop,
        _ => unreachable!("terminal evaluation routing received a non-terminal event"),
    };
    let result = run_catch_protocol(
        guard,
        origin,
        outcome.clone(),
        materialized,
        source_path,
        repo_root,
        term,
        effect_engine,
        Some(info),
        loop_start,
    );
    Some(surface_protocol_evaluation(
        &result,
        origin,
        source_path,
        Some(early),
        term,
    ))
}

/// Cancellation owns the terminal route and cannot dispatch recovery controls.
#[allow(clippy::too_many_arguments)]
pub(super) fn run_cancelled_prompt_cleanup(
    guard: &mut claudine::composition::LifecycleRunGuard<'_>,
    materialized: &MaterializedHarnessPrompt,
    source_path: &Path,
    repo_root: Option<&Path>,
    term: &Terminal,
    effect_engine: &EffectEngine,
    loop_start: std::time::Instant,
) {
    let cause = claudine::composition::lifecycle::cancellation::cause()
        .unwrap_or(claudine::composition::lifecycle::cancellation::CancellationCause::Interrupt);
    let err = cause.error();
    if matches!(cause, claudine::composition::lifecycle::cancellation::CancellationCause::Interrupt) {
        let event = err.event.occurrence().expect("interruption is classified");
        if event.claim_terminal_delivery() { crate::output::error_walker::deliver_entries(&crate::output::format_user_interrupt_status(event)); }
    }
    for signal in [LifecycleSignal::Cancelled, LifecycleSignal::Finalize] {
        let cleanup = run_lifecycle_event(
            guard, signal, materialized, source_path, repo_root,
            term, effect_engine, Some(&err), loop_start,
        );
        // `run_lifecycle_event` already warned about an action error.
        for info in cleanup.evaluation_error.iter() {
            if let Some(event) = info.event.occurrence() {
                guard.emitter().emit_user_event(signal, &event.with_severity(darkmatter::user_events::EventSeverity::Warn), term);
            } else { guard.emitter().emit_warn(info.msg.as_str(), term); }
        }
        if let Some(StackControl::Error { reason }) = &cleanup.control {
            let info = LifecycleErrorInfo::from_explicit_error(None, reason.as_deref(), "cancellation cleanup failed");
            if let Some(event) = info.event.occurrence() {
                guard.emitter().emit_user_event(signal, &event.with_severity(darkmatter::user_events::EventSeverity::Warn), term);
            } else { guard.emitter().emit_warn(info.msg.as_str(), term); }
        }
        if let Some(control) = &cleanup.control
            && let Some(action) = claudine::composition::lifecycle::policy::refused_recovery(
                claudine::composition::lifecycle::runtime::EvaluationMode::CancellationCleanup,
                control,
            )
        {
            let error = CompositionError::LifecycleCancellationRecovery {
                source_path: source_path.to_path_buf(), action: action.into(),
            };
            let error = error.capture_user_event();
            let info = LifecycleErrorInfo::from_composition_error(&error);
            if let Some(event) = info.event.occurrence() {
                guard.emitter().emit_user_event(signal, &event.with_severity(darkmatter::user_events::EventSeverity::Warn), term);
            } else { guard.emitter().emit_warn(info.msg.as_str(), term); }
        }
    }
}

/// Cancellation cleanup for a run cancelled while a `retry` or `resume`
/// waited ([`TerminalRecovery::Cancelled`]).
///
/// The terminal event (and perhaps `finalize`) already ran for this attempt,
/// so `cancelled` is admitted into the taken slot once; a `finalize` that
/// already ran does not run again. Before a terminal event, as for a `start`
/// recovery, this is the ordinary cleanup.
#[allow(clippy::too_many_arguments)]
pub(super) fn run_cancelled_recovery_cleanup(
    guard: &mut claudine::composition::LifecycleRunGuard<'_>,
    materialized: &MaterializedHarnessPrompt,
    source_path: &Path,
    repo_root: Option<&Path>,
    term: &Terminal,
    effect_engine: &EffectEngine,
    loop_start: std::time::Instant,
) {
    guard.admit_recovery_cancellation();
    run_cancelled_prompt_cleanup(guard, materialized, source_path, repo_root, term, effect_engine, loop_start);
}
