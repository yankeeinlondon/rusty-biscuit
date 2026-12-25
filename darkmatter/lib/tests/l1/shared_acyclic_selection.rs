//! Which acyclic named types the resolver stores once, and which uses of a
//! stored type stay inline.
//!
//! A type is stored when a value reaches it and its value is structured (an
//! object or dictionary, a tuple, or a list or union of something
//! structured), however many sites reference it; a type reached only through
//! a `function(...)` signature is never stored. The editor's compatibility
//! projection (`with_legacy_sharing`) keeps the older selection of types with
//! two or more distinct authored sites. Each case reads the public result:
//! the lowered JSON Schema's `$defs` and `$ref`s, what it accepts, the typed
//! errors resolution reports, and the definitions an expansion returns.

use std::path::{Path, PathBuf};

use biscuit_file::FileResolutionContext;
use darkmatter::markdown::schemas::resolve::{expand_named_types, resolve_yaml_schema};
use simplified_schema::resolve::ResolvedSchema;
use simplified_schema::resolve::presentation::with_legacy_sharing;
use simplified_schema::simplified::DefKey;
use simplified_schema::simplified::types::{Constraint, PropertyDef, TypeExpr};
use simplified_schema::{SchemaConstraintConflictKind, SchemaError, SchemaRoot, parse_yaml_schema};
use serde_json::{Value, json};
use serde_yaml_ng::Value as YamlValue;
use tempfile::TempDir;

fn temp_root() -> (TempDir, PathBuf) {
    let dir = TempDir::new().expect("tempdir");
    let root = biscuit_file::canonicalize_simplified(dir.path()).expect("canonical tempdir");
    (dir, root)
}

fn resolve(dir: &Path, schema: &str) -> Result<ResolvedSchema, SchemaError> {
    let value: YamlValue = serde_yaml_ng::from_str(schema).expect("fixture YAML parses");
    resolve_yaml_schema(&value, dir, &FileResolutionContext::new(dir))
}

fn resolved(dir: &Path, schema: &str) -> ResolvedSchema {
    resolve(dir, schema).unwrap_or_else(|error| panic!("schema resolves: {error}"))
}

/// The generated `$defs` keys, in order.
fn defs(resolved: &ResolvedSchema) -> Vec<String> {
    resolved.json_schema["$defs"].as_object().map(|defs| defs.keys().cloned().collect()).unwrap_or_default()
}

/// The typed definitions' `$defs` keys, in allocation order; equal to
/// [`defs`] whenever the typed table and the lowered schema agree.
fn typed(resolved: &ResolvedSchema) -> Vec<String> {
    resolved.definitions.iter().map(|(_, definition)| definition.json_key.clone()).collect()
}

/// The typed key a root property's use references, after checking that the
/// lowered `$ref` at the same use names that definition's `$defs` key.
fn referenced_key(resolved: &ResolvedSchema, name: &str) -> DefKey {
    let Some(SchemaRoot::Single(shape)) = &resolved.simplified else {
        panic!("a single root shape");
    };
    let Some(PropertyDef::Single(atom)) = shape.properties.get(name) else {
        panic!("`{name}` is one atom");
    };
    let TypeExpr::Ref(key) = &atom.ty else {
        panic!("`{name}` is a typed reference: {atom:?}");
    };
    let definition = resolved.definitions.get(key).expect("the reference resolves in the table");
    assert_eq!(
        present(property(resolved, name))["$ref"],
        json!(format!("#/$defs/{}", definition.json_key)),
        "`{name}`: the lowered reference names the typed definition"
    );
    key.clone()
}

/// How many `$ref`s anywhere in the lowered schema point at `key`.
fn refs_to(resolved: &ResolvedSchema, key: &str) -> usize {
    fn count(value: &Value, pointer: &str) -> usize {
        match value {
            Value::Object(map) => {
                usize::from(map.get("$ref").and_then(Value::as_str) == Some(pointer))
                    + map.values().map(|child| count(child, pointer)).sum::<usize>()
            }
            Value::Array(items) => items.iter().map(|child| count(child, pointer)).sum(),
            _ => 0,
        }
    }
    count(&resolved.json_schema, &format!("#/$defs/{key}"))
}

