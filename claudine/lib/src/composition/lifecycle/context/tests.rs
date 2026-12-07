use crate::diagnostics::DiagnosticSnapshotExt;
use super::*;
use crate::diagnostics::DiagnosticSnapshot;
use serde_json::Value;
use crate::composition::LifecycleSignal;
use darkmatter::markdown::compose::expression::RuntimeBinding;
use serde_json::json;

#[test]
fn error_info_from_claudine_error_records_kind_variant_msg() {
    let err = ClaudineError::Io(std::io::Error::other("disk full"));
    let info = LifecycleErrorInfo::from_claudine_error(&err);
    assert_eq!(info.kind, "ClaudineError");
    assert_eq!(info.variant, "Io");
    assert!(info.msg.contains("disk full"), "got: {}", info.msg);
}

#[test]
fn error_info_from_harness_error_records_kind_variant_msg() {
    let err = HarnessError::ShellCommandDenied {
        command: "rm -rf /".to_string(),
    };
    let info = LifecycleErrorInfo::from_harness_error(&err);
    assert_eq!(info.kind, "HarnessError");
    assert_eq!(info.variant, "ShellCommandDenied");
    assert!(!info.msg.is_empty());
}

#[test]
fn error_info_from_composition_error_records_kind_variant_msg() {
    let err = CompositionError::NoRunnableProviders;
    let info = LifecycleErrorInfo::from_composition_error(&err);
    assert_eq!(info.kind, "CompositionError");
    assert_eq!(info.variant, "NoRunnableProviders");
    assert!(!info.msg.is_empty());
    let event = assert_event(&info, "agent/missing", "correctable");
    assert_eq!(event["severity"], "error", "{event:#}");
}

fn assert_event(info: &LifecycleErrorInfo, code: &str, disposition: &str) -> Value {
    let value = info.to_value();
    assert_eq!(value["code"], code, "{value:#}");
    assert_eq!(value["disposition"], disposition);
    assert!(value["message"].as_str().is_some_and(|text| !text.is_empty()));
    assert!(value["at"].as_str().is_some());
    assert!(value["detail"].is_object());
    assert!(value["trail"].is_array());
    assert!(value["related"].is_array());
    for retired in ["category", "variant", "msg", "is_transient", "is_throttled", "is_correctable", "reset_at", "retry_after_ms"] {
        assert!(value.get(retired).is_none(), "retired field {retired}: {value:#}");
    }
    assert_eq!(value, serde_json::to_value(&*info.user_event().unwrap()).unwrap());
    value
}

#[test]
fn composition_error_projects_the_finished_event_without_aliases() {
    let error = CompositionError::SchemaLoad { diagnostics: Vec::new(), source_path: "p.md".into(), message: "bad".into() };
    let value = assert_event(&LifecycleErrorInfo::from_composition_error(&error), "schema/missing-file", "correctable");
    assert_eq!(value["type"], "schema");
    assert_eq!(value["subtype"], "missing-file");
    assert!(value.get("kind").is_none());
    assert_eq!(value["origin"], "author");
}

#[test]
fn harness_shell_refusal_preserves_the_authored_command() {
    let value = assert_event(&LifecycleErrorInfo::from_harness_error(&HarnessError::ShellCommandDenied { command: "rm -rf /".into() }),
        "shell/not-approved/rejected", "correctable");
    assert_eq!(value["kind"], "rejected");
    assert_eq!(value["detail"]["command"], "rm -rf /");
}

#[test]
fn provider_error_names_the_provider_and_environment() {
    let value = assert_event(&LifecycleErrorInfo::from_claudine_error(&ClaudineError::ProviderNotAvailable("codex".into())),
        "agent/not-installed", "correctable");
    assert_eq!(value["detail"]["provider"], "codex");
    assert_eq!(value["origin"], "environment");
}

#[test]
fn permission_error_uses_the_typed_filesystem_verdict() {
    let value = assert_event(&LifecycleErrorInfo::from_claudine_error(&ClaudineError::Io(std::io::Error::new(std::io::ErrorKind::PermissionDenied, "denied"))),
        "system/file/not-allowed", "correctable");
    assert_eq!(value["severity"], "error", "{value:#}");
}

