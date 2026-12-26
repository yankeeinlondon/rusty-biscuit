//! Episode delivery: publishing one environment's [`ProposedReport`] as a
//! signed spec commit on a reserved branch, one App-authored draft pull
//! request, and one marked workflow comment, with [`DeliveryState`] on
//! [`STATE_BRANCH`] recording every verified step.
//!
//! The protocol (plan Rules 10–12; `evidence-client/docs/failure-reports.md`):
//!
//! - Every outward write is preceded by a state CAS that records the intent
//!   ([`Pending`]) and followed by a readback; the next state CAS records the
//!   verified boundary: `reserved → spec-verified → draft-verified →
//!   comment-verified → complete`.
//! - [`Revalidate::before`] runs before every outward mutation, state
//!   updates included; a refusal stops the attempt and keeps the pending
//!   intent.
//! - A lost response is resolved by looking up the exact reserved ref, the
//!   pull requests of the reserved head, and the marked comment under the
//!   expected identities. Only an App-signed commit with the expected
//!   parent, single path and content authorizes the next mutation.
//! - The spec is written once, before the draft. After the draft exists,
//!   updates go only to the comment; the pull request body and branch are
//!   never written again, and nothing is closed, reopened, merged or marked
//!   ready.
//! - A CAS conflict or an unresolved uncertain write restarts the round from
//!   the latest state; after [`ROUNDS`] rounds the attempt ends with the
//!   pending intent kept.

use async_trait::async_trait;

use crate::git_inputs::ObjectId;

use super::forge::{CommentFacts, CommitFacts, ForgeError, PullFacts, PullState, ReportForge};
use super::model::{CoverageVerdict, ReportEnvironment};
use super::proposal::{ProposedReport, ReportProposal, TriggerMode, semantic_comment_digest};
use super::reconcile::ROUNDS;
use super::render::{self, ArtifactLink};
use super::state::{
    DeliveryState, Delivered, Episode, EpisodeEnd, MAIN_BRANCH, MAX_SUFFIX, Pending, Resume, ResumeState, STATE_BRANCH, Stage,
    Suppression, episode_branch, episode_name, episode_spec_path, is_date, parse_episode_branch, state_path,
};

/// The login of the workflow token's comments.
pub const WORKFLOW_LOGIN: &str = "github-actions[bot]";
/// The GitHub user ID of [`WORKFLOW_LOGIN`].
pub const WORKFLOW_USER_ID: u64 = 41_898_282;
/// The most first-parent commits read on [`STATE_BRANCH`] to find the
/// commit that last wrote one environment's document.
pub const MAX_STATE_WALK: usize = 512;

/// The identities delivery trusts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Identities {
    /// The reporting App's bot login (`name[bot]`): author of state commits,
    /// spec commits, and draft pull requests.
    pub app_login: String,
    /// The workflow token's login, author of the marked comment.
    pub workflow_login: String,
    /// When known, a comment must also carry this author ID.
    pub workflow_user_id: Option<u64>,
}

impl Identities {
    /// The App's login with the standard workflow identity.
    pub fn new(app_login: impl Into<String>) -> Self {
        Self { app_login: app_login.into(), workflow_login: WORKFLOW_LOGIN.to_owned(), workflow_user_id: Some(WORKFLOW_USER_ID) }
    }

    fn is_app_commit(&self, commit: &CommitFacts) -> bool {
        commit.verified && commit.author_login.as_deref() == Some(self.app_login.as_str())
    }

    fn is_workflow_comment(&self, comment: &CommentFacts) -> bool {
        comment.author_login == self.workflow_login && self.workflow_user_id.is_none_or(|id| comment.author_id == Some(id))
    }
}

/// An outward mutation, named in a stop reason.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// Creating [`STATE_BRANCH`] at `main`.
    Bootstrap,
    /// A state document CAS.
    StateUpdate,
    /// Creating the reserved report branch.
    CreateRef,
    /// The signed spec commit.
    SpecCommit,
    CreateDraft,
    CreateComment,
    UpdateComment,
}

impl std::fmt::Display for Step {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::Bootstrap => "create the state branch",
            Self::StateUpdate => "update the state document",
            Self::CreateRef => "create the report branch",
            Self::SpecCommit => "commit the generated spec",
            Self::CreateDraft => "open the draft pull request",
            Self::CreateComment => "post the report comment",
            Self::UpdateComment => "update the report comment",
        })
    }
}

/// The checks repeated before every outward mutation: current `main`, the
/// evidence authority, publication enablement, the proposal's read set and
/// discovery, and the live pull request. Implemented by the CLI.
#[async_trait]
pub trait Revalidate: Send + Sync {
    /// `Err` names why publication must stop before `step`.
    async fn before(&self, environment: ReportEnvironment, step: Step) -> Result<(), String>;
}

/// One environment's delivery.
#[derive(Debug, Clone)]
pub struct DeliveryRequest<'a> {
    pub proposal: &'a ReportProposal,
    pub environment: ReportEnvironment,
    pub identities: &'a Identities,
    /// UTC `YYYY-MM-DD` today, the date a new episode reserves.
    pub date: String,
    /// This run's uploaded preview artifact, linked from a comment it writes.
    pub artifact: Option<ArtifactLink>,
}

/// The writes one delivery made, readbacks verified.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Writes {
    pub state_commits: u32,
    pub refs_created: u32,
    pub spec_commits: u32,
    pub drafts_created: u32,
    pub comments_created: u32,
    pub comments_updated: u32,
}

impl Writes {
    pub fn total(&self) -> u32 {
        self.state_commits + self.refs_created + self.spec_commits + self.drafts_created + self.comments_created + self.comments_updated
    }
}

/// How a delivery ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeliveryResult {
    /// The report is published and the state records completion.
    Delivered,
    /// The completed delivery already published this report; nothing was
    /// written.
    Unchanged,
    /// Nothing to publish (or publication is suppressed); the run summary
    /// carries the report. State may record a lifecycle change.
    SummaryOnly,
    /// A step failed or was refused; any pending intent is kept for retry.
    Stopped,
}