fn accepts(resolved: &ResolvedSchema, instance: Value) -> bool {
    jsonschema::options()
        .with_draft(jsonschema::Draft::Draft202012)
        .build(&resolved.json_schema)
        .expect("the lowered schema compiles")
        .is_valid(&instance)
}

fn property<'a>(resolved: &'a ResolvedSchema, name: &str) -> &'a Value {
    &resolved.json_schema["properties"][name]
}

/// The non-null alternative of an optional property.
fn present(value: &Value) -> &Value {
    match value["anyOf"].as_array() {
        Some(arms) if arms.len() == 2 && arms[0] == json!({ "type": "null" }) => &arms[1],
        _ => value,
    }
}

const ENTRY: &str = "entry: \"{ name: string, size: number(min(0)) }\"\n";

#[test]
fn a_repeated_object_is_stored_once_and_referenced_at_each_use() {
    let (_dir, root) = temp_root();
    let schema = resolved(&root, &format!("{ENTRY}first: entry\nsecond: entry(required)\n"));
    assert_eq!(defs(&schema), ["entry"]);
    assert_eq!(refs_to(&schema, "entry"), 2);
    assert_eq!(schema.definitions.len(), 1);
    assert_eq!(schema.json_schema["required"], json!(["second"]), "presence stays with each use");
    assert!(accepts(&schema, json!({ "first": { "name": "a", "size": 1 }, "second": { "name": "b" } })));
    assert!(!accepts(&schema, json!({ "first": { "size": -1 }, "second": {} })));
    assert!(!accepts(&schema, json!({ "second": { "size": -1 } })), "the body's bound holds at the second use");
    assert!(!accepts(&schema, json!({ "first": {} })), "the second use stays required");
}

#[test]
fn a_type_used_once_is_stored() {
    let (_dir, root) = temp_root();
    let text = format!("{ENTRY}only: entry\n");
    let schema = resolved(&root, &text);
    assert_eq!(defs(&schema), ["entry"]);
    assert_eq!(typed(&schema), defs(&schema));
    assert_eq!(refs_to(&schema, "entry"), 1);
    assert_eq!(referenced_key(&schema, "only").name, "entry");
    // The root declaration is a property itself, written in place.
    assert_eq!(present(property(&schema, "entry"))["type"], "object");
    assert!(accepts(&schema, json!({ "only": { "name": "a", "size": 1 } })));
    assert!(!accepts(&schema, json!({ "only": { "size": -1 } })));

    let projected = with_legacy_sharing(|| resolved(&root, &text));
    assert!(defs(&projected).is_empty(), "the editor projection inlines a single use");
    assert!(projected.definitions.is_empty());
    assert_eq!(present(property(&projected, "only"))["type"], "object");
}

#[test]
fn primitive_shapes_stay_inlined() {
    let (_dir, root) = temp_root();
    let schema = resolved(
        &root,
        "slug: alphanumeric(allow-dashes)\ntags: string[]\nid: [string, number]\nids: id[]\n\
         listed: [boolean, \"string[]\"]\nscores: number[]\n\
         a1: slug(min(3))\na2: slug\nb1: tags(min(1))\nb2: tags\nc1: id\nc2: id\nd1: ids\nd2: ids\n\
         e1: listed\ne2: listed\nonce: scores\n",
    );
    assert!(defs(&schema).is_empty(), "{:?}", defs(&schema));
    assert_eq!(present(property(&schema, "a1"))["minLength"], 3, "a narrowed alias stays flat");
    assert!(present(property(&schema, "a2")).get("minLength").is_none());
    assert_eq!(present(property(&schema, "b1"))["minItems"], 1);
}

