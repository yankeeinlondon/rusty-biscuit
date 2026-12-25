//! Whole-run reuse after a merge: the port of `reuse_validation.py`'s
//! `receipt_name`, `find_validation`, `check_validation`, and
//! `pending_waiter`.
//!
//! A push to `main` may reuse the pull request's whole CI run only when the
//! run tested the same tree against the same integration base. The receipt
//! is a workflow artifact whose name is the versioned identity
//! (`ci-validation-v1-<tree>-<base>-<head>`), so discovery reads the GitHub
//! Actions API through the injected [`ActionsApi`]; R2 holds no receipt,
//! because the run's own artifact is the proof and nothing about it is per
//! cell. A merge whose pull-request run is still going may wait for it, at
//! most [`REUSE_WAIT`], through an injected [`Waiter`]; any doubt runs
//! normal CI. See `evidence-client/docs/anchors.md#whole-run-reuse`.

use std::sync::Arc;
use std::time::{Duration, SystemTime};

use async_trait::async_trait;

use crate::canonical::{Json, Object};
use crate::client::Clock;
use crate::error::EvidenceError;
use crate::git_inputs::ObjectId;
use crate::storage::r2::Sleeper;

/// The longest a push waits for its pull request's unfinished run.
pub const REUSE_WAIT: Duration = Duration::from_secs(90 * 60);
/// How long one wait sleeps before the run is looked up again.
pub const POLL_INTERVAL: Duration = Duration::from_secs(60);

const ZERO: &str = "0000000000000000000000000000000000000000";

/// `ci-validation-v1-<tree>-<base>-<head>`, the artifact a successful pull
/// request run uploads.
///
/// # Errors
///
/// `InvalidInput` unless all three are full lowercase Git object IDs.
pub fn receipt_name(tree: &str, base: &str, head: &str) -> Result<String, EvidenceError> {
    let full = |sha: &str| sha.len() == 40 && sha.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'));
    if ![tree, base, head].into_iter().all(full) {
        return Err(EvidenceError::InvalidInput("receipt requires full Git object IDs".to_owned()));
    }
    Ok(format!("ci-validation-v1-{tree}-{base}-{head}"))
}

/// Read access to the GitHub REST API: `endpoint` is the path and query
/// after the API root, as `gh api` takes it.
#[async_trait]
pub trait ActionsApi: Send + Sync {
    async fn get(&self, endpoint: &str) -> Result<Json, EvidenceError>;
}

/// The bounded wait for an unfinished run: `true` after waiting one poll
/// interval, `false` once the budget is spent.
#[async_trait]
pub trait Waiter: Send {
    async fn wait(&mut self) -> bool;
}

/// Never waits: an unfinished run means normal CI.
pub struct NoWait;

#[async_trait]
impl Waiter for NoWait {
    async fn wait(&mut self) -> bool {
        false
    }
}

/// `pending_waiter`: sleeps at most `interval` at a time until `budget`
/// past its creation has elapsed on the injected clock.
pub struct BoundedWait {
    clock: Arc<dyn Clock>,
    sleep: Sleeper,
    deadline: SystemTime,
    interval: Duration,
}

impl BoundedWait {
    pub fn new(clock: Arc<dyn Clock>, sleep: Sleeper, budget: Duration, interval: Duration) -> Self {
        let deadline = clock.now() + budget;
        Self { clock, sleep, deadline, interval }
    }

    /// [`REUSE_WAIT`] in [`POLL_INTERVAL`] steps.
    pub fn standard(clock: Arc<dyn Clock>, sleep: Sleeper) -> Self {
        Self::new(clock, sleep, REUSE_WAIT, POLL_INTERVAL)
    }
}

#[async_trait]
impl Waiter for BoundedWait {
    async fn wait(&mut self) -> bool {
        let remaining = match self.deadline.duration_since(self.clock.now()) {
            Ok(remaining) if !remaining.is_zero() => remaining,
            _ => return false,
        };
        (self.sleep)(self.interval.min(remaining)).await;
        true
    }
}

/// Reads `HEAD` and `HEAD^{tree}` of the checkout being decided.
#[async_trait]
pub trait CheckoutRevisions: Send + Sync {
    /// The object `spelling` (`HEAD` or `HEAD^{tree}`) names.
    async fn revision(&self, spelling: &str) -> Result<ObjectId, EvidenceError>;
}

