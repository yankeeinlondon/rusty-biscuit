//! `schema._coverage_anchor`, its helpers, `validate_anchor_input`, and
//! `policy_digest`, ported.

use std::collections::HashSet;

use crate::canonical::python::repr_string;
use crate::canonical::{Json, JsonString, Object, canonical, identity};

use super::coverage::{entry_components, read_component_coverage};
use super::fields::{
    ANCHOR_INPUT_ENTRY_FIELDS, ANCHOR_INPUT_FIELDS, ANCHOR_INPUT_SCHEMA_VERSION, ANCHOR_MODES, ANCHOR_REASON_SHAPES,
    ANCHOR_REASONS, ANCHOR_SOURCE_DIGESTS, ANCHOR_SOURCE_KINDS, BUILD_FIELDS, CELL_FIELDS,
    CERTIFICATION_ANCHOR_FIELDS, COVERAGE_SOURCE_FIELDS, ENVIRONMENTS, EVENTS, Fields,
    GATES, INHERITED_PROBE_FIELDS, PACKAGE_FIELDS,
};
use super::support::{
    array, eq, hex, is, is_in, is_none, is_version, key_set_is, member, nonempty_str, object, positive_int, r,
    repr_tuple, rs, sha, shape, st, text,
};

/// `(package, gate)` of a dict cell, as `(cell.get("package"), cell.get("gate"))`.
fn cell_key(cell: &Object) -> (Option<&Json>, Option<&Json>) {
    (cell.get("package"), cell.get("gate"))
}

fn key_in(keys: &[(Option<&Json>, Option<&Json>)], key: (Option<&Json>, Option<&Json>)) -> bool {
    keys.iter().any(|known| eq(known.0, key.0) && eq(known.1, key.1))
}

/// `schema._contract_cells`.
pub(super) fn contract_cells(where_: &str, cells: Option<&Json>) -> Vec<String> {
    let Some(cells) = array(cells) else {
        return vec![format!("malformed-receipt: {where_} must be a list")];
    };
    let mut problems = Vec::new();
    let mut keys: HashSet<(&JsonString, &JsonString)> = HashSet::new();
    for cell in cells {
        let well_formed = cell.as_object().filter(|cell| {
            (key_set_is(cell, &["package", "gate", "contract"])
                || key_set_is(cell, &["package", "gate", "contract", "components"]))
                && nonempty_str(cell.get("package"))
                && is_in(cell.get("gate"), GATES)
                && hex(cell.get("contract"), 64, 64)
        });
        let Some(cell) = well_formed else {
            problems.push(format!(
                "malformed-receipt: {where_} entries are exactly {{package, gate, contract}} with a known gate and a \
                 coverage contract digest"
            ));
            return problems;
        };
        let (Some(package), Some(gate)) = (text(cell.get("package")), text(cell.get("gate"))) else {
            continue;
        };
        let label = format!("{where_} {}/{}", package.to_string_lossy(), gate.to_string_lossy());
        if let Err(problem) = entry_components(&label, cell) {
            problems.push(problem);
            return problems;
        }
        if !keys.insert((package, gate)) {
            problems.push(format!(
                "malformed-receipt: {where_} repeats {}/{}",
                package.to_string_lossy(),
                gate.to_string_lossy()
            ));
        }
    }
    problems
}

