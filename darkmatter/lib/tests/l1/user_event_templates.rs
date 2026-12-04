use darkmatter::user_events::template::PreparedTemplate;
use serde_json::{Value, json};

#[test]
fn shipped_template_prepares_without_evaluation_and_renders_optional_facts() {
    let source = include_str!("../../../user-events/interpolate/undefined-untyped/event.md");
    let template = PreparedTemplate::parse("interpolate/undefined-untyped", source).unwrap();
    let mut facts = template.example().clone();
    let populated = template.render_value(&facts).unwrap();
    assert!(populated.title.contains("nmae"));
    facts["detail"].as_object_mut().unwrap().remove("suggestion");
    let missing = template.render_value(&facts).unwrap();
    assert!(missing.message.contains("spelling"));
    assert_ne!(missing.message, populated.message);
    assert_eq!(facts["at"], template.example()["at"]);
    assert!(template.facts_schema().query("detail.name").unwrap().is_some());
}

#[test]
fn forbidden_operations_are_rejected_in_every_branch_and_operand() {
    let source = include_str!("../../../user-events/interpolate/undefined-untyped/event.md");
    for expression in [
        "read_file('secret')", "true ? detail.name : read_file('secret')", "false || env.HOME",
        "false ? current.user : detail.name", "[detail.name, now()]", "{...read_file('secret')}",
        "detail[detail.name]", "detail[0]", "detail.unknown", "unknown", "detail['unknown']",
        "(detail).unknown", "ctx.cwd", "fm.title", "err.code",
    ] {
        let text = format!("{}\n{{{{ {expression} }}}}", source);
        let error = PreparedTemplate::parse("interpolate/undefined-untyped", &text).unwrap_err();
        assert!(matches!(error.classification.as_str(), "expression/not-allowed" | "expression/unknown"), "{expression}: {error}");
        assert_eq!(error.path, "body");
        assert!(error.offset >= text.find("\n---\n").unwrap());
    }
}

#[test]
fn structural_substitutions_and_active_markdown_are_refused() {
    let source = include_str!("../../../user-events/interpolate/undefined-untyped/event.md");
    for body in [
        "[link](https://example.com/{{ detail.name }})", "![{{ detail.name }}](icon.png)",
        "<span>{{ detail.name }}</span>", "::file secret.md", "::shell echo secret",
        "```sh exec\necho secret\n```", "```{{ detail.name }}\ntext\n```", "{{!data:bad}}",
    ] {
        let text = format!("{}\n{body}", source);
        let error = PreparedTemplate::parse("interpolate/undefined-untyped", &text).unwrap_err();
        assert_eq!(error.classification.as_str(), "expression/not-allowed", "{body}: {error}");
    }
    let text = format!("{}\n```md\n::file secret.md\n{{{{ read_file('secret') }}}}\n```\n\n{{{{{{ env.HOME }}}}}}", source);
    let template = PreparedTemplate::parse("interpolate/undefined-untyped", &text).unwrap();
    let message = template.render_value(template.example()).unwrap().message;
    assert!(message.contains("{{ env.HOME }}"));
    assert!(message.contains("read_file('secret')"));
}

#[test]
fn frontmatter_scalar_and_mapping_shapes_are_not_defaulted() {
    let source = include_str!("../../../user-events/interpolate/undefined-untyped/event.md");
    let original: Value = serde_yaml_ng::from_str(source.split("---").nth(1).unwrap()).unwrap();
    for field in ["title", "severity", "$schema", "example"] {
        for replacement in [None, Some(Value::Null), Some(json!(123)), Some(json!("")), Some(json!("  ")), Some(json!({}))] {
            let mut data = original.clone();
            if let Some(value) = replacement { data[field] = value; } else { data.as_object_mut().unwrap().remove(field); }
            let text = format!("---\n{}---\nBody", serde_yaml_ng::to_string(&data).unwrap());
            assert!(PreparedTemplate::parse("interpolate/undefined-untyped", &text).is_err(), "{field}: {data}");
        }
    }
    let text = source.replace("severity: warn", "severity: warning");
    assert!(PreparedTemplate::parse("interpolate/undefined-untyped", &text).is_err());
}

