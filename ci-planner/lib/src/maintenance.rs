//! Maintenance suites: declared checks for a repository maintenance script
//! that replace the broad directory ownership the script would otherwise get.
//!
//! A shell script under a package directory counts as that package's source,
//! so editing it selects the package's Clippy, Rust tests, and companions.
//! For a script registered here that broad selection is suppressed: a change
//! to one of its [`MaintenanceSuite::scripts`] selects exactly the registered
//! gates, as companion-only cells of the owner, on the registered
//! environments the event schedules. Unregistered files keep their ordinary
//! ownership, and test readers, shipped embeds, and declared source inputs
//! of a registered script still select their consumers.
//!
//! Each registration feeds the suite registry ([`crate::tables::suite_registry`])
//! as a `kind: "maintenance"` entry. It is in force only when its owner's
//! `[package.metadata.ci.tests] companion-suites` claims it. A registration
//! that applies to a snapshot but is unclaimed, claimed by another package,
//! or claimed twice refuses every plan of that snapshot
//! ([`crate::policy::ownership_problems`]).

pub mod sweep;
pub mod sync_recipe;

use std::collections::{BTreeMap, BTreeSet};

use crate::doc::{Json, Object, ObjectExt, key_text, strings};
use crate::error::Result;
use crate::host::{EntryKind, Workspace};
use crate::tables::ENVIRONMENTS;

/// The registry kind of a maintenance suite.
pub const MAINTENANCE_KIND: &str = "maintenance";

/// The gates a maintenance suite may register: syntax checks are lint work,
/// behavior fixtures are L1 work.
pub const MAINTENANCE_GATES: &[&str] = &["lint", "L1"];

/// One gate of a maintenance suite.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MaintenanceGate {
    pub gate: &'static str,
    /// The one command the gate runs; an L1 runner appends one case ID per
    /// invocation.
    pub recipe: &'static str,
    /// Where the check exercises the implementation it covers, before the
    /// event's schedule is intersected.
    pub environments: &'static [&'static str],
    /// The behavior cases an L1 gate must report, one result each; a lint
    /// gate has none.
    pub cases: &'static [&'static str],
}

/// A maintenance script's registration.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MaintenanceSuite {
    pub name: &'static str,
    /// The package whose cells carry the checks.
    pub owner: &'static str,
    /// The repository-relative source file holding this registration. A
    /// change to it selects the checks, and it keeps its ordinary ownership.
    pub record_path: &'static str,
    /// The maintenance files this suite covers. A change to one selects the
    /// checks and no directory-derived owner work.
    pub scripts: &'static [&'static str],
    /// Files the checks' evidence depends on without selecting them: the
    /// owner's claim, the shared runner and completion validator, and the
    /// workflows and recipes that execute the checks. Each keeps its ordinary
    /// ownership.
    pub supporting: &'static [&'static str],
    pub gates: &'static [MaintenanceGate],
}

/// Every maintenance registration.
pub const SUITES: &[&MaintenanceSuite] = &[&sweep::SWEEP, &sync_recipe::SYNC_RECIPE];

impl MaintenanceSuite {
    /// The paths whose change selects this suite, sorted: its scripts and its
    /// registration record.
    pub fn triggers(&self) -> Vec<&'static str> {
        let mut triggers: Vec<&'static str> = self.scripts.iter().copied().chain([self.record_path]).collect();
        triggers.sort_unstable();
        triggers.dedup();
        triggers
    }

    /// The exact inputs a result of this suite is bound to, sorted: its
    /// triggers and its supporting files.
    pub fn inputs(&self) -> Vec<&'static str> {
        let mut inputs: Vec<&'static str> = self.triggers().into_iter().chain(self.supporting.iter().copied()).collect();
        inputs.sort_unstable();
        inputs.dedup();
        inputs
    }

    /// The gate registered under `gate`.
    pub fn gate(&self, gate: &str) -> Option<&MaintenanceGate> {
        self.gates.iter().find(|entry| entry.gate == gate)
    }

    /// The suite registry entry: `{owner, kind, triggers, inputs, gates}`,
    /// with `gates` keyed by gate name.
    pub fn registry_entry(&self) -> Object {
        let mut gates = Object::new();
        for gate in self.gates {
            let mut cases: Vec<&str> = gate.cases.to_vec();
            cases.sort_unstable();
            gates.insert(
                gate.gate,
                crate::obj! {
                    "recipe" => gate.recipe,
                    "environments" => strings(gate.environments),
                    "cases" => strings(&cases),
                },
            );
        }
        crate::obj! {
            "owner" => self.owner,
            "kind" => MAINTENANCE_KIND,
            "triggers" => strings(self.triggers()),
            "inputs" => strings(self.inputs()),
            "gates" => gates,
        }
    }
}

