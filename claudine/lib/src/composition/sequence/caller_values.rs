//! Values that cross a sequence call, with their file-resolution origins.

use std::collections::BTreeSet;

use biscuit_file::FileResolutionContext;
use darkmatter::markdown::compose::{CallerInputRecord, CallerInputRecords, OverrideOrigin};
use serde_json::{Map, Value};

use crate::composition::{CallerInputLayers, LayeredOverrides};

pub(super) fn defaults_at(value: Option<&Value>, origin: &FileResolutionContext) -> CallerInputRecords {
    value.and_then(Value::as_object).into_iter().flatten()
        .filter(|(_, value)| !value.is_null())
        .map(|(key, value)| (key.clone(), CallerInputRecord::new(value.clone(), origin.clone())))
        .collect()
}

pub(super) fn isolated_keys(
    caller: &std::path::Path,
    callee: Option<&crate::composition::ResolvedCompositionSource>,
    context: &FileResolutionContext,
) -> BTreeSet<String> {
    let mut keys = super::source::caller_isolated_keys(caller, &context.for_source(caller)).as_ref().clone();
    if let Some(callee) = callee {
        keys.extend(crate::composition::schema::document_isolated_keys(
            &callee.markdown, &callee.resolved_path, &context.for_source(&callee.resolved_path),
        ).iter().cloned());
    }
    keys
}

/// The defined channel overlays the callee's authored state. Defaults reach
/// preparation separately so a callee's authored value can still win.
pub(super) fn called_layers<'a>(
    inherited: impl Iterator<Item = (&'a String, &'a Value)>,
    explicit: &Map<String, Value>,
    isolated: &BTreeSet<String>,
    origin: &FileResolutionContext,
    parent: Option<&CallerInputLayers>,
    defaults: CallerInputRecords,
) -> CallerInputLayers {
    let mut layers = CallerInputLayers::new(origin.clone());
    let parent_overrides = parent.map(CallerInputLayers::layered_overrides);
    let mut overrides = LayeredOverrides::default();
    for (key, value) in inherited {
        if isolated.contains(key) || value.is_null() {
            continue;
        }
        let parent_record = parent.and_then(|parent| parent.caller_input_records.get(key));
        if parent_record.is_none() && defaults.get(key).is_some_and(|record| record.raw() == value) {
            continue;
        }
        let record = parent_record.filter(|record| {
            parent_overrides.as_ref().and_then(|parent| parent.values().get(key)) == Some(value)
                || record.raw() == value
        });
        let context = record.map_or(origin, CallerInputRecord::origin);
        layers.caller_input_records.insert(key.clone(), CallerInputRecord::new(value.clone(), context.clone()));
        if let Some(supplier) = parent_overrides.as_ref().and_then(|parent| parent.suppliers().get(key)) {
            overrides.insert_supplied(OverrideOrigin::Data, key.clone(), value.clone(), supplier.clone());
        } else {
            overrides.insert(OverrideOrigin::Data, key.clone(), value.clone());
        }
    }
    overrides.extend(&LayeredOverrides::task_with(explicit));
    for (key, value) in explicit {
        layers.caller_input_records.insert(key.clone(), CallerInputRecord::new(value.clone(), origin.clone()));
    }
    layers.data_defaults = defaults.into_iter().filter(|(key, _)| !isolated.contains(key)).collect();
    layers.set_layered_overrides(overrides);
    layers
}
