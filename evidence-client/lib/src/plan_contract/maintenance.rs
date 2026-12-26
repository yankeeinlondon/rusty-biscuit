//! Plan rules for companion-only cells and maintenance attachments.
//!
//! A `companions_only` cell runs its companions and nothing else: on lint
//! there is no Clippy, on L1 no Cargo build, profile, filter, or tests. A
//! companion record that carries `maintenance` is an attachment of a
//! registered maintenance suite: its sorted, canonical `inputs` are the
//! files its result is bound to, and its sorted `cases` are exactly the
//! results an L1 run must report (a lint attachment lists none). A
//! companion-only L1 may carry `cargo_gap`, the governed Cargo
//! capability gap its owner's Cargo half stands under on that environment.

use crate::canonical::{Json, JsonString, Object};

use super::fields::{MAINTENANCE_ATTACHMENT_FIELDS, MAINTENANCE_COMPANION_GATES};
use super::support::{array, is, is_true, nonblank_str, normalized_path_list, object, r, shape, st, str_list, strings};
use super::{PolicyDate, RESOLVED_PLAN_SCHEMA_VERSION, REPORTING_PLAN_SCHEMA_VERSION};

/// Every maintenance shape a plan of `version`, a generation that predates
/// them, carries (`schema._maintenance_generation_problems`): a
/// companion-only L1 cell or requirement row, a `maintenance` attachment, a
/// `cargo_gap`, and a coverage anchor's `component_coverage` or required
/// cell `components`. Members of the wrong type are left to the field
/// checks.
pub(super) fn generation_problems(document: &Object, version: u32) -> Vec<String> {
    let mut found: Vec<(String, &str)> = Vec::new();
    let cell_label = |entry: &Object| {
        format!("{}/{}/{}", st(entry.get("package")), st(entry.get("environment")), st(entry.get("gate")))
    };
    for entry in array(document.get("cells")).unwrap_or_default().iter().filter_map(Json::as_object) {
        let label = format!("cell {}", cell_label(entry));
        if is(entry.get("gate"), "L1") && is_true(entry.get("companions_only")) {
            found.push((label.clone(), "companions_only"));
        }
        for (index, companion) in array(entry.get("companions")).unwrap_or_default().iter().enumerate() {
            if companion.as_object().is_some_and(|companion| companion.contains("maintenance")) {
                found.push((format!("{label} companions[{index}]"), "maintenance"));
            }
        }
        if entry.contains("cargo_gap") {
            found.push((label, "cargo_gap"));
        }
    }
    for entry in array(document.get("reporting_requirements")).unwrap_or_default().iter().filter_map(Json::as_object) {
        let Some(coverage) = object(entry.get("coverage")) else {
            continue;
        };
        let label = format!("reporting requirement {} coverage", cell_label(entry));
        if is(entry.get("gate"), "L1") && is_true(coverage.get("companions_only")) {
            found.push((label.clone(), "companions_only"));
        }
        if coverage.contains("cargo_gap") {
            found.push((label, "cargo_gap"));
        }
    }
    for entry in array(document.get("coverage_anchors")).unwrap_or_default().iter().filter_map(Json::as_object) {
        let label = format!("coverage anchor {}", st(entry.get("environment")));
        for cell in array(entry.get("required_cells")).unwrap_or_default().iter().filter_map(Json::as_object) {
            if cell.contains("components") {
                found.push((
                    format!("{label} required cell {}/{}", st(cell.get("package")), st(cell.get("gate"))),
                    "components",
                ));
            }
        }
        if entry.contains("component_coverage") {
            found.push((label, "component_coverage"));
        }
    }
    found
        .into_iter()
        .map(|(location, member)| {
            format!(
                "malformed-receipt: resolved plan version {version} {location} carries {member}, which only versions \
                 {RESOLVED_PLAN_SCHEMA_VERSION} and {REPORTING_PLAN_SCHEMA_VERSION} define"
            )
        })
        .collect()
}