/// The registration named `name`.
pub fn suite(name: &str) -> Option<&'static MaintenanceSuite> {
    SUITES.iter().copied().find(|suite| suite.name == name)
}

/// The registrations `policy` puts in force: each one its owner's
/// `companion_suites` claims, in registration order. `policy` is the
/// package CI policy by name.
pub fn active(policy: &Object) -> Vec<&'static MaintenanceSuite> {
    SUITES
        .iter()
        .copied()
        .filter(|suite| {
            policy
                .object_of(suite.owner)
                .and_then(|record| record.strings_of("companion_suites"))
                .is_some_and(|claimed| claimed.iter().any(|name| name == suite.name))
        })
        .collect()
}

/// The registrations among `suites` that `changed` (normalized,
/// repository-relative paths, deleted and rename-source paths included)
/// selects through an exact trigger, in registration order.
pub fn triggered<'s>(suites: &[&'s MaintenanceSuite], changed: &BTreeSet<String>) -> Vec<&'s MaintenanceSuite> {
    suites
        .iter()
        .copied()
        .filter(|suite| suite.triggers().iter().any(|path| changed.contains(*path)))
        .collect()
}

/// The maintenance files of `suites` whose directory-derived ownership is
/// suppressed.
pub fn suppressed_paths(suites: &[&MaintenanceSuite]) -> BTreeSet<&'static str> {
    suites.iter().flat_map(|suite| suite.scripts.iter().copied()).collect()
}

/// The companion record a cell carries for `suite`'s `gate` on
/// `environment`, or `None` when the suite registers no such gate there.
///
/// The record has the shape of an ordinary companion (`name`, `recipe`,
/// `environment`, `counts`, `counts_reason`) plus `maintenance`: the sorted
/// `inputs` the result is bound to and the sorted `cases` it must report
/// (empty for lint).
pub fn companion_record(suite: &MaintenanceSuite, environment: &str, gate: &str) -> Option<Object> {
    let registered = suite.gate(gate)?;
    if !registered.environments.contains(&environment) {
        return None;
    }
    let mut cases: Vec<&str> = registered.cases.to_vec();
    cases.sort_unstable();
    let counts_reason = if gate == "lint" {
        "a lint gate reports no test counts"
    } else {
        "a maintenance suite reports one result per listed case"
    };
    Some(crate::obj! {
        "name" => suite.name,
        "recipe" => registered.recipe,
        "environment" => environment,
        "counts" => Json::Null,
        "counts_reason" => counts_reason,
        "maintenance" => crate::obj! {
            "cases" => strings(&cases),
            "inputs" => strings(suite.inputs()),
        },
    })
}

/// Whether `path` is one canonical repository-relative spelling: no leading
/// or doubled `/`, no `.` or `..` component, no backslash, no surrounding
/// whitespace.
pub fn is_canonical_path(path: &str) -> bool {
    !path.is_empty()
        && path.trim() == path
        && !path.contains('\\')
        && path.split('/').all(|part| !part.is_empty() && part != "." && part != "..")
}

