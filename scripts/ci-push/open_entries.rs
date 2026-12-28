//! `ci-push --open-entries`: runs what `main` still owes on this machine.
//!
//! The plan is `ci-planner start --open-work`'s, of a commit `origin/main`
//! holds. Its entries are checked against the stored results once more, and
//! the ones of this host's environment run through the same private worktree,
//! capture, and store as a push. The results go to `main`'s own scope, so each
//! pass closes its entry for every later reader. A plan of open work compares
//! with nothing, so its base is null.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use evidence_client::canonical::load_strict;
use evidence_client::keys::CellKey;
use evidence_client::plan_contract::canonical_plan;
use evidence_client::qualification::{CoverageMode, PLAN_SIZE_LIMIT, Plan};
use gix::ObjectId;

use super::bucket::{Authority, Bucket};
use super::evidence::Validation;
use super::review::{self, FirstContext, PushReview};
use super::{
    BlockReason, Diagnostic, Flow, PushMode, PushOutcome, PushRequest, PushServices, PushSession, Purpose, Report, TriggerEvent,
    capture, planner, run_and_publish, short,
};

const REMOTE: &str = "origin";

/// What `ci-push --open-entries` was invoked with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenEntriesRequest {
    /// The invoking checkout; repository discovery starts here.
    pub cwd: PathBuf,
    /// The plan of `main`'s open entries at the checkout's HEAD.
    pub plan: PathBuf,
    /// Show what this machine would run, and run nothing.
    pub preview: bool,
}

/// Runs this machine's entries of the plan and stores their results on `main`.
///
/// The exit code is 0 when every entry that ran passed and was stored, and
/// when this machine has none to run. An `Err` is a failure outside the run
/// itself (discovery, the session).
pub fn run_open_entries(request: OpenEntriesRequest, services: &mut dyn PushServices) -> anyhow::Result<PushOutcome> {
    let mut outcome = PushOutcome::new();
    let push = PushRequest {
        cwd: request.cwd.clone(),
        remote_name: REMOTE.to_owned(),
        remote_url: None,
        input: Vec::new(),
        mode: None,
        selection: None,
    };
    services.session(&push, &mut |session| run(&request, session, &mut outcome))?;
    Ok(outcome)
}

fn run(request: &OpenEntriesRequest, session: &mut dyn PushSession, outcome: &mut PushOutcome) -> anyhow::Result<()> {
    let staging = tempfile::Builder::new()
        .prefix("ci-push-")
        .tempdir()
        .map_err(|error| anyhow::anyhow!("cannot create a staging directory: {error}"))?;
    let bucket = Bucket::read(session);
    let mut flow = Flow { session, report: Report { outcome }, bucket, purpose: Purpose::OpenEntries };
    match review(&mut flow, request, staging.path()) {
        Ok(Some(review)) => run_and_publish(&mut flow, REMOTE, PushMode::Strict, &[], &review, staging),
        Ok(None) => Ok(()),
        Err(reason) => {
            flow.block(reason);
            Ok(())
        }
    }
}

fn refused(problem: impl Into<String>) -> BlockReason {
    BlockReason::OpenEntries { exit_code: 1, problem: problem.into() }
}

