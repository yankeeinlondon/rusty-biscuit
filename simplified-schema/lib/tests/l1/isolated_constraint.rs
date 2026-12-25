//! The `isolated` property constraint.
//!
//! `isolated` is property metadata: it lowers to `x-darkmatter-isolated: true`
//! on the property's top-level schema in every property form (primitive,
//! list, object, named reference, property union), is lifted above an
//! optional `null` wrapper and a union's arms, and changes neither what
//! validates nor the `required` list. A root `$constraints` and a trigger
//! `match:` refuse it.
//!
//! Boundary: the crate's public API in-process (`SimplifiedSchema`,
//! `parse_trigger_envelope_from_str`). The `disk` module (`feature = "file"`)
//! imports a named union from a real file.

use serde_json::{Map, Value, json};
use simplified_schema::triggers::parse_trigger_envelope_from_str;
use simplified_schema::{DARKMATTER_ISOLATED_KEYWORD, SchemaError, SimplifiedSchema, SimplifiedSchemaError};

#[track_caller]
fn content(text: &str) -> SimplifiedSchema {
    SimplifiedSchema::try_from(text).unwrap_or_else(|error| panic!("loads: {error}\n{text}"))
}

#[track_caller]
fn lowered(text: &str) -> Value {
    content(text)
        .to_json_schema()
        .unwrap_or_else(|error| panic!("lowers: {error}\n{text}"))
        .as_ref()
        .clone()
}

fn properties(schema: &Value) -> &Map<String, Value> {
    schema["properties"].as_object().expect("properties")
}

/// `schema` with every `x-darkmatter-isolated` removed, at any depth.
fn without_isolated(mut schema: Value) -> Value {
    fn strip(value: &mut Value) {
        match value {
            Value::Object(map) => {
                map.shift_remove(DARKMATTER_ISOLATED_KEYWORD);
                map.values_mut().for_each(strip);
            }
            Value::Array(items) => items.iter_mut().for_each(strip),
            _ => {}
        }
    }
    strip(&mut schema);
    schema
}

/// Every path at which `schema` carries `x-darkmatter-isolated`.
fn isolated_paths(schema: &Value) -> Vec<String> {
    fn walk(value: &Value, path: String, out: &mut Vec<String>) {
        match value {
            Value::Object(map) => {
                for (key, child) in map {
                    if key == DARKMATTER_ISOLATED_KEYWORD {
                        assert_eq!(child, &json!(true), "{path}");
                        out.push(path.clone());
                    } else {
                        walk(child, format!("{path}/{key}"), out);
                    }
                }
            }
            Value::Array(items) => {
                for (index, child) in items.iter().enumerate() {
                    walk(child, format!("{path}/{index}"), out);
                }
            }
            _ => {}
        }
    }
    let mut out = Vec::new();
    walk(schema, String::new(), &mut out);
    out
}

const NULL: fn() -> Value = || json!({ "type": "null" });

#[test]
fn primitives_carry_the_keyword_on_the_property_schema() {
    let schema = lowered(
        "$schema:\n\
         \x20 summary: string(isolated) -> Summary\n\
         \x20 title: string(required; isolated)\n\
         \x20 change: any(isolated)\n\
         \x20 composed: null(isolated)\n\
         \x20 kind: literal(sequence; required; isolated)\n\
         \x20 mode: enum(a, b; isolated)\n\
         \x20 spec: file(isolated)\n",
    );
    let props = properties(&schema);
    assert_eq!(
        props["summary"],
        json!({ "anyOf": [NULL(), { "type": "string" }], "description": "Summary", "x-darkmatter-isolated": true })
    );
    assert_eq!(props["title"], json!({ "type": "string", "x-darkmatter-isolated": true }));
    assert_eq!(props["change"], json!({ "x-darkmatter-isolated": true }));
    assert_eq!(props["composed"], json!({ "type": "null", "x-darkmatter-isolated": true }));
    assert_eq!(props["kind"], json!({ "const": "sequence", "x-darkmatter-isolated": true }));
    assert_eq!(props["mode"], json!({ "anyOf": [NULL(), { "enum": ["a", "b"] }], "x-darkmatter-isolated": true }));
    assert_eq!(
        props["spec"],
        json!({
            "anyOf": [NULL(), { "const": "" }, { "type": "string", "format": "darkmatter-file-reference" }],
            "x-darkmatter-isolated": true
        })
    );
    // Only the top level of each property carries it.
    let expected: Vec<String> = props.keys().map(|key| format!("/properties/{key}")).collect();
    assert_eq!(isolated_paths(&schema), expected);
}