#[test]
fn declaration_refuses_imports_slots_defaults_and_missing_closure() {
    let source = include_str!("../../../user-events/interpolate/undefined-untyped/event.md");
    for declaration in [json!({}), json!(null), json!(123), json!({"name":"string"}),
        json!({"$constraints":{"closed":true},"name":"Name@secrets.yaml"}),
        json!({"$constraints":{"closed":true},"name":"{{ read_file('secret') }}"}),
        json!({"$constraints":{"closed":true},"name":"string(default('secret'))"}),
        json!({"$constraints":{"closed":true},"items":"(string(default('secret')) | number)[]"}),
        json!({"$constraints":{"closed":true},"tuple":"tuple([string(default('secret'))])"}),
    ] {
        let mut data: Value = serde_yaml_ng::from_str(source.split("---").nth(1).unwrap()).unwrap();
        data["$schema"]["detail"] = declaration;
        let text = format!("---\n{}---\nBody", serde_yaml_ng::to_string(&data).unwrap());
        assert!(PreparedTemplate::parse("interpolate/undefined-untyped", &text).is_err());
    }
}

#[test]
fn facts_lists_nulls_closed_detail_and_derived_fields_are_checked() {
    let source = include_str!("../../../user-events/interpolate/undefined-untyped/event.md");
    let template = PreparedTemplate::parse("interpolate/undefined-untyped", source).unwrap();
    for field in ["trail", "related"] {
        for value in [Value::Null, json!(123), json!([123]), json!([{},123])] {
            let mut facts = template.example().clone(); facts[field] = value;
            assert!(template.validate_facts(&facts).is_err(), "{field}: {facts}");
        }
    }
    for (field, value) in [("detail", json!({"name":123})), ("detail", json!({})), ("detail", json!({"name":"nmae","extra":true})),
        ("location", Value::Null), ("title", json!("injected")), ("message", json!("injected")), ("type",json!("agent")), ("at",json!("bad time"))] {
        let mut facts = template.example().clone(); facts[field] = value;
        assert!(template.validate_facts(&facts).is_err(), "{facts}");
    }
    let mut facts = template.example().clone(); facts["detail"]["suggestion"] = Value::Null;
    assert!(template.validate_facts(&facts).is_err());
}

#[test]
fn yaml_duplicate_trailing_and_unclosed_documents_are_rejected() {
    let source = include_str!("../../../user-events/interpolate/undefined-untyped/event.md");
    for text in [source.replacen("title:", "title: duplicate\ntitle:",1),
        source.replace("name: nmae", "name: first\n        name: nmae"),
        source.replacen("\n---\n", "\n...\nsecond: document\n---\n",1),
        source.replacen("\n---\n", "\n: invalid\n---\n",1),
        source.replacen("\n---\n", "\n",1),
    ] {
        assert!(PreparedTemplate::parse("interpolate/undefined-untyped", &text).is_err(), "{text}");
    }
}

#[test]
fn malicious_values_are_literal_in_markdown_terminal_and_html() {
    use biscuit_terminal::render_tree::{TerminalRenderOptions, render_terminal_document};
    use biscuit_terminal::terminal::Terminal;
    use renderable::tree::{BrowserRenderOptions, RenderStrictness, render_browser_document};
    let source = include_str!("../../../user-events/interpolate/undefined-untyped/event.md");
    let text = format!("{source}\n\nName: {{{{ detail.name }}}}\n\n`{{{{ detail.name }}}}`");
    let template = PreparedTemplate::parse("interpolate/undefined-untyped", &text).unwrap();
    let mut facts = template.example().clone();
    facts["detail"]["name"] = json!("[click](https://evil.test) <script>bad()</script> ` {{ env.HOME }} \u{1b}[31m\nnext");
    let message = template.render_value(&facts).unwrap();
    assert!(!message.title.contains('\u{1b}'));
    assert!(!message.title.contains('\n'));
    assert!(message.message.contains("\\[click\\]"));
    let html = render_browser_document(&message.document, &BrowserRenderOptions::default()).unwrap().output.render().unwrap();
    assert!(!html.contains("<script>"));
    assert!(!html.contains("href=\"https://evil.test"));
    assert!(html.contains("&lt;script&gt;"));
    assert!(html.contains("{{ env.HOME }}"));
    let term = Terminal::new_optimistic(120);
    let terminal = render_terminal_document(&message.document, &TerminalRenderOptions::new(&term, RenderStrictness::Strict)).unwrap().output;
    assert!(terminal.contains("[click](https://evil.test)"));
    assert!(terminal.contains("{{ env.HOME }}"));
    assert!(!terminal.contains("\u{1b}[31m"));
}

