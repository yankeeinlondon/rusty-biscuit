//! The canonical Sequence Plus reserved-key catalog.
//!
//! A sequence step object carries three kinds of keys at once: the authored
//! executable (`prompt`/`shell`/…), the executable's options (`with`,
//! `timeout`, …), and arbitrary authored *state*. Every layer that inspects a
//! step — normalization (authored-state collisions), user setters/`with`, and
//! the runtime `set` side effect — must agree on which names are off-limits as
//! state. That agreement lives here so the three call sites cannot drift.
//!
//! See `claudine/features/2026-07-11-sequence-plus/spec.md` → *Reserved step
//! keys* and *Execution Architecture* for the ratified contract.

use std::collections::HashMap;
use std::sync::LazyLock;

use serde_json::Value;
use simplified_schema::validation::{KEY_ADVICE_SCOPE_ANNOTATION, KeyAdviceScope};

use super::model::ExecutableField;

/// The eight mutually-exclusive executable fields. Exactly one may appear on a
/// task; a step may carry zero (it runs the document body) or one.
pub const EXECUTABLE_KEYS: &[&str] =
    &["compose", "inline-compose", "prompt", "shell", "side_effect", "group", "task", "sequence"];

/// Optional task fields that live alongside an executable and are consumed as
/// task configuration, never as authored state.
///
/// `with` carries a callee's defined values, `default-values` its fallback
/// values, and `when` is every task's guard; a step using any of those names
/// gets the option, never step data. `params`
/// is not an option, so a step's `params:` is ordinary data (`seq.params`).
/// `loop` is an inline nested sequence's loop;
/// [`super::grammar::validate_task_grammar`] rejects it on every other task
/// before options are partitioned.
///
/// `$schema`, `$state`, and `template` are an inline nested sequence's own
/// declarations ([`SEQUENCE_DECLARATION_KEYS`] plus its check-only `$schema`);
/// they are extracted as options so a parent never reads them as step data,
/// and [`super::declarations`] refuses them beside any other source.
pub const TASK_OPTION_KEYS: &[&str] = &[
    "name", "with", "default-values", "timeout", "operation", "flow", "when", "loop",
    "initialize", "start", "success", "failure", "blocked", "cancelled", "finalize",
    "$schema", "$state", "template",
];

/// The declarations a sequence owner carries beside its inline list: the
/// step-state schema, the template defaults, and the fallback values a task
/// or container hands its callee (`default-values`).
///
/// They describe the plan, never a value, so no value route may write them:
/// not a step's state, a template default, a sequence setter, a prompt task's
/// `with:`, or a runtime `set` during sequence execution
/// ([`is_declaration_write`]). Root `$schema` is not one of them: it is the
/// document schema and follows the ordinary document rules.
pub const SEQUENCE_DECLARATION_KEYS: &[&str] = &["$state", "template", "default-values"];

/// Fields generated onto every `step_state`. Authors may declare them in a
/// `$state` schema with `generated`, but may never provide or override a
/// value.
pub const GENERATED_STATE_KEYS: &[&str] =
    &["id", "sequence_id", "is_first", "is_last", "index", "count", "run_id", "previous", "next", "outputs"];

/// Read-only lexical roots; explicit `fm.*` remains authored frontmatter.
pub const ROOT_OVERLAY_KEYS: &[&str] = &["seq", "group", "loop"];

/// The overlay keys whose object values render their `name` field in inline
/// string context (`{{seq}}` → the state's name), while whole-value spans and
/// dotted paths keep the typed object. Passed to Darkmatter compose as the
/// name-coercion key set (spec → *Referencing Sequence States*).
pub const NAME_COERCION_KEYS: &[&str] = &["seq", "seq.previous", "seq.next"];

/// Whether `key` is one of the six executable fields.
pub fn is_executable_key(key: &str) -> bool {
    EXECUTABLE_KEYS.contains(&key)
}

/// Whether `key` is a task-option field.
pub fn is_task_option_key(key: &str) -> bool {
    TASK_OPTION_KEYS.contains(&key)
}