#[test]
fn structured_shapes_are_stored_however_often_used() {
    let (_dir, root) = temp_root();
    const DECLARATIONS: &str = "dict:\n  \"<string>\": number\npair: \"tuple([string, number])\"\n\
         rows: \"{ n: string }[]\"\nchoice: [\"{ n: string }\", number]\n";
    for (uses, text) in [
        (1, format!("{DECLARATIONS}d1: dict\np1: pair\nr1: rows\nc1: choice\n")),
        (2, format!("{DECLARATIONS}d1: dict\nd2: dict\np1: pair\np2: pair\nr1: rows\nr2: rows\nc1: choice\nc2: choice\n")),
    ] {
        let schema = resolved(&root, &text);
        assert_eq!(defs(&schema), ["dict", "pair", "rows", "choice"], "uses: {uses}");
        assert_eq!(typed(&schema), defs(&schema), "uses: {uses}");
        for (key, name) in [("dict", "d1"), ("pair", "p1"), ("rows", "r1"), ("choice", "c1")] {
            assert_eq!(refs_to(&schema, key), uses, "{key}");
            assert_eq!(referenced_key(&schema, name).name, key);
        }
        assert!(accepts(&schema, json!({ "d1": { "x": 1 }, "p1": ["a", 1], "r1": [{ "n": "a" }], "c1": 3 })));
        assert!(!accepts(&schema, json!({ "d1": { "x": "one" } })));
        assert!(!accepts(&schema, json!({ "p1": [1, "a"] })));
        assert!(!accepts(&schema, json!({ "r1": [{ "n": 1 }] })));
        assert!(!accepts(&schema, json!({ "c1": "word" })));
        if uses == 2 {
            assert!(!accepts(&schema, json!({ "d2": { "x": "one" } })));
            assert!(!accepts(&schema, json!({ "c2": "word" })));
        }
    }
}

#[test]
fn a_parent_its_child_and_each_alias_are_stored() {
    let (_dir, root) = temp_root();
    std::fs::write(
        root.join("types.yaml"),
        format!("kind: schema\ntypes:\n  {ENTRY}  pair: \"{{ left: entry, right: entry }}\"\n  one: entry\n  two: entry\n"),
    )
    .expect("write types");
    let body = resolved(&root, "p: pair@./types.yaml\n");
    assert_eq!(defs(&body), ["entry", "pair"], "the child is reached first");
    assert_eq!(typed(&body), defs(&body));
    assert_eq!((refs_to(&body, "pair"), refs_to(&body, "entry")), (1, 2));
    let pair = referenced_key(&body, "p");
    let PropertyDef::Single(stored) = &body.definitions.get(&pair).expect("pair is stored").body else {
        panic!("pair is one atom");
    };
    let TypeExpr::InlineObject(members) = &stored.ty else {
        panic!("pair is an object: {stored:?}");
    };
    for member in ["left", "right"] {
        let Some(PropertyDef::Single(atom)) = members.properties.get(member) else {
            panic!("`{member}` is one atom");
        };
        assert!(
            matches!(&atom.ty, TypeExpr::Ref(key) if body.definitions.get(key).is_some_and(|d| d.json_key == "entry")),
            "`{member}` keeps the child's identity: {atom:?}"
        );
    }
    assert!(!accepts(&body, json!({ "p": { "left": { "size": -1 } } })));

    // Each alias is stored as a reference to its target.
    let aliases = resolved(&root, "x: one@./types.yaml\ny: two@./types.yaml\n");
    assert_eq!(defs(&aliases), ["entry", "one", "two"]);
    assert_eq!(typed(&aliases), defs(&aliases));
    for alias in ["one", "two"] {
        assert_eq!(aliases.json_schema["$defs"][alias], json!({ "$ref": "#/$defs/entry" }), "{alias}");
    }
    assert_eq!(referenced_key(&aliases, "x").name, "one");
    assert_eq!(referenced_key(&aliases, "y").name, "two");
    let single = resolved(&root, "x: one@./types.yaml\n");
    assert_eq!(defs(&single), ["entry", "one"], "one alias used once still stores its target");
    assert!(!accepts(&single, json!({ "x": { "size": -1 } })));
}

