use super::*;
use crate::composition::lifecycle::actions::RetryBackoff;
use crate::composition::LifecycleErrorInfo;
use std::time::Duration;

fn raised(message: &str) -> LifecycleEventOutcome {
    LifecycleEventOutcome {
        evaluation_error: Some(LifecycleErrorInfo::from_action_failure(
            "evaluation",
            message,
        )),
        ..LifecycleEventOutcome::default()
    }
}

#[test]
fn catch_protocol_origin_matrix_owns_eligibility() {
    let action_error = LifecycleEventOutcome {
        action_error: Some(LifecycleErrorInfo::from_action_failure("stdout", "closed")),
        ..LifecycleEventOutcome::default()
    };
    let cases = [
        (
            "initialize clean",
            LifecycleSignal::Initialize,
            LifecycleCatchState::default(),
            LifecycleEventOutcome::default(),
            None,
        ),
        (
            "initialize evaluation",
            LifecycleSignal::Initialize,
            LifecycleCatchState::default(),
            raised("initialize"),
            Some(LifecycleSignal::Failure),
        ),
        (
            "start action error",
            LifecycleSignal::Start,
            LifecycleCatchState::default(),
            action_error,
            Some(LifecycleSignal::Failure),
        ),
        (
            "initialize explicit error",
            LifecycleSignal::Initialize,
            LifecycleCatchState::default(),
            LifecycleEventOutcome {
                control: Some(StackControl::Error {
                    reason: Some("refused".to_string()),
                }),
                ..LifecycleEventOutcome::default()
            },
            Some(LifecycleSignal::Failure),
        ),
        (
            "failure evaluation",
            LifecycleSignal::Failure,
            LifecycleCatchState {
                terminal_slot: Some(LifecycleSignal::Failure),
                finalize_emitted: false,
            },
            raised("failure"),
            Some(LifecycleSignal::Finalize),
        ),
        (
            "success evaluation",
            LifecycleSignal::Success,
            LifecycleCatchState {
                terminal_slot: Some(LifecycleSignal::Success),
                finalize_emitted: false,
            },
            raised("success"),
            Some(LifecycleSignal::Finalize),
        ),
        (
            "post-finalize loop evaluation",
            LifecycleSignal::Loop,
            LifecycleCatchState {
                terminal_slot: Some(LifecycleSignal::Success),
                finalize_emitted: true,
            },
            raised("loop"),
            None,
        ),
    ];

    for (name, origin, state, outcome, expected) in cases {
        let protocol = LifecycleCatchProtocol::new(origin, state, None, outcome);
        assert_eq!(
            protocol.next_step().map(|step| step.signal),
            expected,
            "catch eligibility changed for {name}"
        );
    }
}

#[test]
fn catch_protocol_origin_matrix_owns_precedence() {
    let mut initialize = LifecycleCatchProtocol::new(
        LifecycleSignal::Initialize,
        LifecycleCatchState::default(),
        None,
        raised("initialize"),
    );
    assert!(initialize.record(LifecycleSignal::Failure, raised("failure")));
    assert!(initialize.record(LifecycleSignal::Finalize, LifecycleEventOutcome::default()));

    let mut start = LifecycleCatchProtocol::new(
        LifecycleSignal::Start,
        LifecycleCatchState::default(),
        None,
        raised("start"),
    );
    assert!(start.record(LifecycleSignal::Failure, LifecycleEventOutcome::default()));
    assert!(start.record(LifecycleSignal::Finalize, raised("finalize")));

    let mut failure = LifecycleCatchProtocol::new(
        LifecycleSignal::Failure,
        LifecycleCatchState {
            terminal_slot: Some(LifecycleSignal::Failure),
            finalize_emitted: false,
        },
        None,
        raised("failure"),
    );
    assert!(failure.record(LifecycleSignal::Finalize, LifecycleEventOutcome::default()));

    let mut success = LifecycleCatchProtocol::new(
        LifecycleSignal::Success,
        LifecycleCatchState {
            terminal_slot: Some(LifecycleSignal::Success),
            finalize_emitted: false,
        },
        None,
        raised("success"),
    );
    assert!(success.record(LifecycleSignal::Finalize, raised("finalize")));

    let loop_gate = LifecycleCatchProtocol::new(
        LifecycleSignal::Loop,
        LifecycleCatchState {
            terminal_slot: Some(LifecycleSignal::Success),
            finalize_emitted: true,
        },
        None,
        raised("loop"),
    );

    let cases = [
        (initialize, LifecycleSignal::Failure),
        (start, LifecycleSignal::Finalize),
        (failure, LifecycleSignal::Failure),
        (success, LifecycleSignal::Finalize),
        (loop_gate, LifecycleSignal::Loop),
    ];
    for (protocol, expected) in cases {
        let result = protocol.finish().expect("protocol complete");
        assert_eq!(result.evaluation_error_signal, Some(expected));
        assert_eq!(result.control, None);
    }
}

