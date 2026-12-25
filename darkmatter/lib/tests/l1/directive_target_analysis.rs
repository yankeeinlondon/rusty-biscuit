use simplified_schema::triggers::TriggerOrigin;
use darkmatter::markdown::Markdown;
use darkmatter::markdown::compose::conditions::evaluate_condition_against;
use darkmatter::markdown::compose::directive_targets::{
    DirectiveTargetAnalysis, TargetNullability, analyze_directive_targets,
    classify_target_nullability,
};
use darkmatter::markdown::compose::directives_api::DirectiveKind;
use darkmatter::markdown::compose::expression::parse;
use darkmatter::markdown::schemas::{DarkmatterSchemas, EffectiveSchema};
use simplified_schema::{SchemaOrigin, SchemaRoot, parse_yaml_schema};
use serde_json::{Value, json};

fn document_with_schema(properties: &str, values: &str) -> (Markdown, EffectiveSchema, Value) {
    let source = format!("---\n$schema:\n{properties}{values}---\nbody\n");
    let markdown = Markdown::from(source.as_str());
    let effective = DarkmatterSchemas::new(crate::request_support::cwd_context())
        .effective_for(&markdown)
        .expect("schema resolves")
        .expect("effective schema");
    let frontmatter = Value::Object(
        markdown
            .frontmatter()
            .as_map()
            .iter()
            .filter(|(key, _)| key.as_str() != "$schema")
            .map(|(key, value)| (key.clone(), value.clone()))
            .collect(),
    );
    (markdown, effective, frontmatter)
}

fn assert_nullable(actual: TargetNullability, expected_root: &str) {
    match actual {
        TargetNullability::Nullable { root } => assert_eq!(root.as_str(), expected_root),
        other => panic!("expected nullable `{expected_root}`, got {other:?}"),
    }
}

/// A bare reserved namespace is never a document target, even when the schema
/// declares (or the frontmatter holds) a property of the same name; that
/// property stays reachable as `fm.<name>`. `doc` and `current_env` are not
/// reserved, so each bare name is the schema property.
#[test]
fn a_reserved_namespace_root_is_never_a_document_target() {
    let roots = ["fm", "ctx", "env", "current"];
    let properties: String = roots.iter().map(|root| format!("  {root}: file\n")).collect();
    let (_, effective, unset) = document_with_schema(&properties, "");

    for root in roots {
        assert_eq!(
            classify_target_nullability(&parse(root).unwrap(), Some(&effective), &unset),
            TargetNullability::Unknown,
            "bare `{root}` is a namespace, not the schema property",
        );
        assert_nullable(
            classify_target_nullability(
                &parse(&format!("fm.{root}")).unwrap(),
                Some(&effective),
                &unset,
            ),
            root,
        );
    }
    assert_eq!(
        classify_target_nullability(&parse("null").unwrap(), Some(&effective), &unset),
        TargetNullability::Unknown,
    );

    for ordinary in ["doc", "current_env"] {
        let (_, effective, unset) = document_with_schema(&format!("  {ordinary}: file\n"), "");
        assert_nullable(
            classify_target_nullability(&parse(ordinary).unwrap(), Some(&effective), &unset),
            ordinary,
        );
    }
}

