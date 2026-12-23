//! The call form of a lifecycle action: `set_frontmatter(spec, 'open-rulings', [])`
//! parses into the same typed action as its positional mapping, at a stack
//! root or as a list item, with typed refusals located inside the scalar.

use serde_json::{Value, json};

use super::super::action_shape::CallArity;
use super::super::actions::{LifecycleCall, WithValue};
use super::super::error::{LifecycleCallFailure, LifecycleCallFailureKind};
use super::*;

fn parse_agent(frontmatter: &Value) -> Result<LifecycleConfig, LifecycleError> {
    parse_with(frontmatter, UnknownVerbPolicy::Reject)
}

fn only_leaf(config: &LifecycleConfig, signal: LifecycleSignal) -> LifecycleAction {
    match leaves(config, signal).as_slice() {
        [action] => (*action).clone(),
        other => panic!("expected one action, got {other:?}"),
    }
}

fn call_of(action: &LifecycleAction) -> &LifecycleCall {
    action.call.as_deref().expect("an action written as a call keeps it")
}

fn failure(frontmatter: Value) -> LifecycleCallFailure {
    match parse_agent(&frontmatter) {
        Err(LifecycleError::Call(failure)) => *failure,
        other => panic!("{frontmatter}: expected a call failure, got {other:?}"),
    }
}

/// The scalar text `span` covers.
fn at(failure: &LifecycleCallFailure) -> &str {
    let span = failure.span.clone().expect("a located failure");
    &failure.authored[span]
}

#[test]
fn the_motivating_initializer_writes_typed_operands() {
    let config = parse_agent(&json!({
        "spec": "./review.md",
        "initialize": ["set_frontmatter(spec, 'open-rulings', [])"],
    }))
    .expect("the call parses");
    let action = only_leaf(&config, LifecycleSignal::Initialize);

    assert_eq!(action.path.to_string(), "initialize[0]", "a call's path is its scalar's");
    assert!(!action.no_error);
    let LifecycleActionKind::SideEffect(effect) = &action.kind else {
        panic!("expected a side effect, got {:?}", action.kind);
    };
    assert_eq!(effect.verb, "set_frontmatter");
    assert_eq!(
        effect.args,
        vec![
            Expr::Variable("spec".into()),
            Expr::StringLiteral("open-rulings".into()),
            Expr::ArrayLiteral(Vec::new()),
        ],
        "`spec` reads the property and `[]` is an array, not text"
    );

    let call = call_of(&action);
    assert_eq!(call.verb, "set_frontmatter");
    assert_eq!(&call.authored[call.name_span.clone()], "set_frontmatter");
    let operands: Vec<&str> = call.operands.iter().map(|operand| &call.authored[operand.span.clone()]).collect();
    assert_eq!(operands, ["spec", "'open-rulings'", "[]"]);
    assert_eq!(&call.authored[call.close..=call.close], ")");
}

#[test]
fn a_call_builds_the_same_action_as_its_positional_mapping() {
    for (call, mapping) in [
        ("set_frontmatter(spec, 'open-rulings', [])", json!({"set_frontmatter": ["{{ spec }}", "open-rulings", "{{ [] }}"]})),
        ("info('done')", json!({"info": "done"})),
        ("ensure_file('./generated.md')", json!({"ensure_file": "./generated.md"})),
        ("ensure_file('./generated.md', 'body')", json!({"ensure_file": ["./generated.md", "body"]})),
        ("and(true, true, true)", json!({"and": [true, true, true]})),
        ("proxy('./next.md')", json!({"proxy": "./next.md"})),
        ("retry(2)", json!({"retry": 2})),
        ("stop()", json!({"stop": []})),
        ("edit('./notes.md')", json!({"edit": "./notes.md"})),
        ("shell('git status')", json!({"shell": "git status"})),
    ] {
        let called = only_leaf(&parse_agent(&json!({"start": [call]})).expect(call), LifecycleSignal::Start);
        let mapped = only_leaf(&parse_agent(&json!({"start": [mapping]})).expect(call), LifecycleSignal::Start);
        assert_eq!(called.kind, mapped.kind, "{call}");
        assert!(called.call.is_some() && mapped.call.is_none(), "{call}: only the call keeps its scalar");
    }
}

