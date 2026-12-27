//! The reporting rules of versions 11, 13, and 15 (and historical 9) of `schema.py`:
//! `_reporting_only_dispatch`, `_reporting`, `_reporting_coverage`,
//! `_cell_against_requirement`, `reporting_mode`, and
//! `plan_generation_problem`, ported.

use std::collections::{HashMap, HashSet};

use crate::canonical::python::repr_string;
use crate::canonical::{Json, JsonString, Object};

use super::fields::{
    BUILD_GATES, ENVIRONMENTS, FRESH_OUTPUT_GUARD_FIELDS, FRESH_OUTPUT_PACKAGE, GATES, REPORTING_COVERAGE_FIELDS,
    REPORTING_INVOCATION_FIELDS, REPORTING_MODES, REPORTING_PLAN_FIELDS, REPORTING_REQUIREMENT_FIELDS, ROW_SET_NAMES,
    TARGET_KINDS,
};
use super::support::{
    Narrowable, PyDict, array, contains, eq, is, is_true, is_version, member, nonblank_str, nonempty_str, object, py_iter,
    r, rs, shape, st, str_list, strings, text,
};
use super::{READABLE_PLAN_SCHEMA_VERSIONS, is_reporting_generation, reporting_partner};

/// The execution mode a requirement row's gate and environment demand
/// (`schema.reporting_mode`). A companion-only row runs its companions on
/// the environment itself, never from an archive.
pub fn reporting_mode(gate: &str, archive_only: bool, companions_only: bool) -> &'static str {
    if !BUILD_GATES.contains(&gate) || companions_only {
        "native"
    } else if archive_only {
        "archive"
    } else {
        "native-or-archive"
    }
}

/// Why a current reader cannot take `document` as a plan generation, or
/// `None` (`schema.plan_generation_problem`): the version and the
/// generation's top-level reporting arrays only.
pub fn plan_generation_problem(document: &Json) -> Option<String> {
    let Some(document) = document.as_object() else {
        return Some("unknown-schema-version: the resolved plan is not an object".to_owned());
    };
    let version = document.get("schema_version");
    let Some(generation) = READABLE_PLAN_SCHEMA_VERSIONS.iter().copied().find(|known| is_version(version, *known))
    else {
        let listed: Vec<String> = READABLE_PLAN_SCHEMA_VERSIONS.iter().map(u32::to_string).collect();
        return Some(format!(
            "unknown-schema-version: resolved plan is version {}, this tool reads {}",
            r(version),
            listed.join(", ")
        ));
    };
    let reporting = is_reporting_generation(generation);
    let partner = reporting_partner(generation);
    let version = st(version);
    for (name, _) in REPORTING_PLAN_FIELDS {
        if reporting && array(document.get(name)).is_none() {
            return Some(format!("malformed-receipt: resolved plan version {version} requires the list '{name}'"));
        }
        if !reporting && document.contains(name) {
            return Some(format!(
                "malformed-receipt: resolved plan version {version} carries '{name}', which only version {partner} \
                 defines"
            ));
        }
    }
    None
}

/// `schema._reporting_only_dispatch`.
pub(super) fn reporting_only_dispatch(document: &Object, packages: &PyDict<'_>) -> Vec<String> {
    let reporting_only: HashSet<&JsonString> = packages
        .iter()
        .filter(|(_, entry)| is_true(entry.get("reporting_only")))
        .map(|(name, _)| name)
        .collect();
    if reporting_only.is_empty() {
        return Vec::new();
    }
    let only = |value: Option<&Json>| text(value).is_some_and(|name| reporting_only.contains(name));
    let mut problems = Vec::new();
    for entry in py_iter(document.get("cells")).iter().filter_map(Json::as_object) {
        if only(entry.get("package")) {
            problems.push(format!(
                "malformed-receipt: cell {}/{}/{} dispatches the reporting-only package {}",
                st(entry.get("package")),
                st(entry.get("environment")),
                st(entry.get("gate")),
                r(entry.get("package"))
            ));
        }
    }
    for area in py_iter(document.get("areas")).iter() {
        let Some(named) = area.as_object().and_then(|area| array(area.get("packages"))) else {
            continue;
        };
        for name in named {
            if only(Some(name)) {
                problems.push(format!(
                    "malformed-receipt: area {} selects the reporting-only package {}",
                    r(area.as_object().and_then(|area| area.get("area"))),
                    r(Some(name))
                ));
            }
        }
    }
    if let Some(rows) = object(document.get("rows")) {
        for (area, sets) in rows.sorted() {
            for name in ROW_SET_NAMES {
                let entries = sets.as_object().and_then(|sets| array(sets.get(name))).unwrap_or_default();
                for row in entries.iter().filter_map(Json::as_object) {
                    if only(row.get("package")) {
                        problems.push(format!(
                            "malformed-receipt: resolved plan rows {} {name} dispatch the reporting-only package {}",
                            area.to_string_lossy(),
                            r(row.get("package"))
                        ));
                    }
                }
            }
        }
    }
    problems
}

