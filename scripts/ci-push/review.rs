//! The trigger review: every context of every branch update, planned from
//! the reviewed revision's own committed tree and checked against the
//! recorded execution constraints, before anything is published or run.
//!
//! What an update runs depends on the workflow it triggers. A push to `main`
//! starts the push run, whose base is the remote's previous tip (all zeros
//! plans full scope). A push to any other branch starts one pull-request run
//! per open pull request from it, against that pull request's base-branch
//! tip on the remote; when the same push also updates that base, the server
//! may apply the two updates in either order, so both states are reviewed.
//! With no open pull request (or a remote that is not GitHub) nothing runs
//! now, and a provisional plan against the remote's `main` is reviewed
//! anyway: the pull request opened next, from the web UI, is a trigger no
//! hook sees.
//!
//! Under the `r2` authority a push to this repository plans differently: each
//! pushed commit has one list of tests, whatever its updates and pull
//! requests are. The list covers every system, because the pull request
//! completes some and the merge the rest. The list already stored for the
//! commit is used when there is one; only a commit without one is planned,
//! against the pull request's base in `main` when it has one, and the result is
//! stored once every review passed ([`store_lists`]). Constraints still bind
//! only the systems the update's own run starts.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::path::{Path, PathBuf};

use ci_planner::request::ApplyRequest;
use ci_planner::{Outcome, VerificationContext};
use evidence_client::canonical::{Json, identity};
use evidence_client::keys::{CellKey, Scope, branch_digest};
use evidence_client::plan_contract::{PolicyDate, canonical_plan};
use evidence_client::qualification::{BlockingKind, VerificationRequest, VerificationResult};
use evidence_client::EvidenceError;
use gix::ObjectId;

use super::bucket::{self, Authority};
use super::constraints;
use super::git::{GithubRemote, github_repo_of};
use super::planner;
use super::{
    BlockReason, ContextSource, Flow, PushMode, RefUpdate, ReviewContext, TriggerEvent,
    parse_pull_requests, parse_resolved_plan, short,
};

/// Where a context's committed tree was read from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TreeSource {
    /// The checkout was clean at the reviewed revision when the tree was
    /// chosen.
    Checkout,
    /// A temporary detached worktree of the reviewed revision.
    Temporary,
    /// No tree was read: the commit already had its list of tests.
    List,
}

/// The one list of tests of a pushed commit, stored in the bucket.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommitList {
    pub commit: ObjectId,
    /// The commit the list compares it with.
    pub base: ObjectId,
    /// This push computed and stored it; `false` when an earlier one had.
    pub computed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReviewStatus {
    Passed,
    /// The push was blocked while this context was reviewed.
    Blocked,
}

/// One entry of the review ledger.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContextReview {
    pub context: ReviewContext,
    /// The reviewed revision (the update's local object).
    pub trigger: ObjectId,
    pub tree: TreeSource,
    /// Branch names a constraint is matched under: the remote branch, then
    /// the local one when the refspec renames.
    pub branches: Vec<String>,
    pub status: ReviewStatus,
}

/// HEAD's first context: the plan the gates consume and the receipts bind.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct FirstContext {
    /// Null for a branch-creating push of `main`, which binds no receipt.
    pub base: ObjectId,
    /// The planner's resolved plan, before evidence.
    pub raw_plan: PathBuf,
    /// The plan with verified evidence applied, as reviewed.
    pub review_plan: PathBuf,
    /// The remote branch of HEAD's update, where the bucket path publishes.
    pub branch: String,
    pub event: TriggerEvent,
    /// Where the run's results are stored. `Scope::Main` only for main's open
    /// entries, whose plan compares with nothing (`base` is null).
    pub scope: Scope,
    /// This machine's entries that failed before at these inputs, with the
    /// failed results; each runs again and names the one it replaces.
    pub failed_before: BTreeMap<CellKey, Vec<String>>,
}

/// A pushed commit's list of tests, before any earlier result was credited.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct ReviewedList {
    commit: ObjectId,
    base: ObjectId,
    /// The plan's canonical text.
    plan: Vec<u8>,
    /// The day the list was computed, which its approvals are judged on.
    today: PolicyDate,
    /// The bucket held it when the review began.
    stored: bool,
}

/// What the review established for the steps after it.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct PushReview {
    /// HEAD when the review started.
    pub head: ObjectId,
    /// The checkout had uncommitted changes when the review started. This
    /// alone withholds validation; tree selection and plan reuse also
    /// re-read the current state, because the checkout can change during
    /// the push.
    pub initial_dirty: bool,
    /// A reviewed branch update pushes HEAD's commit.
    pub pushes_head: bool,
    /// A reviewed update starts a CI run now (main, or an open pull request).
    pub starts_run: bool,
    pub first: Option<FirstContext>,
    /// The bucket is the authority for this remote, so every pushed commit
    /// has one stored list of tests.
    pub keeps_lists: bool,
    /// The lists of the pushed commits, in review order.
    pub lists: Vec<ReviewedList>,
    /// The remote is this repository on GitHub, so its branches are the
    /// source branches the bucket's branch scopes name.
    pub this_repository: bool,
}

