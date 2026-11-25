//! The per-cell rules of `schema.py`: `_cell_backends`, `_cell_consistency`,
//! `blocking_evidence_problems`, and `known_failure_problems`, ported.

use std::collections::HashSet;

use crate::canonical::{Json, Object};

use super::fields::{BLOCKING_EVIDENCE_FIELDS, BLOCKING_KINDS, BLOCKING_REFERENCE_FIELDS, BUILD_GATES};
use super::support::{
    array, contains, eq, hex, is, is_bool, is_in, is_true, nonblank_str, object, r, str_list, text, truthy, type_name,
};

/// `schema._cell_backends`.
pub(super) fn cell_backends(label: &str, entry: &Object, package: Option<&Object>) -> Vec<String> {
    let mut problems = Vec::new();
    let executing_l2 = is(entry.get("execution"), "execute") && is(entry.get("gate"), "L2");
    if !entry.contains("backends") {
        if executing_l2 {
            problems.push(format!(
                "malformed-receipt: {label} will execute the L2 tier but names no required backend; the producer \
                 could not know what to prove"
            ));
        }
        return problems;
    }
    if !executing_l2 {
        problems.push(format!(
            "malformed-receipt: {label} carries required backends but is not an executing L2 cell"
        ));
    }
    let backends = entry.get("backends");
    let Some(items) = array(backends).filter(|items| !items.is_empty()) else {
        problems.push(format!("malformed-receipt: {label} backends must be a non-empty list of strings"));
        return problems;
    };
    problems.extend(str_list(&format!("{label} backends"), backends, None));
    if let Some(declared) = package.and_then(|package| array(package.get("l2_backends"))) {
        for backend in items {
            if backend.as_json_string().is_some() && !contains(declared, Some(backend)) {
                problems.push(format!(
                    "malformed-receipt: {label} requires backend {}, which its package does not declare in l2_backends",
                    r(Some(backend))
                ));
            }
        }
    }
    problems
}

/// Every reason `value` is not a blocking disposition, located under `label`
/// (`schema.blocking_evidence_problems`). `keys` are the extra members an
/// `affected_scope.py --blocking-evidence` entry carries. Problems carry no
/// rejection code; a plan reader prefixes one.
pub fn blocking_evidence_problems(label: &str, value: &Json, keys: &[&str]) -> Vec<String> {
    let Some(disposition) = value.as_object() else {
        return vec![format!("{label} must be an object, got {}", type_name(value))];
    };
    let mut problems: Vec<String> = disposition
        .sorted()
        .into_iter()
        .filter(|(name, _)| !keys.iter().chain(BLOCKING_EVIDENCE_FIELDS).any(|known| *name == known))
        .map(|(name, _)| format!("{label}/{} is not a blocking-evidence member", name.to_string_lossy()))
        .collect();
    for name in keys.iter().chain(&["reason"]) {
        if !nonblank_str(disposition.get(name)) {
            problems.push(format!("{label}/{name} must be a nonempty string"));
        }
    }
    if !is_in(disposition.get("kind"), BLOCKING_KINDS) {
        problems.push(format!(
            "{label}/kind must be one of {}, got {}",
            BLOCKING_KINDS.join(", "),
            r(disposition.get("kind"))
        ));
    }
    let Some(references) = array(disposition.get("references")).filter(|items| !items.is_empty()) else {
        problems.push(format!("{label}/references must be a nonempty list"));
        return problems;
    };
    let mut seen: HashSet<Vec<String>> = HashSet::new();
    for (index, reference) in references.iter().enumerate() {
        let where_ = format!("{label}/references/{index}");
        let Some(reference) = reference.as_object() else {
            problems.push(format!("{where_} must be an object, got {}", type_name(reference)));
            continue;
        };
        for (name, _) in reference.sorted() {
            if !BLOCKING_REFERENCE_FIELDS.iter().any(|known| name == known) {
                problems.push(format!("{where_}/{} is not a reference member", name.to_string_lossy()));
            }
        }
        for name in BLOCKING_REFERENCE_FIELDS {
            if !nonblank_str(reference.get(name)) {
                problems.push(format!("{where_}/{name} must be a nonempty string"));
            }
        }
        let identity: Vec<String> = BLOCKING_REFERENCE_FIELDS.iter().map(|name| r(reference.get(name))).collect();
        if !seen.insert(identity) {
            problems.push(format!("{where_} repeats an earlier reference"));
        }
    }
    problems
}

