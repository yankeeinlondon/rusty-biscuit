//! The read-only release comparison: whether a pull request or an admitted
//! `main` commit is the release App's draft, landed exactly as recorded.
//!
//! The answer rests only on live forge facts, the immutable
//! `release-proposal` record, and committed Git objects. Branch names, PR
//! bodies, labels, and event payload text supply no provenance. See
//! `evidence-client/docs/release.md#release-comparison`.

use std::path::PathBuf;
use std::time::Duration;

use async_trait::async_trait;
use serde_json::{Map, Value};

use crate::git_inputs::{GitObjects, ObjectId};
use crate::promotion::PullRequestFacts;
use crate::storage::ObjectStore;
use crate::{EvidenceError, RepositoryContext};

use super::ReleaseProposal;

/// The `schema_version` of the comparison document.
pub const COMPARISON_VERSION: u64 = 1;
/// The waits before each re-read of a pull request's missing record: the
/// App opens the draft before it records it.
pub const RECORD_RETRY_DELAYS: [Duration; 3] =
    [Duration::from_secs(2), Duration::from_secs(4), Duration::from_secs(8)];
/// The longest first-parent walk from main's tip; past it the answer is
/// unknown, never "not on main".
const FIRST_PARENT_BOUND: usize = 50_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ComparisonEvent {
    PullRequest,
    Push,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ComparisonOutcome {
    /// No pull request involved is authored by the release App.
    Ordinary,
    /// The App's recorded draft, unchanged in provenance and topology.
    Verified,
    /// An App pull request whose provenance could not be proven.
    Unavailable,
}

impl ComparisonOutcome {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Ordinary => "ordinary",
            Self::Verified => "verified",
            Self::Unavailable => "unavailable",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ComparisonReason {
    OrdinaryChange,
    Verified,
    RecordMissing,
    RecordInvalid,
    AssociationMismatch,
    StaleBase,
    TreeMismatch,
    ComparisonUnavailable,
}

impl ComparisonReason {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::OrdinaryChange => "ordinary-change",
            Self::Verified => "verified",
            Self::RecordMissing => "record-missing",
            Self::RecordInvalid => "record-invalid",
            Self::AssociationMismatch => "association-mismatch",
            Self::StaleBase => "stale-base",
            Self::TreeMismatch => "tree-mismatch",
            Self::ComparisonUnavailable => "comparison-unavailable",
        }
    }
}

/// A pull request author as the forge reports it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PullAuthor {
    pub login: String,
    pub id: u64,
    /// GitHub's `user.type`: `Bot` for an App's account.
    pub kind: String,
}

/// The live facts of one pull request the comparison needs beyond
/// [`PullRequestFacts`]. A repository GitHub no longer has reads as ID 0.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReleasePull {
    pub facts: PullRequestFacts,
    pub author: PullAuthor,
    /// `open` or `closed`.
    pub state: String,
    /// The bare base branch name, for example `main`.
    pub base_ref: String,
    pub base_sha: ObjectId,
    pub base_repository_id: u64,
}

/// One entry of the forge's commit-to-pull-request association.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AssociatedPull {
    pub number: u64,
    pub author_login: String,
}

/// The forge reads of a comparison.
#[async_trait]
pub trait ReleaseForge: Send + Sync {
    /// The numeric ID of the account `login`; `None` when there is none.
    async fn user_id(&self, login: &str) -> Result<Option<u64>, EvidenceError>;
    /// `None` when the forge has no such pull request.
    async fn release_pull(&self, number: u64) -> Result<Option<ReleasePull>, EvidenceError>;
    /// Every pull request the forge associates with `commit` (all pages).
    async fn commit_pulls(&self, commit: &ObjectId) -> Result<Vec<AssociatedPull>, EvidenceError>;
    /// The commit `refs/heads/main` names now.
    async fn main_tip(&self) -> Result<Option<ObjectId>, EvidenceError>;
}

