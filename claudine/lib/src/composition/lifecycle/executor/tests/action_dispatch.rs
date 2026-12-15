//! action dispatch executor tests.

use super::*;

#[test]
fn communication_actions_fire_in_stack_order() {
    let config = parse_lifecycle_config(
        &json!({ "success": [{ "stderr": "top-level first" }, { "info": "then the stack" }] }),
        Path::new("test.md"),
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
        Path::new("test.md"),
    );

    let outcome = context.execute_event(&config);
    assert_eq!(outcome, LifecycleEventOutcome::default());
    assert_eq!(
        recorder.events(),
        vec![
            Emitted::Stderr("top-level first".to_string()),
            Emitted::Info("then the stack".to_string()),
        ]
    );
}

#[test]
fn success_channel_top_level_and_stack_route_to_emit_success() {
    let config = parse_lifecycle_config(
        &json!({ "success": [{ "success": "top-level success" }, { "success": "stack success" }] }),
        Path::new("test.md"),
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
        Path::new("test.md"),
    );

    let outcome = context.execute_event(&config);
    assert_eq!(outcome, LifecycleEventOutcome::default());
    assert_eq!(
        recorder.events(),
        vec![
            Emitted::Success("top-level success".to_string()),
            Emitted::Success("stack success".to_string()),
        ]
    );
}

#[test]
fn top_level_message_fallback_resolves_to_default_for_unknown_optional() {
    // A root-dictionary communication verb whose value uses the documented
    // `{{ missing || 'default' }}` migration path must resolve to the
    // fallback at event-time through the real executor, never erroring on
    // the unknown optional root.
    let config = parse_lifecycle_config(
        &json!({
            "failure": {
                "message": "{{ missing_optional || 'default' }}"
            }
        }),
        Path::new("test.md"),
    )
    .unwrap();

    let fm = map(json!({}));
    let (_dir, engine) = temp_engine();
    let shell = MockShell::new(0);
    let recorder = Recorder::default();
    let harness = Harness::default();
    let context = ctx(
        LifecycleSignal::Failure,
        &fm,
        None,
        &engine,
        &shell,
        &recorder,
        &harness,
        Path::new("test.md"),
    );

    let outcome = context.execute_event(&config);
    assert_eq!(outcome, LifecycleEventOutcome::default());
    assert_eq!(
        recorder.events(),
        vec![Emitted::Message("default".to_string())]
    );
}

#[test]
fn stdout_channel_top_level_and_stack_route_to_emit_stdout() {
    let config = parse_lifecycle_config(
        &json!({ "success": [{ "stdout": "top-level stdout" }, { "stdout": "stack stdout" }] }),
        Path::new("test.md"),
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
        Path::new("test.md"),
    );

    let outcome = context.execute_event(&config);
    assert_eq!(outcome, LifecycleEventOutcome::default());
    assert_eq!(
        recorder.events(),
        vec![
            Emitted::Stdout("top-level stdout".to_string()),
            Emitted::Stdout("stack stdout".to_string()),
        ]
    );
}

