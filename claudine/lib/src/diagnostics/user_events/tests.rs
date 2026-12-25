use super::*;
use crate::diagnostics::Diagnostic;
use chrono::{TimeZone, Timelike};
use claudine_catalog_types::{CapScope, Quantity, SignalEvent, SignalSource, Unit};

fn at() -> DateTime<Utc> { Utc.with_ymd_and_hms(2026, 12, 1, 10, 0, 0).unwrap() }

#[test]
fn provider_signals_keep_distinct_limit_classes() {
    for (signal, code) in [
        (SignalEvent::RateLimited { status_code: Some(429), reset_at: None, retry_after: None, message: None }, "agent/rate-limited"),
        (SignalEvent::UsageCapped { model: CapScope::All, timeframe: Some(Quantity { value: 18000.0, unit: Unit::DurationSecs }), remaining: None, lifts_at: None, message: None }, "agent/plan-capped/5-hour"),
        (SignalEvent::UsageCapped { model: CapScope::All, timeframe: Some(Quantity { value: 604800.0, unit: Unit::DurationSecs }), remaining: None, lifts_at: None, message: None }, "agent/plan-capped/weekly"),
        (SignalEvent::UsageCapped { model: CapScope::All, timeframe: None, remaining: None, lifts_at: None, message: None }, "agent/plan-capped"),
        (SignalEvent::NoFunds { message: None, top_up_url: None }, "agent/out-of-credit"),
    ] {
        let occurrence = from_signal(&signal, Some("claude"), at()).unwrap();
        let event = serde_json::to_value(occurrence.finished()).unwrap();
        assert_eq!(event["code"], code);
        assert_eq!(event["detail"]["provider"], "claude");
        assert!(event["title"].as_str().unwrap().len() > 3);
        assert_ne!(event["message"], "The message for this event could not be prepared.");
        assert_eq!(event["at"], "2026-12-01T10:00:00Z");
    }
}

#[test]
fn provider_windows_preserve_native_units_and_unspecified_boundaries() {
    for (timeframe, code) in [
        (Some(Quantity { value: 18_000_000.0, unit: Unit::DurationMillis }), "agent/plan-capped/5-hour"),
        (Some(Quantity { value: 604_800_000.0, unit: Unit::DurationMillis }), "agent/plan-capped/weekly"),
        (Some(Quantity { value: 18_000_001.0, unit: Unit::DurationMillis }), "agent/plan-capped"),
        (Some(Quantity { value: -1.0, unit: Unit::DurationSecs }), "agent/plan-capped"),
        (None, "agent/plan-capped"),
    ] {
        let signal = SignalEvent::UsageCapped { model: CapScope::All, timeframe, remaining: None, lifts_at: None, message: None };
        let occurrence = from_signal(&signal, None, at()).unwrap();
        let event = serde_json::to_value(occurrence.finished()).unwrap();
        assert_eq!(event["code"], code);
        assert!(event["detail"].get("provider").is_none());
        assert!(event.get("retry_at").is_none());
        assert_ne!(event["message"], "The message for this event could not be prepared.");
    }
}

#[test]
fn retry_facts_use_observation_time_and_reject_invalid_delay() {
    for (delay, expected) in [(2.5, Some(2500)), (-1.0, None), (f64::NAN, None), (f64::INFINITY, None), (1e30, None)] {
        let signal = SignalEvent::RateLimited { status_code: None, reset_at: None, retry_after: Some(Quantity { value: delay, unit: Unit::DurationSecs }), message: None };
        let occurrence = from_signal(&signal, None, at()).unwrap();
        assert_eq!(occurrence.facts().retry_at, expected.map(|ms| at() + chrono::TimeDelta::milliseconds(ms)));
    }
    let signal = SignalEvent::RateLimited { status_code: None, reset_at: Some(at() + chrono::TimeDelta::seconds(8)), retry_after: Some(Quantity { value: 2.0, unit: Unit::DurationSecs }), message: None };
    assert_eq!(from_signal(&signal, None, at()).unwrap().facts().retry_at.unwrap().second(), 8);
}

#[test]
fn routine_signals_do_not_become_user_errors() {
    for signal in [SignalEvent::ProviderVersion { version: "1.0".into() }, SignalEvent::ModelResolved { requested: None, resolved: "opus".into() }, SignalEvent::AuthKindDetected { auth_kind: "oauth".into() }] {
        assert!(from_signal(&signal, None, at()).is_none());
    }
}

#[test]
fn generic_io_does_not_invent_a_read_operation() {
    let error = ClaudineError::Io(std::io::Error::from(std::io::ErrorKind::PermissionDenied));
    let occurrence = from_claudine_error(&error);
    assert_eq!(occurrence.facts().classification.as_str(), "system/file/not-allowed");
    assert!(occurrence.facts().detail().get("operation").is_none());
    assert_eq!(error.code(), "io.permission_denied");
}

#[test]
fn permission_signals_preserve_verified_operation() {
    for (signal, code, operation) in [
        (SignalEvent::PermissionDeniedRead { path: Some("private/input.md".into()), message: None }, "system/file/not-readable", "read"),
        (SignalEvent::PermissionDeniedWrite { path: Some("private/output.md".into()), message: None }, "system/file/not-writable", "write"),
    ] {
        let occurrence = from_signal(&signal, Some("claude"), at()).unwrap();
        assert_eq!(occurrence.facts().classification.as_str(), code);
        assert_eq!(occurrence.facts().detail()["operation"], operation);
        assert!(occurrence.facts().detail()["path"].as_str().unwrap().starts_with("private/"));
    }
}

#[test]
fn signal_sink_keeps_one_occurrence_without_changing_legacy_data() {
    let mut sink = crate::signals::SignalSink::new();
    sink.emit(SignalEvent::NoFunds { message: Some("no credit".into()), top_up_url: None }, SignalSource::Stream);
    let live = sink.signals()[0].user_event().unwrap();
    let final_signal = sink.into_signals().pop().unwrap();
    assert!(std::sync::Arc::ptr_eq(&live, &final_signal.clone().user_event().unwrap()));
    let value = serde_json::to_value(final_signal).unwrap();
    assert!(value.get("user_event").is_none());
    assert!(value.get("event_attachment").is_none());
    assert_eq!(value["occurrences"], 1);
}

#[test]
fn shipped_provider_detection_keeps_shared_occurrence() {
    let hub = crate::signals::SignalHub::new(crate::signals::for_provider(crate::provider::Provider::Claude));
    hub.observe_json(SignalSource::Stream, &serde_json::json!({"type":"rate_limit_event", "is_throttled":true, "retry_after_ms":5000, "message":"slow"}));
    let signals = hub.drain();
    let event = signals[0].user_event().unwrap();
    assert_eq!(serde_json::to_value(event).unwrap()["code"], "agent/rate-limited");
    assert_eq!(signals[0].event.kind(), claudine_catalog_types::SignalKind::RateLimited);
    hub.observe_json(SignalSource::Stream, &serde_json::json!({"type":"rate_limit_event", "is_throttled":true}));
    let repeated = hub.drain();
    assert_eq!(serde_json::to_value(repeated[0].user_event().unwrap()).unwrap()["detail"]["provider"], "claude");
}

/// F2/L1: a result verdict's reason is its runtime kind; the provider's
/// message is quoted, and rate-limit timing the templates do not read is
/// dropped.
#[test]
fn runtime_result_kinds_send_their_kind_token_and_quote_the_provider() {
    for (kind, code) in [
        ("output_missing", "output/missing"),
        ("output_empty", "output/empty"),
        ("output_unchanged", "output/unchanged"),
        ("output_invalid", "output/invalid-value"),
        ("changes_missing", "changes/missing"),
        ("changes_unexpected", "changes/unexpected"),
    ] {
        let occurrence = from_runtime_kind(kind, json!({"provider":"claude", "reason":"no file was written", "exit_code":1,
            "model":"opus", "session_id":"s-1", "reset_at":null, "retry_after_ms":250}), at()).unwrap();
        let event = config_proven("claudine.runtime_results", &occurrence, code, kind);
        assert_eq!(event["detail"], json!({"reason":kind, "provider":"claude", "exit_code":1, "model":"opus", "session_id":"s-1",
            "provider_message":"no file was written"}));
        assert!(event["message"].as_str().unwrap().contains("claude reported: `no file was written`."), "{event:#}");
    }
}

/// F2/L1: Claudine's own command refusals send tokens, quoting only the URL
/// parser and Claudine's untyped descriptions.
#[test]
fn claudine_command_refusals_send_their_tokens() {
    use crate::provider::Provider;
    let parse = url::Url::parse("://bad").unwrap_err();
    let event = config_proven("claudine.claudine_error.commands", &from_claudine_error(&ClaudineError::UrlError(parse)),
        "command/malformed-url", "invalid_url");
    assert_eq!(event["detail"]["parser_message"], parse.to_string());
    for (error, reason) in [
        (ClaudineError::ConfigCreationNotSupported { provider: Provider::Codex }, "config_creation_unsupported"),
        (ClaudineError::McpProviderNotSupported { provider: Provider::Codex, reason: crate::error::McpUnsupported::ExportNotImplemented }, "mcp_unsupported"),
        (ClaudineError::PolicyUnsupportedQuery { provider: Provider::Codex, query: "ask rules".into() }, "policy_query_unsupported"),
        (ClaudineError::PolicyUnsupportedMutation { provider: Provider::Codex, op: "LocalOverride".into(), kind: crate::error::UnsupportedPolicyChange::LocalOverrideTarget }, "policy_mutation_unsupported"),
    ] {
        let event = config_proven("claudine.claudine_error.commands", &from_claudine_error(&error), "command/invalid-value", reason);
        assert_eq!(event["detail"]["provider"], "codex");
        assert!(!event["message"].as_str().unwrap().contains(&error.to_string()), "{event:#}");
    }
}

#[test]
fn malformed_url_has_its_own_command_classification() {
    let error = ClaudineError::UrlError(url::Url::parse("://bad").unwrap_err());
    let occurrence = from_claudine_error(&error);
    assert_eq!(occurrence.facts().classification.as_str(), "command/malformed-url");
    assert_eq!(error.code(), "io.network");
}


#[test]
fn runtime_guards_keep_narrow_classification_and_name_their_kind() {
    for (kind, code) in [
        ("step_timeout", "session/timed-out/silence"),
        ("timeout", "session/timed-out/wall-clock"),
        ("runaway_repetition", "session/runaway/repeating"),
        ("runaway_volume", "session/runaway/too-much-output"),
        ("exit_expression", "session/runaway/exit-pattern"),
        ("context_pressure", "session/context/low"),
        ("incomplete_subagents", "session/incomplete"),
        ("agent_failure", "agent/exited"),
        ("forbidden", "agent/not-authorized/forbidden"),
        ("invalid_api_key", "agent/not-authorized/invalid-key"),
        ("missing_api_key", "agent/not-authorized/missing-key"),
        ("logged_out", "agent/not-authorized/logged-out"),
    ] {
        let event = from_runtime_kind(kind, json!({"provider":"claude", "reason":"typed guard"}), at()).unwrap();
        let value = serde_json::to_value(event.finished()).unwrap();
        assert_eq!(value["code"], code);
        assert_eq!(value["detail"], json!({"provider":"claude", "reason":kind}));
        assert_ne!(value["message"], "The message for this event could not be prepared.");
    }
    assert!(from_runtime_kind("shell", json!({}), at()).is_none());
}

#[tokio::test]
async fn http_errors_use_typed_response_and_request_evidence() {
    use std::io::{Read, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let server = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut request = [0_u8; 1024];
        let _ = stream.read(&mut request);
        stream.write_all(b"HTTP/1.1 503 Service Unavailable\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").unwrap();
    });
    let error = reqwest::Client::builder().no_proxy().build().unwrap().get(format!("http://{address}/")).send().await.unwrap().error_for_status().unwrap_err();
    server.join().unwrap();
    let error = ClaudineError::HttpError(error);
    let event = from_claudine_error(&error);
    assert_eq!(event.facts().classification.as_str(), "system/network/error-response");
    assert_eq!(event.facts().detail()["status_code"], 503);
    assert_eq!(event.facts().detail()["operation"], "request");
    assert_eq!(error.code(), "io.network");

    let error = reqwest::Client::builder().no_proxy().build().unwrap().get("http://").build().unwrap_err();
    assert_eq!(from_claudine_error(&ClaudineError::HttpError(error)).facts().classification.as_str(), "system/network/failed");
}


