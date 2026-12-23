use super::*;
use crate::commands::wrap::profile::{ConfiguredModel, ModelSource};

/// A failed exit whose stderr (not yet shown to the user) is `stderr`.
fn stderr_exit(exit_code: i32, stderr: &str) -> NativeExit {
    NativeExit::new(exit_code, ProcessTermination::Completed).with_stderr(stderr, false)
}

fn cause(exit: &NativeExit) -> Option<NativeCliCause> {
    classify_native_exit(exit).map(|classified| classified.cause)
}

fn tail(implicit: &[&str]) -> ProviderTail {
    ProviderTail::new(implicit.iter().map(|arg| arg.to_string()).collect(), None)
}

fn report(provider: Provider, exit: &NativeExit, tail: &ProviderTail) -> NativeExitReport {
    AgentErrorReport::for_native_exit(provider, exit, tail, None)
}

// ── Classification: precedence and signatures ──

#[test]
fn termination_decides_before_any_text() {
    let rejection = "error: unexpected argument '--x' found";
    for (termination, expected) in [
        (ProcessTermination::Interrupted, NativeCliCause::Interrupted),
        (ProcessTermination::TimedOut, NativeCliCause::TimedOut),
        (ProcessTermination::LaunchFailed, NativeCliCause::MissingBinary),
    ] {
        let exit = NativeExit::new(1, termination).with_stderr(rejection, false);
        assert_eq!(cause(&exit), Some(expected), "{termination:?}");
    }
    assert_eq!(cause(&stderr_exit(130, rejection)), Some(NativeCliCause::Interrupted));
    assert_eq!(cause(&stderr_exit(143, rejection)), Some(NativeCliCause::Interrupted));
}

#[test]
fn a_successful_exit_or_missing_evidence_is_unclassified() {
    let rejection = "error: unexpected argument '--x' found";
    assert_eq!(cause(&stderr_exit(0, rejection)), None);
    assert_eq!(cause(&NativeExit::new(2, ProcessTermination::Completed)), None);
}

/// Each signature with a positive fixture and a near miss that must not take
/// it, in precedence order.
#[test]
fn every_signature_has_a_positive_and_a_near_miss() {
    let rows: &[(&str, i32, Option<NativeCliCause>)] = &[
        // Missing binary needs exit 127 as well as the text.
        ("sh: codex: command not found", 127, Some(NativeCliCause::MissingBinary)),
        ("error: file not found: plan.md", 1, None),
        // Authentication / permission.
        ("Error: authentication failed: invalid api key", 1, Some(NativeCliCause::AuthOrPermission)),
        ("error: permission denied (os error 13)", 1, Some(NativeCliCause::AuthOrPermission)),
        ("401 Unauthorized", 1, Some(NativeCliCause::AuthOrPermission)),
        (
            "error: unexpected argument '--authentication-mode' found",
            2,
            Some(NativeCliCause::ArgumentRejected { switch: Some("--authentication-mode".into()) }),
        ),
        // API failure (case-sensitive provider prefix).
        ("API Error: 529 overloaded", 1, Some(NativeCliCause::ApiFailure)),
        ("note: no api error: retrying", 1, None),
        // Model not found.
        ("ProviderModelNotFoundError: x", 1, Some(NativeCliCause::ModelNotFound { suggestions: None })),
        ("warning: using the default model", 1, None),
        // Argument rejection.
        (
            "error: unrecognized arguments: --nope",
            2,
            Some(NativeCliCause::ArgumentRejected { switch: Some("--nope".into()) }),
        ),
        ("error: unknown flag: --zz", 2, Some(NativeCliCause::ArgumentRejected { switch: Some("--zz".into()) })),
        (
            "error: unknown option '-q'",
            2,
            Some(NativeCliCause::ArgumentRejected { switch: Some("-q".into()) }),
        ),
        ("error: unexpected argument found", 2, Some(NativeCliCause::ArgumentRejected { switch: None })),
        // The broad phrase is not a signature: auth and API messages use it.
        ("invalid argument: api key", 1, None),
        ("error: invalid argument for the request", 1, None),
        // Missing argument.
        ("error: missing required argument <PROMPT>", 2, Some(NativeCliCause::MissingArgument)),
        (
            "error: the following required arguments were not provided:",
            2,
            Some(NativeCliCause::MissingArgument),
        ),
        ("note: an optional argument was ignored", 2, None),
        ("some unrelated crash output", 1, None),
    ];
    for (text, code, expected) in rows {
        assert_eq!(cause(&stderr_exit(*code, text)), *expected, "{text:?}");
    }
}