/// One environment's delivery outcome, for the run summary.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeliveryOutcome {
    pub environment: ReportEnvironment,
    pub result: DeliveryResult,
    /// The last verified stage: the pending stage, or [`Stage::Complete`]
    /// when an open episode has nothing pending.
    pub stage: Option<Stage>,
    pub writes: Writes,
    pub branch: Option<String>,
    pub pull_request: Option<u64>,
    pub comment: Option<u64>,
    pub handoff: Option<String>,
    pub suppressed_by: Option<u64>,
    /// The step that failed or was refused.
    pub failed_step: Option<Step>,
    /// Why the delivery stopped or published nothing.
    pub reason: Option<String>,
    pub rounds: u32,
}

enum Halt {
    /// The state moved or a write's outcome stayed unknown: start a new
    /// round from the latest state.
    Restart(String),
    Stop { step: Option<Step>, reason: String },
    Summary(String),
}

type Flow<T> = Result<T, Halt>;

fn stop(reason: impl Into<String>) -> Halt {
    Halt::Stop { step: None, reason: reason.into() }
}

fn read_failed(what: &'static str) -> impl Fn(ForgeError) -> Halt {
    move |error| stop(format!("could not {what}: {error}"))
}

fn sha256(bytes: &[u8]) -> String {
    biscuit_hash::sha256_hash_bytes(bytes)
}

/// Delivers `request.proposal`'s report for `request.environment`.
///
/// A report whose coverage was not read completely is delivered like any
/// other: it refreshes an open episode's comment with its partial results and
/// interruptions, and opens a new episode only for active findings the
/// evaluation established ([`ProposedReport::active`]). Staleness is the
/// [`Revalidate`] check's concern, never completeness.
///
/// Never panics on forge or state problems; every failure is described in
/// the outcome, and a pending intent survives for the next run.
pub async fn deliver(forge: &dyn ReportForge, revalidate: &dyn Revalidate, request: &DeliveryRequest<'_>) -> DeliveryOutcome {
    let environment = request.environment;
    let mut outcome = DeliveryOutcome {
        environment,
        result: DeliveryResult::SummaryOnly,
        stage: None,
        writes: Writes::default(),
        branch: None,
        pull_request: None,
        comment: None,
        handoff: None,
        suppressed_by: None,
        failed_step: None,
        reason: None,
        rounds: 0,
    };
    let Some(report) = request.proposal.report(environment) else {
        outcome.reason = Some(format!("the proposal holds no {environment} report"));
        return outcome;
    };
    let mut delivery = Delivery {
        forge,
        revalidate,
        request,
        report,
        environment,
        path: state_path(environment),
        writes: Writes::default(),
        tip: None,
        state: DeliveryState::empty(environment),
    };
    let mut last = String::new();
    for round in 1..=ROUNDS {
        outcome.rounds = round;
        let result = delivery.round().await;
        delivery.describe(&mut outcome);
        match result {
            Ok(result) => {
                outcome.result = result;
                return outcome;
            }
            Err(Halt::Restart(reason)) => last = reason,
            Err(Halt::Stop { step, reason }) => {
                outcome.result = DeliveryResult::Stopped;
                outcome.failed_step = step;
                outcome.reason = Some(reason);
                return outcome;
            }
            Err(Halt::Summary(reason)) => {
                outcome.result = DeliveryResult::SummaryOnly;
                outcome.reason = Some(reason);
                return outcome;
            }
        }
    }
    outcome.result = DeliveryResult::Stopped;
    outcome.reason = Some(format!("inputs or the state branch kept moving for {ROUNDS} rounds (last: {last}); the pending delivery is kept"));
    outcome
}

struct Delivery<'a> {
    forge: &'a dyn ReportForge,
    revalidate: &'a dyn Revalidate,
    request: &'a DeliveryRequest<'a>,
    report: &'a ProposedReport,
    environment: ReportEnvironment,
    path: String,
    writes: Writes,
    /// The state branch head the next CAS expects; `None` until the branch
    /// exists, which the first save creates.
    tip: Option<ObjectId>,
    state: DeliveryState,
}

