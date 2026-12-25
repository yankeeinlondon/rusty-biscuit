use std::collections::BTreeSet;

use darkmatter::markdown::{
    Markdown,
    schemas::{DarkmatterSchemas, darkmatter_base_json_schema, darkmatter_base_schema, resolve::resolve_yaml_schema},
};
use simplified_schema::{PropertyDef, SchemaShape, TypeExpr, parse_yaml_schema, to_json_schema};
use biscuit_test_harness::manifest_dir;
use serde_yaml_ng::Value as YamlValue;

fn base_api() -> DarkmatterSchemas {
    DarkmatterSchemas::new(crate::request_support::cwd_context())
        .with_baseline(darkmatter_base_schema())
        .expect("base schema must be baseline-compatible")
}

/// A fixture with Claudine's registration (its trigger, library, and
/// namespace files and its lifecycle artifact, without the sequence trigger
/// and types) installed as the `claudine` bundle, the way Claudine's setup
/// publishes it, and its `register` reference. The fixture's work folder and
/// home are empty, so the registered host is the only trigger source.
fn claudine_fixture() -> (crate::host_fixtures::Fixture, String) {
    use crate::host_fixtures::{Bundle, Fixture, MANIFEST_NAME};
    let files = [
        ("action.yaml", include_str!("../../../../claudine/registration/action.yaml")),
        ("composition.yaml", include_str!("../../../../claudine/registration/composition.yaml")),
        ("document.yaml", include_str!("../../../../claudine/registration/document.yaml")),
        ("inline-composition.yaml", include_str!("../../../../claudine/registration/inline-composition.yaml")),
        ("lifecycle-events.yaml", include_str!("../../../../claudine/registration/lifecycle-events.yaml")),
        ("linking.yaml", include_str!("../../../../claudine/registration/linking.yaml")),
        ("shared.yaml", include_str!("../../../../claudine/registration/shared.yaml")),
        ("content-policy.yaml", include_str!("../../../../claudine/registration/content-policy.yaml")),
        ("group.yaml", include_str!("../../../../claudine/registration/group.yaml")),
        ("loop.yaml", include_str!("../../../../claudine/registration/loop.yaml")),
        ("current.yaml", include_str!("../../../../claudine/registration/current.yaml")),
        ("seq.yaml", include_str!("../../../../claudine/registration/seq.yaml")),
    ];
    let mut bundle = Bundle {
        format_version: 3,
        host: "claudine".to_string(),
        version: "0.0.1".to_string(),
        files: Vec::new(),
        lifecycle: "schemas/globals.lifecycle.json".to_string(),
        members: Default::default(),
    };
    for (name, text) in files {
        bundle = bundle.with_file(&format!("schemas/{name}"), text);
    }
    bundle = bundle
        .with_member("schemas/globals.lifecycle.json", include_str!("../../../../claudine/lib/generated/globals.lifecycle.json"));
    let fixture = Fixture::new();
    fixture.install_bundle("claudine", &bundle);
    (fixture, format!("../claudine/{MANIFEST_NAME}"))
}

/// The Darkmatter baseline with trigger discovery and [`claudine_fixture`]'s
/// bundle as the registered `claudine` host; the fixture lives as long as
/// the returned guard.
fn claudine_api() -> (crate::host_fixtures::Fixture, DarkmatterSchemas) {
    let (fixture, reference) = claudine_fixture();
    let hosts = fixture.hosts(&[&reference]);
    assert!(hosts.claims().len() == 1, "Claudine's registration loads: {:?}", hosts.claims());
    let api = DarkmatterSchemas::new(fixture.context())
        .with_baseline(darkmatter_base_schema())
        .expect("base schema must be baseline-compatible")
        .with_registered_hosts(hosts)
        .with_trigger_discovery()
        .expect("an empty folder has no disk triggers");
    (fixture, api)
}

thread_local! {
    /// One base schema per test thread, so a table of cases builds and
    /// compiles the baseline once.
    static BASE_API: DarkmatterSchemas = base_api();
}

fn validate_with_base(frontmatter: &str) -> darkmatter::markdown::schemas::ValidationReport {
    BASE_API.with(|api| validate_with(api, frontmatter))
}

/// [`validate_with_base`] against an already built `api`, for a test that
/// validates many documents: building the baseline once is most of the cost.
fn validate_with(api: &DarkmatterSchemas, frontmatter: &str) -> darkmatter::markdown::schemas::ValidationReport {
    let md: Markdown = format!("---\n{frontmatter}---\nBody\n").as_str().into();
    api.validate(&md).expect("validation must run")
}

