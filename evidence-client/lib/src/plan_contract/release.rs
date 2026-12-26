//! `schema._release_scope`, `_release_comparison`, and
//! `release_verdict_problems`, ported.

use std::cmp::Ordering;

use crate::canonical::{Json, JsonString, Object};

use super::fields::{
    RELEASE_COMPARISON_FIELDS, RELEASE_COMPARISON_REASONS, RELEASE_SCOPE_FIELDS, RELEASE_VERDICT_FIELDS,
    RELEASE_VERDICT_PACKAGE_FIELDS, RELEASE_VERDICT_VIOLATION_FIELDS,
};
use super::support::{
    PyDict, array, contains, eq, is, is_normalized_relative_path, is_sorted_unique_strings, is_version,
    key_set_is, member, nonempty_str, object, positive_int, r, sha, shape, str_list, strings, text, truthy,
};

/// Every reason `verdict` is not one `release-guard check` result, located
/// under `where_` (`schema.release_verdict_problems`). Shape and ordering
/// only.
pub fn release_verdict_problems(where_: &str, verdict: &Json) -> Vec<String> {
    let mut problems = shape(where_, Some(verdict), RELEASE_VERDICT_FIELDS);
    if !problems.is_empty() {
        return problems;
    }
    let verdict = verdict.as_object().expect("shape checked");
    if !is_version(verdict.get("schema_version"), 1) {
        problems.push(format!("malformed-receipt: {where_} schema_version must be 1"));
    }
    for name in ["base", "head", "base_tree", "head_tree"] {
        problems.extend(sha(&format!("{where_} {name}"), verdict.get(name)));
    }
    let outcome = verdict.get("outcome");
    problems.extend(member(&format!("{where_} outcome"), outcome, &["conforming", "rejected"], "malformed-receipt"));
    let packages: &[Json] = match array(verdict.get("packages")) {
        Some(packages) => packages,
        None => {
            problems.push(format!("malformed-receipt: {where_} packages must be a list"));
            &[]
        }
    };
    for entry in packages {
        let mut found = shape(&format!("{where_} package"), Some(entry), RELEASE_VERDICT_PACKAGE_FIELDS);
        if found.is_empty() && !entry.as_object().is_some_and(|entry| entry.iter().all(|(_, value)| nonempty_str(Some(value)))) {
            found = vec![format!(
                "malformed-receipt: {where_} package {} must hold non-empty strings",
                r(Some(entry))
            )];
        }
        problems.extend(found);
    }
    let names: Vec<&JsonString> =
        packages.iter().filter_map(|entry| text(entry.as_object()?.get("name"))).collect();
    if names.len() == packages.len() && !is_sorted_unique_strings(&names) {
        problems.push(format!("malformed-receipt: {where_} packages must be sorted by distinct name"));
    }
    let paths = verdict.get("paths");
    match array(paths).filter(|paths| paths.iter().all(|path| nonempty_str(Some(path)))) {
        None => problems.push(format!("malformed-receipt: {where_} paths must be a list of non-empty strings")),
        Some(paths) => {
            if !is_sorted_unique_strings(&strings(paths).unwrap_or_default()) {
                problems.push(format!("malformed-receipt: {where_} paths must be sorted and distinct"));
            }
        }
    }
    let violations: &[Json] = match array(verdict.get("violations")) {
        Some(violations) => violations,
        None => {
            problems.push(format!("malformed-receipt: {where_} violations must be a list"));
            &[]
        }
    };
    let mut keys: Vec<[&JsonString; 3]> = Vec::new();
    for entry in violations {
        let mut found = shape(&format!("{where_} violation"), Some(entry), RELEASE_VERDICT_VIOLATION_FIELDS);
        let fields = entry.as_object();
        let held = fields.is_some_and(|fields| {
            text(fields.get("path")).is_some() && nonempty_str(fields.get("code")) && nonempty_str(fields.get("detail"))
        });
        if found.is_empty() && !held {
            found = vec![format!(
                "malformed-receipt: {where_} violation {} must hold a path, code, and detail",
                r(Some(entry))
            )];
        }
        let ok = found.is_empty();
        problems.extend(found);
        if ok && let Some(fields) = fields {
            let part = |name| text(fields.get(name)).expect("checked string");
            keys.push([part("path"), part("code"), part("detail")]);
        }
    }
    if keys.len() == violations.len() && !keys.windows(2).all(|pair| pair[0].cmp(&pair[1]) != Ordering::Greater) {
        problems.push(format!("malformed-receipt: {where_} violations must be sorted"));
    }
    if is(outcome, "conforming") && (packages.is_empty() || !truthy(paths) || !violations.is_empty()) {
        problems.push(format!(
            "malformed-receipt: {where_} is conforming and must name packages and paths with no violation"
        ));
    }
    if is(outcome, "rejected") && violations.is_empty() {
        problems.push(format!("malformed-receipt: {where_} is rejected and must locate a violation"));
    }
    problems
}

