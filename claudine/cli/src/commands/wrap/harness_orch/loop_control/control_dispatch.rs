//! Terminal-control dispatch: translating a lifecycle stack's control action
//! into a loop action (retry/resume/proxy budgets included) and the shared
//! terminal-recovery sequence every terminal event runs through.

use super::*;

use claudine::composition::DocumentIteration;

use super::recovery_wait::{RecoveryWait, wait_before_reentry};

/// What the loop should do after dispatching a terminal-event control.
#[derive(Debug)]
pub(super) enum TerminalControlAction {
    /// No actionable control (Stop/Skip/None) — fall through to the
    /// loop's normal terminal handling (finalize + return).
    Fallthrough,
    /// Re-enter the loop for another attempt. The dispatch has already advanced
    /// the active document's provider-attempt slice, so the caller reads the new
    /// attempt number from the model rather than from this action.
    Continue,
    /// The stack requested a hand-off. The dispatch has evaluated it and can
    /// do no more: only the coordinator may resolve the target, decide the
    /// hop, and commit the change of active document.
    Proxy(EvaluatedProxyRequest),
    /// A control could not be honored; abort the run with this error.
    Abort(color_eyre::eyre::Report),
    /// The invocation was cancelled while a `retry` or `resume` waited. No
    /// attempt state changed; the caller runs cancellation cleanup and exits
    /// with the interrupt status.
    Cancelled,
}