fn parse_schema_yaml(raw: &str) -> serde_json::Value {
    let yaml: YamlValue = serde_yaml_ng::from_str(raw).expect("schema YAML must parse");
    let schema = parse_yaml_schema(&yaml).expect("SimplifiedSchema must parse");
    to_json_schema(&schema).expect("SimplifiedSchema must convert")
}

fn collect_style_catalog_paths(
    shape: &SchemaShape,
    prefix: &str,
    catalog: &BTreeSet<&str>,
    found: &mut BTreeSet<String>,
) {
    for (name, def) in &shape.properties {
        let path = if prefix.is_empty() {
            name.clone()
        } else {
            format!("{prefix}.{name}")
        };
        if catalog.contains(path.as_str()) {
            found.insert(path);
            continue;
        }
        let atoms = match def {
            PropertyDef::Single(atom) => std::slice::from_ref(atom),
            PropertyDef::Union(atoms) => atoms.as_slice(),
        };
        for atom in atoms {
            if let TypeExpr::InlineObject(nested) = &atom.ty {
                collect_style_catalog_paths(nested, &path, catalog, found);
            }
        }
    }
}

#[test]
fn base_schema_file_parses_and_converts() {
    let schema = darkmatter_base_schema();
    let json = darkmatter_base_json_schema();

    match schema {
        simplified_schema::SchemaRoot::Single(shape) => {
            assert!(shape.properties.contains_key("$schema"));
            assert!(shape.properties.contains_key("title"));
            assert!(shape.properties.contains_key("ctx"));
        }
        other => panic!("base schema must be a single object shape, got {other:?}"),
    }

    assert_eq!(json.get("type").and_then(|v| v.as_str()), Some("object"));
    assert!(
        json.get("properties")
            .and_then(|v| v.as_object())
            .is_some_and(|properties| properties.contains_key("ctx")),
        "base JSON Schema must expose ctx"
    );
}

#[test]
fn shipped_base_schema_exposes_the_nullable_generated_ctx_cwd_contract() {
    let simplified_schema::SchemaRoot::Single(root) =
        darkmatter_base_schema()
    else {
        panic!("base schema must be a single object shape");
    };
    let PropertyDef::Single(ctx) = root.properties.get("ctx").expect("ctx property") else {
        panic!("ctx must be a single inline object");
    };
    let TypeExpr::InlineObject(ctx) = &ctx.ty else {
        panic!("ctx must expose its nested shape");
    };
    let PropertyDef::Single(cwd) = ctx.properties.get("cwd").expect("ctx.cwd property") else {
        panic!("ctx.cwd must be a single property atom");
    };

    assert!(matches!(
        cwd.ty,
        TypeExpr::Primitive(simplified_schema::SimplifiedType::String)
    ));
    assert!(cwd.constraints.iter().any(|constraint| matches!(
        constraint,
        simplified_schema::Constraint::Generated
    )));
    assert!(!cwd.constraints.iter().any(|constraint| matches!(
        constraint,
        simplified_schema::Constraint::Required
    )));
}

#[test]
fn base_style_schema_matches_runtime_descriptor() {
    let simplified_schema::SchemaRoot::Single(root) =
        darkmatter_base_schema()
    else {
        panic!("base schema must be a single object shape");
    };
    let style = root.properties.get("style").expect("style property");
    let PropertyDef::Single(style) = style else {
        panic!("style must be a single inline object");
    };
    let TypeExpr::InlineObject(style) = &style.ty else {
        panic!("style must expose its nested shape");
    };

    let expected: BTreeSet<&str> = darkmatter::style::descriptor::SCHEMA
        .iter()
        .map(|leaf| leaf.canonical)
        .collect();
    let mut actual = BTreeSet::new();
    collect_style_catalog_paths(style, "", &expected, &mut actual);

    assert_eq!(
        actual,
        expected.into_iter().map(str::to_string).collect(),
        "the authored base schema must stay in lockstep with style::descriptor::SCHEMA"
    );
}

