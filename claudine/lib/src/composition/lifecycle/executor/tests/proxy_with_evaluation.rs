//! `proxy.with` event-time evaluation into the typed overlay a handoff carries.

use super::*;

use crate::composition::lifecycle::validate_no_err_in_no_error_events;
use crate::composition::{ActionLocation, EvaluatedProxyRequest, ProxyProvenance};

/// Run the `failure` stack of `fm`'s lifecycle config against `state`, with an
/// `err` global available (the event that most `with:` fixtures use).
fn run_failure(
    fm_config: Value,
    state: Value,
    err: Option<&LifecycleErrorInfo>,
) -> LifecycleEventOutcome {
    let config = parse_lifecycle_config(&fm_config, Path::new("router.md")).expect("config parses");
    let fm = map(state);
    let (_dir, engine) = temp_engine();
    let shell = MockShell::new(0);
    let recorder = Recorder::default();
    let harness = Harness::default();
    let context = ctx(
        LifecycleSignal::Failure,
        &fm,
        err,
        &engine,
        &shell,
        &recorder,
        &harness,
        Path::new("router.md"),
    );
    context.execute_event(&config)
}

/// The overlay + target of a stack run that is expected to proxy.
fn proxy_of(outcome: &LifecycleEventOutcome) -> (&str, &IndexMap<String, Value>, ActionLocation) {
    match outcome.control.as_ref() {
        Some(StackControl::Proxy {
            target,
            overlay,
            location,
            ..
        }) => (target, overlay, location.clone()),
        other => panic!("expected a proxy handoff, got: {other:?}\n{outcome:?}"),
    }
}

/// A `failure` stack with one proxy action carrying `with`.
fn proxy_stack(with: Value) -> Value {
    json!({ "failure": [{ "proxy": { "target": "@next.md", "with": with } }] })
}

// ---------------------------------------------------------------------------
// Value semantics
// ---------------------------------------------------------------------------

#[test]
fn whole_value_span_preserves_bool_rather_than_stringifying() {
    // The headline typing rule, and the one that separates `with:` from
    // `proxy.target`: target routes through `render_message`, which collapses
    // every value to a display string. `with:` must not.
    let outcome = run_failure(proxy_stack(json!({"x": "{{ true }}"})), json!({}), None);
    let (_, overlay, _) = proxy_of(&outcome);
    assert_eq!(overlay.get("x"), Some(&json!(true)));
    assert_ne!(overlay.get("x"), Some(&json!("true")));
}

#[test]
fn whole_value_spans_preserve_every_resolved_type() {
    let outcome = run_failure(
        proxy_stack(json!({
            "flag": "{{ src_bool }}",
            "count": "{{ src_number }}",
            "text": "{{ src_string }}",
            "list": "{{ src_array }}",
            "map": "{{ src_object }}",
            "nothing": "{{ src_null }}"
        })),
        json!({
            "src_bool": false,
            "src_number": 7,
            "src_string": "hello",
            "src_array": [1, "two"],
            "src_object": {"k": "v"},
            "src_null": null
        }),
        None,
    );
    let (_, overlay, _) = proxy_of(&outcome);
    assert_eq!(overlay.get("flag"), Some(&json!(false)));
    assert_eq!(overlay.get("count"), Some(&json!(7)));
    assert_eq!(overlay.get("text"), Some(&json!("hello")));
    assert_eq!(overlay.get("list"), Some(&json!([1, "two"])));
    assert_eq!(overlay.get("map"), Some(&json!({"k": "v"})));
    assert_eq!(overlay.get("nothing"), Some(&json!(null)));
}

#[test]
fn mixed_string_resolves_to_a_string() {
    let outcome = run_failure(
        proxy_stack(json!({"label": "phase-{{ iteration }}"})),
        json!({"iteration": 3}),
        None,
    );
    let (_, overlay, _) = proxy_of(&outcome);
    assert_eq!(overlay.get("label"), Some(&json!("phase-3")));
}

