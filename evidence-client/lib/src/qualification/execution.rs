//! Whether an attempt proof shows the attempt ran the way the plan requires:
//! the checkout, execution mode, platform, committed toolchain, runner
//! tools and browser, build settings, and the coverage the cell asks for.
//!
//! Every check compares the proof with the plan — the environment's
//! [`ExecutionContract`], the cell's coverage, and a reporting requirement —
//! and never with a producer name. Each refusal begins with its own
//! `execution-*` code, so a report can say which part of the contract the
//! attempt missed. Only a pass is checked: a failure stays visible whatever
//! its proof says.

use crate::canonical::python::{head as prefix, repr_list};
use crate::contracts::{
    ArchiveVerdict, AttemptProof, CompanionActivity, ExecutionMode, Invocation, Selection, SupplementalRef, spell,
};

use crate::recording::observe::{BROWSER, COMMAND_PROFILE, LINT_FLAGS, required_tools, rust_release, tool_mismatch};

use super::plan::environment::ExecutionContract;
use super::plan::reporting::CoverageMode;
use super::plan::{Plan, PlannedCell};

/// The gates an attempt proves by running tests; the others are commands.
const TEST_GATES: &[&str] = &["L1", "L2", "browser"];

/// The companion that scans every eligible Rust file for baked-in archive paths.
pub(crate) const ARCHIVE_PATH_GUARD: &str = "archive-path-guard";

/// What one attempt is being qualified for.
pub(crate) struct Expectation<'a> {
    pub plan: &'a Plan,
    /// The plan cell the attempt would credit.
    pub planned: &'a PlannedCell,
    /// The environment the attempt ran on. A narrowed attempt may credit a
    /// cell of another environment, but only after it satisfies its own.
    pub ran_on: &'a str,
    /// `"<cell> observation <id12>"`, for messages.
    pub label: String,
}

/// `""`, `--all-features`, or `--features a,b` as the sorted feature list a
/// proof records; `--all-features` is recorded as itself.
pub(crate) fn feature_list(features: &str) -> Vec<String> {
    let features = features.trim();
    let mut list: Vec<String> = if features.is_empty() {
        Vec::new()
    } else if features == "--all-features" {
        vec![features.to_owned()]
    } else {
        features
            .strip_prefix("--features")
            .unwrap_or(features)
            .split(|character: char| character == ',' || character.is_whitespace())
            .filter(|feature| !feature.is_empty())
            .map(str::to_owned)
            .collect()
    };
    list.sort();
    list.dedup();
    list
}

/// The mode the cell requires on the environment the attempt ran on.
fn required_mode(expectation: &Expectation<'_>, contract: &ExecutionContract) -> CoverageMode {
    let gate = expectation.planned.cell.gate.as_str();
    let own = expectation.planned.cell.environment == expectation.ran_on;
    match expectation.plan.requirement(&expectation.planned.cell) {
        Some(row) if own => row.coverage.mode,
        _ => CoverageMode::required(gate, contract.archive_only, expectation.planned.companions_only),
    }
}

fn platform_refusal(proof: &AttemptProof, contract: &ExecutionContract, label: &str) -> Option<String> {
    let platform = &proof.execution.platform;
    let environment = &contract.environment;
    let mismatch = if platform.os != contract.os {
        format!("ran on {}, and {environment} is {}", platform.os, contract.os)
    } else if platform.wsl2 != contract.wsl2 {
        let kind = |wsl2: bool| if wsl2 { "WSL2" } else { "not WSL2" };
        format!("ran {}, and {environment} is {}", kind(platform.wsl2), kind(contract.wsl2))
    } else if platform.architecture != contract.architecture {
        format!("ran on {}, and {environment} runs {}", platform.architecture, contract.architecture)
    } else {
        let target = platform.target.as_ref().filter(|target| **target != contract.target)?;
        format!("ran {target} binaries, and {environment} runs {}", contract.target)
    };
    Some(format!("execution-platform: {label} {mismatch}"))
}