/// Translate **any** lifecycle event's stack [`StackControl`] into a loop
/// action, applying the retry/resume/proxy/requeue runtime effect.
///
/// This is the single, **event-agnostic** handler-dispatch path shared by every
/// event whose stack can carry a recovery handler (`blocked`/`failure`/
/// `finalize`). Which control is *valid* in which event is the parse-time
/// pre-scan's job, so this function does not branch on the event; it derives
/// `Retry` re-entry from the guard's `provider_launched()` state, not the
/// signal. The caller's actual signal is retained as failure display context.
///
/// A retry or resume first waits its computed delay
/// ([`wait_before_reentry`]), after every eligibility check (budget, session,
/// provider support) and before any attempt state changes, so the next
/// attempt's reread and `start` follow the wait and a cancellation during it
/// leaves the attempt untouched ([`TerminalControlAction::Cancelled`]).
///
/// A retry replaces the active document's provider-attempt slice with a fresh
/// one (new attempt number, no session), stages its evaluated `with:` overlay
/// for that attempt's fresh read, and `continue`s; a resume replaces it
/// too but retains the live session and records the follow-up message as the
/// next provider input — both mutate the single [`DocumentIteration`] passed in
/// rather than a parallel prompt-state field. A proxy returns a request for the
/// coordinator to commit; a requeue records the materialized prompt in
/// rendezvous and exits the current run.
///
/// `ledger` is read, never written: the chain answers "how many hops has this
/// run spent" and stamps the request's provenance. Extending it is the
/// coordinator's job, and it happens only if the hop is approved.
#[allow(clippy::too_many_arguments)]
pub(super) fn dispatch_terminal_control(
    signal: LifecycleSignal,
    outcome: &LifecycleEventOutcome,
    attempt: u32,
    iteration: &mut DocumentIteration,
    session_id: Option<&str>,
    profile: &dyn crate::commands::wrap::profile::WrapperProfile,
    // `_provider` is retained on the signature for when `defer` is wired to
    // the rendezvous deferred-execution backend (it will need it to enqueue);
    // unused while `defer` returns not-implemented.
    _provider: Provider,
    prompt_state: &mut HarnessPromptState,
    materialized: &MaterializedHarnessPrompt,
    lifecycle_guard: &mut claudine::composition::LifecycleRunGuard<'_>,
    ledger: &RunLedger,
    term: &Terminal,
    show_checks: bool,
) -> TerminalControlAction {
    let Some(control) = outcome.control.as_ref() else {
        return TerminalControlAction::Fallthrough;
    };

    // Compute the control budget (only retry/resume consume one). The ceiling
    // lives on the active iteration's retry/resume `ControlBudget`, established
    // once and reused, so a re-firing control cannot lift its own ceiling.
    let budget = match control {
        StackControl::Retry { max_attempts, .. } => {
            iteration.retry_budget_mut().ceiling_for(attempt, *max_attempts)
        }
        StackControl::Resume { max_attempts, .. } => {
            iteration.resume_budget_mut().ceiling_for(attempt, *max_attempts)
        }
        _ => 0,
    };

    // The ledger seeds its chain with the originating document and extends it
    // on every approved hop, so the active document is always already in it:
    // its length is the count the policy kernel's proxy budget reads
    // (`policy::proxy_budget_exhausted`).
    let proxy_hops_used = ledger.chain().len();
    let decision = decide_lifecycle_transition(&LifecycleTransitionInput {
        event: lifecycle_guard
            .terminal_signal()
            .unwrap_or(LifecycleSignal::Finalize),
        terminal_slot: lifecycle_guard.terminal_signal(),
        provider_launched: lifecycle_guard.provider_launched(),
        has_prior_error: false,
        outcome,
        has_session: session_id.is_some(),
        attempt,
        control_budget: budget,
        resumes: iteration.attempt().resumes(),
        proxy_hops_used,
        proxy_target_seen: false,
        finalize_emitted: lifecycle_guard.finalize_emitted(),
    });

    match decision {
        LifecycleTransitionDecision::TerminalFailure {
            error: LifecycleTransitionError::ExplicitControl,
        } => match control {
            StackControl::Error { reason } => {
                let info = LifecycleErrorInfo::from_explicit_error(Some(signal.property_name()), reason.as_deref(), "lifecycle stack marked the run as failed");
                TerminalControlAction::Abort(CompositionError::from_lifecycle_error(signal, &info).into())
            },
            _ => TerminalControlAction::Fallthrough,
        },
        LifecycleTransitionDecision::Reenter(ControlDispatch::Retry {
            delay,
            reenter_preflight,
        }) => {
            if show_checks {
                let what = if reenter_preflight { "pre-flight" } else { "the agent" };
                claudine::harness::report::report_lifecycle_recovery(
                    &format!("lifecycle retry: re-running {what} (attempt {})", attempt + 1),
                    term,
                );
            }
            if wait_before_reentry(delay) == RecoveryWait::Cancelled {
                return TerminalControlAction::Cancelled;
            }
            prompt_state.entry = claudine::composition::DocumentEntryReason::Retry;
            // This retry's `with:` overlay, for the retried attempt's fresh read
            // only. Replaced, never merged, so a retry without `with:` clears
            // whatever an earlier retry left unconsumed.
            let StackControl::Retry { overlay, overlay_files, .. } = control else {
                unreachable!("only a retry control produces a retry re-entry");
            };
            // The retry was authored by this document's own lifecycle, so its
            // values keep this document's context, and a value that copied a
            // selected file keeps that file.
            prompt_state.pending_retry_overlay = (!overlay.is_empty()).then(|| {
                claudine::composition::RetryOverlay::new(overlay.clone(), prompt_state.file_resolution_context())
                    .with_file_values(overlay_files.clone())
            });
            // The next canonical read starts a new document epoch. Clearing
            // here lets its shell preflight construct the epoch snapshot once;
            // materialization then reuses that same snapshot.
            prompt_state.epoch_context = None;
            prompt_state.document_epoch = None;
            // Replace the provider-attempt slice: a fresh attempt number and no
            // carried session, so the retried attempt starts a fresh provider
            // session. The enclosing retry budget is retained — that is why it
            // lives on the iteration, not the attempt.
            iteration.retry_attempt();
            // The terminal event already fired for this iteration; reset the
            // guard's per-iteration state so the retried attempt can emit its
            // own start/terminal/finalize without the terminal slot being
            // suppressed as already-taken.
            lifecycle_guard.reset_for_next_iteration();
            TerminalControlAction::Continue
        }
        LifecycleTransitionDecision::Reenter(ControlDispatch::Resume { message, delay }) => {
            // Honor the provider's resume capability. The CLI-side resume gate
            // surfaces a clear error when the provider cannot resume or the
            // session id is missing.
            if let Err(e) = crate::commands::wrap::resume::check_resume_support(
                &profile.provider().to_string(),
                profile.supports_resume(),
                session_id,
            ) {
                // Propagate the report itself. `eyre!("{e}")` re-wrapped it in a
                // fresh report carrying only the `Display` string, discarding
                // the cause chain the renderer walks.
                return TerminalControlAction::Abort(e);
            }
            if wait_before_reentry(delay) == RecoveryWait::Cancelled {
                return TerminalControlAction::Cancelled;
            }
            prompt_state.entry = claudine::composition::DocumentEntryReason::Resume;
            // `resume` takes no `with:`, and an earlier retry's overlay is not
            // retained for it.
            prompt_state.pending_retry_overlay = None;
            prompt_state.epoch_context = None;
            prompt_state.document_epoch = None;
            prompt_state.prompt_tail.clear();
            // Replace the provider-attempt slice, retaining the live session and
            // substituting the follow-up message as the next provider input. A
            // resume is only decided when a session exists (`has_session`), so
            // the library never routes here without one.
            let session = session_id
                .expect("a resume re-entry is only decided when a live session exists")
                .to_string();
            iteration.resume_attempt(session, Some(message));
            if show_checks {
                claudine::harness::report::report_lifecycle_recovery(
                    &format!("lifecycle resume: resuming session (attempt {})", attempt + 1),
                    term,
                );
            }
            // Reset per-iteration guard state (the failure terminal already
            // fired) so the resumed attempt emits its own lifecycle events.
            lifecycle_guard.reset_for_next_iteration();
            TerminalControlAction::Continue
        }
        LifecycleTransitionDecision::Abort(
            abort @ (LifecycleTransitionAbort::ResumeWithoutSession
            | LifecycleTransitionAbort::DeferredExecutionUnsupported),
        ) => {
            // `defer` is accepted in every event, but its runtime home (the
            // rendezvous deferred-execution scheduler) is not ready to receive
            // prompts yet, so it is refused rather than enqueued; the enqueue
            // machinery (`enqueue_requeue_entry`) is retained for when it lands.
            let error = CompositionError::from_lifecycle_refusal(
                &claudine::composition::lifecycle::policy::Refusal::Abort(abort),
                &prompt_state.source_path,
            )
            .expect("a resume or defer refusal maps to its error");
            TerminalControlAction::Abort(error.into())
        }
        LifecycleTransitionDecision::ProxyHandoff { target } => {
            // Everything a *provider attempt* can know about a hand-off: the
            // evaluated target, the evaluated overlay, and where it was
            // authored. Resolution, the cycle/hop decision, and the change of
            // active document are the coordinator's — this dispatch used to do
            // all three in place, which is how the harness came to own an
            // identity it has no business owning.
            let StackControl::Proxy {
                target_file, overlay, overlay_files, location, ..
            } = control
            else {
                unreachable!("only a proxy control produces a proxy hand-off decision");
            };
            TerminalControlAction::Proxy(materialized.proxy_request(
                &prompt_state.source_path,
                claudine::composition::lifecycle::executor::ProxyTarget { text: target, file: target_file.clone() },
                overlay,
                overlay_files,
                location.clone(),
                ledger.chain().to_vec(),
            ))
        }
        LifecycleTransitionDecision::Abort(LifecycleTransitionAbort::ProxyBudgetExhausted) => {
            TerminalControlAction::Abort(CompositionError::LifecycleProxyCycle {
                source_path: prompt_state.source_path.clone(),
                target: match control {
                    StackControl::Proxy { target, .. } => target.clone(),
                    _ => String::new(),
                },
                chain: ledger
                    .chain()
                    .iter()
                    .map(|path| biscuit_file::to_forward_slash_string(path))
                    .collect(),
                limit: claudine::composition::MAX_PROXY_HOPS,
            }
            .into())
        }
        LifecycleTransitionDecision::Continue
        | LifecycleTransitionDecision::CatchFailure { .. }
        | LifecycleTransitionDecision::Finalize { .. }
        | LifecycleTransitionDecision::TerminalSuccess
        | LifecycleTransitionDecision::TerminalFailure { .. } => {
            TerminalControlAction::Fallthrough
        }
        LifecycleTransitionDecision::Abort(LifecycleTransitionAbort::EvaluationAfterFinalize) => {
            unreachable!("evaluation errors are handled before control dispatch")
        }
        LifecycleTransitionDecision::Reenter(_) => {
            unreachable!("only retry and resume controls re-enter")
        }
    }
}