#[test]
fn a_call_can_stand_for_a_whole_stack_root_and_a_loop_gate() {
    let config = parse_agent(&json!({
        "finalize": "info('done')",
        "loop": {"max": 3, "gate": "stop()"},
    }))
    .expect("root calls parse");

    let finalize = only_leaf(&config, LifecycleSignal::Finalize);
    assert_eq!(finalize.path.to_string(), "finalize");
    assert!(matches!(finalize.kind, LifecycleActionKind::Communication(_)));

    let gate = only_leaf(&config, LifecycleSignal::Loop);
    assert_eq!(gate.path.to_string(), "loop.gate");
    assert!(matches!(gate.kind, LifecycleActionKind::LifecycleControl(LifecycleControlAction::Stop)));
}

#[test]
fn a_call_is_a_branch_item_but_not_a_whole_branch() {
    let config = parse_agent(&json!({
        "start": [{"when": "ready", "then": ["info('Ready')"], "else": ["warn('Not ready')"]}],
    }))
    .expect("branch items parse");
    let paths: Vec<String> = leaves(&config, LifecycleSignal::Start).iter().map(|action| action.path.to_string()).collect();
    assert_eq!(paths, ["start[0].then[0]", "start[0].else[0]"]);

    let error = parse_agent(&json!({"start": [{"when": "ready", "then": "info('Ready')"}]})).expect_err("whole branch");
    assert!(
        matches!(&error, LifecycleError::LifecycleStackInvalidShape { property, fault, .. }
            if property == "start[0].then" && fault.rule == ShapeRule::BranchType),
        "{error:?}"
    );
}

#[test]
fn surrounding_whitespace_is_allowed_and_spans_index_the_decoded_scalar() {
    let config = parse_agent(&json!({"start": ["  info( 'x' )\n"]})).expect("padded call");
    let call = call_of(&only_leaf(&config, LifecycleSignal::Start)).clone();
    assert_eq!(call.authored, "  info( 'x' )\n");
    assert_eq!(call.span, 2..13);
    assert_eq!(&call.authored[call.operands[0].span.clone()], "'x'");

    // Parentheses inside an operand belong to it.
    let config = parse_agent(&json!({"start": ["info((('x')))", "info(lower(('X')))"]})).expect("nested parentheses");
    assert_eq!(leaves(&config, LifecycleSignal::Start).len(), 2);
}

#[test]
fn a_valid_expression_that_is_not_one_call_is_refused_as_a_call_shape() {
    for text in [
        "set_frontmatter(a, b, c) + 1",
        "info('x').text",
        "(info('x'))",
        "info('a') && info('b')",
        "1 + 2",
        "ready.flag",
        "true",
    ] {
        let refused = failure(json!({"start": [text]}));
        assert_eq!(refused.kind, LifecycleCallFailureKind::Shape, "{text}");
        assert_eq!((refused.property.as_str(), refused.event.as_str()), ("start[0]", "start"), "{text}");
        assert_eq!(refused.span, None, "{text}: the whole action is the anchor");
        assert_eq!(refused.code(), "lifecycle/invalid-value/call-shape", "{text}");
    }

    // At a root, every string is a call, so a bare name is not one.
    let refused = failure(json!({"finalize": "stop"}));
    assert_eq!((refused.kind, refused.property.as_str()), (LifecycleCallFailureKind::Shape, "finalize"));
}

#[test]
fn a_callback_operand_is_refused_at_the_callback() {
    let refused = failure(json!({"start": ["info(map(items, x => x), y => y)"]}));
    assert_eq!(refused.kind, LifecycleCallFailureKind::Shape);
    assert_eq!(at(&refused), "y => y", "a nested callback belongs to its own expression");
}

#[test]
fn text_that_does_not_parse_is_malformed_at_the_offending_token() {
    for (text, offending) in [("info('x' 'y')", "'y'"), ("info('x') )", ")"), ("say(All done)", "done")] {
        let refused = failure(json!({"start": [text]}));
        let LifecycleCallFailureKind::Malformed(error) = &refused.kind else {
            panic!("{text}: expected a malformed call, got {:?}", refused.kind);
        };
        assert_eq!(at(&refused), offending, "{text}: {error}");
        assert_eq!(refused.code(), "expression/malformed");
        assert_eq!(refused.facts()["reason"], "parse");
        assert_eq!(refused.facts()["via"], "frontmatter");
    }

    // An unclosed call ends at an insertion point.
    let refused = failure(json!({"start": ["info('x'"]}));
    assert_eq!(refused.span, Some(8..8));
}

