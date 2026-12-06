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

#[test]
fn malformed_url_has_its_own_command_classification() {
    let error = ClaudineError::UrlError(url::Url::parse("://bad").unwrap_err());
    let occurrence = from_claudine_error(&error);
    assert_eq!(occurrence.facts().classification.as_str(), "command/malformed-url");
    assert_eq!(error.code(), "io.network");
}


#[test]
fn runtime_guards_keep_narrow_classification_and_original_detail() {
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
        ("output_missing", "output/missing"),
        ("output_empty", "output/empty"),
        ("output_unchanged", "output/unchanged"),
        ("output_invalid", "output/invalid-value"),
        ("changes_missing", "changes/missing"),
        ("changes_unexpected", "changes/unexpected"),
    ] {
        let event = from_runtime_kind(kind, json!({"provider":"claude", "reason":"typed guard"}), at()).unwrap();
        let value = serde_json::to_value(event.finished()).unwrap();
        assert_eq!(value["code"], code);
        assert_eq!(value["detail"]["reason"], "typed guard");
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
fn runtime_reason_redaction_preserves_classification() {
    let event = from_runtime_kind("agent_failure", json!({"reason":"bad sk-ant-api03-abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ1234567890abcdefghij"}), at()).unwrap();
    assert_eq!(event.facts().classification.as_str(), "agent/exited");
    let reason = event.facts().detail()["reason"].as_str().unwrap();
    assert!(!reason.contains("abcdefghijklmnopqrstuvwxyz"));
}

#[test]
fn snapshots_keep_exact_codes_and_refuse_erased_catchalls() {
    use crate::diagnostics::{DiagnosticSnapshot, DiagnosticSnapshotExt};
    let mut snapshot = <DiagnosticSnapshot as DiagnosticSnapshotExt>::from_code("cap.plan_limit", "account window".into()).unwrap();
    snapshot.detail["provider"] = "claude".into();
    snapshot.detail["limit_kind"] = "weekly".into();
    let event = from_snapshot(&snapshot).unwrap();
    assert_eq!(event.facts().classification.as_str(), "agent/plan-capped/weekly");
    assert_eq!(event.facts().detail()["limit_kind"], "weekly");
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
    let problems = vec![ConfigProblem { file: Some(std::path::PathBuf::from("config.yaml")), pointer: "/bad".into(), line: Some(3), column: Some(2), message: "one YAML document required".into(), kind: ConfigProblemKind::Syntax, parser_message: None }];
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
        line: Some(2), column: Some(1), message: "Claudine's own prose".into(), kind, parser_message: None };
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
        (ClaudineError::ConfigValidation("some prose".into()), "config/invalid-value", "config_validation"),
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
    let event = from_claudine_error(&ClaudineError::ConfigValidation("an exit-expression entry has an empty `patterns` list".into()));
    assert_eq!(event.facts().detail()["description"], "an exit-expression entry has an empty `patterns` list");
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
    let reserved = tokio::net::TcpSocket::new_v4().unwrap();
    reserved.bind("127.0.0.1:0".parse().unwrap()).unwrap();
    let address = reserved.local_addr().unwrap();
    // Windows retries the loopback connection before reporting refusal.
    let client = reqwest::Client::builder().no_proxy().connect_timeout(std::time::Duration::from_secs(10)).build().unwrap();
    let error = client.get(format!("http://{address}/")).send().await.unwrap_err();
    drop(reserved);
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
            assert!(value["detail"]["reason"].as_str().unwrap().contains("entry directory was removed"));
        }
    }
}

#[test]
fn signal_entries_retain_input_reason_and_repetition_stop_evidence() {
    let message = "could not read the requested file: permission denied";
    let event = from_signal(&SignalEvent::HumanInputRequested { prompt: Some(message.into()) }, Some("codex"), at()).unwrap();
    assert!(event.finished().message().contains(message));
    let event = from_signal(&SignalEvent::RunawayRepetition { cycle_len: 1, repeats: 30 }, Some("codex"), at()).unwrap();
    assert!(event.finished().message().contains("runaway repetition detected (cycle length 1, 30 repeats)"));
    assert_eq!(event.facts().detail()["cycle_len"], 1);
    assert_eq!(event.facts().detail()["repeats"], 30);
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

    #[test]
    fn harness_parameter_failures_send_tokens() {
        let cases = [
            (HarnessError::InvalidFrontmatter { source_path: "prompt.md".into(), property: "timeout".into(), detail: "expected a mapping".into() }, "parameters/invalid-type", "invalid_frontmatter"),
            (HarnessError::InvalidTimeout { source_path: "prompt.md".into(), raw: "soon".into(), detail: "not a duration".into() }, "parameters/invalid-value", "invalid_timeout"),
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