macro_rules! runtime_case {
    ($name:ident, $label:literal, $code:literal, $disposition:literal, $severity:literal) => {
        #[test]
        fn $name() {
            let info = LifecycleErrorInfo::from_action_failure($label, "original failure");
            let value = assert_event(&info, $code, $disposition);
            assert_eq!(value["severity"], $severity, "{value:#}");
            // A run verdict sends its label alone. An action failure with no
            // classified cause still quotes its account as `description`.
            if $code == "lifecycle/failed" {
                assert_eq!(value["detail"], serde_json::json!({"reason": "action_failed", "action": $label,
                    "description": "original failure"}), "{value:#}");
            } else {
                assert_eq!(value["detail"], serde_json::json!({"reason": $label}), "{value:#}");
            }
        }
    };
}
runtime_case!(rate_limit_is_throttled, "rate_limit", "agent/rate-limited", "throttled", "warn");
runtime_case!(plan_cap_is_throttled, "quota_exceeded", "agent/plan-capped", "throttled", "warn");
runtime_case!(timeout_silence_is_transient, "step_timeout", "session/timed-out/silence", "transient", "warn");
runtime_case!(timeout_wall_clock_is_transient, "timeout", "session/timed-out/wall-clock", "transient", "warn");
runtime_case!(runaway_output_is_unrecoverable, "runaway_volume", "session/runaway/too-much-output", "unrecoverable", "error");
runtime_case!(provider_exit_is_transient, "agent_failure", "agent/exited", "transient", "warn");
runtime_case!(repeated_provider_stream_error_is_transient, "repeated_stream_error", "agent/malformed", "transient", "warn");
runtime_case!(provider_permission_refusal_is_correctable, "permission_denied", "agent/not-authorized/forbidden", "correctable", "error");
runtime_case!(incomplete_tasks_are_unrecoverable, "incomplete_subagents", "session/incomplete", "unrecoverable", "error");
runtime_case!(generic_action_is_an_author_correctable_failure, "set_frontmatter", "lifecycle/failed", "correctable", "error");

#[test]
fn provider_observations_keep_their_grade_in_a_failed_iteration() {
    use crate::composition::lifecycle::runtime::IterationSummarySignals;
    use crate::stream::summary::StreamExecutionSummary;
    use claudine_catalog_types::{CapScope, Quantity, SignalEvent, SignalSource, Unit};

    for (label, signal, expected_code, disposition) in [
        ("rate_limit", SignalEvent::RateLimited {
            status_code: Some(429), reset_at: None, retry_after: None, message: Some("slow down".into()),
        }, "agent/rate-limited", "throttled"),
        ("quota_exceeded", SignalEvent::UsageCapped {
            model: CapScope::All, timeframe: Some(Quantity { value: 604800.0, unit: Unit::DurationSecs }),
            remaining: None, lifts_at: None, message: Some("weekly cap".into()),
        }, "agent/plan-capped/weekly", "throttled"),
        ("step_timeout", SignalEvent::StalledGeneration { message: Some("no output yet".into()) },
            "session/timed-out/silence", "transient"),
    ] {
        let mut info = LifecycleErrorInfo::from_action_failure(label, "reported failure");
        assert_eq!(info.to_value()["severity"], "warn", "{label}");
        let mut iteration = IterationSummarySignals::from_summary(&StreamExecutionSummary {
            is_error: true, exit_code: 1, error_kind: Some(label.into()), ..Default::default()
        });
        let mut sink = crate::signals::SignalSink::new();
        sink.emit(signal, SignalSource::Stream);
        let captured = sink.signals()[0].user_event().unwrap();
        iteration.apply_observed_events(sink.signals());
        info.event = iteration.event;

        let value = assert_event(&info, expected_code, disposition);
        assert_eq!(value["severity"], "error", "{value:#}");
        assert!(std::sync::Arc::ptr_eq(&captured, &info.user_event().unwrap()));
    }
}