/// Why a push does or does not reuse its pull request's run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReuseReason {
    Matched,
    NewBranch,
    Unfinished,
    NoReceipt,
    NotPushToMain,
    CheckoutMismatch,
    Unverifiable,
}

impl ReuseReason {
    /// The sentence the workflow summary shows, as the Python wrote it.
    pub fn message(self) -> &'static str {
        match self {
            Self::Matched => "The tested PR tree and integration base match this push.",
            Self::NewBranch => "A new main branch requires normal CI.",
            Self::Unfinished => "The latest PR CI run has not completed successfully.",
            Self::NoReceipt => "No successful PR validation receipt matches this push.",
            Self::NotPushToMain => "PR and manual runs always perform normal CI.",
            Self::CheckoutMismatch => "The checkout does not match the pushed commit.",
            Self::Unverifiable => "Validation evidence could not be verified; running normal CI.",
        }
    }
}

/// The decision: the run to reuse, when there is one, and why.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Validation {
    pub run_id: Option<u64>,
    pub reason: ReuseReason,
}

impl Validation {
    fn normal(reason: ReuseReason) -> Self {
        Self { run_id: None, reason }
    }
}

fn malformed(endpoint: &str, detail: &str) -> EvidenceError {
    EvidenceError::Malformed { key: endpoint.to_owned(), reason: detail.to_owned() }
}

fn object<'a>(value: &'a Json, endpoint: &str, what: &str) -> Result<&'a Object, EvidenceError> {
    value.as_object().ok_or_else(|| malformed(endpoint, &format!("{what} is not an object")))
}

fn field<'a>(value: &'a Json, name: &str, endpoint: &str) -> Result<&'a Json, EvidenceError> {
    object(value, endpoint, "a response member")?
        .get(name)
        .ok_or_else(|| malformed(endpoint, &format!("has no '{name}'")))
}

fn list<'a>(value: &'a Json, endpoint: &str, what: &str) -> Result<&'a [Json], EvidenceError> {
    value.as_array().ok_or_else(|| malformed(endpoint, &format!("{what} is not a list")))
}

/// Python truthiness of `dict.get(name)`.
fn truthy(value: Option<&Json>) -> bool {
    match value {
        None | Some(Json::Null) | Some(Json::Bool(false)) => false,
        Some(Json::String(text)) => !text.is_empty(),
        Some(Json::Number(number)) => number.as_f64() != 0.0,
        Some(Json::Array(items)) => !items.is_empty(),
        Some(Json::Object(members)) => !members.is_empty(),
        Some(Json::Bool(true)) => true,
    }
}

fn get<'a>(value: &'a Json, name: &str) -> Option<&'a Json> {
    value.as_object().and_then(|object| object.get(name))
}

/// `int(run["id"])`: an integer, or a string of digits.
fn run_id(run: &Json, endpoint: &str) -> Result<u64, EvidenceError> {
    let id = field(run, "id", endpoint)?;
    if let Some(id) = id.as_u64() {
        return Ok(id);
    }
    match id.as_str().map(|text| text.trim().parse::<u64>()) {
        Some(Ok(id)) => Ok(id),
        _ => Err(malformed(endpoint, "a run id is not an integer")),
    }
}

