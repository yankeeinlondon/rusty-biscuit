//! event time interpolation executor tests.

use super::*;

#[test]
fn message_interpolates_frontmatter_in_literal() {
    let config = parse_lifecycle_config(
        &json!({ "success": [{ "info": { "text": "done {{ name }}" } }] }),
        Path::new("t.md"),
    )
    .unwrap();
    let fm = map(json!({"name": "alpha"}));
    let (_dir, engine) = temp_engine();
    let shell = MockShell::new(0);
    let recorder = Recorder::default();
    let harness = Harness::default();
    let context = ctx(
        LifecycleSignal::Success,
        &fm,
        None,
        &engine,
        &shell,
        &recorder,
        &harness,
        Path::new("t.md"),
    );
    context.execute_event(&config);
    assert_eq!(recorder.events(), vec![Emitted::Info("done alpha".to_string())]);
}

fn io_err(msg: &str) -> LifecycleErrorInfo {
    LifecycleErrorInfo {
        kind: "ClaudineError",
        variant: "Io".to_string(),
        msg: msg.to_string(),
        snapshot: None,
        property: None,
        reason: crate::composition::LifecycleEvaluationReason::Expression,
        cause: None,
        event: Default::default(),
    }
}

/// Top-level `failure.message: "{{err.message}}"` is a deferred (raw) key that
/// must interpolate the real error at event-time — the original bug.
#[test]
fn top_level_message_interpolates_err_at_event_time() {
    let config = parse_lifecycle_config(
        &json!({"failure": {"message": "❌️ {{err.message}}"}}),
        Path::new("t.md"),
    )
    .unwrap();
    let fm = map(json!({}));
    let err = io_err("disk full");
    let (_dir, engine) = temp_engine();
    let shell = MockShell::new(0);
    let recorder = Recorder::default();
    let harness = Harness::default();
    let context = ctx(
        LifecycleSignal::Failure,
        &fm,
        Some(&err),
        &engine,
        &shell,
        &recorder,
        &harness,
        Path::new("t.md"),
    );
    context.execute_event(&config);
    assert_eq!(
        recorder.events(),
        vec![Emitted::Message("❌️ disk full".to_string())]
    );
}

/// A `failure` stack `message(❌️ {{err.message}})` renders the real error
/// end-to-end through composition (parse → executor → DM2).
#[test]
fn stack_message_interpolates_err_at_event_time() {
    let config = parse_lifecycle_config(
        &json!({ "failure": [{ "message": "❌️ {{err.message}}" }] }),
        Path::new("t.md"),
    )
    .unwrap();
    let fm = map(json!({}));
    let err = io_err("disk full");
    let (_dir, engine) = temp_engine();
    let shell = MockShell::new(0);
    let recorder = Recorder::default();
    let harness = Harness::default();
    let context = ctx(
        LifecycleSignal::Failure,
        &fm,
        Some(&err),
        &engine,
        &shell,
        &recorder,
        &harness,
        Path::new("t.md"),
    );
    context.execute_event(&config);
    assert_eq!(
        recorder.events(),
        vec![Emitted::Message("❌️ disk full".to_string())]
    );
}

/// A mixed body resolves both an early-binding frontmatter span (`phase`)
/// and a late-binding global span (`err.message`) at event-time.
#[test]
fn mixed_body_resolves_both_spans_at_event_time() {
    let config = parse_lifecycle_config(
        &json!({ "failure": [{ "message": "phase {{phase}} failed: {{err.message}}" }] }),
        Path::new("t.md"),
    )
    .unwrap();
    let fm = map(json!({"phase": 6}));
    let err = io_err("disk full");
    let (_dir, engine) = temp_engine();
    let shell = MockShell::new(0);
    let recorder = Recorder::default();
    let harness = Harness::default();
    let context = ctx(
        LifecycleSignal::Failure,
        &fm,
        Some(&err),
        &engine,
        &shell,
        &recorder,
        &harness,
        Path::new("t.md"),
    );
    context.execute_event(&config);
    assert_eq!(
        recorder.events(),
        vec![Emitted::Message("phase 6 failed: disk full".to_string())]
    );
}