/// Reviews every branch update in Git's order. The first failure blocks the
/// whole push.
pub(super) fn review_push(
    flow: &mut Flow<'_, '_>,
    remote_name: &str,
    mode: PushMode,
    updates: &[RefUpdate],
    staging: &Path,
) -> Result<PushReview, BlockReason> {
    flow.info(if mode == PushMode::ScopeOnly {
        "\nCalculating pre-push scope only; no gate will run."
    } else {
        "\nResolving the plan this push would trigger"
    });
    let head = flow.session.head().map_err(|error| BlockReason::Review {
        update: None,
        problem: format!("cannot read the checkout's HEAD: {error}"),
    })?;
    let initial_dirty = flow.session.is_dirty().map_err(|error| BlockReason::Review {
        update: None,
        problem: format!("cannot read the checkout's status: {error}"),
    })?;
    if let Err(error) = flow.session.select_python() {
        flow.interruption()?;
        return Err(BlockReason::Review {
            update: None,
            problem: format!("the evidence helpers and the gates need Python: {error}"),
        });
    }
    let activation = flow.bucket.activation().clone();
    flow.info(format!(
        "Evidence generations: {} ({}): {}",
        activation.state.as_str(),
        activation.reason.as_str(),
        activation.detail
    ));
    if !activation.credit() {
        flow.say(super::Diagnostic::Advisory(format!(
            "Evidence reuse and publication are refused ({}): every planned cell is scheduled, and nothing new is recorded or published.",
            activation.reason.as_str()
        )));
    }
    if flow.bucket.authority() == Authority::Paused {
        flow.say(super::Diagnostic::Advisory(format!(
            "Evidence reuse and publication are paused ({}): every planned cell is scheduled, and a validated run is kept locally as a pending bundle.",
            flow.bucket.source()
        )));
    }
    let remote = Remote {
        name: remote_name.to_owned(),
        url: flow.session.remote_url().map(str::to_owned),
    };
    let this_repository = is_this_repository(remote.url());
    let keeps_lists = this_repository && flow.bucket.authority() == Authority::R2;
    if keeps_lists && !activation.writes() {
        return Err(BlockReason::NotStored {
            problem: format!(
                "this checkout's tools are too old to store the list of tests ({}: {}); update the branch from main.",
                activation.reason.as_str(),
                activation.detail
            ),
        });
    }
    let mut review = PushReview {
        head: head.commit,
        initial_dirty,
        pushes_head: false,
        starts_run: false,
        first: None,
        keeps_lists,
        lists: Vec::new(),
        this_repository,
    };
    for (index, update) in updates.iter().enumerate() {
        if !update.is_reviewed() {
            continue;
        }
        if update.local_oid == review.head {
            review.pushes_head = true;
        }
        review_update(flow, &mut review, &remote, updates, index, staging)?;
    }
    flow.interruption()?;
    Ok(review)
}

/// Whether `url` names the repository the bucket keeps evidence for.
pub(super) fn is_this_repository(url: &str) -> bool {
    matches!(
        github_repo_of(url),
        GithubRemote::Repository(repository)
            if repository.eq_ignore_ascii_case(&bucket::context().full_name)
    )
}

/// The remote the push writes to.
struct Remote {
    name: String,
    url: Option<String>,
}

impl Remote {
    /// The URL as messages print it and constraints match it; empty is an
    /// unknown identity, which matches every repository-scoped record.
    fn url(&self) -> &str {
        self.url.as_deref().unwrap_or_default()
    }
}