#[test]
fn an_empty_or_bare_item_keeps_the_bare_verb_path() {
    assert!(matches!(
        parse_agent(&json!({"start": ["  "]})),
        Err(LifecycleError::LifecycleActionInvalidShortForm { .. })
    ));
    let stop = only_leaf(&parse_agent(&json!({"start": ["stop"]})).expect("bare stop"), LifecycleSignal::Start);
    assert_eq!((stop.path.to_string(), stop.call.is_none()), ("start[0].stop".to_string(), true));
}

#[test]
fn an_unknown_outer_name_follows_the_host_policy_before_operands_are_read() {
    let error = parse_agent(&json!({"start": ["md(1, 2, 3)"]})).expect_err("unknown verb");
    assert!(
        matches!(&error, LifecycleError::LifecycleUnknownVerb { verb, property, .. } if verb == "md" && property == "start[0]"),
        "{error:?}"
    );

    let config = ignored(json!({"start": ["md(1, 2, 3)"]}));
    let action = only_leaf(&config, LifecycleSignal::Start);
    assert_eq!(ignored_parts(&action), ("md".to_string(), "start[0]".to_string()));
    assert!(action.call.is_none(), "an ignored action keeps no operands");

    // An unprovided verb is ignored before its surplus operand is counted.
    let config = parse_with(&json!({"start": ["say('hi', 'extra')"]}), UnknownVerbPolicy::IgnoreUnprovided(VerbList::from(&["say"])))
        .expect("unprovided verb");
    assert_eq!(ignored_parts(&only_leaf(&config, LifecycleSignal::Start)).0, "say");
}

#[test]
fn surplus_operands_point_at_the_first_extra_and_name_mapping_options() {
    let refused = failure(json!({"start": ["proxy('./next.md', {spec: 1})"]}));
    let LifecycleCallFailureKind::Arity { too_many, supplied, ref mapping_options, ref signatures, .. } = refused.kind else {
        panic!("expected an arity failure, got {:?}", refused.kind);
    };
    assert!(too_many);
    assert_eq!((supplied, mapping_options.as_slice(), signatures.as_slice()), (2, &["with".to_string()][..], &["proxy(target)".to_string()][..]));
    assert_eq!(at(&refused), "{spec: 1}");
    assert_eq!(refused.code(), "expression/arguments/too-many");
    assert_eq!(refused.facts()["argument_count"], 2);
    assert_eq!(refused.facts()["maximum"], 1);

    let refused = failure(json!({"start": ["stop(1)"]}));
    let LifecycleCallFailureKind::Arity { ref mapping_options, .. } = refused.kind else { panic!("{:?}", refused.kind) };
    assert!(mapping_options.is_empty(), "`stop` has no mapping-only option");

    let refused = failure(json!({"start": ["ensure_file('a', 'b', 'c')"]}));
    let LifecycleCallFailureKind::Arity { ref signatures, ref mapping_options, .. } = refused.kind else { panic!("{:?}", refused.kind) };
    assert_eq!(signatures, &["ensure_file(file)", "ensure_file(file, content)"]);
    assert!(mapping_options.is_empty(), "catalog parameters all have positions");
    assert_eq!(at(&refused), "'c'");
}

#[test]
fn missing_operands_point_at_the_closing_parenthesis() {
    let refused = failure(json!({"start": ["proxy( )"]}));
    let LifecycleCallFailureKind::Arity { too_many, supplied, minimum, .. } = refused.kind else {
        panic!("{:?}", refused.kind);
    };
    assert_eq!((too_many, supplied, minimum), (false, 0, 1));
    assert_eq!(refused.span, Some(7..7), "a zero-width insertion point at `)`");
    assert_eq!(refused.code(), "expression/arguments/missing");
    assert!(refused.facts().get("mapping_options").is_none());
}

#[test]
fn an_arity_gap_between_overloads_reports_too_many_for_the_nearest_shorter() {
    let arity = CallArity {
        counts: vec![(0, Some(0)), (3, Some(3))],
        signatures: vec!["f()".into(), "f(a, b, c)".into()],
        mapping_options: Vec::new(),
    };
    let (kind, surplus) = arity.refuse("f", 1).expect("one operand fits neither");
    assert!(matches!(kind, LifecycleCallFailureKind::Arity { too_many: true, minimum: 0, maximum: Some(3), .. }));
    assert_eq!(surplus, Some(0));
    assert!(arity.refuse("f", 3).is_none());
    let (kind, surplus) = CallArity { counts: vec![(2, None)], signatures: vec!["g(a, ...rest)".into()], mapping_options: Vec::new() }
        .refuse("g", 1)
        .expect("too few");
    assert!(matches!(kind, LifecycleCallFailureKind::Arity { too_many: false, maximum: None, .. }));
    assert_eq!(surplus, None);
}

