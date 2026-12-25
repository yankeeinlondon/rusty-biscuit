//! F2/L1: `retry` and `resume` pacing through Claudine's lifecycle
//! preparation and event evaluation.
//!
//! Both verbs share one positive-duration validator, so its shapes are walked
//! once on `resume` and each verb keeps a control and one invalid wiring
//! case. Every invalid shape is a located error that returns no recovery: a
//! literal is refused while the document is prepared, a computed delay when
//! the handler evaluates it.

use std::time::Duration;

use darkmatter::user_events::catalog::EventOccurrence;

use super::*;
use crate::composition::CompositionError;

/// A `failure` stack holding one long-form `verb` with `params`.
fn stack(verb: &str, params: Value) -> Value {
    json!({ "failure": [{ verb: params }] })
}

fn resume(extra: Value) -> Value {
    let mut params = json!({ "message": "continue" });
    params.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
    stack("resume", params)
}

/// Run the `failure` stack of `config` against `state` as `router.md`.
fn run_failure(config: &Value, state: Value) -> LifecycleEventOutcome {
    let config = parse_lifecycle_config(config, Path::new("router.md")).expect("config parses");
    let fm = map(state);
    let (_dir, engine) = temp_engine();
    let shell = MockShell::new(0);
    let recorder = Recorder::default();
    let harness = Harness::default();
    let context = ctx(LifecycleSignal::Failure, &fm, None, &engine, &shell, &recorder, &harness, Path::new("router.md"));
    context.execute_event(&config)
}

/// The occurrence a preparation refusal publishes.
fn refused(config: &Value) -> (CompositionError, EventOccurrence) {
    let error = parse_lifecycle_config(config, Path::new("router.md")).expect_err("the delay is refused");
    let occurrence = error.user_event_occurrence().unwrap_or_else(|| panic!("{error} has no occurrence"));
    (error, occurrence)
}

/// The occurrence a handler-time refusal publishes; the stack returns no
/// recovery, so no attempt or control budget can be spent on it.
fn evaluation_refused(config: &Value, state: Value) -> EventOccurrence {
    let outcome = run_failure(config, state);
    assert_eq!(outcome.control, None, "a refused delay returns no recovery: {outcome:?}");
    let info = outcome.evaluation_error.unwrap_or_else(|| panic!("no evaluation error for {config}"));
    info.event.occurrence().cloned().unwrap_or_else(|| panic!("{} has no occurrence", info.msg))
}

fn resume_control(outcome: &LifecycleEventOutcome) -> (Duration, RetryBackoff) {
    match &outcome.control {
        Some(StackControl::Resume { delay, backoff, .. }) => (*delay, *backoff),
        other => panic!("expected a resume, got {other:?}"),
    }
}

fn retry_control(outcome: &LifecycleEventOutcome) -> (Duration, RetryBackoff) {
    match &outcome.control {
        Some(StackControl::Retry { delay, backoff, .. }) => (*delay, *backoff),
        other => panic!("expected a retry, got {other:?}"),
    }
}

fn code_and_detail(occurrence: &EventOccurrence) -> (&str, &Value) {
    (occurrence.facts().classification.as_str(), occurrence.facts().detail())
}

#[test]
fn an_omitted_delay_resumes_and_retries_at_once_with_fixed_backoff() {
    assert_eq!(resume_control(&run_failure(&resume(json!({})), json!({}))), (Duration::ZERO, RetryBackoff::Fixed));
    assert_eq!(
        retry_control(&run_failure(&stack("retry", json!({"max_attempts": 1})), json!({}))),
        (Duration::ZERO, RetryBackoff::Fixed)
    );
    // The short forms carry no pacing.
    let short = json!({ "failure": [{ "resume": "continue" }] });
    assert_eq!(resume_control(&run_failure(&short, json!({}))), (Duration::ZERO, RetryBackoff::Fixed));
}

#[test]
fn valid_literal_delays_and_both_backoffs_reach_the_resume() {
    let cases = [
        ("2s", "exponential", Duration::from_secs(2), RetryBackoff::Exponential),
        ("0.5s", "fixed", Duration::from_millis(500), RetryBackoff::Fixed),
        ("5 min", "fixed", Duration::from_secs(300), RetryBackoff::Fixed),
        ("1 hour", "exponential", Duration::from_secs(3600), RetryBackoff::Exponential),
    ];
    for (delay, backoff, expected_delay, expected_backoff) in cases {
        let outcome = run_failure(&resume(json!({"delay": delay, "backoff": backoff})), json!({}));
        assert_eq!(resume_control(&outcome), (expected_delay, expected_backoff), "{delay} {backoff}");
    }
}