#[test]
fn semantic_schema_properties_accept_it() {
    let schema = lowered("$schema:\n  \"$schema\": schema(isolated) -> Document schema\n  \"$state\": schema(isolated)\n");
    for key in ["$schema", "$state"] {
        let property = &properties(&schema)[key];
        assert_eq!(property["x-darkmatter-isolated"], json!(true), "{key}: {property}");
        assert_eq!(property["anyOf"][1]["x-darkmatter-schema"], json!(true), "{key}: {property}");
        assert!(property["anyOf"][1].get(DARKMATTER_ISOLATED_KEYWORD).is_none(), "{key}: {property}");
    }
    assert_eq!(isolated_paths(&schema), ["/properties/$schema", "/properties/$state"]);
}

#[test]
fn lists_carry_it_on_the_list_property_whichever_side_of_brackets() {
    let schema = lowered(
        "types:\n\
         \x20 policy:\n\
         \x20   rule: string\n\
         \x20 step:\n\
         \x20   - string\n\
         \x20   - '{ run: string }'\n\
         $schema:\n\
         \x20 after: string[](isolated)\n\
         \x20 before: string(isolated)[]\n\
         \x20 policies: policy[](min(1); isolated)@this\n\
         \x20 steps: step[](required; isolated)@this\n",
    );
    let props = properties(&schema);
    let strings = json!({ "anyOf": [NULL(), { "type": "array", "items": { "type": "string" } }], "x-darkmatter-isolated": true });
    assert_eq!(props["after"], strings);
    assert_eq!(props["before"], strings);
    // `policy` is stored even though it is used once; the list and its
    // marker stay at the use.
    let policies = &props["policies"];
    assert_eq!(policies["x-darkmatter-isolated"], json!(true));
    assert_eq!(policies["anyOf"][0], NULL());
    assert_eq!(policies["anyOf"][1]["minItems"], json!(1));
    assert_eq!(policies["anyOf"][1]["items"], json!({ "$ref": "#/$defs/policy" }));
    assert_eq!(schema["$defs"]["policy"]["type"], json!("object"));
    assert_eq!(props["steps"]["x-darkmatter-isolated"], json!(true));
    assert_eq!(props["steps"]["type"], json!("array"));
    assert!(schema["required"].as_array().unwrap().contains(&json!("steps")));
    let expected: Vec<String> = props.keys().map(|key| format!("/properties/{key}")).collect();
    assert_eq!(isolated_paths(&schema), expected, "never inside `$defs` or an item");
}

#[test]
fn inline_and_block_objects_lower_identically() {
    let inline = lowered("$schema:\n  guard: '{ enabled: boolean }(isolated)'\n");
    let block = lowered("$schema:\n  guard:\n    enabled: boolean\n    $constraints:\n      isolated: true\n");
    assert_eq!(inline, block);
    let guard = &properties(&inline)["guard"];
    assert_eq!(guard["x-darkmatter-isolated"], json!(true));
    assert_eq!(guard["anyOf"][0], NULL());
    assert_eq!(guard["anyOf"][1]["type"], json!("object"));
    assert_eq!(isolated_paths(&inline), ["/properties/guard"]);

    // Beside `required` in the same block: both reach the property.
    let required = lowered(
        "$schema:\n  guard:\n    enabled: boolean\n    $constraints:\n      required: true\n      isolated: true\n",
    );
    assert_eq!(required["required"], json!(["guard"]));
    assert_eq!(properties(&required)["guard"]["x-darkmatter-isolated"], json!(true));
}

