//! `schema._build_records` and the helpers it calls, ported.

use std::cmp::Ordering;
use std::collections::HashSet;

use crate::canonical::{Json, JsonString, Object};

use super::fields::{BUILD_CONSUMER_FIELDS, BUILD_FIELDS, BUILD_GATES, BUILD_IDENTITY_FIELDS, ENVIRONMENTS, TARGET_KINDS};
use super::support::{
    PyDict, array, contains, eq, hex, is, is_in, is_none, is_true, is_sorted, member, nonempty_str, object, py_cmp, py_iter, r,
    rs, shape, st, str_list, strings, text,
};

/// A Python `(environment, gate)` tuple of loaded values.
#[derive(Clone, Copy)]
struct Pair<'a>(Option<&'a Json>, Option<&'a Json>);

impl Pair<'_> {
    fn repr(self) -> String {
        format!("({}, {})", r(self.0), r(self.1))
    }

    fn equals(self, other: Self) -> bool {
        eq(self.0, other.0) && eq(self.1, other.1)
    }

    /// Python tuple `<`: `None` where comparing the members raises.
    fn cmp(self, other: Self) -> Option<Ordering> {
        let part = |left: Option<&Json>, right: Option<&Json>| match (left, right) {
            (Some(left), Some(right)) => py_cmp(left, right),
            _ => None,
        };
        if !eq(self.0, other.0) {
            return part(self.0, other.0);
        }
        if !eq(self.1, other.1) {
            return part(self.1, other.1);
        }
        Some(Ordering::Equal)
    }
}