#[test]
fn auth_outranks_argument_rejection_and_api_outranks_model() {
    let exit = stderr_exit(2, "error: unknown option '--x'\nError: authentication failed");
    assert_eq!(cause(&exit), Some(NativeCliCause::AuthOrPermission));
    let exit = stderr_exit(1, "model not found: m\nAPI Error: 500");
    assert_eq!(cause(&exit), Some(NativeCliCause::ApiFailure));
}

#[test]
fn stdout_is_read_when_stderr_has_no_signature() {
    let exit = NativeExit::new(2, ProcessTermination::Completed)
        .with_stderr("starting up", false)
        .with_stdout("Usage error: unknown option '--zz'", false);
    let classified = classify_native_exit(&exit).unwrap();
    assert_eq!(classified.cause, NativeCliCause::ArgumentRejected { switch: Some("--zz".into()) });
    assert_eq!(classified.line.as_deref(), Some("Usage error: unknown option '--zz'"));
}

#[test]
fn the_switch_comes_from_the_matched_line_only() {
    let exit = stderr_exit(2, "warning: --legacy is deprecated\nerror: unexpected argument found");
    assert_eq!(cause(&exit), Some(NativeCliCause::ArgumentRejected { switch: None }));
}

#[test]
fn evidence_is_bounded_to_the_last_lines() {
    let long: String = (0..50).map(|i| format!("line {i}\n")).collect();
    let exit = stderr_exit(1, &long);
    let kept = exit.stderr.as_ref().unwrap().text.lines().count();
    assert_eq!(kept, claudine::signals::EXIT_STDERR_TAIL_LINES);
    assert!(format!("{exit:?}").contains("bytes"));
    assert!(!format!("{exit:?}").contains("line 49"));
}

fn view(report: &AgentErrorReport) -> serde_json::Value {
    let occurrence = report.event.occurrence().expect("native reports retain their occurrence");
    let code = occurrence.facts().classification.as_str();
    let producer = if code.starts_with("parameters/") { Some("claudine.diagnostics") }
        else if code.starts_with("system/") || code == "session/interrupted" { Some("claudine.runtime_kinds.runtime") }
        else if quotes_provider_message(code) { Some("claudine.runtime_kinds") }
        else { None };
    if let Some(producer) = producer {
        darkmatter::user_events::producer_contracts::check_occurrence(producer, occurrence)
            .unwrap_or_else(|mismatch| panic!("{mismatch}"));
    }
    let value = serde_json::to_value(report.user_event().unwrap()).unwrap();
    assert_ne!(value["message"], "The message for this event could not be prepared.", "{value:#}");
    value
}

/// Whether `code`'s template quotes the provider's line as
/// `provider_message`; the other families still carry `native_line`.
fn quotes_provider_message(code: &str) -> bool {
    ["agent/", "session/", "system/"].iter().any(|family| code.starts_with(family))
}

/// The provider's line an event carries, under its family's name for it.
fn provider_line(event: &serde_json::Value) -> &serde_json::Value {
    let key = if quotes_provider_message(event["code"].as_str().unwrap()) { "provider_message" } else { "native_line" };
    &event["detail"][key]
}

fn plain() -> Terminal {
    Terminal::builder().width(300).color_depth(biscuit_terminal::discovery::detection::ColorDepth::None).build()
}