#[test]
fn authored_yaml_scalars_and_nulls_keep_their_types() {
    let outcome = run_failure(
        proxy_stack(json!({
            "ready": true,
            "count": 3,
            "name": "router",
            "cleared": null
        })),
        json!({}),
        None,
    );
    let (_, overlay, _) = proxy_of(&outcome);
    assert_eq!(overlay.get("ready"), Some(&json!(true)));
    assert_eq!(overlay.get("count"), Some(&json!(3)));
    assert_eq!(overlay.get("name"), Some(&json!("router")));
    assert_eq!(overlay.get("cleared"), Some(&json!(null)));
}

#[test]
fn nested_strings_follow_the_same_interpolation_rule() {
    // Arrays and objects are data values; every string inside them is typed by
    // the same whole-value-versus-mixed rule as a top-level value.
    let outcome = run_failure(
        proxy_stack(json!({
            "files": ["a.md", "{{ changed }}", "phase-{{ iteration }}"],
            "metadata": {
                "source": "router",
                "attempt": "{{ iteration }}",
                "enabled": "{{ flag }}",
                "deep": {"label": "run-{{ iteration }}"}
            }
        })),
        json!({"changed": "b.md", "iteration": 2, "flag": true}),
        None,
    );
    let (_, overlay, _) = proxy_of(&outcome);
    assert_eq!(overlay.get("files"), Some(&json!(["a.md", "b.md", "phase-2"])));
    assert_eq!(
        overlay.get("metadata"),
        Some(&json!({
            "source": "router",
            "attempt": 2,
            "enabled": true,
            "deep": {"label": "run-2"}
        }))
    );
}

#[test]
fn empty_and_omitted_with_both_yield_an_empty_overlay() {
    let omitted = run_failure(
        json!({ "failure": [{ "proxy": { "target": "@next.md" } }] }),
        json!({}),
        None,
    );
    let empty = run_failure(proxy_stack(json!({})), json!({}), None);
    let (_, omitted_overlay, _) = proxy_of(&omitted);
    let (_, empty_overlay, _) = proxy_of(&empty);
    assert!(omitted_overlay.is_empty());
    assert_eq!(omitted_overlay, empty_overlay);
}

// ---------------------------------------------------------------------------
// Source state, globals, and scoping
// ---------------------------------------------------------------------------

#[test]
fn with_sees_a_preceding_set_frontmatter_in_the_same_stack() {
    // `with:` resolves against the *live* document state at the moment the
    // proxy fires, not a snapshot taken when the event started.
    let config = parse_lifecycle_config(
        &json!({
            "failure": [
                { "set_frontmatter": ["router.md", "phase", "two"] },
                { "proxy": { "target": "@next.md", "with": { "phase": "{{ phase }}" } } },
            ],
        }),
        Path::new("router.md"),
    )
    .expect("config parses");

    let (dir, engine) = temp_engine();
    std::fs::write(dir.path().join("router.md"), "---\nphase: one\n---\nbody\n").unwrap();

    let fm = map(json!({"phase": "one"}));
    let shell = MockShell::new(0);
    let recorder = Recorder::default();
    let harness = Harness::default();
    // The source lives in the mutation root, so the `set_frontmatter`
    // target resolves beside it: the active document.
    let source = dir.path().join("router.md");
    let context = ctx(
        LifecycleSignal::Failure,
        &fm,
        None,
        &engine,
        &shell,
        &recorder,
        &harness,
        &source,
    );

    let outcome = context.execute_event(&config);
    let (_, overlay, _) = proxy_of(&outcome);
    assert_eq!(
        overlay.get("phase"),
        Some(&json!("two")),
        "the mutation made earlier in this stack must be visible to `with:`"
    );
}

#[test]
fn err_global_is_readable_in_a_failure_with() {
    let err = LifecycleErrorInfo::from_action_failure("shell", "boom");
    let outcome = run_failure(
        proxy_stack(json!({"reason": "{{ err.message }}", "kind": "{{ err.code }}"})),
        json!({}),
        Some(&err),
    );
    let (_, overlay, _) = proxy_of(&outcome);
    assert_eq!(overlay.get("reason"), Some(&err.to_value()["message"]));
    assert_eq!(overlay.get("kind"), Some(&json!("lifecycle/failed")));
}

