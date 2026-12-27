//! Plan rules for the change-aware members: filter selectors, refined input
//! paths, scope reductions, restored packages, and Linux lint, whole or its
//! Clippy half, supplied by a native environment. Ported from `schema._refined`.

use std::collections::BTreeSet;

use crate::canonical::python::repr_string;
use crate::canonical::{Json, JsonString, Object};

use super::fields::{
    ENVIRONMENTS, FILTER_KINDS, GATES, NATIVE_LINT_ENVIRONMENTS, NATIVE_LINT_FIELDS, NATIVE_LINT_STATES, TEST_INPUT_CELL,
    REDUCTION_FIELDS, REDUCTION_STATES, REFINED_PLAN_FIELDS,
};
use super::selectors::{TEST_FILTER_LIMIT, read_selectors, selector_filter};
use super::reporting::{environment_record, sorted_unique};
use super::support::{
    PyDict, array, eq, is, is_sorted_unique_strings, is_true, member, nonblank_str, normalized_path_list, object, r, shape,
    st, str_list, strings, text,
};
use super::{REFINED_PLAN_SCHEMA_VERSIONS, RESOLVED_PLAN_SCHEMA_VERSION};

/// The Linux environment every reduction credit and native lint credit is
/// about.
const LINUX: &str = "ubuntu-latest";

fn cell_label(entry: &Object) -> String {
    format!("{}/{}/{}", st(entry.get("package")), st(entry.get("environment")), st(entry.get("gate")))
}

fn records<'a>(document: &'a Object, field: &str) -> impl Iterator<Item = &'a Object> {
    array(document.get(field)).unwrap_or_default().iter().filter_map(Json::as_object)
}

/// Every change-aware member a plan of `version`, a generation that predates
/// them, carries (`schema._refined_generation_problems`). Members of the
/// wrong type are left to the field checks.
pub(super) fn generation_problems(document: &Object, version: u32) -> Vec<String> {
    debug_assert!(!REFINED_PLAN_SCHEMA_VERSIONS.contains(&version));
    let mut found: Vec<(String, &str)> = Vec::new();
    for (name, _) in REFINED_PLAN_FIELDS {
        if document.contains(name) {
            found.push(("the document".to_owned(), name));
        }
    }
    for entry in records(document, "packages") {
        for name in ["input_exclusions", "input_additions"] {
            if entry.contains(name) {
                found.push((format!("package {}", st(entry.get("package"))), name));
            }
        }
    }
    for entry in records(document, "cells") {
        let label = format!("cell {}", cell_label(entry));
        for name in ["filter_kind", "selectors", "native_lint", "clippy_evidence"] {
            if entry.contains(name) {
                found.push((label.clone(), name));
            }
        }
        if object(entry.get("evidence")).is_some_and(|evidence| evidence.contains("supplied_by")) {
            found.push((format!("{label} evidence"), "supplied_by"));
        }
    }
    for entry in records(document, "reporting_requirements") {
        let Some(coverage) = object(entry.get("coverage")) else { continue };
        for name in ["filter_kind", "selectors"] {
            if coverage.contains(name) {
                found.push((format!("reporting requirement {} coverage", cell_label(entry)), name));
            }
        }
    }
    found
        .into_iter()
        .map(|(location, member)| {
            format!(
                "malformed-receipt: resolved plan version {version}: {location} carries {member}, which no version \
                 before {RESOLVED_PLAN_SCHEMA_VERSION} defines"
            )
        })
        .collect()
}

/// Every reason the change-aware members of a plan that defines them break
/// the contract.
pub(super) fn refined(document: &Object, packages: &PyDict<'_>) -> Vec<String> {
    let mut problems = Vec::new();
    for entry in records(document, "cells") {
        let label = format!("cell {}", cell_label(entry));
        problems.extend(narrowing(&label, entry, entry));
        if entry.contains("native_lint") {
            problems.extend(native_lint(&label, entry, document.get("event")));
        }
        if let Some(evidence) = object(entry.get("evidence")).filter(|evidence| evidence.contains("supplied_by")) {
            problems.extend(supplied_by(&label, "evidence", entry, evidence));
        }
        if entry.contains("clippy_evidence") {
            problems.extend(clippy_evidence(&label, entry));
        }
    }
    for entry in records(document, "reporting_requirements") {
        if let Some(coverage) = object(entry.get("coverage")) {
            problems.extend(narrowing(&format!("reporting requirement {}", cell_label(entry)), coverage, entry));
        }
    }
    for (name, entry) in packages.iter() {
        problems.extend(refined_inputs(&format!("package {}", name.to_string_lossy()), entry));
    }
    problems.extend(reductions(document));
    if document.contains("restored") {
        problems.extend(restored(document, packages));
    }
    if document.contains("lint_suppliers") {
        problems.extend(lint_suppliers(document));
    }
    problems
}