#[test]
fn two_sites_in_one_body_and_two_aliases_each_count_in_the_editor_projection() {
    let (_dir, root) = temp_root();
    // In a library, so the named types are not document properties
    // themselves.
    std::fs::write(
        root.join("types.yaml"),
        format!("kind: schema\ntypes:\n  {ENTRY}  pair: \"{{ left: entry, right: entry }}\"\n  one: entry\n  two: entry\n"),
    )
    .expect("write types");
    let body = with_legacy_sharing(|| resolved(&root, "p: pair@./types.yaml\n"));
    assert_eq!(defs(&body), ["entry"], "two sites in one body; the parent itself has one use");
    assert_eq!(refs_to(&body, "entry"), 2);

    let aliases = with_legacy_sharing(|| resolved(&root, "x: one@./types.yaml\ny: two@./types.yaml\n"));
    assert_eq!(defs(&aliases), ["entry"], "each alias is one site; each alias has one use");
    assert_eq!(refs_to(&aliases, "entry"), 2);
}

#[test]
fn uses_of_a_parent_do_not_multiply_the_references_in_its_body() {
    let (_dir, root) = temp_root();
    let text = format!("{ENTRY}parent: \"{{ e: entry }}\"\na: parent\nb: parent\n");
    let schema = resolved(&root, &text);
    assert_eq!(defs(&schema), ["entry", "parent"]);
    // `entry` is referenced once in the stored body and once in the root
    // `parent` property, which is written in place; the two uses of the
    // parent add none.
    assert_eq!((refs_to(&schema, "parent"), refs_to(&schema, "entry")), (2, 2));

    let projected = with_legacy_sharing(|| resolved(&root, &text));
    assert_eq!(defs(&projected), ["parent"], "`entry` is one authored site");
    assert_eq!(projected.json_schema["$defs"]["parent"]["properties"]["e"]["anyOf"][1]["type"], "object");
}

#[test]
fn a_root_declaration_walked_again_as_a_definition_counts_its_references_once() {
    let (_dir, root) = temp_root();
    // `holder` is both a root property and the body `other` references; the
    // `entry` written inside it is one authored site.
    let text = format!("{ENTRY}holder: \"{{ e: entry }}\"\nother: holder\n");
    let schema = resolved(&root, &text);
    assert_eq!(defs(&schema), ["entry", "holder"]);
    assert_eq!(refs_to(&schema, "entry"), 2, "the root declaration and the stored body each reference it");
    let projected = with_legacy_sharing(|| resolved(&root, &text));
    assert!(defs(&projected).is_empty(), "{:?}", defs(&projected));
}

#[test]
fn unused_declarations_and_callable_signatures_are_not_stored() {
    let (_dir, root) = temp_root();
    // `arg` and `result` are structured, and `nested` is an object reached
    // solely through their bodies, inside the signature.
    std::fs::write(
        root.join("types.yaml"),
        format!(
            "kind: schema\ntypes:\n  {ENTRY}  unused: \"{{ a: entry, b: entry }}\"\n  \
             nested: \"{{ v: string }}\"\n  arg: \"{{ n: nested }}\"\n  result: \"{{ r: nested }}\"\n  \
             call: \"function(parameters(x: arg); returns(result))\"\n"
        ),
    )
    .expect("write types");
    let schema = resolved(&root, "only: entry@./types.yaml\n");
    assert_eq!(defs(&schema), ["entry"], "the unused declaration is not stored");

    // A callable is expanded passively, without lowering, so its signature
    // is still read; nothing a value cannot reach is stored.
    let authored: YamlValue = serde_yaml_ng::from_str("only: entry@./types.yaml\nrun: call@./types.yaml\n").expect("yaml");
    let expansion =
        expand_named_types(&parse_yaml_schema(&authored).expect("parses"), &root, None, &[], &FileResolutionContext::new(&root))
            .expect("expands");
    let stored: Vec<&str> = expansion.definitions.iter().map(|(key, _)| key.name.as_str()).collect();
    assert_eq!(stored, ["entry"], "the neighboring value type is stored");
    for name in ["arg", "result", "nested", "call", "unused"] {
        assert!(!stored.contains(&name), "`{name}` is reached only through the signature or not at all");
    }
}