#[test]
fn base_style_schema_validates_nested_values() {
    let valid = validate_with_base(
        "style:\n\
         \x20 block-quote:\n\
         \x20   alignment: center\n\
         \x20   border:\n\
         \x20     left: true\n\
         \x20     style: dotted\n\
         \x20   emphasis:\n\
         \x20     italic: true\n",
    );
    assert!(valid.valid, "valid nested style must pass: {:?}", valid.problems);

    let invalid = validate_with_base(
        "style:\n\
         \x20 block-quote:\n\
         \x20   alignment: middle\n",
    );
    assert!(!invalid.valid, "invalid nested style enum must fail");

    let invalid_meta = validate_with_base("style:\n  page:\n    meta: description\n");
    assert!(!invalid_meta.valid, "page metadata must be an object");
}

#[test]
fn claudine_catalog_resolves_from_its_bundle() {
    let md: Markdown = "---\nprompt: Explain.\n---\nBody\n".into();
    let (_dir, api) = claudine_api();
    api.effective_for(&md)
        .expect("Claudine's catalog must resolve its imports")
        .expect("a document with a prompt selects Claudine's catalog");

    // Both Claudine payloads extend the shared attributes.
    let raw = include_str!("../../../../claudine/registration/shared.yaml");
    let yaml: YamlValue = serde_yaml_ng::from_str(raw).expect("schema YAML must parse");
    let properties = yaml
        .get("types")
        .and_then(|types| types.get("common-attributes"))
        .and_then(YamlValue::as_mapping)
        .expect("the library must declare the common attributes");
    assert!(properties.contains_key("max_turns"));
    assert!(!properties.contains_key("maxTurns"));
    assert!(!properties.contains_key("output"));
    assert!(!properties.contains_key("stall_timeout"));
    assert!(
        properties
            .get("mode")
            .and_then(YamlValue::as_str)
            .is_some_and(|mode| mode.starts_with("enum(append, replace; isolated) ->")),
        "`mode` is the system-prompt delivery enum"
    );
    assert!(!raw.contains("boolish"));
}

/// One load of Claudine's registered bundle: each of its two trigger
/// payloads is compiled, merge-checked, and canonically hashed once (the
/// validator-cache identity validation reuses); the manifest envelope and
/// the namespace payload are hashed once each; the other compiles are the
/// suggestion lint's and those two schemas'.
#[cfg(feature = "work-counters")]
#[test]
fn claudine_registration_load_does_fixed_work() {
    use darkmatter::work_counters::{Work, snapshot};
    let (fixture, reference) = claudine_fixture();
    // The `kind: schema` envelope definition is prepared once per process;
    // prepare it before measuring, so the count is the load's own work.
    simplified_schema::parse_standalone_schema_document("kind: schema\ntypes:\n    a: string\n", "warm.yaml")
        .expect("a types library parses");
    let before = snapshot();
    let hosts = fixture.hosts(&[&reference]);
    let work = snapshot().since(&before);

    assert!(hosts.claims().len() == 1, "Claudine's registration loads: {:?}", hosts.claims());
    assert_eq!(work.get(Work::PayloadCompileCheck), 2);
    assert_eq!(work.get(Work::PayloadMergeCheck), 2);
    assert_eq!(work.get(Work::CanonicalSchemaSerialization), 4);
    assert_eq!(work.get(Work::ValidatorCompile), 22);
}

#[test]
fn claudine_schema_accepts_typed_lifecycle_stack() {
    let md: Markdown = "---\nstart:\n  - info: Starting\n  - when: env.CI == 'true'\n    then:\n      - message: Build started\n      - shell:\n          command: cargo test\n          no_error: true\nsuccess:\n  info: Done\n  effect: tick\n---\nBody\n".into();
    let (_dir, api) = claudine_api();
    let report = api.validate(&md).expect("validation must run");

    assert!(
        report.valid,
        "valid lifecycle stack must pass: {:?}",
        report.problems
    );
}

#[test]
fn claudine_schema_rejects_malformed_lifecycle_stack() {
    let md: Markdown = "---\nstart: run-now\n---\nBody\n".into();
    let (_dir, api) = claudine_api();
    let report = api.validate(&md).expect("validation must run");

    assert!(!report.valid, "a lifecycle stack must be a list or a dictionary");
}

#[test]
fn claudine_schema_accepts_loop_controls_and_lifecycle_concerns_together() {
    let md: Markdown = "---\nloop:\n  while: step < 3\n  action:\n    op: increment\n    prop: step\n  info: Iteration complete\n  warn: Iteration ended\n---\nBody\n".into();
    let (_dir, api) = claudine_api();
    let report = api.validate(&md).expect("validation must run");

    assert!(
        report.valid,
        "loop controls and lifecycle concerns must compose: {:?}",
        report.problems
    );
}

