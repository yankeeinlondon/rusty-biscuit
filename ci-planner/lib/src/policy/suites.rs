//! The suite registry (`tables::suite_registry`) judged on its own and
//! against the packages that claim its suites.
//!
//! Ported from the retired Python planner: `companion_counts_problems` and
//! `validate_suite_registry`. [`ownership_problems`] applies the latter to
//! one snapshot's real claims before any plan of it is emitted.

use std::collections::BTreeMap;

use super::pyfmt::{repr, repr_list, repr_opt, repr_str, str_of, str_or_empty};
use crate::doc::{Json, Object, ObjectExt, key_text};
use crate::error::Result;
use crate::host::{EntryKind, Workspace};
use crate::tables::{COUNTS_OUT_PLACEHOLDER, COUNTS_STRATEGIES, ENVIRONMENTS, EVERY_DECLARED_ENVIRONMENT, SUITE_KINDS};

/// Defects in one companion entry's counts declaration
/// (`companion_counts_problems`): an entry either names a known counts
/// strategy whose `counts_args` carries [`COUNTS_OUT_PLACEHOLDER`], or has no
/// strategy and says why in `counts_reason`. Never neither.
pub fn companion_counts_problems(name: &str, entry: &Object) -> Vec<String> {
    let strategy = entry.get("counts").filter(|strategy| !strategy.is_null());
    let Some(strategy) = strategy else {
        if str_or_empty(entry.get("counts_reason")).trim().is_empty() {
            return vec![format!(
                "companion suite '{name}' reports no counts and gives no reason; an unmeasured suite renders `not \
                 recorded` WITH a reason, never `0`"
            )];
        }
        return Vec::new();
    };
    let mut problems = Vec::new();
    if !strategy.as_str().is_some_and(|strategy| COUNTS_STRATEGIES.contains(&strategy)) {
        problems.push(format!(
            "companion suite '{name}' declares counts strategy {}; the vocabulary is closed: {}",
            repr(strategy),
            repr_list(COUNTS_STRATEGIES)
        ));
    }
    if !str_or_empty(entry.get("counts_args")).contains(COUNTS_OUT_PLACEHOLDER) {
        problems.push(format!(
            "companion suite '{name}' declares a counts strategy but no `counts_args` naming \
             {COUNTS_OUT_PLACEHOLDER}, so its runner has nowhere to read counts from"
        ));
    }
    problems
}