/// One update: its contexts, its committed tree, and each context's review.
fn review_update(
    flow: &mut Flow<'_, '_>,
    review: &mut PushReview,
    remote: &Remote,
    updates: &[RefUpdate],
    index: usize,
    staging: &Path,
) -> Result<(), BlockReason> {
    let update = &updates[index];
    let label = update.label();
    let trigger = update.local_oid;
    let remote_branch = update.remote_branch().unwrap_or_default().to_owned();
    flow.info(format!("\nReviewing {label} ({})", short(trigger)));
    // CI validates the remote branch; a renamed refspec keeps the local name
    // in force too, so a constraint recorded under either name still binds.
    let mut branches = vec![remote_branch.clone()];
    match update.local_branch() {
        Some(local) if local != remote_branch => {
            branches.push(local.to_owned());
            flow.info(format!(
                "Branch identity: {remote_branch} (pushed from {local}; a constraint recorded under either name applies)"
            ));
        }
        _ => flow.info(format!("Branch identity: {remote_branch}")),
    }
    flow.info(format!("Remote: {} ({})", remote.name, remote.url()));

    let blocked = |problem: String| BlockReason::Review {
        update: Some(label.clone()),
        problem,
    };
    let mut contexts = resolve_contexts(flow, review, remote, updates, index).map_err(|error| match error {
        ContextError::Blocked(reason) => reason,
        ContextError::Problem(problem) => blocked(problem),
    })?;
    let list = if review.keeps_lists {
        let list = existing_list(flow, review, trigger)?;
        contexts = vec![one_context(contexts, list.as_ref())];
        list
    } else {
        None
    };

    // The checkout serves as the committed tree only when it IS that tree
    // now. Python selection and the remote lookups above take time in which
    // an editor or another checkout can change it, so the push-start
    // snapshot alone cannot authorize reuse.
    let why_temporary = if list.is_some() {
        None
    } else if trigger != review.head {
        Some(format!("{} is not HEAD", short(trigger)))
    } else if review.initial_dirty {
        Some("the checkout has uncommitted changes".to_owned())
    } else {
        checkout_departure(flow, trigger)
    };
    let (root, tree) = match why_temporary {
        None if list.is_some() => (flow.session.root().to_path_buf(), TreeSource::List),
        None => (flow.session.root().to_path_buf(), TreeSource::Checkout),
        Some(why) => {
            let root = flow.session.materialize(trigger).map_err(|error| {
                if let Some(cleanup) = &error.cleanup {
                    flow.say(super::Diagnostic::Advisory(cleanup.to_string()));
                }
                blocked(format!(
                    "could not materialize the committed tree of {} in a temporary worktree: {}",
                    short(trigger),
                    error.message
                ))
            })?;
            flow.info(format!(
                "Reviewing the committed tree of {} in a temporary worktree ({why}).",
                short(trigger)
            ));
            (root, TreeSource::Temporary)
        }
    };

    let mut result = Ok(());
    for (position, (context, kind)) in contexts.iter().enumerate() {
        let target = Target {
            label: &label,
            trigger,
            root: &root,
            tree,
            branches: &branches,
            kind,
            first_of_update: position == 0,
            list: list.as_ref(),
        };
        result = review_context(flow, review, remote, context, &target, staging);
        if result.is_err() {
            break;
        }
    }
    if tree == TreeSource::Temporary {
        if let Err(failure) = flow.session.release_tree() {
            flow.say(super::Diagnostic::Advisory(failure.to_string()));
        }
    }
    result
}

/// The list `commit` already has: from an earlier update of this push, or in
/// the bucket. A bucket that cannot answer blocks the push, because planning
/// again could give the commit a second list.
fn existing_list(
    flow: &mut Flow<'_, '_>, review: &PushReview, commit: ObjectId,
) -> Result<Option<ReviewedList>, BlockReason> {
    if let Some(known) = review.lists.iter().find(|list| list.commit == commit) {
        return Ok(Some(known.clone()));
    }
    let unread = |problem: String| BlockReason::NotStored {
        problem: format!("the list of tests of {} cannot be read: {problem}.", short(commit)),
    };
    let found = flow.bucket.stored_list(&mut *flow.session, commit);
    flow.interruption()?;
    let Some((record, plan)) = found.map_err(|error| unread(error.to_string()))? else {
        return Ok(None);
    };
    let base = serde_json::from_slice::<serde_json::Value>(&plan)
        .ok()
        .and_then(|plan| ObjectId::from_hex(plan.get("base")?.as_str()?.as_bytes()).ok())
        .ok_or_else(|| unread("it names no comparison base".to_owned()))?;
    let recorded = i64::try_from(record.recorded_at)
        .ok()
        .and_then(|seconds| chrono::DateTime::from_timestamp(seconds, 0))
        .ok_or_else(|| unread(format!("its record has no valid time ({})", record.recorded_at)))?;
    Ok(Some(ReviewedList { commit, base, plan, today: planner::policy_date(recorded.date_naive()), stored: true }))
}

/// The one comparison a commit's list is of: the list's own when it has one,
/// else its pull request into `main`, else its first context. Work a pull
/// request into another branch leaves out is on the list of that branch.
fn one_context(
    mut contexts: Vec<(ReviewContext, String)>, list: Option<&ReviewedList>,
) -> (ReviewContext, String) {
    let into_main = contexts.iter().position(
        |(context, _)| matches!(&context.source, ContextSource::PullRequest { base_branch, .. } if base_branch == "main"),
    );
    let (mut context, mut kind) = contexts.swap_remove(into_main.unwrap_or(0));
    if let Some(list) = list {
        context.base = list.base;
        kind = "the list of tests this commit already has".to_owned();
    }
    (context, kind)
}

/// Why the checkout, as it is now, is not the clean committed tree of
/// `trigger`; `None` when it is. A state that cannot be read is a reason.
fn checkout_departure(flow: &mut Flow<'_, '_>, trigger: ObjectId) -> Option<String> {
    match flow.session.head() {
        Ok(head) if head.commit == trigger => {}
        Ok(_) => return Some(format!("HEAD moved off {} after the push began", short(trigger))),
        Err(error) => return Some(format!("the checkout's HEAD cannot be read: {error}")),
    }
    match flow.session.is_dirty() {
        Ok(false) => None,
        Ok(true) => Some("the checkout has uncommitted changes".to_owned()),
        Err(error) => Some(format!("the checkout's status cannot be read: {error}")),
    }
}

/// The update-level facts one context's review needs.
struct Target<'a> {
    label: &'a str,
    trigger: ObjectId,
    root: &'a Path,
    tree: TreeSource,
    branches: &'a [String],
    /// Why this base, for the narration.
    kind: &'a str,
    first_of_update: bool,
    /// The commit's list, when it already has one.
    list: Option<&'a ReviewedList>,
}