impl Delivery<'_> {
    fn describe(&self, outcome: &mut DeliveryOutcome) {
        outcome.writes = self.writes;
        let episode = self.state.episode.as_ref();
        outcome.stage = match (&self.state.pending, self.state.open_episode()) {
            (Some(pending), _) => Some(pending.stage),
            (None, Some(_)) => Some(Stage::Complete),
            (None, None) => None,
        };
        outcome.branch = episode.map(|episode| episode.branch.clone());
        outcome.pull_request = episode.and_then(|episode| episode.pull_request);
        outcome.comment = episode.and_then(|episode| episode.comment);
        outcome.handoff = episode.and_then(|episode| episode.handoff.clone());
        outcome.suppressed_by = self.state.suppression.as_ref().map(|suppression| suppression.closed_pr);
    }

    async fn round(&mut self) -> Flow<DeliveryResult> {
        self.load().await?;
        self.observe_lifecycle().await?;
        match (self.state.open_episode().is_some(), self.state.pending.is_some()) {
            (true, true) => {
                let reserved = self.state.pending.as_ref().is_some_and(|pending| pending.stage == Stage::Reserved);
                if reserved && self.report.active == 0 {
                    return Err(Halt::Summary(format!(
                        "the reserved episode {} waits for actionable findings; this evaluation has none",
                        self.episode().branch
                    )));
                }
                self.advance().await
            }
            (true, false) => self.refresh().await,
            (false, _) => self.new_episode().await,
        }
    }

    fn episode(&self) -> &Episode {
        self.state.episode.as_ref().expect("an episode is recorded at this point")
    }

    fn pending(&self) -> &Pending {
        self.state.pending.as_ref().expect("a delivery is pending at this point")
    }

    async fn check(&self, step: Step) -> Flow<()> {
        self.revalidate
            .before(self.environment, step)
            .await
            .map_err(|reason| Halt::Stop { step: Some(step), reason: format!("revalidation stopped publication before it could {step}: {reason}") })
    }

    // --- state ---------------------------------------------------------------

    async fn load(&mut self) -> Flow<()> {
        self.tip = self.forge.branch_head(STATE_BRANCH).await.map_err(read_failed("read the state branch"))?;
        let document = match self.tip.clone() {
            Some(tip) => self.read_document(tip).await?,
            None => None,
        };
        match document {
            Some(state) => {
                self.state = state;
                Ok(())
            }
            None => self.reconstruct().await,
        }
    }

    /// Creates [`STATE_BRANCH`] at `main`, which must not hold a state path,
    /// so the branch's first commit carries no state document. Run by the
    /// first save, so a delivery that writes nothing creates no branch.
    async fn bootstrap(&mut self) -> Flow<ObjectId> {
        let main = self.forge.main_head().await.map_err(read_failed("read main"))?;
        for environment in ReportEnvironment::ALL {
            let path = state_path(environment);
            if self.forge.file_at(&main, &path).await.map_err(read_failed("read main"))?.is_some() {
                return Err(stop(format!("main {} holds {path}, so {STATE_BRANCH} cannot be created from it", main.0)));
            }
        }
        self.check(Step::Bootstrap).await?;
        match self.forge.create_ref(STATE_BRANCH, &main).await {
            Ok(()) => {
                self.writes.refs_created += 1;
                Ok(main)
            }
            Err(error @ (ForgeError::Conflict(_) | ForgeError::Uncertain(_))) => {
                // Another publisher's branch at a later commit may already
                // hold state this round has not read.
                match self.forge.branch_head(STATE_BRANCH).await.map_err(read_failed("read the state branch"))? {
                    Some(head) if head == main => {
                        if matches!(error, ForgeError::Uncertain(_)) {
                            self.writes.refs_created += 1;
                        }
                        Ok(head)
                    }
                    _ => Err(Halt::Restart(format!("{STATE_BRANCH} appeared or stayed absent while it was created ({error})"))),
                }
            }
            Err(error) => Err(Halt::Stop { step: Some(Step::Bootstrap), reason: format!("could not create {STATE_BRANCH}: {error}") }),
        }
    }

    async fn read_document(&self, tip: ObjectId) -> Flow<Option<DeliveryState>> {
        read_document(self.forge, self.request.identities, self.environment, tip).await
    }

    /// Saves `next` with a signed CAS on the current tip, then verifies the
    /// commit's author, signature, parent, path and bytes.
    async fn save(&mut self, next: DeliveryState, label: &str) -> Flow<()> {
        let bytes = next
            .to_bytes()
            .map_err(|error| Halt::Stop { step: Some(Step::StateUpdate), reason: format!("the next state does not validate: {error}") })?;
        let tip = match self.tip.clone() {
            Some(tip) => tip,
            None => {
                let tip = self.bootstrap().await?;
                self.tip = Some(tip.clone());
                tip
            }
        };
        self.check(Step::StateUpdate).await?;
        let message = format!("os-failure-report({}): {label}", self.environment);
        let written = match self.forge.commit_on_branch(STATE_BRANCH, &tip, &self.path, &bytes, &message).await {
            Ok(commit) => {
                if !self.is_state_write(&commit, &tip, &bytes).await? {
                    return Err(Halt::Stop {
                        step: Some(Step::StateUpdate),
                        reason: format!("state commit {} is not an App-signed update of {} on {}", commit.0, self.path, tip.0),
                    });
                }
                commit
            }
            Err(ForgeError::Conflict(detail)) => return Err(Halt::Restart(format!("{STATE_BRANCH} moved ({detail})"))),
            Err(ForgeError::Uncertain(detail)) => {
                match self.forge.branch_head(STATE_BRANCH).await.map_err(read_failed("read the state branch"))? {
                    Some(head) if head != tip && self.is_state_write(&head, &tip, &bytes).await? => head,
                    _ => return Err(Halt::Restart(format!("a state update's outcome was unknown ({detail}) and it is not on {STATE_BRANCH}"))),
                }
            }
            Err(error) => {
                return Err(Halt::Stop { step: Some(Step::StateUpdate), reason: format!("could not {label}: {error}") });
            }
        };
        self.writes.state_commits += 1;
        self.tip = Some(written);
        self.state = next;
        Ok(())
    }

    async fn is_state_write(&self, commit: &ObjectId, parent: &ObjectId, bytes: &[u8]) -> Flow<bool> {
        let Some(facts) = self.forge.commit(commit).await.map_err(read_failed("read a state commit"))? else {
            return Ok(false);
        };
        if !self.request.identities.is_app_commit(&facts) || facts.parents != [parent.clone()] || facts.changed_paths != [self.path.clone()] {
            return Ok(false);
        }
        let file = self.forge.file_at(commit, &self.path).await.map_err(read_failed("read a state commit"))?;
        Ok(file.is_some_and(|file| file.bytes == bytes))
    }

    /// The pending intent for this evaluation's report at `stage`.
    fn intent(&self, stage: Stage, spec_digest: String) -> Pending {
        Pending {
            stage,
            evaluated_head: self.request.proposal.evaluated_head.clone(),
            spec_digest,
            comment_digest: self.report.comment_digest(),
            history: self.report.history.clone(),
        }
    }

    fn pending_is_current(&self, pending: &Pending) -> bool {
        pending.comment_digest == self.report.comment_digest()
            && pending.history == self.report.history
            && pending.evaluated_head == self.request.proposal.evaluated_head
    }

    // --- identities ----------------------------------------------------------

    fn is_ours(&self, pull: &PullFacts, branch: &str) -> bool {
        pull.author_login == self.request.identities.app_login
            && pull.head_ref == branch
            && pull.head_same_repository
            && pull.base_ref == MAIN_BRANCH
    }

    /// The App's signed spec commit of `episode` with the expected content.
    async fn is_genesis(&self, commit: &ObjectId, episode: &Episode, spec_digest: &str) -> Flow<bool> {
        let Some(facts) = self.forge.commit(commit).await.map_err(read_failed("read the report branch"))? else {
            return Ok(false);
        };
        if !self.request.identities.is_app_commit(&facts) || facts.parents != [episode.base.clone()] || facts.changed_paths != [episode.spec_path.clone()]
        {
            return Ok(false);
        }
        let file = self.forge.file_at(commit, &episode.spec_path).await.map_err(read_failed("read the report branch"))?;
        Ok(file.is_some_and(|file| sha256(&file.bytes) == spec_digest))
    }

    /// The one comment carrying this environment's marker by the workflow
    /// identity. Comments by anyone else are ignored, even with the marker.
    async fn marked_comment(&self, pull_request: u64) -> Flow<Option<CommentFacts>> {
        let marker = render::comment_marker(self.environment);
        let comments = self.forge.comments(pull_request).await.map_err(read_failed("read the pull request comments"))?;
        let mut ours: Vec<CommentFacts> = comments
            .into_iter()
            .filter(|comment| comment.body.starts_with(&marker) && self.request.identities.is_workflow_comment(comment))
            .collect();
        if ours.len() > 1 {
            return Err(stop(format!(
                "pull request #{pull_request} has {} marked workflow comments for {}; which one is the report is ambiguous",
                ours.len(),
                self.environment
            )));
        }
        Ok(ours.pop())
    }

    /// Why a developer has taken over the open episode, if they have.
    async fn handoff(&self, pull: &PullFacts, episode: &Episode) -> Flow<Option<String>> {
        if !pull.draft {
            return Ok(Some("the pull request was marked ready for review".to_owned()));
        }
        if episode.body_digest.as_ref().is_some_and(|digest| *digest != sha256(pull.body.as_bytes())) {
            return Ok(Some("the pull request description was edited".to_owned()));
        }
        let commits = self.forge.pull_commits(pull.number).await.map_err(read_failed("read the pull request commits"))?;
        Ok(commits.iter().find(|commit| Some(&commit.oid) != episode.genesis.as_ref()).map(|commit| {
            format!(
                "commit {} by {} is on the report branch",
                commit.oid.0,
                commit.author_login.as_deref().unwrap_or("an unknown author")
            )
        }))
    }

    // --- lifecycle -----------------------------------------------------------

    /// Records a merge, a closure, or a handoff of the open episode's pull
    /// request.
    async fn observe_lifecycle(&mut self) -> Flow<()> {
        let Some(episode) = self.state.open_episode().cloned() else {
            return Ok(());
        };
        let Some(number) = episode.pull_request else {
            return Ok(());
        };
        let pull = self
            .forge
            .pull_request(number)
            .await
            .map_err(read_failed("read the report pull request"))?
            .ok_or_else(|| stop(format!("pull request #{number} recorded for {} does not exist", episode.branch)))?;
        if !self.is_ours(&pull, &episode.branch) {
            return Err(stop(format!("pull request #{number} is not the App's pull request of {} into {MAIN_BRANCH}", episode.branch)));
        }
        let mut next = self.state.clone();
        let recorded = next.episode.as_mut().expect("the open episode");
        if pull.merged {
            recorded.end = Some(EpisodeEnd::Merged);
            next.pending = None;
        } else if pull.state == PullState::Closed {
            recorded.end = Some(EpisodeEnd::Closed);
            next.pending = None;
            next.suppression = Some(Suppression { closed_pr: number });
        } else if recorded.handoff.is_none() {
            recorded.handoff = self.handoff(&pull, &episode).await?;
        }
        if next != self.state {
            self.save(next, "record the pull request's state").await?;
        }
        Ok(())
    }

    // --- decisions -----------------------------------------------------------

    /// The open episode with nothing pending: publish the current status to
    /// the comment, unless the completed delivery already did.
    async fn refresh(&mut self) -> Flow<DeliveryResult> {
        let digest = self.report.comment_digest();
        let head = &self.request.proposal.evaluated_head;
        let delivered = self
            .state
            .delivered
            .as_ref()
            .is_some_and(|delivered| delivered.comment_digest == digest && delivered.evaluated_head == *head);
        if delivered && self.state.history == self.report.history {
            let episode = self.episode();
            let number = episode.pull_request.expect("an open episode without pending intent has a pull request");
            let live = self.marked_comment(number).await?;
            if live.is_some_and(|comment| Some(comment.id) == episode.comment && semantic_comment_digest(&comment.body) == digest) {
                return Ok(DeliveryResult::Unchanged);
            }
        }
        let spec_digest = self.written_spec_digest().await?;
        let mut next = self.state.clone();
        next.pending = Some(self.intent(Stage::DraftVerified, spec_digest));
        self.save(next, "begin a comment refresh").await?;
        self.advance().await
    }

    /// SHA-256 of the spec the episode's genesis commit wrote.
    async fn written_spec_digest(&self) -> Flow<String> {
        let episode = self.episode();
        let genesis = episode.genesis.as_ref().ok_or_else(|| stop(format!("{} records no spec commit", episode.branch)))?;
        let spec = self.forge.file_at(genesis, &episode.spec_path).await.map_err(read_failed("read the spec"))?;
        spec.map(|file| sha256(&file.bytes))
            .ok_or_else(|| stop(format!("{} is missing from spec commit {}", episode.spec_path, genesis.0)))
    }

    /// No open episode: open one when the work is actionable and nothing
    /// suppresses it.
    async fn new_episode(&mut self) -> Flow<DeliveryResult> {
        let trigger = &self.request.proposal.trigger;
        let actionable = self.report.active > 0;
        let suppression = self.state.suppression.clone();
        if trigger.mode == TriggerMode::Resume {
            let closed = trigger.closed_pr.unwrap_or_default();
            let consumed_earlier = suppression.is_none()
                && self.state.resume == Some(Resume { closed_pr: closed, state: ResumeState::Consumed });
            match &suppression {
                Some(found) if found.closed_pr == closed => {}
                None if consumed_earlier => {}
                Some(found) => {
                    return Err(Halt::Summary(format!(
                        "the resume names #{closed}, but {} is suppressed by #{}; nothing was written",
                        self.environment, found.closed_pr
                    )));
                }
                None => {
                    return Err(Halt::Summary(format!(
                        "the resume names #{closed}, but no closed pull request suppresses {}; nothing was written",
                        self.environment
                    )));
                }
            }
            let live = self.forge.pull_request(closed).await.map_err(read_failed("read the closed pull request"))?;
            if !live.is_some_and(|pull| pull.state == PullState::Closed && !pull.merged) {
                return Err(Halt::Summary(format!("#{closed} is not a closed, unmerged pull request; the resume was not saved")));
            }
            if !actionable {
                let saved = Resume { closed_pr: closed, state: ResumeState::Pending };
                if suppression.is_some() && self.state.resume.as_ref() != Some(&saved) {
                    let mut next = self.state.clone();
                    next.resume = Some(saved);
                    self.save(next, &format!("save the resume of #{closed}")).await?;
                }
                return Err(Halt::Summary(format!(
                    "the resume of #{closed} is saved; this evaluation has no active findings, so no new report is opened yet"
                )));
            }
        }
        if !actionable {
            let why = match self.report.verdict {
                CoverageVerdict::Incomplete => {
                    "coverage is incomplete and this evaluation established no active finding; incomplete coverage alone never opens a report"
                }
                _ => "no finding is active",
            };
            return Err(Halt::Summary(match &suppression {
                Some(found) => format!("{why}; replacements stay suppressed by closed pull request #{}", found.closed_pr),
                None => why.to_owned(),
            }));
        }
        if let Some(found) = suppression {
            let released = trigger.mode == TriggerMode::Resume
                || self.state.resume == Some(Resume { closed_pr: found.closed_pr, state: ResumeState::Pending });
            if !released {
                return Err(Halt::Summary(format!(
                    "active findings remain, but closed pull request #{} suppresses a new report until a resume names it",
                    found.closed_pr
                )));
            }
            let mut next = self.state.clone();
            next.suppression = None;
            next.resume = Some(Resume { closed_pr: found.closed_pr, state: ResumeState::Consumed });
            self.save(next, &format!("consume the resume of #{}", found.closed_pr)).await?;
        }
        self.reserve().await?;
        self.advance().await
    }

    /// Reserves the first free episode name at today's date and current
    /// `main`, before anything outward exists.
    async fn reserve(&mut self) -> Flow<()> {
        let main = self.forge.main_head().await.map_err(read_failed("read main"))?;
        if main != self.request.proposal.evaluated_head {
            return Err(stop(format!(
                "main moved from the evaluated head {} to {}; the proposal is stale",
                self.request.proposal.evaluated_head.0, main.0
            )));
        }
        let date = self.request.date.clone();
        if !is_date(&date) {
            return Err(stop(format!("{date:?} is not a YYYY-MM-DD date")));
        }
        let mut chosen = None;
        for suffix in std::iter::once(None).chain((2..=MAX_SUFFIX).map(Some)) {
            if self.is_free(&main, &date, suffix).await? {
                chosen = Some(suffix);
                break;
            }
        }
        let Some(suffix) = chosen else {
            return Err(stop(format!("every episode name for {date} up to suffix {MAX_SUFFIX} is taken")));
        };
        let spec = self
            .report
            .episode_spec(&date, suffix)
            .ok_or_else(|| stop("the proposal's spec lacks the generated frontmatter"))?;
        let episode = Episode::reserved(self.environment, &date, suffix, main);
        let label = format!("reserve {}", episode.branch);
        let mut next = self.state.clone();
        next.episode = Some(episode);
        next.pending = Some(self.intent(Stage::Reserved, sha256(spec.as_bytes())));
        self.save(next, &label).await
    }

    /// Whether the name is unused by state, pinned `main` (active and
    /// completed fixes), any ref, and any pull request.
    async fn is_free(&self, main: &ObjectId, date: &str, suffix: Option<u32>) -> Flow<bool> {
        let branch = episode_branch(self.environment, date, suffix);
        if self.state.episode.as_ref().is_some_and(|episode| episode.branch == branch) {
            return Ok(false);
        }
        let name = episode_name(self.environment, date, suffix);
        for path in [episode_spec_path(self.environment, date, suffix), format!("fixes/_completed/{name}/spec.md")] {
            if self.forge.file_at(main, &path).await.map_err(read_failed("read main"))?.is_some() {
                return Ok(false);
            }
        }
        if self.forge.branch_head(&branch).await.map_err(read_failed("read a report branch"))?.is_some() {
            return Ok(false);
        }
        Ok(self.forge.pull_requests_for_head(&branch).await.map_err(read_failed("list pull requests"))?.is_empty())
    }

    // --- stages --------------------------------------------------------------

    async fn advance(&mut self) -> Flow<DeliveryResult> {
        loop {
            let pending = self.pending().clone();
            if pending.stage > Stage::Reserved && !self.pending_is_current(&pending) {
                let mut next = self.state.clone();
                // A comment verified for older content must be written again.
                next.pending = Some(self.intent(pending.stage.min(Stage::DraftVerified), pending.spec_digest));
                self.save(next, "replace the pending content with this evaluation").await?;
            }
            match self.pending().stage {
                Stage::Reserved => self.write_spec().await?,
                Stage::SpecVerified => self.open_draft().await?,
                Stage::DraftVerified => self.post_comment().await?,
                Stage::CommentVerified | Stage::Complete => {
                    self.complete().await?;
                    return Ok(DeliveryResult::Delivered);
                }
            }
        }
    }

    async fn write_spec(&mut self) -> Flow<()> {
        let episode = self.episode().clone();
        let pending = self.pending().clone();
        let spec = self
            .report
            .episode_spec(&episode.date, episode.suffix)
            .ok_or_else(|| stop("the proposal's spec lacks the generated frontmatter"))?;
        let spec_digest = sha256(spec.as_bytes());
        let head = self.forge.branch_head(&episode.branch).await.map_err(read_failed("read the report branch"))?;
        if let Some(head) = &head
            && *head != episode.base
        {
            if self.is_genesis(head, &episode, &pending.spec_digest).await? {
                return self.record_genesis(head.clone()).await;
            }
            return Err(stop(format!(
                "the reserved branch {} holds commit {}, which is not the App's signed spec commit on {}; the pending delivery is kept",
                episode.branch, head.0, episode.base.0
            )));
        }
        let pulls = self.forge.pull_requests_for_head(&episode.branch).await.map_err(read_failed("list pull requests"))?;
        if !pulls.is_empty() {
            return Err(stop(format!("{} pull request(s) already use {} before its spec was written", pulls.len(), episode.branch)));
        }
        if pending.spec_digest != spec_digest || !self.pending_is_current(&pending) {
            let mut next = self.state.clone();
            next.pending = Some(self.intent(Stage::Reserved, spec_digest.clone()));
            self.save(next, "replace the pending content with this evaluation").await?;
        }
        if head.is_none() {
            self.check(Step::CreateRef).await?;
            match self.forge.create_ref(&episode.branch, &episode.base).await {
                Ok(()) => self.writes.refs_created += 1,
                Err(error @ (ForgeError::Conflict(_) | ForgeError::Uncertain(_))) => {
                    let now = self.forge.branch_head(&episode.branch).await.map_err(read_failed("read the report branch"))?;
                    if now.as_ref() != Some(&episode.base) {
                        return Err(Halt::Restart(format!("creating {} did not leave it at the reserved base ({error})", episode.branch)));
                    }
                    if matches!(error, ForgeError::Uncertain(_)) {
                        self.writes.refs_created += 1;
                    }
                }
                Err(error) => {
                    return Err(Halt::Stop { step: Some(Step::CreateRef), reason: format!("could not create {}: {error}", episode.branch) });
                }
            }
        }
        self.check(Step::SpecCommit).await?;
        let message = format!("fix({}): report failures from verified CI evidence", episode_name(self.environment, &episode.date, episode.suffix));
        let genesis = match self.forge.commit_on_branch(&episode.branch, &episode.base, &episode.spec_path, spec.as_bytes(), &message).await {
            Ok(commit) => {
                if !self.is_genesis(&commit, &episode, &spec_digest).await? {
                    return Err(Halt::Stop {
                        step: Some(Step::SpecCommit),
                        reason: format!("spec commit {} is not App-signed with the reserved parent, path and content", commit.0),
                    });
                }
                commit
            }
            Err(ForgeError::Uncertain(detail)) => {
                match self.forge.branch_head(&episode.branch).await.map_err(read_failed("read the report branch"))? {
                    Some(head) if self.is_genesis(&head, &episode, &spec_digest).await? => head,
                    _ => return Err(Halt::Restart(format!("the spec commit's outcome was unknown ({detail}) and it is not on the branch"))),
                }
            }
            Err(ForgeError::Conflict(detail)) => {
                return Err(Halt::Restart(format!("{} moved before the spec commit ({detail})", episode.branch)));
            }
            Err(error) => {
                return Err(Halt::Stop { step: Some(Step::SpecCommit), reason: format!("could not commit the spec: {error}") });
            }
        };
        self.writes.spec_commits += 1;
        self.record_genesis(genesis).await
    }

    async fn record_genesis(&mut self, genesis: ObjectId) -> Flow<()> {
        let mut next = self.state.clone();
        next.episode.as_mut().expect("the open episode").genesis = Some(genesis);
        next.pending.as_mut().expect("the pending delivery").stage = Stage::SpecVerified;
        self.save(next, "record the verified spec commit").await
    }

    async fn open_draft(&mut self) -> Flow<()> {
        let episode = self.episode().clone();
        let body = draft_body(self.environment, &episode);
        let number = match self.our_pull(&episode.branch).await? {
            Some(number) => number,
            None => {
                let title = format!(
                    "{} failures on main ({})",
                    self.environment.title(),
                    episode_name(self.environment, &episode.date, episode.suffix)
                );
                self.check(Step::CreateDraft).await?;
                let number = match self.forge.create_draft(&episode.branch, MAIN_BRANCH, &title, &body).await {
                    Ok(number) => number,
                    Err(ForgeError::Uncertain(detail)) => match self.our_pull(&episode.branch).await? {
                        Some(number) => number,
                        None => return Err(Halt::Restart(format!("the draft's outcome was unknown ({detail}) and no pull request uses the branch"))),
                    },
                    Err(ForgeError::Conflict(detail)) => return Err(Halt::Restart(format!("the draft could not be created ({detail})"))),
                    Err(error) => {
                        return Err(Halt::Stop { step: Some(Step::CreateDraft), reason: format!("could not open the draft: {error}") });
                    }
                };
                self.writes.drafts_created += 1;
                number
            }
        };
        let pull = self
            .forge
            .pull_request(number)
            .await
            .map_err(read_failed("read the draft pull request"))?
            .ok_or_else(|| stop(format!("pull request #{number} is not readable after it was created")))?;
        if !self.is_ours(&pull, &episode.branch) {
            return Err(Halt::Stop {
                step: Some(Step::CreateDraft),
                reason: format!("pull request #{number} is not the App's pull request of {} into {MAIN_BRANCH}", episode.branch),
            });
        }
        let mut next = self.state.clone();
        let recorded = next.episode.as_mut().expect("the open episode");
        recorded.pull_request = Some(number);
        recorded.body_digest = Some(sha256(body.as_bytes()));
        next.pending.as_mut().expect("the pending delivery").stage = Stage::DraftVerified;
        self.save(next, &format!("record draft pull request #{number}")).await
    }

    /// The App's one pull request of `branch`; any other pull request using
    /// the branch makes the episode ambiguous.
    async fn our_pull(&self, branch: &str) -> Flow<Option<u64>> {
        let pulls = self.forge.pull_requests_for_head(branch).await.map_err(read_failed("list pull requests"))?;
        let ours: Vec<&PullFacts> = pulls.iter().filter(|pull| self.is_ours(pull, branch)).collect();
        if ours.len() != pulls.len() || ours.len() > 1 {
            return Err(stop(format!(
                "{} pull request(s) use {branch}, {} of them the App's into {MAIN_BRANCH}; the episode is ambiguous",
                pulls.len(),
                ours.len()
            )));
        }
        Ok(ours.first().map(|pull| pull.number))
    }

    async fn post_comment(&mut self) -> Flow<()> {
        let number = self.episode().pull_request.expect("a draft-verified episode has a pull request");
        let repository = &self.request.proposal.repository;
        let desired = self.report.comment_with(repository, self.request.artifact.as_ref());
        let digest = self.report.comment_digest();
        let id = match self.marked_comment(number).await? {
            Some(comment) if semantic_comment_digest(&comment.body) == digest => comment.id,
            Some(comment) => {
                self.check(Step::UpdateComment).await?;
                let uncertain = match self.forge.update_comment(comment.id, &desired).await {
                    Ok(()) => false,
                    Err(ForgeError::Uncertain(_)) => true,
                    Err(ForgeError::Conflict(detail)) => return Err(Halt::Restart(format!("the comment update conflicted ({detail})"))),
                    Err(error) => {
                        return Err(Halt::Stop { step: Some(Step::UpdateComment), reason: format!("could not update comment {}: {error}", comment.id) });
                    }
                };
                self.verify_comment(number, comment.id, &desired, uncertain, Step::UpdateComment).await?;
                self.writes.comments_updated += 1;
                comment.id
            }
            None => {
                self.check(Step::CreateComment).await?;
                let id = match self.forge.create_comment(number, &desired).await {
                    Ok(id) => id,
                    Err(ForgeError::Uncertain(detail)) => match self.marked_comment(number).await? {
                        Some(comment) if comment.body == desired => comment.id,
                        _ => return Err(Halt::Restart(format!("the comment's outcome was unknown ({detail}) and it is not on #{number}"))),
                    },
                    Err(ForgeError::Conflict(detail)) => return Err(Halt::Restart(format!("the comment could not be posted ({detail})"))),
                    Err(error) => {
                        return Err(Halt::Stop { step: Some(Step::CreateComment), reason: format!("could not comment on #{number}: {error}") });
                    }
                };
                self.verify_comment(number, id, &desired, false, Step::CreateComment).await?;
                self.writes.comments_created += 1;
                id
            }
        };
        let mut next = self.state.clone();
        next.episode.as_mut().expect("the open episode").comment = Some(id);
        next.pending.as_mut().expect("the pending delivery").stage = Stage::CommentVerified;
        self.save(next, &format!("record comment {id}")).await
    }

    async fn verify_comment(&self, number: u64, id: u64, desired: &str, uncertain: bool, step: Step) -> Flow<()> {
        match self.marked_comment(number).await? {
            Some(comment) if comment.id == id && comment.body == desired => Ok(()),
            _ if uncertain => Err(Halt::Restart(format!("the comment write's outcome was unknown and comment {id} does not hold it"))),
            _ => Err(Halt::Stop { step: Some(step), reason: format!("comment {id} on #{number} does not hold the written report") }),
        }
    }

    async fn complete(&mut self) -> Flow<()> {
        let pending = self.pending().clone();
        let number = self.episode().pull_request.expect("a comment-verified episode has a pull request");
        let live = self.marked_comment(number).await?;
        let repository = &self.request.proposal.repository;
        let previous = self.state.delivered.as_ref().and_then(|delivered| delivered.artifact.clone());
        let artifact = live.and_then(|comment| {
            [self.request.artifact.clone(), previous]
                .into_iter()
                .flatten()
                .find(|link| self.report.comment_with(repository, Some(link)) == comment.body)
        });
        let mut next = self.state.clone();
        next.history = pending.history;
        next.delivered = Some(Delivered { evaluated_head: pending.evaluated_head, comment_digest: pending.comment_digest, artifact });
        next.pending = None;
        next.evaluated_head = Some(self.request.proposal.evaluated_head.clone());
        next.plan_digests = self.report.plan_digests.clone();
        next.policy_digest = self.report.policy_digest.clone();
        next.boundary = self.report.boundary.clone();
        next.consulted = self.request.proposal.read_set.clone();
        self.save(next, "complete the delivery").await
    }

    // --- recovery ------------------------------------------------------------

    /// Rebuilds a missing state document from the App's pull requests into
    /// [`MAIN_BRANCH`] and the environment's report branches.
    ///
    /// Pull request history, not the branch listing, says which episodes
    /// existed: a closed or merged report's branch may be deleted, and the
    /// closure must still suppress a replacement. The latest episode decides:
    ///
    /// - merged: the episode ended, and a later regression opens a new one;
    /// - closed unmerged: its suppression is restored, so only a resume
    ///   naming it opens a new episode;
    /// - open, before its report comment exists: rebuilt, and the comment is
    ///   posted with this evaluation's history, since none was published;
    /// - open with a published comment: delivery stops and writes nothing.
    ///   The finding history that comment shows lives only in the lost
    ///   document, and refreshing it from this evaluation, whose proposal was
    ///   built without the document's retained sources, would erase it.
    ///
    /// Anything that does not identify exactly one App episode per report
    /// branch stops delivery, so a lost document can never open a second
    /// episode.
    async fn reconstruct(&mut self) -> Flow<()> {
        let environment = self.environment;
        self.state = DeliveryState::empty(environment);
        let ambiguous = |detail: String| stop(format!("the {} state document is missing and {detail}; no new episode is opened", self.path));
        let prefix = format!("ci/os-failures/{}/", environment.slug());
        let pulls = self.forge.pull_requests_into(MAIN_BRANCH).await.map_err(read_failed("list the pull requests into main"))?;
        let mut owned: Vec<(String, Option<u32>, PullFacts)> = Vec::new();
        for pull in pulls.into_iter().filter(|pull| pull.head_ref.starts_with(&prefix)) {
            let (date, suffix) = parse_episode_branch(environment, &pull.head_ref)
                .ok_or_else(|| ambiguous(format!("pull request #{} uses {}, which is not an episode branch name", pull.number, pull.head_ref)))?;
            if !self.is_ours(&pull, &pull.head_ref) {
                return Err(ambiguous(format!(
                    "pull request #{} by {} uses the report branch {}",
                    pull.number, pull.author_login, pull.head_ref
                )));
            }
            if owned.iter().any(|(_, _, other)| other.head_ref == pull.head_ref) {
                return Err(ambiguous(format!("more than one pull request uses {}", pull.head_ref)));
            }
            owned.push((date, suffix, pull));
        }
        let branches = self.forge.branches(&prefix).await.map_err(read_failed("list report branches"))?;
        for branch in &branches {
            parse_episode_branch(environment, &branch.name)
                .ok_or_else(|| ambiguous(format!("{} is not an episode branch name", branch.name)))?;
            // Pull requests into another base are not listed above.
            self.our_pull(&branch.name).await.map_err(|halt| match halt {
                Halt::Stop { reason, .. } => ambiguous(reason),
                other => other,
            })?;
            if !owned.iter().any(|(_, _, pull)| pull.head_ref == branch.name) {
                return Err(ambiguous(format!("{} has no pull request", branch.name)));
            }
        }
        let open = owned.iter().filter(|(_, _, pull)| pull.state == PullState::Open).count();
        if open > 1 {
            return Err(ambiguous(format!("{open} report pull requests are open")));
        }
        let Some((date, suffix, pull)) =
            owned.into_iter().max_by_key(|(date, suffix, pull)| (pull.state == PullState::Open, date.clone(), suffix.unwrap_or(1)))
        else {
            return Ok(());
        };
        let number = pull.number;
        let commits = self.forge.pull_commits(number).await.map_err(read_failed("read the pull request commits"))?;
        let spec_path = episode_spec_path(environment, &date, suffix);
        let genesis = commits
            .first()
            .filter(|commit| {
                self.request.identities.is_app_commit(commit) && commit.parents.len() == 1 && commit.changed_paths == [spec_path.clone()]
            })
            .ok_or_else(|| ambiguous(format!("the first commit of #{number} is not the App's signed spec commit")))?;
        let mut episode = Episode::reserved(environment, &date, suffix, genesis.parents[0].clone());
        episode.genesis = Some(genesis.oid.clone());
        episode.pull_request = Some(number);
        // The body was written once from fixed text, so the digest is of that
        // text: the live body may already carry a person's edit.
        episode.body_digest = Some(sha256(draft_body(environment, &episode).as_bytes()));
        let mut next = DeliveryState::empty(environment);
        if pull.merged {
            episode.end = Some(EpisodeEnd::Merged);
        } else if pull.state == PullState::Closed {
            episode.end = Some(EpisodeEnd::Closed);
            next.suppression = Some(Suppression { closed_pr: number });
        } else {
            if let Some(comment) = self.marked_comment(number).await? {
                return Err(stop(format!(
                    "the {} state document is missing, and comment {} on the open report #{number} shows finding history that only                      the lost document holds; nothing was written, so that history is not replaced by this evaluation's findings.                      Restore {STATE_BRANCH} at its last commit, or close #{number} and resume it to start a new report",
                    self.path, comment.id
                )));
            }
            episode.handoff = self.handoff(&pull, &episode).await?;
        }
        let open = episode.is_open();
        next.episode = Some(episode);
        if open {
            self.state = next.clone();
            next.pending = Some(self.intent(Stage::DraftVerified, self.written_spec_digest().await?));
        }
        self.save(next, "reconstruct the state from the report pull requests").await
    }
}