/// Defects of the compiled registrations judged on their own and against the
/// rest of the suite registry (`registry`, the JSON-declared entries), one
/// per defect, each naming its suite. Reads nothing.
pub fn registry_problems(registry: &Object, suites: &[&MaintenanceSuite]) -> Vec<String> {
    let mut problems = Vec::new();
    let mut names: BTreeSet<&str> = BTreeSet::new();
    let mut claimed_paths: BTreeMap<&str, &str> = BTreeMap::new();
    for suite in suites {
        let name = suite.name;
        if name.trim().is_empty() {
            problems.push("a maintenance suite has an empty name".to_owned());
        }
        if !names.insert(name) {
            problems.push(format!("maintenance suite '{name}' is registered twice"));
        }
        if registry.iter().any(|(registered, _)| key_text(registered) == name) {
            problems.push(format!("maintenance suite '{name}' shares its name with a registered suite"));
        }
        if suite.owner.trim().is_empty() {
            problems.push(format!("maintenance suite '{name}' declares no owning package"));
        }
        if suite.scripts.is_empty() {
            problems.push(format!("maintenance suite '{name}' covers no maintenance file"));
        }
        for path in suite.scripts.iter().chain([&suite.record_path]).chain(suite.supporting) {
            if !is_canonical_path(path) {
                problems.push(format!(
                    "maintenance suite '{name}' names {path:?}, which is not a canonical repository-relative path"
                ));
            }
        }
        for path in suite.triggers() {
            if let Some(other) = claimed_paths.insert(path, name)
                && other != name
            {
                problems.push(format!(
                    "maintenance suites '{other}' and '{name}' both claim {path}; a path selects one registration"
                ));
            }
        }
        if suite.gates.is_empty() {
            problems.push(format!("maintenance suite '{name}' registers no gate, so it would never run"));
        }
        let mut gates: BTreeSet<&str> = BTreeSet::new();
        for gate in suite.gates {
            let label = format!("maintenance suite '{name}' gate '{}'", gate.gate);
            if !MAINTENANCE_GATES.contains(&gate.gate) {
                problems.push(format!("{label} is not a maintenance gate: {MAINTENANCE_GATES:?}"));
            }
            if !gates.insert(gate.gate) {
                problems.push(format!("{label} is registered twice"));
            }
            if gate.recipe.trim().is_empty() {
                problems.push(format!("{label} declares no recipe"));
            }
            if gate.environments.is_empty() {
                problems.push(format!("{label} declares no environment"));
            }
            let mut environments: BTreeSet<&str> = BTreeSet::new();
            for environment in gate.environments {
                if !ENVIRONMENTS.contains(environment) {
                    problems.push(format!("{label} names unknown environment {environment:?}"));
                }
                if !environments.insert(environment) {
                    problems.push(format!("{label} names environment {environment:?} twice"));
                }
            }
            if gate.gate == "lint" && !gate.cases.is_empty() {
                problems.push(format!("{label} lists cases; a syntax check reports one outcome and no cases"));
            }
            if gate.gate == "L1" && gate.cases.is_empty() {
                problems.push(format!("{label} lists no case, so its result could not prove any behavior"));
            }
            let mut cases: BTreeSet<&str> = BTreeSet::new();
            for case in gate.cases {
                let valid = !case.is_empty() && case.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_');
                if !valid {
                    problems.push(format!("{label} case {case:?} is not a lowercase identifier"));
                }
                if !cases.insert(case) {
                    problems.push(format!("{label} lists case {case:?} twice"));
                }
            }
        }
    }
    problems
}

/// Defects of `suite` against one snapshot: every input it binds must be a
/// file there. A removed or renamed script whose registration survives is
/// refused here, naming the path, so a deletion can never silently select
/// nothing.
///
/// # Errors
///
/// As [`Workspace::kind`].
pub fn snapshot_problems(suite: &MaintenanceSuite, workspace: &dyn Workspace) -> Result<Vec<String>> {
    let mut problems = Vec::new();
    for path in suite.inputs() {
        if workspace.kind(path)? != EntryKind::File {
            problems.push(format!(
                "maintenance suite '{}' requires {path}, which is not a file in this snapshot; update the \
                 registration in {} with the file it covers",
                suite.name, suite.record_path
            ));
        }
    }
    Ok(problems)
}

/// Whether a cell's companion record is a maintenance attachment.
pub fn is_maintenance_record(record: &Object) -> bool {
    record.contains("maintenance")
}