#[test]
fn iteration_failure_reuses_the_original_typed_cap_occurrence() {
    use crate::composition::lifecycle::runtime::IterationSummarySignals;
    let mut sink = crate::signals::SignalSink::new();
    sink.emit(SignalEvent::UsageCapped {
        model: CapScope::All, timeframe: Some(Quantity { value: 604800.0, unit: Unit::DurationSecs }),
        remaining: None, lifts_at: None, message: Some("weekly cap".into()),
    }, SignalSource::Stream);
    let original = sink.signals()[0].user_event().unwrap();
    let mut iteration = IterationSummarySignals::from_summary(&crate::stream::summary::StreamExecutionSummary {
        is_error: true, error_kind: Some("rate_limit".into()), ..Default::default()
    });
    iteration.apply_observed_events(sink.signals());
    assert!(std::sync::Arc::ptr_eq(&original, &iteration.event.finished().unwrap()));
    assert_eq!(serde_json::to_value(iteration.event.finished().unwrap()).unwrap()["code"], "agent/plan-capped/weekly");
}


#[test]
fn runtime_provider_message_redaction_preserves_classification() {
    let event = from_runtime_kind("agent_failure", json!({"provider_message":"bad sk-ant-api03-abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ1234567890abcdefghij"}), at()).unwrap();
    assert_eq!(event.facts().classification.as_str(), "agent/exited");
    assert_eq!(event.facts().detail()["reason"], "agent_failure");
    let quoted = event.facts().detail()["provider_message"].as_str().unwrap();
    assert!(quoted.starts_with("bad ") && !quoted.contains("abcdefghijklmnopqrstuvwxyz"), "{quoted}");
}

#[test]
fn snapshots_keep_exact_codes_and_refuse_erased_catchalls() {
    use crate::diagnostics::{DiagnosticSnapshot, DiagnosticSnapshotExt};
    let mut snapshot = <DiagnosticSnapshot as DiagnosticSnapshotExt>::from_code("cap.plan_limit", "account window".into()).unwrap();
    snapshot.detail["provider"] = "claude".into();
    snapshot.detail["limit_kind"] = "weekly".into();
    let event = from_snapshot(&snapshot).unwrap();
    assert_eq!(event.facts().classification.as_str(), "agent/plan-capped/weekly");
    assert_eq!(event.facts().detail(), &json!({"reason":"cap_plan_limit", "provider":"claude", "limit_ms":604_800_000_i64}));
    assert_ne!(serde_json::to_value(event.finished()).unwrap()["message"], "The message for this event could not be prepared.");
    assert!(event.facts().detail().get("scope").is_none());
    let erased = <DiagnosticSnapshot as DiagnosticSnapshotExt>::from_code("composition.failed", "a timeout or permission denial in prose".into()).unwrap();
    assert!(from_snapshot(&erased).is_none());
}

#[test]
fn persisted_details_narrow_only_when_the_native_verdict_proves_them() {
    use crate::diagnostics::{DiagnosticSnapshot, DiagnosticSnapshotExt};

    for (legacy, field, evidence, expected) in [
        ("cap.plan_limit", "limit_kind", json!("five_hour"), Some("agent/plan-capped/5-hour")),
        ("cap.plan_limit", "limit_kind", json!("5-hour"), Some("agent/plan-capped/5-hour")),
        ("cap.plan_limit", "limit_kind", json!(7), Some("agent/plan-capped")),
        ("auth.invalid", "reason", json!("invalid api key"), Some("agent/not-authorized")),
        ("io.permission_denied", "operation", json!("read"), Some("system/file/not-readable")),
        ("io.permission_denied", "operation", json!("write"), Some("system/file/not-writable")),
        ("io.permission_denied", "operation", json!("find"), Some("system/file/not-allowed")),
        ("io.read_failed", "path", json!("/work/example"), None),
        ("io.read_failed", "operation", json!("read"), Some("system/file/not-readable")),
        ("io.network", "url", json!("https://example.test/"), None),
        ("composition.invalid_file_reference", "failure", json!("no_match"), Some("parameters/missing-file")),
        ("composition.invalid_file_reference", "failure", json!("missing_context"), Some("parameters/malformed-path")),
        ("composition.invalid_file_reference", "failure", json!("permission_io"), None),
        ("composition.invalid_file_reference", "failure", Value::Null, None),
    ] {
        let mut snapshot = DiagnosticSnapshot::from_code(legacy, "error evidence".to_string()).unwrap();
        snapshot.detail[field] = evidence;
        assert_eq!(from_snapshot(&snapshot).map(|event| event.facts().classification.as_str()), expected, "{snapshot:?}");
    }

    let mut snapshot = DiagnosticSnapshot::from_code("cap.plan_limit", "error evidence".to_string()).unwrap();
    snapshot.code = "dm.link.malformed_structured_title".into();
    assert!(from_snapshot(&snapshot).is_none());
    snapshot.code = "cap.plan_limit".into();
    snapshot.schema_version += 1;
    assert!(from_snapshot(&snapshot).is_none());
}


#[test]
fn every_actionable_signal_prepares_without_fallback() {
    use claudine_catalog_types::DriftObservation;
    for signal in [
        SignalEvent::ProviderOverloaded { status_code: Some(503), message: None },
        SignalEvent::RetriesExhausted { status_code: None, attempts: Some(3), message: None },
        SignalEvent::AuthInvalid { auth_kind: Some("oauth".into()), expired: Some(true), message: None },
        SignalEvent::PermissionDeniedRead { path: Some("input.md".into()), message: None },
        SignalEvent::PermissionDeniedWrite { path: Some("output.md".into()), message: None },
        SignalEvent::StalledGeneration { message: None },
        SignalEvent::Timeout { message: None },
        SignalEvent::StepTimeout { message: None },
        SignalEvent::ExitExpression { pattern: "STOP".into(), scope: Some("response".into()) },
        SignalEvent::RunawayRepetition { cycle_len: 2, repeats: 4 },
        SignalEvent::RunawayVolume { lines: 50, bytes: 1024 },
        SignalEvent::RepeatedStreamError { count: 4 },
        SignalEvent::UnsupportedProtocolVersion { version: "2.0".into(), supported: vec!["1.0".into()] },
        SignalEvent::TurnLimitReached { limit: Some(20), message: None },
        SignalEvent::SessionTimeLimitReached { limit: Some(Quantity { value: 30.0, unit: Unit::DurationSecs }) },
        SignalEvent::Interrupted { message: None },
        SignalEvent::SessionTainted { cause: "error followed by clean exit".into() },
        SignalEvent::HumanInputRequested { prompt: Some("Continue?".into()) },
        SignalEvent::ModelCatalogDrift { unexpected: vec!["new-model".into()], missing: vec![], observed_via: DriftObservation::Listing },
    ] {
        let event = from_signal(&signal, Some("claude"), at()).unwrap();
        let value = serde_json::to_value(event.finished()).unwrap();
        assert_ne!(value["message"], "The message for this event could not be prepared.", "{signal:?}: {value}");
        if matches!(signal, SignalEvent::ModelCatalogDrift { .. }) { assert_eq!(value["severity"], "warn"); }
    }
}

#[test]
fn runtime_retry_rejects_malformed_reset_negative_and_overflowing_delay() {
    for detail in [
        json!({"reset_at":"tomorrow", "retry_after_ms":-1}),
        json!({"retry_after_ms":i64::MAX}),
        json!({"retry_after_ms":"1000"}),
    ] {
        assert!(from_runtime_kind("rate_limit", detail, at()).unwrap().facts().retry_at.is_none());
    }
    let event = from_runtime_kind("rate_limit", json!({"reset_at":"2026-12-01T10:00:01Z", "retry_after_ms":3000}), at()).unwrap();
    assert_eq!(event.facts().retry_at, Some(at() + chrono::TimeDelta::seconds(3)));
}


#[test]
fn configuration_problems_keep_their_typed_verdict_and_location() {
    use crate::config::load::{ConfigProblem, ConfigProblemKind};
    let problems = vec![ConfigProblem { file: Some(std::path::PathBuf::from("config.yaml")), pointer: "/bad".into(), line: Some(3), column: Some(2), message: "one YAML document required".into(), kind: ConfigProblemKind::Syntax, parser_message: None, rule: None }];
    let error = ClaudineError::ConfigInvalid { problems };
    let event = serde_json::to_value(from_claudine_error(&error).finished()).unwrap();
    assert_eq!(event["code"], "config/malformed");
    assert_eq!(event["location"]["file"], "config.yaml");
    assert_eq!(event["location"]["line"], 3);
    assert_eq!(event["detail"]["property"], "/bad");
    assert_eq!(event["detail"]["reason"], "syntax");
    assert_eq!(error.code(), "config.invalid");
}

/// The rendered event, proven to come from the selected template and to
/// carry only what `producer` claims.
fn config_proven(producer: &str, occurrence: &EventOccurrence, code: &str, reason: &str) -> serde_json::Value {
    use darkmatter::user_events::producer_contracts::check_occurrence;
    assert_eq!(occurrence.facts().classification.as_str(), code, "{:#}", occurrence.facts().detail());
    assert_eq!(occurrence.facts().detail()["reason"], reason, "{:#}", occurrence.facts().detail());
    check_occurrence(producer, occurrence).unwrap_or_else(|mismatch| panic!("{code}: {mismatch}"));
    let event = serde_json::to_value(occurrence.finished()).unwrap();
    assert_ne!(event["title"], code, "the title fell back to the bare code");
    assert_ne!(event["message"], "The message for this event could not be prepared.", "{event:#}");
    event
}

#[test]
fn configuration_problem_kinds_send_their_token_never_the_message() {
    use crate::config::load::{ConfigProblem, ConfigProblemKind};
    let problem = |kind, pointer: &str| ConfigProblem { file: Some(std::path::PathBuf::from("config.yaml")), pointer: pointer.into(),
        line: Some(2), column: Some(1), message: "Claudine's own prose".into(), kind, parser_message: None, rule: None };
    for (problem, code, reason) in [
        (problem(ConfigProblemKind::Syntax, ""), "config/malformed", "syntax"),
        (problem(ConfigProblemKind::UnknownKey, "/actions/colour"), "config/invalid-value", "unknown_setting"),
        (problem(ConfigProblemKind::InvalidSetting, "/timeout"), "config/invalid-value", "invalid_setting"),
    ] {
        let event = config_proven("claudine.config_problem", &from_config_problem(&problem, at()), code, reason);
        assert!(!event["message"].as_str().unwrap().contains("Claudine's own prose"), "{event:#}");
        assert!(event["detail"].get("file").is_none(), "the file is the location: {event:#}");
    }
    let event = from_config_problem(&problem(ConfigProblemKind::UnknownKey, "/actions/colour"), at());
    assert_eq!(event.facts().detail()["name"], "colour");
}

/// The first problem of `text` read as the user's configuration.
fn config_refusal(text: &str) -> serde_json::Value {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.yaml");
    std::fs::write(&path, text).unwrap();
    let error = crate::config::load::read_document(&path, crate::config::schema::ConfigScope::User).unwrap_err();
    let ClaudineError::ConfigInvalid { problems } = &error else { panic!("{error:?}") };
    let occurrence = from_config_problem(&problems[0], at());
    let reason = occurrence.facts().detail()["reason"].as_str().unwrap().to_string();
    config_proven("claudine.config_problem", &occurrence, "config/invalid-value", &reason)
}