#[test]
fn catch_protocol_owns_blocked_failure_finalize_order_and_error_threading() {
    let blocked = raised("blocked");
    let mut protocol = LifecycleCatchProtocol::new(
        LifecycleSignal::Blocked,
        LifecycleCatchState {
            terminal_slot: Some(LifecycleSignal::Blocked),
            finalize_emitted: false,
        },
        Some(LifecycleErrorInfo::from_action_failure("preflight", "original")),
        blocked,
    );
    let failure = protocol.next_step().expect("failure requested");
    assert_eq!(failure.signal, LifecycleSignal::Failure);
    assert_eq!(
        failure.execution,
        LifecycleCatchExecution::RedesignateBlockedAsFailure
    );
    assert_eq!(failure.error.as_ref().map(|error| error.msg.as_str()), Some("blocked"));

    assert!(protocol.record(LifecycleSignal::Failure, raised("failure")));
    let finalize = protocol.next_step().expect("finalize requested");
    assert_eq!(finalize.signal, LifecycleSignal::Finalize);
    assert_eq!(finalize.execution, LifecycleCatchExecution::Record);
    assert_eq!(
        finalize.error.as_ref().map(|error| error.msg.as_str()),
        Some("failure")
    );

    assert!(protocol.record(LifecycleSignal::Finalize, raised("finalize")));
    let result = protocol.finish().expect("protocol complete");
    assert_eq!(result.evaluation_error_signal, Some(LifecycleSignal::Finalize));
    assert_eq!(
        result.evaluation_error.as_ref().map(|error| error.msg.as_str()),
        Some("finalize")
    );
    assert_eq!(
        result.setup_error.as_ref().map(|error| error.msg.as_str()),
        Some("blocked")
    );
    assert_eq!(result.control, None);
}

#[test]
fn catch_protocol_returns_the_setup_error_that_selected_failure() {
    let mut protocol = LifecycleCatchProtocol::new(
        LifecycleSignal::Initialize,
        LifecycleCatchState::default(),
        None,
        LifecycleEventOutcome {
            control: Some(StackControl::Error {
                reason: Some("refused".to_string()),
            }),
            ..LifecycleEventOutcome::default()
        },
    );
    assert!(protocol.record(
        LifecycleSignal::Failure,
        LifecycleEventOutcome::default(),
    ));
    assert!(protocol.record(
        LifecycleSignal::Finalize,
        LifecycleEventOutcome::default(),
    ));
    let result = protocol.finish().expect("protocol complete");
    assert_eq!(
        result.setup_error.as_ref().map(|error| error.msg.as_str()),
        Some("refused")
    );
    assert!(matches!(result.control, Some(StackControl::Error { .. })));
}