#[test]
fn shared_nested_reads_and_child_inheritance_preserve_field_contracts() {
    let source = include_str!("../../../user-events/interpolate/undefined-untyped/event.md");
    let text = format!("{source}\n{{{{ location.file }}}} {{{{ related[0].note }}}} {{{{ trail[0].frame }}}} {{{{ cause.code || '' }}}} {{{{ detail.suggestion != null ? detail.suggestion : '' }}}}");
    let parent = PreparedTemplate::parse("interpolate/undefined-untyped", &text).unwrap();
    for expression in ["related[0].bogus", "trail[0].bogus", "detail['name.nope']"] {
        let bad = format!("{source}\n{{{{ {expression} }}}}");
        assert_eq!(PreparedTemplate::parse("interpolate/undefined-untyped", &bad).unwrap_err().classification.as_str(), "expression/unknown");
    }
    let child = PreparedTemplate::parse("interpolate/undefined-untyped", source).unwrap();
    child.check_inherits(&parent).unwrap();
    let described = source.replace("name: string(required)", "name: string(required) -> an email @ a provider");
    PreparedTemplate::parse("interpolate/undefined-untyped", &described).unwrap().check_inherits(&parent).unwrap();
    for replacement in ["name: number(required)", "name: string", "name: string(required; min(2))"] {
        let mut changed = source.replace("name: string(required)", replacement);
        if replacement.starts_with("name: number") { changed = changed.replace("name: nmae", "name: 12"); }
        let child = PreparedTemplate::parse("interpolate/undefined-untyped", &changed).unwrap();
        assert!(child.check_inherits(&parent).is_err());
    }
}

#[test]
fn nested_optional_nulls_and_action_pair_are_checked() {
    let source = include_str!("../../../user-events/interpolate/undefined-untyped/event.md");
    let template = PreparedTemplate::parse("interpolate/undefined-untyped", source).unwrap();
    for (field, value) in [("location", json!({"file":"doc.md","section":null})), ("trail",json!([{"frame":"included","file":null}])),
        ("related",json!([{"file":"doc.md","note":"related","section":null}]))] {
        let mut facts = template.example().clone(); facts[field] = value;
        assert!(template.validate_facts(&facts).is_err(), "{facts}");
    }
    let mut facts = template.example().clone();
    facts.as_object_mut().unwrap().remove("origin");
    assert!(template.validate_facts(&facts).is_err());
    facts.as_object_mut().unwrap().remove("disposition");
    assert!(template.validate_facts(&facts).is_err());
    for severity in ["info", "debug"] {
        facts["severity"] = json!(severity);
        template.validate_facts(&facts).unwrap();
    }
    let mut data: Value = serde_yaml_ng::from_str(source.split("---").nth(1).unwrap()).unwrap();
    data["$schema"]["detail"]["rows"] = json!("{ value: string }[]");
    data["$schema"]["detail"]["nullable"] = json!(["null", "string"]);
    data["example"]["detail"]["rows"] = json!([]);
    data["example"]["detail"]["nullable"] = Value::Null;
    let text = format!("---\n{}---\nBody", serde_yaml_ng::to_string(&data).unwrap());
    let template = PreparedTemplate::parse("interpolate/undefined-untyped", &text).unwrap();
    let mut facts = template.example().clone();
    facts["detail"]["rows"] = json!([{"value":null}]);
    assert!(template.validate_facts(&facts).is_err());
}

#[test]
fn empty_closed_detail_and_quoted_yaml_are_valid() {
    let source = include_str!("../../../user-events/interpolate/undefined-untyped/event.md");
    let data: Value = serde_yaml_ng::from_str(source.split("---").nth(1).unwrap()).unwrap();
    let mut data = data;
    data["title"] = json!("A fixed title");
    data["$schema"]["detail"] = json!({"$constraints":{"closed":true}});
    data["example"]["detail"] = json!({});
    let text = format!("---\n{}---\nBody", serde_yaml_ng::to_string(&data).unwrap());
    let template = PreparedTemplate::parse("interpolate/undefined-untyped", &text).unwrap();
    assert_eq!(template.render_value(template.example()).unwrap().title, "A fixed title");
    let quoted = source.replace("name: nmae", "name: 'nmae' # comment");
    assert_eq!(PreparedTemplate::parse("interpolate/undefined-untyped", &quoted).unwrap().example()["detail"]["name"], "nmae");
    let offset_time = source.replace("2026-11-30T09:34:00Z", "2026-11-30T12:04:00.123456789+02:30");
    let normalized = PreparedTemplate::parse("interpolate/undefined-untyped", &offset_time).unwrap();
    assert_eq!(normalized.example()["at"], "2026-11-30T09:34:00.123456789Z");
    data["$schema"]["detail"] = json!({"$constraints":{"closed":true},"name.nope":"string(required)"});
    data["example"]["detail"] = json!({"name.nope":"a literal key"});
    let dotted_key = format!("---\n{}---\nKey: {{{{ detail['name.nope'] }}}}", serde_yaml_ng::to_string(&data).unwrap());
    let template = PreparedTemplate::parse("interpolate/undefined-untyped", &dotted_key).unwrap();
    assert!(template.render_value(template.example()).unwrap().message.contains("a literal key"));
}