/// One pointer, three refusals: each used to send `invalid_setting` and the
/// pointer alone, so the message could not say what to write instead.
#[test]
fn refusals_of_one_setting_send_the_rule_each_broke_and_the_value_as_written() {
    let pointer = "/guard_settings/repetition/max_repeats";
    let cases = [
        ("-1", "constraint_violation", json!({"actual_type": "number", "value": "-1", "minimum": "0"}), "Write a number of at least 0"),
        ("{a: 1}", "type_mismatch", json!({"actual_type": "object"}), "Write a value of the required type"),
        ("many", "type_mismatch", json!({"actual_type": "string", "value": "many"}), "is a string (`many`)"),
    ];
    let mut messages = Vec::new();
    for (written, rule, operands, shown) in &cases {
        let event = config_refusal(&format!("guard_settings:\n  repetition:\n    max_repeats: {written}\n"));
        let detail = &event["detail"];
        assert_eq!((detail["reason"].as_str(), detail["property"].as_str(), detail["rule"].as_str()),
            (Some("invalid_setting"), Some(pointer), Some(*rule)), "{event:#}");
        for (name, value) in operands.as_object().unwrap() { assert_eq!(&detail[name], value, "{written}: {event:#}"); }
        assert_eq!(detail.get("value").is_some(), operands.get("value").is_some(), "only a scalar is quoted: {event:#}");
        let message = event["message"].as_str().unwrap().replace('\\', "");
        assert!(message.contains(shown), "{written}: {message}");
        messages.push(message);
    }
    messages.dedup();
    assert_eq!(messages.len(), cases.len(), "{messages:#?}");
}

/// The control: an unknown key already named the key, and still does.
#[test]
fn an_unknown_setting_names_its_key() {
    let event = config_refusal("guard_settings:\n  repetition:\n    max_repeat: 3\n");
    assert_eq!((event["detail"]["reason"].as_str(), event["detail"]["name"].as_str()), (Some("unknown_setting"), Some("max_repeat")), "{event:#}");
    assert!(event["detail"].get("rule").is_none(), "{event:#}");
    assert!(event["message"].as_str().unwrap().contains("max_repeat"), "{event:#}");
}

#[test]
fn rules_the_schema_cannot_state_name_the_settings_they_involve() {
    let event = config_refusal("preferred_agent: claude\nfavorite_agent: codex\n");
    assert_eq!((event["detail"]["rule"].as_str(), event["detail"]["name"].as_str(), event["detail"]["other"].as_str()),
        (Some("exclusive_settings"), Some("favorite_agent"), Some("preferred_agent")), "{event:#}");
    assert!(event["message"].as_str().unwrap().contains("Keep only one of them"), "{event:#}");

    let event = config_refusal("exit_expressions:\n  - kind: literal\n");
    assert_eq!((event["detail"]["rule"].as_str(), event["detail"]["name"].as_str(), event["detail"]["other"].as_str()),
        (Some("requires_one_of"), Some("pattern"), Some("patterns")), "{event:#}");
    assert!(event["message"].as_str().unwrap().contains("Add one of them"), "{event:#}");
}

/// A secret written where a number belongs is masked before it is sent.
#[test]
fn a_refused_value_is_masked() {
    let event = config_refusal("guard_settings:\n  repetition:\n    max_repeats: sk-ant-api03-abcdefghijklmnopqrstuvwxyz0123456789\n");
    let value = event["detail"]["value"].as_str().unwrap();
    assert!(!value.contains("abcdefghijklmnopqrstuvwxyz"), "{event:#}");
    assert!(!event["message"].as_str().unwrap().contains("abcdefghijklmnopqrstuvwxyz"), "{event:#}");
}

/// Every hook translation failure used to send `adapter` alone.
#[test]
fn hook_translation_failures_send_the_field_or_event_they_are_about() {
    use crate::hook_adapters::AdapterError;
    let cases = [
        (AdapterError::MissingField("session_id"), json!({"failure": "missing_field", "field": "session_id"}), "the required field `session_id` is absent"),
        (AdapterError::InvalidFieldType { field: "tool_input", expected: "an object" },
            json!({"failure": "invalid_field_type", "field": "tool_input", "expected_type": "an object"}), "`tool_input` is not an object"),
        (AdapterError::UnknownEvent("PreToolUze".into()), json!({"failure": "unknown_event", "event": "PreToolUze"}), "Correct the event name"),
    ];
    for (error, operands, shown) in cases {
        let occurrence = from_claudine_error(&ClaudineError::Adapter(error));
        let event = config_proven("claudine.claudine_error.agents", &occurrence, "agent/malformed", "adapter");
        for (name, value) in operands.as_object().unwrap() { assert_eq!(&event["detail"][name], value, "{event:#}"); }
        assert!(event["message"].as_str().unwrap().replace('\\', "").contains(shown), "{event:#}");
    }
}

/// A YAML syntax error keeps the parser's own words, read from a real file.
#[test]
fn a_yaml_syntax_problem_quotes_the_parser() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.yaml");
    std::fs::write(&path, "logging: [\n").unwrap();
    let error = crate::config::load::read_document(&path, crate::config::schema::ConfigScope::User).unwrap_err();
    let ClaudineError::ConfigInvalid { problems } = &error else { panic!("{error:?}") };
    let event = config_proven("claudine.config_problem", &from_config_problem(&problems[0], at()), "config/malformed", "yaml_syntax");
    let quoted = event["detail"]["parser_message"].as_str().expect("the parser's words are sent");
    assert!(event["message"].as_str().unwrap().contains(quoted), "{event:#}");
    assert_eq!(event["location"]["line"], 2, "{event:#}");
}

#[test]
fn configuration_errors_send_typed_tokens_and_quote_only_parsers() {
    let json = serde_json::from_str::<serde_json::Value>("{").unwrap_err();
    // Built at run time so the regex lint does not judge the deliberate typo.
    let unclosed = String::from("(");
    let regex = regex::Regex::new(&unclosed).unwrap_err();
    let cases = [
        (ClaudineError::ConfigNotFound("/home/dev/.claudine/config.yaml".into()), "config/missing-file", "config_not_found"),
        (ClaudineError::McpCatalogNotFound, "config/missing-file", "mcp_catalog_not_found"),
        (ClaudineError::JsonParse(json), "config/malformed", "json_parse"),
        (ClaudineError::RegexError(regex.clone()), "config/malformed", "regex_invalid"),
        (ClaudineError::ProtectRuleParse { pattern: "(".into(), source: regex }, "config/malformed", "protect_rule_invalid"),
        (ClaudineError::ConfigValidation(crate::error::Refusal::of(crate::error::Check::SessionNotFound).value("abc").text("some prose")), "config/invalid-value", "config_validation"),
        (ClaudineError::InvalidReportingDateRange { from: "2026-12-02".into(), to: "2026-12-01".into() }, "config/invalid-value", "invalid_date_range"),
        (ClaudineError::McpServerNotFound { id: "files".into() }, "config/invalid-value", "mcp_server_not_found"),
        (ClaudineError::McpAliasConflict { alias: "fs".into(), existing_id: "files".into() }, "config/invalid-value", "mcp_alias_conflict"),
        (ClaudineError::McpAmbiguousMatch { query: "fi".into(), candidates: vec!["files".into(), "finder".into()] }, "config/invalid-value", "mcp_ambiguous_match"),
        (ClaudineError::McpImportConflict { name: "files".into(), providers: vec!["claude".into(), "codex".into()] }, "config/invalid-value", "mcp_import_conflict"),
        (ClaudineError::PolicyBackendUnavailable(crate::provider::Provider::Claude), "config/invalid-value", "policy_backend_unavailable"),
    ];
    for (error, code, reason) in cases {
        config_proven("claudine.claudine_error", &from_claudine_error(&error), code, reason);
    }
    let event = from_claudine_error(&ClaudineError::McpAmbiguousMatch { query: "fi".into(), candidates: vec!["files".into(), "finder".into()] });
    let message = event.finished().message().to_string();
    assert!(message.contains("`files`") && message.contains("`finder`"), "{message}");
}

#[tokio::test]
async fn http_timeout_is_slow_without_guessing_from_the_message() {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let (release, closed) = std::sync::mpsc::channel();
    let server = std::thread::spawn(move || {
        let (_stream, _) = listener.accept().unwrap();
        closed.recv_timeout(std::time::Duration::from_secs(2)).unwrap();
    });
    let client = reqwest::Client::builder().no_proxy().timeout(std::time::Duration::from_millis(100)).build().unwrap();
    let error = client.get(format!("http://{address}/")).send().await.unwrap_err();
    release.send(()).unwrap();
    server.join().unwrap();
    assert!(error.is_timeout());
    let event = from_claudine_error(&ClaudineError::HttpError(error));
    assert_eq!(event.facts().classification.as_str(), "system/network/slow");
    assert_eq!(event.facts().detail()["operation"], "request");
}

#[tokio::test]
async fn http_connection_failure_is_unreachable() {
    // A closed port refuses on every OS; macOS times out on one that is bound but not listening.
    let address = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap();
    // Windows retries the loopback connection before reporting refusal.
    let client = reqwest::Client::builder().no_proxy().connect_timeout(std::time::Duration::from_secs(10)).build().unwrap();
    let error = client.get(format!("http://{address}/")).send().await.unwrap_err();
    assert!(error.is_connect() && !error.is_timeout(), "{error:#?}");
    assert_eq!(from_claudine_error(&ClaudineError::HttpError(error)).facts().classification.as_str(), "system/network/unreachable");
}

#[test]
fn launch_directory_failures_keep_caller_values_and_established_io_evidence() {
    use crate::child_environment::ChildEnvironmentError;
    for (error, code, origin, property) in [
        (ChildEnvironmentError::NonAbsoluteHookValue { value: "relative/path".into() }, "parameters/malformed-path", "caller", Some("AGENT_CWD")),
        (ChildEnvironmentError::NonAbsoluteEntryDirectory { value: "relative/path".into() }, "parameters/malformed-path", "caller", Some("launch-directory")),
        (ChildEnvironmentError::CurrentDirectory { source: std::sync::Arc::new(std::io::Error::new(std::io::ErrorKind::NotFound, "entry directory was removed")) }, "system/file/not-readable", "environment", None),
    ] {
        let event = selected(&error).expect("the typed launch failure has an occurrence");
        let value = serde_json::to_value(event.finished()).unwrap();
        assert_eq!(value["code"], code);
        assert_eq!(value["origin"], origin);
        assert!(value.get("location").is_none(), "no file was established: {value}");
        if let Some(property) = property {
            assert_eq!(value["detail"]["property"], property);
            assert_eq!(value["detail"]["value"], "relative/path");
        } else {
            assert_eq!(value["detail"]["reason"], "launch_directory_unreadable");
            assert_eq!(value["detail"]["io_kind"], "not_found");
            assert!(value["detail"]["os_error"].as_str().unwrap().contains("entry directory was removed"));
        }
    }
}

#[test]
fn signal_entries_retain_the_input_prompt_and_repetition_stop_evidence() {
    let message = "could not read the requested file: permission denied";
    let event = from_signal(&SignalEvent::HumanInputRequested { prompt: Some(message.into()) }, Some("codex"), at()).unwrap();
    assert!(event.finished().message().contains(message));
    assert_eq!(event.facts().detail(), &json!({"provider":"codex", "reason":"human_input_requested", "prompt":message}));
    let event = from_signal(&SignalEvent::RunawayRepetition { cycle_len: 1, repeats: 30 }, Some("codex"), at()).unwrap();
    assert!(event.finished().message().contains("a cycle of length 1 repeated 30 times"), "{}", event.finished().message());
    assert_eq!(event.facts().detail(), &json!({"provider":"codex", "reason":"runaway_repetition", "cycle_len":1, "repeats":30}));
}

mod parameters_proofs {
    use darkmatter::user_events::catalog::EventOccurrence;
    use darkmatter::user_events::producer_contracts::check_occurrence;

    use super::*;
    use crate::harness::{HarnessError, PathResolutionFailure};

    const FALLBACK: &str = "The message for this event could not be prepared.";

    /// `occurrence` claims `reason`, satisfies the producer index, and
    /// renders from its template without quoting `native`.
    fn proven(occurrence: &EventOccurrence, code: &str, reason: &str, native: &str) {
        assert_eq!(occurrence.facts().classification.as_str(), code, "{native}");
        assert_eq!(occurrence.facts().detail()["reason"], reason, "{native}: {:#}", occurrence.facts().detail());
        check_occurrence("claudine.diagnostics", occurrence).unwrap_or_else(|mismatch| panic!("{native}: {mismatch}"));
        let event = occurrence.finished();
        assert_ne!(event.title(), code, "the title fell back to the bare code");
        assert_ne!(event.message(), FALLBACK, "{:#?}", event.facts());
        assert!(!event.message().contains(native), "the native message is not quoted: {}", event.message());
    }