/// `schema._reporting_list`.
fn reporting_list<'a>(where_: &str, value: Option<&'a Json>) -> (Vec<String>, &'a [Json]) {
    match array(value) {
        Some(items) => (Vec::new(), items),
        None => (vec![format!("malformed-receipt: resolved plan {where_} must be a list")], &[]),
    }
}

/// A `_sorted_unique` key: one string, or a tuple of strings.
fn repr_key(key: &[&JsonString]) -> String {
    match key {
        [single] => repr_string(single),
        parts => {
            let parts: Vec<String> = parts.iter().map(|part| repr_string(part)).collect();
            format!("({})", parts.join(", "))
        }
    }
}

/// `schema._sorted_unique`.
pub(super) fn sorted_unique(where_: &str, keys: &[Vec<&JsonString>], what: &str) -> Vec<String> {
    let mut problems = Vec::new();
    let mut seen: HashSet<&Vec<&JsonString>> = HashSet::new();
    for key in keys {
        if !seen.insert(key) {
            problems.push(format!(
                "malformed-receipt: resolved plan {where_} names {what} {} twice",
                repr_key(key)
            ));
        }
    }
    if !keys.windows(2).all(|pair| pair[0] <= pair[1]) {
        problems.push(format!("malformed-receipt: resolved plan {where_} must be sorted by {what}"));
    }
    problems
}

/// One record of an environment list, with its problems; the record is `None`
/// when it has no name (`schema._environment_record`).
pub(super) fn environment_record<'a>(
    where_: &str,
    entry: &'a Json,
    allowed: &[&str],
) -> (Vec<String>, Option<(&'a Object, &'a JsonString)>) {
    let Some((record, name)) = entry.as_object().and_then(|record| Some((record, text(record.get("name"))?))) else {
        return (vec![format!("malformed-receipt: {where_} must be a named environment record")], None);
    };
    (member(&format!("{where_} name"), record.get("name"), allowed, "unknown-environment"), Some((record, name)))
}

/// `schema._sorted_strings`.
fn sorted_strings(where_: &str, value: Option<&Json>) -> Vec<String> {
    let Some(items) = array(value).and_then(strings) else {
        return vec![format!("malformed-receipt: {where_} must be a list of strings")];
    };
    if !super::support::is_sorted_unique_strings(&items) {
        return vec![format!("malformed-receipt: {where_} must be sorted and unique")];
    }
    Vec::new()
}

/// `schema._archive_only`.
fn archive_only(record: &Object) -> Option<bool> {
    object(record.get("capabilities")).and_then(|capabilities| capabilities.get("archive_only")?.as_bool())
}

type Key<'a> = (&'a JsonString, &'a JsonString, &'a JsonString);