#[test]
fn the_retry_control_and_its_invalid_wiring_case_share_the_validator() {
    let outcome = run_failure(&stack("retry", json!({"delay": "2s", "backoff": "exponential"})), json!({}));
    assert_eq!(retry_control(&outcome), (Duration::from_secs(2), RetryBackoff::Exponential));

    let (error, occurrence) = refused(&stack("retry", json!({"delay": "2 mins"})));
    assert!(matches!(error, CompositionError::LifecycleInvalidDuration { .. }), "{error:?}");
    let (code, detail) = code_and_detail(&occurrence);
    assert_eq!(code, "lifecycle/invalid-value/duration");
    assert_eq!(detail["property"], "failure[0].retry.delay");
    assert_eq!(detail["event"], "failure");
}

/// One row per shape the positive-duration rule refuses, walked once on
/// `resume`: the reason, and for a grammar refusal its rule and unit.
#[test]
fn every_refused_literal_delay_is_located_at_its_operand() {
    let overflow = format!("{}h", "9".repeat(30));
    let infinite = format!("{}s", "9".repeat(400));
    let cases: [(&str, &str, Option<&str>, Option<&str>); 9] = [
        ("2 mins", "malformed", Some("unknown_unit"), Some("mins")),
        ("", "malformed", Some("empty"), None),
        ("-2s", "malformed", Some("no_number"), None),
        ("2", "malformed", Some("missing_unit"), None),
        ("1.2.3s", "malformed", Some("invalid_number"), None),
        ("0s", "non_positive", None, None),
        ("0.0000000001s", "out_of_range", None, None),
        (&overflow, "out_of_range", None, None),
        (&infinite, "out_of_range", None, None),
    ];
    for (delay, reason, fault, unit) in cases {
        let (error, occurrence) = refused(&resume(json!({"delay": delay})));
        let CompositionError::LifecycleInvalidDuration { property, event, .. } = &error else {
            panic!("{delay:?}: {error:?}");
        };
        assert_eq!((property.as_str(), event.as_str()), ("failure[0].resume.delay", "failure"), "{delay:?}");
        let (code, detail) = code_and_detail(&occurrence);
        assert_eq!(code, "lifecycle/invalid-value/duration", "{delay:?}");
        assert_eq!(detail["reason"], reason, "{delay:?}");
        assert_eq!(detail["property"], "failure[0].resume.delay", "{delay:?}");
        assert_eq!(detail["event"], "failure", "{delay:?}");
        assert_eq!(detail.get("duration_fault").and_then(Value::as_str), fault, "{delay:?}");
        assert_eq!(detail.get("unit").and_then(Value::as_str), unit, "{delay:?}");
        let event = occurrence.finished();
        assert_eq!(event.title(), "Invalid Delay: failure[0].resume.delay", "{delay:?}");
        assert!(!event.message().contains("could not be prepared"), "{delay:?}: {}", event.message());
    }
}

#[test]
fn a_literal_delay_in_an_untaken_branch_is_still_refused_when_prepared() {
    let config = json!({ "failure": [{ "when": "false", "then": [{ "resume": { "message": "continue", "delay": "2 mins" } }] }] });
    let (error, occurrence) = refused(&config);
    assert!(matches!(error, CompositionError::LifecycleInvalidDuration { .. }), "{error:?}");
    assert_eq!(code_and_detail(&occurrence).1["property"], "failure[0].then[0].resume.delay");
}

#[test]
fn a_delay_of_the_wrong_type_is_refused_before_it_can_become_text() {
    for (value, actual) in [(json!(5), "number"), (json!(2.5), "number"), (json!(true), "boolean")] {
        let (error, occurrence) = refused(&resume(json!({"delay": value})));
        assert!(matches!(error, CompositionError::LifecycleInvalidArgs { .. }), "{value}: {error:?}");
        let (code, detail) = code_and_detail(&occurrence);
        assert_eq!(code, "expression/arguments/invalid-value", "{value}");
        assert_eq!((detail["rule"].as_str(), detail["actual_type"].as_str()), (Some("delay_type"), Some(actual)), "{value}");
        assert_eq!(detail["action"], "resume", "{value}");
    }
    // `null` and a list are not parameter values at all.
    for value in [Value::Null, json!(["2s"])] {
        let (error, occurrence) = refused(&resume(json!({"delay": value})));
        assert!(matches!(error, CompositionError::LifecycleActionInvalidLongForm { .. }), "{value}: {error:?}");
        assert_eq!(code_and_detail(&occurrence).0, "lifecycle/invalid-type", "{value}");
    }
}

#[test]
fn a_constant_interpolation_is_judged_like_the_literal_it_is() {
    let (error, _) = refused(&resume(json!({"delay": "{{ '2 mins' }}"})));
    assert!(matches!(error, CompositionError::LifecycleInvalidDuration { .. }), "{error:?}");
    let (error, _) = refused(&resume(json!({"delay": "{{ 5 }}"})));
    assert!(matches!(error, CompositionError::LifecycleInvalidArgs { .. }), "{error:?}");
}