#[test]
fn classifies_schema_frontmatter_and_context_nullability_without_guessing() {
    let (_, effective, missing) = document_with_schema(
        "  optional: file\n  defaulted: \"string(default('a'))\"\n  required: 'file(required)'\n  native: string\n  quoted: string\n",
        "",
    );

    assert_nullable(
        classify_target_nullability(&parse("optional").unwrap(), Some(&effective), &missing),
        "optional",
    );
    // Composition fills a missing or `null` value with its default, so a
    // defaulted optional property is never null when the target is read.
    assert_eq!(
        classify_target_nullability(&parse("fm.defaulted").unwrap(), Some(&effective), &missing),
        TargetNullability::NonNullable,
    );
    assert_eq!(
        classify_target_nullability(&parse("required").unwrap(), Some(&effective), &missing),
        TargetNullability::NonNullable,
    );

    let (_, _, explicit_null) = document_with_schema("  optional: file\n", "optional: null\n");
    assert_nullable(
        classify_target_nullability(
            &parse("optional").unwrap(),
            Some(&effective),
            &explicit_null,
        ),
        "optional",
    );

    let (_, _, concrete) = document_with_schema(
        "  optional: file\n  native: string\n  quoted: string\n",
        "optional: ./log.md\nnative: 7\nquoted: \"7\"\n",
    );
    for path in ["optional", "native", "quoted"] {
        assert_eq!(
            classify_target_nullability(&parse(path).unwrap(), Some(&effective), &concrete),
            TargetNullability::NonNullable,
            "concrete scalar `{path}` must suppress nullability",
        );
    }

    assert_eq!(
        classify_target_nullability(&parse("ctx.today").unwrap(), None, &json!({})),
        TargetNullability::NonNullable,
    );
    assert_nullable(
        classify_target_nullability(&parse("ctx.cwd").unwrap(), None, &json!({})),
        "ctx.cwd",
    );
    assert_eq!(
        classify_target_nullability(&parse("ctx.not_cataloged").unwrap(), None, &json!({})),
        TargetNullability::Unknown,
    );

    let mut referenced = effective.clone();
    referenced.origins.insert(
        "optional".into(),
        SchemaOrigin::referenced_file("schema.yaml"),
    );
    assert_nullable(
        classify_target_nullability(&parse("optional").unwrap(), Some(&referenced), &missing),
        "optional",
    );

    // A property only a baseline or trigger layer declares is not in the
    // authored projection, so it has no static nullability.
    for origin in [SchemaOrigin::baseline(), SchemaOrigin::trigger("trigger.yaml")] {
        let mut layered = effective.clone();
        layered.origins.insert("layered".into(), origin);
        assert_eq!(
            classify_target_nullability(&parse("layered").unwrap(), Some(&layered), &missing),
            TargetNullability::Unknown,
        );
    }

    // Without a SimplifiedSchema the merged JSON Schema still declares the
    // optional property, so the raw layer projects its nullability.
    let mut raw_json = effective.clone();
    raw_json.simplified = None;
    assert_nullable(
        classify_target_nullability(&parse("optional").unwrap(), Some(&raw_json), &missing),
        "optional",
    );

    for expression in ["nested.value", "fm.nested.value", "optional || 'fallback'"] {
        assert_eq!(
            classify_target_nullability(&parse(expression).unwrap(), Some(&effective), &missing),
            TargetNullability::Unknown,
            "unsupported expression `{expression}` must remain unknown",
        );
    }
    assert_eq!(
        classify_target_nullability(&parse("optional").unwrap(), None, &missing),
        TargetNullability::Unknown,
    );

    let union_yaml: serde_yaml_ng::Value =
        serde_yaml_ng::from_str("- optional: file\n- optional: file(required)\n").unwrap();
    let union = parse_yaml_schema(&union_yaml).unwrap();
    assert!(matches!(union, SchemaRoot::Union(_)));
    // The arms fold to `file | null`: optional in one arm, so nullable.
    let mut root_union = effective.clone();
    root_union.simplified = Some(union);
    root_union.origins.clear();
    assert_nullable(
        classify_target_nullability(&parse("optional").unwrap(), Some(&root_union), &missing),
        "optional",
    );

    // Root-union arms that agree on a property declare it, as they do for
    // every other reader of the shared type scope.
    let agreeing_yaml: serde_yaml_ng::Value =
        serde_yaml_ng::from_str("- optional: file\n  a: string\n- optional: file\n  b: string\n").unwrap();
    root_union.simplified = Some(parse_yaml_schema(&agreeing_yaml).unwrap());
    assert_nullable(
        classify_target_nullability(&parse("optional").unwrap(), Some(&root_union), &missing),
        "optional",
    );
}

/// The one target of `source`.
fn only_target(source: &str, frontmatter: &Value) -> DirectiveTargetAnalysis {
    let (_, effective, _) = document_with_schema("  x: file\n  a: file\n  b: file\n", "");
    let mut analyses = analyze_directive_targets(source, Some(&effective), frontmatter).unwrap();
    assert_eq!(analyses.len(), 1, "{source}");
    analyses.remove(0)
}

