//! Control admission: the retry/resume budget is fixed on first firing, and
//! a validated delay is paced by its backoff.

use super::*;

fn retry(max_attempts: u32) -> StackControl {
    StackControl::Retry {
        max_attempts,
        backoff: RetryBackoff::Exponential,
        delay: Duration::from_secs(2),
        overlay: Default::default(),
        overlay_files: Default::default(),
    }
}

fn resume(max_attempts: u32, delay: Duration, backoff: RetryBackoff) -> StackControl {
    StackControl::Resume { message: "go on".to_string(), max_attempts, delay, backoff }
}

#[test]
fn a_retry_is_admitted_until_its_first_firing_budget_is_spent() {
    let control = retry(2);
    let budget = control_budget_for(1, 2);

    assert_eq!(
        decide_control(&control, 1, 0, 0, false, true),
        ControlDispatch::Retry { delay: Duration::from_secs(2), reenter_preflight: false }
    );
    assert_eq!(
        decide_control(&control, 2, budget, 0, false, true),
        ControlDispatch::Retry { delay: Duration::from_secs(4), reenter_preflight: false }
    );
    assert_eq!(decide_control(&control, 3, budget, 0, false, true), ControlDispatch::Exhausted);
}

#[test]
fn a_resume_needs_both_budget_and_a_session() {
    let control = resume(1, Duration::ZERO, RetryBackoff::Fixed);

    assert_eq!(decide_control(&control, 1, 0, 0, false, true), ControlDispatch::ResumeWithoutSession);
    assert_eq!(
        decide_control(&control, 1, 0, 0, true, true),
        ControlDispatch::Resume { message: "go on".to_string(), delay: Duration::ZERO }
    );
    assert_eq!(decide_control(&control, 2, 2, 0, true, true), ControlDispatch::Exhausted);
}

#[test]
fn an_exponential_resume_doubles_per_completed_resume_of_the_session() {
    let control = resume(3, Duration::from_secs(2), RetryBackoff::Exponential);
    let budget = control_budget_for(1, 3);
    let delays: Vec<_> = (0..3)
        .map(|resumes| decide_control(&control, 1 + resumes, budget, resumes, true, true))
        .collect();
    assert_eq!(
        delays,
        [2, 4, 8].map(|secs| ControlDispatch::Resume { message: "go on".to_string(), delay: Duration::from_secs(secs) })
    );
    assert_eq!(decide_control(&control, 4, budget, 3, true, true), ControlDispatch::Exhausted);
}

#[test]
fn a_fixed_resume_waits_the_same_delay_whatever_the_resume_count() {
    let control = resume(5, Duration::from_millis(500), RetryBackoff::Fixed);
    for resumes in [0, 1, 4] {
        assert_eq!(
            decide_control(&control, 1, 0, resumes, true, true),
            ControlDispatch::Resume { message: "go on".to_string(), delay: Duration::from_millis(500) },
            "{resumes}"
        );
    }
}

#[test]
fn the_resume_count_never_changes_the_attempt_budget() {
    let control = resume(1, Duration::from_secs(2), RetryBackoff::Exponential);
    let budget = control_budget_for(3, 1);
    assert!(matches!(decide_control(&control, 3, budget, 40, true, true), ControlDispatch::Resume { .. }));
    assert_eq!(decide_control(&control, 4, budget, 0, true, true), ControlDispatch::Exhausted);
}

#[test]
fn a_saturating_exponential_resume_delay_holds_at_the_maximum() {
    let control = resume(64, Duration::from_secs(3600), RetryBackoff::Exponential);
    assert_eq!(
        decide_control(&control, 1, 0, 63, true, true),
        ControlDispatch::Resume { message: "go on".to_string(), delay: Duration::MAX }
    );
}