/// Every reason `entry`'s companion-only marker, companions, and Cargo gap
/// break the contract, located under `label`.
pub(super) fn cell_problems(label: &str, entry: &Object, today: PolicyDate) -> Vec<String> {
    let mut problems = Vec::new();
    let gate = entry.get("gate");
    let companions_only = entry.contains("companions_only");
    if companions_only {
        if !is_true(entry.get("companions_only")) {
            problems.push(format!(
                "malformed-receipt: {label} carries companions_only, which is present only to assert the cell's \
                 work IS its companions"
            ));
        }
        if !MAINTENANCE_COMPANION_GATES.iter().any(|known| is(gate, known)) {
            problems.push(format!(
                "malformed-receipt: {label} is companions-only, which only a lint or L1 cell can be"
            ));
        }
        if !array(entry.get("companions")).is_some_and(|companions| !companions.is_empty()) {
            problems.push(format!(
                "malformed-receipt: {label} is companions-only and names no companion, so it would run nothing at all"
            ));
        }
        if is(gate, "L1") && is_true(entry.get("companions_only")) {
            for name in ["profile", "test_filter", "build", "backends"] {
                if entry.contains(name) {
                    problems.push(format!(
                        "malformed-receipt: {label} is a companion-only L1 cell and carries {name}, which only Cargo \
                         work uses"
                    ));
                }
            }
            if !array(entry.get("target_kinds")).is_some_and(<[Json]>::is_empty) {
                problems.push(format!(
                    "malformed-receipt: {label} is a companion-only L1 cell, so it compiles no target kind"
                ));
            }
        }
    }
    if let Some(companions) = entry.get("companions") {
        match array(Some(companions)) {
            None => problems.push(format!("malformed-receipt: {label} companions must be a list")),
            Some(items) => {
                for (index, companion) in items.iter().enumerate() {
                    problems.extend(attachment_problems(&format!("{label} companions[{index}]"), companion, gate));
                }
            }
        }
    }
    if entry.contains("cargo_gap") {
        // The gap describes the Cargo half, so a reused or omitted
        // companion-only cell keeps it.
        if !(is(gate, "L1") && is_true(entry.get("companions_only"))) {
            problems.push(format!(
                "malformed-receipt: {label} carries cargo_gap, which only a companion-only L1 cell stands beside"
            ));
        }
        if entry.contains("gap") {
            problems.push(format!(
                "malformed-receipt: {label} carries both gap and cargo_gap; a whole-cell gap runs nothing"
            ));
        }
        problems.extend(cargo_gap_problems(label, entry.get("cargo_gap"), today));
    }
    problems
}

/// Every reason one companion record's `maintenance` attachment is malformed.
/// A record without the member is an ordinary companion and is not judged
/// here.
fn attachment_problems(label: &str, companion: &Json, gate: Option<&Json>) -> Vec<String> {
    let Some(companion) = companion.as_object() else {
        return vec![format!("malformed-receipt: {label} must be an object")];
    };
    if !companion.contains("maintenance") {
        return Vec::new();
    }
    let where_ = format!("{label} maintenance");
    let attachment = companion.get("maintenance");
    let mut problems = shape(&where_, attachment, MAINTENANCE_ATTACHMENT_FIELDS);
    if !problems.is_empty() {
        return problems;
    }
    let attachment = object(attachment).expect("shape checked");
    if !nonblank_str(companion.get("recipe")) {
        problems.push(format!(
            "malformed-receipt: {label} is a maintenance attachment with no recipe, so nothing could run it"
        ));
    }
    let inputs = attachment.get("inputs");
    problems.extend(normalized_path_list(&format!("{where_} inputs"), inputs));
    if array(inputs).is_some_and(<[Json]>::is_empty) {
        problems.push(format!("malformed-receipt: {where_} inputs is empty, so its result would be bound to nothing"));
    }
    let cases = attachment.get("cases");
    let case_problems = str_list(&format!("{where_} cases"), cases, None);
    let cases_valid = case_problems.is_empty();
    problems.extend(case_problems);
    if cases_valid {
        let listed = array(cases).and_then(strings).unwrap_or_default();
        if !listed.windows(2).all(|pair| pair[0] < pair[1]) {
            problems.push(format!("malformed-receipt: {where_} cases must be sorted and unique"));
        }
        if listed.iter().any(|case| !is_case_id(case)) {
            problems.push(format!("malformed-receipt: {where_} cases must be nonempty lowercase identifiers"));
        }
        if is(gate, "lint") && !listed.is_empty() {
            problems.push(format!(
                "malformed-receipt: {where_} lists cases on a lint cell; a syntax check reports one outcome"
            ));
        }
        if is(gate, "L1") && listed.is_empty() {
            problems.push(format!(
                "malformed-receipt: {where_} lists no case on an L1 cell, so its result could prove no behavior"
            ));
        }
    }
    problems
}

fn is_case_id(case: &JsonString) -> bool {
    let text = case.to_string_lossy();
    !text.is_empty() && text.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

/// Every reason a `cargo_gap` is not a governed, unexpired capability gap.
fn cargo_gap_problems(label: &str, value: Option<&Json>, today: PolicyDate) -> Vec<String> {
    let Some(gap) = object(value) else {
        return vec![format!("malformed-receipt: {label} cargo_gap must be an object, got {}", r(value))];
    };
    let mut problems = Vec::new();
    if !is_true(gap.get("governed")) {
        problems.push(format!(
            "malformed-receipt: {label} cargo_gap is not governed; only an accepted gap may excuse the Cargo half"
        ));
    }
    for name in ["capability", "owner", "reason", "policy"] {
        if !nonblank_str(gap.get(name)) {
            problems.push(format!("malformed-receipt: {label} cargo_gap {name} must be a nonempty string"));
        }
    }
    match gap.get("expiry").and_then(Json::as_str).and_then(PolicyDate::parse) {
        None => problems.push(format!(
            "malformed-receipt: {label} cargo_gap expiry must be a YYYY-MM-DD date, got {}",
            r(gap.get("expiry"))
        )),
        Some(expiry) if expiry < today => problems.push(format!(
            "malformed-receipt: {label} cargo_gap expired on {}; an expired gap excuses nothing",
            r(gap.get("expiry"))
        )),
        Some(_) => {}
    }
    problems
}