/// A test attempt is compared with the environment's build contract. A
/// command is compared with the build its planned command makes there: the
/// environment's flags, configuration, and linker (build scripts and
/// procedural macros link even in a check), the [`COMMAND_PROFILE`], and,
/// for a lint, the planned lint's [`LINT_FLAGS`] after the environment's.
fn build_refusal(proof: &AttemptProof, contract: &ExecutionContract, label: &str, gate: &str) -> Option<String> {
    let Some(build) = &proof.execution.build else {
        return Some(rust_free_refusal(label));
    };
    let environment = &contract.environment;
    let (profile, owner) = if TEST_GATES.contains(&gate) {
        (contract.profile.as_str(), environment.clone())
    } else {
        (COMMAND_PROFILE, format!("a planned {gate} on {environment}"))
    };
    let mut flags = contract.rustflags.clone();
    if gate == "lint" {
        flags.extend(LINT_FLAGS.iter().map(|flag| (*flag).to_owned()));
    }
    let mismatch = if build.profile != profile {
        format!("built profile {:?}, and {owner} builds {profile:?}", build.profile)
    } else if build.flags != flags {
        format!("built with flags {:?}, and {owner} builds with {flags:?}", build.flags)
    } else if build.config_sha256 != contract.config_sha256 {
        format!("built with Cargo configuration {}, and {environment} uses {}", prefix(&build.config_sha256, 12), prefix(&contract.config_sha256, 12))
    } else if build.linker != contract.linker {
        format!("linked with {:?}, and {environment} links with {:?}", build.linker, contract.linker)
    } else {
        return None;
    };
    Some(format!("execution-build: {label} {mismatch}"))
}

/// The recorded compiler against the plan's committed toolchain. A plan
/// without reporting arrays states none, so its attempts keep their earlier
/// standing; a reporting plan that states none proves no compiler.
fn toolchain_refusal(proof: &AttemptProof, expectation: &Expectation<'_>) -> Option<String> {
    let label = &expectation.label;
    let Some(recorded) = proof.execution.tools.rust.as_deref() else {
        return Some(rust_free_refusal(label));
    };
    let recorded = rust_release(recorded);
    match expectation.plan.rust_toolchain() {
        Some(pinned) if recorded == pinned => None,
        Some(pinned) => Some(format!(
            "execution-toolchain: {label} was built by Rust {recorded:?}, and the committed toolchain is {pinned:?}"
        )),
        None if expectation.plan.generation().reports() || expectation.planned.cell.gate == "lint" => Some(format!(
            "execution-toolchain: {label} cannot be compared with a committed toolchain: the plan states no rust_toolchain"
        )),
        None => None,
    }
}

/// Nextest (tests only), then every runner tool and capability the cell's
/// gate uses on the environment ([`required_tools`]), each in the form its
/// kind records ([`tool_mismatch`]).
fn tools_refusal(proof: &AttemptProof, expectation: &Expectation<'_>, contract: &ExecutionContract, tests: bool) -> Option<String> {
    let tools = &proof.execution.tools;
    let label = &expectation.label;
    if tests {
        match &tools.nextest {
            None => return Some(format!("execution-tools: {label} records no nextest version")),
            Some(version) if contract.nextest != "latest" && version != &contract.nextest => {
                return Some(format!(
                    "execution-tools: {label} ran nextest {version}, and {} pins {}",
                    contract.environment, contract.nextest
                ));
            }
            Some(_) => {}
        }
    }
    let required = required_tools(expectation.plan, &expectation.planned.cell, &contract.environment);
    let recorded = |name: &str| tools.others.iter().find(|tool| tool.name == name);
    if required.iter().any(|name| name == BROWSER) && recorded(BROWSER).is_none() {
        return Some(format!("execution-browser: {label} records no browser runtime, so the browser it drove is unknown"));
    }
    let missing: Vec<&str> = required.iter().map(String::as_str).filter(|name| recorded(name).is_none()).collect();
    if !missing.is_empty() {
        return Some(format!("execution-tools: {label} records no runner tool(s) {}", repr_list(&missing)));
    }
    required.iter().find_map(|name| {
        let mismatch = tool_mismatch(name, &recorded(name)?.version)?;
        let code = if name == BROWSER { "execution-browser" } else { "execution-tools" };
        Some(format!("{code}: {label} {mismatch}"))
    })
}