/// `schema._coverage_anchor`.
pub(super) fn coverage_anchor(
    where_: &str,
    entry: Option<&Json>,
    fields: Fields,
    source_fields: Fields,
    unbound_certified: bool,
) -> Vec<String> {
    let mut problems = shape(where_, entry, fields);
    if !problems.is_empty() {
        return problems;
    }
    let entry = object(entry).expect("shape checked");
    problems.extend(member(&format!("{where_} environment"), entry.get("environment"), ENVIRONMENTS, "unknown-environment"));
    problems.extend(member(&format!("{where_} mode"), entry.get("mode"), ANCHOR_MODES, "malformed-receipt"));
    problems.extend(member(&format!("{where_} reason"), entry.get("reason"), ANCHOR_REASONS, "malformed-receipt"));
    let source = entry.get("source");
    let source_shape = shape(&format!("{where_} source"), source, source_fields);
    let source_valid = source_shape.is_empty();
    problems.extend(source_shape);
    if let Some(source) = object(source).filter(|_| source_valid) {
        problems.extend(member(&format!("{where_} source kind"), source.get("kind"), ANCHOR_SOURCE_KINDS, "malformed-receipt"));
        if !is(source.get("kind"), "none") {
            if !positive_int(source.get("run_id")) {
                problems.push(format!("malformed-receipt: {where_} source run_id must be a positive integer"));
            }
            problems.extend(sha(&format!("{where_} source head"), source.get("head")));
        } else if !is_none(source.get("run_id")) || !is_none(source.get("head")) {
            problems.push(format!(
                "malformed-receipt: {where_} source of kind 'none' carries neither a run_id nor a head"
            ));
        }
        problems.extend(source_digests(&format!("{where_} source"), source, unbound_certified));
    }
    let full = is(entry.get("mode"), "full");
    if full {
        if !is_none(entry.get("anchor")) {
            problems.push(format!(
                "malformed-receipt: {where_} is a full-scope fallback and cannot carry an anchor"
            ));
        }
    } else {
        problems.extend(sha(&format!("{where_} anchor"), entry.get("anchor")));
    }
    let reason = text(entry.get("reason"));
    let implied = reason.and_then(|reason| ANCHOR_REASON_SHAPES.iter().find(|(name, _)| reason == name));
    if let Some((_, (mode, kind))) = implied {
        if !is(entry.get("mode"), mode) {
            problems.push(format!(
                "malformed-receipt: {where_} reason {} implies mode {}, not {}",
                r(entry.get("reason")),
                rs(mode),
                r(entry.get("mode"))
            ));
        }
        if let Some(source) = object(source)
            && !is(source.get("kind"), kind)
        {
            problems.push(format!(
                "malformed-receipt: {where_} reason {} implies a {} source, not {}",
                r(entry.get("reason")),
                rs(kind),
                r(source.get("kind"))
            ));
        }
    }
    for field in ["policy_delta", "inherited_cells", "reopened_cells"] {
        let Some(cells) = array(entry.get(field)) else {
            problems.push(format!("malformed-receipt: {where_} {field} must be a list"));
            continue;
        };
        let malformed = cells.iter().any(|cell| {
            !cell.as_object().is_some_and(|cell| {
                key_set_is(cell, &["package", "gate"]) && text(cell.get("package")).is_some() && is_in(cell.get("gate"), GATES)
            })
        });
        if malformed {
            problems.push(format!(
                "malformed-receipt: {where_} {field} entries are exactly {{package, gate}} with a known gate"
            ));
        }
    }
    let inherited = array(entry.get("inherited_cells"));
    let reopened = array(entry.get("reopened_cells"));
    if full && inherited.is_some_and(|cells| !cells.is_empty()) {
        problems.push(format!("malformed-receipt: {where_} is a full-scope fallback and inherits no cells"));
    }
    if full && reopened.is_some_and(|cells| !cells.is_empty()) {
        problems.push(format!("malformed-receipt: {where_} is a full-scope fallback and reopens no cells"));
    }
    if let (Some(inherited), Some(reopened)) = (inherited, reopened) {
        let inherited: Vec<_> = inherited.iter().filter_map(Json::as_object).map(cell_key).collect();
        if reopened.iter().filter_map(Json::as_object).any(|cell| key_in(&inherited, cell_key(cell))) {
            problems.push(format!("malformed-receipt: {where_} both inherits and reopens a cell"));
        }
    }
    let declares = |name: &str| fields.iter().any(|(known, _)| *known == name);
    if entry.contains("inherited_probe") && declares("inherited_probe") {
        problems.extend(inherited_probe(&format!("{where_} inherited_probe"), entry.get("inherited_probe"), entry));
    }
    if declares("required_cells") {
        let required = entry.get("required_cells");
        let required_shape = contract_cells(&format!("{where_} required_cells"), required);
        let required_valid = required_shape.is_empty();
        problems.extend(required_shape);
        if let Some(required) = array(required).filter(|_| required_valid) {
            if declares("component_coverage") {
                problems.extend(component_coverage(where_, entry, required));
            }
            let known: Vec<_> = required.iter().filter_map(Json::as_object).map(cell_key).collect();
            for field in ["policy_delta", "inherited_cells", "reopened_cells"] {
                let absent = array(entry.get(field)).is_some_and(|cells| {
                    cells.iter().filter_map(Json::as_object).any(|cell| !key_in(&known, cell_key(cell)))
                });
                if absent {
                    problems.push(format!(
                        "malformed-receipt: {where_} {field} names a cell absent from required_cells"
                    ));
                }
            }
        }
    }
    problems
}

