//! The pre-push hook's decisions: which ref updates to review, against which
//! comparison bases, whether a constraint refuses the push, which gates run,
//! and what evidence may be published.
//!
//! `.githooks/pre-push` launches the `ci-push` binary; the binary reads the
//! environment and stdin into a [`PushRequest`] and exits with the status of
//! [`run`]'s [`PushOutcome`]. Every boundary `run` crosses (repository
//! discovery, Git, child processes, clock, home directory, environment) is a
//! [`PushServices`] or [`PushSession`] method, so the decisions are tested
//! in-process.
//!
//! One invocation runs in this order, and a later step never starts once an
//! earlier one blocked:
//!
//! 1. validate the mode, the selection, and the complete update list;
//! 2. review every context of every branch update ([`review`]), each planned
//!    in process by `ci_planner` ([`PushSession::select_scope`]);
//! 3. under `r2`, store the one list of tests of every pushed commit that has
//!    none yet; a list that cannot be stored blocks the push;
//! 4. resolve `auto`, then run `just pre-push` for `strict`/`warn`: a run of
//!    the reviewed plan in a private worktree of HEAD, bound by a capture
//!    before launch ([`capture`]), and any other run as smoke in the checkout.
//!    A list this host has nothing left to run of starts no gate;
//! 5. decide and publish the validation receipt ([`evidence`]); under `r2`,
//!    results that cannot be stored block the push.
//!
//! The evidence authority (`evidence-client/docs/cutover.md`) is read once,
//! before the review, and decides how steps 2, 3, and 5 reuse and publish
//! evidence: through the Git-note helpers (`notes`), not at all (`paused`),
//! or through the in-process evidence client (`r2`). The activation read
//! with it from the same main commit selects the plan generation and the
//! cell-record generation, and refuses credit and new writes when main's pin
//! enables generations this build does not write.
//!
//! Under `r2` a pushed commit has one list of tests, the same for every
//! system. The first push of the commit computes it for all of them and every
//! later reader, this hook included, reads the stored one ([`review`]).

mod bucket;
mod capture;

pub mod constraints;
mod documents;
mod evidence;
pub mod git;
mod host;
mod json;
mod mode;
mod open_entries;
mod planner;
pub mod process;
pub mod python;
mod review;
mod updates;
pub mod worktree;

use std::ffi::OsString;
use std::fmt;
use std::path::{Path, PathBuf};

use chrono::NaiveDate;
use evidence_client::keys::Scope;
use evidence_client::recording::capture::{CheckoutInspector, HostFacts};
use gix::ObjectId;

pub use documents::{
    ConstraintCell, ConstraintRecord, DocumentError, PlanCell, PullRequest,
    READABLE_PLAN_SCHEMA_VERSIONS, REPORTING_PLAN_FIELDS, REPORTING_PLAN_SCHEMA_VERSION, ResolvedPlan,
    parse_constraint_plan, parse_constraint_record, parse_pull_requests, parse_resolved_plan,
};
pub use bucket::{Authority, EvidenceStore};
pub use evidence::{Validation, ci_environment, short};
pub use host::HostServices;
pub use mode::{ModeError, ModeSetting, PushMode, SelectionError, parse_selection};
pub use open_entries::{OpenEntriesRequest, run_open_entries};
pub use planner::HookTools;
pub use review::{CommitList, ContextReview, ReviewStatus, TreeSource};
pub use updates::{InputError, RefUpdate, SkipReason, TriggerEvent, parse_updates};

use git::{GitError, HeadIdentity, RemoteTipError};
use process::{CancelSignal, Completed, ProcessError};
use python::PythonSelectionError;
use worktree::{CleanupFailure, CreateError};

/// Everything the hook was invoked with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PushRequest {
    /// The invoking checkout; repository discovery starts here.
    pub cwd: PathBuf,
    /// Git's first argument; `origin` when Git gave none.
    pub remote_name: String,
    /// Git's second argument; `None` when absent or empty, to be resolved
    /// from the remote's configuration and otherwise kept unknown.
    pub remote_url: Option<String>,
    /// The complete stdin, read before any child starts.
    pub input: Vec<u8>,
    /// `RUSTY_BISCUIT_PRE_PUSH` as set; validated by [`run`] before any work.
    pub mode: Option<OsString>,
    /// `RUSTY_BISCUIT_PRE_PUSH_AREAS` as set.
    pub selection: Option<OsString>,
}

/// The boundaries [`run`] crosses before and around a review session.
/// Production reads the real host; tests inject fakes and assert which
/// boundaries were reached.
pub trait PushServices {
    /// The object format of the repository containing `cwd`, which fixes the
    /// length of every object id Git hands the hook.
    fn object_hash(&mut self, cwd: &Path) -> anyhow::Result<gix::hash::Kind>;

    /// Reports `diagnostic` as it happens, so it interleaves correctly with
    /// the output of the gates.
    fn emit(&mut self, diagnostic: &Diagnostic);

    /// Opens the checkout at `request.cwd` and runs `body` against it. Every
    /// child, temporary tree, and repository handle the session created is
    /// released before this returns, whichever way `body` ended.
    fn session(
        &mut self,
        request: &PushRequest,
        body: &mut dyn FnMut(&mut dyn PushSession) -> anyhow::Result<()>,
    ) -> anyhow::Result<()>;
}