#[test]
fn a_target_is_its_namespace_and_name() {
    let (_dir, root) = temp_root();
    std::fs::write(root.join("a.yaml"), "kind: schema\ntypes:\n  entry: \"{ x: string }\"\n").expect("write a");
    std::fs::write(root.join("b.yaml"), "kind: schema\ntypes:\n  entry: \"{ y: string }\"\n").expect("write b");
    let separate = resolved(&root, "a1: entry@./a.yaml\nb1: entry@./b.yaml\n");
    assert_eq!(defs(&separate), ["entry", "entry-2"], "same names in two files are two targets");
    assert_eq!(typed(&separate), defs(&separate));
    let (a, b) = (referenced_key(&separate, "a1"), referenced_key(&separate, "b1"));
    assert_eq!((a.name.as_str(), b.name.as_str()), ("entry", "entry"));
    assert_ne!(a.namespace, b.namespace, "each reference keeps its own file's identity");
    assert!(accepts(&separate, json!({ "a1": { "x": "s" }, "b1": { "y": "s" } })));
    assert!(!accepts(&separate, json!({ "a1": { "y": "s" } })));
    assert!(!accepts(&separate, json!({ "b1": { "x": "s" } })));

    // Two spellings of one file are one namespace.
    let pooled = resolved(&root, "a1: entry@./a.yaml\na2: entry@a.yaml\nb1: entry@./b.yaml\n");
    assert_eq!(defs(&pooled), ["entry", "entry-2"]);
    assert_eq!((refs_to(&pooled, "entry"), refs_to(&pooled, "entry-2")), (2, 1));
    assert_eq!(referenced_key(&pooled, "a1"), referenced_key(&pooled, "a2"));
    assert_eq!(pooled.json_schema["$defs"]["entry"]["properties"]["x"]["anyOf"][1]["type"], "string");

    let separate = with_legacy_sharing(|| resolved(&root, "a1: entry@./a.yaml\nb1: entry@./b.yaml\n"));
    assert!(defs(&separate).is_empty(), "the editor projection counts each target's one site");
    let pooled = with_legacy_sharing(|| resolved(&root, "a1: entry@./a.yaml\na2: entry@a.yaml\nb1: entry@./b.yaml\n"));
    assert_eq!(defs(&pooled), ["entry"]);
}

#[test]
fn an_added_key_bound_stays_beside_its_own_reference() {
    let (_dir, root) = temp_root();
    let schema = resolved(&root, &format!("{ENTRY}bounded: entry(min-keys(1))\nplain: entry\n"));
    assert_eq!(defs(&schema), ["entry"]);
    assert_eq!(refs_to(&schema, "entry"), 2);
    assert!(schema.json_schema["$defs"]["entry"].get("minProperties").is_none(), "the body is unchanged");
    assert_eq!(present(property(&schema, "bounded"))["minProperties"], 1);
    assert!(present(property(&schema, "plain")).get("minProperties").is_none());
    assert!(!accepts(&schema, json!({ "bounded": {} })));
    assert!(accepts(&schema, json!({ "plain": {} })));
}