#[test]
fn a_rejection_of_a_forwarded_switch_is_correlated_once() {
    let exit = stderr_exit(2, "error: unexpected argument '--badflag' found");
    let built = report(Provider::Codex, &exit, &tail(&["--badflag", "x"]));
    assert!(built.correlated);
    let event = view(&built.report);
    assert_eq!(event["code"], "parameters/invalid-value");
    assert_eq!(event["detail"]["option"], "--badflag");
    assert_eq!(event["detail"]["exit_code"], 2);
    assert_eq!(event["detail"]["reason"], "argument_rejected");
    assert_eq!(event["detail"]["forwarded"], true);
    assert!(event["message"].as_str().unwrap().contains("among the arguments passed through"), "{event:#}");
    assert_eq!(built.report.text(&plain()).matches("unexpected argument").count(), 1);
}

#[test]
fn a_rejection_naming_an_injected_switch_stays_generic() {
    let exit = stderr_exit(2, "error: unexpected argument '--output-last-message' found");
    let built = report(Provider::Codex, &exit, &tail(&["-c", "x=y"]));
    assert!(!built.correlated);
    assert_eq!(view(&built.report)["detail"]["option"], "--output-last-message");
    assert!(view(&built.report)["detail"].get("forwarded").is_none());
    assert!(!built.report.text(&plain()).contains("passed through"));
}

#[test]
fn an_unnamed_rejection_with_an_operand_only_explicit_tail_is_correlated() {
    let explicit = ProviderTail::new(Vec::new(), Some(vec!["stray".into()]));
    let built = report(Provider::Codex, &stderr_exit(2, "error: unexpected argument found"), &explicit);
    assert!(built.correlated);
    let event = view(&built.report);
    assert_eq!(event["detail"]["forwarded"], true);
    assert!(event["detail"].get("option").is_none(), "{event:#}");
}

#[test]
fn short_attached_and_equals_forms_belong_to_the_tail() {
    let forwarded = tail(&["-cmodel=x", "--token=abc"]);
    assert!(tail_names_switch(&forwarded, "-c"));
    assert!(tail_names_switch(&forwarded, "--token"));
    assert!(tail_names_switch(&forwarded, "--token=abc"));
    assert!(!tail_names_switch(&forwarded, "--tok"));
    assert!(!tail_names_switch(&forwarded, "-m"));
}

#[test]
fn no_other_cause_or_empty_tail_is_misattributed() {
    let forwarded = tail(&["--badflag"]);
    let rejection = "error: unexpected argument '--badflag' found";
    for exit in [
        NativeExit::new(1, ProcessTermination::TimedOut).with_stderr(rejection, false),
        NativeExit::new(130, ProcessTermination::Interrupted).with_stderr(rejection, false),
        stderr_exit(1, "Error: authentication failed"),
        stderr_exit(1, "API Error: 500 internal"),
        stderr_exit(1, "ambiguous: something odd happened"),
    ] {
        let built = report(Provider::Codex, &exit, &forwarded);
        assert!(!built.correlated, "{exit:?}");
        assert!(!built.report.text(&plain()).contains("forwarded arguments"));
    }
    assert!(!report(Provider::Codex, &stderr_exit(2, rejection), &ProviderTail::default()).correlated);
}

#[test]
fn excerpts_mask_tail_secrets_and_escape_the_terminal() {
    let forwarded = tail(&["--password", "hunter2222", "--api-key", "sk-proj-abcdef0123456789"]);
    let exit = stderr_exit(2, "error: unexpected argument 'hunter2222' found \u{1b}[31m<red>sk-proj-abcdef0123456789</red>");
    let built = report(Provider::Codex, &exit, &forwarded);
    assert!(built.correlated);
    for detail in [view(&built.report).to_string(), built.report.text(&plain())] {
        assert!(!detail.contains("hunter2222"), "{detail}");
        assert!(!detail.contains("sk-proj-abcdef0123456789"), "{detail}");
        assert!(!detail.contains('\u{1b}'), "{detail}");
    }
}