#[test]
fn base_schema_validation_accepts_valid_examples_and_unknown_keys() {
    let report = validate_with_base(
        "title: Release Notes\n\
         description: Human-readable summary\n\
         tags: [release, darkmatter]\n\
         draft: false\n\
         custom_key: 42\n",
    );

    assert!(
        report.valid,
        "valid base frontmatter plus unknown keys must pass: {:?}",
        report.problems
    );
}

#[test]
fn base_schema_validation_rejects_invalid_known_property_values() {
    let report = validate_with_base("title: 42\ndraft: maybe\n");

    assert!(
        !report.valid,
        "invalid known property values must fail validation"
    );
    let diagnostics = report
        .problems
        .iter()
        .map(|problem| {
            format!(
                "{} {}",
                problem.path,
                problem.property.as_deref().unwrap_or(&problem.message)
            )
        })
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        diagnostics.contains("title") || diagnostics.contains("draft"),
        "diagnostics should identify known invalid properties: {diagnostics}"
    );
}

#[test]
fn document_schema_definitions_override_baseline_properties() {
    let md: Markdown = "---\n$schema:\n  title: number\ntitle: 42\n---\nBody\n".into();
    let report = base_api().validate(&md).expect("validation must run");

    assert!(
        report.valid,
        "document schema should override baseline title type: {:?}",
        report.problems
    );
}

#[test]
fn schema_document_transcludes_same_file_as_library_source() {
    let doc_path = manifest_dir!()
        .join("../docs/schemas/darkmatter-schema.md")
        .canonicalize()
        .expect("schema docs path must exist");
    let schema_path = manifest_dir!()
        .join("../registration/partials/fm.yaml")
        .canonicalize()
        .expect("schema YAML path must exist");
    let doc = std::fs::read_to_string(&doc_path).expect("schema docs must be readable");

    assert!(
        doc.contains("::code ../../registration/partials/fm.yaml"),
        "schema docs must transclude the `fm` partial"
    );
    let transclusion_path = doc_path
        .parent()
        .expect("schema docs must have a parent")
        .join("../../registration/partials/fm.yaml")
        .canonicalize()
        .expect("transclusion target must exist");
    assert_eq!(transclusion_path, schema_path);

    // The authored partial imports Content Policy's editor schema; the disk
    // resolver reads it from the checkout, the library from its embedded copy.
    let policy_path = biscuit_file::canonicalize_simplified(
        &manifest_dir!().join("../../content-policy/schemas/content-policy.yaml"),
    )
    .expect("policy schema path must exist");
    assert_eq!(
        include_str!("../../../../content-policy/schemas/content-policy.yaml"),
        content_policy::EDITOR_SCHEMA
    );
    // The baseline is the `fm` namespace, resolved from its file's directory.
    let namespace_path = biscuit_file::canonicalize_simplified(&manifest_dir!().join("../registration/fm.yaml"))
        .expect("namespace path");
    let namespace_dir = namespace_path.parent().expect("the namespace has a parent");
    // One capture for both readers: each runs repository discovery over the
    // whole checkout.
    let context = crate::request_support::context_at(namespace_dir);
    let declaration: YamlValue = serde_yaml_ng::from_str("fm: fm@./partials/fm.yaml").expect("declaration");
    let from_disk = resolve_yaml_schema(&declaration, namespace_dir, &context)
        .expect("the authored baseline resolves from disk");
    assert!(from_disk.imports.contains(&policy_path), "{:?}", from_disk.imports);
    // The disk namespace's baseline stores the same shared types the embedded
    // one does; their identities name different sources, so compare the
    // lowered schemas.
    let text = std::fs::read_to_string(&namespace_path).expect("the namespace is readable");
    let from_disk = simplified_schema::resolve::prepare_namespace_document(
        &text,
        &namespace_path,
        &context,
        darkmatter::markdown::schemas::shipped_sources(),
    )
    .expect("the authored namespace resolves from disk")
    .expect("it claims `kind: namespace-schema`");
    let definitions = &from_disk.resolved.definitions;
    assert!(!definitions.is_empty(), "the disk baseline stores its shared types");
    assert_eq!(
        simplified_schema::to_json_schema_with_definitions(&simplified_schema::SchemaRoot::Single(from_disk.shape), definitions)
            .expect("lowers"),
        darkmatter_base_json_schema()
    );
}