fn is_state_update(identities: &Identities, commit: &CommitFacts) -> bool {
    let state_paths: Vec<String> = ReportEnvironment::ALL.into_iter().map(state_path).collect();
    identities.is_app_commit(commit)
        && commit.parents.len() == 1
        && commit.changed_paths.len() == 1
        && state_paths.contains(&commit.changed_paths[0])
}

/// `environment`'s document, read at the App-signed commit that last wrote
/// it. Every commit walked past must be an App-signed state update; the walk
/// ends at the bootstrap commit, which holds no state path.
async fn read_document(
    forge: &dyn ReportForge,
    identities: &Identities,
    environment: ReportEnvironment,
    tip: ObjectId,
) -> Flow<Option<DeliveryState>> {
    let path = state_path(environment);
    let mut current = tip;
    for _ in 0..MAX_STATE_WALK {
        let commit = forge
            .commit(&current)
            .await
            .map_err(read_failed("read the state branch"))?
            .ok_or_else(|| stop(format!("{STATE_BRANCH} names commit {}, which does not exist", current.0)))?;
        if is_state_update(identities, &commit) {
            if commit.changed_paths[0] == path {
                let Some(file) = forge.file_at(&current, &path).await.map_err(read_failed("read the state document"))? else {
                    return Ok(None);
                };
                let state = DeliveryState::parse(&file.bytes)
                    .map_err(|error| stop(format!("{path} at {} does not validate: {error}", current.0)))?;
                if state.environment != environment {
                    return Err(stop(format!("{path} at {} describes {}", current.0, state.environment)));
                }
                return Ok(Some(state));
            }
            current = commit.parents[0].clone();
            continue;
        }
        for other in ReportEnvironment::ALL {
            let other = state_path(other);
            if forge.file_at(&current, &other).await.map_err(read_failed("read the state branch"))?.is_some() {
                return Err(stop(format!(
                    "commit {} on {STATE_BRANCH} is not an App-signed update of one state document, so no state it carries is trusted",
                    current.0
                )));
            }
        }
        return Ok(None);
    }
    Err(stop(format!("the last update of {path} is more than {MAX_STATE_WALK} commits behind the head of {STATE_BRANCH}")))
}