    /// The location spells its file with forward slashes while the capture
    /// keeps the native path, so the two must agree as paths: on Windows the
    /// native spelling holds a backslash.
    #[test]
    fn a_located_timeout_keeps_its_site_under_a_native_path_and_survives_a_file_only_placement() {
        let file = std::path::PathBuf::from("prompts").join("doc.md");
        let frontmatter = serde_json::json!({"timeout": "nope"});
        let refused = crate::harness::parse_harness_plan(&frontmatter, &file).unwrap_err();
        let located = crate::harness::locate_timeout_refusal(refused, &frontmatter, "---\nagent: x\ntimeout: nope\n---\nBody.\n", &Default::default());
        let occurrence = from_harness_error(&located);
        let location = occurrence.facts().location.clone().expect("a located refusal");
        assert_eq!((location.file.as_str(), location.line.map(usize::from), location.column.map(usize::from)), ("prompts/doc.md", Some(3), Some(10)));
        let site = occurrence.source_for(darkmatter::user_events::source::ExcerptTarget::Primary).expect("the capture proves the location");
        assert_eq!(site.file(), Some(file.as_path()));

        // A wrapper that knows only the file proposes it as the placement.
        let mut record = darkmatter::findings::Diagnostic::actionable("parameters/invalid-value", darkmatter::findings::Severity::Error, "refused", "write a duration")
            .with_source(darkmatter::findings::DiagnosticSource::file_only(Some(file)));
        record.event = occurrence.into();
        darkmatter::user_events::document::refresh(&mut record);
        assert_eq!(record.event.occurrence().unwrap().facts().location, Some(location));
    }

    #[test]
    fn harness_parameter_failures_send_tokens() {
        let cases = [
            (HarnessError::InvalidFrontmatter { source_path: "prompt.md".into(), property: "timeout".into(), detail: "expected a mapping".into() }, "parameters/invalid-type", "invalid_frontmatter"),
            (HarnessError::InvalidTimeout { source_path: "prompt.md".into(), raw: "soon".into(), detail: "not a duration".into(), site: None }, "parameters/invalid-value", "invalid_timeout"),
            (HarnessError::RepoRootRequired { path: "^/docs".into() }, "parameters/malformed-path", "repo_root_required"),
            (HarnessError::PathResolutionFailed { raw: "./absent.md".into(), failure: PathResolutionFailure::TargetMissing, source_path: None, resolved: None, resolution: None }, "parameters/missing-file", "path_resolution_failed"),
            (HarnessError::PathResolutionFailed { raw: " ".into(), failure: PathResolutionFailure::EmptyReference, source_path: None, resolved: None, resolution: None }, "parameters/malformed-path", "path_resolution_failed"),
        ];
        for (error, code, reason) in cases {
            proven(&from_harness_error(&error), code, reason, &error.to_string());
        }
    }

    #[test]
    fn system_prompt_file_failures_send_tokens() {
        let missing = ClaudineError::SystemPromptFileNotFound("./system.md".into());
        proven(&from_claudine_error(&missing), "parameters/missing-file", "system_prompt_file_not_found", &missing.to_string());
        let source = biscuit_file::FileReference::new("").unwrap_err();
        let unresolvable = ClaudineError::SystemPromptFileUnresolvable { reference: "".into(), source: Box::new(source) };
        let occurrence = from_claudine_error(&unresolvable);
        proven(&occurrence, "parameters/malformed-path", "system_prompt_file_unresolvable", &unresolvable.to_string());
        assert_eq!(occurrence.facts().detail()["failure"], "invalid-reference");
    }

    #[test]
    fn runtime_parameter_kinds_send_their_kind_token() {
        for (kind, code) in [("invalid_model", "parameters/invalid-value"), ("argument_rejected", "parameters/invalid-value"), ("missing_argument", "parameters/missing")] {
            let occurrence = from_runtime_kind(kind, json!({"provider": "claude", "native_line": "error: unknown model"}), at()).unwrap();
            proven(&occurrence, code, kind, "The run reported");
        }
    }

    #[test]
    fn launch_directory_values_send_tokens() {
        use crate::child_environment::ChildEnvironmentError;
        for (error, reason) in [
            (ChildEnvironmentError::NonAbsoluteHookValue { value: "relative/path".into() }, "non_absolute_hook_value"),
            (ChildEnvironmentError::NonAbsoluteEntryDirectory { value: "relative/path".into() }, "non_absolute_entry_directory"),
        ] {
            proven(&selected(&error).unwrap(), "parameters/malformed-path", reason, &error.to_string());
        }
    }
}

/// F2/L1: every real producer of an `agent/*` or `session/*` verdict (other
/// than `session/interrupted`) sends a `reason` token and only the facts its
/// producer index claims, and the shipped template writes the message.
mod agent_session_proofs {
    use darkmatter::user_events::catalog::EventOccurrence;
    use darkmatter::user_events::producer_contracts::check_occurrence;

    use super::*;
    use crate::diagnostics::{DiagnosticSnapshot, DiagnosticSnapshotExt};

    const FALLBACK: &str = "The message for this event could not be prepared.";
    const SECRET: &str = "sk-ant-api03-abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ1234567890abcdefghij";

    /// The finished message of an occurrence that claims `code` and
    /// `reason`, satisfies `producer`, and renders from its template.
    fn proven(producer: &str, occurrence: &EventOccurrence, code: &str, reason: &str) -> String {
        let detail = occurrence.facts().detail();
        assert_eq!(occurrence.facts().classification.as_str(), code, "{detail:#}");
        assert_eq!(detail["reason"], reason, "{code}: {detail:#}");
        check_occurrence(producer, occurrence).unwrap_or_else(|mismatch| panic!("{code}: {mismatch}"));
        let event = occurrence.finished();
        assert_ne!(event.title(), code, "the title fell back to the bare code");
        assert_ne!(event.message(), FALLBACK, "{code}: {:#?}", event.facts());
        for generated in ["Provider signal:", "The run reported"] {
            assert!(!detail.to_string().contains(generated), "generated prose is a fact: {detail:#}");
        }
        event.message().to_string()
    }

    fn secs(value: f64) -> Option<Quantity> { Some(Quantity { value, unit: Unit::DurationSecs }) }

    #[test]
    fn every_agent_and_session_signal_names_its_kind() {
        use claudine_catalog_types::DriftObservation;
        let message = || Some("the provider's words".to_string());
        for (signal, code, reason, quoted) in [
            (SignalEvent::UsageCapped { model: CapScope::All, timeframe: secs(18_000.0), remaining: None, lifts_at: None, message: message() }, "agent/plan-capped/5-hour", "usage_capped", true),
            (SignalEvent::UsageCapped { model: CapScope::specific("opus"), timeframe: secs(604_800.0), remaining: None, lifts_at: None, message: None }, "agent/plan-capped/weekly", "usage_capped", false),
            (SignalEvent::UsageCapped { model: CapScope::All, timeframe: None, remaining: None, lifts_at: None, message: message() }, "agent/plan-capped", "usage_capped", true),
            (SignalEvent::RateLimited { status_code: Some(429), reset_at: None, retry_after: secs(2.0), message: message() }, "agent/rate-limited", "rate_limited", true),
            (SignalEvent::RateLimited { status_code: None, reset_at: None, retry_after: None, message: None }, "agent/rate-limited", "rate_limited", false),
            (SignalEvent::NoFunds { message: message(), top_up_url: Some("https://example.test/billing".into()) }, "agent/out-of-credit", "no_funds", true),
            (SignalEvent::NoFunds { message: None, top_up_url: None }, "agent/out-of-credit", "no_funds", false),
            (SignalEvent::AuthInvalid { auth_kind: Some("oauth".into()), expired: Some(true), message: message() }, "agent/not-authorized/logged-out", "auth_invalid", true),
            (SignalEvent::AuthInvalid { auth_kind: None, expired: Some(false), message: None }, "agent/not-authorized", "auth_invalid", false),
            (SignalEvent::AuthInvalid { auth_kind: None, expired: None, message: None }, "agent/not-authorized", "auth_invalid", false),
            (SignalEvent::StalledGeneration { message: message() }, "session/timed-out/silence", "stalled_generation", true),
            (SignalEvent::StepTimeout { message: None }, "session/timed-out/silence", "step_timeout", false),
            (SignalEvent::Timeout { message: message() }, "session/timed-out/wall-clock", "timeout", true),
            (SignalEvent::Timeout { message: None }, "session/timed-out/wall-clock", "timeout", false),
            (SignalEvent::SessionTimeLimitReached { limit: secs(30.0) }, "session/timed-out/wall-clock", "session_time_limit_reached", false),
            (SignalEvent::ExitExpression { pattern: "STOP".into(), scope: Some("response".into()) }, "session/runaway/exit-pattern", "exit_expression", false),
            (SignalEvent::RunawayRepetition { cycle_len: 2, repeats: 4 }, "session/runaway/repeating", "runaway_repetition", false),
            (SignalEvent::RunawayVolume { lines: 50, bytes: 1024 }, "session/runaway/too-much-output", "runaway_volume", false),
            (SignalEvent::RepeatedStreamError { count: 4 }, "agent/malformed", "repeated_stream_error", false),
            (SignalEvent::UnsupportedProtocolVersion { version: "2.0".into(), supported: vec!["1.0".into()] }, "agent/unsupported", "unsupported_protocol_version", false),
            (SignalEvent::TurnLimitReached { limit: Some(20), message: message() }, "session/incomplete", "turn_limit_reached", true),
            (SignalEvent::TurnLimitReached { limit: None, message: None }, "session/incomplete", "turn_limit_reached", false),
            (SignalEvent::SessionTainted { cause: "the provider's words".into() }, "session/incomplete", "session_tainted", true),
            (SignalEvent::HumanInputRequested { prompt: None }, "session/incomplete", "human_input_requested", false),
            (SignalEvent::ModelCatalogDrift { unexpected: vec!["new-model".into()], missing: vec![], observed_via: DriftObservation::Listing }, "agent/unknown", "model_catalog_drift", false),
        ] {
            let occurrence = from_signal(&signal, Some("claude"), at()).unwrap();
            let rendered = proven("claudine.signals", &occurrence, code, reason);
            let detail = occurrence.facts().detail();
            assert_eq!(detail["provider"], "claude");
            assert_eq!(detail.get("provider_message").and_then(Value::as_str), quoted.then_some("the provider's words"), "{signal:?}");
            assert_eq!(rendered.contains("claude reported: `the provider's words`."), quoted, "{signal:?}: {rendered}");
        }
    }

    /// A taint the provider gave no words for sends a token for how it
    /// contradicted itself, never Claudine's placeholder as a quotation.
    #[test]
    fn a_taint_without_provider_words_sends_a_token() {
        use crate::signals::bespoke::{UNSTATED_ERROR_FRAME, UNSTATED_ERROR_RESULT};
        let mut messages = Vec::new();
        for (cause, taint) in [(UNSTATED_ERROR_RESULT, "error_result"), (UNSTATED_ERROR_FRAME, "error_frame")] {
            let occurrence = from_signal(&SignalEvent::SessionTainted { cause: cause.into() }, Some("goose"), at()).unwrap();
            let rendered = proven("claudine.signals", &occurrence, "session/incomplete", "session_tainted");
            let detail = occurrence.facts().detail();
            assert_eq!(detail["taint"], taint);
            assert!(detail.get("provider_message").is_none(), "{detail:#}");
            assert!(!rendered.contains(cause) && !rendered.contains("reported:"), "{rendered}");
            messages.push(rendered);
        }
        assert_ne!(messages[0], messages[1]);
    }