/// Whether `key` is forbidden as an *authored state* key: a generated state
/// field, a root overlay key, or a sequence declaration. Executable and
/// task-option keys are excluded here — they are extracted as the task, not
/// rejected — so this is the exact predicate for "an arbitrary state key
/// collides with a reserved name".
pub fn is_reserved_state_key(key: &str) -> bool {
    GENERATED_STATE_KEYS.contains(&key)
        || ROOT_OVERLAY_KEYS.contains(&key)
        || SEQUENCE_DECLARATION_KEYS.contains(&key)
}

/// The declaration a value write would replace, if any: `key` itself or the
/// root of a dotted (`template.desc`) or indexed (`$state[0]`) destination.
///
/// The one predicate behind every value route's refusal (sequence setters,
/// `with:`, runtime `set`), so a route cannot write a declaration through a
/// nested path the others refuse.
pub fn declaration_written_by(key: &str) -> Option<&'static str> {
    SEQUENCE_DECLARATION_KEYS.iter().copied().find(|declaration| {
        key.strip_prefix(declaration)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with('.') || rest.starts_with('['))
    })
}

/// Whether writing `key` would replace a sequence declaration
/// ([`declaration_written_by`]).
pub fn is_declaration_write(key: &str) -> bool {
    declaration_written_by(key).is_some()
}

/// Options meaningful for this executable, including options it can take
/// when it owns an inline list. Admission checks the payload shape as well.
pub fn allowed_task_options(field: ExecutableField) -> &'static [&'static str] {
    static OPTIONS: LazyLock<HashMap<&'static str, Vec<&'static str>>> = LazyLock::new(|| {
        let scope = task_advice_scope();
        scope.cases.keys().map(|key| {
            let options = std::iter::once("name").chain(scope.options(key, true)).collect();
            (key.as_str(), options)
        }).collect()
    });
    &OPTIONS[field.key()]
}

/// Options the selected executable can consume at this site.
pub(super) fn allows_task_option(field: ExecutableField, payload: &Value, key: &str) -> bool {
    key == "name" || task_advice_scope().options(field.key(), payload.is_array()).any(|name| name == key)
}

/// The options `field` takes in one authored form: `inline` for an inline
/// `sequence: [ … ]` list, otherwise the executable's reference or value
/// form. `name` is first; the rest follow the shipped table's order.
pub fn allowed_task_options_for(field: ExecutableField, inline: bool) -> Vec<&'static str> {
    std::iter::once("name").chain(task_advice_scope().options(field.key(), inline)).collect()
}

/// The same placement metadata the CLI and editor use for spelling advice.
fn task_advice_scope() -> &'static KeyAdviceScope {
    static SCOPE: LazyLock<KeyAdviceScope> = LazyLock::new(|| {
        fn scope_node(node: &Value) -> Option<&Value> {
            match node {
                Value::Object(map) => map.get(KEY_ADVICE_SCOPE_ANNOTATION).or_else(|| map.values().find_map(scope_node)),
                Value::Array(items) => items.iter().find_map(scope_node),
                _ => None,
            }
        }

        let node = scope_node(super::removed::sequence_payload()).expect("the shipped sequence task schema has an advice scope");
        serde_json::from_value(node.clone()).expect("the shipped sequence task advice scope is valid")
    });
    &SCOPE
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn advice_places_every_reserved_executable_and_option() {
        let scope = task_advice_scope();
        assert_eq!(scope.cases.keys().map(String::as_str).collect::<Vec<_>>(), EXECUTABLE_KEYS);
        let mut named: Vec<_> = std::iter::once("name")
            .chain(EXECUTABLE_KEYS.iter().flat_map(|selector| scope.options(selector, true)))
            .collect();
        named.sort_unstable();
        named.dedup();
        let mut reserved = TASK_OPTION_KEYS.to_vec();
        reserved.sort_unstable();
        assert_eq!(named, reserved);
    }
}
