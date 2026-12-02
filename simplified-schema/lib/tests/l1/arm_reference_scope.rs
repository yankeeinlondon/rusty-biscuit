//! A union arm or default compiled away from its root keeps the reference
//! scope the whole schema had.
//!
//! Each standalone validator carries only the root definitions its
//! `#/$defs/…` pointers reach, so a reference that pointer traversal cannot
//! follow (an anchor, a resource `$id`, a draft-7 `#/definitions/…`
//! pointer, or an anchor reached through a
//! pointed-to definition) must bring the whole table with it.

use serde_json::{Value, json};
use simplified_schema::{SimplifiedSchema, ValidationFailure, ValidationProblem, ValidationProblemCode};

const DRAFT: &str = "https://json-schema.org/draft/2020-12/schema";

/// The Boolean target named by an anchor, a resource ID, and a pointer to a
/// definition that names the anchor.
const BOOLEAN_REFERENCES: [&str; 3] = ["#flag", "urn:example:identified", "#/$defs/via-anchor"];

fn definitions() -> Value {
    json!({
        "flagged": {"$anchor": "flag", "type": "boolean"},
        "identified": {"$id": "urn:example:identified", "type": "boolean"},
        "via-anchor": {"$ref": "#flag"},
        "word": {"type": "string", "minLength": 3},
        "dynamic-word": {"$dynamicAnchor": "word", "type": "string", "minLength": 3},
    })
}

/// Two arms tagged by `kind`; the first holds `anchored` through `reference`.
fn tagged_arms(reference: &str) -> Value {
    json!([
        {
            "type": "object",
            "properties": {"kind": {"const": "a"}, "anchored": {"$ref": reference}},
            "required": ["kind", "anchored"],
        },
        {
            "type": "object",
            "properties": {"kind": {"const": "b"}, "other": {"type": "string"}},
            "required": ["kind", "other"],
        },
    ])
}

fn root_union(reference: &str) -> SimplifiedSchema {
    raw(json!({"$schema": DRAFT, "$defs": definitions(), "anyOf": tagged_arms(reference)}))
}

fn raw(schema: Value) -> SimplifiedSchema {
    SimplifiedSchema::try_from(schema.to_string().as_str()).expect("raw JSON Schema content")
}

#[track_caller]
fn problems(result: Result<simplified_schema::ValidationSuccess<'_>, ValidationFailure>) -> Vec<ValidationProblem> {
    match result {
        Err(ValidationFailure::InvalidData { problems }) => problems,
        other => panic!("expected invalid data, got {other:?}"),
    }
}

#[test]
fn a_root_arm_reaching_its_target_by_anchor_or_resource_validates_strictly_and_softly() {
    for reference in BOOLEAN_REFERENCES {
        let schema = root_union(reference);
        let valid = json!({"kind": "a", "anchored": true});
        assert!(schema.validate_strict(&valid).is_ok(), "{reference}: strict accepts");
        assert!(schema.validate_soft(&valid).is_ok(), "{reference}: soft accepts");

        let invalid = json!({"kind": "a", "anchored": {"not": "a flag"}});
        for found in [problems(schema.validate_strict(&invalid)), problems(schema.validate_soft(&invalid))] {
            assert!(
                found
                    .iter()
                    .any(|problem| problem.path == "/anchored" && problem.code == ValidationProblemCode::TypeMismatch),
                "{reference}: expected a type problem at /anchored, got {found:?}"
            );
        }
    }
}

#[test]
fn a_nested_tagged_union_reports_only_the_selected_arm_reaching_its_target_by_anchor_or_resource() {
    for reference in BOOLEAN_REFERENCES {
        let schema = raw(json!({
            "$schema": DRAFT,
            "$defs": definitions(),
            "type": "object",
            "properties": {"node": {"anyOf": tagged_arms(reference)}},
        }));
        let found = problems(schema.validate_strict(&json!({"node": {"kind": "a", "anchored": {"not": "a flag"}}})));
        assert!(found.iter().any(|problem| problem.path == "/node/anchored"), "{reference}: {found:?}");
        assert!(
            found.iter().all(|problem| problem.path == "/node/anchored"),
            "{reference}: only the selected arm's problem, got {found:?}"
        );
    }
}