#[test]
fn nested_mapping_object_matches_inline_object_literal_json_schema() {
    let mapping = parse_schema_yaml("item:\n  foo: string\n  bar: number\n");
    let inline = parse_schema_yaml("item: \"{ foo: string, bar: number }\"\n");

    assert_eq!(mapping, inline);
}

#[test]
fn sequence_union_arms_accept_nested_mapping_object_shapes() {
    let md: Markdown = "---\n$schema:\n  choice:\n    - string\n    - kind: string(required)\n      value: number\nchoice:\n  kind: score\n  value: 10\n---\nBody\n".into();
    let dir = tempfile::tempdir().expect("temp dir");
    let report = DarkmatterSchemas::new(biscuit_file::FileResolutionContext::new(dir.path()))
        .validate(&md)
        .expect("validation must run");

    assert!(
        report.valid,
        "mapping object union arm must validate: {:?}",
        report.problems
    );
}

/// `node`, or the root `$defs` entry its `$ref` chain ends at: a structured
/// named type is stored once and each use refers to it.
fn open_ref<'a>(root: &'a serde_json::Value, node: &'a serde_json::Value) -> &'a serde_json::Value {
    let mut node = node;
    while let Some(target) = node["$ref"].as_str() {
        node = root
            .pointer(target.trim_start_matches('#'))
            .unwrap_or_else(|| panic!("dangling $ref {target}"));
    }
    node
}

#[test]
fn base_schema_ctx_is_darkmatter_owned_generated_context() {
    let report = validate_with_base("title: Context Example\n");
    assert!(
        report.valid,
        "authored frontmatter may omit ctx: {:?}",
        report.problems
    );

    let generated_ctx = validate_with_base("ctx:\n  today: 2026-07-04\n");
    assert!(
        generated_ctx.valid,
        "known generated ctx keys must pass when present: {:?}",
        generated_ctx.problems
    );

    let unknown_ctx = validate_with_base("ctx:\n  project_slug: biscuit\n");
    assert!(
        !unknown_ctx.valid,
        "custom user ctx keys are not part of the base schema"
    );

    let json = darkmatter_base_json_schema();
    let ctx = open_ref(&json, &json["properties"]["ctx"]);
    let ctx_object = ctx
        .get("anyOf")
        .and_then(|any_of| any_of.as_array())
        .and_then(|arms| {
            arms.iter()
                .map(|arm| open_ref(&json, arm))
                .find(|arm| arm["type"].as_str() == Some("object"))
        })
        .unwrap_or(ctx);
    assert_eq!(ctx_object["type"].as_str(), Some("object"));
    assert_eq!(ctx_object["additionalProperties"].as_bool(), Some(false));
    assert!(
        ctx_object["properties"]["today"]["x-darkmatter-generated"].as_bool() == Some(true),
        "base ctx must expose generated metadata for known runtime keys: {ctx_object:?}"
    );
}

/// The baseline's `style.markdown` declarations agree with the runtime rule
/// validator (`markdown::cleanup::rules`) on every legal and illegal shape,
/// so DMLS validation and cleanup never disagree about a setting. Both bind
/// a value through the one conversion engine first, so `"80"` is `80` and
/// `5` is `"5"` to each of them.
#[test]
fn base_style_markdown_schema_agrees_with_the_rule_validator() {
    let control = "style:\n  markdown:\n    frontmatter: false\n    table-layout: false\n    \
                   fixed-width: 80\n    unwrap: true\n    indentation: 2\n    ordered-lists: false\n    \
                   list-padding: false\n    list-item-padding: one\n    list-interior-padding: all\n    \
                   default-language: sh\n";
    let report = validate_with_base(control);
    assert!(report.valid, "control rules must pass: {:?}", report.problems);

    let cases: &[(&str, &str, bool)] = &[
        ("fixed-width", "true", true),
        ("fixed-width", "false", true),
        ("fixed-width", "1", true),
        ("fixed-width", "1000", true),
        ("fixed-width", "0", false),
        ("fixed-width", "1001", false),
        ("fixed-width", "80.5", false),
        ("fixed-width", "\"80\"", true),
        ("fixed-width", "[80]", false),
        ("indentation", "preserve", true),
        ("indentation", "4", true),
        ("indentation", "8", true),
        ("indentation", "3", false),
        ("indentation", "\"4\"", true),
        ("indentation", "\"\"", false),
        ("unwrap", "\"true\"", true),
        ("unwrap", "[true]", false),
        ("list-item-padding", "none", true),
        ("list-item-padding", "two", false),
        ("list-interior-padding", "except-nested-lists", true),
        ("list-interior-padding", "some", false),
        ("default-language", "\"\"", true),
        ("default-language", "plain", true),
        ("default-language", "[sh]", false),
        ("default-language", "{}", false),
        ("default-language", "5", true),
        ("list-item-padding", "1", false),
        ("list-padding", "\"false\"", true),
        ("fixed-width", "\"true\"", true),
        ("bogus-rule", "true", false),
    ];
    let mut disagreements = Vec::new();
    for (rule, value, expected) in cases {
        let yaml = format!("style:\n  markdown:\n    {rule}: {value}\n");
        let schema_valid = validate_with_base(&yaml).valid;
        let parsed: serde_json::Value = serde_yaml_ng::from_str::<YamlValue>(value)
            .map(|yaml| serde_json::to_value(yaml).unwrap())
            .unwrap();
        let runtime_valid = darkmatter::markdown::cleanup::rules::validate_rule(rule, &parsed).is_ok();
        if schema_valid != *expected || runtime_valid != *expected {
            disagreements.push(format!(
                "{rule}: {value} expected {expected}, schema {schema_valid}, runtime {runtime_valid}"
            ));
        }
    }
    assert!(disagreements.is_empty(), "{}", disagreements.join("; "));
}