#[test]
fn named_references_carry_it_beside_the_reference() {
    let schema = lowered(
        "types:\n\
         \x20 steps:\n\
         \x20   - string\n\
         \x20   - '{ run: string }'\n\
         \x20 style:\n\
         \x20   color: string\n\
         $schema:\n\
         \x20 sequence: steps(required; isolated)@this -> the steps\n\
         \x20 loop: steps(isolated)@this\n\
         \x20 style: style(isolated)@this\n\
         \x20 plain: style@this\n",
    );
    let props = properties(&schema);
    assert_eq!(
        props["sequence"],
        json!({ "$ref": "#/$defs/steps", "description": "the steps", "x-darkmatter-isolated": true })
    );
    assert_eq!(props["loop"], json!({ "anyOf": [NULL(), { "$ref": "#/$defs/steps" }], "x-darkmatter-isolated": true }));
    assert_eq!(props["style"], json!({ "anyOf": [NULL(), { "$ref": "#/$defs/style" }], "x-darkmatter-isolated": true }));
    assert_eq!(props["plain"], json!({ "anyOf": [NULL(), { "$ref": "#/$defs/style" }] }));
    assert_eq!(schema["required"], json!(["sequence"]));
    assert_eq!(
        isolated_paths(&schema),
        ["/properties/sequence", "/properties/loop", "/properties/style"],
        "a use-site mark never reaches the shared definition"
    );
}

#[test]
fn one_marked_arm_and_every_marked_arm_lower_identically() {
    let one = lowered("$schema:\n  prologue:\n    - string(isolated; default(x))\n    - string[]\n");
    let every = lowered("$schema:\n  prologue:\n    - string(isolated; default(x))\n    - string[](isolated)\n");
    let last = lowered("$schema:\n  prologue:\n    - string(default(x))\n    - string(isolated)[]\n");
    assert_eq!(one, every);
    assert_eq!(one, last);
    assert_eq!(
        properties(&one)["prologue"],
        json!({
            "anyOf": [NULL(), { "type": "string" }, { "type": "array", "items": { "type": "string" } }],
            "default": "x",
            "x-darkmatter-isolated": true
        })
    );
    assert_eq!(isolated_paths(&one), ["/properties/prologue"]);
}

/// A named union marked on its definition's arm, at the use site, or both
/// (the flag is idempotent) lowers to one schema.
#[test]
fn a_definition_arm_and_a_use_site_mark_the_same_property() {
    let lower = |definition_arm: &str, use_site: &str| {
        lowered(&format!(
            "types:\n  choice:\n    - {definition_arm}\n    - number\n$schema:\n  pick: {use_site}\n"
        ))
    };
    let on_definition = lower("string(isolated)", "choice@this");
    let at_use_site = lower("string", "choice(isolated)@this");
    let both = lower("string(isolated)", "choice(isolated)@this");
    assert_eq!(on_definition, at_use_site);
    assert_eq!(on_definition, both);
    assert_eq!(
        properties(&both)["pick"],
        json!({ "anyOf": [NULL(), { "type": "string" }, { "type": "number" }], "x-darkmatter-isolated": true })
    );
    // As one arm of a larger property union, the definition's mark still
    // reaches only the property.
    let nested = lowered("types:\n  choice:\n    - string(isolated)\n    - number\n$schema:\n  pick:\n    - choice@this\n    - boolean\n");
    assert_eq!(isolated_paths(&nested), ["/properties/pick"]);
}

/// A named union flattened into two different property unions contributes
/// its arms at its authored position in each; its object arm is stored once
/// and referenced from both, and the marker on one use stays on that
/// property.
#[test]
fn a_named_union_flattened_into_two_unions_references_its_object_arm_in_place() {
    let text = "types:\n  item: '{ n: string }'\n  named:\n    - string\n    - item\n$schema:\n  first:\n    - named@this\n    \
                - number\n  second:\n    - boolean\n    - named(isolated)@this\n";
    let schema = lowered(text);
    let props = properties(&schema);
    let item = json!({ "$ref": "#/$defs/item" });
    assert_eq!(props["first"], json!({ "anyOf": [NULL(), { "type": "string" }, item, { "type": "number" }] }));
    assert_eq!(
        props["second"],
        json!({ "anyOf": [NULL(), { "type": "boolean" }, { "type": "string" }, item], "x-darkmatter-isolated": true })
    );
    let defs: Vec<&String> = schema["$defs"].as_object().expect("stored definitions").keys().collect();
    assert_eq!(defs, ["item"], "the flattened union itself is not stored");
    assert_eq!(isolated_paths(&schema), ["/properties/second"]);

    let stored = content(text);
    for (value, valid) in [
        (json!({ "first": { "n": "a" }, "second": { "n": "b" } }), true),
        (json!({ "first": 1, "second": true }), true),
        (json!({ "first": "s", "second": "t" }), true),
        (json!({ "first": { "n": 1 } }), false),
        (json!({ "second": { "m": "b" } }), false),
    ] {
        assert_eq!(stored.validate_strict(&value).is_ok(), valid, "{value}");
    }
}

