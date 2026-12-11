use darkmatter::user_events::template::{DetailDeclaration, PreparedTemplate};
use serde_json::{Value, json};

/// The shipped undefined-variable frontmatter cut down to the two facts its
/// title reads, for a test that replaces the body: the shipped body reads
/// every other fact, so a replaced body would leave them unread.
fn title_facts_only(mut data: Value) -> Value {
    data.as_object_mut().expect("frontmatter mapping").remove("detail-usage");
    data["$schema"]["detail"] = json!({"$constraints": {"closed": true}, "name": "string(required)", "member": "string"});
    data["example"]["detail"] = json!({"name": "nmae"});
    data
}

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
    for (expression, code, reason) in [
        ("read_file('secret')", "expression/not-allowed", "host_call"),
        ("true ? err.detail.name : read_file('secret')", "expression/not-allowed", "host_call"),
        ("false ? load_data('secret.yaml') : err.detail.name", "expression/not-allowed", "effectful_call"),
        ("[err.detail.name, now()]", "expression/not-allowed", "host_call"),
        ("[err.detail.name, date()]", "expression/not-allowed", "effectful_call"),
        ("{...read_file('secret')}", "expression/not-allowed", "host_call"),
        ("false || env.HOME", "expression/unknown", "unknown_root"),
        ("false ? current.user : err.detail.name", "expression/unknown", "unknown_root"),
        ("err.detail[err.detail.name]", "expression/unknown", "undeclared_member"),
        ("err.detail[0]", "expression/unknown", "undeclared_member"),
        ("err.detail.unknown", "expression/unknown", "undeclared_member"),
        ("unknown", "expression/unknown", "unknown_root"),
        ("err.detail['unknown']", "expression/unknown", "undeclared_member"),
        ("(err.detail).unknown", "expression/unknown", "undeclared_member"),
        ("ctx.cwd", "expression/unknown", "unknown_root"),
        ("fm.title", "expression/unknown", "unknown_root"),
        ("detail.name", "expression/unknown", "unknown_root"),
        ("i.name", "expression/unknown", "unknown_root"),
    ] {
        let text = format!("{}\n{{{{ {expression} }}}}", source);
        let error = PreparedTemplate::parse("interpolate/undefined-untyped", &text).unwrap_err();
        assert_eq!((error.classification.as_str(), reason_of(&error)), (code, reason), "{expression}: {error}");
        assert_eq!(error.path, "body");
        assert_eq!(error.offset, text.rfind("{{").unwrap(), "{expression}");
    }
    let text = format!("{source}\n{{{{ err.code }}}} {{{{ err.app }}}} {{{{ err.severity }}}}");
    let template = PreparedTemplate::parse("interpolate/undefined-untyped", &text).unwrap();
    assert!(template.render_value(template.example()).unwrap().message.contains("interpolate/undefined-untyped md warn"));
}

fn reason_of(error: &darkmatter::user_events::template::TemplateError) -> &'static str {
    error.problem.as_ref().map_or("", |problem| problem.reason.as_str())
}