/// Makes a pull request's head readable in the candidate's object database
/// when it is not already; the comparison reads the objects again after.
#[async_trait]
pub trait PullHeadFetch: Send + Sync {
    async fn fetch(&self, number: u64) -> Result<(), EvidenceError>;
}

/// Fetches nothing: a head absent from the objects stays absent.
pub struct NoFetch;

#[async_trait]
impl PullHeadFetch for NoFetch {
    async fn fetch(&self, _: u64) -> Result<(), EvidenceError> {
        Ok(())
    }
}

/// `git fetch --no-tags origin refs/pull/<n>/head` in a repository, never
/// prompting for credentials. The objects land; no ref is written.
pub struct GitFetch {
    pub repo: PathBuf,
}

#[async_trait]
impl PullHeadFetch for GitFetch {
    async fn fetch(&self, number: u64) -> Result<(), EvidenceError> {
        let output = std::process::Command::new("git")
            .arg("-C")
            .arg(&self.repo)
            .args(["fetch", "--quiet", "--no-tags", "origin", &format!("refs/pull/{number}/head")])
            .env("GIT_TERMINAL_PROMPT", "0")
            .stdin(std::process::Stdio::null())
            .output()
            .map_err(|error| EvidenceError::Unavailable(format!("git fetch of pull request {number}: {error}")))?;
        if output.status.success() {
            Ok(())
        } else {
            Err(EvidenceError::Unavailable(format!(
                "git fetch of pull request {number}: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            )))
        }
    }
}

/// Waits between record reads; tests inject one that only records.
#[async_trait]
pub trait Pause: Send + Sync {
    async fn pause(&self, delay: Duration);
}

pub struct TokioPause;

#[async_trait]
impl Pause for TokioPause {
    async fn pause(&self, delay: Duration) {
        tokio::time::sleep(delay).await;
    }
}

/// What to compare. `pr` is required for, and only read on, a pull request
/// event. `bot_login` is the release App's bot login (`name[bot]`).
#[derive(Clone, Debug)]
pub struct ComparisonRequest {
    pub event: ComparisonEvent,
    pub head: ObjectId,
    pub pr: Option<u64>,
    pub bot_login: Option<String>,
}

pub struct ComparisonServices<'a> {
    pub context: &'a RepositoryContext,
    /// Why no store could be built, if none could; only an App pull request
    /// reads it.
    pub store: Result<&'a dyn ObjectStore, &'a EvidenceError>,
    pub git: &'a dyn GitObjects,
    pub forge: &'a dyn ReleaseForge,
    pub fetch: &'a dyn PullHeadFetch,
    pub pause: &'a dyn Pause,
}

/// The comparison's answer. Only `verified` carries `base`, `base_tree`,
/// `head_tree`, and `packages`; `pr` is kept on every classified failure of
/// an identified pull request.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Comparison {
    pub head: ObjectId,
    pub outcome: ComparisonOutcome,
    pub reason: ComparisonReason,
    pub pr: Option<u64>,
    pub base: Option<ObjectId>,
    pub base_tree: Option<ObjectId>,
    pub head_tree: Option<ObjectId>,
    pub packages: Option<Vec<String>>,
    /// Why the answer is not `verified` or `ordinary`, for a diagnostic;
    /// never part of the document.
    pub warning: Option<String>,
}

impl Comparison {
    /// `unavailable` with reason `comparison-unavailable`: the answer is
    /// unknown.
    pub fn unknown(head: ObjectId, pr: Option<u64>, warning: String) -> Self {
        Draft { head, pr }.fail(ComparisonReason::ComparisonUnavailable, warning)
    }