#[test]
fn a_line_the_user_already_saw_is_not_repeated() {
    let line = "error: unexpected argument '--badflag' found";
    for exit in [
        NativeExit::new(2, ProcessTermination::Completed).with_stderr(line, true),
        NativeExit::new(2, ProcessTermination::Completed).with_stdout(line, true),
    ] {
        let built = report(Provider::Codex, &exit, &tail(&["--badflag"]));
        assert!(built.correlated);
        assert_eq!(view(&built.report)["detail"]["native_line"], line);
        assert_eq!(view(&built.report)["detail"]["line_shown"], true);
        assert!(view(&built.report)["detail"].get("context").is_none());
        let rendered = built.report.text(&plain());
        assert!(!rendered.contains("unexpected argument"), "{rendered}");
        assert!(rendered.contains("shown above"), "{rendered}");
    }
    let generic = report(Provider::Codex, &NativeExit::new(1, ProcessTermination::Completed).with_stderr("boom", true), &ProviderTail::default());
    assert!(!generic.report.text(&plain()).contains("boom"));
}

#[test]
fn unclassified_exits_keep_the_generic_report() {
    let built = report(Provider::Claude, &stderr_exit(3, "\nfirst real line\nsecond"), &tail(&["-x"]));
    assert!(!built.correlated);
    let event = view(&built.report);
    assert_eq!(event["code"], "agent/exited");
    assert_eq!(event["detail"]["exit_code"], 3);
    assert_eq!(event["detail"]["reason"], "agent_failure");
    assert_eq!(event["detail"]["provider_message"], "first real line");
}

#[test]
fn classifications_and_remediation_survive_for_each_cause() {
    for (provider, exit, code, native_line, guidance) in [
        (Provider::Codex, stderr_exit(1, "Error: authentication failed"), "agent/not-authorized",
            Some("Error: authentication failed"),
            "Sign in to the provider, or correct its credentials, then run again."),
        (Provider::OpenCode, stderr_exit(1, "Error: authentication failed"), "agent/not-authorized",
            Some("Error: authentication failed"),
            "Sign in to the provider, or correct its credentials, then run again."),
        (Provider::Codex, stderr_exit(1, "API Error: 500"), "system/network/failed", Some("API Error: 500"),
            "codex's service failed to answer the request. Try again later."),
        (Provider::OpenCode, stderr_exit(1, "API Error: 500"), "system/network/failed", Some("API Error: 500"),
            "opencode's service failed to answer the request. Try again later."),
        (Provider::OpenCode, NativeExit::new(130, ProcessTermination::Completed), "session/interrupted", None,
            "Review any partial result, then run again to continue."),
        (Provider::OpenCode, NativeExit::new(1, ProcessTermination::TimedOut), "session/timed-out/wall-clock", None,
            "ran longer than its time limit"),
    ] {
        let built = report(provider, &exit, &ProviderTail::default());
        let event = view(&built.report);
        assert_eq!(event["code"], code, "{event:#}");
        assert_eq!(event["severity"], "error", "{event:#}");
        assert_eq!(event["detail"]["exit_code"], exit.exit_code, "{event:#}");
        assert_eq!(provider_line(&event).as_str(), native_line, "{event:#}");
        assert!(event["message"].as_str().unwrap().contains(guidance), "{event:#}");
        let rendered = built.report.text(&plain());
        assert!(rendered.contains(guidance), "{rendered}");
        if let Some(line) = native_line {
            assert!(rendered.contains(line), "{rendered}");
        }
        if exit.termination == ProcessTermination::TimedOut {
            assert_eq!(event["title"], "Session Timed Out", "{event:#}");
            assert!(rendered.contains("Session Timed Out"), "{rendered}");
        }
    }
}

fn opencode_report(stderr: &str, model_source: Option<&ModelSource>) -> AgentErrorReport {
    AgentErrorReport::for_native_exit(Provider::OpenCode, &stderr_exit(1, stderr), &ProviderTail::default(), model_source).report
}