/// Currentness: the same lifecycle config re-resolves `{{phase}}` against
/// each event's live frontmatter, so a loop message reflects the current
/// iteration's value (the raw deferred subtree stays the stored definition).
#[test]
fn message_reflects_current_frontmatter_per_event() {
    let config = parse_lifecycle_config(
        &json!({ "success": [{ "message": "iter {{phase}}" }] }),
        Path::new("t.md"),
    )
    .unwrap();
    let (_dir, engine) = temp_engine();
    let shell = MockShell::new(0);
    let harness = Harness::default();
    for (phase, expected) in [(1u64, "iter 1"), (2u64, "iter 2")] {
        let fm = map(json!({ "phase": phase }));
        let recorder = Recorder::default();
        let context = ctx(
            LifecycleSignal::Success,
            &fm,
            None,
            &engine,
            &shell,
            &recorder,
            &harness,
            Path::new("t.md"),
        );
        context.execute_event(&config);
        assert_eq!(recorder.events(), vec![Emitted::Message(expected.to_string())]);
    }
}

/// Event-time rendering stays identical to Darkmatter subtree composition;
/// Claudine does not introduce a second interpolation engine.
#[test]
fn event_time_rendering_matches_compose() {
    use darkmatter::markdown::compose::EffectiveStateBuilder;
    use darkmatter::markdown::compose::subtree::compose_subtree;

    let template = "phase {{phase}}: {{err.message}}";
    let err = io_err("disk full");

    // Executor path.
    let config = parse_lifecycle_config(
        &json!({ "failure": [{ "message": template }] }),
        Path::new("t.md"),
    )
    .unwrap();
    let fm = map(json!({"phase": 6}));
    let (_dir, engine) = temp_engine();
    let shell = MockShell::new(0);
    let recorder = Recorder::default();
    let harness = Harness::default();
    let context = ctx(
        LifecycleSignal::Failure,
        &fm,
        Some(&err),
        &engine,
        &shell,
        &recorder,
        &harness,
        Path::new("t.md"),
    );
    context.execute_event(&config);
    let Emitted::Message(executor_text) = &recorder.events()[0] else {
        panic!("expected a Message emission");
    };

    // Direct DM2 subtree compose for the same string + data.
    let state = EffectiveStateBuilder::new()
        .with_frontmatter(
            [("phase".to_string(), json!(6))].into_iter().collect(),
        )
        .with_context(
            darkmatter::markdown::compose::ComposeContext::capture_for_content(
                Path::new("."),
                "",
            ),
        )
        .build()
        .unwrap();
    let compose_value = compose_subtree(
        &json!(template),
        &state,
        crate::composition::lifecycle::bindings::runtime_bindings(
            crate::composition::lifecycle::bindings::LifecycleScope::Event(LifecycleSignal::Failure),
            crate::composition::lifecycle::bindings::LifecycleValues {
                err: Some(&err),
                ..Default::default()
            },
        )
        .1,
    )
    .unwrap();
    assert_eq!(executor_text, compose_value.as_str().unwrap());
    assert_eq!(executor_text, "phase 6: disk full");
}

/// Phase 7 reproduction fixture (acceptance criterion 1): a top-level
/// `failure` block shaped like `prompts/implement-plan.md` — both a `say`
/// and a `message` field mixing an early-binding frontmatter span
/// (`{{phase}}`) with the late-binding `err` global — renders the real
/// values when the failure event fires. This is the original bug: before
/// late binding, `{{err.message}}` collapsed to empty at compose time.
#[test]
fn reproduction_failure_block_renders_real_error_at_event_time() {
    let config = parse_lifecycle_config(
        &json!({"failure": {
            "say": "Phase {{phase}} ran into problems!",
            "message": "❌️ phase {{phase}} failed: {{err.message}}",
        }}),
        Path::new("t.md"),
    )
    .unwrap();
    let fm = map(json!({"phase": 6}));
    let err = io_err("disk full");
    let (_dir, engine) = temp_engine();
    let shell = MockShell::new(0);
    let recorder = Recorder::default();
    let harness = Harness::default();
    let context = ctx(
        LifecycleSignal::Failure,
        &fm,
        Some(&err),
        &engine,
        &shell,
        &recorder,
        &harness,
        Path::new("t.md"),
    );
    context.execute_event(&config);
    assert_eq!(
        recorder.events(),
        vec![
            Emitted::Message("❌️ phase 6 failed: disk full".to_string()),
            Emitted::Speech("Phase 6 ran into problems!".to_string()),
        ]
    );
}

// ── Phase 5 (C4): fail-closed event-time resolution ─────────────────