#[test]
fn catch_protocol_finalizes_clean_blocked_without_failure() {
    let control = StackControl::Stop;
    let mut protocol = LifecycleCatchProtocol::new(
        LifecycleSignal::Blocked,
        LifecycleCatchState {
            terminal_slot: Some(LifecycleSignal::Blocked),
            finalize_emitted: false,
        },
        Some(LifecycleErrorInfo::from_action_failure("preflight", "original")),
        LifecycleEventOutcome {
            control: Some(control.clone()),
            ..LifecycleEventOutcome::default()
        },
    );
    assert_eq!(
        protocol.next_step().map(|step| step.signal),
        Some(LifecycleSignal::Finalize)
    );
    assert!(protocol.record(LifecycleSignal::Finalize, LifecycleEventOutcome::default()));
    let result = protocol.finish().expect("protocol complete");
    assert_eq!(result.evaluation_error_signal, None);
    assert_eq!(result.setup_error, None);
    assert_eq!(result.control, Some(control));
}

fn transition(
    event: LifecycleSignal,
    outcome: &LifecycleEventOutcome,
    has_prior_error: bool,
    finalize_emitted: bool,
) -> LifecycleTransitionDecision {
    decide_lifecycle_transition(&LifecycleTransitionInput {
        event,
        terminal_slot: matches!(
            event,
            LifecycleSignal::Success | LifecycleSignal::Blocked | LifecycleSignal::Failure
        )
        .then_some(event),
        provider_launched: false,
        has_prior_error,
        outcome,
        has_session: false,
        attempt: 1,
        control_budget: 0,
        resumes: 0,
        proxy_hops_used: 0,
        proxy_target_seen: false,
        finalize_emitted,
    })
}

#[test]
fn transition_error_matrix_covers_every_lifecycle_event() {
    let clean = LifecycleEventOutcome::default();
    let action = LifecycleEventOutcome {
        action_error: Some(LifecycleErrorInfo::from_action_failure("shell", "failed")),
        ..LifecycleEventOutcome::default()
    };
    let evaluation = raised("evaluation");
    let explicit = LifecycleEventOutcome {
        control: Some(StackControl::Error {
            reason: Some("failed".to_string()),
        }),
        ..LifecycleEventOutcome::default()
    };

    struct Case {
        event: LifecycleSignal,
        outcome: &'static str,
        prior: bool,
        finalized: bool,
        expected: LifecycleTransitionDecision,
    }

    let cases = [
        Case {
            event: LifecycleSignal::Initialize,
            outcome: "clean",
            prior: false,
            finalized: false,
            expected: LifecycleTransitionDecision::Continue,
        },
        Case {
            event: LifecycleSignal::Start,
            outcome: "action",
            prior: false,
            finalized: false,
            expected: LifecycleTransitionDecision::CatchFailure {
                error: LifecycleTransitionError::Action,
            },
        },
        Case {
            event: LifecycleSignal::Success,
            outcome: "clean",
            prior: false,
            finalized: false,
            expected: LifecycleTransitionDecision::Finalize { error: None },
        },
        Case {
            event: LifecycleSignal::Blocked,
            outcome: "clean",
            prior: true,
            finalized: true,
            expected: LifecycleTransitionDecision::TerminalFailure {
                error: LifecycleTransitionError::Prior,
            },
        },
        Case {
            event: LifecycleSignal::Failure,
            outcome: "clean",
            prior: true,
            finalized: false,
            expected: LifecycleTransitionDecision::Finalize {
                error: Some(LifecycleTransitionError::Prior),
            },
        },
        Case {
            event: LifecycleSignal::Finalize,
            outcome: "clean",
            prior: false,
            finalized: true,
            expected: LifecycleTransitionDecision::TerminalSuccess,
        },
        Case {
            event: LifecycleSignal::Loop,
            outcome: "clean",
            prior: false,
            finalized: true,
            expected: LifecycleTransitionDecision::Continue,
        },
        Case {
            event: LifecycleSignal::Initialize,
            outcome: "evaluation",
            prior: true,
            finalized: false,
            expected: LifecycleTransitionDecision::CatchFailure {
                error: LifecycleTransitionError::Evaluation,
            },
        },
        Case {
            event: LifecycleSignal::Initialize,
            outcome: "explicit",
            prior: false,
            finalized: false,
            expected: LifecycleTransitionDecision::CatchFailure {
                error: LifecycleTransitionError::ExplicitControl,
            },
        },
        Case {
            event: LifecycleSignal::Success,
            outcome: "evaluation",
            prior: false,
            finalized: false,
            expected: LifecycleTransitionDecision::Finalize {
                error: Some(LifecycleTransitionError::Evaluation),
            },
        },
        Case {
            event: LifecycleSignal::Finalize,
            outcome: "evaluation",
            prior: true,
            finalized: true,
            expected: LifecycleTransitionDecision::Abort(
                LifecycleTransitionAbort::EvaluationAfterFinalize,
            ),
        },
    ];

    for case in cases {
        let outcome = match case.outcome {
            "clean" => &clean,
            "action" => &action,
            "evaluation" => &evaluation,
            "explicit" => &explicit,
            _ => unreachable!(),
        };
        assert_eq!(
            transition(case.event, outcome, case.prior, case.finalized),
            case.expected,
            "transition changed for {:?}/{}",
            case.event,
            case.outcome,
        );
    }
}