/// `schema._component_coverage`: the row's `component_coverage` read
/// against its validated `required_cells`.
fn component_coverage(where_: &str, entry: &Object, required: &[Json]) -> Vec<String> {
    let mut components = std::collections::BTreeMap::new();
    for cell in required.iter().filter_map(Json::as_object) {
        let key = (
            text(cell.get("package")).map(|name| name.to_string_lossy()).unwrap_or_default(),
            text(cell.get("gate")).map(|name| name.to_string_lossy()).unwrap_or_default(),
        );
        if let Ok(Some(map)) = entry_components(where_, cell) {
            components.insert(key, map);
        }
    }
    match read_component_coverage(&format!("{where_} component_coverage"), entry.get("component_coverage"), &components) {
        Ok(_) => Vec::new(),
        Err(problem) => vec![problem],
    }
}

/// `schema._source_digests`.
fn source_digests(where_: &str, source: &Object, unbound_certified: bool) -> Vec<String> {
    let present: Vec<&str> = ANCHOR_SOURCE_DIGESTS.iter().copied().filter(|name| source.contains(name)).collect();
    if present.is_empty() {
        return Vec::new();
    }
    if present.len() != ANCHOR_SOURCE_DIGESTS.len() {
        let missing = ANCHOR_SOURCE_DIGESTS.iter().find(|name| !source.contains(name)).copied().unwrap_or_default();
        return vec![format!("malformed-receipt: {where_} carries {} without {missing}", present[0])];
    }
    let kind = source.get("kind");
    let certified = is(kind, "nightly-certified");
    let mut problems = Vec::new();
    for name in ANCHOR_SOURCE_DIGESTS {
        let value = source.get(name);
        if !certified {
            if !is_none(value) {
                problems.push(format!(
                    "malformed-receipt: {where_} {name} must be null for a {} source, not {}",
                    r(kind),
                    r(value)
                ));
            }
        } else if is_none(value) && unbound_certified {
            continue;
        } else if !hex(value, 64, 64) {
            problems.push(format!(
                "malformed-receipt: {where_} {name} must be 64 lowercase hex digits, not {}",
                r(value)
            ));
        }
    }
    let nulls: Vec<bool> = ANCHOR_SOURCE_DIGESTS.iter().map(|name| is_none(source.get(name))).collect();
    if certified && nulls.iter().any(|null| *null) && !nulls.iter().all(|null| *null) && problems.is_empty() {
        problems.push(format!("malformed-receipt: {where_} digests must be both null or both set"));
    }
    problems
}

/// Python `sorted(values, key=repr)` rendered as a list of tuples.
fn repr_sorted_by_repr(mut rendered: Vec<String>) -> String {
    rendered.sort();
    format!("[{}]", rendered.join(", "))
}

