//! The shared gate-input policy, `scripts/ci/gate-input-policy.json`.
//!
//! The Python planner loads the same file for selection
//! (`affected_scope.py`), so the two cannot drift. It is embedded at compile
//! time rather than read from the checkout a caller happens to run in: a
//! decision is only reproducible against the policy this build was made with,
//! and [`policy_digest`] names exactly those bytes.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

use serde_json::Value;

/// The policy file's exact bytes.
pub const POLICY_JSON: &str = include_str!("../../../../scripts/ci/gate-input-policy.json");

/// The parsed policy. Field names follow the JSON keys; the Python constant
/// each one loads into is named in parentheses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GateInputPolicy {
    /// (`GLOBAL_PATHS_ALL_GATES`)
    pub global_paths_all_gates: BTreeSet<String>,
    /// (`GLOBAL_PREFIXES_ALL_GATES`) Each ends in `/`.
    pub global_prefixes_all_gates: Vec<String>,
    /// (`GLOBAL_PATHS_BY_GATE`) Keyed by planner gate: `lint`, `check`, `test`.
    pub global_paths_by_gate: BTreeMap<String, BTreeSet<String>>,
    /// (`CI_RECIPES_BY_GATE`) Keyed by planner gate.
    pub ci_recipes_by_gate: BTreeMap<String, Vec<String>>,
    /// (`CI_RECIPES_ALL_GATES`)
    pub ci_recipes_all_gates: Vec<String>,
    /// (`ORCHESTRATION_PATHS`)
    pub orchestration_paths: BTreeSet<String>,
    /// (`ORCHESTRATION_PREFIXES`)
    pub orchestration_prefixes: Vec<String>,
    /// (`LOCKFILE_PATH`)
    pub lockfile_path: String,
}

/// The embedded policy, parsed once.
///
/// # Panics
///
/// When the embedded file is malformed, which the `l1` suite rules out for
/// every build it tests.
pub fn policy() -> &'static GateInputPolicy {
    static POLICY: OnceLock<GateInputPolicy> = OnceLock::new();
    POLICY.get_or_init(|| {
        parse(POLICY_JSON)
            .unwrap_or_else(|problem| panic!("scripts/ci/gate-input-policy.json: {problem}"))
    })
}

/// SHA-256 of [`POLICY_JSON`]'s exact bytes, as lowercase hex: what a decision
/// records to say which policy computed its identities.
pub fn policy_digest() -> &'static str {
    static DIGEST: OnceLock<String> = OnceLock::new();
    DIGEST.get_or_init(|| biscuit_hash::sha256_hash_bytes(POLICY_JSON.as_bytes()))
}

fn parse(text: &str) -> Result<GateInputPolicy, String> {
    let document: Value = serde_json::from_str(text).map_err(|error| error.to_string())?;
    if document.get("schema_version") != Some(&Value::from(1)) {
        return Err("schema_version must be 1".to_owned());
    }
    let strings = |key: &str| -> Result<Vec<String>, String> { string_list(&document[key], key) };
    let by_gate = |key: &str| -> Result<BTreeMap<String, Vec<String>>, String> {
        let table = document[key].as_object().ok_or_else(|| format!("{key} must be an object"))?;
        table
            .iter()
            .map(|(gate, list)| Ok((gate.clone(), string_list(list, key)?)))
            .collect()
    };
    Ok(GateInputPolicy {
        global_paths_all_gates: strings("global_paths_all_gates")?.into_iter().collect(),
        global_prefixes_all_gates: strings("global_prefixes_all_gates")?,
        global_paths_by_gate: by_gate("global_paths_by_gate")?
            .into_iter()
            .map(|(gate, paths)| (gate, paths.into_iter().collect()))
            .collect(),
        ci_recipes_by_gate: by_gate("ci_recipes_by_gate")?,
        ci_recipes_all_gates: strings("ci_recipes_all_gates")?,
        orchestration_paths: strings("orchestration_paths")?.into_iter().collect(),
        orchestration_prefixes: strings("orchestration_prefixes")?,
        lockfile_path: document["lockfile_path"]
            .as_str()
            .ok_or("lockfile_path must be a string")?
            .to_owned(),
    })
}

fn string_list(value: &Value, key: &str) -> Result<Vec<String>, String> {
    value
        .as_array()
        .ok_or_else(|| format!("{key} must be an array"))?
        .iter()
        .map(|item| item.as_str().map(str::to_owned).ok_or_else(|| format!("{key} holds a non-string")))
        .collect()
}

/// The planner's gate a cell gate is scheduled under: `L1`, `L2`, `browser`,
/// and any other cell gate are all `test`.
pub fn planner_gate_of(gate: &str) -> &str {
    if gate == "lint" || gate == "check" { gate } else { "test" }
}

/// The global inputs that belong to `gate`, sorted, as repository-relative
/// paths (prefixes without their trailing `/`).
///
/// The lockfile is an input although selection ignores it (a resolved
/// dependency change makes an older result describe a different build), and
/// orchestration files are not (they decide what CI runs, not what a gate
/// produces). Just files enter by recipe, through [`super::just_gate_inputs`].
pub fn gate_global_inputs(gate: &str) -> Vec<String> {
    let policy = policy();
    let strip = |prefix: &String| prefix.trim_end_matches('/').to_owned();
    let mut paths = policy.global_paths_all_gates.clone();
    if let Some(by_gate) = policy.global_paths_by_gate.get(planner_gate_of(gate)) {
        paths.extend(by_gate.iter().cloned());
    }
    paths.extend(policy.global_prefixes_all_gates.iter().map(strip));
    paths.insert(policy.lockfile_path.clone());
    for path in &policy.orchestration_paths {
        paths.remove(path);
    }
    for prefix in &policy.orchestration_prefixes {
        paths.remove(&strip(prefix));
    }
    paths.into_iter().collect()
}