/// [`LifecycleCatchProtocol`] and [`decide_lifecycle_transition`] must never
/// disagree about which origins enter the failure catch: both read the single
/// `setup_catch_error` predicate. A second eligibility rule regrown in either
/// place surfaces here as a mismatch rather than as adapters that compensate
/// with their own branches.
#[test]
fn catch_protocol_and_transition_agree_on_setup_catch_eligibility() {
    let outcomes = [
        ("clean", LifecycleEventOutcome::default()),
        ("evaluation", raised("evaluation")),
        (
            "action",
            LifecycleEventOutcome {
                action_error: Some(LifecycleErrorInfo::from_action_failure("shell", "failed")),
                ..LifecycleEventOutcome::default()
            },
        ),
        (
            "explicit",
            LifecycleEventOutcome {
                control: Some(StackControl::Error {
                    reason: Some("refused".to_string()),
                }),
                ..LifecycleEventOutcome::default()
            },
        ),
    ];

    for origin in LifecycleSignal::ALL {
        for (name, outcome) in &outcomes {
            let decided = matches!(
                transition(origin, outcome, false, false),
                LifecycleTransitionDecision::CatchFailure { .. }
            );
            let mut protocol = LifecycleCatchProtocol::new(
                origin,
                LifecycleCatchState::default(),
                None,
                outcome.clone(),
            );
            let requested =
                protocol.next_step().map(|step| step.signal) == Some(LifecycleSignal::Failure);
            assert_eq!(
                decided, requested,
                "{origin:?}/{name}: decide_lifecycle_transition and LifecycleCatchProtocol \
                 disagree on setup-catch eligibility"
            );
            if !requested {
                continue;
            }
            // Every catch the protocol selects must also report the setup error
            // that selected it: that is the value the composition, loop-engine,
            // and harness adapters branch on instead of re-deriving eligibility.
            assert!(protocol.record(LifecycleSignal::Failure, LifecycleEventOutcome::default()));
            assert!(protocol.record(LifecycleSignal::Finalize, LifecycleEventOutcome::default()));
            let result = protocol.finish().expect("protocol complete");
            assert!(
                result.setup_error.is_some(),
                "{origin:?}/{name}: catch selected without a reported setup error"
            );
        }
    }
}