    /// The output document: exactly the present fields.
    pub fn to_document(&self) -> Value {
        let mut document = Map::new();
        document.insert("schema_version".into(), Value::from(COMPARISON_VERSION));
        document.insert("head".into(), Value::from(self.head.0.clone()));
        document.insert("outcome".into(), Value::from(self.outcome.as_str()));
        document.insert("reason".into(), Value::from(self.reason.as_str()));
        if let Some(pr) = self.pr {
            document.insert("pr".into(), Value::from(pr));
        }
        for (name, value) in [("base", &self.base), ("base_tree", &self.base_tree), ("head_tree", &self.head_tree)] {
            if let Some(value) = value {
                document.insert(name.into(), Value::from(value.0.clone()));
            }
        }
        if let Some(packages) = &self.packages {
            document.insert("packages".into(), Value::from(packages.clone()));
        }
        Value::Object(document)
    }
}

struct Draft {
    head: ObjectId,
    pr: Option<u64>,
}

impl Draft {
    fn ordinary(&self) -> Comparison {
        Comparison {
            outcome: ComparisonOutcome::Ordinary,
            pr: None,
            ..self.unavailable(ComparisonReason::OrdinaryChange, None)
        }
    }

    fn unavailable(&self, reason: ComparisonReason, warning: Option<String>) -> Comparison {
        Comparison {
            head: self.head.clone(),
            outcome: ComparisonOutcome::Unavailable,
            reason,
            pr: self.pr,
            base: None,
            base_tree: None,
            head_tree: None,
            packages: None,
            warning,
        }
    }