enum ContextError {
    Blocked(BlockReason),
    Problem(String),
}

impl From<BlockReason> for ContextError {
    fn from(reason: BlockReason) -> Self {
        ContextError::Blocked(reason)
    }
}

/// Every run the update triggers, each with the narration of its base, in
/// order: main's push run; or each open pull request in `gh`'s order, the
/// base's current tip before a distinct incoming revision; or the
/// provisional plan against the remote's `main`.
fn resolve_contexts(
    flow: &mut Flow<'_, '_>,
    review: &mut PushReview,
    remote: &Remote,
    updates: &[RefUpdate],
    index: usize,
) -> Result<Vec<(ReviewContext, String)>, ContextError> {
    let update = &updates[index];
    let event = update.event();
    let context = |base: ObjectId, source: ContextSource| ReviewContext {
        update: index,
        base,
        event,
        source,
    };
    if event == TriggerEvent::Push {
        review.starts_run = true;
        if update.remote_oid.is_null() {
            return Ok(vec![(
                context(update.remote_oid, ContextSource::MainPush),
                "the push event's before is all zeros for a branch-creating push of main, so CI plans full scope".to_owned(),
            )]);
        }
        let present = flow.session.ensure_commit(update.remote_oid, "main");
        flow.interruption()?;
        return match present {
            Ok(true) => Ok(vec![(
                context(update.remote_oid, ContextSource::MainPush),
                "the remote's main, the push event's before".to_owned(),
            )]),
            Ok(false) => Err(ContextError::Problem(format!(
                "the remote's main is at {}, which is not available locally even after fetching {}; fetch and push again",
                update.remote_oid, remote.name
            ))),
            Err(error) => Err(ContextError::Problem(error.to_string())),
        };
    }

    let branch = update.remote_branch().unwrap_or_default();
    let why_provisional = match github_repo_of(remote.url()) {
        GithubRemote::Unrecognized => {
            return Err(ContextError::Problem(format!(
                "{} names github.com in a form this hook does not read, so the open pull requests that decide what this update runs cannot be listed; use the git@github.com:OWNER/REPO or https://github.com/OWNER/REPO form, or push with --no-verify to skip this review entirely",
                remote.url()
            )));
        }
        GithubRemote::NotGithub => format!(
            "no open pull request, since {} is not a GitHub remote",
            remote.url()
        ),
        GithubRemote::Repository(repository) => {
            let pull_requests = list_pull_requests(flow, remote, &repository, branch)?;
            let mut contexts = Vec::new();
            for pull_request in pull_requests {
                let base_branch = &pull_request.base_branch;
                let states = target_states(flow, updates, base_branch).map_err(|problem| {
                    ContextError::Problem(format!(
                        "the base of pull request #{} into {base_branch} cannot be established: {problem}; push with --no-verify to skip this review entirely",
                        pull_request.number
                    ))
                })?;
                if states.len() > 1 {
                    flow.info(format!(
                        "{base_branch} is updated by this push too, so the run of pull request #{} may see either its current tip or the incoming revision as its base; both are reviewed.",
                        pull_request.number
                    ));
                }
                for (base, incoming) in states {
                    let kind = if incoming {
                        format!(
                            "pull request #{} into {base_branch}, the revision this push also writes to {base_branch}",
                            pull_request.number
                        )
                    } else {
                        format!(
                            "pull request #{} into {base_branch}, the tip of {base_branch} on {}",
                            pull_request.number, remote.name
                        )
                    };
                    let source = ContextSource::PullRequest {
                        number: pull_request.number,
                        base_branch: base_branch.clone(),
                        incoming,
                    };
                    contexts.push((context(base, source), kind));
                }
            }
            if !contexts.is_empty() {
                review.starts_run = true;
                return Ok(contexts);
            }
            format!("no open pull request from {branch} on {repository}")
        }
    };

    let states = target_states(flow, updates, "main").map_err(|problem| {
        ContextError::Problem(format!(
            "this update triggers no run now, and the provisional plan against the remote's main cannot be resolved: {problem}"
        ))
    })?;
    Ok(states
        .into_iter()
        .map(|(base, incoming)| {
            let kind = if incoming {
                format!("provisional: {why_provisional}; main is updated by this push too, and a pull request opened against it once that lands will run this plan")
            } else {
                format!("provisional: {why_provisional}; a pull request opened against main before main advances will run this plan")
            };
            (context(base, ContextSource::Provisional { incoming }), kind)
        })
        .collect())
}

fn list_pull_requests(
    flow: &mut Flow<'_, '_>,
    remote: &Remote,
    repository: &str,
    branch: &str,
) -> Result<Vec<super::PullRequest>, ContextError> {
    let listed = flow.session.list_pull_requests(repository, branch);
    flow.interruption()?;
    let completed = match listed {
        Ok(completed) => completed,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Err(ContextError::Problem(format!(
                "{} is a GitHub remote, so the open pull requests from {branch} decide what this update runs, but `gh` is not installed; install it, or push with --no-verify to skip this review entirely",
                remote.url()
            )));
        }
        Err(error) => {
            return Err(ContextError::Problem(format!(
                "could not list the open pull requests from {branch} on {repository}: {error}; push with --no-verify to skip this review entirely"
            )));
        }
    };
    if !completed.success() {
        let stderr = String::from_utf8_lossy(&completed.stderr).replace(['\r', '\n'], " ");
        return Err(ContextError::Problem(format!(
            "could not list the open pull requests from {branch} on {repository}: `gh pr list` failed with: {}; fix that (usually `gh auth login`), or push with --no-verify to skip this review entirely",
            stderr.trim()
        )));
    }
    parse_pull_requests(&completed.stdout, "`gh pr list` output").map_err(|error| {
        ContextError::Problem(format!(
            "`gh pr list` returned something ci-push could not read for {branch} on {repository}: {error}"
        ))
    })
}