#[test]
fn transition_control_matrix_covers_preflight_and_harness_controls() {
    let cases = [
        (
            "retry before launch",
            StackControl::Retry {
                max_attempts: 1,
                backoff: RetryBackoff::Fixed,
                delay: std::time::Duration::ZERO,
                overlay: indexmap::IndexMap::new(), overlay_files: Default::default(),
            },
            false,
            false,
            1,
            0,
            0,
            false,
            LifecycleTransitionDecision::Reenter(ControlDispatch::Retry {
                delay: Duration::ZERO,
                reenter_preflight: true,
            }),
        ),
        (
            "retry exhausted",
            StackControl::Retry {
                max_attempts: 1,
                backoff: RetryBackoff::Fixed,
                delay: std::time::Duration::ZERO,
                overlay: indexmap::IndexMap::new(), overlay_files: Default::default(),
            },
            true,
            false,
            2,
            2,
            0,
            false,
            LifecycleTransitionDecision::Finalize { error: None },
        ),
        (
            "resume with session",
            StackControl::Resume {
                message: "continue".to_string(),
                max_attempts: 1, delay: std::time::Duration::ZERO, backoff: darkmatter::lifecycle::actions::RetryBackoff::Fixed,
            },
            true,
            true,
            1,
            0,
            0,
            false,
            LifecycleTransitionDecision::Reenter(ControlDispatch::Resume {
                message: "continue".to_string(), delay: std::time::Duration::ZERO,
            }),
        ),
        (
            "resume without session",
            StackControl::Resume {
                message: "continue".to_string(),
                max_attempts: 1, delay: std::time::Duration::ZERO, backoff: darkmatter::lifecycle::actions::RetryBackoff::Fixed,
            },
            true,
            false,
            1,
            0,
            0,
            false,
            LifecycleTransitionDecision::Abort(
                LifecycleTransitionAbort::ResumeWithoutSession,
            ),
        ),
        (
            "proxy handoff",
            StackControl::Proxy {
                target: "next.md".to_string(),
                target_file: None,
                overlay: indexmap::IndexMap::new(),
                overlay_files: Default::default(),
                location: crate::composition::ActionLocation::new(
                    LifecycleSignal::Failure,
                    crate::composition::LifecyclePath::root("failure").index(0).field("proxy"),
                ),
            },
            true,
            false,
            1,
            0,
            1,
            false,
            LifecycleTransitionDecision::ProxyHandoff {
                target: "next.md".to_string(),
            },
        ),
        (
            "proxy budget exhausted",
            StackControl::Proxy {
                target: "next.md".to_string(),
                target_file: None,
                overlay: indexmap::IndexMap::new(),
                overlay_files: Default::default(),
                location: crate::composition::ActionLocation::new(
                    LifecycleSignal::Failure,
                    crate::composition::LifecyclePath::root("failure").index(0).field("proxy"),
                ),
            },
            true,
            false,
            1,
            0,
            MAX_PROXY_HOPS,
            false,
            LifecycleTransitionDecision::Abort(
                LifecycleTransitionAbort::ProxyBudgetExhausted,
            ),
        ),
        (
            "stop falls through",
            StackControl::Stop,
            true,
            false,
            1,
            0,
            0,
            false,
            LifecycleTransitionDecision::Finalize { error: None },
        ),
        (
            "skip falls through",
            StackControl::Skip,
            false,
            false,
            1,
            0,
            0,
            false,
            LifecycleTransitionDecision::Finalize { error: None },
        ),
        (
            "explicit error fails",
            StackControl::Error {
                reason: Some("failed".to_string()),
            },
            true,
            false,
            1,
            0,
            0,
            false,
            LifecycleTransitionDecision::TerminalFailure {
                error: LifecycleTransitionError::ExplicitControl,
            },
        ),
        (
            "defer unsupported",
            StackControl::Defer {
                delay: "1m".to_string(),
                reason: None,
            },
            false,
            false,
            1,
            0,
            0,
            false,
            LifecycleTransitionDecision::Abort(
                LifecycleTransitionAbort::DeferredExecutionUnsupported,
            ),
        ),
    ];

    for (
        name,
        control,
        launched,
        session,
        attempt,
        budget,
        proxy_hops,
        target_seen,
        expected,
    ) in cases
    {
        let outcome = LifecycleEventOutcome {
            control: Some(control),
            ..LifecycleEventOutcome::default()
        };
        let actual = decide_lifecycle_transition(&LifecycleTransitionInput {
            event: LifecycleSignal::Failure,
            terminal_slot: Some(LifecycleSignal::Failure),
            provider_launched: launched,
            has_prior_error: false,
            outcome: &outcome,
            has_session: session,
            attempt,
            control_budget: budget,
            resumes: 0,
            proxy_hops_used: proxy_hops,
            proxy_target_seen: target_seen,
            finalize_emitted: false,
        });
        assert_eq!(actual, expected, "control transition changed for {name}");
    }
}