/// The baseline documents each rule's runtime default, and that documented
/// default is what `ResolvedMarkdownRules::defaults()` actually uses.
#[test]
fn base_style_markdown_defaults_match_the_runtime_defaults() {
    use darkmatter::markdown::cleanup::rules::{
        FixedWidth, Indentation, ListInteriorPadding, ListItemPadding, ResolvedMarkdownRules,
        RuleSource,
    };

    fn first_default(value: &serde_json::Value) -> Option<serde_json::Value> {
        match value {
            serde_json::Value::Object(map) => map
                .get("default")
                .cloned()
                .or_else(|| map.values().find_map(first_default)),
            serde_json::Value::Array(items) => items.iter().find_map(first_default),
            _ => None,
        }
    }

    let schema = darkmatter_base_json_schema();
    let markdown = open_ref(&schema, &schema["properties"]["style"]);
    let markdown = std::iter::successors(Some(markdown), |node| match node {
        serde_json::Value::Object(map) => map
            .get("anyOf")
            .and_then(|arms| arms.as_array())
            .and_then(|arms| {
                arms.iter()
                    .map(|arm| open_ref(&schema, arm))
                    .find(|arm| arm.get("properties").is_some())
            }),
        _ => None,
    })
    .find(|node| node.get("properties").is_some())
    .expect("style object")["properties"]["markdown"]
        .clone();
    let markdown = open_ref(&schema, &markdown).clone();
    assert!(!markdown.is_null(), "style.markdown must be declared");

    let defaults = ResolvedMarkdownRules::defaults();
    let runtime = [
        ("frontmatter", serde_json::json!(defaults.frontmatter.value)),
        ("table-layout", serde_json::json!(defaults.table_layout.value)),
        (
            "fixed-width",
            serde_json::json!(defaults.fixed_width.value != FixedWidth::Off),
        ),
        ("unwrap", serde_json::json!(defaults.unwrap.value)),
        (
            "indentation",
            serde_json::json!(defaults.indentation.value.spaces().expect("numeric default")),
        ),
        ("ordered-lists", serde_json::json!(defaults.ordered_lists.value)),
        ("list-padding", serde_json::json!(defaults.list_padding.value)),
        (
            "list-item-padding",
            serde_json::json!(match defaults.list_item_padding.value {
                ListItemPadding::Preserve => "preserve",
                ListItemPadding::None => "none",
                ListItemPadding::One => "one",
            }),
        ),
        (
            "list-interior-padding",
            serde_json::json!(match defaults.list_interior_padding.value {
                ListInteriorPadding::Preserve => "preserve",
                ListInteriorPadding::None => "none",
                ListInteriorPadding::ExceptNestedLists => "except-nested-lists",
                ListInteriorPadding::All => "all",
            }),
        ),
        (
            "default-language",
            serde_json::json!(defaults.default_language.value.as_str()),
        ),
    ];
    assert_eq!(defaults.indentation.value, Indentation::Four);
    for (rule, expected) in runtime {
        let property = markdown
            .pointer(&format!("/properties/{rule}"))
            .or_else(|| {
                std::iter::successors(Some(&markdown), |node| {
                    node.get("anyOf")
                        .and_then(|arms| arms.as_array())
                        .and_then(|arms| {
                            arms.iter()
                                .map(|arm| open_ref(&schema, arm))
                                .find(|arm| arm.get("properties").is_some())
                        })
                })
                .find_map(|node| node.pointer(&format!("/properties/{rule}")))
            })
            .unwrap_or_else(|| panic!("baseline must declare style.markdown.{rule}"));
        assert_eq!(
            first_default(property),
            Some(expected),
            "style.markdown.{rule}: the baseline default must equal the runtime default"
        );
    }
    let sources = [
        defaults.frontmatter.source,
        defaults.indentation.source,
        defaults.default_language.source,
    ];
    assert!(sources.iter().all(|source| *source == RuleSource::Default));
}