/// The base states a run into `branch` can see, the remote's current tip
/// first, then (`true`) this push's own distinct revision of `branch`. A
/// push deleting `branch` leaves no state this hook can vouch for: the run
/// may fire against the old tip before the deletion lands, and has no base
/// afterwards.
fn target_states(
    flow: &mut Flow<'_, '_>,
    updates: &[RefUpdate],
    branch: &str,
) -> Result<Vec<(ObjectId, bool)>, String> {
    let destination = format!("refs/heads/{branch}");
    let incoming = updates.iter().find(|update| update.remote_ref == destination);
    if incoming.is_some_and(|update| update.local_oid.is_null()) {
        return Err(format!(
            "this push also deletes {branch} ({destination}), so a run into it may fire against the old tip before the deletion lands and has no base at all afterwards"
        ));
    }
    let tip = flow.session.remote_tip(branch);
    if flow.session.cancelled().is_some() {
        return Err("the push was interrupted".to_owned());
    }
    let mut states = Vec::new();
    match tip {
        Ok(tip) => states.push((tip, false)),
        // A branch this same push creates has no current tip to review.
        Err(_) if incoming.is_some_and(|update| update.remote_oid.is_null()) => {}
        Err(error) => return Err(error.to_string()),
    }
    if let Some(incoming) = incoming {
        if states.first().is_none_or(|(tip, _)| *tip != incoming.local_oid) {
            states.push((incoming.local_oid, true));
        }
    }
    Ok(states)
}

/// One context: plan (or take the commit's list), verify, apply, render, and
/// check constraints; for HEAD's first context, also capture its plans.
fn review_context(
    flow: &mut Flow<'_, '_>,
    review: &mut PushReview,
    remote: &Remote,
    context: &ReviewContext,
    target: &Target<'_>,
    staging: &Path,
) -> Result<(), BlockReason> {
    let entry = flow.report.outcome.reviews.len();
    flow.report.outcome.reviews.push(ContextReview {
        context: context.clone(),
        trigger: target.trigger,
        tree: target.tree,
        branches: target.branches.to_vec(),
        status: ReviewStatus::Blocked,
    });
    let base = context.base;
    let base_text = if base.is_null() { base.to_string() } else { short(base) };
    flow.info(format!(
        "Comparison base for {}: {base_text} ({})",
        short(target.trigger),
        target.kind
    ));
    let directory = staging.join(format!("context-{}", entry + 1));
    let blocked = |problem: String| BlockReason::Review {
        update: Some(target.label.to_owned()),
        problem,
    };
    std::fs::create_dir_all(&directory)
        .map_err(|error| blocked(format!("cannot create {}: {error}", directory.display())))?;
    let files = ContextFiles::new(&directory);
    let (selection, today) = match target.list {
        Some(list) => {
            if !review.lists.iter().any(|known| known.commit == list.commit) {
                review.lists.push(list.clone());
            }
            (String::from_utf8_lossy(&list.plan).into_owned(), list.today)
        }
        None => {
            let today = planner::policy_date(flow.session.policy_today());
            let selection = plan_context(flow, review.keeps_lists, base, context, target, &files, today)?;
            if review.keeps_lists {
                if let Some(why) = (target.tree == TreeSource::Checkout).then(|| checkout_departure(flow, target.trigger)).flatten() {
                    return Err(blocked(format!("the list of tests may hold an edit made while it was computed ({why}); push again")));
                }
                review.lists.push(ReviewedList {
                    commit: target.trigger,
                    base,
                    plan: selection.clone().into_bytes(),
                    today,
                    stored: false,
                });
            }
            (selection, today)
        }
    };
    write(&files.raw_plan, selection.as_bytes()).map_err(blocked)?;
    let checkout = flow.session.root().to_path_buf();
    let unverified = |detail: String| {
        blocked(format!(
            "published evidence could not be verified against the resolved plan of {}: {detail}",
            short(target.trigger)
        ))
    };
    let unapplied = |detail: String| {
        blocked(format!(
            "the verified evidence could not be applied to the resolved plan of {}: {detail}",
            short(target.trigger)
        ))
    };
    let mut failed_before = BTreeMap::new();
    let reviewed = match flow.bucket.authority() {
        Authority::Notes => {
            let verify: Vec<OsString> = vec![
                target.root.join("scripts").join("ci").join("local_evidence.py").into(),
                "verify".into(),
                "--cells".into(),
                "--plan".into(),
                files.raw_plan.clone().into(),
                "--base".into(),
                base.to_string().into(),
                "--head".into(),
                target.trigger.to_string().into(),
                "--rejections".into(),
                files.rejected.clone().into(),
            ];
            let accepted = flow
                .helper(&checkout, &verify)
                .map_err(|error| error.block(unverified))?;
            let rejections = std::fs::read(&files.rejected)
                .map_err(|error| unverified(format!("cannot read {}: {error}", files.rejected.display())))?;
            carried(flow, &selection, accepted.stdout, rejections, today).map_err(unapplied)?
        }
        // Both announced once when the review began.
        Authority::Paused => carried(flow, &selection, NO_ACCEPTED.into(), NO_REJECTIONS.into(), today).map_err(unapplied)?,
        Authority::R2 if !flow.bucket.activation().credit() => {
            carried(flow, &selection, NO_ACCEPTED.into(), NO_REJECTIONS.into(), today).map_err(unapplied)?
        }
        Authority::R2 => {
            let scope = reader_scope(review, context, target);
            verify_in_bucket(flow, &selection, review.keeps_lists.then_some(&mut failed_before), target.trigger, scope, today, &unverified, &unapplied)?
        }
    };

    let refuse = |refusal: String| BlockReason::Constraint {
        update: target.label.to_owned(),
        refusals: vec![refusal],
    };
    let plan = canonical_plan(&reviewed.plan).into_bytes();
    write(&files.review_plan, &plan).map_err(|problem| refuse(format!("the reviewed plan cannot be kept: {problem}")))?;
    match flow.session.render_plan(&plan) {
        Ok(rendered) => flow.info(rendered),
        Err(error) => flow.info(format!("(the resolved plan could not be rendered: {error})")),
    }
    let document = files.review_plan.display().to_string();
    parse_resolved_plan(&plan, &document).map_err(|error| refuse(error.to_string()))?;
    let started = review.keeps_lists.then(|| started_environments(&reviewed.plan, context.event));
    check_constraints(flow, remote.url(), target.branches, target.label, &plan, &document, started.as_ref())?;

    if target.trigger == review.head && target.first_of_update && review.first.is_none() {
        review.first = Some(FirstContext {
            base,
            raw_plan: files.raw_plan.clone(),
            review_plan: files.review_plan.clone(),
            branch: target.branches[0].clone(),
            event: context.event,
            scope: Scope::Branch { digest: branch_digest(bucket::context().repository_id, &target.branches[0]) },
            failed_before,
        });
    }
    flow.report.outcome.reviews[entry].status = ReviewStatus::Passed;
    Ok(())
}