/// Static `required` parity: adding `isolated` everywhere changes nothing
/// but the annotation, and the same documents validate the same way.
#[test]
fn isolated_changes_neither_required_nor_validation() {
    let template = "types:\n\
         \x20 steps:\n\
         \x20   - string\n\
         \x20   - '{ run: string(required) }'\n\
         $schema:\n\
         \x20 title: string(required{i})\n\
         \x20 kind: literal(sequence; required{i})\n\
         \x20 tags: string[](max(2){i})\n\
         \x20 sequence: steps(required{i})@this\n\
         \x20 guard:\n\
         \x20   enabled: boolean(required)\n\
         \x20   $constraints:\n\
         \x20     required: true\n\
         \x20     {block}\n\
         \x20 count:\n\
         \x20   - number(min(0){i})\n\
         \x20   - literal(auto)\n";
    let plain = template.replace("{i}", "").replace("{block}", "");
    let isolated = template.replace("{i}", "; isolated").replace("{block}", "isolated: true");
    let (plain, isolated) = (content(&plain), content(&isolated));
    let plain_json = plain.to_json_schema().unwrap().as_ref().clone();
    let isolated_json = isolated.to_json_schema().unwrap().as_ref().clone();
    assert_eq!(isolated_json["required"], json!(["title", "kind", "sequence", "guard"]));
    assert_eq!(without_isolated(isolated_json), plain_json);

    for value in [
        json!({ "title": "t", "kind": "sequence", "sequence": "a", "guard": { "enabled": true } }),
        json!({ "title": "t", "kind": "sequence", "sequence": { "run": "x" }, "guard": { "enabled": true }, "count": "auto" }),
        json!({ "kind": "sequence", "sequence": "a", "guard": { "enabled": true } }),
        json!({ "title": "t", "kind": "other", "sequence": "a", "guard": { "enabled": true } }),
        json!({ "title": "t", "kind": "sequence", "sequence": {}, "guard": { "enabled": true } }),
        json!({ "title": "t", "kind": "sequence", "sequence": "a", "guard": { "enabled": true }, "tags": ["a", "b", "c"] }),
        json!({ "title": "t", "kind": "sequence", "sequence": "a", "guard": { "enabled": true }, "count": -1 }),
    ] {
        let strict = (plain.validate_strict(&value).is_ok(), isolated.validate_strict(&value).is_ok());
        assert_eq!(strict.0, strict.1, "strict: {value}");
        let soft = (plain.validate_soft(&value).is_ok(), isolated.validate_soft(&value).is_ok());
        assert_eq!(soft.0, soft.1, "soft: {value}");
    }
}

#[test]
fn a_root_constraints_block_refuses_it() {
    let schema = content("$schema:\n  a: string\n  $constraints:\n    isolated: true\n");
    let result = schema.to_json_schema();
    let error = match &result {
        Err(SimplifiedSchemaError::Schema(error)) => error,
        Err(SimplifiedSchemaError::Unprepared(error) | SimplifiedSchemaError::Unresolved(error)) => error.as_ref(),
        other => panic!("expected a schema error, got {other:?}"),
    };
    match error {
        SchemaError::Convert { property, message, .. } => {
            assert_eq!(property, "<root>");
            assert_eq!(message, "`$constraints` key `isolated` is not valid on the root object");
        }
        other => panic!("expected a conversion error, got {other:?}"),
    }
}