/// The `style:` value of `frontmatter` through the runtime parser:
/// `Some(warnings)` when it parses, `None` when it is rejected.
fn runtime_style(frontmatter: &str) -> Option<Vec<darkmatter::style::StyleWarning>> {
    let md: Markdown = format!("---\n{frontmatter}---\nBody\n").as_str().into();
    darkmatter::style::from_frontmatter(md.frontmatter()).ok().map(|(_, warnings)| warnings)
}

/// The shipped `style.yaml` and the runtime style parser accept and reject
/// the same values. "Accept" on the runtime side means the strict parse
/// succeeds: a value that parses but carries an unknown-key or deprecation
/// warning is one the schema rejects too.
#[test]
fn base_style_schema_agrees_with_the_runtime_style_parser() {
    let cases: &[(&str, bool)] = &[
        // Page spacing in CSS order, under `page` and at the top level.
        ("page: {margin-left: 2ch, margin-right: '10%', margin-top: 1, margin-bottom: 0}", true),
        ("page: {padding-left: 2, padding-right: 2ch, padding-top: 65535, padding-bottom: 0}", true),
        ("{margin-left: 2ch, padding-top: 1, max-width: 80ch, alignment: center}", true),
        ("page: {margin-top: 65536}", false),
        ("page: {margin-top: -1}", false),
        ("page: {margin-top: 1.5}", false),
        ("page: {margin-top: ''}", false),
        ("page: {margin-top: 2ch}", false),
        // Removed spellings are unknown keys.
        ("page: {left-margin: 2ch}", false),
        ("page: {left_margin: 2ch}", false),
        ("page: {top-padding: 1}", false),
        ("{bottom-margin: 1}", false),
        ("page: {margin_left: 2ch}", false),
        // Shorthands: a value setting a vertical side is a row count.
        ("{margin: 2, padding: 0}", true),
        ("page: {margin: 2, padding: 0}", true),
        ("{margin: '10%'}", false),
        ("page: {padding: 2ch}", false),
        ("{mx: '10%', px: 2ch, ml: 3, mr: 1ch, pl: '5%', pr: 0}", true),
        ("page: {mx: '10%', py: 1, my: 0, mt: 1, mb: 2, pt: 3, pb: 4}", true),
        ("{my: 2ch}", false),
        ("page: {py: 70000}", false),
        ("{mt: -1}", false),
        ("{mb: 1.5}", false),
        // The page content cap must be positive.
        ("page: {max-width: 1}", true),
        ("page: {max-width: '0.5%'}", true),
        ("page: {max-width: 0}", false),
        ("page: {max-width: '0'}", false),
        ("page: {max-width: 0ch}", false),
        ("page: {max-width: '0%'}", false),
        ("{max-width: 0}", false),
        // Themes validate through `ThemePair::try_from`.
        ("page: {theme: github}", true),
        ("page: {theme: Base16-Ocean}", true),
        ("{theme: onehalf, code: {theme: vs-dark}}", true),
        ("page: {code: {theme: DRACULA}}", true),
        ("page: {theme: ''}", false),
        ("page: {code: {theme: ''}}", false),
        // Code-block mode and line numbers.
        ("page: {code: {mode: inverse}}", true),
        ("{code: {mode: same}}", true),
        ("page: {code: {mode: auto}}", false),
        ("page: {code: {mode: Dark}}", false),
        ("code-block: {line-numbers: false}", true),
        ("code-block: {line-numbers: [true]}", false),
        // Component horizontal padding sides.
        ("table: {padding: 0, padding-left: 4, padding-right: 2ch}", true),
        ("ul: {padding-left: 4}", true),
        ("block-quote: {padding-right: '10%'}", true),
        ("hyperlinks: {local-style: {padding-left: 1}}", true),
        ("table: {padding_left: 4}", false),
        // Horizontal rules: real padding, and no unhonored keys.
        ("hr: {padding: 1, padding-left: 4ch, padding-right: 2}", true),
        ("hr: {margin: 1}", false),
        ("hr: {border: true}", false),
        ("hr: {emphasis: {bold: true}}", false),
        ("hr: {word-wrap: wrap}", false),
        // Compound unions and the open metadata object still agree.
        ("table: {border: thick}", true),
        ("table: {border: false}", true),
        ("table: {border: {left: true, style: dotted, weight: thin}}", true),
        ("table: {border: wavy}", false),
        ("page: {meta: {description: A page, keywords: style}}", true),
        ("{meta: {description: A page}}", true),
        ("page: {meta: description}", false),
        // `ul.left-margin` keeps its name.
        ("ul: {left-margin: 4ch}", true),
        // Cleanup rules are unchanged.
        ("markdown: {fixed-width: 80, indentation: 2, list-item-padding: one}", true),
        ("markdown: {indentation: 3}", false),
    ];
    let api = base_api();
    let mut disagreements = Vec::new();
    for (style, expected) in cases {
        let yaml = format!("style:\n  {style}\n");
        let report = validate_with(&api, &yaml);
        let runtime = runtime_style(&yaml);
        let runtime_valid = runtime.as_ref().is_some_and(|warnings| !warnings.iter().any(|w| w.is_schema_issue()));
        assert!(
            Markdown::try_from_content(format!("---\n{yaml}---\n")).is_ok_and(|md| md.frontmatter().as_map().contains_key("style")),
            "{style}: case must be valid YAML with a `style` key"
        );
        if report.valid != *expected || runtime_valid != *expected {
            disagreements.push(format!(
                "{style}: expected {expected}, schema {} {:?}, runtime {runtime_valid} {runtime:?}",
                report.valid, report.problems
            ));
        }
    }
    assert!(disagreements.is_empty(), "{}", disagreements.join("\n"));

    // Deliberate gaps: the schema declares a theme as a non-empty string with
    // the canonical names as suggestions (aliases such as `Base16-Ocean` must
    // validate, so it cannot be an enum), and a horizontal length's string
    // arm does not encode the length grammar. The runtime parser rejects
    // these; the schema admits them.
    for style in ["page: {theme: neon}", "page: {theme: 5}", "disclosure: {padding-left: -1}", "{mx: 2px}"] {
        let yaml = format!("style:\n  {style}\n");
        assert!(validate_with(&api, &yaml).valid, "{style}: schema admits it");
        assert!(runtime_style(&yaml).is_none(), "{style}: runtime rejects it");
    }
}