/// Every reason `evidence` is not a known failure's legacy evidence locator
/// (`schema.known_failure_problems`). Pass [`Json::Null`] for an absent one.
pub fn known_failure_problems(label: &str, evidence: &Json) -> Vec<String> {
    let Some(evidence) = evidence.as_object() else {
        return vec![format!("malformed-receipt: {label} known failure evidence must be an object")];
    };
    let mut problems = Vec::new();
    for field in ["package", "environment", "gate", "origin", "reason"] {
        if !nonblank_str(evidence.get(field)) {
            problems.push(format!("malformed-receipt: {label} /{field} must be a nonempty string"));
        }
    }
    if !is(evidence.get("outcome"), "fail") || !is_in(evidence.get("origin"), &["local", "prior-local"]) {
        problems.push(format!("malformed-receipt: {label} must name a verified off-run failure"));
    }
    let locator = object(evidence.get("evidence"));
    let cited = locator.is_some_and(|locator| {
        text(locator.get("ref")).and_then(|reference| reference.as_str()).is_some_and(|reference| {
            reference.starts_with("r2:") || reference.starts_with("inbox:")
        }) && text(locator.get("observation")).is_some_and(|observation| !observation.is_empty())
            && hex(locator.get("commit"), 40, 40)
    });
    if !cited {
        problems.push(format!(
            "malformed-receipt: {label} /evidence must cite an R2 or inbox observation at a full commit"
        ));
    }
    problems
}

