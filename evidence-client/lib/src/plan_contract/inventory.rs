//! `schema._change_inventory`, `_skip_policy`, and `_rows`, ported.

use std::collections::{HashMap, HashSet};

use crate::canonical::python::{PyNumber, repr_string};
use crate::canonical::{Json, JsonString};

use super::PolicyDate;
use super::fields::{
    CHANGE_BUCKETS, CHANGE_INVENTORY_FIELDS, ENVIRONMENTS, GATES, ROW_FIELDS, ROW_SET_NAMES, SKIP_ENTRY_FIELDS,
    SKIP_POLICY_FIELDS,
};
use super::support::{
    array, hex, iso_ordinal, key_set_is, keys, member, normalized_path_list, nonempty_str, object, ordinal, r,
    repr_list, shape, st, str_list, strings, text, truthy, unnormalized,
};

/// Python `value == count` for a list length.
fn counts_to(value: Option<&Json>, count: usize) -> bool {
    PyNumber::of(value).is_some_and(|number| number.equals(&PyNumber::Int(count.to_string())))
}

/// `schema._change_inventory`.
pub(super) fn change_inventory(value: Option<&Json>) -> Vec<String> {
    let where_ = "resolved plan change_inventory";
    let mut problems = shape(where_, value, CHANGE_INVENTORY_FIELDS);
    if !problems.is_empty() {
        return problems;
    }
    let inventory = object(value).expect("shape checked");
    let Some(available) = inventory.get("diff_available").and_then(Json::as_bool) else {
        return vec![format!("malformed-receipt: {where_} diff_available must be a boolean")];
    };

    if !available {
        let mut problems: Vec<String> = ["paths", "counts", "deleted"]
            .iter()
            .filter(|name| inventory.contains(name))
            .map(|name| format!("malformed-receipt: {where_} reports no diff and must not carry '{name}'"))
            .collect();
        if !nonempty_str(inventory.get("reason")) {
            problems.push(format!("malformed-receipt: {where_} reports no diff and must state why"));
        }
        return problems;
    }

    if inventory.contains("reason") {
        problems.push(format!(
            "malformed-receipt: {where_} carries a diff inventory and must not also carry an absence reason"
        ));
    }
    for name in ["paths", "counts", "deleted"] {
        if !inventory.contains(name) {
            problems.push(format!("malformed-receipt: {where_} carries a diff and is missing '{name}'"));
        }
    }
    if !problems.is_empty() {
        return problems;
    }

    problems.extend(normalized_path_list(&format!("{where_} deleted"), inventory.get("deleted")));

    let paths = inventory.get("paths").and_then(Json::as_object);
    let Some(paths) = paths.filter(|paths| key_set_is(paths, CHANGE_BUCKETS)) else {
        return vec![format!("malformed-receipt: {where_} paths must name exactly {}", repr_list(CHANGE_BUCKETS))];
    };
    let mut totals = CHANGE_BUCKETS.to_vec();
    totals.push("total");
    let counts = inventory.get("counts").and_then(Json::as_object);
    let Some(counts) = counts.filter(|counts| key_set_is(counts, &totals)) else {
        return vec![format!("malformed-receipt: {where_} counts must name exactly {}", repr_list(&totals))];
    };

    let mut seen: HashSet<&JsonString> = HashSet::new();
    for bucket in CHANGE_BUCKETS {
        let entries = paths.get(bucket);
        problems.extend(str_list(&format!("{where_} paths {bucket}"), entries, None));
        let Some(entries) = array(entries).and_then(strings) else {
            continue;
        };
        if !entries.windows(2).all(|pair| pair[0] <= pair[1]) {
            problems.push(format!("malformed-receipt: {where_} {bucket} is not sorted"));
        }
        problems.extend(unnormalized(&format!("{where_} {bucket}"), &entries));
        for entry in &entries {
            if seen.contains(entry) || entries.iter().filter(|other| *other == entry).count() > 1 {
                problems.push(format!(
                    "malformed-receipt: {where_} places {} in more than one bucket",
                    repr_string(entry)
                ));
            }
        }
        seen.extend(entries.iter().copied());
        if !counts_to(counts.get(bucket), entries.len()) {
            problems.push(format!(
                "malformed-receipt: {where_} counts {bucket} is {} but the bucket holds {}",
                r(counts.get(bucket)),
                entries.len()
            ));
        }
    }
    if !counts_to(counts.get("total"), seen.len()) {
        problems.push(format!(
            "malformed-receipt: {where_} counts total is {} but the buckets hold {} paths",
            r(counts.get("total")),
            seen.len()
        ));
    }
    problems
}

/// A cell key the skip policy binds to.
pub(super) type CellKey<'a> = (&'a JsonString, &'a JsonString, &'a JsonString);