#[test]
fn a_trigger_match_refuses_it() {
    let text = "kind: schema-trigger\nmatch:\n  title: string(required; isolated)\n$schema:\n  summary: string\n";
    match parse_trigger_envelope_from_str(text) {
        Err(SchemaError::TriggerForbiddenConstraint { property, constraint, field }) => {
            assert_eq!(property, "title");
            assert_eq!(constraint, "isolated");
            assert_eq!(field, "match.title");
        }
        other => panic!("expected a forbidden constraint, got {other:?}"),
    }
    // Control: the same payload may declare it.
    let payload = "kind: schema-trigger\nmatch:\n  title: string(required)\n$schema:\n  summary: string(isolated)\n";
    assert!(parse_trigger_envelope_from_str(payload).is_ok_and(|envelope| envelope.is_some()));
}

#[test]
fn it_takes_no_arguments() {
    let Err(error) = SimplifiedSchema::try_from("$schema:\n  a: string(isolated(x))\n") else {
        panic!("`isolated(x)` is refused");
    };
    assert!(error.to_string().contains("`isolated` does not take arguments"), "{error}");
}

#[test]
fn export_round_trips_every_spelling() {
    let text = "types:\n\
         \x20 policy:\n\
         \x20   rule: string\n\
         $schema:\n\
         \x20 summary: string(isolated) -> Summary\n\
         \x20 tags: string[](isolated)\n\
         \x20 guard: '{ enabled: boolean }(isolated)'\n\
         \x20 block:\n\
         \x20   enabled: boolean\n\
         \x20   $constraints:\n\
         \x20     required: true\n\
         \x20     isolated: true\n\
         \x20 prologue:\n\
         \x20   - string(isolated)\n\
         \x20   - string[]\n\
         \x20 policies: policy[](min(1); isolated)@this\n";
    let schema = content(text);
    let exported = schema.to_simplified_yaml().expect("exports");
    for expected in [
        "summary: string(isolated) -> Summary\n",
        "tags: string[](isolated)\n",
        "guard:\n        enabled: boolean\n        $constraints:\n            isolated: true\n",
        "block:\n        enabled: boolean\n        $constraints:\n            required: true\n            isolated: true\n",
        "- string(isolated)\n",
        "policies: policy[](min(1);isolated)\n",
    ] {
        assert!(exported.contains(expected), "missing {expected:?} in:\n{exported}");
    }
    let reparsed = content(&exported);
    assert_eq!(
        reparsed.to_json_schema().unwrap().as_ref(),
        schema.to_json_schema().unwrap().as_ref(),
        "the export prepares the same schema:\n{exported}"
    );
    assert_eq!(reparsed.to_simplified_yaml().unwrap(), exported, "a second export is identical");
}

#[cfg(feature = "file")]
mod disk {
    use biscuit_file::FileResolutionContext;
    use serde_json::json;
    use simplified_schema::{SchemaSource, SimplifiedSchema};

    use super::{NULL, isolated_paths};

    /// An imported union reference written as the shipped schemas write it.
    #[test]
    fn an_imported_union_reference_carries_it_and_stays_required() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("sequence.yaml"),
            "kind: schema\ntypes:\n    steps:\n        - string\n        - \"{ run: string }\"\n",
        )
        .unwrap();
        let receiver = dir.path().join("receiver.yaml");
        std::fs::write(
            &receiver,
            "$schema:\n    sequence: steps(required; isolated)@./sequence.yaml -> the steps\n    loop: steps(isolated)@./sequence.yaml\n",
        )
        .unwrap();
        let schema =
            SimplifiedSchema::try_from_yaml(SchemaSource::from(&receiver).bound(FileResolutionContext::new(dir.path())))
                .expect("loads");
        let lowered = schema.to_json_schema().expect("lowers").as_ref().clone();
        let props = &lowered["properties"];
        assert_eq!(props["sequence"]["x-darkmatter-isolated"], json!(true));
        assert_eq!(props["sequence"]["description"], json!("the steps"));
        assert_eq!(props["loop"]["x-darkmatter-isolated"], json!(true));
        assert_eq!(props["loop"]["anyOf"][0], NULL());
        assert_eq!(lowered["required"], json!(["sequence"]));
        assert_eq!(isolated_paths(&lowered), ["/properties/sequence", "/properties/loop"]);
        assert!(schema.validate_strict(&json!({ "sequence": "a" })).is_ok());
        assert!(schema.validate_strict(&json!({ "loop": "a" })).is_err(), "`sequence` stays required");
    }
}
