//! Command proofs: the resolution of `lint` and `check` command
//! observations under an explicit [`CommandPolicy`].
//!
//! [`CommandPolicy::Release`] is release readiness (plan rule 27): it reads
//! no attempt proof, and a check that compiles dependents is accepted only
//! from the exact admitted head with the exact dependent list.
//! [`CommandPolicy::Scheduling`] lets a reporting plan's scheduled lint or
//! check be satisfied: a pass must also carry an attempt proof of a native
//! run on the planned environment with the planned arguments, tools, build
//! settings, and target kinds, and, for a check, every companion activity.
//! Scheduling never credits a check that compiles dependents;
//! [`super::decide`] executes it.
//!
//! A scheduled lint is credited in parts. Its record proves Clippy, and each
//! companion suite needs its own passing result from the same run on the
//! exact tree; [`CommandDecision::remaining_companions`] names those that
//! still execute. A Linux lint on a pull request also accepts a local lint of
//! an environment its plan marks eligible ([`PlannedCell::native_lint`]),
//! compared with that environment's own contract; such a record proves no
//! companion. A failure there denies the credit but says nothing about Linux,
//! so it never blocks the cell.
//!
//! Under either policy a command observation qualifies for a plan cell when
//! it is the same cell and environment (but for the local lint above), its
//! planned invocation (target kinds, dependents, and, except for a scheduled
//! lint, companions) is exactly the plan cell's, and its
//! committed inputs are those of the head: the same tree, or equal gate
//! input identities at the recorded and requested heads. A pass needs its
//! original `status.json` and completion record, verified against the
//! observation's digests and bound to its cell and run; a failure stays
//! visible without them or any proof. Attempts are ordered exactly as test
//! observations are: a retry link within one run's context, a later attempt
//! of the same hosted workflow run at the same head, or strict Git ancestry.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use crate::canonical::python::head as prefix;
use crate::contracts::{AttemptProof, CommandGroup, CommandObservation, SupplementalRef, command_artifact_problems};
use crate::error::EvidenceError;
use crate::git_inputs::{CellInputs, GitObjects, InputIdentity, ObjectId, gate_input_identity};
use crate::keys::CellKey;

use super::CellState;
use super::execution::{Expectation, command_refusal, proved_companions};
use super::lineage::HostedRun;
use super::plan::{NativeLint, Plan, PlannedCell};

/// Which question a command resolution answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommandPolicy {
    /// May scheduled work be skipped? Needs captured execution proof.
    Scheduling,
    /// Does release readiness hold? Exact-head dependent checks, no proof.
    Release,
}

/// The original artifact bytes a caller retrieved for one command
/// observation (by its ID); `None` when unavailable.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CommandArtifacts {
    pub status: Option<Vec<u8>>,
    pub completion: Option<Vec<u8>>,
    /// The observation's attempt proof, if its record carries one.
    pub proof: Option<AttemptProof>,
    /// Retrieved bytes of the proof's members, by member name.
    pub supplemental: BTreeMap<String, Vec<u8>>,
}

/// The readiness decision for one lint or check cell.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandDecision {
    pub cell: CellKey,
    /// `Accepted` only for qualifying, fully proven passing evidence that no
    /// failure contradicts.
    pub state: CellState,
    pub reasons: Vec<String>,
    /// The command observation the acceptance cites.
    pub observation: Option<String>,
    /// Whether a surviving failure (or a conflict) blocks the cell, as
    /// opposed to no qualifying evidence.
    pub failed: bool,
    pub conflict: bool,
    /// The surviving qualifying observation IDs, sorted, when
    /// [`Self::failed`] or [`Self::conflict`]; empty otherwise.
    pub survivors: Vec<String>,
    /// For an accepted scheduled lint, the planned companion suites the
    /// cited observation does not prove, in plan order: they still execute.
    /// Empty for every other decision.
    pub remaining_companions: Vec<String>,
}