/// Defects in a suite registry and the declarations that claim its entries
/// (`validate_suite_registry`), one per defect, each naming its suite.
///
/// `declarations` maps a package name to the suites its
/// `companion-suites` claims. An empty result means every registered suite
/// has exactly one owner, a canonical recipe (test or lint half), a declared
/// environment, and exactly one claiming package that is its owner. A
/// maintenance entry carries its recipes and environments per gate, so it is
/// held to its owner and claim here and to the rest in
/// [`crate::maintenance::registry_problems`].
pub fn validate_suite_registry(registry: &Object, declarations: &BTreeMap<String, Vec<String>>) -> Vec<String> {
    let empty = Object::new();
    let entry_of = |value: &Json| value.as_object().cloned().unwrap_or_else(Object::new);
    let mut entries: Vec<(String, Object)> = registry
        .iter()
        .map(|(name, value)| (key_text(name), entry_of(value)))
        .collect();
    entries.sort_by(|left, right| left.0.cmp(&right.0));
    let mut problems = Vec::new();

    for (name, entry) in &entries {
        let kind = entry.str_of("kind");
        if !kind.is_some_and(|kind| SUITE_KINDS.contains(&kind)) {
            problems.push(format!(
                "suite '{name}' declares kind {}; the vocabulary is closed: {}",
                repr_opt(entry.get("kind")),
                repr_list(SUITE_KINDS)
            ));
        }
        if str_or_empty(entry.get("owner")).trim().is_empty() {
            problems.push(format!("suite '{name}' declares no owning package"));
        }
        // A lint-only companion is deliberate: a source-policy scan has no
        // test half, and either half satisfies "never registered and unrun".
        if kind != Some(crate::maintenance::MAINTENANCE_KIND)
            && str_or_empty(entry.get("recipe")).trim().is_empty()
            && str_or_empty(entry.get("lint_recipe")).trim().is_empty()
        {
            problems.push(format!(
                "suite '{name}' declares no canonical recipe, so it would be registered and silently never run"
            ));
        }
        let environment = entry.get("environment");
        let shown = environment.map_or_else(|| repr_str(""), repr);
        if kind == Some("companion") {
            if !environment.and_then(Json::as_str).is_some_and(|name| ENVIRONMENTS.contains(&name)) {
                let mut known: Vec<&str> = ENVIRONMENTS.to_vec();
                known.sort_unstable();
                problems.push(format!(
                    "companion suite '{name}' declares environment {shown}, which is not a policy environment: {}",
                    repr_list(known)
                ));
            }
            problems.extend(companion_counts_problems(name, entry));
        } else if kind == Some(crate::maintenance::MAINTENANCE_KIND) {
            // Its gates, environments, and cases are judged where they are
            // declared (`maintenance::registry_problems`); a maintenance
            // entry has no single environment.
            if environment.is_some() {
                problems.push(format!(
                    "maintenance suite '{name}' declares environment {shown}; its environments are per gate"
                ));
            }
        } else if environment.and_then(Json::as_str) != Some(EVERY_DECLARED_ENVIRONMENT) {
            problems.push(format!(
                "cargo suite '{name}' declares environment {shown}; a cargo suite runs wherever its owner's policy \
                 places its cells, spelled {}",
                repr_str(EVERY_DECLARED_ENVIRONMENT)
            ));
        }
    }

    let mut claimants: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for (package, claimed) in declarations {
        for name in claimed {
            claimants.entry(name.as_str()).or_default().push(package.as_str());
        }
    }

    let registered_names: Vec<&str> = entries.iter().map(|(name, _)| name.as_str()).collect();
    for (name, packages) in &claimants {
        let entry = entries
            .iter()
            .find(|(registered, _)| registered == name)
            .map_or(&empty, |(_, entry)| entry);
        let mut sorted_packages = packages.clone();
        sorted_packages.sort_unstable();
        if entry.is_empty() {
            problems.push(format!(
                "package(s) {} declare suite '{name}', which is not registered; registered: {}",
                repr_list(&sorted_packages),
                repr_list(&registered_names)
            ));
            continue;
        }
        if packages.len() > 1 {
            problems.push(format!(
                "suite '{name}' is declared by {}; a suite has exactly one owner, or one owner's success hides \
                 another's skip",
                repr_list(&sorted_packages)
            ));
        } else if entry.get("owner").and_then(Json::as_str) != Some(packages[0]) {
            problems.push(format!(
                "suite '{name}' is declared by '{}' but registered to '{}'",
                packages[0],
                entry.get("owner").map_or_else(|| "None".to_owned(), str_of)
            ));
        }
    }

    for (name, entry) in &entries {
        let kind = entry.str_of("kind");
        if matches!(kind, Some("companion" | crate::maintenance::MAINTENANCE_KIND)) && !claimants.contains_key(name.as_str()) {
            problems.push(format!(
                "{} suite '{name}' is registered to '{}' but no package declares it, so nothing schedules it",
                kind.unwrap_or_default(),
                entry.get("owner").map_or_else(|| "None".to_owned(), str_of)
            ));
        }
    }
    problems
}

/// Ownership defects of the suite registrations that apply to one snapshot,
/// as [`validate_suite_registry`] judges them against every package's
/// `companion_suites` claims: a claimed suite must be registered and
/// claimed by its owner alone, and a companion or maintenance suite that
/// applies must be claimed. `policy` is the package CI policy by name.
///
/// A registration applies when some package claims it, or:
///
/// - for a maintenance registration, when the snapshot holds its
///   [`crate::maintenance::MaintenanceSuite::record_path`] (a snapshot
///   without it predates the registration);
/// - for any other suite, when its owner is a workspace package (a snapshot
///   without the owner models only part of the repository).
///
/// # Errors
///
/// As [`Workspace::kind`].
pub fn ownership_problems(policy: &Object, workspace: &dyn Workspace) -> Result<Vec<String>> {
    let mut declarations: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (package, record) in policy.iter() {
        let claimed = record.as_object().and_then(|record| record.strings_of("companion_suites")).unwrap_or_default();
        if !claimed.is_empty() {
            declarations.insert(key_text(package), claimed);
        }
    }
    let mut applicable = Object::new();
    for (name, entry) in crate::tables::suite_registry().iter() {
        let name = key_text(name);
        let applies = if declarations.values().flatten().any(|claimed| *claimed == name) {
            true
        } else if let Some(registration) = crate::maintenance::suite(&name) {
            workspace.kind(registration.record_path)? == EntryKind::File
        } else {
            entry.as_object().and_then(|entry| entry.str_of("owner")).is_some_and(|owner| policy.contains(owner))
        };
        if applies {
            applicable.insert(&name, entry.clone());
        }
    }
    Ok(validate_suite_registry(&applicable, &declarations))
}