/// `schema._cell_consistency`.
pub(super) fn cell_consistency(label: &str, entry: &Object) -> Vec<String> {
    let mut problems = Vec::new();
    let (execution, origin, state) = (entry.get("execution"), entry.get("origin"), entry.get("state"));
    let evidence_origin = is_in(origin, &["local", "prior-local"]);
    if !is_bool(entry.get("reusable")) {
        problems.push(format!("malformed-receipt: {label} reusable must be a boolean"));
    }
    if is(execution, "reuse") && entry.get("reusable") == Some(&Json::Bool(false)) {
        problems.push(format!("malformed-receipt: {label} is reused although no evidence may satisfy it"));
    }
    if is(execution, "reuse") && !evidence_origin {
        problems.push(format!(
            "malformed-receipt: {label} is reused but its origin is {}; a reused cell is satisfied by local or \
             prior-local evidence",
            r(origin)
        ));
    }
    if is(execution, "reuse") && !truthy(entry.get("evidence")) {
        problems.push(format!(
            "missing-receipt: {label} is reused but carries no evidence; a reused cell must name the receipt that \
             satisfied it"
        ));
    }
    if is(execution, "execute") && !is(origin, "ci") {
        problems.push(format!("malformed-receipt: {label} will execute but its origin is {}", r(origin)));
    }
    if is(state, "accepted-gap") && !truthy(entry.get("gap")) {
        problems.push(format!(
            "malformed-receipt: {label} is an accepted gap with no governing policy entry; an ungoverned gap can \
             never excuse missing coverage"
        ));
    }
    if is(state, "prohibited") && !truthy(entry.get("prohibition")) {
        problems.push(format!("malformed-receipt: {label} is prohibited but names no constraint"));
    }
    if is(state, "prohibited") && is(execution, "execute") {
        problems.push(format!("malformed-receipt: {label} is prohibited yet scheduled to execute"));
    }
    if is(state, "reused") && !is(execution, "reuse") {
        problems.push(format!(
            "malformed-receipt: {label} is in state 'reused' but its execution is {}",
            r(execution)
        ));
    }
    let blocking = entry.get("blocking_evidence");
    if let Some(blocking) = blocking {
        problems.extend(
            blocking_evidence_problems(&format!("{label} blocking_evidence"), blocking, &[])
                .into_iter()
                .map(|problem| format!("malformed-receipt: {problem}")),
        );
        let kind = blocking.as_object().and_then(|blocking| blocking.get("kind"));
        if is(kind, "failure") && !is(state, "known-failure") {
            problems.push(format!(
                "malformed-receipt: {label} carries failure blocking_evidence but is not a known failure"
            ));
        }
        if is(kind, "conflict") && !is(execution, "execute") {
            problems.push(format!(
                "malformed-receipt: {label} carries conflict blocking_evidence but does not execute"
            ));
        }
    }
    let known_failure = is(state, "known-failure");
    if known_failure && (!is(execution, "omit") || !evidence_origin || !is_true(entry.get("reusable"))) {
        problems.push(format!(
            "malformed-receipt: {label} known failure must omit a reusable cell with an evidence origin"
        ));
    }
    if known_failure && blocking.is_some() {
        if entry.contains("evidence") {
            problems.push(format!(
                "malformed-receipt: {label} known failure carries both evidence and blocking_evidence"
            ));
        }
        let reason = blocking.and_then(Json::as_object).map(|blocking| blocking.get("reason"));
        if !reason.is_some_and(|reason| eq(reason, entry.get("failure_reason"))) {
            problems.push(format!(
                "malformed-receipt: {label} failure_reason must match its blocking_evidence reason"
            ));
        }
    } else if known_failure {
        let evidence = entry.get("evidence");
        problems.extend(known_failure_problems(label, evidence.unwrap_or(&Json::Null)));
        let located = object(evidence);
        if !located.is_some_and(|evidence| eq(evidence.get("reason"), entry.get("failure_reason"))) {
            problems.push(format!("malformed-receipt: {label} failure_reason must match its evidence"));
        }
        if let Some(evidence) = located {
            let differs = ["package", "environment", "gate", "origin", "test_filter"]
                .iter()
                .any(|field| !eq(evidence.get(field), entry.get(field)));
            if differs {
                problems.push(format!(
                    "malformed-receipt: {label} known failure evidence names a different cell or filter"
                ));
            }
        }
    } else if entry.contains("failure_reason") {
        problems.push(format!("malformed-receipt: {label} failure_reason requires a known failure"));
    }
    let runs_nextest = is(execution, "execute") && is_in(entry.get("gate"), BUILD_GATES);
    if runs_nextest && !truthy(entry.get("profile")) {
        problems.push(format!(
            "malformed-receipt: {label} will execute but names no nextest profile; the consumer would have to guess \
             the selection its expected-test listing and its gate command must share"
        ));
    }
    if !runs_nextest && entry.contains("profile") {
        problems.push(format!(
            "malformed-receipt: {label} carries a nextest profile but runs no nextest selection"
        ));
    }
    if entry.contains("requires_node") && !is_bool(entry.get("requires_node")) {
        problems.push(format!("malformed-receipt: {label} requires_node must be a boolean"));
    }
    if entry.contains("companions_only") {
        if !is_true(entry.get("companions_only")) {
            problems.push(format!(
                "malformed-receipt: {label} carries companions_only, which is present only to assert the cell's \
                 work IS its companions"
            ));
        }
        if !is(entry.get("gate"), "lint") {
            problems.push(format!(
                "malformed-receipt: {label} is companions-only but only a lint cell has Clippy to stand down"
            ));
        }
        if !truthy(entry.get("companions")) {
            problems.push(format!(
                "malformed-receipt: {label} is companions-only and names no companion, so it would run nothing at all"
            ));
        }
    }
    if entry.contains("test_filter") {
        if !nonblank_str(entry.get("test_filter")) {
            problems.push(format!(
                "malformed-receipt: {label} carries an empty test_filter, which would narrow the tier to nothing"
            ));
        }
        if !is(entry.get("gate"), "L1") || (!is_in(execution, &["execute", "reuse"]) && !known_failure) {
            problems.push(format!(
                "malformed-receipt: {label} carries a test_filter, which only an L1 cell that runs or reuses a \
                 selection has to narrow"
            ));
        }
    }
    problems
}