/// `schema._release_scope`.
pub(super) fn release_scope(document: &Object, packages: &PyDict<'_>) -> Vec<String> {
    let where_ = "resolved plan release_scope";
    let scope = document.get("release_scope");
    let mut problems = shape(where_, scope, RELEASE_SCOPE_FIELDS);
    if !problems.is_empty() {
        return problems;
    }
    let scope = object(scope).expect("shape checked");
    let names = scope.get("packages");
    let names_shape = str_list(&format!("{where_} packages"), names, None);
    let names_valid = names_shape.is_empty();
    problems.extend(names_shape);
    let listed = array(names).and_then(strings).filter(|_| names_valid);
    if let Some(listed) = &listed {
        if !is_sorted_unique_strings(listed) {
            problems.push(format!("malformed-receipt: {where_} packages must be sorted and distinct"));
        }
        for name in listed {
            if packages.get(name).is_none() {
                problems.push(format!(
                    "unknown-package: {where_} names candidate {}, which holds no package record",
                    crate::canonical::python::repr_string(name)
                ));
            }
        }
    }
    match array(scope.get("ineligible_packages")) {
        None => problems.push(format!("malformed-receipt: {where_} ineligible_packages must be a list")),
        Some(refused) => {
            for entry in refused {
                let well_formed = entry.as_object().filter(|fields| {
                    key_set_is(fields, &["package", "reason"])
                        && nonempty_str(fields.get("package"))
                        && nonempty_str(fields.get("reason"))
                });
                let Some(fields) = well_formed else {
                    problems.push(format!(
                        "malformed-receipt: {where_} ineligible_packages entry {} must be {{package, reason}} with \
                         non-empty strings",
                        r(Some(entry))
                    ));
                    continue;
                };
                let package = text(fields.get("package")).expect("checked string");
                let selected = listed.as_ref().is_some_and(|listed| listed.contains(&package));
                if packages.get(package).is_some() || selected {
                    problems.push(format!(
                        "unknown-package: {where_} reports {} as ineligible and must not also select it",
                        r(fields.get("package"))
                    ));
                }
            }
        }
    }
    let empty = scope.get("environments_without_cells");
    problems.extend(str_list(&format!("{where_} environments_without_cells"), empty, None));
    if let (Some(empty), Some(environments)) = (array(empty), array(document.get("environments"))) {
        let cells = super::support::py_iter(document.get("cells"));
        let owned: Vec<Option<&Json>> =
            cells.iter().filter_map(Json::as_object).map(|cell| cell.get("environment")).collect();
        let expected: Vec<Json> = environments
            .iter()
            .filter_map(Json::as_object)
            .filter(|environment| !owned.iter().any(|known| eq(*known, environment.get("name"))))
            .map(|environment| environment.get("name").cloned().unwrap_or(Json::Null))
            .collect();
        let expected = Json::Array(expected);
        let empty = Json::Array(empty.to_vec());
        if !eq(Some(&empty), Some(&expected)) {
            problems.push(format!(
                "malformed-receipt: {where_} environments_without_cells is {}, but the plan's cell-less environments \
                 are {}",
                r(Some(&empty)),
                r(Some(&expected))
            ));
        }
    }
    problems
}