#[test]
fn out_of_scope_err_in_a_with_value_is_rejected_before_the_event_fires() {
    // `err` is declared unavailable on an event that carries no error
    // snapshot. A `with:` value is a lifecycle surface like `target` and every
    // message body, so Darkmatter's passive validation rejects it at prepare
    // time, not by failing mid-handoff.
    for (event, with) in [
        ("initialize", json!({"reason": "{{ err.message }}"})),
        ("start", json!({"meta": {"reason": "{{ err.message }}"}})),
        ("success", json!({"list": ["ok", "{{ err.code }}"]})),
    ] {
        let fm = json!({event: [{"proxy": {"target": "@next.md", "with": with}}]});
        let config = parse_lifecycle_config(&fm, Path::new("router.md")).expect("config parses");

        let err = validate_no_err_in_no_error_events(&fm, &config, Path::new("router.md"))
            .expect_err("`err` is out of scope on {event}");
        match err {
            CompositionError::LifecycleErrNotAvailable {
                property,
                event: got,
                ..
            } => {
                assert_eq!(got, event);
                assert!(
                    property.starts_with(&format!("{event}[0].proxy.with.")),
                    "diagnostic roots at the offending `with` value: {property}"
                );
            }
            other => panic!("expected LifecycleErrNotAvailable for {event}, got: {other:?}"),
        }
    }
}

#[test]
fn err_in_a_with_value_is_allowed_on_an_error_carrying_event() {
    // The mirror of the scan above: `failure` carries `err`, so the same
    // authoring is legal there.
    let fm = proxy_stack(json!({"reason": "{{ err.message }}"}));
    let config = parse_lifecycle_config(&fm, Path::new("router.md")).expect("config parses");
    assert!(validate_no_err_in_no_error_events(&fm, &config, Path::new("router.md")).is_ok());
}

#[test]
fn a_raw_span_stored_in_frontmatter_reaches_the_overlay_as_data() {
    // A frontmatter value that is itself template text is data (N10). It rides
    // into the overlay verbatim, including from inside a resolved container;
    // the target receives the overlay as a data layer, so nothing evaluates it
    // a second time there.
    for (label, state, expected) in [
        (
            "scalar",
            json!({"payload": "{{ target_side }}"}),
            json!("{{ target_side }}"),
        ),
        (
            "nested",
            json!({"payload": {"inner": "{{ target_side }}"}}),
            json!({"inner": "{{ target_side }}"}),
        ),
        (
            "array",
            json!({"payload": ["ok", "{{ target_side }}"]}),
            json!(["ok", "{{ target_side }}"]),
        ),
    ] {
        let outcome = run_failure(proxy_stack(json!({"x": "{{ payload }}"})), state, None);
        assert!(outcome.evaluation_error.is_none(), "{label}: {:?}", outcome.evaluation_error);
        let (_, overlay, _) = proxy_of(&outcome);
        assert_eq!(overlay.get("x"), Some(&expected), "{label}");
    }
}

#[test]
fn run_time_template_text_cannot_become_the_targets_lifecycle_configuration() {
    // A lifecycle key is reparsed by the target as its own stack and evaluated
    // at event time, outside compose, so data carrying a span there fails
    // closed — scalar, nested, and inside an array alike. The same data under
    // an ordinary key is accepted above.
    for (key, state) in [
        ("success", json!({"payload": {"info": "{{ secret }}"}})),
        ("loop", json!({"payload": {"actions": ["ok", "{{ secret }}"]}})),
        ("failure", json!({"payload": "{{ secret }}"})),
    ] {
        let outcome = run_failure(proxy_stack(json!({key: "{{ payload }}"})), state, None);
        assert!(outcome.control.is_none(), "{key}: the handoff must abort");
        let info = outcome
            .evaluation_error
            .unwrap_or_else(|| panic!("{key}: expected an evaluation error"));
        assert_eq!(info.variant, "LifecycleWithEvaluationFailed", "{key}");
        assert!(info.msg.contains("{{ secret }}"), "{key}: {}", info.msg);
    }

    // Authored structure without run-time template text still installs.
    let outcome = run_failure(
        proxy_stack(json!({"success": "{{ payload }}"})),
        json!({"payload": {"info": "done"}}),
        None,
    );
    assert!(outcome.evaluation_error.is_none(), "{:?}", outcome.evaluation_error);
}

