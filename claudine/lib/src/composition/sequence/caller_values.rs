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

/// An inline or selected sequence has no installed document schema. Its
/// inline declaration can still isolate values at that container's edges.
pub(super) fn inline_isolation(
    check: Option<&super::declarations::PreparedSequenceSchema>,
) -> std::sync::Arc<BTreeSet<String>> {
    let mut keys = std::sync::Arc::clone(darkmatter::markdown::schemas::darkmatter_baseline_isolated_keys());
    if let Some(check) = check {
        std::sync::Arc::make_mut(&mut keys).extend(check.isolated_keys().cloned());
    }
    keys
}

/// The defined channel overlays the callee's authored state. Defaults reach
/// preparation separately so a callee's authored value can still win.
#[allow(clippy::too_many_arguments)]
pub(super) fn called_layers<'a>(
    inherited: impl Iterator<Item = (&'a String, &'a Value)>,
    explicit: &Map<String, Value>,
    isolated: &BTreeSet<String>,
    origin: &FileResolutionContext,
    caller_origin: &FileResolutionContext,
    parent: Option<&CallerInputLayers>,
    defaults: CallerInputRecords,
    defined: &BTreeSet<String>,
    owner_defaults: Option<&Value>,
) -> CallerInputLayers {
    let mut layers = CallerInputLayers::new(origin.clone());
    let parent_overrides = parent.map(CallerInputLayers::layered_overrides);
    let owner_defaults = owner_defaults.and_then(Value::as_object);
    let mut overrides = LayeredOverrides::default();
    for (key, value) in inherited {
        if isolated.contains(key) || value.is_null() || super::reserved::ROOT_OVERLAY_KEYS.contains(&key.as_str())
            || super::reserved::is_declaration_write(key)
        {
            continue;
        }
        let parent_record = parent.and_then(|parent| parent.caller_input_records.get(key)).filter(|record| !record.raw().is_null());
        let is_fallback = parent.is_some_and(|parent| parent.data_defaults.contains_key(key))
            || owner_defaults.and_then(|values| values.get(key)).is_some_and(|value| !value.is_null());
        // Preparation can coerce a default before the next call reads it.
        if parent_record.is_none() && !defined.contains(key) && is_fallback {
            continue;
        }
        let record = parent_record.filter(|record| {
            parent_overrides.as_ref().and_then(|parent| parent.values().get(key)) == Some(value)
                || record.raw() == value
        });
        let context = record.map_or(caller_origin, CallerInputRecord::origin);
        layers.caller_input_records.insert(key.clone(), CallerInputRecord::new(value.clone(), context.clone()));
        let supplier = parent.and_then(|parent| parent.value_suppliers.get(key).cloned()).or_else(|| {
            parent_overrides.as_ref().and_then(|parent| {
                parent.values().get(key).map(|raw| parent.supplier_for(key, raw))
            })
        });
        if let Some(supplier) = supplier {
            overrides.insert_supplied(OverrideOrigin::Data, key.clone(), value.clone(), supplier);
        } else {
            overrides.insert(OverrideOrigin::Data, key.clone(), value.clone());
        }
    }
    // A runtime write can change fm.model without displacing a pinned model.
    if !isolated.contains("model") && let Some(parent) = parent {
        let pinned = match parent.caller_input_records.get("model") {
            Some(model) => model.is_explicit().then(|| model.clone()),
            None => parent_overrides.as_ref().and_then(|overrides| overrides.values().get("model"))
                .filter(|_| !parent.data_override_keys.contains("model"))
                .map(|model| CallerInputRecord::new(model.clone(), parent.file_resolution_context.clone()).explicit()),
        };
        if let Some(model) = pinned {
            layers.caller_input_records.insert("model".into(), model);
        }
    }
    overrides.extend(&LayeredOverrides::task_with(explicit));
    for (key, value) in explicit {
        layers.caller_input_records.insert(key.clone(), CallerInputRecord::new(value.clone(), origin.clone()).explicit());
    }
    layers.data_defaults = defaults.into_iter().filter(|(key, _)| !isolated.contains(key)).collect();
    layers.set_layered_overrides(overrides);
    layers
}