/// Parse Claude `stream-json` lines as the provider emits them and lift the
/// failure the `failure` event would receive.
fn claude_iteration(lines: &[&str], exit_code: i32) -> (crate::stream::summary::StreamExecutionSummary, IterationSummarySignals) {
    let mut parser = crate::stream::create_semantic_parser(
        crate::provider_id::Provider::Claude,
        crate::stream::NullSemanticSink,
        crate::stream::ParserConfig::default(),
    );
    for line in lines {
        parser.feed_line(line);
    }
    let summary = parser.finish(exit_code);
    let signals = IterationSummarySignals::from_summary(&summary);
    (summary, signals)
}

const CLAUDE_INIT: &str = r#"{"type":"system","subtype":"init","session_id":"session-1","model":"claude-opus-4-1"}"#;
const CLAUDE_OVERLOAD_TEXT: &str = r#"API Error: 529 {"type":"error","error":{"type":"overloaded_error","message":"Overloaded"},"request_id":"req_abc123"}"#;

fn assert_provider_overloaded(signals: &IterationSummarySignals, provider_message: Option<&str>) {
    let event = signals.event.occurrence().expect("a terminal overload selects an occurrence");
    let facts = event.facts();
    assert_eq!(facts.classification.as_str(), "system/network/error-response");
    assert_eq!(facts.disposition, Some(darkmatter::user_events::EventDisposition::Transient));
    let detail = facts.detail();
    assert_eq!(detail["reason"], "provider_overloaded", "{detail:#}");
    assert_eq!(detail["status_code"], 529, "{detail:#}");
    assert_eq!(detail["provider"], "claude", "{detail:#}");
    assert_eq!(detail.get("provider_message").and_then(serde_json::Value::as_str), provider_message, "{detail:#}");
    assert_eq!(signals.exit_reason.as_deref(), Some("provider_overloaded"));
}