#[test]
fn structural_substitutions_and_active_markdown_are_refused() {
    let source = include_str!("../../../user-events/interpolate/undefined-untyped/event.md");
    for body in [
        "[link](https://example.com/{{ err.detail.name }})", "![{{ err.detail.name }}](icon.png)",
        "<span>{{ err.detail.name }}</span>",
        "```sh exec\necho secret\n```", "```{{ err.detail.name }}\ntext\n```", "{{!data:bad}}",
    ] {
        let text = format!("{}\n{body}", source);
        let error = PreparedTemplate::parse("interpolate/undefined-untyped", &text).unwrap_err();
        assert_eq!(error.classification.as_str(), "expression/not-allowed", "{body}: {error}");
        assert_eq!(reason_of(&error), "unsafe_substitution", "{body}");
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

    // The envelope matrix: every invalid shape of `$schema`, its `detail`,
    // `$constraints`, and `closed` is refused by full preparation, declaration
    // preparation, and the detail-only reader alike, with one classification
    // and field path; the prepared readers locate it at the authored key.
    let original: Value = serde_yaml_ng::from_str(source.split("---").nth(1).unwrap()).unwrap();
    let valid = original["$schema"]["detail"].clone();
    let text_of = |data: &Value| format!("---\n{}---\nBody", serde_yaml_ng::to_string(data).unwrap());
    // Control: the re-serialized frontmatter prepares as a declaration (its
    // replaced body no longer reads every field, which only full preparation
    // judges, after the declaration).
    assert!(PreparedTemplate::parse_declaration("interpolate/undefined-untyped", &text_of(&original)).is_ok(), "control");
    assert!(DetailDeclaration::parse("interpolate/undefined-untyped", &text_of(&original)).is_ok(), "control");
    let edit = |change: &dyn Fn(&mut Value)| { let mut data = original.clone(); change(&mut data); text_of(&data) };
    let mut cells: Vec<(String, String, &str)> = Vec::new();
    for (name, value) in [("null", json!(null)), ("number", json!(123)), ("string", json!("x")), ("list", json!([valid.clone()])),
        ("empty mapping", json!({})), ("empty string", json!("")), ("extra key", json!({"detail": valid.clone(), "extra": 1})),
        ("misspelled key", json!({"details": valid.clone()}))] {
        cells.push((format!("$schema {name}"), edit(&|data| data["$schema"] = value.clone()), "$schema"));
    }
    cells.push(("$schema absent".into(), edit(&|data| { data.as_object_mut().unwrap().remove("$schema"); }), "$schema"));
    for (name, value) in [("null", json!(null)), ("number", json!(123)), ("string", json!("x")), ("list", json!([])),
        ("empty mapping", json!({})), ("empty string", json!(""))] {
        cells.push((format!("detail {name}"), edit(&|data| data["$schema"]["detail"] = value.clone()), "$schema.detail"));
    }
    cells.push(("$constraints absent".into(), edit(&|data| { data["$schema"]["detail"].as_object_mut().unwrap().remove("$constraints"); }), "$schema.detail"));
    for (name, value) in [("null", json!(null)), ("number", json!(123)), ("list", json!([{"closed": true}])), ("empty mapping", json!({})), ("empty string", json!(""))] {
        cells.push((format!("$constraints {name}"), edit(&|data| data["$schema"]["detail"]["$constraints"] = value.clone()), "$schema.detail"));
    }
    cells.push(("closed absent".into(), edit(&|data| { data["$schema"]["detail"]["$constraints"].as_object_mut().unwrap().remove("closed"); }), "$schema.detail"));
    for (name, value) in [("null", json!(null)), ("quoted true", json!("true")), ("number", json!(1)), ("false", json!(false))] {
        cells.push((format!("closed {name}"), edit(&|data| data["$schema"]["detail"]["$constraints"]["closed"] = value.clone()), "$schema.detail"));
    }
    for (name, text, path) in &cells {
        let at = if name == "$schema absent" { 4 } else {
            let schema_at = text.find("\n$schema:").map(|at| at + 1).unwrap_or_else(|| panic!("{name}: {text}"));
            if *path == "$schema" { schema_at } else { schema_at + text[schema_at..].find("detail:").unwrap() }
        };
        for (reader, result) in [("full", PreparedTemplate::parse("interpolate/undefined-untyped", text).map(|_| ())),
            ("declaration", PreparedTemplate::parse_declaration("interpolate/undefined-untyped", text).map(|_| ()))] {
            let error = result.expect_err(&format!("{name}: {reader} refuses"));
            assert_eq!((error.classification.as_str(), error.path.as_str(), error.offset), ("schema/malformed", *path, at), "{name}: {reader}");
        }
        let error = DetailDeclaration::parse("interpolate/undefined-untyped", text).err().unwrap_or_else(|| panic!("{name}: the detail reader refuses"));
        assert_eq!((error.classification.as_str(), error.path.as_str()), ("schema/malformed", *path), "{name}: detail reader");
        assert_eq!(error.offset, at, "{name}: detail reader");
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

    // One loader serves every reader. Each refusal is `schema/malformed` with
    // an empty field path, placed where the loader says it failed: the start
    // of the mapping that repeats a key, or the text YAML could not read. A
    // refusal the loader does not place is at the frontmatter's start.
    let schema_at = source.find("$schema:\n").unwrap();
    let detail_at = source.find("$constraints:").unwrap();
    for (name, text, offset, message) in [
        ("duplicate top-level key", source.replacen("title:", "title: duplicate\ntitle:", 1), 4, "duplicate entry with key \"title\""),
        ("duplicate nested key", source.replacen("        member: string", "        name: string\n        member: string", 1), detail_at, "$schema.detail: duplicate entry with key \"name\""),
        ("duplicate example key", source.replace("name: nmae", "name: first\n        name: nmae"), source.find("name: nmae").unwrap(), "example.detail: duplicate entry with key \"name\""),
        ("second document", source.replacen("\n---\n", "\n...\nsecond: document\n---\n", 1), 4, "more than one document"),
        ("second document marker", source.replacen("\n---\n", "\n--- # second\nsecond: document\n---\n", 1), 4, "more than one document"),
        ("invalid", source.replacen("\n---\n", "\n: invalid\n---\n", 1), source.find("\n---\n").unwrap() + 1, "did not find expected key"),
        ("trailing content", source.replacen("$constraints: {closed: true}", "$constraints: {closed: true} garbage", 1), detail_at + "$constraints: {closed: true} ".len(), "did not find expected key"),
        ("unclosed", source.replacen("\n---\n", "\n", 1), 0, "no closing fence"),
    ] {
        for (reader, result) in [("full", PreparedTemplate::parse("interpolate/undefined-untyped", &text).map(|_| ())),
            ("declaration", PreparedTemplate::parse_declaration("interpolate/undefined-untyped", &text).map(|_| ()))] {
            let error = result.expect_err(&format!("{name}: {reader} refuses"));
            assert_eq!((error.classification.as_str(), error.path.as_str(), error.offset), ("schema/malformed", "", offset), "{name}: {reader}");
            assert!(error.message.contains(message), "{name}: {reader}: {}", error.message);
        }
        let error = DetailDeclaration::parse("interpolate/undefined-untyped", &text).err().unwrap_or_else(|| panic!("{name}: the detail reader refuses"));
        assert_eq!((error.classification.as_str(), error.path.as_str(), error.offset), ("schema/malformed", "", offset), "{name}");
        assert!(error.message.contains(message), "{name}: {}", error.message);
    }
    // `detail:` with no value is YAML null: refused at the declaration's key.
    let null_detail = format!("{}$schema:\n    detail:\n{}", &source[..schema_at], &source[source.find("example:\n").unwrap()..]);
    let error = PreparedTemplate::parse("interpolate/undefined-untyped", &null_detail).err().unwrap();
    assert_eq!((error.classification.as_str(), error.path.as_str(), error.offset),
        ("schema/malformed", "$schema.detail", schema_at + "$schema:\n    ".len()));
    // Controls: a quoted declaration and Markdown after the closing fence
    // (body text, not a second YAML document) both prepare.
    let line = "member: string -> the member its object's declared type does not have";
    let quoted = source.replacen(line, "member: \"string -> the member its object's declared type does not have\" # quoted", 1);
    assert_ne!(quoted, source);
    assert_eq!(PreparedTemplate::parse("interpolate/undefined-untyped", &quoted).unwrap().detail_declaration(),
        PreparedTemplate::parse("interpolate/undefined-untyped", source).unwrap().detail_declaration());
    assert_eq!(DetailDeclaration::parse("interpolate/undefined-untyped", &quoted).unwrap().declaration(), DetailDeclaration::parse("interpolate/undefined-untyped", source).unwrap().declaration());
    let body_fence = format!("{source}\n---\nnot: frontmatter\n...\n");
    assert!(PreparedTemplate::parse("interpolate/undefined-untyped", &body_fence).is_ok());
    assert!(DetailDeclaration::parse("interpolate/undefined-untyped", &body_fence).is_ok());
}

#[test]
fn malicious_values_are_literal_in_markdown_terminal_and_html() {
    use biscuit_terminal::render_tree::{TerminalRenderOptions, render_terminal_document};
    use biscuit_terminal::terminal::Terminal;
    use renderable::tree::{BrowserRenderOptions, RenderStrictness, render_browser_document};
    let source = include_str!("../../../user-events/interpolate/undefined-untyped/event.md");
    let text = format!("{source}\n\nName: {{{{ err.detail.name }}}}\n\n`{{{{ err.detail.name }}}}`");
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
    let text = format!("{source}\n{{{{ err.location.file }}}} {{{{ err.related[0].note }}}} {{{{ err.trail[0].frame }}}} {{{{ err.cause.code || '' }}}} {{{{ err.detail.suggestion != null ? err.detail.suggestion : '' }}}}");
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
fn a_child_keeps_every_inherited_value_constraint() {
    let parent = PreparedTemplate::parse("lifecycle/invalid-value", include_str!("../../../user-events/lifecycle/invalid-value/event.md")).unwrap();
    let source = include_str!("../../../user-events/lifecycle/invalid-value/duration/event.md");
    let child = |text: &str| PreparedTemplate::parse("lifecycle/invalid-value/duration", text).unwrap();
    child(source).check_inherits(&parent).unwrap();
    for (field, from, to) in [
        ("iteration", "iteration: number(integer)", "iteration: number"),
        ("iteration", "iteration: number(integer)", "iteration: number(integer; min(1))"),
        ("reason", "reason: enum(invalid_property,", "reason: enum("),
        ("reason", "reason: enum(invalid_property,", "reason: enum(invalid_property, another_reason,"),
    ] {
        let changed = source.replacen(from, to, 1);
        assert_ne!(changed, source, "{from}");
        let error = child(&changed).check_inherits(&parent).unwrap_err();
        assert_eq!(error.path, format!("$schema.detail.{field}"), "{to}");
        assert_eq!(serde_json::to_value(error.problem.unwrap()).unwrap()["reason"], "inherited_contract_changed", "{to}");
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
    let mut data = title_facts_only(serde_yaml_ng::from_str(source.split("---").nth(1).unwrap()).unwrap());
    data["$schema"]["detail"]["rows"] = json!("{ value: string }[]");
    data["$schema"]["detail"]["nullable"] = json!(["null", "string"]);
    data["example"]["detail"]["rows"] = json!([]);
    data["example"]["detail"]["nullable"] = Value::Null;
    let text = format!("---\n{}---\nBody {{{{ err.detail.nullable ? 'nullable' : '' }}}}\n\n::map err.detail.rows\n- {{{{ i.value }}}}\n::end-map\n", serde_yaml_ng::to_string(&data).unwrap());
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
    data.as_object_mut().unwrap().remove("detail-usage");
    data["example"]["detail"] = json!({});
    let text = format!("---\n{}---\nBody", serde_yaml_ng::to_string(&data).unwrap());
    let template = PreparedTemplate::parse("interpolate/undefined-untyped", &text).unwrap();
    assert_eq!(template.render_value(template.example()).unwrap().title, "A fixed title");
    let empty = DetailDeclaration::parse("interpolate/undefined-untyped", &text).unwrap();
    assert_eq!(empty.declaration(), &json!({"$constraints": {"closed": true}}));
    assert!(empty.field_names().is_empty());
    assert_eq!(empty.prefix(), "interpolate/undefined-untyped");
    assert!(empty.declaration().as_object().unwrap().keys().all(|key| key.starts_with('$')), "no data fields");
    // A detail-only read ignores `detail-usage`, a header field that full
    // preparation alone checks; the shipped source carries one.
    assert!(source.contains("\ndetail-usage:"));
    let with_usage = DetailDeclaration::parse("interpolate/undefined-untyped", source).unwrap();
    assert_eq!(with_usage.declaration(), PreparedTemplate::parse("interpolate/undefined-untyped", source).unwrap().detail_declaration());
    let code: darkmatter::user_events::Classification = "agent/exited".parse().unwrap();
    let shipped = darkmatter::user_events::catalog::embedded_detail(code).unwrap().expect("agent/exited declares its detail");
    assert!(shipped.declaration().get("reason").is_some());
    let quoted = source.replace("name: nmae", "name: 'nmae' # comment");
    assert_eq!(PreparedTemplate::parse("interpolate/undefined-untyped", &quoted).unwrap().example()["detail"]["name"], "nmae");
    let offset_time = source.replace("2026-11-30T09:34:00Z", "2026-11-30T12:04:00.123456789+02:30");
    let normalized = PreparedTemplate::parse("interpolate/undefined-untyped", &offset_time).unwrap();
    assert_eq!(normalized.example()["at"], "2026-11-30T09:34:00.123456789Z");
    data["$schema"]["detail"] = json!({"$constraints":{"closed":true},"name.nope":"string(required)"});
    data["example"]["detail"] = json!({"name.nope":"a literal key"});
    let dotted_key = format!("---\n{}---\nKey: {{{{ err.detail['name.nope'] }}}}", serde_yaml_ng::to_string(&data).unwrap());
    let template = PreparedTemplate::parse("interpolate/undefined-untyped", &dotted_key).unwrap();
    assert!(template.render_value(template.example()).unwrap().message.contains("a literal key"));
}

#[test]
fn title_result_and_expression_syntax_fail_only_on_their_own_boundary() {
    let source = include_str!("../../../user-events/interpolate/undefined-untyped/event.md");
    let mut data = title_facts_only(serde_yaml_ng::from_str(source.split("---").nth(1).unwrap()).unwrap());
    data["$schema"]["detail"]["suggestion"] = json!("string");
    data["example"]["detail"]["suggestion"] = json!("name");
    data["title"] = json!("{{ err.detail.suggestion ? '' : '' }}");
    let text = format!("---\n{}---\nBody {{{{ err.detail.name }}}} {{{{ err.detail.member }}}}", serde_yaml_ng::to_string(&data).unwrap());
    let template = PreparedTemplate::parse("interpolate/undefined-untyped", &text).unwrap();
    let error = template.render_value(template.example()).unwrap_err();
    assert_eq!(error.path, "title");
    for body in ["{{ err.detail.name + }}", "{{ err.detail.name", "{{ }}"] {
        let text = format!("{source}\n{body}");
        let error = PreparedTemplate::parse("interpolate/undefined-untyped", &text).unwrap_err();
        assert_eq!(error.classification.as_str(), "expression/malformed", "{body}: {error}");
    }
    let title = source.replacen(source.lines().find(|line| line.starts_with("title:")).unwrap(), "title: '{{ env.HOME }}'", 1);
    let error = PreparedTemplate::parse("interpolate/undefined-untyped", &title).unwrap_err();
    assert_eq!(error.path, "title");
    assert_eq!(error.classification.as_str(), "expression/unknown");
    assert_eq!(reason_of(&error), "unknown_root");
    assert_eq!(error.offset, title.find("title:").unwrap());
    let escaped = source.replacen(source.lines().find(|line| line.starts_with("title:")).unwrap(), "title: \"Prefix\\u0020{{ env.HOME }}\"", 1);
    let error = PreparedTemplate::parse("interpolate/undefined-untyped", &escaped).unwrap_err();
    assert_eq!(error.offset, escaped.find("title:").unwrap());
}

#[test]
fn example_cause_uses_own_classification_and_rejects_nested_cause_and_unknown_fields() {
    let source = include_str!("../../../user-events/interpolate/undefined-untyped/event.md");
    let mut data = title_facts_only(serde_yaml_ng::from_str(source.split("---").nth(1).unwrap()).unwrap());
    data["example"]["cause"] = json!({"code":"internal/bug","severity":"error","origin":"internal","disposition":"unrecoverable","at":"2026-11-30T09:34:00Z","detail":{"invariant":"missing_classification"}});
    let text = format!("---\n{}---\nCause: {{{{ err.cause.code }}}}", serde_yaml_ng::to_string(&data).unwrap());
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
    let mut data = title_facts_only(serde_yaml_ng::from_str(source.split("---").nth(1).unwrap()).unwrap());
    data["example"]["cause"] = json!({
        "code":"internal/bug", "origin":"internal", "disposition":"unrecoverable",
        "at":"2026-11-30T09:34:00Z", "detail":{"invariant":"missing_classification"}
    });
    let control = format!("---\n{}---\nBody", serde_yaml_ng::to_string(&data).unwrap());
    let template = PreparedTemplate::parse("interpolate/undefined-untyped", &control).unwrap();
    assert_eq!(template.example()["cause"]["severity"], "error");
    data["example"]["cause"]["detail"]["invariant"] = json!(123);
    let invalid = format!("---\n{}---\nBody", serde_yaml_ng::to_string(&data).unwrap());
    let Err(error) = PreparedTemplate::parse("interpolate/undefined-untyped", &invalid) else {
        panic!("invalid cause detail must fail passive authoring");
    };
    assert_eq!(error.classification.as_str(), "schema/malformed");
    assert_eq!((error.path.as_str(), error.offset), ("example.cause.detail.invariant", key_at(&invalid, &["\nexample:", "cause:", "invariant:"])));
}

/// The offset of the last of `keys`, each found after the one before it.
fn key_at(text: &str, keys: &[&str]) -> usize {
    let mut at = 0;
    for key in keys {
        at += text[at..].find(key).unwrap_or_else(|| panic!("`{key}` of {keys:?} in {text}"));
        at += key.len();
    }
    at - keys.last().unwrap().trim_start().len()
}

const UNDEFINED: &str = "interpolate/undefined-untyped";
const EXAMPLE_CODE: &str = "    code: interpolate/undefined-untyped\n";
const CAUSE_CODE: &str = "        code: condition/undefined-untyped\n";
const CAUSE_AT: &str = "        at: '2026-11-30T09:36:00Z'\n";

/// The shipped undefined-variable template.
fn undefined() -> &'static str {
    include_str!("../../../user-events/interpolate/undefined-untyped/event.md")
}

/// [`undefined`] with a valid cause as its example's last field.
fn undefined_with_cause() -> String {
    let cause = format!("    cause:\n{CAUSE_CODE}        origin: author\n        disposition: correctable\n{CAUSE_AT}        location:\n            file: cause.md\n        detail:\n            name: enabled\n---\n");
    replaced(undefined(), "---\n\n::block", &format!("{cause}\n::block"))
}

fn replaced(text: &str, from: &str, to: &str) -> String {
    assert_eq!(text.matches(from).count(), 1, "`{from}` must occur once in {text}");
    text.replacen(from, to, 1)
}

/// Both readers that judge an example refuse `text` at `path`, placed at
/// `keys`; the detail-only reader, which judges none, accepts it.
fn assert_example_refused(name: &str, text: &str, path: &str, keys: &[&str]) {
    let expected = ("schema/malformed", path, key_at(text, keys));
    for (reader, result) in [("full", PreparedTemplate::parse(UNDEFINED, text)), ("declaration", PreparedTemplate::parse_declaration(UNDEFINED, text))] {
        let error = result.map(|_| ()).expect_err(&format!("{name}: {reader} refuses"));
        assert_eq!((error.classification.as_str(), error.path.as_str(), error.offset), expected, "{name}: {reader}: {error}");
    }
    DetailDeclaration::parse(UNDEFINED, text).unwrap_or_else(|error| panic!("{name}: the detail reader accepts: {error}"));
}

fn assert_prepares(text: &str) {
    PreparedTemplate::parse(UNDEFINED, text).unwrap();
    PreparedTemplate::parse_declaration(UNDEFINED, text).unwrap();
    DetailDeclaration::parse(UNDEFINED, text).unwrap();
}

const BAD_CODES: [(&str, &str); 6] = [("absent", ""), ("null", "code: null"), ("number", "code: 123"), ("list", "code: [internal/bug]"),
    ("empty", "code: ''"), ("unregistered", "code: no/such-code")];

#[test]
fn an_invalid_example_code_is_located_in_its_own_mapping() {
    let inherited = undefined_with_cause();
    let own_severity = replaced(&inherited, CAUSE_CODE, &format!("{CAUSE_CODE}        severity: warn\n"));
    for control in [undefined(), &inherited, &own_severity] { assert_prepares(control); }
    for (name, code) in BAD_CODES {
        let line = |indent: &str| if code.is_empty() { String::new() } else { format!("{indent}{code}\n") };
        let keys: &[&str] = if code.is_empty() { &["\nexample:"] } else { &["\nexample:", "code:"] };
        for base in [undefined(), &inherited] {
            assert_example_refused(&format!("example code {name}"), &replaced(base, EXAMPLE_CODE, &line("    ")), "example.code", keys);
        }
        let keys: &[&str] = if code.is_empty() { &["\nexample:", "\n    cause:"] } else { &["\nexample:", "\n    cause:", "code:"] };
        for base in [&inherited, &own_severity] {
            assert_example_refused(&format!("cause code {name}"), &replaced(base, CAUSE_CODE, &line("        ")), "example.cause.code", keys);
        }
    }
}

#[test]
fn an_invalid_example_fact_is_located_in_its_own_mapping() {
    let inherited = undefined_with_cause();
    for (key, value) in [("type", "agent"), ("subtype", "other"), ("kind", "other"), ("app", "other"), ("retry_at", "soon"), ("retry_at", "3")] {
        let name = format!("{key}: {value}");
        assert_example_refused(&name, &replaced(undefined(), EXAMPLE_CODE, &format!("{EXAMPLE_CODE}    {name}\n")),
            &format!("example.{key}"), &["\nexample:", &format!("\n    {key}:")]);
        assert_example_refused(&name, &replaced(&inherited, CAUSE_CODE, &format!("{CAUSE_CODE}        {name}\n")),
            &format!("example.cause.{key}"), &["\nexample:", "\n    cause:", &format!("\n        {key}:")]);
    }
    for at in ["at: soon", "at: 3"] {
        assert_example_refused(at, &replaced(&inherited, CAUSE_AT, &format!("        {at}\n")), "example.cause.at", &["\nexample:", "\n    cause:", "\n        at:"]);
        assert_example_refused(at, &replaced(undefined(), "    at: '2026-11-30T09:34:00Z'\n", &format!("    {at}\n")), "example.at", &["\nexample:", "\n    at:"]);
    }
    assert_example_refused("at absent", &replaced(&inherited, CAUSE_AT, ""), "example.cause.at", &["\nexample:", "\n    cause:"]);
    assert_example_refused("at absent", &replaced(undefined(), "    at: '2026-11-30T09:34:00Z'\n", ""), "example.at", &["\nexample:"]);
    for cause in ["cause:", "cause: 3", "cause: []", "cause: text"] {
        let text = replaced(undefined(), EXAMPLE_CODE, &format!("{EXAMPLE_CODE}    {cause}\n"));
        assert_example_refused(cause, &text, "example.cause", &["\nexample:", "\n    cause:"]);
    }
}

#[test]
fn an_undeclared_or_missing_example_key_is_located() {
    let base = undefined_with_cause();
    for (name, from, to, path, keys) in [
        ("location", "        file: doc.md\n", "        file: doc.md\n        extra: 1\n", "example.location.extra", &["\nexample:", "\n    location:", "extra:"][..]),
        ("location in location", "        file: doc.md\n", "        file: doc.md\n        location: 1\n", "example.location.location", &["\nexample:", "\n    location:", "\n        location:"]),
        ("detail", "        name: nmae\n", "        name: nmae\n        extra: 1\n", "example.detail.extra", &["\nexample:", "\n    detail:", "extra:"]),
        ("dotted detail", "        name: nmae\n", "        name: nmae\n        a.b: 1\n", "example.detail.a.b", &["\nexample:", "\n    detail:", "a.b:"]),
        ("example", EXAMPLE_CODE, "    code: interpolate/undefined-untyped\n    extra: 1\n", "example.extra", &["\nexample:", "extra:"]),
        ("cause", CAUSE_CODE, "        code: condition/undefined-untyped\n        extra: 1\n", "example.cause.extra", &["\nexample:", "\n    cause:", "extra:"]),
        ("cause location", "            file: cause.md\n", "            file: cause.md\n            extra: 1\n", "example.cause.location.extra", &["\nexample:", "\n    cause:", "extra:"]),
        ("cause detail", "            name: enabled\n", "            name: enabled\n            extra: 1\n", "example.cause.detail.extra", &["\nexample:", "\n    cause:", "extra:"]),
        ("missing location file", "        file: doc.md\n", "", "example.location", &["\nexample:", "\n    location:"]),
        ("missing detail name", "        name: nmae\n", "", "example.detail", &["\nexample:", "\n    detail:"]),
        ("missing cause detail name", "            name: enabled\n", "            site: condition\n", "example.cause.detail", &["\nexample:", "\n    cause:", "\n        detail:"]),
    ] {
        assert_example_refused(name, &replaced(&base, from, to), path, keys);
    }
}

#[test]
fn an_invalid_example_list_element_is_located() {
    let with = |rows: &str| replaced(undefined(), EXAMPLE_CODE, &format!("{EXAMPLE_CODE}{rows}"));
    let related = "    related:\n        - file: a.md\n          note: first\n        - file: b.md\n          note: second\n";
    assert_prepares(&with(related));
    assert_example_refused("typed member", &with(&related.replace("b.md", "3")), "example.related.1.file", &["file: 3"]);
    assert_example_refused("undeclared member", &with(&related.replace("note: second", "note: second\n          extra: 1")), "example.related.1.extra", &["\n          extra:"]);
    assert_example_refused("missing member", &with(&related.replace("          note: second\n", "")), "example.related.1", &["file: b.md"]);
    assert_example_refused("flow element", &with("    related: [{file: a.md, note: first}, {file: 3, note: second}]\n"), "example.related.1.file", &["file: 3"]);
    assert_example_refused("null member", &with(&related.replace("note: second", "note: second\n          section: null")), "example.related.1.section", &["section: null"]);
    let trail = "    trail:\n        - frame: included\n          file: a.md\n";
    assert_prepares(&with(trail));
    assert_example_refused("scalar element", &with("    trail:\n        - 3\n"), "example.trail.0", &["trail:\n        - ", "3\n"]);
}

#[test]
fn a_dotted_or_body_key_is_located_at_the_key() {
    for key in ["body", "a.b", "body.x"] {
        assert_example_refused(key, &replaced(undefined(), "\nexample:", &format!("\n{key}: 1\nexample:")), key, &[&format!("\n{key}:")]);
    }
    // With no such key, `body` is the Markdown body.
    let text = format!("{}\n{{{{ unknown }}}}\n", undefined());
    let error = PreparedTemplate::parse(UNDEFINED, &text).unwrap_err();
    assert_eq!((error.path.as_str(), error.offset), ("body", text.find("{{ unknown").unwrap()));

    let usage = |entry: &str| replaced(undefined(), "    certain: lifecycle\n", &format!("    certain: lifecycle\n    {entry}\n"));
    let text = usage("a.b: lifecycle");
    let error = PreparedTemplate::parse(UNDEFINED, &text).unwrap_err();
    assert_eq!((reason_of(&error), error.path.as_str(), error.offset), ("unknown_usage_path", "detail-usage.a.b", text.find("a.b:").unwrap()));
    PreparedTemplate::parse_declaration(UNDEFINED, &text).unwrap();
    let text = usage("a.b: handler");
    for result in [PreparedTemplate::parse(UNDEFINED, &text), PreparedTemplate::parse_declaration(UNDEFINED, &text)] {
        let error = result.unwrap_err();
        assert_eq!((reason_of(&error), error.path.as_str(), error.offset), ("unknown_consumer", "detail-usage.a.b", text.find("a.b:").unwrap()));
    }

    let declared = |entry: &str| replaced(undefined(), "        member: string ->", &format!("        {entry}\n        member: string ->"));
    let text = declared("a.b: string(default('x'))");
    for result in [PreparedTemplate::parse(UNDEFINED, &text).map(|_| ()), PreparedTemplate::parse_declaration(UNDEFINED, &text).map(|_| ()), DetailDeclaration::parse(UNDEFINED, &text).map(|_| ())] {
        let error = result.unwrap_err();
        assert_eq!((error.path.as_str(), error.offset), ("$schema.detail.a.b", text.find("a.b:").unwrap()));
    }
    let text = declared("a.b: string");
    let error = PreparedTemplate::parse(UNDEFINED, &text).unwrap_err();
    assert_eq!((reason_of(&error), error.path.as_str(), error.offset), ("unread_detail", "$schema.detail.a.b", text.find("a.b:").unwrap()));
}

#[test]
fn a_validation_path_is_decoded() {
    for key in ["a/b", "a~b", "a~1b", "a/b.c"] {
        let text = replaced(undefined(), "        member: string ->", &format!("        {key}: number\n        member: string ->"));
        let text = replaced(&text, "        name: nmae\n", &format!("        name: nmae\n        {key}: text\n"));
        assert_example_refused(key, &text, &format!("example.detail.{key}"), &["\nexample:", &format!("{key}:")]);
    }
}

// A strict template: its code is active, has producers, and is outside the
// legacy migration set, so every declared leaf must be read or justified.
const RESUME: &str = "lifecycle/not-allowed/resume";

fn resume_detail() -> Value {
    json!({
        "$constraints": {"closed": true},
        "reason": "string(required)",
        "event": "string",
        "changed": "{ property: string, before: string, after: string }[]",
    })
}

fn resume_example() -> Value {
    json!({"reason": "resume_incompatible", "event": "start", "changed": [
        {"property": "model", "before": "a", "after": "b"},
        {"property": "provider", "before": "c", "after": "d"},
        {"property": "binary", "before": "e", "after": "f"},
    ]})
}

fn strict_with(detail: Value, example: Value, usage: Option<Value>, body: &str) -> String {
    let mut frontmatter = json!({
        "title": "Resume refused",
        "severity": "error",
        "$schema": {"detail": detail},
        "example": {
            "code": RESUME, "origin": "author", "disposition": "correctable", "at": "2026-11-30T09:34:00Z",
            "location": {"file": "doc.md", "line": 2}, "detail": example,
        },
    });
    if let Some(usage) = usage { frontmatter["detail-usage"] = usage; }
    format!("---\n{}---\n{body}", serde_yaml_ng::to_string(&frontmatter).unwrap())
}

const READS_ALL: &str = "Refused: {{ err.detail.reason }}.\n\n::map err.detail.changed\n- `{{ i.property }}`: {{ i.before }} to {{ i.after }}\n::end-map\n";

fn strict(body: &str) -> String {
    strict_with(resume_detail(), resume_example(), Some(json!({"event": "lifecycle"})), body)
}

fn refusal(text: &str) -> darkmatter::user_events::template::TemplateError {
    PreparedTemplate::parse(RESUME, text).unwrap_err()
}

#[test]
fn strict_templates_account_for_every_declared_leaf() {
    let template = PreparedTemplate::parse(RESUME, &strict(READS_ALL)).unwrap();
    let message = template.render_value(template.example()).unwrap().message;
    let (model, provider, binary) = (message.find("`model`").unwrap(), message.find("`provider`").unwrap(), message.find("`binary`").unwrap());
    assert!(model < provider && provider < binary, "{message}");

    for (body, unread) in [
        ("{{ err.detail.reason }}\n::map err.detail.changed\n{{ i.property }} {{ i.before }}\n::end-map", "changed[].after"),
        ("{{ err.detail.reason }} {{ length(err.detail.changed) }} {{ err.detail.changed[0].property }} {{ err.detail.changed[1].before }}", "changed[].after"),
        ("{{ err.detail.reason }} {{ first(map(err.detail.changed, item => item.property)) }} {{ first(map(err.detail.changed, { before } => before)) }}", "changed[].after"),
        ("{{{ err.detail.reason }}}\n\n```md\n{{ err.detail.reason }}\n```\n::map err.detail.changed\n{{ i.property }} {{ i.before }} {{ i.after }}\n::end-map", "reason"),
    ] {
        let text = strict(body);
        let error = refusal(&text);
        assert_eq!((error.classification.as_str(), reason_of(&error)), ("schema/not-allowed", "unread_detail"), "{body}: {error}");
        assert_eq!(error.problem.as_ref().unwrap().subject.as_deref(), Some(unread), "{body}");
        assert!(error.offset > 0 && error.offset < text.find("\n---\n").unwrap(), "{body}: located in the declaration");
    }

    // Every branch counts: an inactive block and both arms of a ternary.
    let branches = "::block when=\"false\"\n{{ err.detail.reason }}\n::end-block\n{{ true ? '' : err.detail.event }}\n::map err.detail.changed\n{{ false ? i.property : (i.before + i.after) }}\n::end-map";
    PreparedTemplate::parse(RESUME, &strict_with(resume_detail(), resume_example(), None, branches)).unwrap();

    let missing = refusal(&strict_with(resume_detail(), resume_example(), None, READS_ALL));
    assert_eq!((reason_of(&missing), missing.problem.as_ref().unwrap().subject.as_deref()), ("unread_detail", Some("event")));
}

#[test]
fn nested_objects_and_scalar_lists_are_accounted_by_leaf() {
    let detail = json!({
        "$constraints": {"closed": true},
        "reason": "string(required)",
        "options": {"$constraints": {"closed": true}, "property": "string", "action": "string"},
        "names": "string[]",
    });
    let example = json!({"reason": "r", "options": {"property": "p", "action": "a"}, "names": ["x", "y"]});
    let read = |body: &str| PreparedTemplate::parse(RESUME, &strict_with(detail.clone(), example.clone(), None, body));
    read("{{ err.detail.reason }} {{ err.detail.options.property }} {{ err.detail['options'].action }} {{ err.detail.names[1] }}").unwrap();
    read("{{ err.detail.reason }} {{ err.detail.options.property }} {{ err.detail.options.action }}\n::map err.detail.names\n- {{ i }}\n::end-map").unwrap();
    let container = read("{{ err.detail.reason }} {{ err.detail.options }} {{ err.detail.options.property }} {{ err.detail.names }}").unwrap_err();
    assert_eq!((reason_of(&container), container.problem.as_ref().unwrap().subject.as_deref()), ("unread_detail", Some("options.action")));
}

#[test]
fn detail_usage_entries_are_checked_against_reads_declarations_and_producers() {
    let mut detail = resume_detail();
    detail["secret"] = json!("string");
    let mut example = resume_example();
    example["secret"] = json!("s");
    for (usage, code, reason) in [
        (json!({"event": "lifecycle", "reason": "report"}), "schema/not-allowed", "read_usage_entry"),
        (json!({"event": "lifecycle", "bogus": "report"}), "schema/unknown", "unknown_usage_path"),
        (json!({"event": "lifecycle", "changed": "report"}), "schema/unknown", "unknown_usage_path"),
        (json!({"event": "lifecycle", "secret": "report"}), "schema/not-allowed", "unproven_usage_entry"),
    ] {
        let text = strict_with(detail.clone(), example.clone(), Some(usage.clone()), READS_ALL);
        let error = refusal(&text);
        assert_eq!((error.classification.as_str(), reason_of(&error)), (code, reason), "{usage}: {error}");
        assert!(error.offset >= text.find("detail-usage").unwrap(), "{usage}: located at the usage entry");
    }
    let indexed = strict_with(resume_detail(), resume_example(), Some(json!({"event": "report", "changed[0].after": "lifecycle"})),
        "{{ err.detail.reason }}\n::map err.detail.changed\n{{ i.property }} {{ i.before }}\n::end-map");
    let template = PreparedTemplate::parse(RESUME, &indexed).unwrap();
    assert_eq!(template.detail_usage().unwrap().len(), 2);
}

#[test]
fn detail_usage_metadata_matrix_fails_whole_and_keeps_absent_distinct() {
    let parse = |usage: &str| {
        let text = strict(READS_ALL).replacen("detail-usage:\n  event: lifecycle\n", usage, 1);
        assert!(usage.is_empty() || text.contains(usage.trim_end()), "{usage}");
        PreparedTemplate::parse(RESUME, &text)
    };
    let declared = |usage: &str| {
        let text = strict(READS_ALL).replacen("detail-usage:\n  event: lifecycle\n", usage, 1);
        PreparedTemplate::parse_declaration(RESUME, &text)
    };
    assert!(declared("").unwrap().detail_usage().is_none());
    assert!(declared("detail-usage: {}\n").unwrap().detail_usage().unwrap().is_empty());
    for usage in ["", "detail-usage: {}\n"] {
        assert_eq!(reason_of(&parse(usage).unwrap_err()), "unread_detail", "{usage:?}");
    }
    for consumer in ["lifecycle", "report"] {
        parse(&format!("detail-usage:\n  event: {consumer}\n")).unwrap();
    }
    for (usage, code, reason) in [
        ("detail-usage:\n", "schema/invalid-type", "invalid_detail_usage_shape"),
        ("detail-usage: null\n", "schema/invalid-type", "invalid_detail_usage_shape"),
        ("detail-usage: lifecycle\n", "schema/invalid-type", "invalid_detail_usage_shape"),
        ("detail-usage: [event]\n", "schema/invalid-type", "invalid_detail_usage_shape"),
        ("detail-usage:\n  event: null\n", "schema/invalid-type", "invalid_consumer_type"),
        ("detail-usage:\n  event:\n", "schema/invalid-type", "invalid_consumer_type"),
        ("detail-usage:\n  event: 3\n", "schema/invalid-type", "invalid_consumer_type"),
        ("detail-usage:\n  event: {who: lifecycle}\n", "schema/invalid-type", "invalid_consumer_type"),
        ("detail-usage:\n  event: [lifecycle]\n", "schema/invalid-type", "invalid_consumer_type"),
        ("detail-usage:\n  event: ''\n", "schema/invalid-type", "invalid_consumer_type"),
        ("detail-usage:\n  event: handler\n", "schema/unknown", "unknown_consumer"),
        ("detail-usage:\n  event: lifecycle\n  reason: 3\n", "schema/invalid-type", "invalid_consumer_type"),
    ] {
        let error = parse(usage).unwrap_err();
        assert_eq!((error.classification.as_str(), reason_of(&error)), (code, reason), "{usage:?}: {error}");
        assert!(error.offset > 0, "{usage:?}");
    }
    // The single YAML-map loader refuses a non-string or empty key and a
    // duplicate key before any field is read; nothing is stringified.
    for usage in ["detail-usage:\n  1: lifecycle\n  event: lifecycle\n", "detail-usage:\n  event: lifecycle\n  event: report\n", "detail-usage:\n  event: lifecycle\n  : report\n"] {
        let error = parse(usage).unwrap_err();
        assert_eq!(error.classification.as_str(), "schema/malformed", "{usage:?}: {error}");
        assert!(error.offset > 0, "{usage:?}");
    }
    let boundary = strict(&format!("{READS_ALL}\n---\ntitle: not frontmatter\n---\n"));
    let template = PreparedTemplate::parse(RESUME, &boundary).unwrap();
    assert_eq!(template.render_value(template.example()).unwrap().title, "Resume refused");
}

#[test]
fn an_unread_declaration_fails_strictly_and_usage_entries_are_checked() {
    let source = include_str!("../../../user-events/session/runaway/event.md");
    PreparedTemplate::parse("session/runaway", source).unwrap();
    let undeclared_reader = source.replacen("        certain: boolean", "        hint: string -> a declared fact no line reads\n        certain: boolean", 1);
    assert_ne!(undeclared_reader, source, "the edit must add a declaration");
    let error = PreparedTemplate::parse("session/runaway", &undeclared_reader).unwrap_err();
    assert_eq!((error.classification.as_str(), reason_of(&error)), ("schema/not-allowed", "unread_detail"));
    assert_eq!(error.problem.as_ref().unwrap().subject.as_deref(), Some("hint"));
    assert!(error.offset > 0);
    // An editor may hold an incomplete body, so the declaration alone is not accounted.
    PreparedTemplate::parse_declaration("session/runaway", &undeclared_reader).unwrap();
    let justified = undeclared_reader.replacen("detail-usage:\n", "detail-usage:\n    hint: lifecycle\n", 1);
    assert_eq!(reason_of(&PreparedTemplate::parse("session/runaway", &justified).unwrap_err()), "unproven_usage_entry");
    let invalid_usage = source.replacen("detail-usage:\n", "detail-usage:\n    provider: lifecycle\n", 1);
    assert_eq!(reason_of(&PreparedTemplate::parse("session/runaway", &invalid_usage).unwrap_err()), "read_usage_entry");
    let strict = include_str!("../../../user-events/interpolate/undefined-untyped/event.md").replace("{{ err.detail.declared_type }}", "the type");
    assert_eq!(reason_of(&PreparedTemplate::parse("interpolate/undefined-untyped", &strict).unwrap_err()), "unread_detail");
}

#[test]
fn block_conditions_choose_wording_and_refuse_malformed_headers() {
    let body = format!("{READS_ALL}\n::block when=\"err.app == 'claudine'\"\n- Run `claudine context --expressions`.\n::block when=\"err.detail.event\"\nNested {{{{ err.detail.event }}}}.\n::end-block\n::end-block\n::block when=\"err.app == 'md'\"\n- Run `md compose`.\n::end-block\n");
    let template = PreparedTemplate::parse(RESUME, &strict_with(resume_detail(), resume_example(), None, &body)).unwrap();
    let md = template.render_value(template.example()).unwrap().message;
    assert!(md.contains("md compose") && !md.contains("claudine context"), "{md}");
    let mut facts = template.example().clone();
    facts["app"] = json!("claudine");
    let claudine = template.render_value(&facts).unwrap().message;
    assert!(claudine.contains("claudine context") && claudine.contains("Nested start") && !claudine.contains("md compose"), "{claudine}");

    for (directive, code, reason) in [
        ("::block\nx\n::end-block", "directive/invalid-option", "missing_condition"),
        ("::block when=\"true\" other=\"x\"\nx\n::end-block", "directive/invalid-option", "unknown_option"),
        ("::block when=\"true\" when=\"false\"\nx\n::end-block", "directive/invalid-option", "duplicate_option"),
        ("::block when=\"err.detail.reason +\"\nx\n::end-block", "expression/malformed", "invalid_expression"),
        ("::block when=\"read_file('x')\"\nx\n::end-block", "expression/not-allowed", "host_call"),
        ("::block when=\"true\"\nx", "directive/unclosed", "unclosed"),
        ("::end-block", "directive/unopened", "unopened"),
        ("::map err.detail.changed\nx\n::end-block", "directive/unopened", "unopened"),
        ("::file secret.md", "directive/not-allowed", "forbidden_directive"),
        ("::shell echo secret", "directive/not-allowed", "forbidden_directive"),
        ("::filter err.detail.changed\nx\n::end-filter", "directive/not-allowed", "forbidden_directive"),
        ("::disclosure Summary\nx\n::end-disclosure", "directive/not-allowed", "forbidden_directive"),
        ("::frobnicate now", "directive/unknown", "unknown_directive"),
    ] {
        let text = strict(&format!("{READS_ALL}\nBefore.\n\n{directive}\n"));
        let error = refusal(&text);
        assert_eq!((error.classification.as_str(), reason_of(&error)), (code, reason), "{directive}: {error}");
        assert_eq!(error.path, "body");
        let at = text.find("Before.").unwrap();
        assert!(error.offset > at && error.offset < at + 9 + directive.len(), "{directive}: offset {} outside the directive", error.offset);
    }
    let fenced = strict(&format!("{READS_ALL}\n```md\n::block when=\"read_file('x')\"\n::frobnicate {{{{ now() }}}}\n::code {{{{ err.detail.reason }}}}\n```\n"));
    let template = PreparedTemplate::parse(RESUME, &fenced).unwrap();
    let message = template.render_value(template.example()).unwrap().message;
    assert!(message.contains("::frobnicate {{ now() }}") && message.contains("::code {{ err.detail.reason }}"), "{message}");
    let title = strict(READS_ALL).replacen("title: Resume refused", "title: '::code {{ err.location }}'", 1);
    let error = refusal(&title);
    assert_eq!((error.path.as_str(), reason_of(&error)), ("title", "forbidden_directive"));
}

#[test]
fn map_renders_each_item_in_order_and_refuses_other_shapes() {
    let template = PreparedTemplate::parse(RESUME, &strict(READS_ALL)).unwrap();
    let mut facts = template.example().clone();
    for (count, expected) in [(0usize, 0usize), (1, 1), (3, 3)] {
        facts["detail"]["changed"] = Value::Array(resume_example()["changed"].as_array().unwrap()[..count].to_vec());
        let message = template.render_value(&facts).unwrap().message;
        assert_eq!(message.matches(" to ").count(), expected, "{message}");
    }
    let related = strict(&format!("{READS_ALL}\n::map err.related\n- {{{{ i.note }}}} in {{{{ i.file }}}}\n::end-map\n"));
    let template = PreparedTemplate::parse(RESUME, &related).unwrap();
    let mut facts = template.example().clone();
    facts["related"] = json!([{"file": "a.md", "line": 3, "note": "first"}, {"file": "b.md", "note": "second"}]);
    let message = template.render_value(&facts).unwrap().message;
    assert!(message.find("first in a.md").unwrap() < message.find("second in b.md").unwrap(), "{message}");

    for (map, code, reason) in [
        ("::map err.detail.changed\n{{ i.bogus }}\n::end-map", "expression/unknown", "undeclared_member"),
        ("::map err.detail.changed\n::block when=\"true\"\n::map err.related\nx\n::end-map\n::end-block\n::end-map", "directive/not-allowed", "nested_map"),
        ("::map err.detail.changed \"x => x.property\"\nx\n::end-map", "directive/not-allowed", "map_callback"),
        ("::map err.detail.changed as=item\nx\n::end-map", "directive/not-allowed", "map_callback"),
        ("::map err.detail.reason\nx\n::end-map", "directive/invalid-option", "invalid_source"),
        ("::map err.detail.bogus\nx\n::end-map", "directive/invalid-option", "invalid_source"),
        ("::map err.trail\nx\n::end-map", "directive/invalid-option", "invalid_source"),
        ("::map\nx\n::end-map", "directive/invalid-option", "invalid_source"),
        ("::map err.related\n{{ i.line }}\n::end-map", "expression/not-allowed", "coordinate_read"),
        ("::map err.related\n{{ i }}\n::end-map", "expression/not-allowed", "coordinate_read"),
    ] {
        let text = strict(&format!("{READS_ALL}\n{map}\n"));
        let error = refusal(&text);
        assert_eq!((error.classification.as_str(), reason_of(&error)), (code, reason), "{map}: {error}");
        assert!(error.offset > text.rfind(READS_ALL).unwrap() + READS_ALL.len(), "{map}");
    }
}

#[test]
fn excerpt_placements_compile_to_the_plan_and_refuse_other_targets() {
    use darkmatter::user_events::source::ExcerptTarget;
    use darkmatter::user_events::template::PlanBlock;
    let body = format!("{READS_ALL}\nFirst.\n::code {{{{ err.location }}}}\nSecond.\n\n::code {{{{ err.related[1] }}}} context=0\n::code {{{{ err.cause.location }}}}   context=12\nLast.\n");
    let template = PreparedTemplate::parse(RESUME, &strict(&body)).unwrap();
    let message = template.render_value(template.example()).unwrap();
    assert!(!message.message.contains("::code") && message.message.contains("First.") && message.message.contains("Last."), "{}", message.message);
    let shape = message.plan.blocks.iter().map(|block| match block {
        PlanBlock::Prose(_) => None,
        PlanBlock::Excerpt { target, context } => Some((*target, *context)),
    }).collect::<Vec<_>>();
    assert_eq!(shape, [None, Some((ExcerptTarget::Primary, 2)), None, Some((ExcerptTarget::Related(1), 0)), Some((ExcerptTarget::Cause, 12)), None]);

    for directive in [
        "::code {{ err.detail.reason }}", "::code {{ err.related[i] }}", "::code {{ err.related[-1] }}", "::code {{ err.related[0.5] }}",
        "::code {{ err.related }}", "::code {{ err.location.file }}", "::code {{ upper(err.location) }}", "::code ./secret.md",
        "::code", "::code {{ err.location",
    ] {
        let error = refusal(&strict(&format!("{READS_ALL}\n{directive}\n")));
        assert_eq!((error.classification.as_str(), reason_of(&error)), ("directive/invalid-option", "invalid_target"), "{directive}: {error}");
    }
    for (options, reason) in [
        ("context=-1", "invalid_context"), ("context=1.5", "invalid_context"), ("context=99999999999999999999999", "invalid_context"),
        ("context={{ err.detail.reason }}", "invalid_context"), ("context=", "invalid_context"), ("context=\"2\"", "invalid_context"),
        ("context=1 context=2", "duplicate_option"), ("lines=3", "unknown_option"), ("extra", "unknown_option"),
    ] {
        let text = strict(&format!("{READS_ALL}\n::code {{{{ err.location }}}} {options}\n"));
        let error = refusal(&text);
        assert_eq!((error.classification.as_str(), reason_of(&error)), ("directive/invalid-option", reason), "{options}: {error}");
        assert!(error.offset >= text.find(&format!("}}}} {options}")).unwrap() + 3, "{options}: located at the option");
    }
}

#[test]
fn template_value_quotes_captured_text_unevaluated() {
    use darkmatter::user_events::source::{CapturedSite, CapturedSources, EventAnchor};
    let body = format!("{READS_ALL}\nYou wrote `{{{{ template_value(err.location) }}}}`{{{{ template_value(err.location) == '' ? ' (nothing captured)' : '' }}}}.\n");
    let template = PreparedTemplate::parse(RESUME, &strict(&body)).unwrap();
    let source: std::sync::Arc<str> = "---\nmodel: '{{ ctx.cwd }}'\n---\n".into();
    let value = source.find("'{{").unwrap()..source.find("}}'").unwrap() + 3;
    let site = CapturedSite::new(None, source.clone(), EventAnchor::Text { written: "model".into(), span: 4..9 }, 0..source.len(), 4..value.end)
        .unwrap().with_value(value);
    let sources = CapturedSources { primary: Some(std::sync::Arc::new(site)), related: Vec::new() };
    let quoted = template.render_with_sources(template.example(), &sources).unwrap().message;
    assert!(quoted.contains("`'{{ ctx.cwd }}'`") && !quoted.contains("nothing captured"), "{quoted}");
    let empty = template.render_value(template.example()).unwrap().message;
    assert!(empty.contains("You wrote `` (nothing captured)") || empty.contains("(nothing captured)"), "{empty}");
    for (call, code) in [
        ("template_value()", "expression/arguments/missing"),
        ("template_value(err.location, 1)", "expression/arguments/too-many"),
        ("template_value(err.detail.reason)", "expression/arguments/invalid-value"),
        ("template_value('err.location')", "expression/arguments/invalid-value"),
    ] {
        let error = refusal(&strict(&format!("{READS_ALL}\n{{{{ {call} }}}}\n")));
        assert_eq!((error.classification.as_str(), reason_of(&error)), (code, "invalid_arguments"), "{call}: {error}");
    }
}

#[test]
fn coordinates_are_never_read_or_printed() {
    let source = include_str!("../../../user-events/interpolate/undefined-untyped/event.md");
    for expression in [
        "err.location.line", "err.location.column", "err.related[0].line", "err.related[0]['column']", "err.trail[0].line",
        "err.cause.location.line", "err.location", "err.related", "err.related[0]", "err.trail", "err.trail[0]", "err.cause",
        "err.cause.location", "err", "'at ' + err.location", "upper(err.related[0])",
        "first(map(err.related, site => site.line))", "first(map(err.related, site => site))",
    ] {
        let text = format!("{source}\n{{{{ {expression} }}}}");
        let error = PreparedTemplate::parse("interpolate/undefined-untyped", &text).unwrap_err();
        assert_eq!((error.classification.as_str(), reason_of(&error)), ("expression/not-allowed", "coordinate_read"), "{expression}: {error}");
    }
    let allowed = format!("{source}\n{{{{ err.location.file }}}} {{{{ err.location.section }}}} {{{{ err.related[0].note }}}} {{{{ err.related[0].file }}}} {{{{ err.cause ? 'caused' : 'direct' }}}} {{{{ err.location == null ? '' : 'here' }}}} {{{{ length(err.related) }}}} {{{{ first(map(err.related, site => site.note)) }}}}\n::block when=\"err.location\"\nplaced\n::end-block\n");
    let template = PreparedTemplate::parse("interpolate/undefined-untyped", &allowed).unwrap();
    let message = template.render_value(template.example()).unwrap().message;
    assert!(message.contains("doc.md") && message.contains("direct here 0") && message.contains("placed"), "{message}");
}

/// A template for `data/malformed` whose detail declares source coordinates
/// (its own `line`, those of `data_location`, and, when `blocks` is set, of
/// each excluded block, mark, and span) beside a CSV column ordinal, a byte
/// offset, a line count, and a line of text.
fn positioned(blocks: bool, title: &str, body: &str) -> String {
    let mut detail = json!({
        "$constraints": {"closed": true},
        "reason": "string(required)",
        "file": "string(required)",
        "line": "number",
        "line_count": "number",
        "native_line": "string",
        "columns": "{ column: number(required), name: string(required) }[]",
        "data_location": {
            "$constraints": {"closed": true},
            "file": "string(required)", "pointer": "string", "line": "number", "column": "number", "byte_offset": "number",
        },
    });
    let mut example = json!({
        "reason": "syntax", "file": "rows.csv", "line": 7, "line_count": 12, "native_line": "a,b", "columns": [{"column": 3, "name": "age"}],
        "data_location": {"file": "rows.csv", "pointer": "/1", "line": 7, "column": 9, "byte_offset": 42},
    });
    if blocks {
        detail["blocks"] = json!("{ line: number(required), authored_column: number, condition: string(required) }[]");
        example["blocks"] = json!([{"line": 7, "authored_column": 1, "condition": "draft"}]);
        detail["marks"] = json!("{ line: number(required), note: string }[]");
        example["marks"] = json!([{"line": 7, "note": "here"}]);
        detail["spans"] = json!("{ start_line: number, end_line: number, line_number: number }[]");
        example["spans"] = json!([{"start_line": 7, "end_line": 7, "line_number": 7}]);
    }
    let frontmatter = json!({
        "title": title,
        "severity": "error",
        "detail-usage": {"line": "report", "data_location.line": "report", "data_location.column": "report"},
        "$schema": {"detail": detail},
        "example": {
            "code": "data/malformed", "origin": "author", "disposition": "correctable", "at": "2026-11-30T09:34:00Z",
            "location": {"file": "doc.md", "line": 2}, "detail": example,
        },
    });
    format!("---\n{}---\n{body}", serde_yaml_ng::to_string(&frontmatter).unwrap())
}

const POSITION_FACTS: &str = "{{ err.detail.reason }} in `{{ err.detail.file }}`, `{{ err.detail.data_location.file }}` at {{ err.detail.data_location.pointer }}, offset {{ err.detail.data_location.byte_offset }}, {{ err.detail.line_count }} lines, first `{{ err.detail.native_line }}`.\n\n::map err.detail.columns\n- column {{ i.column }} (`{{ i.name }}`)\n::end-map\n";

#[test]
fn detail_source_positions_are_never_read_or_printed() {
    for (body, subject) in [
        ("{{ err.detail.line }}", "err.detail.line"),
        ("{{ err.detail.data_location.line }}", "err.detail.data_location.line"),
        ("{{ err.detail.data_location.column }}", "err.detail.data_location.column"),
        ("{{ err.detail['data_location']['line'] }}", "err.detail.data_location.line"),
        ("{{ err.detail.blocks[0].line }}", "err.detail.blocks[].line"),
        ("::map err.detail.blocks\n- `{{ i.condition }}` at line {{ i.line }}\n::end-map", "err.detail.blocks[].line"),
        ("{{ first(map(err.detail.blocks, block => block.line)) }}", "err.detail.blocks[].line"),
        ("{{ err.detail.blocks[0].authored_column }}", "err.detail.blocks[].authored_column"),
        ("::map err.detail.marks\n- {{ i.note }} at {{ i.line }}\n::end-map", "err.detail.marks[].line"),
        ("{{ err.detail.spans[0].start_line }}", "err.detail.spans[].start_line"),
        ("{{ err.detail.spans[0].end_line }}", "err.detail.spans[].end_line"),
        ("::map err.detail.spans\n{{ i.line_number }}\n::end-map", "err.detail.spans[].line_number"),
        ("{{ err.detail.marks }}", "err.detail.marks"),
        ("{{ first(map(err.detail.blocks, { line } => line)) }}", "err.detail.blocks[].line"),
        ("{{ err.detail.data_location }}", "err.detail.data_location"),
        ("{{ 'at ' + err.detail.blocks[0] }}", "err.detail.blocks[]"),
        ("::map err.detail.blocks\n{{ i }}\n::end-map", "err.detail.blocks[]"),
        ("{{ err.detail }}", "err.detail"),
        ("::block when=\"false\"\n{{ err.detail.data_location.line }}\n::end-block", "err.detail.data_location.line"),
        ("::block when=\"false\"\n::map err.detail.blocks\n{{ i.line }}\n::end-map\n::end-block", "err.detail.blocks[].line"),
        ("{{ false ? err.detail.line : '' }}", "err.detail.line"),
        ("::block when=\"is_number(err.detail.data_location.line)\"\nlocated\n::end-block", "err.detail.data_location.line"),
    ] {
        let text = positioned(true, "Malformed", &format!("{POSITION_FACTS}\n{body}\n"));
        let error = PreparedTemplate::parse("data/malformed", &text).unwrap_err();
        assert_eq!((error.classification.as_str(), reason_of(&error)), ("expression/not-allowed", "coordinate_read"), "{body}: {error}");
        assert_eq!(error.problem.as_ref().unwrap().subject.as_deref(), Some(subject), "{body}");
        assert!(error.path == "body" && error.offset > text.rfind(POSITION_FACTS).unwrap() + POSITION_FACTS.len(), "{body}: {error}");
    }
    let title = positioned(true, "Malformed at {{ err.detail.data_location.line }}", POSITION_FACTS);
    let error = PreparedTemplate::parse("data/malformed", &title).unwrap_err();
    assert_eq!((error.path.as_str(), reason_of(&error)), ("title", "coordinate_read"), "{error}");
}

/// A CSV column ordinal, a byte offset, and a count of output lines are
/// quantities, not places to jump to, whatever their field names.
#[test]
fn quantities_named_like_coordinates_stay_readable() {
    let template = PreparedTemplate::parse("data/malformed", &positioned(false, "Malformed", POSITION_FACTS)).unwrap();
    let message = template.render_value(template.example()).unwrap().message;
    assert!(message.contains("column 3 (`age`)") && message.contains("offset 42") && message.contains("at /1"), "{message}");
    assert!(message.contains("12 lines, first `a,b`"), "a line count and a line of text are facts: {message}");
    assert!(!message.contains('7') && !message.contains('9'), "the declared position's line and column are not printed: {message}");
    let members = template.completion_members("", 0, "err.detail.data_location");
    assert!(members.contains(&"byte_offset".to_string()) && !members.iter().any(|name| name == "line" || name == "column"), "{members:?}");
    assert!(!template.completion_members("", 0, "err.detail").contains(&"line".to_string()));
    assert!(template.completion_members("", 0, "err.detail.columns[0]").contains(&"column".to_string()));

    let runaway = PreparedTemplate::parse("session/runaway", include_str!("../../../user-events/session/runaway/event.md")).unwrap();
    let mut facts = runaway.example().clone();
    facts["code"] = json!("session/runaway/too-much-output");
    facts["kind"] = json!("too-much-output");
    facts["detail"] = json!({"reason": facts["detail"]["reason"], "provider": "codex", "lines": 4217, "bytes": 90000});
    assert!(runaway.render_value(&facts).unwrap().message.contains("4217"), "a line count is printed");
}

#[test]
fn cause_detail_reads_need_an_exact_code_guard() {
    let source = include_str!("../../../user-events/interpolate/undefined-untyped/event.md");
    let _cause = include_str!("../../../user-events/internal/bug/event.md");
    let mut data = title_facts_only(serde_yaml_ng::from_str(source.split("---").nth(1).unwrap()).unwrap());
    data["example"]["cause"] = json!({"code":"internal/bug","origin":"internal","disposition":"unrecoverable","at":"2026-11-30T09:34:00Z","detail":{"invariant":"missing_classification"}});
    let with = |body: &str| PreparedTemplate::parse("interpolate/undefined-untyped", &format!("---\n{}---\n{body}", serde_yaml_ng::to_string(&data).unwrap()));
    let guarded = with("{{ err.cause.code == 'internal/bug' ? err.cause.detail.invariant : '' }}\n::block when=\"('internal/bug' == err.cause.code)\"\nBlock: {{ err.cause.detail.invariant }}\n::end-block").unwrap();
    let message = guarded.render_value(guarded.example()).unwrap().message;
    assert!(message.matches("missing_classification").count() == 2 && message.contains("Block: missing_classification"), "{message}");
    with("{{ err.cause.code }} {{ err.cause.severity }} {{ err.cause.detail ? 'detail' : '' }}").unwrap();
    for body in [
        "{{ err.cause.detail.invariant }}",
        "{{ err.cause.code == 'internal/bug' ? '' : err.cause.detail.invariant }}",
        "{{ err.cause.code != 'internal/bug' ? err.cause.detail.invariant : '' }}",
        "{{ err.cause.code == 'internal/bug' ? err.cause.detail.bogus : '' }}",
        "{{ err.cause.code == 'not/a-code' ? err.cause.detail.invariant : '' }}",
        "::block when=\"err.cause.type == 'internal'\"\n{{ err.cause.detail.invariant }}\n::end-block",
    ] {
        let error = with(body).unwrap_err();
        assert_eq!((error.classification.as_str(), reason_of(&error)), ("expression/unknown", "undeclared_member"), "{body}: {error}");
    }
}

/// A proven cause's detail is judged by the cause template's declaration.
#[test]
fn a_proven_cause_detail_coordinate_is_never_read() {
    let source = include_str!("../../../user-events/interpolate/undefined-untyped/event.md");
    let cause: Value = serde_yaml_ng::from_str(include_str!("../../../user-events/data/invalid-type/event.md").split("---").nth(1).unwrap()).unwrap();
    let mut data = title_facts_only(serde_yaml_ng::from_str(source.split("---").nth(1).unwrap()).unwrap());
    let mut example = cause["example"].clone();
    example["detail"]["data_location"] = json!({"file": "rows.yaml", "pointer": "/1", "line": 7});
    for key in ["location", "related", "trail"] { example.as_object_mut().unwrap().remove(key); }
    data["example"]["cause"] = example;
    let with = |body: &str| PreparedTemplate::parse("interpolate/undefined-untyped", &format!("---\n{}---\n{body}", serde_yaml_ng::to_string(&data).unwrap()));
    let guarded = with("::block when=\"err.cause.code == 'data/invalid-type'\"\nIn `{{ err.cause.detail.data_location.file }}` at {{ err.cause.detail.data_location.pointer }}.\n::end-block").unwrap();
    let message = guarded.render_value(guarded.example()).unwrap().message;
    assert!(message.contains("In `rows.yaml` at /1.") && !message.contains('7'), "{message}");
    for (body, subject) in [
        ("{{ err.cause.code == 'data/invalid-type' ? err.cause.detail.data_location.line : '' }}", "err.cause.detail.data_location.line"),
        ("::block when=\"err.cause.code == 'data/invalid-type'\"\n{{ err.cause.detail.data_location.column }}\n::end-block", "err.cause.detail.data_location.column"),
        ("{{ err.cause.code == 'data/invalid-type' ? err.cause.detail.data_location : '' }}", "err.cause.detail.data_location"),
    ] {
        let error = with(body).unwrap_err();
        assert_eq!((error.classification.as_str(), reason_of(&error)), ("expression/not-allowed", "coordinate_read"), "{body}: {error}");
        assert_eq!(error.problem.as_ref().unwrap().subject.as_deref(), Some(subject), "{body}");
    }
}

#[test]
fn pure_built_ins_evaluate_and_bind_like_ordinary_calls() {
    let source = include_str!("../../../user-events/interpolate/undefined-untyped/event.md");
    let text = format!("{source}\n{{{{ upper(err.detail.name) }}}} {{{{ UPPER('x') }}}} {{{{ isdate('2026-01-01') }}}} {{{{ first(map(['a', 'b'], letter => upper(letter))) }}}} {{{{ and(true, length(err.related) == 0) }}}}");
    let template = PreparedTemplate::parse("interpolate/undefined-untyped", &text).unwrap();
    assert!(template.render_value(template.example()).unwrap().message.contains("NMAE X true A true"));
    for (call, code) in [
        ("upper()", "expression/arguments/missing"),
        ("upper('a', 'b')", "expression/arguments/too-many"),
        ("false ? upper() : ''", "expression/arguments/missing"),
        ("first(map(['a'], letter => load_data(letter)))", "expression/not-allowed"),
        ("first(map(['a'], letter => frobnicate(letter)))", "expression/not-allowed"),
    ] {
        let error = PreparedTemplate::parse("interpolate/undefined-untyped", &format!("{source}\n{{{{ {call} }}}}")).unwrap_err();
        assert_eq!(error.classification.as_str(), code, "{call}: {error}");
    }
    let failing = format!("{source}\n{{{{ upper(err.detail.suggestion == 'name' ? ['list'] : 'text') }}}}");
    let template = PreparedTemplate::parse("interpolate/undefined-untyped", &failing).unwrap();
    let error = template.render_value(template.example()).unwrap_err();
    assert!(error.classification.as_str().starts_with("expression/arguments/"), "{error}");
}

#[cfg(feature = "effects-instrumentation")]
#[test]
fn pure_builtin_dispatch_refuses_test_and_effectful_functions_before_their_handlers() {
    use std::sync::Arc;
    use darkmatter::markdown::compose::expression::call_binding::FunctionRegistration;
    use darkmatter::markdown::compose::expression::{EvaluationLookup, FunctionDispatch, evaluate, function_test_hooks, parse};
    struct Lookup(FunctionDispatch);
    impl EvaluationLookup for Lookup {
        fn get(&self, _: &str) -> Option<Value> { None }
        fn function_dispatch(&self) -> FunctionDispatch { self.0 }
    }
    let registration = FunctionRegistration::builder("pure_dispatch_probe", "function(parameters(x: number); returns(number))").build().unwrap();
    let _guard = function_test_hooks::register(registration, Arc::new(|call| Ok(json!(call.args().number(0).unwrap() * 2.0))));
    function_test_hooks::reset_handler_entries();
    let standard = Lookup(FunctionDispatch::Standard);
    let pure = Lookup(FunctionDispatch::PureBuiltins);
    assert_eq!(evaluate(&parse("pure_dispatch_probe(2)").unwrap(), &standard).unwrap(), json!(4.0));
    assert_eq!(function_test_hooks::handler_entries("pure_dispatch_probe"), 1);
    for expression in ["pure_dispatch_probe(2)", "first(map([1], n => pure_dispatch_probe(n)))", "load_data('x.yaml')", "date()", "join('a', 'b')"] {
        let error = evaluate(&parse(expression).unwrap(), &pure).unwrap_err();
        assert!(error.to_string().contains("only pure built-in functions"), "{expression}: {error}");
    }
    assert_eq!(function_test_hooks::handler_entries("pure_dispatch_probe"), 1, "a refused call never enters its handler");
    assert_eq!(evaluate(&parse("upper('a')").unwrap(), &pure).unwrap(), json!("A"));
    assert_eq!(evaluate(&parse("first(filter([1, 2], n => n > 1))").unwrap(), &pure).unwrap().as_f64(), Some(2.0));
}


#[test]
fn completion_queries_offer_only_admitted_names() {
    let functions = darkmatter::user_events::template::admitted_functions();
    assert!(functions.contains(&"upper") && functions.contains(&"template_value"), "{functions:?}");
    assert!(!functions.iter().any(|name| matches!(*name, "load_data" | "file_exists" | "find_files")), "{functions:?}");
    let source = include_str!("../../../user-events/lifecycle/not-allowed/resume/event.md");
    let prepared = darkmatter::user_events::template::PreparedTemplate::parse_declaration("lifecycle/not-allowed/resume", source).unwrap();
    let inside = source.find("::block when=\"i.before").unwrap();
    assert_eq!(prepared.completion_roots(source, inside), ["err", "i"]);
    assert_eq!(prepared.completion_roots(source, source.len()), ["err"]);
    assert_eq!(prepared.completion_members(source, inside, "i"), ["property", "before", "after"]);
    assert!(prepared.completion_members(source, source.len(), "i").is_empty());
    assert!(prepared.completion_members(source, inside, "err.detail.changed").is_empty(), "a list has no members");
    let location = prepared.completion_members(source, source.len(), "err.location");
    assert!(location.contains(&"file".to_string()) && !location.iter().any(|name| name == "line" || name == "column"), "{location:?}");
    assert!(prepared.detail_leaves().contains(&"changed[].property".to_string()));
}

