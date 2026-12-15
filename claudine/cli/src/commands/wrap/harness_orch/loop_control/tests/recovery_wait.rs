//! The wait a `retry` or `resume` takes before its next attempt, observed
//! through the dispatch boundary's test waiter: which delays are requested,
//! which refusals return before any wait, and how a cancellation during the
//! wait ends the run.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use claudine::composition::lifecycle::cancellation::{CancellationCause, CancellationToken};

use super::super::recovery_wait::test_waiter;
use super::recovery_identity::NonResumableProfile;
use super::*;

/// Install a waiter that records each requested delay and returns at once.
fn recording_waiter() -> (test_waiter::Installed, Rc<RefCell<Vec<Duration>>>) {
    let waits = Rc::new(RefCell::new(Vec::new()));
    let recorded = waits.clone();
    (test_waiter::install(move |delay| recorded.borrow_mut().push(delay)), waits)
}

fn resume(delay: Duration, backoff: RetryBackoff, max_attempts: u32) -> StackControl {
    StackControl::Resume { message: "continue".into(), max_attempts, delay, backoff }
}

fn retry(delay: Duration, max_attempts: u32) -> StackControl {
    StackControl::Retry { max_attempts, backoff: RetryBackoff::Fixed, delay, overlay: indexmap::IndexMap::new(), overlay_files: Default::default() }
}

fn kind(action: &TerminalControlAction) -> &'static str {
    match action {
        TerminalControlAction::Fallthrough => "fallthrough",
        TerminalControlAction::Continue => "continue",
        TerminalControlAction::Proxy(_) => "proxy",
        TerminalControlAction::Abort(_) => "abort",
        TerminalControlAction::Cancelled => "cancelled",
    }
}

/// One `failure` recovery: the control, and the session the failed attempt
/// left (`None` when it opened none).
struct Step {
    control: StackControl,
    session: Option<&'static str>,
}

/// Dispatch `steps` as the `failure` recoveries of consecutive attempts, each
/// after its own `start` and `failure`, returning each dispatch's kind and the
/// active document's state afterwards.
fn dispatch_steps(
    steps: Vec<Step>,
    profile: &dyn crate::commands::wrap::profile::WrapperProfile,
) -> (Vec<&'static str>, claudine::composition::ActiveDocumentState) {
    let fx = fixture(serde_json::json!({}));
    let emitter = RecordingEmitter::default();
    let ctx = LifecycleRuntimeContext {
        settings: &fx.settings, messaging: &fx.messaging, term: &fx.term,
        source_path: &fx.source_path, repo_root: Some(fx._dir.path()),
        launch_area: None, context: None,
    };
    let mut guard = dispatch_guard(&fx.config, &ctx, &emitter);
    let mut state = prompt_state(&fx.source_path);
    let mut active = claudine::composition::ActiveDocumentState::initial();
    let mut kinds = Vec::new();
    for step in steps {
        assert!(guard.record_event_emission(LifecycleSignal::Start));
        guard.mark_provider_launched();
        assert!(guard.record_event_emission(LifecycleSignal::Failure));
        let attempt = active.iteration().attempt().number();
        let action = dispatch_terminal_control(
            LifecycleSignal::Failure, &outcome_with(step.control), attempt, active.iteration_mut(),
            step.session, profile, Provider::Claude, &mut state, &fx.materialized, &mut guard,
            &ledger(&fx.source_path), &fx.term, false,
        );
        kinds.push(kind(&action));
    }
    (kinds, active)
}

fn secs(values: &[u64]) -> Vec<Duration> {
    values.iter().map(|value| Duration::from_secs(*value)).collect()
}

#[test]
fn an_omitted_resume_delay_never_reaches_the_waiter() {
    let (_waiter, waits) = recording_waiter();

    let (kinds, active) = dispatch_steps(
        vec![Step { control: resume(Duration::ZERO, RetryBackoff::Fixed, 1), session: Some("session-1") }],
        resume_capable_profile(),
    );

    assert_eq!(kinds, ["continue"]);
    assert_eq!(active.iteration().attempt().session_id(), Some("session-1"));
    assert!(waits.borrow().is_empty(), "{:?}", waits.borrow());
}

#[test]
fn a_fixed_resume_delay_waits_the_same_before_each_resume() {
    let (_waiter, waits) = recording_waiter();
    let step = || Step { control: resume(Duration::from_secs(2), RetryBackoff::Fixed, 3), session: Some("session-1") };

    let (kinds, _) = dispatch_steps(vec![step(), step(), step()], resume_capable_profile());

    assert_eq!(kinds, ["continue"; 3]);
    assert_eq!(*waits.borrow(), secs(&[2, 2, 2]));
}

#[test]
fn exponential_resumes_of_one_session_wait_2_4_and_8_seconds() {
    let (_waiter, waits) = recording_waiter();
    let step = || Step { control: resume(Duration::from_secs(2), RetryBackoff::Exponential, 3), session: Some("session-1") };

    let (kinds, active) = dispatch_steps(vec![step(), step(), step()], resume_capable_profile());

    assert_eq!(kinds, ["continue"; 3]);
    assert_eq!(*waits.borrow(), secs(&[2, 4, 8]));
    assert_eq!(active.iteration().attempt().resumes(), 3);
}