    #[test]
    fn signal_operands_stay_typed_and_reach_the_message() {
        let lifts = at() + chrono::TimeDelta::hours(4);
        let occurrence = from_signal(&SignalEvent::UsageCapped { model: CapScope::specific("opus"), timeframe: secs(604_800.0), remaining: None,
            lifts_at: Some(lifts), message: None }, None, at()).unwrap();
        let rendered = proven("claudine.signals", &occurrence, "agent/plan-capped/weekly", "usage_capped");
        assert_eq!(occurrence.facts().detail(), &json!({"reason":"usage_capped", "scope":"opus", "limit_ms":604_800_000_i64, "reset_at":lifts.to_rfc3339()}));
        assert_eq!(occurrence.facts().retry_at, Some(lifts));
        assert!(rendered.contains("weekly usage allowance") && rendered.contains("applies to the `opus` model"), "{rendered}");

        let occurrence = from_signal(&SignalEvent::RateLimited { status_code: Some(429), reset_at: None, retry_after: secs(2.5), message: None }, None, at()).unwrap();
        let rendered = proven("claudine.signals", &occurrence, "agent/rate-limited", "rate_limited");
        assert_eq!(occurrence.facts().detail(), &json!({"reason":"rate_limited", "status_code":429, "retry_after_ms":2500}));
        assert_eq!(occurrence.facts().retry_at, Some(at() + chrono::TimeDelta::milliseconds(2500)));
        assert!(rendered.contains("(HTTP 429)"), "{rendered}");

        let occurrence = from_signal(&SignalEvent::NoFunds { message: None, top_up_url: Some("https://example.test/billing".into()) }, None, at()).unwrap();
        assert!(proven("claudine.signals", &occurrence, "agent/out-of-credit", "no_funds").contains("Add credit at https://example.test/billing"));

        let occurrence = from_signal(&SignalEvent::AuthInvalid { auth_kind: Some("oauth".into()), expired: Some(true), message: None }, None, at()).unwrap();
        let rendered = proven("claudine.signals", &occurrence, "agent/not-authorized/logged-out", "auth_invalid");
        assert_eq!(occurrence.facts().detail(), &json!({"reason":"auth_invalid", "auth_kind":"oauth", "expired":true}));
        assert!(rendered.contains("has expired or was signed out") && rendered.contains("credential in use is `oauth`"), "{rendered}");

        let occurrence = from_signal(&SignalEvent::SessionTimeLimitReached { limit: secs(30.0) }, None, at()).unwrap();
        assert!(proven("claudine.signals", &occurrence, "session/timed-out/wall-clock", "session_time_limit_reached").contains("time limit of 30000 ms"));

        let occurrence = from_signal(&SignalEvent::ExitExpression { pattern: "STOP".into(), scope: Some("response".into()) }, None, at()).unwrap();
        assert!(proven("claudine.signals", &occurrence, "session/runaway/exit-pattern", "exit_expression").contains("matched the exit pattern `STOP` in the response"));

        let occurrence = from_signal(&SignalEvent::RunawayVolume { lines: 50, bytes: 1024 }, None, at()).unwrap();
        assert!(proven("claudine.signals", &occurrence, "session/runaway/too-much-output", "runaway_volume").contains("50 lines, 1024 bytes"));

        let occurrence = from_signal(&SignalEvent::UnsupportedProtocolVersion { version: "2.0".into(), supported: vec!["1.0".into()] }, None, at()).unwrap();
        let rendered = proven("claudine.signals", &occurrence, "agent/unsupported", "unsupported_protocol_version");
        assert!(rendered.contains("protocol version `2.0`") && rendered.contains("- `1.0`"), "{rendered}");

        let occurrence = from_signal(&SignalEvent::TurnLimitReached { limit: Some(20), message: None }, None, at()).unwrap();
        assert!(proven("claudine.signals", &occurrence, "session/incomplete", "turn_limit_reached").contains("turn limit of 20 turns"));
    }

    #[test]
    fn a_secret_in_a_provider_message_or_prompt_is_masked() {
        let text = format!("refused {SECRET}");
        for signal in [
            SignalEvent::NoFunds { message: Some(text.clone()), top_up_url: None },
            SignalEvent::SessionTainted { cause: text.clone() },
            SignalEvent::HumanInputRequested { prompt: Some(text.clone()) },
        ] {
            let occurrence = from_signal(&signal, None, at()).unwrap();
            let detail = occurrence.facts().detail().to_string();
            assert!(detail.contains("refused ") && !detail.contains("abcdefghijklmnopqrstuvwxyz"), "{detail}");
            assert!(!occurrence.finished().message().contains("abcdefghijklmnopqrstuvwxyz"));
        }
    }

    /// Every label a run can report for these families, driven with the bag
    /// a run summary sends: the template's own facts survive, everything else
    /// is dropped, and a `reason` sentence is never a fact.
    #[test]
    fn every_runtime_kind_names_itself_and_keeps_only_declared_facts() {
        let bag = json!({"provider":"claude", "reason":"generated prose", "provider_message":"the provider's words", "exit_code":2,
            "model":"opus", "session_id":"s-1", "reset_at":"2026-12-01T10:00:05Z", "retry_after_ms":3000, "native_line":"raw", "unknown":true});
        for (kind, code) in [
            ("rate_limit", "agent/rate-limited"), ("rate_limited", "agent/rate-limited"), ("rate_limit_error", "agent/rate-limited"),
            ("rate_limit_exceeded", "agent/rate-limited"), ("too_many_requests", "agent/rate-limited"), ("resource_exhausted", "agent/rate-limited"),
            ("quota_exceeded", "agent/plan-capped"), ("usage_capped", "agent/plan-capped"), ("usage_limit_reached", "agent/plan-capped"),
            ("plan_limit", "agent/plan-capped"), ("insufficient_quota", "agent/plan-capped"),
            ("billing_error", "agent/out-of-credit"), ("no_funds", "agent/out-of-credit"), ("payment_required", "agent/out-of-credit"),
            ("credit_balance_too_low", "agent/out-of-credit"),
            ("unauthorized", "agent/not-authorized"), ("authentication_error", "agent/not-authorized"), ("authentication_failed", "agent/not-authorized"),
            ("auth_error", "agent/not-authorized"), ("account_suspended", "agent/not-authorized"),
            ("forbidden", "agent/not-authorized/forbidden"), ("permission_denied", "agent/not-authorized/forbidden"),
            ("permission_error", "agent/not-authorized/forbidden"), ("forbidden_error", "agent/not-authorized/forbidden"),
            ("access_denied", "agent/not-authorized/forbidden"),
            ("invalid_api_key", "agent/not-authorized/invalid-key"), ("missing_api_key", "agent/not-authorized/missing-key"),
            ("logged_out", "agent/not-authorized/logged-out"),
            ("timeout", "session/timed-out/wall-clock"), ("step_timeout", "session/timed-out/silence"), ("step_silence", "session/timed-out/silence"),
            ("stalled_generation", "session/timed-out/silence"),
            ("exit_expression", "session/runaway/exit-pattern"), ("runaway_repetition", "session/runaway/repeating"),
            ("runaway_volume", "session/runaway/too-much-output"), ("repeated_stream_error", "agent/malformed"),
            ("context_pressure", "session/context/low"), ("incomplete_subagents", "session/incomplete"),
            ("launch_failed", "agent/launch-failed"), ("agent_failure", "agent/exited"), ("not_installed", "agent/not-installed"),
            ("model_missing", "agent/missing"),
        ] {
            let occurrence = from_runtime_kind(&kind.to_ascii_uppercase(), bag.clone(), at()).unwrap();
            let rendered = proven("claudine.runtime_kinds", &occurrence, code, kind);
            let mut expected = json!({"reason":kind, "provider":"claude", "provider_message":"the provider's words", "exit_code":2,
                "model":"opus", "session_id":"s-1"});
            if matches!(code, "agent/rate-limited" | "agent/plan-capped") {
                expected["reset_at"] = "2026-12-01T10:00:05Z".into();
                expected["retry_after_ms"] = 3000.into();
            }
            assert_eq!(occurrence.facts().detail(), &expected, "{kind}");
            assert_eq!(occurrence.facts().retry_at, Some(at() + chrono::TimeDelta::seconds(5)), "{kind}");
            assert!(rendered.contains("claude reported: `the provider's words`."), "{kind}: {rendered}");
            assert!(!rendered.contains("generated prose"), "{kind}: {rendered}");
        }
    }

    #[test]
    fn runtime_kinds_without_a_message_still_render_and_unknown_labels_stay_unclassified() {
        for (kind, code, expected) in [
            ("agent_failure", "agent/exited", "The agent exited unsuccessfully"),
            ("timeout", "session/timed-out/wall-clock", "ran longer than its time limit"),
            ("step_timeout", "session/timed-out/silence", "the provider went silent"),
            ("invalid_api_key", "agent/not-authorized/invalid-key", "rejected the API key"),
            ("missing_api_key", "agent/not-authorized/missing-key", "has no API key"),
            ("forbidden", "agent/not-authorized/forbidden", "does not permit this request"),
            ("logged_out", "agent/not-authorized/logged-out", "has expired or was signed out"),
            ("runaway_repetition", "session/runaway/repeating", "kept repeating the same output."),
            ("runaway_volume", "session/runaway/too-much-output", "more output than the volume guard allows."),
        ] {
            let occurrence = from_runtime_kind(kind, json!({"reason":"generated prose"}), at()).unwrap();
            let rendered = proven("claudine.runtime_kinds", &occurrence, code, kind);
            assert_eq!(occurrence.facts().detail(), &json!({"reason":kind}));
            assert!(rendered.contains(expected), "{kind}: {rendered}");
        }
        assert!(from_runtime_kind("agent_exploded", json!({"reason":"a timeout in prose"}), at()).is_none());
        assert!(from_runtime_kind("shell", json!({}), at()).is_none());
    }

    /// The native exit report's facts: the provider's line is quoted unless
    /// the provider already showed it.
    #[test]
    fn a_native_exit_line_is_quoted_unless_it_was_shown() {
        let hidden = from_runtime_kind("unauthorized", json!({"provider":"codex", "exit_code":1, "provider_message":"401 Unauthorized"}), at()).unwrap();
        assert!(proven("claudine.runtime_kinds", &hidden, "agent/not-authorized", "unauthorized").contains("codex reported: `401 Unauthorized`."));
        let shown = from_runtime_kind("unauthorized", json!({"provider":"codex", "exit_code":1, "provider_message":"401 Unauthorized", "line_shown":true}), at()).unwrap();
        let rendered = proven("claudine.runtime_kinds", &shown, "agent/not-authorized", "unauthorized");
        assert!(rendered.contains("codex reported the problem in its output above.") && !rendered.contains("401"), "{rendered}");
        let missing = from_runtime_kind("model_missing", json!({"provider":"opencode", "property":"model", "env_vars":["OPENCODE_MODEL"]}), at()).unwrap();
        let rendered = proven("claudine.runtime_kinds", &missing, "agent/missing", "model_missing");
        assert_eq!(missing.facts().detail()["env_vars"], json!(["OPENCODE_MODEL"]));
        assert!(rendered.contains("opencode needs a model") && rendered.contains("- `OPENCODE_MODEL`"), "{rendered}");
    }

    /// A member of the wrong type would cost the event its message, so it
    /// is dropped rather than sent.
    #[test]
    fn a_runtime_fact_of_the_wrong_type_is_dropped() {
        let occurrence = from_runtime_kind("agent_failure", json!({"provider":7, "exit_code":"1", "line_shown":"yes", "provider_message":["x"]}), at()).unwrap();
        proven("claudine.runtime_kinds", &occurrence, "agent/exited", "agent_failure");
        assert_eq!(occurrence.facts().detail(), &json!({"reason":"agent_failure"}));
    }

    #[test]
    fn a_fraction_where_an_integer_is_declared_is_dropped() {
        let occurrence = from_runtime_kind("agent_failure", json!({"provider":"codex", "exit_code":1.5}), at()).unwrap();
        proven("claudine.runtime_kinds", &occurrence, "agent/exited", "agent_failure");
        assert_eq!(occurrence.facts().detail(), &json!({"reason":"agent_failure", "provider":"codex"}));
    }

    fn snapshot(code: &str, detail: Value) -> DiagnosticSnapshot {
        let mut snapshot = <DiagnosticSnapshot as DiagnosticSnapshotExt>::from_code(code, "prose rendered for the terminal".into()).unwrap();
        snapshot.detail = detail;
        snapshot
    }