/// `schema._release_comparison`.
pub(super) fn release_comparison(document: &Object) -> Vec<String> {
    let where_ = "resolved plan release_comparison";
    let value = document.get("release_comparison");
    let mut problems = shape(where_, value, RELEASE_COMPARISON_FIELDS);
    if !problems.is_empty() {
        return problems;
    }
    let value = object(value).expect("shape checked");
    let outcome = value.get("outcome");
    let outcomes: Vec<&str> = RELEASE_COMPARISON_REASONS.iter().map(|(outcome, _)| *outcome).collect();
    problems.extend(member(&format!("{where_} outcome"), outcome, &outcomes, "malformed-receipt"));
    if !problems.is_empty() {
        return problems;
    }
    let outcome_text = text(outcome).and_then(JsonString::as_str).unwrap_or_default();
    let reasons = RELEASE_COMPARISON_REASONS
        .iter()
        .find(|(known, _)| *known == outcome_text)
        .map(|(_, reasons)| *reasons)
        .unwrap_or_default();
    problems.extend(member(&format!("{where_} reason"), value.get("reason"), reasons, "malformed-receipt"));
    problems.extend(sha(&format!("{where_} head"), value.get("head")));
    if !eq(value.get("head"), document.get("head")) {
        problems.push(format!("malformed-receipt: {where_} head differs from the plan's head"));
    }
    let decided = outcome_text != "unavailable";
    for name in ["pr", "base", "verdict"] {
        if decided && !value.contains(name) {
            problems.push(format!("malformed-receipt: {where_} is {outcome_text} and must carry {name}"));
        }
    }
    if value.contains("verdict") && !decided {
        problems.push(format!("malformed-receipt: {where_} is unavailable and must not carry a verdict"));
    }
    if value.contains("pr") && !positive_int(value.get("pr")) {
        problems.push(format!("malformed-receipt: {where_} pr must be a positive integer"));
    }
    if value.contains("base") {
        problems.extend(sha(&format!("{where_} base"), value.get("base")));
    }
    let changelog_input = is(value.get("reason"), "changelog-input");
    if changelog_input != value.contains("path") {
        problems.push(format!("malformed-receipt: {where_} carries path exactly on changelog-input"));
    }
    if value.contains("path") && !text(value.get("path")).is_some_and(is_normalized_relative_path) {
        problems.push(format!("malformed-receipt: {where_} path must be a repository path"));
    }
    if let Some(verdict) = value.get("verdict").filter(|_| decided) {
        let found = release_verdict_problems(&format!("{where_} verdict"), verdict);
        let clean = found.is_empty();
        problems.extend(found);
        if clean && let Some(verdict) = verdict.as_object() {
            let expected = if is(value.get("reason"), "guard-rejected") { "rejected" } else { "conforming" };
            if !is(verdict.get("outcome"), expected) {
                problems.push(format!(
                    "malformed-receipt: {where_} {} needs a {expected} verdict",
                    super::support::st(value.get("reason"))
                ));
            }
            if !eq(verdict.get("head"), value.get("head")) || !eq(verdict.get("base"), value.get("base")) {
                problems.push(format!("malformed-receipt: {where_} verdict compares other commits"));
            }
            if value.contains("path") {
                let changelogs: Vec<Json> = array(verdict.get("packages"))
                    .unwrap_or_default()
                    .iter()
                    .filter_map(|package| package.as_object()?.get("changelog").cloned())
                    .collect();
                if !contains(&changelogs, value.get("path")) {
                    problems.push(format!(
                        "malformed-receipt: {where_} path is not a released package's changelog"
                    ));
                }
            }
        }
    }
    let environments = value.get("applied_environments");
    let environments_shape = str_list(&format!("{where_} applied_environments"), environments, None);
    let environments_valid = environments_shape.is_empty();
    problems.extend(environments_shape);
    if let Some(applied) = array(environments).and_then(strings).filter(|_| environments_valid) {
        let planned: Vec<&JsonString> = array(document.get("environments"))
            .unwrap_or_default()
            .iter()
            .filter_map(|environment| text(environment.as_object()?.get("name")))
            .collect();
        if !is_sorted_unique_strings(&applied) {
            problems.push(format!(
                "malformed-receipt: {where_} applied_environments must be sorted and distinct"
            ));
        }
        if !applied.iter().all(|name| planned.contains(name)) {
            problems.push(format!(
                "malformed-receipt: {where_} applied_environments names an unplanned environment"
            ));
        }
        if !applied.is_empty() && outcome_text != "conforming" {
            problems.push(format!(
                "malformed-receipt: {where_} applies an {outcome_text} comparison to the selection"
            ));
        }
    }
    problems
}