/// A retry opens a fresh session, so the next resume waits the base delay
/// again; the resume budget belongs to the iteration and is not refilled.
#[test]
fn a_fresh_retry_resets_the_resume_delay_index_but_not_the_resume_budget() {
    let (_waiter, waits) = recording_waiter();
    let resume_step = |session| Step { control: resume(Duration::from_secs(2), RetryBackoff::Exponential, 4), session: Some(session) };

    let (kinds, _) = dispatch_steps(
        vec![
            resume_step("session-1"),
            resume_step("session-1"),
            Step { control: retry(Duration::from_secs(5), 3), session: Some("session-1") },
            resume_step("session-2"),
            resume_step("session-2"),
        ],
        resume_capable_profile(),
    );

    // The budget of four resumes, opened at attempt 1, ends at attempt 5.
    assert_eq!(kinds, ["continue", "continue", "continue", "continue", "fallthrough"]);
    assert_eq!(*waits.borrow(), secs(&[2, 4, 5, 2]));
}

#[test]
fn exhaustion_a_missing_session_and_an_unsupported_provider_return_before_the_wait() {
    let (_waiter, waits) = recording_waiter();
    let control = || resume(Duration::from_secs(2), RetryBackoff::Fixed, 1);

    let (exhausted, _) = dispatch_steps(
        vec![Step { control: control(), session: Some("session-1") }, Step { control: control(), session: Some("session-1") }],
        resume_capable_profile(),
    );
    let (missing, _) = dispatch_steps(vec![Step { control: control(), session: None }], resume_capable_profile());
    let (unsupported, active) =
        dispatch_steps(vec![Step { control: control(), session: Some("session-1") }], &NonResumableProfile(Provider::Goose));
    let (retry_exhausted, _) = dispatch_steps(
        vec![
            Step { control: retry(Duration::from_secs(3), 1), session: None },
            Step { control: retry(Duration::from_secs(3), 1), session: None },
        ],
        resume_capable_profile(),
    );

    assert_eq!(exhausted, ["continue", "fallthrough"]);
    assert_eq!(missing, ["abort"]);
    assert_eq!(unsupported, ["abort"]);
    assert_eq!(active.iteration().attempt().number(), 1, "a refused resume spends no attempt");
    assert_eq!(retry_exhausted, ["continue", "fallthrough"]);
    assert_eq!(*waits.borrow(), secs(&[2, 3]), "only the two admitted recoveries waited");
}

/// Dispatch one `failure` `control` whose wait runs `during_wait`, and
/// report the action, the attempt it left, and the guard's terminal slot.
fn dispatch_with_wait(
    control: StackControl,
    during_wait: impl FnMut(Duration) + 'static,
) -> (&'static str, u32, Option<&'static str>, claudine::composition::DocumentEntryReason, Option<LifecycleSignal>) {
    let fx = fixture(serde_json::json!({}));
    let emitter = RecordingEmitter::default();
    let ctx = LifecycleRuntimeContext {
        settings: &fx.settings, messaging: &fx.messaging, term: &fx.term,
        source_path: &fx.source_path, repo_root: Some(fx._dir.path()),
        launch_area: None, context: None,
    };
    let mut guard = dispatch_guard(&fx.config, &ctx, &emitter);
    assert!(guard.record_event_emission(LifecycleSignal::Start));
    guard.mark_provider_launched();
    assert!(guard.record_event_emission(LifecycleSignal::Failure));
    let mut state = prompt_state(&fx.source_path);
    let mut active = claudine::composition::ActiveDocumentState::initial();
    let _waiter = test_waiter::install(during_wait);

    let action = dispatch_terminal_control(
        LifecycleSignal::Failure, &outcome_with(control), 1, active.iteration_mut(), Some("session-1"),
        resume_capable_profile(), Provider::Claude, &mut state, &fx.materialized, &mut guard,
        &ledger(&fx.source_path), &fx.term, false,
    );

    let attempt = active.iteration().attempt();
    let session = attempt.session_id().map(|_| "carried");
    (kind(&action), attempt.number(), session, state.entry, guard.terminal_signal())
}

#[test]
fn a_user_interrupt_during_a_resume_wait_cancels_before_any_attempt_state_changes() {
    let (action, attempt, session, entry, terminal) = dispatch_with_wait(
        resume(Duration::from_secs(120), RetryBackoff::Fixed, 1),
        |_| claudine::interrupt::mark_interrupted(),
    );
    claudine::interrupt::clear_for_tests();

    assert_eq!(action, "cancelled");
    assert_eq!(attempt, 1, "no new attempt");
    assert_eq!(session, None, "no session is carried into a resumed attempt");
    assert_eq!(entry, claudine::composition::DocumentEntryReason::Direct, "no resume entry");
    assert_eq!(terminal, Some(LifecycleSignal::Failure), "the guard is not reset for a next `start`");
}