/// Resolves `cell`'s command proofs among `groups` at `head` under `policy`.
///
/// # Errors
///
/// [`EvidenceError::InvalidInput`] when `cell` is not a lint or check cell
/// of `plan`, or `head` is not a commit `git` holds.
pub async fn resolve_command_proofs(
    plan: &Plan,
    head: &ObjectId,
    cell: &CellKey,
    groups: &[CommandGroup],
    artifacts: &BTreeMap<String, CommandArtifacts>,
    git: &dyn GitObjects,
    policy: CommandPolicy,
) -> Result<CommandDecision, EvidenceError> {
    let label = format!("{}/{}/{}", cell.package, cell.environment, cell.gate);
    let Some(planned) = plan.cell(cell) else {
        return Err(EvidenceError::InvalidInput(format!("{label} is not a cell of the plan")));
    };
    if cell.gate != "lint" && cell.gate != "check" {
        return Err(EvidenceError::InvalidInput(format!(
            "{label}: command proofs prove only lint and check cells"
        )));
    }
    let Some(head_tree) = git.commit_tree(head).await? else {
        return Err(EvidenceError::InvalidInput(format!(
            "the head {} does not resolve here",
            prefix(&head.0, 9)
        )));
    };

    let all: HashMap<&str, &CommandObservation> = groups
        .iter()
        .flat_map(CommandGroup::observations)
        .map(|observation| (observation.id(), observation))
        .collect();
    let mut reasons = Vec::new();
    let mut qualifying: Vec<&CommandObservation> = Vec::new();
    // The companions each scheduled lint pass leaves to execute, by ID.
    let mut remaining: HashMap<&str, Vec<String>> = HashMap::new();
    let mut considered = 0;
    let scheduled_lint = policy == CommandPolicy::Scheduling && cell.gate == "lint";
    let mut identities: HashMap<ObjectId, InputIdentity> = HashMap::new();
    let maintenance = super::maintenance_gate_identity(git, plan, planned, head).await?;
    for observation in groups.iter().flat_map(CommandGroup::observations) {
        let body = observation.body();
        if body.package != cell.package || body.gate != cell.gate {
            continue;
        }
        let own = body.environment == cell.environment;
        if !own && !scheduled_lint {
            continue;
        }
        considered += 1;
        let id12 = prefix(observation.id(), 12);
        let commit9 = prefix(&body.head, 9);
        if !own && !planned.lint_supplied_by(&body.environment) {
            let why = match planned.native_lint.get(&body.environment) {
                Some(NativeLint::Refused(why)) => why.as_str(),
                Some(NativeLint::Eligible) => "the cell runs only its companion suites",
                None => "only a pull request's plan accepts a local lint of another environment",
            };
            reasons.push(format!(
                "native-lint-refused: {label} command observation {id12} ran on {}, which cannot stand for it: {why}",
                body.environment
            ));
            continue;
        }
        if let Some(mismatch) = invocation_mismatch(observation, planned, !scheduled_lint) {
            reasons.push(format!(
                "command-invocation-mismatch: {label} command observation {id12} {mismatch}"
            ));
            continue;
        }
        if policy == CommandPolicy::Release
            && let Some(expected) = &maintenance
        {
            // Rule 9: release readiness reuses a maintenance command (the
            // sweep syntax lint) only under the same recorded identity, exact
            // tree or not. Scheduling never credits it, so what a scheduled
            // lint compares is its Clippy inputs.
            match expected {
                InputIdentity::Proved(expected) if &body.gate_input_identity == expected => {}
                InputIdentity::Proved(_) => {
                    reasons.push(format!(
                        "gate-inputs-changed: {label} command observation {id12} ran on {commit9} with maintenance \
                         inputs or an invocation that differ from this head's plan"
                    ));
                    continue;
                }
                InputIdentity::Unproved(_) => {
                    reasons.push(format!(
                        "equivalence-unproved: {label} command observation {id12} ran on {commit9}, and its \
                         maintenance inputs cannot be read at this head"
                    ));
                    continue;
                }
            }
        } else if !planned.dependents.is_empty() {
            if policy == CommandPolicy::Scheduling {
                reasons.push(format!(
                    "not-reusable: {label} command observation {id12} compiled unchanged dependents, \
                     whose consumer inputs no recorded run binds; it executes"
                ));
                continue;
            }
            if body.head != head.0 {
                reasons.push(format!(
                    "gate-inputs-changed: {label} command observation {id12} compiled its \
                     dependents on {commit9}, and a dependent check proves only the admitted head"
                ));
                continue;
            }
        } else if body.tree != head_tree.0 {
            let Some(inputs) = plan.cell_inputs(&cell.package, &cell.gate) else {
                reasons.push(format!(
                    "gate-inputs-changed: {label} command observation {id12} ran on {commit9}, \
                     and the plan declares no build closure for it, so equivalence with this \
                     head cannot be established"
                ));
                continue;
            };
            let before = identity_at(git, &mut identities, ObjectId(body.head.clone()), &inputs).await?;
            let after = identity_at(git, &mut identities, head.clone(), &inputs).await?;
            match (before, after) {
                (InputIdentity::Proved(before), InputIdentity::Proved(after)) if before == after => {}
                (InputIdentity::Proved(_), InputIdentity::Proved(_)) => {
                    reasons.push(format!(
                        "gate-inputs-changed: {label} command observation {id12} ran on \
                         {commit9}, whose gate inputs differ from this head's"
                    ));
                    continue;
                }
                _ => {
                    reasons.push(format!(
                        "equivalence-unproved: {label} command observation {id12} ran on \
                         {commit9}, and its gate inputs cannot be compared with this head's"
                    ));
                    continue;
                }
            }
        }
        if body.outcome == "pass" {
            let supplied = artifacts.get(observation.id());
            let status = supplied.and_then(|artifacts| artifacts.status.as_deref());
            let completion = supplied.and_then(|artifacts| artifacts.completion.as_deref());
            let (Some(status), Some(completion)) = (status, completion) else {
                reasons.push(format!(
                    "command-proof-missing: {label} command observation {id12} passed, and its \
                     original status and completion record are not both available"
                ));
                continue;
            };
            let problems = command_artifact_problems(observation, status, Some(completion));
            if let Some(problem) = problems.first() {
                reasons.push(format!(
                    "command-proof-missing: {label} command observation {id12} cites artifacts \
                     that do not prove it: {problem}"
                ));
                continue;
            }
            if policy == CommandPolicy::Scheduling {
                let expectation = Expectation {
                    plan,
                    planned,
                    ran_on: &body.environment,
                    label: format!("{label} command observation {id12}"),
                };
                let supplied = supplied.cloned().unwrap_or_default();
                let available = |reference: &SupplementalRef| {
                    supplied.supplemental.get(&reference.name).is_some_and(|bytes| {
                        bytes.len() as u64 == reference.bytes
                            && biscuit_hash::sha256_hash_bytes(bytes) == reference.sha256
                    })
                };
                if let Some(refusal) = command_refusal(supplied.proof.as_ref(), &expectation, &available) {
                    reasons.push(refusal);
                    continue;
                }
                if let Some(proof) = supplied.proof.as_ref().filter(|_| scheduled_lint) {
                    let proved = if own && body.tree == head_tree.0 {
                        proved_companions(proof, &body.invocation, planned)
                    } else {
                        Vec::new()
                    };
                    let left = planned.companions.iter().map(|companion| companion.name.clone());
                    remaining.insert(observation.id(), left.filter(|name| !proved.contains(name)).collect());
                }
            }
        } else {
            reasons.push(format!(
                "failed-cell: {label} command observation {id12} failed; failing evidence is \
                 diagnostic only"
            ));
        }
        qualifying.push(observation);
    }

    let decision = |state, reasons, observation, failed, conflict, survivors| CommandDecision {
        cell: cell.clone(),
        state,
        reasons,
        observation,
        failed,
        conflict,
        survivors,
        remaining_companions: Vec::new(),
    };
    if qualifying.is_empty() {
        let state = if considered == 0 {
            CellState::Missing
        } else {
            CellState::Rejected
        };
        return Ok(decision(state, reasons, None, false, false, Vec::new()));
    }
    let mut ancestry: HashMap<(String, String), bool> = HashMap::new();
    let mut survivors = Vec::new();
    for (position, observation) in qualifying.iter().enumerate() {
        let mut superseded = false;
        for (other_position, other) in qualifying.iter().enumerate() {
            if other_position != position && supersedes(other, observation, &all, git, &mut ancestry).await? {
                superseded = true;
                break;
            }
        }
        if !superseded {
            survivors.push(*observation);
        }
    }
    survivors.sort_by(|left, right| left.id().cmp(right.id()));
    // The cell's own environment decides alone whenever it says anything.
    let native = !survivors.iter().any(|observation| observation.body().environment == cell.environment);
    if native && survivors.iter().any(|observation| observation.body().outcome != "pass") {
        reasons.push(format!(
            "native-lint-failed: a local lint of the same inputs failed on another environment, so none stands for {label}"
        ));
        return Ok(decision(CellState::Rejected, reasons, None, false, false, Vec::new()));
    }
    if !native {
        survivors.retain(|observation| observation.body().environment == cell.environment);
    }
    let outcomes: BTreeSet<&str> = survivors.iter().map(|observation| observation.body().outcome.as_str()).collect();
    let ids = || -> Vec<String> { survivors.iter().map(|observation| observation.id().to_owned()).collect() };
    if outcomes.len() > 1 {
        reasons.push(format!(
            "conflicting-evidence: {label} has both passing and failing command evidence for \
             the same inputs and nothing orders them"
        ));
        return Ok(decision(CellState::Rejected, reasons, None, false, true, ids()));
    }
    if outcomes.contains("fail") {
        return Ok(decision(CellState::Rejected, reasons, None, true, false, ids()));
    }
    let left = |observation: &CommandObservation| remaining.get(observation.id()).map_or(0, Vec::len);
    let cited = *survivors.iter().min_by_key(|observation| left(observation)).expect("a qualifying observation survives");
    let accepted = decision(CellState::Accepted, reasons, Some(cited.id().to_owned()), false, false, Vec::new());
    Ok(CommandDecision { remaining_companions: remaining.remove(cited.id()).unwrap_or_default(), ..accepted })
}