#[test]
fn classify_provider_model_not_found_error() {
    let stderr = "Error: ProviderModelNotFoundError: model xyz not found\nsuggestions: [\"abc/one\", \"abc/two\"]";
    let source = ModelSource::CliSwitch("xyz".into());
    let report = opencode_report(stderr, Some(&source));
    let event = view(&report);
    assert_eq!(event["code"], "parameters/invalid-value");
    assert_eq!(event["detail"]["suggestions"], serde_json::json!(["abc/one", "abc/two"]));
    assert_eq!(event["detail"]["via"], "caller");
    let rendered = report.text(&plain());
    assert!(rendered.contains("Did you mean: abc/one, abc/two"), "{rendered}");
    assert!(rendered.contains("does not know the model chosen by the caller"), "{rendered}");
}

#[test]
fn classify_model_not_found_from_env_and_config_sources() {
    let source = ModelSource::ProviderEnv { var: "OPENCODE_MODEL", model: "bad".into() };
    let event = view(&opencode_report("model not found: invalid model name", Some(&source)));
    assert_eq!((&event["detail"]["via"], &event["detail"]["variable"]), (&"environment".into(), &"OPENCODE_MODEL".into()));
    assert!(event["message"].as_str().unwrap().contains("The environment variable `OPENCODE_MODEL` chose it."), "{event:#}");
    let source = ModelSource::ConfigDefault(ConfiguredModel {
        model: "bad".into(), source: claudine::provider::DefaultModelSource::File("/home/u/.config/opencode/opencode.jsonc".into()),
    });
    let event = view(&opencode_report("invalid model specified", Some(&source)));
    assert_eq!((&event["detail"]["via"], &event["detail"]["file"]), (&"config".into(), &"/home/u/.config/opencode/opencode.jsonc".into()));
}

#[test]
fn model_not_found_without_source_uses_default_location() {
    let event = view(&opencode_report("ProviderModelNotFoundError: nope\nsuggestions: [\"a\"]", None));
    assert_eq!(event["detail"]["via"], "caller");
    assert_eq!(event["detail"]["suggestions"], serde_json::json!(["a"]));
    assert!(view(&opencode_report("ProviderModelNotFoundError: model xyz not found", None))["detail"].get("suggestions").is_none());
}

#[test]
fn suggestions_parse_from_the_payload() {
    assert_eq!(parse_model_suggestions("x\nSuggestions: [\"provider/a\", \"provider/b\"]\nmore"), Some(vec!["provider/a".into(), "provider/b".into()]));
    assert_eq!(parse_model_suggestions("no suggestions here"), None);
    assert_eq!(parse_model_suggestions("suggestions: []"), None);
}

#[test]
fn no_model_provided_report_has_expected_content() {
    let report = AgentErrorReport::no_model_provided(Provider::OpenCode);
    let event = view(&report);
    assert_eq!(event["code"], "agent/missing");
    assert_eq!(event["detail"]["property"], "model");
    let rendered = report.text(&plain());
    assert_eq!(event["detail"]["reason"], "model_missing");
    for fact in ["OPENCODE_MODEL", "-m <model>"] { assert!(rendered.contains(fact), "{rendered}"); }
}

#[test]
fn invalid_model_report_has_suggestions_and_location() {
    let source = ModelSource::CliSwitch("bad".into());
    let report = AgentErrorReport::invalid_model(Provider::OpenCode, 1, Some(&source), vec!["suggestion/a".into(), "suggestion/b".into()]);
    let event = view(&report);
    assert_eq!(event["code"], "parameters/invalid-value");
    assert_eq!(event["detail"]["via"], "caller");
    assert_eq!(event["detail"]["suggestions"].as_array().unwrap().len(), 2);
    assert!(report.text(&plain()).contains("Did you mean: suggestion/a, suggestion/b"));
}

#[test]
fn native_exit_event_keeps_typed_cause_and_legacy_report() {
    let exit = NativeExit::new(1, ProcessTermination::Completed)
        .with_stderr("unauthorized", false);
    let native = AgentErrorReport::for_native_exit(Provider::OpenCode, &exit, &ProviderTail::default(), None);
    let event = native.report.user_event().unwrap();
    let value = serde_json::to_value(&event).unwrap();
    assert_eq!(value["code"], "agent/not-authorized");
    assert_ne!(value["message"], "The message for this event could not be prepared.");
    assert_eq!(value["detail"]["provider"], "opencode");
    assert!(std::sync::Arc::ptr_eq(&event, &native.report.clone().user_event().unwrap()));
    let rendered = native.report.text(&plain());
    assert!(rendered.contains("agent/not-authorized"));
    assert!(rendered.contains("Provider: OpenCode; exit code: 1"), "{rendered}");
}

