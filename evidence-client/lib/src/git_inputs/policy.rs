//! The shared gate-input policy, `scripts/ci/gate-input-policy.json`.
//!
//! `scripts/ci/local_evidence.py` loads the same file, so the two cannot
//! drift, and `ci-planner` hashes it into the planning context. It is embedded at compile
//! time rather than read from the checkout a caller happens to run in: a
//! decision is only reproducible against the policy this build was made with,
//! and [`policy_digest`] names exactly those bytes.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

use crate::canonical::{Json, Problem, child_pointer, index_pointer, load_strict};

/// The policy file's exact bytes.
pub const POLICY_JSON: &str = include_str!("../../../../scripts/ci/gate-input-policy.json");

/// The parsed policy. Field names follow the JSON keys; the constant each
/// one was loaded into by the retired Python planner is named in parentheses.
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
        GateInputPolicy::from_bytes(POLICY_JSON.as_bytes())
            .unwrap_or_else(|problem| panic!("scripts/ci/gate-input-policy.json: {problem}"))
    })
}

/// The only `schema_version` of the policy document this build reads.
pub const POLICY_SCHEMA_VERSION: u64 = 1;

/// SHA-256 of [`POLICY_JSON`]'s exact bytes, as lowercase hex: what a decision
/// records to say which policy computed its identities.
pub fn policy_digest() -> &'static str {
    static DIGEST: OnceLock<String> = OnceLock::new();
    DIGEST.get_or_init(|| biscuit_hash::sha256_hash_bytes(POLICY_JSON.as_bytes()))
}

/// Every member of the policy document; any other is refused. `$comment`
/// is the file's prose for human readers and is never read.
const MEMBERS: &[&str] = &[
    "$comment",
    "schema_version",
    "global_paths_all_gates",
    "global_prefixes_all_gates",
    "global_paths_by_gate",
    "ci_recipes_by_gate",
    "ci_recipes_all_gates",
    "orchestration_paths",
    "orchestration_prefixes",
    "lockfile_path",
];

/// The policy file is small and shipped; 1 MiB is the control-document bound.
const POLICY_SIZE_LIMIT: usize = 1 << 20;

impl GateInputPolicy {
    /// Load a policy document with the strict loader: duplicate keys,
    /// unknown members, a version other than 1, and any member of the wrong
    /// shape are each a located problem.
    ///
    /// # Errors
    ///
    /// The first problem found.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, Problem> {
        let document = load_strict(bytes, POLICY_SIZE_LIMIT)?;
        let object = document
            .as_object()
            .ok_or_else(|| invalid("", "the policy must be an object".to_owned()))?;
        if object.get("schema_version").and_then(Json::as_u64) != Some(1)
            || !object.get("schema_version").and_then(Json::as_number).is_some_and(|n| n.is_integer())
        {
            return Err(invalid("/schema_version", "schema_version must be 1".to_owned()));
        }
        if let Some((name, _)) = object.iter().find(|(name, _)| !MEMBERS.iter().any(|member| *name == *member)) {
            let name = name.to_string_lossy();
            return Err(invalid(&child_pointer("", &name), format!("unknown member '{name}'")));
        }
        let strings = |key: &str| string_list(object.get(key), &child_pointer("", key));
        let by_gate = |key: &str| -> Result<BTreeMap<String, Vec<String>>, Problem> {
            let pointer = child_pointer("", key);
            let table = object
                .get(key)
                .and_then(Json::as_object)
                .ok_or_else(|| invalid(&pointer, format!("{key} must be an object")))?;
            table
                .iter()
                .map(|(gate, list)| {
                    let gate = gate
                        .as_str()
                        .ok_or_else(|| invalid(&pointer, format!("{key} has a gate that is not Unicode")))?;
                    Ok((gate.to_owned(), string_list(Some(list), &child_pointer(&pointer, gate))?))
                })
                .collect()
        };
        Ok(Self {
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
            lockfile_path: object
                .get("lockfile_path")
                .and_then(Json::as_str)
                .ok_or_else(|| invalid("/lockfile_path", "lockfile_path must be a string".to_owned()))?
                .to_owned(),
        })
    }
}

fn invalid(pointer: &str, message: String) -> Problem {
    Problem::new("invalid-policy", pointer, message)
}

/// A required list of strings; absent, null, and any non-string member are
/// each refused, never filtered away.
fn string_list(value: Option<&Json>, pointer: &str) -> Result<Vec<String>, Problem> {
    let items = value
        .and_then(Json::as_array)
        .ok_or_else(|| invalid(pointer, "must be an array of strings".to_owned()))?;
    items
        .iter()
        .enumerate()
        .map(|(index, item)| {
            item.as_str()
                .map(str::to_owned)
                .ok_or_else(|| invalid(&index_pointer(pointer, index), "must be a string".to_owned()))
        })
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