/// A `test_filter`, its kind, and the selectors it is derived from stand or
/// fall together. `cell` names the environment `record` belongs to.
fn narrowing(label: &str, record: &Object, cell: &Object) -> Vec<String> {
    let mut problems = Vec::new();
    let filtered = record.contains("test_filter");
    for name in ["filter_kind", "selectors"] {
        if filtered && !record.contains(name) {
            problems.push(format!("malformed-receipt: {label} carries a test_filter and no {name}"));
        }
        if !filtered && record.contains(name) {
            problems.push(format!("malformed-receipt: {label} carries {name} and no test_filter"));
        }
    }
    if record.contains("filter_kind") {
        problems.extend(member(
            &format!("{label} filter_kind"),
            record.get("filter_kind"),
            FILTER_KINDS,
            "malformed-receipt",
        ));
        let linux = TEST_INPUT_CELL.0;
        if is(record.get("filter_kind"), "test-input") && !is(cell.get("environment"), linux) {
            problems.push(format!(
                "malformed-receipt: {label} carries a test-input filter, which only {linux} runs"
            ));
        }
    }
    if record.contains("selectors") {
        match read_selectors(label, record.get("selectors")) {
            Err(found) => problems.extend(found),
            Ok(selectors) => {
                let derived = selector_filter(&selectors);
                if filtered && !is(record.get("test_filter"), &derived) {
                    problems.push(format!(
                        "malformed-receipt: {label} test_filter is not the expression its selectors stand for"
                    ));
                }
                if derived.len() > TEST_FILTER_LIMIT {
                    problems.push(format!(
                        "malformed-receipt: {label} test_filter is {} bytes, over the {TEST_FILTER_LIMIT}-byte limit",
                        derived.len()
                    ));
                }
            }
        }
    }
    problems
}

fn native_lint(label: &str, entry: &Object, event: Option<&Json>) -> Vec<String> {
    let mut problems = Vec::new();
    if !is(entry.get("gate"), "lint") || !is(entry.get("environment"), LINUX) || !is(event, "pull_request") {
        problems.push(format!(
            "malformed-receipt: {label} carries native_lint, which only a pull request's {LINUX} lint cell has"
        ));
    }
    let Some(suppliers) = object(entry.get("native_lint")).filter(|suppliers| !suppliers.is_empty()) else {
        problems.push(format!("malformed-receipt: {label} native_lint must be a non-empty object"));
        return problems;
    };
    for (name, verdict) in suppliers.sorted() {
        let where_ = format!("{label} native_lint {}", name.to_string_lossy());
        if !NATIVE_LINT_ENVIRONMENTS.iter().any(|known| *name == *known) {
            problems.push(format!("unknown-environment: {where_} names no environment that can supply Linux lint"));
            continue;
        }
        let found = shape(&where_, Some(verdict), NATIVE_LINT_FIELDS);
        if !found.is_empty() {
            problems.extend(found);
            continue;
        }
        let verdict = object(Some(verdict)).expect("shape checked");
        problems.extend(member(
            &format!("{where_} state"),
            verdict.get("state"),
            NATIVE_LINT_STATES,
            "malformed-receipt",
        ));
        if is(verdict.get("state"), "refused") && !nonblank_str(verdict.get("reason")) {
            problems.push(format!("malformed-receipt: {where_} is refused and names no reason"));
        }
        if is(verdict.get("state"), "eligible") && verdict.contains("reason") {
            problems.push(format!("malformed-receipt: {where_} is eligible and carries a refusal reason"));
        }
    }
    problems
}

/// The evidence that satisfied Clippy on a lint cell that still runs its
/// companions.
fn clippy_evidence(label: &str, entry: &Object) -> Vec<String> {
    let mut problems = Vec::new();
    if !is(entry.get("gate"), "lint")
        || !is(entry.get("environment"), LINUX)
        || !is(entry.get("execution"), "execute")
        || !is_true(entry.get("companions_only"))
    {
        problems.push(format!(
            "malformed-receipt: {label} carries clippy_evidence, which only an executing companion-only {LINUX} lint \
             cell has"
        ));
    }
    let Some(evidence) = object(entry.get("clippy_evidence")) else {
        problems.push(format!("malformed-receipt: {label} clippy_evidence must be an object"));
        return problems;
    };
    problems.extend(member(
        &format!("{label} clippy_evidence outcome"),
        evidence.get("outcome"),
        &["pass"],
        "malformed-receipt",
    ));
    for field in ["package", "environment", "gate"] {
        if !eq(evidence.get(field), entry.get(field)) {
            problems.push(format!(
                "malformed-receipt: {label} clippy_evidence {field} is {}, but the cell's is {}",
                r(evidence.get(field)),
                r(entry.get(field))
            ));
        }
    }
    if evidence.contains("supplied_by") {
        problems.extend(supplied_by(label, "clippy_evidence", entry, evidence));
    }
    problems
}

