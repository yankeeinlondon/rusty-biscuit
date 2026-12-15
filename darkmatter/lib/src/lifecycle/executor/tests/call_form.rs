//! An action written as a call runs exactly as its mapping does: the same
//! dispatch, file resolution, state commit, and error route. Its operands
//! are expressions evaluated to typed values, so a string literal among them
//! is data and is never interpolated or run.

use super::*;

/// The stack `[call]` and the stack `[mapping]`, each run in its own
/// workspace, as `(outcome, info lines, document text)`.
fn both_in_workspaces(call: &str, mapping: Value) -> [(LifecycleEventOutcome, Vec<String>, String); 2] {
    [json!({ "success": [call] }), json!({ "success": [mapping] })].map(|document| {
        let workspace = Workspace::new();
        let outcome = workspace.run(document);
        let text = std::fs::read_to_string(&workspace.doc).unwrap();
        (outcome, workspace.info(), text)
    })
}

/// The stack `[call]` and the stack `[mapping]` run against `frontmatter`,
/// as `(outcome, effect lines, committed state)`.
fn both(call: &str, mapping: Value, frontmatter: Value) -> [(LifecycleEventOutcome, Vec<String>, Map<String, Value>); 2] {
    [json!({ "success": [call] }), json!({ "success": [mapping] })].map(|document| {
        let fixture = Fixture::new();
        let outcome = fixture.run(LifecycleSignal::Success, frontmatter.clone(), document);
        let committed = fixture.host.committed.borrow().clone();
        (outcome, fixture.effects.lines(), committed)
    })
}

#[test]
fn lifecycle_call_form_the_motivating_initializer_writes_an_actual_empty_array() {
    let [called, mapped] = both_in_workspaces(
        "set_frontmatter('doc' + '.md', 'open-rulings', [])",
        json!({ "set_frontmatter": ["{{ 'doc' + '.md' }}", "open-rulings", "{{ [] }}"] }),
    );

    assert_eq!(called, mapped);
    assert_eq!(called.0, LifecycleEventOutcome::default());
    let written = &called.2;
    assert!(written.contains("open-rulings: []"), "an array, not text: {written}");
}

#[test]
fn lifecycle_call_form_both_ensure_file_overloads_write_what_their_mappings_write() {
    for (call, mapping) in [
        ("ensure_file('./made.md')", json!({ "ensure_file": "./made.md" })),
        ("ensure_file('./made.md', 'seeded body')", json!({ "ensure_file": ["./made.md", "seeded body"] })),
    ] {
        let made = [json!({ "success": [call] }), json!({ "success": [mapping] })].map(|document| {
            let workspace = Workspace::new();
            let outcome = workspace.run(document);
            let file = workspace.ws.join("prompts/made.md");
            (outcome, std::fs::read_to_string(file).ok())
        });

        assert_eq!(made[0], made[1], "{call}");
        assert_eq!(made[0].0, LifecycleEventOutcome::default(), "{call}");
        assert!(made[0].1.is_some(), "{call}: the file beside the document exists");
    }
}

#[test]
fn lifecycle_call_form_a_fixed_effect_and_a_nested_variadic_function_match_their_mappings() {
    for (call, mapping, line) in [
        ("effect('confirmation')", json!({ "effect": "confirmation" }), "effect confirmation"),
        ("info(and(true, true, true))", json!({ "info": "{{ and(true, true, true) }}" }), "info true"),
        ("info(length(items))", json!({ "info": "{{ length(items) }}" }), "info 2"),
    ] {
        let [called, mapped] = both(call, mapping, json!({ "items": ["a", "b"] }));

        assert_eq!(called, mapped, "{call}");
        assert_eq!(called.1, [line], "{call}");
    }
}

#[test]
fn lifecycle_call_form_set_commits_typed_values_and_the_next_action_reads_them() {
    for (call, mapping, value) in [
        ("set('items', [1, 'two'])", json!({ "set": { "items": [1, "two"] } }), json!([1, "two"])),
        ("set('shape', {a: 1, b: [true]})", json!({ "set": { "shape": { "a": 1, "b": [true] } } }), json!({ "a": 1, "b": [true] })),
        ("set('count', count + 1)", json!({ "set": { "count": "{{ count + 1 }}" } }), json!(3)),
        ("set('ready', true)", json!({ "set": { "ready": true } }), json!(true)),
    ] {
        let key = call.split('\'').nth(1).unwrap();
        let read = [
            json!({ "success": [call, { "info": format!("{{{{ {key} }}}}") }] }),
            json!({ "success": [mapping, { "info": format!("{{{{ {key} }}}}") }] }),
        ]
        .map(|document| {
            let fixture = Fixture::new();
            let outcome = fixture.run(LifecycleSignal::Success, json!({ "count": 2 }), document);
            let committed = fixture.host.committed.borrow().get(key).cloned();
            (outcome, fixture.effects.lines(), committed)
        });

        assert_eq!(read[0], read[1], "{call}");
        assert_eq!(read[0].2, Some(value), "{call}: committed typed");
    }
}