#[test]
fn backoff_is_a_literal_enum_on_both_verbs() {
    for verb in ["resume", "retry"] {
        for (value, written) in [
            (json!("linear"), "linear"),
            (json!(""), ""),
            (json!("{{ mode }}"), "{{ mode }}"),
            // A constant interpolation is judged like its literal, as `delay` is.
            (json!("{{ 'linear' }}"), "linear"),
            (json!(5), "5"),
            (json!(true), "true"),
        ] {
            let mut params = json!({"backoff": value});
            if verb == "resume" { params["message"] = json!("continue"); }
            let (error, occurrence) = refused(&stack(verb, params));
            assert!(matches!(error, CompositionError::LifecycleInvalidArgs { .. }), "{verb} {value}: {error:?}");
            let (code, detail) = code_and_detail(&occurrence);
            assert_eq!(code, "expression/arguments/invalid-value", "{verb} {value}");
            assert_eq!((detail["rule"].as_str(), detail["value"].as_str()), (Some("retry_backoff"), Some(written)), "{verb} {value}");
            assert!(occurrence.finished().message().contains(&format!("`{verb}.backoff`")), "{}", occurrence.finished().message());
        }
        let mut params = json!({"backoff": "{{ 'exponential' }}"});
        if verb == "resume" { params["message"] = json!("continue"); }
        let outcome = run_failure(&stack(verb, params), json!({}));
        let backoff = if verb == "resume" { resume_control(&outcome).1 } else { retry_control(&outcome).1 };
        assert_eq!(backoff, RetryBackoff::Exponential, "{verb}");
        let mut params = json!({"backoff": null});
        if verb == "resume" { params["message"] = json!("continue"); }
        let (error, _) = refused(&stack(verb, params));
        assert!(matches!(error, CompositionError::LifecycleActionInvalidLongForm { .. }), "{verb}: {error:?}");
    }
}

#[test]
fn a_completed_schema_value_cannot_hide_the_authored_delay_type() {
    // A completing schema may already have turned `delay: 5` into text; the
    // authored value still decides the refusal.
    let completed = resume(json!({"delay": "5"}));
    let authored = resume(json!({"delay": 5}));
    let error = crate::composition::lifecycle::parse_lifecycle_config_with_orders(
        &completed,
        Path::new("router.md"),
        None,
        Some(&authored),
    )
    .expect_err("the authored number is refused");
    assert!(matches!(error, CompositionError::LifecycleInvalidArgs { .. }), "{error:?}");
}

#[test]
fn a_computed_delay_is_validated_with_its_real_type_when_the_handler_runs() {
    let computed = resume(json!({"delay": "{{ wait }}", "backoff": "exponential"}));
    let outcome = run_failure(&computed, json!({"wait": "3s"}));
    assert_eq!(resume_control(&outcome), (Duration::from_secs(3), RetryBackoff::Exponential));
    let mixed = resume(json!({"delay": "{{ n }} min"}));
    assert_eq!(resume_control(&run_failure(&mixed, json!({"n": 2}))).0, Duration::from_secs(120));

    let occurrence = evaluation_refused(&computed, json!({"wait": "2 mins"}));
    let (code, detail) = code_and_detail(&occurrence);
    assert_eq!(code, "lifecycle/invalid-value/duration");
    assert_eq!((detail["reason"].as_str(), detail["duration_fault"].as_str()), (Some("malformed"), Some("unknown_unit")));
    assert_eq!((detail["property"].as_str(), detail["event"].as_str()), (Some("failure[0].resume.delay"), Some("failure")));
    assert_eq!(code_and_detail(&evaluation_refused(&computed, json!({"wait": "0s"}))).1["reason"], "non_positive");

    for (wait, value) in [(Value::Null, "null"), (json!(5), "5"), (json!(["2s"]), "[\"2s\"]")] {
        let occurrence = evaluation_refused(&computed, json!({"wait": wait}));
        let (code, detail) = code_and_detail(&occurrence);
        assert_eq!(code, "lifecycle/invalid-value", "{wait}");
        assert_eq!((detail["value_rule"].as_str(), detail["value"].as_str()), (Some("not_a_string"), Some(value)), "{wait}");
    }
}

#[test]
fn no_error_cannot_hide_a_refused_computed_delay() {
    let guarded = resume(json!({"delay": "{{ wait }}", "no_error": true}));
    let occurrence = evaluation_refused(&guarded, json!({"wait": "soon"}));
    assert_eq!(code_and_detail(&occurrence).0, "lifecycle/invalid-value/duration");
    let retried = stack("retry", json!({"delay": "{{ wait }}"}));
    assert_eq!(code_and_detail(&evaluation_refused(&retried, json!({"wait": "soon"}))).1["property"], "failure[0].retry.delay");
}