/// A toolchain-free proof proves no Rust: only a companion-only cell, whose
/// whole work is its companions, admits one ([`companion_only_refusal`]).
fn rust_free_refusal(label: &str) -> String {
    format!(
        "execution-build: {label} records no Rust toolchain, target, or build settings, and the cell's work includes Cargo"
    )
}

fn companions_refusal(companions: &[CompanionActivity], planned: &PlannedCell, label: &str) -> Option<String> {
    let unproved: Vec<&str> = planned
        .companions
        .iter()
        .map(|companion| companion.name.as_str())
        .filter(|name| !companions.iter().any(|activity| activity.name == *name && activity.outcome == "pass"))
        .collect();
    (!unproved.is_empty()).then(|| {
        format!("execution-companions: {label} did not prove companion suite(s) {}", repr_list(&unproved))
    })
}

fn supplemental_refusal(
    proof: &AttemptProof,
    label: &str,
    available: &dyn Fn(&SupplementalRef) -> bool,
) -> Option<String> {
    proof.coverage.references.iter().find(|reference| !available(reference)).map(|reference| {
        format!(
            "execution-proof-unavailable: {label} cites proof member {:?}, whose bytes are not retrievable",
            reference.name
        )
    })
}

fn contract<'a>(expectation: &Expectation<'a>) -> Result<&'a ExecutionContract, String> {
    expectation.plan.execution_contract(expectation.ran_on).map_err(|reason| {
        format!("execution-contract-unknown: {} cannot be compared with its environment: {reason}", expectation.label)
    })
}

