//! `schema.validate_resolved_plan`, ported.
//!
//! Where the Python raises on a value of the wrong type (iterating an
//! integer, hashing a list), the port skips the rule instead; every input
//! the Python answers with a problem list gets the same list here.
//!
//! One rule set goes beyond the Python: every identity-keyed collection
//! (areas, packages, named environments, cells, and the environment names
//! of `deferred_environments`, `proven_environments`, and
//! `producing_environments`) and every package-name list (`source_packages`,
//! `reverse_dependencies`, an area's `packages`) is refused when it repeats
//! an identity. The records are keyed into maps and sets below, which would
//! otherwise drop the repetition silently and let a projection emit it.

use std::collections::HashSet;

use crate::canonical::python::repr_string;
use crate::canonical::{Json, JsonString, Object};

use super::anchors::coverage_anchor;
use super::builds::build_records;
use super::cells::{cell_backends, cell_consistency};
use super::fields::{
    AREA_FIELDS, CELL_FIELDS, CELL_STATES, CHANGE_CLASSES, COVERAGE_ANCHOR_FIELDS, COVERAGE_SOURCE_FIELDS,
    DEPENDENT_SEAM_FIELDS, ENVIRONMENTS, EVENTS, EXECUTION_PATHS, EXECUTIONS, GATES, HISTORICAL_PLAN_FIELDS,
    OPEN_WORK_REASON, ORIGINS, PACKAGE_FIELDS, REFINED_PLAN_FIELDS, REPORTING_PLAN_FIELDS, RESOLVED_PLAN_FIELDS, TARGET_KINDS,
};
use super::inventory::{change_inventory, rows, skip_policy};
use super::release::{release_comparison, release_scope};
use super::reporting::{reporting, reporting_only_dispatch};
use super::support::{
    PyDict, array, eq, integer, is, is_bool, is_true, is_version, key_set_is, member, nonblank_str, object, py_iter,
    r, sha, shape, st, str_list, strings, text, truthy,
};
use super::{
    EARLIER_PLAN_SCHEMA_VERSION, HISTORICAL_PLAN_SCHEMA_VERSIONS, HISTORICAL_REPORTING_PLAN_SCHEMA_VERSION, MAINTENANCE_PLAN_SCHEMA_VERSIONS,
    PolicyDate, READABLE_PLAN_SCHEMA_VERSIONS, REFINED_PLAN_SCHEMA_VERSIONS, RESOLVED_PLAN_SCHEMA_VERSION, is_reporting_generation, reporting_partner,
};