#[test]
fn lifecycle_call_form_literal_text_that_looks_like_interpolation_or_a_command_is_data() {
    let fixture = Fixture::new();

    let outcome = fixture.run(
        LifecycleSignal::Success,
        json!({ "name": "world" }),
        json!({ "success": [
            "info('$(echo hi) and `id`')",
            "set('note', '$(whoami)')",
            "info(length('{ name }'))",
        ] }),
    );

    assert_eq!(outcome, LifecycleEventOutcome::default());
    assert_eq!(fixture.effects.lines(), ["info $(echo hi) and `id`", "info 8"]);
    assert_eq!(fixture.host.committed.borrow().get("note"), Some(&json!("$(whoami)")));
    assert!(fixture.shell.0.lock().unwrap().is_empty(), "nothing reached a shell");
}

/// The executor's own rule, independent of the parse-time lint that refuses
/// an authored `{{ … }}` inside a call literal: a call's operand is never a
/// template, while the same text in a mapping is.
#[test]
fn lifecycle_call_form_a_call_literal_is_never_interpolated_by_the_executor() {
    let fixture = Fixture::new();
    let mut config = parse(json!({ "success": ["info('placeholder')", { "info": "n={{ count }}" }] }));
    let Some(LifecycleNode::Action(LifecycleAction { kind: LifecycleActionKind::Communication(comm), .. })) =
        config.stack_mut(LifecycleSignal::Success).first_mut()
    else {
        panic!("a communication action");
    };
    comm.text = Expr::StringLiteral("n={{ count }}".to_string());
    let fm: SharedFrontmatter = json!({ "count": 3 }).as_object().cloned().unwrap().into();

    let outcome = StackExecutor::with_services(fixture.inputs(LifecycleSignal::Success, &fm), &fixture.effects, &NoCodes)
        .execute_event(&config);

    assert_eq!(outcome, LifecycleEventOutcome::default());
    assert_eq!(fixture.effects.lines(), ["info n={{ count }}", "info n=3"]);
}

#[test]
fn lifecycle_call_form_edit_opens_the_same_target_as_its_mapping() {
    let seen = [json!({ "success": ["edit('notes/today.md')"] }), json!({ "success": [{ "edit": "notes/today.md" }] })].map(|document| {
        let fixture = Fixture::with_editor(FakeEditor::default());
        let outcome = fixture.run_edit(LifecycleSignal::Success, json!({}), document);
        let seen = fixture.seen().into_iter().map(|edit| {
            let target = edit.target.strip_prefix(fixture.root()).unwrap().to_path_buf();
            (target, edit.create_new, edit.gui)
        });
        (outcome, seen.collect::<Vec<_>>())
    });

    assert_eq!(seen[0], seen[1]);
    assert_eq!(seen[0].1, [(PathBuf::from("notes/today.md"), false, None)]);
}

#[test]
fn lifecycle_call_form_a_returning_prep_continues_the_event() {
    for document in [
        json!({ "success": ["prep('./child.md')", "info('after')"] }),
        json!({ "success": [{ "prep": "./child.md" }, { "info": "after" }] }),
    ] {
        let mut fixture = Fixture::new();
        fixture.host.runs_prep = true;

        let outcome = fixture.run(LifecycleSignal::Success, json!({}), document.clone());

        assert_eq!(outcome, LifecycleEventOutcome::default(), "{document}");
        assert_eq!(*fixture.host.prepped.borrow(), ["./child.md"], "{document}");
        assert_eq!(fixture.effects.lines(), ["info after"], "{document}");
    }
}

#[test]
fn lifecycle_call_form_control_directives_resolve_their_operands_like_their_mappings() {
    for (call, mapping) in [
        ("error('why ' + reason)", json!({ "error": "why {{ reason }}" })),
        ("proxy('./' + next)", json!({ "proxy": "./{{ next }}" })),
        ("stop()", json!("stop")),
    ] {
        let [called, mapped] = both(call, mapping, json!({ "reason": "manual", "next": "b.md" }));

        let resolved = |control: Option<StackControl>| match control {
            Some(StackControl::Proxy { target, overlay, location, .. }) => (format!("proxy {target} {overlay:?}"), location.path().to_string()),
            other => (format!("{other:?}"), String::new()),
        };
        let ((call_control, call_site), (map_control, map_site)) = (resolved(called.0.control), resolved(mapped.0.control));
        assert_eq!(call_control, map_control, "{call}");
        assert_ne!(call_control, "None", "{call}");
        if call.starts_with("proxy") {
            assert_eq!((call_site.as_str(), map_site.as_str()), ("success[0]", "success[0].proxy"));
        }
    }
}