#[test]
fn event_optional_retry_fields_are_omitted_when_unknown() {
    let value = assert_event(&LifecycleErrorInfo::from_action_failure("rate_limit", "slow down"), "agent/rate-limited", "throttled");
    assert_eq!(value["severity"], "warn", "{value:#}");
    assert!(value.get("retry_at").is_none());
    assert!(value["detail"].get("reset_at").is_none());
    assert!(value["detail"].get("retry_after_ms").is_none());
}

#[test]
fn a_hand_built_unclassified_snapshot_cannot_reintroduce_aliases() {
    let info = LifecycleErrorInfo { kind: "LifecycleAction", variant: "x".into(), msg: "message".into(), snapshot: None,
        property: None, reason: crate::composition::LifecycleEvaluationReason::Expression, cause: None, event: Default::default() };
    let value = info.to_value();
    assert_eq!(value["message"], "message");
    assert!(value.get("msg").is_none());
    assert!(value.get("variant").is_none());
    assert!(value.get("kind").is_none());
}

#[test]
fn timing_to_value_omits_missing_fields() {
    let timing = LifecycleTiming {
        document_ms: Some(42),
        total_ms: None,
        step_ms: None,
    };
    let value = timing.to_value();
    assert_eq!(value.get("document_ms"), Some(&json!(42u64)));
    assert!(value.get("total_ms").is_none());
    assert!(value.get("step_ms").is_none());
}

/// Build an [`EffectiveState`] over `fm` with a cheap (sniff-free) context and
/// no refresh capability, so every `current.<key>` fails closed.
fn state(fm: Value) -> darkmatter::markdown::compose::EffectiveState {
    state_with_current(fm, darkmatter::markdown::compose::CurrentAuthority::default())
}

/// [`state`] with `authority` installed as the lazy root's refresh capability —
/// the same wiring `StackExecutionContext::build_state` performs per event.
fn state_with_current(
    fm: Value,
    authority: darkmatter::markdown::compose::CurrentAuthority,
) -> darkmatter::markdown::compose::EffectiveState {
    use darkmatter::markdown::compose::{ComposeContext, EffectiveStateBuilder};
    let fm = fm.as_object().unwrap().clone();
    EffectiveStateBuilder::new()
        .with_frontmatter(fm)
        .with_context(ComposeContext::capture_for_content(std::path::Path::new("."), ""))
        .with_current_authority(authority)
        .build()
        .unwrap()
}

/// A refresh capability that answers exactly the keys it was scripted with.
///
/// Stands in for an invocation's launch evidence so the laziness and
/// fail-closed contracts are provable without a repository or a host probe.
#[derive(Debug)]
struct ScriptedRefresh {
    answers: std::sync::Mutex<std::collections::HashMap<String, Value>>,
}

impl ScriptedRefresh {
    fn new<const N: usize>(answers: [(&str, Value); N]) -> std::sync::Arc<Self> {
        std::sync::Arc::new(Self {
            answers: std::sync::Mutex::new(
                answers
                    .into_iter()
                    .map(|(key, value)| (key.to_string(), value))
                    .collect(),
            ),
        })
    }

    fn set(&self, key: &str, value: Value) {
        self.answers
            .lock()
            .expect("scripted answers mutex")
            .insert(key.to_string(), value);
    }
}

impl darkmatter::markdown::compose::CurrentProvider for ScriptedRefresh {
    fn refresh(&self, key: &str) -> darkmatter::markdown::compose::CurrentRefresh {
        use darkmatter::markdown::compose::CurrentRefresh;
        match self.answers.lock().expect("scripted answers mutex").get(key) {
            Some(value) => CurrentRefresh::Observed(value.clone()),
            None => CurrentRefresh::Unsupported,
        }
    }
}

fn scripted_authority(
    provider: &std::sync::Arc<ScriptedRefresh>,
) -> darkmatter::markdown::compose::CurrentAuthority {
    darkmatter::markdown::compose::CurrentAuthority::default().with_provider(provider.clone())
}