/// `--plan-generation` only when the activation selects a generation other
/// than the planner's default, so a legacy push hands the planner exactly
/// the arguments it had before. The overlay gets the same generation and
/// refuses a carried plan of another.
fn generation_arguments(flow: &Flow<'_, '_>) -> Vec<String> {
    match plan_generation(flow) {
        None => Vec::new(),
        Some(generation) => vec!["--plan-generation".into(), generation.to_string()],
    }
}

fn plan_generation(flow: &Flow<'_, '_>) -> Option<u32> {
    let generation = flow.bucket.activation().plan_generation();
    (generation != evidence_client::contracts::RESOLVED_PLAN_SCHEMA_VERSION).then_some(generation)
}

/// The planner's canonical plan of the pushed revision's committed tree
/// against `base`, before any evidence: of the systems the update's event
/// starts, or `for_every_system`.
fn plan_context(
    flow: &mut Flow<'_, '_>,
    for_every_system: bool,
    base: ObjectId,
    context: &ReviewContext,
    target: &Target<'_>,
    files: &ContextFiles,
    today: PolicyDate,
) -> Result<String, BlockReason> {
    let base_text = if base.is_null() { base.to_string() } else { short(base) };
    let blocked = |problem: String| BlockReason::Review {
        update: Some(target.label.to_owned()),
        problem,
    };
    let unresolved = |detail: String| {
        blocked(format!(
            "the planner could not resolve the committed scope of {} against {base_text}: {detail}",
            short(target.trigger)
        ))
    };

    // Execution constraints bind the trigger, not the gates, so they are
    // decided from the plan CI would resolve for this revision, never from
    // a selection override. The store is kept out of the planner so that the
    // check below is the single decision point: a cell the planner had
    // already resolved to `prohibited` would no longer show as executing.
    let mut argv: Vec<String> = vec![
        "--event".into(),
        // A list is the same whichever event reads it.
        if for_every_system { TriggerEvent::PullRequest } else { context.event }.as_str().into(),
        "--base".into(),
        base.to_string(),
        "--head".into(),
        target.trigger.to_string(),
    ];
    if for_every_system {
        argv.push("--all-environments".into());
    }
    argv.extend(generation_arguments(flow));
    if base.is_null() {
        argv.push("--all".into());
    } else {
        let arguments = flow.session.arguments_file(base, target.trigger).map_err(|error| {
            blocked(format!(
                "cannot compare {base} with {} to plan its committed scope: {error}",
                target.trigger
            ))
        })?;
        std::fs::write(&files.arguments, arguments)
            .map_err(|error| blocked(format!("cannot write {}: {error}", files.arguments.display())))?;
        argv.extend(["--arguments-file".into(), planner::path_argument(&files.arguments)]);
    }
    let request = planner::select_request(&argv, today).map_err(|error| unresolved(error.to_string()))?;
    let root = planner::planned_root(target.root);
    let selected = flow.session.select_scope(&root, &request);
    flow.interruption()?;
    let outcome = selected.map_err(|error| unresolved(error.to_string()))?;
    if !outcome.diagnostics.is_empty() {
        flow.say(super::Diagnostic::HelperOutput(outcome.diagnostics.join("\n")));
    }
    Ok(canonical_plan(&outcome.plan))
}