#[test]
fn a_key_exclusion_that_changes_the_body_bound_inlines_that_use_only() {
    let (_dir, root) = temp_root();
    std::fs::write(
        root.join("types.yaml"),
        "kind: schema\ntypes:\n    entry: \"{ value: string, note: string }(max-keys(1))\"\n",
    )
    .expect("write types");
    let schema = resolved(
        &root,
        "ordinary: entry@./types.yaml\nannotated: entry(uncounted-keys(note))@./types.yaml\n",
    );
    assert_eq!(defs(&schema), ["entry"]);
    assert_eq!(refs_to(&schema, "entry"), 1, "only `ordinary` is a reference");
    assert_eq!(present(property(&schema, "annotated"))["type"], "object");
    let both = json!({ "value": "v", "note": "n" });
    assert!(accepts(&schema, json!({ "annotated": both })));
    assert!(!accepts(&schema, json!({ "ordinary": both })));
    assert!(accepts(&schema, json!({ "ordinary": { "value": "v" } })));

    // Repeating the body's exclusion beside a key bound is copied too, so the
    // use's `min-keys` and the body's `max-keys` count one scope.
    std::fs::write(
        root.join("types.yaml"),
        "kind: schema\ntypes:\n    entry: \"{ value: string, note: string }(max-keys(1); uncounted-keys(note))\"\n",
    )
    .expect("rewrite types");
    let same = resolved(&root, "ordinary: entry@./types.yaml\nrepeated: entry(uncounted-keys(note); min-keys(1))@./types.yaml\n");
    assert_eq!(refs_to(&same, "entry"), 1, "only `ordinary` is a reference");
    assert!(accepts(&same, json!({ "repeated": both })));
    assert!(!accepts(&same, json!({ "repeated": { "note": "n" } })));
}

#[test]
fn a_key_exclusion_beside_an_alias_use_keeps_the_alias_reference() {
    let (_dir, root) = temp_root();
    std::fs::write(
        root.join("types.yaml"),
        "kind: schema\ntypes:\n    entry: \"{ value: string, note: string }(max-keys(1))\"\n    alias: entry\n",
    )
    .expect("write types");
    let schema = resolved(&root, "plain: alias@./types.yaml\nannotated: entry(uncounted-keys(note))@./types.yaml\n");
    assert_eq!(defs(&schema), ["entry", "alias"]);
    assert_eq!(typed(&schema), defs(&schema));
    assert_eq!(referenced_key(&schema, "plain").name, "alias");
    assert_eq!(present(property(&schema, "annotated"))["type"], "object");
    let both = json!({ "value": "v", "note": "n" });
    assert!(accepts(&schema, json!({ "annotated": both })));
    assert!(!accepts(&schema, json!({ "plain": both })));
}

#[test]
fn an_alias_used_with_an_unrepresentable_postfix_inlines_through_to_the_body() {
    let (_dir, root) = temp_root();
    std::fs::write(
        root.join("types.yaml"),
        "kind: schema\ntypes:\n    entry: \"{ value: string, note: string }(max-keys(1))\"\n    alias: entry\n",
    )
    .expect("write types");
    let schema = resolved(
        &root,
        "x: alias@./types.yaml\ny: alias(uncounted-keys(note))@./types.yaml\nz: entry@./types.yaml\n\
         w: [\"alias@./types.yaml\", number]\n",
    );
    assert_eq!(defs(&schema), ["entry", "alias"]);
    assert_eq!(present(property(&schema, "y"))["type"], "object", "the whole alias chain is inlined");
    let both = json!({ "value": "v", "note": "n" });
    assert!(accepts(&schema, json!({ "y": both })));
    for name in ["x", "z", "w"] {
        assert!(!accepts(&schema, json!({ name: both })), "{name}");
        assert!(accepts(&schema, json!({ name: { "value": "v" } })), "{name}");
    }
    assert!(accepts(&schema, json!({ "w": 3 })));
}