#[test]
fn title_result_and_expression_syntax_fail_only_on_their_own_boundary() {
    let source = include_str!("../../../user-events/interpolate/undefined-untyped/event.md");
    let mut data: Value = serde_yaml_ng::from_str(source.split("---").nth(1).unwrap()).unwrap();
    data["title"] = json!("{{ detail.suggestion ? '' : '' }}");
    let text = format!("---\n{}---\nBody", serde_yaml_ng::to_string(&data).unwrap());
    let template = PreparedTemplate::parse("interpolate/undefined-untyped", &text).unwrap();
    let error = template.render_value(template.example()).unwrap_err();
    assert_eq!(error.path, "title");
    for body in ["{{ detail.name + }}", "{{ detail.name", "{{ }}"] {
        let text = format!("{source}\n{body}");
        let error = PreparedTemplate::parse("interpolate/undefined-untyped", &text).unwrap_err();
        assert_eq!(error.classification.as_str(), "expression/malformed", "{body}: {error}");
    }
    let title = source.replacen(source.lines().find(|line| line.starts_with("title:")).unwrap(), "title: '{{ env.HOME }}'", 1);
    let error = PreparedTemplate::parse("interpolate/undefined-untyped", &title).unwrap_err();
    assert_eq!(error.path, "title");
    assert_eq!(error.classification.as_str(), "expression/not-allowed");
    assert_eq!(error.offset, title.find("title:").unwrap());
    let escaped = source.replacen(source.lines().find(|line| line.starts_with("title:")).unwrap(), "title: \"Prefix\\u0020{{ env.HOME }}\"", 1);
    let error = PreparedTemplate::parse("interpolate/undefined-untyped", &escaped).unwrap_err();
    assert_eq!(error.offset, escaped.find("title:").unwrap());
}

#[test]
fn example_cause_uses_own_classification_and_rejects_nested_cause_and_unknown_fields() {
    let source = include_str!("../../../user-events/interpolate/undefined-untyped/event.md");
    let mut data: Value = serde_yaml_ng::from_str(source.split("---").nth(1).unwrap()).unwrap();
    data["example"]["cause"] = json!({"code":"internal/bug","severity":"error","origin":"internal","disposition":"unrecoverable","at":"2026-11-30T09:34:00Z","detail":{"reason":"missing classification"}});
    let text = format!("---\n{}---\nCause: {{{{ cause.code }}}}", serde_yaml_ng::to_string(&data).unwrap());
    let template = PreparedTemplate::parse("interpolate/undefined-untyped", &text).unwrap();
    assert!(template.render_value(template.example()).unwrap().message.contains("internal/bug"));
    for (key, value) in [("cause", json!({})), ("title", json!("unexpected")), ("origin", Value::Null), ("detail", json!([])), ("detail", json!({}))] {
        let mut invalid = data.clone(); invalid["example"]["cause"][key] = value;
        let text = format!("---\n{}---\nBody", serde_yaml_ng::to_string(&invalid).unwrap());
        assert!(PreparedTemplate::parse("interpolate/undefined-untyped", &text).is_err(), "{invalid}");
    }
}

#[test]
fn passive_authoring_uses_the_cause_templates_detail_contract() {
    let source = include_str!("../../../user-events/interpolate/undefined-untyped/event.md");
    let _ = include_str!("../../../user-events/internal/bug/event.md");
    let mut data: Value = serde_yaml_ng::from_str(source.split("---").nth(1).unwrap()).unwrap();
    data["example"]["cause"] = json!({
        "code":"internal/bug", "origin":"internal", "disposition":"unrecoverable",
        "at":"2026-11-30T09:34:00Z", "detail":{"reason":"missing classification"}
    });
    let control = format!("---\n{}---\nBody", serde_yaml_ng::to_string(&data).unwrap());
    let template = PreparedTemplate::parse("interpolate/undefined-untyped", &control).unwrap();
    assert_eq!(template.example()["cause"]["severity"], "error");
    data["example"]["cause"]["detail"]["reason"] = json!(123);
    let invalid = format!("---\n{}---\nBody", serde_yaml_ng::to_string(&data).unwrap());
    let Err(error) = PreparedTemplate::parse("interpolate/undefined-untyped", &invalid) else {
        panic!("invalid cause detail must fail passive authoring");
    };
    assert_eq!(error.classification.as_str(), "schema/malformed");
    assert!(error.path.starts_with("example.cause.detail"), "{error}");
    assert!(error.offset > 0, "the authored cause detail must be located");
}