/// The plan with `accepted` and `rejections` (the verifier projections, as
/// `local_evidence.py verify` prints them) applied.
fn carried(
    flow: &Flow<'_, '_>,
    selection: &str,
    accepted: Vec<u8>,
    rejections: Vec<u8>,
    today: PolicyDate,
) -> Result<Outcome, String> {
    ci_planner::apply_carried_evidence(&ApplyRequest {
        today: Some(today),
        plan: selection.as_bytes().to_vec(),
        accepted_cells: Some(accepted),
        evidence_rejections: Some(rejections),
        plan_generation: plan_generation(flow),
        resolved_plan: true,
        ..ApplyRequest::default()
    })
    .map_err(|error| error.to_string())
}

/// The staging files of one context.
struct ContextFiles {
    arguments: PathBuf,
    raw_plan: PathBuf,
    rejected: PathBuf,
    review_plan: PathBuf,
}

impl ContextFiles {
    fn new(directory: &Path) -> Self {
        ContextFiles {
            arguments: directory.join("arguments"),
            raw_plan: directory.join("plan.json"),
            rejected: directory.join("rejected.json"),
            review_plan: directory.join("review.json"),
        }
    }
}

/// The bucket scopes a context's evidence is read from: `main`, plus the
/// pushed branch's scope when the remote is this repository and the branch
/// is not `main` itself.
fn reader_scope(review: &PushReview, context: &ReviewContext, target: &Target<'_>) -> Scope {
    let branch = &target.branches[0];
    if context.event == TriggerEvent::Push || !review.this_repository || branch == "main" {
        Scope::Main
    } else {
        Scope::Branch {
            digest: branch_digest(bucket::context().repository_id, branch),
        }
    }
}

/// Decides every cell of the context's selection in the bucket and applies
/// the decisions bound to it (`ci_planner::decisions`). Input the client
/// cannot evaluate blocks the review; any other failure to read is an
/// outage, which reuses nothing and leaves every cell scheduled.
#[allow(clippy::too_many_arguments)]
pub(super) fn verify_in_bucket(
    flow: &mut Flow<'_, '_>,
    selection: &str,
    failed_before: Option<&mut BTreeMap<CellKey, Vec<String>>>,
    trigger: ObjectId,
    scope: Scope,
    today: PolicyDate,
    unverified: &dyn Fn(String) -> BlockReason,
    unapplied: &dyn Fn(String) -> BlockReason,
) -> Result<Outcome, BlockReason> {
    let label = scope.label();
    let bound = ci_planner::validate_selection(selection.as_bytes(), today)
        .map_err(|error| unverified(error.to_string()))?;
    // Both halves of the binding are made here, so the selection's own bytes
    // identify it.
    let verification = VerificationContext {
        repository: bucket::context(),
        scope,
        head: evidence_client::git_inputs::ObjectId(trigger.to_string()),
        context_digest: identity(selection),
    };
    let failure: RefCell<Option<EvidenceError>> = RefCell::new(None);
    let failed_before = RefCell::new(failed_before);
    let verified = {
        let parts = RefCell::new((&mut flow.bucket, &mut *flow.session));
        let verifier = |request: &VerificationRequest| {
            let mut parts = parts.borrow_mut();
            let (bucket, session) = &mut *parts;
            let mut result = bucket.evaluate(&mut **session, request).map_err(|error| {
                let text = error.to_string();
                *failure.borrow_mut() = Some(error);
                EvidenceError::Unavailable(text)
            })?;
            if let (Some(failed_before), Some(environment)) = (failed_before.borrow_mut().as_deref_mut(), session.environment()) {
                *failed_before = reopen_failures(&mut result, &environment);
            }
            Ok(result)
        };
        ci_planner::verify_selection(&bound, &verification, &verifier)
    };
    flow.interruption()?;
    let decisions = match (verified, failure.into_inner()) {
        (Ok(decisions), _) => decisions,
        (Err(_), Some(EvidenceError::InvalidInput(problem))) => return Err(unverified(problem)),
        (Err(_), Some(error)) => {
            flow.say(super::Diagnostic::Advisory(format!(
                "Evidence could not be read ({error}); no cell is reused, so every planned cell of {} is scheduled.",
                short(trigger)
            )));
            return carried(flow, selection, NO_ACCEPTED.into(), NO_REJECTIONS.into(), today).map_err(unapplied);
        }
        (Err(error), None) => return Err(unverified(error.to_string())),
    };
    let result = decisions.result();
    flow.info(format!(
        "Stored evidence ({label}) covers {} of the {} planned cell(s) of {}.",
        result.accepted().count(),
        result.decisions.len(),
        short(trigger)
    ));
    ci_planner::apply_evidence(&bound, &verification, &decisions, today).map_err(|error| unapplied(error.to_string()))
}