/// `evidence` is the cell's `field`: `evidence` on a reused cell, or
/// `clippy_evidence` on one that still executes.
fn supplied_by(label: &str, field: &str, entry: &Object, evidence: &Object) -> Vec<String> {
    let mut problems = member(
        &format!("{label} {field} supplied_by"),
        evidence.get("supplied_by"),
        NATIVE_LINT_ENVIRONMENTS,
        "unknown-environment",
    );
    if !problems.is_empty() {
        return problems;
    }
    let supplier = evidence.get("supplied_by").and_then(Json::as_str).expect("a known environment");
    let eligible = object(entry.get("native_lint"))
        .and_then(|suppliers| object(suppliers.get(supplier)))
        .is_some_and(|verdict| is(verdict.get("state"), "eligible"));
    let (execution, holder) = if field == "evidence" { ("reuse", "a reused") } else { ("execute", "an executing") };
    if !is(entry.get("execution"), execution) || !eligible {
        problems.push(format!(
            "malformed-receipt: {label} {field} is supplied by {supplier}, which only {holder} cell whose \
             native_lint calls that environment eligible accepts"
        ));
    }
    problems
}

/// The files the identity of a package's cells leaves out of, and adds to,
/// its `input_paths`.
fn refined_inputs(label: &str, entry: &Object) -> Vec<String> {
    let mut problems = Vec::new();
    let present: Vec<&str> =
        ["input_exclusions", "input_additions"].into_iter().filter(|name| entry.contains(name)).collect();
    if present.is_empty() {
        return problems;
    }
    if present.len() == 1 {
        problems.push(format!(
            "malformed-receipt: {label} carries {} alone; input_exclusions and input_additions are written together",
            present[0]
        ));
    }
    let Some(inputs) = array(entry.get("input_paths")).and_then(strings) else {
        problems.push(format!("malformed-receipt: {label} refines input_paths it does not carry"));
        return problems;
    };
    let covered = |path: &JsonString| {
        let path = path.to_string_lossy();
        inputs.iter().any(|input| {
            let input = input.to_string_lossy();
            path.strip_prefix(&*input).is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
        })
    };
    for name in present {
        let found = normalized_path_list(&format!("{label} {name}"), entry.get(name));
        if !found.is_empty() {
            problems.extend(found);
            continue;
        }
        let excludes = name == "input_exclusions";
        for path in array(entry.get(name)).and_then(strings).unwrap_or_default() {
            if covered(path) != excludes {
                let why = if excludes { "no input path covers" } else { "an input path already covers" };
                problems.push(format!("malformed-receipt: {label} {name} names {}, which {why}", repr_string(path)));
            }
        }
    }
    problems
}