    #[test]
    fn every_persisted_agent_and_session_code_restores_from_typed_facts_only() {
        for (native, code, reason) in [
            ("cap.plan_limit", "agent/plan-capped", "cap_plan_limit"),
            ("cap.rate_limit", "agent/rate-limited", "cap_rate_limit"),
            ("cap.billing", "agent/out-of-credit", "cap_billing"),
            ("auth.invalid", "agent/not-authorized", "auth_invalid"),
            ("auth.permission", "agent/not-authorized/forbidden", "auth_permission"),
            ("composition.model_required", "agent/missing", "composition_model_required"),
            ("provider.unavailable", "agent/not-installed", "provider_unavailable"),
            ("composition.provider_not_installed", "agent/not-installed", "composition_provider_not_installed"),
            ("provider.launch_failed", "agent/launch-failed", "provider_launch_failed"),
            ("provider.overlay_failed", "agent/launch-failed", "provider_overlay_failed"),
            ("provider.overlay_unsupported", "agent/unsupported", "provider_overlay_unsupported"),
            ("provider.exited", "agent/exited", "provider_exited"),
            ("provider.stream_error", "agent/malformed", "provider_stream_error"),
            ("provider.context_pressure", "session/context/low", "provider_context_pressure"),
            ("provider.incomplete_subagents", "session/incomplete", "provider_incomplete_subagents"),
            ("timeout.step_silence", "session/timed-out/silence", "timeout_step_silence"),
            ("timeout.wall_clock", "session/timed-out/wall-clock", "timeout_wall_clock"),
            ("runaway.exit_expression", "session/runaway/exit-pattern", "runaway_exit_expression"),
            ("runaway.repetition", "session/runaway/repeating", "runaway_repetition"),
            ("runaway.volume", "session/runaway/too-much-output", "runaway_volume"),
        ] {
            let restored = from_snapshot(&snapshot(native, json!({"provider":"claude", "reason":"legacy prose", "message":"more prose",
                "source_path":"/work/run.md", "exit_code":"1"}))).unwrap_or_else(|| panic!("{native} restores"));
            let rendered = proven("claudine.snapshots", &restored, code, reason);
            assert_eq!(restored.facts().detail(), &json!({"reason":reason, "provider":"claude"}), "{native}");
            assert!(!rendered.contains("prose"), "{native}: {rendered}");
        }
    }

    #[test]
    fn persisted_operands_restore_typed() {
        for (kind, code, limit_ms) in [("weekly", "agent/plan-capped/weekly", Some(604_800_000_i64)),
            ("five_hour", "agent/plan-capped/5-hour", Some(18_000_000)), ("monthly", "agent/plan-capped", None)] {
            let restored = from_snapshot(&snapshot("cap.plan_limit", json!({"limit_kind":kind, "reset_at":"2026-12-04T09:00:00Z"}))).unwrap();
            proven("claudine.snapshots", &restored, code, "cap_plan_limit");
            assert_eq!(restored.facts().detail().get("limit_ms").and_then(Value::as_i64), limit_ms);
            assert_eq!(restored.facts().detail()["reset_at"], "2026-12-04T09:00:00Z");
            assert!(restored.facts().detail().get("limit_kind").is_none());
        }
        let restored = from_snapshot(&snapshot("runaway.repetition", json!({"cycle_len":3, "repeats":12}))).unwrap();
        assert!(proven("claudine.snapshots", &restored, "session/runaway/repeating", "runaway_repetition").contains("a cycle of length 3 repeated 12 times"));
        let restored = from_snapshot(&snapshot("provider.incomplete_subagents", json!({"provider":"claude", "incomplete_count":2}))).unwrap();
        assert!(proven("claudine.snapshots", &restored, "session/incomplete", "provider_incomplete_subagents").contains("2 of its subagents were"));
    }

    /// An ambiguous or erased persisted code proves no category, whatever
    /// its message says.
    #[test]
    fn ambiguous_persisted_codes_stay_unclassified() {
        for native in ["composition.failed", "io.network", "io.read_failed"] {
            assert!(from_snapshot(&snapshot(native, json!({"reason":"the provider was rate limited and timed out"}))).is_none(), "{native}");
        }
    }

    #[test]
    fn claudine_agent_errors_send_their_variant_and_operands() {
        use crate::provider::Provider;
        use crate::provider_overlay::{OverlayReason, OverlayStage};
        let unavailable = ClaudineError::ProviderNotAvailable("codex".into());
        let occurrence = from_claudine_error(&unavailable);
        let rendered = proven("claudine.claudine_error.agents", &occurrence, "agent/not-installed", "provider_not_available");
        assert_eq!(occurrence.facts().detail(), &json!({"reason":"provider_not_available", "provider":"codex"}));
        assert!(rendered.contains("The `codex` provider is not installed.") && !rendered.contains(&unavailable.to_string()), "{rendered}");

        let (reason, stage) = (OverlayReason::Mcp, OverlayStage::McpInjection);
        let failed = ClaudineError::ProviderOverlayFailed { provider: Provider::Codex, reason, stage,
            source: std::io::Error::new(std::io::ErrorKind::PermissionDenied, "permission denied") };
        let occurrence = from_claudine_error(&failed);
        let rendered = proven("claudine.claudine_error.agents", &occurrence, "agent/launch-failed", "provider_overlay_failed");
        let detail = occurrence.facts().detail();
        assert_eq!((detail["provider"].as_str(), detail["operation"].as_str(), detail["os_error"].as_str()),
            (Some("codex"), Some("mcp_injection"), Some("permission denied")));
        assert_eq!(detail["activation"], <&'static str>::from(reason));
        assert!(rendered.contains("The operating system reported: `permission denied`.") && !rendered.contains(&failed.to_string()), "{rendered}");

        let unsupported = ClaudineError::ProviderOverlayUnsupported { provider: Provider::Codex, reason, selector: Some("CODEX_HOME"),
            next_action: "run without isolation".into() };
        let occurrence = from_claudine_error(&unsupported);
        let rendered = proven("claudine.claudine_error.agents", &occurrence, "agent/unsupported", "provider_overlay_unsupported");
        assert_eq!(occurrence.facts().detail()["selector"], "CODEX_HOME");
        assert!(rendered.contains("`CODEX_HOME` variable") && !rendered.contains("run without isolation"), "{rendered}");
    }
}

/// F2/L1: every real producer here of a `shell/*`, `system/*`,
/// `internal/bug`, or `session/interrupted` verdict sends a `reason` (or
/// `invariant`) token and only the facts its producer index claims, and the
/// shipped template writes the message.
mod runtime_proofs {
    use darkmatter::user_events::catalog::EventOccurrence;
    use darkmatter::user_events::producer_contracts::check_occurrence;

    use super::*;
    use crate::diagnostics::{DiagnosticSnapshot, DiagnosticSnapshotExt};
    use crate::harness::HarnessError;

    const FALLBACK: &str = "The message for this event could not be prepared.";
    const SECRET: &str = "sk-ant-api03-abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ1234567890abcdefghij";

    /// The finished message of an occurrence that claims `code` and names
    /// `token` (as `invariant` for `internal/bug`, else `reason`), satisfies
    /// `producer`, and carries no part of `native` as a fact.
    fn proven(producer: &str, occurrence: &EventOccurrence, code: &str, token: &str, native: &str) -> String {
        let detail = occurrence.facts().detail();
        assert_eq!(occurrence.facts().classification.as_str(), code, "{detail:#}");
        let key = if code == "internal/bug" { "invariant" } else { "reason" };
        assert_eq!(detail[key], token, "{code}: {detail:#}");
        check_occurrence(producer, occurrence).unwrap_or_else(|mismatch| panic!("{code}: {mismatch}"));
        let event = occurrence.finished();
        assert_ne!(event.title(), code, "the title fell back to the bare code");
        assert_ne!(event.message(), FALLBACK, "{code}: {:#?}", event.facts());
        for prose in [native, "Provider signal:", "The run reported"] {
            assert!(prose.is_empty() || !detail.to_string().contains(prose), "native prose is a fact: {detail:#}");
        }
        // The message is Markdown; its escapes are dropped so a test reads prose.
        event.message().replace('\\', "")
    }

    #[test]
    fn an_overloaded_or_exhausted_provider_is_an_error_response_only_with_a_status() {
        for (signal, code, reason, phrase) in [
            (SignalEvent::ProviderOverloaded { status_code: Some(529), message: Some("Overloaded".into()) },
                "system/network/error-response", "provider_overloaded", "is overloaded and refused the request (HTTP status 529)"),
            (SignalEvent::ProviderOverloaded { status_code: None, message: None },
                "system/network/failed", "provider_overloaded", "is at capacity and did not answer the request"),
            (SignalEvent::RetriesExhausted { status_code: Some(503), attempts: Some(4), message: None },
                "system/network/error-response", "retries_exhausted", "kept refusing the request until the retries ran out (HTTP status 503) (attempts: 4)"),
            (SignalEvent::RetriesExhausted { status_code: None, attempts: Some(3), message: Some("gave up".into()) },
                "system/network/failed", "retries_exhausted", "kept failing until the retries ran out (attempts: 3)"),
        ] {
            let occurrence = from_signal(&signal, Some("claude"), at()).unwrap();
            let message = proven("claudine.signals.runtime", &occurrence, code, reason, "");
            assert!(message.contains(&format!("claude's service {phrase}")), "{message}");
            let detail = occurrence.facts().detail();
            let quoted = match &signal {
                SignalEvent::ProviderOverloaded { message, .. } | SignalEvent::RetriesExhausted { message, .. } => message.clone(),
                _ => unreachable!(),
            };
            assert_eq!(detail.get("provider_message").and_then(Value::as_str), quoted.as_deref());
            assert_eq!(message.contains("claude reported:"), quoted.is_some(), "{message}");
            assert_eq!(detail.get("status_code").is_some(), code.ends_with("error-response"));
        }
    }

    #[test]
    fn a_permission_signal_names_its_operation_and_masks_the_provider() {
        for (signal, code, reason, operation, remedy) in [
            (SignalEvent::PermissionDeniedRead { path: Some("private/input.md".into()), message: Some(format!("denied {SECRET}")) },
                "system/file/not-readable", "permission_denied_read", "read", "Grant this user read permission on the file"),
            (SignalEvent::PermissionDeniedWrite { path: Some("private/output.md".into()), message: None },
                "system/file/not-writable", "permission_denied_write", "write", "Grant this user write permission on it"),
        ] {
            let occurrence = from_signal(&signal, Some("claude"), at()).unwrap();
            let message = proven("claudine.signals.runtime", &occurrence, code, reason, "");
            let detail = occurrence.facts().detail();
            assert_eq!(detail["operation"], operation);
            assert!(message.contains(detail["path"].as_str().unwrap()) && message.contains(remedy), "{message}");
            if let Some(quoted) = detail.get("provider_message").and_then(Value::as_str) {
                assert!(quoted.starts_with("denied ") && !quoted.contains("abcdefghijklmnopqrstuvwxyz"), "{quoted}");
                assert!(!message.contains("abcdefghijklmnopqrstuvwxyz"), "{message}");
            }
        }
    }

    #[test]
    fn an_interruption_names_its_kind_and_quotes_the_provider_when_it_spoke() {
        for message in [None, Some("Request interrupted by user")] {
            let signal = SignalEvent::Interrupted { message: message.map(str::to_owned) };
            let occurrence = from_signal(&signal, Some("claude"), at()).unwrap();
            let rendered = proven("claudine.signals.runtime", &occurrence, "session/interrupted", "interrupted", "");
            assert!(rendered.contains("The claude session was interrupted before it finished."), "{rendered}");
            assert_eq!(occurrence.facts().detail().get("provider_message").and_then(Value::as_str), message);
            assert_eq!(rendered.contains("claude reported: Request interrupted by user"), message.is_some(), "{rendered}");

            let detail = json!({"provider":"codex", "reason":"The provider exited with code 130.", "provider_message":message, "exit_code":130});
            let occurrence = from_runtime_kind("interrupted", detail, at()).unwrap();
            let rendered = proven("claudine.runtime_kinds.runtime", &occurrence, "session/interrupted", "interrupted", "exited with code");
            assert!(rendered.contains("The codex session was interrupted") && rendered.contains("codex exited with code 130."), "{rendered}");
            assert_eq!(occurrence.facts().detail()["exit_code"], 130);
            assert_eq!(occurrence.facts().detail().get("provider_message").and_then(Value::as_str), message);
        }
    }