#[test]
fn a_parent_token_cancellation_during_a_retry_wait_cancels_before_any_attempt_state_changes() {
    let parent = CancellationToken::default();
    let _scope = parent.child().enter();
    let canceller = parent.clone();

    let (action, attempt, _, entry, terminal) = dispatch_with_wait(retry(Duration::from_secs(30), 2), move |_| {
        canceller.cancel(CancellationCause::SiblingFailure {
            group: "pair".into(),
            leg: "other".into(),
            error: LifecycleErrorInfo::from_action_failure("agent_failure", "the other leg failed"),
        });
    });

    assert_eq!(action, "cancelled");
    assert_eq!(attempt, 1);
    assert_eq!(entry, claudine::composition::DocumentEntryReason::Direct);
    assert_eq!(terminal, Some(LifecycleSignal::Failure));
}

#[test]
fn a_cancellation_already_requested_never_reaches_the_waiter() {
    let parent = CancellationToken::default();
    let _scope = parent.child().enter();
    parent.cancel(CancellationCause::Interrupt);
    let waited = Rc::new(RefCell::new(false));
    let flag = waited.clone();

    let (action, ..) = dispatch_with_wait(resume(Duration::from_secs(2), RetryBackoff::Fixed, 1), move |_| {
        *flag.borrow_mut() = true;
    });

    assert_eq!(action, "cancelled");
    assert!(!*waited.borrow(), "the entry check returns before the wait");
}

/// Drive a `failure` through recovery with `frontmatter`'s stacks, cancelling
/// the run from inside the wait, then settle it as the loop does. Returns the
/// signals whose `stderr` fired, in order.
fn cancel_during_recovery_wait(frontmatter: serde_json::Value, cancel: impl FnMut(Duration) + 'static) -> Vec<LifecycleSignal> {
    let fx = fixture(frontmatter);
    let emitter = RecordingEmitter::default();
    let ctx = LifecycleRuntimeContext {
        settings: &fx.settings, messaging: &fx.messaging, term: &fx.term,
        source_path: &fx.source_path, repo_root: Some(fx._dir.path()),
        launch_area: Some(fx._dir.path()), context: None,
    };
    let mut guard = LifecycleRunGuard::new(&fx.config, &ctx, &emitter);
    let eng = engine(fx._dir.path());
    let mut state = prompt_state(&fx.source_path);
    let mut active = claudine::composition::ActiveDocumentState::initial();
    run_lifecycle_event(&mut guard, LifecycleSignal::Start, &fx.materialized,
        &fx.source_path, Some(fx._dir.path()), &fx.term, &eng, None, loop_start_now());
    guard.mark_provider_launched();
    let event_err = LifecycleErrorInfo::from_action_failure("agent_failure", "overloaded");
    let _waiter = test_waiter::install(cancel);

    let recovery = drive_terminal_recovery(&mut guard, LifecycleSignal::Failure, Some(&event_err),
        &fx.materialized, Some(fx._dir.path()), &fx.term, &eng, loop_start_now(), 1,
        active.iteration_mut(), Some("session-1"), resume_capable_profile(), Provider::Claude,
        &mut state, &ledger(&fx.source_path), false).unwrap();
    assert!(matches!(recovery, TerminalRecovery::Cancelled));
    run_cancelled_recovery_cleanup(&mut guard, &fx.materialized, &fx.source_path,
        Some(fx._dir.path()), &fx.term, &eng, loop_start_now());

    assert_eq!(active.iteration().attempt().number(), 1, "no new attempt");
    emitter.events().into_iter().filter_map(|event| match event {
        Emitted::Stderr(signal, _) => Some(signal), _ => None,
    }).collect()
}

#[test]
fn a_wait_cancelled_after_failure_runs_cancelled_then_one_finalize_and_no_start() {
    let parent = CancellationToken::default();
    let _scope = parent.child().enter();
    let canceller = parent.clone();

    let signals = cancel_during_recovery_wait(
        serde_json::json!({
            "start": {"stderr": "start"},
            "failure": [{"stderr": "failure"}, {"resume": {"message": "continue", "delay": "2 min"}}],
            "cancelled": {"stderr": "cancelled"},
            "finalize": {"stderr": "finalize"}
        }),
        move |_| canceller.cancel(CancellationCause::Interrupt),
    );

    assert_eq!(signals, [LifecycleSignal::Start, LifecycleSignal::Failure,
        LifecycleSignal::Cancelled, LifecycleSignal::Finalize]);
}

#[test]
fn a_wait_entered_from_finalize_and_cancelled_runs_cancelled_once_and_no_second_finalize() {
    let signals = cancel_during_recovery_wait(
        serde_json::json!({
            "start": {"stderr": "start"},
            "failure": {"stderr": "failure"},
            "cancelled": {"stderr": "cancelled"},
            "finalize": [{"stderr": "finalize"}, {"resume": {"message": "continue", "delay": "2s"}}]
        }),
        |_| claudine::interrupt::mark_interrupted(),
    );
    claudine::interrupt::clear_for_tests();

    assert_eq!(signals, [LifecycleSignal::Start, LifecycleSignal::Failure,
        LifecycleSignal::Finalize, LifecycleSignal::Cancelled]);
}