/// Checks the plan and decides what this machine runs of it; `None` when that
/// is nothing.
fn review(flow: &mut Flow<'_, '_>, request: &OpenEntriesRequest, staging: &Path) -> Result<Option<PushReview>, BlockReason> {
    if flow.bucket.authority() != Authority::R2 {
        return Err(refused(format!(
            "main's results are not kept in Cloudflare R2 now ({}), so nothing can be stored there and nothing runs.",
            flow.bucket.source()
        )));
    }
    let activation = flow.bucket.activation().clone();
    if !activation.writes() || !activation.credit() {
        return Err(refused(format!(
            "this checkout's tools are too old to store results ({}: {}); use a newer commit of main.",
            activation.reason.as_str(),
            activation.detail
        )));
    }
    let url = flow.session.remote_url().unwrap_or_default().to_owned();
    if !review::is_this_repository(&url) {
        return Err(refused(format!("{REMOTE} ({url}) is not this repository on GitHub, so its main is not the one with open entries.")));
    }
    let environment = flow.session.environment().ok_or_else(|| refused("CI tests nothing on this machine's operating system."))?;

    let path = request.cwd.join(&request.plan);
    let selection = std::fs::read_to_string(&path).map_err(|error| refused(format!("cannot read {}: {error}", path.display())))?;
    let head = planned_head(&selection).map_err(|problem| refused(format!("{}: {problem}", path.display())))?;
    require_checkout(flow, head)?;
    let tip = flow.session.remote_tip("main").map_err(|error| refused(format!("the tip of main cannot be read: {error}")))?;
    flow.interruption()?;
    let scope = flow
        .bucket
        .main_scope(&mut *flow.session, head, tip)
        .map_err(|error| refused(format!("{} is not a commit of {REMOTE}/main, so its results are not main's: {error}.", short(head))))?;

    let label = format!("main's open entries at {}", short(head));
    let today = planner::policy_date(flow.session.policy_today());
    let mut failed_before = BTreeMap::new();
    let unverified = |detail: String| refused(format!("{label} could not be checked against the stored results: {detail}"));
    let unapplied = |detail: String| refused(format!("the stored results could not be applied to {label}: {detail}"));
    let reviewed = review::verify_in_bucket(
        flow, &selection, Some(&mut failed_before), head, scope.clone(), today, &unverified, &unapplied,
    )?;
    let (raw_plan, review_plan) = (staging.join("plan.json"), staging.join("review.json"));
    let plan = canonical_plan(&reviewed.plan).into_bytes();
    review::write(&raw_plan, selection.as_bytes()).and_then(|()| review::write(&review_plan, &plan)).map_err(refused)?;
    match flow.session.render_plan(&plan) {
        Ok(rendered) => flow.info(rendered),
        Err(error) => flow.info(format!("(the plan could not be rendered: {error})")),
    }

    let cells = capture::selection(&plan, &environment).map_err(refused)?.cells;
    if cells.is_empty() {
        flow.say(Diagnostic::NothingOpenHere { environment });
        return Ok(None);
    }
    let here = BTreeSet::from([environment.clone()]);
    review::check_constraints(flow, &url, &["main".to_owned()], &label, &plan, &review_plan.display().to_string(), Some(&here))?;
    if let Some(why) = unprovable(flow, &plan, &cells, &environment)? {
        return Err(refused(format!("nothing runs: {why}")));
    }
    if request.preview {
        let names: Vec<String> = cells.iter().map(|cell| format!("{}/{}", cell.package, cell.gate)).collect();
        flow.info(format!("This machine ({environment}) would run {} of them: {}.", names.len(), names.join(", ")));
        return Ok(None);
    }
    flow.bucket
        .require_writer(&mut *flow.session)
        .map_err(|error| refused(format!("this machine cannot store results, so nothing runs: {error}.")))?;
    flow.session.select_python().map_err(|error| refused(format!("the gates need Python: {error}")))?;
    require_checkout(flow, head)?;
    flow.interruption()?;
    Ok(Some(PushReview {
        head,
        initial_dirty: false,
        pushes_head: true,
        starts_run: true,
        first: Some(FirstContext {
            base: ObjectId::null(head.kind()),
            raw_plan,
            review_plan,
            branch: "main".to_owned(),
            event: TriggerEvent::Push,
            scope,
            failed_before,
        }),
        keeps_lists: true,
        lists: Vec::new(),
        this_repository: true,
    }))
}

/// The commit a plan of open entries is of.
fn planned_head(plan: &str) -> Result<ObjectId, String> {
    let plan: serde_json::Value = serde_json::from_str(plan).map_err(|error| format!("it is not JSON: {error}"))?;
    let commit = |name: &str| plan.get(name).and_then(serde_json::Value::as_str).and_then(|id| ObjectId::from_hex(id.as_bytes()).ok());
    let head = commit("head").ok_or("it names no head commit")?;
    let event = plan.get("event").and_then(serde_json::Value::as_str);
    if !commit("base").is_some_and(|base| base.is_null()) || event != Some(TriggerEvent::Push.as_str()) {
        return Err("it is not a plan of main's open entries (`ci-planner start --open-work`)".to_owned());
    }
    Ok(head)
}