/// One open checkout and everything a reviewed push does to or from it.
///
/// Errors are returned unrendered: the caller decides whether a failure
/// blocks the push or is advisory.
pub trait PushSession {
    /// The checkout's root: the reviewed tree when HEAD is clean, the
    /// directory the gates run in, and the base of a relative evidence root.
    fn root(&self) -> &Path;
    /// Git's remote URL, resolved from configuration when Git gave none;
    /// `None` is an unknown identity.
    fn remote_url(&self) -> Option<&str>;
    fn head(&mut self) -> Result<HeadIdentity, GitError>;
    /// Whether the checkout departs from HEAD's committed tree: a change
    /// status reports, or a file the index hides from status
    /// (assume-unchanged, or skip-worktree and present).
    fn is_dirty(&mut self) -> Result<bool, GitError>;
    /// Proves one Python interpreter for every later [`PushSession::python`]
    /// call and for the gates.
    fn select_python(&mut self) -> Result<(), PythonSelectionError>;
    /// The tip of `branch` on the remote, present locally (cached per branch).
    fn remote_tip(&mut self, branch: &str) -> Result<ObjectId, RemoteTipError>;
    /// Whether `commit` is present locally after at most one fetch of `branch`.
    fn ensure_commit(&mut self, commit: ObjectId, branch: &str) -> Result<bool, RemoteTipError>;
    /// The planner's `--arguments-file` for the committed `base..head` diff.
    fn arguments_file(&mut self, base: ObjectId, head: ObjectId) -> Result<Vec<u8>, GitError>;
    /// The root tree of `commit`.
    fn tree_of(&mut self, commit: ObjectId) -> Result<ObjectId, GitError>;
    /// The pristine selection of the committed tree at `root`
    /// (`ci_planner::select` over that tree, its tools run by [`HookTools`]).
    fn select_scope(
        &mut self,
        root: &Path,
        request: &ci_planner::SelectRequest,
    ) -> Result<ci_planner::Outcome, ci_planner::PlanError>;
    /// `gh pr list` of the open pull requests from `branch` on `repository`
    /// (`OWNER/REPO`); a `NotFound` error means `gh` is not installed.
    fn list_pull_requests(&mut self, repository: &str, branch: &str) -> Result<Completed, ProcessError>;
    /// Materializes `commit`'s tree in a temporary detached worktree and
    /// returns its root. At most one exists at a time.
    fn materialize(&mut self, commit: ObjectId) -> Result<PathBuf, CreateError>;
    /// Removes the tree [`PushSession::materialize`] made, if any.
    fn release_tree(&mut self) -> Result<(), CleanupFailure>;
    /// Runs the selected interpreter with `args` in `cwd`, output captured.
    fn python(&mut self, cwd: &Path, args: &[OsString]) -> Result<Completed, ProcessError>;
    /// The resolved plan rendered for the terminal; display only.
    fn render_plan(&mut self, plan: &[u8]) -> anyhow::Result<String>;
    /// Runs `just pre-push <selection...>` in `cwd` (the checkout, or the
    /// private worktree of a reusable run) with `variables` set, the
    /// selected interpreter handed over through `staging`, and its output
    /// reaching the developer directly.
    fn run_gates(
        &mut self,
        cwd: &Path,
        selection: &[String],
        variables: &[(OsString, OsString)],
        staging: &Path,
    ) -> Result<Completed, ProcessError>;
    /// This host's CI environment name; `None` when CI has none for its OS.
    fn environment(&mut self) -> Option<String>;
    /// What a capture reads about a checkout before and after the gates.
    fn checkout_inspector(&self) -> &dyn CheckoutInspector;
    /// The executing host's facts a capture records.
    fn host_facts(&self) -> &dyn HostFacts;
    /// The canonical main authority and the activation decided from main's
    /// pin at the same commit (`evidence_client::activation::read_activation`),
    /// sampled once inside the evidence runtime. Only main's pin can enable
    /// the attempt-proof generations; this build's own table can only refuse.
    fn evidence_activation(
        &mut self, runtime: &tokio::runtime::Runtime,
    ) -> (evidence_client::migration::AuthorityReading, evidence_client::activation::Activation);
    /// The evidence store this host's configuration names
    /// (`evidence_client::config::load`). Called once per push, inside the
    /// runtime the store's calls run on.
    fn evidence_store(&mut self) -> EvidenceStore;
    /// Evaluate local evidence with the caller's available inbox and bucket reads.
    fn evaluate_evidence(
        &mut self, runtime: &tokio::runtime::Runtime, git: &dyn evidence_client::GitObjects,
        store: &EvidenceStore, request: &evidence_client::VerificationRequest,
    ) -> Result<evidence_client::VerificationResult, evidence_client::EvidenceError>;
    /// The bucket under this host's writer key
    /// (`evidence_client::config::direct_writer`), where a push stores its
    /// lists and results. Called at most once per push that succeeds, inside
    /// the runtime the store's calls run on.
    fn evidence_writer(&mut self) -> Result<std::sync::Arc<dyn evidence_client::ObjectStore>, evidence_client::EvidenceError>;
    /// The developer checkout's committed objects, which evidence is
    /// evaluated and recorded against.
    fn evidence_git(&mut self) -> Result<std::sync::Arc<dyn evidence_client::GitObjects>, evidence_client::EvidenceError>;
    /// The home directory (`USERPROFILE` on native Windows, else `HOME`).
    fn home(&self) -> Option<PathBuf>;
    fn variable(&self, name: &str) -> Option<OsString>;
    /// Today's local calendar date, which decides constraint expiry.
    fn today(&self) -> NaiveDate;
    /// Today's UTC date, which the planner judges approvals on: a selection
    /// claim records it as the trusted policy date CI evaluates in UTC.
    fn policy_today(&self) -> NaiveDate;
    /// The catchable signal this invocation received, if any.
    fn cancelled(&self) -> Option<CancelSignal>;
    fn emit(&mut self, diagnostic: &Diagnostic);
}