    #[test]
    fn network_runtime_kinds_name_themselves_and_drop_the_reason_sentence() {
        for (kind, phrase) in [("capacity_limit", "is at capacity and did not answer the request"), ("api_failure", "failed to answer the request")] {
            let detail = json!({"provider":"claude", "reason":"API Error: 500 upstream", "provider_message":format!("API Error {SECRET}"),
                "operation":"provider-request", "exit_code":1, "model":"opus"});
            let occurrence = from_runtime_kind(kind, detail, at()).unwrap();
            let message = proven("claudine.runtime_kinds.runtime", &occurrence, "system/network/failed", kind, "upstream");
            assert!(message.contains(&format!("claude's service {phrase}")), "{message}");
            assert!(!message.contains("abcdefghijklmnopqrstuvwxyz"), "{message}");
            assert_eq!(occurrence.facts().detail()["operation"], "provider-request");
            assert_eq!(occurrence.facts().detail()["exit_code"], 1);
            assert!(occurrence.facts().detail().get("model").is_none(), "the template declares no model");
            assert!(message.contains("claude exited with code 1."), "{message}");
            assert_eq!(occurrence.facts().disposition, Some(EventDisposition::Transient));

            let bare = from_runtime_kind(kind, json!({}), at()).unwrap();
            assert_eq!(bare.facts().detail(), &json!({"reason":kind}));
            assert!(proven("claudine.runtime_kinds.runtime", &bare, "system/network/failed", kind, "").contains("The provider's service"));
        }
    }

    fn snapshot(code: &str, detail: Value) -> DiagnosticSnapshot {
        let mut snapshot = <DiagnosticSnapshot as DiagnosticSnapshotExt>::from_code(code, "prose rendered for the terminal".into()).unwrap();
        snapshot.detail = detail;
        snapshot
    }

    #[test]
    fn persisted_file_and_interruption_codes_restore_from_typed_facts_only() {
        for (native, operation, code, reason) in [
            ("io.permission_denied", Some("read"), "system/file/not-readable", "io_permission_denied"),
            ("io.permission_denied", Some("write"), "system/file/not-writable", "io_permission_denied"),
            ("io.permission_denied", Some("find"), "system/file/not-allowed", "io_permission_denied"),
            ("io.permission_denied", None, "system/file/not-allowed", "io_permission_denied"),
            ("io.read_failed", Some("read"), "system/file/not-readable", "io_read_failed"),
            ("io.write_failed", None, "system/file/not-writable", "io_write_failed"),
            ("provider.interrupted", None, "session/interrupted", "provider_interrupted"),
        ] {
            let mut detail = json!({"path":"/work/notes.md", "provider":"claude", "reason":"legacy prose", "message":"more prose", "signal":"SIGINT"});
            if let Some(operation) = operation { detail["operation"] = operation.into(); }
            let restored = from_snapshot(&snapshot(native, detail)).unwrap_or_else(|| panic!("{native} restores"));
            let rendered = proven("claudine.snapshots.runtime", &restored, code, reason, "prose");
            assert!(!rendered.contains("prose"), "{native}: {rendered}");
            let kept = restored.facts().detail();
            assert_eq!(kept.get("operation").and_then(Value::as_str), operation);
            assert_eq!(kept["provider"], "claude");
            if code == "session/interrupted" {
                assert_eq!(kept["signal"], "SIGINT");
                assert!(rendered.contains("The claude session was interrupted by SIGINT"), "{rendered}");
            } else {
                assert_eq!(kept["path"], "/work/notes.md");
                assert!(kept.get("signal").is_none());
                assert!(rendered.contains("/work/notes.md"), "{rendered}");
            }
        }
    }

    #[test]
    fn an_ambiguous_persisted_file_code_stays_unclassified() {
        for (native, detail) in [
            ("io.read_failed", json!({"path":"/work/example", "reason":"could not write the file: permission denied"})),
            ("io.read_failed", json!({"operation":"resolve"})),
            ("io.network", json!({"url":"https://example.test/", "reason":"timed out"})),
            ("internal.bug", json!({"reason":"a shell command timed out"})),
        ] {
            assert!(from_snapshot(&snapshot(native, detail)).is_none(), "{native}");
        }
    }

    #[test]
    fn library_io_failures_quote_the_operating_system_and_never_claudine() {
        use crate::error::ConfigCause;
        let io = |kind, text: &str| std::io::Error::new(kind, text.to_string());
        let denied = ClaudineError::Io(io(std::io::ErrorKind::PermissionDenied, "permission denied (os error 13)"));
        let occurrence = from_claudine_error(&denied);
        let message = proven("claudine.claudine_error.runtime", &occurrence, "system/file/not-allowed", "io_error", "I/O error");
        assert_eq!(occurrence.facts().detail()["io_kind"], "permission_denied");
        assert!(message.contains("The operating system reported: `permission denied (os error 13)`") && message.contains("Grant this user permission"), "{message}");

        let absent = ClaudineError::Io(io(std::io::ErrorKind::NotFound, "no such file (os error 2)"));
        let message = proven("claudine.claudine_error.runtime", &from_claudine_error(&absent), "system/file/not-readable", "io_error", "I/O error");
        assert!(message.contains("A file could not be read.") && message.contains("`no such file (os error 2)`"), "{message}");

        let config = ClaudineError::ConfigValidationWithCause { message: "could not read hooks.json".into(),
            source: ConfigCause::Read(io(std::io::ErrorKind::NotFound, "no such file (os error 2)")) };
        let message = proven("claudine.claudine_error.runtime", &from_claudine_error(&config), "system/file/not-readable", "config_read", "hooks.json");
        assert!(message.contains("A configuration file could not be read."), "{message}");

        let database = ClaudineError::Sqlite(rusqlite::Error::InvalidQuery);
        let message = proven("claudine.claudine_error.runtime", &from_claudine_error(&database), "system/file/not-readable", "database_failed", "SQLite");
        assert!(message.contains("Claudine's database could not be read (the query step failed).") && message.contains("~/.claudine"), "{message}");
        let query = from_claudine_error(&database);
        assert_eq!((&query.facts().detail()["operation"], &query.facts().detail()["database_error"]),
            (&json!("query"), &json!(rusqlite::Error::InvalidQuery.to_string())));
        let unopened = ClaudineError::Sqlite(rusqlite::Error::SqliteFailure(
            rusqlite::ffi::Error { code: rusqlite::ErrorCode::CannotOpen, extended_code: 14 }, Some("unable to open database file".into())));
        let unopened = from_claudine_error(&unopened);
        assert_eq!(unopened.facts().detail()["operation"], "open");
        assert!(unopened.facts().detail()["database_error"].as_str().unwrap().contains("unable to open database file"));
        assert!(unopened.finished().message().contains("SQLite reported: `unable to open database file`"), "{}", unopened.finished().message());

        let path = |argument: &str| {
            let cause = simplified_schema::PropertyPath::parse(argument).unwrap_err();
            from_claudine_error(&ClaudineError::ConfigValidationWithCause { message: "bad path".into(), source: ConfigCause::Path(cause) })
        };
        let (middle, trailing) = (path("a..b"), path("hooks."));
        assert_eq!((&middle.facts().detail()["path"], &middle.facts().detail()["position"]), (&json!("a..b"), &json!(1)));
        assert_eq!((&trailing.facts().detail()["path"], &trailing.facts().detail()["position"]), (&json!("hooks."), &json!(1)));
        for occurrence in [&middle, &trailing] {
            assert_eq!(occurrence.facts().classification.as_str(), "config/malformed-path");
            assert_eq!(occurrence.facts().detail()["path_fault"], "empty_segment");
            darkmatter::user_events::producer_contracts::check_occurrence("claudine.claudine_error", occurrence).unwrap();
        }
        assert!(middle.finished().message().contains("has an empty segment at position 1") && middle.finished().message().contains("`a..b`"), "{}", middle.finished().message());

        let detection = ClaudineError::LaunchContextDetection(std::sync::Arc::new(sniff::SniffError::NotARepository("/no/such/repo".into())));
        let occurrence = from_claudine_error(&detection);
        let message = proven("claudine.claudine_error.runtime", &occurrence, "system/file/not-readable", "not_in_repository", "Not a git repository");
        assert_eq!(occurrence.facts().detail()["operation"], "discover-repository");
        assert!(message.contains("`/no/such/repo` could not be read") && message.contains("The launch directory is not inside a repository."), "{message}");
        let unreadable = ClaudineError::LaunchContextDetection(std::sync::Arc::new(sniff::SniffError::Io(io(std::io::ErrorKind::PermissionDenied, "denied (os error 13)"))));
        let message = proven("claudine.claudine_error.runtime", &from_claudine_error(&unreadable), "system/file/not-readable", "launch_repository_unreadable", "IO error");
        assert!(message.contains("The repository around the launch directory could not be read") && message.contains("`denied (os error 13)`"), "{message}");
        let git = ClaudineError::LaunchContextDetection(std::sync::Arc::new(sniff::SniffError::Git { operation: "discover",
            source: "bad config at line 1".into() }));
        let message = proven("claudine.claudine_error.runtime", &from_claudine_error(&git), "system/file/not-readable", "launch_repository_unreadable", "Git error");
        assert!(message.contains("Git reported: `bad config at line 1`"), "{message}");

        let reference = ClaudineError::SystemPromptFileUnresolvable { reference: "./system.md".into(),
            source: Box::new(biscuit_file::FileReferenceError::Io { path: "/work/system.md".into(), source: io(std::io::ErrorKind::PermissionDenied, "denied") }) };
        let occurrence = from_claudine_error(&reference);
        let message = proven("claudine.claudine_error.runtime", &occurrence, "system/file/not-readable", "invalid_file_reference", "could not be resolved");
        assert_eq!((occurrence.facts().detail()["reference"].as_str(), occurrence.facts().detail()["via"].as_str()), (Some("./system.md"), Some("caller")));
        assert!(message.contains("A reference names `./system.md`, which could not be read.") && message.contains("the caller"), "{message}");

        use crate::child_environment::ChildEnvironmentError;
        let launch = ChildEnvironmentError::CurrentDirectory { source: std::sync::Arc::new(io(std::io::ErrorKind::NotFound, "entry directory was removed")) };
        let message = proven("claudine.claudine_error.runtime", &selected(&launch).unwrap(), "system/file/not-readable", "launch_directory_unreadable", "failed to capture");
        assert!(message.contains("The directory the command was run in could not be read.") && message.contains("`entry directory was removed`")
            && message.contains("Run the command from a directory that exists"), "{message}");
    }

    #[test]
    fn library_write_failures_name_what_was_not_saved() {
        use darkmatter::config::write::ConfigWriteError;
        let changed = ClaudineError::ConfigWrite { path: "/home/dev/.claudine/config.yaml".into(),
            source: Box::new(ConfigWriteError::Changed { path: "/home/dev/.claudine/config.yaml".into() }) };
        let occurrence = from_claudine_error(&changed);
        let message = proven("claudine.claudine_error.runtime", &occurrence, "system/file/not-writable", "config_write", "was not saved:");
        assert_eq!(occurrence.facts().detail()["write_failure"], "changed");
        assert!(occurrence.facts().detail().get("os_error").is_none());
        assert!(message.contains("The configuration `/home/dev/.claudine/config.yaml` was not saved, because the file changed after it was read"), "{message}");

        let locked = ClaudineError::LockError { path: "/home/dev/.claudine/config.yaml".into() };
        let occurrence = from_claudine_error(&locked);
        let message = proven("claudine.claudine_error.runtime", &occurrence, "system/file/not-writable", "config_write", "lock timeout on");
        assert_eq!(occurrence.facts().detail()["write_failure"], "lock_timeout");
        assert!(message.contains("another writer held the file for too long"), "{message}");

        for source in [None, Some(std::io::Error::new(std::io::ErrorKind::PermissionDenied, "denied (os error 13)"))] {
            let quoted = source.is_some();
            let policy = ClaudineError::PolicyApplyFailed { path: "/work/.claude/settings.json".into(), message: "the plan was rejected".into(), source };
            let occurrence = from_claudine_error(&policy);
            let message = proven("claudine.claudine_error.runtime", &occurrence, "system/file/not-writable", "policy_io", "the plan was rejected");
            assert!(message.contains("`/work/.claude/settings.json` could not be written."), "{message}");
            assert_eq!(message.contains("The operating system reported: `denied (os error 13)`"), quoted, "{message}");
            assert_eq!(occurrence.facts().detail().get("io_kind").and_then(Value::as_str), quoted.then_some("permission_denied"));
        }

        let linking = ClaudineError::LinkingError(crate::error::Refusal::of(crate::error::Check::LinkDestinationWithoutParent).text("dest has no parent"));
        let message = proven("claudine.claudine_error.runtime", &from_claudine_error(&linking), "system/file/not-writable", "linking_failed", "dest has no parent");
        assert!(message.contains("would be linked has no parent folder"), "{message}");
        assert_eq!(from_claudine_error(&linking).facts().detail()["rule"], "link_destination_without_parent");
    }