/// Leaves open each entry of `environment` whose stored result is a failure:
/// only a pass closes one, so this machine runs it again instead of omitting
/// it as known to fail. The failure stays attached to the planned cell.
/// Returns those entries, and the ones with a pass and a failure nothing
/// orders, with the results found.
fn reopen_failures(result: &mut VerificationResult, environment: &str) -> BTreeMap<CellKey, Vec<String>> {
    let mut found = BTreeMap::new();
    for (cell, blocking) in result.blocking_evidence.iter_mut().filter(|(cell, _)| cell.environment == environment) {
        if blocking.kind == BlockingKind::Failure {
            blocking.kind = BlockingKind::Conflict;
            result.known_failures.remove(cell);
            result.failures.remove(cell);
            result.conflicts.insert(cell.clone());
        }
        found.insert(cell.clone(), blocking.references.iter().map(|reference| reference.identifier.clone()).collect());
    }
    found
}

/// The projections of a verification that reused nothing, as the Python
/// verifier prints them.
const NO_ACCEPTED: &str = "[]\n";
const NO_REJECTIONS: &str = "[]";

pub(super) fn write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    std::fs::write(path, bytes).map_err(|error| format!("cannot write {}: {error}", path.display()))
}

/// Refuses the context when a recorded constraint is unsatisfied by its
/// evidence-applied plan, matched under the remote's URL and every name in
/// `branches`; `label` names what is refused. Only cells of the `started`
/// systems count, when given. A store or plan that cannot be read refuses it too.
pub(super) fn check_constraints(
    flow: &mut Flow<'_, '_>,
    url: &str,
    branches: &[String],
    label: &str,
    plan: &[u8],
    document: &str,
    started: Option<&BTreeSet<String>>,
) -> Result<(), BlockReason> {
    let refuse = |refusals: Vec<String>| BlockReason::Constraint {
        update: label.to_owned(),
        refusals,
    };
    let variable = flow.session.variable(constraints::ENVIRONMENT_VARIABLE);
    let home = flow.session.home();
    let explicit = variable.as_deref().filter(|value| !value.is_empty());
    let directory = match (&home, explicit) {
        (_, Some(_)) | (Some(_), None) => constraints::resolve_directory(
            home.as_deref().unwrap_or(Path::new("")),
            url,
            None,
            explicit,
        ),
        (None, None) => {
            return Err(refuse(vec![format!(
                "no home directory is known, so the constraint store cannot be located; set {}",
                constraints::ENVIRONMENT_VARIABLE
            )]));
        }
    };
    let records = constraints::load(&directory)
        .map_err(|error| refuse(vec![format!("ci-constraints: {error}")]))?;
    let mut cells = super::parse_constraint_plan(plan, document)
        .map_err(|error| refuse(vec![format!("ci-constraints: {error}")]))?;
    if let Some(started) = started {
        cells.retain(|cell| started.contains(&cell.environment));
    }
    let selection = constraints::select(records, url, branches, flow.session.today());
    for expired in &selection.expired {
        flow.info(format!(
            "ci-constraints: ignoring expired constraint — {}",
            expired.describe()
        ));
    }
    let mut binding = selection.active;
    binding.extend(selection.malformed);
    let refusals: Vec<String> = constraints::unsatisfied(&binding, Some(&cells))
        .into_iter()
        .map(constraints::Constraint::describe)
        .collect();
    if refusals.is_empty() {
        Ok(())
    } else {
        Err(refuse(refusals))
    }
}

/// Stores the list of every pushed commit that had none. A list that cannot
/// be stored blocks the push: nothing after it would know what to test.
pub(super) fn store_lists(flow: &mut Flow<'_, '_>, review: &PushReview) -> Result<(), BlockReason> {
    for list in &review.lists {
        let commit = short(list.commit);
        if !list.stored {
            flow.bucket.store_list(&mut *flow.session, &list.plan, list.today).map_err(|error| BlockReason::NotStored {
                problem: format!("the list of tests of {commit} could not be stored: {error}."),
            })?;
            flow.info(format!("Stored the list of tests of {commit} (compared with {}).", short(list.base)));
        }
        flow.report.outcome.lists.push(CommitList { commit: list.commit, base: list.base, computed: !list.stored });
    }
    Ok(())
}

/// The systems whose cells a run of `event` starts, by the events each one's
/// record in `plan` names; a record without any is started by every event.
fn started_environments(plan: &Json, event: TriggerEvent) -> BTreeSet<String> {
    let records = plan.as_object().and_then(|plan| plan.get("environments")).and_then(Json::as_array).unwrap_or_default();
    records
        .iter()
        .filter_map(Json::as_object)
        .filter(|record| {
            record
                .get("events")
                .and_then(Json::as_array)
                .is_none_or(|events| events.iter().any(|name| name.as_str() == Some(event.as_str())))
        })
        .filter_map(|record| record.get("name").and_then(Json::as_str).map(str::to_owned))
        .collect()
}