/// A Python interpreter proven to run, and the arguments that select it
/// (`py -3` is `py` with prefix `["-3"]`). Every direct Python child uses it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PythonCommand {
    pub executable: PathBuf,
    pub prefix: Vec<OsString>,
}

/// Where one review context's comparison base comes from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ContextSource {
    /// A push to `main`, compared against the remote's previous tip.
    MainPush,
    /// An open pull request from the pushed branch. `incoming` marks the
    /// state where the same push's update of the base branch lands first.
    PullRequest {
        number: u64,
        base_branch: String,
        incoming: bool,
    },
    /// No open pull request (or a remote that is not GitHub): the plan a pull
    /// request into the remote's `main` would get. `incoming` marks the state
    /// where this push's own update of `main` lands first.
    Provisional { incoming: bool },
}

/// One comparison the review plans and checks for one reviewed update.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReviewContext {
    /// Index of the update in the parsed list.
    pub update: usize,
    /// The comparison base; null means full scope.
    pub base: ObjectId,
    pub event: TriggerEvent,
    pub source: ContextSource,
}

/// Why a run publishes no validation receipt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WithholdReason {
    /// The checkout had uncommitted changes when the hook started.
    InitialDirty,
    /// The gates left the checkout dirty.
    FinalDirty,
    /// HEAD moved between the review and the end of the gates.
    HeadChanged,
    SelectionOverride,
    /// The push does not carry the checked-out HEAD.
    OutgoingHeadMissing,
    /// HEAD's first context has no nonzero comparison base.
    NoReviewedComparison,
    NoLocalPlan,
    EmptyManifest,
    /// A process outside the gates' tree still held their output.
    Incomplete,
    Interrupted,
    UnsupportedOs,
    ReportRetentionFailed,
    /// The bucket is the authority and the push publishes to `main`, whose
    /// scope a pre-push run cannot verify: `origin/main` does not yet reach
    /// the head.
    MainDestination,
    /// The bucket is the authority and the remote is not this repository on
    /// GitHub, so the pushed branch is no verified destination.
    UnverifiedDestination,
    /// A reusable run could not run in a private worktree or be bound to a
    /// capture before launch.
    CaptureUnavailable,
    /// The private worktree the gates ran in was not exactly the outgoing
    /// tree before or after them.
    SnapshotChanged,
    /// Canonical main's pin enables evidence generations this client does
    /// not advertise, so it writes nothing new.
    ActivationRefused,
}

impl fmt::Display for WithholdReason {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            WithholdReason::InitialDirty => {
                "the checkout had uncommitted changes when the push started, so the run is not this tree's"
            }
            WithholdReason::FinalDirty => {
                "the checkout has uncommitted changes after the gates, so the run is not this tree's"
            }
            WithholdReason::HeadChanged => "HEAD moved while the push was reviewed or validated",
            WithholdReason::SelectionOverride => {
                "RUSTY_BISCUIT_PRE_PUSH_AREAS narrowed the gates, which proves only those packages"
            }
            WithholdReason::OutgoingHeadMissing => {
                "this push does not carry HEAD, and the gates ran on HEAD's tree"
            }
            WithholdReason::NoReviewedComparison => {
                "the gates replanned from the working tree because no reviewed comparison plan exists for HEAD"
            }
            WithholdReason::NoLocalPlan => {
                "the local run wrote no plan, so what it ran cannot be tied to the outgoing tree"
            }
            WithholdReason::EmptyManifest => {
                "the run staged no test report, maintenance check result, lint, or check to record: prior evidence already covered every such cell, or none was planned for this host"
            }
            WithholdReason::Incomplete => {
                "a process outside the gates still held their output when they ended, so the run is not known to be complete"
            }
            WithholdReason::Interrupted => {
                "validation was interrupted, so staged reports do not prove a complete run"
            }
            WithholdReason::UnsupportedOs => "this host's operating system has no CI environment",
            WithholdReason::ReportRetentionFailed => "the staged reports could not be retained",
            WithholdReason::MainDestination => {
                "this push publishes to main, and before the push lands origin/main does not reach its head, so the run has no verifiable main scope; main's evidence comes from runs of commits main already holds"
            }
            WithholdReason::UnverifiedDestination => {
                "the remote is not this repository on GitHub, so the pushed branch is no verified evidence destination"
            }
            WithholdReason::CaptureUnavailable => {
                "the run could not be isolated in a private worktree of HEAD and bound before launch"
            }
            WithholdReason::SnapshotChanged => {
                "the private worktree the gates ran in was not exactly the outgoing tree before and after them"
            }
            WithholdReason::ActivationRefused => {
                "canonical main enables evidence generations this client does not write, so nothing new is recorded or published"
            }
        })
    }
}