/// `schema._inherited_probe`.
fn inherited_probe(where_: &str, probe: Option<&Json>, entry: &Object) -> Vec<String> {
    let mut problems = shape(where_, probe, INHERITED_PROBE_FIELDS);
    if !problems.is_empty() {
        return problems;
    }
    let probe = object(probe).expect("shape checked");
    let lists: [(&str, Fields, &str); 3] =
        [("packages", PACKAGE_FIELDS, "package"), ("cells", CELL_FIELDS, "package"), ("builds", BUILD_FIELDS, "key")];
    for (name, fields, identifier) in lists {
        let Some(items) = array(probe.get(name)) else {
            problems.push(format!("malformed-receipt: {where_} {name} must be a list"));
            continue;
        };
        for (index, item) in items.iter().enumerate() {
            let mut item_shape = shape(&format!("{where_} {name}[{index}]"), Some(item), fields);
            let fields_of = item.as_object();
            if item_shape.is_empty() && !nonempty_str(fields_of.and_then(|item| item.get(identifier))) {
                item_shape = vec![format!(
                    "malformed-receipt: {where_} {name}[{index}] {identifier} must be a non-empty string"
                )];
            }
            if item_shape.is_empty() && name == "cells" {
                let gate = fields_of.and_then(|item| item.get("gate"));
                if !is_in(gate, GATES) {
                    item_shape = vec![format!(
                        "malformed-receipt: {where_} cells[{index}] gate {} is not a known gate",
                        r(gate)
                    )];
                }
            }
            if !item_shape.is_empty() {
                problems.extend(item_shape);
                break;
            }
        }
    }
    if !problems.is_empty() {
        return problems;
    }
    let objects = |name: &str| -> Vec<&Object> {
        array(probe.get(name)).unwrap_or_default().iter().filter_map(Json::as_object).collect()
    };
    let (cells, packages, builds) = (objects("cells"), objects("packages"), objects("builds"));
    let environment = entry.get("environment");
    let keys: Vec<(&JsonString, &JsonString)> = cells
        .iter()
        .filter_map(|cell| Some((text(cell.get("package"))?, text(cell.get("gate"))?)))
        .collect();
    let mut distinct = keys.clone();
    distinct.sort();
    distinct.dedup();
    if distinct.len() != keys.len() {
        problems.push(format!("malformed-receipt: {where_} cells repeat a package/gate"));
    }
    if let Some(inherited) = array(entry.get("inherited_cells"))
        && inherited.iter().all(|cell| cell.as_object().is_some())
    {
        let mut expected: Vec<(Option<&Json>, Option<&Json>)> = Vec::new();
        for cell in inherited.iter().filter_map(Json::as_object) {
            if !key_in(&expected, cell_key(cell)) {
                expected.push(cell_key(cell));
            }
        }
        let same = distinct.len() == expected.len()
            && distinct.iter().all(|(package, gate)| {
                expected.iter().any(|known| {
                    text(known.0) == Some(*package) && text(known.1) == Some(*gate)
                })
            });
        if !same {
            let found: Vec<String> = distinct
                .iter()
                .map(|(package, gate)| format!("({}, {})", repr_string(package), repr_string(gate)))
                .collect();
            let wanted: Vec<String> = expected.iter().map(|(package, gate)| repr_tuple(&[*package, *gate])).collect();
            problems.push(format!(
                "malformed-receipt: {where_} cells are [{}], but the row inherits {}",
                found.join(", "),
                repr_sorted_by_repr(wanted)
            ));
        }
    }
    for cell in &cells {
        if !eq(cell.get("environment"), environment) {
            problems.push(format!(
                "malformed-receipt: {where_} cell {}/{} is in {}, not the row's {}",
                st(cell.get("package")),
                st(cell.get("gate")),
                r(cell.get("environment")),
                r(environment)
            ));
        }
    }
    let mut named: Vec<&JsonString> = cells.iter().filter_map(|cell| text(cell.get("package"))).collect();
    named.sort();
    named.dedup();
    let recorded: Vec<&JsonString> = packages.iter().filter_map(|record| text(record.get("package"))).collect();
    let mut recorded_set = recorded.clone();
    recorded_set.sort();
    recorded_set.dedup();
    if recorded_set.len() != recorded.len() || recorded_set != named {
        problems.push(format!(
            "malformed-receipt: {where_} packages are {}, but its cells name {}",
            repr_strings(&recorded),
            repr_strings(&named)
        ));
    }
    let mut referenced: Vec<&Json> = Vec::new();
    for cell in &cells {
        if let Some(build) = cell.get("build")
            && !referenced.iter().any(|known| eq(Some(known), Some(build)))
        {
            referenced.push(build);
        }
    }
    let keyed: Vec<&JsonString> = builds.iter().filter_map(|record| text(record.get("key"))).collect();
    let mut keyed_set = keyed.clone();
    keyed_set.sort();
    keyed_set.dedup();
    let same = keyed_set.len() == referenced.len()
        && referenced.iter().all(|build| text(Some(build)).is_some_and(|build| keyed_set.contains(&build)));
    if keyed_set.len() != keyed.len() || !same {
        problems.push(format!(
            "malformed-receipt: {where_} builds are {}, but its cells reference {}",
            repr_strings(&keyed),
            repr_sorted_by_repr(referenced.iter().map(|build| r(Some(build))).collect())
        ));
    }
    problems
}