/// `schema._reporting`.
pub(super) fn reporting(document: &Object, packages: &PyDict<'_>) -> Vec<String> {
    let mut problems = Vec::new();
    let mut dispatch: PyDict<'_> = PyDict::new();
    for entry in array(document.get("environments")).unwrap_or_default() {
        if let Some(entry) = entry.as_object()
            && let Some(name) = text(entry.get("name"))
        {
            dispatch.insert(name, entry);
        }
    }

    let (found, entries) = reporting_list("reporting_environments", document.get("reporting_environments"));
    let environments_listed = found.is_empty();
    problems.extend(found);
    let mut view: PyDict<'_> = PyDict::new();
    let mut names: Vec<Vec<&JsonString>> = Vec::new();
    for (index, entry) in entries.iter().enumerate() {
        let where_ = format!("resolved plan reporting_environments[{index}]");
        let (found, record) = environment_record(&where_, entry, ENVIRONMENTS);
        problems.extend(found);
        let Some((record, name)) = record else { continue };
        names.push(vec![name]);
        if view.get(name).is_none() {
            view.insert(name, record);
        }
        if let Some(table) = dispatch.get(name)
            && !eq(Some(&Json::Object(table.clone())), Some(entry))
        {
            problems.push(format!(
                "malformed-receipt: {where_} differs from the plan's environments record for {}; the reporting view \
                 carries it verbatim",
                repr_string(name)
            ));
        }
    }
    problems.extend(sorted_unique("reporting_environments", &names, "environment"));
    if environments_listed {
        for name in dispatch.sorted_keys() {
            if view.get(name).is_none() {
                problems.push(format!(
                    "malformed-receipt: resolved plan reporting_environments omits the dispatch environment {}",
                    repr_string(name)
                ));
            }
        }
    }

    let producing: HashSet<&JsonString> = array(document.get("producing_environments"))
        .unwrap_or_default()
        .iter()
        .filter_map(|entry| text(entry.as_object()?.get("name")))
        .collect();
    let mut cells: HashMap<Key<'_>, &Object> = HashMap::new();
    let cell_items = py_iter(document.get("cells"));
    for entry in cell_items.iter().filter_map(Json::as_object) {
        if let (Some(package), Some(environment), Some(gate)) =
            (text(entry.get("package")), text(entry.get("environment")), text(entry.get("gate")))
        {
            cells.insert((package, environment, gate), entry);
        }
    }

    let (found, entries) = reporting_list("reporting_requirements", document.get("reporting_requirements"));
    let requirements_listed = found.is_empty();
    problems.extend(found);
    let mut rows: HashSet<Key<'_>> = HashSet::new();
    let mut keys: Vec<Vec<&JsonString>> = Vec::new();
    for (index, entry) in entries.iter().enumerate() {
        let where_ = format!("resolved plan reporting_requirements[{index}]");
        let entry_shape = shape(&where_, Some(entry), REPORTING_REQUIREMENT_FIELDS);
        if !entry_shape.is_empty() {
            problems.extend(entry_shape);
            continue;
        }
        let entry = entry.as_object().expect("shape checked");
        let parts = (text(entry.get("package")), text(entry.get("environment")), text(entry.get("gate")));
        let (Some(package_name), Some(environment), Some(gate)) = parts else {
            problems.push(format!(
                "malformed-receipt: {where_} package, area, environment, and gate must be strings"
            ));
            continue;
        };
        if text(entry.get("area")).is_none() {
            problems.push(format!(
                "malformed-receipt: {where_} package, area, environment, and gate must be strings"
            ));
            continue;
        }
        let key = (package_name, environment, gate);
        let label = format!(
            "reporting requirement {}/{}/{}",
            package_name.to_string_lossy(),
            environment.to_string_lossy(),
            gate.to_string_lossy()
        );
        keys.push(vec![package_name, environment, gate]);
        rows.insert(key);
        problems.extend(member(&format!("{label} gate"), entry.get("gate"), GATES, "unknown-gate"));
        let package = packages.get(package_name);
        match package {
            None => problems.push(format!(
                "unknown-package: {label} names a package the plan carries no record for"
            )),
            Some(package) => {
                if !eq(entry.get("area"), package.get("area")) {
                    problems.push(format!(
                        "malformed-receipt: {label} claims area {} but its package record says {}",
                        r(entry.get("area")),
                        r(package.get("area"))
                    ));
                }
                if let Some(gates) = array(package.get("gates"))
                    && !contains(gates, entry.get("gate"))
                {
                    problems.push(format!(
                        "malformed-receipt: {label} requires a gate its package does not declare"
                    ));
                }
            }
        }
        let record = view.get(environment);
        if record.is_none() {
            problems.push(format!(
                "unknown-environment: {label} names an environment outside reporting_environments"
            ));
        }
        problems.extend(reporting_coverage(&label, entry, package, record));
        match cells.get(&key) {
            Some(cell) => problems.extend(cell_against_requirement(&label, cell, entry.get("coverage"))),
            None => {
                if dispatch.get(environment).is_some()
                    && !producing.contains(environment)
                    && package.is_some_and(|package| !is_true(package.get("reporting_only")))
                {
                    problems.push(format!(
                        "malformed-receipt: {label} is in a dispatch environment but the plan carries no cell for it"
                    ));
                }
            }
        }
    }
    problems.extend(sorted_unique("reporting_requirements", &keys, "cell"));
    if requirements_listed {
        let mut missing: Vec<&Key<'_>> = cells.keys().filter(|key| !rows.contains(*key)).collect();
        missing.sort();
        for (package, environment, gate) in missing {
            problems.push(format!(
                "malformed-receipt: cell {}/{}/{} has no reporting requirement; the dispatch view is a projection \
                 of the requirements",
                package.to_string_lossy(),
                environment.to_string_lossy(),
                gate.to_string_lossy()
            ));
        }
    }

    let (found, entries) = reporting_list("fresh_output_guards", document.get("fresh_output_guards"));
    problems.extend(found);
    let mut producers: Vec<Vec<&JsonString>> = Vec::new();
    let selected = packages.get(&JsonString::from(FRESH_OUTPUT_PACKAGE));
    for (index, entry) in entries.iter().enumerate() {
        let where_ = format!("resolved plan fresh_output_guards[{index}]");
        let entry_shape = shape(&where_, Some(entry), FRESH_OUTPUT_GUARD_FIELDS);
        if !entry_shape.is_empty() {
            problems.extend(entry_shape);
            continue;
        }
        let entry = entry.as_object().expect("shape checked");
        let Some(producer) = text(entry.get("producer")) else {
            problems.push(format!("malformed-receipt: {where_} producer must be an environment name"));
            continue;
        };
        producers.push(vec![producer]);
        problems.extend(sorted_strings(&format!("{where_} native"), entry.get("native")));
        let Some(table) = dispatch.get(producer) else {
            let why = if view.get(producer).is_some() {
                "the plan carries for reporting only; a guard runs on a dispatch producer"
            } else {
                "is not in the plan's environment table"
            };
            problems.push(format!(
                "malformed-receipt: {where_} names producer {}, which {why}",
                repr_string(producer)
            ));
            continue;
        };
        let builds = object(table.get("build")).is_some_and(|build| build.contains("executes"));
        if !builds {
            problems.push(format!(
                "malformed-receipt: {where_} names {}, which produces no archive",
                repr_string(producer)
            ));
        }
        match selected.filter(|selected| !is_true(selected.get("reporting_only"))) {
            None => problems.push(format!(
                "malformed-receipt: {where_} guards {FRESH_OUTPUT_PACKAGE}, which the plan does not select for dispatch"
            )),
            Some(selected) => {
                if let Some(native) = object(selected.get("native")) {
                    let expected = match native.iter().find(|(name, _)| *name == producer).map(|(_, value)| value) {
                        None => Some(Vec::new()),
                        Some(value) => array(Some(value)).and_then(strings).map(|items| {
                            let mut items: Vec<Json> = items.into_iter().map(|item| Json::String(item.clone())).collect();
                            items.sort_by(|left, right| {
                                left.as_json_string().cmp(&right.as_json_string())
                            });
                            items
                        }),
                    };
                    if let Some(expected) = expected
                        && !eq(entry.get("native"), Some(&Json::Array(expected)))
                    {
                        problems.push(format!(
                            "malformed-receipt: {where_} native differs from {FRESH_OUTPUT_PACKAGE}'s prerequisites \
                             for {}",
                            repr_string(producer)
                        ));
                    }
                }
            }
        }
    }
    problems.extend(sorted_unique("fresh_output_guards", &producers, "producer"));
    problems
}