/// Why the push is blocked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BlockReason {
    InvalidMode(ModeError),
    InvalidSelection(SelectionError),
    MalformedInput(InputError),
    /// An update or context could not be reviewed: its base, tree, plan, or
    /// evidence could not be established. Exit status 2.
    Review { update: Option<String>, problem: String },
    /// A recorded execution constraint refuses a reviewed plan, or the store
    /// or plan it is decided from cannot be read. Exit status 1.
    Constraint { update: String, refusals: Vec<String> },
    /// The hook or a gate was interrupted; nothing is published.
    Interrupted { exit_code: u8 },
    /// The list of tests of a pushed commit, or the results of the run,
    /// could not be stored. Exit status 1.
    NotStored { problem: String },
    /// `strict` and a gate failed with an ordinary status.
    GateFailed { exit_code: u8 },
    /// A run of main's open entries was refused, failed, or stored nothing.
    OpenEntries { exit_code: u8, problem: String },
}

impl BlockReason {
    /// What to do about a constraint refusal.
    pub const CONSTRAINT_ADVICE: &'static str = "Review the resolved plan with 'just test-evidence'. Reuse qualifying evidence for that environment, or remove the constraint file once the restriction no longer applies — never work around it by pushing with --no-verify.";

    fn exit_code(&self) -> u8 {
        match self {
            BlockReason::Review { .. } => 2,
            BlockReason::Interrupted { exit_code }
            | BlockReason::GateFailed { exit_code }
            | BlockReason::OpenEntries { exit_code, .. } => {
                *exit_code
            }
            BlockReason::InvalidMode(_)
            | BlockReason::InvalidSelection(_)
            | BlockReason::MalformedInput(_)
            | BlockReason::Constraint { .. }
            | BlockReason::NotStored { .. } => 1,
        }
    }
}

impl fmt::Display for BlockReason {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            BlockReason::InvalidMode(error) => error.fmt(formatter),
            BlockReason::InvalidSelection(error) => error.fmt(formatter),
            BlockReason::MalformedInput(error) => {
                write!(formatter, "{error}; nothing was reviewed, published, or run")
            }
            BlockReason::Review { update, problem } => {
                match update {
                    Some(update) => write!(formatter, "trigger review failed for {update}: {problem}")?,
                    None => write!(formatter, "trigger review failed: {problem}")?,
                }
                formatter.write_str(
                    "\nThe plan this push would trigger cannot be reviewed against the recorded execution constraints, so the push is blocked.",
                )
            }
            BlockReason::Constraint { update, refusals } => {
                write!(formatter, "a recorded execution constraint refuses {update}:")?;
                for refusal in refusals {
                    write!(formatter, "\n  - {refusal}")?;
                }
                write!(formatter, "\n{}", Self::CONSTRAINT_ADVICE)
            }
            BlockReason::NotStored { problem } => write!(
                formatter,
                "{problem}\nGitHub reads which tests a commit needs, and which already passed, from Cloudflare R2, so a push does not go out without them."
            ),
            BlockReason::Interrupted { exit_code } => write!(
                formatter,
                "pre-push interrupted (exit {exit_code}); no validation receipt is published"
            ),
            BlockReason::GateFailed { exit_code } => write!(
                formatter,
                "pre-push validation failed (exit {exit_code}) in strict mode. To bypass this hook, use 'git push --no-verify'."
            ),
            BlockReason::OpenEntries { problem, .. } => write!(formatter, "open-entries: {problem}"),
        }
    }
}

/// Something the hook reports. The order is the order it happened; wording
/// is for people, and only the variants are a contract.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Diagnostic {
    /// `off` was given and now means `scope-only`.
    ModeDeprecated,
    UpdateSkipped { update: RefUpdate, reason: SkipReason },
    /// No update is a branch update, so nothing triggers a run.
    NothingToReview,
    /// Narration of the review and the gates.
    Info(String),
    /// Output a helper wrote to stderr, or the planner's diagnostics, relayed
    /// after it finished.
    HelperOutput(String),
    /// A failure that does not itself decide the push's outcome: validation
    /// publication, or cleanup of a temporary tree.
    Advisory(String),
    /// Auto mode found no update that starts a CI run, so no gate runs.
    NoGateRuns,
    /// Every test of the commit's list that this host can run has passed, so
    /// no gate runs.
    NothingLeftToRun,
    /// `main` owes no entry that this host's environment runs, so no gate runs.
    NothingOpenHere { environment: String },
    /// No validation receipt is published, and why.
    Withheld(WithholdReason),
    /// `warn` let an ordinary gate failure through.
    WarnedFailure { exit_code: u8 },
    GatesPassed,
    Blocked(BlockReason),
}