/// The catalog's view and entries for a lifecycle event outside any group.
fn catalog(
    signal: LifecycleSignal,
    err: Option<&LifecycleErrorInfo>,
    timing: Option<&LifecycleTiming>,
) -> (
    std::sync::Arc<darkmatter::markdown::compose::expression::BindingView>,
    std::collections::HashMap<String, RuntimeBinding<'static>>,
) {
    use crate::composition::lifecycle::bindings::{LifecycleScope, LifecycleValues, runtime_bindings};
    runtime_bindings(
        LifecycleScope::Event(signal),
        LifecycleValues {
            err,
            timing,
            group: None,
            seq: None,
        },
    )
}

#[test]
fn the_catalog_supplies_err_and_timing_values() {
    let info = LifecycleErrorInfo {
        kind: "ClaudineError",
        variant: "Io".to_string(),
        msg: "disk full".to_string(),
        snapshot: None,
        property: None,
        reason: crate::composition::LifecycleEvaluationReason::Expression,
        cause: None,
        event: Default::default(),
    };
    let timing = LifecycleTiming {
        document_ms: Some(100),
        total_ms: None,
        step_ms: None,
    };
    let (_, globals) = catalog(LifecycleSignal::Failure, Some(&info), Some(&timing));
    assert!(matches!(globals["err"], RuntimeBinding::Eager(ref err) if err["message"] == "disk full"));
    assert!(matches!(globals["timing"], RuntimeBinding::Eager(ref t) if t["document_ms"] == 100));
    assert!(
        !globals.contains_key("current"),
        "`current` is a Darkmatter reserved root, never a Claudine global"
    );
}

#[test]
fn an_unattached_global_is_an_explicit_null_entry_not_an_omission() {
    let (view, globals) = catalog(LifecycleSignal::Finalize, None, None);
    assert_eq!(globals.len(), view.globals().count(), "every declared global has an entry");
    assert!(matches!(globals["err"], RuntimeBinding::Eager(Value::Null)));
    assert!(matches!(globals["timing"], RuntimeBinding::Eager(Value::Null)));
}

#[test]
fn err_global_resolves_through_dm2_subtree() {
    use darkmatter::markdown::compose::subtree::SubtreeCompose;
    let info = LifecycleErrorInfo {
        kind: "ClaudineError",
        variant: "Io".to_string(),
        msg: "disk full".to_string(),
        snapshot: None,
        property: None,
        reason: crate::composition::LifecycleEvaluationReason::Expression,
        cause: None,
        event: Default::default(),
    };
    let (view, globals) = catalog(LifecycleSignal::Failure, Some(&info), None);
    let state = state(json!({}));
    let resolved = SubtreeCompose::new(&json!("{{err.message}}"), &state)
        .with_globals(globals)
        .with_binding_view(view)
        .compose()
        .unwrap();
    assert_eq!(resolved, json!("disk full"));
}

#[test]
fn timing_global_resolves_through_dm2_subtree() {
    use darkmatter::markdown::compose::subtree::SubtreeCompose;
    let timing = LifecycleTiming {
        document_ms: Some(100),
        total_ms: None,
        step_ms: None,
    };
    let (view, globals) = catalog(LifecycleSignal::Start, None, Some(&timing));
    let state = state(json!({}));
    let resolved = SubtreeCompose::new(&json!("took {{timing.document_ms}}ms"), &state)
        .with_globals(globals)
        .with_binding_view(view)
        .compose()
        .unwrap();
    assert_eq!(resolved, json!("took 100ms"));
}