    #[test]
    fn a_request_that_could_not_be_built_is_a_failed_request_without_a_status() {
        let error = ClaudineError::HttpError(reqwest::Client::new().get("not a url").build().unwrap_err());
        let occurrence = from_claudine_error(&error);
        let message = proven("claudine.claudine_error.runtime", &occurrence, "system/network/failed", "request_failed", "HTTP error");
        assert_eq!(occurrence.facts().detail(), &json!({"reason":"request_failed", "operation":"request"}));
        assert!(message.contains("A request failed before a complete response arrived."), "{message}");
    }

    #[test]
    fn library_internal_failures_name_the_check_and_never_their_sentence() {
        for (error, invariant, operation) in [
            (ClaudineError::TemplateError("mapper field not found: tool_name".into()), "dispatch_template_failed", "dispatch"),
            (ClaudineError::ReportingPathUnavailable("home directory is not available".into()), "reporting_path_unavailable", "reporting"),
        ] {
            let occurrence = from_claudine_error(&error);
            let message = proven("claudine.claudine_error.runtime", &occurrence, "internal/bug", invariant, &error.to_string());
            assert_eq!(occurrence.facts().detail(), &json!({"invariant":invariant, "operation":operation}));
            assert!(message.contains(&format!("its `{invariant}` check failed during `{operation}`")), "{message}");
            assert_eq!(occurrence.finished().title(), format!("Internal Error: {invariant}"));
        }
    }

    fn elapsed() -> tokio::time::error::Elapsed {
        tokio::runtime::Builder::new_current_thread().enable_time().build().unwrap().block_on(async {
            tokio::time::timeout(std::time::Duration::from_millis(1), std::future::pending::<()>()).await.unwrap_err()
        })
    }

    #[test]
    fn a_shell_execution_failure_names_its_stage_and_a_timeout_its_limit() {
        use crate::harness::error::ShellExecCause;
        let failed = |source| HarnessError::ShellCommandExecutionFailed { command: format!("deploy --token {SECRET}"), detail: "native detail sentence".into(), source };
        for (source, code, reason, phrase) in [
            (ShellExecCause::Which(which::Error::CannotFindBinaryPath), "shell/failed", "command_not_found", "names a program that was not found"),
            (ShellExecCause::Spawn(std::io::Error::other("exec format error")), "shell/failed", "spawn_failed", "could not be started. The operating system reported: `exec format error`"),
            (ShellExecCause::Wait(std::io::Error::other("no child processes")), "shell/failed", "wait_failed", "waiting for it to finish failed. The operating system reported: `no child processes`"),
            (ShellExecCause::Timeout { limit: std::time::Duration::from_secs(30), source: elapsed() }, "shell/timed-out", "timeout", "after its time limit of 30000 ms"),
        ] {
            let error = failed(source);
            let occurrence = from_harness_error(&error);
            let message = proven("claudine.harness_error", &occurrence, code, reason, "native detail sentence");
            assert!(message.contains(phrase), "{message}");
            let command = occurrence.facts().detail()["command"].as_str().unwrap();
            assert!(command.starts_with("deploy --token ") && !command.contains("abcdefghijklmnopqrstuvwxyz"), "{command}");
            assert_eq!(occurrence.facts().detail().get("timeout_ms").and_then(Value::as_u64), (code == "shell/timed-out").then_some(30_000));
        }
    }

    #[test]
    fn shell_approval_refusals_name_why_the_command_did_not_run() {
        for (error, code, reason, phrase) in [
            (HarnessError::ShellApprovalUnavailable { command: "git push".into() }, "shell/not-approved/non-interactive", "approval_required", "needs approval, and this run could not ask for it"),
            (HarnessError::ShellCommandDenied { command: "git push".into() }, "shell/not-approved/rejected", "denied", "was denied when approval was asked for"),
            (HarnessError::ShellCommandBlacklisted { command: "git push".into(), reason: "the blacklist's own sentence".into() }, "shell/not-approved/rejected", "blacklisted", "is on the built-in list of dangerous commands"),
        ] {
            let occurrence = from_harness_error(&error);
            let message = proven("claudine.harness_error", &occurrence, code, reason, "the blacklist's own sentence");
            assert_eq!(occurrence.facts().detail(), &json!({"reason":reason, "command":"git push"}));
            assert!(message.contains("The shell command `git push`") && message.contains(phrase), "{message}");
        }
    }

    #[test]
    fn an_unreadable_file_reference_keeps_its_reference_and_resolver_class() {
        let error = HarnessError::FileReferenceUnresolvable { reference: "./notes.md".into(), source_path: None, resolution: None,
            source: Box::new(biscuit_file::FileReferenceError::Io { path: "/work/notes.md".into(), source: std::io::Error::other("denied") }) };
        let occurrence = from_harness_error(&error);
        let message = proven("claudine.harness_error", &occurrence, "system/file/not-readable", "invalid_file_reference", "could not resolve");
        assert_eq!(occurrence.facts().detail()["reference"], "./notes.md");
        assert!(occurrence.facts().detail()["failure"].is_string());
        assert!(message.contains("A reference names `./notes.md`, which could not be read."), "{message}");
    }

    /// The audit's parse failure keeps the verdict Darkmatter's shell
    /// producer gave its typed source.
    #[test]
    fn a_shell_audit_parse_failure_takes_its_sources_verdict() {
        let error = crate::harness::audit::collect_auditable_commands(Some("::shell \"unterminated\n")).unwrap_err();
        assert!(matches!(error, HarnessError::ShellAuditParseError { .. }), "{error:?}");
        let occurrence = from_harness_error(&error);
        assert_eq!(occurrence.facts().classification.as_str(), "shell/malformed");
        assert_eq!(occurrence.facts().app, EventApp::Claudine);
        check_occurrence("darkmatter.execution.shell", &occurrence).unwrap();
        assert_eq!(occurrence.facts().detail()["reason"], "parse_directive");
        assert_ne!(occurrence.finished().message(), FALLBACK);
    }

    /// A capture with no typed source reads as its template's sentence,
    /// never as the bare token.
    #[test]
    fn a_captured_occurrence_without_a_source_displays_its_message() {
        let occurrence = from_harness_error(&HarnessError::ShellCommandDenied { command: "git push".into() });
        let shown = CapturedOccurrence::new(occurrence).to_string().replace('\\', "");
        assert!(shown.contains("The shell command `git push` was denied"), "{shown}");
        let sourced = CapturedOccurrence::new(from_claudine_error(&ClaudineError::LinkingError(crate::error::Refusal::of(crate::error::Check::LinkDestinationWithoutParent).text("dest has no parent"))))
            .with_source(ClaudineError::LinkingError(crate::error::Refusal::of(crate::error::Check::LinkDestinationWithoutParent).text("dest has no parent")));
        assert_eq!(sourced.to_string(), "linking error: dest has no parent");
    }
}

/// Refusals raised by the real configuration and policy checks send the check
/// they failed and its operands; two causes differ in facts and in message,
/// and none sends the text the check composed.
#[test]
fn a_configuration_refusal_sends_the_check_it_failed() {
    use crate::error::UnsupportedPolicyChange;
    use crate::provider::Provider;
    let directory = tempfile::tempdir().unwrap();
    let missing = directory.path().join("absent-tool").to_string_lossy().into_owned();
    let steer = |raw: &str| crate::steering::automatic::parse_auto_steer(std::ffi::OsStr::new(raw)).unwrap_err();
    let cases: Vec<(ClaudineError, &str, &str, &str, &str)> = vec![
        (steer("maybe"), "claudine.claudine_error", "config/invalid-value", "env_switch_invalid", "is `maybe`, which is not an on/off value"),
        (steer(""), "claudine.claudine_error", "config/invalid-value", "env_switch_invalid", "is empty or is not Unicode text"),
        (crate::actions::bash_executor::validate_command(&missing).unwrap_err(), "claudine.claudine_error", "config/invalid-value",
            "command_missing", "No program exists at"),
        (crate::actions::bash_executor::validate_command("no-such-program-a1b2c3").unwrap_err(), "claudine.claudine_error", "config/invalid-value",
            "command_not_on_path", "`no-such-program-a1b2c3` is not on `PATH`"),
        (ClaudineError::PolicyUnsupportedMutation { provider: Provider::Codex, op: "AllowDomain(\"x\")".into(), kind: UnsupportedPolicyChange::Operation },
            "claudine.claudine_error.commands", "command/invalid-value", "operation", "settings cannot express this policy change"),
        (ClaudineError::PolicyUnsupportedMutation { provider: Provider::Codex, op: "LocalOverride target is not supported".into(),
            kind: UnsupportedPolicyChange::LocalOverrideTarget },
            "claudine.claudine_error.commands", "command/invalid-value", "local_override_target", "has no local override file"),
    ];
    let mut seen: Vec<(serde_json::Value, String)> = Vec::new();
    for (error, producer, code, rule, sentence) in cases {
        let occurrence = from_claudine_error(&error);
        let reason = occurrence.facts().detail()["reason"].as_str().unwrap().to_string();
        let event = config_proven(producer, &occurrence, code, &reason);
        assert_eq!(event["detail"]["rule"], rule, "{event:#}");
        let message = event["message"].as_str().unwrap().to_string();
        assert!(message.contains(sentence), "{rule}: {message}");
        let native = error.to_string();
        let inner = native.rsplit(": ").next().unwrap();
        assert!(!message.contains(inner) && !event["detail"].to_string().contains(inner), "{rule} sends the native text `{inner}`: {event:#}");
        assert!(seen.iter().all(|(detail, text)| *detail != event["detail"] && *text != message), "{rule} repeats an earlier case");
        seen.push((event["detail"].clone(), message));
    }
}

/// A configuration refused after its schema passed still names the rule it
/// broke, through the same entry points a save and a load use.
#[test]
fn a_semantic_configuration_refusal_names_its_rule() {
    use crate::config::schema::ConfigScope;
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("config.yaml");
    let refused = crate::config::persist::validate_config_text("messenger:\n    active_config: absent\n", &path, ConfigScope::User).unwrap_err();
    let ClaudineError::ConfigInvalid { problems } = &refused else { panic!("{refused:?}") };
    let event = config_proven("claudine.config_problem", &from_config_problem(&problems[0], at()), "config/invalid-value", "invalid_setting");
    assert_eq!(event["detail"]["rule"], "messenger_active_unknown", "{event:#}");
    assert_eq!(event["detail"]["name"], "absent");
    let message = event["message"].as_str().unwrap();
    assert!(message.contains("`absent` is not among the configurations"), "{message}");
    assert!(!message.contains(&problems[0].message) && !event["detail"].to_string().contains(&problems[0].message), "{event:#}");

    let unread = serde_json::from_value::<u8>(serde_json::json!("text")).unwrap_err();
    let mut problem = crate::config::load::ConfigProblem::whole(Some(&path), crate::config::load::ConfigProblemKind::InvalidSetting, "x");
    problem.rule = Some(crate::config::load::ConfigRule::TypedRead);
    problem.parser_message = Some(unread.to_string());
    let typed = config_proven("claudine.config_problem", &from_config_problem(&problem, at()), "config/invalid-value", "invalid_setting");
    assert_eq!(typed["detail"]["rule"], "typed_read");
    assert_ne!(typed["message"], event["message"]);
}