impl fmt::Display for Diagnostic {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Diagnostic::ModeDeprecated => {
                formatter.write_str("RUSTY_BISCUIT_PRE_PUSH=off is deprecated; it now means scope-only.")
            }
            Diagnostic::UpdateSkipped { update, reason } => {
                write!(formatter, "Not reviewing {}: {reason}.", update.label())
            }
            Diagnostic::NothingToReview => formatter.write_str(
                "This push updates no branch, so it triggers no run and there is no plan to review.",
            ),
            Diagnostic::Info(text) | Diagnostic::HelperOutput(text) | Diagnostic::Advisory(text) => {
                formatter.write_str(text)
            }
            Diagnostic::NoGateRuns => formatter.write_str(
                "No gate runs: this push starts no CI run (it updates neither main nor a branch with an open pull request).\nTo test before opening a pull request, use 'just pr' or set RUSTY_BISCUIT_PRE_PUSH=strict.",
            ),
            Diagnostic::NothingLeftToRun => formatter.write_str(
                "Every test on this commit's list that this machine can run has already passed, so nothing runs.",
            ),
            Diagnostic::NothingOpenHere { environment } => write!(
                formatter,
                "main owes no entry that this machine ({environment}) runs, so nothing runs."
            ),
            Diagnostic::Withheld(reason) => write!(formatter, "No validation receipt: {reason}."),
            Diagnostic::WarnedFailure { exit_code } => write!(
                formatter,
                "Pre-push validation failed (exit {exit_code}).\nContinuing push in warn mode. To bypass this hook entirely, use 'git push --no-verify'."
            ),
            Diagnostic::GatesPassed => formatter.write_str("Pre-push validation passed."),
            Diagnostic::Blocked(reason @ BlockReason::OpenEntries { .. }) => reason.fmt(formatter),
            Diagnostic::Blocked(reason) => write!(formatter, "Push blocked: {reason}"),
        }
    }
}

/// The gates' invocation, as run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GateRun {
    /// The mode the gates ran in (`auto` already resolved).
    pub mode: PushMode,
    pub selection: Vec<String>,
    /// The reviewed plan fed through `BISCUIT_CI_PLAN_IN`; `None` replanned.
    pub plan_in: Option<PathBuf>,
    /// Where the gates ran: the private worktree of a reusable run, else
    /// the checkout.
    pub cwd: PathBuf,
    /// The gates' exit code; `None` when they did not exit on their own.
    pub exit_code: Option<i32>,
    /// Cancelled, killed, or exited with 128 or more.
    pub interrupted: bool,
    /// A process outside the gates' tree still held their output.
    pub incomplete: bool,
}

/// The result of one hook invocation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PushOutcome {
    /// The hook's exit status; nonzero blocks the push.
    pub exit_code: u8,
    /// The validated mode, once it was read.
    pub mode: Option<PushMode>,
    /// The parsed update list, once the input was read.
    pub updates: Vec<RefUpdate>,
    /// Every context reviewed or attempted, in review order.
    pub reviews: Vec<ContextReview>,
    /// The list of tests of every pushed commit, once each is stored; empty
    /// unless the bucket is the authority.
    pub lists: Vec<CommitList>,
    pub gates: Option<GateRun>,
    /// `None` when no gate ran.
    pub validation: Option<Validation>,
    pub diagnostics: Vec<Diagnostic>,
}

impl PushOutcome {
    fn new() -> Self {
        PushOutcome {
            exit_code: 0,
            mode: None,
            updates: Vec::new(),
            reviews: Vec::new(),
            lists: Vec::new(),
            gates: None,
            validation: None,
            diagnostics: Vec::new(),
        }
    }
}

/// Where diagnostics go: the outcome, and the reporter as they happen.
struct Report<'a> {
    outcome: &'a mut PushOutcome,
}

impl Report<'_> {
    fn push(&mut self, sink: &mut dyn FnMut(&Diagnostic), diagnostic: Diagnostic) {
        sink(&diagnostic);
        self.outcome.diagnostics.push(diagnostic);
    }

    fn block(&mut self, sink: &mut dyn FnMut(&Diagnostic), reason: BlockReason) {
        self.outcome.exit_code = reason.exit_code();
        self.push(sink, Diagnostic::Blocked(reason));
    }
}

/// Decides one push.
///
/// The mode and selection are validated before discovery, and the complete
/// update list before any review. Every context of every branch update is
/// reviewed before anything is published or any gate runs. An `Err` is a
/// failure of a boundary outside a review (discovery, the session itself),
/// which also blocks the push.
pub fn run(request: PushRequest, services: &mut dyn PushServices) -> anyhow::Result<PushOutcome> {
    let mut outcome = PushOutcome::new();
    let mut report = Report { outcome: &mut outcome };
    let setting = match PushMode::parse(request.mode.as_deref()) {
        Ok(setting) => setting,
        Err(error) => {
            report.block(&mut |d| services.emit(d), BlockReason::InvalidMode(error));
            return Ok(outcome);
        }
    };
    report.outcome.mode = Some(setting.mode);
    if setting.deprecated_off {
        report.push(&mut |d| services.emit(d), Diagnostic::ModeDeprecated);
    }
    let selection = match parse_selection(request.selection.as_deref()) {
        Ok(selection) => selection.unwrap_or_default(),
        Err(error) => {
            report.block(&mut |d| services.emit(d), BlockReason::InvalidSelection(error));
            return Ok(outcome);
        }
    };

    let hash = services.object_hash(&request.cwd)?;
    report.outcome.updates = match parse_updates(&request.input, hash) {
        Ok(updates) => updates,
        Err(error) => {
            report.block(&mut |d| services.emit(d), BlockReason::MalformedInput(error));
            return Ok(outcome);
        }
    };
    let updates = report.outcome.updates.clone();
    for update in &updates {
        if let Some(reason) = update.skip_reason() {
            report.push(
                &mut |d| services.emit(d),
                Diagnostic::UpdateSkipped {
                    update: update.clone(),
                    reason,
                },
            );
        }
    }
    if !updates.iter().any(RefUpdate::is_reviewed) {
        report.push(&mut |d| services.emit(d), Diagnostic::NothingToReview);
        return Ok(outcome);
    }

    services.session(&request, &mut |session| {
        reviewed_push(&request, setting.mode, &selection, &updates, session, &mut outcome)
    })?;
    Ok(outcome)
}