#[test]
fn fm_namespace_reaches_literal_err_property_through_dm2() {
    // `fm.err` reaches a literal frontmatter `err` property, not the
    // lifecycle `err` global — `fm` is never an injected global root.
    use darkmatter::markdown::compose::subtree::SubtreeCompose;
    let info = LifecycleErrorInfo {
        kind: "ClaudineError",
        variant: "Io".to_string(),
        msg: "disk full".to_string(),
        snapshot: None,
        property: None,
        reason: crate::composition::LifecycleEvaluationReason::Expression,
        cause: None,
        event: Default::default(),
    };
    let (view, globals) = catalog(LifecycleSignal::Failure, Some(&info), None);
    let state = state(json!({"err": "literal-value"}));
    let resolved = SubtreeCompose::new(&json!("{{fm.err}} / {{err.message}}"), &state)
        .with_globals(globals)
        .with_binding_view(view)
        .compose()
        .unwrap();
    assert_eq!(resolved, json!("literal-value / disk full"));
}

/// `current.<key>` observes the invocation's supplied evidence, and observes it
/// again — not once — when a later event asks.
#[test]
fn current_reads_the_supplied_refresh_capability_per_event() {
    use darkmatter::markdown::compose::subtree::SubtreeCompose;

    let provider = ScriptedRefresh::new([("branch", json!("main"))]);
    let authority = scripted_authority(&provider);

    let resolve = |authority: &darkmatter::markdown::compose::CurrentAuthority| {
        let state = state_with_current(json!({}), authority.clone());
        SubtreeCompose::new(&json!("on {{current.branch}}"), &state)
            .with_globals(catalog(LifecycleSignal::Start, None, None).1)
            .compose()
            .unwrap()
    };

    assert_eq!(resolve(&authority), json!("on main"));

    // The branch moves mid-run. The next event builds its own state, so it
    // observes the fact as it now stands rather than replaying the first read.
    provider.set("branch", json!("feat/x"));
    assert_eq!(resolve(&authority), json!("on feat/x"));
}

/// Fail-closed (decision D5): a capability the invocation does not hold renders
/// empty rather than falling back to an ambient probe of the running host.
#[test]
fn an_unsupplied_current_capability_renders_empty_rather_than_probing() {
    use darkmatter::markdown::compose::subtree::SubtreeCompose;

    // Scripted with `branch` only, so `hostname` has no answer.
    let provider = ScriptedRefresh::new([("branch", json!("main"))]);
    let state = state_with_current(json!({}), scripted_authority(&provider));
    let resolved = SubtreeCompose::new(&json!("host=[{{current.hostname}}]"), &state)
        .with_globals(catalog(LifecycleSignal::Start, None, None).1)
        .compose()
        .unwrap();
    assert_eq!(
        resolved,
        json!("host=[]"),
        "an unsupplied capability is `null`, never this host's real name"
    );
}

/// The removed nesting is an unknown path, not a silently empty one.
#[test]
fn the_removed_current_ctx_nesting_is_rejected() {
    use darkmatter::markdown::compose::subtree::SubtreeCompose;

    let provider = ScriptedRefresh::new([("branch", json!("main"))]);
    let state = state_with_current(json!({}), scripted_authority(&provider));
    let error = SubtreeCompose::new(&json!("{{current.ctx.branch}}"), &state)
        .with_globals(catalog(LifecycleSignal::Start, None, None).1)
        .compose()
        .expect_err("`current.ctx.*` was removed by the clean break (R33)");
    let rendered = error.to_string();
    assert!(
        rendered.contains("current.ctx"),
        "the error names the rejected path: {rendered}"
    );
}

#[test]
fn timing_from_instants_populates_document_ms_and_total_ms() {
    let start = std::time::Instant::now();
    let run_start = start;
    // Spin until at least 1ms elapsed so the conversion is observably > 0.
    let at = loop {
        let now = std::time::Instant::now();
        if now.duration_since(start).as_millis() >= 1 {
            break now;
        }
    };
    let timing = LifecycleTiming::from_instants(start, Some(run_start), at);
    let doc = timing.document_ms.expect("document_ms is populated");
    let total = timing.total_ms.expect("total_ms populated with run_start");
    assert!(doc >= 1, "document_ms is monotonic non-decreasing: {doc}");
    assert_eq!(doc, total, "document and run start coincide here");
    assert!(timing.step_ms.is_none(), "step_ms stays None outside a sequence");
}