/// Why a passing test attempt's proof does not prove the planned cell, or
/// `None`.
///
/// A native-capable environment admits a compatible native run or a
/// verified archive; an archive-only one only a verified archive. An exact
/// narrowed filter proves only that filter; any other filtered attempt
/// proves no tier.
pub(crate) fn test_refusal(
    proof: &AttemptProof,
    expectation: &Expectation<'_>,
    available: &dyn Fn(&SupplementalRef) -> bool,
) -> Option<String> {
    let label = expectation.label.as_str();
    let planned = expectation.planned;
    if !proof.checkout.admits_pass() {
        return Some(format!(
            "execution-checkout: {label} ran in a {} checkout whose before and after checks do not all pass, which proves no pass",
            proof.checkout.isolation.as_str()
        ));
    }
    let contract = match contract(expectation) {
        Ok(contract) => contract,
        Err(reason) => return Some(reason),
    };
    let execution = &proof.execution;
    if execution.toolchain_free() {
        return Some(rust_free_refusal(label));
    }
    match (required_mode(expectation, contract), execution.mode) {
        (CoverageMode::Archive, ExecutionMode::Native) => {
            return Some(format!(
                "execution-mode: {label} ran natively, and {} admits only a verified, relocated archive",
                contract.environment
            ));
        }
        (CoverageMode::Native, _) => {
            return Some(format!("execution-mode: {label} is a test attempt, and the cell requires native compilation"));
        }
        _ => {}
    }
    if let Some(archive) = &execution.archive {
        if archive.verdict != ArchiveVerdict::Verified {
            return Some(format!("execution-archive: {label} consumed an archive its verification rejected"));
        }
        // A build key names its source commit, so it differs at every other
        // commit; there the cell's inputs, already matched, stand for it.
        let another_commit = expectation.plan.head().is_some_and(|head| head.0 != proof.binding.head);
        if let Some(build) = &planned.build
            && !another_commit
            && planned.cell.environment == expectation.ran_on
            && &archive.build_key != build
        {
            return Some(format!(
                "execution-archive: {label} consumed build {}, and the plan's cell runs build {build}",
                archive.build_key
            ));
        }
    }
    if let Some(reason) = platform_refusal(proof, contract, label)
        .or_else(|| toolchain_refusal(proof, expectation))
        .or_else(|| tools_refusal(proof, expectation, contract, true))
        .or_else(|| build_refusal(proof, contract, label, &planned.cell.gate))
    {
        return Some(reason);
    }
    let wanted = feature_list(expectation.plan.planned_features(planned));
    let built = execution.build.as_ref().map(|build| build.features.as_slice()).unwrap_or_default();
    if built != wanted {
        return Some(format!("execution-features: {label} built features {built:?}, and the plan's cell uses {wanted:?}"));
    }
    let Selection::Tests { filter, .. } = &proof.coverage.selection else {
        return Some(format!("execution-filter: {label} records a command selection for a test cell"));
    };
    if filter != &planned.test_filter {
        return Some(format!(
            "execution-filter: {label} selected {}, and the plan's cell selects {}",
            spell(filter.as_ref()),
            spell(planned.test_filter.as_ref())
        ));
    }
    let missing: Vec<&str> = planned
        .backends
        .iter()
        .map(String::as_str)
        .filter(|backend| !proof.coverage.backends.iter().any(|proved| proved == backend))
        .collect();
    if !missing.is_empty() {
        return Some(format!("execution-backends: {label} did not exercise backend(s) {}", repr_list(&missing)));
    }
    companions_refusal(&proof.coverage.companions, planned, label)
        .or_else(|| supplemental_refusal(proof, label, available))
}

/// Why a passing companion-only attempt's proof does not prove the planned
/// cell, or `None`. A Bash-only run builds nothing, so it is held to the
/// checkout, the environment's platform (operating system, WSL2, and
/// architecture, and the target only when the proof records one), and the
/// cell's whole-tier test selection, never to a toolchain, nextest, build
/// settings, or an archive, and must prove every planned companion with
/// retrievable bytes. The case set itself is the observation's, bound to the
/// plan's attachment before any proof is read.
pub(crate) fn companion_only_refusal(
    proof: &AttemptProof,
    expectation: &Expectation<'_>,
    available: &dyn Fn(&SupplementalRef) -> bool,
) -> Option<String> {
    let label = expectation.label.as_str();
    if !proof.checkout.admits_pass() {
        return Some(format!(
            "execution-checkout: {label} ran in a {} checkout whose before and after checks do not all pass, which proves no pass",
            proof.checkout.isolation.as_str()
        ));
    }
    let contract = match contract(expectation) {
        Ok(contract) => contract,
        Err(reason) => return Some(reason),
    };
    let planned = expectation.planned;
    let selection = match &proof.coverage.selection {
        Selection::Tests { filter, .. } if filter == &planned.test_filter => None,
        Selection::Tests { .. } => Some(format!("execution-filter: {label} narrowed a companion-only cell, which runs its whole case set")),
        Selection::Command { .. } => Some(format!("execution-filter: {label} records a command selection for a test cell")),
    };
    platform_refusal(proof, contract, label)
        .or(selection)
        .or_else(|| companions_refusal(&proof.coverage.companions, planned, label))
        .or_else(|| supplemental_refusal(proof, label, available))
}