async fn identity_at(
    git: &dyn GitObjects,
    identities: &mut HashMap<ObjectId, InputIdentity>,
    commit: ObjectId,
    inputs: &CellInputs,
) -> Result<InputIdentity, EvidenceError> {
    if let Some(known) = identities.get(&commit) {
        return Ok(known.clone());
    }
    let computed = gate_input_identity(git, &commit, inputs).await?;
    identities.insert(commit, computed.clone());
    Ok(computed)
}

fn sorted_unique(items: &[String]) -> Vec<String> {
    items
        .iter()
        .cloned()
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

/// Why the recorded invocation is not the plan cell's, or `None`. Its
/// companions are compared only with `companions`; a scheduled lint credits
/// them one by one instead.
fn invocation_mismatch(observation: &CommandObservation, planned: &PlannedCell, companions: bool) -> Option<String> {
    let invocation = &observation.body().invocation;
    if invocation.target_kinds != sorted_unique(&planned.target_kinds) {
        return Some(format!(
            "checked target kinds [{}], the plan's cell checks [{}]",
            invocation.target_kinds.join(", "),
            sorted_unique(&planned.target_kinds).join(", ")
        ));
    }
    if invocation.dependents != sorted_unique(&planned.dependents) {
        return Some(format!(
            "compiled dependents [{}], the plan's cell compiles [{}]",
            invocation.dependents.join(", "),
            sorted_unique(&planned.dependents).join(", ")
        ));
    }
    if !companions {
        return None;
    }
    let recorded: Vec<(&str, &str)> = invocation
        .companions
        .iter()
        .map(|companion| (companion.name.as_str(), companion.identity.as_str()))
        .collect();
    let mut wanted: Vec<(&str, &str)> = planned
        .companions
        .iter()
        .map(|companion| (companion.name.as_str(), companion.identity.as_str()))
        .collect();
    wanted.sort_unstable();
    wanted.dedup();
    if recorded != wanted {
        let names = |pairs: &[(&str, &str)]| pairs.iter().map(|(name, _)| *name).collect::<Vec<_>>().join(", ");
        return Some(format!(
            "ran companion suites [{}], the plan's cell requires [{}]",
            names(&recorded),
            names(&wanted)
        ));
    }
    None
}

async fn supersedes(
    newer: &CommandObservation,
    older: &CommandObservation,
    all: &HashMap<&str, &CommandObservation>,
    git: &dyn GitObjects,
    ancestry: &mut HashMap<(String, String), bool>,
) -> Result<bool, EvidenceError> {
    let (left, right) = (newer.body(), older.body());
    if left.environment != right.environment {
        return Ok(false);
    }
    if left.head == right.head {
        let same_run = (&left.environment, &left.tree, &left.run.run_id)
            == (&right.environment, &right.tree, &right.run.run_id);
        if !same_run {
            return Ok(false);
        }
        if let (Some(new), Some(old)) = (HostedRun::of_command(left), HostedRun::of_command(right))
            && new.reruns(&old)
        {
            return Ok(true);
        }
        let mut visited = BTreeSet::new();
        let mut cursor = left.retry_of.as_deref();
        while let Some(id) = cursor {
            if id == older.id() {
                return Ok(true);
            }
            if !visited.insert(id) {
                break;
            }
            cursor = all.get(id).and_then(|previous| previous.body().retry_of.as_deref());
        }
        return Ok(false);
    }
    let pair = (right.head.clone(), left.head.clone());
    if let Some(known) = ancestry.get(&pair) {
        return Ok(*known);
    }
    let ordered = git
        .is_ancestor(&ObjectId(right.head.clone()), &ObjectId(left.head.clone()))
        .await?
        == Some(true);
    ancestry.insert(pair, ordered);
    Ok(ordered)
}