/// A binding failure is an evaluation error on both spellings, and each
/// names its own authored site: the call's scalar, the mapping's verb key.
#[test]
fn lifecycle_call_form_a_binding_failure_is_an_evaluation_error_at_the_call_site() {
    let [called, mapped] = both_in_workspaces(
        "merge_frontmatter('doc.md', count)",
        json!({ "merge_frontmatter": ["doc.md", "{{ count }}"] }),
    );

    let (call_error, map_error) = (called.0.evaluation_error.unwrap(), mapped.0.evaluation_error.unwrap());
    assert!(called.0.action_error.is_none() && mapped.0.action_error.is_none());
    assert_eq!((call_error.kind, &call_error.variant), (map_error.kind, &map_error.variant));
    assert_eq!(call_error.reason, map_error.reason);
    assert_eq!(call_error.msg, map_error.msg);
    assert_eq!(
        (call_error.property.as_deref(), map_error.property.as_deref()),
        (Some("success[0]"), Some("success[0].merge_frontmatter")),
        "each names its own authored site"
    );
    assert_eq!(call_error.user_event().map(|event| event.facts().classification), map_error.user_event().map(|event| event.facts().classification));
    assert_eq!(called.2, DOC_TEXT, "nothing was written");
}

/// A refused target is a dispatch failure on both spellings with the same
/// classified code, and the stack stops before the next action.
#[test]
fn lifecycle_call_form_a_dispatch_failure_keeps_its_route_and_code() {
    let [called, mapped] = both_in_workspaces("ensure_file('../../outside/x.md')", json!({ "ensure_file": "../../outside/x.md" }));

    let (call_error, map_error) = (called.0.action_error.unwrap(), mapped.0.action_error.unwrap());
    assert!(called.0.evaluation_error.is_none() && mapped.0.evaluation_error.is_none());
    // The rest of the message names each run's own temporary workspace.
    let shape = |info: &LifecycleErrorInfo| info.msg.split_once(" leaves ").map(|(head, _)| head.to_string());
    assert_eq!(shape(&call_error), shape(&map_error));
    assert!(shape(&call_error).is_some(), "{}", call_error.msg);
    assert!(call_error.msg.contains("../../outside/x.md"), "{}", call_error.msg);
    let code = |info: &LifecycleErrorInfo| info.user_event().map(|event| event.facts().classification);
    assert_eq!(code(&call_error), code(&map_error));
}

/// `document`'s shell calls stamped with the bytes approval resolved
/// against `approved` state, as preflight leaves them.
fn stamped_shells(document: Value, approved: &Value) -> LifecycleConfig {
    let mut config = parse(document);
    let area = approved["area"].as_str().unwrap();
    for signal in LifecycleSignal::ALL {
        crate::lifecycle::actions::for_each_action_mut(config.stack_mut(signal), &mut |action| {
            if let (LifecycleActionKind::Shell(shell), Some(_)) = (&mut action.kind, &action.call) {
                crate::lifecycle::preflight::stamp_shell_call(shell, format!("echo {area}"));
            }
        });
    }
    config
}

#[test]
fn lifecycle_call_form_a_shell_call_runs_its_approved_bytes_after_state_changes() {
    let fixture = Fixture::new();
    let config = stamped_shells(json!({ "success": ["set('area', 'changed')", "shell('echo ' + area)"] }), &json!({ "area": "docs" }));
    let fm: SharedFrontmatter = json!({ "area": "docs" }).as_object().cloned().unwrap().into();

    let outcome = StackExecutor::with_services(fixture.inputs(LifecycleSignal::Success, &fm), &fixture.effects, &NoCodes)
        .execute_event(&config);

    assert_eq!(outcome, LifecycleEventOutcome::default());
    assert_eq!(*fixture.shell.0.lock().unwrap(), ["echo docs"], "the approved bytes, never a re-evaluation");
}

#[test]
fn lifecycle_call_form_a_shell_call_preflight_never_resolved_is_refused_unrun() {
    let fixture = Fixture::new();

    let outcome = fixture.run(
        LifecycleSignal::Success,
        json!({ "area": "docs" }),
        json!({ "success": ["shell('echo ' + area)", "info('never')"] }),
    );

    let error = outcome.evaluation_error.expect("an unsuppressible refusal");
    assert!(error.msg.contains("never approved"), "{}", error.msg);
    assert_eq!(error.property.as_deref(), Some("success[0]"));
    assert!(fixture.shell.0.lock().unwrap().is_empty() && fixture.effects.lines().is_empty());
}

#[test]
fn lifecycle_call_form_the_initialize_shell_ban_holds_for_a_stamped_call() {
    let fixture = Fixture::new();
    let config = stamped_shells(json!({ "start": ["shell('echo ' + area)"] }), &json!({ "area": "docs" }));
    let mut initialize = config.clone();
    *initialize.stack_mut(LifecycleSignal::Initialize) = config.stack(LifecycleSignal::Start).to_vec();
    let fm = SharedFrontmatter::default();

    let outcome = StackExecutor::with_services(fixture.inputs(LifecycleSignal::Initialize, &fm), &fixture.effects, &NoCodes)
        .execute_event(&initialize);

    assert!(outcome.evaluation_error.is_some(), "{outcome:?}");
    assert!(fixture.shell.0.lock().unwrap().is_empty());
}