#[test]
fn when_every_use_inlines_no_definition_is_emitted() {
    let (_dir, root) = temp_root();
    let schema = resolved(
        &root,
        "entry: \"{ value: string, note: string }(max-keys(1))\"\n\
         a: entry(uncounted-keys(note))\nb: entry(uncounted-keys(value))\n",
    );
    assert!(schema.json_schema.get("$defs").is_none());
    assert!(schema.definitions.is_empty());
    assert!(accepts(&schema, json!({ "a": { "value": "v", "note": "n" }, "b": { "value": "v", "note": "n" } })));

    // A single use, and uses through an alias, that each inline leave neither
    // the alias nor its target behind.
    std::fs::write(
        root.join("types.yaml"),
        "kind: schema\ntypes:\n    entry: \"{ value: string, note: string }(max-keys(1))\"\n    alias: entry\n",
    )
    .expect("write types");
    for text in [
        "a: entry(uncounted-keys(note))@./types.yaml\n",
        "a: alias(uncounted-keys(note))@./types.yaml\n",
        "a: alias(uncounted-keys(note))@./types.yaml\nb: entry(uncounted-keys(value))@./types.yaml\n",
    ] {
        let schema = resolved(&root, text);
        assert!(schema.json_schema.get("$defs").is_none(), "{text}");
        assert!(schema.definitions.is_empty(), "{text}");
        assert!(accepts(&schema, json!({ "a": { "value": "v", "note": "n" } })), "{text}");
        assert!(!accepts(&schema, json!({ "a": { "value": "v", "note": "n", "extra": 1 } })), "{text}");
    }
}

#[test]
fn a_conflicting_bound_keeps_its_typed_error_and_inherited_first_origins() {
    let (_dir, root) = temp_root();
    let error = resolve(
        &root,
        "entry: \"{ a: string, b: string }(max-keys(1))\"\nwide: entry(min-keys(2))\nplain: entry\n",
    )
    .expect_err("min-keys(2) contradicts the body's max-keys(1)");
    let SchemaError::ConstraintConflict { kind, constraints, .. } = &error else {
        panic!("expected ConstraintConflict, got {error:?}");
    };
    assert_eq!(*kind, SchemaConstraintConflictKind::Bounds);
    let participants: Vec<(Constraint, String)> = constraints
        .iter()
        .map(|participant| (participant.constraint.clone(), participant.origin.path.to_string()))
        .collect();
    assert_eq!(participants[0].0, Constraint::MaxKeys(1), "{participants:?}");
    assert!(participants[0].1.starts_with("entry"), "the inherited declaration leads: {participants:?}");
    assert_eq!(participants[1], (Constraint::MinKeys(2), "wide".to_string()));
    let message = error.to_string();
    for participant in constraints {
        assert!(message.contains(&participant.constraint.diagnostic_excerpt()), "{message}");
    }
}

#[test]
fn a_default_conflict_is_reported_through_a_shared_list() {
    let (_dir, root) = temp_root();
    let error = resolve(
        &root,
        "rows: \"{ n: string }[](default([]))\"\na: \"rows(default([1]))\"\nb: rows\n",
    )
    .expect_err("two different defaults for one use");
    assert!(matches!(&error, SchemaError::ConstraintConflict { .. }), "{error:?}");
}