/// A reference whose root is a *known* frontmatter key that resolves to
/// `null`/empty renders empty and does **not** error (5.6).
#[test]
fn known_but_empty_reference_renders_empty() {
    let config = parse_lifecycle_config(
        &json!({ "success": [{ "message": "spec={{spec_file}}" }] }),
        Path::new("t.md"),
    )
    .unwrap();
    let fm = map(json!({"spec_file": null}));
    let (_dir, engine) = temp_engine();
    let shell = MockShell::new(0);
    let recorder = Recorder::default();
    let harness = Harness::default();
    let context = ctx(
        LifecycleSignal::Success,
        &fm,
        None,
        &engine,
        &shell,
        &recorder,
        &harness,
        Path::new("t.md"),
    );
    let outcome = context.execute_event(&config);
    assert_eq!(outcome, LifecycleEventOutcome::default());
    assert_eq!(recorder.events(), vec![Emitted::Message("spec=".to_string())]);
}

/// A typo is an absent document property, not an error (R1): the whole-value
/// span is `null`, which a message renders empty. A genuine defect still fails
/// closed (see `expression_raise_keeps_the_missing_path_hint`).
#[test]
fn a_typo_in_a_stack_message_is_an_absent_property() {
    let config = parse_lifecycle_config(
        &json!({ "success": [{ "message": "{{spec_fil}}" }] }),
        Path::new("t.md"),
    )
    .unwrap();
    let fm = map(json!({"spec_file": "x"}));
    let (_dir, engine) = temp_engine();
    let shell = MockShell::new(0);
    let recorder = Recorder::default();
    let harness = Harness::default();
    let context = ctx(
        LifecycleSignal::Success,
        &fm,
        None,
        &engine,
        &shell,
        &recorder,
        &harness,
        Path::new("t.md"),
    );
    let outcome = context.execute_event(&config);
    assert_eq!(outcome, LifecycleEventOutcome::default());
    assert_eq!(recorder.events(), vec![Emitted::Message(String::new())]);
}

/// A top-level field reading an absent document property is not an error: the
/// property is `null`, which a message renders empty (R1).
#[test]
fn top_level_absent_property_renders_empty() {
    let config = parse_lifecycle_config(
        &json!({"success": {"message": "{{spec_fil}}"}}),
        Path::new("t.md"),
    )
    .unwrap();
    let fm = map(json!({}));
    let (_dir, engine) = temp_engine();
    let shell = MockShell::new(0);
    let recorder = Recorder::default();
    let harness = Harness::default();
    let context = ctx(
        LifecycleSignal::Success,
        &fm,
        None,
        &engine,
        &shell,
        &recorder,
        &harness,
        Path::new("t.md"),
    );
    let outcome = context.execute_event(&config);
    assert!(outcome.evaluation_error.is_none(), "{:?}", outcome.evaluation_error);
    assert!(outcome.action_error.is_none());
    assert_eq!(recorder.events(), vec![Emitted::Message(String::new())]);
}

/// A known reference whose value is itself template text is data (N10): the
/// value is dispatched verbatim, never expanded a second time and never
/// refused.
#[test]
fn a_frontmatter_value_holding_template_text_is_sent_verbatim() {
    let config = parse_lifecycle_config(
        &json!({ "success": [{ "info": { "text": "{{tmpl}}" } }] }),
        Path::new("t.md"),
    )
    .unwrap();
    // `x` is defined, so a second expansion would visibly render `second`.
    let fm = map(json!({"tmpl": "{{x}} and {{…}} and $(echo X)", "x": "second"}));
    let (_dir, engine) = temp_engine();
    let shell = MockShell::new(0);
    let recorder = Recorder::default();
    let harness = Harness::default();
    let context = ctx(
        LifecycleSignal::Success,
        &fm,
        None,
        &engine,
        &shell,
        &recorder,
        &harness,
        Path::new("t.md"),
    );
    let outcome = context.execute_event(&config);
    assert!(outcome.evaluation_error.is_none(), "{:?}", outcome.evaluation_error);
    assert_eq!(
        recorder.events(),
        vec![Emitted::Info("{{x}} and {{…}} and $(echo X)".to_string())]
    );
}