#[test]
fn timing_from_instants_omits_total_ms_without_run_start() {
    let start = std::time::Instant::now();
    let timing = LifecycleTiming::from_instants(start, None, std::time::Instant::now());
    assert!(timing.document_ms.is_some());
    assert!(timing.total_ms.is_none());
}

// --- Phase 5: one selection, hygienic `err.message`, one-level `err.cause` ------

/// `err.message` feeds TTS, webhooks, and desktop notifications verbatim, so it is
/// hygiened at the *constructor*, not at each producer. The nastiest input a
/// producer can hand over — multi-line, escape-bearing, and long — must come
/// out as one escape-free line that keeps every word.
#[test]
fn err_msg_is_hygiened_for_a_hostile_action_failure() {
    let hostile = format!(
        "\u{1b}[31mboom\u{1b}[0m\nsecond line\r\nthird line\n{}",
        "x".repeat(500)
    );
    let info = LifecycleErrorInfo::from_action_failure("shell", hostile);
    let msg = info.msg.as_str();
    assert_eq!(info.to_value()["detail"], serde_json::json!({"reason": "action_failed", "action": "shell", "description": msg}));

    assert!(!msg.is_empty());
    assert!(!msg.contains('\u{1b}'), "escape bytes survived: {msg:?}");
    assert!(!msg.contains('\n') && !msg.contains('\r'), "not one line: {msg:?}");
    assert_eq!(msg, format!("boom second line third line {}", "x".repeat(500)));
}

/// The same hygiene contract, asserted over every constructor that can reach
/// `err.message` — a typed error of each registered kind plus the facet-less
/// action-failure path.
#[test]
fn every_err_msg_producer_is_single_line_and_escape_free() {
    let cases: Vec<(&str, LifecycleErrorInfo)> = vec![
        (
            "claudine",
            LifecycleErrorInfo::from_claudine_error(&ClaudineError::Io(
                std::io::Error::other("disk full"),
            )),
        ),
        (
            "harness",
            LifecycleErrorInfo::from_harness_error(&HarnessError::ShellCommandDenied {
                command: "rm -rf /".to_string(),
            }),
        ),
        (
            "composition",
            LifecycleErrorInfo::from_composition_error(&CompositionError::NoRunnableProviders),
        ),
        (
            "action",
            LifecycleErrorInfo::from_action_failure("shell", "command `x` exited with code 2"),
        ),
        (
            "error_or_action-typed",
            LifecycleErrorInfo::from_error_or_action(
                "materialize",
                &CompositionError::NoRunnableProviders,
            ),
        ),
        (
            "error_or_action-untyped",
            LifecycleErrorInfo::from_error_or_action("materialize", &std::io::Error::other("io")),
        ),
    ];

    for (name, info) in cases {
        assert!(!info.msg.is_empty(), "`{name}` produced an empty err.message");
        assert!(!info.msg.contains('\u{1b}'), "`{name}` leaked escapes: {:?}", info.msg);
        assert!(
            !info.msg.contains('\n') && !info.msg.contains('\r'),
            "`{name}` is multi-line: {:?}",
            info.msg
        );
    }
}

/// The provider attempt cascade keeps its ratified precedence and its
/// `(attempt N)` suffix intact: the constructor's hygiene pass is idempotent
/// over an already-hygiened `failure_message`, so re-running it cannot alter
/// the cascade's choice.
#[test]
fn provider_failure_message_precedence_survives_the_constructor() {
    let outcome = crate::harness::AttemptOutcome {
        attempt: 3,
        session_id: None,
        final_response: String::new(),
        exit_code: 1,
        is_error: false,
        termination: crate::harness::ProcessTermination::Completed,
        stderr_text: Some("noise\nlast stderr line".to_string()),
        error_kind: Some("agent_failure".to_string()),
        guard_context: None,
        error_message: Some("provider said no".to_string()),
        timeout_secs: None,
        output_status: crate::harness::OutputStatus::default(),
    };
    let expected = crate::harness::failure_message(&outcome, 3);
    // The cascade prefers `error_message` over stderr, and keeps `(attempt 3)`.
    assert_eq!(expected, "provider said no (attempt 3)");

    let info = LifecycleErrorInfo::from_action_failure("agent_failure", expected.clone());
    assert_eq!(info.msg, expected, "the constructor perturbed the cascade's message");
}