/// Run the `finalize` event, then dispatch any recovery control action its
/// stack ended in (`retry`/`resume`/`requeue`/`proxy`).
///
/// `finalize` is the optional-error terminal event, so it doubles as a
/// last-chance recovery surface: a `finalize.stack` that decides the work was
/// not actually done (typically guarded by `when: "err"`) can recover exactly
/// as the `failure` event can. The returned [`TerminalControlAction`] tells the
/// caller whether to re-enter the loop (`Continue`), propagate a hard error
/// (`Abort`), settle a cancellation that arrived during the recovery's wait
/// (`Cancelled`), or proceed to its normal terminal return (`Fallthrough`).
///
/// On a recovery re-entry the dispatch resets the guard's per-iteration state,
/// so the next attempt emits its own `start`/terminal/`finalize` signals.
#[allow(clippy::too_many_arguments)]
pub(super) fn run_finalize_with_recovery(
    lifecycle_guard: &mut claudine::composition::LifecycleRunGuard<'_>,
    materialized: &MaterializedHarnessPrompt,
    repo_root: Option<&Path>,
    term: &Terminal,
    effect_engine: &EffectEngine,
    err: Option<&LifecycleErrorInfo>,
    loop_start: std::time::Instant,
    attempt: u32,
    iteration: &mut DocumentIteration,
    session_id: Option<&str>,
    profile: &dyn crate::commands::wrap::profile::WrapperProfile,
    provider: Provider,
    prompt_state: &mut HarnessPromptState,
    ledger: &RunLedger,
    show_checks: bool,
) -> TerminalControlAction {
    let finalize_outcome = run_lifecycle_event(
        lifecycle_guard,
        LifecycleSignal::Finalize,
        materialized,
        &prompt_state.source_path,
        repo_root,
        term,
        effect_engine,
        err,
        loop_start,
    );
    // An evaluation error raised *inside* `finalize` halts the run, but must
    // not re-enter `finalize` (Decision #3 / re-entry guard): surface it as a
    // hard abort directly rather than recursing through the recovery path.
    if let Some(info) = finalize_outcome.evaluation_error.as_ref() {
        // A raise inside `finalize` halts; no further events fire. Emit the
        // styled block now (Decision #2) and mark it already-emitted.
        return TerminalControlAction::Abort(
            crate::output::error_walker::emit_lifecycle_evaluation_error_block(
                CompositionError::lifecycle_evaluation(
                    "finalize",
                    &prompt_state.source_path,
                    info,
                ),
                term,
            )
            .into(),
        );
    }
    dispatch_terminal_control(
        LifecycleSignal::Finalize,
        &finalize_outcome,
        attempt,
        iteration,
        session_id,
        profile,
        provider,
        prompt_state,
        materialized,
        lifecycle_guard,
        ledger,
        term,
        show_checks,
    )
}