/// Every narrowing form the target analysis supported before it read the
/// shared type scope still proves its paths, aliased predicate names and the
/// other scope guards now do too, and the evaluator agrees that each guard
/// can hold.
#[test]
fn block_guards_narrow_targets_through_the_shared_type_scope() {
    let temp = tempfile::tempdir().unwrap();
    std::fs::write(temp.path().join("present.md"), "present").unwrap();

    let cases = [
        ("file_exists(x)", json!({"x": "present.md"}), true, &["x"][..]),
        ("x", json!({"x": "value"}), true, &["x"][..]),
        ("!!x", json!({"x": "value"}), true, &["x"][..]),
        ("(x)", json!({"x": "value"}), true, &["x"][..]),
        ("x != null", json!({"x": "value"}), true, &["x"][..]),
        ("x != null", json!({"x": null}), false, &["x"][..]),
        ("null != x", json!({"x": "value"}), true, &["x"][..]),
        ("x == ''", json!({"x": ""}), true, &["x"][..]),
        ("!(x == null)", json!({"x": "value"}), true, &["x"][..]),
        ("a && b", json!({"a": true, "b": true}), true, &["a", "b"][..]),
        ("and(a, b)", json!({"a": true, "b": true}), true, &["a", "b"][..]),
        // Aliases and case resolve through the function registry.
        ("fileExists(x)", json!({"x": "present.md"}), true, &["x"][..]),
        ("FILE_EXISTS(x)", json!({"x": "present.md"}), true, &["x"][..]),
        ("isString(x)", json!({"x": "value"}), true, &["x"][..]),
        ("!isNull(x)", json!({"x": "value"}), true, &["x"][..]),
        ("!is_empty(x)", json!({"x": "value"}), true, &["x"][..]),
        ("x == 'value'", json!({"x": "value"}), true, &["x"][..]),
        ("x ? a : b", json!({"x": true, "a": true}), true, &[][..]),
        // Nothing is proven by a disjunction, a negation, or a function result.
        ("a || b", json!({"a": true, "b": false}), true, &[][..]),
        ("!x", json!({"x": false}), true, &[][..]),
        ("is_null(x)", json!({"x": null}), true, &[][..]),
        // `null != ''` and `null == null`, so neither admits only present values.
        ("x != ''", json!({"x": null}), true, &[][..]),
        ("'' != x", json!({"x": null}), true, &[][..]),
        ("x == null", json!({"x": null}), true, &[][..]),
        ("length(x) > 0", json!({"x": [1]}), true, &[][..]),
    ];

    for (condition, values, expected_result, expected_paths) in cases {
        assert_eq!(
            evaluate_condition_against(condition, &values, &biscuit_file::FileResolutionContext::new(temp.path())).unwrap(),
            expected_result,
            "evaluator result for `{condition}`",
        );
        let source = format!("::block when=\"{condition}\"\n::file {{{{x}}}}\n::end-block\n");
        let target = only_target(&source, &json!({}));
        let actual: Vec<_> = target.narrowed_paths.iter().map(|path| path.as_str()).collect();
        assert_eq!(actual, expected_paths, "narrowed paths for `{condition}`");
        assert_eq!(target.is_narrowed(), expected_paths.contains(&"x"), "`{condition}` narrows `x`");
    }
}

/// A guard narrows only its own region and its own paths: an unrelated path
/// is not narrowed, a sibling member proves nothing about its parent, and a
/// negated guard (the false side) proves nothing for its subject.
#[test]
fn block_guards_narrow_only_their_region_and_their_paths() {
    let unrelated = only_target("::block when=\"a\"\n::file {{x}}\n::end-block\n", &json!({}));
    assert!(!unrelated.is_narrowed());
    assert_eq!(unrelated.narrowed_paths.len(), 1);

    let member = only_target("::block when=\"x.path\"\n::file {{x}}\n::end-block\n", &json!({}));
    assert!(!member.is_narrowed());
    assert_eq!(member.narrowed_paths[0].as_str(), "x.path");

    let negated = only_target("::block when=\"!file_exists(x)\"\n::file {{x}}\n::end-block\n", &json!({}));
    assert!(!negated.is_narrowed());

    let after = only_target("::block when=\"x\"\ninside\n::end-block\n::file {{x}}\n", &json!({}));
    assert!(!after.is_narrowed());

    let fm = only_target("::block when=\"x\"\n::file {{fm.x}}\n::end-block\n", &json!({}));
    assert!(fm.is_narrowed(), "bare and `fm.` paths share one document binding");
}