/// A registered code must never project a *top-level* `null` detail, even on
/// the label-only path that knows no per-instance values: `err.detail.reset_at`
/// has to read as "declared but unknown", not blow up against a scalar
/// (spec §D7).
#[test]
fn every_error_kind_code_projects_a_catalog_shaped_detail_object() {
    for spec in crate::diagnostics::CODES {
        let Some(snapshot) = DiagnosticSnapshot::from_code(spec.code, String::new()) else {
            continue;
        };
        let detail = &snapshot.detail;
        assert!(
            detail.is_object(),
            "`{}` projects a top-level non-object detail: {detail}",
            spec.code
        );
        for field in spec.detail {
            assert!(
                detail.get(field).is_some(),
                "`{}` omits its declared detail key `{field}`: {detail}",
                spec.code
            );
        }
    }
}

/// `err.cause.*` is a strict one-level projection of the next *registered*
/// diagnostic — unregistered prose in between is walked through.
#[test]
fn err_cause_projects_one_level_of_registered_diagnostic() {
    let inner = CompositionError::FileNotFound("missing.md".to_string());
    let wrapped = CompositionError::LifecycleEvaluationAlreadyEmitted {
        inner: Box::new(inner),
    };
    // The transparent wrapper is walked through, so the *selected* diagnostic
    // is the inner one and it has no registered cause below it.
    let value = LifecycleErrorInfo::from_composition_error(&wrapped).to_value();
    assert_eq!(value["code"], json!("parameters/missing-file"));
    assert_eq!(value["cause"], Value::Null, "a leaf must project a null cause");

    // A semantic wrapper over a *registered* source projects that source.
    let err = CompositionError::InvalidFileReference {
        context: Box::new(crate::composition::FileReferenceContext {
            source_path: std::path::PathBuf::from("route.md"),
            event: Some("initialize".to_string()),
            property: "initialize.stack[0].proxy".to_string(),
            reference: "no/such/target.md".to_string(),
            hint: "name an existing document".to_string(),
        }),
        source: HarnessError::PathResolutionFailed {
            raw: "no/such/target.md".to_string(),
            failure: crate::harness::PathResolutionFailure::TargetMissing,
            source_path: Some(std::path::PathBuf::from("route.md")),
            resolved: Some(std::path::PathBuf::from("/repo/no/such/target.md")),
            resolution: None,
        },
    };
    let value = LifecycleErrorInfo::from_composition_error(&err).to_value();
    let cause = &value["cause"];
    assert!(cause.is_object(), "expected a projected cause, got {cause}");
    assert_eq!(cause["code"], json!("parameters/missing-file"));
    assert!(cause["message"].as_str().is_some_and(|m| !m.is_empty()));
    // v1 exposes exactly one level: `err.cause.cause` is unrepresentable.
    assert!(
        cause.get("cause").is_none(),
        "`err.cause.cause` must not be exposed in v1: {cause}"
    );
}

/// A facet-less action failure projects no `cause` key at all — a cause is only
/// meaningful below a selected diagnostic.
#[test]
fn facet_less_action_failure_projects_no_cause() {
    let value = LifecycleErrorInfo::from_action_failure("shell", "boom").to_value();
    assert!(value.get("facets").is_none());
    assert!(value.get("cause").is_none(), "got: {value}");
}