#[test]
fn claude_overload_frame_without_content_fails_at_exit_zero_as_provider_overloaded() {
    let result = format!(r#"{{"type":"result","subtype":"success","is_error":true,"result":{}}}"#, serde_json::json!(CLAUDE_OVERLOAD_TEXT));
    let (summary, signals) = claude_iteration(&[
        CLAUDE_INIT,
        r#"{"type":"assistant","error":"overloaded","session_id":"session-1"}"#,
        r#"{"type":"result","subtype":"success","is_error":true,"session_id":"session-1"}"#,
    ], 0);
    assert!(summary.is_error, "the content-less overload frame still fails the session");
    assert_provider_overloaded(&signals, None);

    // The result envelope's text becomes the provider's words.
    let (_, signals) = claude_iteration(&[
        CLAUDE_INIT,
        r#"{"type":"assistant","error":"overloaded","session_id":"session-1"}"#,
        &result,
    ], 0);
    assert_provider_overloaded(&signals, Some(CLAUDE_OVERLOAD_TEXT));
}

#[test]
fn claude_overload_frame_with_content_fails_as_provider_overloaded() {
    let assistant = serde_json::json!({"type":"assistant","error":"overloaded","session_id":"session-1",
        "message":{"model":"<synthetic>","content":[{"type":"text","text":CLAUDE_OVERLOAD_TEXT}]}}).to_string();
    let result = serde_json::json!({"type":"result","subtype":"success","is_error":true,"result":CLAUDE_OVERLOAD_TEXT}).to_string();
    let (summary, signals) = claude_iteration(&[CLAUDE_INIT, &assistant, &result], 0);
    assert!(summary.is_error);
    assert_provider_overloaded(&signals, Some(CLAUDE_OVERLOAD_TEXT));
}

#[test]
fn claude_overloaded_error_result_fails_as_provider_overloaded_at_any_exit() {
    for text in [CLAUDE_OVERLOAD_TEXT, "API Error: Repeated 529 Overloaded errors"] {
        let result = serde_json::json!({"type":"result","subtype":"success","is_error":true,"result":text,"session_id":"session-1"}).to_string();
        for exit_code in [0, 1] {
            let (summary, signals) = claude_iteration(&[CLAUDE_INIT, &result], exit_code);
            assert!(summary.is_error, "{text} at exit {exit_code}");
            assert_provider_overloaded(&signals, Some(text));
        }
    }
}

#[test]
fn claude_interim_overload_retry_before_a_successful_result_is_not_a_failure() {
    let (summary, signals) = claude_iteration(&[
        CLAUDE_INIT,
        r#"{"type":"system","subtype":"api_retry","attempt":1,"max_retries":10,"retry_delay_ms":1000,"error_status":529,"error":"overloaded","session_id":"session-1"}"#,
        r#"{"type":"assistant","message":{"content":[{"type":"text","text":"Done."}]},"session_id":"session-1"}"#,
        r#"{"type":"result","subtype":"success","is_error":false,"result":"Done.","session_id":"session-1"}"#,
    ], 0);
    assert!(!summary.is_error);
    assert!(signals.event.occurrence().is_none(), "{:?}", signals.event);
    assert_eq!(signals.exit_reason, None);
}

#[test]
fn claude_prose_about_an_overload_is_not_classified() {
    let prose = serde_json::json!({"type":"assistant","session_id":"session-1","message":{"content":[{"type":"text",
        "text":"The logs show API Error: 529 Overloaded twice, so I added a retry."}]}}).to_string();
    let result = serde_json::json!({"type":"result","subtype":"success","is_error":false,"result":"done"}).to_string();
    let (summary, signals) = claude_iteration(&[CLAUDE_INIT, &prose, &result], 0);
    assert!(!summary.is_error);
    assert!(signals.event.occurrence().is_none(), "{:?}", signals.event);

    // An unrelated failure that merely mentions the word keeps its own verdict.
    let failed = serde_json::json!({"type":"result","subtype":"success","is_error":true,"result":"The overloaded helper failed"}).to_string();
    let (_, signals) = claude_iteration(&[CLAUDE_INIT, &failed], 0);
    let event = signals.event.occurrence().expect("an error result fails the session");
    assert_eq!(event.facts().classification.as_str(), "agent/exited");
}

#[test]
fn claude_overload_keeps_its_verdict_through_observed_signals() {
    use claudine_catalog_types::{SignalEvent, SignalSource};
    let result = serde_json::json!({"type":"result","subtype":"success","is_error":true,"result":CLAUDE_OVERLOAD_TEXT}).to_string();
    let (_, mut signals) = claude_iteration(&[CLAUDE_INIT, &result], 0);

    // An unrelated observation leaves the selected occurrence alone.
    let mut sink = crate::signals::SignalSink::new();
    sink.emit(SignalEvent::Timeout { message: None }, SignalSource::Stream);
    signals.apply_observed_events(sink.signals());
    assert_provider_overloaded(&signals, Some(CLAUDE_OVERLOAD_TEXT));

    // The matching provider signal is the same verdict and is shared, not duplicated.
    sink.emit(SignalEvent::ProviderOverloaded { status_code: Some(529), message: Some("Overloaded".into()) }, SignalSource::Stream);
    let original = sink.signals()[1].user_event().unwrap();
    signals.apply_observed_events(sink.signals());
    assert!(std::sync::Arc::ptr_eq(&original, &signals.event.finished().unwrap()));
    assert_eq!(signals.event.occurrence().unwrap().facts().classification.as_str(), "system/network/error-response");
}