    fn fail(&self, reason: ComparisonReason, why: impl Into<String>) -> Comparison {
        self.unavailable(reason, Some(why.into()))
    }
}

/// Compares `request` against live forge facts, the stored proposal, and
/// the Git objects. Never writes, and never fails: a forge, storage, or Git
/// error is `unavailable` with reason `comparison-unavailable`.
pub async fn compare(services: &ComparisonServices<'_>, request: &ComparisonRequest) -> Comparison {
    let pr = match request.event {
        ComparisonEvent::PullRequest => request.pr,
        ComparisonEvent::Push => None,
    };
    let mut draft = Draft { head: request.head.clone(), pr };
    match classify(services, request, &mut draft).await {
        Ok(comparison) => comparison,
        Err(error) => draft.unavailable(ComparisonReason::ComparisonUnavailable, Some(error.to_string())),
    }
}

async fn classify(
    services: &ComparisonServices<'_>, request: &ComparisonRequest, draft: &mut Draft,
) -> Result<Comparison, EvidenceError> {
    use ComparisonReason::{AssociationMismatch, ComparisonUnavailable, RecordInvalid, RecordMissing, StaleBase};
    let Some(login) = request.bot_login.as_deref().map(str::trim).filter(|login| !login.is_empty()) else {
        return Ok(draft.fail(ComparisonUnavailable, "RELEASE_APP_BOT_LOGIN is not set to the release App's bot login"));
    };
    let head = &request.head;
    let forge = services.forge;
    let bot = forge.user_id(login).await?
        .ok_or_else(|| EvidenceError::Unavailable(format!("GitHub has no account {login:?}")))?;
    let live = |number: u64| async move {
        forge.release_pull(number).await?
            .ok_or_else(|| EvidenceError::Unavailable(format!("GitHub has no pull request {number}")))
    };
    let pulls = match request.event {
        ComparisonEvent::PullRequest => {
            let number = request.pr
                .ok_or_else(|| EvidenceError::InvalidInput("a pull request comparison needs its number".into()))?;
            vec![live(number).await?]
        }
        ComparisonEvent::Push => {
            let mut pulls = Vec::new();
            for associated in forge.commit_pulls(head).await? {
                if associated.author_login == login {
                    pulls.push(live(associated.number).await?);
                }
            }
            pulls
        }
    };
    // The App is its exact account: login, numeric ID, and a Bot account.
    let authored: Vec<ReleasePull> = pulls
        .into_iter()
        .filter(|pull| pull.author.login == login && pull.author.id == bot && pull.author.kind == "Bot")
        .collect();
    if authored.is_empty() {
        return Ok(draft.ordinary());
    }
    let pull = match request.event {
        ComparisonEvent::PullRequest => authored.into_iter().next().expect("one pull request was fetched"),
        ComparisonEvent::Push => {
            let mut landed: Vec<&ReleasePull> =
                authored.iter().filter(|pull| pull.facts.merge_commit.as_ref() == Some(head)).collect();
            if landed.len() != 1 {
                if let [only] = authored.as_slice() {
                    draft.pr = Some(only.facts.number);
                }
                return Ok(draft.fail(AssociationMismatch, "no single merged App pull request landed this commit"));
            }
            landed.remove(0).clone()
        }
    };
    draft.pr = Some(pull.facts.number);
    let number = pull.facts.number;
    let canonical = services.context.repository_id;
    // An App pull request that fails these is still a release attempt: a
    // retargeted base fails provenance rather than reading as ordinary.
    if pull.base_ref != "main" || pull.base_repository_id != canonical || pull.facts.head_repository_id != canonical {
        return Ok(draft.fail(AssociationMismatch, "the pull request's base or repositories are not canonical main"));
    }
    if request.event == ComparisonEvent::PullRequest && (&pull.facts.head_sha != head || pull.state != "open") {
        return Ok(draft.fail(AssociationMismatch, "the event head is not the open pull request's live head"));
    }

    let store = match services.store {
        Ok(store) => store,
        Err(error) => return Ok(draft.fail(ComparisonUnavailable, format!("the evidence store: {error}"))),
    };
    let delays: &[Duration] =
        if request.event == ComparisonEvent::PullRequest { &RECORD_RETRY_DELAYS } else { &[] };
    let mut proposal = None;
    for attempt in 0..=delays.len() {
        if attempt > 0 {
            services.pause.pause(delays[attempt - 1]).await;
        }
        match ReleaseProposal::get(store, services.context, number).await {
            Ok(Some(found)) => {
                proposal = Some(found);
                break;
            }
            Ok(None) => {}
            Err(error @ (EvidenceError::Malformed { .. } | EvidenceError::IncompatibleVersion { .. }
                | EvidenceError::Integrity(_))) => return Ok(draft.fail(RecordInvalid, error.to_string())),
            Err(error) => return Err(error),
        }
    }
    let Some(proposal) = proposal else {
        return Ok(draft.fail(RecordMissing, format!("pull request {number} has no release proposal record")));
    };

    let git = services.git;
    let base = ObjectId(proposal.base.clone());
    if proposal.bot_id != bot || pull.facts.head_ref != format!("refs/heads/{}", proposal.branch) {
        return Ok(draft.fail(AssociationMismatch, "the record names another App account or branch"));
    }
    let base_tree = git.commit_tree(&base).await?
        .ok_or_else(|| EvidenceError::Unavailable(format!("the recorded base {} is not in the objects", base.0)))?;
    if base_tree.0 != proposal.base_tree {
        return Ok(draft.fail(AssociationMismatch, "the recorded base tree is not the base's tree"));
    }
    let pull_head = &pull.facts.head_sha;
    if git.commit_tree(pull_head).await?.is_none() {
        services.fetch.fetch(number).await?;
    }
    let pull_tree = git.commit_tree(pull_head).await?.ok_or_else(|| {
        EvidenceError::Unavailable(format!("the pull request head {} is not in the objects", pull_head.0))
    })?;
    // The draft may have been amended; its branch still has to fork at H.
    match git.is_ancestor(&base, pull_head).await? {
        Some(true) => {}
        Some(false) => return Ok(draft.fail(StaleBase, "the pull request head does not descend from the recorded base")),
        None => return Err(EvidenceError::Unavailable("the ancestry of the pull request head is unreadable".into())),
    }
    let tip = forge.main_tip().await?.ok_or_else(|| EvidenceError::Unavailable("main has no tip".into()))?;
    let head_tree = match request.event {
        ComparisonEvent::PullRequest => {
            if tip != base || pull.base_sha != base {
                return Ok(draft.fail(StaleBase, "main or the pull request's base has moved past the recorded base"));
            }
            pull_tree
        }
        ComparisonEvent::Push => match landed_topology(git, &tip, head, &base, pull_head, &pull_tree).await? {
            Ok(tree) => tree,
            Err((reason, why)) => return Ok(draft.fail(reason, why)),
        },
    };
    Ok(Comparison {
        head: head.clone(),
        outcome: ComparisonOutcome::Verified,
        reason: ComparisonReason::Verified,
        pr: Some(number),
        base: Some(base),
        base_tree: Some(base_tree),
        head_tree: Some(head_tree),
        packages: Some(proposal.packages),
        warning: None,
    })
}

type Refusal = (ComparisonReason, &'static str);

/// A's tree when A is on main's first-parent chain with H strictly below it
/// and the whole landed range H..A matches the pull request: a merge of H
/// and the head, one commit on H, or a one-for-one linear rebase.
async fn landed_topology(
    git: &dyn GitObjects, tip: &ObjectId, landed: &ObjectId, base: &ObjectId, pull_head: &ObjectId,
    pull_tree: &ObjectId,
) -> Result<Result<ObjectId, Refusal>, EvidenceError> {
    use ComparisonReason::{StaleBase, TreeMismatch};
    let Some(range) = first_parent_range(git, tip, landed, base).await? else {
        return Ok(Err((StaleBase, "the commit is not on main's first-parent chain above the recorded base")));
    };
    let head_tree = tree(git, landed).await?;
    if &head_tree != pull_tree {
        return Ok(Err((TreeMismatch, "the landed tree is not the pull request head's tree")));
    }
    let landed_parents = parents(git, landed).await?;
    if landed_parents == [base.clone()] || landed_parents == [base.clone(), pull_head.clone()] {
        return Ok(Ok(head_tree));
    }
    let mismatch = Err((TreeMismatch, "the landed range is not a one-for-one rebase of the pull request"));
    let mut proposed = Vec::new();
    let mut current = pull_head.clone();
    while &current != base {
        let mut next = parents(git, &current).await?;
        if proposed.len() >= range.len() || next.len() != 1 {
            return Ok(mismatch);
        }
        proposed.push(current);
        current = next.remove(0);
    }
    proposed.reverse();
    if proposed.len() != range.len() {
        return Ok(mismatch);
    }
    for (landed, proposed) in range.iter().zip(&proposed) {
        if parents(git, landed).await?.len() != 1 || tree(git, landed).await? != tree(git, proposed).await? {
            return Ok(mismatch);
        }
    }
    Ok(Ok(head_tree))
}

/// The first-parent commits after `base` up to and including `landed`,
/// oldest first; `None` when `landed` is not on `tip`'s first-parent chain
/// or `base` is not strictly below it there.
async fn first_parent_range(
    git: &dyn GitObjects, tip: &ObjectId, landed: &ObjectId, base: &ObjectId,
) -> Result<Option<Vec<ObjectId>>, EvidenceError> {
    let mut current = tip.clone();
    let mut range: Option<Vec<ObjectId>> = None;
    for _ in 0..FIRST_PARENT_BOUND {
        if let Some(range) = &mut range {
            if &current == base {
                range.reverse();
                return Ok(Some(std::mem::take(range)));
            }
            range.push(current.clone());
        } else if &current == landed {
            range = Some(vec![current.clone()]);
        }
        match parents(git, &current).await?.into_iter().next() {
            Some(parent) => current = parent,
            None => return Ok(None),
        }
    }
    Err(EvidenceError::Unavailable(format!("main's first-parent chain is longer than {FIRST_PARENT_BOUND} commits")))
}

async fn tree(git: &dyn GitObjects, commit: &ObjectId) -> Result<ObjectId, EvidenceError> {
    git.commit_tree(commit).await?
        .ok_or_else(|| EvidenceError::Unavailable(format!("the commit {} is not in the objects", commit.0)))
}

async fn parents(git: &dyn GitObjects, commit: &ObjectId) -> Result<Vec<ObjectId>, EvidenceError> {
    git.commit_parents(commit).await?
        .ok_or_else(|| EvidenceError::Unavailable(format!("the parents of {} are not readable", commit.0)))
}