/// Outcome of [`drive_terminal_recovery`] for the caller's loop control.
pub(super) enum TerminalRecovery {
    /// A recovery control (`retry`/`resume`) re-entered the loop: the dispatch
    /// already advanced the active document's provider-attempt slice, so the
    /// caller only has to `continue`.
    NextAttempt,
    /// The stack handed the run off. The caller passes the request to the
    /// coordinator, which is the only thing that may commit it.
    ///
    /// Returned *instead of* running this attempt's ordinary `finalize`:
    /// once `proxy` is selected the source document's closure belongs to the
    /// target, so no further source terminal signal is synthesized.
    Proxy(EvaluatedProxyRequest),
    /// The terminal event and `finalize` completed without recovery: the
    /// caller proceeds to its own terminal return (exit code or typed error).
    Completed,
    /// The invocation was cancelled while a recovery from the terminal event
    /// or `finalize` waited. The caller rolls back, runs cancellation cleanup
    /// ([`run_cancelled_recovery_cleanup`]), and exits with the
    /// interrupt status, without a handoff or a result.
    Cancelled,
}

/// Run one terminal lifecycle event through the full recovery sequence:
/// execute the (possibly downgrading) event, halt on a late-binding
/// evaluation error (Decision #3), dispatch the event stack's control
/// action, then give `finalize` its last-chance recovery pass.
///
/// The `err` threaded into `finalize` is `event_err` when the caller
/// supplied one (the failure paths), otherwise a success/blocked stack's
/// explicit `error()` downgrade. On a control `Abort`, `finalize` still
/// fires once carrying that `err` before the abort propagates — and a raise
/// *inside* that finalize halts with the evaluation error instead
/// (Decision #2's single styled emission is preserved by the callees).
///
/// `Err` means halt the run now; the caller propagates it unchanged. That
/// includes a success/blocked `error()` downgrade that neither the `failure`
/// nor the `finalize` stack recovered.
#[allow(clippy::too_many_arguments)]
pub(super) fn drive_terminal_recovery(
    lifecycle_guard: &mut claudine::composition::LifecycleRunGuard<'_>,
    signal: LifecycleSignal,
    event_err: Option<&LifecycleErrorInfo>,
    materialized: &MaterializedHarnessPrompt,
    repo_root: Option<&Path>,
    term: &Terminal,
    effect_engine: &EffectEngine,
    loop_start: std::time::Instant,
    attempt: u32,
    iteration: &mut DocumentIteration,
    session_id: Option<&str>,
    profile: &dyn crate::commands::wrap::profile::WrapperProfile,
    provider: Provider,
    prompt_state: &mut HarnessPromptState,
    ledger: &RunLedger,
    show_checks: bool,
) -> Result<TerminalRecovery> {
    let event = execute_terminal_event(
        lifecycle_guard,
        signal,
        materialized,
        &prompt_state.source_path,
        repo_root,
        term,
        effect_engine,
        event_err,
        loop_start,
    );
    // A late-binding evaluation error raised by the event's stack halts the
    // run: the helper runs `finalize` once with the evaluation error as
    // `err` and returns the typed catch error, so no separate finalize runs
    // when it returns `Some`.
    if let Some(err) = handle_terminal_evaluation_error(
        &event.outcome,
        event.effective_event,
        lifecycle_guard,
        materialized,
        &prompt_state.source_path,
        repo_root,
        term,
        effect_engine,
        loop_start,
    ) {
        return Err(err);
    }
    let finalize_err = event_err.or(event.downgrade_err.as_ref());
    // The event's stack may end in a lifecycle control action
    // (retry/resume/requeue/proxy). Dispatch it before finalizing so a
    // re-entry skips finalize for this iteration.
    match dispatch_terminal_control(
        if event.downgrade_err.is_some() { LifecycleSignal::Failure } else { signal },
        &event.outcome,
        attempt,
        iteration,
        session_id,
        profile,
        provider,
        prompt_state,
        materialized,
        lifecycle_guard,
        ledger,
        term,
        show_checks,
    ) {
        TerminalControlAction::Continue => {
            return Ok(TerminalRecovery::NextAttempt);
        }
        TerminalControlAction::Proxy(request) => {
            return Ok(TerminalRecovery::Proxy(request));
        }
        TerminalControlAction::Cancelled => return Ok(TerminalRecovery::Cancelled),
        TerminalControlAction::Abort(err) => {
            let finalize_outcome = run_lifecycle_event(
                lifecycle_guard,
                LifecycleSignal::Finalize,
                materialized,
                &prompt_state.source_path,
                repo_root,
                term,
                effect_engine,
                finalize_err,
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
        TerminalControlAction::Fallthrough => {}
    }
    // `finalize` is a last-chance recovery surface: its stack may recover
    // (retry/resume/requeue/proxy) when the terminal event did not.
    match run_finalize_with_recovery(
        lifecycle_guard,
        materialized,
        repo_root,
        term,
        effect_engine,
        finalize_err,
        loop_start,
        attempt,
        iteration,
        session_id,
        profile,
        provider,
        prompt_state,
        ledger,
        show_checks,
    ) {
        TerminalControlAction::Continue => Ok(TerminalRecovery::NextAttempt),
        TerminalControlAction::Proxy(request) => Ok(TerminalRecovery::Proxy(request)),
        TerminalControlAction::Cancelled => Ok(TerminalRecovery::Cancelled),
        TerminalControlAction::Abort(err) => Err(err),
        // An unrecovered `error()` downgrade is the run's outcome, reported the
        // way the same `error` raised from `start` or `finalize` is: the
        // caller's success return would otherwise exit 0 after `failure` fired.
        TerminalControlAction::Fallthrough => match event.downgrade_err {
            Some(downgrade) => Err(
                crate::commands::wrap::harness_orch::UnrecoveredLifecycleDowngrade {
                    error: CompositionError::from_lifecycle_error(signal, &downgrade),
                    message: downgrade.msg,
                }
                .into(),
            ),
            None => Ok(TerminalRecovery::Completed),
        },
    }
}