// ---------------------------------------------------------------------------
// Failure behavior
// ---------------------------------------------------------------------------

#[test]
fn failure_names_the_exact_nested_path_without_echoing_other_values() {
    let outcome = run_failure(
        proxy_stack(json!({
            "secret": "s3cret-value",
            "metadata": {"area": ["ok", "{{ missing_root() }}"]}
        })),
        json!({}),
        None,
    );
    assert!(outcome.control.is_none());
    let info = outcome.evaluation_error.expect("an unknown function raises");
    assert_eq!(info.variant, "LifecycleWithEvaluationFailed");
    assert!(
        info.msg.contains("failure[0].proxy.with.metadata.area[1]"),
        "message roots at the exact nested path: {}",
        info.msg
    );
    assert!(
        info.msg.contains("@next.md"),
        "message names the target: {}",
        info.msg
    );
    assert!(
        !info.msg.contains("s3cret-value"),
        "an unrelated overlay value must not be echoed: {}",
        info.msg
    );
}

#[test]
fn malformed_expression_and_unknown_function_raise() {
    for with in [
        // Unknown function, whole-value and mixed.
        json!({"x": "{{ nope(1) }}"}),
        json!({"x": "prefix {{ nope(1) }}"}),
    ] {
        let outcome = run_failure(proxy_stack(with.clone()), json!({}), None);
        assert!(outcome.control.is_none(), "{with}: no handoff");
        assert_eq!(
            outcome
                .evaluation_error
                .unwrap_or_else(|| panic!("{with}: expected a raise"))
                .variant,
            "LifecycleWithEvaluationFailed",
            "{with}"
        );
    }
}

#[test]
fn a_malformed_span_in_mixed_text_is_a_parse_error() {
    // Like a whole-value span, a mixed string's spans are parsed when the
    // stack is, so the typo never waits for the event to fire.
    let error = parse_lifecycle_config(&proxy_stack(json!({"x": "prefix {{ 1 + }}"})), Path::new("router.md"))
        .expect_err("malformed span rejected");
    let CompositionError::LifecycleActionInvalidLongForm { message, .. } = &error else {
        panic!("expected LifecycleActionInvalidLongForm, got {error:?}");
    };
    assert!(message.contains("failure[0].proxy.with.x"), "{message}");
}

#[test]
fn evaluation_is_atomic_across_the_whole_mapping() {
    // A later failing key must not leave the earlier keys installed anywhere,
    // and the source stays active for attribution. The overlay only exists on
    // the handoff, so "no partial overlay" is observable as "no handoff".
    let outcome = run_failure(
        proxy_stack(json!({"good": "{{ present }}", "bad": "{{ absent_root() }}"})),
        json!({"present": "value"}),
        None,
    );
    assert!(
        outcome.control.is_none(),
        "one failing value aborts the whole handoff"
    );
    assert!(outcome.evaluation_error.is_some());
}

#[test]
fn a_failing_target_never_evaluates_the_overlay() {
    // Target resolution comes first, so an unresolvable target aborts before
    // the mapping is touched — the diagnostic is the target's, not `with`'s.
    let outcome = run_failure(
        json!({
            "failure": [
                {
                    "proxy": { "target": "{{ absent_root() }}", "with": { "x": "{{ also_absent() }}" } },
                },
            ],
        }),
        json!({}),
        None,
    );
    assert!(outcome.control.is_none());
    let info = outcome.evaluation_error.expect("target raise");
    assert_eq!(info.variant, "proxy", "the target failure is attributed to the action");
}