/// `environment`'s live delivery state on [`STATE_BRANCH`], read and trusted
/// exactly as delivery reads it; `None` when the branch or the document does
/// not exist. Unlike delivery, a missing document is not reconstructed.
///
/// # Errors
///
/// Why the state could not be read or is not trusted.
pub async fn load_state(
    forge: &dyn ReportForge,
    identities: &Identities,
    environment: ReportEnvironment,
) -> Result<Option<DeliveryState>, String> {
    let describe = |halt: Halt| match halt {
        Halt::Restart(reason) | Halt::Stop { reason, .. } | Halt::Summary(reason) => reason,
    };
    let tip = forge.branch_head(STATE_BRANCH).await.map_err(|error| format!("could not read the state branch: {error}"))?;
    match tip {
        Some(tip) => read_document(forge, identities, environment, tip).await.map_err(describe),
        None => Ok(None),
    }
}

/// The draft's body: fixed text naming the spec, with a versioned marker.
/// Written once; delivery never edits it.
fn draft_body(environment: ReportEnvironment, episode: &Episode) -> String {
    format!(
        "<!-- os-failure-report:v1:episode:{environment}:{branch} -->\n\
         Automated report of {title} failures on `main`, from verified CI evidence.\n\n\
         - Spec: `{spec}`, written once when this report opened.\n\
         - Current status: the report comment below, refreshed after each evaluation.\n\n\
         Automation never marks this pull request ready, merges, closes, or pushes to it. \
         Take it over by pushing a fix; later updates go only to the comment.\n",
        branch = episode.branch,
        title = environment.title(),
        spec = episode.spec_path,
    )
}