/// `schema._reporting_coverage`.
fn reporting_coverage(label: &str, entry: &Object, package: Option<&Object>, record: Option<&Object>) -> Vec<String> {
    let coverage = entry.get("coverage");
    let mut problems = shape(&format!("{label} coverage"), coverage, REPORTING_COVERAGE_FIELDS);
    if !problems.is_empty() {
        return problems;
    }
    let coverage = object(coverage).expect("shape checked");
    let gate = text(entry.get("gate")).and_then(JsonString::as_str).unwrap_or_default();
    let mode = coverage.get("mode");
    problems.extend(member(&format!("{label} mode"), mode, REPORTING_MODES, "malformed-receipt"));
    if let Some(record) = record {
        match archive_only(record) {
            None => problems.push(format!(
                "malformed-receipt: {label} names an environment record with no boolean archive_only capability"
            )),
            Some(archive_only) => {
                let required = reporting_mode(gate, archive_only, is_true(coverage.get("companions_only")));
                if !is(mode, required) {
                    problems.push(format!(
                        "malformed-receipt: {label} mode is {}; its gate and environment require {}",
                        r(mode),
                        rs(required)
                    ));
                }
            }
        }
    }
    problems.extend(str_list(&format!("{label} target_kinds"), coverage.get("target_kinds"), Some(TARGET_KINDS)));
    problems.extend(sorted_strings(&format!("{label} companions"), coverage.get("companions")));
    if text(coverage.get("features")).is_none() {
        problems.push(format!("malformed-receipt: {label} features must be a string"));
    }
    let invocation = coverage.get("invocation");
    let invocation_shape = shape(&format!("{label} invocation"), invocation, REPORTING_INVOCATION_FIELDS);
    let invocation_valid = invocation_shape.is_empty();
    problems.extend(invocation_shape);
    let invocation = object(invocation).filter(|_| invocation_valid);
    if let Some(invocation) = invocation {
        if text(invocation.get("check_args")).is_none() {
            problems.push(format!("malformed-receipt: {label} invocation check_args must be a string"));
        }
        problems.extend(str_list(
            &format!("{label} invocation runner_tools"),
            invocation.get("runner_tools"),
            None,
        ));
    }
    let gap = coverage.get("gap");
    let governed = matches!(gap, Some(Json::Null))
        || object(gap).is_some_and(|gap| matches!(gap.get("governed"), Some(Json::Bool(_))));
    if !governed {
        problems.push(format!(
            "malformed-receipt: {label} gap must be null or a governance record with a boolean 'governed'"
        ));
    }
    if let Some(package) = package {
        if !eq(coverage.get("features"), package.get("test_args")) {
            problems.push(format!("malformed-receipt: {label} features differ from its package's test_args"));
        }
        if let Some(invocation) = invocation
            && (!eq(invocation.get("check_args"), package.get("check_args"))
                || !eq(invocation.get("runner_tools"), package.get("runner_tools")))
        {
            problems.push(format!("malformed-receipt: {label} invocation differs from its package record"));
        }
    }
    let companions_only = is_true(coverage.get("companions_only"));
    for (name, applies) in [
        ("profile", BUILD_GATES.contains(&gate) && !companions_only),
        ("backends", gate == "L2"),
        ("dependents", gate == "check"),
    ] {
        if applies && !coverage.contains(name) {
            problems.push(format!("malformed-receipt: {label} requires '{name}' on a {gate} row"));
        }
        if !applies && coverage.contains(name) {
            problems.push(format!("malformed-receipt: {label} carries '{name}', which a {gate} row cannot use"));
        }
    }
    if coverage.contains("profile") && !nonempty_str(coverage.get("profile")) {
        problems.push(format!("malformed-receipt: {label} profile must be a non-empty string"));
    }
    if coverage.contains("backends") {
        problems.extend(sorted_strings(&format!("{label} backends"), coverage.get("backends")));
        if let (Some(declared), Some(backends)) =
            (package.and_then(|package| array(package.get("l2_backends"))), array(coverage.get("backends")))
        {
            for backend in backends {
                if backend.as_json_string().is_some() && !contains(declared, Some(backend)) {
                    problems.push(format!(
                        "malformed-receipt: {label} requires backend {}, which its package does not declare in \
                         l2_backends",
                        r(Some(backend))
                    ));
                }
            }
        }
    }
    if coverage.contains("dependents") {
        problems.extend(sorted_strings(&format!("{label} dependents"), coverage.get("dependents")));
    }
    if coverage.contains("test_filter") {
        let narrowable = Narrowable::of(coverage);
        if !narrowable.gates.contains(&gate) {
            problems.push(format!(
                "malformed-receipt: {label} carries a {}, which only {} row narrows",
                narrowable.name, narrowable.phrase
            ));
        }
        if !nonblank_str(coverage.get("test_filter")) {
            problems.push(format!("malformed-receipt: {label} test_filter must be a non-empty string"));
        }
    }
    if coverage.contains("companions_only")
        && (!companions_only
            || !matches!(gate, "lint" | "L1")
            || !super::support::truthy(coverage.get("companions")))
    {
        problems.push(format!(
            "malformed-receipt: {label} companions_only is present only as true, on a lint or L1 row that names \
             companions"
        ));
    }
    if coverage.contains("cargo_gap") && !(companions_only && gate == "L1") {
        problems.push(format!(
            "malformed-receipt: {label} carries cargo_gap, which only a companion-only L1 row stands beside"
        ));
    }
    problems
}