#[test]
fn shell_action_runs_command() {
    let config = parse_lifecycle_config(
        &json!({ "start": [{ "shell": "git status --short" }] }),
        Path::new("t.md"),
    )
    .unwrap();
    let fm = map(json!({}));
    let (_dir, engine) = temp_engine();
    let shell = MockShell::new(0);
    let recorder = Recorder::default();
    let harness = Harness::default();
    let context = ctx(
        LifecycleSignal::Start,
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
    assert_eq!(shell.commands(), vec!["git status --short".to_string()]);
}

#[test]
fn shell_nonzero_at_setup_routes_to_failure() {
    let config = parse_lifecycle_config(
        &json!({ "start": [{ "shell": { "command": "false", "on_error": "build failed" } }] }),
        Path::new("t.md"),
    )
    .unwrap();
    let fm = map(json!({}));
    let (_dir, engine) = temp_engine();
    let shell = MockShell::new(1);
    let recorder = Recorder::default();
    let harness = Harness::default();
    let context = ctx(
        LifecycleSignal::Start,
        &fm,
        None,
        &engine,
        &shell,
        &recorder,
        &harness,
        Path::new("t.md"),
    );
    let outcome = context.execute_event(&config);
    assert!(outcome.action_error.is_some());
    assert!(outcome.routes_to_failure(LifecycleSignal::Start));
    // on_error was surfaced as a warning.
    assert_eq!(recorder.events(), vec![Emitted::Warn("build failed".to_string())]);
}

#[test]
fn shell_nonzero_at_terminal_does_not_route_to_failure() {
    let config = parse_lifecycle_config(
        &json!({ "success": [{ "shell": "false" }] }),
        Path::new("t.md"),
    )
    .unwrap();
    let fm = map(json!({}));
    let (_dir, engine) = temp_engine();
    let shell = MockShell::new(2);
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
    assert!(outcome.action_error.is_some());
    assert!(!outcome.routes_to_failure(LifecycleSignal::Success));
}

#[test]
fn no_error_suppresses_propagation_and_continues() {
    let config = parse_lifecycle_config(
        &json!({
            "start": [{ "shell": { "command": "false", "no_error": true } }, { "info": "reached" }],
        }),
        Path::new("t.md"),
    )
    .unwrap();
    let fm = map(json!({}));
    let (_dir, engine) = temp_engine();
    let shell = MockShell::new(1);
    let recorder = Recorder::default();
    let harness = Harness::default();
    let context = ctx(
        LifecycleSignal::Start,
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
    assert_eq!(recorder.events(), vec![Emitted::Info("reached".to_string())]);
}

/// `no_error` is scoped to side-effect dispatch failures: an action whose
/// message interpolation *raises* (an unknown function) must still surface as
/// an evaluation error and halt the stack even when `no_error: true` is set.
#[test]
fn no_error_does_not_suppress_evaluation_raise() {
    let config = parse_lifecycle_config(
        &json!({
            "start": [
                { "message": { "no_error": true, "text": "{{ no_such_fn(spec_file) }}" } },
                { "info": "unreached" },
            ],
        }),
        Path::new("t.md"),
    )
    .unwrap();
    let fm = map(json!({"spec_file": "x"}));
    let (_dir, engine) = temp_engine();
    let shell = MockShell::new(0);
    let recorder = Recorder::default();
    let harness = Harness::default();
    let context = ctx(
        LifecycleSignal::Start,
        &fm,
        None,
        &engine,
        &shell,
        &recorder,
        &harness,
        Path::new("t.md"),
    );
    let outcome = context.execute_event(&config);
    assert!(
        outcome.evaluation_error.is_some(),
        "an evaluation raise halts despite no_error"
    );
    assert!(outcome.action_error.is_none());
    assert!(recorder.events().is_empty(), "the stack stopped at the raise");
}

#[test]
fn errored_action_stops_remaining_actions() {
    let config = parse_lifecycle_config(
        &json!({ "start": [{ "shell": "false" }, { "info": "unreached" }] }),
        Path::new("t.md"),
    )
    .unwrap();
    let fm = map(json!({}));
    let (_dir, engine) = temp_engine();
    let shell = MockShell::new(1);
    let recorder = Recorder::default();
    let harness = Harness::default();
    let context = ctx(
        LifecycleSignal::Start,
        &fm,
        None,
        &engine,
        &shell,
        &recorder,
        &harness,
        Path::new("t.md"),
    );
    let outcome = context.execute_event(&config);
    assert!(outcome.action_error.is_some());
    assert!(recorder.events().is_empty());
}

#[test]
fn explicit_error_control_surfaces_with_reason() {
    let config = parse_lifecycle_config(
        &json!({ "success": [{ "error": "manual failure" }] }),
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
    assert_eq!(
        outcome.control,
        Some(StackControl::Error {
            reason: Some("manual failure".to_string())
        })
    );
    assert!(outcome.action_error.is_none());
}

#[test]
fn retry_count_shorthand_resolves_max_attempts() {
    let config = parse_lifecycle_config(
        &json!({ "failure": [{ "retry": 3 }] }),
        Path::new("t.md"),
    )
    .unwrap();
    let fm = map(json!({}));
    let (_dir, engine) = temp_engine();
    let shell = MockShell::new(0);
    let recorder = Recorder::default();
    let harness = Harness::default();
    let context = ctx(
        LifecycleSignal::Failure,
        &fm,
        None,
        &engine,
        &shell,
        &recorder,
        &harness,
        Path::new("t.md"),
    );
    let outcome = context.execute_event(&config);
    assert_eq!(
        outcome.control,
        Some(StackControl::Retry {
            max_attempts: 3,
            backoff: RetryBackoff::Fixed,
            delay: std::time::Duration::ZERO,
            overlay: indexmap::IndexMap::new(), overlay_files: Default::default(),
        })
    );
}

#[test]
fn side_effect_short_form_quoted_args_dispatch_to_engine() {
    // Positional form with an array of quoted string args is the
    // unambiguous path: each arg parses as a string literal, so
    // `prop`/`value` reach the engine verbatim.
    let config = parse_lifecycle_config(
        &json!({ "start": [{ "set_frontmatter": ["state.md", "status", "in-progress"] }] }),
        Path::new("t.md"),
    )
    .unwrap();
    let fm = map(json!({}));
    let (dir, engine) = temp_engine();
    let source = dir.path().join("t.md");
    std::fs::write(dir.path().join("state.md"), "---\n---\nbody\n").unwrap();
    let shell = MockShell::new(0);
    let recorder = Recorder::default();
    let harness = Harness::default();
    let context = ctx(
        LifecycleSignal::Start,
        &fm,
        None,
        &engine,
        &shell,
        &recorder,
        &harness,
        &source,
    );
    let outcome = context.execute_event(&config);
    assert_eq!(outcome, LifecycleEventOutcome::default());
    let written = std::fs::read_to_string(dir.path().join("state.md")).unwrap();
    assert!(written.contains("status"), "frontmatter updated: {written}");
    assert!(written.contains("in-progress"));
}

#[test]
fn side_effect_long_form_reorders_named_params_positionally() {
    // The parser reorders long-form named params into the verb's
    // positional signature (`http_post` → `[url, body]`), not alphabetical
    // order (which would yield `[body, url]`). The executor then dispatches
    // positionally.
    let config = parse_lifecycle_config(
        &json!({ "start": [{ "http_post": { "url": "https://example.com/hook", "body": "hello" } }] }),
        Path::new("t.md"),
    )
    .unwrap();
    let LifecycleNode::Action(action) = &config.stack(LifecycleSignal::Start)[0] else {
        panic!("expected an action");
    };
    match &action.kind {
        LifecycleActionKind::SideEffect(effect) => {
            assert_eq!(effect.verb, "http_post");
            assert_eq!(effect.args.len(), 2);
            assert_eq!(
                effect.args[0],
                Expr::StringLiteral("https://example.com/hook".to_string()),
                "url must be the first positional arg"
            );
        }
        other => panic!("expected SideEffect, got {other:?}"),
    }
}

#[test]
fn side_effect_short_form_routes_through_expression_path() {
    let config = parse_lifecycle_config(
        &json!({ "start": [{ "ensure_file": "out/log.md" }] }),
        Path::new("t.md"),
    )
    .unwrap();
    let fm = map(json!({}));
    let (dir, engine) = temp_engine();
    let shell = MockShell::new(0);
    let recorder = Recorder::default();
    let harness = Harness::default();
    let source_path = dir.path().join("t.md");
    let file_context = crate::test_support::context_for(&source_path);
    let mut context = ctx(
        LifecycleSignal::Start,
        &fm,
        None,
        &engine,
        &shell,
        &recorder,
        &harness,
        &source_path,
    );
    context.file_resolution_context = &file_context;
    let outcome = context.execute_event(&config);
    assert_eq!(outcome, LifecycleEventOutcome::default());
    assert!(dir.path().join("out/log.md").exists());
}

#[test]
fn empty_event_yields_default_outcome() {
    let config = LifecycleConfig::default();
    let fm = map(json!({}));
    let (_dir, engine) = temp_engine();
    let shell = MockShell::new(0);
    let recorder = Recorder::default();
    let harness = Harness::default();
    let context = ctx(
        LifecycleSignal::Start,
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
    assert!(recorder.events().is_empty());
}

/// Prompts that author their events as root dictionaries (no `initialize`/
/// `finalize`/`loop`) emit the same channels, in canonical order.
#[test]
fn root_dictionary_prompts_emit_channels_in_canonical_order() {
    let config = parse_lifecycle_config(
        &json!({
            "start": {
                "stderr": "starting",
                "say": "go",
                "effect": "confirmation"
            },
            "success": {
                "stderr": "done",
                "say": "finished",
                "effect": "crowd-applause"
            },
            "blocked": { "stderr": "blocked" },
            "failure": { "stderr": "failed" }
        }),
        Path::new("t.md"),
    )
    .unwrap();

    let fm = map(json!({}));
    let (_dir, engine) = temp_engine();
    let shell = MockShell::new(0);
    let recorder = Recorder::default();
    let harness = Harness::default();

    let cases: &[(LifecycleSignal, &[Emitted])] = &[
        (
            LifecycleSignal::Start,
            &[
                Emitted::Stderr("starting".to_string()),
                Emitted::Effect("confirmation".to_string()),
                Emitted::Speech("go".to_string()),
            ],
        ),
        (
            LifecycleSignal::Success,
            &[
                Emitted::Stderr("done".to_string()),
                Emitted::Effect("crowd-applause".to_string()),
                Emitted::Speech("finished".to_string()),
            ],
        ),
        (
            LifecycleSignal::Blocked,
            &[Emitted::Stderr("blocked".to_string())],
        ),
        (
            LifecycleSignal::Failure,
            &[Emitted::Stderr("failed".to_string())],
        ),
    ];

    for (signal, expected) in cases {
        let context = ctx(
            *signal,
            &fm,
            None,
            &engine,
            &shell,
            &recorder,
            &harness,
            Path::new("t.md"),
        );
        let outcome = context.execute_event(&config);
        assert_eq!(outcome, LifecycleEventOutcome::default(), "{signal:?}");
        assert_eq!(recorder.events(), *expected, "{signal:?}");
        recorder.events.lock().unwrap().clear();
    }
}

/// A resolved effect absent from the catalog reports
/// `LifecycleUnknownEffect` without dispatching a side effect.
#[test]
fn deferred_effect_invalid_resolved_name_reports_unknown_effect() {
    let config = parse_lifecycle_config(
        &json!({ "success": [{ "effect": "{{effect_name}}" }] }),
        Path::new("t.md"),
    )
    .unwrap();
    let fm = map(json!({"effect_name": "nonexistent-effect-xyz"}));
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
    let info = outcome.action_error.expect("invalid effect fails closed");
    assert_eq!(info.variant, "LifecycleUnknownEffect");
    assert!(recorder.events().is_empty(), "no effect dispatched");
}

/// A deferred effect whose resolved name *is* in the catalog dispatches
/// normally.
#[test]
fn deferred_effect_valid_resolved_name_dispatches() {
    let config = parse_lifecycle_config(
        &json!({ "success": [{ "effect": "{{effect_name}}" }] }),
        Path::new("t.md"),
    )
    .unwrap();
    let fm = map(json!({"effect_name": "confirmation"}));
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
    assert_eq!(
        recorder.events(),
        vec![Emitted::Effect("confirmation".to_string())]
    );
}

// ── typed transport at the executor's snapshot boundary (spec §D1/§D9) ──────

/// A shell command that never starts projects the runner's typed error into the
/// snapshot instead of the executor rebuilding the prose around it.
///
/// The `err.message` assertion is the §D10 contract, not a restatement of the
/// format string: this text feeds TTS and webhooks verbatim, and typing the
/// transport must not reword it.
#[test]
fn shell_spawn_failure_projects_the_typed_runner_error() {
    let config = parse_lifecycle_config(
        &json!({ "start": [{ "shell": "definitely-not-a-binary" }] }),
        Path::new("t.md"),
    )
    .unwrap();
    let fm = map(json!({}));
    let (_dir, engine) = temp_engine();
    let shell = SpawnFailShell;
    let recorder = Recorder::default();
    let harness = Harness::default();
    let context = ctx(
        LifecycleSignal::Start,
        &fm,
        None,
        &engine,
        &shell,
        &recorder,
        &harness,
        Path::new("t.md"),
    );
    let outcome = context.execute_event(&config);
    let info = outcome.action_error.expect("a spawn failure is a dispatch error");

    // The facet-less action-failure aliases are unmoved: `ShellRunError` is not
    // a registered diagnostic, so selection finds nothing and `err.type` /
    // `err.code` keep their action-failure spellings. Authored rules matching
    // on them still match.
    assert_eq!(info.kind, "LifecycleAction");
    assert_eq!(info.variant, "shell");
    assert!(info.snapshot.is_none(), "`shell` names no catalog code");
    assert_eq!(
        info.msg,
        format!(
            "command `definitely-not-a-binary` failed to run: {}",
            SpawnFailShell::io_error()
        )
    );
}

/// `ShellRunError` keeps the `io::Error` recoverable through `Error::source()`
/// (spec §L1) rather than surviving only inside its own `Display`.
#[test]
fn shell_run_error_exposes_its_io_source() {
    let error = ShellRunError::Spawn {
        command: "git push".to_string(),
        source: SpawnFailShell::io_error(),
    };
    let source = std::error::Error::source(&error).expect("the io cause is on the chain");
    let io = source
        .downcast_ref::<std::io::Error>()
        .expect("the concrete io::Error is recoverable, not boxed away");
    assert_eq!(io.kind(), std::io::ErrorKind::NotFound);
}

/// A side-effect dispatch failure reaches the snapshot as the effect engine's
/// typed error. The engine's error is Darkmatter's, so selection finds no
/// *Claudine* diagnostic and the `err.*` aliases stay on their action-failure
/// spellings — the §D10 property that makes typing this site safe.
#[test]
fn side_effect_dispatch_failure_keeps_the_action_failure_aliases() {
    let config = parse_lifecycle_config(
        &json!({ "success": [{ "append_line": ["/nonexistent-dir/x/y.md", "line"] }] }),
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
        .action_error
        .expect("an effect-engine error is a dispatch failure");
    assert_eq!(info.kind, "LifecycleAction");
    assert_eq!(info.variant, "append_line");
    assert!(info.snapshot.is_none());
    assert!(!info.msg.is_empty());
}

#[test]
fn programmatic_initialize_shell_is_rejected_even_with_no_error() {
    let mut config = parse_lifecycle_config(
        &json!({ "start": [{ "shell": { "command": "echo forbidden", "no_error": true } }] }),
        Path::new("test.md"),
    )
    .unwrap();
    config.stacks.initialize = std::mem::take(&mut config.stacks.start);
    let fm = map(json!({}));
    let (_dir, engine) = temp_engine();
    let shell = MockShell::new(0);
    let recorder = Recorder::default();
    let harness = Harness::default();
    let context = ctx(LifecycleSignal::Initialize, &fm, None, &engine, &shell, &recorder, &harness, Path::new("test.md"));
    let outcome = context.execute_event(&config);
    assert!(outcome.evaluation_error.is_some(), "{outcome:?}");
    assert!(shell.commands.lock().unwrap().is_empty());
}

/// Run `stack` as a `start` event over an empty frontmatter.
fn run_start(stack: Value) -> (LifecycleEventOutcome, Vec<Emitted>) {
    let config = parse_lifecycle_config(&json!({ "start": stack }), Path::new("t.md")).unwrap();
    let fm = map(json!({}));
    let (_dir, engine) = temp_engine();
    let shell = MockShell::new(0);
    let recorder = Recorder::default();
    let harness = Harness::default();
    let context = ctx(LifecycleSignal::Start, &fm, None, &engine, &shell, &recorder, &harness, Path::new("t.md"));
    let outcome = context.execute_event(&config);
    (outcome, recorder.events())
}

/// An `edit` failure keeps its typed cause through Claudine's catalog: the
/// code, the located property, the target, and the reason, and it stops the
/// stack unless `no_error` absorbs it.
#[test]
fn an_edit_failure_is_a_typed_lifecycle_edit_failure_that_no_error_absorbs() {
    let (outcome, events) = run_start(json!([{ "edit": "https://example.com/spec.md" }, { "info": "after" }]));
    let info = outcome.action_error.expect("a URL is refused");
    assert_eq!(info.variant, "LifecycleEditFailed");
    assert_eq!(info.property.as_deref(), Some("start[0].edit"));
    let snapshot = info.snapshot.as_ref().expect("typed");
    assert_eq!(snapshot.code, "composition.lifecycle_edit_failed");
    assert_eq!(snapshot.detail["property"], json!("start[0].edit"));
    assert_eq!(snapshot.detail["source_path"], json!("t.md"));
    assert!(
        snapshot.detail["reason"].as_str().is_some_and(|reason| reason.contains("is a URL")),
        "{}",
        snapshot.detail,
    );
    assert!(
        snapshot.message.starts_with("`start[0].edit` could not edit the file: `https://example.com/spec.md` is a URL"),
        "the reason leads the clamped message: {}",
        snapshot.message,
    );
    assert!(events.is_empty(), "the stack stopped: {events:?}");

    let (outcome, events) =
        run_start(json!([{ "edit": { "file": "https://example.com/spec.md", "no_error": true } }, { "info": "after" }]));
    assert!(outcome.action_error.is_none(), "no_error absorbs a dispatch failure");
    assert_eq!(events, vec![Emitted::Info("after".to_string())]);
}

/// Claudine's stacks lend `edit` a real editor service: with no usable
/// editor configured, the failure names the editor, never "this host cannot
/// run `edit`".
#[test]
fn claudine_stacks_supply_an_editor_service() {
    let dir = tempfile::tempdir().unwrap();
    let missing = dir.path().join("no-such-editor");
    // SAFETY: nextest runs each test in its own process.
    unsafe {
        std::env::set_var("EDITOR", &missing);
        std::env::remove_var("VISUAL");
    }
    let target = dir.path().join("spec.md");
    let config = parse_lifecycle_config(&json!({ "start": [{ "edit": target.to_string_lossy() }] }), Path::new("t.md")).unwrap();
    let fm = map(json!({}));
    let engine = EffectEngine::builder().mutation_root(dir.path()).auto_rehash(false).build();
    let shell = MockShell::new(0);
    let recorder = Recorder::default();
    let harness = Harness::default();
    let source_path = dir.path().join("t.md");
    let context = StackExecutionContext {
        base_dir: Some(dir.path()),
        ..ctx(LifecycleSignal::Start, &fm, None, &engine, &shell, &recorder, &harness, &source_path)
    };
    let outcome = context.execute_event(&config);
    let info = outcome.action_error.expect("no editor resolves");
    let snapshot = info.snapshot.as_ref().expect("typed");
    assert_eq!(snapshot.code, "composition.lifecycle_edit_failed");
    let reason = snapshot.detail["reason"].as_str().unwrap_or_default();
    assert!(reason.contains("EDITOR") && reason.contains("not found"), "{reason}");
    assert!(!reason.contains("cannot run `edit`"), "{reason}");
    assert!(!target.exists(), "nothing is created before an editor resolves");
}
