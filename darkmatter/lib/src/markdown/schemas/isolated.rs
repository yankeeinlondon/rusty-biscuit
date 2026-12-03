//! The top-level frontmatter keys a schema marks `isolated`: keys a parent
//! document never passes to a child implicitly (transclusion, nested
//! composition, a host's caller → callee hop). An explicit overlay still
//! reaches them.
//!
//! Isolation is sticky: a key is isolated when **any** layer declaring it
//! marks it, so a higher layer that redeclares a key without the marker never
//! un-isolates it. The keys are therefore read from each layer before the
//! merge replaces or prunes its declarations, never from the merged schema.

use std::collections::BTreeSet;
use std::sync::{Arc, OnceLock};

use serde_json::Value;
use simplified_schema::{DARKMATTER_ISOLATED_KEYWORD, SchemaArm, SchemaRoot};

/// How deep root composition (`anyOf`/`oneOf`/`allOf`) and local `$ref`
/// hops are followed in a raw JSON Schema, so a hostile one cannot loop.
const MAX_DEPTH: usize = 16;

/// The isolated keys of Darkmatter's shipped baseline (`fm.yaml`), read once
/// per process.
///
/// Darkmatter's own transclusion unions these with a document's effective
/// keys whether or not the baseline schema is configured, so the baseline's
/// processing controls (`prologue`, `ctx`, `$schema`, …) never reach a child
/// implicitly.
#[must_use]
pub fn darkmatter_baseline_isolated_keys() -> &'static Arc<BTreeSet<String>> {
    static KEYS: OnceLock<Arc<BTreeSet<String>>> = OnceLock::new();
    KEYS.get_or_init(|| Arc::new(isolated_keys_in_json(super::darkmatter_base_json_schema_ref())))
}

/// The top-level properties `schema` marks isolated, across every arm of a
/// root `anyOf`/`oneOf`/`allOf`, following local `$ref`s.
#[must_use]
pub fn isolated_keys_in_json(schema: &Value) -> BTreeSet<String> {
    let mut keys = BTreeSet::new();
    collect_object(schema, schema, 0, &mut keys);
    keys
}

fn collect_object(root: &Value, object: &Value, depth: usize, keys: &mut BTreeSet<String>) {
    if depth > MAX_DEPTH {
        return;
    }
    let Some(map) = object.as_object() else { return };
    if let Some(target) = map.get("$ref").and_then(Value::as_str).and_then(|reference| local_ref(root, reference)) {
        collect_object(root, target, depth + 1, keys);
    }
    if let Some(properties) = map.get("properties").and_then(Value::as_object) {
        for (key, property) in properties {
            if property_is_isolated(root, property, 0) {
                keys.insert(key.clone());
            }
        }
    }
    for composition in ["anyOf", "oneOf", "allOf"] {
        for arm in map.get(composition).and_then(Value::as_array).into_iter().flatten() {
            collect_object(root, arm, depth + 1, keys);
        }
    }
}

fn property_is_isolated(root: &Value, property: &Value, depth: usize) -> bool {
    if depth > MAX_DEPTH {
        return false;
    }
    let Some(map) = property.as_object() else { return false };
    if map.get(DARKMATTER_ISOLATED_KEYWORD) == Some(&Value::Bool(true)) {
        return true;
    }
    map.get("$ref")
        .and_then(Value::as_str)
        .and_then(|reference| local_ref(root, reference))
        .is_some_and(|target| property_is_isolated(root, target, depth + 1))
}

/// The `#/$defs/<name>` or `#/definitions/<name>` target of `reference`.
fn local_ref<'a>(root: &'a Value, reference: &str) -> Option<&'a Value> {
    let pointer = reference.strip_prefix('#')?;
    if pointer.is_empty() {
        return None;
    }
    root.pointer(pointer)
}

/// The top-level properties an unresolved (template) `root` marks isolated,
/// across every inline arm of a root union.
#[must_use]
pub fn isolated_keys_in_root(root: &SchemaRoot) -> BTreeSet<String> {
    let shapes: Vec<&simplified_schema::SchemaShape> = match root {
        SchemaRoot::Single(shape) => vec![shape],
        SchemaRoot::Union(arms) => arms
            .iter()
            .filter_map(|arm| match arm {
                SchemaArm::Inline(shape) => Some(shape),
                SchemaArm::FileRef(_) => None,
            })
            .collect(),
    };
    shapes
        .into_iter()
        .flat_map(|shape| shape.properties.iter())
        .filter(|(_, def)| def.is_isolated())
        .map(|(key, _)| key.clone())
        .collect()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn marked_properties_are_read_through_root_arms_and_local_refs() {
        let schema = json!({
            "type": "object",
            "$defs": { "ctl": { "type": "string", "x-darkmatter-isolated": true } },
            "properties": {
                "a": { "type": "string", "x-darkmatter-isolated": true },
                "b": { "type": "string" },
                "c": { "$ref": "#/$defs/ctl" },
                "d": { "x-darkmatter-isolated": false }
            },
            "anyOf": [
                { "properties": { "e": { "anyOf": [{ "type": "null" }], "x-darkmatter-isolated": true } } },
                { "properties": { "f": { "type": "number" } } }
            ]
        });
        let keys: Vec<String> = isolated_keys_in_json(&schema).into_iter().collect();
        assert_eq!(keys, ["a", "c", "e"]);
    }

    #[test]
    fn a_self_referencing_schema_terminates() {
        let schema = json!({
            "$ref": "#",
            "$defs": { "loop": { "$ref": "#/$defs/loop" } },
            "properties": { "x": { "$ref": "#/$defs/loop" } }
        });
        assert!(isolated_keys_in_json(&schema).is_empty());
    }

    #[test]
    fn the_baseline_isolates_its_sixteen_processing_controls_and_no_partial_key() {
        let keys = darkmatter_baseline_isolated_keys();
        for key in [
            "$schema",
            "last_updated",
            "content_policy",
            "hash",
            "style",
            "change",
            "ctx",
            "prologue",
            "epilogue",
            "ignore_invalid",
            "interpolate_code_blocks",
            "initialize",
            "composed",
            "failed",
            "cancelled",
            "finalize",
        ] {
            assert!(keys.contains(key), "{key} should be isolated by the baseline");
        }
        for key in ["replace", "title", "description", "tags", "draft", "metadata"] {
            assert!(!keys.contains(key), "{key} must stay inheritable for `::file` partials");
        }
        assert_eq!(keys.len(), 16, "{keys:?}");
        assert!(Arc::ptr_eq(keys, darkmatter_baseline_isolated_keys()));
    }
}