#[test]
fn a_literal_operand_of_a_type_the_verb_never_takes_is_refused_at_the_operand() {
    for (text, operand, expected, actual) in [
        ("shell(5)", "5", "string", "number"),
        ("retry('twice')", "'twice'", "number", "string"),
        ("break(true)", "true", "string", "boolean"),
        ("prep(['a'])", "['a']", "string", "array"),
        ("edit({a: 1})", "{a: 1}", "string", "object"),
    ] {
        let refused = failure(json!({"start": [text]}));
        let LifecycleCallFailureKind::ArgumentType { expected: wanted, actual: found, index, .. } = &refused.kind else {
            panic!("{text}: {:?}", refused.kind);
        };
        assert_eq!((wanted.as_str(), found.as_str(), *index), (expected, actual, 0), "{text}");
        assert_eq!(at(&refused), operand, "{text}");
        assert_eq!(refused.code(), "expression/arguments/invalid-type", "{text}");
    }

    // A number names an `edit` file by its text, as in the mapping, and a
    // computed operand is judged when the action runs.
    assert!(parse_agent(&json!({"start": ["edit(5)", "shell(command)"]})).is_ok());
}

#[test]
fn the_mapping_builders_operand_checks_apply_to_calls() {
    let error = parse_agent(&json!({"start": ["prep('  ')"]})).expect_err("blank prep target");
    assert!(
        matches!(&error, LifecycleError::LifecycleInvalidArgs { property, fault, .. }
            if property == "start[0]" && fault.rule == ShapeRule::PrepTargetEmpty),
        "{error:?}"
    );
}

#[test]
fn placement_order_and_the_initialize_shell_ban_apply_to_calls() {
    let error = parse_agent(&json!({"start": ["skip()"]})).expect_err("skip outside initialize");
    assert!(matches!(&error, LifecycleError::LifecycleActionPlacement { action, property, .. } if action == "skip" && property == "start[0]"), "{error:?}");
    assert!(parse_agent(&json!({"initialize": ["skip()"]})).is_ok());

    let error = parse_agent(&json!({"start": ["stop()", "info('after')"]})).expect_err("stop ends the event");
    assert!(matches!(&error, LifecycleError::LifecycleActionOrder { property, .. } if property == "start[0]"), "{error:?}");
    let config = parse_agent(&json!({"start": ["prep('./setup.md')", "info('after')"]})).expect("prep returns");
    assert_eq!(leaves(&config, LifecycleSignal::Start).len(), 2);

    let error = parse_agent(&json!({"initialize": ["shell('echo hi')"]})).expect_err("no shells in initialize");
    assert!(matches!(&error, LifecycleError::LifecycleActionPlacement { action, event, .. } if action == "shell" && event == "initialize"), "{error:?}");
}

#[test]
fn a_literal_effect_name_is_checked_against_the_catalog() {
    let options = LifecycleParseOptions { is_known_effect: &|name| name == "chime", ..options(UnknownVerbPolicy::Reject) };
    let parse = |text: &str| parse_lifecycle_config_with(&json!({"start": [text]}), Path::new("doc.md"), &options);
    assert!(parse("effect('chime')").is_ok());
    assert!(matches!(parse("effect('gong')"), Err(LifecycleError::LifecycleUnknownEffect(property, name)) if property == "start[0]" && name == "gong"));
}

#[test]
fn a_set_call_writes_one_literal_destination_with_a_typed_value() {
    let called = only_leaf(&parse_agent(&json!({"start": ["set('ready', true)"]})).expect("set call"), LifecycleSignal::Start);
    let mapped = only_leaf(&parse_agent(&json!({"start": [{"set": {"ready": true}}]})).expect("set mapping"), LifecycleSignal::Start);
    assert_eq!(called.kind, mapped.kind, "the same single write as `set: {{ready: true}}`");
    assert_eq!(
        actions::action_writes(&called).len(),
        1,
        "the call invalidates the same guard facts as the mapping"
    );

    // Text the value produces is data: it never runs a command, so the call
    // is allowed where shells are not.
    let config = parse_agent(&json!({"initialize": ["set('note', '$(echo hi)')"]})).expect("text is data");
    let LifecycleActionKind::RuntimeSet(set) = &only_leaf(&config, LifecycleSignal::Initialize).kind else {
        panic!("expected a set");
    };
    assert!(!set.has_shell_values());
    assert_eq!(set.get("note"), Some(&WithValue::Scalar(Expr::StringLiteral("$(echo hi)".into()))));
}