/// Why a passing command attempt's proof does not prove the planned lint or
/// check for scheduling, or `None`: it compiled natively on the planned
/// environment with the planned arguments, tools, and build settings, and,
/// for a check, proved every planned companion activity. A lint's companions
/// are credited one by one instead ([`proved_companions`]).
pub(crate) fn command_refusal(
    proof: Option<&AttemptProof>,
    expectation: &Expectation<'_>,
    available: &dyn Fn(&SupplementalRef) -> bool,
) -> Option<String> {
    let label = expectation.label.as_str();
    let planned = expectation.planned;
    let Some(proof) = proof else {
        return Some(format!(
            "execution-unproved: {label} records no captured invocation, tools, or build settings, so it proves no scheduled work"
        ));
    };
    if !proof.checkout.admits_pass() {
        return Some(format!(
            "execution-checkout: {label} ran in a {} checkout whose before and after checks do not all pass, which proves no pass",
            proof.checkout.isolation.as_str()
        ));
    }
    let contract = match contract(expectation) {
        Ok(contract) => contract,
        Err(reason) => return Some(reason),
    };
    if proof.execution.mode != ExecutionMode::Native {
        return Some(format!(
            "execution-mode: {label} ran from an archive, and a {} cell requires native compilation on {}",
            planned.cell.gate, contract.environment
        ));
    }
    if let Some(reason) = platform_refusal(proof, contract, label)
        .or_else(|| toolchain_refusal(proof, expectation))
        .or_else(|| tools_refusal(proof, expectation, contract, false))
        .or_else(|| build_refusal(proof, contract, label, &planned.cell.gate))
    {
        return Some(reason);
    }
    let wanted = feature_list(expectation.plan.planned_features(planned));
    let built = proof.execution.build.as_ref().map(|build| build.features.as_slice()).unwrap_or_default();
    if built != wanted {
        return Some(format!("execution-features: {label} built features {built:?}, and the plan's cell uses {wanted:?}"));
    }
    let Selection::Command { argv, target_kinds } = &proof.coverage.selection else {
        return Some(format!("execution-filter: {label} records a test selection for a {} cell", planned.cell.gate));
    };
    match expectation.plan.planned_command(&planned.cell) {
        Some(wanted) if *argv == wanted => {}
        Some(wanted) => {
            return Some(format!(
                "execution-arguments: {label} ran `{}`, and the plan's cell runs `{}`",
                argv.join(" "),
                wanted.join(" ")
            ));
        }
        None => {
            return Some(format!(
                "execution-arguments: {label} ran `{}`, and the plan states no arguments to compare it with",
                argv.join(" ")
            ));
        }
    }
    let mut planned_kinds = planned.target_kinds.clone();
    planned_kinds.sort();
    planned_kinds.dedup();
    if target_kinds != &planned_kinds {
        return Some(format!(
            "execution-target-kinds: {label} checked target kinds {target_kinds:?}, and the plan's cell checks {planned_kinds:?}"
        ));
    }
    let companions = match planned.cell.gate.as_str() {
        "lint" => None,
        _ => companions_refusal(&proof.coverage.companions, planned, label),
    };
    companions.or_else(|| supplemental_refusal(proof, label, available))
}

/// The planned companion suites a lint observation proves on the cell's own
/// environment: the invocation ran the plan's own record of the suite and the
/// proof holds its passing result. The caller has established that the
/// observation is of the head's exact tree, which is what binds a suite's
/// inputs. A maintenance suite is never proved here, nor an archive-path scan
/// for a cell its plan marks not reusable.
pub(crate) fn proved_companions(proof: &AttemptProof, invocation: &Invocation, planned: &PlannedCell) -> Vec<String> {
    planned
        .companions
        .iter()
        .filter(|companion| (companion.name != ARCHIVE_PATH_GUARD || planned.reusable) && companion.maintenance.is_none())
        .filter(|companion| {
            invocation.companions.iter().any(|ran| ran.name == companion.name && ran.identity == companion.identity)
                && proof.coverage.companions.iter().any(|activity| activity.name == companion.name && activity.outcome == "pass")
        })
        .map(|companion| companion.name.clone())
        .collect()
}
