//! Caller values for a document reached through a sequence.

use std::collections::BTreeSet;

use biscuit_file::FileResolutionContext;
use serde_json::{Map, Value};

use crate::composition::{CallerInputLayers, LayeredOverrides};

/// Apply document inheritance at the call edge. Explicit task inputs and
/// invocation setters keep their own origins and can set isolated keys.
pub(super) fn called_layers<'a>(
    inherited: impl Iterator<Item = (&'a String, &'a Value)>,
    explicit: &Map<String, Value>,
    isolated: &BTreeSet<String>,
    origin: &FileResolutionContext,
    invocation: Option<&CallerInputLayers>,
) -> CallerInputLayers {
    let inherited = inherited
        .filter(|(key, _)| !isolated.contains(*key))
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect::<Map<_, _>>();
    let mut supplied = inherited.clone();
    supplied.extend(explicit.clone());
    let mut layers = CallerInputLayers::from_caller_overrides(Some(Value::Object(supplied)), origin.clone());
    let mut overrides = LayeredOverrides::data(Some(&Value::Object(inherited)));
    overrides.extend(&LayeredOverrides::task_with(explicit));
    if let Some(invocation) = invocation {
        let setters = invocation.layered_overrides();
        for (key, value) in setters.values() {
            if invocation.data_override_keys.contains(key) && !invocation.caller_input_records.contains_key(key) {
                continue;
            }
            if let Some(supplier) = setters.suppliers().get(key) {
                overrides.insert_supplied(setters.origin_of(key), key.clone(), value.clone(), supplier.clone());
            } else {
                overrides.insert(setters.origin_of(key), key.clone(), value.clone());
            }
        }
        layers.caller_input_records.extend(invocation.caller_input_records.clone());
    }
    layers.set_layered_overrides(overrides);
    layers
}