/// `find_validation`: the pull request run whose receipt matches this push.
///
/// Up to three pull requests associated with `sha` are considered; each
/// must be merged into this repository's `main` with `sha` as its merge
/// commit. Only that pull request's newest run of `ci.yml` counts, so an
/// older green run never outlives a newer failure. While that run is
/// unfinished, `wait` decides whether to look again.
///
/// # Errors
///
/// `InvalidInput` when `sha`, `before`, `tree`, or a pull request head is
/// not a full Git object ID; `Malformed` for an API answer missing a field
/// the decision reads; the API's own errors.
pub async fn find_validation(
    repo: &str,
    sha: &str,
    before: &str,
    tree: &str,
    api: &dyn ActionsApi,
    wait: &mut dyn Waiter,
) -> Result<Validation, EvidenceError> {
    receipt_name(tree, before, sha)?;
    if before == ZERO {
        return Ok(Validation::normal(ReuseReason::NewBranch));
    }
    let root = format!("repos/{repo}");
    let endpoint = format!("{root}/commits/{sha}/pulls?per_page=100");
    let pulls = api.get(&endpoint).await?;
    for pull in list(&pulls, &endpoint, "the pull request list")?.iter().take(3) {
        let merged = truthy(get(pull, "merged_at"));
        if !merged || get(pull, "merge_commit_sha").and_then(Json::as_str) != Some(sha) {
            continue;
        }
        let base = field(pull, "base", &endpoint)?;
        if field(base, "ref", &endpoint)?.as_str() != Some("main") {
            continue;
        }
        if field(field(base, "repo", &endpoint)?, "full_name", &endpoint)?.as_str() != Some(repo) {
            continue;
        }
        let head = field(field(pull, "head", &endpoint)?, "sha", &endpoint)?
            .as_str()
            .ok_or_else(|| EvidenceError::InvalidInput("receipt requires full Git object IDs".to_owned()))?;
        let expected = receipt_name(tree, before, head)?;
        let runs_endpoint =
            format!("{root}/actions/workflows/ci.yml/runs?event=pull_request&head_sha={head}&per_page=20");
        let latest = loop {
            let answer = api.get(&runs_endpoint).await?;
            let runs = list(field(&answer, "workflow_runs", &runs_endpoint)?, &runs_endpoint, "workflow_runs")?;
            let mut newest: Option<(u64, &Json)> = None;
            for run in runs {
                let candidate = get(run, "event").and_then(Json::as_str) == Some("pull_request")
                    && get(run, "path").and_then(Json::as_str) == Some(".github/workflows/ci.yml")
                    && get(run, "head_sha").and_then(Json::as_str) == Some(head)
                    && field(field(run, "repository", &runs_endpoint)?, "full_name", &runs_endpoint)?.as_str()
                        == Some(repo);
                if candidate {
                    let id = run_id(run, &runs_endpoint)?;
                    if newest.is_none_or(|(best, _)| id > best) {
                        newest = Some((id, run));
                    }
                }
            }
            let Some((_, run)) = newest else { break None };
            if get(run, "status").and_then(Json::as_str) == Some("completed") || !wait.wait().await {
                break Some(run.clone());
            }
        };
        let Some(run) = latest else { continue };
        if get(&run, "status").and_then(Json::as_str) != Some("completed")
            || get(&run, "conclusion").and_then(Json::as_str) != Some("success")
        {
            return Ok(Validation::normal(ReuseReason::Unfinished));
        }
        let id = run_id(&run, &runs_endpoint)?;
        let artifacts_endpoint = format!("{root}/actions/runs/{id}/artifacts?name={expected}&per_page=100");
        let answer = api.get(&artifacts_endpoint).await?;
        let artifacts = list(field(&answer, "artifacts", &artifacts_endpoint)?, &artifacts_endpoint, "artifacts")?;
        let live = artifacts.iter().any(|artifact| {
            get(artifact, "name").and_then(Json::as_str) == Some(expected.as_str())
                && get(artifact, "expired") == Some(&Json::Bool(false))
        });
        if live {
            return Ok(Validation { run_id: Some(id), reason: ReuseReason::Matched });
        }
    }
    Ok(Validation::normal(ReuseReason::NoReceipt))
}

/// `check_validation`: only a push to `refs/heads/main` whose checkout is
/// the pushed commit may reuse a run, and any error (missing permissions,
/// rate limits, timeouts, malformed answers, unreadable Git objects, an
/// event without `before`) runs normal CI rather than skipping it.
///
/// `before` is the push event's `before`, `None` when the event has none.
#[allow(clippy::too_many_arguments)]
pub async fn check_validation(
    event_name: &str,
    git_ref: &str,
    before: Option<&str>,
    repo: &str,
    sha: &str,
    checkout: &dyn CheckoutRevisions,
    api: &dyn ActionsApi,
    wait: &mut dyn Waiter,
) -> Validation {
    if event_name != "push" || git_ref != "refs/heads/main" {
        return Validation::normal(ReuseReason::NotPushToMain);
    }
    let decided = async {
        if checkout.revision("HEAD").await?.0 != sha {
            return Ok(Validation::normal(ReuseReason::CheckoutMismatch));
        }
        let before = before.ok_or_else(|| EvidenceError::InvalidInput("the push event has no before".to_owned()))?;
        let tree = checkout.revision("HEAD^{tree}").await?;
        find_validation(repo, sha, before, &tree.0, api, wait).await
    };
    decided.await.unwrap_or(Validation::normal(ReuseReason::Unverifiable))
}