/// Completion offers the canonical theme names in `ThemePair::all()` order.
#[test]
fn base_style_theme_suggestions_are_the_canonical_theme_names() {
    use darkmatter::markdown::highlighting::ThemePair;
    use simplified_schema::Constraint;

    let simplified_schema::SchemaRoot::Single(root) = darkmatter_base_schema() else {
        panic!("base schema must be a single object shape");
    };
    let expected: Vec<String> = ThemePair::all().iter().map(|theme| theme.kebab_name().to_string()).collect();
    for path in [&["style", "page", "theme"][..], &["style", "page", "code", "theme"], &["style", "theme"], &["style", "code", "theme"]] {
        let mut shape = &root;
        let (leaf, parents) = path.split_last().expect("non-empty path");
        for parent in parents {
            let Some(PropertyDef::Single(atom)) = shape.properties.get(*parent) else {
                panic!("{path:?}: `{parent}` must be a single object property");
            };
            let TypeExpr::InlineObject(nested) = &atom.ty else {
                panic!("{path:?}: `{parent}` must be an inline object");
            };
            shape = nested;
        }
        let Some(PropertyDef::Single(theme)) = shape.properties.get(*leaf) else {
            panic!("{path:?}: theme must be a single property");
        };
        let suggested = theme
            .constraints
            .iter()
            .find_map(|constraint| match constraint {
                Constraint::Suggest(candidates) => Some(candidates.iter().map(|c| c.decoded.clone()).collect::<Vec<_>>()),
                _ => None,
            })
            .unwrap_or_else(|| panic!("{path:?}: theme must declare suggestions"));
        assert_eq!(suggested, expected, "{path:?}");
    }
}