#[test]
fn a_default_beside_an_anchor_or_resource_reference_is_applied() {
    for reference in BOOLEAN_REFERENCES {
        let schema = raw(json!({
            "$schema": DRAFT,
            "$defs": definitions(),
            "type": "object",
            "properties": {"anchored": {"$ref": reference, "default": true}},
        }));
        let omitted = json!({});
        let accepted = schema.validate_soft(&omitted).unwrap_or_else(|failure| panic!("{reference}: {failure:?}"));
        assert_eq!(accepted.value["anchored"], json!(true), "{reference}");
        assert!(
            accepted.defaults.iter().any(|default| default.path.to_string() == "anchored"),
            "{reference}: the default is reported, got {:?}",
            accepted.defaults
        );
    }
}

#[test]
fn a_root_arm_reaching_its_target_by_pointer_or_dynamic_reference_keeps_its_constraints() {
    for (reference, keyword) in [("#/$defs/word", "$ref"), ("#word", "$dynamicRef")] {
        let schema = raw(json!({
            "$schema": DRAFT,
            "$defs": definitions(),
            "anyOf": [
                {"type": "object", "properties": {"kind": {"const": "a"}, "named": {keyword: reference}}, "required": ["kind"]},
                {"type": "object", "properties": {"kind": {"const": "b"}}, "required": ["kind"]},
            ],
        }));
        let valid = json!({"kind": "a", "named": "long enough"});
        assert!(schema.validate_strict(&valid).is_ok(), "{reference}: strict accepts");
        assert!(schema.validate_soft(&valid).is_ok(), "{reference}: soft accepts");

        let short = json!({"kind": "a", "named": "ab"});
        for found in [problems(schema.validate_strict(&short)), problems(schema.validate_soft(&short))] {
            assert!(
                found.iter().any(|problem| problem.path == "/named"
                    && problem.code == ValidationProblemCode::ConstraintViolation
                    && problem.message.contains("shorter than 3")),
                "{reference}: expected the length constraint at /named, got {found:?}"
            );
        }
    }
}

#[test]
fn a_default_beside_a_dynamic_reference_is_applied() {
    let schema = raw(json!({
        "$schema": DRAFT,
        "$defs": definitions(),
        "type": "object",
        "properties": {"named": {"$dynamicRef": "#word", "default": "long enough"}},
    }));
    let omitted = json!({});
    let accepted = schema.validate_soft(&omitted).unwrap_or_else(|failure| panic!("{failure:?}"));
    assert_eq!(accepted.value["named"], json!("long enough"));
    assert!(accepted.defaults.iter().any(|default| default.path.to_string() == "named"), "{:?}", accepted.defaults);
}

#[test]
fn a_root_arm_reaching_a_draft_7_definition_validates_strictly_and_softly() {
    let schema = raw(json!({
        "$schema": DRAFT,
        "definitions": {"flag": {"type": "boolean"}},
        "anyOf": tagged_arms("#/definitions/flag"),
    }));
    let valid = json!({"kind": "a", "anchored": true});
    assert!(schema.validate_strict(&valid).is_ok(), "strict accepts");
    assert!(schema.validate_soft(&valid).is_ok(), "soft accepts");
    let invalid = json!({"kind": "a", "anchored": {"not": "a flag"}});
    let found = problems(schema.validate_strict(&invalid));
    assert!(
        found.iter().any(|problem| problem.path == "/anchored" && problem.code == ValidationProblemCode::TypeMismatch),
        "expected a type problem at /anchored, got {found:?}"
    );
}