/// Steps 2 to 5 of a push with at least one branch update.
fn reviewed_push(
    request: &PushRequest,
    mode: PushMode,
    selection: &[String],
    updates: &[RefUpdate],
    session: &mut dyn PushSession,
    outcome: &mut PushOutcome,
) -> anyhow::Result<()> {
    let staging = tempfile::Builder::new()
        .prefix("ci-push-")
        .tempdir()
        .map_err(|error| anyhow::anyhow!("cannot create a staging directory: {error}"))?;
    let bucket = bucket::Bucket::read(session);
    let mut flow = Flow {
        session,
        report: Report { outcome },
        bucket,
        purpose: Purpose::Push,
    };

    let review = match review::review_push(
        &mut flow,
        &request.remote_name,
        mode,
        updates,
        staging.path(),
    ) {
        Ok(review) => review,
        Err(reason) => {
            flow.block(reason);
            return Ok(());
        }
    };

    if let Err(reason) = review::store_lists(&mut flow, &review).and_then(|()| flow.interruption()) {
        flow.block(reason);
        return Ok(());
    }
    let mode = match mode {
        PushMode::Auto if review.starts_run => PushMode::Strict,
        PushMode::Auto => {
            flow.say(Diagnostic::NoGateRuns);
            return Ok(());
        }
        mode => mode,
    };
    if mode == PushMode::ScopeOnly {
        return Ok(());
    }
    if selection.is_empty() && !review.initial_dirty && nothing_left_to_run(&mut flow, &review) {
        flow.say(Diagnostic::NothingLeftToRun);
        return Ok(());
    }
    run_and_publish(&mut flow, &request.remote_name, mode, selection, &review, staging)
}

/// Runs the gates of the reviewed plan, stores what they proved, and reports
/// the outcome.
fn run_and_publish(
    flow: &mut Flow<'_, '_>,
    remote_name: &str,
    mode: PushMode,
    selection: &[String],
    review: &review::PushReview,
    staging: tempfile::TempDir,
) -> anyhow::Result<()> {
    let (gates, capture) = run_gates(flow, mode, selection, review, staging.path())?;
    let retained = evidence::publish_validation(
        flow,
        remote_name,
        review,
        &gates,
        &capture,
        staging.path(),
    );
    if capture.private_root().is_some() {
        if let Err(failure) = flow.session.release_tree() {
            flow.say(Diagnostic::Advisory(failure.to_string()));
        }
    }
    if !retained {
        let kept = staging.keep();
        flow.say(Diagnostic::Advisory(format!(
            "The run's staged reports remain at {}.",
            kept.join(evidence::REPORTS_DIRECTORY).display()
        )));
    }
    let validation = flow.report.outcome.validation.as_ref();
    let unstored = match flow.purpose {
        Purpose::Push => validation.filter(|_| review.keeps_lists).and_then(|validation| validation.unstored("push again")),
        Purpose::OpenEntries => validation.and_then(open_entries::unstored),
    };
    finish(flow, &gates, unstored);
    Ok(())
}

/// Whether HEAD's list, with everything already proven applied, leaves this
/// host no entry to run.
fn nothing_left_to_run(flow: &mut Flow<'_, '_>, review: &review::PushReview) -> bool {
    let Some(first) = review.first.as_ref().filter(|_| review.keeps_lists) else {
        return false;
    };
    let Some(environment) = flow.session.environment() else {
        return false;
    };
    std::fs::read(&first.review_plan)
        .map_err(|error| error.to_string())
        .and_then(|plan| capture::selection(&plan, &environment))
        .is_ok_and(|selected| selected.cells.is_empty())
}

/// The session plus the outcome being reported, threaded through every step.
struct Flow<'s, 'o> {
    session: &'s mut dyn PushSession,
    report: Report<'o>,
    /// The evidence authority and activation, read once for the whole push.
    bucket: bucket::Bucket,
    purpose: Purpose,
}

/// What a flow runs the gates for, which decides its wording and whether a
/// result that was not stored is a failure.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Purpose {
    Push,
    OpenEntries,
}

impl Flow<'_, '_> {
    fn say(&mut self, diagnostic: Diagnostic) {
        let session = &mut *self.session;
        self.report.push(&mut |d| session.emit(d), diagnostic);
    }

    fn info(&mut self, text: impl Into<String>) {
        self.say(Diagnostic::Info(text.into()));
    }

