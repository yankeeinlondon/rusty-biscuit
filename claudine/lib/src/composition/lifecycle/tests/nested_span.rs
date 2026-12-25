//! Prepare-time nested-span validation (`validate_no_nested_spans_in_literals`).

use super::*;
use darkmatter::markdown::Markdown;
use darkmatter::markdown::compose::expression::lint_expression;

const REVIEW_SPEC_INLINE: &str = include_str!(
    "../../../../../cli/tests/fixtures/nested_span_regression/review-spec-inline.md"
);
const COMMIT: &str =
    include_str!("../../../../../cli/tests/fixtures/nested_span_regression/commit.md");

fn fixture_frontmatter(text: &str) -> serde_json::Value {
    let md = Markdown::from(text);
    serde_json::Value::Object(
        md.frontmatter()
            .as_map()
            .iter()
            .map(|(key, value)| (key.clone(), value.clone()))
            .collect(),
    )
}

fn validate(frontmatter: &serde_json::Value) -> Result<(), CompositionError> {
    let config = parse_lifecycle_config(frontmatter, dummy_path()).expect("lifecycle parses");
    validate_no_nested_spans_in_literals(frontmatter, &config, dummy_path())
}

/// The rejected property, literal, nested span, and suggestion.
fn rejection(frontmatter: &serde_json::Value) -> (String, String, String, Option<String>) {
    match validate(frontmatter) {
        Err(CompositionError::LifecycleNestedSpanInLiteral {
            property,
            literal,
            nested,
            suggestion,
            ..
        }) => (property, literal, nested, suggestion),
        other => panic!("expected LifecycleNestedSpanInLiteral, got {other:?}"),
    }
}

fn inner_expression(whole_value: &str) -> String {
    ExpressionFinder::find_all_plain(whole_value)
        .into_iter()
        .next()
        .expect("whole-value span")
        .expression
}