#[test]
fn integrates_whole_targets_with_direct_and_nested_guard_narrowing() {
    let (_, effective, frontmatter) = document_with_schema(
        "  log: file\n  outer: file\n  required: 'file(required)'\n  bound: file\n",
        "bound: real.md\n",
    );
    let source = "::file {{log}}\n\n::block when=\"file_exists(log)\"\n::code {{log}}\n::end-block\n\n::block when=\"file_exists(outer)\"\n::block when=\"true\"\n::url {{outer}}\n::end-block\n::end-block\n\n::file {{required}}\n::file {{bound}}\n::file \"{{log}}/mixed.md\"\n::file '{{log}}/single.md'\n::file {{ log }}/unquoted.md\n::file {{log || 'fallback.md'}}\n";

    // The mixed path templates, in either quote or unquoted, are left out:
    // none is a whole value.
    let analyses = analyze_directive_targets(source, Some(&effective), &frontmatter).unwrap();
    assert_eq!(analyses.len(), 6);

    let unguarded = &analyses[0];
    assert_eq!(unguarded.kind, DirectiveKind::File);
    assert_eq!(&source[unguarded.expression_span.clone()], "{{log}}");
    assert_eq!(unguarded.root.as_ref().unwrap().as_str(), "log");
    assert_nullable(unguarded.nullability.clone(), "log");
    assert!(!unguarded.is_narrowed());

    let direct = &analyses[1];
    assert_eq!(direct.kind, DirectiveKind::Code);
    assert!(direct.is_narrowed());
    assert_eq!(direct.narrowed_paths[0].as_str(), "log");

    let nested = &analyses[2];
    assert_eq!(nested.kind, DirectiveKind::Url);
    assert!(nested.is_narrowed());
    assert_eq!(nested.narrowed_paths[0].as_str(), "outer");

    assert_eq!(analyses[3].nullability, TargetNullability::NonNullable);
    assert_eq!(analyses[4].nullability, TargetNullability::NonNullable);
    assert_eq!(analyses[5].nullability, TargetNullability::Unknown);
    assert!(analyses[5].root.is_none());
}

#[test]
fn passive_analysis_does_not_execute_or_mutate_inputs() {
    let (_, effective, frontmatter) = document_with_schema(
        "  remote: file\n  command: string\n",
        "remote: https://example.invalid/never-fetch.md\ncommand: 'touch should-not-exist'\n",
    );
    // The guard names an unreachable URL: narrowing it must not fetch it.
    let source = "::file {{remote}}\n::code {{command}}\n::block when=\"file_exists(remote)\"\n::url {{remote}}\n::end-block\n";
    let original_source = source.to_string();
    let original_frontmatter = frontmatter.clone();
    #[cfg(feature = "effects-instrumentation")]
    let before_effects = (
        darkmatter::effects::engine_build_count(),
        darkmatter::effects::network_attempt_count(),
    );

    let analyses = analyze_directive_targets(source, Some(&effective), &frontmatter).unwrap();

    assert_eq!(analyses.len(), 3);
    assert!(analyses[2].is_narrowed());
    assert_eq!(source, original_source);
    assert_eq!(frontmatter, original_frontmatter);
    #[cfg(feature = "effects-instrumentation")]
    assert_eq!(
        (
            darkmatter::effects::engine_build_count(),
            darkmatter::effects::network_attempt_count(),
        ),
        before_effects,
    );
    assert!(!std::path::Path::new("should-not-exist").exists());
}