    fn block(&mut self, reason: BlockReason) {
        let reason = match self.purpose {
            Purpose::Push => reason,
            Purpose::OpenEntries => open_entries::reworded(reason),
        };
        let session = &mut *self.session;
        self.report.block(&mut |d| session.emit(d), reason);
    }

    /// An error once a catchable signal arrived: nothing after it may run.
    fn interruption(&self) -> Result<(), BlockReason> {
        match self.session.cancelled() {
            Some(signal) => Err(BlockReason::Interrupted {
                exit_code: signal.exit_code(),
            }),
            None => Ok(()),
        }
    }

    /// Runs one Python helper. Its stderr is relayed on success and becomes
    /// the failure's detail otherwise, prefixed by the exact command.
    fn helper(&mut self, cwd: &Path, args: &[OsString]) -> Result<Completed, HelperError> {
        let mut command = String::from("python");
        for arg in args {
            command.push(' ');
            command.push_str(&arg.to_string_lossy());
        }
        let result = self.session.python(cwd, args);
        if let Some(signal) = self.session.cancelled() {
            return Err(HelperError::Interrupted(signal.exit_code()));
        }
        let completed = result.map_err(|error| {
            HelperError::failed(format!("`{command}` could not be started: {error}"))
        })?;
        let stderr = String::from_utf8_lossy(&completed.stderr).trim_end().to_owned();
        let status = match completed.termination {
            process::Termination::Exited(status) if status.success() => {
                if !stderr.is_empty() {
                    self.say(Diagnostic::HelperOutput(stderr));
                }
                return Ok(completed);
            }
            process::Termination::Exited(status) => match status.code() {
                Some(code) => format!("exited with status {code}"),
                None => "was killed by a signal".to_owned(),
            },
            process::Termination::TimedOut => "timed out".to_owned(),
            process::Termination::Cancelled(signal) => {
                return Err(HelperError::Interrupted(signal.exit_code()));
            }
        };
        let code = match completed.termination {
            process::Termination::Exited(status) => status.code(),
            _ => None,
        };
        let detail = if stderr.is_empty() {
            format!("`{command}` {status}")
        } else {
            format!("`{command}` {status}:\n{stderr}")
        };
        Err(HelperError::Failed { code, detail })
    }
}

/// Why a Python helper produced no usable result.
enum HelperError {
    /// A catchable signal ended it (or arrived while it ran).
    Interrupted(u8),
    Failed { code: Option<i32>, detail: String },
}

impl HelperError {
    fn failed(detail: String) -> Self {
        HelperError::Failed { code: None, detail }
    }

    /// The block this failure causes in a review step: an interruption, or
    /// the step's own reason built from the failure's detail.
    fn block(self, failed: impl FnOnce(String) -> BlockReason) -> BlockReason {
        match self {
            HelperError::Interrupted(exit_code) => BlockReason::Interrupted { exit_code },
            HelperError::Failed { detail, .. } => failed(detail),
        }
    }
}