/// `reductions`, and the `reduced_packages` derived from it.
fn reductions(document: &Object) -> Vec<String> {
    let mut problems = Vec::new();
    let mut linux: BTreeSet<&JsonString> = BTreeSet::new();
    let entries = array(document.get("reductions"));
    if entries.is_none() {
        problems.push("malformed-receipt: resolved plan reductions must be a list".to_owned());
    }
    let mut keys: Vec<[&JsonString; 3]> = Vec::new();
    for (index, item) in entries.unwrap_or_default().iter().enumerate() {
        let where_ = format!("resolved plan reductions[{index}]");
        let found = shape(&where_, Some(item), REDUCTION_FIELDS);
        if !found.is_empty() {
            problems.extend(found);
            continue;
        }
        let entry = object(Some(item)).expect("shape checked");
        let named = [
            ("environment", ENVIRONMENTS, "unknown-environment"),
            ("gate", GATES, "unknown-gate"),
            ("state", REDUCTION_STATES, "malformed-receipt"),
        ];
        let mut found: Vec<String> = named
            .iter()
            .flat_map(|(field, allowed, code)| member(&format!("{where_} {field}"), entry.get(field), allowed, code))
            .collect();
        if !nonblank_str(entry.get("package")) {
            found.push(format!("malformed-receipt: {where_} package must be a non-empty string"));
        }
        let reasons = array(entry.get("reasons")).filter(|reasons| !reasons.is_empty());
        if !reasons.is_some_and(|reasons| reasons.iter().all(|reason| nonblank_str(Some(reason)))) {
            found.push(format!("malformed-receipt: {where_} reasons must be a non-empty list of non-empty strings"));
        }
        if !found.is_empty() {
            problems.extend(found);
            continue;
        }
        let key = ["package", "environment", "gate"].map(|field| text(entry.get(field)).expect("checked above"));
        keys.push(key);
        if *key[1] == *LINUX {
            linux.insert(key[0]);
        }
        let cell = records(document, "cells").find(|cell| {
            ["package", "environment", "gate"]
                .iter()
                .zip(key)
                .all(|(field, name)| text(cell.get(field)).is_some_and(|found| found == name))
        });
        let label = key.map(|part| part.to_string_lossy()).join("/");
        if is(entry.get("state"), "filtered") && !cell.is_some_and(|cell| cell.contains("test_filter")) {
            problems.push(format!(
                "malformed-receipt: {where_} calls {label} filtered, which is no cell with a test_filter"
            ));
        }
        // A companion-only cell may stand where the Cargo work was omitted.
        if is(entry.get("state"), "omitted") && cell.is_some_and(|cell| !is_true(cell.get("companions_only"))) {
            problems.push(format!("malformed-receipt: {where_} calls {label} omitted, but the plan carries its cell"));
        }
    }
    if !keys.windows(2).all(|pair| pair[0] < pair[1]) {
        problems.push("malformed-receipt: resolved plan reductions must be sorted by cell and unique".to_owned());
    }
    let listed = array(document.get("reduced_packages")).and_then(strings);
    if !listed.is_some_and(|listed| listed.iter().copied().eq(linux.iter().copied())) {
        problems.push(format!(
            "malformed-receipt: resolved plan reduced_packages must be the sorted packages reductions names on {LINUX}"
        ));
    }
    problems
}

/// The packages a verified run receipt sent back to Linux scope: selected
/// here, and so not covered by another event's proof of Linux.
fn restored(document: &Object, packages: &PyDict<'_>) -> Vec<String> {
    let mut problems = str_list("resolved plan restored", document.get("restored"), None);
    let Some(names) = array(document.get("restored")).and_then(strings).filter(|names| !names.is_empty()) else {
        if problems.is_empty() {
            problems.push("malformed-receipt: resolved plan restored must be a non-empty list".to_owned());
        }
        return problems;
    };
    if !is_sorted_unique_strings(&names) {
        problems.push("malformed-receipt: resolved plan restored must be sorted and unique".to_owned());
    }
    for name in names.iter().filter(|name| packages.get(name).is_none()) {
        problems.push(format!(
            "unknown-package: resolved plan restored names {}, which the plan carries no record for",
            repr_string(name)
        ));
    }
    if records(document, "proven_environments").any(|entry| is(entry.get("name"), LINUX)) {
        problems.push(format!("malformed-receipt: resolved plan restored packages to {LINUX} and calls it proven"));
    }
    problems
}

/// The environment records of the native lints the plan schedules nothing
/// for, whose local results may still stand for Linux lint.
fn lint_suppliers(document: &Object) -> Vec<String> {
    let mut problems = Vec::new();
    if !is(document.get("event"), "pull_request") {
        problems.push(
            "malformed-receipt: resolved plan carries lint_suppliers, which only a pull request's plan has".to_owned(),
        );
    }
    let Some(entries) = array(document.get("lint_suppliers")).filter(|entries| !entries.is_empty()) else {
        problems.push("malformed-receipt: resolved plan lint_suppliers must be a non-empty list".to_owned());
        return problems;
    };
    let mut names: Vec<Vec<&JsonString>> = Vec::new();
    for (index, entry) in entries.iter().enumerate() {
        let where_ = format!("resolved plan lint_suppliers[{index}]");
        let (found, record) = environment_record(&where_, entry, NATIVE_LINT_ENVIRONMENTS);
        problems.extend(found);
        let Some((_, name)) = record else { continue };
        names.push(vec![name]);
        if records(document, "environments").any(|scheduled| text(scheduled.get("name")) == Some(name)) {
            problems.push(format!(
                "malformed-receipt: {where_} names {}, which the plan also schedules",
                repr_string(name)
            ));
        }
    }
    problems.extend(sorted_unique("lint_suppliers", &names, "environment"));
    problems
}