/// The same holds for a top-level field and for mixed authored text: the
/// authored span is scanned once, and what it inserts is kept as text.
#[test]
fn a_top_level_field_inserts_template_text_once() {
    let config = parse_lifecycle_config(
        &json!({"success": {"message": "done: {{ tmpl }}"}}),
        Path::new("t.md"),
    )
    .unwrap();
    let fm = map(json!({"tmpl": "in {{ctx.repo_name}}"}));
    let (_dir, engine) = temp_engine();
    let shell = MockShell::new(0);
    let recorder = Recorder::default();
    let harness = Harness::default();
    let context = ctx(
        LifecycleSignal::Success,
        &fm,
        None,
        &engine,
        &shell,
        &recorder,
        &harness,
        Path::new("t.md"),
    );
    let outcome = context.execute_event(&config);
    assert!(outcome.evaluation_error.is_none(), "{:?}", outcome.evaluation_error);
    assert_eq!(
        recorder.events(),
        vec![Emitted::Message("done: in {{ctx.repo_name}}".to_string())]
    );
}

/// An authored span reading an absent document property renders empty in a
/// mixed string; it is not refused (R1).
#[test]
fn an_authored_span_with_an_absent_property_renders_empty() {
    let config = parse_lifecycle_config(
        &json!({"success": {"message": "done: {{ tmpl_typo }}"}}),
        Path::new("t.md"),
    )
    .unwrap();
    let fm = map(json!({"tmpl": "x"}));
    let (_dir, engine) = temp_engine();
    let shell = MockShell::new(0);
    let recorder = Recorder::default();
    let harness = Harness::default();
    let context = ctx(
        LifecycleSignal::Success,
        &fm,
        None,
        &engine,
        &shell,
        &recorder,
        &harness,
        Path::new("t.md"),
    );
    let outcome = context.execute_event(&config);
    assert!(outcome.evaluation_error.is_none(), "{:?}", outcome.evaluation_error);
    assert_eq!(recorder.events(), vec![Emitted::Message("done: ".to_string())]);
}

/// A genuine expression raise keeps the missing-path hint and gains the
/// `when` property it raised in.
#[test]
fn expression_raise_keeps_the_missing_path_hint() {
    use biscuit_terminal::errors::BlockError;
    use biscuit_terminal::utils::escape_codes::strip_escape_codes;

    let config = parse_lifecycle_config(
        &json!({
            "success": [{ "when": "false", "then": ["stop"] }, { "when": "missing_key() == 1", "then": ["stop"] }],
        }),
        Path::new("t.md"),
    )
    .unwrap();
    let fm = map(json!({}));
    let (_dir, engine) = temp_engine();
    let shell = MockShell::new(0);
    let recorder = Recorder::default();
    let harness = Harness::default();
    let context = ctx(
        LifecycleSignal::Success,
        &fm,
        None,
        &engine,
        &shell,
        &recorder,
        &harness,
        Path::new("t.md"),
    );
    let info = context
        .execute_event(&config)
        .evaluation_error
        .expect("an unknown function in a guard raises");
    assert_eq!(info.property.as_deref(), Some("success[1].when"));
    assert_eq!(info.reason, crate::composition::LifecycleEvaluationReason::Expression);

    let err = CompositionError::lifecycle_evaluation("success", "t.md", &info);
    let rendered = strip_escape_codes(err.report_block_error_optimistic(Some(200)));
    assert!(rendered.contains("success[1].when"), "{rendered}");
    assert!(rendered.contains("resolve the missing"), "{rendered}");
    assert!(!rendered.contains("concatenate with"), "{rendered}");
}


// ── the expression layer's typed transport (spec §D1/§D4/§D10) ──────────────

/// An interpolation that raises inside Darkmatter reaches the snapshot as the
/// typed `LifecycleExprError`, and the projection leaves the `err.*` matching
/// surface exactly where it was.
///
/// This is the property that makes retyping the executor's expression layer
/// behavior-neutral: the Darkmatter cause carries no *Claudine* facets, so
/// `select_effective_diagnostic` finds nothing to classify with and
/// `err.type` / `err.code` keep their action-failure spellings instead of
/// silently flipping to `category` / `code` aliases and breaking authored rules.
#[test]
fn evaluation_raise_projects_typed_cause_without_moving_err_aliases() {
    let config = parse_lifecycle_config(
        &json!({ "success": [{ "message": "{{ no_such_function() }}" }] }),
        Path::new("t.md"),
    )
    .unwrap();
    let fm = map(json!({}));
    let (_dir, engine) = temp_engine();
    let shell = MockShell::new(0);
    let recorder = Recorder::default();
    let harness = Harness::default();
    let context = ctx(
        LifecycleSignal::Success,
        &fm,
        None,
        &engine,
        &shell,
        &recorder,
        &harness,
        Path::new("t.md"),
    );
    let outcome = context.execute_event(&config);
    let info = outcome
        .evaluation_error
        .expect("an unknown function is an expression-layer raise");

    assert_eq!(info.kind, "LifecycleAction");
    assert_eq!(info.variant, "message");
    assert!(
        info.snapshot.is_none(),
        "a Darkmatter cause supplies no Claudine facets, so none project (and \
         with no snapshot there is no `err.cause` either)"
    );
    assert!(recorder.events().is_empty(), "nothing dispatched");

    // `err.message` is one escape-free line that keeps the raise's own words;
    // delivery routes fit its length, the projection does not.
    assert!(!info.msg.contains('\n'));
    assert!(!info.msg.contains('\u{1b}'));
    assert!(info.msg.contains("no_such_function"), "msg: {}", info.msg);
}