/// `schema._skip_policy`.
pub(super) fn skip_policy(value: Option<&Json>, cells: &HashSet<CellKey<'_>>, today: PolicyDate) -> Vec<String> {
    let mut problems = keys("resolved plan skip_policy", value, SKIP_POLICY_FIELDS, "skip-policy-provenance");
    if !problems.is_empty() {
        return problems;
    }
    let policy = object(value).expect("shape checked");
    if !nonempty_str(policy.get("source")) {
        problems.push("skip-policy-provenance: resolved plan skip_policy names no source file".to_owned());
    }
    let content_hash = policy.get("content_hash");
    if !hex(content_hash, 8, 64) {
        problems.push(format!(
            "skip-policy-provenance: resolved plan skip_policy content_hash {} is not a content digest",
            r(content_hash)
        ));
    }
    let Some(entries) = array(policy.get("entries")) else {
        problems.push("malformed-receipt: resolved plan skip_policy entries must be a list".to_owned());
        return problems;
    };
    let judged = ordinal(i64::from(today.year()), i64::from(today.month()), i64::from(today.day()));
    for (index, entry) in entries.iter().enumerate() {
        let label = format!("resolved plan skip_policy entry {index}");
        let entry_problems = shape(&label, Some(entry), SKIP_ENTRY_FIELDS);
        let failed = !entry_problems.is_empty();
        problems.extend(entry_problems);
        let Some(entry) = entry.as_object().filter(|_| !failed) else {
            continue;
        };
        problems.extend(member(&format!("{label} environment"), entry.get("environment"), ENVIRONMENTS, "unknown-environment"));
        problems.extend(member(&format!("{label} gate"), entry.get("gate"), GATES, "unknown-gate"));
        for field in ["owner", "reason", "source_run"] {
            if !truthy(entry.get(field)) {
                problems.push(format!("malformed-receipt: {label} has no {field}"));
            }
        }
        if entry.contains("tests") {
            problems.extend(str_list(&format!("{label} tests"), entry.get("tests"), None));
        }
        if entry.contains("backend") && !nonempty_str(entry.get("backend")) {
            problems.push(format!("malformed-receipt: {label} names an empty backend"));
        }
        let bound = match (text(entry.get("package")), text(entry.get("environment")), text(entry.get("gate"))) {
            (Some(package), Some(environment), Some(gate)) => cells.contains(&(package, environment, gate)),
            _ => false,
        };
        if !bound {
            problems.push(format!(
                "skip-policy-cell: {label} approves {}/{}/{}, which this plan does not carry; an approval nothing \
                 can bind to is a policy the audit would never apply",
                st(entry.get("package")),
                st(entry.get("environment")),
                st(entry.get("gate"))
            ));
        }
        if entry.contains("expiry") {
            let expiry = entry.get("expiry");
            match expiry.and_then(Json::as_str).and_then(iso_ordinal) {
                None => problems.push(format!(
                    "skip-policy-provenance: {label} expiry {} is not a YYYY-MM-DD date",
                    r(expiry)
                )),
                Some(day) if day < judged => problems.push(format!(
                    "skip-policy-expired: {label} expired on {}; an expired approval is refused at planning time, \
                     not discovered by a producer",
                    st(expiry)
                )),
                Some(_) => {}
            }
        }
    }
    problems
}

/// `schema._rows`.
pub(super) fn rows(value: Option<&Json>, areas: &HashSet<&JsonString>) -> Vec<String> {
    let Some(document) = object(value) else {
        return vec!["malformed-receipt: resolved plan rows must be an object".to_owned()];
    };
    let mut expected: Vec<String> = ROW_SET_NAMES.iter().map(|name| (*name).to_owned()).collect();
    expected.extend(ROW_SET_NAMES.iter().map(|name| format!("has_{name}_rows")));
    expected.sort();
    let expected: Vec<&str> = expected.iter().map(String::as_str).collect();

    let mut problems = Vec::new();
    let mut seen: HashMap<(&JsonString, &JsonString, &JsonString), String> = HashMap::new();
    for (area, sets) in document.sorted() {
        let name = area.to_string_lossy();
        if !areas.contains(area) {
            problems.push(format!(
                "malformed-receipt: resolved plan rows name area {}, which the plan does not select",
                repr_string(area)
            ));
        }
        let Some(sets) = sets.as_object() else {
            problems.push(format!("malformed-receipt: resolved plan rows {name} must be an object"));
            continue;
        };
        if !key_set_is(sets, &expected) {
            problems.push(format!(
                "malformed-receipt: resolved plan rows {name} must carry exactly {}",
                repr_list(&expected)
            ));
            continue;
        }
        for set in ROW_SET_NAMES {
            let Some(rows) = array(sets.get(set)) else {
                problems.push(format!("malformed-receipt: resolved plan rows {name} {set} must be a list"));
                continue;
            };
            if sets.get(&format!("has_{set}_rows")) != Some(&Json::Bool(!rows.is_empty())) {
                problems.push(format!(
                    "malformed-receipt: resolved plan rows {name} has_{set}_rows must be true exactly when the row \
                     set is nonempty"
                ));
            }
            for row in rows {
                let Some(fields) = row.as_object().filter(|fields| key_set_is(fields, ROW_FIELDS)) else {
                    problems.push(format!(
                        "malformed-receipt: resolved plan rows {name} {set} carries {}, which is not a {} dispatch row",
                        r(Some(row)),
                        repr_list(ROW_FIELDS)
                    ));
                    continue;
                };
                problems.extend(member(
                    &format!("resolved plan rows {name} {set} environment"),
                    fields.get("environment"),
                    ENVIRONMENTS,
                    "unknown-environment",
                ));
                problems.extend(member(&format!("resolved plan rows {name} {set} gate"), fields.get("gate"), GATES, "unknown-gate"));
                if text(fields.get("package")).is_none() {
                    problems.push(format!(
                        "malformed-receipt: resolved plan rows {name} {set} package is {}, not a package name",
                        r(fields.get("package"))
                    ));
                }
                let (Some(package), Some(environment), Some(gate)) =
                    (text(fields.get("package")), text(fields.get("environment")), text(fields.get("gate")))
                else {
                    continue;
                };
                let key = (package, environment, gate);
                if let Some(earlier) = seen.get(&key) {
                    problems.push(format!(
                        "conflicting-evidence: resolved plan rows dispatch {}/{}/{} from both {earlier} and \
                         {name}/{set}; one executing cell is exactly one row",
                        package.to_string_lossy(),
                        environment.to_string_lossy(),
                        gate.to_string_lossy()
                    ));
                }
                seen.insert(key, format!("{name}/{set}"));
            }
        }
    }
    problems
}