fn repr_strings(items: &[&JsonString]) -> String {
    let items: Vec<String> = items.iter().map(|item| repr_string(item)).collect();
    format!("[{}]", items.join(", "))
}

/// Every reason `document` is not a valid anchor input for the planner
/// (`schema.validate_anchor_input`).
pub fn validate_anchor_input(document: &Json) -> Vec<String> {
    if let Some(version) = document.as_object().and_then(|document| document.get("schema_version"))
        && !is_version(Some(version), ANCHOR_INPUT_SCHEMA_VERSION)
    {
        return vec![format!(
            "unknown-schema-version: anchor input is version {}, this tool reads {ANCHOR_INPUT_SCHEMA_VERSION}",
            r(Some(version))
        )];
    }
    let mut problems = shape("anchor input", Some(document), ANCHOR_INPUT_FIELDS);
    if !problems.is_empty() {
        return problems;
    }
    let Some(entries) = document.as_object().and_then(|document| array(document.get("anchors"))).filter(|entries| !entries.is_empty())
    else {
        return vec!["malformed-receipt: anchor input anchors must be a non-empty list".to_owned()];
    };
    let mut seen: Vec<&Json> = Vec::new();
    let names: Vec<&str> = ANCHOR_INPUT_ENTRY_FIELDS.iter().map(|(name, _)| *name).collect();
    for entry in entries {
        problems.extend(shape("anchor input entry", Some(entry), ANCHOR_INPUT_ENTRY_FIELDS));
        let Some(entry) = entry.as_object().filter(|entry| key_set_is(entry, &names)) else {
            continue;
        };
        let mut shaped = entry.without("covered_cells");
        for name in ["policy_delta", "inherited_cells", "reopened_cells"] {
            shaped.insert(name, Json::Array(Vec::new()));
        }
        problems.extend(coverage_anchor(
            "anchor input entry",
            Some(&Json::Object(shaped)),
            CERTIFICATION_ANCHOR_FIELDS,
            COVERAGE_SOURCE_FIELDS,
            false,
        ));
        let environment = entry.get("environment").unwrap_or(&Json::Null);
        if seen.iter().any(|known| eq(Some(known), Some(environment))) {
            problems.push(format!("malformed-receipt: anchor input names {} twice", r(Some(environment))));
        }
        seen.push(environment);
        let covered = entry.get("covered_cells");
        let certified = is(entry.get("reason"), "certified-ancestor");
        if certified != array(covered).is_some() {
            problems.push(format!(
                "malformed-receipt: anchor input entry {} covered_cells is {} for reason {}",
                r(Some(environment)),
                if certified { "required" } else { "null" },
                r(entry.get("reason"))
            ));
        } else if array(covered).is_some() {
            problems.extend(contract_cells(
                &format!("anchor input entry {} covered_cells", r(Some(environment))),
                covered,
            ));
        }
    }
    problems
}

/// The identity of what schedules one environment's coverage
/// (`schema.policy_digest`): its name and the sorted events that schedule
/// it, every event when it names none.
pub fn policy_digest(environment: &Object) -> String {
    let mut events: Vec<Json> = match array(environment.get("events")) {
        Some(events) if !events.is_empty() => events.to_vec(),
        _ => EVENTS.iter().map(|event| Json::string(event)).collect(),
    };
    events.sort_by(|left, right| super::support::py_cmp(left, right).unwrap_or(std::cmp::Ordering::Equal));
    let mut document = Object::new();
    document.insert("name", environment.get("name").cloned().unwrap_or(Json::Null));
    document.insert("events", Json::Array(events));
    identity(&canonical(&Json::Object(document)))
}