/// A long `err.message` reaches a `say` action whole, and delivering it does not
/// change the error the next action reads.
#[test]
fn a_long_err_msg_reaches_speech_whole_and_unchanged() {
    let config = parse_lifecycle_config(
        &json!({ "failure": [{ "say": "{{ err.message }}" }, { "message": "{{ err.message }}" }] }),
        Path::new("t.md"),
    )
    .unwrap();
    let fm = map(json!({}));
    let text = format!("{}SAY-END", "the disk filled up ".repeat(32));
    assert!(text.chars().count() >= 600);
    let err = io_err(&text);
    let before = err.clone();
    let (_dir, engine) = temp_engine();
    let shell = MockShell::new(0);
    let recorder = Recorder::default();
    let harness = Harness::default();
    let context = ctx(
        LifecycleSignal::Failure,
        &fm,
        Some(&err),
        &engine,
        &shell,
        &recorder,
        &harness,
        Path::new("t.md"),
    );
    context.execute_event(&config);

    assert_eq!(
        recorder.events(),
        vec![Emitted::Speech(text.clone()), Emitted::Message(text)]
    );
    assert_eq!(err, before, "delivery must not mutate err");
}

/// The `Prose` arm carries a failure the expression layer describes itself, and
/// round-trips its text unchanged through `Display` — the message is a user
/// surface.
#[test]
fn lifecycle_expr_error_prose_arm_round_trips_its_text() {
    let error = LifecycleExprError::Prose("expected a number, got \"x\"".to_string());
    assert_eq!(error.to_string(), "expected a number, got \"x\"");
    assert!(std::error::Error::source(&error).is_none());
}

/// A refresh capability scripted with one answer, shared by the lazy-root
/// tests below.
#[derive(Debug)]
struct OneKeyRefresh {
    key: &'static str,
    value: std::sync::Mutex<String>,
}

impl OneKeyRefresh {
    fn new(key: &'static str, value: &str) -> std::sync::Arc<Self> {
        std::sync::Arc::new(Self {
            key,
            value: std::sync::Mutex::new(value.to_string()),
        })
    }

    fn set(&self, value: &str) {
        *self.value.lock().expect("scripted value mutex") = value.to_string();
    }

    fn authority(self: &std::sync::Arc<Self>) -> darkmatter::markdown::compose::CurrentAuthority {
        darkmatter::markdown::compose::CurrentAuthority::default().with_provider(self.clone())
    }
}

impl darkmatter::markdown::compose::CurrentProvider for OneKeyRefresh {
    fn refresh(&self, key: &str) -> darkmatter::markdown::compose::CurrentRefresh {
        use darkmatter::markdown::compose::CurrentRefresh;
        if key == self.key {
            return CurrentRefresh::Observed(Value::String(
                self.value.lock().expect("scripted value mutex").clone(),
            ));
        }
        CurrentRefresh::Unsupported
    }
}