/// Refuses unless the checkout is exactly `head`: the gates run that tree.
fn require_checkout(flow: &mut Flow<'_, '_>, head: ObjectId) -> Result<(), BlockReason> {
    let found = flow.session.head().map_err(|error| refused(format!("the checkout's HEAD cannot be read: {error}")))?;
    if found.commit != head {
        return Err(refused(format!("the checkout is at {}, and the plan is of {}.", short(found.commit), short(head))));
    }
    match flow.session.is_dirty() {
        Ok(false) => Ok(()),
        Ok(true) => Err(refused(format!("the checkout has uncommitted work, so it is not {}; commit or stash it first.", short(head)))),
        Err(error) => Err(refused(format!("the checkout's status cannot be read: {error}"))),
    }
}

/// Why no result of this machine would prove `cells`, although it is named
/// like their environment.
fn unprovable(flow: &mut Flow<'_, '_>, plan: &[u8], cells: &[CellKey], environment: &str) -> Result<Option<String>, BlockReason> {
    let value = load_strict(plan, PLAN_SIZE_LIMIT).map_err(|problem| refused(format!("the plan: {problem}")))?;
    let plan = Plan::from_value(&value, "the plan").map_err(|error| refused(error.to_string()))?;
    let contract = match plan.execution_contract(environment) {
        Ok(contract) => contract,
        Err(why) => return Ok(Some(why)),
    };
    let archived = |cell: &&CellKey| {
        let companions_only = plan.cell(cell).is_some_and(|planned| planned.companions_only);
        CoverageMode::required(&cell.gate, contract.archive_only, companions_only) == CoverageMode::Archive
    };
    let count = cells.iter().filter(archived).count();
    if count > 0 {
        return Ok(Some(format!(
            "{count} open entries of {environment} are proved only by the test archive GitHub builds, and this machine would build the tests itself. The next run of main on GitHub runs them."
        )));
    }
    let host = flow.session.host_facts().platform().map_err(|error| refused(error.to_string()))?;
    if (host.os.as_str(), host.wsl2, host.architecture.as_str()) != (contract.os.as_str(), contract.wsl2, contract.architecture.as_str()) {
        return Ok(Some(format!(
            "this machine is {} {}, and {environment} is {} {}, so its results would not count there.",
            host.os, host.architecture, contract.os, contract.architecture
        )));
    }
    Ok(None)
}

/// `reason` in the words of a run that pushes nothing.
pub(super) fn reworded(reason: BlockReason) -> BlockReason {
    let exit_code = reason.exit_code();
    let problem = match reason {
        BlockReason::OpenEntries { problem, .. } | BlockReason::NotStored { problem } => problem,
        BlockReason::Interrupted { .. } => "interrupted; nothing is stored.".to_owned(),
        BlockReason::GateFailed { .. } => {
            format!("a gate failed (exit {exit_code}), so its entry stays open until a run of it passes.")
        }
        BlockReason::Constraint { update, refusals } => format!(
            "a recorded execution constraint refuses {update}:\n  - {}\nRemove the constraint file once the restriction no longer applies.",
            refusals.join("\n  - ")
        ),
        other => other.to_string(),
    };
    BlockReason::OpenEntries { exit_code, problem }
}

/// Why the results are not on `main`; `None` when they are. Storing them is
/// the purpose of the run, so every reason counts.
pub(super) fn unstored(validation: &Validation) -> Option<String> {
    validation.unstored("run this again").or_else(|| match validation {
        Validation::Withheld(reason) => Some(format!("this machine's test results are not stored: {reason}.")),
        Validation::Paused { .. } => Some("this machine's test results are kept here and not stored.".to_owned()),
        _ => None,
    })
}