#[test]
fn a_computed_set_destination_is_refused_at_the_first_operand() {
    for (text, operand) in [("set(key, true)", "key"), ("set(('a'), 1)", "('a')"), ("set('a' + 'b', 1)", "'a' + 'b'")] {
        let refused = failure(json!({"start": [text]}));
        assert_eq!(refused.kind, LifecycleCallFailureKind::SetDestination, "{text}");
        assert_eq!(at(&refused), operand, "{text}");
    }
    assert!(matches!(
        parse_agent(&json!({"start": ["set('', 1)"]})),
        Err(LifecycleError::LifecycleSetInvalidKey { key, .. }) if key.is_empty()
    ));
    assert!(matches!(failure(json!({"start": ["set('ready')"]})).kind, LifecycleCallFailureKind::Arity { too_many: false, .. }));
}

#[test]
fn bare_set_and_a_positional_set_keep_their_diagnostics() {
    assert!(matches!(
        parse_agent(&json!({"start": ["set"]})),
        Err(LifecycleError::LifecycleSetNotMapping { actual, .. }) if actual == "bare name"
    ));
    assert!(matches!(
        parse_agent(&json!({"start": [{"set": ["ready", true]}]})),
        Err(LifecycleError::LifecycleSetPositionalRemoved { .. })
    ));
}

#[test]
fn a_side_effect_task_keeps_its_one_verb_mapping() {
    let error = parse_single_action_with(
        LifecycleSignal::Start,
        &json!("info('x')"),
        None,
        Path::new("seq.yaml"),
        "tasks[0].side_effect",
        None,
        &options(UnknownVerbPolicy::Reject),
    )
    .expect_err("a call is not a one-verb mapping");
    assert!(
        matches!(&error, LifecycleError::LifecycleStackInvalidShape { fault, .. } if fault.rule == ShapeRule::ActionType),
        "{error:?}"
    );
}

#[test]
fn a_call_failure_classifies_under_its_registered_code_with_typed_facts() {
    let refused = failure(json!({"start": ["proxy()"]}));
    let mut record = crate::findings::Diagnostic::projected("dm.lifecycle.failure", crate::findings::Severity::Error, refused.to_string(), None);
    crate::user_events::execution::lifecycle_error(&mut record, &LifecycleError::Call(Box::new(refused)));
    let occurrence = record.event.occurrence().expect("the failure is classified");
    assert_eq!(occurrence.facts().classification.as_str(), "expression/arguments/missing");
    let detail = occurrence.facts().detail();
    assert_eq!(detail["name"], "proxy");
    assert_eq!(detail["property"], "start[0]");
    assert_eq!(detail["event"], "start");
    assert_eq!(detail["signatures"], json!(["proxy(target)"]));
    assert!(detail.get("mapping_options").is_none(), "a missing operand names no mapping option");

    for (text, code, facts) in [
        ("set(key, true)", "lifecycle/invalid-value/set-destination", json!({"reason": "set_destination", "action": "set"})),
        ("info('a') + 1", "lifecycle/invalid-value/call-shape", json!({"reason": "call_shape"})),
        ("proxy('./a.md', 1)", "expression/arguments/too-many", json!({"reason": "arity", "mapping_options": ["with"]})),
    ] {
        let refused = failure(json!({"start": [text]}));
        let mut record = crate::findings::Diagnostic::projected("dm.lifecycle.failure", crate::findings::Severity::Error, refused.to_string(), None);
        crate::user_events::execution::lifecycle_error(&mut record, &LifecycleError::Call(Box::new(refused)));
        let occurrence = record.event.occurrence().expect("the failure is classified");
        assert_eq!(occurrence.facts().classification.as_str(), code, "{text}");
        let detail = occurrence.facts().detail();
        assert_eq!((detail["property"].as_str(), detail["event"].as_str()), (Some("start[0]"), Some("start")), "{text}");
        for (name, fact) in facts.as_object().unwrap() { assert_eq!(&detail[name], fact, "{text}: {name}"); }
    }
}