/// `schema._cell_against_requirement`. A row states what its cell requires
/// before reuse, so a cell whose `clippy_evidence` satisfied Clippy has shed
/// its target kinds and any companion evidence covered, and is
/// companion-only where the row is not.
fn cell_against_requirement(label: &str, cell: &Object, coverage: Option<&Json>) -> Vec<String> {
    let Some(coverage) = object(coverage) else {
        return Vec::new();
    };
    let mut problems = Vec::new();
    let executing = is(cell.get("execution"), "execute");
    let mut differs = |name: &str, cell_value: Option<&Json>, required: Option<&Json>| {
        if !eq(cell_value, required) {
            problems.push(format!(
                "malformed-receipt: {label}: the dispatch cell's {name} {} differs from the requirement's {}",
                r(cell_value),
                r(required)
            ));
        }
    };
    let clippy_satisfied = cell.contains("clippy_evidence");
    if !clippy_satisfied {
        differs("target_kinds", cell.get("target_kinds"), coverage.get("target_kinds"));
    }
    let empty = Json::Array(Vec::new());
    let companions = cell.get("companions").unwrap_or(&empty);
    let names = companions.as_array().map(|companions| {
        let mut names: Vec<&JsonString> =
            companions.iter().filter_map(|companion| text(companion.as_object()?.get("name"))).collect();
        names.sort();
        Json::Array(names.into_iter().map(|name| Json::String(name.clone())).collect())
    });
    if !clippy_satisfied {
        differs("companions", names.as_ref(), coverage.get("companions"));
        differs("companions_only", cell.get("companions_only"), coverage.get("companions_only"));
    }
    differs("cargo_gap", cell.get("cargo_gap"), coverage.get("cargo_gap"));
    differs("gap", cell.get("gap"), coverage.get("gap"));
    if is(cell.get("gate"), "check") {
        differs("dependents", Some(cell.get("dependents").unwrap_or(&empty)), coverage.get("dependents"));
    }
    for name in ["profile", "backends", "test_filter", "filter_kind", "selectors"] {
        if cell.contains(name) || (executing && coverage.contains(name)) {
            differs(name, cell.get(name), coverage.get(name));
        }
    }
    if clippy_satisfied {
        let required = array(coverage.get("companions"));
        let within = names.as_ref().and_then(Json::as_array).is_some_and(|names| {
            required.is_some_and(|required| names.iter().all(|name| contains(required, Some(name))))
        });
        if !within {
            problems.push(format!(
                "malformed-receipt: {label}: the dispatch cell's companions {} are not among the requirement's {}",
                r(names.as_ref()),
                r(coverage.get("companions"))
            ));
        }
    }
    problems
}