/// `current.*` resolves in **every** lifecycle event, not just the ones that
/// happen to carry an error or a timing snapshot.
///
/// Each event builds its own effective state, so a regression that wired the
/// refresh authority into one route would leave the rest silently empty —
/// which renders as a blank operational message rather than a failure.
#[test]
fn current_resolves_in_every_lifecycle_event() {
    let provider = OneKeyRefresh::new("branch", "main");
    let authority = provider.authority();

    for signal in LifecycleSignal::ALL {
        let event_key = match signal {
            LifecycleSignal::Initialize => "initialize",
            LifecycleSignal::Start => "start",
            LifecycleSignal::Success => "success",
            LifecycleSignal::Blocked => "blocked",
            LifecycleSignal::Failure => "failure",
            LifecycleSignal::Finalize => "finalize",
            LifecycleSignal::Loop => "loop",
            LifecycleSignal::Cancelled => "cancelled",
        };
        let stack = json!([{ "info": { "text": "on {{ current.branch }}" } }]);
        let frontmatter = if signal == LifecycleSignal::Loop {
            json!({ "loop": { "while": "true", "gate": stack } })
        } else {
            json!({ event_key: stack })
        };
        let config = parse_lifecycle_config(
            &frontmatter,
            Path::new("t.md"),
        )
        .unwrap();
        let fm = map(json!({}));
        let (_dir, engine) = temp_engine();
        let shell = MockShell::new(0);
        let recorder = Recorder::default();
        let harness = Harness::default();
        let context = StackExecutionContext {
            current: Some(authority.clone()),
            ..ctx(
                signal,
                &fm,
                None,
                &engine,
                &shell,
                &recorder,
                &harness,
                Path::new("t.md"),
            )
        };
        context.execute_event(&config);
        assert_eq!(
            recorder.events(),
            vec![Emitted::Info("on main".to_string())],
            "`current.branch` must resolve in the `{event_key}` event"
        );
    }
}

/// A later event observes the fact as it stands then.
///
/// The memo lives inside one expression evaluation (Q2), and every event
/// builds a fresh state, so a branch that moved between `start` and `success`
/// is reported by `success` rather than replayed from `start`.
#[test]
fn a_later_event_observes_a_fact_that_changed_since_the_earlier_one() {
    let provider = OneKeyRefresh::new("branch", "main");
    let authority = provider.authority();
    let config = parse_lifecycle_config(
        &json!({
            "start": [{ "info": { "text": "{{ current.branch }}" } }],
            "success": [{ "info": { "text": "{{ current.branch }}" } }],
        }),
        Path::new("t.md"),
    )
    .unwrap();
    let fm = map(json!({}));
    let (_dir, engine) = temp_engine();
    let shell = MockShell::new(0);
    let recorder = Recorder::default();
    let harness = Harness::default();

    let event = |signal| StackExecutionContext {
        current: Some(authority.clone()),
        ..ctx(
            signal,
            &fm,
            None,
            &engine,
            &shell,
            &recorder,
            &harness,
            Path::new("t.md"),
        )
    };

    event(LifecycleSignal::Start).execute_event(&config);
    provider.set("feat/x");
    event(LifecycleSignal::Success).execute_event(&config);

    assert_eq!(
        recorder.events(),
        vec![
            Emitted::Info("main".to_string()),
            Emitted::Info("feat/x".to_string()),
        ],
        "each event observes the branch as it stood when that event fired"
    );
}

/// Fail-closed at the dispatch boundary: an event whose invocation holds no
/// capability emits an empty value rather than a host observation.
#[test]
fn an_event_without_a_refresh_capability_emits_empty_rather_than_probing() {
    let config = parse_lifecycle_config(
        &json!({ "success": [{ "info": { "text": "host=[{{ current.hostname }}]" } }] }),
        Path::new("t.md"),
    )
    .unwrap();
    let fm = map(json!({}));
    let (_dir, engine) = temp_engine();
    let shell = MockShell::new(0);
    let recorder = Recorder::default();
    let harness = Harness::default();
    let context = ctx(
        LifecycleSignal::Success,
        &fm,
        None,
        &engine,
        &shell,
        &recorder,
        &harness,
        Path::new("t.md"),
    );
    context.execute_event(&config);
    assert_eq!(
        recorder.events(),
        vec![Emitted::Info("host=[]".to_string())],
        "no capability means `null`, never this host's real name"
    );
}

/// `current_env` is an ordinary frontmatter property at event time: the
/// document's value renders, never the process environment.
#[test]
fn current_env_at_event_time_reads_the_frontmatter_property() {
    let config = parse_lifecycle_config(
        &json!({ "success": [{ "info": { "text": "v=[{{ current_env.HOME }}]" } }] }),
        Path::new("t.md"),
    )
    .unwrap();
    let fm = map(json!({"current_env": {"HOME": "userland"}}));
    let (_dir, engine) = temp_engine();
    let shell = MockShell::new(0);
    let recorder = Recorder::default();
    let harness = Harness::default();

    ctx(
        LifecycleSignal::Success,
        &fm,
        None,
        &engine,
        &shell,
        &recorder,
        &harness,
        Path::new("t.md"),
    )
    .execute_event(&config);

    assert_eq!(recorder.events(), vec![Emitted::Info("v=[userland]".to_string())]);
}