/// Every reason `document` is not a valid resolved plan, or an empty list.
///
/// `today` is the date an approval's expiry is judged against. `historical`
/// admits the stored generations in [`super::HISTORICAL_PLAN_SCHEMA_VERSIONS`].
/// Each problem begins with its stable code and `:`, in the order
/// `schema.validate_resolved_plan` reports them.
pub fn validate_resolved_plan(document: &Json, today: PolicyDate, historical: bool) -> Vec<String> {
    let mut readable: Vec<u32> = READABLE_PLAN_SCHEMA_VERSIONS.to_vec();
    if historical {
        readable.extend(HISTORICAL_PLAN_SCHEMA_VERSIONS);
    }
    let root = document.as_object();
    let version = root.and_then(|root| root.get("schema_version"));
    // Version before shape: an older generation usually differs in both, and
    // the field check would send the reader after a missing field.
    if let Some(version) = version
        && !readable.iter().any(|known| is_version(Some(version), *known))
    {
        let mut sorted = readable.clone();
        sorted.sort_unstable();
        let listed: Vec<String> = sorted.iter().map(u32::to_string).collect();
        return vec![format!(
            "unknown-schema-version: resolved plan is version {}, this tool writes {RESOLVED_PLAN_SCHEMA_VERSION} \
             and reads {}",
            r(Some(version)),
            listed.join(", ")
        )];
    }
    let generation = readable.iter().copied().find(|known| is_version(version, *known));
    let reporting_generation = generation.is_some_and(is_reporting_generation)
        || (historical && is_version(version, HISTORICAL_REPORTING_PLAN_SCHEMA_VERSION));
    let refined_generation = generation.is_some_and(|generation| REFINED_PLAN_SCHEMA_VERSIONS.contains(&generation));
    let partner = reporting_partner(generation.unwrap_or(EARLIER_PLAN_SCHEMA_VERSION));
    let stored = historical && HISTORICAL_PLAN_SCHEMA_VERSIONS.iter().any(|known| is_version(version, *known));
    if let Some(root) = root
        && version.is_some()
        && !reporting_generation
    {
        let carried: Vec<String> = REPORTING_PLAN_FIELDS
            .iter()
            .filter(|(name, _)| root.contains(name))
            .map(|(name, _)| super::support::rs(name))
            .collect();
        if !carried.is_empty() {
            return vec![format!(
                "malformed-receipt: resolved plan version {} carries {}, which only version {partner} defines",
                r(version),
                carried.join(", ")
            )];
        }
    }
    if let (Some(root), Some(generation)) = (root, generation)
    {
        // Named before the field check, for the same reason: an older
        // generation carrying a newer member is a mislabeled newer plan.
        let mut carried = Vec::new();
        if !MAINTENANCE_PLAN_SCHEMA_VERSIONS.contains(&generation) {
            carried.extend(super::maintenance::generation_problems(root, generation));
        }
        if !refined_generation {
            carried.extend(super::refined::generation_problems(root, generation));
        }
        if !carried.is_empty() {
            return carried;
        }
    }

    let mut fields: Vec<(&'static str, bool)> = RESOLVED_PLAN_FIELDS.to_vec();
    if reporting_generation {
        fields.extend(REPORTING_PLAN_FIELDS);
    }
    if refined_generation {
        fields.extend(REFINED_PLAN_FIELDS);
    }
    if stored {
        fields.extend(HISTORICAL_PLAN_FIELDS);
    }
    let mut problems = shape("resolved plan", Some(document), &fields);
    if !problems.is_empty() {
        return problems;
    }
    let document = root.expect("shape checked");

    for field in ["base", "head"] {
        problems.extend(sha(&format!("resolved plan {field}"), document.get(field)));
    }
    problems.extend(member("resolved plan change_class", document.get("change_class"), CHANGE_CLASSES, "malformed-receipt"));
    problems.extend(change_inventory(document.get("change_inventory")));

    let area_items = py_iter(document.get("areas"));
    let mut areas: PyDict<'_> = PyDict::new();
    for entry in area_items.iter() {
        problems.extend(shape("area record", Some(entry), AREA_FIELDS));
        let Some(entry) = entry.as_object().filter(|entry| entry.contains("area")) else {
            continue;
        };
        let Some(area) = text(entry.get("area")) else {
            problems.push(format!(
                "malformed-receipt: area record area is {}, not an area name",
                r(entry.get("area"))
            ));
            continue;
        };
        if areas.has(entry.get("area")) {
            problems.push(repeated("areas", "area", area));
            continue;
        }
        areas.insert(area, entry);
        problems.extend(repeated_names(&format!("area {} packages", area.to_string_lossy()), entry.get("packages")));
        if !truthy(entry.get("selection_reason")) {
            problems.push(format!("malformed-receipt: area {} has no selection reason", repr_string(area)));
        }
        if entry.contains("execution_path") {
            problems.extend(member(
                &format!("area {} execution_path", area.to_string_lossy()),
                entry.get("execution_path"),
                EXECUTION_PATHS,
                "malformed-receipt",
            ));
        }
    }

    let package_items = py_iter(document.get("packages"));
    let mut packages: PyDict<'_> = PyDict::new();
    let no_environments = matches!(document.get("environments"), Some(Json::Array(items)) if items.is_empty());
    for entry in package_items.iter() {
        problems.extend(shape("package record", Some(entry), PACKAGE_FIELDS));
        let Some(entry) = entry.as_object().filter(|entry| entry.contains("package")) else {
            continue;
        };
        let Some(name) = text(entry.get("package")) else {
            problems.push(format!(
                "malformed-receipt: package record package is {}, not a package name",
                r(entry.get("package"))
            ));
            continue;
        };
        if packages.has(entry.get("package")) {
            problems.push(repeated("packages", "package", name));
            continue;
        }
        packages.insert(name, entry);
        problems.extend(package_record(name, entry, &areas, reporting_generation, partner, no_environments));
    }

    let environments_named = array(document.get("environments")).is_some_and(|environments| {
        environments.iter().all(|environment| text(object(Some(environment)).and_then(|e| e.get("name"))).is_some())
    });
    if !environments_named {
        problems.push("malformed-receipt: resolved plan environments must be a list of named records".to_owned());
    }
    let mut named: HashSet<&JsonString> = HashSet::new();
    for name in array(document.get("environments"))
        .unwrap_or_default()
        .iter()
        .filter_map(|environment| text(environment.as_object()?.get("name")))
    {
        if !named.insert(name) {
            problems.push(repeated("environments", "environment", name));
        }
    }

    problems.extend(str_list("resolved plan source_packages", document.get("source_packages"), None));
    problems.extend(str_list("resolved plan reverse_dependencies", document.get("reverse_dependencies"), None));
    problems.extend(repeated_names("resolved plan source_packages", document.get("source_packages")));
    problems.extend(repeated_names("resolved plan reverse_dependencies", document.get("reverse_dependencies")));
    for name in array(document.get("reverse_dependencies")).unwrap_or_default() {
        if packages.has(Some(name)) {
            problems.push(format!(
                "unknown-package: {} is reported as an unchanged reverse dependency and must not also hold a \
                 package record",
                r(Some(name))
            ));
        }
    }
    // Open work joins several lists: a package one of them changed can be a
    // dependent another compiles.
    let joined = array(document.get("coverage_anchors"))
        .is_some_and(|rows| rows.iter().filter_map(Json::as_object).any(|row| is(row.get("reason"), OPEN_WORK_REASON)));
    for (name, entry) in packages.iter().filter(|_| !joined) {
        let dependents = object(entry.get("dependent_seam")).and_then(|seam| array(seam.get("dependents")));
        for dependent in dependents.unwrap_or_default() {
            if packages.has(Some(dependent)) {
                problems.push(format!(
                    "unknown-package: {} is compiled as a dependent of {} and must not also hold a package record",
                    r(Some(dependent)),
                    repr_string(name)
                ));
            }
        }
    }

    let cell_items = py_iter(document.get("cells"));
    let mut cell_keys: HashSet<(&JsonString, &JsonString, &JsonString)> = HashSet::new();
    for entry in cell_items.iter() {
        problems.extend(shape("cell record", Some(entry), CELL_FIELDS));
        let Some(entry) = entry.as_object().filter(|entry| entry.contains("package")) else {
            continue;
        };
        if let (Some(package), Some(environment), Some(gate)) =
            (text(entry.get("package")), text(entry.get("environment")), text(entry.get("gate")))
            && !cell_keys.insert((package, environment, gate))
        {
            problems.push(format!(
                "malformed-receipt: resolved plan cells name cell {}/{}/{} twice; one {{package, environment, \
                 gate}} is exactly one cell",
                package.to_string_lossy(),
                environment.to_string_lossy(),
                gate.to_string_lossy()
            ));
            continue;
        }
        problems.extend(cell_record(entry, &packages, version, stored, today));
    }

    problems.extend(build_records(document, &packages));
    let keyed: HashSet<(&JsonString, &JsonString, &JsonString)> = cell_items
        .iter()
        .filter_map(Json::as_object)
        .filter_map(|entry| {
            Some((text(entry.get("package"))?, text(entry.get("environment"))?, text(entry.get("gate"))?))
        })
        .collect();
    problems.extend(skip_policy(document.get("skip_policy"), &keyed, today));
    if document.contains("rows") {
        let selected: HashSet<&JsonString> = areas.iter().map(|(name, _)| name).collect();
        problems.extend(rows(document.get("rows"), &selected));
    }
    if document.contains("evidence_rejections") {
        problems.extend(str_list("resolved plan evidence_rejections", document.get("evidence_rejections"), None));
    }
    // `isinstance(x, int)` admits a boolean, and `True >= 0`.
    let estimate = document.get("job_estimate");
    let estimate_valid = is_bool(estimate) || integer(estimate).is_some_and(|digits| !digits.starts_with('-'));
    if !estimate_valid {
        problems.push("malformed-receipt: resolved plan job_estimate must be a non-negative integer".to_owned());
    }
    if document.contains("event") {
        problems.extend(member("resolved plan event", document.get("event"), EVENTS, "malformed-receipt"));
    }
    if document.contains("rust_toolchain") && !nonblank_str(document.get("rust_toolchain")) {
        problems.push("malformed-receipt: resolved plan rust_toolchain must be a non-empty string".to_owned());
    }
    let scheduled: HashSet<&JsonString> = array(document.get("environments"))
        .unwrap_or_default()
        .iter()
        .filter_map(|environment| text(environment.as_object()?.get("name")))
        .collect();
    problems.extend(environment_lists(document, &scheduled));
    problems.extend(cell_environments(document, &cell_items, &scheduled));
    if document.contains("coverage_anchors") {
        problems.extend(coverage_anchors(document, &cell_items, &scheduled));
    }
    if document.contains("release_scope") {
        problems.extend(release_scope(document, &packages));
    }
    if document.contains("release_comparison") {
        problems.extend(release_comparison(document));
    }
    if reporting_generation {
        problems.extend(reporting_only_dispatch(document, &packages));
        problems.extend(reporting(document, &packages));
    }
    if refined_generation {
        problems.extend(super::refined::refined(document, &packages));
    }
    problems
}

/// The problem for a record whose identity an earlier record of `collection`
/// already holds.
fn repeated(collection: &str, what: &str, name: &JsonString) -> String {
    format!("malformed-receipt: resolved plan {collection} names {what} {} twice", repr_string(name))
}

/// A problem for each name `value`, a list of strings, repeats; nothing for
/// any other shape (the list rule reports that).
fn repeated_names(where_: &str, value: Option<&Json>) -> Vec<String> {
    let mut seen: HashSet<&JsonString> = HashSet::new();
    array(value)
        .unwrap_or_default()
        .iter()
        .filter_map(Json::as_json_string)
        .filter(|name| !seen.insert(*name))
        .map(|name| format!("malformed-receipt: {where_} names {} twice", repr_string(name)))
        .collect()
}

/// The per-package rules of the package loop, after the record is keyed.
fn package_record(
    name: &JsonString,
    entry: &Object,
    areas: &PyDict<'_>,
    reporting_generation: bool,
    partner: u32,
    no_environments: bool,
) -> Vec<String> {
    let mut problems = Vec::new();
    let plain = name.to_string_lossy();
    let quoted = repr_string(name);
    if entry.contains("reporting_only") {
        if !reporting_generation {
            problems.push(format!(
                "malformed-receipt: package {plain} is reporting_only, which only a version {partner} plan defines"
            ));
        } else if !is_true(entry.get("reporting_only")) {
            problems.push(format!("malformed-receipt: package {plain} reporting_only is present only as true"));
        }
    }
    if is_true(entry.get("reporting_only")) {
        if text(entry.get("area")).is_none() {
            problems.push(format!(
                "malformed-receipt: package {quoted} names area {}, which is not an area name",
                r(entry.get("area"))
            ));
        }
    } else if !areas.has(entry.get("area")) {
        problems.push(format!(
            "unknown-package: package {quoted} names area {}, which the plan does not select",
            r(entry.get("area"))
        ));
    }
    problems.extend(str_list(&format!("package {plain} gates"), entry.get("gates"), Some(GATES)));
    problems.extend(str_list(&format!("package {plain} targets"), entry.get("targets"), Some(TARGET_KINDS)));
    if !truthy(entry.get("selection_reason")) {
        problems.push(format!("malformed-receipt: package {quoted} has no selection reason"));
    }
    if entry.contains("input_paths") {
        problems.extend(str_list(&format!("package {plain} input_paths"), entry.get("input_paths"), None));
    }
    if !is_bool(entry.get("l1_include_slow")) {
        problems.push(format!("malformed-receipt: package {plain} l1_include_slow must be a boolean"));
    }
    // A fully proven push plans no environment, and an `unimplemented`
    // package with no tests has no test cell: both select a package that
    // gates nothing without excluding it.
    let untested = object(entry.get("unimplemented"))
        .is_some_and(|marker| marker.get("tests_found") == Some(&Json::Bool(false)));
    let nothing_scheduled = no_environments || untested;
    let gates_nothing = matches!(entry.get("gates"), Some(Json::Array(items)) if items.is_empty());
    if entry.contains("exclusion") && !gates_nothing {
        problems.push(format!("malformed-receipt: package {plain} carries an exclusion but gates something"));
    } else if gates_nothing && !entry.contains("exclusion") && !nothing_scheduled {
        problems.push(format!("malformed-receipt: package {plain} gates nothing without an exclusion"));
    }
    if entry.contains("unimplemented") {
        problems.extend(unimplemented(&plain, entry));
    }
    if entry.contains("dependent_seam") {
        problems.extend(dependent_seam(&plain, entry.get("dependent_seam")));
    }
    problems
}

/// `schema._unimplemented`.
fn unimplemented(package: &str, entry: &Object) -> Vec<String> {
    let where_ = format!("package {package} unimplemented");
    let Some(marker) = object(entry.get("unimplemented")).filter(|marker| key_set_is(marker, &["reason", "tests_found"]))
    else {
        return vec![format!("malformed-receipt: {where_} must be {{reason, tests_found}}")];
    };
    let mut problems = Vec::new();
    if !nonblank_str(marker.get("reason")) {
        problems.push(format!("malformed-receipt: {where_} reason must be a non-empty string"));
    }
    match marker.get("tests_found") {
        Some(Json::Bool(false)) if truthy(entry.get("tiers")) => problems.push(format!(
            "malformed-receipt: {where_} has no tests but declares tiers {}",
            st(entry.get("tiers"))
        )),
        Some(Json::Bool(_)) => {}
        _ => problems.push(format!("malformed-receipt: {where_} tests_found must be a boolean")),
    }
    problems
}

/// `schema._dependent_seam`.
fn dependent_seam(package: &str, seam: Option<&Json>) -> Vec<String> {
    let where_ = format!("package {package} dependent_seam");
    let Some(fields) = object(seam) else {
        return vec![format!("malformed-receipt: {where_} must be an object")];
    };
    let mut problems = shape(&where_, seam, DEPENDENT_SEAM_FIELDS);
    if !problems.is_empty() {
        return problems;
    }
    problems.extend(str_list(&format!("{where_} dependents"), fields.get("dependents"), None));
    problems.extend(str_list(&format!("{where_} native"), fields.get("native"), None));
    if fields.contains("input_paths") {
        problems.extend(str_list(&format!("{where_} input_paths"), fields.get("input_paths"), None));
    }
    if !truthy(fields.get("dependents")) {
        problems.push(format!(
            "malformed-receipt: {where_} names no dependent; a record with none to compile carries no seam at all"
        ));
    }
    if !super::support::nonempty_str(fields.get("check_args")) {
        problems.push(format!("malformed-receipt: {where_} check_args must be a non-empty string"));
    }
    problems
}

/// The per-cell rules of the cell loop.
fn cell_record(entry: &Object, packages: &PyDict<'_>, version: Option<&Json>, stored: bool, today: PolicyDate) -> Vec<String> {
    let mut problems = Vec::new();
    let label = format!(
        "cell {}/{}/{}",
        st(entry.get("package")),
        st(entry.get("environment")),
        st(entry.get("gate"))
    );
    problems.extend(member(&format!("{label} environment"), entry.get("environment"), ENVIRONMENTS, "unknown-environment"));
    problems.extend(member(&format!("{label} gate"), entry.get("gate"), GATES, "unknown-gate"));
    problems.extend(member(&format!("{label} execution"), entry.get("execution"), EXECUTIONS, "malformed-receipt"));
    problems.extend(member(&format!("{label} origin"), entry.get("origin"), ORIGINS, "malformed-receipt"));
    problems.extend(member(&format!("{label} state"), entry.get("state"), CELL_STATES, "malformed-receipt"));
    problems.extend(str_list(&format!("{label} target_kinds"), entry.get("target_kinds"), Some(TARGET_KINDS)));
    let package = packages.lookup(entry.get("package"));
    match package {
        None => problems.push(format!(
            "unknown-package: {label} has no package record; package is the stored identity and every cell must \
             carry one"
        )),
        Some(package) if !eq(entry.get("area"), package.get("area")) => problems.push(format!(
            "malformed-receipt: {label} claims area {} but its package record says {}; area is derived from \
             package, never independently assigned",
            r(entry.get("area")),
            r(package.get("area"))
        )),
        Some(_) => {}
    }
    if !truthy(entry.get("selection_reason")) {
        problems.push(format!("malformed-receipt: {label} has no selection reason"));
    }
    if entry.contains("dependents") {
        problems.extend(str_list(&format!("{label} dependents"), entry.get("dependents"), None));
        if !is(entry.get("gate"), "check") {
            problems.push(format!(
                "malformed-receipt: {label} carries dependents but only a check cell compiles them"
            ));
        }
    }
    problems.extend(cell_backends(&label, entry, package));
    if is_version(version, 7) && (is(entry.get("state"), "known-failure") || entry.contains("failure_reason")) {
        problems.push(format!("malformed-receipt: {label} uses a v8 failure disposition in a v7 plan"));
    }
    if stored && entry.contains("blocking_evidence") {
        problems.push(format!(
            "malformed-receipt: {label} carries blocking_evidence, which no version \
             before {EARLIER_PLAN_SCHEMA_VERSION} defines"
        ));
    }
    problems.extend(cell_consistency(&label, entry));
    problems.extend(super::maintenance::cell_problems(&label, entry, today));
    problems
}

/// `deferred_environments`, `proven_environments`, and
/// `producing_environments`.
fn environment_lists(document: &Object, scheduled: &HashSet<&JsonString>) -> Vec<String> {
    let mut problems = Vec::new();
    for (field, key) in [("deferred_environments", "events"), ("proven_environments", "event")] {
        if !document.contains(field) {
            continue;
        }
        let Some(entries) = array(document.get(field)).filter(|entries| !entries.is_empty()) else {
            problems.push(format!("malformed-receipt: resolved plan {field} must be a non-empty list"));
            continue;
        };
        let mut seen: HashSet<&JsonString> = HashSet::new();
        for entry in entries {
            let Some(entry) = entry.as_object().filter(|entry| key_set_is(entry, &["name", key])) else {
                problems.push(format!(
                    "malformed-receipt: resolved plan {field} entries carry exactly 'name' and '{key}'"
                ));
                continue;
            };
            problems.extend(member(&format!("resolved plan {field} name"), entry.get("name"), ENVIRONMENTS, "unknown-environment"));
            if let Some(name) = text(entry.get("name"))
                && !seen.insert(name)
            {
                problems.push(format!("malformed-receipt: resolved plan {field} names {} twice", repr_string(name)));
            }
            if let Some(name) = text(entry.get("name"))
                && scheduled.contains(name)
            {
                problems.push(format!(
                    "malformed-receipt: resolved plan {field} names {}, which the plan also schedules",
                    repr_string(name)
                ));
            }
            if key == "events" {
                problems.extend(str_list(&format!("resolved plan {field} events"), entry.get("events"), Some(EVENTS)));
            } else {
                problems.extend(member(&format!("resolved plan {field} event"), entry.get("event"), EVENTS, "malformed-receipt"));
            }
        }
    }
    if document.contains("producing_environments") {
        match array(document.get("producing_environments")).filter(|entries| !entries.is_empty()) {
            None => problems.push(
                "malformed-receipt: resolved plan producing_environments must be a non-empty list".to_owned(),
            ),
            Some(entries) => {
                let mut seen: HashSet<&JsonString> = HashSet::new();
                for entry in entries {
                    let Some(entry) = entry.as_object().filter(|entry| key_set_is(entry, &["name", "for"])) else {
                        problems.push(
                            "malformed-receipt: resolved plan producing_environments entries carry exactly 'name' and \
                             'for'"
                                .to_owned(),
                        );
                        continue;
                    };
                    problems.extend(member(
                        "resolved plan producing_environments name",
                        entry.get("name"),
                        ENVIRONMENTS,
                        "unknown-environment",
                    ));
                    let name = text(entry.get("name"));
                    if let Some(name) = name
                        && !seen.insert(name)
                    {
                        problems.push(format!(
                            "malformed-receipt: resolved plan producing_environments names {} twice",
                            repr_string(name)
                        ));
                    }
                    if let Some(name) = name
                        && !scheduled.contains(name)
                    {
                        problems.push(format!(
                            "malformed-receipt: resolved plan producing_environments names {}, which is not in the \
                             plan's environment table",
                            repr_string(name)
                        ));
                    }
                    let guests_valid = array(entry.get("for")).is_some_and(|guests| {
                        !guests.is_empty()
                            && guests.iter().all(|guest| {
                                guest.as_json_string().is_some_and(|guest| {
                                    scheduled.contains(guest) && !name.is_some_and(|name| name == guest)
                                })
                            })
                    });
                    if !guests_valid {
                        problems.push(format!(
                            "malformed-receipt: resolved plan producing_environments entry {} must name scheduled \
                             guests it produces for",
                            r(entry.get("name"))
                        ));
                    }
                }
            }
        }
    }
    problems
}

/// Every cell names a scheduled environment that is not only a producer.
fn cell_environments(document: &Object, cells: &[Json], scheduled: &HashSet<&JsonString>) -> Vec<String> {
    let mut guests_of: Vec<(&JsonString, Option<&Json>)> = Vec::new();
    for entry in array(document.get("producing_environments")).unwrap_or_default() {
        if let Some(entry) = entry.as_object().filter(|entry| key_set_is(entry, &["name", "for"]))
            && let Some(name) = text(entry.get("name"))
        {
            match guests_of.iter_mut().find(|(known, _)| *known == name) {
                Some(slot) => slot.1 = entry.get("for"),
                None => guests_of.push((name, entry.get("for"))),
            }
        }
    }
    let mut problems = Vec::new();
    for entry in cells.iter().filter_map(Json::as_object) {
        let (Some(package), Some(name), Some(gate)) =
            (text(entry.get("package")), text(entry.get("environment")), text(entry.get("gate")))
        else {
            continue;
        };
        let label = format!("cell {}/{}/{}", package.to_string_lossy(), name.to_string_lossy(), gate.to_string_lossy());
        if !scheduled.contains(name) {
            problems.push(format!(
                "malformed-receipt: {label} names environment {}, which the plan's environment table does not carry",
                repr_string(name)
            ));
        } else if guests_of.iter().any(|(known, _)| *known == name) {
            let guests = guests_of.iter().find(|(known, _)| *known == name).and_then(|(_, guests)| *guests);
            let rendered = match array(guests).and_then(strings) {
                Some(names) => names.iter().map(|guest| guest.to_string_lossy()).collect::<Vec<_>>().join(", "),
                None => r(guests),
            };
            problems.push(format!(
                "malformed-receipt: {label} names environment {}, which the plan keeps only as a producer of \
                 archives for {rendered}; a producer owns no cells",
                repr_string(name)
            ));
        }
    }
    problems
}

/// The `coverage_anchors` block of `validate_resolved_plan`.
fn coverage_anchors(document: &Object, cells: &[Json], scheduled: &HashSet<&JsonString>) -> Vec<String> {
    let Some(entries) = array(document.get("coverage_anchors")).filter(|entries| !entries.is_empty()) else {
        return vec!["malformed-receipt: resolved plan coverage_anchors must be a non-empty list".to_owned()];
    };
    let mut problems = Vec::new();
    let mut seen: HashSet<&JsonString> = HashSet::new();
    for entry in entries {
        problems.extend(coverage_anchor(
            "resolved plan coverage_anchors entry",
            Some(entry),
            COVERAGE_ANCHOR_FIELDS,
            COVERAGE_SOURCE_FIELDS,
            true,
        ));
        let Some(fields) = entry.as_object() else {
            continue;
        };
        let Some(name) = text(fields.get("environment")) else {
            continue;
        };
        if !seen.insert(name) {
            problems.push(format!(
                "malformed-receipt: resolved plan coverage_anchors names {} twice",
                repr_string(name)
            ));
        }
        if !scheduled.contains(name) {
            problems.push(format!(
                "malformed-receipt: resolved plan coverage_anchors names {}, which is not in the plan's environment \
                 table",
                repr_string(name)
            ));
        }
        let planned: Vec<(Option<&Json>, Option<&Json>)> = cells
            .iter()
            .filter_map(Json::as_object)
            .filter(|cell| is(cell.get("environment"), &name.to_string_lossy()))
            .map(|cell| (cell.get("package"), cell.get("gate")))
            .collect();
        let unscheduled = array(fields.get("reopened_cells")).is_some_and(|reopened| {
            reopened.iter().filter_map(Json::as_object).any(|cell| {
                !planned
                    .iter()
                    .any(|(package, gate)| eq(*package, cell.get("package")) && eq(*gate, cell.get("gate")))
            })
        });
        if unscheduled {
            problems.push(format!(
                "malformed-receipt: resolved plan coverage_anchors entry {} reopens a cell the plan does not schedule",
                repr_string(name)
            ));
        }
    }
    problems
}