#[test]
fn incident_is_rejected_at_success_say_with_the_shared_rewrite() {
    let frontmatter = fixture_frontmatter(REVIEW_SPEC_INLINE);
    let (property, literal, nested, suggestion) = rejection(&frontmatter);

    assert_eq!(property, "success.say.text");
    assert_eq!(
        literal,
        r#""The review of the draft specification file in {{ctx.area}} has completed""#
    );
    assert_eq!(nested, "{{ctx.area}}");

    let say = frontmatter["success"]["say"].as_str().unwrap();
    let expected = lint_expression(&inner_expression(say))[0]
        .suggestion
        .clone();
    assert_eq!(suggestion, expected, "Claudine must carry Darkmatter's rewrite bytes");
    let suggestion = suggestion.expect("incident has a rewrite");
    assert!(suggestion.contains(r#""The review of the draft specification file in " + ctx.area + " has completed""#));
    assert!(suggestion.contains(r#"" repo has completed""#));
    assert!(!suggestion.contains("{{"), "{suggestion}");
}

#[test]
fn incident_failure_say_is_reported_once_success_say_is_repaired() {
    let mut frontmatter = fixture_frontmatter(REVIEW_SPEC_INLINE);
    frontmatter["success"]["say"] =
        json!("{{ ctx.area ? 'done in ' + ctx.area : 'done in ' + ctx.repo_name }}");
    let (property, _, nested, suggestion) = rejection(&frontmatter);
    assert_eq!(property, "failure.say.text");
    assert_eq!(nested, "{{ title_case(without_date(parent_dir(spec))) }}");
    assert!(suggestion.unwrap().contains("title_case(without_date(parent_dir(spec)))"));

    frontmatter["failure"]["say"] = json!("{{ 'failed in ' + ctx.repo_name }}");
    validate(&frontmatter).expect("a fully repaired incident validates");
}

#[test]
fn preparation_uses_decoded_escape_parity_for_literal_openers() {
    for authored_backslashes in [1, 2, 5, 6] {
        let say = format!("{{{{ '{}{{{{ name }}}}' }}}}", "\\".repeat(authored_backslashes));
        let frontmatter = json!({ "success": { "say": say } });
        validate(&frontmatter).unwrap_or_else(|error| {
            panic!("{authored_backslashes} authored backslashes must remain escaped: {error}")
        });
    }

    for authored_backslashes in [3, 4] {
        let say = format!("{{{{ '{}{{{{ name }}}}' }}}}", "\\".repeat(authored_backslashes));
        let frontmatter = json!({ "success": { "say": say } });
        assert_eq!(rejection(&frontmatter).2, "{{ name }}");
    }
}

#[test]
fn every_communication_field_on_every_event_is_checked() {
    let defect = "{{ ok ? 'in {{x}}' : 'y' }}";
    for event in ["initialize", "start", "success", "blocked", "failure", "finalize"] {
        for field in ["say", "speak", "message", "stderr", "notify", "info", "warn", "success", "stdout"] {
            let frontmatter = json!({ event: { field: defect } });
            let (property, literal, nested, _) = rejection(&frontmatter);
            assert_eq!(property, format!("{event}.{field}.text"));
            assert_eq!(literal, "'in {{x}}'");
            assert_eq!(nested, "{{x}}");
        }
    }
    let frontmatter = json!({ "loop": { "while": "true", "info": defect } });
    assert_eq!(rejection(&frontmatter).0, "loop.info.text");
}

#[test]
fn predicates_are_linted_as_condition_text() {
    let frontmatter = json!({ "start": [{ "when": "label == 'in {{x}}'", "then": ["stop"] }] });
    let (property, literal, nested, suggestion) = rejection(&frontmatter);
    assert_eq!(property, "start[0].when");
    assert_eq!(literal, "'in {{x}}'");
    assert_eq!(nested, "{{x}}");
    assert_eq!(suggestion.as_deref(), Some("label == 'in ' + x"));

    for predicate in ["while", "until"] {
        let frontmatter = json!({ "loop": { predicate: "status != 'at {{step}}'" } });
        assert_eq!(rejection(&frontmatter).0, format!("loop.{predicate}"));
    }
}

#[test]
fn action_operands_are_checked_in_every_authoring_form() {
    let defect = "{{ ok ? 'a {{x}}' : 'b' }}";
    let cases = [
        (json!({ "say": defect }), "start[0].say.text"),
        (json!({ "say": { "text": defect } }), "start[0].say.text"),
        (json!({ "notify": { "text": defect } }), "start[0].notify.text"),
        (json!({ "shell": defect }), "start[0].shell.command"),
        (json!({ "shell": { "command": "true", "on_error": defect } }), "start[0].shell.on_error"),
        (json!({ "error": defect }), "start[0].error.reason"),
        (json!({ "proxy": defect }), "start[0].proxy.target"),
        (json!({ "resume": { "message": defect } }), "start[0].resume.message"),
        (json!({ "set_frontmatter": ["s.md", "k", defect] }), "start[0].set_frontmatter.arg[2]"),
        (json!({ "set_frontmatter": { "file": "s.md", "prop": "k", "value": defect } }), "start[0].set_frontmatter.arg[2]"),
    ];
    for (action, expected) in cases {
        let frontmatter = json!({ "start": [action.clone()] });
        assert_eq!(rejection(&frontmatter).0, expected, "action {action}");
    }
}

#[test]
fn proxy_with_values_are_checked_at_their_overlay_path() {
    let frontmatter = json!({
        "failure": [
            { "say": "handing off" },
            {
                "proxy": {
                    "target": "next.md",
                    "with": { "note": "plain", "meta": { "files": ["a.md", "{{ 'in {{area}}' }}"] } },
                },
            },
        ],
    });
    let (property, _, nested, suggestion) = rejection(&frontmatter);
    assert_eq!(property, "failure[1].proxy.with.meta.files[1]");
    assert_eq!(nested, "{{area}}");
    assert_eq!(suggestion.as_deref(), Some("'in ' + area"));
}

fn proxy_with_frontmatter(with: serde_json::Value) -> serde_json::Value {
    json!({ "failure": [{ "proxy": { "target": "next.md", "with": with } }] })
}

#[test]
fn dotted_proxy_keys_cannot_collide_with_nested_mapping_paths() {
    let defect = "{{ ok ? 'bad {{ x }}' : 'fine' }}";

    let nested_defect = proxy_with_frontmatter(json!({
        "a": { "b": defect },
        "a.b": "fine",
    }));
    assert_eq!(
        rejection(&nested_defect).0,
        "failure[0].proxy.with.a.b"
    );

    let dotted_key_defect = proxy_with_frontmatter(json!({
        "a": { "b": "fine" },
        "a.b": defect,
    }));
    assert_eq!(
        rejection(&dotted_key_defect).0,
        r#"failure[0].proxy.with["a.b"]"#
    );
}

#[test]
fn bracket_shaped_proxy_keys_cannot_collide_with_array_paths() {
    let defect = "{{ ok ? 'bad {{ x }}' : 'fine' }}";

    let array_defect = proxy_with_frontmatter(json!({
        "files": [defect],
        "files[0]": "fine",
    }));
    assert_eq!(
        rejection(&array_defect).0,
        "failure[0].proxy.with.files[0]"
    );

    let bracket_key_defect = proxy_with_frontmatter(json!({
        "files": ["fine"],
        "files[0]": defect,
    }));
    assert_eq!(
        rejection(&bracket_key_defect).0,
        r#"failure[0].proxy.with["files[0]"]"#
    );
}

#[test]
fn flat_proxy_keys_cannot_collide_with_nested_mapping_and_array_paths() {
    let defect = "{{ ok ? 'bad {{ x }}' : 'fine' }}";

    let nested_defect = proxy_with_frontmatter(json!({
        "bundle": [{ "meta": { "value": defect } }],
        "bundle[0].meta.value": "fine",
    }));
    assert_eq!(
        rejection(&nested_defect).0,
        "failure[0].proxy.with.bundle[0].meta.value"
    );

    let flat_key_defect = proxy_with_frontmatter(json!({
        "bundle": [{ "meta": { "value": "fine" } }],
        "bundle[0].meta.value": defect,
    }));
    assert_eq!(
        rejection(&flat_key_defect).0,
        r#"failure[0].proxy.with["bundle[0].meta.value"]"#
    );
}

#[test]
fn events_are_reported_in_lifecycle_signal_order() {
    let defect = "{{ 'x {{y}}' }}";
    let frontmatter = json!({
        "finalize": { "say": defect },
        "success": [{ "say": defect }],
        "start": [{ "info": "fine" }, { "when": "a == 'b {{c}}'", "then": ["stop"] }],
    });
    assert_eq!(rejection(&frontmatter).0, "start[1].when");
}

#[test]
fn synthesized_mixed_and_non_lifecycle_surfaces_are_not_rejected() {
    let frontmatter = json!({
        "resides_in": "{{ ok ? 'in {{x}}' : 'y' }}",
        "start": [
            { "info": "running {{agent}}" },
            { "message": "a {{ x ? 'in {{x}}' : 'y' }} b" },
            { "say": "{{{ 'literal {{braces}}' }}}" },
            { "info": "running {{agent}}" },
            { "message": { "text": "Deployed {{version}}" } },
            { "set_frontmatter": ["s.md", "k", "{{ payload }}"] },
            { "say": "{{ 'in ' + area }}" },
            { "retry": 3 },
        ],
    });
    validate(&frontmatter).expect("only single-pass authored literals are rejected");
}

#[test]
fn commit_fixture_nested_span_lives_on_a_non_lifecycle_key() {
    // `resides_in` is ordinary frontmatter, which its owning pipeline may
    // rescan, so it is outside Claudine's single-pass inventory.
    validate(&fixture_frontmatter(COMMIT)).expect("resides_in is not a lifecycle surface");
}

#[test]
fn a_surface_without_an_authored_source_is_an_internal_error() {
    let authored = json!({ "start": [{ "say": "{{ 'x' }}" }] });
    let config = parse_lifecycle_config(&authored, dummy_path()).unwrap();
    let err = validate_no_nested_spans_in_literals(&json!({}), &config, dummy_path()).unwrap_err();
    match err {
        CompositionError::LifecycleInvalid { property, message, .. } => {
            assert_eq!(property, "start[0].say.text");
            assert!(message.contains("internal error"), "{message}");
        }
        other => panic!("expected internal LifecycleInvalid, got {other:?}"),
    }
}

#[test]
fn nested_span_error_renders_property_literal_rewrite_and_escape_hint() {
    use biscuit_terminal::errors::BlockError;
    use biscuit_terminal::utils::escape_codes::strip_escape_codes;

    let err = validate(&fixture_frontmatter(REVIEW_SPEC_INLINE)).unwrap_err();
    let rendered = strip_escape_codes(err.report_block_error_optimistic(Some(200)));
    assert!(rendered.contains("nested interpolation inside a string literal"), "{rendered}");
    assert!(rendered.contains("success.say"), "{rendered}");
    assert!(rendered.contains("{{ctx.area}}"), "{rendered}");
    assert!(rendered.contains(r#"" + ctx.area + ""#), "{rendered}");
    assert!(rendered.contains("{{{ … }}}"), "{rendered}");
    assert!(!rendered.contains(r#"\""#), "quotes must render unescaped: {rendered}");
    assert!(!rendered.contains("resolve the missing"), "{rendered}");
}

/// The single-pass inventory is checked against the authored Claudine schema,
/// so a new lifecycle event cannot silently escape the nested-span rule (spec
/// Invariant 2). Every action of an event is a stack item, so the per-action
/// walk covers each communication verb.
#[test]
fn single_pass_inventory_matches_the_authored_claudine_schema() {
    use std::collections::BTreeSet;

    let load = |text: &str| -> serde_json::Value {
        biscuit_file::serde_yaml_ng::from_str(text).expect("schema is YAML")
    };
    let shared = load(include_str!("../../../../../registration/shared.yaml"));
    let lifecycle = load(include_str!("../../../../../registration/lifecycle-events.yaml"));

    let schema_events: BTreeSet<&str> = shared["types"]["common-attributes"]
        .as_object()
        .unwrap()
        .iter()
        .filter(|(_, value)| {
            // `stack@…` or, with constraints, `stack(isolated)@…`.
            value.as_str().is_some_and(|ty| {
                ty.contains('@')
                    && ty
                        .split(['(', '@'])
                        .next()
                        .is_some_and(|name| ["stack", "initialize-stack", "cancelled-stack", "loop"].contains(&name))
            })
        })
        .map(|(key, _)| key.as_str())
        .collect();
    let signals: BTreeSet<&str> = LifecycleSignal::ALL.iter().map(|s| s.property_name()).collect();
    assert_eq!(schema_events, signals);

    for arm in ["loop-bundle", "loop-single"] {
        for predicate in ["while", "until"] {
            let ty = lifecycle["types"][arm][predicate].as_str().unwrap();
            assert!(ty.starts_with("expression "), "{arm}.{predicate}: {ty}");
        }
    }
}