/// `from_error_or_action` keeps a typed error's facets where
/// `from_action_failure(verb, err.to_string())` would have flattened them to
/// prose — and still falls back to the verb label for genuinely untyped prose.
#[test]
fn from_error_or_action_prefers_facets_and_falls_back_to_the_verb() {
    let typed = LifecycleErrorInfo::from_error_or_action(
        "materialize",
        &CompositionError::FileNotFound("missing.md".to_string()),
    );
    let value = typed.to_value();
    assert_eq!(value["code"], json!("parameters/missing-file"));
    assert!(value.get("variant").is_none());
    assert!(value.get("kind").is_none());

    let untyped =
        LifecycleErrorInfo::from_error_or_action("materialize", &std::io::Error::other("boom"));
    assert!(untyped.snapshot.is_none(), "std::io::Error is not a Claudine diagnostic");
    let value = untyped.to_value();
    assert_eq!(value["code"], "lifecycle/failed");
    assert!(value.get("variant").is_none());
}

/// A refusal under a long root keeps its complete text in `err.message`, in the
/// serialized snapshot, and in a snapshot restored into a live diagnostic.
#[test]
fn a_long_edit_refusal_keeps_its_complete_text_in_err_msg() {
    let temp = std::env::temp_dir();
    let root = temp.join("a-project-directory-with-a-fifty-character-name-xy");
    let target = temp.join("an-outside-directory-with-a-fifty-character-name-x").join("refused-target-file.md");
    let error = CompositionError::LifecycleEditFailed {
        source_path: root.join("doc.md"),
        property: "start[0].edit".to_string(),
        target: target.clone(),
        error: Box::new(darkmatter::editor::EditError::Containment(
            darkmatter::effects::EffectError::OutsideMutationRoot { path: target.clone(), root: root.clone() },
        )),
    };

    let info = LifecycleErrorInfo::from_composition_error(&error);

    let full = info.msg.as_str();
    assert!(full.contains(&target.display().to_string()), "names the whole target: {full}");
    assert!(full.contains(&format!("(root: {})", root.display())), "names the whole root: {full}");
    assert!(full.chars().count() > 240, "the fixture is longer than the removed 240-character limit: {full}");
    assert!(!full.contains('…'), "nothing is cut: {full}");
    assert_eq!(info.to_value()["detail"]["reason"], "edit_failed");
    assert_eq!(info.to_value()["detail"]["target"], biscuit_file::to_forward_slash_string(&target), "the event names the whole target");
    assert_eq!(info.to_value()["cause"]["code"], "system/file/not-allowed");
    assert_eq!(info.to_value()["cause"]["detail"]["path"], biscuit_file::to_forward_slash_string(&target));
    let snapshot = info.snapshot.as_deref().expect("a classified edit failure").clone();
    assert_eq!(snapshot.message, full);
    assert_eq!(serde_json::to_value(&snapshot).unwrap()["message"], json!(full), "the complete text is serialized");
    let restored = crate::diagnostics::RestoredDiagnostic::new(snapshot.clone());
    assert_eq!(restored.to_string(), full, "a restored diagnostic renders the complete text");
    assert_eq!(DiagnosticSnapshot::from_diagnostic(&restored), snapshot, "re-projection is still a fixed point");
}

#[test]
fn a_failed_edit_create_preserves_its_file_write_cause() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("new.md");
    let error = CompositionError::LifecycleEditFailed {
        source_path: dir.path().join("doc.md"),
        property: "start[0].edit".into(),
        target: path.clone(),
        error: Box::new(darkmatter::editor::EditError::Io {
            operation: "create",
            path: path.clone(),
            source: std::io::Error::other("creation failed"),
        }),
    };
    let info = LifecycleErrorInfo::from_composition_error(&error);
    let value = info.to_value();
    assert_eq!(value["code"], "lifecycle/failed", "{value}");
    assert_eq!(value["detail"]["property"], "start[0].edit", "{value}");
    assert_eq!(value["detail"]["target"], biscuit_file::to_forward_slash_string(&path), "{value}");
    assert_eq!(value["location"]["file"], biscuit_file::to_forward_slash_string(&dir.path().join("doc.md")), "{value}");
    assert_eq!(value["cause"]["code"], "system/file/not-writable", "{value}");
    assert_eq!(value["cause"]["detail"]["operation"], "create", "{value}");
    assert_eq!(value["cause"]["detail"]["path"], biscuit_file::to_forward_slash_string(&path), "{value}");
}