/// Python `sorted(pairs)`, or `None` where the sort raises.
fn sorted_pairs(mut pairs: Vec<Pair<'_>>) -> Option<Vec<Pair<'_>>> {
    let mut failed = false;
    pairs.sort_by(|left, right| {
        left.cmp(*right).unwrap_or_else(|| {
            failed = true;
            Ordering::Equal
        })
    });
    (!failed).then_some(pairs)
}

fn repr_pairs(pairs: &[Pair<'_>]) -> String {
    let items: Vec<String> = pairs.iter().map(|pair| pair.repr()).collect();
    format!("[{}]", items.join(", "))
}

/// `schema._build_records`.
pub(super) fn build_records(document: &Object, packages: &PyDict<'_>) -> Vec<String> {
    let Some(builds) = array(document.get("builds")) else {
        return vec!["malformed-receipt: resolved plan builds must be a list".to_owned()];
    };
    let mut problems = Vec::new();
    let mut by_key: PyDict<'_> = PyDict::new();
    let environment_names: HashSet<&JsonString> = array(document.get("environments"))
        .map(|environments| {
            environments
                .iter()
                .filter_map(|environment| text(environment.as_object()?.get("name")))
                .collect()
        })
        .unwrap_or_default();

    for entry in builds {
        problems.extend(shape("build record", Some(entry), BUILD_FIELDS));
        let Some(entry) = entry.as_object().filter(|entry| entry.contains("key")) else {
            continue;
        };
        let key_value = entry.get("key");
        let label = format!("build {}/{}/{}", st(entry.get("package")), st(entry.get("producer")), st(key_value));
        if !hex(key_value, 16, 16) {
            problems.push(format!(
                "malformed-receipt: {label} key is not a 16-digit hex build key; the key is computed only through \
                 `ci-build key`"
            ));
        }
        let Some(key) = text(key_value) else {
            continue;
        };
        if let Some(earlier) = by_key.get(key) {
            problems.push(format!(
                "malformed-receipt: build key {} has two owners, {} and {}; one key is compiled exactly once",
                key.to_string_lossy(),
                r(earlier.get("producer")),
                r(entry.get("producer"))
            ));
            continue;
        }
        by_key.insert(key, entry);

        if !packages.has(entry.get("package")) {
            problems.push(format!("unknown-package: {label} names a package the plan does not select"));
        }
        let compatible = entry.get("compatible_environments");
        problems.extend(str_list(&format!("{label} compatible_environments"), compatible, Some(ENVIRONMENTS)));
        if let Some(names) = array(compatible).and_then(strings) {
            let mut unique = names.clone();
            unique.sort();
            unique.dedup();
            if names != unique {
                problems.push(format!(
                    "malformed-receipt: {label} compatible_environments must be sorted and free of duplicates"
                ));
            }
            if !text(entry.get("producer")).is_some_and(|producer| names.contains(&producer)) {
                problems.push(format!(
                    "malformed-receipt: {label} producer is not among its own compatible_environments"
                ));
            }
        }
        if !text(entry.get("producer")).is_some_and(|producer| environment_names.contains(producer)) {
            problems.push(format!(
                "unknown-environment: {label} names producer {}, which is not in the plan's environment table",
                r(entry.get("producer"))
            ));
        }
        let expected_artifact = format!(
            "build-{}-{}-{}",
            st(entry.get("package")),
            st(entry.get("producer")),
            key.to_string_lossy()
        );
        if !is(entry.get("artifact"), &expected_artifact) {
            problems.push(format!(
                "malformed-receipt: {label} artifact is {}, expected {}",
                r(entry.get("artifact")),
                rs(&expected_artifact)
            ));
        }
        if !nonempty_str(entry.get("compatibility_reason")) {
            problems.push(format!("malformed-receipt: {label} has no compatibility reason"));
        }
        problems.extend(build_consumers(&label, entry, compatible));
        problems.extend(build_identity(&label, entry));
    }

    problems.extend(build_references(document, &by_key));
    problems
}

fn build_consumers(label: &str, entry: &Object, compatible: Option<&Json>) -> Vec<String> {
    let Some(consumers) = array(entry.get("consumers")).filter(|consumers| !consumers.is_empty()) else {
        return vec![format!(
            "malformed-receipt: {label} has no consumer; a build nothing executes is removed rather than scheduled"
        )];
    };
    let mut problems = Vec::new();
    let mut seen = Vec::new();
    for consumer in consumers {
        problems.extend(shape(&format!("{label} consumer"), Some(consumer), BUILD_CONSUMER_FIELDS));
        let Some(consumer) = consumer.as_object() else {
            continue;
        };
        problems.extend(member(&format!("{label} consumer gate"), consumer.get("gate"), BUILD_GATES, "unknown-gate"));
        problems.extend(member(
            &format!("{label} consumer environment"),
            consumer.get("environment"),
            ENVIRONMENTS,
            "unknown-environment",
        ));
        if let Some(compatible) = array(compatible)
            && !contains(compatible, consumer.get("environment"))
        {
            problems.push(format!(
                "malformed-receipt: {label} is consumed in {}, which its producer's contract does not declare \
                 compatible",
                r(consumer.get("environment"))
            ));
        }
        seen.push((text(consumer.get("environment")), text(consumer.get("gate"))));
    }
    let named: Option<Vec<(&JsonString, &JsonString)>> =
        seen.iter().map(|(environment, gate)| Some(((*environment)?, (*gate)?))).collect();
    if let Some(named) = named
        && !named.windows(2).all(|pair| pair[0] < pair[1])
    {
        problems.push(format!(
            "malformed-receipt: {label} consumers must be sorted by {{environment, gate}} and free of duplicates"
        ));
    }
    problems
}

fn build_identity(label: &str, entry: &Object) -> Vec<String> {
    let identity = entry.get("identity");
    let mut problems = shape(&format!("{label} identity"), identity, BUILD_IDENTITY_FIELDS);
    let Some(identity) = object(identity).filter(|_| problems.is_empty()) else {
        return problems;
    };
    if !eq(identity.get("package"), entry.get("package")) {
        problems.push(format!(
            "malformed-receipt: {label} identity names package {}",
            r(identity.get("package"))
        ));
    }
    problems.extend(str_list(
        &format!("{label} identity target_kinds"),
        identity.get("target_kinds"),
        Some(TARGET_KINDS),
    ));
    for field in ["cargo_config", "native", "archive_includes", "sidecars"] {
        problems.extend(str_list(&format!("{label} identity {field}"), identity.get(field), None));
        if let Some(items) = array(identity.get(field))
            && is_sorted(items) == Some(false)
        {
            problems.push(format!("malformed-receipt: {label} identity {field} must be sorted"));
        }
    }
    for field in ["source_commit", "lockfile", "rust", "nextest", "host", "target", "profile", "linker", "archive_format"] {
        if !nonempty_str(identity.get(field)) {
            problems.push(format!("malformed-receipt: {label} identity {field} must be a non-empty string"));
        }
    }
    if text(identity.get("rustflags")).is_none() || text(identity.get("features")).is_none() {
        problems.push(format!(
            "malformed-receipt: {label} identity rustflags and features must be strings; an absent value is the \
             empty string"
        ));
    }
    problems
}

fn build_references(document: &Object, by_key: &PyDict<'_>) -> Vec<String> {
    let cells = py_iter(document.get("cells"));
    let mut problems = Vec::new();
    let mut demanded: Vec<(&JsonString, Vec<Pair<'_>>)> = by_key.iter().map(|(key, _)| (key, Vec::new())).collect();
    for entry in cells.iter() {
        let Some(entry) = entry.as_object() else {
            continue;
        };
        let label = format!(
            "cell {}/{}/{}",
            st(entry.get("package")),
            st(entry.get("environment")),
            st(entry.get("gate"))
        );
        let reference = entry.get("build");
        let executes_a_tier = is(entry.get("execution"), "execute")
            && is_in(entry.get("gate"), BUILD_GATES)
            && !is_true(entry.get("companions_only"));
        if is_none(reference) {
            if executes_a_tier {
                problems.push(format!(
                    "malformed-receipt: {label} will execute but references no build; a test execution without one \
                     would compile its own"
                ));
            }
            continue;
        }
        if !executes_a_tier {
            problems.push(format!(
                "malformed-receipt: {label} references build {}, but only an executing L1, L2, or browser cell \
                 consumes one",
                r(reference)
            ));
            continue;
        }
        let Some((key, record)) = text(reference).and_then(|key| Some((key, by_key.get(key)?))) else {
            problems.push(format!(
                "malformed-receipt: {label} references build {}, which the plan does not carry",
                r(reference)
            ));
            continue;
        };
        if !eq(record.get("package"), entry.get("package")) {
            problems.push(format!(
                "malformed-receipt: {label} references build {}, which compiles {}",
                r(reference),
                r(record.get("package"))
            ));
        }
        if let Some((_, pairs)) = demanded.iter_mut().find(|(known, _)| *known == key) {
            pairs.push(Pair(entry.get("environment"), entry.get("gate")));
        }
    }

    for (key, record) in by_key.iter() {
        let Some(consumers) = array(record.get("consumers")) else {
            continue;
        };
        let listed: Vec<Pair<'_>> = consumers
            .iter()
            .filter_map(Json::as_object)
            .map(|consumer| Pair(consumer.get("environment"), consumer.get("gate")))
            .collect();
        let demand = demanded.iter().find(|(known, _)| *known == key).map(|(_, pairs)| pairs.clone()).unwrap_or_default();
        let (Some(listed), Some(demand)) = (sorted_pairs(listed), sorted_pairs(demand)) else {
            continue;
        };
        let same = listed.len() == demand.len() && listed.iter().zip(&demand).all(|(left, right)| left.equals(*right));
        if !same {
            problems.push(format!(
                "malformed-receipt: build {}/{} lists consumers {} but the cells referencing it are {}",
                st(record.get("package")),
                key.to_string_lossy(),
                repr_pairs(&listed),
                repr_pairs(&demand)
            ));
        }
    }
    problems
}