#[test]
fn context_dependent_union_bodies_stay_inlined() {
    let (_dir, root) = temp_root();
    // A second suggestion reached through a union arm is still counted.
    let error = resolve(
        &root,
        "choice: [\"string(suggest(a, b))\", \"{ n: string }\"]\nx: [choice, \"number(suggest(1))\"]\ny: choice\n",
    )
    .expect_err("two suggestions in one property");
    assert!(error.to_string().contains("at most one `suggest`"), "{error}");

    // An optional `file` alternative tolerates the empty string only where
    // the use is optional.
    let files = resolved(&root, "asset: [file, \"{ path: string }\"]\nloose: asset\nstrict: asset(required)\n");
    assert!(defs(&files).is_empty(), "{:?}", defs(&files));
    let tolerates_empty = |name: &str| property(&files, name).to_string().contains(r#"{"const":""}"#);
    assert!(tolerates_empty("loose"));
    assert!(!tolerates_empty("strict"));

    // A nullable union accepts a written `null` at each use, while a
    // `required` use still demands the key.
    let nullable = resolved(&root, "maybe: [null, \"{ n: string }\"]\na: maybe(required)\nb: maybe\n");
    assert!(defs(&nullable).is_empty(), "{:?}", defs(&nullable));
    assert_eq!(nullable.json_schema["required"], json!(["a"]));
    assert!(accepts(&nullable, json!({ "a": null, "b": { "n": "x" } })));
    assert!(!accepts(&nullable, json!({ "b": null })));
}

#[test]
fn a_callable_in_a_shared_body_is_rejected_at_a_use() {
    let (_dir, root) = temp_root();
    std::fs::write(
        root.join("types.yaml"),
        "kind: schema\ntypes:\n  holder: \"{ run: function(parameters(x: string); returns(string)) }\"\n",
    )
    .expect("write types");
    let error = resolve(&root, "a: holder@./types.yaml\nb: holder@./types.yaml\n")
        .expect_err("a function type cannot type a value");
    let SchemaError::Convert { property, message, .. } = &error else {
        panic!("expected a conversion error, got {error:?}");
    };
    assert!(message.contains("function"), "{message}");
    assert!(property.starts_with("a."), "the first use names the place: {property}");
}

/// The library text of a chain `t0 → t1 → … → t{length - 1}` whose last
/// link is an object; with `shared`, each link writes its successor twice.
/// Every link is stored either way.
fn chain(length: usize, shared: bool) -> String {
    let mut text = String::new();
    for index in 0..length - 1 {
        let next = index + 1;
        if shared {
            text.push_str(&format!("t{index}: \"{{ a: t{next}, b: t{next} }}\"\n"));
        } else {
            text.push_str(&format!("t{index}: \"{{ a: t{next} }}\"\n"));
        }
    }
    text.push_str(&format!("t{}: \"{{ leaf: string }}\"\n", length - 1));
    text
}

#[test]
fn storing_definitions_keeps_the_import_depth_limit() {
    let (_dir, root) = temp_root();
    // 32 frames is the deepest chain expansion admits.
    let library = |length: usize, shared: bool| {
        let types: String = chain(length, shared).lines().map(|line| format!("  {line}\n")).collect();
        std::fs::write(root.join("types.yaml"), format!("kind: schema\ntypes:\n{types}")).expect("write types");
    };
    for shared in [false, true] {
        library(32, shared);
        let accepted = resolved(&root, "root: t0@./types.yaml\n");
        let expected: Vec<String> = (0..32).rev().map(|index| format!("t{index}")).collect();
        assert_eq!(defs(&accepted), expected, "shared: {shared}: the deepest link is reached first");
        assert_eq!(typed(&accepted), expected, "shared: {shared}");
        assert_eq!(referenced_key(&accepted, "root").name, "t0");
        library(33, shared);
        let error = resolve(&root, "root: t0@./types.yaml\n").expect_err("one link past the limit");
        assert!(
            matches!(&error, SchemaError::ImportCycle { chain } if chain.contains("exceeded 32 levels")),
            "shared: {shared}: {error:?}"
        );
    }
}

#[test]
fn shared_output_is_deterministic() {
    let (_dir, root) = temp_root();
    let text = format!("{ENTRY}pair: \"{{ left: entry, right: entry }}\"\na: pair\nb: pair\nc: entry\n");
    let first = resolved(&root, &text);
    let second = resolved(&root, &text);
    assert_eq!(first.json_schema.to_string(), second.json_schema.to_string());
    assert_eq!(format!("{:?}", first.definitions), format!("{:?}", second.definitions));
    // First reached first: `pair`'s body reaches `entry` before `pair` is
    // stored.
    assert_eq!(defs(&first), ["entry", "pair"]);
    assert_eq!(typed(&first), defs(&first));
}