#[test]
fn unclassified_native_nonzero_exit_is_agent_exited() {
    let exit = NativeExit::new(23, ProcessTermination::Completed);
    let native = AgentErrorReport::for_native_exit(Provider::Claude, &exit, &ProviderTail::default(), None);
    let event = serde_json::to_value(native.report.user_event().unwrap()).unwrap();
    assert_eq!(event["code"], "agent/exited");
    assert_eq!(event["detail"]["exit_code"], 23);
    assert!(native.report.text(&plain()).contains("23"));
}

#[test]
fn native_exit_event_redacts_forwarded_secret_values() {
    let secret = "opaque-token-12345";
    let args = tail(&["--api-key", secret]);
    let exit = stderr_exit(1, &format!("unauthorized: {secret}"));
    let report = report(Provider::Claude, &exit, &args).report;
    let event = serde_json::to_value(report.user_event().unwrap()).unwrap();
    assert_eq!(event["code"], "agent/not-authorized");
    assert!(event["detail"]["provider_message"].as_str().unwrap().starts_with("unauthorized: "));
    assert!(!event.to_string().contains(secret));
    assert!(!report.text(&plain()).contains(secret));
}

#[test]
fn native_event_keeps_the_line_that_proved_its_cause() {
    let exit = stderr_exit(1, "startup notice\nunauthorized: sign in again\n");
    let event = serde_json::to_value(report(Provider::Claude, &exit, &ProviderTail::default()).report.user_event().unwrap()).unwrap();
    assert_eq!(event["code"], "agent/not-authorized");
    assert_eq!(event["detail"]["reason"], "unauthorized");
    assert_eq!(event["detail"]["provider_message"], "unauthorized: sign in again");
}

#[test]
fn each_native_classification_validates_its_provider_line_and_exit_code() {
    for (termination, exit_code, line, code) in [
        (ProcessTermination::Completed, 1, "crash output", "agent/exited"),
        (ProcessTermination::LaunchFailed, 127, "executable missing", "agent/not-installed"),
        (ProcessTermination::Completed, 1, "unauthorized", "agent/not-authorized"),
        (ProcessTermination::Completed, 1, "API Error: 529 overloaded", "system/network/failed"),
        (ProcessTermination::TimedOut, 124, "provider stopped", "session/timed-out/wall-clock"),
        (ProcessTermination::Interrupted, 130, "provider interrupted", "session/interrupted"),
        (ProcessTermination::Completed, 2, "error: missing required argument <PROMPT>", "parameters/missing"),
        (ProcessTermination::Completed, 2, "error: unknown flag: --zz", "parameters/invalid-value"),
    ] {
        let exit = NativeExit::new(exit_code, termination).with_stderr(line, false);
        let event = view(&report(Provider::Claude, &exit, &ProviderTail::default()).report);
        assert_eq!(event["code"], code, "{event}");
        assert_eq!(provider_line(&event), line, "{event}");
        assert_eq!(event["detail"]["exit_code"], exit_code, "{event}");
        assert!(event["detail"].get("context").is_none(), "{event}");
        assert_ne!(event["message"], "The message for this event could not be prepared.", "{event}");
    }
}

#[test]
fn a_rejected_equals_form_does_not_leak_the_forwarded_secret() {
    let secret = "opaque-token-12345";
    let forwarded = tail(&["--api-key", secret]);
    let exit = stderr_exit(2, &format!("unknown flag '--api-key={secret}'"));
    let report = report(Provider::Claude, &exit, &forwarded).report;
    assert!(!view(&report).to_string().contains(secret));
    assert!(!report.text(&plain()).contains(secret));
}