#[test]
fn no_error_does_not_suppress_an_overlay_failure() {
    // `no_error` is universal on key/value actions and stays accepted, but it
    // only ever suppressed *dispatch*. Proxy has no dispatch phase, so an
    // overlay raise remains fatal.
    let outcome = run_failure(
        json!({
            "failure": [
                {
                    "proxy": {
                        "target": "@next.md",
                        "no_error": true,
                        "with": { "x": "{{ absent_root() }}" },
                    },
                },
            ],
        }),
        json!({}),
        None,
    );
    assert!(outcome.control.is_none(), "`no_error` must not smuggle a handoff through");
    assert!(
        outcome.action_error.is_none(),
        "an overlay raise is an evaluation error, not a suppressible dispatch error"
    );
    assert_eq!(
        outcome
            .evaluation_error
            .expect("still raises under no_error")
            .variant,
        "LifecycleWithEvaluationFailed"
    );
}

// ---------------------------------------------------------------------------
// Handoff assembly
// ---------------------------------------------------------------------------

#[test]
fn location_identifies_the_authored_action() {
    let outcome = run_failure(
        json!({
            "failure": [
                { "info": "noise" },
                {
                    "when": "false",
                    "then": [{ "say": "skipped" }],
                    "else": [
                        { "info": "noise" },
                        { "proxy": { "target": "@next.md", "with": { "x": 1 } } },
                    ],
                },
            ],
        }),
        json!({}),
        None,
    );
    let (_, _, location) = proxy_of(&outcome);
    assert_eq!(location.signal(), LifecycleSignal::Failure);
    assert_eq!(location.to_string(), "failure[1].else[1].proxy");
}

#[test]
fn a_handoff_assembles_into_an_evaluated_request_losslessly() {
    // Evaluation owns everything but the invocation-wide chain, which is run
    // ledger state the coordinator supplies. Nothing else is missing.
    let outcome = run_failure(
        proxy_stack(json!({"attempt": "{{ iteration }}"})),
        json!({"iteration": 4}),
        None,
    );
    let (target, overlay, location) = proxy_of(&outcome);
    let chain = vec![PathBuf::from("router.md")];
    let request = EvaluatedProxyRequest::new(
        target.to_string(),
        crate::test_support::call_inputs(overlay.iter().map(|(key, value)| (key.as_str(), value.clone()))),
        ProxyProvenance::new(PathBuf::from("router.md"), location, chain.clone()),
    );

    assert_eq!(request.target(), "@next.md");
    assert_eq!(crate::test_support::supplied(request.inputs(), "attempt"), Some(&json!(4)));
    assert_eq!(request.provenance().signal(), LifecycleSignal::Failure);
    assert_eq!(request.provenance().source_path(), Path::new("router.md"));
    assert_eq!(request.provenance().chain(), chain.as_slice());
}

#[test]
fn nested_ctx_refs_resolve_against_one_captured_snapshot() {
    take_proxy_with_fallback_capture_hints();
    let outcome = run_failure(
        proxy_stack(json!({
            "host_os": "{{ ctx.os }}",
            "nested": {"deep": ["{{ ctx.agent }}"]}
        })),
        json!({}),
        None,
    );
    let (_, overlay, _) = proxy_of(&outcome);
    let host_os = overlay
        .get("host_os")
        .and_then(Value::as_str)
        .expect("ctx.os resolves to a string");
    let agent = overlay
        .get("nested")
        .and_then(|nested| nested.pointer("/deep/0"))
        .and_then(Value::as_str)
        .expect("ctx.agent resolves to a string");
    assert!(!host_os.is_empty(), "ctx.os must be populated: {overlay:?}");
    assert!(!agent.is_empty(), "ctx.agent must be populated: {overlay:?}");

    let capture_hints = take_proxy_with_fallback_capture_hints();
    assert_eq!(
        capture_hints.len(),
        1,
        "the whole proxy.with overlay must use one fallback capture"
    );
    let combined_hint = &capture_hints[0];
    assert!(
        combined_hint.split_whitespace().any(|path| path == "ctx.os"),
        "the combined scan must include the top-level OS context group: {combined_hint:?}"
    );
    assert!(
        combined_hint
            .split_whitespace()
            .any(|path| path == "ctx.agent"),
        "the combined scan must include the nested agent context group: {combined_hint:?}"
    );
}