fn run_gates(
    flow: &mut Flow<'_, '_>,
    mode: PushMode,
    selection: &[String],
    review: &review::PushReview,
    staging: &Path,
) -> anyhow::Result<(GateRun, capture::Capture)> {
    let reports = staging.join(evidence::REPORTS_DIRECTORY);
    std::fs::create_dir_all(&reports)
        .map_err(|error| anyhow::anyhow!("cannot create {}: {error}", reports.display()))?;
    let mut variables: Vec<(OsString, OsString)> = vec![
        ("BISCUIT_CI_SCOPE_OUT".into(), staging.join(evidence::GATE_SCOPE_FILE).into()),
        ("BISCUIT_CI_PLAN_OUT".into(), staging.join(evidence::GATE_PLAN_FILE).into()),
        ("BISCUIT_CI_REPORTS_OUT".into(), reports.into()),
    ];

    // The reviewed plan is fed to the gates only when the run it describes is
    // the run this checkout can perform: HEAD's committed tree IS the working
    // tree, both at the push's start and now (HEAD unmoved, still clean),
    // and the selection is the plan's. Otherwise `ci-local` replans from the
    // working tree for feedback, and the validation receipt is withheld. An
    // unreadable HEAD or status counts as changed.
    let head_now = flow.session.head().map(|head| head.commit).ok();
    let dirty_now = flow.session.is_dirty().unwrap_or(true);
    let comparison = review.first.as_ref().filter(|first| !first.base.is_null() || first.scope == Scope::Main);
    let plan_in = if !selection.is_empty() {
        flow.info(format!(
            "Running pre-push validation for: {}\n(RUSTY_BISCUIT_PRE_PUSH_AREAS narrows the local gates; nothing is published)",
            selection.join(" ")
        ));
        None
    } else if review.initial_dirty {
        flow.info("Running pre-push validation for source-changed packages, replanned from the working tree\n(the checkout has uncommitted changes, so the reviewed plan is not this tree's; nothing is published)");
        None
    } else if head_now != Some(review.head) {
        flow.info("Running pre-push validation for source-changed packages, replanned from the working tree\n(HEAD moved after the review, so the reviewed plan is not this tree's; nothing is published)");
        None
    } else if dirty_now {
        flow.info("Running pre-push validation for source-changed packages, replanned from the working tree\n(the checkout changed after the review, or its status cannot be read, so the reviewed plan is not this tree's; nothing is published)");
        None
    } else if let Some(first) = comparison.filter(|first| first.scope == Scope::Main) {
        flow.info(format!(
            "Running main's open entries of this machine at {}\n(an entry whose newest result is a failure runs again)",
            short(review.head)
        ));
        Some(first.review_plan.clone())
    } else if let Some(first) = comparison {
        flow.info(format!(
            "Running pre-push validation from the reviewed plan of {} (base {})\n(cells that qualifying prior evidence already covers are skipped; a cell whose newest evidence is a failure is rerun)",
            short(review.head),
            short(first.base)
        ));
        Some(first.review_plan.clone())
    } else {
        flow.info("Running pre-push validation for source-changed packages, replanned from the working tree\n(no reviewed comparison plan exists for HEAD; nothing is published)");
        None
    };
    if let Some(plan) = &plan_in {
        variables.push((process::PLAN_INPUT_VARIABLE.into(), plan.clone().into()));
    }

    // A Git note carries lint commands and no other proof; a bucket bundle
    // cites the listings and companion results too.
    let staged = match flow.bucket.authority() {
        Authority::Notes => Some("commands"),
        _ if flow.bucket.activation().writes() => Some("1"),
        _ => None,
    };
    if let Some(staged) = staged.filter(|_| plan_in.is_some()) {
        variables.push(("BISCUIT_CI_STAGE_PUBLIC_PROOF".into(), staged.into()));
    }

    // Only a run of the reviewed plan can earn reuse, so only it is
    // isolated and captured; a replanned run stays smoke in the checkout.
    let capture = match &plan_in {
        Some(plan) => capture::prepare(flow, review, plan, staging),
        None => capture::Capture::Smoke,
    };
    let cwd = capture.private_root().unwrap_or(flow.session.root()).to_path_buf();
    if capture.private_root().is_some() {
        if flow.session.variable(capture::TARGET_VARIABLE).is_none() {
            let target = flow.session.root().join("target").join(capture::TARGET_DIRECTORY);
            variables.push((capture::TARGET_VARIABLE.into(), target.into()));
        }
        // The gates' Python helpers run from the worktree, and an ignored
        // `__pycache__` there would fail the capture's after check.
        variables.push(("PYTHONDONTWRITEBYTECODE".into(), "1".into()));
    }
    // The run identity of the gates' lint and check completion records: the
    // capture session, which their command observations name as their run.
    if let capture::Capture::Bound { session, .. } = &capture {
        variables.push((capture::RUN_ID_VARIABLE.into(), session.id().into()));
    }

    let completed = flow.session.run_gates(&cwd, selection, &variables, staging);
    // The gates mark a run they abandoned after staging reports; like a
    // signal, that makes the run an interruption in every mode.
    let cancelled = flow.session.cancelled().is_some()
        || staging
            .join(evidence::REPORTS_DIRECTORY)
            .join(evidence::INTERRUPTED_MARKER)
            .exists();
    let run = match completed {
        Ok(completed) => GateRun {
            mode,
            selection: selection.to_vec(),
            plan_in,
            cwd,
            exit_code: match completed.termination {
                process::Termination::Exited(status) => status.code(),
                process::Termination::TimedOut | process::Termination::Cancelled(_) => None,
            },
            interrupted: completed.interrupted() || cancelled,
            incomplete: completed.incomplete,
        },
        Err(error) => {
            // A gate that cannot start fails as a shell's missing command does.
            flow.say(Diagnostic::Advisory(format!("The gates could not be started: {error}")));
            GateRun {
                mode,
                selection: selection.to_vec(),
                plan_in,
                cwd,
                exit_code: Some(127),
                interrupted: cancelled,
                incomplete: false,
            }
        }
    };
    flow.report.outcome.gates = Some(run.clone());
    Ok((run, capture))
}

/// The exit status and final words once the gates ended and evidence was
/// decided. An interruption and `unstored` results block in every mode;
/// `warn` lets only an ordinary failure through.
fn finish(flow: &mut Flow<'_, '_>, run: &GateRun, unstored: Option<String>) {
    if run.interrupted || flow.session.cancelled().is_some() {
        let exit_code = flow
            .session
            .cancelled()
            .map(CancelSignal::exit_code)
            .or_else(|| {
                run.exit_code
                    .filter(|code| (128..=255).contains(code))
                    .map(|code| code as u8)
            })
            .unwrap_or(130);
        flow.block(BlockReason::Interrupted { exit_code });
        return;
    }
    match run.exit_code {
        Some(0) => match unstored {
            Some(problem) => flow.block(BlockReason::NotStored { problem }),
            None if flow.purpose == Purpose::OpenEntries => {
                flow.info("Every open entry that ran on this machine passed, and its result is stored on main.");
            }
            None => flow.say(Diagnostic::GatesPassed),
        },
        code => {
            let exit_code = code.map_or(1, |code| code.clamp(1, 127) as u8);
            if run.mode == PushMode::Warn {
                flow.say(Diagnostic::WarnedFailure { exit_code });
                if let Some(problem) = unstored {
                    flow.block(BlockReason::NotStored { problem });
                }
            } else {
                flow.block(BlockReason::GateFailed { exit_code });
            }
        }
    }
}

#[cfg(test)]
mod tests;
